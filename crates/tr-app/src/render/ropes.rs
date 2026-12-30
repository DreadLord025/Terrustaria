//! S1-G-1 wave B: the rope back-draw pass — `TileDrawing.DrawTile_BackRope`
//! (`GameContent/Drawing/TileDrawing.cs:3798-3816`). When a platform / planter (380) / minecart
//! track (314) cell sits on a rope column, the rope's vertical segment sprite
//! is drawn BEHIND the cell: source rect `(90, (tileY + tileX) % 3 * 18)` of
//! the rope tile's sheet (the three connector rows at X 90 on the 18 px grid),
//! tinted with the CELL's `drawData.tileLight` but textured/painted from the
//! rope tile found at the column's top end (`Main.tile[tileX, topRopeY]`,
//! `:3808`/`:3812`).
//!
//! The rope tiles themselves (213 Rope, 214 Chain, 353 VineRope, 365 SilkRope,
//! 366 WebRope, 449/450/451, 504 MysticSnakeRope — `Main.cs:9599-9607`) draw
//! their vertical segments through the ordinary `DrawSingleTile` pass; this
//! module is only the rope-specific behind-the-cell draw plus its
//! `WorldGen.IsRope`/`GetRopeEnds` probes.
//!
//! W4-g82 WIRED (2026-11-21): the framing arm below is now LIVE through its
//! tr-core twin `tr_core::framing_rope::rope_frame_arm`, called from
//! `framing::frame_of_variant`'s merge-chain tail (the append-safe zone —
//! d109/d110 own the head/wall halves). This render-side copy stays as the
//! witness-pinned reference incl. the pure reframe-request output (the d56
//! inlined-table convention, the coil module's IsRope twin precedent); the
//! production framing runs the core copy, whose square-reframe callers
//! subsume the :83434-83441 neighbour requests.
//!
//! WIRED (S1-G-1f, 2026-11-19): `render/tiles.rs::draw_tiles` calls
//! [`wants_back_rope`] + [`draw_back_rope`] after the visibility gates and
//! before the cell's own sprite — the `DrawBasicTile` dispatch site
//! (`GameContent/Drawing/TileDrawing.cs:1531-1534`, before the platform sprite) and
//! `DrawTile_MinecartTrack` (`:3824`, the call inside the method at `:3818-3819`) share the one gated hook. Draw order
//! and framing are untouched by this module; the draw reads only world
//! state (already covered by the G6 key's `world_revision`).
use crate::assets;
use crate::render::entities::flip_uv;
use glam::Vec2;
use tr_core::lighting::{LightMap, LightStyle};
use tr_core::tiledata as td;
use tr_core::{TILE_PX, World};
use tr_render::{Atlas, SpriteRenderer};

/// `WorldGen.InWorld(x, y, fluff)` (`WorldGen.cs:9640-9647`).
#[inline]
fn in_world(world: &World, x: i32, y: i32, fluff: i32) -> bool {
    !(x < fluff || x >= world.width - fluff || y < fluff || y >= world.height - fluff)
}

/// `WorldGen.GetRopeEnds` (`WorldGen.cs:70786-70833`), verbatim: scan up to
/// `range_to_check` cells above for the first active rope tile, then scan
/// down from that top end. The second loop's start `j = 1 + (y - topRopeY)`
/// resumes one cell below `y` when a top was found — and when none was
/// (`topRopeY == -1`) it degenerates to absolute rows `j - 1` capped at
/// `range_to_check + 1`, the C#'s own quirk (for `y > 5` it never runs).
/// `treat_empty_as_the_rope_end` records an inactive cell as the end instead
/// of leaving `-1`.
pub(crate) fn rope_ends(
    world: &World,
    x: i32,
    y: i32,
    treat_empty_as_the_rope_end: bool,
    range_to_check: i32,
) -> (i32, i32) {
    let mut top_rope_y = -1;
    let mut bottom_rope_y = -1;
    // WorldGen.cs:70790-70810
    let mut i = 1;
    while i <= range_to_check && in_world(world, x, y - i, 0) {
        let Some(tile) = world.tile(x, y - i) else {
            break;
        };
        if !tile.active() {
            if treat_empty_as_the_rope_end {
                top_rope_y = y - i;
            }
            break;
        }
        if td::TILE_ROPE.has(tile.kind) {
            top_rope_y = y - i;
            break;
        }
        i += 1;
    }
    // WorldGen.cs:70811-70832
    let mut j = 1 + (y - top_rope_y);
    while j <= range_to_check + 1 && in_world(world, x, top_rope_y + j, 0) {
        let Some(tile) = world.tile(x, top_rope_y + j) else {
            break;
        };
        if !tile.active() {
            if treat_empty_as_the_rope_end {
                bottom_rope_y = top_rope_y + j;
            }
            break;
        }
        if td::TILE_ROPE.has(tile.kind) {
            bottom_rope_y = top_rope_y + j;
            break;
        }
        j += 1;
    }
    (top_rope_y, bottom_rope_y)
}

/// `WorldGen.IsRope(x, y, out topRopeY, out bottomRopeY, rangeToCheck = 5)`
/// (`WorldGen.cs:70842-70865`). Returns `(is_rope, top_rope_y, bottom_rope_y)`.
/// A rope tile itself answers `true` with BOTH ends left at `-1` (the early
/// return at `:70851-70854` never runs `GetRopeEnds`) — the draw below then
/// finds no tile at row `-1` and draws nothing, exactly like the C#'s
/// `Main.tile[tileX, -1] == null` arm.
pub(crate) fn is_rope(world: &World, x: i32, y: i32) -> (bool, i32, i32) {
    let Some(tile) = world.tile(x, y) else {
        return (false, -1, -1);
    };
    if !tile.active() {
        return (false, -1, -1);
    }
    if td::TILE_ROPE.has(tile.kind) {
        return (true, -1, -1);
    }
    // WorldGen.cs:70855-70858: only the minecart track (314), the planter
    // (380) and platforms probe the column.
    if tile.kind != 314 && tile.kind != 380 && !td::SET_PLATFORMS.has(tile.kind) {
        return (false, -1, -1);
    }
    let (top, bottom) = rope_ends(world, x, y, false, 5);
    (top != -1 && bottom != -1, top, bottom)
}

/// The `DrawBasicTile` / `DrawTile_MinecartTrack` dispatch gate: the back-rope
/// draw runs for the planter and platforms (`GameContent/Drawing/TileDrawing.cs:1531-1534`) and
/// unconditionally for the minecart track (`:3824`, type 314).
#[inline]
pub(crate) fn wants_back_rope(kind: u16) -> bool {
    kind == 380 || kind == 314 || td::SET_PLATFORMS.has(kind)
}

/// The resolved back-rope sprite of one cell: which sheet/paint to draw and
/// which connector row. `kind`/`paint` come from the rope tile at the TOP end
/// (`TileDrawing.cs:3808-3812` — `GetTileDrawTexture(tile, …)` keys on that
/// tile's `type`/`color()`, `:1454-1461`), NOT from the platform cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BackRopeDraw {
    pub kind: u16,
    pub paint: u8,
    /// Always 90 — the connector column of the rope sheets (`:3811`).
    pub src_x: i16,
    /// `(tileY + tileX) % 3 * 18` (`:3811`) — the 18 px-grid row.
    pub src_y: i16,
}

