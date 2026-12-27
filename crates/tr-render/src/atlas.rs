//! Skyline-packed texture atlas.

use std::collections::HashMap;

use font8x8::UnicodeFonts;

/// Pixels of transparent padding around each sheet (avoids bilinear bleeding;
/// we also use nearest filtering, but padding keeps UV math forgiving).
const PAD: u32 = 2;

/// The alpha a frame's pixels must reach to count as "fully opaque". The
/// plain-frame picker ([`pick_plain_frame`]) and [`Atlas::rect_is_opaque`]
/// answer the same question, so they share one tolerance instead of the
/// picker's 250 and the opaque check's 255 disagreeing on a 250..=254 frame.
const PLAIN_ALPHA: u8 = 250;

/// The page bound the atlas actually packs at. Resolution order:
///
/// 1. `TR_ATLAS_MAX_WIDTH` (harness pin; also the fix13 A/B knob), clamped to
///    `64..=16384` — it overrides the caller's bound and may also lower it.
///    When the device limit is known it is itself capped by that limit
///    (A07-0129), so a pin can lower the page but never ask for one above
///    what the wgpu device can create. It sets the page WIDTH only: B05 still
///    caps every packed layer at 8192 px tall, so `16384` can split a tall
///    set (e.g. the 16384x12092 pre-paging set) into several pages — it is
///    not a single-page layout;
/// 2. the adapter's `max_texture_dimension_2d` (capped at the port's 16384),
///    probed once in **release** builds — the boot atlas is built before the
///    wgpu device exists (`main.rs` builds it, `Gpu::new` runs inside the
///    event loop), so the only way to pack at the device's real page size on
///    the boot path is to ask the adapter directly;
/// 3. the caller's `max_width` (the safe 8192 fallback).
///
/// A07-0129: the device limit is an UPPER bound, never a floor that raises the
/// page above it. A device reporting 4096/2048 gets 4096/2048-wide pages (more
/// array layers) instead of an 8192 page wgpu refuses to create; C# keeps
/// every `Tiles_*`/`Wall_*` sheet in its own small `Texture2D`
/// (`Main.cs:60762-60768`), so more, smaller pages are the faithful fallback.
/// On a device wider than the caller's 8192 bound the page still widens to the
/// device's limit (up to 16384), as before.
fn effective_max_width(max_width: u32) -> u32 {
    effective_max_width_with(max_width, env_page_pin(), page_limit())
}

/// Pure resolution core of [`effective_max_width`] (split out so the page
/// bound rules are unit-tested without touching the process-global env/limit).
fn effective_max_width_with(max_width: u32, pin: Option<u32>, limit: Option<u32>) -> u32 {
    // The device limit, capped at the port's own 16384 page bound.
    let device_cap = limit.map(|l| l.min(16384));
    // Rule 1: the env pin is an override, not a floor — it is honoured even
    // when it lowers the caller's bound or the caller asks for < 8192, but a
    // known device limit still caps it (A07-0129).
    if let Some(pin) = pin {
        return match device_cap {
            Some(cap) => pin.min(cap),
            None => pin,
        };
    }
    // Only the production 8192 floor is device-sized; a smaller `max_width` is
    // an explicit test/debug page bound and stays as asked (the atlas unit
    // witnesses pack 100..1024 px pages regardless of the host GPU), capped
    // only by a known device limit.
    if max_width < 8192 {
        return match device_cap {
            Some(cap) => max_width.min(cap),
            None => max_width,
        };
    }
    match device_cap {
        // A07-0129: cap the page BY the device limit instead of raising the
        // limit to `max_width` (`limit.max(max_width)` packed 8192 pages on a
        // 4096-limited adapter, which wgpu then rejects at texture creation).
        Some(cap) => cap,
        None => max_width,
    }
}

/// The `TR_ATLAS_MAX_WIDTH` harness pin (clamped to `64..=16384`), cached once.
/// `None` when unset, unparsable or below the 64 px page floor.
fn env_page_pin() -> Option<u32> {
    use std::sync::OnceLock;
    static ENV: OnceLock<Option<u32>> = OnceLock::new();
    *ENV.get_or_init(|| {
        std::env::var("TR_ATLAS_MAX_WIDTH")
            .ok()
            .and_then(|v| v.parse::<u32>().ok())
            .filter(|v| *v >= 64)
            .map(|v| v.min(16384))
    })
}

/// The page limit reported by the live wgpu device (`Gpu::new` stores it).
/// `0` = unknown. This is the authoritative value for every atlas built after
/// the device exists; the pre-GPU boot atlas uses [`page_limit`]'s adapter
/// probe instead.
static PAGE_LIMIT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Records the GPU's real `max_texture_dimension_2d` (capped at the port's
/// 16384). Called by `Gpu::new`; later atlas builds pack at this page bound, so
/// the entered-world atlas matches the device exactly. The boot atlas was
/// already built from the adapter probe, which resolves to the same value on
/// the production path — this is the safety net for a failed/ambiguous probe.
pub fn set_page_limit(limit: u32) {
    let limit = limit.min(16384);
    if limit >= 64 {
        PAGE_LIMIT.store(limit, std::sync::atomic::Ordering::Relaxed);
    }
}

/// The live device's page limit (`PAGE_LIMIT`, else the cached adapter
/// probe; see [`effective_max_width`]). The probe is gated on
/// `debug_assertions`, not `cfg(test)`: in a **debug** build (the normal
/// `cargo test`) [`probe_adapter_page_limit`] returns `None`, so debug tests
/// stay on the caller's deterministic `max_width` and never spin up a Vulkan
/// instance. A **release** test build (`--release`) does probe the adapter,
/// and the exactly-8192 witnesses then pack at the device page size.
fn page_limit() -> Option<u32> {
    use std::sync::OnceLock;
    let device = PAGE_LIMIT.load(std::sync::atomic::Ordering::Relaxed);
    if device != 0 {
        return Some(device);
    }
    static PROBED: OnceLock<Option<u32>> = OnceLock::new();
    let probed = *PROBED.get_or_init(probe_adapter_page_limit);
    if let Some(v) = probed {
        let _ = PAGE_LIMIT.compare_exchange(
            0,
            v,
            std::sync::atomic::Ordering::Relaxed,
            std::sync::atomic::Ordering::Relaxed,
        );
    }
    probed
}

#[cfg(not(debug_assertions))]
fn probe_adapter_page_limit() -> Option<u32> {
    use wgpu::Backends;
    // Same default as `gpu.rs`: DX12 | Vulkan on Windows, PRIMARY elsewhere.
    let default_backends = if cfg!(windows) {
        Backends::DX12 | Backends::VULKAN
    } else {
        Backends::PRIMARY
    };
    let backends = match std::env::var("TR_BACKEND").as_deref() {
        Ok("dx12") => Backends::DX12,
        Ok("vulkan") => Backends::VULKAN,
        Ok("gl") => Backends::GL,
        _ => default_backends,
    };
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    desc.backends = backends;
    let instance = wgpu::Instance::new(desc);
    let adapters = block_on(instance.enumerate_adapters(backends));
    // Crash-safe page bound: the boot atlas is built before `request_adapter`,
    // so we must never pick a page larger than ANY adapter the surface might
    // resolve to — the minimum across the real GPU adapters, not the discrete
    // one's maximum. (On a single-GPU desktop this is simply its limit; on a
    // hybrid laptop where one adapter is 8k, the atlas pages at 8k and the
    // 16k adapter just gets a multi-page layout instead of a validation crash.)
    // CPU/software adapters are excluded: they are never the game's renderer
    // and their limits would drag the page size down arbitrarily.
    adapters
        .iter()
        .filter(|a| a.get_info().device_type != wgpu::DeviceType::Cpu)
        .map(|a| a.limits().max_texture_dimension_2d)
        .min()
        .map(|limit| limit.min(16384))
}

