//! `LiquidRenderer.DrawNormalLiquids`: the prepared-record liquid passes (the
//! opaque background layer and the translucent foreground layer) plus the
//! liquid mask drawn behind blocks standing in water (`DrawTile_LiquidBehindTile`).
use crate::assets;
use crate::render::tiles::{bilerp_corners, sub_uv_frac};
use tr_core::lighting::{LightMap, LightStyle};
use tr_core::tiledata as td;
use tr_core::{TILE_PX, World};
use tr_render::SpriteRenderer;

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum LiquidPass {
    /// `isBackgroundDraw = true`: opaque, drawn before walls and tiles.
    Background,
    /// `isBackgroundDraw = false`: `DEFAULT_OPACITY`, drawn over entities.
    Foreground,
}

/// `Main.IsLiquidStyleWater` (`Main.cs:59065-59072`): styles 1 (lava), 11 (honey) and
/// 14 (shimmer) are outside the `liquidAlpha` cross-fade ramp.
pub(crate) fn is_liquid_style_water(style: usize) -> bool {
    style != 1 && style != 11 && style != 14
}

/// The C# `num10` assignment of `DrawTile_LiquidBehindTile`'s per-neighbour
/// switches (`TileDrawing.cs:3908-4043`): water sets only `flag6`, so it
/// returns `None` (the style then falls back to `Main.waterStyle`); lava,
/// honey and shimmer return their texture index.
fn behind_tex_for(kind: tr_core::tile::LiquidKind) -> Option<usize> {
    match kind {
        tr_core::tile::LiquidKind::Water => None,
        tr_core::tile::LiquidKind::Lava => Some(1),
        tr_core::tile::LiquidKind::Honey => Some(11),
        tr_core::tile::LiquidKind::Shimmer => Some(14),
    }
}

/// `Main.DrawWaters`' pass sequence (`Main.cs:59107-59115` plus the `DrawLiquid`
/// tail at `Main.cs:59138-59142`): every non-current water style with a
/// non-zero `liquidAlpha` draws its water cells first (`waterOnly: true`, the
/// background pass at alpha 1), then the current style draws everything, then
/// the shimmer pass runs because `waterOnly` is false.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_waters(
    r: &mut SpriteRenderer,
    world: &World,
    lookups: &assets::Lookups,
    atlas: Option<&tr_render::Atlas>,
    light: &LightMap,
    style: &LightStyle,
    anim_time: f32,
    // `LiquidRenderer.Update`'s two integer frames (`_animationFrame`,
    // `_waterfallAnimationFrame` — the wind-driven clock,
    // `LiquidRenderer.cs:840-841`), ticked by the app frame head.
    liquid_frames: (i32, i32),
    draws: &[tr_core::liquid_draw::LiquidDraw],
    pass: LiquidPass,
    water_style: usize,
    liquid_alpha: &[f32; 15],
    // `Main.player[Main.myPlayer].lavaOpacity` (`LiquidRenderer.cs:659-661`):
    // the submerged-lava fade.
    lava_opacity: f32,
    // `Main.timeForVisualEffects` (`Main.cs:1280`, `:17437-17439`): the exact
    // per-Update integer tick counter (`App::time_for_visuals`), not the f32
    // `anim_time * 60` product (which drifts; c20084).
    time_for_visuals: f64,
    // `Main.instance.waterfallManager` for the behind-mask spout refusal
    // (`TileDrawing.cs:3890`).
    waterfall: &tr_core::waterfall::WaterfallManager,
    // `DrawLiquidBehindTiles`'s screen draw area (`TileDrawing.cs:449-468`);
    // `Some` for the background pass.
    behind_area: Option<&crate::render::tile_pass::ScreenDrawArea>,
) -> u32 {
    // `Main.DrawWaters` (`Main.cs:59076-59079`): `DebugOptions.hideWater`
    // returns before any liquid pass runs (foreground, background AND the
    // shimmer pass); the `/hidewater` toggle owns the static.
    if crate::debug_options::hide_water() {
        return 0;
    }
    let mut quads = 0;
    // `if (bg) { TilesRenderer.DrawLiquidBehindTiles(waterStyle); }`
    // (`Main.cs:59134-59137`): the background pass runs the behind-tiles cell
    // walk (`TileDrawing.cs:449-468`, `solidLayer: false`, `:462`) BEFORE each
    // `DrawNormalLiquids` call, with that call's style as the `waterStyleOverride`
    // (`:4048-4051` — the port's existing `water_style` argument of
    // `draw_tile_liquid_behind` is that override, `tex_style.unwrap_or`).
    let behind_cells: Option<Vec<(i32, i32)>> = if pass == LiquidPass::Background {
        behind_area.map(|area| {
            let mapped = crate::render::tile_draw_pass::ScreenDrawArea {
                draw_offset: area.draw_offset,
                first_x: area.first_tile_x,
                last_x: area.last_tile_x,
                first_y: area.first_tile_y,
                last_y: area.last_tile_y,
                needs_framing: area.needs_framing,
                needs_refresh: area.needs_refresh,
            };
            crate::render::tile_draw_pass::draw_liquid_behind_tiles_cells(world, &mapped)
        })
    } else {
        None
    };
    let mut fading = false;
    for j in 0..15 {
        if !is_liquid_style_water(j) || liquid_alpha[j] <= 0.0 || j == water_style {
            continue;
        }
        // `isBackground ? 1f : Main.liquidAlpha[j]` (`Main.cs:59111`).
        let alpha = if pass == LiquidPass::Background {
            1.0
        } else {
            liquid_alpha[j]
        };
        if let Some(cells) = &behind_cells {
            quads += draw_behind_tiles_cells(
                r, world, lookups, light, style, anim_time, time_for_visuals, cells, j,
                waterfall, liquid_alpha, lava_opacity,
            );
        }
        quads += draw_liquids(
            r, lookups, light, style, anim_time, liquid_frames, draws, pass, j, alpha, true,
            lava_opacity,
        );
        fading = true;
    }
    // `this.DrawLiquid(isBackground, Main.waterStyle, flag ? liquidAlpha[style] : 1f)`.
    let alpha = if fading { liquid_alpha[water_style] } else { 1.0 };
    if let Some(cells) = &behind_cells {
        quads += draw_behind_tiles_cells(
            r, world, lookups, light, style, anim_time, time_for_visuals, cells, water_style,
            waterfall, liquid_alpha, lava_opacity,
        );
    }
    quads += draw_liquids(
        r,
        lookups,
        light,
        style,
        anim_time,
        liquid_frames,
        draws,
        pass,
        water_style,
        alpha,
        false,
        lava_opacity,
    );
    // `if (!waterOnly) { LiquidRenderer.Instance.DrawShimmer(...); }`.
    quads += draw_shimmer(r, lookups, time_for_visuals, liquid_frames.0, draws, pass);
    // `Main.DrawTileInWater` (the submerged lily-pad redraw) is issued through
    // `Main.spriteBatch`, which the C# flushes AFTER the liquid `tileBatch`
    // (`LiquidRenderer.cs:672`, `:715`): every pad must be pushed after ALL of
    // this pass's water/shimmer quads, never before its own record's quad.
    // The C# repeats the draw once per style call (the `liquidAlpha`
    // cross-fade loop); the pad is opaque and identical, so one push per
    // visible cell is pixel-equal. Tint is `Lighting.GetColor(x, y)`
    // (`Main.cs:59159`) through the port's mode-shader stand-in
    // `style.shade` (the shroom-cap convention); `draw_offset` is
    // Vec2::ZERO in the port's world-pixel quads.
    if let Some(a) = atlas {
        for d in draws {
            if !d.visible || d.src_w <= 0 || d.src_h <= 0 {
                continue;
            }
            // `Main.cs:59147`: only an ACTIVE type-518 cell redraws, and the
            // C# tests that gate BEFORE `Lighting.GetColor` (`:59159`). Skip
            // every other liquid record before paying `light.get` /
            // `style.shade` (C0938).
            let is_pad = world
                .tile(d.x, d.y)
                .is_some_and(|t| t.active() && t.kind == 518);
            if !is_pad {
                continue;
            }
            quads += draw_tile_in_water(
                r,
                world,
                lookups,
                a,
                style.shade(light.get(d.x, d.y), d.x, d.y, anim_time),
                [0.0, 0.0],
                d.x,
                d.y,
            );
        }
    }
    quads
}

/// `LiquidRenderer.DrawNormalLiquids`: emit one pass of the prepared liquid records.
///
/// `water_style`/`global_alpha` are the pass's biome sheet and its
/// `liquidAlpha` entry: type-0 (water) cells take the pass's sheet and alpha,
/// non-water styles are skipped entirely while `water_only` is set (the
/// non-current passes of `Main.cs:59107-59114`), and shimmer cells never draw
/// here — `LiquidRenderer` moves them into its shimmer cache and
/// [`draw_shimmer`] renders them.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_liquids(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    light: &LightMap,
    style: &LightStyle,
    anim_time: f32,
    liquid_frames: (i32, i32),
    draws: &[tr_core::liquid_draw::LiquidDraw],
    pass: LiquidPass,
    water_style: usize,
    global_alpha: f32,
    water_only: bool,
    lava_opacity: f32,
) -> u32 {
    // `LiquidRenderer.Update` (`LiquidRenderer.cs:826-843`): body/edge rows
    // advance with the WIND-driven `_animationFrame`, interior rows with the
    // wind-independent `_waterfallAnimationFrame` — both ticked by the app
    // frame head (`LiquidAnimClock`), not derived from `anim_time`.
    let (anim_frame, waterfall_frame) = liquid_frames;
    // A07-0206 / `LiquidRenderer.cs:626,636,679`: `DrawNormalLiquids` is its
    // own `TileBatch` pass (`Restart()` at the head, `End()` at the tail) and
    // arms `SetLayer(0u, 0)` before every visible cell. Layered sorting then
    // orders the pass's quads by `SortKey = (0 << 16) | textureOrdinal`
    // (`TileBatch.cs:49`), the sheet's first-use ordinal within this pass —
    // not the row-major cell order. `begin_tile_batch` scopes the C# guard to
    // this pass; `end_tile_batch` bumps the epoch so the pass stays after the
    // preceding one in the fused range.
    r.begin_tile_batch();
    let mut quads = 0;
    for d in draws {
        if !d.visible || d.src_w <= 0 || d.src_h <= 0 {
            continue;
        }
        // `if (ptr2->IsVisible && (!waterOnly || ptr2->Type == 0))` — and the
        // type-3 cells live in the shimmer cache (`LiquidRenderer.cs:592-612`).
        if d.liquid_type == 3 || (water_only && d.liquid_type != 0) {
            continue;
        }
        r.set_tile_layer(0, 0);
        // `DEFAULT_OPACITY`: water 0.6, lava/honey 0.95.
        let (tex, default_opacity) = match d.liquid_type {
            1 => (1, 0.95),
            2 => (11, 0.95),
            _ => (water_style, 0.60),
        };
        // `Main.DrawTileInWater(drawOffset, i, j)` is the submerged pad redraw
        // (`LiquidRenderer.cs:672`). It is emitted by [`draw_waters`] after the
        // whole pass, because the C# writes it to `Main.spriteBatch`, which
        // flushes after the liquid `tileBatch` (W4-g12 render-sweep-2: the
        // earlier "only caller is retro oldDrawWater" reading was wrong, this
        // LIVE record path calls it too).
        let corners = light.corner4(d.x, d.y);
        // `DrawNormalLiquids`: surface tiles snap to the still frame at y=1280,
        // everything else advances inside its 80 px block.
        let src_y = if d.is_surface {
            1280
        } else if d.src_x == 16 {
            d.src_y + waterfall_frame * 80
        } else {
            d.src_y + anim_frame * 80
        };
        let Some(uv) = lookups.liquid_uv(tex, d.src_x, src_y, d.src_w as u32, d.src_h as u32)
        else {
            continue;
        };
        let mut alpha = if pass == LiquidPass::Background {
            d.opacity
        } else {
            d.opacity * default_opacity
        };
        // `case 0: num *= globalAlpha` (`LiquidRenderer.cs:655-658`) and
        // `case 1: num *= player.lavaOpacity` (`:659-661`). Honey (`case 2`)
        // takes no extra factor.
        if d.liquid_type == 0 {
            alpha *= global_alpha;
        } else if d.liquid_type == 1 {
            alpha *= lava_opacity;
        }
        let alpha = alpha.min(1.0);
        // `Lighting.GetCornerColors` interpolates between the four corners on the
        // GPU. The instance format carries one tint, so split the visible rect
        // into a 3x3 grid and evaluate the bilinear corner colour per cell.
        let xs = [0, d.src_w / 3, d.src_w * 2 / 3, d.src_w];
        let ys = [0, d.src_h / 3, d.src_h * 2 / 3, d.src_h];
        for i in 0..3 {
            for j in 0..3 {
                let cw = xs[i + 1] - xs[i];
                let ch = ys[j + 1] - ys[j];
                if cw <= 0 || ch <= 0 {
                    continue;
                }
                let u = (xs[i] + xs[i + 1]) as f32 * 0.5 / d.src_w as f32;
                let v = (ys[j] + ys[j + 1]) as f32 * 0.5 / d.src_h as f32;
                let col = bilerp_corners(corners, u, v);
                let tint = style.shade(col, d.x, d.y, anim_time);
                // `vertices.*Color *= num` (`LiquidRenderer.cs:668-671`) scales
                // all four channels through XNA's byte truncation (`c20083`).
                r.push_sprite(
                    [
                        d.x as f32 * TILE_PX + d.offset_x + xs[i] as f32,
                        d.y as f32 * TILE_PX + d.offset_y + ys[j] as f32,
                    ],
                    [cw as f32, ch as f32],
                    sub_uv_frac(
                        uv,
                        xs[i] as f32,
                        ys[j] as f32,
                        cw as f32,
                        ch as f32,
                        d.src_w as f32,
                        d.src_h as f32,
                    ),
                    liquid_vertex_color(tint, alpha),
                );
                quads += 1;
            }
        }
    }
    r.end_tile_batch();
    quads
}