/// `DrawTile_BackRope`'s decision chain (`GameContent/Drawing/TileDrawing.cs:3798-3816`):
/// the `InWorld(tileX, tileY, 1)` gate (`:3800`), `IsRope` (`:3806`), the
/// top-end tile lookup (`:3808-3809`) and the source rect (`:3811-3813`).
/// The C#'s `topRopeY = tileX` init (`:3804`) is dead — `IsRope` assigns its
/// out params at entry (`WorldGen.cs:70844-70845`).
pub(crate) fn back_rope_cell(world: &World, tile_x: i32, tile_y: i32) -> Option<BackRopeDraw> {
    if !in_world(world, tile_x, tile_y, 1) {
        return None;
    }
    let (is_rope, top_rope_y, _bottom) = is_rope(world, tile_x, tile_y);
    if !is_rope {
        return None;
    }
    let tile = world.tile(tile_x, top_rope_y)?;
    let y = (tile_y + tile_x) % 3 * 18;
    Some(BackRopeDraw {
        kind: tile.kind,
        paint: tile.paint(),
        src_x: 90,
        src_y: y as i16,
    })
}

/// The draw hook the tiles pass calls at the dispatch sites: pushes the
/// 16x16 back-rope quad at the cell's world position, tinted with the CELL's
/// raw `drawData.tileLight` (`:3813` — the light is the platform's, before
/// `GetFinalLight`; the actuation ghost never rides this draw) and flipped by
/// the cell's `tileSpriteEffect`. Returns the quad count (0 or 1).
pub(crate) fn draw_back_rope(
    r: &mut SpriteRenderer,
    world: &World,
    lookups: &assets::Lookups,
    atlas: Option<&Atlas>,
    tile_light: [f32; 3],
    style: &LightStyle,
    anim_time: f32,
    tile_x: i32,
    tile_y: i32,
    flip: bool,
) -> u32 {
    let Some(draw) = back_rope_cell(world, tile_x, tile_y) else {
        return 0;
    };
    let Some(a) = atlas else {
        return 0;
    };
    let Some(tex) = lookups.rect_uv(a, draw.kind, draw.src_x, draw.src_y, 16, 16) else {
        return 0;
    };
    let c = style.shade(tile_light, tile_x, tile_y, anim_time);
    r.push_sprite_paint(
        [tile_x as f32 * TILE_PX, tile_y as f32 * TILE_PX],
        [16.0, 16.0],
        flip_uv(tex.uv, flip),
        [c[0], c[1], c[2], 1.0],
        0.0,
        draw.paint,
    );
    1
}

/// XNA origin-centred link quad in screen pixels (`Main.cs:29969`): size is
/// `sheet * zoom` (scale 1f under the zooming world batch) and the instance
/// top-left is `p - R(rot) * (size * 0.5)`. Kept as the pure-geometry witness
/// of [`push_hook_link`]'s centre-origin case.
#[cfg(test)]
fn hook_link_quad(p: [f32; 2], sheet: [f32; 2], zoom: f32, rot: f32) -> ([f32; 2], [f32; 2]) {
    let sz = [sheet[0] * zoom, sheet[1] * zoom];
    let os = [sz[0] * 0.5, sz[1] * 0.5];
    let (sr, cr) = rot.sin_cos();
    (
        [
            p[0] - (os[0] * cr - os[1] * sr),
            p[1] - (os[0] * sr + os[1] * cr),
        ],
        sz,
    )
}

/// Pixel size of a packed atlas sheet from its normalised UV quad.
fn hook_sheet_px(uv: [f32; 4], atlas: (u32, u32)) -> [f32; 2] {
    [
        ((uv[2] - uv[0]) * atlas.0 as f32).round(),
        ((uv[3] - uv[1]) * atlas.1 as f32).round(),
    ]
}

/// Look a chain sheet up by name in the renderer's atlas: `(full uv, pixel size)`.
fn hook_sheet(r: &SpriteRenderer, name: &str) -> Option<([f32; 4], [f32; 2])> {
    let uv = *r.sheets.get(name)?;
    Some((uv, hook_sheet_px(uv, r.atlas_size)))
}

/// The primary chain texture of a hook / chain-projectile kind
/// (`Main.DrawProj`'s per-type arms, `Main.cs:29103-29971` — the arms run
/// before the generic `aiStyle == 7` `Chain` fallback). Type 74 draws `Chain9`
/// cropped to the `Chain8` rect; 646..649 add the `Chains_{type-646+12}` glow
/// overlay on top of `Chains_8..11`; every other hook uses the listed sheet.
fn hook_chain_primary(kind: u16) -> String {
    match kind {
        32 => "Chain5".into(),                     // Ivy Whip (Main.cs:29103)
        73 => "Chain8".into(),                     // Dual Hook blue (:29149)
        74 => "Chain9".into(),                     // Dual Hook red, Chain8 rect (:29191)
        165 => "Chain15".into(),                   // Web Slinger (:29395)
        186 => "Chain17".into(),                   // Spear Trap (:29180)
        230..=235 => format!("GemChain_{}", kind - 229), // Gem Hooks (:29467)
        256 => "Chain20".into(),                   // Skeletron Hand (:29605)
        315 => "Chain28".into(),                   // Bat Hook (:29667)
        322 => "Chain29".into(),                   // Wood Hook (:29636)
        331 => "Chain30".into(),                   // Candy Cane Hook (:29698)
        332 => "Chain31".into(),                   // Christmas Hook (+ Chain32, :29729)
        372 => "Chain33".into(),                   // Fish Hook (:29785)
        383 => "Chain34".into(),                   // Anchor (:29785)
        396 => "Chain35".into(),                   // Slime Hook (:29785)
        403 => "Chain36".into(),                   // Track Hook (:29785)
        404 | 1058 => "Chain37".into(),            // Flairon (:29785)
        446 => "Extra_3".into(),                   // Anti-Gravity Hook (:29785)
        486..=489 => format!("Chains_{}", kind - 486), // Tendon/Thorn/Illuminant/Worm
        646..=649 => format!("Chains_{}", kind - 646 + 8), // Lunar Hooks
        652 => "Chains_16".into(),                 // Static Hook
        753 => "Extra_95".into(),                  // Amber Hook (:29499)
        865 => "Extra_154".into(),                 // Squirrel Hook (:29531)
        935 => "Extra_208".into(),                 // Queen Slime Hook (:29568)
        _ => "Chain".into(),                       // aiStyle-7 fallback (:29941)
    }
}

/// One `EntitySpriteDraw` chain link under the world zoom: `p` is the link
/// anchor in screen pixels, `src_px` the source rect in sheet pixels,
/// `origin_px` the origin in sheet pixels. The destination size is `src_px`'
/// width/height (`scale = 1f`); a source rect reaching past the packed sheet
/// crops its UV instead of reading a neighbouring atlas sprite.
#[allow(clippy::too_many_arguments)]
fn push_hook_link(
    r: &mut SpriteRenderer,
    full: ([f32; 4], [f32; 2]),
    src_px: [f32; 4],
    origin_px: [f32; 2],
    p: [f32; 2],
    zoom: f32,
    rot: f32,
    color: [f32; 4],
) -> bool {
    let (uv, px) = full;
    let (sw, sh) = (src_px[2], src_px[3]);
    if px[0] <= 0.0 || px[1] <= 0.0 || sw <= 0.0 || sh <= 0.0 {
        return false;
    }
    let sx = src_px[0].clamp(0.0, (px[0] - sw).max(0.0));
    let sy = src_px[1].clamp(0.0, (px[1] - sh).max(0.0));
    let du = uv[2] - uv[0];
    let dv = uv[3] - uv[1];
    let fu = (sw / px[0]).min(1.0);
    let fv = (sh / px[1]).min(1.0);
    let sub_uv = [
        uv[0] + du * (sx / px[0]),
        uv[1] + dv * (sy / px[1]),
        uv[0] + du * (sx / px[0] + fu),
        uv[1] + dv * (sy / px[1] + fv),
    ];
    let size = [sw * zoom, sh * zoom];
    let os = [origin_px[0] * zoom, origin_px[1] * zoom];
    let (sr, cr) = rot.sin_cos();
    let tl = [
        p[0] - (os[0] * cr - os[1] * sr),
        p[1] - (os[0] * sr + os[1] * cr),
    ];
    r.push_ui_sprite_rot(tl, size, sub_uv, color, rot);
    true
}