/// A minimal `pollster`-style executor for the one async adapter query above.
/// `pollster` is only a dev-dependency of this crate, so the release-only probe
/// carries its own park/unpark loop (no unsafe, no extra dependency).
#[cfg(not(debug_assertions))]
fn block_on<F: std::future::Future>(future: F) -> F::Output {
    use std::task::{Context, Poll, Wake, Waker};
    struct ThreadWaker(std::thread::Thread);
    impl Wake for ThreadWaker {
        fn wake(self: std::sync::Arc<Self>) {
            self.0.unpark();
        }
        fn wake_by_ref(self: &std::sync::Arc<Self>) {
            self.0.unpark();
        }
    }
    let waker = Waker::from(std::sync::Arc::new(ThreadWaker(
        std::thread::current(),
    )));
    let mut cx = Context::from_waker(&waker);
    let mut fut = std::pin::pin!(future);
    loop {
        match fut.as_mut().poll(&mut cx) {
            Poll::Ready(value) => return value,
            Poll::Pending => std::thread::park(),
        }
    }
}

#[cfg(debug_assertions)]
fn probe_adapter_page_limit() -> Option<u32> {
    None
}

/// How a sheet lays out its 16x16 frames.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum SheetLayout {
    /// Block tilesets: 16x16 art, 18px stride, no inset (`Tiles_*.png`).
    #[default]
    Tile,
    /// Wall tilesets: 16x16 art centred in a 36px cell with an 8px inset
    /// (`Wall_*.png`). The original draws walls with a 32x32 source rect
    /// offset by -8, which maps this inner 16x16 region 1:1 onto the tile.
    Wall,
    /// Free-form art (sky gradients, clouds...) that is not split into frames.
    Raw,
}

impl SheetLayout {
    /// (stride between frames, inset of the art inside the cell)
    pub const fn geometry(self) -> (u32, u32) {
        match self {
            SheetLayout::Tile => (18, 0),
            SheetLayout::Wall => (36, 8),
            SheetLayout::Raw => (0, 0),
        }
    }
}

#[derive(Clone)]
pub struct AtlasImage {
    pub name: String,
    pub width: u32,
    pub height: u32,
    /// RGBA8, tightly packed.
    pub rgba: Vec<u8>,
    pub layout: SheetLayout,
}

#[derive(Clone, Copy, Debug)]
pub struct SheetRect {
    /// Position inside the *virtual* atlas in pixels: `x` is
    /// `page_column * page_width + local_x`, `y` is
    /// `page_row * page_height + local_y`. The page itself is recovered by
    /// the renderer's uv decode (`sprite.rs::atlas_sample`) — the sheet never
    /// straddles a page edge, so the whole rect lives on one layer.
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    /// Frame chosen for tiles that need automatic framing.
    pub plain_frame: (i16, i16),
}

/// A multi-page atlas: the retail sheets are packed into square-ish pages of
/// `page_width x page_height` so every page fits even an 8192-limited GPU,
/// then arranged in a `page_cols x page_rows` grid. The public `width`/
/// `height` are the *virtual* grid dimensions (the UV denominator), while
/// `pixels` is the concatenation of the layer buffers in page order — i.e.
/// exactly the `LayerMajor` upload `SpriteRenderer::new` feeds the
/// `texture_2d_array`.
///
/// Why pages: the C# has one `Texture2D` per `TextureAssets` sheet, so every
/// sheet is always drawable. The port's single-sheet atlas optimization grew
/// past 8192 after the full armor family (16384x12092), which an 8k GPU cannot
/// upload at all. Paging keeps the optimization while restoring the source's
/// "no sheet is ever cut off" guarantee.
pub struct Atlas {
    /// Virtual grid width (`page_cols * page_width`) — the uv denominator.
    pub width: u32,
    /// Virtual grid height (`page_rows * page_height`) — the uv denominator.
    pub height: u32,
    /// All layer pixels, page-major (page 0 first), each `page_width *
    /// page_height * 4` bytes RGBA8. The GPU upload consumes this verbatim as
    /// a `LayerMajor` texture array.
    ///
    /// A flat image dump of this buffer is therefore **not** `width x height`:
    /// write `page_count` slices of `page_width * page_height * 4` bytes at
    /// `page_width x page_height` each (or blit them onto the virtual grid page
    /// by page), exactly like the GPU upload. `sample_offset` is the matching
    /// pixel decode for sheet-relative reads.
    pub pixels: Vec<u8>,
    pub sheets: HashMap<String, SheetRect>,
    /// One page/layer's pixel dimensions (all pages share them).
    pub page_width: u32,
    pub page_height: u32,
    /// The virtual grid the pages are laid out on.
    pub page_cols: u32,
    pub page_rows: u32,
    /// Number of allocated pages/layers (`page_cols * page_rows` may be
    /// larger; empty grid cells are never addressed).
    pub page_count: u32,
}

impl Atlas {
    pub fn build(images: Vec<AtlasImage>, max_width: u32) -> Self {
        let mut images = images;
        if !images.iter().any(|i| i.name == "__white") {
            images.push(AtlasImage {
                name: "__white".into(),
                width: 4,
                height: 4,
                rgba: vec![255; 4 * 4 * 4],
                layout: SheetLayout::Tile,
            });
        }
        Self::build_ref(&images, max_width)
    }

    /// [`Atlas::build`] over borrowed sheets: the pixels are copied out of
    /// `images` and the list stays owned by the caller. The world swap uses
    /// this to pack the same decoded static sheets into every new world's
    /// atlas without a second decode (the layout is identical to `build`'s —
    /// the same dedup, sort and skyline pass over the same input).
    pub fn build_ref(images: &[AtlasImage], max_width: u32) -> Self {
        let max_width = effective_max_width(max_width);
        let white = AtlasImage {
            name: "__white".into(),
            width: 4,
            height: 4,
            rgba: vec![255; 4 * 4 * 4],
            layout: SheetLayout::Tile,
        };
        let (order, plan) = layout_plan(images, &white, max_width);
        let (width, height) = (plan.cols * plan.page_width, plan.rows * plan.page_height);

        let page_stride = (plan.page_width as usize) * (plan.page_height as usize) * 4;
        let mut pixels = vec![0u8; page_stride * plan.count as usize];
        let mut sheets = HashMap::with_capacity(order.len());

        for (idx, img) in order.iter().enumerate() {
            let (page, bx, by) = plan.placements[idx];
            let col = page % plan.cols;
            let row = page / plan.cols;
            // skyline_pack works in the PAD-inset bin; shift back out.
            let local_x = bx + PAD;
            let local_y = by + PAD;
            let px = col * plan.page_width + local_x;
            let py = row * plan.page_height + local_y;
            let plain = pick_plain_frame(&img.name, &img.rgba, img.width, img.height, img.layout);
            log::debug!(
                "sheet {} {}x{} {:?} plain {:?} page {}",
                img.name,
                img.width,
                img.height,
                img.layout,
                plain,
                page
            );
            // F4: `plan_pages`' defensive oversize fallback registers a sheet
            // wider than the page at `(0,0)`. Clamp the pixel copy (and the
            // rect below) to the columns that fit the page row with the
            // right PAD border intact (`page_width - local_x - PAD`), so it
            // can neither bleed into the next row nor run past the last page
            // nor consume the padding margin. Retail sheets always fit
            // (`w <= bin_width`), so `copy_w` is `img.width` there and this
            // is a no-op on the content path.
            let copy_w = plan
                .page_width
                .saturating_sub(local_x.saturating_add(PAD))
                .min(img.width);
            let page_base = page as usize * page_stride;
            for row_px in 0..img.height as usize {
                let src = row_px * img.width as usize * 4;
                let dst = page_base
                    + ((local_y as usize + row_px) * plan.page_width as usize + local_x as usize)
                        * 4;
                pixels[dst..dst + copy_w as usize * 4]
                    .copy_from_slice(&img.rgba[src..src + copy_w as usize * 4]);
            }
            sheets.insert(
                img.name.clone(),
                SheetRect {
                    x: px,
                    y: py,
                    width: copy_w,
                    height: img.height,
                    plain_frame: plain,
                },
            );
        }

        log::info!(
            "atlas pages: {} layer(s) of {}x{}, grid {}x{} (virtual {}x{})",
            plan.count,
            plan.page_width,
            plan.page_height,
            plan.cols,
            plan.rows,
            width,
            height
        );
        Self {
            width,
            height,
            pixels,
            sheets,
            page_width: plan.page_width,
            page_height: plan.page_height,
            page_cols: plan.cols,
            page_rows: plan.rows,
            page_count: plan.count,
        }
    }