/// `LiquidRenderer.DrawShimmer` (`LiquidRenderer.cs:683-731`): shimmer liquid
/// does not take the normal path at all — every type-3 cell draws here, twice.
/// The base quad is self-luminous: its corner colours are white × opacity ×
/// `GetShimmerBaseColor` (the golden↔pale wave), *not* the light map — that is
/// why shimmer glows in dark caves. The sparkle overlay quad
/// (`SetShimmerVertexColors_Sparkle`, `LiquidRenderer.cs:733-744`) adds the
/// rainbow `GetShimmerGlitterColor` per corner.
///
/// The original tile batch is premultiplied and the glitter colour carries
/// alpha 0 (`LiquidRenderer.cs:770`), i.e. the sparkle is a pure additive
/// term: under the port's premultiplied `One, OneMinusSrcAlpha` pipeline a
/// zero-alpha quad contributes exactly `tex * rgb` and leaves the backdrop
/// untouched, so the sparkle pushes the raw glitter rgb with alpha 0
/// (`a16-lq1-2`).
///
/// `Main.DrawTileInWater` (the tile-518 submerged redraw) covers every
/// visible shimmer cell too (`LiquidRenderer.cs:715`); it is emitted by
/// [`draw_waters`] after the whole pass, because the C# writes the pad to
/// `Main.spriteBatch`, which flushes after the liquid `tileBatch` (W4-g12
/// render-sweep-2: the earlier "only caller is the retro `oldDrawWater` pass"
/// reading was wrong — the LIVE record path calls it too, `:672` in
/// `DrawNormalLiquids`, `:715` here). The retro sprite pass
/// (`Main.cs:59163`) stays unported; g13 owns its dust feeds.
pub(crate) fn draw_shimmer(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    time_for_visuals: f64,
    anim_frame: i32,
    draws: &[tr_core::liquid_draw::LiquidDraw],
    pass: LiquidPass,
) -> u32 {
    // `Main.timeForVisualEffects` is a DOUBLE tick counter (`Main.cs:1280`,
    // `++` then wrap at 216000, `Main.cs:17437-17439`), passed in exactly as
    // `App::time_for_visuals` instead of the drifting f32 `anim_time * 60`
    // product (`c20084`).
    let tve = (time_for_visuals % 216000.0) as f32;
    // A07-0206 / `LiquidRenderer.cs:686,697,729`: `DrawShimmer` is its own
    // `TileBatch` pass (`Restart()` / `SetLayer(0u, 0)` per visible cell /
    // `End()`), same layer-0 texture-ordinal sort as [`draw_liquids`].
    r.begin_tile_batch();
    let mut quads = 0;
    for d in draws {
        if !d.visible || d.liquid_type != 3 || d.src_w <= 0 || d.src_h <= 0 {
            continue;
        }
        r.set_tile_layer(0, 0);
        // `Main.DrawTileInWater(drawOffset, num3, num4)` is the submerged pad
        // redraw (`LiquidRenderer.cs:715`; the cell coords are the record's,
        // `:711-712`). It is emitted by [`draw_waters`] after the whole pass,
        // because the C# writes it to `Main.spriteBatch`, which flushes after
        // the liquid `tileBatch`.
        // `val = Math.Min(1f, Opacity * (isBackgroundDraw ? 1f : 0.75f))`
        // (`LiquidRenderer.cs:708-710`).
        let val = shimmer_base_val(d.opacity, pass == LiquidPass::Background);
        let src_y = if d.is_surface { 1280 } else { d.src_y + anim_frame * 80 };
        let Some(uv) = lookups.liquid_uv(14, d.src_x, src_y, d.src_w as u32, d.src_h as u32)
        else {
            continue;
        };
        // `SetShimmerVertexColors`: white × opacity, then × `GetShimmerBaseColor`
        // per corner — TL, TR, BL, BR — each Color stage byte-truncated (`c20092`).
        let mut alpha_q = val;
        let corners: [[f32; 3]; 4] = [
            [d.x, d.y],
            [d.x + 1, d.y],
            [d.x, d.y + 1],
            [d.x + 1, d.y + 1],
        ]
        .map(|[cx, cy]| {
            let b = tr_core::tile_light::shimmer_base_color(cx, cy, tve);
            let q = shimmer_base_corner_byte(b, val);
            alpha_q = q[3] as f32 / 255.0;
            [q[0] as f32 / 255.0, q[1] as f32 / 255.0, q[2] as f32 / 255.0]
        });
        quads += push_split(r, uv, d, &corners, alpha_q);

        // The sparkle overlay: skipped for surface rows whose base source sits
        // on the `X == 16, Y % 80 == 48` frame unless the cell passes the
        // `(x + y) % 2` coin (`LiquidRenderer.cs:718-719`).
        let flag = d.src_x != 16 || d.src_y % 80 != 48;
        if !flag && (d.x + d.y) % 2 != 0 {
            continue;
        }
        let frame = shimmer_frame(d.x, d.y, flag, tve);
        let Some(suv) =
            lookups.liquid_uv(14, d.src_x + 48, d.src_y + 80 * frame, d.src_w as u32, d.src_h as u32)
        else {
            continue;
        };
        // `SetShimmerVertexColors_Sparkle` (`LiquidRenderer.cs:733-744`)
        // multiplies the glitter colour by the RAW `ptr2->Opacity` (:723),
        // NOT the base quad's clamped foreground `val` — the old port dimmed
        // the sparkle by the extra 0.75 (W4-g76).
        let glitter: [[f32; 3]; 4] = [[d.x, d.y], [d.x + 1, d.y], [d.x, d.y + 1], [d.x + 1, d.y + 1]]
            .map(|[cx, cy]| shimmer_glitter_corner(flag, cx, cy, tve, d.opacity));
        // Additive term: the raw glitter rgb with a zero quad alpha
        // (`LiquidRenderer.cs:770` — `color.A = 0`; `a16-lq1-2`).
        quads += push_split(r, suv, d, &glitter, 0.0);
    }
    r.end_tile_batch();
    quads
}

/// The premultiplied vertex colour [`draw_tile_liquid_behind`]'s
/// `DrawPartialLiquid` pass emits: RGB = `tint * a` (`a16-lq1-1`), A = `a`.
fn pass_vertex_color(tint: [f32; 3], a: f32) -> [f32; 4] {
    [
        tint[0].min(1.0) * a,
        tint[1].min(1.0) * a,
        tint[2].min(1.0) * a,
        a,
    ]
}

/// XNA `new Color(Vector4)`: clamp each channel to `[0, 1]`, multiply by 255
/// and truncate to a byte.
fn color_from_vector4(v: [f32; 4]) -> [u8; 4] {
    let q = |x: f32| (x.clamp(0.0, 1.0) * 255.0) as u8;
    [q(v[0]), q(v[1]), q(v[2]), q(v[3])]
}

/// XNA `Color.ToVector4`: each byte over 255.
fn color_to_vector4(c: [u8; 4]) -> [f32; 4] {
    [
        c[0] as f32 / 255.0,
        c[1] as f32 / 255.0,
        c[2] as f32 / 255.0,
        c[3] as f32 / 255.0,
    ]
}

/// XNA `Color operator*(Color, float)`: `(int)(channel * scale)` truncation
/// per channel (the same rule as `special_tiles::xna_scale_color`).
fn color_scale(c: [u8; 4], scale: f32) -> [u8; 4] {
    crate::render::special_tiles::xna_scale_color(c, scale)
}

/// Truncate a premultiplied f32 vertex colour to XNA Color bytes (`byte / 255`
/// back in the pipeline's float space) — the final `Color * num` truncation.
fn quantize_vertex(c: [f32; 4]) -> [f32; 4] {
    let q = |x: f32| (x.clamp(0.0, 1.0) * 255.0) as u8 as f32 / 255.0;
    [q(c[0]), q(c[1]), q(c[2]), q(c[3])]
}

/// `DrawNormalLiquids`'s vertex colour (`LiquidRenderer.cs:667-671`):
/// `Lighting.GetCornerColors` yields Color bytes and `vertices.*Color *= num`
/// truncates every scaled channel to a byte (`XNA Color * float`, `c20083`).
fn liquid_vertex_color(tint: [f32; 3], alpha: f32) -> [f32; 4] {
    let q = |x: f32| (x.clamp(0.0, 1.0) * 255.0) as u8;
    let c = color_scale([q(tint[0]), q(tint[1]), q(tint[2]), 255], alpha);
    color_to_vector4(c)
}

/// `SetShimmerVertexColors`'s per-corner colour (`LiquidRenderer.cs:746-760`):
/// `Color.White * opacity` truncates to a byte, then
/// `new Color(ToVector4() * GetShimmerBaseColor(x, y))` truncates again.
/// Returns the RGBA bytes; the alpha byte is shared by every corner.
fn shimmer_base_corner_byte(b: [f32; 3], val: f32) -> [u8; 4] {
    let white = color_scale([255, 255, 255, 255], val);
    let t = color_to_vector4(white);
    color_from_vector4([t[0] * b[0], t[1] * b[1], t[2] * b[2], t[3]])
}

/// `SetShimmerVertexColors` (`LiquidRenderer.cs:746-760`): the per-corner
/// `Color.White * val * GetShimmerBaseColor` bytes (TL, TR, BL, BR) and the
/// shared alpha byte (`Color.White * val`'s A) — both through the two XNA
/// Color byte truncations (`c20092`).
fn shimmer_vertex_corners(tx: i32, ty: i32, tve: f32, val: f32) -> ([[f32; 3]; 4], f32) {
    let mut alpha = val;
    let corners = [
        [tx, ty],
        [tx + 1, ty],
        [tx, ty + 1],
        [tx + 1, ty + 1],
    ]
    .map(|[cx, cy]| {
        let b = tr_core::tile_light::shimmer_base_color(cx, cy, tve);
        let q = shimmer_base_corner_byte(b, val);
        alpha = q[3] as f32 / 255.0;
        [q[0] as f32 / 255.0, q[1] as f32 / 255.0, q[2] as f32 / 255.0]
    });
    (corners, alpha)
}

/// One corner of `SetShimmerVertexColors_Sparkle` (`LiquidRenderer.cs:733-744`):
/// `GetShimmerGlitterColor(top, x, y) * opacity` — the rainbow hue
/// (`Main.hslToRgb`, Color bytes) times the wave/noise opacity through
/// `new Color(Vector4)` (a byte truncation, alpha forced to 0 at :770), then
/// `*= opacity` with the RAW record opacity truncating every channel again
/// (`:739-742`, `c20092`).
fn shimmer_glitter_corner(top: bool, x: i32, y: i32, tve: f32, opacity: f32) -> [f32; 3] {
    let o = glitter_opacity(top, x, y, tve);
    let g = tr_core::tile_light::hsl_to_rgb(shimmer_glitter_hue(x as f32, y as f32, tve), 1.0, 0.5);
    // `hsl_to_rgb` already returns byte / 255 values; recover the bytes.
    let gb = |v: f32| (v * 255.0).round() as u8;
    let c = color_from_vector4([
        gb(g[0]) as f32 / 255.0 * o,
        gb(g[1]) as f32 / 255.0 * o,
        gb(g[2]) as f32 / 255.0 * o,
        0.0,
    ]);
    let q = color_scale(c, opacity);
    [q[0] as f32 / 255.0, q[1] as f32 / 255.0, q[2] as f32 / 255.0]
}

/// `WorldGen.SolidTile(x, y)` (`WorldGen.cs:70872-70893`): `nactive` (active,
/// non-actuated), solid, non-solidTop, non-halfBrick, slopeless. Out-of-world
/// reads false (the C# try/catch; in-bounds tiles are never null in a loaded
/// world). Used by the submerged-redraw ceiling clamp and the behind-mask
/// geometry probes (`!WorldGen.SolidTile(...)` — the port's `solid_full`
/// helper omits `!inactive()` and must not be used here).
fn solid_tile_probe(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    t.active()
        && !t.inactive()
        && td::TILE_SOLID.has(t.kind)
        && !td::TILE_SOLID_TOP.has(t.kind)
        && !t.half_brick()
        && t.slope() == 0
}

/// `Main.cs:59151-59159`: the submerged lily-pad redraw's integer lift
/// (`liquid / 16 - 3`), solid-ceiling clamp (`WorldGen.SolidTile(x, y - 1) &&
/// num > 8`) and world anchor (`(x*16, y*16 - num)`, before `drawOffset`).
/// Shared by [`draw_tile_in_water`] and its witness, so the test drives the
/// production formula instead of a local copy.
fn submerged_pad_anchor(world: &World, x: i32, y: i32, liquid: u8) -> [f32; 2] {
    let mut num = liquid as i32 / 16 - 3;
    if solid_tile_probe(world, x, y - 1) && num > 8 {
        num = 8;
    }
    [x as f32 * TILE_PX, y as f32 * TILE_PX - num as f32]
}

/// `Main.DrawTileInWater` (`Main.cs:59145-59161`, W4-g12 doc-sweep): the
/// submerged LILY PAD (tile 518) redraw — the pad floats on the surface
/// instead of drowning under it. `num = tile.liquid / 16 - 3` (byte integer
/// divide), clamped to 8 under a solid ceiling (`WorldGen.SolidTile(x,
/// y - 1) && num > 8`); the sprite is the tile's own 16x16 frame at
/// `(x*16, y*16 - num) + drawOffset`, tinted `Lighting.GetColor(x, y)`,
/// no rotation/flip/scale. Painted tiles resolve the paint system's
/// recoloured sheet through `GetTileDrawTexture` (`TileDrawing.cs:1454-1478`,
/// `:1500-1511`); the port's shader recolours the plain sheet from the
/// instance paint channel (`tile.paint()`).
///
/// WIRED (W4-g12 render-sweep-2): the LIVE record path calls it per
/// visible liquid cell — [`draw_liquids`] (`LiquidRenderer.cs:672`) and
/// [`draw_shimmer`] (`:715`) — and pushes it AFTER that pass's water/shimmer
/// quads, because the C# writes it to `Main.spriteBatch`, which flushes
/// after the liquid `tileBatch`; the tile pass skips wet pads
/// (`TileDrawing.cs:880-883`, the tiles.rs twin), so this redraw is their
/// ONLY sprite. The retro `oldDrawWater` sprite pass (`Main.cs:59163`)
/// stays unported (g13 owns its dust feeds).
/// `draw_offset` is the C#'s `-screenPosition + offScreenRange` vector —
/// the port's world-pixel equivalent is `Vec2::ZERO` (the GPU transform
/// applies). The tint is `Lighting.GetColor(x, y)` (`Main.cs:59159`)
/// through the callers' `style.shade` mode-shader stand-in (the
/// shroom-cap convention — raw GetColor in Color/White, the mode ramp
/// in Trippy/Retro); `atlas` resolves the frame through
/// `Lookups::rect_uv`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_tile_in_water(
    r: &mut SpriteRenderer,
    world: &World,
    lookups: &assets::Lookups,
    atlas: &tr_render::Atlas,
    tint: [f32; 3],
    draw_offset: [f32; 2],
    x: i32,
    y: i32,
) -> u32 {
    // `:59147`: active AND type 518 — nothing else redraws.
    let Some(tile) = world.tile(x, y) else {
        return 0;
    };
    if !tile.active() || tile.kind != 518 {
        return 0;
    }
    // `:59157-59158`: the tile's own frame through `GetTileDrawTexture`
    // (`TileDrawing.cs:1454-1478`): a painted 518 has `tile.color() != 0`, so
    // the C# looks up the paint system's recoloured sheet (`:1500-1511`). The
    // port keeps the plain sheet's UV and lets the shader recolour from the
    // instance paint channel.
    let Some(tf) = lookups.rect_uv(
        atlas,
        518,
        tile.frame_x,
        tile.frame_y,
        16,
        16,
    ) else {
        return 0;
    };
    // `:59151-59156`: the integer lift + the solid-ceiling clamp; `:59159`:
    // the anchor is `(x*16, y*16 - num)`.
    let pos = submerged_pad_anchor(world, x, y, tile.liquid);
    r.push_sprite_paint(
        [pos[0] + draw_offset[0], pos[1] + draw_offset[1]],
        [16.0, 16.0],
        tf.uv,
        [tint[0], tint[1], tint[2], 1.0],
        0.0,
        tile.paint(),
    );
    1
}

