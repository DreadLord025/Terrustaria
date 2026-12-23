struct Globals {
    screen: vec2<f32>,
    cam: vec2<f32>,
    zoom: f32,
    time: f32,
    aberration: f32,
    _pad: f32,
    texel: vec2<f32>,
};

@group(0) @binding(0) var<uniform> globals: Globals;
@group(0) @binding(1) var atlas: texture_2d<f32>;
@group(0) @binding(2) var atlas_sampler: sampler;
@group(0) @binding(3) var<uniform> dyes: array<DyeParam, 128>;
/// The retail font glyph pages (`Fonts/*.xnb`, shipped DXT3 = BC2) packed into
/// 8192x8192 layers; instances pick a layer with `layer`'s `FONT_LAYER` bit set.
@group(0) @binding(4) var fonts: texture_2d_array<f32>;
/// The multi-page RGBA atlas (`fix13`): one array layer per packed page. Page 0
/// stays on `atlas` (binding 1); pages 1..n are sampled through this array with
/// the instance's page index.
@group(0) @binding(5) var atlas_pages: texture_2d_array<f32>;

/// Bit 31 of `Instance.layer` (`sprite.rs::FONT_LAYER`): the instance samples
/// the font array instead of the main atlas pages.
const FONT_LAYER: u32 = 0x80000000u;

/// Bit 31 of `Instance.dye` (`sprite.rs::DYE_SILHOUETTE`): the flat `ColorOnly`
/// silhouette pass (`AnOutlinedDrawRenderTargetContent.cs:25/:37/:57`).
const DYE_SILHOUETTE: u32 = 0x80000000u;

/// Bit 30 of `Instance.dye` (`sprite.rs::DYE_TILE_PAINT`): the low 30 bits are
/// a tile-paint id (the display doll's `skinDyePacked`, `TEDisplayDoll.cs:496`)
/// drawn through `paint_recolor` instead of an armor-dye slot.
const DYE_TILE_PAINT: u32 = 0x40000000u;

/// One dye row (`sprite.rs`'s `DyeParam`): the pass mode, the C#
/// `_uSaturation` and the two colors — the CPU constants `DyeInitializer`
/// bakes at `BindShader` time (`DyeInitializer.cs:9-140`), folded onto the
/// port's deduped slots.
struct DyeParam {
    mode: u32,
    sat: f32,
    _pad1: u32,
    _pad2: u32,
    color: vec4<f32>,
    secondary: vec4<f32>,
}

struct Instance {
    @location(0) pos: vec2<f32>,
    @location(1) size: vec2<f32>,
    @location(2) uv0: vec2<f32>,
    @location(3) uv1: vec2<f32>,
    @location(4) color: vec4<f32>,
    @location(5) rot: f32,
    /// `PaintID` (0 = unpainted); see `paint_recolor`.
    @location(6) paint: f32,
    /// The armor-dye slot (0 = plain): 1-based index into the `dyes` table —
    /// the per-instance channel for `DrawData.shader`
    /// (`PlayerDrawHelper.SetShaderForData`, `PlayerDrawHelper.cs:29-60`).
    @location(7) dye: u32,
    /// Which texture/page to sample: 0 = the main atlas page 0 (binding 1),
    /// 1..n = a multi-page atlas layer (binding 5), or `FONT_LAYER | k` = font
    /// array layer k. Map/target composites also ride 0 (their bind group
    /// substitutes its own `texture_2d` for binding 1).
    @location(8) layer: u32,
    /// The UI scissor rect `[x, y, w, h]` in framebuffer pixels at push time
    /// (`UIElement.cs:222-237`'s `OverflowHidden`); `clip.rs::NO_CLIP` leaves
    /// everything visible. Applied as a fragment discard — the instanced
    /// pipeline has one draw call, so XNA's device scissor becomes a per-instance
    /// pixel mask.
    @location(9) clip: vec4<f32>,
    /// The blend batch tag (`sprite.rs`'s `BlendMode`, S1-G-3): consumed on
    /// the CPU by `draw_blend_runs` to pick the pipeline per contiguous run
    /// — the shader itself is blend-agnostic, exactly like XNA's SpriteBatch
    /// shader under different `Begin` blend states (`Main.cs:27457-27494`).
    @location(10) blend: u32,
    /// J5-11: per-corner vertex colours (TL, TR, BL, BR), `[r, g, b, a]`.
    /// The vertex stage picks the corner matching the quad vertex and the
    /// rasteriser interpolates it across the two triangles — exactly XNA's
    /// `SpriteBatch.Draw(..., VertexColors, ...)` (`Lighting.GetCornerColors`,
    /// `Lighting.cs:287-365`). Flat sprites carry the same colour in all four,
    /// so the pre-J5-11 single-tint output is unchanged.
    @location(11) corner_tl: vec4<f32>,
    @location(12) corner_tr: vec4<f32>,
    @location(13) corner_bl: vec4<f32>,
    @location(14) corner_br: vec4<f32>,
};