/// `Lighting.GetColor((int)v.X / 16, (int)(v.Y / 16f))`: the light sample at a
/// world point through the active light style.
fn hook_light_at(light: &LightMap, style: &LightStyle, anim_time: f32, v: Vec2) -> [f32; 3] {
    let tx = (v.x / TILE_PX) as i32;
    let ty = (v.y / TILE_PX) as i32;
    let raw = if light.w > 0 && light.h > 0 {
        light.get(
            tx.clamp(light.x0, light.x0 + light.w - 1),
            ty.clamp(light.y0, light.y0 + light.h - 1),
        )
    } else {
        [1.0; 3]
    };
    style.shade(raw, tx, ty, anim_time)
}

/// World point to screen pixels under the projectile draw pass's camera.
fn hook_world_to_screen(v: Vec2, camera: Vec2, zoom: f32, screen: Vec2) -> [f32; 2] {
    [
        (v.x - camera.x) * zoom + screen.x * 0.5,
        (v.y - camera.y) * zoom + screen.y * 0.5,
    ]
}

/// The `Main.DrawProj` hook-chain arms (`Main.cs:29103-29971`): one chain walk
/// per projectile type, ported from the per-type arms that run before the
/// generic `aiStyle == 7` `Chain` fallback:
/// - 32 Ivy Whip: `Chain5`, start 8 px further from the hand, step 28 / < 28;
/// - 73 Dual Hook blue: `Chain8`, step 12 / < 25;
/// - 74 Dual Hook red: `Chain9` with the `Chain8` rect, step 12 / < 25;
/// - 165 Web Slinger: `Chain15`, step 24 / < 25;
/// - 230..235 Gem Hooks: `GemChain_{type-229}`, step = sheet height / < 25;
/// - 256 Skeletron Hand: `Chain20`, step 26 / < 26, rotation − 0.785,
///   target = player centre (`Main.cs:29630`);
/// - 315 Bat Hook: `Chain28`, step 40 / < 50;
/// - 322 Wood Hook: `Chain29`, step 22 / < 22;
/// - 331 Candy Cane Hook: `Chain30`, step 24 / < 30;
/// - 332 Christmas Hook: `Chain31` (4-segment strip) + `Chain32` overlay,
///   step 16 / < 30, origin from the `Chain30` size (`Main.cs:29776`);
/// - 753 Amber (`Extra_95`), 865 Squirrel (`Extra_154`), 935 Queen Slime
///   (`Extra_208`, < 8): step = sheet height, the first stepped link skipped;
/// - 372/383/396/403/404/1058/446/486..489/646..652: Fish/Anchor/Slime/Track/
///   Flairon/Anti-Gravity/1.4.4 quartet/Lunar/Static group arm
///   (`Main.cs:29785-29939`) with its offsets, 383 velocity blending,
///   396 alpha fade, 446/646..649 `GetAlpha`, 488 White, 646..649 overlay;
/// - every other kind: generic `Chain`, step 12 / < 25 (`Main.cs:29941-29971`).
///
/// `mounted_center` is the owner's `MountedCenter` (`owner_hand` at the call
/// site); `player_center` is the owner's body centre for type 256 (the call
/// site has no owner position, so it passes `mounted_center` — equal while
/// unmounted). The C# draw-time `Lighting.AddLight` calls (332, 488) and the
/// `localAI` write-back of type 383 (`:29876-29882`) are omitted: the draw
/// pass has no light-map mutation and takes `&self`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_hook_chain(
    r: &mut SpriteRenderer,
    proj: &crate::projectile::Projectile,
    light: &LightMap,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    mounted_center: Vec2,
    player_center: Vec2,
    style: &LightStyle,
    anim_time: f32,
    string_color: i32,
) -> u32 {
    let kind = proj.kind;
    let hook_center = Vec2::new(proj.pos.x + proj.w * 0.5, proj.pos.y + proj.h * 0.5);
    let mut pushed = 0u32;

    // A09-0162 / `Main.cs:29729-29784`: the Christmas Hook's 4-frame
    // `Chain31` strip with the `Chain32` grey overlay on every link.
    if kind == 332 {
        let Some(c31) = hook_sheet(r, "Chain31") else {
            return 0;
        };
        let c32 = hook_sheet(r, "Chain32");
        // `origin = (Chain30.Width * 0.5, Chain30.Height / 8)` — the C# reads
        // the Chain30 size for the Chain31 origin (`Main.cs:29776`).
        let c30 = hook_sheet(r, "Chain30").unwrap_or(c31);
        let origin = [c30.1[0] * 0.5, c30.1[1] / 8.0];
        let seg_h = c31.1[1] / 4.0;
        let (mut v, mut dx, mut dy) = (hook_center, mounted_center.x - hook_center.x, mounted_center.y - hook_center.y);
        let rot = dy.atan2(dx) - 1.57;
        let mut counter = 0u32;
        loop {
            let len = (dx * dx + dy * dy).sqrt();
            if len < 30.0 || len.is_nan() {
                break;
            }
            let f = 16.0 / len;
            dx *= f;
            dy *= f;
            v.x += dx;
            v.y += dy;
            dx = mounted_center.x - v.x;
            dy = mounted_center.y - v.y;
            let c = hook_light_at(light, style, anim_time, v);
            let src = [0.0, seg_h * counter as f32, c31.1[0], seg_h];
            let anchor = hook_world_to_screen(v, camera, zoom, screen);
            if push_hook_link(r, c31, src, origin, anchor, zoom, rot, [c[0], c[1], c[2], 1.0]) {
                pushed += 1;
            }
            if let Some(over) = c32 {
                if push_hook_link(
                    r,
                    over,
                    src,
                    origin,
                    anchor,
                    zoom,
                    rot,
                    [200.0 / 255.0, 200.0 / 255.0, 200.0 / 255.0, 0.0],
                ) {
                    pushed += 1;
                }
            }
            counter = (counter + 1) % 4;
        }
        return pushed;
    }

    // A09-0162 / `Main.cs:29785-29939`: the shared chain arm of the Fish (372),
    // Anchor (383), Slime (396), Track (403), Flairon (404/1058), Anti-Gravity
    // (446), 1.4.4 quartet (486..489), Lunar (646..649) and Static (652) hooks.
    if matches!(kind, 372 | 383 | 396 | 403 | 404 | 1058 | 446 | 486..=489 | 646..=649 | 652) {
        let name = hook_chain_primary(kind);
        let Some(full) = hook_sheet(r, &name) else {
            return 0;
        };
        let overlay = if (646..=649).contains(&kind) {
            Some(hook_sheet(r, &format!("Chains_{}", kind - 646 + 12)))
        } else {
            None
        };
        // `sourceRectangle = null; origin5 = (W/2, H/2); num115 = H`.
        let mut src = [0.0, 0.0, full.1[0], full.1[1]];
        let mut origin = [full.1[0] * 0.5, full.1[1] * 0.5];
        let mut num115 = full.1[1];
        if kind == 446 {
            // `int num118 = (int)proj.localAI[0] / 7` — the 4-frame strip row.
            let num118 = ((proj.local_ai[0] as i32) / 7) as f32;
            src = [0.0, full.1[1] / 4.0 * num118, full.1[0], full.1[1] / 4.0];
            origin[1] /= 4.0;
            num115 /= 4.0;
        }
        // `switch (proj.type)` offset along `proj.rotation - 1.57`.
        let num116 = match kind {
            383 => 14.0,
            446 => 20.0,
            489 => 10.0,
            487 => 8.0,
            _ => 0.0,
        };
        let mut center2 = hook_center;
        if num116 != 0.0 {
            let a = proj.rot + -1.57;
            let v20 = Vec2::new(a.cos(), a.sin());
            center2 -= v20 * num116;
            let mut v20 = mounted_center - center2;
            v20 = v20.normalize();
            center2 -= v20 * num115 / 2.0;
        }
        let mut vector21 = mounted_center - center2;
        let mut rotation16 = vector21.y.atan2(vector21.x) - 1.57;
        let mut flag22 = true;
        if center2.x.is_nan() && center2.y.is_nan() {
            flag22 = false;
        }
        if vector21.x.is_nan() && vector21.y.is_nan() {
            flag22 = false;
        }
        // Track Hook (383) velocity blend. C# writes the smoothed values back
        // into `proj.localAI[1..2]` inside the draw pass (`Main.cs:29876-29882`);
        // this draw takes `&self`, so the smoothing lives in locals.
        let (mut la1, mut la2) = (proj.local_ai[1], proj.local_ai[2]);
        if kind == 383 {
            if proj.ai[0] == 0.0 {
                la1 = (-proj.vel.x + la1) / 2.0;
                la2 = (-proj.vel.y + la2) / 2.0;
            } else {
                la1 = (proj.vel.x + la1 * 4.0) / 5.0;
                la2 = (proj.vel.y + la2 * 4.0) / 5.0;
            }
        }
        while flag22 {
            let len = vector21.length();
            // `vector21.Length() < num115 + 1f` (the NaN guard keeps a NaN
            // localAI smoothing from spinning this loop forever).
            if len < num115 + 1.0 || len.is_nan() {
                break;
            }
            let mut vector22 = vector21.normalize();
            if kind == 383 && len > 12.0 {
                let mut num121 = len / 1000.0;
                if num121 > 0.4 {
                    num121 = 0.4;
                }
                let v23 = (mounted_center - center2).normalize();
                let v24 = Vec2::new(la1, la2).normalize();
                vector22.x = v23.x * (1.0 - num121) + v24.x * num121;
                vector22.y = v23.y * (1.0 - num121) + v24.y * num121;
                rotation16 = vector22.y.atan2(vector22.x) - 1.57;
            }
            center2 += vector22 * num115;
            vector21 = mounted_center - center2;
            let c3 = hook_light_at(light, style, anim_time, center2);
            let mut color = [c3[0], c3[1], c3[2], 1.0];
            if kind == 396 {
                // `color30 *= (255 - proj.alpha) / 255f` (all channels).
                let f = ((255 - proj.alpha).clamp(0, 255)) as f32 / 255.0;
                color = [color[0] * f, color[1] * f, color[2] * f, f];
            }
            if kind == 446 || (646..=649).contains(&kind) {
                color = proj.get_alpha(c3, string_color);
            }
            if kind == 488 {
                // `Lighting.AddLight(center2, 0.2, 0, 0.175)` is draw-only in
                // C# and not ported; the colour is literal White.
                color = [1.0, 1.0, 1.0, 1.0];
            }
            let anchor = hook_world_to_screen(center2, camera, zoom, screen);
            if push_hook_link(r, full, src, origin, anchor, zoom, rotation16, color) {
                pushed += 1;
            }
            // `color29 = new Color(255, 255, 255, 127)` — not GetAlpha'd.
            if let Some(Some(ov)) = overlay {
                if push_hook_link(
                    r,
                    ov,
                    src,
                    origin,
                    anchor,
                    zoom,
                    rotation16,
                    [1.0, 1.0, 1.0, 127.0 / 255.0],
                ) {
                    pushed += 1;
                }
            }
        }
        return pushed;
    }

    // The uniform rope-walk arms: (sheet, sizing sheet for type 74, step px
    // [0 = sheet height], stop distance, skip the first stepped link,
    // rotation offset, target, pre-step away from the target).
    let (sheet_name, size_name, step_px, cutoff, skip_first, rot_offset, target, pre_away) = match kind {
        32 => ("Chain5".to_string(), None, 28.0, 28.0, false, 0.0, mounted_center, 8.0),
        73 => ("Chain8".to_string(), None, 12.0, 25.0, false, 0.0, mounted_center, 0.0),
        74 => ("Chain9".to_string(), Some("Chain8"), 12.0, 25.0, false, 0.0, mounted_center, 0.0),
        165 => ("Chain15".to_string(), None, 24.0, 25.0, false, 0.0, mounted_center, 0.0),
        230..=235 => (format!("GemChain_{}", kind - 229), None, 0.0, 25.0, false, 0.0, mounted_center, 0.0),
        256 => ("Chain20".to_string(), None, 26.0, 26.0, false, 0.785, mounted_center, 0.0),
        315 => ("Chain28".to_string(), None, 40.0, 50.0, false, 0.0, mounted_center, 0.0),
        322 => ("Chain29".to_string(), None, 22.0, 22.0, false, 0.0, mounted_center, 0.0),
        331 => ("Chain30".to_string(), None, 24.0, 30.0, false, 0.0, mounted_center, 0.0),
        // A05 C0460 — `Main.cs:29499-29530`: the Amber Hook 753 has no
        // first-link skip flag (only 865 `flag14` / 935 `flag16` do).
        753 => ("Extra_95".to_string(), None, 0.0, 25.0, hook_chain_skips_first(753), 0.0, mounted_center, 0.0),
        865 => ("Extra_154".to_string(), None, 0.0, 25.0, hook_chain_skips_first(865), 0.0, mounted_center, 0.0),
        935 => ("Extra_208".to_string(), None, 0.0, 8.0, hook_chain_skips_first(935), 0.0, mounted_center, 0.0),
        _ => ("Chain".to_string(), None, 12.0, 25.0, false, 0.0, mounted_center, 0.0),
    };
    let Some(full) = hook_sheet(r, &sheet_name) else {
        return 0;
    };
    let size_full = size_name.and_then(|n| hook_sheet(r, n)).unwrap_or(full);
    // Destination / origin sheet: type 74 draws Chain9 with the Chain8 rect and
    // origin; every other arm uses its own sheet full rect (centre origin).
    let dest = size_full.1;
    let origin = [dest[0] * 0.5, dest[1] * 0.5];
    let step = if step_px > 0.0 { step_px } else { full.1[1] };
    // C0945 — `Main.cs:29608-29631`: type 256 computes the initial aim and
    // rotation from `MountedCenter`, then re-targets the owner's body
    // centre for every subsequent link; the other arms keep `target`.
    let (target, follow) = hook_uniform_targets(kind, target, player_center);
    let mut v = hook_center;
    let mut dx = target.x - v.x;
    let mut dy = target.y - v.y;
    let rot = dy.atan2(dx) - 1.57 - rot_offset;
    if pre_away > 0.0 && !(dx == 0.0 && dy == 0.0) {
        let len = (dx * dx + dy * dy).sqrt();
        let f = pre_away / len;
        dx *= f;
        dy *= f;
        v.x -= dx;
        v.y -= dy;
        dx = target.x - v.x;
        dy = target.y - v.y;
    }
    let mut first = true;
    loop {
        let len = (dx * dx + dy * dy).sqrt();
        // `:29950-29966` — the cutoff and the NaN guard (32 uses 28, 935 uses 8).
        if len < cutoff || len.is_nan() {
            break;
        }
        let f = step / len;
        dx *= f;
        dy *= f;
        v.x += dx;
        v.y += dy;
        dx = follow.x - v.x;
        dy = follow.y - v.y;
        if skip_first && first {
            first = false;
            continue;
        }
        first = false;
        let c = hook_light_at(light, style, anim_time, v);
        let anchor = hook_world_to_screen(v, camera, zoom, screen);
        if push_hook_link(
            r,
            full,
            [0.0, 0.0, dest[0], dest[1]],
            origin,
            anchor,
            zoom,
            rot,
            [c[0], c[1], c[2], 1.0],
        ) {
            pushed += 1;
        }
    }
    pushed
}