    pub fn sheet(&self, name: &str) -> Option<&SheetRect> {
        self.sheets.get(name)
    }

    /// The packed page height [`build_ref`] would produce for `images`,
    /// WITHOUT copying any pixels — the same name-dedup, tallest-first stable
    /// sort and page-bounded skyline pass, returning only `plan.page_height`
    /// (the tallest LAYER, NOT the virtual `rows * page_height` grid height —
    /// B05: measuring the grid falsely overflowed the 8192 budget on
    /// multi-page layouts). The atlas budget guard
    /// (`assets::fit_bg_styles_to_atlas`) trials candidate background-sheet
    /// sets through this so it can measure overflow cheaply (the full
    /// `build_ref` allocates the whole atlas pixel buffer per trial).
    pub fn packed_height(images: &[AtlasImage], max_width: u32) -> u32 {
        let max_width = effective_max_width(max_width);
        // `layout_plan` owns the shared name-dedup / `__white` / tallest-first
        // sort / rect / `plan_pages` prep; the probe never touches the RGBA.
        let white = AtlasImage {
            name: "__white".into(),
            width: 4,
            height: 4,
            rgba: Vec::new(),
            layout: SheetLayout::Tile,
        };
        let (_order, plan) = layout_plan(images, &white, max_width);
        // B05: the guard measures the tallest LAYER, not the virtual grid.
        plan.page_height
    }

    pub fn memory_bytes(&self) -> usize {
        self.pixels.len()
    }

    /// True when every pixel of the 16x16 frame at `(fx, fy)` inside `sheet`
    /// is opaque (alpha >= [`PLAIN_ALPHA`], the plain-frame picker's tolerance).
    /// The answer is stored on `FrameTex.opaque` / `TypeTex.plain_opaque`
    /// (`tr-app/src/assets.rs`); nothing culls on it today — the wall/background
    /// skip is the separate `tile_hides_wall` gate (`WallDrawing.FullTile`).
    pub fn frame_is_opaque(&self, sheet: &SheetRect, fx: i16, fy: i16) -> bool {
        if fx < 0 || fy < 0 {
            return false;
        }
        self.rect_is_opaque(sheet, fx as u32, fy as u32, 16, 16)
    }

    /// True when every pixel of an arbitrary source rect inside `sheet` is opaque.
    pub fn rect_is_opaque(&self, sheet: &SheetRect, fx: u32, fy: u32, w: u32, h: u32) -> bool {
        if fx + w > sheet.width || fy + h > sheet.height {
            return false;
        }
        let stride = self.page_width as usize * 4;
        let mut i = self.sample_offset(sheet, fx, fy) + 3;
        for _ in 0..h {
            for x in 0..w {
                if self.pixels[i + x as usize * 4] < PLAIN_ALPHA {
                    return false;
                }
            }
            i += stride;
        }
        true
    }

    /// The RGBA byte offset of `(fx, fy)` inside `sheet`'s page — the page
    /// decode the opaque checks (and the tests) share. The sheet never
    /// straddles a page edge, so `sheet.width`/`height` stay inside one page.
    ///
    /// Public because `pixels` is page-major with a per-page row stride
    /// (`page_width`, NOT the virtual `width`), so every out-of-module reader
    /// must decode through here instead of re-deriving the index from
    /// [`Atlas::width`]. Callers stay inside `sheet` (`fx < sheet.width`,
    /// `fy < sheet.height`); like the opaque checks, this does not re-check
    /// the page bounds.
    pub fn sample_offset(&self, sheet: &SheetRect, fx: u32, fy: u32) -> usize {
        let pw = self.page_width.max(1);
        let ph = self.page_height.max(1);
        let col = sheet.x / pw;
        let row = sheet.y / ph;
        let page = row * self.page_cols + col;
        let local_x = sheet.x - col * pw;
        let local_y = sheet.y - row * ph;
        (page as usize * pw as usize * ph as usize
            + (local_y + fy) as usize * pw as usize
            + (local_x + fx) as usize)
            * 4
    }
}

/// The shared layout prep for [`Atlas::build_ref`] and [`Atlas::packed_height`]:
/// name dedup, synthetic `__white` when absent, tallest-first stable sort,
/// PAD-inflated rects and the page plan. `white` is supplied by the caller so
/// the returned `order` can borrow it (it outlives the call).
fn layout_plan<'a>(
    images: &'a [AtlasImage],
    white: &'a AtlasImage,
    max_width: u32,
) -> (Vec<&'a AtlasImage>, PagePlan) {
    // Name dedup (S1-G-12b): the enumeration decodes some sheets twice
    // (41 of the 48 `Projectile_*` names in `STATIC_SHEET_NAMES` are also
    // packed by the `proj_data` loop), but the `sheets` HashMap keeps one
    // rect per name — the other copy's pixels were dead weight in the
    // atlas. Keep the FIRST occurrence of each name: both copies are the
    // same file decoded twice, so the pixels are identical and every
    // lookup samples the same texels as before (the old last-write-wins
    // rect pointed at an identical copy).
    let mut seen = std::collections::HashSet::with_capacity(images.len());
    let mut order: Vec<&AtlasImage> = images
        .iter()
        .filter(|i| seen.insert(i.name.as_str()))
        .collect();
    if !order.iter().any(|i| i.name == "__white") {
        order.push(white);
    }
    // Tallest first keeps the skyline low; the stable sort breaks size
    // ties by input order, so the layout is a pure function of the list.
    order.sort_by(|a, b| b.height.cmp(&a.height).then(b.width.cmp(&a.width)));

    // Skyline bottom-left packing (S1-G-12b), now page-bounded: the
    // tallest-first pass fills each `max_width`-square page until the next
    // sheet would cross the page's bottom edge, then opens a fresh page.
    // The page size is the caller's `max_width` in BOTH axes, so every
    // page fits even an 8192-limited GPU; the pages are then arranged in
    // a small grid whose virtual dimensions are the uv denominator.
    // Deterministic: the same sort + the same fixed tie-break scan over
    // the same input; every consumer reads its UVs through `sheets`.
    let rects: Vec<(u32, u32)> = order
        .iter()
        .map(|i| (i.width + PAD, i.height + PAD))
        .collect();
    let plan = plan_pages(&rects, max_width);
    (order, plan)
}