/// Pushes one record's quad as the 3x3 bilinear split (the shared light-split
/// machinery of the normal pass) with the given per-corner colours.
#[allow(clippy::too_many_arguments)]
fn push_split(
    r: &mut SpriteRenderer,
    uv: [f32; 4],
    d: &tr_core::liquid_draw::LiquidDraw,
    corners: &[[f32; 3]; 4],
    alpha: f32,
) -> u32 {
    let xs = [0, d.src_w / 3, d.src_w * 2 / 3, d.src_w];
    let ys = [0, d.src_h / 3, d.src_h * 2 / 3, d.src_h];
    let mut quads = 0;
    for i in 0..3 {
        for j in 0..3 {
            let cw = xs[i + 1] - xs[i];
            let ch = ys[j + 1] - ys[j];
            if cw <= 0 || ch <= 0 {
                continue;
            }
            let u = (xs[i] + xs[i + 1]) as f32 * 0.5 / d.src_w as f32;
            let v = (ys[j] + ys[j + 1]) as f32 * 0.5 / d.src_h as f32;
            let tint = bilerp_corners(*corners, u, v);
            r.push_sprite(
                [
                    d.x as f32 * TILE_PX + d.offset_x + xs[i] as f32,
                    d.y as f32 * TILE_PX + d.offset_y + ys[j] as f32,
                ],
                [cw as f32, ch as f32],
                sub_uv_frac(
                    uv,
                    xs[i] as f32,
                    ys[j] as f32,
                    cw as f32,
                    ch as f32,
                    d.src_w as f32,
                    d.src_h as f32,
                ),
                [tint[0], tint[1], tint[2], alpha],
            );
            quads += 1;
        }
    }
    quads
}

/// `LiquidRenderer.GetShimmerFrame` (`LiquidRenderer.cs:792-802`): the sparkle
/// strip's frame for a cell, a 16-frame cycle along the same diagonal wave.
/// The phase `(wx + wy/6)/10` is computed in f32, then `timeForVisualEffects /
/// 360.0` is subtracted in DOUBLE (:796); the `!top` offset adds the f32 sum
/// `(wx + wy)` cast to double (:799). The old all-f32 phase drifted the frame
/// index at large tick counts (W4-g76, mirroring the W4-d66 palette split).
fn shimmer_frame(x: i32, y: i32, top: bool, tve: f32) -> i32 {
    let wx = x as f32 + 0.5;
    let wy = y as f32 + 0.5;
    let mut num = ((wx + wy / 6.0) / 10.0) as f64 - tve as f64 / 360.0;
    if !top {
        num += (wx + wy) as f64;
    }
    ((num as i32) % 16 + 16) % 16
}

/// `LiquidRenderer.GetShimmerGlitterOpacity` (`LiquidRenderer.cs:774-783`).
/// The inner sine is `Math.Sin((double)((float)SimpleWhiteNoise / 10f) +
/// timeForVisualEffects / 180.0)` (:781): the noise is narrowed to f32 and
/// divided by 10 in f32, THEN widened to double for the `+ tve/180` add and the
/// double sin. The old all-f32 add lost the `tve/180` term entirely once the
/// noise/10 magnitude exceeded the f32 ULP (the sparkle froze in time).
fn glitter_opacity(top: bool, x: i32, y: i32, tve: f32) -> f32 {
    if top {
        return 0.5;
    }
    let wave = shimmer_wave(x as f32, y as f32, tve);
    let noise = simple_white_noise(x as u32, y as u32) as f32 / 10.0;
    let inner = (noise as f64 + tve as f64 / 180.0).sin() as f32;
    remap(remap(wave, -0.5, 1.0, 0.0, 0.35) * inner, 0.0, 0.5, 0.0, 1.0)
}

/// `LiquidRenderer.GetShimmerWave` (`LiquidRenderer.cs:762-765`): the position
/// `(x + y/6)/10` is f32, the `timeForVisualEffects / 360.0` subtraction, the
/// `* 6.2831854820251465` and the sin are DOUBLE before the f32 narrowing
/// (W4-g76 — same split W4-d66 landed on the palette-side base colour).
fn shimmer_wave(x: f32, y: f32, tve: f32) -> f32 {
    let pos = (x + y / 6.0) / 10.0;
    ((pos as f64 - tve as f64 / 360.0) * 6.2831854820251465).sin() as f32
}

/// `LiquidRenderer.GetShimmerGlitterColor`'s hue (`LiquidRenderer.cs:769`):
/// `(float)(((double)(x + y/6f) + timeForVisualEffects / 30.0) / 6.0) % 1f` —
/// the `x + y/6` sum is f32, widened to double for `+ tve/30` and `/6`, narrowed
/// back to f32, and only THEN taken `% 1f` (the modulo is f32, not double).
fn shimmer_glitter_hue(x: f32, y: f32, tve: f32) -> f32 {
    let sum = x + y / 6.0;
    (((sum as f64 + tve as f64 / 30.0) / 6.0) as f32) % 1.0
}

/// `DrawShimmer`'s base-quad opacity (`LiquidRenderer.cs:708-710`):
/// `val = Math.Min(1f, Opacity * (isBackgroundDraw ? 1f : 0.75f))`. The sparkle
/// overlay (:715) instead multiplies by the RAW `Opacity`, not this clamped
/// `val` — see [`draw_shimmer`].
fn shimmer_base_val(opacity: f32, background: bool) -> f32 {
    (opacity * if background { 1.0 } else { 0.75 }).min(1.0)
}

/// `LiquidRenderer.SimpleWhiteNoise` (`LiquidRenderer.cs:785-790`).
fn simple_white_noise(x: u32, y: u32) -> u32 {
    let x = 36469u32.wrapping_mul(x & 0xFFFF).wrapping_add(x >> 16);
    let y = 18012u32.wrapping_mul(y & 0xFFFF).wrapping_add(y >> 16);
    x.wrapping_shl(16).wrapping_add(y)
}

/// `Utils.Remap(value, fromMin, fromMax, toMin, toMax)`.
fn remap(value: f32, from_min: f32, from_max: f32, to_min: f32, to_max: f32) -> f32 {
    let t = ((value - from_min) / (from_max - from_min)).clamp(0.0, 1.0);
    to_min + (to_max - to_min) * t
}

/// The WaterDistortion mask input (M1.4-BG-18 phase 4): one world-pixel rect per
/// visible liquid record, exactly the extent [`draw_liquids`]/[`draw_shimmer`]
/// emit (`tile * 16 + offset`, `src_w x src_h`). Vanilla renders the same liquid
/// layer into `Main.waterTarget` (`Main.cs:58980-58995`) and the distortion pass
/// reads its coverage; every liquid type counts (`RenderWater` draws water, lava,
/// honey and shimmer into the one target). `tr-render`'s `WaterMask` rasterises
/// the rects.
pub(crate) fn water_mask_rects(draws: &[tr_core::liquid_draw::LiquidDraw]) -> Vec<[f32; 4]> {
    draws
        .iter()
        .filter(|d| d.visible && d.src_w > 0 && d.src_h > 0)
        .map(|d| {
            [
                d.x as f32 * TILE_PX + d.offset_x,
                d.y as f32 * TILE_PX + d.offset_y,
                d.src_w as f32,
                d.src_h as f32,
            ]
        })
        .collect()
}

/// `TileDrawing.DrawTile_LiquidBehindTile`'s refusal gate
/// (`TileDrawing.cs:3890`): `!active() || inActive() || tileSolidTop[type]`
/// — plus the port's solidity bail (`!tileSolid[type]`) and the
/// `BlocksWaterDrawingBehindSelf && slope() == 0` arm. W4-g80: the
/// `tileCache.inActive()` term was MISSING — an actuated block stands in
/// liquid like air, so the behind-mask never draws for it (the C# refuses
/// before the neighbour-liquid scan). The C#'s half-brick +
/// `waterfallManager.CheckForWaterfall` clause is the other refusal arm: it
/// lives in [`liquid_behind_spout_refused`] (below) and is called from
/// `draw_tile_liquid_behind` before the neighbour-liquid scan (liquids.rs:882),
/// so it is ported, not a deviation. `DebugOptions.hideWater`
/// (`TileDrawing.cs:3890`) is the `debug_options::hide_water()` gate below;
/// `TR_NO_LIQBEHIND` is the port-only A/B pin.
fn liquid_behind_refused(tile: &tr_core::tile::Tile, blocks_behind: bool) -> bool {
    // `TileDrawing.cs:3890` verbatim terms the port carries.
    if !tile.active()
        || tile.inactive()
        || !td::TILE_SOLID.has(tile.kind)
        || td::TILE_SOLID_TOP.has(tile.kind)
    {
        return true;
    }
    blocks_behind && tile.slope() == 0
}

/// `WaterfallManager.DrawWaterfall(int waterfallType, ...)`'s type-25 arm
/// (`WaterfallManager.cs:971-987`): a shimmer FALL quad draws twice — the base
/// with `SetShimmerVertexColors` (`LiquidRenderer.cs:746-760`: white × opacity
/// × `GetShimmerBaseColor` per corner — the `GetCornerColors` result is
/// DISCARDED, so the fall is self-luminous like the liquid surface) and the
/// sparkle at `sourceRect.Y += 42` with `SetShimmerVertexColors_Sparkle(top:
/// true)` (`:733-744`): `GetShimmerGlitterColor` per corner × opacity, and
/// `top: true` pins the glitter opacity at 0.5 (`:776-779`). The glitter
/// colour carries alpha 0 (`LiquidRenderer.cs:770`), i.e. a pure additive
/// term: the sparkle pushes the raw rgb with a zero quad alpha (see
/// [`draw_shimmer`], `a16-lq1-2`). Distinct from the g76 liquid-
/// surface lane — the falls sample the wave at the walked CELL, not the
/// liquid record.
pub(crate) fn draw_shimmer_fall(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    time_for_visuals: f64,
    d: &tr_core::waterfall::WaterfallDraw,
) -> u32 {
    // `Main.timeForVisualEffects` — the same exact wrapped tick clock the
    // liquid shimmer pass reads (`c20084`), not the f32 `anim_time * 60`
    // product (which drifted at large tick counts).
    let tve = (time_for_visuals % 216000.0) as f32;
    let [x, y] = d.cell;
    let corners: [[i32; 2]; 4] = [[x, y], [x + 1, y], [x, y + 1], [x + 1, y + 1]];
    let Some(uv) = lookups.waterfall_uv(d.texture as usize, d.source) else {
        return 0;
    };
    // The base corners: `SetShimmerVertexColors` — `Color.White * opacity`,
    // then `new Color(ToVector4() * GetShimmerBaseColor)` (`c20092`).
    let mut alpha_q = d.opacity;
    let base: [[f32; 3]; 4] = corners.map(|[cx, cy]| {
        let b = tr_core::tile_light::shimmer_base_color(cx, cy, tve);
        let q = shimmer_base_corner_byte(b, d.opacity);
        alpha_q = q[3] as f32 / 255.0;
        [q[0] as f32 / 255.0, q[1] as f32 / 255.0, q[2] as f32 / 255.0]
    });
    let mut quads = push_waterfall_split(r, uv, d, &base, alpha_q);
    // The sparkle strip: `sourceRect.Y += 42` (`WaterfallManager.cs:979`).
    let mut spark_src = d.source;
    spark_src[1] += 42;
    let Some(suv) = lookups.waterfall_uv(d.texture as usize, spark_src) else {
        return quads;
    };
    // `SetShimmerVertexColors_Sparkle(top: true, cx, cy)` × opacity: the
    // glitter opacity is the flat 0.5 of the `top` arm, and the hue rides the
    // same diagonal as the liquid surface (`shimmer_glitter_corner`).
    let glitter: [[f32; 3]; 4] =
        corners.map(|[cx, cy]| shimmer_glitter_corner(true, cx, cy, tve, d.opacity));
    // The glitter colour carries alpha 0 (`LiquidRenderer.cs:770`): the raw
    // rgb with a zero quad alpha is the exact additive term under the
    // premultiplied `One, OneMinusSrcAlpha` pipeline (`a16-lq1-2`).
    quads += push_waterfall_split(r, suv, d, &glitter, 0.0);
    quads
}