struct VsOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    // The paint id is uniform across the quad's corners, so the perspective
    // interpolation returns it exactly.
    @location(2) paint: f32,
    // The dye slot — also corner-uniform; integer varyings need `flat`.
    @location(3) @interpolate(flat) dye: u32,
    // The sprite-local vertical (0 at the top corner, 1 at the bottom), the
    // gradient axis of `Armor*Gradient` (uColor → uSecondaryColor).
    @location(4) grad_v: f32,
    // The texture selector, corner-uniform; integer varyings need `flat`.
    @location(5) @interpolate(flat) layer: u32,
    // The UI scissor rect, corner-uniform (see `Instance.clip`).
    @location(6) clip: vec4<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vi: u32, inst: Instance) -> VsOut {
    // 0---1
    // |  /|
    // 3---2   (two triangles, y grows downwards in world space)
    // c32249: the triangle split matches `TileBatch`'s index list
    // (`TileBatch.cs:411-416` over the `CORNER_OFFSET` order TL, TR, BR, BL
    // at `:95-97`): `(TL, TR, BR) + (TL, BR, BL)`, diagonal TL-BR, so
    // per-corner vertex colours interpolate across the same diagonal as XNA.
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(0.0, 0.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(0.0, 1.0),
    );
    let c = corners[vi];
    // Optional per-sprite rotation around the top-left corner (zero for everything
    // except rain), exactly like XNA's `SpriteBatch.Draw` with origin `Vector2.Zero`.
    let local = c * inst.size;
    let cs = cos(inst.rot);
    let sn = sin(inst.rot);
    let world = inst.pos + vec2<f32>(local.x * cs - local.y * sn, local.x * sn + local.y * cs);
    let screen = (world - globals.cam) * globals.zoom + globals.screen * 0.5;
    let ndc = vec2<f32>(
        screen.x / globals.screen.x * 2.0 - 1.0,
        1.0 - screen.y / globals.screen.y * 2.0,
    );

    var out: VsOut;
    out.position = vec4<f32>(ndc, 0.0, 1.0);
    // Inset by half a texel: at fractional camera positions a sprite edge can
    // land exactly on a pixel centre, and nearest sampling of uv = 1.0 would
    // pick the transparent padding texel outside the source rect (visible as
    // 1 px holes between tiles). Sampling the texel centres avoids that.
    // `globals.texel` is the packed page's texel size (not the virtual grid),
    // so every atlas page — and the layer-0 D2 path — insets by half a texel.
    // Font glyphs bake the inset at build time (their layers carry their own
    // 8192 px texel grid), so the font path skips it.
    if ((inst.layer & FONT_LAYER) == 0u) {
        let half_texel = globals.texel * 0.5;
        out.uv = mix(inst.uv0 + half_texel, inst.uv1 - half_texel, c);
    } else {
        out.uv = mix(inst.uv0, inst.uv1, c);
    }
    // J5-11: the per-corner vertex colour for this quad corner. `c` is the
    // unit quad coordinate (0 = left/top, 1 = right/bottom), mirroring
    // `sprite.rs::select_corner`. When all four corners are equal (every
    // pre-J5-11 flat push stores `color` in all four), read `inst.color`
    // directly so the flat path is bit-for-bit the old single-tint output;
    // otherwise feed the corner matching this vertex and let the rasteriser
    // interpolate it across the two triangles.
    let flat = all(inst.corner_tl == inst.corner_tr)
        && all(inst.corner_tl == inst.corner_bl)
        && all(inst.corner_tl == inst.corner_br);
    var corner_color: vec4<f32>;
    if (flat) {
        corner_color = inst.color;
    } else if (c.y < 0.5) {
        if (c.x < 0.5) {
            corner_color = inst.corner_tl;
        } else {
            corner_color = inst.corner_tr;
        }
    } else {
        if (c.x < 0.5) {
            corner_color = inst.corner_bl;
        } else {
            corner_color = inst.corner_br;
        }
    }
    out.color = corner_color;
    out.paint = inst.paint;
    out.dye = inst.dye;
    out.layer = inst.layer;
    out.grad_v = c.y;
    out.clip = inst.clip;
    return out;
}