/// The page plan for one pack: where every rect landed, how tall each page's
/// skyline grew, and the page grid the layers upload as.
struct PagePlan {
    /// Per input rect: `(page index, x, y)` in PAD-inset bin coordinates.
    placements: Vec<(u32, u32, u32)>,
    page_width: u32,
    /// Uniform page layer height (`max(page_used) + PAD`) — every page is
    /// padded to it so the grid decode is a pure row/column split.
    page_height: u32,
    cols: u32,
    rows: u32,
    /// Allocated layers. The grid may be larger (`cols * rows`); empty cells
    /// are never addressed because no sheet is placed there.
    count: u32,
}

/// Page-bounded skyline packing: the same bottom-left scan the single-page
/// packer used, but the bin also has a `bin_capacity` height and a rect that
/// would cross it opens a new page. `page_width` is the caller's `max_width`
/// in BOTH axes, so each layer fits an 8192-limited GPU; the pages are then
/// arranged in the smallest grid that keeps the virtual atlas inside the
/// port's 16384 texture bound in BOTH axes. If no column count at the
/// requested width can satisfy the height bound (a 16384-wide page allows a
/// single column), the pack falls back to a smaller page width.
///
/// Deterministic: the same tallest-first order, the same fixed tie-break
/// scan and the same page-flush rule, so the layout is a pure function of the
/// input (the world-swap `build_ref` contract). Mirrored by
/// `tools/atlas_sim.js` for the measured-height evidence in ANALYSIS "The
/// atlas skyline packer".
fn plan_pages(rects: &[(u32, u32)], max_width: u32) -> PagePlan {
    let mut page_width = max_width.max(1);
    loop {
        let plan = plan_pages_at(rects, page_width, false);
        // Virtual grid: `cols * page_width <= 16384` (by `max_cols`) and
        // `rows * page_height <= 16384`. When the height bound cannot be met
        // at this page width, repack at half the width for more columns.
        if plan.rows.saturating_mul(plan.page_height) <= 16384 || page_width <= 64 {
            if plan.rows.saturating_mul(plan.page_height) <= 16384 {
                return plan;
            }
            // The set's pixel area exceeds the 16384x16384 virtual uv address
            // space at EVERY page width (the full retail set plus a large
            // world's 190 tile sheets crosses it). The virtual grid is only
            // the uv denominator, never a texture: keep the widest page (it
            // needs the fewest array layers) and let the HEIGHT exceed 16384
            // while the width stays inside it and every layer is still
            // <= max_width tall (`count` stays far below the GPU's
            // `max_texture_array_layers` = 256).
            let fallback = plan_pages_at(rects, max_width.max(1), true);
            log::warn!(
                "atlas virtual grid {}x{} exceeds 16384 px ({} layers of {}x{}): uv height bound relaxed",
                fallback.cols * fallback.page_width,
                fallback.rows * fallback.page_height,
                fallback.count,
                fallback.page_width,
                fallback.page_height
            );
            return fallback;
        }
        page_width = (page_width / 2).max(64);
    }
}

fn plan_pages_at(rects: &[(u32, u32)], page_width: u32, allow_tall: bool) -> PagePlan {
    let page_width = page_width.max(1);
    let bin_width = page_width.saturating_sub(PAD).max(1);
    // B05: the page HEIGHT is bounded independently of the width — a 16384 px
    // page (16k devices) must still pack a <= 8192 px tall layer so the
    // strict-GPU bound holds. A single sheet taller than the page still owns
    // its layer (`skyline_pack` always places the first rect; retail sheets
    // are all far under 8192).
    let bin_capacity = page_width.min(8192).saturating_sub(PAD).max(1);

    let mut placements: Vec<(u32, u32, u32)> = Vec::with_capacity(rects.len());
    let mut page_used: Vec<u32> = Vec::new();
    let mut next = 0usize;
    while next < rects.len() {
        let page = page_used.len() as u32;
        let (positions, used, placed) = skyline_pack(&rects[next..], bin_width, bin_capacity);
        for (x, y) in positions {
            placements.push((page, x, y));
        }
        if placed == 0 {
            // Unreachable for retail sheets (`w <= bin_width` holds: the
            // pre-paging packer asserted the same bound). Register the sheet
            // anyway so no name ever disappears from the atlas; `build_ref`
            // clamps that sheet's pixel copy and rect to the page row (F4).
            let (_w, h) = rects[next];
            placements.push((page, 0, 0));
            page_used.push(h);
            next += 1;
        } else {
            page_used.push(used);
            next += placed;
        }
    }
    if page_used.is_empty() {
        page_used.push(0);
    }
    let count = page_used.len() as u32;
    let page_height = (page_used.iter().copied().max().unwrap_or(0) + PAD).max(1);

    // Keep the virtual grid inside the port's 16384 texture bound (the same
    // cap `gpu.rs` requests) in BOTH axes: `cols * page_width <= 16384` and
    // `rows * page_height <= 16384`. With `max_width = 8192` and a layer
    // <= 8192 tall this allows two columns and up to two rows (four
    // 8192-page layers) before the bound — the full retail set currently
    // needs three. When the rows would break the height bound, widen past
    // the square grid; `plan_pages` repacks at a smaller width if even
    // `max_cols` cannot hold the needed columns.
    let max_cols = (16384 / page_width).max(1);
    let max_rows = if allow_tall {
        count
    } else {
        (16384 / page_height).max(1)
    };
    let cols = if count <= 1 {
        1
    } else {
        let sqrt = (count as f64).sqrt().ceil() as u32;
        sqrt.max(count.div_ceil(max_rows))
            .clamp(1, max_cols)
            .min(count)
    };
    let rows = count.div_ceil(cols).max(1);

    PagePlan {
        placements,
        page_width,
        page_height,
        cols,
        rows,
        count,
    }
}

/// Skyline bottom-left packing for ONE page: places rects (already in
/// tallest-first order) until the next one would cross `bin_capacity`, and
/// returns `(positions, used_height, placed_count)` in PAD-inset bin
/// coordinates. The first rect of a page is always placed — a sheet taller
/// than the page owns its layer (retail sheets are all far under 8192).
///
/// The scan is exactly the pre-paging single-page packer's: each rect tries
/// every skyline node's left edge, the placement `y` is the max skyline
/// height over the span, and the winner minimises `(y, waste, x)` — bottom
/// left first, then the least area buried under the rect, then leftmost. All
/// keys are integers and the node order is fixed, so the layout is a pure
/// function of the input.
fn skyline_pack(
    rects: &[(u32, u32)],
    bin_width: u32,
    bin_capacity: u32,
) -> (Vec<(u32, u32)>, u32, usize) {
    // (x, y, width), sorted by x, covering [0, bin_width).
    let mut nodes: Vec<(u32, u32, u32)> = vec![(0, 0, bin_width)];
    let mut positions: Vec<(u32, u32)> = Vec::new();
    let mut used = 0u32;
    for &(w, h) in rects {
        let Some((x, y, _)) = skyline_best(&nodes, w, bin_width) else {
            break; // wider than the page: defensive fallback in `plan_pages`
        };
        // Flush the page before a rect would cross its bottom edge.
        if !positions.is_empty() && y.saturating_add(h) > bin_capacity {
            break;
        }
        skyline_place(&mut nodes, x, y, w, h);
        positions.push((x, y));
        used = used.max(y + h);
        if y + h > bin_capacity {
            break; // forced oversize placement owns this page alone
        }
    }
    let placed = positions.len();
    (positions, used, placed)
}