/// [`push_split`] for a waterfall quad: the 3x3 bilinear split over the
/// walk's world-pixel `pos`/`source` instead of a liquid record. A flipped
/// quad mirrors the SOURCE columns (the tint stays on its destination
/// corner), matching `flip_uv` over the whole quad.
fn push_waterfall_split(
    r: &mut SpriteRenderer,
    uv: [f32; 4],
    d: &tr_core::waterfall::WaterfallDraw,
    corners: &[[f32; 3]; 4],
    alpha: f32,
) -> u32 {
    let (sw, sh) = (d.source[2] as f32, d.source[3] as f32);
    let xs = [0.0, sw / 3.0, sw * 2.0 / 3.0, sw];
    let ys = [0.0, sh / 3.0, sh * 2.0 / 3.0, sh];
    let mut quads = 0;
    for i in 0..3 {
        for j in 0..3 {
            let cw = xs[i + 1] - xs[i];
            let ch = ys[j + 1] - ys[j];
            if cw <= 0.0 || ch <= 0.0 {
                continue;
            }
            let u = (xs[i] + xs[i + 1]) * 0.5 / sw;
            let v = (ys[j] + ys[j + 1]) * 0.5 / sh;
            let tint = bilerp_corners(*corners, u, v);
            // The flipped quad samples the mirrored source column.
            let si = if d.flip { 2 - i } else { i };
            let mut sub = sub_uv_frac(uv, xs[si], ys[j], cw, ch, sw, sh);
            if d.flip {
                sub = [sub[2], sub[1], sub[0], sub[3]];
            }
            r.push_sprite(
                [d.pos[0] + xs[i], d.pos[1] + ys[j]],
                [cw, ch],
                sub,
                [tint[0], tint[1], tint[2], alpha],
            );
            quads += 1;
        }
    }
    quads
}

/// `TileDrawing.cs:3890`'s half-brick spout clause (W4-g75 retire-contract
/// `a3093a66f`, folded): `tileCache.halfBrick() && (num3 > 160 || num > 160)
/// && Main.instance.waterfallManager.CheckForWaterfall(tileX, tileY)` — a
/// half-brick that spouts a waterfall suppresses its OWN behind-water mask
/// so the fall reads clean. `num3`/`num` are the LEFT/RIGHT neighbours'
/// liquid with the type-379 (bubble) exclusion (`:3866-3877`). The
/// `inActive()` half of the same refusal line is owned by the g80 actuator
/// lane (`liquid_behind_refused`, af6cd44f); the two halves compose by OR
/// (`draw_tile_liquid_behind` calls both, liquids.rs:863/:882).
fn liquid_behind_spout_refused(
    tile: &tr_core::tile::Tile,
    left: &tr_core::tile::Tile,
    right: &tr_core::tile::Tile,
    waterfall: &tr_core::waterfall::WaterfallManager,
    tx: i32,
    ty: i32,
) -> bool {
    // `num3` (`:3875`) / `num` (`:3869`): a 379 neighbour contributes 0.
    let num3 = if left.kind != 379 { left.liquid as i32 } else { 0 };
    let num = if right.kind != 379 { right.liquid as i32 } else { 0 };
    tile.half_brick() && (num3 > 160 || num > 160) && waterfall.check_for_waterfall(tx, ty)
}

/// Bilinear of four scalar corner weights, the same order as
/// [`crate::render::tiles::bilerp_corners`] (the per-corner alpha of an
/// XNA vertex colour, `a16-lq1-3`).
fn bilerp_scalar(c: [f32; 4], u: f32, v: f32) -> f32 {
    let top = c[0] + (c[1] - c[0]) * u;
    let bottom = c[2] + (c[3] - c[2]) * u;
    top + (bottom - top) * v
}

/// `DrawPartialLiquid`'s `liquidSize.X += 18 * (num - 1)` (`TileDrawing.cs:4544`):
/// the 18-px frame stride advance applied on every slope-texture draw. The C#
/// passes one `ref liquidSize` to both the cross-fade (`:4165`) and the main
/// (`:4181`) draw, so the second slope pass sees the doubled `X`.
fn advance_slope_sx(sx: &mut i32, slope: u8) -> i32 {
    *sx += 18 * (slope.clamp(1, 4) as i32 - 1);
    *sx
}

/// UV of a `LiquidSlope_*` frame column at the accumulated `sx`:
/// `DrawPartialLiquid` (`TileDrawing.cs:4531-4560`) advances
/// `liquidSize.X += 18 * (num - 1)` (`:4544`) on every slope-texture draw,
/// and the C# passes the same `ref liquidSize` to the cross-fade (`:4165`)
/// and main (`:4181`) draws. The rect is cropped to the 16-row sheet bottom;
/// for `LiquidSlope_*` that crop must not be stretched over a taller rect —
/// [`slope_clamp_bands`] replays the clamp sampler's last-row band
/// (A07-0077). The plain `Liquid_*` strips keep the crop (`a19-assets-uv-3`).
fn slope_uv_at(
    lookups: &assets::Lookups,
    tex: usize,
    slope: u8,
    sx: i32,
    sy: i32,
    h: u32,
) -> Option<[f32; 4]> {
    let rect = lookups.liquid_slopes.get(tex)?.as_ref()?;
    if slope == 0 {
        return None;
    }
    let h = h.min(16u32.saturating_sub(sy.max(0) as u32)).max(1);
    Some(crate::assets::uv_rect(rect, lookups.atlas_size, sx, sy, 16, h))
}

/// A07-0077 — the clamp-sampler bands of one `LiquidSlope_*` cell.
/// `TileDrawing.cs:4058,4092-4096,4548` hands `liquidSize = (0, 4, 16, 16)`
/// (and the other `src_y + src_h > 16` rects) to `TileBatch.Draw`, whose
/// destination height is `scale * sourceRectangle.Height`
/// (`TileBatch.cs:289-290,663-664`): the first `h` destination px sample the
/// sheet's rows `src_y..16` 1:1, the remaining `src_h - h` px hit the clamp
/// sampler and repeat the sheet's last row. `uv` is [`slope_uv_at`]'s cropped
/// rect (`h` rows). Splits the cell `y0..y1` into up to two `(y0, y1, v0, v1)`
/// bands (1:1 part, then last-row band) so the diagonal mask is not stretched.
fn slope_clamp_bands(
    uv: [f32; 4],
    h: u32,
    y0: u32,
    y1: u32,
) -> [Option<(u32, u32, f32, f32)>; 2] {
    let dv = (uv[3] - uv[1]) / h.max(1) as f32;
    let mut out = [None, None];
    let top_end = y1.min(h);
    if top_end > y0 {
        out[0] = Some((
            y0,
            top_end,
            uv[1] + dv * y0 as f32,
            uv[1] + dv * top_end as f32,
        ));
    }
    let bot_start = y0.max(h);
    if y1 > bot_start {
        // The sheet's last row (row 15): [last-row top, sheet bottom].
        out[1] = Some((bot_start, y1, uv[3] - dv, uv[3]));
    }
    out
}

/// `TilesRenderer.DrawLiquidBehindTiles(waterStyle)`'s cell walk
/// (`TileDrawing.cs:449-468`): one `DrawTile_LiquidBehindTile(solidLayer:
/// false, waterStyleOverride, ...)` per cell of the padded screen area, with
/// the call's style as the override (`:4048-4051`, the existing `water_style`
/// argument of [`draw_tile_liquid_behind`] is that override).
#[allow(clippy::too_many_arguments)]
fn draw_behind_tiles_cells(
    r: &mut SpriteRenderer,
    world: &World,
    lookups: &assets::Lookups,
    light: &LightMap,
    style: &LightStyle,
    anim_time: f32,
    time_for_visuals: f64,
    cells: &[(i32, i32)],
    water_style: usize,
    waterfall: &tr_core::waterfall::WaterfallManager,
    liquid_alpha: &[f32; 15],
    lava_opacity: f32,
) -> u32 {
    // A07-0206 / `TileDrawing.cs:451,461,466`: `DrawLiquidBehindTiles` is its
    // own `TileBatch` pass (`Restart()` / `SetLayer(0u, 0)` per cell / `End()`).
    r.begin_tile_batch();
    let mut quads = 0;
    for &(x, y) in cells {
        if let Some(tile) = world.tile(x, y) {
            r.set_tile_layer(0, 0);
            quads += draw_tile_liquid_behind(
                r,
                world,
                lookups,
                light,
                style,
                anim_time,
                time_for_visuals,
                x,
                y,
                tile,
                water_style,
                waterfall,
                liquid_alpha,
                lava_opacity,
                false,
            );
        }
    }
    r.end_tile_batch();
    quads
}