// The sRGB EOTF — the exact piecewise `IEC 61966-2-1` curve, not the
// `pow(x, 2.2)` shortcut (S1-G-4, research/41 D-5). The atlas view
// (`sprite.rs:162`) and the swapchain both use `Rgba8UnormSrgb`, so the GPU
// decodes the stored bytes with THIS curve and re-encodes the fragment with
// its exact inverse; the shader's colour algebra (the tint's pre-linearisation,
// the paint/dye constants, the negative-paint inversion) must talk to the same
// curve to land on the vanilla's byte multiplies.
fn srgb_decode(c: f32) -> f32 {
    if (c <= 0.04045) {
        return c / 12.92;
    }
    return pow((c + 0.055) / 1.055, 2.4);
}

fn srgb_encode(c: f32) -> f32 {
    if (c <= 0.0031308) {
        return c * 12.92;
    }
    return 1.055 * pow(c, 1.0 / 2.4) - 0.055;
}

fn srgb_decode_rgb(c: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(srgb_decode(c.r), srgb_decode(c.g), srgb_decode(c.b));
}

fn srgb_encode_rgb(c: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(srgb_encode(c.r), srgb_encode(c.g), srgb_encode(c.b));
}

fn paint_rgb(pid: u32) -> vec3<f32> {
    var table = array<vec3<f32>, 32>(
        vec3<f32>(1.0),
        vec3<f32>(1.0, 0.0, 0.0),
        vec3<f32>(1.0, 0.498, 0.0),
        vec3<f32>(1.0, 1.0, 0.0),
        vec3<f32>(0.498, 1.0, 0.0),
        vec3<f32>(0.0, 1.0, 0.0),
        vec3<f32>(0.0, 1.0, 0.498),
        vec3<f32>(0.0, 1.0, 1.0),
        vec3<f32>(0.0, 0.498, 1.0),
        vec3<f32>(0.0, 0.0, 1.0),
        vec3<f32>(0.498, 0.0, 1.0),
        vec3<f32>(1.0, 0.0, 1.0),
        vec3<f32>(1.0, 0.0, 0.498),
        vec3<f32>(1.0, 0.0, 0.0),
        vec3<f32>(1.0, 0.498, 0.0),
        vec3<f32>(1.0, 1.0, 0.0),
        vec3<f32>(0.498, 1.0, 0.0),
        vec3<f32>(0.0, 1.0, 0.0),
        vec3<f32>(0.0, 1.0, 0.498),
        vec3<f32>(0.0, 1.0, 1.0),
        vec3<f32>(0.0, 0.498, 1.0),
        vec3<f32>(0.0, 0.0, 1.0),
        vec3<f32>(0.498, 0.0, 1.0),
        vec3<f32>(1.0, 0.0, 1.0),
        vec3<f32>(1.0, 0.0, 0.498),
        vec3<f32>(0.294, 0.294, 0.294),
        vec3<f32>(1.0),
        vec3<f32>(0.686, 0.686, 0.686),
        vec3<f32>(1.0, 0.698, 0.490),
        vec3<f32>(0.098, 0.098, 0.098),
        vec3<f32>(0.784, 0.784, 0.784),
        vec3<f32>(1.0),
    );
    return table[pid];
}

// `TilePaintSystemV2`'s baked recolor (`TilePaintSystemV2.cs:43-51`): a
// per-(type, style, paint) recolored copy of the same texture frame. The
// vanilla recolor runs as compiled HLSL passes (the .fx source is not part
// of the decompile); this port shades in the sRGB domain — the paint hue
// washes the texel while its luminance carries the texture detail.
// Negative paint inverts the pixel; illuminant (31) draws unpainted (the
// vanilla pass 0) and glows through the light path.
fn paint_recolor(tex: vec4<f32>, pid: u32) -> vec4<f32> {
    if (pid == 0u) {
        return tex;
    }
    if (pid == 30u) {
        // The vanilla inverts the sRGB byte (`255 - tex_byte`); in this
        // shader's linear samples the exact form is decode(1 - encode(tex)),
        // which round-trips to the same byte (S1-G-4).
        return vec4<f32>(srgb_decode_rgb(vec3<f32>(1.0) - srgb_encode_rgb(tex.rgb)), tex.a);
    }
    if (pid == 31u) {
        return tex;
    }
    let lum = dot(tex.rgb, vec3<f32>(0.299, 0.587, 0.114));
    // `paint_rgb` holds the sRGB bytes of `WorldGen.paintColor`
    // (`WorldGen.cs:43921`); the samples are linear (the sRGB atlas view
    // decoded them), so the constant decodes with the same curve. The wash
    // itself stays the documented reconstruction (the vanilla's compiled
    // pass is not in the decompile — ANALYSIS "Paint recolour").
    return vec4<f32>(srgb_decode_rgb(paint_rgb(pid)) * lum, tex.a);
}

