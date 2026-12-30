//! Offscreen scene target + fullscreen filter pass — the post-process infrastructure
//! for screen filters (M1.4-BG-18 phase 2). Vanilla drives `Filters.Scene["…"]` from
//! `SceneState.ApplyVisuals` (`SceneState.cs:68-140`, called from `Update` at `:63`): named passes of one
//! `ScreenShader.fx` effect, parameterised per `ScreenShaderData`.
//!
//! Plan-contract mapping (plan §Phase 2 "Produces" — equivalent structure, allowed
//! by the plan because the app keeps owning the renderer, the swapchain frame and
//! the present/shot-capture flow):
//! - `resize(size)` → [`PostPipeline::resize`]
//! - `render_scene_to_target(draw: impl FnOnce(&mut SpriteRenderer))` →
//!   [`PostPipeline::scene_view`] + the caller's existing [`SpriteRenderer::render`]
//!   (its `view` parameter at `sprite.rs:630` is the plan's "sprite.rs
//!   (цель-параметр)"; PostPipeline does not own the renderer, so the draw closure
//!   form would add an ownership move without hiding anything)
//! - `apply_filter(params, pass, noise)` → [`PostPipeline::apply_filter`], with
//!   [`FilterImages`] as the extensible resource parameter (phase 4 adds the
//!   `water_mask` slot without touching the signature)
//! - `present()` → stays in the app (`frame.rs` presents the frame it owns; the
//!   TR_SHOT capture sits between filter and present, which DW-2.1 compares)
//!
//! Pixel identity (DW-2.1): the offscreen target uses the surface's sRGB format, so
//! the scene pass sRGB-encodes on store, the filter pass samples the sRGB view
//! (decode) and writes through to the sRGB swapchain (encode). The round trip is
//! byte-exact, and the passthrough (`PassId::PASSTHROUGH`, uniform `pass_index` 0)
//! is the identity function of that sample.

use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

use crate::gpu::{Gpu, offscreen_target_on};

/// The subset of the `ScreenShaderData.Apply` parameters
/// (`ScreenShaderData.cs:139-187`) the port's filter passes read, plus the WGSL
/// pass selector. Deliberately not mirrored: `uSceneSize`/`uSceneOffset`
/// (`:151-152`), `uZoom` (`:156`), `uMultiChunkScene` (`:157`), `uImageSize[0]`
/// (`:158`; `CheckCachedParameters` caches all four at `:125-135`) and the
/// per-slot image sizes/samplers of the `_uAssetImages`/`_uCustomImages` loop
/// (`:159-185`). Vanilla's `WaterShaderData.Apply` binds two images: the
/// ripple/distortion buffer at image index 1 (`WaterShaderData.cs:371`, an
/// explicit `UseImage` row carrying `uImageSize[2]`) and
/// `Main.waterTarget.Texture` at image index 2 with `SamplerState.PointClamp`
/// (`WaterShaderData.cs:372` -> device `Textures[3]`/`SamplerStates[3]`/
/// `uImageSize[3]`, `ScreenShaderData.cs:168-183`); `Main.waterTarget` is a
/// `WorldSceneLayerTarget` `RenderTarget2D` in `BackBufferFormat`
/// (`WorldSceneLayerTarget.cs:40`), not an R8 mask. The port sends only the
/// noise image's dims as `image_size` (`uImageSize[1]`) and binds its own
/// single R8 coverage mask at WGSL binding 5 with `scene_sampler` and no
/// per-image size/sampler (see [`FilterImages`] and the docs/ANALYSIS.md
/// WaterDistortion deviation). Field order is the WGSL layout in `post.wgsl`
/// — do not reorder one without the other.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
pub struct FilterParams {
    /// `uColor` (`:143`), vanilla default `Vector3.One` (`:9`).
    pub color: [f32; 4],
    /// `uSecondaryColor` (`:145`), default `One` (`:11`).
    pub secondary_color: [f32; 4],
    /// `uTargetPosition` (`:149`), default `Vector2.One` (`:19`).
    pub target_pos: [f32; 2],
    /// `uImageOffset` (`:150`), default `Zero` (`:25`).
    pub image_offset: [f32; 2],
    /// `_imageScales[0]` (`:183`), default `One` (`:39-44`).
    pub image_scale: [f32; 2],
    /// `uDirection` (`:155`), default `(0, 1)` (`:21`).
    pub direction: [f32; 2],
    /// `uScreenResolution` (`:147`) = `UnscaledScreenSize` (`:96`).
    pub screen_resolution: [f32; 2],
    /// `uScreenPosition` (`:148`): the port's scene target is unpadded
    /// (surface-sized, unlike C#'s `offScreenRange`-padded target, `Main.cs:59802`),
    /// so this carries the view's top-left world pixel directly — the
    /// documented deviation from `UnscaledScreenPosition - offScreenRange`
    /// (`:142,148`); `post.wgsl`'s `world_px` adds it to the uv-scaled
    /// resolution.
    pub screen_position: [f32; 2],
    /// `uImageSize[1]` — image dims * scale (`:183`); the noise image is slot 0
    /// of the C# `_uAssetImages` array (textures 1..4 on the device).
    pub image_size: [f32; 2],
    pub _pad0: [f32; 2],
    /// `uIntensity` (`:153`), default 1 (`:17`).
    pub intensity: f32,
    /// `uOpacity` = `CombinedOpacity` (`:144`, `:84`), default 1 (`:13`).
    pub opacity: f32,
    /// `uProgress` (`:154`), default 0 (`:23`).
    pub progress: f32,
    /// `uTime` (`:146`) = `Main.GlobalTimeWrappedHourly`.
    pub time: f32,
    /// WGSL pass selector (`post.wgsl`); vanilla picks the pass by name
    /// (`ScreenShaderData.cs:98-101`).
    pub pass_index: u32,
    /// WGSL uniform layout needs scalar tail padding (an `array<f32,3>` would take
    /// a 16-byte stride in the uniform address space).
    pub _pad1: [u32; 3],
    /// `Main.ColorOfTheSkies` atmo-dimmed bytes/255 — the `SpriteBatch.Draw`
    /// multiply `FilterManager.EndCapture` applies to every filtered composite
    /// (`FilterManager.cs:172` intermediate, `:194` final). `NEUTRAL` is white:
    /// the no-filter draw (`FilterManager.cs:198`) stays untinted.
    pub tint: [f32; 4],
}

impl FilterParams {
    /// The `ScreenShaderData` field defaults (`ScreenShaderData.cs:9-44`): every
    /// setter the driver (phase 3) skips keeps this value. `pass_index` 0 is the
    /// passthrough.
    pub const NEUTRAL: FilterParams = FilterParams {
        color: [1.0, 1.0, 1.0, 0.0],
        secondary_color: [1.0, 1.0, 1.0, 0.0],
        target_pos: [1.0, 1.0],
        image_offset: [0.0, 0.0],
        image_scale: [1.0, 1.0],
        direction: [0.0, 1.0],
        screen_resolution: [0.0, 0.0],
        screen_position: [0.0, 0.0],
        image_size: [0.0, 0.0],
        _pad0: [0.0, 0.0],
        intensity: 1.0,
        opacity: 1.0,
        progress: 0.0,
        time: 0.0,
        pass_index: 0,
        _pad1: [0, 0, 0],
        tint: [1.0, 1.0, 1.0, 1.0],
    };
}

/// Selector for the WGSL pass function, sent in the uniform (`pass_index`).
/// Pass 0 is the pixel-identity passthrough; phase 3 wired the tint/noise
/// passes (indices 1-7, `post.wgsl`'s `fs_main` switch) and re-pointed their
/// [`PASS_TABLE`] rows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PassId(pub u32);

