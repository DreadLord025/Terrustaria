// Fullscreen post-process filter pass (M1.4-BG-18 phase 2).
//
// WGSL port of the vanilla `ScreenShader.fx` pass *semantics* — the HLSL bytecode
// is not translated (plan §Phase 2 OUT); one WGSL function per pass, selected by
// the uniform `pass_index`, mirroring vanilla's one-Effect-many-passes shape
// (`ScreenShaderData.cs:98-101` binds a pass by name out of the same effect).
// Uniform fields follow `ScreenShaderData.Apply` (`ScreenShaderData.cs:139-187`).

struct FilterParams {
    color: vec4<f32>,             // uColor.xyz (`:143`)
    secondary_color: vec4<f32>,   // uSecondaryColor (`:145`)
    target_pos: vec2<f32>,        // uTargetPosition (`:149`)
    image_offset: vec2<f32>,      // uImageOffset (`:150`)
    image_scale: vec2<f32>,       // _imageScales[0] (`:183`)
    direction: vec2<f32>,         // uDirection (`:155`)
    screen_resolution: vec2<f32>, // uScreenResolution (`:147`)
    screen_position: vec2<f32>,   // uScreenPosition (`:148`)
    image_size: vec2<f32>,        // uImageSize[1] — image dims * scale (`:183`)
    _pad0: vec2<f32>,
    intensity: f32,               // uIntensity (`:153`)
    opacity: f32,                 // uOpacity = CombinedOpacity (`:144`)
    progress: f32,                // uProgress (`:154`)
    time: f32,                    // uTime (`:146`, GlobalTimeWrappedHourly)
    pass_index: u32,              // which pass function runs (vanilla: pass name)
    _pad1: f32,
    _pad2: f32,
    _pad3: f32,
    tint: vec4<f32>,              // Main.ColorOfTheSkies (`FilterManager.cs:172/194`)
};

@group(0) @binding(0) var<uniform> params: FilterParams;
@group(0) @binding(1) var scene_tex: texture_2d<f32>;
@group(0) @binding(2) var scene_sampler: sampler;
@group(0) @binding(3) var noise_tex: texture_2d<f32>;
@group(0) @binding(4) var noise_sampler: sampler;
// Water coverage mask (phase 4): R = 1 where a liquid cell covers the screen
// pixel, same view mapping as the scene (water_mask.wgsl renders it). A 1x1
// zero texture binds when no water is in view. Sampled with `scene_sampler`
// (nearest/clamp).
@group(0) @binding(5) var mask_tex: texture_2d<f32>;

struct VsOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vi: u32) -> VsOut {
    // Fullscreen triangle: (-1,-1), (3,-1), (-1,3). The uv maps every output pixel
    // centre to the same texel centre of the scene texture — nearest sampling at
    // texel centres is what makes the passthrough byte-exact (DW-2.1).
    let x = f32(i32(vi & 1u)) * 4.0 - 1.0;
    let y = f32(i32(vi >> 1u)) * 4.0 - 1.0;
    var out: VsOut;
    out.position = vec4<f32>(x, y, 0.0, 1.0);
    out.uv = vec2<f32>(x, y) * vec2<f32>(0.5, -0.5) + vec2<f32>(0.5, 0.5);
    return out;
}

// Pass 0: pixel-identity passthrough (DW-2.1). Passes 1-7 are the phase-3
// tint/noise subset (`post.rs::PassId`); unported passes resolve here.
fn pass_passthrough(scene: vec4<f32>) -> vec4<f32> {
    return scene;
}

// Piecewise sRGB transfer, matching `sprite.wgsl` (S1-G-4): the scene sample is
// linear and the sRGB target re-encodes the fragment on store, so the
// gamma-space XNA multiply is done as encode -> multiply -> decode.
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