// The armor-dye passes. The vanilla effect compiles from `Main.Assets[
// "PixelShader"]` and the .fx bytecode is not in the decompile, so the pass
// bodies are reconstructions (docs/ANALYSIS.md "Dye pass coverage"). C# keeps
// one `ArmorShaderData` per `BindShader` call (`ArmorShaderDataSet.cs:14-19`),
// so `DyeParam.mode` carries the pass identity (`dye::dye_mode`, 1..=41) and
// distinct passes never share a row:
//   1/2  ArmorColored / ArmorColoredGradient       — luminance wash
//   3/4  ArmorColoredAndBlack[Gradient]            — wash on lit texels, the
//                                                    dark texels stay black
//   5/6  ArmorColoredAndSilverTrim[Gradient]       — wash on colored texels,
//                                                    neutral (silver) texels kept
//   7/8  ArmorBrightnessColored / BrightnessGradient — texel × dye color
//   9/10/11/13 rainbow family                      — time-cycled hue
//   19   ArmorInvert                               — inverted texel
//   32   ColorOnly                                 — flat uColor silhouette
//   rest (12, 14..18, 20..31, 33..41)              — wash with the binding's
//                                                    C# uColor/uSecondaryColor
// C# `ArmorShaderData.Apply` uploads `_uSaturation` every draw
// (`ArmorShaderData.cs:78`); the unavailable vanilla HLSL saturates the dye
// color about its luminance, reconstructed here as `mix(gray, color, sat)`
// clamped to [0,1] before the wash (s > 1 saturates further).
fn dye_saturate(col: vec3<f32>, sat: f32) -> vec3<f32> {
    let luma = dot(col, vec3<f32>(0.299, 0.587, 0.114));
    return clamp(mix(vec3<f32>(luma), col, sat), vec3<f32>(0.0), vec3<f32>(1.0));
}

/// hsv → rgb for the rainbow family (hue in [0, 1)).
fn dye_hsv(h: f32) -> vec3<f32> {
    let p = abs(fract(vec3<f32>(h) + vec3<f32>(1.0, 2.0 / 3.0, 1.0 / 3.0)) * 6.0 - vec3<f32>(3.0));
    return clamp(p - vec3<f32>(1.0), vec3<f32>(0.0), vec3<f32>(1.0));
}