/// The bottom-left skyline scan for one rect against a node list: returns
/// `(x, y, waste)` of the winning slot, or `None` when the rect is wider than
/// the bin. Portion of the original `skyline_pack` split out so `plan_pages`
/// can flush a page between placements without reimplementing the scan.
fn skyline_best(nodes: &[(u32, u32, u32)], w: u32, bin_width: u32) -> Option<(u32, u32, u64)> {
    if w > bin_width {
        return None;
    }
    let mut best: Option<(u32, u32, u64)> = None; // (x, y, waste)
    for i in 0..nodes.len() {
        let x = nodes[i].0;
        if x + w > bin_width {
            continue;
        }
        // y = max skyline height over [x, x + w); waste = the area between
        // that height and the skyline under the span.
        let mut y = 0u32;
        let mut waste = 0u64;
        let mut acc = 0u32;
        let mut j = i;
        while acc < w && j < nodes.len() {
            let (_, ny, nw) = nodes[j];
            y = y.max(ny);
            let seg = nw.min(w - acc);
            acc += seg;
            j += 1;
        }
        if acc < w {
            continue; // the span runs off the bin's right edge
        }
        acc = 0;
        for k in i..j {
            let (_, ny, nw) = nodes[k];
            let seg = nw.min(w - acc);
            waste += seg as u64 * (y - ny) as u64;
            acc += seg;
        }
        let better = match best {
            None => true,
            Some((bx, by, bw)) => {
                y < by || (y == by && (waste < bw || (waste == bw && x < bx)))
            }
        };
        if better {
            best = Some((x, y, waste));
        }
    }
    best
}

/// Insert the placed rect `(x, y + h, w)` into the node list, trimming/splitting
/// the covered nodes and merging adjacent equal-height ones.
fn skyline_place(nodes: &mut Vec<(u32, u32, u32)>, x: u32, y: u32, w: u32, h: u32) {
    let mut next: Vec<(u32, u32, u32)> = Vec::with_capacity(nodes.len() + 1);
    let mut inserted = false;
    for &(nx, ny, nw) in nodes.iter() {
        let nend = nx + nw;
        if nend <= x || nx >= x + w {
            // untouched; keep x order when splicing the new node in
            if !inserted && nx > x {
                next.push((x, y + h, w));
                inserted = true;
            }
            next.push((nx, ny, nw));
            continue;
        }
        if !inserted {
            if nx < x {
                next.push((nx, ny, x - nx));
            }
            next.push((x, y + h, w));
            inserted = true;
        }
        if nend > x + w {
            next.push((x + w, ny, nend - (x + w)));
        }
    }
    if !inserted {
        next.push((x, y + h, w));
    }
    // Merge adjacent equal-height nodes.
    let mut merged: Vec<(u32, u32, u32)> = Vec::with_capacity(next.len());
    for n in next {
        if let Some(last) = merged.last_mut() {
            if last.1 == n.1 && last.0 + last.2 == n.0 {
                last.2 += n.2;
                continue;
            }
        }
        merged.push(n);
    }
    *nodes = merged;
}

/// Chooses a "plain" (fully interior) 16x16 frame from a tileset sheet.
///
/// Heuristic: prefer fully opaque frames whose border ring is bright and close to
/// the frame's average colour (edge/corner frames are outlined with dark pixels).
fn pick_plain_frame(
    name: &str,
    rgba: &[u8],
    width: u32,
    height: u32,
    layout: SheetLayout,
) -> (i16, i16) {
    const ART: u32 = 16;
    let (stride, inset) = layout.geometry();
    if layout == SheetLayout::Raw || width < stride || height < stride {
        return (inset as i16, inset as i16);
    }
    let cols = width / stride;
    let rows = height / stride;
    if cols == 0 || rows == 0 {
        return (0, 0);
    }

    let mut best = ((inset as i16, inset as i16), f32::MIN);
    for row in 0..rows {
        for col in 0..cols {
            let ox = col * stride + inset;
            let oy = row * stride + inset;
            let mut border_sum = 0f32;
            let mut border_n = 0f32;
            let mut min_alpha = 255u8;
            let mut lum_sum = 0f32;

            for py in 0..ART {
                for px in 0..ART {
                    let i = (((oy + py) * width + ox + px) * 4) as usize;
                    let (r, g, b, a) = (rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]);
                    min_alpha = min_alpha.min(a);
                    let lum = 0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32;
                    lum_sum += lum;
                    if px < 2 || py < 2 || px > 13 || py > 13 {
                        border_sum += lum;
                        border_n += 1.0;
                    }
                }
            }
            if min_alpha < PLAIN_ALPHA {
                continue;
            }
            let border = border_sum / border_n;
            let center = lum_sum / 256.0;
            // Bright border, close to the middle colour -> interior tile.
            let score = border - (border - center).abs() * 2.0;
            if score > best.1 {
                best = ((ox as i16, oy as i16), score);
            }
        }
    }
    if best.1 == f32::MIN {
        log::debug!("sheet {name} {width}x{height} {layout:?}: no fully opaque 16x16 frame");
    }
    best.0
}