/// `TileDrawing.DrawTile_LiquidBehindTile`: a block that stands in liquid gets the
/// liquid drawn *behind* it, so the transparent parts of edge and slope frames show
/// water instead of the parallax background.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_tile_liquid_behind(
    r: &mut SpriteRenderer,
    world: &World,
    lookups: &assets::Lookups,
    light: &LightMap,
    style: &LightStyle,
    anim_time: f32,
    // `Main.timeForVisualEffects` (`Main.cs:1280`): the exact tick counter for
    // `SetShimmerVertexColors` (`c20084`), not `anim_time * 60`.
    time_for_visuals: f64,
    tx: i32,
    ty: i32,
    tile: &tr_core::tile::Tile,
    water_style: usize,
    waterfall: &tr_core::waterfall::WaterfallManager,
    // `Main.liquidAlpha` (`Main.cs:1202`) for the water cross-fade
    // (`TileDrawing.cs:4158-4176`).
    liquid_alpha: &[f32; 15],
    // `Main.player[Main.myPlayer].lavaOpacity` (`TileDrawing.cs:4119`).
    lava_opacity: f32,
    // The C# `DrawTile_LiquidBehindTile(solidLayer, ...)` argument. It feeds
    // both the shimmer tint's `0.75` factor (`:4179`) and the
    // `DrawPartialLiquid(!solidLayer, ...)` slope-texture gate (`:4165`,
    // `:4181` — `behindBlocks`).
    solid_layer: bool,
) -> u32 {
    // `BlocksWaterDrawingBehindSelf` (`TileID.cs:361`): chests and friends never
    // draw water behind themselves. The list also selects the plain-vs-slope
    // liquid texture in `DrawPartialLiquid` (`TileDrawing.cs:4533-4544`).
    const BLOCKS_WATER_BEHIND: [u16; 5] = [54, 541, 328, 459, 470];
    if crate::env::no_liqbehind() || crate::debug_options::hide_water() {
        return 0;
    }
    let blocks_behind = BLOCKS_WATER_BEHIND.contains(&tile.kind);
    if liquid_behind_refused(tile, blocks_behind) {
        return 0;
    }
    let slope = tile.slope();
    // `TileDrawing.cs:3866-3889`: a 379 (bubble) neighbour contributes no
    // liquid and no liquid type to the mask scan.
    let neighbor = |dx: i32, dy: i32| {
        let t = world.tile(tx + dx, ty + dy).copied().unwrap_or_default();
        if t.kind == 379 {
            tr_core::tile::Tile::default()
        } else {
            t
        }
    };
    let right = neighbor(1, 0);
    let left = neighbor(-1, 0);
    // `TileDrawing.cs:3890`'s spout clause (before the neighbour-liquid scan,
    // as in C#): a spouting half-brick refuses its own behind-water mask.
    // (W4-g75 retire-contract `a3093a66f`, folded.)
    if liquid_behind_spout_refused(tile, &left, &right, waterfall, tx, ty) {
        return 0;
    }
    let above = neighbor(0, -1);
    let below = neighbor(0, 1);
    let mut level = 0i32;
    // `num10` (`TileDrawing.cs:3900`): set only by the non-water contributors;
    // water sets `flag6` and leaves the style alone. `None` falls back to
    // `Main.waterStyle` (`:4052-4055`).
    let mut tex_style: Option<usize> = None;
    let mut flag_self = false;
    let mut flag_left = false;
    let mut flag_right = false;
    let mut flag_above = false;
    let mut flag_below = false;
    // `flag6` (`TileDrawing.cs:3901`): any contributor is water. Only then is
    // the `liquidAlpha` cross-fade armed (`:4158-4170`).
    let mut flag_water = false;
    // `TileDrawing.cs:3904-3907`: a 379 cell holding liquid never draws the
    // behind mask.
    if tile.kind == 379 && tile.liquid > 0 {
        return 0;
    }
    let mut note_contributor = |kind: tr_core::tile::LiquidKind| match behind_tex_for(kind) {
        Some(style) => tex_style = Some(style),
        None => flag_water = true,
    };
    if tile.kind == 546 && tile.liquid > 0 {
        // `TileDrawing.cs:3908-3930`: the full-cell 546 arm claims the cell
        // and all four sides except `flag3` (above).
        flag_self = true;
        flag_below = true;
        flag_left = true;
        flag_right = true;
        note_contributor(tile.liquid_kind());
        level = tile.liquid as i32;
    } else {
        // `flag5`: the tile's own liquid only counts when the block is not
        // full size. `num12 = tileCache.blockType()` (`TileDrawing.cs:3933`,
        // `Tile.cs:202-214`): 1 for a half-brick — tested BEFORE the slope, so
        // a half-brick that also carries a slope still needs the >160 level —
        // and 2..5 for a slope (any level).
        if tile.liquid > 0
            && (tile.half_brick() || slope != 0)
            && (!tile.half_brick() || tile.liquid > 160)
        {
            flag_self = true;
            note_contributor(tile.liquid_kind());
            level = tile.liquid as i32;
        }
        if left.liquid > 0 && slope != 1 && slope != 3 {
            flag_left = true;
            note_contributor(left.liquid_kind());
            level = level.max(left.liquid as i32);
        }
        if right.liquid > 0 && slope != 2 && slope != 4 {
            flag_right = true;
            note_contributor(right.liquid_kind());
            level = level.max(right.liquid as i32);
        }
        if above.liquid > 0 && slope != 3 && slope != 4 {
            flag_above = true;
            note_contributor(above.liquid_kind());
        }
        if below.liquid > 0 && slope != 1 && slope != 2 {
            if below.liquid > 240 {
                flag_below = true;
            }
            note_contributor(below.liquid_kind());
        }
    }
    if !(flag_self || flag_left || flag_right || flag_above || flag_below) {
        return 0;
    }
    if flag_below && (flag_left || flag_right) {
        flag_left = true;
        flag_right = true;
    }
    let tex = tex_style.unwrap_or(water_style);
    // `(!flag3 || !(flag | flag2)) && !(flag4 & flag3)`: liquid on every side keeps
    // the default full-cell rect at the tile origin instead of a partial strip.
    let partial = (!flag_above || !(flag_left || flag_right)) && !(flag_below && flag_above);
    let (px, py, src_x, src_y, src_w, src_h);
    if !partial {
        px = tx as f32 * TILE_PX;
        py = ty as f32 * TILE_PX;
        src_x = 0;
        // `TileDrawing.cs:4058`: the non-partial rect always starts at
        // `(0, 4, 16, 16)`; a slope mask is selected by the UV function, not
        // by a Y shift (`DrawPartialLiquid`, `:4531-4560`).
        src_y = 4;
        src_w = 16;
        src_h = 16;
    } else if flag_above {
        px = tx as f32 * TILE_PX;
        py = ty as f32 * TILE_PX;
        src_x = 0;
        src_y = 4;
        src_w = 16;
        src_h = if slope != 0 || tile.half_brick() {
            12
        } else {
            4
        };
    } else if flag_below && !flag_left && !flag_right {
        px = tx as f32 * TILE_PX;
        py = ty as f32 * TILE_PX + 12.0;
        src_x = 0;
        src_y = 4;
        src_w = 16;
        src_h = 4;
    } else {
        // `num14`: how far the liquid surface sits inside the cell (0 at 255).
        let offset = ((256 - level) / 32) * 2;
        let sy = if above.liquid == 0
            && (slope != 0 || tile.half_brick() || !solid_tile_probe(world, tx, ty - 1))
        {
            0
        } else {
            4
        };
        let mut x = tx as f32 * TILE_PX;
        py = ty as f32 * TILE_PX + offset as f32;
        src_x = 0;
        src_y = if slope != 0 { offset } else { sy };
        src_h = 16 - offset as u32;
        src_w = if slope != 0 || (flag_left && flag_right) || tile.half_brick() {
            // A slope always draws the whole diagonal mask; clipping it to 4 px
            // leaves the shore step showing the parallax background.
            16
        } else if flag_left {
            4
        } else {
            // Liquid only on the right: a 4 px strip against the right edge.
            x += 12.0;
            4
        };
        px = x;
    }
    // `num15` (`TileDrawing.cs:4115-4148`): 0.5 base, lava follows the
    // player's `lavaOpacity`, honey is pulled to at least 1 (so the
    // underground honey mask stays opaque, NOT 0.5). The surface/wall
    // override is gated exactly as the source.
    let mut opacity = 0.5f32;
    match tex {
        1 => opacity = lava_opacity,          // `:4118-4120`
        11 => opacity = (opacity * 1.7).max(1.0), // `:4121-4123`
        _ => {}
    }
    if (tex != 1 || lava_opacity >= 1.0)
        && (ty as f64 <= world.world_surface || opacity > 1.0)
    {
        opacity = 1.0;
        if tile.wall == 21 {
            opacity = 0.9;
        } else if tile.wall > 0 {
            opacity = 0.6;
        }
    }
    // `:4137-4140`: a half-brick under liquid with a wall behind zeroes the
    // whole mask.
    if tile.half_brick() && above.liquid > 0 && tile.wall > 0 {
        opacity = 0.0;
    }
    if slope == 4 && left.liquid == 0 && !solid_tile_probe(world, tx - 1, ty) {
        opacity = 0.0;
    }
    if slope == 3 && right.liquid == 0 && !solid_tile_probe(world, tx + 1, ty) {
        opacity = 0.0;
    }
    // `num15` is discarded for the shimmer quad: C# zeroes the light corners
    // with `num15` but `SetShimmerVertexColors` then overwrites every corner
    // and draws at `:4179-4181` (`a16-lq2-1`), so a zeroed opacity must not
    // drop the `tex == 14` cell.
    if (opacity <= 0.0 && tex != 14) || src_w == 0 || src_h == 0 {
        return 0;
    }
    // `Lighting.GetCornerColors` (`TileDrawing.cs:4056`).
    let mut corners = light.corner4(tx, ty);
    // Per-corner alpha: XNA's `Color * 0f` zeroes the WHOLE vertex
    // (`TileDrawing.cs:4155-4156`), including A, so a zeroed top vertex fades
    // the mask out instead of darkening it under the premultiplied blend
    // (`a16-lq1-3`).
    let mut corner_a = [1.0f32; 4];
    // `:4153-4157`: the half-brick under surface liquid zeroes only the two
    // TOP vertices when the cell is below the world surface (the whole-quad
    // zero above is the separate wall clause).
    if tile.half_brick() && above.liquid > 0 && ty as f64 > world.world_surface {
        corners[0] = [0.0, 0.0, 0.0];
        corners[1] = [0.0, 0.0, 0.0];
        corner_a[0] = 0.0;
        corner_a[1] = 0.0;
    }
    let xs = [0u32, src_w / 3, src_w * 2 / 3, src_w];
    let ys = [0u32, src_h / 3, src_h * 2 / 3, src_h];
    // `DrawPartialLiquid` mutates its `ref liquidSize` on every slope-texture
    // draw: `liquidSize.X += 18 * (num - 1)` (`TileDrawing.cs:4544`). The C#
    // passes the same `liquidSize` to the cross-fade draw (`:4165`) and the
    // main draw (`:4181`), so a faded sloped tile's second slope pass samples
    // the next 18-px frame column.
    let mut liquid_size_x = src_x;
    // One `DrawPartialLiquid` draw of `tex`: the same geometry and corners,
    // reused for the cross-fade pass and the main quad. `shade = false` is
    // the shimmer palette path (the C# writes the colours directly).
    let mut push_pass =
        |tex: usize, corners: &[[f32; 3]; 4], corner_a: [f32; 4], alpha: f32, shade: bool| -> u32 {
            // `DrawPartialLiquid` (`TileDrawing.cs:4531-4543`) draws the plain
            // `Liquid_*` texture when `flag || num == 0`, where `flag =
            // behindBlocks && !BlocksWaterDrawingBehindSelf` and the caller
            // passes `behindBlocks = !solidLayer`. So a slope uses LiquidSlope
            // whenever `solid_layer || blocks_behind`.
            let (uv, clamp_rows) = if slope != 0 && (solid_layer || blocks_behind) {
                let sx = advance_slope_sx(&mut liquid_size_x, slope);
                match slope_uv_at(lookups, tex, slope, sx, src_y, src_h) {
                    Some(u) => {
                        // A07-0077: `LiquidSlope_*` rows 4..15 carry the
                        // diagonal mask, so the uniform-body crop must not be
                        // stretched over `src_h`. Keep the 1:1 rows and let
                        // [`slope_clamp_bands`] repeat the sheet's last row for
                        // the overflow band (the `TileBatch` clamp sampler).
                        let h = src_h
                            .min(16u32.saturating_sub(src_y.max(0) as u32))
                            .max(1);
                        (Some(u), (h < src_h).then_some(h))
                    }
                    None => (None, None),
                }
            } else {
            // `DrawPartialLiquid` asks for `liquidSize = (src_x, src_y, w, h)`
            // 1:1. The `Liquid_0..13` sheets are 16 rows tall, so a full-height
            // mask (`src_y = 4, src_h = 16`) would sample rows 4..20; XNA's
            // clamp sampler repeats row 15 for the last four (rows 4..15 are a
            // single uniform body colour on every strip — verified from the
            // retail `.xnb`). Cropping to the sheet bottom is therefore
            // pixel-identical, and it keeps the atlas sample inside the sheet.
            // `Liquid_14` is 72 rows and its mask band is uniform white, so the
            // same crop is also exact there.
            let h = src_h.min(16u32.saturating_sub(src_y as u32)).max(1);
            (lookups.liquid_part_uv(tex, src_x, src_y, src_w, h), None)
        };
        let Some(uv) = uv else {
            return 0;
        };
        let mut quads = 0;
        for i in 0..3 {
            for j in 0..3 {
                let cw = xs[i + 1] - xs[i];
                let ch = ys[j + 1] - ys[j];
                if cw == 0 || ch == 0 {
                    continue;
                }
                let u = (xs[i] + xs[i + 1]) as f32 * 0.5 / src_w as f32;
                let v = (ys[j] + ys[j + 1]) as f32 * 0.5 / src_h as f32;
                let light_tint = bilerp_corners(*corners, u, v);
                let tint = if shade {
                    style.shade(light_tint, tx, ty, anim_time)
                } else {
                    light_tint
                };
                // The C# scales all four vertex channels by `num15`/`num16`
                // (`TileDrawing.cs:4149-4152`, `:4173-4176`) and zeroes the two
                // HALF-BRICK top vertices once (`:4153-4157`); the GPU then
                // interpolates RGB and alpha independently. The premultiplied
                // rgb is therefore `tint * alpha` (NOT `tint * corner_a *
                // alpha`) and the per-corner `corner_a` carries only the A
                // channel (`c20091`), byte-truncated like XNA Color (`c20083`).
                let a = bilerp_scalar(corner_a, u, v) * alpha;
                let color = if shade {
                    let mut c = pass_vertex_color(tint, alpha);
                    c[3] = a;
                    quantize_vertex(c)
                } else {
                    // `SetShimmerVertexColors` overwrote every channel; its
                    // rgb bytes already ride `val`, so push them as-is.
                    let mut c = pass_vertex_color(tint, 1.0);
                    c[3] = alpha;
                    c
                };
                if let Some(h) = clamp_rows {
                    // A07-0077: rows 4..16 at 1:1 + the last-row band for the
                    // clamped 4 px, exactly like the C# 16-row rect on a 16 px
                    // quad.
                    let du = (uv[2] - uv[0]) / src_w as f32;
                    let u0 = uv[0] + du * xs[i] as f32;
                    let u1 = uv[0] + du * xs[i + 1] as f32;
                    for (b0, b1, v0, v1) in
                        slope_clamp_bands(uv, h, ys[j], ys[j + 1]).into_iter().flatten()
                    {
                        r.push_sprite(
                            [px + xs[i] as f32, py + b0 as f32],
                            [cw as f32, (b1 - b0) as f32],
                            [u0, v0, u1, v1],
                            color,
                        );
                        quads += 1;
                    }
                } else {
                r.push_sprite(
                    [px + xs[i] as f32, py + ys[j] as f32],
                    [cw as f32, ch as f32],
                    sub_uv_frac(
                        uv,
                        xs[i] as f32,
                        ys[j] as f32,
                        cw as f32,
                        ch as f32,
                        src_w as f32,
                        src_h as f32,
                    ),
                    color,
                );
                quads += 1;
                }
            }
        }
        quads
    };
    let mut quads = 0;
    // `:4158-4170`: the water cross-fade — the first OTHER water style with a
    // non-zero `liquidAlpha` draws the mask once first.
    let mut fading = false;
    if flag_water {
        for i in 0..15 {
            if is_liquid_style_water(i) && liquid_alpha[i] > 0.0 && i != tex {
                quads += push_pass(i, &corners, corner_a, opacity, true);
                fading = true;
                break;
            }
        }
    }
    // `:4177-4180`: `SetShimmerVertexColors` replaces the lightmap tint with
    // the self-luminous base palette (white × `solidLayer?0.75:1` ×
    // `GetShimmerBaseColor` per corner). The override runs AFTER the water
    // cross-fade pass, which uses the lightmap corners.
    let mut shimmer_alpha: Option<f32> = None;
    if tex == 14 {
        let val = if solid_layer { 0.75 } else { 1.0 };
        let tve = (time_for_visuals % 216000.0) as f32;
        // `SetShimmerVertexColors` (`LiquidRenderer.cs:746-760`): White × `val`
        // byte-truncated, then × `GetShimmerBaseColor` per corner byte-truncated
        // again (c20092). The overwrite also discards the half-brick top-vertex
        // zeroing above, so all four corners stay lit (`a16-lq1-3` covers only
        // the cross-fade / non-shimmer passes). `shimmer_alpha` carries the
        // quantised alpha byte (`c20084` exact tick counter).
        let (c, a) = shimmer_vertex_corners(tx, ty, tve, val);
        corners = c;
        corner_a = [1.0; 4];
        shimmer_alpha = Some(a);
    }
    // `:4171-4181`: the main quad. `num16 = flag7 ? liquidAlpha[num10] : 1`;
    // shimmer replaces the tint and ignores the cross-fade multiplier.
    let alpha = match shimmer_alpha {
        Some(val) => val,
        None => opacity * if fading { liquid_alpha[tex] } else { 1.0 },
    };
    quads += push_pass(tex, &corners, corner_a, alpha, shimmer_alpha.is_none());
    quads
}

#[cfg(test)]
mod tests {
    use super::*;
    use tr_core::liquid_draw::LiquidDraw;

    /// W4-g12 doc-sweep (F484 c2137): `DrawTileInWater`'s lift maths
    /// (`Main.cs:59151-59156`): `liquid/16 - 3` integer, clamped to 8 ONLY
    /// under a solid ceiling and ONLY when above 8. Drives the production
    /// [`submerged_pad_anchor`] (the anchor y encodes `y*16 - num`, so it
    /// pins both the lift and the anchor).
    #[test]
    fn w4_g12_the_submerged_lift_is_the_byte_divide_with_the_ceiling_clamp() {
        let mut w = World::new("t".into(), 64, 64);
        let put = |w: &mut World, x: i32, y: i32, kind: u16, liquid: u8| {
            let i = w.index(x, y);
            w.tiles[i].kind = kind;
            w.tiles[i].liquid = liquid;
            w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        };
        // The pad cell: liquid 255 -> 255/16 - 3 = 15 - 3 = 12 -> y = 160 - 12.
        put(&mut w, 10, 10, 518, 255);
        let anchor = |w: &World| -> [f32; 2] {
            let liquid = w.tile(10, 10).unwrap().liquid;
            submerged_pad_anchor(w, 10, 10, liquid)
        };
        // No ceiling: the raw 12 stands (anchor y = 10*16 - 12 = 148).
        assert_eq!(anchor(&w), [160.0, 148.0]);
        // A solid stone ceiling clamps to 8 (anchor y = 160 - 8 = 152).
        put(&mut w, 10, 9, 1, 0);
        assert_eq!(anchor(&w), [160.0, 152.0]);
        // A platform ceiling (solidTop) does NOT clamp.
        let i = w.index(10, 9);
        w.tiles[i].kind = 19;
        assert_eq!(anchor(&w), [160.0, 148.0]);
        // A shallow pad under the ceiling: 128/16 - 3 = 5, below the
        // clamp threshold — the clamp never lowers (anchor y = 160 - 5 = 155).
        w.tiles[i].kind = 1;
        let j = w.index(10, 10);
        w.tiles[j].liquid = 128;
        assert_eq!(anchor(&w), [160.0, 155.0]);
        // An actuated ceiling is not solid (nactive).
        w.tiles[i].flags |= tr_core::tile::FLAG_INACTIVE;
        w.tiles[j].liquid = 255;
        assert_eq!(anchor(&w), [160.0, 148.0]);
    }