fn dye_recolor(tex: vec4<f32>, dye: u32, grad_v: f32) -> vec4<f32> {
    if (dye == 0u) {
        return tex;
    }
    let p = dyes[min(dye - 1u, 127u)];
    let lum = dot(tex.rgb, vec3<f32>(0.299, 0.587, 0.114));
    let prim = p.color.rgb;
    let sec = p.secondary.rgb;
    // The dye colors are baked sRGB bytes (`DyeInitializer`); the samples are
    // linear, so the constants decode with the same curve as the paint wash
    // (S1-G-4). The reconstruction itself stays documented as approximate —
    // the vanilla's compiled effect is not in the decompile.
    // 1/2 Colored / ColoredGradient.
    if (p.mode == 1u || p.mode == 2u) {
        let c = dye_saturate(select(prim, mix(prim, sec, grad_v), p.mode == 2u), p.sat);
        return vec4<f32>(srgb_decode_rgb(c) * lum, tex.a);
    }
    // 3/4 ColoredAndBlack[Gradient]: dark texels stay black, lit texels wash.
    if (p.mode == 3u || p.mode == 4u) {
        let c = dye_saturate(select(prim, mix(prim, sec, grad_v), p.mode == 4u), p.sat);
        let lit = step(0.04, lum);
        return vec4<f32>(srgb_decode_rgb(c) * lum * lit, tex.a);
    }
    // 5/6 ColoredAndSilverTrim[Gradient]: neutral (low-chroma) texels keep
    // their silver texel, colored texels take the wash.
    if (p.mode == 5u || p.mode == 6u) {
        let c = dye_saturate(select(prim, mix(prim, sec, grad_v), p.mode == 6u), p.sat);
        let mx = max(tex.r, max(tex.g, tex.b));
        let mn = min(tex.r, min(tex.g, tex.b));
        let trim = 1.0 - smoothstep(0.02, 0.08, mx - mn);
        let washed = srgb_decode_rgb(c) * lum;
        return vec4<f32>(mix(washed, tex.rgb, trim), tex.a);
    }
    // 7/8 BrightnessColored / BrightnessGradient: the dye color multiplies the
    // texel (Silver Dye = white = the original texture brightened).
    if (p.mode == 7u || p.mode == 8u) {
        let c = dye_saturate(select(prim, mix(prim, sec, grad_v), p.mode == 8u), p.sat);
        return vec4<f32>(
            clamp(tex.rgb * srgb_decode_rgb(c), vec3<f32>(0.0), vec3<f32>(1.0)),
            tex.a,
        );
    }
    // 9/10/11/13 rainbow family: hue cycles with the game clock
    // (`Main.GlobalTimeWrappedHourly` → `uTime`, `ArmorShaderData.cs:80`).
    if (p.mode == 9u || p.mode == 10u || p.mode == 11u || p.mode == 13u) {
        let rainbow = dye_hsv(fract(globals.time * 0.25 + grad_v));
        if (p.mode == 10u) {
            return vec4<f32>(clamp(tex.rgb * rainbow, vec3<f32>(0.0), vec3<f32>(1.0)), tex.a);
        }
        if (p.mode == 11u) {
            return vec4<f32>(srgb_decode_rgb(rainbow * 0.4) * lum, tex.a);
        }
        return vec4<f32>(srgb_decode_rgb(rainbow) * lum, tex.a);
    }
    // 19 ArmorInvert: the sRGB byte inverts (`255 - byte`), like negative paint.
    if (p.mode == 19u) {
        return vec4<f32>(srgb_decode_rgb(vec3<f32>(1.0) - srgb_encode_rgb(tex.rgb)), tex.a);
    }
    // 32 ColorOnly: flat uColor silhouette (`ContentSamples.ColorOnlyShaderIndex`).
    if (p.mode == 32u) {
        let c = dye_saturate(prim, p.sat);
        return vec4<f32>(srgb_decode_rgb(c) * tex.a, tex.a);
    }
    // 17 TeamArmorShaderData (`DyeInitializer.cs:92`): with no multiplayer
    // team C# applies its "Default" pass (`TeamArmorShaderData.cs:36-39`),
    // which leaves the texel untouched; the port has no team-colour feed, so
    // this pass keeps the plain texel rather than a white wash.
    if (p.mode == 17u) {
        return tex;
    }
    // Remaining `LoadArmorDyes` passes (12, 14..16, 18, 20..31, 33..41): no HLSL in
    // the decompile — wash with the binding's C# colors (`uSecondaryColor`
    // only when the binding sets one; the default is white, `ArmorShaderData
    // .cs:10-12`) so the sprite is tinted instead of plain.
    let c = dye_saturate(select(prim, mix(prim, sec, grad_v), any(sec != prim)), p.sat);
    return vec4<f32>(srgb_decode_rgb(c) * lum, tex.a);
}