/// Builds an 8x8 bitmap-font sheet (ASCII 32..127) as an atlas image.
/// Returns (image, glyph_width_px).
pub fn font_sheet() -> (AtlasImage, u32) {
    let chars = 96u32;
    let gw = 8u32;
    let width = chars * gw;
    let height = 8;
    let mut rgba = vec![0u8; (width * height * 4) as usize];

    for (ci, ch) in (32u8..128).enumerate() {
        let glyph = font8x8::BASIC_FONTS.get(ch as char).unwrap_or([0; 8]);
        for (row, bits) in glyph.iter().enumerate() {
            // bit 0 is the leftmost pixel in font8x8's LSB-first layout
            for col in 0..8usize {
                if bits & (1 << col) != 0 {
                    let x = ci as u32 * gw + col as u32;
                    let y = row as u32;
                    let i = ((y * width + x) * 4) as usize;
                    rgba[i] = 255;
                    rgba[i + 1] = 255;
                    rgba[i + 2] = 255;
                    rgba[i + 3] = 255;
                }
            }
        }
    }

    (
        AtlasImage {
            name: "__font".into(),
            width,
            height,
            rgba,
            layout: SheetLayout::Tile,
        },
        gw,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sheet(name: &str, w: u32, h: u32, seed: u8) -> AtlasImage {
        AtlasImage {
            name: name.into(),
            width: w,
            height: h,
            rgba: (0..(w * h * 4))
                .map(|i| (i as u8).wrapping_add(seed))
                .collect(),
            layout: SheetLayout::Raw,
        }
    }

    /// `build_ref` is the world swap's packing path (it borrows the sheets so the
    /// decoded static half stays cached): it must place every sheet exactly where
    /// `build` would, pixel for pixel — otherwise a swapped world would draw with
    /// the boot world's UVs.
    #[test]
    fn build_ref_matches_build_bit_for_bit() {
        // `AtlasImage` is not `Clone` (the pixels are tens of MB), so the list
        // is built twice from the same recipe.
        let recipe = || {
            vec![
                sheet("Tiles_1", 16, 16, 1),
                sheet("Tiles_2", 32, 48, 2),
                sheet("Wall_3", 36, 36, 3),
                sheet("Item_4", 20, 20, 4),
                sheet("Tall_5", 8, 200, 5),
            ]
        };
        let sheets = recipe();
        let owned = Atlas::build(recipe(), 512);
        let borrowed = Atlas::build_ref(&sheets, 512);

        assert_eq!(owned.width, borrowed.width);
        assert_eq!(owned.height, borrowed.height);
        assert_eq!(owned.pixels, borrowed.pixels, "the packed pixels must match");
        assert_eq!(owned.sheets.len(), borrowed.sheets.len());
        for (name, rect) in &owned.sheets {
            let other = borrowed.sheets.get(name).expect("same sheet set");
            assert_eq!((rect.x, rect.y), (other.x, other.y), "{name} placement");
            assert_eq!(rect.plain_frame, other.plain_frame, "{name} plain frame");
        }
        // The synthetic white sheet both paths add is not in the caller's list.
        assert!(!sheets.iter().any(|s| s.name == "__white"));
        assert!(borrowed.sheets.contains_key("__white"));
    }

    // --- S1-G-12b: the skyline packer's witnesses (written, not run —
    // code-only mode; no compiler invoked on this branch). ---

    /// Determinism: two `build_ref` runs over the same input must produce the
    /// identical layout AND the identical pixels (the world-swap contract —
    /// a swapped world draws with the boot world's UVs).
    #[test]
    fn skyline_layout_is_deterministic_across_runs() {
        let recipe = || {
            vec![
                sheet("Tiles_1", 288, 270, 1),
                sheet("Background_0", 48, 1400, 2),
                sheet("Item_71", 20, 20, 3),
                sheet("Gore_1", 16, 16, 4),
                sheet("Gore_2", 14, 12, 5),
                sheet("water_0", 48, 1360, 6),
                sheet("Cloud_3", 200, 90, 7),
                sheet("NPC_1", 40, 560, 8),
            ]
        };
        let a = Atlas::build(recipe(), 8192);
        let b = Atlas::build(recipe(), 8192);
        assert_eq!((a.width, a.height), (b.width, b.height));
        assert_eq!(a.pixels, b.pixels, "two runs must pack bit-identically");
        for (name, rect) in &a.sheets {
            let other = b.sheets.get(name).expect("same sheet set");
            assert_eq!(
                (rect.x, rect.y, rect.width, rect.height),
                (other.x, other.y, other.width, other.height),
                "{name} placement"
            );
        }
    }

    /// UV correctness: every sheet's pixels must land exactly at its
    /// `SheetRect` (the draw code samples through those rects), and the rect
    /// must stay inside the atlas with the PAD border.
    #[test]
    fn skyline_copies_every_sheet_to_its_rect() {
        let images = vec![
            sheet("Tiles_1", 288, 270, 11),
            sheet("Background_0", 48, 1400, 22),
            sheet("Item_71", 20, 20, 33),
            sheet("Gore_910", 512, 128, 44),
            sheet("water_0", 48, 1360, 55),
        ];
        let atlas = Atlas::build_ref(&images, 1024);
        for img in &images {
            let rect = atlas.sheet(&img.name).expect("sheet registered");
            assert_eq!((rect.width, rect.height), (img.width, img.height));
            assert!(rect.x >= PAD && rect.y >= PAD, "{} keeps the border", img.name);
            assert!(rect.x + rect.width <= atlas.width - PAD, "{} width", img.name);
            assert!(rect.y + rect.height <= atlas.height - PAD, "{} height", img.name);
            for row in 0..img.height as usize {
                let src = row * img.width as usize * 4;
                let dst = atlas.sample_offset(rect, 0, row as u32);
                assert_eq!(
                    &atlas.pixels[dst..dst + img.width as usize * 4],
                    &img.rgba[src..src + img.width as usize * 4],
                    "{} row {row} must match the source",
                    img.name
                );
            }
        }
    }

    /// No two sheets may overlap — checked on the PAD-inflated rects, so the
    /// padding reservation itself is part of the proof (bilinear bleeding
    /// must stay impossible).
    #[test]
    fn skyline_sheets_never_overlap_including_padding() {
        let images: Vec<AtlasImage> = (0..40u32)
            .map(|i| {
                sheet(
                    &format!("S_{i}"),
                    8 + (i * 7) % 60,
                    8 + (i * 13) % 120,
                    i as u8,
                )
            })
            .collect();
        let atlas = Atlas::build_ref(&images, 512);
        let rects: Vec<(u32, u32, u32, u32)> = images
            .iter()
            .map(|img| {
                let r = atlas.sheet(&img.name).unwrap();
                (r.x, r.y, r.width + PAD, r.height + PAD)
            })
            .collect();
        for i in 0..rects.len() {
            for j in (i + 1)..rects.len() {
                let (ax, ay, aw, ah) = rects[i];
                let (bx, by, bw, bh) = rects[j];
                assert!(
                    ax + aw <= bx || bx + bw <= ax || ay + ah <= by || by + bh <= ay,
                    "sheets {} and {} overlap (padding included)",
                    images[i].name,
                    images[j].name
                );
            }
        }
    }

    /// The backfill witness: a short sheet must land ON the shorter sheet's
    /// column (in the space beside the tall one) instead of opening a new
    /// row — the exact behaviour the shelf packer lacked (its stranded tails
    /// overflowed 8192 with the gore set). Hand-computable: bin 100, PAD 2,
    /// usable width 98.
    ///   Tall 40x80 → rect (42,82) at bin (0,0)   → atlas (2,2);
    ///   Wide 54x20 → rect (56,22) at bin (42,0)  → atlas (44,2), filling
    ///                the row exactly (42+56 = 98);
    ///   Small 30x10 → rect (32,12): x=0 gives y=82, x=42 gives y=22 —
    ///                bottom-left picks (42,22) → atlas (44,24).
    /// Height = 82 + PAD = 84; the shelf pass opens a third row (96 px).
    #[test]
    fn skyline_backfills_the_tall_sheets_tail() {
        let images = vec![
            sheet("Tall", 40, 80, 1),
            sheet("Wide", 54, 20, 2),
            sheet("Small", 30, 10, 3),
        ];
        let atlas = Atlas::build_ref(&images, 100);
        let tall = atlas.sheet("Tall").unwrap();
        let wide = atlas.sheet("Wide").unwrap();
        let small = atlas.sheet("Small").unwrap();
        assert_eq!((tall.x, tall.y), (PAD, PAD));
        assert_eq!((wide.x, wide.y), (PAD + 40 + PAD, PAD));
        assert_eq!(
            (small.x, small.y),
            (PAD + 40 + PAD, PAD + 20 + PAD),
            "the short sheet backfills beside the tall one, on the wide one"
        );
        assert_eq!(atlas.height, 84, "no third row: 2 + 80 + 2");
    }

    /// Name dedup: a sheet decoded twice (the 41 `Projectile_*` names that
    /// ride both `STATIC_SHEET_NAMES` and the `proj_data` loop) packs once —
    /// the FIRST occurrence wins. Both copies are the same file decoded
    /// twice, so the pixels are identical; the old packer's last-write-wins
    /// rect pointed at an identical copy, so every lookup samples the same
    /// texels. (The test uses different seeds to prove WHICH copy is kept.)
    #[test]
    fn duplicate_names_pack_once_first_wins() {
        let images = vec![
            sheet("Projectile_3", 22, 22, 7),
            sheet("Item_2", 16, 16, 1),
            sheet("Projectile_3", 22, 22, 9), // the second decode, different pixels
        ];
        let atlas = Atlas::build_ref(&images, 512);
        assert_eq!(atlas.sheets.len(), 3, "two names + the synthetic __white");
        let rect = atlas.sheet("Projectile_3").unwrap();
        // the FIRST copy's pixels (seed 7) must be at the rect
        let first = &images[0];
        for row in 0..first.height as usize {
            let src = row * first.width as usize * 4;
            let dst = atlas.sample_offset(rect, 0, row as u32);
            assert_eq!(
                &atlas.pixels[dst..dst + first.width as usize * 4],
                &first.rgba[src..src + first.width as usize * 4],
                "the first decode's pixels win"
            );
        }
    }

    /// The stress shape of the real failure: one tall band + ~1400 small
    /// same-band sheets (the gore set's shape) must fit a width-8192 bin well
    /// under the 8192 height bound. The shelf packer stranded a width tail
    /// per row here; the skyline backfills them. (The REAL-content proof with
    /// the actual gore+mount dims lives in assets.rs's
    /// `the_full_gore_and_mount_sheet_set_fits_the_strict_gpu_bound`.)
    #[test]
    fn skyline_fits_the_gore_shaped_stress_set() {
        let mut images = vec![
            sheet("Background_0", 48, 1400, 1),
            sheet("water_0", 48, 1360, 2),
            sheet("Tiles_0", 288, 270, 3),
        ];
        for i in 0..1400u32 {
            images.push(sheet(&format!("Gore_{i}"), 16 + i % 8, 16 + (i / 8) % 8, i as u8));
        }
        let atlas = Atlas::build_ref(&images, 8192);
        assert!(
            atlas.height <= 8192,
            "the gore-shaped set must fit: {} px",
            atlas.height
        );
        assert_eq!(atlas.sheets.len(), images.len() + 1, "+ __white");
    }

    // ---- Multi-page atlas (fix13): every page fits an 8k GPU, no sheet is
    // ever split across layers, and the virtual grid stays addressable. ----

    /// A content set taller than one page must open new layers; every sheet
    /// lands wholly on exactly one page (no uv cross a layer boundary) and
    /// its pixels copy to the decoded page offset.
    #[test]
    fn multi_page_splits_and_keeps_every_sheet_on_one_page() {
        let images: Vec<AtlasImage> = (0..40u32)
            .map(|i| sheet(&format!("P_{i}"), 60, 60, i as u8))
            .collect();
        let atlas = Atlas::build_ref(&images, 128);
        assert!(
            atlas.page_count > 1,
            "40 60x60 sheets cannot fit one 128 page (got {})",
            atlas.page_count
        );
        assert!(atlas.page_cols * atlas.page_rows >= atlas.page_count);
        assert_eq!(atlas.width, atlas.page_cols * atlas.page_width);
        assert_eq!(atlas.height, atlas.page_rows * atlas.page_height);
        for img in &images {
            let r = atlas.sheet(&img.name).expect("sheet registered");
            let lx = r.x % atlas.page_width;
            let ly = r.y % atlas.page_height;
            assert!(lx >= PAD && ly >= PAD, "{} keeps the page border", img.name);
            assert!(
                lx + r.width <= atlas.page_width - PAD,
                "{} right edge stays inside its page",
                img.name
            );
            assert!(
                ly + r.height <= atlas.page_height - PAD,
                "{} bottom edge stays inside its page",
                img.name
            );
            for row in 0..img.height as usize {
                let src = row * img.width as usize * 4;
                let dst = atlas.sample_offset(r, 0, row as u32);
                assert_eq!(
                    &atlas.pixels[dst..dst + img.width as usize * 4],
                    &img.rgba[src..src + img.width as usize * 4],
                    "{} row {row} landed on its page",
                    img.name
                );
            }
        }
    }

    /// The cheap height probe must equal the built page-layer height across
    /// page counts (the bg-budget guard's contract; B05 measures the tallest
    /// LAYER, not the virtual grid).
    #[test]
    fn multi_page_packed_height_matches_the_built_atlas() {
        let images: Vec<AtlasImage> = (0..30u32)
            .map(|i| sheet(&format!("Q_{i}"), 50, 40 + i * 3, i as u8))
            .collect();
        let atlas = Atlas::build_ref(&images, 128);
        assert!(atlas.page_count > 1);
        assert_eq!(Atlas::packed_height(&images, 128), atlas.page_height);
    }

    /// When the whole set fits one page, the page plan must be exactly the
    /// pre-paging unbounded skyline: same positions, same used height. This is
    /// the layout-equivalence proof for the target GPU (a 16384 page); B05
    /// caps the HEIGHT at 8192 even at that width, so the reference pack uses
    /// the same capacity.
    #[test]
    fn single_page_plan_matches_the_unbounded_skyline() {
        let rects: Vec<(u32, u32)> = (0..60u32)
            .map(|i| {
                let w = 8 + (i * 37) % 900;
                let h = 8 + (i * 53) % 700;
                (w + PAD, h + PAD)
            })
            .collect();
        let bin = 16384 - PAD;
        let cap = 8192 - PAD;
        let (positions, used, placed) = skyline_pack(&rects, bin, cap);
        assert_eq!(placed, rects.len());
        let plan = plan_pages(&rects, 16384);
        assert_eq!(plan.count, 1, "one 16384-wide page");
        assert_eq!(plan.cols, 1);
        assert_eq!(plan.rows, 1);
        assert_eq!(plan.page_width, 16384);
        assert!(plan.page_height <= 8192, "B05: the page layer stays <= 8192 tall");
        assert_eq!(plan.page_height, used + PAD);
        for (i, &(x, y)) in positions.iter().enumerate() {
            let (page, px, py) = plan.placements[i];
            assert_eq!(page, 0);
            assert_eq!((px, py), (x, y), "rect {i} placement");
        }
    }

    /// The upload buffer is exactly the page-major concatenation the GPU's
    /// `LayerMajor` texture array expects, and the grid keeps the port's
    /// 16384 texture bound at the production width.
    #[test]
    fn page_layers_are_the_upload_concatenation() {
        let images: Vec<AtlasImage> = (0..20u32)
            .map(|i| sheet(&format!("R_{i}"), 70, 50, i as u8))
            .collect();
        let atlas = Atlas::build_ref(&images, 128);
        let stride = (atlas.page_width * atlas.page_height * 4) as usize;
        assert_eq!(atlas.pixels.len(), stride * atlas.page_count as usize);
        assert!(atlas.page_count > 1);
        assert!(atlas.width <= 16384 && atlas.height <= 16384);
    }

    /// The production page width (8192) keeps every page uploadable on an
    /// 8192-limited GPU even when the full set spans several layers. Exercised
    /// through the plan (no pixel buffers) so the shape, not memory, is what
    /// the test spends.
    #[test]
    fn production_page_plan_never_exceeds_8192() {
        let mut rects = Vec::new();
        for _ in 0..40 {
            rects.push((2002u32, 2002u32)); // ~4x4 per page -> several pages
        }
        for i in 0..2000u32 {
            rects.push((18 + i % 8, 18 + (i / 8) % 8));
        }
        let plan = plan_pages(&rects, 8192);
        assert!(plan.count > 1, "the set spans pages");
        assert!(
            plan.page_width <= 8192 && plan.page_height <= 8192,
            "every layer fits an 8k GPU: {}x{}",
            plan.page_width,
            plan.page_height
        );
        assert_eq!(plan.placements.len(), rects.len(), "every rect placed");
        // No rect crosses its page's bottom edge (the skyline flushed first).
        for (&(_, h), &(_, _, y)) in rects.iter().zip(&plan.placements) {
            assert!(y + h <= plan.page_height, "rect crosses a page edge");
        }
    }

    /// The virtual page grid stays inside the port's 16384 texture bound in
    /// BOTH axes, including when a 16384-wide page allows a single column and
    /// when the set needs more pages than a 2x2 8192 grid holds (the pack then
    /// falls back to a smaller page width).
    #[test]
    fn virtual_grid_never_exceeds_16384() {
        let three_tall = vec![(9002u32, 8002u32); 3];
        let plan = plan_pages(&three_tall, 16384);
        assert!(
            plan.cols * plan.page_width <= 16384 && plan.rows * plan.page_height <= 16384,
            "16384-wide 3-page set: {}x{} grid",
            plan.cols * plan.page_width,
            plan.rows * plan.page_height
        );
        let many_tall = vec![(4002u32, 4002u32); 20];
        for width in [8192u32, 16384] {
            let plan = plan_pages(&many_tall, width);
            assert!(
                plan.cols * plan.page_width <= 16384 && plan.rows * plan.page_height <= 16384,
                "max_width={width}: {}x{} grid",
                plan.cols * plan.page_width,
                plan.rows * plan.page_height
            );
        }
    }

    /// A set whose pixel area exceeds the 16384x16384 virtual uv space (the
    /// full retail sheets plus a large world's 190 tile sheets — ~1.5 GB RGBA)
    /// must not degrade into 64 px pages with thousands of array layers (the
    /// 8505-layer `Texture` validation crash: `max_texture_array_layers` is
    /// 256). The plan keeps the widest page, lets the virtual grid HEIGHT
    /// exceed 16384 (the grid is only the uv denominator) and stays inside the
    /// layer budget and the width bound.
    #[test]
    fn oversized_set_relaxes_the_virtual_height_instead_of_shattering_pages() {
        let rects = vec![(602u32, 2052u32); 2000]; // 1.2G px > 16384^2
        let plan = plan_pages(&rects, 16384);
        assert_eq!(plan.page_width, 16384, "the widest page is kept");
        assert!(plan.page_height <= 8192, "page layer stays <= 8192 tall");
        assert!(
            plan.count <= 256,
            "layers stay under max_texture_array_layers: {}",
            plan.count
        );
        assert!(
            plan.cols * plan.page_width <= 16384,
            "the virtual width stays inside 16384: {}x{}",
            plan.cols * plan.page_width,
            plan.rows * plan.page_height
        );
        assert!(
            plan.rows * plan.page_height > 16384,
            "the height bound was relaxed for the oversized set"
        );
        assert_eq!(plan.placements.len(), rects.len(), "every rect placed");
    }

    /// c3431 — the `plan_pages` defensive oversize fallback lands the sheet
    /// at bin `(0, 0)` → page-local `(PAD, PAD)`; the pixel copy and rect
    /// clamp to `page_width - PAD` (the right PAD border stays clear), not
    /// `page_width`, so the fallback never consumes the padding margin.
    #[test]
    fn oversize_sheet_fallback_keeps_the_right_pad_border() {
        let images = vec![sheet("Huge", 200, 4, 3), sheet("Small", 8, 8, 5)];
        let atlas = Atlas::build_ref(&images, 64);
        let huge = atlas.sheet("Huge").expect("oversize sheet registered");
        let lx = huge.x % atlas.page_width;
        let ly = huge.y % atlas.page_height;
        assert_eq!((lx, ly), (PAD, PAD), "fallback lands at the page origin");
        assert_eq!(huge.height, 4);
        assert_eq!(
            huge.width,
            atlas.page_width - PAD - lx,
            "the copy stops PAD pixels before the page edge"
        );
        assert!(lx + huge.width <= atlas.page_width - PAD);
        for row in 0..huge.height as usize {
            let src = row * images[0].width as usize * 4;
            let dst = atlas.sample_offset(huge, 0, row as u32);
            assert_eq!(
                &atlas.pixels[dst..dst + huge.width as usize * 4],
                &images[0].rgba[src..src + huge.width as usize * 4],
                "row {row} copies the source's leading columns"
            );
        }
        // The right PAD columns of every copied page row stay untouched.
        for row_px in 0..huge.height as usize {
            let row_start = atlas.sample_offset(huge, 0, row_px as u32);
            let tail = row_start + huge.width as usize * 4;
            let row_end = row_start + (atlas.page_width as usize - lx as usize) * 4;
            assert!(
                atlas.pixels[tail..row_end].iter().all(|&b| b == 0),
                "the right PAD columns of copied page row {row_px} stay clear"
            );
        }
    }

    /// A07-0129: the device limit is an UPPER bound on the page width, never a
    /// floor to raise it (`limit.max(max_width)` packed 8192-wide pages on a
    /// 4096/2048-limited adapter, which wgpu then rejects when the atlas
    /// texture is created). C# keeps every sheet in its own small `Texture2D`
    /// (`Main.cs:60762-60768`), so splitting into more, smaller pages is the
    /// faithful fallback.
    #[test]
    fn a07_0129_page_width_is_capped_by_device_limit() {
        // Production caller bound is 8192.
        assert_eq!(
            effective_max_width_with(8192, None, Some(4096)),
            4096,
            "a 4096-limited adapter packs 4096 pages, not 8192"
        );
        assert_eq!(effective_max_width_with(8192, None, Some(2048)), 2048);
        assert_eq!(
            effective_max_width_with(8192, None, Some(16384)),
            16384,
            "a 16k adapter still gets the wider page"
        );
        assert_eq!(
            effective_max_width_with(8192, None, Some(65536)),
            16384,
            "the port's own 16384 cap still applies"
        );
        assert_eq!(
            effective_max_width_with(8192, None, None),
            8192,
            "no probe: the safe 8192 fallback"
        );
        // Smaller caller bounds (tests/debug witnesses) stay as asked and are
        // only capped by a known device limit.
        assert_eq!(effective_max_width_with(1024, None, Some(4096)), 1024);
        assert_eq!(effective_max_width_with(1024, None, Some(512)), 512);
        // The harness pin may lower the bound, but with a known device limit it
        // never asks for a page the device cannot create; with no probe (debug
        // tests, limit None) the pin stays the exact override as before.
        assert_eq!(
            effective_max_width_with(8192, Some(16384), Some(4096)),
            4096
        );
        assert_eq!(
            effective_max_width_with(8192, Some(4096), Some(8192)),
            4096
        );
        assert_eq!(
            effective_max_width_with(8192, Some(16384), None),
            16384
        );
        assert_eq!(
            effective_max_width_with(8192, Some(2048), Some(8192)),
            2048
        );
    }

    /// A07-0129: a smaller device limit really packs smaller pages and opens
    /// more of them (the pixel copy stays bounded by the page the GPU creates).
    #[test]
    fn a07_0129_smaller_device_limit_splits_into_more_pages() {
        // Dimensions only: `layout_plan` never reads the RGBA of the sheets.
        let images: Vec<AtlasImage> = (0..30u32)
            .map(|i| AtlasImage {
                name: format!("D_{i}"),
                width: 1000,
                height: 800,
                rgba: Vec::new(),
                layout: SheetLayout::Raw,
            })
            .collect();
        let white = AtlasImage {
            name: "__white".into(),
            width: 4,
            height: 4,
            rgba: Vec::new(),
            layout: SheetLayout::Tile,
        };
        let mut counts = Vec::new();
        for limit in [8192u32, 4096, 2048] {
            let width = effective_max_width_with(8192, None, Some(limit));
            let (_, plan) = layout_plan(&images, &white, width);
            assert_eq!(plan.page_width, limit, "page packs at the device width");
            assert!(plan.page_width <= limit, "page fits the device limit");
            counts.push(plan.count);
        }
        assert!(
            counts[0] < counts[1] && counts[1] < counts[2],
            "a smaller device limit must open more pages: 8192/4096/2048 -> {counts:?}"
        );
    }
}