    /// W4-g12 doc-sweep (F484 c2134): the redraw gate (`Main.cs:59147`) —
    /// only an ACTIVE type-518 cell redraws; the source scan pins the anchor
    /// (`y*16 - num`), the 16x16 frame, the no-flip/no-rot draw and the
    /// paint-capable push (`GetTileDrawTexture`'s `PaintColor != 0` path,
    /// `TileDrawing.cs:1454-1478`, `:1500-1511`).
    #[test]
    fn w4_g12_the_redraw_gate_and_anchor_match_the_csharp() {
        let src = include_str!("liquids.rs");
        let body = &src[src.find("pub(crate) fn draw_tile_in_water(").unwrap()..];
        let body = &body[..body.find("/// Pushes one record's quad").expect("the quad fn")];
        assert!(body.contains("tile.kind != 518"), "the type gate");
        assert!(body.contains("!tile.active()"), "the active gate");
        assert!(body.contains("[16.0, 16.0]"), "the 16x16 frame");
        assert!(body.contains("push_sprite_paint("), "painted-sheet push");
        assert!(body.contains("tile.paint()"), "reads tile.color()");
        assert!(
            body.contains("submerged_pad_anchor(world, x, y, tile.liquid)"),
            "draw_tile_in_water drives the production anchor"
        );
        let geom = &src[src.find("fn submerged_pad_anchor(").unwrap()..];
        let geom = &geom[..geom.find("\n}").expect("the helper end")];
        assert!(geom.contains("/ 16 - 3"), "the integer lift");
        assert!(geom.contains("num > 8"), "the clamp threshold");
        assert!(geom.contains("- num as f32"), "the y anchor lifts by num");
    }

    /// W4-g12 render-sweep-2: the LIVE path issues the pad redraw once per
    /// visible cell AFTER every water/shimmer batch has been pushed
    /// (`Main.DrawTileInWater` rides `Main.spriteBatch`, which the C# flushes
    /// after the liquid `tileBatch`, `LiquidRenderer.cs:672`/`:715`). Source
    /// scan pins the single call site in `draw_waters` and its order.
    #[test]
    fn w4_g12_sweep2_the_record_path_calls_the_pad_redraw_after_the_quads() {
        let src = include_str!("liquids.rs");
        let waters = &src[src.find("pub(crate) fn draw_waters(").unwrap()..];
        let waters = &waters[..waters.find("pub(crate) fn draw_liquids(").unwrap()];
        let call = waters.find("draw_tile_in_water(").expect("normal-path call");
        let shimmer = waters.find("draw_shimmer(").expect("the shimmer pass");
        assert!(
            call > shimmer,
            "the :672/:715 pad redraw flushes after the liquid batches"
        );
        assert!(waters[..call].contains("LiquidRenderer.cs:672"), "citation");
        assert!(waters[..call].contains(":715"), "citation");
        // The cell light (`Main.cs:59159`'s GetColor) goes through the port's
        // `style.shade` stand-in, with the zero world-pixel draw offset.
        assert!(waters.contains("style.shade(light.get(d.x, d.y)"));
        assert!(waters.contains("[0.0, 0.0]"));
    }

    /// C0938 / `Main.cs:59147`: the active type-518 pad gate runs BEFORE the
    /// `Lighting.GetColor` tint work (`style.shade(light.get(..))`), so
    /// non-pad liquid records never pay `light.get`/`style.shade`.
    #[test]
    fn a5_c0938_draw_waters_gates_pads_before_light_tint() {
        let src = include_str!("liquids.rs");
        let waters = &src[src.find("pub(crate) fn draw_waters(").unwrap()..];
        let waters = &waters[..waters.find("pub(crate) fn draw_liquids(").unwrap()];
        let gate = waters
            .find("t.active() && t.kind == 518")
            .expect("the active type-518 gate in draw_waters");
        let shade = waters
            .find("style.shade(light.get(d.x, d.y)")
            .expect("the pad tint computation");
        let call = waters.find("draw_tile_in_water(").expect("pad call");
        assert!(
            gate < shade && gate < call,
            "the 518 gate must precede style.shade and the pad draw"
        );
    }

    /// W4-g12 render-sweep-2: the tile pass's twin of `DrawSingleTile`'s
    /// wet-pad early return (`TileDrawing.cs:880-883`) — active 518 with
    /// liquid > 0 never draws in the tile loop (the liquid pass owns its
    /// sprite), the gate sits BEFORE GetTileDrawData, and it breaks an
    /// open dark run (the C# return precedes DrawBlack, `:997-1000`).
    #[test]
    fn w4_g12_sweep2_the_tile_pass_skips_wet_pads_before_draw_data() {
        let src = include_str!("tiles.rs");
        let gate = src
            .find("tile.kind == 518 && tile.liquid > 0")
            .expect("the wet-pad gate");
        let dd = src.find("tr_core::drawdata::draw_data(").unwrap();
        assert!(gate < dd, "the :880 return precedes GetTileDrawData");
        let end = gate + src[gate..].find("let vine_cell").unwrap();
        let block = &src[gate..end];
        assert!(block.contains("emit_dark_run("), "breaks the dark run");
        assert!(block.contains("run_start = -1"));
        assert!(block.contains("continue;"), "no tile-pass sprite");
        // The helper still emits the run's quad (the pre-refactor block pushed
        // the span straight into `scratch.cur`).
        let helper = &src[src.find("fn emit_dark_run(").unwrap()..];
        let helper = &helper[..helper.find("stats.dark_rects += 1;").unwrap()];
        assert!(helper.contains("r.push_sprite("), "the run still draws");
        // tiles.rs is owned by another bin: accept the current and the
        // refreshed C# anchor until its citation sweep lands.
        assert!(
            src[..gate].contains("TileDrawing.cs:880-883")
                || src[..gate].contains("TileDrawing.cs:872-875"),
            "citation"
        );
    }

    fn record(x: i32, y: i32, w: i32, h: i32, visible: bool) -> LiquidDraw {
        LiquidDraw {
            x,
            y,
            src_x: 0,
            src_y: 0,
            src_w: w,
            src_h: h,
            offset_x: 0.0,
            offset_y: 0.0,
            is_surface: false,
            opacity: 1.0,
            liquid_type: 0,
            has_wall: false,
            visible,
            is_solid: false,
            is_half_brick: false,
            has_visible_liquid: visible,
        }
    }

    /// DW-4.2: the mask input is the visible liquid extent, in world pixels,
    /// for several separate regions at once; invisible/empty records and
    /// the per-record offset (a partial-height surface cell) are handled.
    #[test]
    fn test_DW_4_2_water_mask_rects_follow_the_liquid_records() {
        let mut surface = record(3, 4, 16, 10, true);
        surface.offset_y = 6.0; // a shallow surface cell sits low in its tile
        let draws = [
            record(1, 2, 16, 16, true),
            record(9, 9, 16, 16, false),  // not visible: no water drawn
            record(5, 5, 0, 16, true),    // zero-width source: nothing drawn
            surface,
            record(40, 41, 12, 16, true), // second region, narrow cell
        ];
        let rects = water_mask_rects(&draws);
        assert_eq!(
            rects,
            vec![
                [16.0, 32.0, 16.0, 16.0],
                [48.0, 70.0, 16.0, 10.0],
                [640.0, 656.0, 12.0, 16.0],
            ]
        );
        assert!(water_mask_rects(&[]).is_empty(), "no water -> no rects");
    }

    /// End to end with the real record builder: a pool of liquid cells yields
    /// rects that stay inside the pool's pixel bounds and cover its area, and
    /// every liquid kind counts (lava, honey, shimmer share `Main.waterTarget`).
    #[test]
    fn test_DW_4_2_water_mask_rects_cover_a_built_pool() {
        let mut world = World::new("mask-pool".into(), 40, 40);
        for (x, y) in [(10, 10), (11, 10), (12, 10), (10, 11), (11, 11), (12, 11)] {
            world.tile_mut(x, y).unwrap().liquid = 255;
        }
        // A stone floor and walls keep the pool from pouring out as a
        // waterfall stream (open air under a liquid cell draws one, which is
        // part of the mask too).
        for (x, y) in [(10, 12), (11, 12), (12, 12), (9, 10), (9, 11), (13, 10), (13, 11)] {
            let t = world.tile_mut(x, y).unwrap();
            t.kind = 1;
            t.flags |= tr_core::tile::FLAG_ACTIVE;
        }
        let draws = tr_core::liquid_draw::build(&world, 0, 0, 39, 39);
        let rects = water_mask_rects(&draws);
        assert!(!rects.is_empty(), "a pool must produce mask rects");
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        let mut area = 0.0;
        for r in &rects {
            x0 = x0.min(r[0]);
            y0 = y0.min(r[1]);
            x1 = x1.max(r[0] + r[2]);
            y1 = y1.max(r[1] + r[3]);
            area += r[2] * r[3];
        }
        // The pool is 3x2 tiles at (10,10): 160..208 x 160..192 px.
        assert!(x0 >= 160.0 - 16.0 && x1 <= 208.0 + 16.0, "x extent {x0}..{x1}");
        assert!(y0 >= 160.0 - 16.0 && y1 <= 192.0 + 16.0, "y extent {y0}..{y1}");
        assert!(area >= 3.0 * 2.0 * 16.0 * 16.0 * 0.5, "covers most of the pool: {area}");
        // No liquid anywhere else -> no rects from an empty world.
        let empty = World::new("mask-dry".into(), 40, 40);
        let dry = tr_core::liquid_draw::build(&empty, 0, 0, 39, 39);
        assert!(water_mask_rects(&dry).is_empty());
    }

    // ---- W4-g76 shimmer-draw witnesses (WRITTEN NOT RUN, code-only) ----
    // Reference values from an f32/f64-split evaluation of the exact C#
    // expressions (LiquidRenderer.cs:762-808): f32 position sums, double
    // time subtraction / multiplication / sin, f32 narrowing where the C#
    // casts. Tolerances 1e-6 discriminate the old all-f32 drift while
    // allowing libm last-ULP differences in the double sin.

    fn close3(a: [f32; 3], b: [f32; 3]) {
        for i in 0..3 {
            assert!((a[i] - b[i]).abs() < 1e-6, "channel {i}: {a:?} != {b:?}");
        }
    }

    /// `GetShimmerWave` (:762): double sin of the f32 position minus
    /// `tve/360.0` in double, times the C# literal 6.2831854820251465.
    /// The old all-f32 wave gave -0.98482203 at (10,20,200000) — 2.6e-6 off.
    #[test]
    fn w4_g76_shimmer_wave_sins_in_double() {
        for (x, y, tve, want) in [
            (10.0, 20.0, 200000.0, -0.9848246574401855f64),
            (3.0, 7.0, 0.0, 0.5),
            (120.0, 340.0, 123456.0, -0.9945167899131775),
            (0.0, 0.0, 215999.0, 0.017347514629364014),
        ] {
            let w = shimmer_wave(x, y, tve);
            assert!((w - want as f32).abs() < 1e-6, "({x},{y},{tve}): {w}");
        }
        // The old all-f32 wrap-edge value (0.0176287) is 2.8e-4 away.
        assert!((shimmer_wave(0.0, 0.0, 215999.0) - 0.0176287).abs() > 1e-4);
    }

    /// `GetShimmerFrame` (:792-802): f32 `(wx + wy/6)/10`, double
    /// `- tve/360`, `!top` adds the f32 `(wx + wy)` cast to double; the
    /// truncation is toward zero and the double modulo re-wraps negatives.
    #[test]
    fn w4_g76_shimmer_frame_double_phase_and_offsets() {
        for (top, x, y, tve, want) in [
            (true, 10, 20, 200000.0, 6),
            (false, 10, 20, 200000.0, 5),
            (true, 120, 340, 123456.0, 11),
            (false, 120, 340, 123456.0, 7),
            (true, 10, 20, 0.0, 1),
            (false, 10, 20, 0.0, 0),
            (true, 0, 0, 215999.0, 9),
            (false, 0, 0, 215999.0, 10),
        ] {
            assert_eq!(shimmer_frame(x, y, top, tve), want, "({x},{y},{top},{tve})");
        }
        // The old all-f32 phase answered 6 here; the double phase gives 7.
        assert_eq!(shimmer_frame(120, 340, true, 113661.0), 7);
    }

    /// `SimpleWhiteNoise` (:785-790): unchecked u32 arithmetic, the two
    /// 16-bit lanes folded with 36469 / 18012 then packed `(x << 16) + y`.
    #[test]
    fn w4_g76_simple_white_noise_pins() {
        assert_eq!(simple_white_noise(10, 20), 2425847600);
        assert_eq!(simple_white_noise(3, 7), 2875255940);
        assert_eq!(simple_white_noise(120, 340), 3342168624);
        assert_eq!(simple_white_noise(0, 0), 0);
        // (float)uint narrows: 2425847600 -> 2425847552 (f32 ULP = 256 here).
        assert_eq!(simple_white_noise(10, 20) as f32, 2425847552.0);
    }

    /// `GetShimmerGlitterOpacity` (:774-783): top is a flat 0.5; otherwise
    /// Remap(Remap(wave,-0.5,1,0,0.35) * sin((double)(noise/10f) + tve/180),
    /// 0,0.5,0,1). The inner sin's time term lives in DOUBLE — the old f32
    /// add dropped it once noise/10 exceeded the f32 ULP (0.145 vs 0.261).
    #[test]
    fn w4_g76_glitter_opacity_double_inner_sin() {
        assert_eq!(glitter_opacity(true, 1, 12, 100.0), 0.5);
        for (x, y, want) in [
            (1, 12, 0.2608494460582733f64),
            (1, 25, 0.6818357706069946),
            (1, 19, 0.49602243304252625),
        ] {
            let o = glitter_opacity(false, x, y, 100.0);
            assert!((o - want as f32).abs() < 1e-6, "({x},{y}): {o}");
        }
        // The old all-f32 answers (0.14531924 / 0.49842459) are far away.
        assert!((glitter_opacity(false, 1, 12, 100.0) - 0.14531924).abs() > 0.1);
        assert!((glitter_opacity(false, 1, 25, 100.0) - 0.49842459).abs() > 0.1);
        // Negative wave remaps to 0 -> the product and the opacity are 0.
        assert_eq!(glitter_opacity(false, 10, 20, 200000.0), 0.0);
    }