/// `Main.DrawProj`'s Spear Trap chain (`proj.type == 186`, `Main.cs:29180-29190`):
/// one `Chain17` segment anchored at `(localAI[0], localAI[1])`, cropped from
/// the sheet bottom to `distance(Center, anchor) - velocity.Length()` and drawn
/// only while `localAI` length > 0 and `ai[1] > 0`, origin `(W/2, 0)`.
pub(crate) fn draw_spear_trap_chain(
    r: &mut SpriteRenderer,
    proj: &crate::projectile::Projectile,
    light: &LightMap,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    style: &LightStyle,
    anim_time: f32,
) -> u32 {
    if proj.ai[1] <= 0.0 {
        return 0;
    }
    let Some(full) = hook_sheet(r, "Chain17") else {
        return 0;
    };
    let anchor = Vec2::new(proj.local_ai[0], proj.local_ai[1]);
    let center = Vec2::new(proj.pos.x + proj.w * 0.5, proj.pos.y + proj.h * 0.5);
    let num39 = center.distance(anchor) - proj.vel.length();
    if !(num39 > 0.0) {
        return 0;
    }
    let num40 = full.1[1] - num39;
    // `Lighting.GetColor((int)proj.position.X / 16, (int)proj.position.Y / 16)`.
    let tx = (proj.pos.x / TILE_PX) as i32;
    let ty = (proj.pos.y / TILE_PX) as i32;
    let raw = if light.w > 0 && light.h > 0 {
        light.get(
            tx.clamp(light.x0, light.x0 + light.w - 1),
            ty.clamp(light.y0, light.y0 + light.h - 1),
        )
    } else {
        [1.0; 3]
    };
    let c = style.shade(raw, tx, ty, anim_time);
    let src = [0.0, (num40 as i32) as f32, full.1[0], (num39 as i32) as f32];
    let origin = [full.1[0] * 0.5, 0.0];
    let p = hook_world_to_screen(anchor, camera, zoom, screen);
    if push_hook_link(
        r,
        full,
        src,
        origin,
        p,
        zoom,
        proj.rot,
        [c[0], c[1], c[2], 1.0],
    ) {
        1
    } else {
        0
    }
}

