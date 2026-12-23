//! wgpu device/surface bootstrap.

use std::sync::Arc;

use anyhow::{Context, Result};
use winit::dpi::PhysicalSize;
use winit::window::Window;

pub struct Gpu {
    pub surface: wgpu::Surface<'static>,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub config: wgpu::SurfaceConfiguration,
    pub size: PhysicalSize<u32>,
    /// The device's enabled features — the font path checks
    /// `TEXTURE_COMPRESSION_BC` (the retail fonts ship as DXT3 = BC2).
    pub features: wgpu::Features,
}

impl Gpu {
    pub async fn new(window: Arc<Window>) -> Result<Self> {
        // Default to the native backends (DX12 | Vulkan on Windows) so a host
        // without a Vulkan driver can still start; TR_BACKEND is the override.
        let default_backends = if cfg!(windows) {
            wgpu::Backends::DX12 | wgpu::Backends::VULKAN
        } else {
            wgpu::Backends::PRIMARY
        };
        let backends = match std::env::var("TR_BACKEND").as_deref() {
            Ok("dx12") => wgpu::Backends::DX12,
            Ok("vulkan") => wgpu::Backends::VULKAN,
            Ok("gl") => wgpu::Backends::GL,
            _ => default_backends,
        };

        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends = backends;
        let instance = wgpu::Instance::new(desc);

        let surface = instance
            .create_surface(window.clone())
            .context("create surface")?;

        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
                apply_limit_buckets: false,
            })
            .await
            .context("no graphics adapter found (set TR_BACKEND=dx12|vulkan|gl to override)")?;

        let info = adapter.get_info();
        log::info!(
            "adapter: {} ({:?}, driver {})",
            info.name,
            info.backend,
            info.driver
        );

        // The port's multi-page atlas packs each page up to the device's real
        // `max_texture_dimension_2d`, capped at the port's own 16384 page
        // bound (`atlas.rs:38-56`). That 16384 is not a vanilla map-texture
        // constant: vanilla tiles its map into fixed 2000x1800
        // `RenderTarget2D` chunks (`MapRenderer.cs:62-65` `textureMaxWidth =
        // 2000`, `textureMaxHeight = 1800`, `numTargetsX = 5`, `numTargetsY =
        // 2`; `:81-106` `checkMap` creates each with a 400 px last column
        // (`i == numTargetsX - 1`) and a 600 px last row (`j == numTargetsY -
        // 1`) — the 5x2 tiles sum to 8400x2400 for a large world, but no
        // single vanilla map texture exceeds 2000x1800). `CheckMapTargets`
        // (`:370-391`) sizes nothing; it only maps `IsContentLost` to
        // `Main.refreshMap`/`Main.clearMap`. The adapter's limit decides what
        // the device can create; the cap guards the port's atlas packing.
        let max_texture = adapter.limits().max_texture_dimension_2d.min(16384);
        // The multi-page atlas packs at the device's real page bound. The boot
        // atlas is built before this device exists (it uses the adapter probe
        // in `atlas.rs`); every atlas rebuilt after boot — the world swaps —
        // picks up this authoritative value.
        crate::atlas::set_page_limit(max_texture);
        let limits = wgpu::Limits {
            max_texture_dimension_2d: max_texture,
            ..wgpu::Limits::default()
        };

        // The retail font pages upload as BC2 (`Texture2D` `SurfaceFormat.Dxt3`);
        // desktop adapters ship it, but only require it when present so the
        // GL debug path keeps working with the bitmap-font fallback.
        let mut features = wgpu::Features::empty();
        if adapter
            .features()
            .contains(wgpu::Features::TEXTURE_COMPRESSION_BC)
        {
            features |= wgpu::Features::TEXTURE_COMPRESSION_BC;
        }

        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("tr-device"),
                required_features: features,
                required_limits: limits,
                memory_hints: wgpu::MemoryHints::Performance,
                ..Default::default()
            })
            .await
            .context("request device")?;

        let size = window.inner_size();
        let caps = surface.get_capabilities(&adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(caps.formats[0]);

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            format,
            color_space: wgpu::SurfaceColorSpace::Auto,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: if std::env::var("TR_BENCH")
                .ok()
                .and_then(|v| v.parse::<u32>().ok())
                .is_some()
            {
                wgpu::PresentMode::AutoNoVsync
            } else {
                wgpu::PresentMode::AutoVsync
            },
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: std::env::var("TR_LATENCY")
                .ok()
                .and_then(|v| v.parse::<u32>().ok())
                .unwrap_or(1)
                .clamp(1, 2),
        };
        surface.configure(&device, &config);

        Ok(Self {
            surface,
            adapter,
            device,
            queue,
            config,
            size,
            features,
        })
    }

    pub fn resize(&mut self, size: PhysicalSize<u32>) {
        if size.width == 0 || size.height == 0 {
            return;
        }
        self.size = size;
        self.config.width = size.width;
        self.config.height = size.height;
        self.surface.configure(&self.device, &self.config);
    }

    pub fn aspect(&self) -> f32 {
        self.config.width as f32 / self.config.height.max(1) as f32
    }

    /// Offscreen render target for the post passes (M1.4-BG-18 phase 2). The
    /// surface's own sRGB format, so the scene pass sRGB-encodes on store exactly
    /// as it would into the swapchain and the filter pass round-trips byte-exact
    /// (`post.rs` module docs, DW-2.1). RENDER_ATTACHMENT for the scene pass,
    /// TEXTURE_BINDING for the filter pass to sample it.
    pub fn offscreen_target(&self, width: u32, height: u32, label: &str) -> wgpu::Texture {
        offscreen_target_on(&self.device, self.config.format, width, height, label)
    }
}

/// [`Gpu::offscreen_target`] without a surface (the headless post tests build
/// their own device). `COPY_SRC` lets tests and the screenshot path read it back.
pub fn offscreen_target_on(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    width: u32,
    height: u32,
    label: &str,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

/// S1-G-13 consumers: read `texture` back as tightly-packed RGBA rows
/// (`CaptureCamera.DrawTick`'s `GetData`, `CaptureCamera.cs:202`/`:327`).
/// The BGRA surface formats are swizzled to RGBA, matching the FNA arm's
/// output byte order (RGBA, no swap: `CaptureCamera.cs:324-344`), not the
/// non-FNA `Bitmap` path (`:346-365`), whose `:351-365` loop swaps R and B the
/// other way (RGBA -> BGRA for `Format32bppPArgb`). Blocks on the GPU via `device.poll`.
pub fn read_texture_rgba(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    format: wgpu::TextureFormat,
) -> Vec<u8> {
    let size = texture.size();
    let (w, h) = (size.width, size.height);
    let bpr = (w * 4).div_ceil(256) * 256;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("capture-readback"),
        size: (bpr as u64) * (h as u64),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("capture-readback"),
    });
    enc.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(bpr),
                rows_per_image: Some(h),
            },
        },
        wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
    );
    queue.submit(Some(enc.finish()));
    let slice = buffer.slice(..);
    slice.map_async(wgpu::MapMode::Read, |r| r.expect("capture readback map"));
    let _ = device.poll(wgpu::PollType::wait_indefinitely());
    let data = slice.get_mapped_range().expect("capture readback range");
    let bgra = matches!(
        format,
        wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb
    );
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for row in 0..h {
        let start = (row * bpr) as usize;
        let row_data = &data[start..start + (w * 4) as usize];
        if bgra {
            for px in row_data.chunks_exact(4) {
                out.extend_from_slice(&[px[2], px[1], px[0], px[3]]);
            }
        } else {
            out.extend_from_slice(row_data);
        }
    }
    out
}