impl PassId {
    pub const PASSTHROUGH: PassId = PassId(0);
    /// `FilterGraveyard` (`post.wgsl`).
    pub const GRAVEYARD: PassId = PassId(1);
    /// `FilterNoir` — binds `Images/NoirNoise` (`ScreenEffectInitializer.cs:29`,
    /// via [`FilterImages::noir_noise`]) with the explicit `PointWrap` sampler.
    pub const NOIR: PassId = PassId(2);
    /// `FilterBloodMoon`.
    pub const BLOOD_MOON: PassId = PassId(3);
    /// `FilterSandstormForeground`.
    pub const SANDSTORM_FOREGROUND: PassId = PassId(4);
    /// `FilterSandstormBackground` — the `Overlays.Scene["Sandstorm"]` twin.
    pub const SANDSTORM_BACKGROUND: PassId = PassId(5);
    /// `FilterBlizzardForeground`.
    pub const BLIZZARD_FOREGROUND: PassId = PassId(6);
    /// `FilterBlizzardBackground` — the `Overlays.Scene["Blizzard"]` twin.
    pub const BLIZZARD_BACKGROUND: PassId = PassId(7);
    /// `FilterHeatDistortion` (phase 4): noise-driven uv offset over the view.
    pub const HEAT_DISTORTION: PassId = PassId(8);
    /// `FilterWaterDistortion` (phase 4): uv offset where the water mask
    /// ([`FilterImages::water_mask`]) covers the pixel.
    pub const WATER_DISTORTION: PassId = PassId(9);
    /// `FilterMoonLordShake` (S1-G-6): the Moon Lord ritual's screen shake —
    /// the whole view wobbles by `uIntensity` (the `Main.cs:66810-66818`
    /// countdown formula the tick driver feeds).
    pub const MOON_LORD_SHAKE: PassId = PassId(10);
    /// `FilterTower` (post_140): the celestial-pillar screen tints — Nebula
    /// `(1, 0, 0.9)`/0.35, Solar `(1, 0.7, 0)`/0.3, Stardust `(0, 0.5, 1)`/0.5,
    /// Vortex `(0, 0.7, 0.7)`/0.5 (`ScreenEffectInitializer.cs:14-17`), active
    /// while the player is near the matching pillar (`SceneState.cs:105-108`).
    /// The body is the `post.wgsl` arm; until it lands the index runs the
    /// passthrough (an unknown `pass_index` falls to `fs_main`'s `default`).
    pub const TOWER: PassId = PassId(11);
    /// `FilterMiniTower` (post_140): the four monolith tints, same colours and
    /// opacities as the towers (`ScreenEffectInitializer.cs:18-21`), active off
    /// `ActiveMonolithType` (`SceneState.cs:111-115`). Body in `post.wgsl`.
    pub const MINI_TOWER: PassId = PassId(12);
    /// `FilterMoonLord` (post_140): the `MoonLordScreenShaderData` red tint —
    /// rows `MoonLord`/`MonolithMoonLord` (`ScreenEffectInitializer.cs:22-24`),
    /// active off `ClosestNPCPosition[398]`/`ActiveMonolithType`
    /// (`SceneState.cs:109`/`:115`). Body in `post.wgsl`.
    pub const MOON_LORD: PassId = PassId(13);
    /// `FilterInvert` (`ScreenEffectInitializer.cs:26`, `ScreenShaderData`,
    /// no parameters): `1 - rgb` (`post.wgsl` approximation, plan A2).
    pub const INVERT: PassId = PassId(14);
    /// `FilterSepia` (`SepiaScreenShaderData`, `Images/DSTNoise`,
    /// `ScreenEffectInitializer.cs:28`): sepia wash driven by `uColor`/
    /// `uProgress`/`uIntensity`. Body in `post.wgsl`.
    pub const SEPIA: PassId = PassId(15);
    /// `FilterCrystalDestructionColor` (`ScreenEffectInitializer.cs:42`,
    /// `UseColor(1, 0, 0.75)`, `UseIntensity(1)`, `UseOpacity(0.8)`).
    pub const CRYSTAL_DESTRUCTION_COLOR: PassId = PassId(16);
    /// `FilterCrystalDestructionVortex` (`ScreenEffectInitializer.cs:43`,
    /// `Images/Misc/noise`): noise-driven swirl. Body in `post.wgsl`.
    pub const CRYSTAL_DESTRUCTION_VORTEX: PassId = PassId(17);
    /// `FilterCrystalWin` (`ScreenEffectInitializer.cs:44`, no parameters).
    pub const CRYSTAL_WIN: PassId = PassId(18);
    /// `FilterTest` (`ScreenEffectInitializer.cs:45`, test content).
    pub const TEST: PassId = PassId(19);
    /// `FilterTest2` (`ScreenEffectInitializer.cs:46`): the Retro monolith's
    /// filter (`SceneState.cs:128`). Body in `post.wgsl`.
    pub const TEST2: PassId = PassId(20);
    /// `FilterCRT` (`ScreenEffectInitializer.cs:47`): the CRT monolith's
    /// filter (`SceneState.cs:127`). Body in `post.wgsl`.
    pub const CRT: PassId = PassId(21);
    /// `FilterTest3` (`ScreenEffectInitializer.cs:48`, `Images/Extra_156`,
    /// test content).
    pub const TEST3: PassId = PassId(22);
}

/// Filter name → vanilla pass name → WGSL pass index. Rows are the
/// `Filters.Scene["…"]` registrations of `ScreenEffectInitializer.Load`
/// (`ScreenEffectInitializer.cs:14-48`), pass names verbatim as they appear in
/// `ScreenShader.xnb` (DW-2.4; the XNB also carries `FilterColor`, which no
/// initializer row uses). Indices: 0 = passthrough (only unknown keys); phase 3
/// wired the tint/noise subset (Graveyard/Noir/BloodMoon/Sandstorm/Blizzard ×
/// fg/bg); the tower/monolith/MoonLord rows point at [`PassId::TOWER`]/
/// [`PassId::MINI_TOWER`]/[`PassId::MOON_LORD`] (post_140, shader arms in
/// `post.wgsl`) — until an activation reader lands those rows stay visually
/// inert. Every initializer pass now has its own WGSL arm (the Sepia/CRT/
/// Test2/Crystal*/test rows included, c32185-c32189); the Sepia/CRT/Test2
/// activation readers (`SceneState.cs:125-128`) stay unported (documented in
/// docs/ANALYSIS.md), so those keys are never driven yet.
pub const PASS_TABLE: &[(&str, &str, u32)] = &[
    // (Filters.Scene key, ScreenShader.fx pass name, WGSL pass index)
    ("Nebula", "FilterTower", 11),
    ("Solar", "FilterTower", 11),
    ("Stardust", "FilterTower", 11),
    ("Vortex", "FilterTower", 11),
    ("MonolithNebula", "FilterMiniTower", 12),
    ("MonolithSolar", "FilterMiniTower", 12),
    ("MonolithStardust", "FilterMiniTower", 12),
    ("MonolithVortex", "FilterMiniTower", 12),
    ("MoonLord", "FilterMoonLord", 13),
    ("MoonLordShake", "FilterMoonLordShake", 10),
    ("MonolithMoonLord", "FilterMoonLord", 13),
    ("Graveyard", "FilterGraveyard", 1),
    ("testInvert", "FilterInvert", 14),
    ("BloodMoon", "FilterBloodMoon", 3),
    ("Sepia", "FilterSepia", 15),
    ("Noir", "FilterNoir", 2),
    ("Sandstorm", "FilterSandstormForeground", 4),
    ("SandstormOverlay", "FilterSandstormBackground", 5),
    ("Blizzard", "FilterBlizzardForeground", 6),
    ("BlizzardOverlay", "FilterBlizzardBackground", 7),
    ("HeatDistortion", "FilterHeatDistortion", 8),
    ("WaterDistortion", "FilterWaterDistortion", 9),
    (
        "CrystalDestructionColor",
        "FilterCrystalDestructionColor",
        16,
    ),
    (
        "CrystalDestructionVortex",
        "FilterCrystalDestructionVortex",
        17,
    ),
    ("CrystalWin", "FilterCrystalWin", 18),
    ("Test", "FilterTest", 19),
    ("Test2", "FilterTest2", 20),
    ("CRT", "FilterCRT", 21),
    ("Test3", "FilterTest3", 22),
];

/// Filter name → WGSL pass id. Unknown filter names run the passthrough (a filter
/// key that is not in the table must not panic the frame; phase 3's driver only
/// ever asks for keys it activates). `SandstormOverlay`/`BlizzardOverlay` stand in
/// for the `Overlays.Scene` twins of the same pass family
/// (`ScreenEffectInitializer.cs:30-39`).
pub fn pass_index(filter_name: &str) -> PassId {
    PassId(
        PASS_TABLE
            .iter()
            .find(|(name, _, _)| *name == filter_name)
            .map_or(0, |&(_, _, pass)| pass),
    )
}

/// Auxiliary images for [`PostPipeline::apply_filter`] (an extensible resource
/// struct — phase 4 added `water_mask` without touching the signature).
#[derive(Clone, Copy, Default)]
pub struct FilterImages<'a> {
    /// Noise image bound to slot 3 (`ScreenShaderData.cs:159-185` binds up to
    /// three; every M1 filter uses only the first).
    pub noise: Option<&'a wgpu::Texture>,
    /// `Images/NoirNoise` — the image the `Noir` row binds with
    /// `UseImage("Images/NoirNoise", 0, SamplerState.PointWrap)`
    /// (`ScreenEffectInitializer.cs:29`). `None` falls back to `noise`.
    pub noir_noise: Option<&'a wgpu::Texture>,
    /// `Images/DSTNoise` — the image the `Sepia` row binds
    /// (`UseImage("Images/DSTNoise")`, `ScreenEffectInitializer.cs:28`);
    /// A07-0269. `None` falls back to `noise`.
    pub dst_noise: Option<&'a wgpu::Texture>,
    /// The water coverage mask (`WaterShaderData.Apply` binds
    /// `Main.waterTarget` as image 2, `WaterShaderData.cs:372`): R8, screen-
    /// sized, view-aligned. `None` binds a 1x1 zero texture (no water).
    pub water_mask: Option<&'a wgpu::Texture>,
}

/// One pass of a filter chain: the uniform and the WGSL pass it selects.
#[derive(Clone, Copy, Debug)]
pub struct FilterPass {
    pub params: FilterParams,
    pub pass: PassId,
}

/// Longest chain the vanilla `FilterManager` runs in one `EndCapture` at the
/// default `_filterLimit`: the loop (`FilterManager.cs:157-180`) increments
/// `num` for every filter with `Priority >= _priorityThreshold`, visible or
/// not, and applies only those past the `num > _activeFilterCount -
/// _filterLimit` gate (`FilterManager.cs:164`) — and then only when
/// `value2.IsVisible()` (the inner apply gate), so hidden filters still
/// consume one of the last `_filterLimit` slots. `_filterLimit` is the
/// `FilterLimit` user preference (`FilterManager.cs:15` default 16, `:31`/`:37`
/// `Preferences.Get("FilterLimit", 16)`); the port does not read the
/// preferences file, so it fixes the limit at the vanilla default 16 (a
/// deliberate deviation: a changed `FilterLimit` is not honoured). Each slot
/// owns a uniform buffer because a single submit sees only the last
/// `write_buffer` per buffer.
///
/// A07-0268: the port's `FilterDriver::chain` prepends up to two
/// `Overlays.Scene` storm passes (`SANDSTORM_BACKGROUND`/`BLIZZARD_BACKGROUND`)
/// before the `EndCapture` stack; vanilla draws those overlays inside the scene
/// (`OverlayManager.Draw`, `OverlayManager.cs:90-117`), outside `_filterLimit`.
/// So the longest valid chain is 16 filtered passes + 2 overlays = 18.
pub const MAX_CHAIN: usize = 18;