// `Main.ColorOfTheSkies` (`FilterManager.cs:172` intermediate, `:194` final):
// `SpriteBatch.Draw(t, Vector2.Zero, value, Main.ColorOfTheSkies)` multiplies
// the whole screen by the sky colour in gamma space; the no-filter branch
// (`:198`) draws `Color.White`, which is `tint = vec4(1)`.
fn apply_sky_tint(c: vec3<f32>) -> vec3<f32> {
    let gamma = vec3<f32>(srgb_encode(c.r), srgb_encode(c.g), srgb_encode(c.b));
    let product = gamma * params.tint.rgb;
    return vec3<f32>(srgb_decode(product.r), srgb_decode(product.g), srgb_decode(product.b));
}

// The world-pixel coordinate of the fragment: the view uv scaled to the
// unscaled view size plus the view's top-left corner in world pixels
// (`uScreenResolution`/`uScreenPosition`, `ScreenShaderData.cs:147-148`).
// Noise images are sampled at this coordinate divided by `uImageSize` —
// world-anchored, so the pattern sticks while the camera moves — offset by
// the pass's scroll/offset vector.
fn world_px(uv: vec2<f32>) -> vec2<f32> {
    return uv * params.screen_resolution + params.screen_position;
}

// Pass 1: FilterGraveyard — the graveyard mist: a luminance desaturation
// toward uColor weighted by uProgress (= Lerp(0, 0.75, intensity),
// `SceneState.cs:109`), with a distance falloff from uTargetPosition (the
// player center, `:111`) so the tint pools around the player. Approximation
// of the compiled pass (plan A2 — the HLSL bytecode is not translated);
// visual-match port.
fn pass_graveyard(scene: vec4<f32>, uv: vec2<f32>) -> vec4<f32> {
    let radius = max(1.0, 0.5 * params.screen_resolution.y * params.intensity);
    let falloff = 1.0 - min(1.0, distance(world_px(uv), params.target_pos) / radius);
    let amount = params.progress * mix(0.5, 1.0, falloff);
    let lum = dot(scene.rgb, vec3<f32>(0.299, 0.587, 0.114));
    let mist = lum * params.color.rgb;
    return vec4<f32>(mix(scene.rgb, mist, amount), scene.a);
}

// Pass 2: FilterNoir — noise-dithered black-and-white. `Images/NoirNoise`
// (`ScreenEffectInitializer.cs:29`, PointWrap) is bound as the noise image
// for this pass. uIntensity carries the depth/tileColor
// formula (`SceneState.cs:117-125`), uImageOffset the per-tenth-second dither
// jump (`:124`). Approximation (plan A2); no M1 activation path (monolith).
fn pass_noir(scene: vec4<f32>, noise: f32) -> vec4<f32> {
    let lum = dot(scene.rgb, vec3<f32>(1.0 / 3.0));
    let dithered = clamp(lum + (noise - 0.5) * 0.2, 0.0, 1.0);
    return vec4<f32>(
        mix(scene.rgb, vec3<f32>(dithered), clamp(params.intensity, 0.0, 1.0)),
        scene.a,
    );
}