    /// The glitter hue (:769): `(float)(((double)(x + y/6f) + tve/30) / 6) % 1f`
    /// — the modulo runs on the f32 narrowing, not in double. At the wrap
    /// edge (0,0,215999) the old all-f32 chain gave 0.99450684 (1.2e-4 off).
    #[test]
    fn w4_g76_glitter_hue_double_add_f32_modulo() {
        for (x, y, tve, want) in [
            (1.0, 12.0, 100.0, 0.05555558204650879f64),
            (10.0, 20.0, 200000.0, 0.3333740234375),
            (0.0, 0.0, 215999.0, 0.994384765625),
        ] {
            let h = shimmer_glitter_hue(x, y, tve);
            assert!((h - want as f32).abs() < 1e-6, "({x},{y},{tve}): {h}");
            assert!((0.0..1.0).contains(&h), "hue stays in [0,1): {h}");
        }
        assert!((shimmer_glitter_hue(0.0, 0.0, 215999.0) - 0.99450684).abs() > 1e-4);
    }

    /// `SetShimmerVertexColors_Sparkle` (:733-744): the byte-quantised
    /// rainbow (hslToRgb, sat 1, lum 0.5) times the glitter opacity through
    /// `new Color(Vector4)`, times the RAW record opacity — never the base
    /// quad's clamped `val` — with each XNA Color stage truncating to bytes
    /// (c20092).
    #[test]
    fn w4_g76_glitter_corner_uses_raw_opacity() {
        let q = |b: u8| b as f32 / 255.0;
        // (1,12,100): hue 0.0555556 -> bytes (255,85,0), o = 0.26084945.
        // new Color(Vector4) truncates (66.5166, 22.1722, 0) -> bytes (66, 22, 0).
        close3(shimmer_glitter_corner(false, 1, 12, 100.0, 1.0), [q(66), q(22), 0.0]);
        // Raw opacity 0.5 halves the corner through the second byte truncation
        // (66*0.5 = 33, 22*0.5 = 11) — the old port's `val` path would have
        // multiplied by 0.75 * 0.5 = 0.375 instead.
        close3(shimmer_glitter_corner(false, 1, 12, 100.0, 0.5), [q(33), q(11), 0.0]);
        // top: flat 0.5 opacity; hue 0.5277778 -> bytes (0,212,255); the
        // Vector4 quantisation truncates (0, 106, 127.5) -> bytes (0, 106, 127).
        close3(
            shimmer_glitter_corner(true, 5, 5, 100.0, 1.0),
            [0.0, q(106), q(127)],
        );
        // Zero wave opacity -> a black (invisible) additive corner.
        close3(shimmer_glitter_corner(false, 10, 20, 200000.0, 1.0), [0.0; 3]);
    }

    /// `DrawShimmer`'s `val` (:708-710): background keeps the raw opacity
    /// (clamped to 1), foreground takes the 0.75 factor before the clamp.
    #[test]
    fn w4_g76_base_val_foreground_factor_and_clamp() {
        assert_eq!(shimmer_base_val(0.8, true), 0.8);
        assert_eq!(shimmer_base_val(0.8, false), 0.6);
        assert_eq!(shimmer_base_val(1.5, true), 1.0);
        assert_eq!(shimmer_base_val(1.5, false), 1.0);
        assert_eq!(shimmer_base_val(1.0, false), 0.75);
    }

    /// F484 c2135 (`DrawPartialLiquid`, `TileDrawing.cs:4531-4560`): the
    /// `liquidSize.X += 18 * (num - 1)` stride advance runs on every
    /// slope-texture draw, and the cross-fade + main passes share the same
    /// `ref liquidSize`, so a faded sloped tile's main quad samples column
    /// `36 * (slope - 1)` of the `LiquidSlope_*` sheet.
    #[test]
    fn c2135_draw_partial_liquid_slope_x_accumulates_across_the_two_passes() {
        let mut sx = 0;
        // Cross-fade draw: 0 + 18 * (3 - 1) = 36.
        assert_eq!(advance_slope_sx(&mut sx, 3), 36);
        // Main draw reuses the same `ref liquidSize`: 36 + 36 = 72.
        assert_eq!(advance_slope_sx(&mut sx, 3), 72);
        let mut other = 0;
        assert_eq!(advance_slope_sx(&mut other, 1), 0);
        assert_eq!(advance_slope_sx(&mut other, 4), 54);
        assert_eq!(advance_slope_sx(&mut other, 4), 108);
        // The UV helper samples the accumulated 18-px-stride column.
        let mut l = crate::assets::Lookups::default();
        l.atlas_size = (360, 16);
        l.liquid_slopes = vec![None; 15];
        l.liquid_slopes[0] = Some(tr_render::SheetRect {
            x: 0,
            y: 0,
            width: 128,
            height: 16,
            plain_frame: (0, 0),
        });
        let first = slope_uv_at(&l, 0, 3, 36, 0, 16).expect("first slope column");
        let second = slope_uv_at(&l, 0, 3, 72, 0, 16).expect("second slope column");
        assert!((first[0] - 36.0 / 360.0).abs() < 1e-6, "{first:?}");
        assert!((second[0] - 72.0 / 360.0).abs() < 1e-6, "{second:?}");
        assert!((second[2] - (72.0 + 16.0) / 360.0).abs() < 1e-6, "{second:?}");
        assert!(
            slope_uv_at(&l, 0, 0, 0, 0, 16).is_none(),
            "slope 0 has no slope sheet"
        );
        // The production pass wires the accumulation and the UV helper.
        let src = include_str!("liquids.rs");
        let behind = &src[src.find("pub(crate) fn draw_tile_liquid_behind(").unwrap()..];
        let behind = &behind[..behind.find("#[cfg(test)]").unwrap()];
        assert!(
            behind.contains("advance_slope_sx(&mut liquid_size_x, slope)"),
            "the slope pass advances the shared liquidSize.X"
        );
        assert!(
            behind.contains("slope_uv_at(lookups, tex, slope, sx, src_y, src_h)"),
            "the slope pass samples the accumulated column"
        );
    }

    /// F484 c2135/c2136 (`TileDrawing.cs:4177-4181`,
    /// `LiquidRenderer.cs:746-760`): `SetShimmerVertexColors` overwrites every
    /// corner (discarding the half-brick top-vertex zeroing) with White ×
    /// `val` × `GetShimmerBaseColor`, i.e. vertex RGB = base × `val`,
    /// A = `val` — the pass must not multiply RGB by `val` a second time.
    #[test]
    fn c2135_c2136_shimmer_quad_overwrites_alpha_and_scales_rgb_once() {
        let src = include_str!("liquids.rs");
        let block = &src[src.find("if tex == 14 {").unwrap()..];
        let block = &block[..block.find("// `:4171-4181`").unwrap()];
        assert!(
            block.contains("corner_a = [1.0; 4];"),
            "SetShimmerVertexColors overwrites the half-brick A=0 corners"
        );
        assert!(
            block.contains("let (c, a) = shimmer_vertex_corners(tx, ty, tve, val);"),
            "shimmer corners carry the White*val*base byte colours"
        );
        assert!(
            block.contains("shimmer_alpha = Some(a);"),
            "the quantised alpha byte rides the shimmer pass"
        );
        let main = &src[src.find("// `:4171-4181`").unwrap()..];
        let main = &main[..main.find("#[cfg(test)]").unwrap()];
        assert!(
            main.contains(
                "quads += push_pass(tex, &corners, corner_a, alpha, shimmer_alpha.is_none());"
            ),
            "the main pass consumes the overwritten alpha and unscaled corners"
        );
        // RGB = quantised White*val*base, A = the White*val byte (val = 0.75
        // solid layer -> byte 191), not base * val^2 (c20092).
        let tve = 100.0f32;
        let val = 0.75f32;
        let (corners, a) = shimmer_vertex_corners(10, 20, tve, val);
        let base = tr_core::tile_light::shimmer_base_color(10, 20, tve);
        let byte = |b: f32| (((191.0f32 / 255.0) * b) * 255.0).clamp(0.0, 255.0) as u8;
        close3(
            corners[0],
            [
                byte(base[0]) as f32 / 255.0,
                byte(base[1]) as f32 / 255.0,
                byte(base[2]) as f32 / 255.0,
            ],
        );
        assert!((a - 191.0 / 255.0).abs() < 1e-6, "vertex A = White*val byte: {a}");
        assert!(
            (corners[0][0] - base[0] * val * val).abs() > 1e-3,
            "the double-val bug must stay dead"
        );
    }

    // ---- W4-g80: the actuated draw lane — the behind-liquid refusal ----

    /// W4-g80 witness — `DrawTile_LiquidBehindTile`'s refusal gate
    /// (`TileDrawing.cs:3890`): the `tileCache.inActive()` term. An actuated
    /// (framed-off) block never draws the behind-mask even when its
    /// neighbours carry liquid — the C# refuses BEFORE the neighbour scan;
    /// the pre-g80 port drew it (the term was MISSING).
    #[test]
    fn w4_g80_an_actuated_block_refuses_the_liquid_behind_draw() {
        use tr_core::tile::{Tile, FLAG_ACTIVE, FLAG_INACTIVE};
        // A sloped stone block: the plain gate passes (active, solid,
        // not solidTop, slope != 0 so the BlocksWater arm is inert).
        let mut t = Tile { kind: 1, flags: FLAG_ACTIVE, ..Default::default() };
        t.set_slope(1);
        assert!(!liquid_behind_refused(&t, false), "the sloped block draws");
        // Actuated: refused, whatever the neighbours hold.
        t.flags |= FLAG_INACTIVE;
        assert!(liquid_behind_refused(&t, false), "TileDrawing.cs:3890 inActive()");
        // The refusal is independent of the actuator bit — `inActive()` is
        // the framed-off flag alone (`Tile.cs:606-608`); a tile can be
        // inactive without an actuator (net/world state).
        assert_eq!(t.flags & tr_core::tile::FLAG_ACTUATOR, 0);
    }

    /// W4-g80 witness — the gate's other `:3890` terms stay verbatim:
    /// `!active()` refuses, `tileSolidTop` refuses, the port's
    /// `!tileSolid` bail refuses, and `BlocksWaterDrawingBehindSelf`
    /// refuses only while unsloped.
    #[test]
    fn w4_g80_the_liquid_behind_gate_keeps_its_other_terms() {
        use tr_core::tile::{Tile, FLAG_ACTIVE};
        // Inactive cell (`!active()`).
        let air = Tile { kind: 1, ..Default::default() };
        assert!(liquid_behind_refused(&air, false));
        // A solidTop kind (19, the platform) refuses.
        let plat = Tile { kind: 19, flags: FLAG_ACTIVE, ..Default::default() };
        assert!(liquid_behind_refused(&plat, false));
        // A non-solid kind (a torch, 4) refuses via the port's solidity bail.
        let torch = Tile { kind: 4, flags: FLAG_ACTIVE, ..Default::default() };
        assert!(liquid_behind_refused(&torch, false));
        // BlocksWaterDrawingBehindSelf (54, the chest family stand-in):
        // unsloped refuses, sloped passes (`:3890`'s `slope() == 0` clause).
        let mut chest = Tile { kind: 54, flags: FLAG_ACTIVE, ..Default::default() };
        assert!(liquid_behind_refused(&chest, true));
        chest.set_slope(2);
        assert!(!liquid_behind_refused(&chest, true));
    }

    /// W4-g75 retire-contract (`a3093a66f`, folded) — `TileDrawing.cs:3890`'s
    /// half-brick spout clause: a half-brick with >160 liquid to a side that
    /// the manager's `CheckForWaterfall` list carries refuses its own
    /// behind-water mask. The manager list is built by the REAL
    /// `find_waterfalls` scan (`WaterfallManager.cs:179-200`), not a
    /// hand-stuffed probe.
    #[test]
    fn w4_g75_a_spouting_half_brick_refuses_its_liquid_behind_draw() {
        use tr_core::tile::{Tile, FLAG_ACTIVE, FLAG_HALF_BRICK};
        let mut w = World::new("spout".into(), 40, 40);
        let brick = w.tile_mut(10, 10).unwrap();
        brick.kind = 1;
        brick.flags |= FLAG_ACTIVE | FLAG_HALF_BRICK;
        // Water running down the right-hand side (>160), open air left.
        w.tile_mut(11, 10).unwrap().liquid = 200;
        let mut mgr = tr_core::waterfall::WaterfallManager::new();
        mgr.find_waterfalls(&w, [5, 5, 20, 20], true);
        assert!(mgr.check_for_waterfall(10, 10), "the scan found the spout");
        let t = w.tile(10, 10).copied().unwrap();
        let left = w.tile(9, 10).copied().unwrap_or_default();
        let right = w.tile(11, 10).copied().unwrap();
        assert!(
            liquid_behind_spout_refused(&t, &left, &right, &mgr, 10, 10),
            "TileDrawing.cs:3890 halfBrick && num > 160 && CheckForWaterfall"
        );
        // 160 exactly does NOT trip `> 160` (the C# comparison is strict).
        let mut edge = Tile { kind: 1, ..Default::default() };
        edge.flags |= FLAG_ACTIVE | FLAG_HALF_BRICK;
        let mut side = Tile::default();
        side.liquid = 160;
        assert!(!liquid_behind_spout_refused(&edge, &side, &side, &mgr, 10, 10));
        // A full block never refuses via this clause even with a spout list
        // entry at its cell (halfBrick() gates the whole arm).
        let full = Tile { kind: 1, flags: FLAG_ACTIVE, ..Default::default() };
        assert!(!liquid_behind_spout_refused(&full, &right, &left, &mgr, 10, 10));
        // An unlisted cell keeps its behind-water (CheckForWaterfall false).
        assert!(!liquid_behind_spout_refused(&t, &left, &right, &mgr, 12, 10));
    }