/// True when the offscreen target must be (re)created: no target yet, or the
/// surface was resized away from it (DW-2.2 — `WindowEvent::Resized` reconfigures
/// the surface, the next `scene_view` self-heals the target).
fn target_needs_recreate(current: Option<(u32, u32)>, requested: (u32, u32)) -> bool {
    current != Some(requested)
}

/// `ScreenShaderData.cs:175-182`: power-of-two images sample with `LinearWrap`,
/// anything else with the clamping analogue. `Images/Misc/noise` is 256x256 POT.
fn noise_address_mode(width: u32, height: u32) -> wgpu::AddressMode {
    if width.is_power_of_two() && height.is_power_of_two() {
        wgpu::AddressMode::Repeat
    } else {
        wgpu::AddressMode::ClampToEdge
    }
}

/// Scene sampler choice per pass: XNA's `SpriteBatch` defaults slot 0 to
/// `LinearClamp` (`FilterManager.cs:148,170,189` begin with no sampler
/// argument), and `ScreenShaderData.Apply` only sets `SamplerStates[i + 1]`
/// (`ScreenShaderData.cs:171-174`), so the passes whose shader reads the scene
/// at a displaced uv are bilinear; `WaterShaderData.Apply` overrides slot 0
/// with `PointClamp` (`WaterShaderData.cs:367`), so the water pass stays
/// nearest like the pixel-exact passes (DW-2.1). A07-0267: the Crystal
/// destruction vortex rotates/displaces the scene uv (`post.wgsl
/// pass_crystal_vortex`), so it samples the scene bilinearly too.
fn scene_uses_linear_sampler(pass: PassId) -> bool {
    matches!(
        pass,
        PassId::HEAT_DISTORTION
            | PassId::MOON_LORD_SHAKE
            | PassId::MOON_LORD
            | PassId::CRYSTAL_DESTRUCTION_VORTEX
    )
}

/// Auxiliary image a pass binds besides the scene
/// (`ScreenEffectInitializer.cs:28-43`, `ScreenShaderData.cs:159-185`):
/// `Noir` binds `Images/NoirNoise` with an explicit `PointWrap` (`:29`),
/// `Sepia` binds `Images/DSTNoise` (`:28`), every other pass samples
/// `Images/Misc/noise`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum PassImage {
    Noise,
    Noir,
    DstNoise,
}

fn pass_image(pass: PassId) -> PassImage {
    match pass {
        PassId::NOIR => PassImage::Noir,
        PassId::SEPIA => PassImage::DstNoise,
        _ => PassImage::Noise,
    }
}

/// `uImageSize[1] = image dims × _imageScales[i]` (`ScreenShaderData.cs:183`).
fn bound_image_size(width: u32, height: u32, scale: [f32; 2]) -> [f32; 2] {
    [width as f32 * scale[0], height as f32 * scale[1]]
}

/// The 8x8 checkerboard bound when a filter asks for a noise image the content
/// does not ship (plan edge case). 2x2-cell blocks, mid-grey/green so a
/// misbound noise is visible.
fn fallback_checkerboard() -> Vec<u8> {
    const S: usize = 8;
    let mut px = vec![0u8; S * S * 4];
    for y in 0..S {
        for x in 0..S {
            let on = (x / 2 + y / 2) % 2 == 0;
            let (r, g, b) = if on {
                (0x40, 0x40, 0x40)
            } else {
                (0xC0, 0xC0, 0xC0)
            };
            let i = (y * S + x) * 4;
            px[i..i + 4].copy_from_slice(&[r, g, b, 0xFF]);
        }
    }
    px
}

/// One cached fullscreen-pass bind group plus the resource handles it was
/// built from. [`PostPipeline`] keeps one slot per chain index (each index
/// owns its params buffer), so a steady filter chain reuses the same groups
/// every frame and rebuilds only when a bound view/sampler changes (C1152).
struct CachedPostBind {
    layout: wgpu::BindGroupLayout,
    params: wgpu::Buffer,
    src: wgpu::TextureView,
    scene_sampler: wgpu::Sampler,
    image: wgpu::TextureView,
    image_sampler: wgpu::Sampler,
    mask: wgpu::TextureView,
    bind: wgpu::BindGroup,
}

/// One cached texture view per image role, keyed by the runtime texture
/// handle (the content images are created once at startup; a recreated
/// texture gets a new view).
fn cached_image_view<'a>(
    slot: &'a mut Option<(wgpu::Texture, wgpu::TextureView)>,
    tex: &wgpu::Texture,
) -> &'a wgpu::TextureView {
    if slot.as_ref().map_or(true, |(t, _)| t != tex) {
        *slot = Some((
            tex.clone(),
            tex.create_view(&wgpu::TextureViewDescriptor::default()),
        ));
    }
    &slot.as_ref().expect("cached image view").1
}

/// Post-process pipeline: offscreen scene target + fullscreen filter pass.
pub struct PostPipeline {
    /// Offscreen scene color (surface format), recreated on size change.
    target: Option<wgpu::Texture>,
    target_view: Option<wgpu::TextureView>,
    target_size: Option<(u32, u32)>,
    /// Second ping-pong target for chains of 2+ passes (phase 4: the
    /// `FilterManager.EndCapture` `Utils.Swap(t, t2)` pair). Created lazily on
    /// the first chain that needs it, recreated with the main target.
    swap: Option<(wgpu::Texture, wgpu::TextureView)>,
    /// Surface format the targets and the pipeline were built for.
    format: wgpu::TextureFormat,
    pipeline: wgpu::RenderPipeline,
    /// One uniform buffer per chain slot, at least [`MAX_CHAIN`]; grown if a
    /// longer (non-vanilla) chain ever arrives.
    params_bufs: Vec<wgpu::Buffer>,
    /// Bound when no water mask is supplied: 1x1, R = 0 (nothing is water).
    mask_fallback: (wgpu::Texture, wgpu::TextureView),
    /// Nearest/clamp — pixel-exact scene read for the non-distorting passes
    /// (identity precondition, DW-2.1).
    scene_sampler: wgpu::Sampler,
    /// The XNA `SpriteBatch` default `LinearClamp` (`FilterManager.cs:148,170`
    /// begin with no sampler argument; `ScreenShaderData.Apply` only overrides
    /// `SamplerStates[i + 1]`, never slot 0). The passes that displace the
    /// scene uv (`FilterHeatDistortion`/`FilterMoonLordShake`/`FilterMoonLord`/
    /// `FilterCrystalDestructionVortex`) sample the scene through it;
    /// `WaterShaderData.Apply` sets slot 0 to `PointClamp`
    /// (`WaterShaderData.cs:367`), so the water pass keeps the nearest sampler.
    scene_sampler_linear: wgpu::Sampler,
    /// POT arm of the vanilla noise sampler rule: `LinearWrap`
    /// (`ScreenShaderData.cs:175-177`). `Images/Misc/noise` is 256x256.
    noise_sampler: wgpu::Sampler,
    /// Non-POT arm of the same rule: `AnisotropicClamp` (`ScreenShaderData.cs:179-181`),
    /// reproduced here as `Linear` + `ClampToEdge`.
    noise_sampler_clamp: wgpu::Sampler,
    /// The explicit `PointWrap` image sampler (`ScreenShaderData.cs:171-173`):
    /// Noir registers its noise with it (`ScreenEffectInitializer.cs:29`).
    noise_sampler_point: wgpu::Sampler,
    /// Bound when a filter requests a noise image the content lacks.
    fallback_noise: (wgpu::Texture, wgpu::TextureView),
    /// Cached views of the runtime filter images (noise / NoirNoise / DSTNoise
    /// / water mask), keyed by texture handle.
    cached_noise: Option<(wgpu::Texture, wgpu::TextureView)>,
    cached_noir_noise: Option<(wgpu::Texture, wgpu::TextureView)>,
    cached_dst_noise: Option<(wgpu::Texture, wgpu::TextureView)>,
    cached_mask: Option<(wgpu::Texture, wgpu::TextureView)>,
    /// Per-chain-index bind-group cache (see [`CachedPostBind`]).
    cached_binds: Vec<Option<CachedPostBind>>,
}

impl PostPipeline {
    pub fn new(gpu: &Gpu) -> Self {
        Self::new_on(&gpu.device, &gpu.queue, gpu.config.format)
    }