/// One sample helper for all three paths: page 0 rides the single-layer D2
/// binding (which the map / render-target composites also use with their own
/// view), pages 1.. are the multi-page atlas array, and the font pages are a
/// separate array under the `FONT_LAYER` tag. `textureSampleLevel` (explicit
/// LOD 0) is legal in non-uniform control flow, unlike `textureSample`; the
/// textures have no mips, so the result is identical.
fn sample_tex(uv: vec2<f32>, layer: u32) -> vec4<f32> {
    if ((layer & FONT_LAYER) != 0u) {
        return textureSampleLevel(fonts, atlas_sampler, uv, i32(layer & 0x7fffffffu), 0.0);
    }
    if (layer == 0u) {
        return textureSampleLevel(atlas, atlas_sampler, uv, 0.0);
    }
    return textureSampleLevel(atlas_pages, atlas_sampler, uv, i32(layer), 0.0);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    // The `OverflowHidden` scissor (`UIElement.cs:222-237`): XNA's device
    // scissor test discards fragments outside the rect; this pipeline batches
    // the whole interface into one draw, so the rect rides the instance and the
    // test happens per fragment. `@builtin(position)` is framebuffer space with
    // a top-left origin (y grows downwards), the same space `clip` is in.
    let p = in.position.xy;
    if (p.x < in.clip.x || p.y < in.clip.y || p.x >= in.clip.x + in.clip.z || p.y >= in.clip.y + in.clip.w) {
        discard;
    }
    var tex = sample_tex(in.uv, in.layer);
    // `BlendState.AlphaBlend` is (One, OneMinusSrcAlpha), so an alpha-0 texel
    // still ADDS its rgb (tile flames / shimmer glows baked into a layer
    // target as `Color(200,200,200,0)`). Only a texel with no rgb either is a
    // true no-op; discarding it keeps the optimization without dropping
    // additive content on the target composites (`Main.cs:65050-65051`).
    if (tex.a < 0.01 && max(tex.r, max(tex.g, tex.b)) < 0.01) {
        discard;
    }
    // "Trippy" light mode: split the texture channels horizontally, like the
    // original's glitch lighting.
    if (globals.aberration > 0.0) {
        let d = vec2<f32>(globals.aberration * globals.texel.x, 0.0);
        let r = sample_tex(in.uv + d, in.layer).r;
        let b = sample_tex(in.uv - d, in.layer).b;
        tex = vec4<f32>(r, tex.g, b, tex.a);
    }
    // `WorldGen.paintColor` (`WorldGen.cs:43921-44034`): the sRGB bytes of every
    // paint id. 1-12 are the twelve hues, 13-24 the deep variants (the vanilla
    // shader deepens saturation; this port washes both identically — the
    // compiled HLSL is not in the decompile), 25 black, 26 white, 27 gray,
    // 28 brown, 29 shadow, 30 negative, 31 illuminant (drawn unpainted, like
    // the vanilla pass 0; the glow is light-side).
    // XNA's `BlendState.AlphaBlend` is premultiplied: the rgb source factor is
    // `One`, so a tint with alpha 0 (the tile flames' `Color(200,200,200,0)`)
    // ADDS the texture rgb to the destination instead of fading out. The atlas
    // textures are premultiplied by the XNA content pipeline (a=0 texels are
    // rgb=0, semi-alpha texels satisfy rgb <= a — verified across the asset
    // set), so the fragment must NOT multiply rgb by the alpha here; the
    // pipeline's (One, OneMinusSrcAlpha) factors finish the equation.
    let alpha = tex.a * in.color.a;
    // `ColorOnly` pass (`AnOutlinedDrawRenderTargetContent.cs:25/:37/:57`):
    // the flat tint rgb times the texture alpha only (XNA's `color.rgb * tex.a`
    // byte product, alpha = tex.a * tint.a), ignoring the texture rgb. The
    // outlined map targets bake their radius-2 border ring white this way
    // (`_borderColor = Color.White`, `:13/:57`).
    if ((in.dye & DYE_SILHOUETTE) != 0u) {
        return vec4<f32>(
            srgb_decode_rgb(vec3<f32>(tex.a) * max(in.color.rgb, vec3<f32>(0.0))),
            alpha,
        );
    }
    let tile_paint = (in.dye & DYE_TILE_PAINT) != 0u;
    let dyed = dye_recolor(tex, select(in.dye, 0u, tile_paint), in.grad_v);
    let paint_id = select(u32(in.paint + 0.5), in.dye & 0x3fffffffu, tile_paint);
    let painted = paint_recolor(dyed, paint_id);
    // The SpriteBatch tint: XNA's formats are plain `Color` (no sRGB decode),
    // so the vanilla multiplies the baked texture's sRGB bytes with the tint
    // bytes in gamma space and the backbuffer stores that product raw:
    // `display_byte = tex_byte * tint_byte / 255`. The port's atlas decodes
    // and its swapchain re-encodes, so the fragment carries the product
    // linearised ONCE — `encode(f)` lands on the product byte exactly, which
    // is what `f = srgb_decode(baked_srgb * tint_srgb)` gives (`encode ∘
    // decode` is the identity). Linearising the tint alone
    // (`pow(tint, 2.2)` before S1-G-4, or the piecewise decode of it) solved
    // the wrong equation: `decode(tex) * decode(tint)` ≠ `decode(tex * tint)`
    // — that drifted up to 7 LSB per channel (S1-G-4, research/41 D-5).
    let baked = srgb_encode_rgb(painted.rgb);
    let tint = srgb_decode_rgb(baked * max(in.color.rgb, vec3<f32>(0.0)));
    return vec4<f32>(tint, alpha);
}