// ---------------------------------------------------------------- W4-g82
// The rope variant draw residual: `WorldGen.TileFrameCosmetic`'s rope arm
// (`WorldGen.cs:83405-83442`) — the neighbour merges that pick which rope
// sprite a cell draws. The port's generic framing (`tr-core/framing.rs`)
// carries only the `!tileRope` blend-all gate (`:83242`, framing.rs:928);
// the rope arm itself was never ported, so every rope cell framed through
// the generic RULES as if it were a plain block. This is the DRAW-side
// decision maths, verbatim; WIRED W4-g82 (2026-11-21) via the tr-core twin
// `tr_core::framing_rope::rope_frame_arm` — this copy stays the
// witness-pinned reference (the module doc's wiring note).
//
// Call site (LIVE in the core twin): `frame_of_variant` (tr-core/framing.rs), as an
// `else if td::TILE_ROPE.has(me)` arm AFTER the dirt branch (`:83254`) and
// BEFORE the generic per-type switch (`:83445`), replacing the four side
// slots of `n` before the mask build (framing.rs:1009). The two recursive
// `WorldGen.TileFrame(i, j±1)` calls (`:83434-83441`) are returned as
// [`RopeFrameResult::reframes`] requests — the pure probe never mutates the
// world; the caller runs `reframe_area`/`frame_of` on them (the C# runs
// them BEFORE the mask is read, so the caller must re-probe after).

/// The rope arm's decision output (`WorldGen.cs:83405-83442`): the four
/// side slots after the merges, plus the two neighbour re-frame requests
/// (`:83434-83441`, only when the matching side ended `-1`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RopeFrameResult {
    pub up: i32,
    pub down: i32,
    pub left: i32,
    pub right: i32,
    /// `(x, y-1)` when `up == -1` (`:83434-83437`).
    pub reframe_up: bool,
    /// `(x, y+1)` when `down == -1` (`:83438-83441`).
    pub reframe_down: bool,
}

/// `WorldGen.IsRope(i, j)` — the 2-arg overload (`WorldGen.cs:70835-70840`)
/// the rope arm calls: a rope cell answers true, a platform/track/planter
/// answers true only with rope on BOTH ends (`:70860-70864`).
#[inline]
fn is_rope_cell(world: &World, x: i32, y: i32) -> bool {
    is_rope(world, x, y).0
}

/// `TileFrameCosmetic`'s rope arm (`WorldGen.cs:83405-83442`), verbatim.
/// `num` is the (framing-normalised) rope kind; `up/down/left/right` are
/// the four side slots AFTER the slope adjustments (the C# reads them at
/// `:83194-83209`). Order of the seven writes:
/// 1. `num != 504 && up != num && IsRope(i, j-1)` → `up = num` (`:83407`)
///    — the mystic snake rope 504 never merges upward through a rope.
/// 2. `down != num && (IsRope(i, j+1) || down == 698)` → `down = num`
///    (`:83411`) — the Dead Cells display jar 698 anchors a rope below it.
/// 3. `num != 504 && up > -1 && tileSolid[up] && !tileSolidTop[up]` →
///    `up = num` (`:83415`) — a full block above anchors the top.
/// 4. `down > -1 && tileSolid[down]` → `down = num` (`:83419`) — ANY solid
///    below anchors the bottom (solid-top platforms included).
/// 5. `num != 504 && up != num` → the left/right slots merge into `num`
///    when their neighbour is solid (`:83423-83433`) — a rope hanging from
///    a ceiling draws the side-attached sprites.
/// 6/7. the `-1` re-frame requests (`:83434-83441`).
pub(crate) fn rope_frame_arm(
    world: &World,
    x: i32,
    y: i32,
    num: i32,
    up: i32,
    down: i32,
    left: i32,
    right: i32,
) -> RopeFrameResult {
    let (mut up, mut down, mut left, mut right) = (up, down, left, right);
    // WorldGen.cs:83407-83410
    if num != 504 && up != num && is_rope_cell(world, x, y - 1) {
        up = num;
    }
    // WorldGen.cs:83411-83414
    if down != num && (is_rope_cell(world, x, y + 1) || down == 698) {
        down = num;
    }
    // WorldGen.cs:83415-83418
    if num != 504 && up > -1 && td::TILE_SOLID.has(up as u16) && !td::TILE_SOLID_TOP.has(up as u16) {
        up = num;
    }
    // WorldGen.cs:83419-83422
    if down > -1 && td::TILE_SOLID.has(down as u16) {
        down = num;
    }
    // WorldGen.cs:83423-83433
    if num != 504 && up != num {
        if left > -1 && td::TILE_SOLID.has(left as u16) {
            left = num;
        }
        if right > -1 && td::TILE_SOLID.has(right as u16) {
            right = num;
        }
    }
    RopeFrameResult {
        up,
        down,
        left,
        right,
        // WorldGen.cs:83434-83441
        reframe_up: up == -1,
        reframe_down: down == -1,
    }
}

/// Whether the uniform rope-walk arm skips the first stepped link
/// (`Main.cs:29531-29604`): only the 865 (`flag14`) and 935 (`flag16`) arms
/// gate the draw on `!flag`; the Amber Hook 753 (`Main.cs:29499-29530`) draws
/// every link. A05 C0460.
#[inline]
fn hook_chain_skips_first(kind: u16) -> bool {
    matches!(kind, 865 | 935)
}