    /// [`PostPipeline::new`] without a surface — the headless entry the pixel
    /// tests use (`format` is the swapchain/offscreen format).
    pub fn new_on(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("post"),
            source: wgpu::ShaderSource::Wgsl(include_str!("post.wgsl").into()),
        });

        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("post-bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("post-layout"),
            bind_group_layouts: &[Some(&bgl)],
            immediate_size: 0,
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("post-pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    // Same format as the swapchain: the filter writes sRGB-encoded
                    // values straight through (identity precondition, DW-2.1).
                    format,
                    // Opaque replace: the fullscreen triangle writes every pixel.
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        let params_bufs = (0..MAX_CHAIN)
            .map(|_| {
                device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("post-params"),
                    size: std::mem::size_of::<FilterParams>() as u64,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                })
            })
            .collect();

        let scene_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("post-scene-sampler"),
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            ..Default::default()
        });
        let scene_sampler_linear = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("post-scene-sampler-linear"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            ..Default::default()
        });
        let noise_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("post-noise-sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            // LinearWrap rule for the POT noise images (`ScreenShaderData.cs:175-177`).
            address_mode_u: noise_address_mode(256, 256),
            address_mode_v: noise_address_mode(256, 256),
            ..Default::default()
        });
        let noise_sampler_clamp = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("post-noise-sampler-clamp"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            // Non-POT image: `AnisotropicClamp` (`ScreenShaderData.cs:179-181`).
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            ..Default::default()
        });
        let noise_sampler_point = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("post-noise-sampler-point"),
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            // Explicit `PointWrap` (`ScreenEffectInitializer.cs:29`).
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            ..Default::default()
        });

        let pattern = fallback_checkerboard();
        let fallback_tex = device.create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("post-noise-fallback"),
                size: wgpu::Extent3d {
                    width: 8,
                    height: 8,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &pattern,
        );
        let fallback_view = fallback_tex.create_view(&wgpu::TextureViewDescriptor::default());

        let mask_tex = device.create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("post-mask-fallback"),
                size: wgpu::Extent3d {
                    width: 1,
                    height: 1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::R8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &[0u8],
        );
        let mask_view = mask_tex.create_view(&wgpu::TextureViewDescriptor::default());

        Self {
            target: None,
            target_view: None,
            target_size: None,
            swap: None,
            format,
            pipeline,
            params_bufs,
            mask_fallback: (mask_tex, mask_view),
            scene_sampler,
            scene_sampler_linear,
            noise_sampler,
            noise_sampler_clamp,
            noise_sampler_point,
            fallback_noise: (fallback_tex, fallback_view),
            cached_noise: None,
            cached_noir_noise: None,
            cached_dst_noise: None,
            cached_mask: None,
            cached_binds: Vec::new(),
        }
    }

    /// Recreates the offscreen target for `width`x`height` (DW-2.2; no-op when the
    /// target already matches).
    pub fn resize(&mut self, gpu: &Gpu, width: u32, height: u32) {
        self.resize_on(&gpu.device, width, height);
    }

    /// [`PostPipeline::resize`] on a bare device (headless tests).
    pub fn resize_on(&mut self, device: &wgpu::Device, width: u32, height: u32) {
        let size = (width.max(1), height.max(1));
        if !target_needs_recreate(self.target_size, size) {
            return;
        }
        let tex = offscreen_target_on(device, self.format, size.0, size.1, "post-scene");
        let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
        self.target = Some(tex);
        self.target_view = Some(view);
        self.target_size = Some(size);
        // The swap target is the same size: drop it so the next chain rebuilds it.
        self.swap = None;
    }

    /// Whether the post pipeline is usable this frame (a target exists). False
    /// before the first `scene_view`, letting the caller fall back to the
    /// direct-to-swapchain path (pixel identity by absence of the pass).
    pub fn active(&self) -> bool {
        self.target_view.is_some()
    }

    /// The view the scene must render into this frame, ensuring the offscreen
    /// target matches the current surface size (the plan's
    /// `render_scene_to_target` step: the caller then runs its normal
    /// `SpriteRenderer::render` with this view).
    pub fn scene_view(&mut self, gpu: &Gpu) -> &wgpu::TextureView {
        let (w, h) = (gpu.config.width, gpu.config.height);
        self.resize(gpu, w, h);
        self.target_view.as_ref().expect("post target after resize")
    }

    /// [`PostPipeline::scene_view`] at an explicit size: the capture path's
    /// `_filterFrameBuffer1` (`CaptureCamera.cs:225`, 2048²). The chunk
    /// renders into this view and [`PostPipeline::apply_filters`] lands the
    /// filter chain on the capture framebuffer; the next `scene_view(gpu)`
    /// resizes the target back to the backbuffer.
    pub fn scene_view_sized(
        &mut self,
        gpu: &Gpu,
        width: u32,
        height: u32,
    ) -> &wgpu::TextureView {
        self.resize(gpu, width, height);
        self.target_view.as_ref().expect("post target after resize")
    }

    /// The offscreen scene texture (headless tests read it back / draw into it).
    pub fn scene_texture(&self) -> Option<&wgpu::Texture> {
        self.target.as_ref()
    }

    /// Draws the offscreen scene through `pass` into `target` (normally the
    /// swapchain view) — a chain of one ([`PostPipeline::apply_filters`]).
    pub fn apply_filter(
        &mut self,
        gpu: &Gpu,
        target: &wgpu::TextureView,
        params: &FilterParams,
        pass: PassId,
        images: FilterImages<'_>,
    ) {
        self.apply_filters(
            gpu,
            target,
            &[FilterPass {
                params: *params,
                pass,
            }],
            images,
        );
    }

    /// Runs `passes` in order over the offscreen scene, the last one into
    /// `target`. Vanilla's `FilterManager.EndCapture` (`FilterManager.cs:154-
    /// 200`) does the same with the `t`/`t2` render-target swap: every visible
    /// filter reads the previous result. The scene target and a lazily-created
    /// swap target ping-pong; a chain of one reads the scene straight into
    /// `target` (the phase-2/3 behaviour, no extra target or pass).
    ///
    /// The bind groups are cached per chain index and rebuilt only when a bound
    /// resource changes — the scene/swap views, image views, samplers and the
    /// per-index params buffers are stable across frames (C1152; vanilla rebinds
    /// per `Apply`, `ScreenShaderData.cs:139-187`, without creating GPU objects).
    pub fn apply_filters(
        &mut self,
        gpu: &Gpu,
        target: &wgpu::TextureView,
        passes: &[FilterPass],
        images: FilterImages<'_>,
    ) {
        self.apply_filters_on(&gpu.device, &gpu.queue, target, passes, images);
    }

    /// [`PostPipeline::apply_filters`] on a bare device/queue (headless tests).
    pub fn apply_filters_on(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target: &wgpu::TextureView,
        passes: &[FilterPass],
        images: FilterImages<'_>,
    ) {
        // C# `FilterManager.EndCapture` with no applied filter (`filter == null`,
        // `FilterManager.cs:196-199`) draws the scene untinted (`Color.White`) —
        // no panic. An empty chain is the identity: run the NEUTRAL passthrough
        // (white sky tint, `FilterManager.cs:198`).
        let empty = [FilterPass {
            params: FilterParams::NEUTRAL,
            pass: PassId::PASSTHROUGH,
        }];
        let passes = if passes.is_empty() {
            &empty[..]
        } else {
            passes
        };
        // Vanilla caps the filtered stack at the `_filterLimit` preference
        // (`FilterManager.cs:15`) plus up to two storm overlays the port
        // prepends (A07-0268), so a longer chain is a driver bug. Render it
        // anyway (the ping-pong pair supports any length) instead of dropping
        // the frame; the debug build still flags the bug.
        debug_assert!(
            passes.len() <= MAX_CHAIN,
            "post chain length {} exceeds {MAX_CHAIN}",
            passes.len()
        );
        // Each pass owns a uniform buffer (a single submit sees only the last
        // `write_buffer` per buffer). Preallocated [`MAX_CHAIN`]; grow instead
        // of indexing out of bounds for an over-long release chain.
        while self.params_bufs.len() < passes.len() {
            self.params_bufs
                .push(device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("post-params"),
                    size: std::mem::size_of::<FilterParams>() as u64,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }));
        }
        while self.cached_binds.len() < passes.len() {
            self.cached_binds.push(None);
        }
        let (w, h) = self
            .target_size
            .expect("post target (render the scene first)");
        if passes.len() > 1 && self.swap.is_none() {
            let tex = offscreen_target_on(device, self.format, w, h, "post-swap");
            let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
            self.swap = Some((tex, view));
        }
        let main_view = self.target_view.as_ref().expect("post target");
        let swap_view = self.swap.as_ref().map(|(_, v)| v);

        let noise_view = match images.noise {
            Some(tex) => cached_image_view(&mut self.cached_noise, tex),
            None => &self.fallback_noise.1,
        };
        // The `Noir` row binds `Images/NoirNoise` (`ScreenEffectInitializer.cs:29`)
        // — a 256x256 POT texture, same dims as `Images/Misc/noise`, so the
        // uniform's `image_size` stays valid. The `Sepia` row binds
        // `Images/DSTNoise` (`ScreenEffectInitializer.cs:28`, A07-0269), whose
        // dims drive `uImageSize[1]` and the default sampler below. Other rows
        // keep `noise`.
        let noir_noise_view = images
            .noir_noise
            .map(|tex| cached_image_view(&mut self.cached_noir_noise, tex));
        let dst_noise_view = images
            .dst_noise
            .map(|tex| cached_image_view(&mut self.cached_dst_noise, tex));
        let mask_view = match images.water_mask {
            Some(tex) => cached_image_view(&mut self.cached_mask, tex),
            None => &self.mask_fallback.1,
        };
        // Vanilla picks the sampler from the bound image, not per filter
        // (`ScreenShaderData.cs:166-182`): an explicit sampler wins (Noir is the
        // only initializer row that sets one — `PointWrap` at
        // `ScreenEffectInitializer.cs:29`), otherwise POT images wrap linearly
        // and non-POT images clamp. `Images/Misc/noise` is 256x256 POT; the
        // fallback checkerboard is 8x8 POT.
        let (noise_w, noise_h) = images
            .noise
            .map_or((8, 8), |tex| (tex.width(), tex.height()));
        let default_noise_sampler = match noise_address_mode(noise_w, noise_h) {
            wgpu::AddressMode::Repeat => &self.noise_sampler,
            _ => &self.noise_sampler_clamp,
        };
        // A07-0269: `Sepia` samples `Images/DSTNoise`; its real dims feed both
        // `uImageSize[1]` (dims × `_imageScales[0]`, `ScreenShaderData.cs:183`)
        // and the POT/non-POT sampler rule (`:175-182`). `None` falls back to
        // the `noise` image's dims.
        let (dst_w, dst_h) = images
            .dst_noise
            .map_or((noise_w, noise_h), |tex| (tex.width(), tex.height()));
        let dst_noise_sampler = match noise_address_mode(dst_w, dst_h) {
            wgpu::AddressMode::Repeat => &self.noise_sampler,
            _ => &self.noise_sampler_clamp,
        };
        let layout = self.pipeline.get_bind_group_layout(0);
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("post-filter"),
        });
        let last = passes.len() - 1;
        for (i, fp) in passes.iter().enumerate() {
            // Even steps read the scene target, odd ones the swap target;
            // every step but the last writes the other one.
            let (src, dst) = match (i % 2 == 0, i == last) {
                (true, true) => (main_view, target),
                (true, false) => (main_view, swap_view.expect("swap target")),
                (false, true) => (swap_view.expect("swap target"), target),
                (false, false) => (swap_view.expect("swap target"), main_view),
            };
            let mut frame_params = fp.params;
            frame_params.pass_index = fp.pass.0;
            let scene_sampler = if scene_uses_linear_sampler(fp.pass) {
                &self.scene_sampler_linear
            } else {
                &self.scene_sampler
            };
            let (pass_noise, pass_noise_sampler): (&wgpu::TextureView, &wgpu::Sampler) =
                match pass_image(fp.pass) {
                    PassImage::Noir => (
                        noir_noise_view.unwrap_or(noise_view),
                        &self.noise_sampler_point,
                    ),
                    PassImage::DstNoise => {
                        // A07-0269 / `ScreenEffectInitializer.cs:28`: Sepia
                        // binds `Images/DSTNoise`, and its dims × scale set
                        // `uImageSize[1]` (`ScreenShaderData.cs:183`).
                        frame_params.image_size =
                            bound_image_size(dst_w, dst_h, fp.params.image_scale);
                        (
                            dst_noise_view.unwrap_or(noise_view),
                            dst_noise_sampler,
                        )
                    }
                    PassImage::Noise => (noise_view, default_noise_sampler),
                };
            queue.write_buffer(&self.params_bufs[i], 0, bytemuck::bytes_of(&frame_params));
            let hit = self.cached_binds[i].as_ref().map_or(false, |b| {
                b.layout == layout
                    && b.params == self.params_bufs[i]
                    && b.src == *src
                    && b.scene_sampler == *scene_sampler
                    && b.image == *pass_noise
                    && b.image_sampler == *pass_noise_sampler
                    && b.mask == *mask_view
            });
            if !hit {
                let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("post-bind"),
                    layout: &layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: self.params_bufs[i].as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(src),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: wgpu::BindingResource::Sampler(scene_sampler),
                        },
                        wgpu::BindGroupEntry {
                            binding: 3,
                            resource: wgpu::BindingResource::TextureView(pass_noise),
                        },
                        wgpu::BindGroupEntry {
                            binding: 4,
                            resource: wgpu::BindingResource::Sampler(pass_noise_sampler),
                        },
                        wgpu::BindGroupEntry {
                            binding: 5,
                            resource: wgpu::BindingResource::TextureView(mask_view),
                        },
                    ],
                });
                self.cached_binds[i] = Some(CachedPostBind {
                    layout: layout.clone(),
                    params: self.params_bufs[i].clone(),
                    src: src.clone(),
                    scene_sampler: scene_sampler.clone(),
                    image: pass_noise.clone(),
                    image_sampler: pass_noise_sampler.clone(),
                    mask: mask_view.clone(),
                    bind,
                });
            }
            let bind = &self.cached_binds[i]
                .as_ref()
                .expect("post bind cache")
                .bind;
            let mut render = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("post-filter-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: dst,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            render.set_pipeline(&self.pipeline);
            render.set_bind_group(0, bind, &[]);
            render.draw(0..3, 0..1);
        }
        queue.submit(Some(encoder.finish()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// DW-2.4: every `ScreenEffectInitializer.Load` row
    /// (`ScreenEffectInitializer.cs:14-48`) resolves through `pass_index`, and the
    /// pass names in `PASS_TABLE` are exactly the ones the C# rows pass to
    /// `ScreenShaderData`/subclass constructors. Paired with
    /// `tr-content::effect::tests::test_DW_2_4_xnb_pass_names_match_initializer`,
    /// which proves the same names exist in the retail `ScreenShader.xnb`.
    #[test]
    fn test_DW_2_4_pass_table_matches_initializer_rows() {
        // (Filters.Scene key, pass name) — one row per C# registration, in order.
        const INITIALIZER: [(&str, &str); 29] = [
            ("Nebula", "FilterTower"),
            ("Solar", "FilterTower"),
            ("Stardust", "FilterTower"),
            ("Vortex", "FilterTower"),
            ("MonolithNebula", "FilterMiniTower"),
            ("MonolithSolar", "FilterMiniTower"),
            ("MonolithStardust", "FilterMiniTower"),
            ("MonolithVortex", "FilterMiniTower"),
            ("MoonLord", "FilterMoonLord"),
            ("MoonLordShake", "FilterMoonLordShake"),
            ("MonolithMoonLord", "FilterMoonLord"),
            ("Graveyard", "FilterGraveyard"),
            ("testInvert", "FilterInvert"),
            ("BloodMoon", "FilterBloodMoon"),
            ("Sepia", "FilterSepia"),
            ("Noir", "FilterNoir"),
            ("Sandstorm", "FilterSandstormForeground"),
            ("SandstormOverlay", "FilterSandstormBackground"),
            ("Blizzard", "FilterBlizzardForeground"),
            ("BlizzardOverlay", "FilterBlizzardBackground"),
            ("HeatDistortion", "FilterHeatDistortion"),
            ("WaterDistortion", "FilterWaterDistortion"),
            ("CrystalDestructionColor", "FilterCrystalDestructionColor"),
            ("CrystalDestructionVortex", "FilterCrystalDestructionVortex"),
            ("CrystalWin", "FilterCrystalWin"),
            ("Test", "FilterTest"),
            ("Test2", "FilterTest2"),
            ("CRT", "FilterCRT"),
            ("Test3", "FilterTest3"),
        ];
        assert_eq!(PASS_TABLE.len(), INITIALIZER.len());
        for (i, (filter, pass)) in INITIALIZER.iter().enumerate() {
            assert_eq!(
                (PASS_TABLE[i].0, PASS_TABLE[i].1),
                (*filter, *pass),
                "row {i} diverges from ScreenEffectInitializer.cs"
            );
        }
        // The vanilla `Overlays.Scene` keys register the same shader objects under
        // the same names (`ScreenEffectInitializer.cs:32-39`) — our overlay rows are
        // named to stay unambiguous.
        assert_eq!(pass_index("Unknown"), PassId::PASSTHROUGH);
    }

    /// Phase 3 wired the tint/noise subset: the pass-name → index mapping must
    /// agree between `PASS_TABLE` and the WGSL `fs_main` switch (a drift would
    /// run the wrong filter body under a correct name). post_140 adds the
    /// tower/monolith/MoonLord indices; their `fs_main` arms are the paired
    /// half of that change in `post.wgsl`.
    #[test]
    fn test_phase3_pass_indices_match_pass_names() {
        for (filter, pass_name, idx) in PASS_TABLE {
            let expected = match *pass_name {
                "FilterGraveyard" => PassId::GRAVEYARD,
                "FilterNoir" => PassId::NOIR,
                "FilterBloodMoon" => PassId::BLOOD_MOON,
                "FilterSandstormForeground" => PassId::SANDSTORM_FOREGROUND,
                "FilterSandstormBackground" => PassId::SANDSTORM_BACKGROUND,
                "FilterBlizzardForeground" => PassId::BLIZZARD_FOREGROUND,
                "FilterBlizzardBackground" => PassId::BLIZZARD_BACKGROUND,
                // Phase 4: the two distortion passes.
                "FilterHeatDistortion" => PassId::HEAT_DISTORTION,
                "FilterWaterDistortion" => PassId::WATER_DISTORTION,
                // S1-G-6: the shake pass.
                "FilterMoonLordShake" => PassId::MOON_LORD_SHAKE,
                // post_140: the pillar / monolith / MoonLord tints.
                "FilterTower" => PassId::TOWER,
                "FilterMiniTower" => PassId::MINI_TOWER,
                "FilterMoonLord" => PassId::MOON_LORD,
                // c32185-c32189: the remaining initializer passes.
                "FilterInvert" => PassId::INVERT,
                "FilterSepia" => PassId::SEPIA,
                "FilterCrystalDestructionColor" => PassId::CRYSTAL_DESTRUCTION_COLOR,
                "FilterCrystalDestructionVortex" => PassId::CRYSTAL_DESTRUCTION_VORTEX,
                "FilterCrystalWin" => PassId::CRYSTAL_WIN,
                "FilterTest" => PassId::TEST,
                "FilterTest2" => PassId::TEST2,
                "FilterCRT" => PassId::CRT,
                "FilterTest3" => PassId::TEST3,
                _ => PassId::PASSTHROUGH,
            };
            assert_eq!(
                PassId(*idx),
                expected,
                "{filter}/{pass_name} index disagrees with the WGSL switch"
            );
        }
    }

    /// `FilterParams::NEUTRAL` mirrors the `ScreenShaderData` field defaults
    /// (`ScreenShaderData.cs:9-44`) — the driver (phase 3) relies on unset setters
    /// keeping vanilla values.
    #[test]
    fn test_DW_2_1_params_neutral_match_screendata_defaults() {
        let p = FilterParams::NEUTRAL;
        assert_eq!(p.color, [1.0, 1.0, 1.0, 0.0], "uColor = One (`:9`)");
        assert_eq!(
            p.secondary_color,
            [1.0, 1.0, 1.0, 0.0],
            "uSecondaryColor = One (`:11`)"
        );
        assert_eq!(p.opacity, 1.0, "_uOpacity = 1 (`:13`)");
        assert_eq!(p.intensity, 1.0, "_uIntensity = 1 (`:17`)");
        assert_eq!(p.target_pos, [1.0, 1.0], "_uTargetPosition = One (`:19`)");
        assert_eq!(p.direction, [0.0, 1.0], "_uDirection = (0,1) (`:21`)");
        assert_eq!(p.progress, 0.0, "_uProgress = 0 (`:23`)");
        assert_eq!(p.image_offset, [0.0, 0.0], "_uImageOffset = Zero (`:25`)");
        assert_eq!(p.image_scale, [1.0, 1.0], "_imageScales = One (`:39-44`)");
        assert_eq!(p.pass_index, 0, "neutral uniform selects the passthrough");
    }

    /// The uniform must stay 144 bytes / Pod so `bytes_of` matches the WGSL struct
    /// (a layout drift would silently scramble pass parameters).
    #[test]
    fn test_params_layout_is_pod_144_bytes() {
        assert_eq!(std::mem::size_of::<FilterParams>(), 144);
        assert_eq!(std::mem::size_of::<FilterParams>() % 16, 0);
    }

    /// `Main.ColorOfTheSkies` multiply (`FilterManager.cs:172/194`): every
    /// post pass output — passthrough included — is multiplied by `tint` in
    /// gamma space; `NEUTRAL` is white (the no-filter draw, `:198`).
    #[test]
    fn test_sky_tint_multiplies_passthrough_in_gamma_space() {
        let Some(mut fx) = fixture() else {
            return;
        };
        let tinted = FilterParams {
            tint: [0.0, 1.0, 1.0, 1.0],
            ..FilterParams::NEUTRAL
        };
        let out = fx.run(&[pass(PassId::PASSTHROUGH, tinted)], None);
        for i in 0..(W * H) as usize {
            assert_eq!(out[i * 4], 0, "pixel {i} R multiplied by a zero tint");
            assert_eq!(out[i * 4 + 1], fx.scene_bytes[i * 4 + 1], "pixel {i} G");
            assert_eq!(out[i * 4 + 2], fx.scene_bytes[i * 4 + 2], "pixel {i} B");
            assert_eq!(out[i * 4 + 3], fx.scene_bytes[i * 4 + 3], "pixel {i} A");
        }
        // One multiply per pass: chaining the same tint halves twice (gamma space).
        let half = FilterParams {
            tint: [0.5, 0.5, 0.5, 1.0],
            ..FilterParams::NEUTRAL
        };
        let one = fx.run(&[pass(PassId::PASSTHROUGH, half)], None);
        let two = fx.run(
            &[
                pass(PassId::PASSTHROUGH, half),
                pass(PassId::PASSTHROUGH, half),
            ],
            None,
        );
        for i in 0..(W * H) as usize {
            assert!(two[i * 4] <= one[i * 4], "pixel {i}: a second pass darkens again");
        }
    }

    /// DW-2.2: the target is recreated exactly when it is missing or resized away
    /// from — `WindowEvent::Resized` reconfigures the surface and the next
    /// `scene_view` self-heals (`loop.rs:95-99`, `gpu.rs::resize`).
    #[test]
    fn test_DW_2_2_target_recreated_when_size_changes() {
        assert!(target_needs_recreate(None, (1280, 720)), "no target yet");
        assert!(!target_needs_recreate(Some((1280, 720)), (1280, 720)));
        assert!(
            target_needs_recreate(Some((1280, 720)), (960, 540)),
            "resized"
        );
        assert!(target_needs_recreate(Some((960, 540)), (960, 540)) == false);
    }

    /// `ScreenShaderData.cs:175-182` sampler rule: POT → wrap, otherwise clamp.
    #[test]
    fn test_noise_sampler_address_mode_pot_rule() {
        assert_eq!(noise_address_mode(256, 256), wgpu::AddressMode::Repeat);
        assert_eq!(noise_address_mode(64, 512), wgpu::AddressMode::Repeat);
        assert_eq!(noise_address_mode(100, 256), wgpu::AddressMode::ClampToEdge);
        assert_eq!(noise_address_mode(256, 7), wgpu::AddressMode::ClampToEdge);
    }

    /// The fallback checkerboard is a complete opaque 8x8 RGBA image with 2x2
    /// alternating cells (plan edge case: missing noise images stay bindable).
    #[test]
    fn test_fallback_checkerboard_pattern() {
        let px = fallback_checkerboard();
        assert_eq!(px.len(), 8 * 8 * 4);
        for i in 0..64 {
            assert_eq!(px[i * 4 + 3], 0xFF, "texel {i} opaque");
        }
        let cell = |x: usize, y: usize| px[(y * 8 + x) * 4];
        assert_eq!(cell(0, 0), cell(1, 1), "2x2 blocks");
        assert_ne!(cell(0, 0), cell(2, 0), "blocks alternate");
        assert_ne!(cell(0, 0), cell(0, 2), "blocks alternate vertically");
    }

    // --- Phase 4: headless pixel tests (skip when no adapter) ---

    use crate::gpu::offscreen_target_on;
    use crate::test_gpu::{headless, read_texture};
    use crate::water_mask::WaterMask;

    const FMT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
    const W: u32 = 48;
    const H: u32 = 48;

    /// A pipeline with a deterministic gradient scene in its offscreen target
    /// plus a 64x64 pseudo-random noise image.
    struct Fixture {
        device: wgpu::Device,
        queue: wgpu::Queue,
        post: PostPipeline,
        noise: wgpu::Texture,
        scene_bytes: Vec<u8>,
    }

    fn fixture() -> Option<Fixture> {
        let (device, queue) = headless()?;
        let mut post = PostPipeline::new_on(&device, &queue, FMT);
        post.resize_on(&device, W, H);
        // Gradient scene: every pixel distinct so any displacement shows.
        let mut scene_bytes = Vec::new();
        for y in 0..H {
            for x in 0..W {
                scene_bytes.extend_from_slice(&[
                    (x * 5 % 256) as u8,
                    (y * 5 % 256) as u8,
                    ((x + y) * 3 % 256) as u8,
                    255,
                ]);
            }
        }
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: post.scene_texture().expect("scene"),
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &scene_bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(W * 4),
                rows_per_image: Some(H),
            },
            wgpu::Extent3d {
                width: W,
                height: H,
                depth_or_array_layers: 1,
            },
        );
        // LCG noise, wrapped — a stand-in for `Images/Misc/noise`.
        let mut seed = 0x1234_5678u32;
        let noise_px: Vec<u8> = (0..64 * 64 * 4)
            .map(|_| {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                (seed >> 24) as u8
            })
            .collect();
        let noise = device.create_texture_with_data(
            &queue,
            &wgpu::TextureDescriptor {
                label: Some("test-noise"),
                size: wgpu::Extent3d {
                    width: 64,
                    height: 64,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &noise_px,
        );
        Some(Fixture {
            device,
            queue,
            post,
            noise,
            scene_bytes,
        })
    }

    /// Uniform for a distortion pass over the whole 48x48 view.
    fn distortion_params(intensity: f32, opacity: f32) -> FilterParams {
        FilterParams {
            screen_resolution: [W as f32, H as f32],
            screen_position: [100.0, 200.0],
            image_size: [64.0, 64.0],
            intensity,
            opacity,
            progress: 3.0,
            time: 1.25,
            ..FilterParams::NEUTRAL
        }
    }

    impl Fixture {
        /// Runs `chain` into a fresh output target and reads it back.
        fn run(&mut self, chain: &[FilterPass], mask: Option<&wgpu::Texture>) -> Vec<u8> {
            let out = offscreen_target_on(&self.device, FMT, W, H, "test-out");
            let view = out.create_view(&wgpu::TextureViewDescriptor::default());
            self.post.apply_filters_on(
                &self.device,
                &self.queue,
                &view,
                chain,
                FilterImages {
                    noise: Some(&self.noise),
                    noir_noise: None,
                    dst_noise: None,
                    water_mask: mask,
                },
            );
            read_texture(&self.device, &self.queue, &out, (W, H), 4)
        }

        fn mask(&self, rects: &[crate::MaskRect]) -> WaterMask {
            let mut mask = WaterMask::new(&self.device);
            // View centre (24, 24) at zoom 1: world == screen.
            mask.render(&self.device, &self.queue, (W, H), [24.0, 24.0], 1.0, rects);
            mask
        }
    }

    fn pass(pass: PassId, params: FilterParams) -> FilterPass {
        FilterPass { params, pass }
    }

    /// c32205: the `Noir` pass samples `Images/NoirNoise` (bound via
    /// `FilterImages::noir_noise`), not the `Images/Misc/noise` the storm passes
    /// use — a flat noir text, so the pick is unambiguous.
    #[test]
    fn test_c32205_noir_pass_samples_noir_noise() {
        let Some(mut fx) = fixture() else {
            return;
        };
        let flat = |v: u8| -> wgpu::Texture {
            let px = vec![v; 64 * 64 * 4];
            fx.device.create_texture_with_data(
                &fx.queue,
                &wgpu::TextureDescriptor {
                    label: Some("test-flat-noise"),
                    size: wgpu::Extent3d {
                        width: 64,
                        height: 64,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                },
                wgpu::util::TextureDataOrder::LayerMajor,
                &px,
            )
        };
        fn run_with(fx: &mut Fixture, noise: &wgpu::Texture, noir: &wgpu::Texture) -> Vec<u8> {
            let out = offscreen_target_on(&fx.device, FMT, W, H, "test-out");
            let view = out.create_view(&wgpu::TextureViewDescriptor::default());
            let params = FilterParams {
                intensity: 1.0,
                ..FilterParams::NEUTRAL
            };
            fx.post.apply_filters_on(
                &fx.device,
                &fx.queue,
                &view,
                &[pass(PassId::NOIR, params)],
                FilterImages {
                    noise: Some(noise),
                    noir_noise: Some(noir),
                    dst_noise: None,
                    water_mask: None,
                },
            );
            read_texture(&fx.device, &fx.queue, &out, (W, H), 4)
        }
        let black = flat(0);
        let white = flat(255);
        let noir_white = run_with(&mut fx, &black, &white);
        // The `noise` slot is not the Noir image: swapping it changes nothing.
        assert_eq!(
            noir_white,
            run_with(&mut fx, &white, &white),
            "Noir reads noir_noise"
        );
        // And the noir_noise slot is: a black noir image changes the output.
        assert_ne!(
            noir_white,
            run_with(&mut fx, &black, &black),
            "noir_noise matters"
        );
    }

    /// c32204: only the displaced-uv passes (heat/moonshake/MoonLord) sample
    /// the scene bilinearly (`SpriteBatch` default `LinearClamp`); the water
    /// pass's `WaterShaderData.Apply` sets slot 0 to `PointClamp`
    /// (`WaterShaderData.cs:367`), and the pixel-exact passes stay nearest.
    #[test]
    fn test_c32204_scene_sampler_linear_only_on_displaced_passes() {
        assert!(scene_uses_linear_sampler(PassId::HEAT_DISTORTION));
        assert!(scene_uses_linear_sampler(PassId::MOON_LORD_SHAKE));
        assert!(scene_uses_linear_sampler(PassId::MOON_LORD));
        assert!(!scene_uses_linear_sampler(PassId::WATER_DISTORTION));
        assert!(!scene_uses_linear_sampler(PassId::PASSTHROUGH));
        assert!(!scene_uses_linear_sampler(PassId::NOIR));
    }

    fn differing_pixels(a: &[u8], b: &[u8], keep: impl Fn(usize, usize) -> bool) -> usize {
        (0..(W * H) as usize)
            .filter(|&i| {
                keep(i % W as usize, i / W as usize) && a[i * 4..i * 4 + 4] != b[i * 4..i * 4 + 4]
            })
            .count()
    }

    /// DW-4.4 / DW-2.1 at unit level: the passthrough reproduces the scene
    /// byte for byte, for chains of 1, 2 and 3 (the swap target round trip).
    #[test]
    fn test_DW_4_4_passthrough_chains_are_identity() {
        let Some(mut fx) = fixture() else {
            eprintln!("no GPU adapter: skipping");
            return;
        };
        let neutral = pass(PassId::PASSTHROUGH, FilterParams::NEUTRAL);
        for n in 1..=3 {
            let chain = vec![neutral; n];
            let out = fx.run(&chain, None);
            assert_eq!(out, fx.scene_bytes, "chain of {n} passthroughs");
        }
    }

    /// DW-4.4: with the water mask empty (no water in view) — or absent — the
    /// WaterDistortion pass leaves every pixel untouched, even at full
    /// intensity.
    #[test]
    fn test_DW_4_4_water_pass_without_water_is_identity() {
        let Some(mut fx) = fixture() else {
            return;
        };
        let water = pass(PassId::WATER_DISTORTION, distortion_params(2.5, 1.0));
        assert_eq!(fx.run(&[water], None), fx.scene_bytes, "no mask bound");
        let empty = fx.mask(&[]);
        assert_eq!(
            fx.run(&[water], empty.texture()),
            fx.scene_bytes,
            "all-zero mask"
        );
    }

    /// DW-4.2: the distortion shows on water and only on water — pixels the
    /// mask covers move, the rest are byte-identical.
    #[test]
    fn test_DW_4_2_water_pass_distorts_only_inside_mask() {
        let Some(mut fx) = fixture() else {
            return;
        };
        // Two regions ("several water regions"): left strip and a bottom box.
        let mask = fx.mask(&[[0.0, 0.0, 16.0, 48.0], [30.0, 36.0, 12.0, 12.0]]);
        let inside = |x: usize, y: usize| x < 16 || (30..42).contains(&x) && y >= 36;
        let water = pass(PassId::WATER_DISTORTION, distortion_params(2.5, 1.0));
        let out = fx.run(&[water], mask.texture());
        let outside = differing_pixels(&out, &fx.scene_bytes, |x, y| !inside(x, y));
        assert_eq!(outside, 0, "pixels outside the mask must not move");
        let covered = (0..W as usize * H as usize)
            .filter(|i| inside(i % W as usize, i / W as usize))
            .count();
        let moved = differing_pixels(&out, &fx.scene_bytes, inside);
        assert!(
            moved * 4 > covered,
            "distortion visible on water: {moved} of {covered} covered pixels moved"
        );
        // Intensity 0 or opacity 0 (a fully faded filter) distort nothing.
        for p in [distortion_params(0.0, 1.0), distortion_params(2.5, 0.0)] {
            let out = fx.run(&[pass(PassId::WATER_DISTORTION, p)], mask.texture());
            assert_eq!(out, fx.scene_bytes);
        }
    }

    /// The distortion is deterministic and animates with `uProgress`.
    #[test]
    fn test_water_pass_is_deterministic_and_progress_driven() {
        let Some(mut fx) = fixture() else {
            return;
        };
        let mask = fx.mask(&[[0.0, 0.0, 48.0, 48.0]]);
        let a = fx.run(
            &[pass(PassId::WATER_DISTORTION, distortion_params(2.0, 1.0))],
            mask.texture(),
        );
        let b = fx.run(
            &[pass(PassId::WATER_DISTORTION, distortion_params(2.0, 1.0))],
            mask.texture(),
        );
        assert_eq!(a, b, "same uniform, same pixels");
        let mut later = distortion_params(2.0, 1.0);
        later.progress = 9.0;
        let c = fx.run(&[pass(PassId::WATER_DISTORTION, later)], mask.texture());
        assert_ne!(a, c, "progress scrolls the waves");
    }

    /// DW-4.1: the heat pass shimmers the whole view, scales with intensity
    /// and is the identity at intensity 0.
    #[test]
    fn test_DW_4_1_heat_pass_displaces_pixels() {
        let Some(mut fx) = fixture() else {
            return;
        };
        let heat = |i: f32, o: f32| pass(PassId::HEAT_DISTORTION, distortion_params(i, o));
        let strong = fx.run(&[heat(4.0, 1.0)], None);
        let weak = fx.run(&[heat(1.0, 1.0)], None);
        let moved_strong = differing_pixels(&strong, &fx.scene_bytes, |_, _| true);
        let moved_weak = differing_pixels(&weak, &fx.scene_bytes, |_, _| true);
        assert!(
            moved_strong > (W * H) as usize / 4,
            "visible shimmer: {moved_strong}"
        );
        assert!(
            moved_strong > moved_weak,
            "stronger intensity moves more pixels"
        );
        assert_eq!(
            fx.run(&[heat(0.0, 1.0)], None),
            fx.scene_bytes,
            "intensity 0"
        );
        assert_eq!(fx.run(&[heat(4.0, 0.0)], None), fx.scene_bytes, "faded out");
        // Heat is mask-independent: a bound mask changes nothing.
        let mask = fx.mask(&[[0.0, 0.0, 10.0, 10.0]]);
        assert_eq!(fx.run(&[heat(4.0, 1.0)], mask.texture()), strong);
    }

    /// The chain reads the previous pass's output (the vanilla `EndCapture`
    /// swap): `[passthrough, heat]` equals heat alone, and `[heat,
    /// passthrough]` too — a pass that read the original scene instead of the
    /// swap target would still match here, so also compare a heat-then-water
    /// stack against the water pass run over the heat output.
    #[test]
    fn test_chain_feeds_each_pass_the_previous_result() {
        let Some(mut fx) = fixture() else {
            return;
        };
        let neutral = pass(PassId::PASSTHROUGH, FilterParams::NEUTRAL);
        let heat = pass(PassId::HEAT_DISTORTION, distortion_params(4.0, 1.0));
        let water = pass(PassId::WATER_DISTORTION, distortion_params(2.5, 1.0));
        let mask = fx.mask(&[[0.0, 0.0, 48.0, 48.0]]);
        let heat_only = fx.run(&[heat], None);
        assert_eq!(fx.run(&[neutral, heat], None), heat_only);
        assert_eq!(fx.run(&[heat, neutral], None), heat_only);
        let stacked = fx.run(&[heat, water], mask.texture());
        assert_ne!(
            stacked, heat_only,
            "the water pass acted on the heat result"
        );
        // Reference: feed the heat output back in as the scene and run water.
        let wrote = fx.post.scene_texture().expect("scene").clone();
        fx.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &wrote,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &heat_only,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(W * 4),
                rows_per_image: Some(H),
            },
            wgpu::Extent3d {
                width: W,
                height: H,
                depth_or_array_layers: 1,
            },
        );
        let reference = fx.run(&[water], mask.texture());
        assert_eq!(
            stacked, reference,
            "[heat, water] == water over heat's output"
        );
    }

    /// C# `FilterManager.EndCapture` with zero visible filters draws the scene
    /// untinted (`filter == null`, `Color.White`, `FilterManager.cs:196-199`):
    /// an empty chain is the identity, not a programmer error.
    #[test]
    fn test_empty_chain_is_identity_passthrough() {
        let Some(mut fx) = fixture() else {
            return;
        };
        let out = fx.run(&[], None);
        assert_eq!(out, fx.scene_bytes, "empty chain == unfiltered scene");
    }

    /// A07-0130 / `SandstormShaderData.cs:16-29`, `BlizzardShaderData.cs:24-35`:
    /// `_texturePosition` advances ~2 px/s, wraps ±10 and is fed through
    /// `UseTargetPosition`, so it is a world-pixel scroll in the same space as
    /// the screen position — it must join `world_px` BEFORE the `uImageSize`
    /// division. Adding it after the division treats 1 world px as 1 full
    /// texture width (×256 for Sandstorm, ×768/×192 for Blizzard) and skips
    /// Blizzard's `UseImageScale(3, 0.75)` anisotropy on the scroll.
    #[test]
    fn a07_0130_storm_scroll_is_world_px_before_image_size_division() {
        let src = include_str!("post.wgsl");
        let compact: String = src.chars().filter(|c| !c.is_whitespace()).collect();
        assert!(
            compact.contains(
                "letstorm_noise=textureSample(noise_tex,noise_sampler,(world_px(in.uv)+params.target_pos)/params.image_size,).r;"
            ),
            "storm_noise must add the world-pixel scroll before dividing by image_size"
        );
        assert!(
            !compact.contains("world_px(in.uv)/params.image_size+params.target_pos"),
            "uv-space scroll (image_size× too fast) regressed"
        );
        // Noir's dither offset really is uv-space (`uImageOffset`) and stays so.
        assert!(compact.contains(
            "letnoir_noise=textureSample(noise_tex,noise_sampler,world_px(in.uv)/params.image_size+params.image_offset,).r;"
        ));
    }

    /// A07-0267 / `FilterManager.cs:148,170`: `SpriteBatch.Begin` without a
    /// sampler keeps slot 0 at `LinearClamp`; the Crystal destruction vortex
    /// rotates the scene uv (`post.wgsl::pass_crystal_vortex`), so it must use
    /// the bilinear scene sampler like heat/moonshake/MoonLord.
    #[test]
    fn a07_0267_scene_sampler_linear_includes_crystal_vortex() {
        assert!(scene_uses_linear_sampler(
            PassId::CRYSTAL_DESTRUCTION_VORTEX
        ));
        assert!(scene_uses_linear_sampler(PassId::HEAT_DISTORTION));
        assert!(scene_uses_linear_sampler(PassId::MOON_LORD_SHAKE));
        assert!(scene_uses_linear_sampler(PassId::MOON_LORD));
        // Pixel-exact / `PointClamp` passes stay nearest.
        assert!(!scene_uses_linear_sampler(PassId::WATER_DISTORTION));
        assert!(!scene_uses_linear_sampler(PassId::SANDSTORM_FOREGROUND));
        assert!(!scene_uses_linear_sampler(PassId::BLIZZARD_BACKGROUND));
        assert!(!scene_uses_linear_sampler(PassId::CRYSTAL_DESTRUCTION_COLOR));
        assert!(!scene_uses_linear_sampler(PassId::NOIR));
        assert!(!scene_uses_linear_sampler(PassId::PASSTHROUGH));
    }

    /// A07-0268: `FilterDriver::chain` prepends up to two storm overlay passes
    /// before the `EndCapture` window of `_filterLimit` = 16
    /// (`FilterManager.cs:15,164`; overlays draw inside the scene,
    /// `OverlayManager.cs:90-117`), so a valid port chain reaches 18 passes.
    #[test]
    fn a07_0268_max_chain_covers_two_overlays() {
        assert_eq!(MAX_CHAIN, 16 + 2, "16 filtered passes + 2 storm overlays");
        let Some(mut fx) = fixture() else {
            return;
        };
        let neutral = pass(PassId::PASSTHROUGH, FilterParams::NEUTRAL);
        let chain = vec![neutral; MAX_CHAIN];
        let out = fx.run(&chain, None);
        assert_eq!(out, fx.scene_bytes, "18-pass chain runs and is identity");
    }

    /// A07-0269 / `ScreenEffectInitializer.cs:28`: `Sepia` binds
    /// `Images/DSTNoise` (`UseImage("Images/DSTNoise")`), not `Images/Misc/noise`;
    /// `ScreenShaderData.cs:175-183` sizes `uImageSize[1]` and picks the sampler
    /// from the bound image. The pixel half (skipped without a GPU adapter)
    /// checks that the `dst_noise` slot is read instead of `noise`.
    #[test]
    fn a07_0269_sepia_binds_dst_noise() {
        assert_eq!(pass_image(PassId::SEPIA), PassImage::DstNoise);
        assert_eq!(pass_image(PassId::NOIR), PassImage::Noir);
        assert_eq!(pass_image(PassId::HEAT_DISTORTION), PassImage::Noise);
        assert_eq!(bound_image_size(512, 256, [1.0, 0.75]), [512.0, 192.0]);
        assert!(FilterImages::default().dst_noise.is_none());
        let Some(mut fx) = fixture() else {
            return;
        };
        let flat = |v: u8| -> wgpu::Texture {
            let px = vec![v; 64 * 64 * 4];
            fx.device.create_texture_with_data(
                &fx.queue,
                &wgpu::TextureDescriptor {
                    label: Some("test-flat-dst-noise"),
                    size: wgpu::Extent3d {
                        width: 64,
                        height: 64,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                },
                wgpu::util::TextureDataOrder::LayerMajor,
                &px,
            )
        };
        fn run_with(fx: &mut Fixture, noise: &wgpu::Texture, dst: &wgpu::Texture) -> Vec<u8> {
            let out = offscreen_target_on(&fx.device, FMT, W, H, "test-out");
            let view = out.create_view(&wgpu::TextureViewDescriptor::default());
            let params = FilterParams {
                color: [0.3, 0.2, 0.1, 0.0],
                intensity: 1.0,
                opacity: 1.0,
                progress: 0.5,
                screen_resolution: [W as f32, H as f32],
                image_size: [256.0, 256.0],
                ..FilterParams::NEUTRAL
            };
            fx.post.apply_filters_on(
                &fx.device,
                &fx.queue,
                &view,
                &[pass(PassId::SEPIA, params)],
                FilterImages {
                    noise: Some(noise),
                    noir_noise: None,
                    dst_noise: Some(dst),
                    water_mask: None,
                },
            );
            read_texture(&fx.device, &fx.queue, &out, (W, H), 4)
        }
        let black = flat(0);
        let white = flat(255);
        let dst_white = run_with(&mut fx, &black, &white);
        // The `noise` slot is not the Sepia image: swapping it changes nothing.
        assert_eq!(
            dst_white,
            run_with(&mut fx, &white, &white),
            "Sepia reads dst_noise"
        );
        // And the dst_noise slot is: a black DSTNoise changes the output.
        assert_ne!(
            dst_white,
            run_with(&mut fx, &black, &black),
            "dst_noise matters"
        );
    }

    #[test]
    fn a5_c1152_post_views_and_bind_groups_are_cached() {
        // C1152: apply_filters_on reuses cached TextureViews (keyed by texture
        // handle) and per-index cached bind groups; it creates a bind group only
        // on a cache miss and never creates texture views per frame.
        let src = include_str!("post.rs");
        let head = &src[..src.find("#[cfg(test)]").expect("tests module")];
        assert!(head.contains("struct CachedPostBind"));
        assert!(head.contains("fn cached_image_view<'a>("));
        assert!(head.contains("cached_binds: Vec<Option<CachedPostBind>>"));
        let body = &head[head.find("pub fn apply_filters_on(").expect("apply_filters_on")..];
        assert_eq!(
            body.matches("create_view(").count(),
            1,
            "only the one-shot swap target view is created; image views are cached"
        );
        assert!(body.contains("if passes.len() > 1 && self.swap.is_none() {"));
        assert_eq!(
            body.matches("create_bind_group(").count(),
            1,
            "bind group only on cache miss"
        );
        assert!(body.contains("if !hit {"));
        assert!(body.contains("cached_image_view(&mut self.cached_noise"));
        assert!(body.contains("cached_image_view(&mut self.cached_noir_noise"));
        assert!(body.contains("cached_image_view(&mut self.cached_dst_noise"));
        assert!(body.contains("cached_image_view(&mut self.cached_mask"));
        assert!(body.contains("b.image == *pass_noise"));
        assert!(body.contains("b.mask == *mask_view"));
    }
}