// Pass 3: FilterBloodMoon — the UseColor matrix (2, -0.8, -0.6) applied per
// channel (`ScreenEffectInitializer.cs:27`): red boosted, green/blue crushed,
// mixed toward the result by uOpacity (the depth fade × 0.75 of
// `BloodMoonScreenShaderData.Update` times the fade opacity). Approximation
// (plan A2).
fn pass_blood_moon(scene: vec4<f32>) -> vec4<f32> {
    let tinted = clamp(scene.rgb * params.color.rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4<f32>(
        mix(scene.rgb, tinted, clamp(params.opacity, 0.0, 1.0)),
        scene.a,
    );
}

// Passes 4/5 (FilterSandstormForeground/Background) and 6/7
// (FilterBlizzardForeground/Background): one storm body. The noise image is
// sampled at the world-pixel coordinate over uImageSize (dims × scale — the
// Blizzard's (3, 0.75) stretches it into streaks), scrolled by uTargetPosition
// (the shader's `_texturePosition`, forced at Apply time by both shader
// classes), lerping uSecondaryColor → uColor by the noise value and mixing
// into the scene at noise-weighted uIntensity × uOpacity. The driver picks
// whichever of the pair carries the larger effective opacity (the foreground
// Filter in the open, the background overlay behind backwalls — the vanilla
// pair cross-fades by exactly those terms). Approximation (plan A2).
fn pass_storm(scene: vec4<f32>, noise: f32) -> vec4<f32> {
    let sand = mix(params.secondary_color.rgb, params.color.rgb, noise);
    let cover = clamp(noise * params.intensity, 0.0, 1.0) * clamp(params.opacity, 0.0, 1.0);
    return vec4<f32>(mix(scene.rgb, sand, cover), scene.a);
}

// Distortion passes (phase 4) displace the scene lookup instead of tinting the
// result: they return the uv the scene is sampled at. Offsets are in world
// pixels (zoom-invariant, like the world-anchored noise) divided by the view
// size. The compiled `FilterHeatDistortion`/`FilterWaterDistortion` HLSL is not
// translated — amplitudes and scroll rates are visual approximations (plan A2).
const HEAT_AMPLITUDE_PX: f32 = 1.5;
const WATER_AMPLITUDE_PX: f32 = 2.0;
// S1-G-6: the Moon Lord ritual shake's displacement scale. The compiled
// `FilterMoonLordShake` HLSL is not translated (the phase-4 rule) — the
// amplitude is the port's, the intensity is the source's.
const MOON_LORD_AMPLITUDE_PX: f32 = 6.0;
// Pass 13's baked colour: the `FilterMoonLord` row never calls `UseColor`
// (`ScreenEffectInitializer.cs:22-24`), so the precompiled pass carries its own
// red; this hue is the port's stand-in for it.
const MOON_LORD_TINT: vec3<f32> = vec3<f32>(0.85, 0.18, 0.22);

// Pass 8: FilterHeatDistortion — the whole view shimmers. Two decorrelated
// reads of the noise image (scrolling upward with uTime) give a 2-D offset
// scaled by uIntensity (`SceneState.cs:145-160`, 0..4) and the fade uOpacity.
fn heat_uv(uv: vec2<f32>) -> vec2<f32> {
    let p = world_px(uv) / params.image_size;
    let scroll = vec2<f32>(0.0, -params.time * 0.15);
    let nx = textureSampleLevel(noise_tex, noise_sampler, p + scroll, 0.0).r;
    let ny = textureSampleLevel(
        noise_tex, noise_sampler, p.yx * 1.37 + vec2<f32>(0.31, 0.0) + scroll, 0.0,
    ).r;
    let off_px = (vec2<f32>(nx, ny) - 0.5) * 2.0 * HEAT_AMPLITUDE_PX
        * params.intensity * clamp(params.opacity, 0.0, 1.0);
    return uv + off_px / params.screen_resolution;
}

// Pass 9: FilterWaterDistortion — only pixels the water mask covers wobble.
// uProgress is the `WaterShaderData._progress` clock (`WaterShaderData.cs:126`)
// that scrolls the noise; uIntensity is the wind/rain/depth value of
// `SceneState.cs:128-132` (0..2.5). Branch-free so the sample stays in uniform
// control flow: the offset is multiplied by the 0/1 mask.
fn water_uv(uv: vec2<f32>) -> vec2<f32> {
    let m = textureSampleLevel(mask_tex, scene_sampler, uv, 0.0).r;
    let p = world_px(uv) / params.image_size * 4.0;
    let t = params.progress * 0.1;
    let nx = textureSampleLevel(noise_tex, noise_sampler, p + vec2<f32>(t, 0.0), 0.0).r;
    let ny = textureSampleLevel(
        noise_tex, noise_sampler, p.yx + vec2<f32>(0.5, t * 0.7), 0.0,
    ).r;
    let off_px = (vec2<f32>(nx, ny) - 0.5) * 2.0 * WATER_AMPLITUDE_PX
        * params.intensity * clamp(params.opacity, 0.0, 1.0);
    return uv + off_px / params.screen_resolution * ceil(m);
}

// Pass 10: FilterMoonLordShake — the Moon Lord ritual's screen shake
// (S1-G-6). The compiled `FilterMoonLordShake` HLSL is not translated (the
// phase-4 rule): the port's approximation is the phase-4 distortion shape —
// two decorrelated noise lookups displace the whole view, scaled by
// `uIntensity` (the `Main.cs:64977-64979` countdown formula the tick driver
// feeds). W4-d70: `uTargetPosition` now carries the live
// `UpdateMoonLordIndex` anchor (`MoonLordScreenShaderData.cs:20-79`, the
// core/deathray-eye/despawn-fade position) — the driver feeds it through
// `build_params`; this approximation does not read it (the compiled pass's
// anchor-relative falloff is untranslated), so the shake stays whole-view.
fn moon_lord_uv(uv: vec2<f32>) -> vec2<f32> {
    let p = world_px(uv) / params.image_size * 8.0;
    let t = params.time * 10.0;
    let nx = textureSampleLevel(noise_tex, noise_sampler, p + vec2<f32>(t, 0.0), 0.0).r;
    let ny = textureSampleLevel(
        noise_tex, noise_sampler, p.yx + vec2<f32>(0.5, t * 0.9), 0.0,
    ).r;
    let off_px = (vec2<f32>(nx, ny) - 0.5) * 2.0 * MOON_LORD_AMPLITUDE_PX
        * params.intensity * clamp(params.opacity, 0.0, 1.0);
    return uv + off_px / params.screen_resolution;
}

// Pass 11: FilterTower — the celestial-pillar screen wash. The initializer rows
// carry the pillar colour and a 0.3-0.5 `UseOpacity`
// (`ScreenEffectInitializer.cs:14-17`), and `SceneState.cs:81-84` feeds the
// pillar's live position as `uTargetPosition` (`UseTargetPosition(
// activationSource)`, `SceneState.cs:341`), so the wash pools around the
// pillar. The precompiled `FilterTower` HLSL is not translated (plan A2): the
// per-channel multiply shape follows the `uColor` values (the BloodMoon row's
// `(2, -0.8, -0.6)` is only meaningful as a multiply), and the radial falloff
// with its half-strength floor is the port's.
fn pass_tower(scene: vec4<f32>, uv: vec2<f32>) -> vec4<f32> {
    let radius = max(1.0, 0.5 * params.screen_resolution.y);
    let falloff = 1.0 - min(1.0, distance(world_px(uv), params.target_pos) / radius);
    // The filter only runs while the player is close enough to the pillar, so
    // the wash keeps at least half its opacity away from the anchor.
    let amount = clamp(params.opacity, 0.0, 1.0) * (0.5 + 0.5 * falloff);
    let tinted = clamp(scene.rgb * params.color.rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4<f32>(mix(scene.rgb, tinted, amount), scene.a);
}

// Pass 12: FilterMiniTower — the monolith tint: the same per-channel colour
// multiply, flat over the view. The monolith rows pass no activation source
// (`SceneState.cs:87-91` -> `UseTargetPosition(default)`, i.e. Zero), so a
// distance falloff would key on the world origin instead of the monolith.
// Approximation (plan A2).
fn pass_mini_tower(scene: vec4<f32>) -> vec4<f32> {
    let tinted = clamp(scene.rgb * params.color.rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4<f32>(
        mix(scene.rgb, tinted, clamp(params.opacity, 0.0, 1.0)),
        scene.a,
    );
}

// Pass 13: FilterMoonLord — the Moon Lord's screen wash. `MoonLordScreenShader
// Data.Apply` (`:92`) fades it by `Utils.Remap(Distance(anchor, scene
// centre), 4000, 8000, 1, 0)` and points `uTargetPosition` at the tracked core
// (`:93`), so the tint pools on the boss. The red multiply stands in for the
// precompiled pass (that shader never calls `UseColor`, so `uColor` stays One)
// and the wobble is the ritual shake's noise shape scaled by the same fade —
// both are the port's, the anchor falloff is the source's.
fn pass_moon_lord(uv: vec2<f32>) -> vec4<f32> {
    let strength = clamp(
        (8000.0 - distance(world_px(uv), params.target_pos)) / 4000.0, 0.0, 1.0,
    );
    let amount = clamp(params.opacity, 0.0, 1.0) * strength;
    let p = world_px(uv) / params.image_size * 8.0;
    let t = params.time * 10.0;
    let nx = textureSampleLevel(noise_tex, noise_sampler, p + vec2<f32>(t, 0.0), 0.0).r;
    let ny = textureSampleLevel(
        noise_tex, noise_sampler, p.yx + vec2<f32>(0.5, t * 0.9), 0.0,
    ).r;
    let off_px = (vec2<f32>(nx, ny) - 0.5) * 2.0 * MOON_LORD_AMPLITUDE_PX * amount;
    // Explicit level 0: the scene is single-mip, and `textureSampleLevel` has
    // no uniform-control-flow requirement inside the pass switch.
    let scene = textureSampleLevel(
        scene_tex, scene_sampler, uv + off_px / params.screen_resolution, 0.0,
    );
    let tinted = clamp(scene.rgb * MOON_LORD_TINT, vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4<f32>(mix(scene.rgb, tinted, amount), scene.a);
}

// Passes 14-22 (c32185-c32189): the remaining initializer pass bodies. The
// compiled `ScreenShader.fx` HLSL is not translated (plan A2) — these are
// visual-match approximations driven by the same `ScreenShaderData` parameters
// the initializer rows set (`ScreenEffectInitializer.cs:26-48`).
fn pass_invert(scene: vec4<f32>) -> vec4<f32> {
    return vec4<f32>(
        vec3<f32>(1.0) - clamp(scene.rgb, vec3<f32>(0.0), vec3<f32>(1.0)),
        scene.a,
    );
}

fn pass_sepia(scene: vec4<f32>, noise: f32) -> vec4<f32> {
    let lum = dot(scene.rgb, vec3<f32>(0.299, 0.587, 0.114));
    let sepia = vec3<f32>(1.2, 1.0, 0.8) * lum + (params.color.rgb - vec3<f32>(0.0)) * params.progress;
    let amount = clamp(
        (clamp(params.intensity, 0.0, 1.4) / 1.4 + (noise - 0.5) * 0.05) * clamp(params.opacity, 0.0, 1.0),
        0.0,
        1.0,
    );
    return vec4<f32>(mix(scene.rgb, clamp(sepia, vec3<f32>(0.0), vec3<f32>(1.0)), amount), scene.a);
}

fn pass_crystal_color(scene: vec4<f32>) -> vec4<f32> {
    let tinted = clamp(scene.rgb * params.color.rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    let amount = clamp(params.opacity * params.intensity, 0.0, 1.0);
    return vec4<f32>(mix(scene.rgb, tinted, amount), scene.a);
}

fn pass_crystal_vortex(uv: vec2<f32>, noise: f32) -> vec4<f32> {
    let d = uv - vec2<f32>(0.5, 0.5);
    let angle = (noise - 0.5) * 0.6 * clamp(params.intensity, 0.0, 1.0)
        * clamp(params.opacity, 0.0, 1.0);
    let cs = vec2<f32>(cos(angle), sin(angle));
    let r = vec2<f32>(d.x * cs.x - d.y * cs.y, d.x * cs.y + d.y * cs.x);
    let spun = clamp(vec2<f32>(0.5, 0.5) + r, vec2<f32>(0.0), vec2<f32>(1.0));
    return textureSampleLevel(scene_tex, scene_sampler, spun, 0.0);
}

fn pass_crystal_win(scene: vec4<f32>) -> vec4<f32> {
    let amount = clamp(params.opacity, 0.0, 1.0) * 0.35;
    return vec4<f32>(mix(scene.rgb, vec3<f32>(1.0), amount), scene.a);
}

fn pass_test(scene: vec4<f32>) -> vec4<f32> {
    let lum = dot(scene.rgb, vec3<f32>(0.299, 0.587, 0.114));
    let q = floor(lum * 4.0) / 4.0;
    return vec4<f32>(mix(scene.rgb, vec3<f32>(q), 0.5), scene.a);
}

fn pass_test2(scene: vec4<f32>, uv: vec2<f32>) -> vec4<f32> {
    let scan = 0.85 + 0.15 * sin(uv.y * params.screen_resolution.y * 3.14159265);
    let d = uv - vec2<f32>(0.5, 0.5);
    let vig = clamp(1.0 - dot(d, d) * 1.4, 0.0, 1.0);
    let rgb = scene.rgb * vec3<f32>(1.05, 1.0, 0.9) * (scan * (0.6 + 0.4 * vig));
    return vec4<f32>(clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0)), scene.a);
}

fn pass_crt(scene: vec4<f32>, uv: vec2<f32>) -> vec4<f32> {
    let scan = 0.8 + 0.2 * sin(uv.y * params.screen_resolution.y * 3.14159265);
    let d = uv - vec2<f32>(0.5, 0.5);
    let vig = clamp(1.0 - dot(d, d) * 1.6, 0.0, 1.0);
    let rgb = scene.rgb * scan * (0.55 + 0.45 * vig) * vec3<f32>(0.9, 1.0, 1.1);
    return vec4<f32>(clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0)), scene.a);
}

fn pass_test3(scene: vec4<f32>, noise: f32) -> vec4<f32> {
    let f = step(0.5, noise);
    return vec4<f32>(mix(scene.rgb, scene.bgr, 0.35 * f), scene.a);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    // Passes 0-7 sample the scene at `in.uv` exactly (byte-identical to the
    // phase-2/3 shader); only the distortion passes move the lookup.
    var scene_uv = in.uv;
    switch params.pass_index {
        case 8u: {
            scene_uv = heat_uv(in.uv);
        }
        case 9u: {
            scene_uv = water_uv(in.uv);
        }
        case 10u: {
            scene_uv = moon_lord_uv(in.uv);
        }
        default: {}
    }
    let scene = textureSample(scene_tex, scene_sampler, scene_uv);
    // The storm scroll (uTargetPosition) and the Noir dither (uImageOffset)
    // sample the same noise image at different offsets; both are uniform-flow
    // samples so the pass switch can consume either.
    // A07-0130 / SandstormShaderData.cs:16-29, BlizzardShaderData.cs:24-35:
    // the storm shaders feed `_texturePosition` (a world-pixel scroll, wrapped
    // +-10) through `UseTargetPosition`, so it joins the world-pixel coordinate
    // BEFORE the uImageSize division — not as a uv-space offset after it.
    let storm_noise = textureSample(
        noise_tex,
        noise_sampler,
        (world_px(in.uv) + params.target_pos) / params.image_size,
    ).r;
    let noir_noise = textureSample(
        noise_tex,
        noise_sampler,
        world_px(in.uv) / params.image_size + params.image_offset,
    ).r;
    var result: vec4<f32>;
    switch params.pass_index {
        case 1u: {
            result = pass_graveyard(scene, in.uv);
        }
        case 2u: {
            result = pass_noir(scene, noir_noise);
        }
        case 3u: {
            result = pass_blood_moon(scene);
        }
        case 4u, 5u, 6u, 7u: {
            result = pass_storm(scene, storm_noise);
        }
        case 11u: {
            result = pass_tower(scene, in.uv);
        }
        case 12u: {
            result = pass_mini_tower(scene);
        }
        case 13u: {
            result = pass_moon_lord(in.uv);
        }
        case 14u: {
            result = pass_invert(scene);
        }
        case 15u: {
            result = pass_sepia(scene, noir_noise);
        }
        case 16u: {
            result = pass_crystal_color(scene);
        }
        case 17u: {
            result = pass_crystal_vortex(in.uv, noir_noise);
        }
        case 18u: {
            result = pass_crystal_win(scene);
        }
        case 19u: {
            result = pass_test(scene);
        }
        case 20u: {
            result = pass_test2(scene, in.uv);
        }
        case 21u: {
            result = pass_crt(scene, in.uv);
        }
        case 22u: {
            result = pass_test3(scene, noir_noise);
        }
        default: {
            result = pass_passthrough(scene);
        }
    }
    return vec4<f32>(apply_sky_tint(result.rgb), result.a);
}