    /// W4-g75 retire-contract (`a3093a66f`, folded) — the `:3866-3877`
    /// type-379 (bubble) exclusion: a 379 neighbour contributes 0 to
    /// `num3`/`num`, so a bubble-packed side cannot trip the spout clause
    /// on its own.
    #[test]
    fn w4_g75_a_bubble_neighbour_does_not_feed_the_spout_clause() {
        use tr_core::tile::{Tile, FLAG_ACTIVE, FLAG_HALF_BRICK};
        let mut mgr = tr_core::waterfall::WaterfallManager::new();
        // Force a list entry by scanning a real spout, then probe the clause
        // with bubble sides: the >160 test must read 0 for kind 379.
        let mut w = World::new("bubble".into(), 40, 40);
        let brick = w.tile_mut(10, 10).unwrap();
        brick.kind = 1;
        brick.flags |= FLAG_ACTIVE | FLAG_HALF_BRICK;
        w.tile_mut(11, 10).unwrap().liquid = 200;
        mgr.find_waterfalls(&w, [5, 5, 20, 20], true);
        let mut t = Tile { kind: 1, ..Default::default() };
        t.flags |= FLAG_ACTIVE | FLAG_HALF_BRICK;
        let bubble = Tile { kind: 379, liquid: 255, ..Default::default() };
        assert!(
            !liquid_behind_spout_refused(&t, &bubble, &bubble, &mgr, 10, 10),
            "TileDrawing.cs:3867/:3873 — type 379 neighbours read num = 0"
        );
        // One real side >160 still trips (the other side's 379 zeroes only
        // its own term).
        let side = Tile { liquid: 200, ..Default::default() };
        assert!(liquid_behind_spout_refused(&t, &bubble, &side, &mgr, 10, 10));
        assert!(liquid_behind_spout_refused(&t, &side, &bubble, &mgr, 10, 10));
    }

    /// E1-N1 witness: the `Main.liquidAlpha` cross-fade DOES cover slot 13.
    /// `DrawWaters` (`Main.cs:59085-59098`) runs `for (i = 0; i < 15; i++)`
    /// under `IsLiquidStyleWater(waterStyle)`; `CalculateWaterStyle`'s
    /// ocean arm returns 13 (`Main.cs:59032-59033`, `case 4`), so index 13
    /// ramps up — the old "no writer / dead code" census mistook the excluded
    /// shimmer style 14 for the ocean style 13.
    ///
    /// F484 c2137 PARTIAL: the ramp body itself is inline in
    /// `crates/tr-app/src/app/frame/draw.rs:2136-2144`, which F484 does not
    /// own. Driving the real ramp from here needs a cross-file
    /// `ramp_liquid_alpha` extraction there (tracked in the F484 report); this
    /// witness drives the production predicate that gates the ramp and pins
    /// the live ramp site instead of re-implementing the step locally.
    #[test]
    fn e1_n1_the_ramp_raises_the_ocean_shimmer_slot() {
        // Only the lava (1), honey (11) and shimmer (14) styles sit outside the
        // cross-fade; plain water 13 is inside it — the production predicate
        // `frame/draw.rs` reads before ramping `Main.liquidAlpha`.
        assert!(is_liquid_style_water(13), "ocean style 13 must ramp");
        assert!(!is_liquid_style_water(14), "shimmer 14 is excluded");
        assert!(!is_liquid_style_water(1) && !is_liquid_style_water(11));
        // Pin the live ramp site (`Main.cs:59085-59098`) so the cross-file
        // follow-up cannot drift silently.
        let draw_rs = include_str!("../app/frame/draw.rs");
        assert!(
            draw_rs.contains("is_liquid_style_water(water_style_now)"),
            "frame/draw.rs ramps under the production predicate"
        );
        assert!(draw_rs.contains("(*a + 0.2).min(1.0)"));
        assert!(draw_rs.contains("(*a - 0.2).max(0.0)"));
    }

    /// c20081 + c20084 witnesses: the background `DrawWaters` pass runs the
    /// `DrawLiquidBehindTiles` cell walk (`solidLayer: false`, the call's style
    /// as override) before each liquid batch, and the shimmer phases read the
    /// exact `time_for_visuals` tick counter — never the f32 `anim_time * 60`
    /// product that drifts.
    #[test]
    fn c20081_c20084_draw_waters_behind_pass_and_exact_tick_clock() {
        let src = include_str!("liquids.rs");
        let waters = &src[src.find("pub(crate) fn draw_waters(").unwrap()..];
        let waters = &waters[..waters.find("pub(crate) fn draw_liquids(").unwrap()];
        assert!(
            waters.contains("behind_area.map(|area|"),
            "the background pass walks the behind-tiles cells (TileDrawing.cs:449-468)"
        );
        let behind = waters
            .find("draw_behind_tiles_cells(")
            .expect("behind pass call");
        let liquids = waters.find("draw_liquids(").expect("liquid pass");
        assert!(behind < liquids, "behind-tiles pass precedes the liquid batch");
        assert!(
            waters.contains("time_for_visuals,"),
            "the exact tick counter feeds the liquid passes"
        );
        let prod = &src[..src.find("#[cfg(test)]").unwrap()];
        assert!(
            !prod.contains("anim_time as f64 * 60.0"),
            "the f32 anim_time tick reconstruction must stay dead"
        );
    }

    /// A07-0077 — `TileDrawing.cs:4058,4092-4096,4548`: the non-partial slope
    /// draw hands `liquidSize = (0, 4, 16, 16)` to a 16 px quad, and
    /// `TileBatch` (`TileBatch.cs:289-290,663-664`) maps rows 4..15 1:1 while
    /// XNA's clamp sampler repeats row 15 for the last 4 px. The 12-row crop
    /// of the `LiquidSlope_*` sheet must not be stretched over 16 px:
    /// `slope_clamp_bands` splits the cell at the sheet bottom (`h = 12`) into
    /// 1:1 rows plus a last-row band; the uniform `Liquid_*` strips keep the
    /// crop untouched.
    #[test]
    fn a07_0077_slope_clamp_bands_keep_full_cell_mask_1_to_1() {
        let mut l = crate::assets::Lookups::default();
        l.atlas_size = (360, 64);
        l.liquid_slopes = vec![None; 15];
        l.liquid_slopes[0] = Some(tr_render::SheetRect {
            x: 0,
            y: 0,
            width: 128,
            height: 16,
            plain_frame: (0, 0),
        });
        let uv = slope_uv_at(&l, 0, 1, 0, 4, 16).expect("full-cell slope column");
        // Cropped rect = rows 4..16 of the 16-row sheet (12 rows).
        assert!((uv[1] * 64.0 - 4.0).abs() < 1e-4, "{uv:?}");
        assert!((uv[3] * 64.0 - 16.0).abs() < 1e-4, "{uv:?}");
        // The 3x3 grid ys for src_h = 16 and the 12-row 1:1 band.
        let ys = [0u32, 5, 10, 16];
        let h = 12u32;
        let mut dest_rows = 0u32;
        let mut seen = [0u32; 16];
        for j in 0..3 {
            for (b0, b1, v0, v1) in
                slope_clamp_bands(uv, h, ys[j], ys[j + 1]).into_iter().flatten()
            {
                assert!(b1 > b0 && b1 <= 16, "band {b0}..{b1}");
                dest_rows += b1 - b0;
                for y in b0..b1 {
                    seen[y as usize] += 1;
                }
                if b1 <= h {
                    // 1:1: one source row per destination pixel, starting at
                    // sheet row 4 + dest y.
                    assert!(
                        ((v1 - v0) * 64.0 - (b1 - b0) as f32).abs() < 1e-3,
                        "band {b0}..{b1} must map 1:1, got v {v0}..{v1}"
                    );
                    assert!(((v0 * 64.0) - (4 + b0) as f32).abs() < 1e-3, "{v0} vs row {}", 4 + b0);
                } else {
                    // Clamped band: the sheet's last row (row 15) only.
                    assert!(b0 >= h, "clamp band starts at the sheet bottom: {b0}");
                    assert!((v0 * 64.0 - 15.0).abs() < 1e-3, "{v0} must be row 15");
                    assert!((v1 * 64.0 - 16.0).abs() < 1e-3, "{v1} must be the sheet bottom");
                }
            }
        }
        assert_eq!(dest_rows, 16, "every destination row covered once");
        assert!(seen.iter().all(|&n| n == 1), "no row gaps/overlaps: {seen:?}");
        // Cell 0 (0..5) is a single 1:1 band: 5 px -> 5 source rows.
        let top = slope_clamp_bands(uv, h, 0, 5);
        let (_, _, t0, t1) = top[0].expect("1:1 top band");
        assert!(top[1].is_none());
        assert!(((t1 - t0) * 64.0 - 5.0).abs() < 1e-3);
        // Cell 2 (10..16) splits at 12: rows 14..16 1:1, then row 15 x 4 px.
        let bot = slope_clamp_bands(uv, h, 10, 16);
        let (a0, a1, a_v0, a_v1) = bot[0].expect("1:1 part");
        let (c0, c1, c_v0, c_v1) = bot[1].expect("clamped part");
        assert_eq!((a0, a1, c0, c1), (10, 12, 12, 16));
        assert!(((a_v1 - a_v0) * 64.0 - 2.0).abs() < 1e-3);
        assert!(((c_v1 - c_v0) * 64.0 - 1.0).abs() < 1e-3);
        // Partial-slope rects already fit the sheet (`sy + src_h <= 16`), so
        // they keep the single-quad linear path (no clamp band).
        let partial = slope_uv_at(&l, 0, 1, 0, 6, 10).expect("partial slope column");
        assert!((partial[1] * 64.0 - 6.0).abs() < 1e-4);
        assert!((partial[3] * 64.0 - 16.0).abs() < 1e-4);
        // Production wiring: the slope pass uses the clamp bands while the
        // non-slope strips keep the uniform-body crop.
        let src = include_str!("liquids.rs");
        let behind = &src[src.find("pub(crate) fn draw_tile_liquid_behind(").unwrap()..];
        let behind = &behind[..behind.find("#[cfg(test)]").unwrap()];
        assert!(behind.contains("slope_clamp_bands(uv, h, ys[j], ys[j + 1])"));
        assert!(behind.contains("(h < src_h).then_some(h)"));
        assert!(behind.contains("lookups.liquid_part_uv(tex, src_x, src_y, src_w, h)"));
    }

    /// A07-0206 — `LiquidRenderer.cs:626,636,679` (`DrawNormalLiquids`) and
    /// `:686,697,729` (`DrawShimmer`) plus `TileDrawing.cs:451,461,466`
    /// (`DrawLiquidBehindTiles`) are their own `TileBatch` passes and arm
    /// `SetLayer(0u, 0)` before every visible cell. Under layer stack 0 the
    /// `SortKey = (0 << 16) | textureOrdinal` (`TileBatch.cs:49`) groups the
    /// pass's quads by first-use sheet ordinal instead of row-major cell order.
    #[test]
    fn a07_0206_liquid_passes_arm_layer_zero_per_cell() {
        fn slice<'a>(src: &'a str, start: &str, end: &str) -> &'a str {
            let at = src.find(start).unwrap_or_else(|| panic!("missing {start}"));
            let rest = &src[at..];
            let stop = rest.find(end).unwrap_or_else(|| panic!("missing {end}"));
            &rest[..stop]
        }
        let src = include_str!("liquids.rs").replace("\r\n", "\n");
        let prod = &src[..src.find("#[cfg(test)]").unwrap()];
        // draw_liquids: pass head, per-cell SetLayer(0,0) before any push, tail.
        let liquids = slice(prod, "pub(crate) fn draw_liquids(", "pub(crate) fn draw_shimmer(");
        let head = liquids.find("r.begin_tile_batch();").expect("normal-liquids pass head");
        let gate = liquids
            .find("if d.liquid_type == 3 || (water_only && d.liquid_type != 0) {")
            .expect("type gate");
        let set = liquids.find("r.set_tile_layer(0, 0);").expect("SetLayer(0, 0) per cell");
        let first_push = liquids.find("r.push_sprite(").expect("normal quad push");
        let tail = liquids.find("r.end_tile_batch();").expect("normal-liquids pass tail");
        assert!(head < gate && gate < set && set < first_push && first_push < tail);
        assert_eq!(
            liquids.matches("r.set_tile_layer(0, 0);").count(),
            1,
            "one arm inside the per-cell loop"
        );
        // draw_shimmer: same pass shape, arm after the IsVisible gate.
        let shimmer = slice(prod, "pub(crate) fn draw_shimmer(", "fn pass_vertex_color(");
        let sh_head = shimmer.find("r.begin_tile_batch();").expect("shimmer pass head");
        let sh_gate = shimmer
            .find("if !d.visible || d.liquid_type != 3 || d.src_w <= 0 || d.src_h <= 0 {")
            .expect("shimmer visible gate");
        let sh_set = shimmer.find("r.set_tile_layer(0, 0);").expect("shimmer SetLayer");
        let sh_push = shimmer.find("push_split(r, uv, d, &corners, alpha_q)").expect("shimmer base quad");
        let sh_tail = shimmer.find("r.end_tile_batch();").expect("shimmer pass tail");
        assert!(sh_head < sh_gate && sh_gate < sh_set && sh_set < sh_push && sh_push < sh_tail);
        // DrawLiquidBehindTiles cell walk: own pass, SetLayer(0,0) per cell.
        let behind = slice(prod, "fn draw_behind_tiles_cells(", "pub(crate) fn draw_tile_liquid_behind(");
        let b_head = behind.find("r.begin_tile_batch();").expect("behind pass head");
        let b_set = behind.find("r.set_tile_layer(0, 0);").expect("behind SetLayer");
        let b_push = behind.find("draw_tile_liquid_behind(").expect("behind cell draw");
        let b_tail = behind.find("r.end_tile_batch();").expect("behind pass tail");
        assert!(b_head < b_set && b_set < b_push && b_push < b_tail);
        // The semantics the source pin reproduces (`TileBatch.cs:49,675`):
        // with every push on layer 0, first-use sheet ordinals group the quads
        // (texture B seen first: B=0, A=1) instead of keeping the interleaved
        // cell order; unlayered keys (all 0) keep push order.
        use tr_render::batch::{layer_stack, sort_key, sorted_draw_order};
        let l0 = layer_stack(0, 0);
        let (ord_b, ord_a) = (0u32, 1u32);
        let cell_order = [
            sort_key(l0, ord_b),
            sort_key(l0, ord_a),
            sort_key(l0, ord_b),
            sort_key(l0, ord_a),
        ];
        assert_eq!(sorted_draw_order(&cell_order), vec![0, 2, 1, 3]);
        assert_eq!(sorted_draw_order(&[0, 0, 0, 0]), vec![0, 1, 2, 3]);
    }
}