/// C0945 — `Main.cs:29608-29631`: the Skeletron Hand (256) uniform arm
/// aims its FIRST link at `MountedCenter`, then re-targets the owner's body
/// centre (`player.position + width/2, height/2`) for every subsequent
/// link; every other uniform arm follows `mounted_center` throughout.
/// Returns `(first_target, follow_target)`.
#[inline]
fn hook_uniform_targets(kind: u16, mounted_center: Vec2, player_center: Vec2) -> (Vec2, Vec2) {
    if kind == 256 {
        (mounted_center, player_center)
    } else {
        (mounted_center, mounted_center)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tr_core::tile::FLAG_ACTIVE;

    /// 40x40 empty world; `place` activates a tile of `kind` at (x, y).
    fn world_with(tiles: &[(i32, i32, u16)]) -> World {
        let mut w = World::new("ropes".into(), 40, 40);
        for &(x, y, kind) in tiles {
            let t = w.tile_mut(x, y).unwrap();
            t.kind = kind;
            t.flags |= FLAG_ACTIVE;
        }
        w
    }

    #[test]
    fn the_rope_set_matches_the_main_init() {
        // Main.cs:9599-9607: exactly these nine ids are `Main.tileRope`.
        for id in [213u16, 214, 353, 365, 366, 449, 450, 451, 504] {
            assert!(td::TILE_ROPE.has(id), "rope id {id}");
        }
        for id in [1u16, 19, 314, 380, 215] {
            assert!(!td::TILE_ROPE.has(id), "non-rope id {id}");
        }
    }

    #[test]
    fn is_rope_answers_true_for_a_rope_tile_with_both_ends_minus_one() {
        // WorldGen.cs:70851-70854: the early return leaves the out params at
        // their entry values (-1, -1) — GetRopeEnds never runs.
        let w = world_with(&[(10, 10, 213)]);
        assert_eq!(is_rope(&w, 10, 10), (true, -1, -1));
        // …and the draw then finds no tile at row -1 (the C# null arm).
        assert_eq!(back_rope_cell(&w, 10, 10), None);
    }

    #[test]
    fn is_rope_is_false_for_plain_blocks_and_inactive_cells() {
        let w = world_with(&[(10, 10, 1)]);
        assert_eq!(is_rope(&w, 10, 10), (false, -1, -1));
        let mut w = world_with(&[(10, 10, 19)]);
        w.tile_mut(10, 10).unwrap().flags &= !FLAG_ACTIVE;
        assert_eq!(is_rope(&w, 10, 10), (false, -1, -1));
        // Out of the world: the null-tile arm (WorldGen.cs:70846-70850).
        assert_eq!(is_rope(&w, -1, 10), (false, -1, -1));
    }

    #[test]
    fn a_platform_between_two_rope_ends_is_rope() {
        // A contiguous column: rope at y-2/y-1, platform at y, rope at y+1.
        // The scans break on inactive cells (WorldGen.cs:70797/:70819), so
        // the cells between the ends must be active.
        let w = world_with(&[(10, 8, 213), (10, 9, 213), (10, 10, 19), (10, 11, 365)]);
        assert_eq!(is_rope(&w, 10, 10), (true, 9, 11));
        // The planter (380) and the minecart track (314) probe the same way.
        for kind in [380u16, 314] {
            let w = world_with(&[(10, 8, 214), (10, 9, 214), (10, 10, kind), (10, 11, 214)]);
            assert_eq!(is_rope(&w, 10, 10), (true, 9, 11), "kind {kind}");
        }
    }

    #[test]
    fn one_missing_end_means_not_rope() {
        // Only a top end: bottom stays -1 → false (WorldGen.cs:70860-70864).
        let w = world_with(&[(10, 8, 213), (10, 9, 213), (10, 10, 19)]);
        assert_eq!(is_rope(&w, 10, 10), (false, 9, -1));
        // Only a bottom end: the up scan breaks on the empty cell above,
        // and the degenerate down loop never runs at y=10 (see the quirk
        // test) — both ends stay -1.
        let w = world_with(&[(10, 10, 19), (10, 11, 213)]);
        assert_eq!(is_rope(&w, 10, 10), (false, -1, -1));
    }

    #[test]
    fn the_up_scan_stops_at_five_cells() {
        // rangeToCheck = 5: active non-rope cells keep the scan going
        // (WorldGen.cs:70790-70810 has no break for them), but a rope six
        // above is out of reach.
        let w = world_with(&[
            (10, 4, 213),
            (10, 5, 1),
            (10, 6, 1),
            (10, 7, 1),
            (10, 8, 1),
            (10, 9, 1),
            (10, 10, 19),
            (10, 11, 213),
        ]);
        assert_eq!(is_rope(&w, 10, 10), (false, -1, -1));
        // Five above is the last reachable row.
        let w = world_with(&[
            (10, 5, 213),
            (10, 6, 1),
            (10, 7, 1),
            (10, 8, 1),
            (10, 9, 1),
            (10, 10, 19),
            (10, 11, 213),
        ]);
        assert_eq!(is_rope(&w, 10, 10), (true, 5, 11));
    }

    #[test]
    fn the_down_scan_resumes_below_the_cell_and_caps_at_range_plus_one() {
        // Top found at y-1 → j starts at 2, absolute row top+j = y+1; the
        // cap j <= 6 reaches top+6 = y+5. A rope at y+5 is the last hit.
        let w = world_with(&[
            (10, 8, 213),
            (10, 9, 213),
            (10, 10, 19),
            (10, 11, 1),
            (10, 12, 1),
            (10, 13, 1),
            (10, 14, 1),
            (10, 15, 213),
        ]);
        assert_eq!(is_rope(&w, 10, 10), (true, 9, 15));
        let w = world_with(&[
            (10, 8, 213),
            (10, 9, 213),
            (10, 10, 19),
            (10, 11, 1),
            (10, 12, 1),
            (10, 13, 1),
            (10, 14, 1),
            (10, 15, 1),
            (10, 16, 213),
        ]);
        assert_eq!(is_rope(&w, 10, 10), (false, 9, -1));
    }

    #[test]
    fn the_no_top_end_down_scan_keeps_the_c_sharp_quirk() {
        // WorldGen.cs:70812: with top = -1 the loop walks absolute rows j-1
        // for j in (y+2)..=6 — it only runs near the world's top rows.
        let w = world_with(&[(10, 2, 19), (10, 3, 213)]);
        assert_eq!(rope_ends(&w, 10, 2, false, 5), (-1, 3));
        // IsRope still demands a top end, so the draw stays off.
        assert_eq!(is_rope(&w, 10, 2), (false, -1, 3));
        // At y > 5 the degenerate loop never runs at all.
        let w = world_with(&[(10, 10, 19), (10, 11, 213)]);
        assert_eq!(rope_ends(&w, 10, 10, false, 5), (-1, -1));
    }

    #[test]
    fn treat_empty_as_the_rope_end_records_inactive_cells() {
        // WorldGen.cs:70797-70804 / :70819-70826 (the flag IsRope passes
        // false, but GetRopeEnds' other callers pass true).
        let mut w = world_with(&[(10, 8, 213), (10, 10, 19), (10, 12, 213)]);
        w.tile_mut(10, 9).unwrap().flags &= !FLAG_ACTIVE; // empty above
        // The empty cell at y-1 becomes the top end; the down scan resumes
        // at top+2 = y+1, whose empty cell becomes the bottom end.
        assert_eq!(rope_ends(&w, 10, 10, true, 5), (9, 11));
        assert_eq!(rope_ends(&w, 10, 10, false, 5), (-1, -1));
    }

    #[test]
    fn the_back_rope_rect_rides_the_connector_column_and_the_mod_three_row() {
        // TileDrawing.cs:3811-3813: Rectangle(90, (tileY + tileX) % 3 * 18, 16, 16).
        for (x, y, row) in [
            (10i32, 10i32, 36i16),
            (10, 11, 0),
            (10, 12, 18),
            (11, 12, 36),
        ] {
            let w = world_with(&[
                (x, y - 2, 213),
                (x, y - 1, 213),
                (x, y, 19),
                (x, y + 1, 213),
            ]);
            let d = back_rope_cell(&w, x, y).unwrap();
            assert_eq!((d.src_x, d.src_y), (90, row), "({x},{y})");
        }
    }

    #[test]
    fn the_back_rope_texture_and_paint_come_from_the_top_rope_tile() {
        // TileDrawing.cs:3808-3812: the sheet key is Main.tile[tileX, topRopeY]
        // — a painted silk rope above a painted platform draws the SILK
        // sheet with the ROPE's paint, not the platform's.
        // The nearest rope above the platform (topRopeY = y-1) supplies the
        // sheet key — paint that one, not the farther rope cell.
        let mut w = world_with(&[(10, 8, 365), (10, 9, 365), (10, 10, 19), (10, 11, 213)]);
        w.tile_mut(10, 9).unwrap().set_paint(13);
        w.tile_mut(10, 10).unwrap().set_paint(7);
        let d = back_rope_cell(&w, 10, 10).unwrap();
        assert_eq!((d.kind, d.paint), (365, 13));
    }

    #[test]
    fn the_back_rope_draw_gates_on_in_world_fluff_one() {
        // TileDrawing.cs:3800: InWorld(tileX, tileY, 1) — the outermost
        // row/column never draws even with a valid rope column.
        let w = world_with(&[(0, 3, 213), (0, 4, 213), (0, 5, 19), (0, 6, 213)]);
        assert_eq!(back_rope_cell(&w, 0, 5), None);
        let w = world_with(&[(1, 3, 213), (1, 4, 213), (1, 5, 19), (1, 6, 213)]);
        assert!(back_rope_cell(&w, 1, 5).is_some());
        // The bottom edge: y = height - 2 is the last in-world row
        // (InWorld's `y >= maxTilesY - fluff` bound).
        let w = world_with(&[(5, 36, 213), (5, 37, 213), (5, 38, 19), (5, 39, 213)]);
        assert!(back_rope_cell(&w, 5, 38).is_some());
        let w = world_with(&[(5, 37, 213), (5, 38, 213), (5, 39, 19)]);
        assert_eq!(back_rope_cell(&w, 5, 39), None);
    }

    // ------------------------------------------------------------ W4-g82
    // The rope framing arm witnesses (`WorldGen.cs:83405-83442`).
    // WRITTEN NOT RUN (code-only mode, no compiler invoked on this branch).

    /// A rope column merges both vertical neighbours into `num` and leaves
    /// the sides open — the mask `UP|DOWN` picks the (90, 0/18/36) vertical
    /// segment row (the same column the back-rope draw reads at X 90).
    #[test]
    fn w4_g82_a_rope_column_merges_up_and_down() {
        let w = world_with(&[(10, 9, 213), (10, 10, 213), (10, 11, 213)]);
        // Slots as the generic pass sees them: same-kind neighbours already
        // merged to `num` by the same-type fold — the arm's `!= num` guards
        // make those writes no-ops, exactly like the C#.
        let r = rope_frame_arm(&w, 10, 10, 213, 213, 213, -1, -1);
        assert_eq!((r.up, r.down, r.left, r.right), (213, 213, -1, -1));
        assert!(!r.reframe_up && !r.reframe_down);
        // A rope over a DIFFERENT rope kind (silk over vine): the IsRope
        // probes (`:83407`/`:83411`) still merge — the column is contiguous.
        let w = world_with(&[(10, 9, 365), (10, 10, 213), (10, 11, 353)]);
        let r = rope_frame_arm(&w, 10, 10, 213, 365, 353, -1, -1);
        assert_eq!((r.up, r.down), (213, 213));
    }

    /// The mystic snake rope 504 skips the upward IsRope merge, the
    /// solid-above merge AND the side merges (`num != 504` on `:83407`,
    /// `:83415`, `:83423`) — but keeps the downward merge (`:83411` has no
    /// 504 guard).
    #[test]
    fn w4_g82_the_mystic_snake_rope_never_merges_up_or_sideways() {
        let w = world_with(&[
            (10, 9, 504),
            (10, 10, 504),
            (10, 11, 504),
            (9, 10, 1),
            (11, 10, 1),
        ]);
        let r = rope_frame_arm(&w, 10, 10, 504, 504, 504, 1, 1);
        assert_eq!((r.up, r.down, r.left, r.right), (504, 504, 1, 1));
        // With a rope above but slots NOT pre-merged, up stays unmerged.
        let r = rope_frame_arm(&w, 10, 10, 504, 213, 213, 1, 1);
        assert_eq!(r.up, 213, "the :83407 504 guard");
        assert_eq!(r.down, 504, "the :83411 merge has no 504 guard");
        assert_eq!((r.left, r.right), (1, 1), "the :83423 504 guard");
    }

    /// The Dead Cells display jar 698 anchors a rope's bottom end even
    /// though it is not a rope and not solid (`down == 698`, `:83411`).
    #[test]
    fn w4_g82_the_display_jar_anchors_the_bottom() {
        let w = world_with(&[(10, 10, 213), (10, 11, 698)]);
        let r = rope_frame_arm(&w, 10, 10, 213, -1, 698, -1, -1);
        assert_eq!(r.down, 213);
        assert!(!r.reframe_down);
        // Any other non-rope non-solid neighbour does NOT anchor.
        let w = world_with(&[(10, 10, 213), (10, 11, 4)]);
        let r = rope_frame_arm(&w, 10, 10, 213, -1, 4, -1, -1);
        assert_eq!(r.down, 4);
    }

    /// A full block above anchors the top (`tileSolid && !tileSolidTop`,
    /// `:83415`); a platform above does NOT (solid-top excluded) — but ANY
    /// solid below anchors the bottom (`:83419`, solid-top included).
    #[test]
    fn w4_g82_solid_anchors_top_full_bottom_any() {
        let w = world_with(&[(10, 9, 1), (10, 10, 213), (10, 11, 19)]);
        assert!(td::TILE_SOLID.has(1) && !td::TILE_SOLID_TOP.has(1));
        assert!(td::TILE_SOLID.has(19) && td::TILE_SOLID_TOP.has(19));
        let r = rope_frame_arm(&w, 10, 10, 213, 1, 19, -1, -1);
        assert_eq!((r.up, r.down), (213, 213));
        // The platform ABOVE stays unmerged (the !solidTop guard).
        let w = world_with(&[(10, 9, 19), (10, 10, 213)]);
        let r = rope_frame_arm(&w, 10, 10, 213, 19, -1, -1, -1);
        assert_eq!(r.up, 19);
        assert!(r.reframe_down, "down ended -1 (:83438)");
    }

    /// The side merges fire only when the top did NOT merge (`up != num`,
    /// `:83423`): a rope hanging beside a wall with open air above draws
    /// the side-attached sprite; a rope in a column never does.
    #[test]
    fn w4_g82_sides_merge_only_when_the_top_is_open() {
        let w = world_with(&[(10, 10, 213), (9, 10, 1), (11, 10, 1)]);
        let r = rope_frame_arm(&w, 10, 10, 213, -1, -1, 1, 1);
        assert_eq!((r.left, r.right), (213, 213));
        assert!(r.reframe_up && r.reframe_down);
        // With the top merged the sides stay as they were.
        let w = world_with(&[(10, 9, 1), (10, 10, 213), (9, 10, 1), (11, 10, 1)]);
        let r = rope_frame_arm(&w, 10, 10, 213, 1, -1, 1, 1);
        assert_eq!(r.up, 213);
        assert_eq!((r.left, r.right), (1, 1), "the :83423 up != num gate");
    }

    /// The IsRope probes see through platforms: a platform with rope on
    /// both ends is a rope end (`WorldGen.cs:70855-70864`), so the column
    /// merge continues through it.
    #[test]
    fn w4_g82_the_probes_see_through_anchored_platforms() {
        let w = world_with(&[
            (10, 8, 213),
            (10, 9, 19),
            (10, 10, 213),
            (10, 11, 19),
            (10, 12, 213),
        ]);
        // The platform at y-1 has rope above (y-2) and below (y) — IsRope
        // true; the arm merges up through it.
        let r = rope_frame_arm(&w, 10, 10, 213, 19, 19, -1, -1);
        assert_eq!((r.up, r.down), (213, 213));
        // A platform with NO rope below is not a rope end — but it is
        // solid, so the bottom still anchors via :83419.
        let w = world_with(&[(10, 8, 213), (10, 9, 19), (10, 10, 213), (10, 11, 19)]);
        let r = rope_frame_arm(&w, 10, 10, 213, 19, 19, -1, -1);
        assert_eq!(r.up, 213, "the platform above is a rope end");
        assert_eq!(r.down, 213, "the solid-bottom anchor, not IsRope");
    }

    #[test]
    fn hook_link_quad_scales_by_zoom_and_rotates_about_the_link_centre() {
        // Main.cs:29969: origin = sheet * 0.5, scale 1 under the world zoom.
        let (tl, sz) = hook_link_quad([100.0, 50.0], [14.0, 14.0], 2.0, 0.0);
        assert_eq!(sz, [28.0, 28.0]);
        assert!((tl[0] - 86.0).abs() < 1e-4 && (tl[1] - 36.0).abs() < 1e-4);
        // Any rotation keeps the quad centre on p: centre = tl + R(rot)*(sz/2).
        let rot = 0.7f32;
        let (tl, sz) = hook_link_quad([100.0, 50.0], [14.0, 14.0], 1.5, rot);
        let (sr, cr) = rot.sin_cos();
        let half = [sz[0] * 0.5, sz[1] * 0.5];
        let cx = tl[0] + (half[0] * cr - half[1] * sr);
        let cy = tl[1] + (half[0] * sr + half[1] * cr);
        assert!((cx - 100.0).abs() < 1e-4 && (cy - 50.0).abs() < 1e-4);
        assert_eq!(sz, [21.0, 21.0]);
    }

    #[test]
    fn the_dispatch_gate_matches_the_two_call_sites() {
        // TileDrawing.cs:1531 (380 || Platforms) and :3824 (314, unconditional).
        for kind in [19u16, 380, 314, 427, 435, 436, 437, 438, 439] {
            assert!(wants_back_rope(kind), "kind {kind}");
        }
        // Rope tiles draw their own segments through DrawSingleTile — the
        // back-rope dispatch never fires for them; nor for plain blocks.
        for kind in [1u16, 213, 214, 353, 365, 366, 504] {
            assert!(!wants_back_rope(kind), "kind {kind}");
        }
    }

    /// A05 C0460 — `Main.cs:29499-29530`: the Amber Hook 753 draws every
    /// chain link (no first-link skip flag); only 865 (`flag14`) and 935
    /// (`flag16`) skip.
    #[test]
    fn a5_c0460_amber_hook_753_draws_the_first_link() {
        assert!(!hook_chain_skips_first(753), "753 draws every link");
        assert!(hook_chain_skips_first(865), "865 skips the first link");
        assert!(hook_chain_skips_first(935), "935 skips the first link");
        // The draw table routes the skip flag through the helper.
        let src = include_str!("ropes.rs");
        assert!(
            src.contains("753 => (\"Extra_95\".to_string(), None, 0.0, 25.0, hook_chain_skips_first(753)"),
            "the 753 arm must use the no-skip helper"
        );
    }

    /// A09-0162 — the `Main.DrawProj` hook-chain table (`Main.cs:29103-29971`):
    /// per-type primary sheets before the generic `aiStyle == 7` `Chain`
    /// fallback, and every primary sheet packed in `STATIC_SHEET_NAMES`.
    #[test]
    fn a09_0162_hook_chain_sheet_table_matches_drawproj_arms() {
        for (kind, want) in [
            (32u16, "Chain5"),
            (73, "Chain8"),
            (74, "Chain9"),
            (165, "Chain15"),
            (186, "Chain17"),
            (256, "Chain20"),
            (315, "Chain28"),
            (322, "Chain29"),
            (331, "Chain30"),
            (332, "Chain31"),
            (372, "Chain33"),
            (383, "Chain34"),
            (396, "Chain35"),
            (403, "Chain36"),
            (404, "Chain37"),
            (1058, "Chain37"),
            (446, "Extra_3"),
            (652, "Chains_16"),
            (753, "Extra_95"),
            (865, "Extra_154"),
            (935, "Extra_208"),
            (13, "Chain"),
            (85, "Chain"),
        ] {
            assert_eq!(hook_chain_primary(kind), want, "kind {kind}");
        }
        for kind in 230u16..=235 {
            assert_eq!(hook_chain_primary(kind), format!("GemChain_{}", kind - 229));
        }
        for kind in 486u16..=489 {
            assert_eq!(hook_chain_primary(kind), format!("Chains_{}", kind - 486));
        }
        for kind in 646u16..=649 {
            assert_eq!(hook_chain_primary(kind), format!("Chains_{}", kind - 646 + 8));
        }
        let static_names: &[&str] = crate::assets::STATIC_SHEET_NAMES;
        for kind in [
            32u16, 73, 74, 165, 186, 230, 231, 232, 233, 234, 235, 256, 315, 322, 331, 332,
            372, 383, 396, 403, 404, 1058, 446, 486, 487, 488, 489, 646, 647, 648, 649, 652,
            753, 865, 935, 13,
        ] {
            let name = hook_chain_primary(kind);
            assert!(
                static_names.contains(&name.as_str()),
                "unpacked chain sheet {name}"
            );
        }
        // Chain32 (the 332 overlay) and the Lunar glow overlays Chains_12..15
        // are packed too.
        for name in ["Chain32", "Chains_12", "Chains_13", "Chains_14", "Chains_15"] {
            assert!(static_names.contains(&name), "unpacked overlay {name}");
        }
    }

    /// C0945 — `Main.cs:29608-29631`: the Skeletron Hand 256 chain aims
    /// its first step from `MountedCenter` and re-targets the owner's body
    /// centre afterwards; every other uniform rope-walk arm follows
    /// `mounted_center` throughout.
    #[test]
    fn a5_c0945_skeletron_hand_targets_mounted_center_then_body_center() {
        let mounted = Vec2::new(100.0, 50.0);
        let body = Vec2::new(90.0, 80.0);
        assert_eq!(hook_uniform_targets(256, mounted, body), (mounted, body));
        for kind in [32u16, 73, 74, 165, 230, 231, 315, 322, 331, 753, 865, 935, 13] {
            assert_eq!(
                hook_uniform_targets(kind, mounted, body),
                (mounted, mounted),
                "kind {kind} keeps the single mounted_center target"
            );
        }
        // Source pin: the 256 table row uses mounted_center for the initial
        // aim and the loop follows `follow` (which is player_center for 256).
        let src = include_str!("ropes.rs");
        assert!(src.contains(
            "256 => (\"Chain20\".to_string(), None, 26.0, 26.0, false, 0.785, mounted_center, 0.0)"
        ));
        assert!(src.contains("dx = follow.x - v.x;"));
        assert!(src.contains("dy = follow.y - v.y;"));
    }
}
