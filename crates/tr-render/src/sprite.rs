//! Instanced sprite renderer: one atlas, one pipeline, one draw call per layer.

use std::collections::HashMap;

use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

use crate::atlas::Atlas;
use crate::clip::{ClipStack, Rect as ClipRect};
use crate::font_atlas::FontAtlas;
use crate::gpu::Gpu;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
pub struct Globals {
    pub screen: [f32; 2],
    pub cam: [f32; 2],
    pub zoom: f32,
    pub time: f32,
    /// Screen-space RGB split for the "Trippy" light mode.
    pub aberration: f32,
    pub _pad: f32,
    pub texel: [f32; 2],
}

/// K10-6: the `Main.UIScale` UI globals. `SpriteBatch.Begin(...,
/// Main.UIScaleMatrix)` scales every interface coordinate by `UIScale` from
/// the top-left origin; the shader computes
/// `screen = (world - cam) * zoom + screen * 0.5`, so `zoom = S` and
/// `cam = screen / (2S)` yields exactly `screen = world * S`. Pure so the
/// geometry is test-pinned without a GPU.
pub fn ui_scale_globals(screen: [f32; 2], scale: f32, time: f32, texel: [f32; 2]) -> Globals {
    let s = if scale > 0.0 { scale } else { 1.0 };
    Globals {
        screen,
        cam: [screen[0] * 0.5 / s, screen[1] * 0.5 / s],
        zoom: s,
        time,
        aberration: 0.0,
        _pad: 0.0,
        texel,
    }
}

/// J6-2: the instance-pipeline top-left for an XNA `spriteBatch.Draw` whose
/// `position` is the ORIGIN anchor. XNA places the sprite so `origin` lands on
/// `position` and rotates about it; a point at un-rotated offset `q` from the
/// top-left maps to `position + R·(q − origin)`. The pipeline rotates about the
/// instance top-left `tl` (`tl + R·q`), so `tl = position − R·origin`. Pure so
/// the anchor math is test-pinned without a GPU. (The WORLD-range helper
/// `push_sprite_origin_rot` implements the other form, `pos + origin − R·origin`
/// — correct for callers passing the pre-rotation top-left. Callers that pass
/// the C# `position` anchor therefore pass `position − origin`; the remaining
/// anchor call sites from audit B1 (kite strings/tails/body, yoyo sprite) were
/// migrated in c32250/c32251.)
pub fn fx_origin_top_left(pos: [f32; 2], origin: [f32; 2], rot: f32) -> [f32; 2] {
    let (s, c) = rot.sin_cos();
    [
        pos[0] - (origin[0] * c - origin[1] * s),
        pos[1] - (origin[0] * s + origin[1] * c),
    ]
}

/// The vertex-colour corner the WGSL `vs_main` selects for the quad corner
/// `c` (`c[0]` = x, `c[1]` = y, both 0 at the top-left and 1 at the
/// bottom-right). `corners` is the [`SpriteInstance::corners`] array in
/// `VertexColors` order (TL, TR, BL, BR). Pure so the corner→vertex mapping is
/// test-pinned without a GPU; `sprite.wgsl`'s corner branch mirrors it exactly.
#[inline]
pub fn select_corner(corners: [[f32; 4]; 4], c: [f32; 2]) -> [f32; 4] {
    match (c[0] >= 0.5, c[1] >= 0.5) {
        (false, false) => corners[0], // TL
        (true, false) => corners[1],  // TR
        (false, true) => corners[2],  // BL
        (true, true) => corners[3],   // BR
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
pub struct SpriteInstance {
    pub pos: [f32; 2],
    pub size: [f32; 2],
    pub uv0: [f32; 2],
    pub uv1: [f32; 2],
    pub color: [f32; 4],
    /// Clockwise rotation in radians around the sprite's top-left corner.
    pub rot: f32,
    /// `PaintID` for the fragment-shader recolor (0 = unpainted). Matches
    /// `Main.ConvertPaintIdToTileShaderIndex`'s input ids.
    pub paint: f32,
    /// The armor-dye slot (0 = plain): 1-based index into the dye uniform
    /// table `set_dye_params` uploads — the per-instance channel for the
    /// port's `DrawData.shader` (`PlayerDrawHelper.cs:29-60` unpacks the C#
    /// side per draw entry).
    pub dye: u32,
    /// Which texture/page the instance samples.
    ///
    /// * `0` — the main atlas page 0, through the single-layer `texture_2d`
    ///   binding. (Map and render-target composites also ride `0`: their bind
    ///   groups substitute their own view for that binding.)
    /// * `1..atlas.page_count` — a main atlas page, through the
    ///   `texture_2d_array` binding (the multi-page atlas, fix13).
    /// * [`FONT_LAYER`]` | n` — font array layer `n` (the retail
    ///   `DynamicSpriteFont` glyph pages, `font_atlas::FontAtlas`).
    pub layer: u32,
    /// The scissor rect in force when the instance was pushed, as
    /// `[x, y, w, h]` in framebuffer pixels ([`crate::clip::NO_CLIP`] when
    /// unclipped). `UIElement.Draw`'s `OverflowHidden` path
    /// (`UIElement.cs:226-241`) is a device scissor in the C#; the port bakes
    /// the rect into the instance and the fragment shader discards outside it.
    pub clip: [f32; 4],
    /// The blend batch this instance rides ([`BlendMode`]): the C# ends and
    /// re-begins `Main.spriteBatch` around the additive / reverse-subtract
    /// batches (`Main.cs:28143-28182`); the port keeps one buffer and splits
    /// each range into contiguous blend runs in `draw_ranges` (S1-G-3).
    pub blend: u32,
    /// Per-corner vertex colours in `[r, g, b, a]` order — TL, TR, BL, BR
    /// (`Lighting.VertexColors`, `Lighting.cs:297-382`). The vertex shader picks
    /// one colour per quad corner (the same corner the position/uv uses) and
    /// the rasteriser interpolates it across the two triangles — exactly XNA's
    /// `SpriteBatch.Draw(..., VertexColors, ...)` path (`Main.tileBatch`).
    /// J5-11: `WallDrawing.cs:141` (`Lighting.GetCornerColors`) and the
    /// underground dirt backdrop (`Main.cs:54925-54928`) feed four distinct corners.
    ///
    /// Flat sprites set all four to [`Self::color`], so the pre-J5-11
    /// single-tint pipeline is byte-identical. This field sits after `blend`
    /// and BEFORE `sort` so `vertex_attr_array!`'s sequential offset walk
    /// (locations 11-14) lands exactly on it; `sort` stays the CPU-only tail.
    pub corners: [[f32; 4]; 4],
    /// The `TileBatch` layered-batch sort key (S1-G-11, research/41 D-3/D-11)
    /// as `[lo, hi]` words of [`crate::batch::sort_key`]'s u64 — CPU-only:
    /// `draw_ranges` stably reorders each blend run by it before upload and
    /// the GPU layout never reads it (the vertex attributes stop at the `BR`
    /// corner, location 14; `sort` is the trailing CPU-only 8 bytes on the
    /// stride). `[0, 0]` = unlayered: keeps push order, the frozen pre-S1-G-11
    /// default. Two u32 words instead of a u64 keep the struct 4-aligned with
    /// no implicit padding (Pod).
    pub sort: [u32; 2],
}

/// The sprite pipeline's blend batches (S1-G-3, research/41 D-2). The vanilla
/// frame runs at least three `SpriteBatch.Begin` blend configurations; one
/// blend state cannot express them all (`Main.cs:28150-28178`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u32)]
pub enum BlendMode {
    /// `BlendState.AlphaBlend` (`Main.cs:28182`, `:22612`) — the default
    /// batch; the premultiplied-source convention documented at the pipeline
    /// (`sprite.rs`'s alpha factors, research/41 D-2).
    ///
    /// S1-G-4 deviation (F479 c3445): XNA's targets are plain `Color` (no
    /// sRGB decode), so its `One, OneMinusSrcAlpha` blend runs on the
    /// gamma-encoded bytes (`dst_byte*(1-a) + src_byte*a`); the port's
    /// atlas view and render targets are `Rgba8UnormSrgb`, so the GPU
    /// decodes src/dst to linear light, blends there and re-encodes on
    /// store. The same linear-light deviation applies to the Additive and
    /// Multiply batches on the sRGB swapchain (C# blends gamma bytes on its
    /// non-sRGB backbuffer). The opaque `tex*tint` product is byte-exact
    /// (S1-G-4), but partial-alpha sprites differ by the documented
    /// linear-blend delta (~24.9 LSB at a=0.5,
    /// `f479_alpha_blend_linear_vs_gamma_delta`).
    #[default]
    AlphaBlend = 0,
    /// `BlendState.Additive` (`Main.cs:28178`, the Lightsbane magenta glow):
    /// XNA's stock additive state — `(SourceAlpha, One)` Add on both the
    /// color and the alpha channels.
    Additive = 1,
    /// `Main._multiplyBlendState` (`Main.cs:28150-28158`): the custom
    /// "multiply" batch — `ReverseSubtract` with `ColorSourceBlend =
    /// SourceAlpha`, `ColorDestinationBlend = One`, and the same three
    /// fields on the alpha channel (`dst − src·srcAlpha`).
    Multiply = 2,
}

impl BlendMode {
    /// The fixed-function blend factors, 1:1 with the C# `BlendState` fields
    /// (`Main.cs:28150-28158` for Multiply; XNA's stock `BlendState.Additive`
    /// for Additive). The fragment output is unchanged across the modes —
    /// exactly like the vanilla, where the same SpriteBatch shader feeds all
    /// three `Begin` configurations and only the device blend state differs.
    pub fn blend_state(self) -> wgpu::BlendState {
        match self {
            Self::AlphaBlend => wgpu::BlendState {
                color: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::One,
                    dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                    operation: wgpu::BlendOperation::Add,
                },
                alpha: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::One,
                    dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                    operation: wgpu::BlendOperation::Add,
                },
            },
            // XNA `BlendState.Additive`: SourceAlpha/One, Add — color and
            // alpha alike (`Main.cs:28178`'s Begin).
            Self::Additive => wgpu::BlendState {
                color: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::SrcAlpha,
                    dst_factor: wgpu::BlendFactor::One,
                    operation: wgpu::BlendOperation::Add,
                },
                alpha: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::SrcAlpha,
                    dst_factor: wgpu::BlendFactor::One,
                    operation: wgpu::BlendOperation::Add,
                },
            },
            // Main.cs:28150-28158 — ColorBlendFunction = ReverseSubtract,
            // ColorDestinationBlend = One, ColorSourceBlend = SourceAlpha;
            // AlphaBlendFunction/AlphaDestinationBlend/AlphaSourceBlend the
            // same. ReverseSubtract computes `dst·dstFactor − src·srcFactor`.
            Self::Multiply => wgpu::BlendState {
                color: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::SrcAlpha,
                    dst_factor: wgpu::BlendFactor::One,
                    operation: wgpu::BlendOperation::ReverseSubtract,
                },
                alpha: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::SrcAlpha,
                    dst_factor: wgpu::BlendFactor::One,
                    operation: wgpu::BlendOperation::ReverseSubtract,
                },
            },
        }
    }
}

/// One dye uniform-table row: the pass mode, `_uSaturation` and the two colors.
/// Mirrors `sprite.wgsl`'s `DyeParam` (mode 1..=8 = Colored/Gradient families,
/// 9..=41 = explicit `LoadArmorDyes` passes, 0/other = plain).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
pub struct DyeParam {
    pub mode: u32,
    /// C# `ArmorShaderData._uSaturation` (`ArmorShaderData.cs:14,78,172-176`).
    pub sat: f32,
    pub _pad: [u32; 2],
    pub color: [f32; 4],
    pub secondary: [f32; 4],
}

/// The dye uniform table's fixed length (`sprite.wgsl` declares the same
/// array bound; one row per C# `BindShader` binding — 120 — plus headroom).
pub const DYE_TABLE_LEN: usize = 128;

/// Bit 31 of [`SpriteInstance::layer`]: the instance samples the BC2 font
/// texture array instead of the multi-page RGBA atlas. The retail font layers
/// are 1-based in `font_atlas::PageRect`; [`SpriteRenderer::push_font_glyph`]
/// maps `n` to `FONT_LAYER | (n - 1)` (0-based array index).
pub const FONT_LAYER: u32 = 0x8000_0000;

/// Bit 31 of [`SpriteInstance::dye`]: the flat `ColorOnly` silhouette pass
/// (`sprite.wgsl`): the fragment outputs the tint rgb × the texture alpha
/// instead of the textured sample — XNA's `ColorOnly` pass draws
/// `color.rgb * tex.a` (`ContentSamples.DyeShaderIDs.ColorOnlyShaderIndex`,
/// `AnOutlinedDrawRenderTargetContent.cs:25/:37/:57`).
/// [`SpriteRenderer::push_ui_sprite_silhouette`] sets it.
pub const DYE_SILHOUETTE: u32 = 0x8000_0000;

/// Bit 30 of [`SpriteInstance::dye`]: the dye value carries a tile-paint id
/// (`low 30 bits`, `TEDisplayDoll.cs:496` `PackShader(tile.color(),
/// TilePaintID)`) instead of an armor-dye slot. `sprite.wgsl` then runs the
/// `paint_recolor` pass (`Main.ConvertPaintIdToTileShaderIndex`).
pub const DYE_TILE_PAINT: u32 = 0x4000_0000;

#[derive(Default, Clone, Copy, Debug)]
pub struct RenderStats {
    pub instances: u32,
    pub draw_calls: u32,
    pub uploaded_bytes: u64,
}

/// The renderer's instance-buffer set — one `pass.draw` per non-empty
/// buffer per `draw_ranges` call (`sprite.rs::draw_ranges`): the background,
/// world, world-fx, map-back, map and UI ranges. The honest draw-call bound
/// the docs claim (`docs/ARCHITECTURE.md`'s renderer rows; S1-G-12 corrected
/// the stale "2 draw calls" — the real structure is up to 6 per frame, 3 + 3
/// under the split post path with 1..4 filter passes on top). S1-G-3 adds
/// blend-run splits inside a range: each contiguous [`BlendMode`] run is its
/// own draw, so a range holding the Lightsbane multiply/additive batches
/// (`Main.cs:28143-28182`) costs up to 3 draws instead of 1 (up to 8 per
/// frame when both batches are live). S1-G-11 reorders instances inside a
/// blend run by the TileBatch sort key before upload (`batch.rs`), never
/// across runs: the blend-batch boundaries stay exactly where the C# put
/// them, and an all-zero-key range uploads byte-identically to before.
pub const PASS_BUFFERS: usize = 6;

/// The port's `TileBatch` pass state (`TileBatch.cs:105-119`, `:235-255`,
/// `:538-555`, `:672-725`): the one-shot layer cursor, the pass epoch and
/// the count of world sprites queued in the current pass.
///
/// `TileBatch.End` flushes its queued buckets and resets the state
/// (`TileBatch.cs:538-555`, `:717-724`), so a following pass always draws
/// after it — its layer numbering restarts at 0. The fused `world` range
/// sorts all passes together, so the epoch rides the free top 16 bits of
/// the u64 sort key (bits 48..63; [`crate::batch::sort_key`] uses bits
/// 0..47): pass N's keys sort after every pass < N's, preserving the End
/// boundaries while the epoch-0 first pass keeps the exact old keys.
#[derive(Default, Clone, Debug)]
struct TileBatchState {
    cursor: Option<crate::batch::BatchCursor>,
    epoch: u16,
    queued: usize,
    /// `_textureIdLookup` (`TileBatch.cs:131`): stable sheet id -> 0-based
    /// first-use ordinal within the current pass.
    texture_ordinals: std::collections::HashMap<u32, u16>,
    /// `_passTextureCount` (`TileBatch.cs:129`): next first-use ordinal.
    next_texture_ordinal: u16,
}

impl TileBatchState {
    /// `TileBatch.SetLayer` + `SetLayerStack` (`TileBatch.cs:235-255`):
    /// the runtime `layer < 2^24` bound (`ArgumentOutOfRangeException`,
    /// `:237-240`) and the first-layer-after-sprites check
    /// (`InvalidOperationException`, `:246-250`), both panics in the port.
    fn set_layer(&mut self, layer: u32, stack: u8) {
        assert!(layer < 1 << 24, "Max Layer Exceeded");
        if self.cursor.is_none() {
            assert!(
                self.queued == 0,
                "Sprites have already been added before setting the first layer"
            );
        }
        let stack = crate::batch::layer_stack(layer, stack);
        self.cursor
            .get_or_insert_with(Default::default)
            .set_layer(stack);
    }

    /// One world push's sort key (u64): counts the queued sprite, then
    /// resolves the epoch-prefixed key. Unlayered pushes keep key 0 in
    /// pass 0 (the frozen byte-identical default); after an `End` the
    /// pass epoch lifts them past every earlier pass.
    fn next_key(&mut self, tex: u32) -> u64 {
        self.queued = self.queued.saturating_add(1);
        let epoch = (self.epoch as u64) << 48;
        let Some(cursor) = self.cursor.as_mut() else {
            return epoch;
        };
        let layer = cursor.take_layer(tex);
        let texture_id = self.texture_id(tex);
        crate::batch::sort_key(layer, texture_id) | epoch
    }

    /// `CreateBatch`'s texture id (`TileBatch.cs:513-521`): the next 0-based
    /// ordinal on a sheet's first use in the pass, cached in `_textureIdLookup`.
    fn texture_id(&mut self, tex: u32) -> u32 {
        if let Some(&id) = self.texture_ordinals.get(&tex) {
            return id as u32;
        }
        let id = self.next_texture_ordinal;
        self.next_texture_ordinal = self.next_texture_ordinal.wrapping_add(1);
        self.texture_ordinals.insert(tex, id);
        id as u32
    }

    /// `TileBatch.End` (`TileBatch.cs:538-555`, `:717-725`): close the
    /// pass — drop the armed cursor, clear the queued count and bump the
    /// epoch so the next pass draws after this one.
    fn end_batch(&mut self) {
        self.cursor = None;
        self.queued = 0;
        // FlushLayered: _passTextureCount = 0; _textureIdLookup.Clear().
        self.texture_ordinals.clear();
        self.next_texture_ordinal = 0;
        self.epoch = self.epoch.saturating_add(1);
    }

    /// Start of a fresh range: the pass epoch restarts at 0 so a frame's
    /// keys do not depend on session history (the range is empty).
    fn reset(&mut self) {
        *self = Self::default();
    }
}

/// A07-0248: the reserved `TileBatch` stack byte tagging the per-frame
/// outline quads pushed by
/// [`SpriteRenderer::push_sprite_between_tiles_and_entities`]. Real tile
/// pushes only ever arm stack 0 or 1 (`SetLayer(layer, 0/1)`), so
/// [`SpriteRenderer::clear_world_between_tiles_and_entities`] can strip the
/// outline quads by this tag; it also parks the outline on top of the cell
/// layer's stack-0/1 sprites (the C# auto-increment on the outline texture
/// change, `TileBatch.cs:433-436`).
const BETWEEN_TILES_STACK: u8 = 0xFE;

/// A07-0248 — the sort key of an outline quad pushed after the tile passes:
/// the pass that just closed (`epoch - 1` in bits 48..63, strictly below the
/// `epoch << 48` entity tail) plus the cell's own `TileBatch` layer
/// (`TileDrawing.cs:885-896`, `single_tile_layer`) composed like a real push
/// ([`crate::batch::sort_key`]) with the reserved [`BETWEEN_TILES_STACK`]
/// tag. Epoch 0 (no tile pass ran) keeps key 0 (push order).
fn between_tiles_key(epoch: u16, layer: u32) -> u64 {
    if epoch == 0 {
        return 0;
    }
    let pass = ((epoch as u64) - 1) << 48;
    let stack = crate::batch::layer_stack(layer, BETWEEN_TILES_STACK);
    pass | crate::batch::sort_key(stack, 0)
}

/// Whether `sort` is an outline key produced by [`between_tiles_key`]
/// (A07-0248): the reserved [`BETWEEN_TILES_STACK`] sits in the stack byte
/// (bits 16..23 of the low word).
fn is_between_tiles_key(sort: [u32; 2]) -> bool {
    ((sort[0] >> 16) & 0xFF) == BETWEEN_TILES_STACK as u32
}

/// AUDIT-5 (C0673): remove the inter-layer outline quads from the `world`
/// range. `tagged` is the number of outline quads pushed since the last strip
/// (`SpriteRenderer::between_tiles_len`): zero returns before touching the
/// range, so a G6-kept frame with no outline avoids the O(N) `retain` over
/// the whole world buffer. Returns whether the range changed.
fn strip_between_tiles(world: &mut Vec<SpriteInstance>, tagged: usize) -> bool {
    if tagged == 0 {
        return false;
    }
    let before = world.len();
    world.retain(|i| !is_between_tiles_key(i.sort));
    world.len() != before
}

/// Grid cell edge (virtual atlas pixels) of [`SheetIndex`].
const SHEET_INDEX_CELL: u32 = 64;

/// AUDIT-5 (C0006/C0007/C0008): O(1) uv0 -> sheet point-location index — the
/// port's stand-in for the C# `Texture2D` reference comparison in
/// `TileBatch.GetNextSpriteIndex` (`TileBatch.cs:421-439`, `:513-521`).
///
/// The atlas sheets are rasterised once at construction into a uniform grid
/// over the virtual atlas pixel space: `cell_offsets` (CSR offsets of length
/// `cols * rows + 1`) index `candidates`, the sheet indices whose rect can
/// contain a uv0 inside that cell. A lookup probes only those few candidates
/// (exact `batch::sheet_rect_contains`, lowest id on the impossible overlap,
/// `None` when no sheet claims the uv) instead of scanning every sheet of the
/// atlas with a `String` HashMap hash per candidate — the old reverse-uv scan
/// ran on every tile push whose sheet differed from the previous one.
struct SheetIndex {
    cols: u32,
    rows: u32,
    cell_offsets: Vec<u32>,
    candidates: Vec<u32>,
    rects: Vec<[f32; 4]>,
    ids: Vec<u32>,
}

impl SheetIndex {
    fn build(
        sheets: &HashMap<String, [f32; 4]>,
        sheet_ids: &HashMap<String, u32>,
        atlas: (u32, u32),
    ) -> Self {
        let mut rects = Vec::with_capacity(sheets.len());
        let mut ids = Vec::with_capacity(sheets.len());
        for (name, rect) in sheets {
            rects.push(*rect);
            ids.push(sheet_ids.get(name).copied().unwrap_or(0));
        }
        let cols = atlas.0.max(1).div_ceil(SHEET_INDEX_CELL);
        let rows = atlas.1.max(1).div_ceil(SHEET_INDEX_CELL);
        let cells = (cols as usize) * (rows as usize);
        let mut offsets = vec![0u32; cells + 1];
        for rect in &rects {
            if let Some((c0, r0, c1, r1)) = Self::cell_span(rect, atlas, cols, rows) {
                for r in r0..=r1 {
                    for c in c0..=c1 {
                        offsets[(r * cols + c) as usize + 1] += 1;
                    }
                }
            }
        }
        for i in 0..cells {
            offsets[i + 1] += offsets[i];
        }
        let mut candidates = vec![0u32; offsets[cells] as usize];
        let mut cursor = offsets.clone();
        for (idx, rect) in rects.iter().enumerate() {
            if let Some((c0, r0, c1, r1)) = Self::cell_span(rect, atlas, cols, rows) {
                for r in r0..=r1 {
                    for c in c0..=c1 {
                        let cell = (r * cols + c) as usize;
                        candidates[cursor[cell] as usize] = idx as u32;
                        cursor[cell] += 1;
                    }
                }
            }
        }
        Self {
            cols,
            rows,
            cell_offsets: offsets,
            candidates,
            rects,
            ids,
        }
    }

    /// The grid cells a sheet rect can claim: `[rect[0]*aw - 0.5, rect[2]*aw)`
    /// virtual pixels (`batch::sheet_rect_contains`'s half-texel low slack,
    /// exclusive high edge), widened by one cell on both sides so float
    /// rounding at a cell boundary can never drop a sheet from the cell of a
    /// uv it contains (`sheet_rect_contains` still decides membership).
    fn cell_span(
        rect: &[f32; 4],
        atlas: (u32, u32),
        cols: u32,
        rows: u32,
    ) -> Option<(u32, u32, u32, u32)> {
        let aw = atlas.0.max(1) as f32;
        let ah = atlas.1.max(1) as f32;
        let cell = SHEET_INDEX_CELL as f32;
        let lo_x = rect[0] * aw - 0.5;
        let lo_y = rect[1] * ah - 0.5;
        let hi_x = rect[2] * aw;
        let hi_y = rect[3] * ah;
        if !(hi_x > lo_x && hi_y > lo_y) {
            return None;
        }
        if !lo_x.is_finite() || !lo_y.is_finite() || !hi_x.is_finite() || !hi_y.is_finite() {
            return None;
        }
        let max_c = cols as i64 - 1;
        let max_r = rows as i64 - 1;
        let c0 = ((lo_x / cell).floor() as i64 - 1).clamp(0, max_c) as u32;
        let r0 = ((lo_y / cell).floor() as i64 - 1).clamp(0, max_r) as u32;
        let c1 = ((hi_x / cell).floor() as i64).clamp(0, max_c) as u32;
        let r1 = ((hi_y / cell).floor() as i64).clamp(0, max_r) as u32;
        Some((c0, r0, c1, r1))
    }

    /// The grid cell a uv0 falls in (clamped to the grid; `sheet_rect_contains`
    /// rejects out-of-atlas uvs and NaNs).
    fn cell_of(&self, uv0: [f32; 2], atlas: (u32, u32)) -> (u32, u32) {
        let aw = atlas.0.max(1) as f32;
        let ah = atlas.1.max(1) as f32;
        let cell = SHEET_INDEX_CELL as f32;
        let c = ((uv0[0] * aw / cell).floor() as i64)
            .clamp(0, self.cols as i64 - 1) as u32;
        let r = ((uv0[1] * ah / cell).floor() as i64)
            .clamp(0, self.rows as i64 - 1) as u32;
        (c, r)
    }

    fn lookup(&self, uv0: [f32; 2], atlas: (u32, u32)) -> Option<(u32, [f32; 4])> {
        let (c, r) = self.cell_of(uv0, atlas);
        let cell = (r * self.cols + c) as usize;
        let start = self.cell_offsets[cell] as usize;
        let end = self.cell_offsets[cell + 1] as usize;
        let mut best: Option<(u32, [f32; 4])> = None;
        for &idx in &self.candidates[start..end] {
            let idx = idx as usize;
            let rect = &self.rects[idx];
            let id = self.ids[idx];
            if crate::batch::sheet_rect_contains(rect, uv0, atlas)
                && best.map_or(true, |(b, _)| id < b)
            {
                best = Some((id, *rect));
            }
        }
        best
    }
}

pub struct SpriteRenderer {
    /// One pipeline per [`BlendMode`], indexed by the mode's discriminant
    /// (S1-G-3): alpha-blend (the default), additive, reverse-subtract
    /// "multiply" — the C#'s three `SpriteBatch.Begin` blend batches
    /// (`Main.cs:28143-28182`).
    pub(crate) pipelines: [wgpu::RenderPipeline; 3],
    pub(crate) bgl: wgpu::BindGroupLayout,
    pub(crate) sampler: wgpu::Sampler,
    /// The linear-clamp sampler (`Main.DefaultSamplerState`'s `drawToScreen`
    /// arm `Main.cs:2988-2992` and `MountedSamplerState`,
    /// `LegacyPlayerRenderer.cs:26-30`).
    pub(crate) linear_sampler: wgpu::Sampler,
    /// XNA `SamplerState.AnisotropicClamp`: the capture downscale's sampler
    /// (`CaptureCamera._downscaleSampleState`, `CaptureCamera.cs:107`).
    pub(crate) anisotropic_sampler: wgpu::Sampler,
    /// World-range bind groups indexed by [`AtlasSampler::index`]: the C#
    /// `Main.DefaultSamplerState` (`Main.cs:2984-2994`) is `LinearClamp` under
    /// `drawToScreen` and `PointClamp` otherwise. Index 0 is the frozen default
    /// (`!drawToScreen`); the `back` and `world` ranges draw through it.
    bind_world: [wgpu::BindGroup; ATLAS_SAMPLER_COUNT],
    /// UI-globals bind groups indexed by [`AtlasSampler::index`]: index 0
    /// serves `map_back` (the C# `DrawMap` batches pin `SamplerState.PointClamp`,
    /// `Main.cs:56841`, `:56997`), while the world-effect `fx` range draws
    /// through the active [`default_sampler`] index.
    bind_ui: [wgpu::BindGroup; ATLAS_SAMPLER_COUNT],
    /// The BC2 font-array view the retail `Fonts/*.xnb` pages upload into
    /// (`upload_font_atlas`); shared by every sprite bind group.
    pub(crate) font_view: wgpu::TextureView,
    /// Bind group for the world-sized map texture (one texel = one map tile). `None`
    /// until `ensure_map_texture` has run, in which case the `map` range is not drawn.
    bind_map: Option<wgpu::BindGroup>,
    map_tex: Option<wgpu::Texture>,
    map_size: (u32, u32),
    globals_world: wgpu::Buffer,
    globals_ui: wgpu::Buffer,
    /// K10-6: the `Main.UIScale` transform for the HUD/interface range. The
    /// shader with `zoom = S` and `cam = screen / (2S)` maps a logical
    /// coordinate `p` to `p * S` physical pixels (top-left anchored, the
    /// `SpriteBatch.Begin(..., Main.UIScaleMatrix)` convention).
    globals_ui_scaled: wgpu::Buffer,
    /// Scaled-UI bind groups indexed by [`AtlasSampler::index`]: `ui` uses
    /// [`ui_sampler`] (`AnisotropicClamp`, the `UIElement.cs:213-240`
    /// interface sampler), `overlay_ui` uses [`overlay_ui_sampler`]
    /// (`LinearClamp`, `Main.cs:57131,57160,57170`); the scaled `map_back`
    /// keeps `PointClamp` (the `DrawMap` batches pin it, `Main.cs:56841`,
    /// `:56997`).
    bind_ui_scaled: [wgpu::BindGroup; ATLAS_SAMPLER_COUNT],
    /// The minimap tile `map` bind group under the scaled UI globals (the
    /// fullscreen map stays physical). Built with the map texture.
    bind_map_scaled: Option<wgpu::BindGroup>,
    /// `Main.UIScale` applied to the UI range; 1.0 = identity (front screens
    /// use `screen_override` instead).
    ui_scale: f32,
    /// B12/B13/B15: the extra factor the front end's raster target adds on top
    /// of `ui_scale`. The front screens draw the `ui` range at
    /// `set_screen_override(ui_screen)` (logical size) and the viewport
    /// stretches it back to the backbuffer, so a logical clip rect must be
    /// multiplied by that stretch factor too — `ui_scale` stays 1.0 there
    /// (`app/frame/draw.rs`). 1.0 = identity everywhere else.
    clip_scale: f32,
    /// The minimap `map`/`map_back` ranges ride `ui_scale` too (its frame is
    /// UI); the fullscreen map does not.
    map_uses_ui_scale: bool,
    /// c1710: while set, `push_ui_*` / `push_map_sprite` route the style-2
    /// overlay pushes into the pre-`fx` `overlay_map` / `overlay_ui` ranges.
    overlay_target: bool,
    /// `Main.drawToScreen` (`Main.cs:63436-63443` = `Lighting.UpdateEveryFrame`):
    /// selects [`default_sampler`] for the `world`/`fx` ranges — `LinearClamp`
    /// when true, the frozen `PointClamp` when false (the default). Set via
    /// [`Self::set_draw_to_screen`]; the app frame loop forwards
    /// `!RenderTargetsRequired && !NotRetro` every frame (`app/frame/draw.rs`,
    /// c32255-c32258).
    draw_to_screen: bool,
    /// The dye pass-parameter table (`set_dye_params`); bound in every sprite
    /// bind group, read by `sprite.wgsl`'s dye dispatch.
    pub(crate) dye_table: wgpu::Buffer,
    /// S1-G-13 consumers: an explicit framebuffer size for the world globals.
    /// `None` = the surface size (the frozen default). The layer-target
    /// callbacks render into a padded layer texture whose size differs from
    /// the backbuffer, so they set this for the duration of the layer draw
    /// (`WorldSceneLayerTarget.UpdateContent`'s screen-size override,
    /// `WorldSceneLayerTarget.cs:49`). The composite/capture paths read it.
    pub(crate) screen_override: Option<[f32; 2]>,
    /// The live surface size in physical pixels — the screen bound `push_clip`
    /// clamps a UI clip rect to when `screen_override` is `None`
    /// (`UIElement.GetClippingRectangle`'s `screenWidth/Height * UIScale`
    /// clamp, `UIElement.cs:263-268`). Seeded from `gpu.config` at construction
    /// and refreshed on every `draw_ranges` call (a surface resize keeps the
    /// same renderer).
    surface_size: [f32; 2],
    /// Ring of instance buffers so the CPU never rewrites a buffer the GPU may still
    /// be reading (B3). Three buffers stay ahead of `desired_maximum_frame_latency` (≤2).
    instances: Vec<wgpu::Buffer>,
    /// Ring cursor.
    frame_index: usize,
    capacity: u32,
    /// AUDIT-5 (C0157): the `world` range's dedicated GPU buffer. The ring
    /// buffers rotate every frame, so an unchanged G6-kept world range can
    /// only skip re-upload when it owns a stable buffer; it is written only
    /// while `world_dirty` is set (every world mutation marks it).
    world_gpu: wgpu::Buffer,
    /// Capacity in instances of [`Self::world_gpu`].
    world_capacity: u32,
    /// Whether `self.world` changed since the last upload to `world_gpu`.
    world_dirty: bool,
    /// AUDIT-5 (C0673): number of inter-layer outline quads
    /// (`push_sprite_between_tiles_and_entities`) currently inside `self.world`.
    /// Lets `clear_world_between_tiles_and_entities` skip the O(N) strip on the
    /// common no-outline frame.
    between_tiles_len: usize,
    /// Always-rebuilt background range, drawn before the cached world range.
    pub back: Vec<SpriteInstance>,
    pub world: Vec<SpriteInstance>,
    /// c1710: the style-2 map overlay batch — the map-texture tile quad
    /// (`overlay_map`) then its map-layer / revenge / misc / NPC / player
    /// icon sprites (`overlay_ui`). Drawn AFTER `world` and BEFORE `fx`
    /// (`Main.cs:63940` `DrawMap` runs right after `DoDraw_WallsTilesNPCs`
    /// and before `DrawProjectiles` :63956 and the remaining fx passes).
    /// Always rebuilt every frame.
    pub overlay_map: Vec<SpriteInstance>,
    pub overlay_ui: Vec<SpriteInstance>,
    /// Screen-space world-effect sprites (rain, snow, sand dust, leaf gores)
    /// that the vanilla draws as world content: after the world, **before**
    /// the map batches and the interface, so the fullscreen map and the HUD
    /// cover them (`Main.Draw`'s order — the world draw, `DrawMap`, then
    /// `DrawInterface`). Always rebuilt — the particles change per frame, so
    /// they must not ride the G6-cached world range.
    pub fx: Vec<SpriteInstance>,
    /// Screen-space atlas sprites drawn behind the map (biome `MapBG` backdrop and
    /// the `Images/Map` scroll frame). Always rebuilt; empty until Task 7.
    pub map_back: Vec<SpriteInstance>,
    /// Screen-space quads sampling the map texture, drawn after `map_back`.
    pub map: Vec<SpriteInstance>,
    pub ui: Vec<SpriteInstance>,
    pub sheets: HashMap<String, [f32; 4]>,
    /// S1-G-11: stable per-sheet batch-identity ids for the `TileBatch`
    /// sort — sheet names in lexicographic order, 1-based (0 stays "no
    /// sheet"). Only the batch identity: the sort key's texture field is the
    /// pass-local first-use ordinal (`TileBatch.cs:513-521`) assigned in
    /// `TileBatchState::texture_id`.
    sheet_ids: HashMap<String, u32>,
    /// AUDIT-5 (C0006/C0007/C0008): precomputed O(1) uv0 -> sheet-id index
    /// for [`Self::sheet_id_at`] (replaces the O(#sheets) reverse-uv scan).
    sheet_index: SheetIndex,
    /// One-slot reverse-lookup cache for [`Self::sheet_id_at`]: the last
    /// resolved `(normalized rect, id)`. Consecutive tile draws ride the same
    /// sheet; a miss probes the O(1) [`SheetIndex`] cell instead of the
    /// atlas-wide scan.
    last_sheet: Option<([f32; 4], u32)>,
    /// The world range's `TileBatch` pass state (`TileBatch.cs:117-119`):
    /// `cursor` is `None` until layered sorting is armed — every world
    /// instance then keeps sort key 0 and the upload is the frozen
    /// push-order copy. The first [`Self::set_tile_layer`] enables it
    /// (`SetLayerStack`'s `_layeredSortingEnabled` latch, `:246-253`);
    /// [`Self::end_tile_batch`] closes the pass (`End`/`FlushLayered`,
    /// `:538-555`, `:717-724`) and bumps the pass epoch.
    tile_batch: TileBatchState,
    /// The virtual atlas size (grid dimensions = the uv denominator).
    pub atlas_size: (u32, u32),
    /// One uploaded page's pixel size (all layers share it).
    page_size: (u32, u32),
    /// The page grid (columns, rows) the virtual uv decodes into.
    page_grid: (u32, u32),
    pub font_glyph_px: f32,
    /// RGB split applied to the world pass (light mode "Trippy"); 0 disables it.
    pub aberration: f32,
    /// The `GraphicsDevice.ScissorRectangle` stack (`UIElement.cs:222-237`): every
    /// instance pushed while an `OverflowHidden` element is open carries
    /// [`ClipStack::current`] and the fragment shader discards outside it.
    clip: ClipStack,
    font_uv0: [f32; 2],
    font_uv1: [f32; 2],
    white_uv: [f32; 4],
}

const RING: usize = 3;
/// Initial instance capacity per ring buffer. The grow path in `draw_ranges`
/// recreates the ring at `next_power_of_two`, so starting at 64k (3 x 64k x
/// 156 B ~ 29 MiB) instead of 262k avoids ~117 MiB of idle startup VRAM.
const INITIAL_RING_CAPACITY: u32 = 64 * 1024;

/// XNA `SamplerState` variants the atlas batches can request — the C#
/// exceptions to the `PointClamp` default. Discriminants index the
/// per-sampler bind-group families (`[T; ATLAS_SAMPLER_COUNT]`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum AtlasSampler {
    /// `SamplerState.PointClamp` — `Main.DefaultSamplerState` when
    /// `!drawToScreen` (`Main.cs:2988-2990`); the frozen default path.
    PointClamp = 0,
    /// `SamplerState.LinearClamp` — `Main.DefaultSamplerState` when
    /// `drawToScreen` (`Main.cs:2988-2992`) and the `drawToScreen` arm of
    /// `LegacyPlayerRenderer.MountedSamplerState` (`LegacyPlayerRenderer.cs:26-30`).
    LinearClamp = 1,
    /// `SamplerState.AnisotropicClamp` — the `!drawToScreen` arm of
    /// `LegacyPlayerRenderer.MountedSamplerState` (`LegacyPlayerRenderer.cs:26-28`).
    AnisotropicClamp = 2,
}

/// The number of [`AtlasSampler`] variants (the bind-group array length).
pub const ATLAS_SAMPLER_COUNT: usize = 3;

/// Bit set in [`SpriteInstance::blend`] above the [`BlendMode`] discriminant,
/// tagging the instances a player batch pushed under
/// `LegacyPlayerRenderer.MountedSamplerState` (`LegacyPlayerRenderer.cs:264-269`:
/// a mounted player with a non-zero `fullRotation`). `draw_ranges` splits the
/// `world` range on this bit and binds [`player_sampler`]'s family for those
/// runs; the shader ignores `blend` (it is a CPU-only draw tag, like the
/// `BlendMode` discriminant).
pub const MOUNTED_SAMPLER_TAG: u32 = 1 << 8;

/// Bit set in [`SpriteInstance::blend`] above the [`BlendMode`] discriminant and
/// [`MOUNTED_SAMPLER_TAG`], tagging draws that bind [`AtlasSampler::PointClamp`]
/// regardless of `Main.drawToScreen`:
///
/// * A07-0133 — every `Main.tileBatch` draw: `TileBatch.FlushRenderState` pins
///   `SamplerStates[0] = SamplerState.PointClamp` (`TileBatch.cs:194-201`), so
///   tiles, walls, liquids, tile glow/blacks/outlines and the
///   `DrawBackground`/`OldDrawBackground` underground backdrop (`Main.cs:54272`,
///   `:55586`) stay nearest-filtered even when `DefaultSamplerState` is
///   `LinearClamp` (`Main.cs:2984-2994`).
/// * A07-0134 — `Main.DrawDust`'s batches (`Main.cs:39884`, `:39905`, `:39909`
///   begin with `SamplerState.PointClamp`).
///
/// The shader ignores the high tag bits (CPU-only draw tags, like
/// [`MOUNTED_SAMPLER_TAG`]).
pub const POINT_CLAMP_TAG: u32 = 1 << 9;

/// The sampler bits `for_each_world_run` splits runs on.
const SAMPLER_TAG_MASK: u32 = MOUNTED_SAMPLER_TAG | POINT_CLAMP_TAG;

impl AtlasSampler {
    /// Array index into the per-sampler bind-group families.
    #[inline]
    pub fn index(self) -> usize {
        self as usize
    }
}

/// `Main.DefaultSamplerState` (`Main.cs:2984-2994`): `LinearClamp` when
/// `drawToScreen`, else `PointClamp`.
pub fn default_sampler(draw_to_screen: bool) -> AtlasSampler {
    if draw_to_screen {
        AtlasSampler::LinearClamp
    } else {
        AtlasSampler::PointClamp
    }
}

/// `LegacyPlayerRenderer.MountedSamplerState` (`LegacyPlayerRenderer.cs:22-32`):
/// `LinearClamp` when `drawToScreen`, else `AnisotropicClamp`.
pub fn mounted_sampler(draw_to_screen: bool) -> AtlasSampler {
    if draw_to_screen {
        AtlasSampler::LinearClamp
    } else {
        AtlasSampler::AnisotropicClamp
    }
}

/// `LegacyPlayerRenderer.DrawPlayerFull`'s per-player sampler
/// (`LegacyPlayerRenderer.cs:264-269`): a mounted player with a non-zero
/// `fullRotation` uses [`mounted_sampler`], every other draw the camera
/// sampler (`Camera.cs:44` → [`default_sampler`]).
pub fn player_sampler(draw_to_screen: bool, mounted_rotating: bool) -> AtlasSampler {
    if mounted_rotating {
        mounted_sampler(draw_to_screen)
    } else {
        default_sampler(draw_to_screen)
    }
}

/// The XNA sampler of the `Main.UIScaleMatrix` interface draws: `UIElement.Draw`
/// begins its batches with `SamplerState.AnisotropicClamp` (`UIElement.cs:213-240`);
/// the legacy interface layers' null sampler is `LinearClamp`
/// (`GameInterfaceLayer.cs:39`), never `PointClamp`. Both are linear-clamp-like;
/// the scaled atlas has no mip chain, so the anisotropic variant reproduces the
/// UIElement path. Only `DrawMap`'s map batches pin `PointClamp`; its style-2
/// overlay icons pin `LinearClamp` ([`overlay_ui_sampler`]).
pub fn ui_sampler() -> AtlasSampler {
    AtlasSampler::AnisotropicClamp
}

/// A07-0272 — `Main.DrawMap`'s style-2 overlay icons (`MapIcons.Draw`,
/// `RevengeManager.DrawMapIcons`, `DrawMiscMapIcons`, `DrawNPCMapIcons3`,
/// player heads) draw in the `SamplerState.LinearClamp` batches
/// (`Main.cs:57131`, `:57160`, `:57170`), not the `UIElement` anisotropic
/// sampler. Only `overlay_ui` takes this; the HUD `ui` range keeps
/// [`ui_sampler`].
pub fn overlay_ui_sampler() -> AtlasSampler {
    AtlasSampler::LinearClamp
}

/// The atlas sampler: XNA `SamplerState.PointClamp` — nearest min/mag/mip,
/// clamp on both axes. This is the C# *default* path, the frame rendered
/// through the capture targets (`!drawToScreen`): `Camera.Sampler` is
/// `Main.DefaultSamplerState` (`Camera.cs:44`), which returns `PointClamp`
/// in that branch (`Main.cs:2984-2994`);
/// `LegacyPlayerRenderer.DrawPlayerFull` begins the batch with
/// `camera.Sampler` (`LegacyPlayerRenderer.cs:264-269`). Nearest filtering is what
/// keeps fractional world positions pixel-crisp: the entity layers truncate
/// their screen positions (`PlayerDrawLayers.cs:1907/1939` `(int)`), and the
/// raw-position draws (NPCs/projectiles, `Main.cs:30136`) still land on whole
/// texels. A LINEAR sampler here would bilinearly blend neighbouring texels
/// at sub-pixel offsets — the smear the user reported (fix/player-motion-blur
/// investigated it; the actual culprit was the invented draw interpolation).
/// Pure fn so the state is test-pinned without a GPU (`tests` below).
///
/// F148 c3444: the two C# sampler exceptions now have their own sampler +
/// bind-group families in the same three-variant layout
/// ([`atlas_sampler_descriptor_for`]):
/// * `drawToScreen`: `Main.DefaultSamplerState` returns `LinearClamp`
///   (`Main.cs:2988-2992`). [`SpriteRenderer::set_draw_to_screen`] switches
///   the `world`/`fx` bind groups to that family.
/// * a mounted player with `fullRotation != 0`: `MountedSamplerState`
///   returns `AnisotropicClamp` when `!drawToScreen` (`LinearClamp`
///   otherwise, `LegacyPlayerRenderer.cs:22-32`), selected at
///   `LegacyPlayerRenderer.cs:265-268`. The player batch tags its world pushes
///   with [`MOUNTED_SAMPLER_TAG`] and `draw_ranges` splits the `world` range on
///   that bit (`for_each_world_run`), binding [`player_sampler`]'s family for
///   those runs.
/// Every other draw uses `PointClamp` and is unaffected.
pub(crate) fn atlas_sampler_descriptor() -> wgpu::SamplerDescriptor<'static> {
    atlas_sampler_descriptor_for(AtlasSampler::PointClamp)
}

/// Descriptor for one [`AtlasSampler`] variant.
pub(crate) fn atlas_sampler_descriptor_for(
    sampler: AtlasSampler,
) -> wgpu::SamplerDescriptor<'static> {
    match sampler {
        AtlasSampler::PointClamp => wgpu::SamplerDescriptor {
            label: Some("atlas-sampler"),
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            ..Default::default()
        },
        AtlasSampler::LinearClamp => linear_clamp_sampler_descriptor(),
        AtlasSampler::AnisotropicClamp => anisotropic_clamp_sampler_descriptor(),
    }
}

/// The linear-clamp sampler: XNA `SamplerState.LinearClamp` (the
/// `drawToScreen` arm of `Main.DefaultSamplerState`, `Main.cs:2988-2992`,
/// and of `MountedSamplerState`, `LegacyPlayerRenderer.cs:26-30`).
pub(crate) fn linear_clamp_sampler_descriptor() -> wgpu::SamplerDescriptor<'static> {
    wgpu::SamplerDescriptor {
        label: Some("linear-clamp-sampler"),
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Nearest,
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        ..Default::default()
    }
}

/// XNA `SamplerState.AnisotropicClamp` (`MountedSamplerState`,
/// `LegacyPlayerRenderer.cs:22-32`, and the capture downscale
/// `CaptureCamera._downscaleSampleState`, `CaptureCamera.cs:107`):
/// anisotropic min/mag/mip with clamp addressing. wgpu 30 exposes
/// `SamplerDescriptor::anisotropy_clamp` on every backend (`wgpu_types::Features::ANISOTROPIC_FILTERING`: "All backends and
/// all devices support anisotropic filtering"); `anisotropy_clamp > 1`
/// requires linear min/mag/mip filters, matching XNA's
/// `TextureFilter.Anisotropic`. `MaxAnisotropy` is XNA's default 4.
pub(crate) fn anisotropic_clamp_sampler_descriptor() -> wgpu::SamplerDescriptor<'static> {
    wgpu::SamplerDescriptor {
        label: Some("anisotropic-clamp-sampler"),
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        anisotropy_clamp: 4,
        ..Default::default()
    }
}

/// One buffered sprite range of [`SpriteRenderer`]. The clear policy is data
/// (`FRAME_CLEARED` / `KEEP_WORLD_CLEARED`) so the G6 keep-world contract is
/// unit-testable without a GPU: `fx` is cleared every frame, `world` is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SpriteRange {
    Back,
    World,
    OverlayMap,
    OverlayUi,
    Fx,
    MapBack,
    Map,
    Ui,
}

/// `begin_frame` clears every range.
const FRAME_CLEARED: [SpriteRange; 8] = [
    SpriteRange::Back,
    SpriteRange::World,
    SpriteRange::OverlayMap,
    SpriteRange::OverlayUi,
    SpriteRange::Fx,
    SpriteRange::MapBack,
    SpriteRange::Map,
    SpriteRange::Ui,
];

/// `begin_frame_keep_world` clears everything but `world` (the G6 retained
/// range). Per-frame content must therefore go to `fx`/`ui`, never `world`.
const KEEP_WORLD_CLEARED: [SpriteRange; 7] = [
    SpriteRange::Back,
    SpriteRange::OverlayMap,
    SpriteRange::OverlayUi,
    SpriteRange::Fx,
    SpriteRange::MapBack,
    SpriteRange::Map,
    SpriteRange::Ui,
];

impl SpriteRenderer {
    /// `font` uploads the retail `Fonts/*.xnb` glyph pages as a BC2 texture
    /// array (`font_atlas::FontAtlas`); `None` (or an adapter without the BC
    /// feature, handled by the caller) falls back to the built-in bitmap font.
    pub fn new(gpu: &Gpu, atlas: &Atlas, font_glyph_px: u32, font: Option<&FontAtlas>) -> Self {
        let device = &gpu.device;
        // Multi-page atlas (fix13): one `texture_2d_array` layer per packed
        // page. `atlas.pixels` is the page-major concatenation, exactly the
        // `LayerMajor` upload order. Page 0 also gets a single-layer `texture_2d`
        // view — layer 0 stays on the original D2 binding so the map/render
        // target composite bind groups (which substitute their own view there)
        // keep their D2 textures unchanged.
        let atlas_layers = atlas.page_count.max(1);
        let atlas_tex = device.create_texture_with_data(
            &gpu.queue,
            &wgpu::TextureDescriptor {
                label: Some("atlas"),
                size: wgpu::Extent3d {
                    width: atlas.page_width,
                    height: atlas.page_height,
                    depth_or_array_layers: atlas_layers,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &atlas.pixels,
        );
        // Explicit `D2Array`: a 1-layer texture's default view is `D2`, but
        // binding 5 is declared `D2Array` and a single-page atlas must take the
        // same path as a multi-page one (the pre-fix13 one-page layout is a
        // legitimate upload too).
        let view = atlas_tex.create_view(&wgpu::TextureViewDescriptor {
            label: Some("atlas-array"),
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let page0_view = atlas_tex.create_view(&wgpu::TextureViewDescriptor {
            label: Some("atlas-page0"),
            dimension: Some(wgpu::TextureViewDimension::D2),
            base_array_layer: 0,
            array_layer_count: Some(1),
            ..Default::default()
        });

        // The font texture array: the shipped BC2/DXT3 pages packed per layer,
        // or an empty RGBA stand-in when the retail fonts are unavailable (the
        // layout's texture entry is format-agnostic; instances never address it).
        let font_view = match font {
            Some(font) if gpu.features.contains(wgpu::Features::TEXTURE_COMPRESSION_BC) => {
                Self::upload_font_atlas(gpu, font)
            }
            // No retail font, or the adapter lacks BC: an empty RGBA stand-in.
            Some(_) | None => {
                let tex = device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("font-atlas-empty"),
                    size: wgpu::Extent3d {
                        width: 4,
                        height: 4,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8UnormSrgb,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                });
                tex.create_view(&wgpu::TextureViewDescriptor {
                    dimension: Some(wgpu::TextureViewDimension::D2Array),
                    ..Default::default()
                })
            }
        };

        let sampler = device.create_sampler(&atlas_sampler_descriptor());
        let linear_sampler = device.create_sampler(&linear_clamp_sampler_descriptor());
        let anisotropic_sampler =
            device.create_sampler(&anisotropic_clamp_sampler_descriptor());

        let globals_world = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals-world"),
            size: std::mem::size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let globals_ui = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals-ui"),
            size: std::mem::size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        // K10-6: the scaled HUD globals (see `ui_scale_globals`).
        let globals_ui_scaled = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals-ui-scaled"),
            size: std::mem::size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let dye_table = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dye-table"),
            size: (DYE_TABLE_LEN * std::mem::size_of::<DyeParam>()) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sprite-bgl"),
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
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(
                            DYE_TABLE_LEN as u64 * std::mem::size_of::<DyeParam>() as u64,
                        ),
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    // The multi-page atlas (`fix13`): page layers 1..n-1.
                    binding: 5,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });

        // F148 c3444: one bind group per [`AtlasSampler`] variant so the
        // `world`/`fx` ranges can select the C# `Main.DefaultSamplerState`
        // (and, once wired cross-file, the mounted-player `MountedSamplerState`).
        let bind_world = [
            Self::mk_bind_atlas(
                device,
                &layout,
                &sampler,
                &globals_world,
                &page0_view,
                &dye_table,
                &font_view,
                &view,
                "bg-world",
            ),
            Self::mk_bind_atlas(
                device,
                &layout,
                &linear_sampler,
                &globals_world,
                &page0_view,
                &dye_table,
                &font_view,
                &view,
                "bg-world-linear",
            ),
            Self::mk_bind_atlas(
                device,
                &layout,
                &anisotropic_sampler,
                &globals_world,
                &page0_view,
                &dye_table,
                &font_view,
                &view,
                "bg-world-anisotropic",
            ),
        ];
        let bind_ui = [
            Self::mk_bind_atlas(
                device,
                &layout,
                &sampler,
                &globals_ui,
                &page0_view,
                &dye_table,
                &font_view,
                &view,
                "bg-ui",
            ),
            Self::mk_bind_atlas(
                device,
                &layout,
                &linear_sampler,
                &globals_ui,
                &page0_view,
                &dye_table,
                &font_view,
                &view,
                "bg-ui-linear",
            ),
            Self::mk_bind_atlas(
                device,
                &layout,
                &anisotropic_sampler,
                &globals_ui,
                &page0_view,
                &dye_table,
                &font_view,
                &view,
                "bg-ui-anisotropic",
            ),
        ];
        let bind_ui_scaled = [
            Self::mk_bind_atlas(
                device,
                &layout,
                &sampler,
                &globals_ui_scaled,
                &page0_view,
                &dye_table,
                &font_view,
                &view,
                "bg-ui-scaled",
            ),
            Self::mk_bind_atlas(
                device,
                &layout,
                &linear_sampler,
                &globals_ui_scaled,
                &page0_view,
                &dye_table,
                &font_view,
                &view,
                "bg-ui-scaled-linear",
            ),
            Self::mk_bind_atlas(
                device,
                &layout,
                &anisotropic_sampler,
                &globals_ui_scaled,
                &page0_view,
                &dye_table,
                &font_view,
                &view,
                "bg-ui-scaled-anisotropic",
            ),
        ];

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("sprite"),
            source: wgpu::ShaderSource::Wgsl(include_str!("sprite.wgsl").into()),
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sprite-layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });

        // S1-G-3 (research/41 D-2): one pipeline per blend batch. The C#
        // re-begins `Main.spriteBatch` with a different BlendState around the
        // Lightsbane batches (`Main.cs:28143-28182`); the port keeps one
        // instance buffer and switches pipelines per contiguous blend run.
        // The fragment shader is identical across the three — exactly like
        // the vanilla, where only the device blend state changes.
        let make_pipeline = |blend: BlendMode, label: &str| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<SpriteInstance>() as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        // c32279: the one production attribute list — the
                        // layout test reads the same fn instead of a copy.
                        attributes: &instance_vertex_attrs(),
                    })],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: gpu.config.format,
                        // XNA `BlendState.AlphaBlend` (premultiplied): the rgb source
                        // factor is One, so a tint with alpha 0 (the tile flames'
                        // `Color(200,200,200,0)`) is a pure rgb add; the shader
                        // outputs straight-alpha texels without pre-multiplying rgb
                        // by alpha, and these factors finish the equation.
                        blend: Some(blend.blend_state()),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    // Deliberate deviation from `Main.Rasterizer`
                    // (`CullCounterClockwise`, `Main.cs:566`/`:44322`):
                    // every quad is emitted front-facing (the corner walk in
                    // `sprite.wgsl:103-110` is clockwise in clip space), and
                    // flips are UV swaps, never negative-size geometry, so
                    // culling would be output-neutral for every current
                    // caller. `None` also keeps the UV-swap convention safe
                    // for a future mirrored draw XNA would cull.
                    cull_mode: None,
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let pipelines = [
            make_pipeline(BlendMode::AlphaBlend, "sprite-pipeline"),
            make_pipeline(BlendMode::Additive, "sprite-pipeline-additive"),
            make_pipeline(BlendMode::Multiply, "sprite-pipeline-multiply"),
        ];

        let capacity = INITIAL_RING_CAPACITY;
        let make_instances = |cap: u32| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("instances"),
                size: cap as u64 * std::mem::size_of::<SpriteInstance>() as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let instances = (0..RING).map(|_| make_instances(capacity)).collect();
        let world_capacity = 64 * 1024u32;
        let world_gpu = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("world-instances"),
            size: world_capacity as u64 * std::mem::size_of::<SpriteInstance>() as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let mut sheets = HashMap::with_capacity(atlas.sheets.len());
        for (k, v) in &atlas.sheets {
            sheets.insert(
                k.clone(),
                [
                    v.x as f32 / atlas.width as f32,
                    v.y as f32 / atlas.height as f32,
                    (v.x + v.width) as f32 / atlas.width as f32,
                    (v.y + v.height) as f32 / atlas.height as f32,
                ],
            );
        }

        // S1-G-11: stable per-sheet batch ids — lexicographic name order,
        // 1-based. The vanilla id is the pass-local first-use ordinal
        // (`TileBatch.cs:513-521`); the stable order is batch.rs deviation 1.
        let mut names: Vec<&String> = sheets.keys().collect();
        names.sort();
        let sheet_ids: HashMap<String, u32> = names
            .into_iter()
            .enumerate()
            .map(|(i, n)| (n.clone(), i as u32 + 1))
            .collect();
        // AUDIT-5 (C0006/C0007/C0008): O(1) uv0 -> sheet index, built once
        // from the same rects/ids the TileBatch sort keys use.
        let sheet_index = SheetIndex::build(&sheets, &sheet_ids, (atlas.width, atlas.height));

        let font = atlas.sheet("__font").expect("font sheet");
        let font_uv0 = [
            font.x as f32 / atlas.width as f32,
            font.y as f32 / atlas.height as f32,
        ];
        let font_uv1 = [
            (font.x + font.width) as f32 / atlas.width as f32,
            (font.y + font.height) as f32 / atlas.height as f32,
        ];
        let white = atlas.sheet("__white").expect("white pixel sheet");
        let white_uv = [
            white.x as f32 / atlas.width as f32,
            white.y as f32 / atlas.height as f32,
            (white.x + white.width) as f32 / atlas.width as f32,
            (white.y + white.height) as f32 / atlas.height as f32,
        ];

        Self {
            pipelines,
            bgl: layout,
            sampler,
            linear_sampler,
            anisotropic_sampler,
            bind_world,
            bind_ui,
            font_view,
            bind_map: None,
            map_tex: None,
            map_size: (0, 0),
            globals_world,
            globals_ui,
            globals_ui_scaled,
            bind_ui_scaled,
            bind_map_scaled: None,
            ui_scale: 1.0,
            clip_scale: 1.0,
            map_uses_ui_scale: false,
            overlay_target: false,
            draw_to_screen: false,
            dye_table,
            screen_override: None,
            surface_size: [gpu.config.width as f32, gpu.config.height as f32],
            instances,
            frame_index: 0,
            capacity,
            world_gpu,
            world_capacity,
            world_dirty: true,
            between_tiles_len: 0,
            back: Vec::with_capacity(1024),
            world: Vec::with_capacity(64 * 1024),
            overlay_map: Vec::with_capacity(8),
            overlay_ui: Vec::with_capacity(512),
            fx: Vec::with_capacity(2048),
            map_back: Vec::with_capacity(64),
            map: Vec::with_capacity(8),
            ui: Vec::with_capacity(8 * 1024),
            sheets,
            sheet_ids,
            sheet_index,
            last_sheet: None,
            tile_batch: TileBatchState::default(),
            atlas_size: (atlas.width, atlas.height),
            page_size: (atlas.page_width, atlas.page_height),
            page_grid: (atlas.page_cols.max(1), atlas.page_rows.max(1)),
            font_glyph_px: font_glyph_px as f32,
            aberration: 0.0,
            clip: ClipStack::new(),
            font_uv0,
            font_uv1,
            white_uv,
        }
    }

    /// Uploads the packed font pages as one BC2 texture array — the vanilla
    /// `SurfaceFormat.Dxt3` path (`Texture2D` uploads the compressed blocks
    /// verbatim, so GPU sampling reproduces the retail pixels).
    fn upload_font_atlas(gpu: &Gpu, font: &FontAtlas) -> wgpu::TextureView {
        let device = &gpu.device;
        // A `FontAtlas` with no packed layer still uploads one layer: wgpu
        // rejects `depth_or_array_layers: 0`.
        let layers = (font.layers.len() as u32).max(1);
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("font-atlas"),
            size: wgpu::Extent3d {
                width: 8192,
                height: 8192,
                depth_or_array_layers: layers,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Bc2RgbaUnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        // One layer per write: BC2 rows are `blocks_per_row * 16` bytes.
        let bytes_per_row = 8192 / 4 * 16;
        for (li, data) in font.layers.iter().enumerate() {
            gpu.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &tex,
                    mip_level: 0,
                    origin: wgpu::Origin3d {
                        x: 0,
                        y: 0,
                        z: li as u32,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                data,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(bytes_per_row),
                    rows_per_image: Some(8192 / 4),
                },
                wgpu::Extent3d {
                    width: 8192,
                    height: 8192,
                    depth_or_array_layers: 1,
                },
            );
        }
        tex.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        })
    }

    /// Builds one sprite bind group: globals uniform + a texture view + the shared
    /// sampler + the dye table. Used for the atlas view (`bg-world`/`bg-ui`) and
    /// the map view.
    pub(crate) fn mk_bind(
        device: &wgpu::Device,
        bgl: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
        buf: &wgpu::Buffer,
        tex: &wgpu::TextureView,
        dye: &wgpu::Buffer,
        font_tex: &wgpu::TextureView,
        label: &str,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout: bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(tex),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: dye.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(font_tex),
                },
                // The multi-page atlas binding is unused by the map / target
                // composite draws (they sample layer 0 through binding 1), but
                // the layout still requires it: reuse the font array (a valid
                // `D2Array` view) as the placeholder.
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::TextureView(font_tex),
                },
            ],
        })
    }

    /// Builds the sprite bind group over the multi-page atlas: binding 1 is
    /// the page-0 `texture_2d` view (layer 0 keeps the pre-fix13 D2 path) and
    /// binding 5 is the full `texture_2d_array` (pages 1..n-1).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn mk_bind_atlas(
        device: &wgpu::Device,
        bgl: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
        buf: &wgpu::Buffer,
        page0: &wgpu::TextureView,
        dye: &wgpu::Buffer,
        font_tex: &wgpu::TextureView,
        pages: &wgpu::TextureView,
        label: &str,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout: bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(page0),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: dye.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(font_tex),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::TextureView(pages),
                },
            ],
        })
    }

    /// Whether the port's single world-sized map texture fits the device
    /// limit. The vanilla `checkMap` tiles the map into 5x2 targets of at
    /// most 2000x1800 (`MapRenderer.cs:62-65`, `:93-102`), so no vanilla
    /// target ever exceeds `max_texture_dimension_2d`; the port's one
    /// texture is bounded by it (a Large world is 8400 px wide, above an
    /// 8192-limit adapter).
    pub(crate) fn map_texture_fits(width: u32, height: u32, max_dim: u32) -> bool {
        width <= max_dim && height <= max_dim
    }

    /// `MapRenderer.checkMap` (`MapRenderer.cs:81-126`): (re)creates the
    /// map texture (one texel = one map tile) and its bind groups.
    /// Only recreates when width/height differ from the current size.
    /// `CheckMapTargets` (`MapRenderer.cs:370-391`) only maps
    /// `IsContentLost` to `refreshMap`/`clearMap` and sizes nothing.
    ///
    /// On a device-limit overflow the map is disabled — no texture / bind
    /// group is created, so `write_map_region` is a no-op and the `map`
    /// ranges are not drawn (the `checkMap` catch's `Main.mapEnabled =
    /// false`, `MapRenderer.cs:107-124`).
    pub fn ensure_map_texture(&mut self, gpu: &Gpu, width: u32, height: u32) {
        if self.map_size == (width, height) {
            return;
        }
        let max_dim = gpu.device.limits().max_texture_dimension_2d;
        if !Self::map_texture_fits(width, height, max_dim) {
            log::warn!(
                "map texture {width}x{height} exceeds max_texture_dimension_2d {max_dim}; map disabled"
            );
            self.map_tex = None;
            self.bind_map = None;
            self.bind_map_scaled = None;
            self.map_size = (width, height);
            return;
        }
        let tex = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("map"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            // Same sRGB convention as the atlas texture (`sprite.rs:475`): the map
            // colours are authored sRGB bytes and must round-trip, whereas a plain
            // `Rgba8Unorm` view would brighten them.
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
        // The map quad is screen-space, so it binds the UI globals (cam = [w/2, h/2],
        // zoom = 1) with the existing nearest sampler.
        self.bind_map = Some(Self::mk_bind(
            &gpu.device,
            &self.bgl,
            &self.sampler,
            &self.globals_ui,
            &view,
            &self.dye_table,
            &self.font_view,
            "bg-map",
        ));
        // K10-6: the minimap tile pass under the scaled UI globals.
        self.bind_map_scaled = Some(Self::mk_bind(
            &gpu.device,
            &self.bgl,
            &self.sampler,
            &self.globals_ui_scaled,
            &view,
            &self.dye_table,
            &self.font_view,
            "bg-map-scaled",
        ));
        self.map_tex = Some(tex);
        self.map_size = (width, height);
    }

    /// `MapRenderer.DrawChangesToMap` upload: writes an RGBA8 region (row-major) into
    /// the map texture; `rgba.len() == (w * h) as usize`.
    pub fn write_map_region(
        &mut self,
        gpu: &Gpu,
        x: u32,
        y: u32,
        w: u32,
        h: u32,
        rgba: &[[u8; 4]],
    ) {
        let Some(tex) = self.map_tex.as_ref() else {
            // Map disabled (creation refused over the device limit) or
            // `ensure_map_texture` has not run: nothing to write.
            return;
        };
        gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: tex,
                mip_level: 0,
                origin: wgpu::Origin3d { x, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            bytemuck::cast_slice(rgba),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(w * 4),
                rows_per_image: Some(h),
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
    }

    pub fn uv(&self, sheet: &str, sx: f32, sy: f32, sw: f32, sh: f32) -> Option<[f32; 4]> {
        let r = self.sheets.get(sheet)?;
        let aw = self.atlas_size.0 as f32;
        let ah = self.atlas_size.1 as f32;
        let x0 = r[0] * aw;
        let y0 = r[1] * ah;
        Some([
            (x0 + sx) / aw,
            (y0 + sy) / ah,
            (x0 + sx + sw) / aw,
            (y0 + sy + sh) / ah,
        ])
    }

    /// Decodes a virtual uv rect into `(layer, local uv0, local uv1)`.
    ///
    /// The multi-page atlas's virtual uv lives on the `page_cols x page_rows`
    /// grid (`Atlas::width/height`); a packed sheet never straddles a page
    /// edge, so the page comes from the rect's origin and the local uv is the
    /// fractional grid coordinate. With a single page this is the identity —
    /// the pre-fix13 uv reaches the texture unchanged.
    fn atlas_sample(&self, uv: [f32; 4]) -> (u32, [f32; 2], [f32; 2]) {
        decode_page_uv(uv, self.page_grid, self.atlas_size, self.page_size)
    }

    /// S1-G-11: the stable batch-identity id of a sheet for the `TileBatch`
    /// sort (deterministic across runs and atlas repacks). The sort key's
    /// texture field is the pass-local first-use ordinal
    /// (`TileBatch.cs:513-521`), assigned in `TileBatchState::texture_id`.
    /// 0 = unknown sheet.
    pub fn sheet_batch_id(&self, sheet: &str) -> u32 {
        self.sheet_ids.get(sheet).copied().unwrap_or(0)
    }

    /// The sheet id whose atlas rect contains `uv0` — the reverse of
    /// [`Self::uv`], so a push that only carries UVs still lands on its
    /// source sheet's batch. The one-slot cache covers consecutive draws of
    /// one sheet; on a miss the precomputed [`SheetIndex`] resolves the uv's
    /// grid cell in O(1) (a handful of candidate rects, no `String` hash
    /// lookups, no scan over the thousands of atlas sheets — AUDIT-5
    /// C0006/C0007/C0008, the port's stand-in for the C# `Texture2D`
    /// reference compare, `TileBatch.cs:421-439`). The lowest id wins on the
    /// impossible overlap so the result never depends on `HashMap` iteration
    /// order.
    fn sheet_id_at(&mut self, uv0: [f32; 2]) -> u32 {
        if let Some((rect, id)) = self.last_sheet {
            if crate::batch::sheet_rect_contains(&rect, uv0, self.atlas_size) {
                return id;
            }
        }
        match self.sheet_index.lookup(uv0, self.atlas_size) {
            Some((id, rect)) => {
                self.last_sheet = Some((rect, id));
                id
            }
            None => 0,
        }
    }

    /// `TileBatch.SetLayer` (`TileBatch.cs:235-242`) on the world range:
    /// arm the layer for the next world push. The first call enables
    /// layered sorting (`SetLayerStack`'s latch, `:246-253`) and enforces
    /// the C# runtime guards (layer bound, no queued sprites before the
    /// first layer); until then every world instance keeps sort key 0 —
    /// the frozen push-order composite. Layer constants:
    /// [`crate::batch`]'s `LAYER_*`.
    pub fn set_tile_layer(&mut self, layer: u32, stack: u8) {
        self.tile_batch.set_layer(layer, stack);
    }

    /// `TileBatch.End`'s flush boundary and state reset
    /// (`TileBatch.cs:538-555`, `:717-724`): close this pass (disarm the
    /// cursor, bump the epoch) so the next pass's sprites draw after these.
    /// The instances already pushed keep their keys — the flush itself is
    /// `draw_ranges`' stable reorder.
    pub fn end_tile_batch(&mut self) {
        self.tile_batch.end_batch();
    }

    /// Start of a fused world-range tile pass (`TileDrawing.Draw`): the
    /// cursor is disarmed (the prior pass ended with [`Self::end_tile_batch`])
    /// and the C# "Sprites have already been added before setting the first
    /// layer" guard (`TileBatch.cs:246-250`) counts only the pushes of this
    /// tile pass — world sprites queued before it (sky/background/NPC ranges
    /// in the fused port) are not `TileBatch` draws and keep their earlier
    /// sort key.
    pub fn begin_tile_batch(&mut self) {
        self.tile_batch.queued = 0;
    }

    /// The uv origin for the reverse sheet lookup: the rect's low corner,
    /// so a flipped quad (which swaps `uv[0]`↔`uv[2]` and `uv[1]`↔`uv[3]`)
    /// resolves to the same sheet as its unflipped twin (`TileBatch.cs:428-436`
    /// keys batches on the texture reference, which `SpriteEffects` never
    /// changes).
    fn uv_lookup_origin(uv: [f32; 4]) -> [f32; 2] {
        [uv[0].min(uv[2]), uv[1].min(uv[3])]
    }

    /// The sort key a world push lands on (`GetNextSpriteIndex`,
    /// `TileBatch.cs:421-439`): unlayered ranges stay 0 in pass 0;
    /// otherwise the cursor resolves the armed layer / texture-change
    /// auto-increment and the key composes with the sheet's pass-local
    /// first-use ordinal and the pass epoch.
    fn world_sort(&mut self, uv: [f32; 4]) -> [u32; 2] {
        let tex = if self.tile_batch.cursor.is_some() {
            self.sheet_id_at(Self::uv_lookup_origin(uv))
        } else {
            0
        };
        let key = self.tile_batch.next_key(tex);
        [key as u32, (key >> 32) as u32]
    }

    /// A07-0133 / `TileBatch.FlushRenderState` (`TileBatch.cs:194-201`): an
    /// armed `TileBatch` cursor marks every world push of the pass as a C#
    /// `tileBatch.Draw` (tiles, walls, liquids, tile glow, blacks), which binds
    /// `SamplerState.PointClamp` regardless of `Main.drawToScreen`. Pushes after
    /// `TileBatch.End` (the trailing spriteBatch entities) stay untagged and
    /// keep [`default_sampler`].
    fn world_sampler_tag(&self) -> u32 {
        if self.tile_batch.cursor.is_some() {
            POINT_CLAMP_TAG
        } else {
            0
        }
    }

    /// Every world-range push marks [`Self::world_dirty`] so the next
    /// `draw_ranges` re-sorts and re-uploads the dedicated world buffer
    /// (AUDIT-5/C0157).
    fn push_world(&mut self, inst: SpriteInstance) {
        self.world_dirty = true;
        self.world.push(inst);
    }

    pub fn push_sprite(&mut self, pos: [f32; 2], size: [f32; 2], uv: [f32; 4], color: [f32; 4]) {
        probe(pos, size, uv, color);
        let sort = self.world_sort(uv);
        let tag = self.world_sampler_tag();
        let (layer, uv0, uv1) = self.atlas_sample(uv);
        self.push_world(SpriteInstance {
            pos,
            size,
            uv0,
            uv1,
            color,
            rot: 0.0,
            paint: 0.0,
            dye: 0,
            layer,
            clip: self.clip.current(),
            blend: tag,
            corners: [color; 4],
            sort,
        });
    }

    /// The fused tile+entity pass's inter-layer world push (audit-4
    /// c20844-c20848, A07-0248): the sort key stays strictly below the
    /// current `TileBatch` pass epoch's boundary (`epoch << 48`), i.e. BEFORE
    /// the trailing entity pushes (with the cursor disarmed they land on
    /// `epoch << 48`), and inside the tile batch pass that just closed
    /// (`TileBatch.End`'s epoch bump, `TileBatch.cs:538-555`) it carries the
    /// cell's own batch layer `layer` (the `single_tile_layer` pick,
    /// `TileDrawing.cs:885-896`). Mirrors the C#
    /// `Main.tileBatch.Draw(highlightTexture, ...)` inside `DrawSingleTile`
    /// (`:1427`), which never re-arms `SetLayer` and so inherits the tile's
    /// layer (OverTiles / Tiles / BehindTiles): the smart-cursor outline
    /// stays at that layer UNDER the NPC/player draws. Epoch 0 (no tile pass
    /// has run — the layer-target callbacks reset the pass state) keeps
    /// key 0.
    pub fn push_sprite_between_tiles_and_entities(
        &mut self,
        pos: [f32; 2],
        size: [f32; 2],
        uv: [f32; 4],
        color: [f32; 4],
        layer: u32,
    ) {
        probe(pos, size, uv, color);
        let (atlas_page, uv0, uv1) = self.atlas_sample(uv);
        let key = between_tiles_key(self.tile_batch.epoch, layer);
        self.between_tiles_len += 1;
        self.push_world(SpriteInstance {
            pos,
            size,
            uv0,
            uv1,
            color,
            rot: 0.0,
            paint: 0.0,
            dye: 0,
            layer: atlas_page,
            clip: self.clip.current(),
            // A07-0133: the highlight is a `tileBatch.Draw` (`:1427`) —
            // PointClamp like every TileBatch pass.
            blend: POINT_CLAMP_TAG,
            corners: [color; 4],
            sort: [key as u32, (key >> 32) as u32],
        });
    }

    /// Strip the inter-layer outline quads pushed by
    /// [`Self::push_sprite_between_tiles_and_entities`] from the `world`
    /// range: a G6-cached frame keeps the previous frame's world instances
    /// (`begin_frame_keep_world`), while the outline tracks the mouse every
    /// frame, so the stale quads are dropped before the fresh ones are pushed
    /// (`WorldFrameKey` stays untouched). The outline keys are tagged by the
    /// reserved [`BETWEEN_TILES_STACK`] stack byte, a pattern no real
    /// `TileBatch` push produces (they only arm stack 0/1).
    pub fn clear_world_between_tiles_and_entities(&mut self) {
        // AUDIT-5 (C0673): no outline quad was pushed since the last strip ->
        // nothing to remove; skip the O(N) retain over the kept world range.
        let tagged = self.between_tiles_len;
        self.between_tiles_len = 0;
        // Cached G6 frames keep `world`: only a strip that actually removed
        // outline quads changed the range (AUDIT-5/C0157); an empty strip
        // leaves the cached order and GPU upload intact.
        if strip_between_tiles(&mut self.world, tagged) {
            self.world_dirty = true;
        }
    }

    /// Background-range sprite (sky, parallax layers, clouds, cave fade).
    pub fn push_back_sprite(
        &mut self,
        pos: [f32; 2],
        size: [f32; 2],
        uv: [f32; 4],
        color: [f32; 4],
    ) {
        probe(pos, size, uv, color);
        let (layer, uv0, uv1) = self.atlas_sample(uv);
        self.back.push(SpriteInstance {
            pos,
            size,
            uv0,
            uv1,
            color,
            rot: 0.0,
            paint: 0.0,
            dye: 0,
            layer,
            clip: self.clip.current(),
            blend: 0,
            corners: [color; 4],
            sort: [0, 0],
        });
    }

    /// Background-range sprite with four per-corner vertex colours (J5-11):
    /// the underground dirt backdrop's `!Main.drawToScreen` arm
    /// (`Main.cs:54925-54928` `Lighting.GetCornerColors`), where two triangles lit
    /// by the four corner colours replace the old flat `Lighting.GetColor`
    /// tint. `corners` are TL, TR, BL, BR (`VertexColors` order). The flat
    /// [`Self::push_back_sprite`] path is unchanged — it sets all four corners
    /// to the single tint.
    pub fn push_back_sprite_corners(
        &mut self,
        pos: [f32; 2],
        size: [f32; 2],
        uv: [f32; 4],
        corners: [[f32; 4]; 4],
    ) {
        let (layer, uv0, uv1) = self.atlas_sample(uv);
        self.back.push(SpriteInstance {
            pos,
            size,
            uv0,
            uv1,
            // `color` is the unused-by-the-shader fallback/tint; keep the TL
            // corner so any debug read of the field is meaningful.
            color: corners[0],
            rot: 0.0,
            paint: 0.0,
            dye: 0,
            layer,
            clip: self.clip.current(),
            blend: 0,
            corners,
            sort: [0, 0],
        });
    }

    /// A07-0133: [`Self::push_back_sprite`] for the C# `Main.tileBatch` draws
    /// inside `DrawBackground` / `OldDrawBackground` (`Main.cs:54272-54313`,
    /// `:55586-56631`): the underground dirt/rock/magma/transition backdrop and
    /// the underworld black box. Tagged [`POINT_CLAMP_TAG`], so they stay
    /// `PointClamp` (`TileBatch.cs:199`) under `drawToScreen`, while the
    /// sky/clouds/surface backdrop keep [`default_sampler`].
    pub fn push_back_sprite_point_clamp(
        &mut self,
        pos: [f32; 2],
        size: [f32; 2],
        uv: [f32; 4],
        color: [f32; 4],
    ) {
        self.push_back_sprite(pos, size, uv, color);
        if let Some(inst) = self.back.last_mut() {
            inst.blend |= POINT_CLAMP_TAG;
        }
    }

    /// A07-0133: the per-corner twin of [`Self::push_back_sprite_point_clamp`]
    /// (the `Lighting.GetCornerColors` dirt / old-sheet backdrop arms).
    pub fn push_back_sprite_corners_point_clamp(
        &mut self,
        pos: [f32; 2],
        size: [f32; 2],
        uv: [f32; 4],
        corners: [[f32; 4]; 4],
    ) {
        self.push_back_sprite_corners(pos, size, uv, corners);
        if let Some(inst) = self.back.last_mut() {
            inst.blend |= POINT_CLAMP_TAG;
        }
    }

    /// World-range sprite with four per-corner vertex colours and a paint id
    /// (J5-11): `WallDrawing.DrawWalls`'s `Lighting.GetCornerColors(j, i, out
    /// vertices)` arm (`WallDrawing.cs:141`). The C# draws a 32x32 wall sprite
    /// centred on the 16 px cell, so the quad's four vertices land exactly on
    /// the cell's corners; one per-vertex quad replaces the old 2x2 flat-quad
    /// split (`push_wall_lit`). `corners` are TL, TR, BL, BR.
    pub fn push_sprite_paint_corners(
        &mut self,
        pos: [f32; 2],
        size: [f32; 2],
        uv: [f32; 4],
        corners: [[f32; 4]; 4],
        rot: f32,
        paint: u8,
    ) {
        let sort = self.world_sort(uv);
        let tag = self.world_sampler_tag();
        let (layer, uv0, uv1) = self.atlas_sample(uv);
        self.push_world(SpriteInstance {
            pos,
            size,
            uv0,
            uv1,
            color: corners[0],
            rot,
            paint: paint as f32,
            dye: 0,
            layer,
            clip: self.clip.current(),
            blend: tag,
            corners,
            sort,
        });
    }

    /// Rotated background-range sprite. Used by the sun and moon, which the
    /// original draws rotated about their centre (`DrawSunAndMoon`).
    pub fn push_back_sprite_rot(
        &mut self,
        pos: [f32; 2],
        size: [f32; 2],
        uv: [f32; 4],
        color: [f32; 4],
        rot: f32,
    ) {
        let (layer, uv0, uv1) = self.atlas_sample(uv);
        self.back.push(SpriteInstance {
            pos,
            size,
            uv0,
            uv1,
            color,
            rot,
            paint: 0.0,
            dye: 0,
            layer,
            clip: self.clip.current(),
            blend: 0,
            corners: [color; 4],
            sort: [0, 0],
        });
    }

    /// Background-range sprite with an arbitrary rotation origin and an
    /// explicit blend batch (W4-c39). **Currently unused — zero call sites**:
    /// the event skies' lantern glow is drawn through `push_screen_rot`
    /// (`render/lantern_sky.rs`, the f40 port) into
    /// [`Self::push_back_sprite_rot`], so the `LanternSky.cs:251-253`
    /// origin/blend shape survives here only as a documented API. `pos`
    /// is the UNROTATED top-left (`anchor − origin` for a C#
    /// `Draw(position, …, origin, …)` call); the instance pipeline rotates
    /// about the top-left, so the top-left is shifted by `origin −
    /// R(rot)·origin` (the [`Self::push_ui_sprite_blend`] /
    /// [`Self::push_sprite_origin_rot`] TOP-LEFT convention, c32252).
    #[allow(clippy::too_many_arguments)]
    pub fn push_back_sprite_origin_rot_blend(
        &mut self,
        pos: [f32; 2],
        size: [f32; 2],
        uv: [f32; 4],
        color: [f32; 4],
        rot: f32,
        origin: [f32; 2],
        blend: BlendMode,
    ) {
        let (s, c) = rot.sin_cos();
        let tl = [
            pos[0] + origin[0] - (origin[0] * c - origin[1] * s),
            pos[1] + origin[1] - (origin[0] * s + origin[1] * c),
        ];
        let (layer, uv0, uv1) = self.atlas_sample(uv);
        self.back.push(SpriteInstance {
            pos: tl,
            size,
            uv0,
            uv1,
            color,
            rot,
            paint: 0.0,
            dye: 0,
            layer,
            clip: self.clip.current(),
            blend: blend as u32,
            corners: [color; 4],
            sort: [0, 0],
        });
    }

    /// `push_sprite_rot` with a `PaintID`: the fragment shader recolors the
    /// texel through the paint table before the light tint multiplies it.
    pub fn push_sprite_paint(
        &mut self,
        pos: [f32; 2],
        size: [f32; 2],
        uv: [f32; 4],
        color: [f32; 4],
        rot: f32,
        paint: u8,
    ) {
        let sort = self.world_sort(uv);
        let tag = self.world_sampler_tag();
        let (layer, uv0, uv1) = self.atlas_sample(uv);
        self.push_world(SpriteInstance {
            pos,
            size,
            uv0,
            uv1,
            color,
            rot,
            paint: paint as f32,
            dye: 0,
            layer,
            clip: self.clip.current(),
            blend: tag,
            corners: [color; 4],
            sort,
        });
    }

    /// `push_sprite_rot` with a dye slot: the fragment shader runs the dye
    /// pass over the texel — the per-instance channel for the port's
    /// `DrawData.shader` (`PlayerDrawHelper.SetShaderForData`,
    /// `PlayerDrawHelper.cs:29-60`). `dye` is the 1-based `dye_params()` slot
    /// (0 = plain).
    pub fn push_sprite_dye(
        &mut self,
        pos: [f32; 2],
        size: [f32; 2],
        uv: [f32; 4],
        color: [f32; 4],
        rot: f32,
        dye: u32,
    ) {
        let sort = self.world_sort(uv);
        let tag = self.world_sampler_tag();
        let (layer, uv0, uv1) = self.atlas_sample(uv);
        self.push_world(SpriteInstance {
            pos,
            size,
            uv0,
            uv1,
            color,
            rot,
            paint: 0.0,
            dye,
            layer,
            clip: self.clip.current(),
            blend: tag,
            corners: [color; 4],
            sort,
        });
    }

    /// Rotated screen-space sprite in an explicit blend batch (S1-G-3): the
    /// C#'s `DrawProj_LightsBane` re-begins the batch with the
    /// reverse-subtract "multiply" state and later `BlendState.Additive`
    /// (`Main.cs:28143-28182`); the port pushes those quads into the same
    /// range the other projectile quads ride (`push_ui_sprite_rot`, screen
    /// pixels) tagged with the mode, and `draw_ranges` splits the range into
    /// contiguous blend runs. Follows [`Self::push_sprite_origin_rot`]'s
    /// convention exactly: `pos` is the UNROTATED top-left — for a C#
    /// `Draw(position, …, origin, scale)` call, `pos = anchor − origin`
    /// (`origin` already carries the scale/zoom: the caller pre-multiplies it,
    /// see `projectile.rs`'s helper; the `foliage.rs::palm_placement`
    /// precedent) — and `origin` is the sprite-local pivot already in scaled
    /// screen pixels. The top-left is shifted by
    /// `origin − R(rot)·origin`, so the origin texel lands on `pos + origin`
    /// (the C#'s `position` anchor).
    pub fn push_ui_sprite_blend(
        &mut self,
        pos: [f32; 2],
        size: [f32; 2],
        uv: [f32; 4],
        color: [f32; 4],
        rot: f32,
        origin: [f32; 2],
        blend: BlendMode,
    ) {
        let (s, c) = rot.sin_cos();
        let tl = [
            pos[0] + origin[0] - (origin[0] * c - origin[1] * s),
            pos[1] + origin[1] - (origin[0] * s + origin[1] * c),
        ];
        let (layer, uv0, uv1) = self.atlas_sample(uv);
        let inst = SpriteInstance {
            pos: tl,
            size,
            uv0,
            uv1,
            color,
            rot,
            paint: 0.0,
            dye: 0,
            layer,
            clip: self.clip.current(),
            blend: blend as u32,
            corners: [color; 4],
            sort: [0, 0],
        };
        self.push_ui_instance(inst);
    }

    /// Uploads the dye uniform table (`dye::dye_params()`'s rows on the
    /// tr-app side); call once after the renderer is created. Slots beyond
    /// `params.len()` stay zeroed (mode 0 = the shader's plain fallback).
    pub fn set_dye_params(&mut self, gpu: &Gpu, params: &[DyeParam]) {
        assert!(params.len() <= DYE_TABLE_LEN, "dye table overflow");
        let mut table = [DyeParam::zeroed(); DYE_TABLE_LEN];
        table[..params.len()].copy_from_slice(params);
        gpu.queue
            .write_buffer(&self.dye_table, 0, bytemuck::cast_slice(&table));
    }

    /// Rotated world sprite. Used by the held item, which the original draws with
    /// `ItemRotation` around the hand.
    pub fn push_sprite_rot(
        &mut self,
        pos: [f32; 2],
        size: [f32; 2],
        uv: [f32; 4],
        color: [f32; 4],
        rot: f32,
    ) {
        let sort = self.world_sort(uv);
        let tag = self.world_sampler_tag();
        let (layer, uv0, uv1) = self.atlas_sample(uv);
        self.push_world(SpriteInstance {
            pos,
            size,
            uv0,
            uv1,
            color,
            rot,
            paint: 0.0,
            dye: 0,
            layer,
            clip: self.clip.current(),
            blend: tag,
            corners: [color; 4],
            sort,
        });
    }

    /// Rotated screen-space sprite, TOP-LEFT convention. `pos` is the
    /// UNROTATED top-left (for a C# `Draw(position, …, origin, …)` call:
    /// `pos = position − origin`), and `origin` is the sprite-local pivot the
    /// rotation keeps in place; the instance pipeline rotates about the
    /// top-left, so the top-left is shifted by `origin − R(rot)·origin`.
    ///
    /// c32252: the sibling origin-taking helpers split into two shapes —
    /// this one (and [`Self::push_sprite_origin_rot_paint`],
    /// [`Self::push_ui_sprite_blend`], [`Self::push_back_sprite_origin_rot_blend`])
    /// takes the pre-rotation TOP-LEFT (`tl = pos + origin − R·origin`),
    /// while [`Self::push_fx_sprite_origin_rot`] takes the XNA `position`
    /// anchor (`tl = pos − R·origin`, [`fx_origin_top_left`]). Both contracts
    /// are documented at each helper; pass `position − origin` here, never
    /// the anchor (the world call sites were migrated in c32250/c32251).
    pub fn push_sprite_origin_rot(
        &mut self,
        pos: [f32; 2],
        size: [f32; 2],
        uv: [f32; 4],
        color: [f32; 4],
        rot: f32,
        origin: [f32; 2],
    ) {
        let (s, c) = rot.sin_cos();
        let tl = [
            pos[0] + origin[0] - (origin[0] * c - origin[1] * s),
            pos[1] + origin[1] - (origin[0] * s + origin[1] * c),
        ];
        self.push_sprite_rot(tl, size, uv, color, rot);
    }

    /// `push_sprite_origin_rot` with a `PaintID` — the vine-strip segments
    /// (`TileDrawing.DrawVineStrip`'s `DrawNature`, `TileDrawing.cs:9225`/
    /// `:9318`, `:9384`)
    /// draw through the paint system's recolored texture AND rotate about
    /// the segment origin; the port folds both into one instance.
    /// TOP-LEFT convention: `pos = position − origin` (see
    /// [`Self::push_sprite_origin_rot`], c32252).
    #[allow(clippy::too_many_arguments)]
    pub fn push_sprite_origin_rot_paint(
        &mut self,
        pos: [f32; 2],
        size: [f32; 2],
        uv: [f32; 4],
        color: [f32; 4],
        rot: f32,
        origin: [f32; 2],
        paint: u8,
    ) {
        let (s, c) = rot.sin_cos();
        let tl = [
            pos[0] + origin[0] - (origin[0] * c - origin[1] * s),
            pos[1] + origin[1] - (origin[0] * s + origin[1] * c),
        ];
        self.push_sprite_paint(tl, size, uv, color, rot, paint);
    }

    /// always-rebuilt UI range so the cached world range (G6) stays reusable.
    pub fn push_ui_sprite_rot(
        &mut self,
        pos: [f32; 2],
        size: [f32; 2],
        uv: [f32; 4],
        color: [f32; 4],
        rot: f32,
    ) {
        let (layer, uv0, uv1) = self.atlas_sample(uv);
        let inst = SpriteInstance {
            pos,
            size,
            uv0,
            uv1,
            color,
            rot,
            paint: 0.0,
            dye: 0,
            layer,
            clip: self.clip.current(),
            blend: 0,
            corners: [color; 4],
            sort: [0, 0],
        };
        self.push_ui_instance(inst);
    }

    /// Rotated screen-space sprite under the flat `ColorOnly` silhouette pass
    /// (`AnOutlinedDrawRenderTargetContent.cs:25/:37`: the outlined map
    /// targets bake their radius-2 border ring with `_borderColor = Color.White`
    /// under that pass, i.e. the tint rgb times the texture alpha only —
    /// `sprite.wgsl`'s `DYE_SILHOUETTE` bit in `Instance.dye`). Same top-left
    /// convention as [`Self::push_ui_sprite_rot`]; `color` is the silhouette
    /// colour × the final alpha (`[alpha; 4]` renders a white silhouette
    /// premultiplied by `alpha`).
    pub fn push_ui_sprite_silhouette(
        &mut self,
        pos: [f32; 2],
        size: [f32; 2],
        uv: [f32; 4],
        color: [f32; 4],
        rot: f32,
    ) {
        let (layer, uv0, uv1) = self.atlas_sample(uv);
        let inst = SpriteInstance {
            pos,
            size,
            uv0,
            uv1,
            color,
            rot,
            paint: 0.0,
            dye: DYE_SILHOUETTE,
            layer,
            clip: self.clip.current(),
            blend: 0,
            corners: [color; 4],
            sort: [0, 0],
        };
        self.push_ui_instance(inst);
    }

    /// A07-0134: the number of quads currently queued in the per-frame `fx`
    /// range. Pair with [`Self::pin_fx_point_clamp`] to tag a block of
    /// `Main.DrawDust` pushes (`Main.cs:39884`, `:39905`, `:39909`: the batch
    /// begins with `SamplerState.PointClamp` regardless of `drawToScreen`)
    /// without changing the per-quad push calls.
    pub fn fx_len(&self) -> usize {
        self.fx.len()
    }

    /// A07-0134: ORs [`POINT_CLAMP_TAG`] onto every `fx` instance pushed since
    /// `from` (a [`Self::fx_len`] snapshot taken at the head of the
    /// `Main.DrawDust` slot walk). `draw_ranges` splits the `fx` range on the
    /// sampler tags through [`for_each_world_run`], so the dust runs bind
    /// `PointClamp` under `drawToScreen` while rain, gore and the smart-cursor
    /// box keep [`default_sampler`].
    pub fn pin_fx_point_clamp(&mut self, from: usize) {
        for inst in self.fx.iter_mut().skip(from) {
            inst.blend |= POINT_CLAMP_TAG;
        }
    }

    /// Screen-space world-effect sprite (rain, snow, sand dust, leaf gores):
    /// the UI camera transform, drawn before the map batches and the interface.
    pub fn push_fx_sprite_rot(
        &mut self,
        pos: [f32; 2],
        size: [f32; 2],
        uv: [f32; 4],
        color: [f32; 4],
        rot: f32,
    ) {
        let (layer, uv0, uv1) = self.atlas_sample(uv);
        self.fx.push(SpriteInstance {
            pos,
            size,
            uv0,
            uv1,
            color,
            rot,
            paint: 0.0,
            dye: 0,
            layer,
            clip: self.clip.current(),
            blend: 0,
            corners: [color; 4],
            sort: [0, 0],
        });
    }

    /// `push_fx_sprite_rot` with a dye slot: the fx-range analogue of
    /// [`Self::push_sprite_dye`] (the TE display-doll / hat-rack layers draw
    /// in the per-frame `fx` range but carry `DrawData.shader`).
    pub fn push_fx_sprite_dye(
        &mut self,
        pos: [f32; 2],
        size: [f32; 2],
        uv: [f32; 4],
        color: [f32; 4],
        rot: f32,
        dye: u32,
    ) {
        let (layer, uv0, uv1) = self.atlas_sample(uv);
        self.fx.push(SpriteInstance {
            pos,
            size,
            uv0,
            uv1,
            color,
            rot,
            paint: 0.0,
            dye,
            layer,
            clip: self.clip.current(),
            blend: 0,
            corners: [color; 4],
            sort: [0, 0],
        });
    }

    /// Screen-space world-effect sprite rotated about an arbitrary origin
    /// (W4-d70): the fx-range analogue of [`Self::push_sprite_origin_rot`]
    /// for the `Main.EntitySpriteDraw`/`spriteBatch.Draw` calls that anchor
    /// on `origin` (`DrawPaladinsShieldBoundary`, `DrawInfernoRings`,
    /// `DrawPrettyStarSparkle`).
    ///
    /// J6-2: `pos` is the C# `position` — XNA draws the sprite so its `origin`
    /// texel lands on `position`, then rotates about it. The instance pipeline
    /// rotates about the instance's TOP-LEFT, so the top-left is
    /// `pos − R(rot)·origin` (at `rot = 0` that is `pos − origin`). The old
    /// `pos + origin − R·origin` treated `pos` as the un-rotated top-left
    /// (the *world*-range convention in [`Self::push_sprite_origin_rot`], which
    /// `TileDrawing.cs:8368/8373` passes as `cell*16 − (40,24)`); every
    /// `screen_fx` caller instead passes the C# `position`, so that formula
    /// displaced each sprite by `+origin` (inferno: `+200*num4*zoom`).
    pub fn push_fx_sprite_origin_rot(
        &mut self,
        pos: [f32; 2],
        size: [f32; 2],
        uv: [f32; 4],
        color: [f32; 4],
        rot: f32,
        origin: [f32; 2],
    ) {
        let tl = fx_origin_top_left(pos, origin, rot);
        self.push_fx_sprite_rot(tl, size, uv, color, rot);
    }

    /// Solid-colour rectangle in the world-effect range (the rain flash).
    pub fn push_fx_rect(&mut self, pos: [f32; 2], size: [f32; 2], color: [f32; 4]) {
        let (layer, uv0, uv1) = self.atlas_sample(self.white_uv);
        self.fx.push(SpriteInstance {
            pos,
            size,
            uv0,
            uv1,
            color,
            rot: 0.0,
            paint: 0.0,
            dye: 0,
            layer,
            clip: self.clip.current(),
            blend: 0,
            corners: [color; 4],
            sort: [0, 0],
        });
    }

    /// Solid-colour rectangle in screen space (debug UI).
    pub fn push_ui_rect(&mut self, pos: [f32; 2], size: [f32; 2], color: [f32; 4]) {
        let (layer, uv0, uv1) = self.atlas_sample(self.white_uv);
        let inst = SpriteInstance {
            pos,
            size,
            uv0,
            uv1,
            color,
            rot: 0.0,
            paint: 0.0,
            dye: 0,
            layer,
            clip: self.clip.current(),
            blend: 0,
            corners: [color; 4],
            sort: [0, 0],
        };
        self.push_ui_instance(inst);
    }

    /// Textured sprite in screen space with a dye pass (`DrawData.shader`):
    /// the UI twin of [`Self::push_sprite_dye`] for the card preview's
    /// `PlayerRenderer` layers.
    pub fn push_ui_sprite_dye(
        &mut self,
        pos: [f32; 2],
        size: [f32; 2],
        uv: [f32; 4],
        color: [f32; 4],
        rot: f32,
        dye: u32,
    ) {
        let (layer, uv0, uv1) = self.atlas_sample(uv);
        let inst = SpriteInstance {
            pos,
            size,
            uv0,
            uv1,
            color,
            rot,
            paint: 0.0,
            dye,
            layer,
            clip: self.clip.current(),
            blend: 0,
            corners: [color; 4],
            sort: [0, 0],
        };
        self.push_ui_instance(inst);
    }

    /// Textured sprite in screen space (hotbar icons).
    pub fn push_ui_sprite(&mut self, pos: [f32; 2], size: [f32; 2], uv: [f32; 4], color: [f32; 4]) {
        let (layer, uv0, uv1) = self.atlas_sample(uv);
        let inst = SpriteInstance {
            pos,
            size,
            uv0,
            uv1,
            color,
            rot: 0.0,
            paint: 0.0,
            dye: 0,
            layer,
            clip: self.clip.current(),
            blend: 0,
            corners: [color; 4],
            sort: [0, 0],
        };
        self.push_ui_instance(inst);
    }

    /// One `DynamicSpriteFont` glyph in screen space: `uv` addresses the packed
    /// page inside the font texture array (`font_atlas::PageRect.layer`) as the
    /// glyph's source rect edge-to-edge (A07-0135). `layer` is the 1-based
    /// font page; it is tagged with [`FONT_LAYER`] so the multi-page atlas's
    /// page indices (which start at 0) can never collide with a font layer.
    pub fn push_font_glyph(
        &mut self,
        pos: [f32; 2],
        size: [f32; 2],
        uv: [f32; 4],
        color: [f32; 4],
        layer: u32,
    ) {
        // Layer 0 is the skipped-page placeholder in `font_atlas::PageRect`:
        // it has no array layer, so draw nothing instead of sampling layer 0.
        if layer == 0 {
            return;
        }
        self.ui.push(SpriteInstance {
            pos,
            size,
            uv0: [uv[0], uv[1]],
            uv1: [uv[2], uv[3]],
            color,
            rot: 0.0,
            paint: 0.0,
            dye: 0,
            layer: FONT_LAYER | layer.saturating_sub(1),
            clip: self.clip.current(),
            blend: 0,
            corners: [color; 4],
            sort: [0, 0],
        });
    }

    /// Screen-space atlas sprite drawn *behind* the map (biome `MapBG` backdrop —
    /// Task 7 — and the `Images/Map` scroll frame).
    pub fn push_map_back_sprite(
        &mut self,
        pos: [f32; 2],
        size: [f32; 2],
        uv: [f32; 4],
        color: [f32; 4],
    ) {
        let (layer, uv0, uv1) = self.atlas_sample(uv);
        self.map_back.push(SpriteInstance {
            pos,
            size,
            uv0,
            uv1,
            color,
            rot: 0.0,
            paint: 0.0,
            dye: 0,
            layer,
            clip: self.clip.current(),
            blend: 0,
            corners: [color; 4],
            sort: [0, 0],
        });
    }

    /// Screen-space sprite sampling the map texture (the per-tile map quad).
    pub fn push_map_sprite(
        &mut self,
        pos: [f32; 2],
        size: [f32; 2],
        uv: [f32; 4],
        color: [f32; 4],
    ) {
        let inst = SpriteInstance {
            pos,
            size,
            uv0: [uv[0], uv[1]],
            uv1: [uv[2], uv[3]],
            color,
            rot: 0.0,
            paint: 0.0,
            dye: 0,
            layer: 0,
            clip: self.clip.current(),
            blend: 0,
            corners: [color; 4],
            sort: [0, 0],
        };
        if self.overlay_target {
            self.overlay_map.push(inst);
        } else {
            self.map.push(inst);
        }
    }

    /// Draws text in screen space (top-left origin, 8x8 glyphs scaled by `scale`).
    /// `\n` commits the line: the pen returns to `x` and steps down one 8-px row
    /// (the retail path's newline arm, `ui/text.rs:57-67`); `\r` is skipped. This
    /// mirrors [`Self::text_width`] and `ui::text_wrap::measure_string`'s bitmap
    /// fallback, so a glyph, a measurement and a draw never disagree on rows.
    /// The walk is over UTF-16 code units (A08-0392), like `MeasureString`
    /// (`DynamicSpriteFont.cs:274,284`), so a non-BMP scalar advances 2 units.
    pub fn push_text(&mut self, x: f32, y: f32, scale: f32, color: [f32; 4], text: &str) {
        let gw = self.font_glyph_px;
        let du = (self.font_uv1[0] - self.font_uv0[0]) / 96.0;
        let mut cx = x;
        let mut cy = y;
        for u in text.encode_utf16() {
            match u {
                10 => {
                    // '\n'
                    cx = x;
                    cy += gw * scale;
                    continue;
                }
                13 => continue, // '\r'
                _ => {}
            }
            let code = u as u32;
            if code >= 32 && code < 128 {
                let idx = (code - 32) as f32;
                let u0 = self.font_uv0[0] + du * idx;
                let u1 = u0 + du;
                // The built-in bitmap font rides the main multi-page atlas
                // (`__font` sheet), so decode its page like any other sheet.
                let (layer, uv0, uv1) =
                    self.atlas_sample([u0, self.font_uv0[1], u1, self.font_uv1[1]]);
                self.ui.push(SpriteInstance {
                    pos: [cx, cy],
                    size: [gw * scale, 8.0 * scale],
                    uv0,
                    uv1,
                    color,
                    rot: 0.0,
                    paint: 0.0,
                    dye: 0,
                    layer,
                    clip: self.clip.current(),
                    blend: 0,
                    corners: [color; 4],
                    sort: [0, 0],
                });
            }
            cx += gw * scale;
        }
    }

    /// UV rect of the 4x4 solid-white pixel block (for untextured quads).
    pub fn white_uv(&self) -> [f32; 4] {
        self.white_uv
    }

    /// The bitmap-font width: the **widest** line, mirroring
    /// `ui::text_wrap::measure_string`'s fallback (8 px per UTF-16 code unit,
    /// `\n` starts a new line, `\r` skipped; A08-0392). A multi-line string must
    /// not sum its lines — `"ab\nab"` measures 16, not 40.
    pub fn text_width(&self, text: &str, scale: f32) -> f32 {
        let mut cur = 0.0f32;
        let mut max_w = 0.0f32;
        for u in text.encode_utf16() {
            match u {
                10 => {
                    max_w = max_w.max(cur);
                    cur = 0.0;
                }
                13 => {}
                _ => cur += self.font_glyph_px * scale,
            }
        }
        max_w.max(cur)
    }

    fn clear_ranges(&mut self, ranges: &[SpriteRange]) {
        for &range in ranges {
            match range {
                SpriteRange::Back => self.back.clear(),
                SpriteRange::World => {
                    self.world.clear();
                    self.world_dirty = true;
                    self.between_tiles_len = 0;
                }
                SpriteRange::OverlayMap => self.overlay_map.clear(),
                SpriteRange::OverlayUi => self.overlay_ui.clear(),
                SpriteRange::Fx => self.fx.clear(),
                SpriteRange::MapBack => self.map_back.clear(),
                SpriteRange::Map => self.map.clear(),
                SpriteRange::Ui => self.ui.clear(),
            }
        }
    }

    pub fn begin_frame(&mut self) {
        self.clear_ranges(&FRAME_CLEARED);
        self.clip.clear();
        // TileBatch.End's state reset (TileBatch.cs:538-555, 718-725):
        // the cursor and the pass epoch never carry across frames.
        self.tile_batch.reset();
    }

    /// S1-G-13 consumers: clear ONLY the world range — one per-layer render
    /// callback's batch (the C# `RenderToTargets` target updates
    /// `tileTarget.UpdateContent(RenderTiles)` etc., `Main.cs:58904-58906`,
    /// callback bodies `RenderTiles` `:58938` / `RenderWater` `:58980`). The layer executor renders
    /// the back/fx ranges (if any) around it; the frozen frame path never
    /// calls this.
    pub fn begin_world_batch(&mut self) {
        self.world.clear();
        self.world_dirty = true;
        self.between_tiles_len = 0;
        // `TileBatch.End` resets the pass state (`TileBatch.cs:538-555`,
        // `:718-725`): a new per-callback batch cannot inherit the previous
        // pass's armed layer stack or epoch, so the next unarmed push starts
        // at layer 0 of pass 0 instead of `previous + 1`.
        self.tile_batch.reset();
    }

    /// S1-G-13 consumers: clear ONLY the background range — the
    /// `RenderBackground` callback's batch (`Main.cs:56700-56712`:
    /// `spriteBatch.Begin(); DrawBackground();`; the cave backdrop pushes
    /// into the back range via `push_back_sprite`).
    pub fn begin_back_batch(&mut self) {
        self.back.clear();
    }

    /// S1-G-13 consumers: park the frame's world range (the direct-screen
    /// entity passes) while the layer executor renders its own per-layer
    /// batches into the same range slot; [`Self::restore_world`] puts it
    /// back. The C# equivalent is the separate `spriteBatch` per callback
    /// (`WorldSceneLayerTarget.UpdateContent`, `Main.cs:58886-58935`) — the
    /// port multiplexes one range.
    pub fn take_world(&mut self) -> Vec<SpriteInstance> {
        self.between_tiles_len = 0;
        std::mem::take(&mut self.world)
    }

    /// [`Self::take_world`]'s restore half. Marks the world range dirty so
    /// the next world draw re-sorts and re-uploads the restored range
    /// (AUDIT-5/C0157). Recounts the parked inter-layer outline quads
    /// (AUDIT-5/C0673) so a later strip still finds them.
    pub fn restore_world(&mut self, world: Vec<SpriteInstance>) {
        self.between_tiles_len = world
            .iter()
            .filter(|i| is_between_tiles_key(i.sort))
            .count();
        self.world = world;
        self.world_dirty = true;
    }

    /// S1-G-13 consumers: park the frame's background range (the sky quads)
    /// while the `RenderBackground` callback renders the cave backdrop into
    /// the same range slot (`draw_background` pushes via `push_back_sprite`).
    pub fn take_back(&mut self) -> Vec<SpriteInstance> {
        std::mem::take(&mut self.back)
    }

    /// [`Self::take_back`]'s restore half.
    pub fn restore_back(&mut self, back: Vec<SpriteInstance>) {
        self.back = back;
    }

    /// S1-G-13 consumers: set/clear the layer framebuffer size override
    /// (`WorldSceneLayerTarget.UpdateContent`'s `Main.screenWidth/Height`,
    /// `WorldSceneLayerTarget.cs:49-50`). `None` restores the surface size
    /// (the C#'s `:61-62` restore).
    pub fn set_screen_override(&mut self, size: Option<[f32; 2]>) {
        self.screen_override = size;
    }

    /// K10-6: `Main.UIScale` for the HUD/interface range. `1.0` is the
    /// identity (the front screens use `set_screen_override` instead).
    pub fn set_ui_scale(&mut self, scale: f32) {
        self.ui_scale = if scale > 0.0 { scale } else { 1.0 };
    }

    /// B12/B13/B15: the front end's extra raster stretch for the logical clip
    /// rects (see [`clip_scale`](Self::clip_scale)); `1.0` is the identity.
    pub fn set_clip_scale(&mut self, scale: f32) {
        self.clip_scale = if scale > 0.0 { scale } else { 1.0 };
    }

    /// K10-6: the minimap tile ranges (`map`/`map_back`) follow the same
    /// `UIScale` transform as its UI frame.
    pub fn set_map_ui_scale(&mut self, scaled: bool) {
        self.map_uses_ui_scale = scaled;
    }

    /// c1710: route the style-2 map overlay pushes (`draw_overlay`'s map
    /// quad and the map-layer / revenge / misc / NPC / player icon sprites)
    /// into the `overlay_map` / `overlay_ui` ranges drawn between `world`
    /// and `fx` (C# `DrawMap` at `Main.cs:63940` runs before
    /// `DrawProjectiles` :63956 and the other DoDraw fx passes). Turn it
    /// off right after the style-2 arm.
    pub fn set_overlay_target(&mut self, on: bool) {
        self.overlay_target = on;
    }

    /// c1710: push a UI-range atlas instance to `overlay_ui` while the
    /// style-2 overlay target is armed, else to `ui`.
    fn push_ui_instance(&mut self, inst: SpriteInstance) {
        if self.overlay_target {
            self.overlay_ui.push(inst);
        } else {
            self.ui.push(inst);
        }
    }

    /// F148 c3444: `Main.drawToScreen` (`Main.cs:63436-63443` =
    /// `Lighting.UpdateEveryFrame`; `!Main.RenderTargetsRequired`,
    /// `Main.cs:2784-2794`). `Main.DefaultSamplerState` selects
    /// [`AtlasSampler::LinearClamp`] when it is true and the frozen
    /// [`AtlasSampler::PointClamp`] when false (`Main.cs:2984-2994`); the
    /// `world`/`fx` ranges follow it here. Defaults to `false` (`!drawToScreen`,
    /// the target path). The app frame loop calls this every frame with
    /// `Retro|Trippy && both zooms <= 1` (`app/frame/draw.rs`, c32255-c32258).
    pub fn set_draw_to_screen(&mut self, draw_to_screen: bool) {
        self.draw_to_screen = draw_to_screen;
    }

    /// Whether the world/fx ranges currently take the `drawToScreen` path
    /// (`Main.drawToScreen` = `Lighting.UpdateEveryFrame`, `Main.cs:63436-63443`).
    pub fn draw_to_screen(&self) -> bool {
        self.draw_to_screen
    }

    /// G6: clear only the UI range and keep the previous frame's world instances. The
    /// caller must have proven that camera, zoom, screen size, sky tint and world
    /// contents are unchanged (see `WorldFrameKey` in the app), otherwise the kept
    /// range is stale. The kept world instances keep their S1-G-11 sort
    /// keys (they were resolved at push time); the cursor stays armed so
    /// appended pushes continue the same pass's layer numbering.
    pub fn begin_frame_keep_world(&mut self) {
        self.clear_ranges(&KEEP_WORLD_CLEARED);
        self.clip.clear();
    }

    /// `UIElement.Draw`'s `OverflowHidden` enter (`UIElement.cs:226-233`): the
    /// new scissor is `GetClippingRectangle` — `rect` clamped to the screen
    /// (`:263-268`) and intersected with the enclosing one (`:269-274`) — and
    /// every sprite pushed until the matching
    /// [`pop_clip`](Self::pop_clip) is discarded outside it.
    ///
    /// `rect` is in framebuffer pixels with a top-left origin at UI scale 1.
    /// K10-6: under `Main.UIScale` the clip rect is a logical-space element
    /// rect, so it is multiplied by the same scale before the fragment
    /// scissor test (`GetClippingRectangle`'s `Vector2.Transform(...,
    /// Main.UIScaleMatrix)`).
    ///
    /// B12/B13/B15: the front end stretches its logical target through a
    /// viewport override (`set_screen_override`) instead of `ui_scale`, so
    /// [`clip_scale`](Self::clip_scale) carries that factor and multiplies in
    /// here as well — the scissor must cut the stretched pixels, not the
    /// logical ones.
    pub fn push_clip(&mut self, rect: ClipRect) {
        // The unclipped sentinel is `f32::MIN/2 .. +f32::MAX` (`clip.rs`); a
        // scale would overflow it, and it must stay the identity push.
        if rect == crate::clip::NO_CLIP {
            self.clip.push(rect);
            return;
        }
        let s = self.ui_scale * self.clip_scale;
        // `GetClippingRectangle`'s screen clamp (`UIElement.cs:263-268`):
        // `num = (int)(screenWidth * UIScale)` where `screenWidth`/`Height`
        // is the LOGICAL screen (`PlayerInput.SetZoom_UI` sets
        // `(int)(original * (1/UIScale))`, `PlayerInput.cs:2537-2540,2585`).
        // With a `screen_override` that logical extent is the override; else
        // it is the last observed surface size divided by `s = ui_scale *
        // clip_scale` (the HUD grid physical/UIScale, and A07-0271's
        // front-end grid physical/clip_scale). Multiplying it by `s` lands on
        // the scaled pixel space of `scaled_clip_rect`, with `num` equal to
        // the physical surface — not multiplied by clip_scale twice. A rect
        // with a negative origin shifts (C# clamps X/Y to 0 and keeps the
        // width) instead of cropping: `[-10, 0, 50, 20]` becomes
        // `[0, 0, 50, 20]`, not `[0, 0, 40, 20]`.
        let screen = match self.screen_override {
            Some([w, h]) => [w, h],
            None => clip_logical_screen(self.surface_size, s),
        };
        let scaled = scaled_clip_rect(rect, s);
        self.clip
            .push(clamp_clip_to_screen(scaled, screen, s));
    }

    /// `UIElement.Draw`'s restore (`UIElement.cs:235-241`): back to the enclosing scissor.
    pub fn pop_clip(&mut self) {
        self.clip.pop();
    }

    /// The scissor every sprite pushed now is clipped to
    /// (`GraphicsDevice.ScissorRectangle`).
    pub fn clip_rect(&self) -> ClipRect {
        self.clip.current()
    }

    /// The full composite in the source order: background, world, world
    /// effects, the map batches, the interface.
    pub fn render(
        &mut self,
        gpu: &Gpu,
        view: &wgpu::TextureView,
        camera: [f32; 2],
        zoom: f32,
        time: f32,
        clear: wgpu::Color,
    ) -> RenderStats {
        self.draw_ranges(gpu, view, camera, zoom, time, Some(clear), true, true)
    }

    /// The world half of the split post path (`TR_POST=1`): the background,
    /// world and world-effect ranges, cleared — the target the filter passes
    /// read. The vanilla order puts the filters between the world draw and
    /// `DrawMap`/`DrawInterface`, so the map and the HUD paint over them.
    pub fn render_world_fx(
        &mut self,
        gpu: &Gpu,
        view: &wgpu::TextureView,
        camera: [f32; 2],
        zoom: f32,
        time: f32,
        clear: wgpu::Color,
    ) -> RenderStats {
        self.draw_ranges(gpu, view, camera, zoom, time, Some(clear), true, false)
    }

    /// The interface half of the split post path: the map batches and the UI
    /// range, loaded over the filter output (no clear).
    pub fn render_map_ui(
        &mut self,
        gpu: &Gpu,
        view: &wgpu::TextureView,
        camera: [f32; 2],
        zoom: f32,
        time: f32,
    ) -> RenderStats {
        self.draw_ranges(gpu, view, camera, zoom, time, None, false, true)
    }

    /// S1-G-13 consumers: the world range ALONE — one layer callback's
    /// batch drawn into the layer view (`RenderTiles`/`RenderWater`/etc.
    /// push into the world range, then this renders it; `Main.cs:58904-58906`
    /// + `:58938`/`:58980`). Same mechanism as [`Self::render_back`]: back/fx are
    /// temporarily emptied so `draw_ranges` neither uploads nor draws them.
    /// `clear: None` keeps the transparent content `UpdateContent` cleared
    /// (`WorldSceneLayerTarget.cs:56`).
    pub fn render_world_only(
        &mut self,
        gpu: &Gpu,
        view: &wgpu::TextureView,
        camera: [f32; 2],
        zoom: f32,
        time: f32,
        clear: Option<wgpu::Color>,
    ) -> RenderStats {
        let back = std::mem::take(&mut self.back);
        let fx = std::mem::take(&mut self.fx);
        // c1710: the style-2 overlay ranges belong to neither the sky target
        // nor a world-layer target; parked here like back/fx.
        let overlay_map = std::mem::take(&mut self.overlay_map);
        let overlay_ui = std::mem::take(&mut self.overlay_ui);
        let stats = self.draw_ranges(gpu, view, camera, zoom, time, clear, true, false);
        self.back = back;
        self.fx = fx;
        self.overlay_map = overlay_map;
        self.overlay_ui = overlay_ui;
        stats
    }

    /// S1-G-13 consumers: the background range alone (the sky half of the
    /// gated layer path — the skyTarget bind renders the sky quads into the
    /// sky target while the world/fx ranges stay parked for the screenTarget
    /// composite). Mechanically `draw_ranges` with the world/fx ranges
    /// temporarily emptied — the upload offsets and draw order are the same
    /// code the frozen path runs; no existing caller changes.
    pub fn render_back(
        &mut self,
        gpu: &Gpu,
        view: &wgpu::TextureView,
        camera: [f32; 2],
        zoom: f32,
        time: f32,
        clear: Option<wgpu::Color>,
    ) -> RenderStats {
        let world = std::mem::take(&mut self.world);
        let fx = std::mem::take(&mut self.fx);
        let overlay_map = std::mem::take(&mut self.overlay_map);
        let overlay_ui = std::mem::take(&mut self.overlay_ui);
        let stats = self.draw_ranges(gpu, view, camera, zoom, time, clear, true, false);
        self.world = world;
        self.fx = fx;
        self.overlay_map = overlay_map;
        self.overlay_ui = overlay_ui;
        stats
    }

    /// S1-G-13 consumers: the world + world-effect ranges WITHOUT the
    /// background range (the screenTarget composite draws the sky/backWater/
    /// background halves first; the direct-screen entity passes follow).
    /// Same mechanism as [`Self::render_back`]: the back range is temporarily
    /// emptied so `draw_ranges` neither uploads nor draws it.
    pub fn render_world_fx_no_back(
        &mut self,
        gpu: &Gpu,
        view: &wgpu::TextureView,
        camera: [f32; 2],
        zoom: f32,
        time: f32,
        clear: Option<wgpu::Color>,
    ) -> RenderStats {
        let back = std::mem::take(&mut self.back);
        let stats = self.draw_ranges(gpu, view, camera, zoom, time, clear, true, false);
        self.back = back;
        stats
    }

    /// S1-G-13 consumers: the world-effect range ALONE, under the UI camera
    /// (the fx passes are screen-space — rain/gore/dust/projectiles pushed
    /// via `push_fx_*`). The gated frame path renders them over the tile
    /// composite, under the water composite (`Main.cs:63956-63998`:
    /// `DrawProjectiles`/`DrawGore`/`DrawDust` over the tile composite). Same
    /// mechanism as [`Self::render_back`]: back/world are temporarily emptied.
    pub fn render_fx_only(
        &mut self,
        gpu: &Gpu,
        view: &wgpu::TextureView,
        camera: [f32; 2],
        zoom: f32,
        time: f32,
    ) -> RenderStats {
        let back = std::mem::take(&mut self.back);
        let world = std::mem::take(&mut self.world);
        // AUDIT-5 (C0674): the style-2 overlay ranges are neither world nor fx
        // content; park them like `render_world_only` so a Projectiles-prefix
        // or post-entity fx pass never paints the map overlay (or draws it
        // twice): C# runs `DrawMap` once before `DrawProjectiles`
        // (`Main.cs:63940`/`:63956`).
        let overlay_map = std::mem::take(&mut self.overlay_map);
        let overlay_ui = std::mem::take(&mut self.overlay_ui);
        let stats = self.draw_ranges(gpu, view, camera, zoom, time, None, true, false);
        self.back = back;
        self.world = world;
        self.overlay_map = overlay_map;
        self.overlay_ui = overlay_ui;
        stats
    }

    fn draw_ranges(
        &mut self,
        gpu: &Gpu,
        view: &wgpu::TextureView,
        camera: [f32; 2],
        zoom: f32,
        time: f32,
        clear: Option<wgpu::Color>,
        world_half: bool,
        ui_half: bool,
    ) -> RenderStats {
        let mut stats = RenderStats::default();
        // S1-G-13 consumers: the layer callbacks override the framebuffer
        // size (the padded layer texture, `WorldSceneLayerTarget.cs:49`);
        // `None` keeps the surface size — the frozen default.
        self.surface_size = [gpu.config.width as f32, gpu.config.height as f32];
        let (w, h) = match self.screen_override {
            Some([w, h]) => (w, h),
            None => (gpu.config.width as f32, gpu.config.height as f32),
        };

        gpu.queue.write_buffer(
            &self.globals_world,
            0,
            bytemuck::bytes_of(&Globals {
                screen: [w, h],
                cam: camera,
                zoom,
                time,
                aberration: self.aberration,
                _pad: 0.0,
                // Aberration offset is measured in the sampled page's texels,
                // not the virtual grid (A07-0135 removed the uv half-texel
                // inset this `texel` used to drive in `vs_main`).
                texel: [
                    1.0 / self.page_size.0.max(1) as f32,
                    1.0 / self.page_size.1.max(1) as f32,
                ],
            }),
        );
        gpu.queue.write_buffer(
            &self.globals_ui,
            0,
            bytemuck::bytes_of(&Globals {
                screen: [w, h],
                cam: [w * 0.5, h * 0.5],
                zoom: 1.0,
                time,
                aberration: 0.0,
                _pad: 0.0,
                texel: [
                    1.0 / self.page_size.0.max(1) as f32,
                    1.0 / self.page_size.1.max(1) as f32,
                ],
            }),
        );
        // K10-6: the HUD/interface range's `Main.UIScale` transform.
        let texel = [
            1.0 / self.page_size.0.max(1) as f32,
            1.0 / self.page_size.1.max(1) as f32,
        ];
        gpu.queue.write_buffer(
            &self.globals_ui_scaled,
            0,
            bytemuck::bytes_of(&ui_scale_globals([w, h], self.ui_scale, time, texel)),
        );

        let total = self.back.len()
            + self.world.len()
            + self.overlay_map.len()
            + self.overlay_ui.len()
            + self.fx.len()
            + self.map_back.len()
            + self.map.len()
            + self.ui.len();
        // F148 c3448: the buffer layout stays the full six-range sum (the
        // upload offsets below include parked ranges), but `TileBatch.End`
        // flushes only the sprites queued in the pass (`TileBatch.cs:538-555`),
        // so a split half reports only the ranges it actually uploads/draws.
        let drawn = drawn_instance_count(
            [
                self.back.len(),
                self.world.len(),
                self.overlay_map.len(),
                self.overlay_ui.len(),
                self.fx.len(),
                self.map_back.len(),
                self.map.len(),
                self.ui.len(),
            ],
            world_half,
            ui_half,
        );
        if drawn == 0 && clear.is_none() {
            // Nothing to draw and no clear requested (the half renders): no
            // pass is needed. With `clear == Some` the pass below still runs
            // (empty) so the target is cleared — `GraphicsDevice.Clear` runs
            // unconditionally (`Main.cs:58363` / `:63731`),
            // and skipping it would leave the previous
            // frame's pixels on a zero-sprite frame.
            return stats;
        }
        if total as u32 > self.capacity {
            let new_cap = (total as u32).next_power_of_two();
            self.instances = (0..RING)
                .map(|_| {
                    gpu.device.create_buffer(&wgpu::BufferDescriptor {
                        label: Some("instances"),
                        size: new_cap as u64 * std::mem::size_of::<SpriteInstance>() as u64,
                        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    })
                })
                .collect();
            self.capacity = new_cap;
            self.frame_index = 0;
        }
        // AUDIT-5 (C0157): the dedicated world buffer grows on its own; a
        // fresh buffer's contents are undefined, so the world is re-uploaded.
        if self.world.len() as u32 > self.world_capacity {
            let new_cap = (self.world.len() as u32).next_power_of_two();
            self.world_gpu = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("world-instances"),
                size: new_cap as u64 * std::mem::size_of::<SpriteInstance>() as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.world_capacity = new_cap;
            self.world_dirty = true;
        }

        // S1-G-11 (research/41 D-3/D-11): the TileBatch layered flush
        // (`TileBatch.cs:673-726`) — stably reorder each range by the
        // per-instance sort key INSIDE each contiguous blend run, never
        // across a run boundary (the C#'s End/Begin blend batches flush in
        // push order). All-zero keys (the frozen default: no SetLayer ever
        // armed) short-circuit to the identity — the upload stays
        // byte-identical to the pre-S1-G-11 straight copy. In-place so the
        // offsets and `draw_blend_runs` below see the final order.
        reorder_layered(&mut self.back);
        // AUDIT-5 (C0156/C0157/C0158): the fused world range is only
        // re-sorted when it changed since the last upload — a G6 cache-hit
        // frame (`begin_frame_keep_world`) keeps the already-sorted range and
        // skips both the O(N) descending-key scan and the sort. Every world
        // mutation (clear/push/strip/restore) sets `world_dirty`.
        if self.world_dirty && world_half {
            reorder_layered(&mut self.world);
        }
        reorder_layered(&mut self.overlay_map);
        reorder_layered(&mut self.overlay_ui);
        reorder_layered(&mut self.fx);
        reorder_layered(&mut self.map_back);
        reorder_layered(&mut self.map);
        reorder_layered(&mut self.ui);

        // B1: no per-frame `collect`. The world and UI ranges are written straight
        // into one buffer at their final offsets (80-byte instances — four
        // pairs of floats, the 16-byte color, three scalars, the `layer` word
        // and the 16-byte `clip` rect — which is a multiple of 4, so the
        // per-range `write_buffer` copies stay valid). The
        // offsets follow the full concatenated layout in both halves of the split
        // post path — a half only uploads (and draws) its own ranges.
        let idx = self.frame_index;
        self.frame_index = (self.frame_index + 1) % RING;
        let buffer = &self.instances[idx];
        let back_bytes = std::mem::size_of_val(self.back.as_slice());
        let world_bytes = std::mem::size_of_val(self.world.as_slice());
        let overlay_map_bytes = std::mem::size_of_val(self.overlay_map.as_slice());
        let overlay_ui_bytes = std::mem::size_of_val(self.overlay_ui.as_slice());
        let fx_bytes = std::mem::size_of_val(self.fx.as_slice());
        let map_back_bytes = std::mem::size_of_val(self.map_back.as_slice());
        let map_bytes = std::mem::size_of_val(self.map.as_slice());
        let mut uploaded = 0u64;
        if world_half && !self.back.is_empty() {
            gpu.queue
                .write_buffer(buffer, 0, bytemuck::cast_slice(&self.back));
            uploaded += back_bytes as u64;
        }
        // AUDIT-5 (C0157): the world range lives in its own persistent buffer
        // (`world_gpu`) and is uploaded only when it changed since the last
        // upload — a clean G6-kept world (`begin_frame_keep_world`) skips the
        // multi-MB copy (the ring buffers rotate every frame, so the same
        // slot cannot simply be reused). The ring slot at
        // `back_bytes..back_bytes + world_bytes` stays unused, keeping the
        // offsets and first-instance indices of the later ranges unchanged.
        let upload_world = world_needs_upload(self.world_dirty, world_half, self.world.len());
        if upload_world {
            gpu.queue
                .write_buffer(&self.world_gpu, 0, bytemuck::cast_slice(&self.world));
            uploaded += world_bytes as u64;
            self.world_dirty = false;
        }
        // c1710: the style-2 map overlay batch (map quad then its icons),
        // laid out between `world` and `fx`.
        if world_half && !self.overlay_map.is_empty() {
            gpu.queue.write_buffer(
                buffer,
                (back_bytes + world_bytes) as u64,
                bytemuck::cast_slice(&self.overlay_map),
            );
            uploaded += overlay_map_bytes as u64;
        }
        if world_half && !self.overlay_ui.is_empty() {
            gpu.queue.write_buffer(
                buffer,
                (back_bytes + world_bytes + overlay_map_bytes) as u64,
                bytemuck::cast_slice(&self.overlay_ui),
            );
            uploaded += overlay_ui_bytes as u64;
        }
        if world_half && !self.fx.is_empty() {
            gpu.queue.write_buffer(
                buffer,
                (back_bytes + world_bytes + overlay_map_bytes + overlay_ui_bytes) as u64,
                bytemuck::cast_slice(&self.fx),
            );
            uploaded += fx_bytes as u64;
        }
        if ui_half && !self.map_back.is_empty() {
            gpu.queue.write_buffer(
                buffer,
                (back_bytes
                    + world_bytes
                    + overlay_map_bytes
                    + overlay_ui_bytes
                    + fx_bytes) as u64,
                bytemuck::cast_slice(&self.map_back),
            );
            uploaded += map_back_bytes as u64;
        }
        if ui_half && !self.map.is_empty() {
            gpu.queue.write_buffer(
                buffer,
                (back_bytes
                    + world_bytes
                    + overlay_map_bytes
                    + overlay_ui_bytes
                    + fx_bytes
                    + map_back_bytes) as u64,
                bytemuck::cast_slice(&self.map),
            );
            uploaded += map_bytes as u64;
        }
        if ui_half && !self.ui.is_empty() {
            gpu.queue.write_buffer(
                buffer,
                (back_bytes
                    + world_bytes
                    + overlay_map_bytes
                    + overlay_ui_bytes
                    + fx_bytes
                    + map_back_bytes
                    + map_bytes) as u64,
                bytemuck::cast_slice(&self.ui),
            );
            uploaded += std::mem::size_of_val(self.ui.as_slice()) as u64;
        }
        stats.uploaded_bytes = uploaded;
        stats.instances = drawn as u32;

        // F148 c3444: the world/fx sampler is `Main.DefaultSamplerState`
        // (`Main.cs:2984-2994`): `LinearClamp` under `drawToScreen`, else
        // `PointClamp` (the frozen default). A07-0133/A07-0134: the `back`,
        // `world` and `fx` ranges draw through `draw_world_runs`, which picks
        // that sampler per run except for `POINT_CLAMP_TAG` quads (C#
        // `TileBatch` and `Main.DrawDust`, always PointClamp) and
        // `MOUNTED_SAMPLER_TAG` players.

        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame"),
            });

        {
            let load = match clear {
                Some(c) => wgpu::LoadOp::Clear(c),
                None => wgpu::LoadOp::Load,
            };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("main-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.pipelines[0]);
            pass.set_vertex_buffer(0, buffer.slice(..));
            if world_half && !self.back.is_empty() {
                // A07-0133: the underground backdrop runs carry
                // `POINT_CLAMP_TAG` (C# `DrawBackground` runs on `tileBatch`),
                // the sky/clouds/surface layers stay on `default_sampler`.
                stats.draw_calls += draw_world_runs(
                    &mut pass,
                    &self.pipelines,
                    &self.bind_world,
                    &self.back,
                    0,
                    self.draw_to_screen,
                );
            }
            if world_half && !self.world.is_empty() {
                // AUDIT-5 (C0157): the world range draws from its own
                // persistent buffer (first instance 0); rebind the ring
                // buffer afterwards for the ranges that follow.
                pass.set_vertex_buffer(0, self.world_gpu.slice(..));
                stats.draw_calls += draw_world_runs(
                    &mut pass,
                    &self.pipelines,
                    &self.bind_world,
                    &self.world,
                    0,
                    self.draw_to_screen,
                );
                pass.set_vertex_buffer(0, buffer.slice(..));
            }
            // c1710: the style-2 map overlay batch — the map-texture quad
            // (`overlay_map`, C# `MapRenderer.DrawMap` at `Main.cs:57127`
            // called from `DrawMap` :63940) then its icon sprites
            // (`overlay_ui`), between `world` and `fx` so projectiles, rain,
            // gore, dust, wires, inferno rings, shield, lens flare and screen
            // darkness paint OVER it like the source.
            if world_half && !self.overlay_map.is_empty() {
                let start = (self.back.len() + self.world.len()) as u32;
                let bind_map = if self.map_uses_ui_scale {
                    self.bind_map_scaled.as_ref().or(self.bind_map.as_ref())
                } else {
                    self.bind_map.as_ref()
                };
                if let Some(bind_map) = bind_map {
                    pass.set_bind_group(0, bind_map, &[]);
                    stats.draw_calls +=
                        draw_blend_runs(&mut pass, &self.pipelines, &self.overlay_map, start);
                }
            }
            if world_half && !self.overlay_ui.is_empty() {
                let start = (self.back.len() + self.world.len() + self.overlay_map.len()) as u32;
                // A07-0272 / `Main.cs:57131,57160,57170`: style-2 map icons are
                // drawn in `SamplerState.LinearClamp` batches.
                pass.set_bind_group(0, &self.bind_ui_scaled[overlay_ui_sampler().index()], &[]);
                stats.draw_calls +=
                    draw_blend_runs(&mut pass, &self.pipelines, &self.overlay_ui, start);
            }
            // The world-effect range: the UI camera transform, the world draw
            // order — under the map batches and the interface.
            if world_half && !self.fx.is_empty() {
                let start = (self.back.len()
                    + self.world.len()
                    + self.overlay_map.len()
                    + self.overlay_ui.len()) as u32;
                // A07-0134: `Main.DrawDust`'s quads carry `POINT_CLAMP_TAG`
                // (`SamplerState.PointClamp`, `Main.cs:39884`); every other fx
                // draw keeps `default_sampler` — `for_each_world_run` splits.
                stats.draw_calls += draw_world_runs(
                    &mut pass,
                    &self.pipelines,
                    &self.bind_ui,
                    &self.fx,
                    start,
                    self.draw_to_screen,
                );
            }
            if ui_half && !self.map_back.is_empty() {
                let start = (self.back.len()
                    + self.world.len()
                    + self.overlay_map.len()
                    + self.overlay_ui.len()
                    + self.fx.len()) as u32;
                let bind = if self.map_uses_ui_scale {
                    // `DrawMap`'s batches pin `SamplerState.PointClamp`
                    // (`Main.cs:56841`, `:56997`).
                    &self.bind_ui_scaled[AtlasSampler::PointClamp.index()]
                } else {
                    &self.bind_ui[AtlasSampler::PointClamp.index()]
                };
                pass.set_bind_group(0, bind, &[]);
                stats.draw_calls +=
                    draw_blend_runs(&mut pass, &self.pipelines, &self.map_back, start);
            }
            if ui_half && !self.map.is_empty() {
                let bind_map = if self.map_uses_ui_scale {
                    self.bind_map_scaled.as_ref().or(self.bind_map.as_ref())
                } else {
                    self.bind_map.as_ref()
                };
                if let Some(bind_map) = bind_map {
                    let start = (self.back.len()
                        + self.world.len()
                        + self.overlay_map.len()
                        + self.overlay_ui.len()
                        + self.fx.len()
                        + self.map_back.len()) as u32;
                    pass.set_bind_group(0, bind_map, &[]);
                    stats.draw_calls +=
                        draw_blend_runs(&mut pass, &self.pipelines, &self.map, start);
                }
            }
            if ui_half && !self.ui.is_empty() {
                let start = (self.back.len()
                    + self.world.len()
                    + self.overlay_map.len()
                    + self.overlay_ui.len()
                    + self.fx.len()
                    + self.map_back.len()
                    + self.map.len()) as u32;
                pass.set_bind_group(0, &self.bind_ui_scaled[ui_sampler().index()], &[]);
                stats.draw_calls += draw_blend_runs(&mut pass, &self.pipelines, &self.ui, start);
            }
        }

        gpu.queue.submit(Some(encoder.finish()));
        stats
    }
}

/// The vertex attributes of `sprite.wgsl`'s `Instance` struct — the ONE
/// production layout `SpriteRenderer::new` hands to `create_render_pipeline`
/// and the layout test checks (`c32279`: the test used to duplicate the
/// literal, so a production reorder went unnoticed). Attribute order encodes
/// the offsets, so the list must not be reordered independently of the struct.
fn instance_vertex_attrs() -> [wgpu::VertexAttribute; 15] {
    wgpu::vertex_attr_array![
        0 => Float32x2,
        1 => Float32x2,
        2 => Float32x2,
        3 => Float32x2,
        4 => Float32x4,
        5 => Float32,
        6 => Float32,
        7 => Uint32,
        8 => Uint32,
        9 => Float32x4,
        10 => Uint32,
        // J5-11: the four per-corner vertex colours
        // (TL, TR, BL, BR) — `sprite.wgsl` locations 11-14.
        11 => Float32x4,
        12 => Float32x4,
        13 => Float32x4,
        14 => Float32x4,
    ]
}

/// `UIElement.GetClippingRectangle`'s scaled rect (`UIElement.cs:256-262`):
/// `vector = (X, Y)` and `position = (X + W, Y + H)` are both transformed by
/// `Main.UIScaleMatrix` (`Matrix.CreateScale(s, s, 1)`, `Main.cs:2770`), then
/// the origin is `(int)vector` and the size is `(int)(position - vector)` —
/// ONE truncation of the scaled width/height difference, not
/// `trunc(far) - trunc(origin)` (which drifts by 1 px at fractional scales:
/// X=10.5, W=9.5, s=1.5 gives `(int)(30.0 - 15.75) = 14`, not 15). Pure so
/// the truncation is unit-testable without a GPU. `scale == 1` keeps the
/// exact logical corners (`(int)((X + W) - X)`), matching C#'s identity
/// matrix.
fn scaled_clip_rect(rect: ClipRect, scale: f32) -> ClipRect {
    let (origin_x, origin_y, far_x, far_y) = if (scale - 1.0).abs() > 1e-6 {
        (
            rect[0] * scale,
            rect[1] * scale,
            (rect[0] + rect[2]) * scale,
            (rect[1] + rect[3]) * scale,
        )
    } else {
        (rect[0], rect[1], rect[0] + rect[2], rect[1] + rect[3])
    };
    [
        origin_x as i32 as f32,
        origin_y as i32 as f32,
        (far_x - origin_x) as i32 as f32,
        (far_y - origin_y) as i32 as f32,
    ]
}

/// `UIElement.GetClippingRectangle`'s screen clamp (`UIElement.cs:263-268`)
/// applied to the scaled rect in the source order:
/// `num = (int)(screen_w * scale)`, `num2 = (int)(screen_h * scale)`,
/// `X = clamp(X, 0, num)`, `Y = clamp(Y, 0, num2)`,
/// `W = clamp(W, 0, num - X)`, `H = clamp(H, 0, num2 - Y)`.
/// The current-scissor intersection (`:269-274`) is [`ClipStack::push`]'s
/// `intersect`. `screen == [0.0, 0.0]` (no surface observed yet) leaves the
/// rect unchanged. Pure so the clamp is unit-testable without a GPU.
fn clamp_clip_to_screen(rect: ClipRect, screen: [f32; 2], scale: f32) -> ClipRect {
    if screen[0] <= 0.0 || screen[1] <= 0.0 {
        return rect;
    }
    let num = (screen[0] * scale) as i32 as f32;
    let num2 = (screen[1] * scale) as i32 as f32;
    let x = rect[0].clamp(0.0, num);
    let y = rect[1].clamp(0.0, num2);
    let w = rect[2].clamp(0.0, num - x);
    let h = rect[3].clamp(0.0, num2 - y);
    [x, y, w, h]
}

/// A07-0271 — the `screen_override == None` logical clip screen fed to
/// [`clamp_clip_to_screen`]: the physical surface divided by the same
/// `s = ui_scale * clip_scale` the clip rect is scaled by, so
/// `num = (int)(screen * s)` lands on the physical surface, matching C#'s
/// `(int)(Main.screenWidth * Main.UIScale)` with `screenWidth = original /
/// UIScale` (`UIElement.cs:263-264`, `PlayerInput.cs:2537-2540`). Uses the
/// same `(int)` truncation as `ui_zoom_scaled` (`app/frame/draw.rs`). Pure so
/// the front-end math is unit-testable without a GPU.
fn clip_logical_screen(surface: [f32; 2], scale: f32) -> [f32; 2] {
    let inv = if scale > 0.0 { 1.0 / scale } else { 1.0 };
    [
        (surface[0] * inv) as i32 as f32,
        (surface[1] * inv) as i32 as f32,
    ]
}

/// The number of instances one `draw_ranges` call actually uploads and
/// draws: the full six-range sum in the fused path (`world_half && ui_half`),
/// and only its half's ranges in the split post path (`world_half` = back +
/// world + fx; `ui_half` = map_back + map + ui). `TileBatch.End` flushes only
/// its queued sprites (`TileBatch.cs:538-555`), so a half render must not
/// report parked ranges in [`RenderStats::instances`]. Pure so the accounting
/// is unit-testable without a GPU.
fn drawn_instance_count(counts: [usize; 8], world_half: bool, ui_half: bool) -> usize {
    let [back, world, overlay_map, overlay_ui, fx, map_back, map, ui] = counts;
    let world_count = if world_half {
        back + world + overlay_map + overlay_ui + fx
    } else {
        0
    };
    let ui_count = if ui_half { map_back + map + ui } else { 0 };
    world_count + ui_count
}

/// Decode a virtual (grid) uv rect into `(layer, local uv0, local uv1)` for a
/// `cols x rows` page grid. Pure so the multi-page mapping is unit-testable
/// without a GPU.
///
/// A single-page grid is the **exact identity** (the pre-fix13 uv reaches the
/// texture untouched). For a multi-page grid the local uv is derived from the
/// *pixel* coordinate — `u * virtual_width` recovers the exact packed pixel
/// (the virtual width is a multiple of the page width and, in production, a
/// power of two, so the f32 round-trip is lossless), then the page origin is
/// subtracted and divided back by the page width. Doing the decode in pixel
/// space (not `u * cols - col`) keeps the result texel-exact: the previous
/// form rounded by ~1e-7, which flipped nearest sampling at a handful of
/// pixel-aligned edges (34 px in the fix13 A/B).
fn decode_page_uv(
    uv: [f32; 4],
    grid: (u32, u32),
    atlas_size: (u32, u32),
    page_size: (u32, u32),
) -> (u32, [f32; 2], [f32; 2]) {
    let cols = grid.0.max(1);
    let rows = grid.1.max(1);
    if cols == 1 && rows == 1 {
        return (0, [uv[0], uv[1]], [uv[2], uv[3]]);
    }
    let cf = cols as f32;
    let rf = rows as f32;
    // A packed origin is at least `atlas::PAD` px inside its page, so the
    // floor never lands on a grid boundary by float error.
    let col = ((uv[0].clamp(0.0, 1.0) * cf).floor() as u32).min(cols - 1);
    let row = ((uv[1].clamp(0.0, 1.0) * rf).floor() as u32).min(rows - 1);
    let layer = row * cols + col;
    let aw = atlas_size.0.max(1) as f32;
    let ah = atlas_size.1.max(1) as f32;
    let pw = page_size.0.max(1) as f32;
    let ph = page_size.1.max(1) as f32;
    let origin_x = col as f32 * pw;
    let origin_y = row as f32 * ph;
    let local = |u: f32, v: f32| {
        [
            ((u * aw - origin_x) / pw).clamp(0.0, 1.0),
            ((v * ah - origin_y) / ph).clamp(0.0, 1.0),
        ]
    };
    (layer, local(uv[0], uv[1]), local(uv[2], uv[3]))
}

/// One `pass.draw` per contiguous same-[`BlendMode`] run of a range (S1-G-3):
/// the C# wraps the additive / reverse-subtract batches in
/// `End()`/`Begin(blendState)` pairs (`Main.cs:28143-28182`), which flush the
/// batch in push order; the port's ranges keep push order too, so a run
/// boundary is exactly the C#'s batch boundary. An all-alpha range (every
/// range but the Lightsbane quads today) stays a single draw — the default
/// path is unchanged. Returns the number of draws issued.
fn draw_blend_runs(
    pass: &mut wgpu::RenderPass<'_>,
    pipelines: &[wgpu::RenderPipeline; 3],
    range: &[SpriteInstance],
    start: u32,
) -> u32 {
    let mut draws = 0;
    for_each_blend_run(range, |mode, run_start, run_end| {
        // c32273: an out-of-range blend id falls back to the AlphaBlend
        // pipeline — `SpriteBatch.Begin`'s default state — not to the last
        // pipeline (`Multiply`).
        pass.set_pipeline(
            pipelines
                .get(mode as usize)
                .unwrap_or(&pipelines[BlendMode::AlphaBlend as usize]),
        );
        pass.draw(0..6, (start + run_start)..(start + run_end));
        draws += 1;
    });
    draws
}

/// The contiguous same-blend runs of a range as `(mode, start, end)` index
/// triples — pure so the batch-split contract is unit-testable without a
/// GPU. An all-alpha range yields exactly one run (the pre-S1-G-3 single
/// draw); the Lightsbane sequence alpha…multiply×6, additive×2, alpha…
/// (`Main.cs:28171-28182`) yields one run per C# `Begin` batch.
#[cfg(test)]
fn blend_runs(range: &[SpriteInstance]) -> Vec<(u32, u32, u32)> {
    let mut runs = Vec::new();
    for_each_blend_run(range, |mode, start, end| runs.push((mode, start, end)));
    runs
}

/// Allocation-free walk of the contiguous same-blend runs (`c32274`): the
/// hot paths (`draw_blend_runs`, `reorder_layered`) visit the `(mode, start,
/// end)` boundaries in place instead of collecting a `Vec` per range per
/// frame.
fn for_each_blend_run(range: &[SpriteInstance], mut visit: impl FnMut(u32, u32, u32)) {
    let mut run_start = 0usize;
    while run_start < range.len() {
        let mode = range[run_start].blend;
        let mut run_end = run_start + 1;
        while run_end < range.len() && range[run_end].blend == mode {
            run_end += 1;
        }
        visit(mode, run_start as u32, run_end as u32);
        run_start = run_end;
    }
}

/// Allocation-free (`C1154`) walk of the `world`/`back`/`fx`-range draw runs
/// as `(sampler index, blend mode, start, end)`: contiguous instances sharing
/// the [`MOUNTED_SAMPLER_TAG`] / [`POINT_CLAMP_TAG`] bits and the [`BlendMode`]
/// discriminant. Runs tagged with [`POINT_CLAMP_TAG`] always bind
/// [`AtlasSampler::PointClamp`] (A07-0133 `TileBatch.FlushRenderState`,
/// `TileBatch.cs:199`; A07-0134 `Main.DrawDust`, `Main.cs:39884`);
/// [`MOUNTED_SAMPLER_TAG`] runs take `player_sampler(draw_to_screen, true)`
/// (`MountedSamplerState`, `LegacyPlayerRenderer.cs:264-269`); untagged runs
/// take the camera sampler ([`default_sampler`]). Pure so the split is
/// unit-testable without a GPU.
fn for_each_world_run(
    range: &[SpriteInstance],
    draw_to_screen: bool,
    mut visit: impl FnMut(usize, u32, u32, u32),
) {
    let mut run_start = 0usize;
    while run_start < range.len() {
        let tag = range[run_start].blend & SAMPLER_TAG_MASK;
        let mode = range[run_start].blend & !SAMPLER_TAG_MASK;
        let mut run_end = run_start + 1;
        while run_end < range.len()
            && range[run_end].blend & SAMPLER_TAG_MASK == tag
            && range[run_end].blend & !SAMPLER_TAG_MASK == mode
        {
            run_end += 1;
        }
        let sampler = if tag & POINT_CLAMP_TAG != 0 {
            // A07-0133/A07-0134: TileBatch / DrawDust pin PointClamp even
            // under drawToScreen (LinearClamp only affects DefaultSamplerState).
            AtlasSampler::PointClamp
        } else {
            player_sampler(draw_to_screen, tag & MOUNTED_SAMPLER_TAG != 0)
        };
        visit(sampler.index(), mode, run_start as u32, run_end as u32);
        run_start = run_end;
    }
}

/// Test-only collector over [`for_each_world_run`] (mirrors [`blend_runs`]).
#[cfg(test)]
fn world_draw_runs(range: &[SpriteInstance], draw_to_screen: bool) -> Vec<(usize, u32, u32, u32)> {
    let mut runs = Vec::new();
    for_each_world_run(range, draw_to_screen, |sampler, mode, start, end| {
        runs.push((sampler, mode, start, end));
    });
    runs
}

/// One range draw with its per-run sampler bind group: each
/// [`for_each_world_run`] run sets its [`AtlasSampler`] family (`bind_world`) and
/// its blend pipeline, then draws its instances. An untagged range yields the
/// exact pre-`MOUNTED_SAMPLER_TAG` draws (one bind group, one pipeline per blend
/// run). Shared by the `back`, `world` (A07-0133) and `fx` (A07-0134) ranges.
fn draw_world_runs(
    pass: &mut wgpu::RenderPass<'_>,
    pipelines: &[wgpu::RenderPipeline; 3],
    bind_world: &[wgpu::BindGroup; ATLAS_SAMPLER_COUNT],
    range: &[SpriteInstance],
    start: u32,
    draw_to_screen: bool,
) -> u32 {
    let mut draws = 0;
    for_each_world_run(range, draw_to_screen, |sampler, mode, run_start, run_end| {
        pass.set_bind_group(0, &bind_world[sampler], &[]);
        // c32273: unknown blend id → AlphaBlend (the default batch state).
        pass.set_pipeline(
            pipelines
                .get(mode as usize)
                .unwrap_or(&pipelines[BlendMode::AlphaBlend as usize]),
        );
        pass.draw(0..6, (start + run_start)..(start + run_end));
        draws += 1;
    });
    draws
}

/// S1-G-11: the `TileBatch.End` layered flush applied to one range — each
/// contiguous same-[`BlendMode`] run is stably sorted by the instance's `sort`
/// key, never across a blend-run boundary (the C# flushes each `Begin` blend
/// batch before re-beginning the next, `Main.cs:28143-28182`). A07-0133/
/// A07-0134: the sampler tags in `blend` ([`MOUNTED_SAMPLER_TAG`],
/// [`POINT_CLAMP_TAG`]) are CPU-only draw tags, NOT blend-batch boundaries, so
/// the run split masks them out — a `TileBatch` tile and the A07-0248 outline
/// pushed after the crack pass still sort together into the closed tile pass
/// (and under the cracks' `epoch << 48` key). The flush is inlined here: the
/// leading `windows(2).any` scan skips an already-ascending range (the frozen
/// all-zero default) without allocating or sorting, and the stable key order
/// of `TileBatch.cs:675` (pinned by `crate::batch::sorted_draw_order`) orders
/// a layered run. The run walk is in place (`c32275`/`c32277`: no `Vec` per
/// range per frame).
///
/// AUDIT-5 (C0156/C0157/C0158): the C# sorts only its small `LayerBatch`
/// descriptor array (`Array.Sort(_batches, 0, _batchCount)`,
/// `TileBatch.cs:675`), never the queued sprites. [`reorder_run`] does the
/// same: it stably sorts lightweight `(key, index)` descriptors and applies
/// the permutation to the 156-byte [`SpriteInstance`]s in place with O(N)
/// moves (one cycle walk, no instance-sized scratch, no O(N log N) moves of
/// full instances).
fn reorder_layered(range: &mut [SpriteInstance]) {
    let key = |i: &SpriteInstance| (i.sort[1] as u64) << 32 | i.sort[0] as u64;
    let mode = |i: &SpriteInstance| i.blend & !SAMPLER_TAG_MASK;
    // Fast path: no descending key inside any blend run (an all-zero range
    // included) — nothing to sort, zero allocations.
    if !range
        .windows(2)
        .any(|w| mode(&w[0]) == mode(&w[1]) && key(&w[0]) > key(&w[1]))
    {
        return;
    }
    let mut run_start = 0usize;
    while run_start < range.len() {
        let m = mode(&range[run_start]);
        let mut run_end = run_start + 1;
        while run_end < range.len() && mode(&range[run_end]) == m {
            run_end += 1;
        }
        reorder_run(&mut range[run_start..run_end]);
        run_start = run_end;
    }
}

/// One blend run's stable key order (AUDIT-5/C0156/C0158): sort `(key, index)`
/// pairs stably (equal keys keep push order — the C#'s per-bucket slice chain,
/// `TileBatch.cs:686-715`), then permute the instances in place by following
/// the permutation's cycles. Each instance moves at most once per cycle it
/// belongs to instead of O(log N) times as a 156-byte stable-sort element.
fn reorder_run(run: &mut [SpriteInstance]) {
    let key = |i: &SpriteInstance| (i.sort[1] as u64) << 32 | i.sort[0] as u64;
    if !run.windows(2).any(|w| key(&w[0]) > key(&w[1])) {
        return;
    }
    let mut order: Vec<(u64, u32)> = run
        .iter()
        .enumerate()
        .map(|(i, inst)| (key(inst), i as u32))
        .collect();
    // Stable: equal keys stay in ascending source-index order (push order).
    order.sort_by_key(|&(k, _)| k);
    // `order[j]` names the source instance for destination `j`; the high bit
    // marks entries whose cycle has already been applied.
    const DONE: u32 = 1 << 31;
    let len = order.len();
    for start in 0..len {
        if order[start].1 & DONE != 0 {
            continue;
        }
        if order[start].1 as usize == start {
            order[start].1 |= DONE;
            continue;
        }
        let mut carried = run[start];
        let mut j = start;
        loop {
            let src = (order[j].1 & !DONE) as usize;
            order[j].1 |= DONE;
            if src == start {
                run[j] = carried;
                break;
            }
            run[j] = run[src];
            j = src;
        }
    }
}

/// AUDIT-5 (C0157): whether `draw_ranges` must upload the world range this
/// call — only when it changed since the last upload (`dirty`), this call
/// draws the world half (`world_half`), and the range is non-empty. Pure so
/// the G6 cache-hit contract (an unchanged kept world skips the upload) is
/// unit-testable without a GPU.
fn world_needs_upload(dirty: bool, world_half: bool, world_len: usize) -> bool {
    dirty && world_half && world_len > 0
}

/// `TR_PROBE=x,y`: log every sprite whose rect covers that world point, in draw
/// order, to find which pass paints a stray pixel.
fn probe(pos: [f32; 2], size: [f32; 2], uv: [f32; 4], color: [f32; 4]) {
    static PROBE: std::sync::OnceLock<Option<[f32; 2]>> = std::sync::OnceLock::new();
    let p = PROBE.get_or_init(|| {
        std::env::var("TR_PROBE").ok().and_then(|v| {
            let mut it = v.split(',');
            let x: f32 = it.next()?.parse().ok()?;
            let y: f32 = it.next()?.parse().ok()?;
            Some([x, y])
        })
    });
    if let Some(p) = *p {
        if p[0] >= pos[0] && p[0] < pos[0] + size[0] && p[1] >= pos[1] && p[1] < pos[1] + size[1] {
            eprintln!(
                "PROBE pos {:.1},{:.1} size {:.1}x{:.1} uv {:.4},{:.4}-{:.4},{:.4} color {:.2},{:.2},{:.2},{:.2}",
                pos[0],
                pos[1],
                size[0],
                size[1],
                uv[0],
                uv[1],
                uv[2],
                uv[3],
                color[0],
                color[1],
                color[2],
                color[3]
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// J6-2: the C# `position` is the ORIGIN anchor. At `rot = 0` the top-left
    /// is `position − origin` (e.g. the inferno ring's 400-wide quad centred on
    /// the player: `pos − (200,200)`); at `rot = π/2` the sprite is rotated
    /// about `position`, so its top-left sits a quarter turn away:
    /// `pos − R(π/2)·origin = pos − (−oy, ox)`.
    #[test]
    fn fx_origin_anchor_centres_the_sprite_on_the_csharp_position() {
        let pos = [500.0f32, 400.0];
        let origin = [200.0f32, 200.0];
        assert_eq!(fx_origin_top_left(pos, origin, 0.0), [300.0, 200.0]);
        let quarter = fx_origin_top_left(pos, origin, std::f32::consts::FRAC_PI_2);
        // R(π/2)·(200,200) = (−200, 200) → tl = (700, 200).
        assert!((quarter[0] - 700.0).abs() < 1e-4, "{quarter:?}");
        assert!((quarter[1] - 200.0).abs() < 1e-4, "{quarter:?}");
        // The pre-fix `pos + origin − R·origin` put the top-left AT `pos`
        // (rot 0), i.e. +origin off — the inferno ring's +200*num4*zoom shift.
        assert_eq!(pos[0] + origin[0] - origin[0], 500.0);
        assert_ne!(fx_origin_top_left(pos, origin, 0.0)[0], pos[0]);
    }

    /// fix/player-motion-blur — the sampler-state pin: on the default path
    /// (`!drawToScreen`) the atlas sampler is XNA `PointClamp`
    /// (`Camera.cs:44` → `Main.DefaultSamplerState`, `Main.cs:2984-2994`;
    /// the player batch begins with it, `LegacyPlayerRenderer.cs:264-269`).
    /// The two C# exceptions are `LinearClamp` under `drawToScreen`
    /// (`Main.cs:2988-2992`) and `AnisotropicClamp` for a mounted player
    /// with `fullRotation != 0` (`LegacyPlayerRenderer.MountedSamplerState`,
    /// `LegacyPlayerRenderer.cs:22-32,265-268`); F148 c3444 added the
    /// three-sampler family (`atlas_sampler_descriptor_for`,
    /// `f148_csharp_sampler_selection_and_descriptors`) while keeping this
    /// default pinned. Nearest filtering + whole-pixel screen positions =
    /// pixel-perfect entities; a linear min/mag here would smear every
    /// sprite at fractional positions.
    #[test]
    fn atlas_sampler_is_point_clamp() {
        let d = atlas_sampler_descriptor();
        assert_eq!(d.mag_filter, wgpu::FilterMode::Nearest, "PointClamp mag");
        assert_eq!(d.min_filter, wgpu::FilterMode::Nearest, "PointClamp min");
        assert_eq!(
            d.mipmap_filter,
            wgpu::MipmapFilterMode::Nearest,
            "PointClamp mip"
        );
        assert_eq!(d.address_mode_u, wgpu::AddressMode::ClampToEdge);
        assert_eq!(d.address_mode_v, wgpu::AddressMode::ClampToEdge);
    }

    /// K10-6: `Main.UIScale` maps a logical HUD coordinate to
    /// `logical * UIScale` physical pixels from the top-left origin — the
    /// `SpriteBatch.Begin(..., Main.UIScaleMatrix)` convention. The shader
    /// applies `screen = (world - cam) * zoom + screen * 0.5`; pin the
    /// `ui_scale_globals` values that make it land on `world * S`.
    #[test]
    fn ui_scale_globals_maps_logical_coords_to_physical_top_left() {
        let project = |g: Globals, x: f32, y: f32| {
            (
                (x - g.cam[0]) * g.zoom + g.screen[0] * 0.5,
                (y - g.cam[1]) * g.zoom + g.screen[1] * 0.5,
            )
        };
        let screen = [1920.0, 1080.0];
        let g = ui_scale_globals(screen, 2.0, 0.0, [1.0 / 512.0, 1.0 / 512.0]);
        // Top-left stays put.
        assert_eq!(project(g, 0.0, 0.0), (0.0, 0.0));
        // The logical screen's bottom-right maps to the physical backbuffer.
        assert_eq!(project(g, 960.0, 540.0), (1920.0, 1080.0));
        // A hotbar cell at logical (20, 20) lands at physical (40, 40).
        assert_eq!(project(g, 20.0, 20.0), (40.0, 40.0));
        // Scale 1 (and a non-positive guard) is the identity.
        let one = ui_scale_globals(screen, 1.0, 0.0, [0.0, 0.0]);
        assert_eq!(project(one, 100.0, 200.0), (100.0, 200.0));
        let zero = ui_scale_globals(screen, 0.0, 0.0, [0.0, 0.0]);
        assert_eq!(zero.zoom, 1.0, "a zero scale is guarded back to 1");
    }

    // ---- G6 keep-world clear policy (J9-2 review guard) ----

    /// `begin_frame_keep_world` must clear the per-frame `fx` range (the TE
    /// doll/hat layers live there) and must KEEP `world` (the G6 cached
    /// tile+entity range). This is the mechanism the c2 fix relies on; a
    /// regression that drops `fx` from the keep-world list would make the
    /// doll layers accumulate across cache-hit frames again.
    #[test]
    fn keep_world_clears_fx_and_retains_the_world_range() {
        assert!(KEEP_WORLD_CLEARED.contains(&SpriteRange::Fx), "fx cleared");
        assert!(
            !KEEP_WORLD_CLEARED.contains(&SpriteRange::World),
            "world retained"
        );
        assert!(FRAME_CLEARED.contains(&SpriteRange::World), "full clear");
        // The two lists differ by exactly the world range.
        assert_eq!(FRAME_CLEARED.len(), KEEP_WORLD_CLEARED.len() + 1);
        assert!(FRAME_CLEARED
            .iter()
            .all(|r| *r == SpriteRange::World || KEEP_WORLD_CLEARED.contains(r)));
        assert!(KEEP_WORLD_CLEARED
            .iter()
            .all(|r| FRAME_CLEARED.contains(r)));
    }

    // ---- S1-G-4: the tint's colour-space parity (research/41 D-5) ----

    /// The piecewise sRGB EOTF the GPU applies to an `Rgba8UnormSrgb` view —
    /// the same curve the WGSL helpers implement (`sprite.wgsl`). Kept here
    /// for the CPU parity test; `sprite_wgsl_tint_algebra_matches_the_reference`
    /// pins the actual `sprite.wgsl` text to this curve so the two cannot
    /// drift apart silently (c32278).
    fn srgb_decode(c: f32) -> f32 {
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    }

    /// The EOTF's exact inverse (`IEC 61966-2-1`).
    fn srgb_encode(c: f32) -> f32 {
        if c <= 0.0031308 {
            c * 12.92
        } else {
            1.055 * c.powf(1.0 / 2.4) - 0.055
        }
    }

    /// `encode(decode(b))` returns every stored byte exactly — the contract
    /// the shader's colour algebra relies on (the atlas decodes with this
    /// curve and the swapchain encodes with its inverse).
    #[test]
    fn srgb_eotf_round_trips_every_byte() {
        for b in 0u32..256 {
            let v = b as f32 / 255.0;
            let round = (srgb_encode(srgb_decode(v)) * 255.0).round();
            assert_eq!(round, b as f32, "byte {b} did not round-trip");
        }
    }

    /// The verify criterion: the port's displayed byte must equal the
    /// vanilla's SpriteBatch tint exactly. XNA's formats are plain `Color`
    /// (no sRGB decode), so the vanilla multiplies sRGB bytes in gamma space
    /// and stores the product raw: `display = tex_byte * tint_byte / 255`.
    /// The port's sRGB atlas + sRGB swapchain pair re-derive that product as
    /// `encode(decode(encode(tex) * tint))` — since `encode ∘ decode` is the
    /// identity, the displayed byte lands on the vanilla's without drift.
    /// The pre-S1-G-4 forms (linearising the tint alone, either `pow(2.2)`
    /// or the piecewise decode) solved the wrong equation and drifted.
    #[test]
    fn tint_parity_with_the_csharp_byte_multiply() {
        let mut max_exact = 0u32;
        let mut max_exact_int = 0u32;
        let mut max_pow22 = 0u32;
        let mut max_decode_both = 0u32;
        for tex in 0u32..256 {
            let tex_lin = srgb_decode(tex as f32 / 255.0);
            let tex_srgb = tex as f32 / 255.0;
            for tint in 0u32..256 {
                let tint_srgb = tint as f32 / 255.0;
                // The S1-G-4 fragment: the gamma-space product, linearised once.
                let fragment = srgb_decode(tex_srgb * tint_srgb);
                let exact = (srgb_encode(fragment) * 255.0).round() as i32;
                // The vanilla reference: the SpriteBatch tint reaches the GPU
                // as floats and the non-sRGB backbuffer rounds the store —
                // `round(tex*tint/255)`. The CPU-side `Color * Color`
                // operator instead truncates (`(tex*tint)/255`); the port
                // pins both readings.
                let vanilla_float = (tex_srgb * tint_srgb * 255.0).round() as i32;
                let vanilla_int = (tex * tint) / 255;
                max_exact = max_exact.max((exact - vanilla_float).unsigned_abs());
                max_exact_int = max_exact_int.max((exact - vanilla_int as i32).unsigned_abs());
                // The pre-S1-G-4 forms for contrast.
                let pow22 = (srgb_encode(tex_lin * tint_srgb.powf(2.2)) * 255.0).round() as i32;
                max_pow22 = max_pow22.max((pow22 - vanilla_float).unsigned_abs());
                let both = (srgb_encode(tex_lin * srgb_decode(tint_srgb)) * 255.0).round() as i32;
                max_decode_both = max_decode_both.max((both - vanilla_float).unsigned_abs());
            }
        }
        assert_eq!(max_exact, 0, "the gamma-product form must be exact");
        assert!(
            max_exact_int <= 1,
            "the integer-division reading drifted {max_exact_int} LSB"
        );
        assert!(
            max_pow22 > max_exact,
            "pow(2.2) was no worse than the exact form ({max_pow22})"
        );
        assert!(
            max_decode_both > max_exact,
            "the decode-both form was no worse either ({max_decode_both})"
        );
    }

    /// S1-G-4 drift guard (c32278): the parity/round-trip tests above compute
    /// only with the Rust copies of the curve, so this test reads the ACTUAL
    /// `sprite.wgsl` and pins the two pieces the parity claim rests on — the
    /// `srgb_decode`/`srgb_encode` piecewise formulas and the fragment's
    /// gamma-product tint (`srgb_decode_rgb(srgb_encode_rgb(tex) * tint)`).
    /// A shader edit of the curve constants or the tint algebra fails here
    /// instead of passing silently; `sprite_wgsl_compiles_headless` keeps the
    /// naga-validity half.
    #[test]
    fn sprite_wgsl_tint_algebra_matches_the_reference() {
        let src = include_str!("sprite.wgsl");
        let compact: String = src.chars().filter(|c| !c.is_whitespace()).collect();
        let decode = "fn srgb_decode(c: f32) -> f32 { if (c <= 0.04045) { return c / 12.92; } return pow((c + 0.055) / 1.055, 2.4); }";
        let encode = "fn srgb_encode(c: f32) -> f32 { if (c <= 0.0031308) { return c * 12.92; } return 1.055 * pow(c, 1.0 / 2.4) - 0.055; }";
        let tint = "let baked = srgb_encode_rgb(painted.rgb); let tint = srgb_decode_rgb(baked * max(in.color.rgb, vec3<f32>(0.0)));";
        for (what, snippet) in [
            ("srgb_decode", decode),
            ("srgb_encode", encode),
            ("tint", tint),
        ] {
            let want: String = snippet.chars().filter(|c| !c.is_whitespace()).collect();
            assert!(
                compact.contains(want.as_str()),
                "sprite.wgsl {what} drifted from the reference pin:\n{want}"
            );
        }
    }

    /// `sprite.wgsl` stays naga-valid after the S1-G-4 colour-space edits —
    /// `create_shader_module` panics on invalid WGSL, so a broken shader
    /// fails here instead of at the first frame.
    #[test]
    fn sprite_wgsl_compiles_headless() {
        let Some((device, _queue)) = crate::test_gpu::headless() else {
            return;
        };
        let _ = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("sprite-wgsl-parity-test"),
            source: wgpu::ShaderSource::Wgsl(include_str!("sprite.wgsl").into()),
        });
    }

    #[test]
    fn the_instance_stride_is_a_multiple_of_four() {
        // `draw_ranges` copies each range straight into the instance ring at
        // `range_index * size_of::<SpriteInstance>()` (no per-range staging
        // buffer), so the stride must be 4-byte aligned for `write_buffer` —
        // wgpu's `COPY_BUFFER_ALIGNMENT`. 156 today: 2+2+2+2 floats (32), color
        // (16), rot/paint (8), dye/layer (8), clip (16), blend (4, S1-G-3),
        // corners 4x vec4 (64, J5-11), sort (8, S1-G-11 — CPU-only trailing
        // words, no implicit padding).
        let stride = std::mem::size_of::<SpriteInstance>();
        assert_eq!(
            stride % wgpu::COPY_BUFFER_ALIGNMENT as usize,
            0,
            "stride {stride}"
        );
        // And the vertex layout's `array_stride` is that same stride, so the
        // shader's `Instance` struct and the CPU struct cannot drift apart
        // without this failing first.
        assert_eq!(stride, 156, "the fields documented above add up to 156 bytes");
        // J5-11: the corner array must start immediately after `blend` (offset
        // 84) so the sequential `vertex_attr_array!` offsets line up, and
        // `sort` must stay the trailing 8 bytes (offset 148).
        let corners_off = std::mem::offset_of!(SpriteInstance, corners);
        let sort_off = std::mem::offset_of!(SpriteInstance, sort);
        assert_eq!(corners_off, 84, "corners begin after blend");
        assert_eq!(sort_off, 148, "sort is the trailing word pair");
    }

    /// The multi-page uv decode: a single-page grid is the exact identity
    /// (the pre-fix13 path), and a `cols x rows` grid selects the page from
    /// the rect origin while keeping the local uv fractional — so a sheet
    /// never samples across a page edge and a page's texels are unchanged.
    #[test]
    fn page_uv_decode_is_identity_for_one_page_and_splits_the_grid_otherwise() {
        let uv = [0.25, 0.5, 0.5, 0.75];
        let (layer, uv0, uv1) = decode_page_uv(uv, (1, 1), (16384, 9745), (16384, 9745));
        assert_eq!(layer, 0);
        assert_eq!(uv0, [0.25, 0.5], "single page is the exact identity");
        assert_eq!(uv1, [0.5, 0.75]);

        // 2x2 grid: the second column, first row page is layer 1; a rect
        // wholly inside it decodes to its local quarter coordinates.
        let (layer, uv0, uv1) =
            decode_page_uv([0.51, 0.01, 0.74, 0.24], (2, 2), (16384, 16384), (8192, 8192));
        assert_eq!(layer, 1, "col 1, row 0");
        assert!((uv0[0] - 0.02).abs() < 1e-6 && (uv0[1] - 0.02).abs() < 1e-6);
        assert!((uv1[0] - 0.48).abs() < 1e-6 && (uv1[1] - 0.48).abs() < 1e-6);

        // Bottom-left grid cell: layer = row * cols + col = 2.
        let (layer, uv0, _) =
            decode_page_uv([0.01, 0.51, 0.24, 0.74], (2, 2), (16384, 16384), (8192, 8192));
        assert_eq!(layer, 2);
        assert!((uv0[0] - 0.02).abs() < 1e-6 && (uv0[1] - 0.02).abs() < 1e-6);

        // A 3-wide grid: columns 0,1,2 map to layers 0,1,2 on row 0.
        for col in 0..3u32 {
            let u = (col as f32 + 0.02) / 3.0;
            let v = (col as f32 + 0.24) / 3.0;
            let (layer, uv0, uv1) =
                decode_page_uv([u, 0.02, v, 0.24], (3, 1), (24576, 8192), (8192, 8192));
            assert_eq!(layer, col, "column {col}");
            assert!((uv0[0] - 0.02).abs() < 1e-6);
            assert!((uv1[0] - 0.24).abs() < 1e-6);
        }

        // Exactness: a packed sheet's origin at an integer page pixel must
        // round-trip to the byte-exact local uv (the fix13 34-px regression).
        let page = 8192.0f32;
        for (col, local_x) in [(0u32, 2.0f32), (1, 2.0), (1, 8189.0)] {
            let u = (col as f32 * page + local_x) / (2.0 * page);
            let (_, uv0, _) =
                decode_page_uv([u, 0.01, u, 0.02], (2, 2), (16384, 16384), (8192, 8192));
            assert_eq!(uv0[0] * page, local_x, "col {col} local {local_x} is exact");
        }
    }

    #[test]
    fn the_shader_locations_cover_every_instance_field() {
        // The vertex attributes are the SAME `instance_vertex_attrs()` list
        // `SpriteRenderer::new` passes to the pipeline (c32279: no test-local
        // copy), so a production reorder or format change fails here too.
        // They map 1:1 onto `sprite.wgsl`'s `Instance`, and the scissor rect
        // is `@location(9)` (`clip`).
        let attrs = instance_vertex_attrs();
        let total: u64 = attrs.iter().map(|a| a.format.size()).sum();
        // The attributes now stop at the BR corner (location 14); the trailing
        // S1-G-11 `sort` words are CPU-only — the vertex `array_stride` still
        // spans them, so the GPU skips 8 unread bytes per instance.
        assert_eq!(
            total + 8,
            std::mem::size_of::<SpriteInstance>() as u64,
            "attrs + the CPU-only sort words must span the stride"
        );
        assert_eq!(attrs[9].shader_location, 9);
        assert_eq!(attrs[9].format, wgpu::VertexFormat::Float32x4);
        assert_eq!(attrs[10].shader_location, 10);
        assert_eq!(attrs[10].format, wgpu::VertexFormat::Uint32);
        // J5-11: the four corner slots (TL, TR, BL, BR) are contiguous.
        for (i, loc) in (11u32..=14).enumerate() {
            assert_eq!(attrs[11 + i].shader_location, loc);
            assert_eq!(attrs[11 + i].format, wgpu::VertexFormat::Float32x4);
        }
    }

    /// J5-11 colour geometry: the vertex shader selects the corner matching the
    /// quad vertex (TL/TR/BL/BR), and the flat path (all four equal) returns
    /// that same tint at every corner — the pre-J5-11 single-colour pipeline.
    #[test]
    fn corner_colours_map_to_the_quad_vertices() {
        let tl = [0.1, 0.2, 0.3, 1.0];
        let tr = [0.4, 0.5, 0.6, 1.0];
        let bl = [0.7, 0.8, 0.9, 1.0];
        let br = [1.0, 0.5, 0.0, 1.0];
        let corners = [tl, tr, bl, br];
        assert_eq!(select_corner(corners, [0.0, 0.0]), tl);
        assert_eq!(select_corner(corners, [1.0, 0.0]), tr);
        assert_eq!(select_corner(corners, [0.0, 1.0]), bl);
        assert_eq!(select_corner(corners, [1.0, 1.0]), br);
        // The six vertices `vs_main` indexes (c32249: `TileBatch`'s
        // TL,TR,BR + TL,BR,BL order, diagonal TL-BR): 0/3 -> TL, 1 -> TR,
        // 2/4 -> BR, 5 -> BL.
        let verts = [
            ([0.0, 0.0], tl),
            ([1.0, 0.0], tr),
            ([1.0, 1.0], br),
            ([0.0, 0.0], tl),
            ([1.0, 1.0], br),
            ([0.0, 1.0], bl),
        ];
        for (c, expected) in verts {
            assert_eq!(select_corner(corners, c), expected, "corner {c:?}");
        }
        // The shared diagonal is TL-BR (`TileBatch.cs:411-416`), so the quad
        // centre is the TL/BR average — not the TR/BL average of the old
        // TR-BL split.
        let mid = [(tl[0] + br[0]) * 0.5, (tl[1] + br[1]) * 0.5];
        let old_mid = [(tr[0] + bl[0]) * 0.5, (tr[1] + bl[1]) * 0.5];
        assert_eq!(mid, [(0.1 + 1.0) * 0.5, (0.2 + 0.5) * 0.5]);
        assert_ne!(mid, old_mid);
        // Flat: every corner carries the same tint, so all six vertices agree.
        let flat = [0.25, 0.5, 0.75, 1.0];
        for c in [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]] {
            assert_eq!(select_corner([flat; 4], c), flat);
        }
    }

    // ---- S1-G-3: the blend batches (research/41 D-2, Main.cs:28143-28182) ----

    /// The three blend states are 1:1 with the C# `BlendState` fields: the
    /// default alpha batch keeps its premultiplied factors (unchanged from
    /// pre-S1-G-3), Additive is XNA's stock `(SourceAlpha, One)` Add, and
    /// Multiply is `Main._multiplyBlendState`'s ReverseSubtract with
    /// SourceAlpha/One on both channels (`Main.cs:28150-28158`).
    #[test]
    fn blend_states_match_the_csharp_fields() {
        let alpha = BlendMode::AlphaBlend.blend_state();
        for c in [alpha.color, alpha.alpha] {
            assert_eq!(c.src_factor, wgpu::BlendFactor::One);
            assert_eq!(c.dst_factor, wgpu::BlendFactor::OneMinusSrcAlpha);
            assert_eq!(c.operation, wgpu::BlendOperation::Add);
        }
        let add = BlendMode::Additive.blend_state();
        for c in [add.color, add.alpha] {
            assert_eq!(c.src_factor, wgpu::BlendFactor::SrcAlpha);
            assert_eq!(c.dst_factor, wgpu::BlendFactor::One);
            assert_eq!(c.operation, wgpu::BlendOperation::Add);
        }
        let mul = BlendMode::Multiply.blend_state();
        for c in [mul.color, mul.alpha] {
            assert_eq!(c.src_factor, wgpu::BlendFactor::SrcAlpha);
            assert_eq!(c.dst_factor, wgpu::BlendFactor::One);
            assert_eq!(c.operation, wgpu::BlendOperation::ReverseSubtract);
        }
        // The instance tag is the pipeline index — the discriminants must
        // stay 0/1/2 or `draw_blend_runs` picks the wrong pipeline.
        assert_eq!(BlendMode::AlphaBlend as u32, 0);
        assert_eq!(BlendMode::Additive as u32, 1);
        assert_eq!(BlendMode::Multiply as u32, 2);
    }

    /// The batch-split contract: an all-alpha range stays ONE draw (the
    /// pre-S1-G-3 default path is unchanged); the Lightsbane push sequence —
    /// alpha content, six multiply quads, two additive quads, alpha content
    /// (`Main.cs:28171-28182`) — splits into one run per C# `Begin` batch,
    /// in push order.
    #[test]
    fn blend_runs_split_only_at_batch_boundaries() {
        let inst = |blend: u32| SpriteInstance {
            pos: [0.0; 2],
            size: [0.0; 2],
            uv0: [0.0; 2],
            uv1: [0.0; 2],
            color: [1.0; 4],
            corners: [[1.0; 4]; 4],
            rot: 0.0,
            paint: 0.0,
            dye: 0,
            layer: 0,
            clip: crate::clip::NO_CLIP,
            blend,
            sort: [0, 0],
        };
        let plain: Vec<SpriteInstance> = (0..7).map(|_| inst(0)).collect();
        assert_eq!(blend_runs(&plain), vec![(0, 0, 7)]);
        assert!(blend_runs(&[]).is_empty());
        let mut seq = vec![inst(0), inst(0)];
        seq.extend((0..6).map(|_| inst(BlendMode::Multiply as u32)));
        seq.extend((0..2).map(|_| inst(BlendMode::Additive as u32)));
        seq.push(inst(0));
        assert_eq!(
            blend_runs(&seq),
            vec![(0, 0, 2), (2, 2, 8), (1, 8, 10), (0, 10, 11)]
        );
    }

    // ---- S1-G-11: the layered flush on the ranges (research/41 D-3/D-11) ----

    /// The frozen default: an all-zero-key range is left byte-identical by
    /// the reorder — the pre-S1-G-11 straight-copy upload survives.
    #[test]
    fn unlayered_ranges_stay_byte_identical() {
        let inst = |i: u32| SpriteInstance {
            pos: [i as f32, 0.0],
            size: [0.0; 2],
            uv0: [0.0; 2],
            uv1: [0.0; 2],
            color: [1.0; 4],
            corners: [[1.0; 4]; 4],
            rot: 0.0,
            paint: 0.0,
            dye: 0,
            layer: 0,
            clip: crate::clip::NO_CLIP,
            blend: i % 3, // mixed blend runs — still all sort keys 0
            sort: [0, 0],
        };
        let mut range: Vec<SpriteInstance> = (0..12).map(inst).collect();
        let before = range.clone();
        reorder_layered(&mut range);
        assert_eq!(
            bytemuck::cast_slice::<SpriteInstance, u8>(&range),
            bytemuck::cast_slice::<SpriteInstance, u8>(&before),
            "the frozen default must not move a byte"
        );
    }

    /// The layered flush sorts inside each blend run by `(hi, lo)` key,
    /// stably, and never moves an instance across a blend-run boundary —
    /// the C# flushes each `Begin` blend batch before the next
    /// (`Main.cs:28143-28182`), so a multiply quad can never ride an alpha
    /// batch no matter what its layer says.
    #[test]
    fn layered_flush_sorts_inside_blend_runs_only() {
        let key = |k: u64| [k as u32, (k >> 32) as u32];
        let inst = |id: f32, blend: u32, k: u64| SpriteInstance {
            pos: [id, 0.0],
            size: [0.0; 2],
            uv0: [0.0; 2],
            uv1: [0.0; 2],
            color: [1.0; 4],
            corners: [[1.0; 4]; 4],
            rot: 0.0,
            paint: 0.0,
            dye: 0,
            layer: 0,
            clip: crate::clip::NO_CLIP,
            blend,
            sort: key(k),
        };
        // Run 1 (alpha): keys 0x200_0007, 0x200_0003, 0x300_0007, 0x200_0003
        // — the last two share the low bucket with index 1 (stable order).
        // Run 2 (multiply): key 0x100_0001 sorts BEFORE every alpha key, but
        // must stay in its own run.
        // Run 3 (alpha again): key 0x200_0005 — a separate batch from run 1.
        let mut range = vec![
            inst(0.0, 0, 0x0200_0007),
            inst(1.0, 0, 0x0200_0003),
            inst(2.0, 0, 0x0300_0007),
            inst(3.0, 0, 0x0200_0003),
            inst(4.0, 2, 0x0100_0001),
            inst(5.0, 0, 0x0200_0005),
        ];
        reorder_layered(&mut range);
        let ids: Vec<f32> = range.iter().map(|i| i.pos[0]).collect();
        assert_eq!(ids, vec![1.0, 3.0, 0.0, 2.0, 4.0, 5.0]);
        // The blend tags are untouched — the run boundaries survive.
        let blends: Vec<u32> = range.iter().map(|i| i.blend).collect();
        assert_eq!(blends, vec![0, 0, 0, 0, 2, 0]);
        // The high word dominates (a u64 key above 2^32 still sorts right).
        let mut wide = vec![inst(0.0, 0, 1 << 32), inst(1.0, 0, (1 << 32) - 1)];
        reorder_layered(&mut wide);
        assert_eq!(wide[0].pos[0], 1.0);
        // Re-running the flush on the sorted range is the identity (the
        // G6-kept world range re-uploads every frame).
        let before = range.clone();
        reorder_layered(&mut range);
        assert_eq!(
            bytemuck::cast_slice::<SpriteInstance, u8>(&range),
            bytemuck::cast_slice::<SpriteInstance, u8>(&before)
        );
    }

    /// The GPU blend equations. The **UNORM** arm is the C# parity contract:
    /// the vanilla's backbuffer is a plain non-sRGB `Color` target, so the
    /// fixed-function blend runs on the stored gamma bytes — a known source
    /// over a known destination must land on `dst + src·srcAlpha` (Additive,
    /// `Main.cs:28178`) and `dst − src·srcAlpha` clamped at 0 (Multiply,
    /// `Main.cs:28150-28158`), while the alpha-blend default keeps its
    /// `(One, OneMinusSrcAlpha)` equation.
    ///
    /// The **sRGB** arm is NOT C# parity: the swapchain convention
    /// (`Rgba8UnormSrgb`) decodes dst to linear light, blends the linear
    /// fragment output there and re-encodes on store, so all three modes
    /// carry the deliberate S1-G-4/F479 linear-blend deviation (the C#
    /// gamma-byte blend is only byte-exact on the UNORM arm). This test pins
    /// that deviation explicitly — the sRGB result must differ from the C#
    /// gamma-byte blend by more than 10 LSB — with 1 LSB tolerance only for
    /// the sRGB encode/decode round-trip.
    #[test]
    fn blend_equations_land_on_the_csharp_batches() {
        let Some((device, queue)) = crate::test_gpu::headless() else {
            return;
        };
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("blend-test"),
            source: wgpu::ShaderSource::Wgsl(
                r#"
@vertex fn vs(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    var p = array<vec2<f32>, 3>(vec2<f32>(-1.0, -1.0), vec2<f32>(3.0, -1.0), vec2<f32>(-1.0, 3.0));
    return vec4<f32>(p[vi], 0.0, 1.0);
}
@fragment fn fs() -> @location(0) vec4<f32> {
    return vec4<f32>(0.5, 0.25, 0.75, 0.5);
}
"#
                .into(),
            ),
        });
        // src = (0.5, 0.25, 0.75, 0.5), dst = (0.6, 0.6, 0.6, 1.0).
        let src = [0.5f32, 0.25, 0.75, 0.5];
        let dst = [0.6f32, 0.6, 0.6, 1.0];
        for format in [
            wgpu::TextureFormat::Rgba8UnormSrgb,
            wgpu::TextureFormat::Rgba8Unorm,
        ] {
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: &[],
                immediate_size: 0,
            });
            for mode in [
                BlendMode::AlphaBlend,
                BlendMode::Additive,
                BlendMode::Multiply,
            ] {
                let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("blend-test-pipeline"),
                    layout: Some(&layout),
                    vertex: wgpu::VertexState {
                        module: &shader,
                        entry_point: Some("vs"),
                        buffers: &[],
                        compilation_options: Default::default(),
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &shader,
                        entry_point: Some("fs"),
                        targets: &[Some(wgpu::ColorTargetState {
                            format,
                            blend: Some(mode.blend_state()),
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                        compilation_options: Default::default(),
                    }),
                    primitive: wgpu::PrimitiveState::default(),
                    depth_stencil: None,
                    multisample: wgpu::MultisampleState::default(),
                    multiview_mask: None,
                    cache: None,
                });
                let tex = crate::gpu::offscreen_target_on(&device, format, 4, 4, "blend-test");
                let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
                // The destination as stored bytes: on the sRGB target the
                // clear value is linear (wgpu encodes it on store); on UNORM
                // it is the raw value, like the vanilla's backbuffer.
                let clear = if format == wgpu::TextureFormat::Rgba8UnormSrgb {
                    wgpu::Color {
                        r: srgb_decode(dst[0]) as f64,
                        g: srgb_decode(dst[1]) as f64,
                        b: srgb_decode(dst[2]) as f64,
                        a: dst[3] as f64,
                    }
                } else {
                    wgpu::Color {
                        r: dst[0] as f64,
                        g: dst[1] as f64,
                        b: dst[2] as f64,
                        a: dst[3] as f64,
                    }
                };
                let mut enc =
                    device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
                {
                    let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: None,
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: &view,
                            resolve_target: None,
                            depth_slice: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Clear(clear),
                                store: wgpu::StoreOp::Store,
                            },
                        })],
                        depth_stencil_attachment: None,
                        timestamp_writes: None,
                        occlusion_query_set: None,
                        multiview_mask: None,
                    });
                    pass.set_pipeline(&pipeline);
                    pass.draw(0..3, 0..1);
                }
                queue.submit(Some(enc.finish()));
                let px = crate::test_gpu::read_texture(&device, &queue, &tex, (4, 4), 4);
                // The expected bytes: the blend runs in the target's working
                // space — linear on sRGB (the fragment output IS linear, the
                // stored dst decodes, the result re-encodes), raw on UNORM
                // (the vanilla's own backbuffer convention). The source is
                // the shader's output in both cases — never decoded again.
                let s = src;
                let d = if format == wgpu::TextureFormat::Rgba8UnormSrgb {
                    [
                        srgb_decode(dst[0]),
                        srgb_decode(dst[1]),
                        srgb_decode(dst[2]),
                        dst[3],
                    ]
                } else {
                    dst
                };
                let expect: [f32; 4] = match mode {
                    BlendMode::AlphaBlend => [
                        s[0] + d[0] * (1.0 - s[3]),
                        s[1] + d[1] * (1.0 - s[3]),
                        s[2] + d[2] * (1.0 - s[3]),
                        s[3] + d[3] * (1.0 - s[3]),
                    ],
                    BlendMode::Additive => [
                        d[0] + s[0] * s[3],
                        d[1] + s[1] * s[3],
                        d[2] + s[2] * s[3],
                        (d[3] + s[3] * s[3]).min(1.0),
                    ],
                    BlendMode::Multiply => [
                        (d[0] - s[0] * s[3]).max(0.0),
                        (d[1] - s[1] * s[3]).max(0.0),
                        (d[2] - s[2] * s[3]).max(0.0),
                        (d[3] - s[3] * s[3]).max(0.0),
                    ],
                };
                let mut max_gamma_delta = 0i32;
                for ch in 0..4 {
                    // The fixed-function blend clamps the result to [0, 1].
                    let e = expect[ch].clamp(0.0, 1.0);
                    let want = if format == wgpu::TextureFormat::Rgba8UnormSrgb && ch < 3 {
                        (srgb_encode(e) * 255.0).round() as i32
                    } else {
                        (e * 255.0).round() as i32
                    };
                    let got = px[ch] as i32;
                    assert!(
                        (got - want).abs() <= 1,
                        "{mode:?} on {format:?} channel {ch}: got {got}, want {want}"
                    );
                    if format == wgpu::TextureFormat::Rgba8UnormSrgb && ch < 3 {
                        // The C# gamma-byte expectation on the same stored
                        // colours: the sRGB arm must visibly deviate from it.
                        let gamma = match mode {
                            BlendMode::AlphaBlend => s[ch] + dst[ch] * (1.0 - s[3]),
                            BlendMode::Additive => dst[ch] + s[ch] * s[3],
                            BlendMode::Multiply => (dst[ch] - s[ch] * s[3]).max(0.0),
                        };
                        let gamma_byte = (gamma.clamp(0.0, 1.0) * 255.0).round() as i32;
                        max_gamma_delta = max_gamma_delta.max((got - gamma_byte).abs());
                    }
                }
                if format == wgpu::TextureFormat::Rgba8UnormSrgb {
                    assert!(
                        max_gamma_delta > 10,
                        "{mode:?} on the sRGB target must show the documented linear-blend deviation, delta {max_gamma_delta} LSB"
                    );
                }
            }
        }
    }

    // ---- F479 c3445: the alpha-blend colour-space deviation ----

    /// F479 c3445 — intentional-deviation pin (NOT parity) for partial-alpha
    /// sprites and the Additive/Multiply batches: XNA's targets are plain
    /// `Color` (no sRGB decode), so `SpriteBatch.Begin(..., BlendState.AlphaBlend, ...)`
    /// (`Main.cs:28182`) blends the gamma-encoded bytes (`dst*(1-a) + src*a`);
    /// the port's `Rgba8UnormSrgb` atlas and targets decode src/dst to linear
    /// light, blend with `One, OneMinusSrcAlpha`, and re-encode on store. The
    /// opaque `tex*tint` product is byte-exact (S1-G-4, `tint_parity_*`); a
    /// half-alpha composite (src 200, dst 50, a 0.5) lands on the measured
    /// ~24.9 LSB delta (gamma 125 vs linear ~149.9). The UNORM arm of
    /// `blend_equations_land_on_the_csharp_batches` is the C# parity contract.
    #[test]
    fn f479_alpha_blend_linear_vs_gamma_delta() {
        let a = 0.5f32;
        let src = 200.0f32 / 255.0;
        let dst = 50.0f32 / 255.0;
        // XNA: gamma-space blend of the stored bytes.
        let gamma = (dst * (1.0 - a) + src * a) * 255.0;
        // Port: linear-light blend on the sRGB target, re-encoded on store.
        let linear = srgb_encode(srgb_decode(dst) * (1.0 - a) + srgb_decode(src) * a) * 255.0;
        let delta = (linear - gamma).abs();
        assert!((gamma - 125.0).abs() < 1e-3, "gamma blend is 125");
        assert!(
            (24.5..=25.5).contains(&delta),
            "the measured linear-blend delta is ~24.9 LSB, got {delta}"
        );
    }

    // ---- F479 c3446: TileBatch.End pass boundary + SetLayer guards ----

    /// F479 c3446 — `TileBatch.End` closes a pass (`TileBatch.cs:538-555`,
    /// `:672-725`): the next pass restarts its layer numbering at 0
    /// (`TileDrawing.cs:8053`/`:8062` `SetLayer(0u, 0)`), and its keys must
    /// sort AFTER the finished pass (epoch in bits 48..63), never ahead of it.
    #[test]
    fn f479_tile_batch_end_boundary_keeps_next_pass_after_previous() {
        let key = |k: u64| [k as u32, (k >> 32) as u32];
        let inst = |id: f32, k: u64| SpriteInstance {
            pos: [id, 0.0],
            size: [0.0; 2],
            uv0: [0.0; 2],
            uv1: [0.0; 2],
            color: [1.0; 4],
            corners: [[1.0; 4]; 4],
            rot: 0.0,
            paint: 0.0,
            dye: 0,
            layer: 0,
            clip: crate::clip::NO_CLIP,
            blend: 0,
            sort: key(k),
        };
        let mut tb = TileBatchState::default();
        // Pass 0: layer 3 pushed before layer 2 (needs an in-pass sort).
        tb.set_layer(3, 0);
        let p0_hi = tb.next_key(1);
        tb.set_layer(2, 0);
        let p0_lo = tb.next_key(1);
        // TileBatch.End, then pass 1's layer-0 specials.
        tb.end_batch();
        tb.set_layer(0, 0);
        let p1_a = tb.next_key(2);
        let p1_b = tb.next_key(2);
        assert!(
            p1_a > p0_hi,
            "pass 1 layer-0 key {p1_a:#x} must sort after pass 0 layer-3 key {p0_hi:#x}"
        );
        assert_eq!(p1_a, p1_b, "same layer + texture inside pass 1");
        let mut range = vec![
            inst(0.0, p0_hi),
            inst(1.0, p0_lo),
            inst(2.0, p1_a),
            inst(3.0, p1_b),
        ];
        reorder_layered(&mut range);
        let ids: Vec<f32> = range.iter().map(|i| i.pos[0]).collect();
        assert_eq!(ids, vec![1.0, 0.0, 2.0, 3.0]);
        // A texture change in pass 1 auto-increments its layer but stays in
        // epoch 1; after the next End an unlayered push also lands past pass 0.
        assert!(tb.next_key(0) > p0_hi);
        tb.end_batch();
        let unlayered = tb.next_key(0);
        assert!(unlayered > p1_a);
    }

    /// c32157 — the sort key's texture field is the pass-local first-use
    /// ordinal (`TileBatch.cs:513-521`), not the sheet's stable id: the sheet
    /// used first gets ordinal 0 even when its stable id is larger.
    #[test]
    fn c32157_texture_ids_are_first_use_ordinals_within_the_pass() {
        let mut tb = TileBatchState::default();
        tb.set_layer(2, 0);
        let first = tb.next_key(900);
        tb.set_layer(2, 0);
        let second = tb.next_key(5);
        tb.set_layer(2, 0);
        let first_again = tb.next_key(900);
        assert_eq!(first, 0x0200_0000);
        assert_eq!(second, 0x0200_0001);
        assert_eq!(first_again, 0x0200_0000);
        // End()/FlushLayered resets the ordinal map for the next pass.
        tb.end_batch();
        tb.set_layer(2, 0);
        assert_eq!(tb.next_key(5), (1u64 << 48) | 0x0200_0000);
    }

    /// F479 c3446 — `SetLayer` (`TileBatch.cs:237-240`) rejects
    /// `layer >= 2^24` at runtime (C# `ArgumentOutOfRangeException`).
    #[test]
    #[should_panic(expected = "Max Layer Exceeded")]
    fn f479_set_tile_layer_rejects_layer_at_2_pow_24() {
        let mut tb = TileBatchState::default();
        tb.set_layer(1 << 24, 0);
    }

    /// F479 c3446 — `SetLayerStack` (`TileBatch.cs:246-250`) rejects arming
    /// the first layer after sprites were already queued in the pass.
    #[test]
    #[should_panic(expected = "Sprites have already been added before setting the first layer")]
    fn f479_set_tile_layer_rejects_first_layer_after_queued_sprites() {
        let mut tb = TileBatchState::default();
        let _ = tb.next_key(0);
        tb.set_layer(0, 0);
    }

    /// F479 c3446 — `TileBatch.End` clears the queued count (`:718`), so the
    /// next pass may arm its first layer, now in epoch 1.
    #[test]
    fn f479_set_tile_layer_allowed_after_end_clears_queue() {
        let mut tb = TileBatchState::default();
        let _ = tb.next_key(0);
        tb.end_batch();
        tb.set_layer(0, 0);
        assert_eq!(tb.next_key(0), 1u64 << 48);
    }

    /// A07-0248 — the outline key rides the tile-batch pass that just closed
    /// (`epoch - 1`) on the cell's own batch layer (`TileDrawing.cs:885-896`,
    /// `:1427`), strictly below the `epoch << 48` entity tail; epoch 0 keeps
    /// key 0; the reserved stack tag marks it for the cached-frame strip.
    #[test]
    fn a07_0248_between_tiles_key_uses_the_cell_layer_of_the_closed_pass() {
        use crate::batch::{
            layer_stack, sort_key, LAYER_BEHIND_TILES, LAYER_OVER_TILES, LAYER_TILES,
        };
        // The fused `All` walk closes walls (0), non-solid (1) and solid (2)
        // passes, so the outline lands in epoch 2 (the solid-tile pass).
        let epoch = 3u16;
        let solid = ((epoch as u64) - 1) << 48;
        let behind = between_tiles_key(epoch, LAYER_BEHIND_TILES);
        let tiles = between_tiles_key(epoch, LAYER_TILES);
        let over = between_tiles_key(epoch, LAYER_OVER_TILES);
        assert_eq!(behind, (2u64 << 48) | 0x01FE_0000);
        assert_eq!(tiles, (2u64 << 48) | 0x02FE_0000);
        assert_eq!(over, (2u64 << 48) | 0x03FE_0000);
        assert_eq!(between_tiles_key(0, LAYER_TILES), 0, "no tile pass -> key 0");
        assert!(over < ((epoch as u64) << 48), "always under the entity tail");
        // Order against solid-pass tile sprites: the BehindTiles outline sits
        // behind layer-2 tiles, the Tiles outline above the layer-2 tile
        // sprites (stack 0xFE) but under layer 3, the OverTiles outline above
        // layer-3 tiles — all still under the epoch's entities.
        let tile_l2 = solid | sort_key(layer_stack(LAYER_TILES, 0), 7);
        let tile_l3 = solid | sort_key(layer_stack(LAYER_OVER_TILES, 0), 7);
        assert!(behind < tile_l2);
        assert!(tile_l2 < tiles && tiles < tile_l3);
        assert!(tile_l3 < over && over < ((epoch as u64) << 48));
        // The strip predicate (clear_world_between_tiles_and_entities) only
        // matches the reserved outline stack byte.
        let sort = |k: u64| [k as u32, (k >> 32) as u32];
        for k in [behind, tiles, over] {
            assert!(is_between_tiles_key(sort(k)), "outline {k:#x} is stripped");
        }
        for k in [
            0u64,
            solid | sort_key(layer_stack(LAYER_TILES, 0), 7),
            solid | sort_key(layer_stack(LAYER_TILES, 1), 7),
            (epoch as u64) << 48,
        ] {
            assert!(
                !is_between_tiles_key(sort(k)),
                "real push {k:#x} is never stripped"
            );
        }
    }

    /// c32246 — the reverse sheet lookup normalises a flipped uv to the
    /// rect's low corner: a horizontally flipped full-sheet quad swaps
    /// `uv[0]`↔`uv[2]`, so the old `[uv[0], uv[1]]` landed on the exclusive
    /// high edge (`rect[2]`) and missed to id 0.
    #[test]
    fn w4_c32246_flipped_uv_lookup_keeps_the_sheet_id() {
        let rect = [0.25f32, 0.5, 0.5, 0.75];
        let atlas = (8192u32, 8192u32);
        let flipped = [rect[2], rect[1], rect[0], rect[3]];
        let origin = SpriteRenderer::uv_lookup_origin(flipped);
        assert_eq!(origin, [rect[0], rect[1]]);
        assert_eq!(
            crate::batch::sheet_at([(7u32, &rect)], origin, atlas).map(|(id, _)| id),
            Some(7)
        );
        // The unflipped quad is unchanged.
        assert_eq!(SpriteRenderer::uv_lookup_origin(rect), [rect[0], rect[1]]);
    }

    /// c32240-c32244 — the map texture guard: a Large world (8400x2400)
    /// fits a 16384-limit adapter but not an 8192-limit one.
    #[test]
    fn w4_c32240_map_texture_fits_respects_device_limit() {
        assert!(SpriteRenderer::map_texture_fits(8400, 2400, 16384));
        assert!(!SpriteRenderer::map_texture_fits(8400, 2400, 8192));
        assert!(SpriteRenderer::map_texture_fits(4200, 1200, 8192));
    }

    // ---- F148 c3444: C# sampler exceptions (drawToScreen / mounted) ----

    /// F148 c3444 — the C# sampler state machine: `Main.DefaultSamplerState`
    /// (`Main.cs:2984-2994`) is `LinearClamp` under `drawToScreen` and
    /// `PointClamp` otherwise; `LegacyPlayerRenderer.MountedSamplerState`
    /// (`LegacyPlayerRenderer.cs:22-32`) is `AnisotropicClamp` when
    /// `!drawToScreen` and `LinearClamp` under `drawToScreen`;
    /// `DrawPlayerFull` (`LegacyPlayerRenderer.cs:264-269`) selects the
    /// mounted state only for a mounted player with `fullRotation != 0`.
    /// The three descriptor variants carry the matching filter state.
    #[test]
    fn f148_csharp_sampler_selection_and_descriptors() {
        use AtlasSampler::*;
        assert_eq!(default_sampler(false), PointClamp);
        assert_eq!(default_sampler(true), LinearClamp);
        assert_eq!(mounted_sampler(false), AnisotropicClamp);
        assert_eq!(mounted_sampler(true), LinearClamp);
        assert_eq!(player_sampler(false, false), PointClamp);
        assert_eq!(player_sampler(true, false), LinearClamp);
        assert_eq!(player_sampler(false, true), AnisotropicClamp);
        assert_eq!(player_sampler(true, true), LinearClamp);
        // c32230-c32232: the scaled `ui` range takes the UIElement sampler,
        // not the PointClamp default (`UIElement.cs:213-240`); A07-0272: the
        // style-2 `overlay_ui` range takes LinearClamp (`Main.cs:57131`).
        assert_eq!(ui_sampler(), AnisotropicClamp);
        assert_eq!(overlay_ui_sampler(), LinearClamp);
        assert_eq!(PointClamp.index(), 0);
        assert_eq!(LinearClamp.index(), 1);
        assert_eq!(AnisotropicClamp.index(), 2);
        assert_eq!(ATLAS_SAMPLER_COUNT, 3);

        let lin = atlas_sampler_descriptor_for(LinearClamp);
        assert_eq!(lin.mag_filter, wgpu::FilterMode::Linear);
        assert_eq!(lin.min_filter, wgpu::FilterMode::Linear);
        assert_eq!(lin.address_mode_u, wgpu::AddressMode::ClampToEdge);
        assert_eq!(lin.address_mode_v, wgpu::AddressMode::ClampToEdge);
        assert_eq!(lin.anisotropy_clamp, 1, "LinearClamp is not anisotropic");

        let aniso = atlas_sampler_descriptor_for(AnisotropicClamp);
        assert_eq!(aniso.mag_filter, wgpu::FilterMode::Linear);
        assert_eq!(aniso.min_filter, wgpu::FilterMode::Linear);
        assert_eq!(
            aniso.mipmap_filter,
            wgpu::MipmapFilterMode::Linear,
            "wgpu requires linear mip for anisotropy > 1"
        );
        assert_eq!(aniso.address_mode_u, wgpu::AddressMode::ClampToEdge);
        assert_eq!(aniso.address_mode_v, wgpu::AddressMode::ClampToEdge);
        assert_eq!(aniso.anisotropy_clamp, 4, "XNA MaxAnisotropy default");

        let pt = atlas_sampler_descriptor_for(PointClamp);
        assert_eq!(pt.mag_filter, wgpu::FilterMode::Nearest);
        assert_eq!(pt.min_filter, wgpu::FilterMode::Nearest);
        assert_eq!(pt.anisotropy_clamp, 1);
    }

    /// A07-0272 — `Main.DrawMap`'s style-2 overlay icons draw with
    /// `SamplerState.LinearClamp` (`Main.cs:57131`, `:57160`, `:57170`), while
    /// the HUD `ui` range keeps the `UIElement` `AnisotropicClamp` sampler.
    #[test]
    fn a07_0272_overlay_ui_sampler_is_linear_clamp() {
        use AtlasSampler::*;
        assert_eq!(overlay_ui_sampler(), LinearClamp);
        assert_eq!(overlay_ui_sampler().index(), 1);
        assert_eq!(ui_sampler(), AnisotropicClamp);
        let lin = atlas_sampler_descriptor_for(overlay_ui_sampler());
        assert_eq!(lin.mag_filter, wgpu::FilterMode::Linear);
        assert_eq!(lin.min_filter, wgpu::FilterMode::Linear);
        assert_eq!(lin.anisotropy_clamp, 1);
    }

    /// c32222-c32226 — the `world` range splits on [`MOUNTED_SAMPLER_TAG`]:
    /// tagged pushes (a mounted player with `fullRotation != 0`,
    /// `LegacyPlayerRenderer.cs:264-269`) draw through
    /// `player_sampler(draw_to_screen, true)` (`AnisotropicClamp` under
    /// `!drawToScreen`, `LinearClamp` under `drawToScreen`) while untagged
    /// sprites keep `default_sampler`, and the blend mode still rides the low
    /// bits of `blend`.
    #[test]
    fn w4_mounted_player_tag_selects_mounted_sampler_runs() {
        let inst = |blend: u32| SpriteInstance {
            pos: [0.0; 2],
            size: [0.0; 2],
            uv0: [0.0; 2],
            uv1: [0.0; 2],
            color: [1.0; 4],
            corners: [[1.0; 4]; 4],
            rot: 0.0,
            paint: 0.0,
            dye: 0,
            layer: 0,
            clip: crate::clip::NO_CLIP,
            blend,
            sort: [0, 0],
        };
        let add = BlendMode::Additive as u32;
        let range = [
            inst(0),
            inst(MOUNTED_SAMPLER_TAG),
            inst(MOUNTED_SAMPLER_TAG | add),
            inst(add),
        ];
        let runs = world_draw_runs(&range, false);
        assert_eq!(
            runs,
            vec![
                (AtlasSampler::PointClamp.index(), 0, 0, 1),
                (AtlasSampler::AnisotropicClamp.index(), 0, 1, 2),
                (AtlasSampler::AnisotropicClamp.index(), add, 2, 3),
                (AtlasSampler::PointClamp.index(), add, 3, 4),
            ]
        );
        // Under `drawToScreen` both the camera sampler and `MountedSamplerState`
        // are `LinearClamp`: every run uses the same bind group.
        for (sampler, _, _, _) in world_draw_runs(&range, true) {
            assert_eq!(sampler, AtlasSampler::LinearClamp.index());
        }
    }

    /// A07-0133 — `TileBatch.FlushRenderState` pins
    /// `SamplerStates[0] = SamplerState.PointClamp` (`TileBatch.cs:194-201`), so
    /// every `tileBatch` draw carries [`POINT_CLAMP_TAG`] and keeps
    /// `PointClamp` under `drawToScreen` (tiles/walls/liquids/underground
    /// backdrop), while untagged spriteBatch draws (entities, sky/surface
    /// backdrop) and mounted players keep `default_sampler` / `player_sampler`.
    #[test]
    fn a07_0133_tile_batch_runs_stay_point_clamp_under_draw_to_screen() {
        let inst = |blend: u32| SpriteInstance {
            pos: [0.0; 2],
            size: [0.0; 2],
            uv0: [0.0; 2],
            uv1: [0.0; 2],
            color: [1.0; 4],
            corners: [[1.0; 4]; 4],
            rot: 0.0,
            paint: 0.0,
            dye: 0,
            layer: 0,
            clip: crate::clip::NO_CLIP,
            blend,
            sort: [0, 0],
        };
        let mul = BlendMode::Multiply as u32;
        // `back` range: sky/surface layer (untagged) then the underground
        // backdrop (`DrawBackground` runs on `tileBatch`, tagged).
        let back = [inst(0), inst(POINT_CLAMP_TAG)];
        assert_eq!(
            world_draw_runs(&back, true),
            vec![
                (AtlasSampler::LinearClamp.index(), 0, 0, 1),
                (AtlasSampler::PointClamp.index(), 0, 1, 2),
            ]
        );
        for (sampler, _, _, _) in world_draw_runs(&back, false) {
            assert_eq!(sampler, AtlasSampler::PointClamp.index());
        }
        // `world` range: tile-batch runs (tagged), an untagged entity and a
        // mounted rotating player.
        let world = [
            inst(POINT_CLAMP_TAG),
            inst(POINT_CLAMP_TAG | mul),
            inst(0),
            inst(MOUNTED_SAMPLER_TAG),
        ];
        assert_eq!(
            world_draw_runs(&world, true),
            vec![
                (AtlasSampler::PointClamp.index(), 0, 0, 1),
                (AtlasSampler::PointClamp.index(), mul, 1, 2),
                (AtlasSampler::LinearClamp.index(), 0, 2, 3),
                (AtlasSampler::LinearClamp.index(), 0, 3, 4),
            ]
        );
        // The tag sits above the blend-mode discriminant and never overlaps
        // the mounted-player tag.
        assert_eq!(POINT_CLAMP_TAG & MOUNTED_SAMPLER_TAG, 0);
        assert!(POINT_CLAMP_TAG > BlendMode::Multiply as u32);
        // Wiring: the underground backdrop helpers push through the tagged
        // twins (the sky/surface `push_screen` helpers stay untagged).
        let bg = include_str!("../../tr-app/src/render/bg.rs").replace("\r\n", "\n");
        let cave = &bg[bg.find("fn push_cave_span(").unwrap()..];
        let cave = &cave[..cave.find("fn ug_old_sheet_tint(").unwrap()];
        assert_eq!(cave.matches("push_back_sprite_point_clamp(").count(), 2);
        assert!(!cave.contains("r.push_back_sprite("), "no untagged cave span push");
        let old = &bg[bg.find("fn old_push_corners(").unwrap()..];
        assert!(old.contains("push_back_sprite_corners_point_clamp("));
        let screen = &bg[bg.find("pub(crate) fn push_screen(").unwrap()..];
        assert!(screen.contains("r.push_back_sprite([wx, wy]"));
    }

    /// A07-0134 — `Main.DrawDust` begins its spriteBatch with
    /// `SamplerState.PointClamp` (`Main.cs:39884`, `:39905`, `:39909`). Dust
    /// quads pinned with [`SpriteRenderer::pin_fx_point_clamp`] carry
    /// [`POINT_CLAMP_TAG`] and split out of the fx range into PointClamp runs
    /// under `drawToScreen`, while rain/gore/smart-cursor fx keep
    /// `default_sampler`.
    #[test]
    fn a07_0134_fx_dust_runs_stay_point_clamp_under_draw_to_screen() {
        let inst = |blend: u32| SpriteInstance {
            pos: [0.0; 2],
            size: [0.0; 2],
            uv0: [0.0; 2],
            uv1: [0.0; 2],
            color: [1.0; 4],
            corners: [[1.0; 4]; 4],
            rot: 0.0,
            paint: 0.0,
            dye: 0,
            layer: 0,
            clip: crate::clip::NO_CLIP,
            blend,
            sort: [0, 0],
        };
        // fx order: rain drops (untagged), dust block (tagged), gore (untagged).
        let fx = [
            inst(0),
            inst(0),
            inst(POINT_CLAMP_TAG),
            inst(POINT_CLAMP_TAG),
            inst(0),
        ];
        assert_eq!(
            world_draw_runs(&fx, true),
            vec![
                (AtlasSampler::LinearClamp.index(), 0, 0, 2),
                (AtlasSampler::PointClamp.index(), 0, 2, 4),
                (AtlasSampler::LinearClamp.index(), 0, 4, 5),
            ]
        );
        for (sampler, _, _, _) in world_draw_runs(&fx, false) {
            assert_eq!(sampler, AtlasSampler::PointClamp.index());
        }
        // Wiring: the live frame's DrawDust slot walk + sparkle lane and the
        // capture dust passes pin the tag around exactly the dust pushes.
        let draw = include_str!("../../tr-app/src/app/frame/draw.rs").replace("\r\n", "\n");
        let from = draw
            .find("let fx_dust_from = renderer.fx_len();")
            .expect("live dust fx_len snapshot");
        let pin = from
            + draw[from..]
                .find("renderer.pin_fx_point_clamp(fx_dust_from);")
                .expect("live dust pin");
        let sparkles = from + draw[from..].find("rain.draw_sparkles(").expect("sparkles");
        assert!(from < sparkles && sparkles < pin, "pin covers loop and sparkles");
        let cap = include_str!("../../tr-app/src/app/capture_entities.rs").replace("\r\n", "\n");
        let from = cap
            .find("let fx_dust_from = renderer.fx_len();")
            .expect("capture fx_len snapshot");
        let sand = from + cap[from..].find("crate::sand::draw(").expect("sand");
        let dust = from + cap[from..].find("crate::dust_draw::draw(").expect("dust_draw");
        let pin = from
            + cap[from..]
                .find("renderer.pin_fx_point_clamp(fx_dust_from);")
                .expect("capture dust pin");
        assert!(from < sand && sand < dust && dust < pin, "capture pin brackets dust");
    }

    /// A07-0131 — the linear-light blend on the sRGB targets is the documented
    /// S1-G-4/F479 deviation (`docs/ANALYSIS.md` "Deviations kept"; pinned by
    /// `f479_alpha_blend_linear_vs_gamma_delta`): no code change is owed short
    /// of a global render-format refactor, and the record must stay honest.
    #[test]
    fn a07_0131_linear_blend_deviation_stays_documented() {
        let doc = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../docs/ANALYSIS.md"
        ))
        .expect("docs/ANALYSIS.md is readable");
        assert!(doc.contains("deliberate F479/S1-G-4 linear-blend deviation"));
        assert!(doc.contains("f479_alpha_blend_linear_vs_gamma_delta"));
        let src = include_str!("sprite.rs");
        assert!(src.contains("S1-G-4 deviation (F479 c3445)"));
        assert!(src.contains("fn f479_alpha_blend_linear_vs_gamma_delta"));
    }

    /// A07-0270 — already fixed by A07-0248: the smart-cursor outline no longer
    /// takes the fixed `(epoch << 48) - 1` key above every tile pass; it rides
    /// the closed tile-batch pass (`epoch - 1`) on the cell's own layer
    /// (`TileDrawing.cs:885-896`, `:1422-1428`) with the reserved stack tag,
    /// so it sorts above the layer's stack-0/1 sprites, under the next layer
    /// (`Layer_OverTiles`), under later passes and under the entity tail.
    #[test]
    fn a07_0270_outline_key_rides_the_cell_layer_in_the_closed_pass() {
        use crate::batch::{layer_stack, sort_key, LAYER_OVER_TILES, LAYER_TILES};
        let epoch = 3u16;
        let key = between_tiles_key(epoch, LAYER_TILES);
        let old_fixed = ((epoch as u64) << 48) - 1;
        assert_ne!(key, old_fixed, "not the fixed pre-tile-passes key");
        assert_eq!(
            key,
            (2u64 << 48) | sort_key(layer_stack(LAYER_TILES, BETWEEN_TILES_STACK), 0)
        );
        let pass = 2u64 << 48;
        let l2_stack1 = pass | sort_key(layer_stack(LAYER_TILES, 1), 7);
        let l3_stack0 = pass | sort_key(layer_stack(LAYER_OVER_TILES, 0), 0);
        assert!(l2_stack1 < key && key < l3_stack0);
        assert!(key < ((epoch as u64) << 48), "under the epoch's entity tail");
        // A07-0133: the sampler tag is not a blend-batch boundary — a tile,
        // an untagged crack push (epoch << 48, after the tile pass) and the
        // tagged outline still sort as one run, putting the outline back into
        // the closed tile pass UNDER the cracks and entities.
        let inst = |blend: u32, k: u64| SpriteInstance {
            pos: [0.0; 2],
            size: [0.0; 2],
            uv0: [0.0; 2],
            uv1: [0.0; 2],
            color: [1.0; 4],
            corners: [[1.0; 4]; 4],
            rot: 0.0,
            paint: 0.0,
            dye: 0,
            layer: 0,
            clip: crate::clip::NO_CLIP,
            blend,
            sort: [k as u32, (k >> 32) as u32],
        };
        let tile = pass | sort_key(layer_stack(LAYER_TILES, 0), 5);
        let crack = (epoch as u64) << 48;
        let mut range = vec![
            inst(POINT_CLAMP_TAG, tile),
            inst(0, crack),
            inst(POINT_CLAMP_TAG, key),
        ];
        reorder_layered(&mut range);
        assert_eq!(
            range.iter().map(|i| i.blend).collect::<Vec<_>>(),
            vec![POINT_CLAMP_TAG, POINT_CLAMP_TAG, 0],
            "outline joins the tile run ahead of the untagged crack push"
        );
        assert_eq!(range[1].sort, [key as u32, (key >> 32) as u32]);
        assert_eq!(
            world_draw_runs(&range, true),
            vec![
                (AtlasSampler::PointClamp.index(), 0, 0, 2),
                (AtlasSampler::LinearClamp.index(), 0, 2, 3),
            ]
        );
        let outlines =
            include_str!("../../tr-app/src/render/tile_outlines.rs").replace("\r\n", "\n");
        assert!(outlines.contains("r.push_sprite_between_tiles_and_entities("));
        assert!(outlines.contains("single_tile_layer("));
    }

    // ---- F148 c3447: GetClippingRectangle truncates the difference ----

    /// F148 c3447 — `UIElement.GetClippingRectangle` builds the rectangle as
    /// `new Rectangle((int)vector.X, (int)vector.Y, (int)(position.X -
    /// vector.X), (int)(position.Y - vector.Y))` (`UIElement.cs:256-262`):
    /// the width/height are one truncation of the scaled difference, not
    /// `trunc(far) - trunc(origin)`. The audit example X=10.5, W=9.5, s=1.5:
    /// C# left = 15, width = `(int)(30.0 - 15.75)` = 14 (right = 29); the
    /// old two-truncation form gave right = 30, width = 15.
    #[test]
    fn f148_scale_rect_truncates_the_float_difference() {
        let r = scaled_clip_rect([10.5, 10.5, 9.5, 9.5], 1.5);
        assert_eq!(r, [15.0, 15.0, 14.0, 14.0]);
        // The old two-truncation form's 1-px drift:
        let scaled = [10.5f32 * 1.5, 10.5 * 1.5, 9.5 * 1.5, 9.5 * 1.5];
        let old_w = ((scaled[0] + scaled[2]) as i32 as f32) - (scaled[0] as i32 as f32);
        assert_eq!(old_w, 15.0, "two truncations drift on the far edge");
        // Identity scale is the logical rect.
        assert_eq!(
            scaled_clip_rect([10.0, 20.0, 30.0, 40.0], 1.0),
            [10.0, 20.0, 30.0, 40.0]
        );
        // Fractional origin at scale 1 still truncates origin and difference.
        assert_eq!(
            scaled_clip_rect([10.5, 0.5, 9.5, 5.25], 1.0),
            [10.0, 0.0, 9.0, 5.0]
        );
        // UI scale 2 stays exact (difference truncated once).
        assert_eq!(
            scaled_clip_rect([10.25, 3.0, 9.5, 5.0], 2.0),
            [20.0, 6.0, 19.0, 10.0]
        );
    }

    /// c32271/c32272 — `UIElement.cs:263-268`: after the scaled truncation,
    /// X/Y clamp into `[0, num]`/`[0, num2]` and W/H into `[0, num - X]` /
    /// `[0, num2 - Y]` with `num = (int)(screen_w * scale)`. The audit case:
    /// `[-10, 0, 50, 20]` at scale 1 is shifted to `[0, 0, 50, 20]` (C# keeps
    /// the 50 width), not cropped to `[0, 0, 40, 20]`; an over-screen rect is
    /// cut at the far edge; scale 2 doubles the bound; a zero screen (no
    /// surface observed) leaves the rect untouched.
    #[test]
    fn c32271_clip_rect_clamps_to_the_scaled_screen() {
        let screen = [1920.0, 1080.0];
        let scaled = scaled_clip_rect([-10.0, 0.0, 50.0, 20.0], 1.0);
        assert_eq!(scaled, [-10.0, 0.0, 50.0, 20.0]);
        assert_eq!(
            clamp_clip_to_screen(scaled, screen, 1.0),
            [0.0, 0.0, 50.0, 20.0]
        );
        // Negative on both axes keeps both sizes.
        assert_eq!(
            clamp_clip_to_screen([-5.0, -7.0, 30.0, 40.0], screen, 1.0),
            [0.0, 0.0, 30.0, 40.0]
        );
        // Over the right/bottom edge is cut at the screen bound.
        assert_eq!(
            clamp_clip_to_screen([1900.0, 1070.0, 50.0, 20.0], screen, 1.0),
            [1900.0, 1070.0, 20.0, 10.0]
        );
        // Entirely off-screen collapses to zero.
        assert_eq!(
            clamp_clip_to_screen([2000.0, 1100.0, 10.0, 10.0], screen, 1.0),
            [1920.0, 1080.0, 0.0, 0.0]
        );
        // Scale 2: num = (int)(1920 * 2) = 3840.
        assert_eq!(
            clamp_clip_to_screen([3800.0, 0.0, 100.0, 10.0], screen, 2.0),
            [3800.0, 0.0, 40.0, 10.0]
        );
        // No surface observed yet: unchanged.
        assert_eq!(
            clamp_clip_to_screen([-10.0, 0.0, 50.0, 20.0], [0.0, 0.0], 1.0),
            [-10.0, 0.0, 50.0, 20.0]
        );
    }

    /// A07-0271 — `UIElement.cs:263-264`: the clip bound is
    /// `(int)(Main.screenWidth * Main.UIScale)` with `screenWidth =
    /// physical/UIScale`, so the bound is the physical surface. On the
    /// front-end path (`ui_scale = 1.0`, `clip_scale = 1.5`, physical
    /// 1920x1080) the old `screen = surface / ui_scale` gave
    /// `num = 1920 * 1.5 = 2880`; the logical screen must divide by
    /// `s = ui_scale * clip_scale` (`1280x720`), so `num = 1920x1080`.
    #[test]
    fn a07_0271_front_clip_bound_is_physical_not_double_scaled() {
        let s = 1.0f32 * 1.5;
        let logical = clip_logical_screen([1920.0, 1080.0], s);
        assert_eq!(logical, [1280.0, 720.0]);
        let scaled = scaled_clip_rect([0.0, 0.0, 1280.0, 720.0], s);
        assert_eq!(scaled, [0.0, 0.0, 1920.0, 1080.0]);
        // Overflow at the right/bottom edge is cut at 1920x1080, not 2880x1620.
        assert_eq!(
            clamp_clip_to_screen([1900.0, 1070.0, 50.0, 20.0], logical, s),
            [1900.0, 1070.0, 20.0, 10.0]
        );
        // HUD grid unchanged: physical / UIScale * UIScale = physical.
        let hud = clip_logical_screen([1920.0, 1080.0], 1.25);
        assert_eq!(hud, [1536.0, 864.0]);
        assert_eq!(
            clamp_clip_to_screen([1900.0, 1070.0, 50.0, 20.0], hud, 1.25),
            [1900.0, 1070.0, 20.0, 10.0]
        );
    }

    // ---- F148 c3448: RenderStats counts only the drawn half ----

    /// F148 c3448 — `TileBatch.End` flushes only the queued sprites
    /// (`TileBatch.cs:538-555`); a split post half uploads and draws only its
    /// ranges, so `stats.instances` must not include the parked half.
    #[test]
    fn f148_instances_count_only_the_drawn_half() {
        let counts = [3, 5, 2, 1, 4, 6, 7, 8]; // back, world, overlay_map, overlay_ui, fx, map_back, map, ui
        assert_eq!(drawn_instance_count(counts, true, true), 36);
        // render_world_fx / render_back / render_fx_only / render_world_only:
        assert_eq!(drawn_instance_count(counts, true, false), 15);
        // render_map_ui:
        assert_eq!(drawn_instance_count(counts, false, true), 21);
        assert_eq!(drawn_instance_count(counts, false, false), 0);
    }

    // ---- M360 (audit-07): sprite.wgsl UV / dye pass fixes ----

    /// A07-0135 / `TileBatch.cs:663-664`: `vs_main` maps uv edge-to-edge over
    /// the source rect (no half-texel inset, no `half_texel` in the shader).
    /// With the old inset a 16 px sprite drawn at zoom 2 sampled source texels
    /// 0,1,1,2,... instead of 0,0,1,1,...; the CPU mirror pins the mapping.
    #[test]
    fn a07_0135_sprite_wgsl_maps_uv_edge_to_edge() {
        let src = include_str!("sprite.wgsl");
        assert!(
            src.contains("out.uv = mix(inst.uv0, inst.uv1, c);"),
            "vs_main must map uv0..uv1 edge-to-edge"
        );
        assert!(!src.contains("half_texel"), "half-texel inset gone");
        assert!(!src.contains("inst.uv0 + "), "no uv0 inset");
        assert!(!src.contains("inst.uv1 - "), "no uv1 inset");
        // The font layer selector itself stays (sampling still splits on it).
        assert!(src.contains("(layer & FONT_LAYER) != 0u"));

        // CPU mirror of point sampling a 16 texel sprite at zoom 2:
        // uv(c) = mix(uv0, uv1, c) -> texel floor(uv * 16) == floor(x / 2).
        let (u0, u1) = (0.0f32, 1.0f32);
        for x in 0..32i32 {
            let c = (x as f32 + 0.5) / 32.0;
            let uv = u0 + (u1 - u0) * c;
            let texel = ((uv * 16.0).floor() as i32).clamp(0, 15);
            assert_eq!(texel, x / 2, "screen pixel {x} at zoom 2");
        }
    }

    /// A07-0136: `dye_saturate` keeps raw out-of-unit `uColor`s (Brightness
    /// 3558 = 1.5, Martian (0,2,3), ArmorGel negatives); the brightness and
    /// reflective cores no longer clamp per pass, and the only clamp left on
    /// the dye path is the final store in `fs_main`.
    #[test]
    fn a07_0136_sprite_wgsl_dye_saturate_does_not_clamp() {
        let src = include_str!("sprite.wgsl").replace("\r\n", "\n");
        let src = src.as_str();
        let start = src.find("fn dye_saturate(").expect("dye_saturate");
        let body = &src[start..start + src[start..].find("\n}\n").unwrap() + 3];
        assert!(!body.contains("clamp"), "dye_saturate must not clamp:\n{body}");
        assert!(body.contains("return mix(vec3<f32>(luma), col, sat);"));

        let m78 = src.find("if (p.mode == 7u || p.mode == 8u) {").expect("mode 7/8");
        let m78 = &src[m78..m78 + src[m78..].find("\n    }\n").unwrap()];
        assert!(!m78.contains("clamp"), "mode 7/8 must keep >1 brightness:\n{m78}");
        assert!(m78.contains("tex.rgb * srgb_decode_rgb(c)"));

        let m1516 = src.find("if (p.mode == 15u || p.mode == 16u) {").expect("mode 15/16");
        let m1516 = &src[m1516..m1516 + src[m1516..].find("\n    }\n").unwrap()];
        assert!(!m1516.contains("clamp"), "mode 15/16 must keep >1 reflective color");

        // The final store is the one clamp (and the S1-G-4 tint algebra
        // between `baked` and `tint` stays untouched).
        assert!(src.contains("return vec4<f32>(clamp(tint, vec3<f32>(0.0), vec3<f32>(1.0)), alpha);"));
        assert!(src.contains(
            "let baked = srgb_encode_rgb(painted.rgb);\n    let tint = srgb_decode_rgb(baked * max(in.color.rgb, vec3<f32>(0.0)));"
        ));
    }

    /// A07-0273 / `AnOutlinedDrawRenderTargetContent.cs:46-57`: ColorOnly
    /// (mode 32) yields the gamma-domain byte product `uColor * tex.a` decoded
    /// once, so `fs_main`'s `srgb_encode_rgb` stores `uColor_byte * tex.a_byte
    /// / 255` (alpha 128 stays 128 instead of encoding to ~188).
    #[test]
    fn a07_0273_sprite_wgsl_color_only_mode_32_is_gamma_byte_product() {
        let src = include_str!("sprite.wgsl").replace("\r\n", "\n");
        let src = src.as_str();
        let at = src.find("if (p.mode == 32u) {").expect("mode 32");
        let block = &src[at..at + src[at..].find("\n    }\n").unwrap()];
        assert!(
            block.contains("return vec4<f32>(srgb_decode_rgb(c * tex.a), tex.a);"),
            "mode 32 must decode the gamma product c * tex.a:\n{block}"
        );
        assert!(!block.contains("srgb_decode_rgb(c) * tex.a"), "old linear-alpha bug");

        // CPU parity with the shader's fs_main store (tint = white): the
        // stored byte is round(encode(decode(c_srgb * a)) * 255).
        let a = 128.0f32 / 255.0;
        let painted = srgb_decode(1.0 * a);
        let stored = (srgb_encode(painted) * 255.0).round() as i32;
        assert_eq!(stored, 128, "ColorOnly alpha byte passes through unchanged");
        // The old form (linear alpha encoded as colour) drifted to ~188.
        let old = (srgb_encode(a) * 255.0).round() as i32;
        assert_ne!(old, 128, "the pre-fix formula really was wrong");
    }

    // ---- AUDIT-5: sprite.rs perf package (ch-43) ----

    /// AUDIT-5 (C0006/C0007/C0008): the uv0 -> sheet-id reverse lookup is a
    /// precomputed grid index, not an O(#sheets) scan with a `String` HashMap
    /// hash per candidate (`TileBatch.cs:421-439` compares `Texture2D`
    /// references in O(1)). The index must return exactly what the
    /// brute-force `batch::sheet_at` scan returns (lowest id on overlap,
    /// half-texel slack on the low edges, exclusive high edges, `None`
    /// outside) while probing only the handful of sheets touching the queried
    /// cell.
    #[test]
    fn a5_c0006_sheet_index_matches_linear_lookup_in_o1() {
        let atlas = (8192u32, 8192u32);
        let aw = atlas.0 as f32;
        let ah = atlas.1 as f32;
        let mut sheets: HashMap<String, [f32; 4]> = HashMap::new();
        let mut sheet_ids: HashMap<String, u32> = HashMap::new();
        let mut entries: Vec<(u32, [f32; 4])> = Vec::new();
        let mut placed = 0usize;
        'slots: for gy in 0..100u32 {
            for gx in 0..100u32 {
                if (gx * 7 + gy * 13) % 5 == 0 {
                    continue; // holes so "outside every sheet" queries exist too
                }
                if placed >= 7000 {
                    break 'slots;
                }
                let x = 8 + gx * 74;
                let y = 8 + gy * 74;
                let w = 58 + (gx % 9);
                let h = 61 + (gy % 7);
                let name = format!("Tiles_{placed}");
                let rect = [
                    x as f32 / aw,
                    y as f32 / ah,
                    (x + w) as f32 / aw,
                    (y + h) as f32 / ah,
                ];
                // Ids deliberately independent of name/insertion order.
                let id = (placed as u32 * 3) % 7000 + 1;
                sheets.insert(name.clone(), rect);
                sheet_ids.insert(name, id);
                entries.push((id, rect));
                placed += 1;
            }
        }
        assert_eq!(placed, 7000, "a ~7000-sheet atlas like the real one");
        let index = SheetIndex::build(&sheets, &sheet_ids, atlas);
        let brute = |uv0: [f32; 2]| -> Option<(u32, [f32; 4])> {
            crate::batch::sheet_at(
                entries.iter().map(|(id, rect)| (*id, rect)),
                uv0,
                atlas,
            )
        };
        let mut checked = 0usize;
        let mut max_candidates = 0usize;
        for &(_, rect) in entries.iter().step_by(7) {
            let cx = (rect[0] + rect[2]) * 0.5;
            let cy = (rect[1] + rect[3]) * 0.5;
            for uv in [
                [rect[0], rect[1]],                            // exact low corner
                [cx, cy],                                      // inside
                [rect[2] - 0.2 / aw, rect[3] - 0.2 / ah],      // just inside high
                [rect[0] - 0.25 / aw, rect[1] - 0.25 / ah],    // inside low slack
                [rect[0] - 0.8 / aw, rect[1] - 0.8 / ah],      // past the slack
                [rect[2] + 0.25 / aw, rect[3] + 0.25 / ah],    // just outside high
            ] {
                assert_eq!(index.lookup(uv, atlas), brute(uv), "uv {uv:?} rect {rect:?}");
                checked += 1;
                let (c, r) = index.cell_of(uv, atlas);
                let cell = (r * index.cols + c) as usize;
                let n = (index.cell_offsets[cell + 1] - index.cell_offsets[cell]) as usize;
                max_candidates = max_candidates.max(n);
            }
        }
        // Points outside every sheet / outside the atlas.
        for uv in [[0.0001f32, 0.0001], [0.9999, 0.9999], [1.5, 1.5], [-0.2, -0.2]] {
            assert_eq!(index.lookup(uv, atlas), brute(uv), "outside uv {uv:?}");
            checked += 1;
        }
        assert!(checked > 5000, "checked {checked} queries");
        assert!(
            max_candidates > 0 && max_candidates < 32,
            "lookup probed {max_candidates} candidates — not an O(1) cell probe"
        );

        // Overlap: the lowest id wins regardless of map order; outside -> None.
        let mut ov = HashMap::new();
        ov.insert("b".to_string(), [0.2f32, 0.2, 0.6, 0.6]);
        ov.insert("a".to_string(), [0.0f32, 0.0, 0.4, 0.4]);
        let mut ov_ids = HashMap::new();
        ov_ids.insert("b".to_string(), 7u32);
        ov_ids.insert("a".to_string(), 3u32);
        let ov_idx = SheetIndex::build(&ov, &ov_ids, (100, 100));
        assert_eq!(
            ov_idx.lookup([0.3, 0.3], (100, 100)),
            Some((3, [0.0, 0.0, 0.4, 0.4]))
        );
        assert_eq!(
            ov_idx.lookup([0.5, 0.5], (100, 100)),
            Some((7, [0.2, 0.2, 0.6, 0.6]))
        );
        assert_eq!(ov_idx.lookup([0.9, 0.9], (100, 100)), None);

        // Wiring guard: the hot path resolves through the index, never the
        // per-push atlas-wide scan / per-candidate String hash lookup.
        let src = include_str!("sprite.rs").replace("\r\n", "\n");
        let prod = &src[..src.find("#[cfg(test)]\nmod tests {").expect("tests module")];
        let at = prod.find("fn sheet_id_at(").expect("sheet_id_at");
        let body = &prod[at..];
        let body = &body[..body.find("\n    }\n").expect("sheet_id_at end")];
        assert!(body.contains("self.sheet_index.lookup(uv0, self.atlas_size)"));
        assert!(!body.contains("self.sheets.iter"), "no O(#sheets) scan on the hot path");
        assert!(!body.contains("sheet_batch_id"), "no String hash lookup per candidate");
    }

    /// AUDIT-5 (C0156/C0157/C0158): the layered flush sorts only lightweight
    /// `(key, index)` pairs and applies the permutation to the 156-byte
    /// instances in O(N) moves (equal-key order is kept), so the draw order
    /// equals the stable key order of `TileBatch.cs:675` while avoiding the
    /// O(N log N) moves of full instances.
    #[test]
    fn a5_c0156_layered_flush_sorts_key_index_pairs_and_permutes_once() {
        use crate::batch::{LAYER_BEHIND_TILES, LAYER_OVER_TILES, LAYER_TILES};
        let key = |k: u64| [k as u32, (k >> 32) as u32];
        let inst = |id: f32, blend: u32, k: u64| SpriteInstance {
            pos: [id, 0.0],
            size: [0.0; 2],
            uv0: [0.0; 2],
            uv1: [0.0; 2],
            color: [1.0; 4],
            corners: [[1.0; 4]; 4],
            rot: 0.0,
            paint: 0.0,
            dye: 0,
            layer: 0,
            clip: crate::clip::NO_CLIP,
            blend,
            sort: key(k),
        };
        // 300 instances across three blend runs with pseudo-random keys in
        // the real tile shape: epoch << 48 | (layer << 8 | stack) << 16 | tex.
        let mut state = 0x1234_5678u32;
        let mut next = || {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            state
        };
        let mut range: Vec<SpriteInstance> = Vec::new();
        let mut keys: Vec<(u64, u32)> = Vec::new();
        for i in 0..300u32 {
            let blend = if i < 190 {
                0
            } else if i < 220 {
                BlendMode::Multiply as u32
            } else {
                POINT_CLAMP_TAG
            };
            let r = next();
            let epoch = (r % 3) as u64;
            let layer = [LAYER_BEHIND_TILES, LAYER_TILES, LAYER_OVER_TILES][((r >> 4) % 3) as usize]
                as u64;
            let stack = ((r >> 8) % 2) as u64;
            let tex = ((r >> 12) % 3) as u64;
            let k = (epoch << 48) | (((layer << 8) | stack) << 16) | tex;
            range.push(inst(i as f32, blend, k));
            keys.push((k, i));
        }
        let mode = |b: u32| b & !SAMPLER_TAG_MASK;
        let mut expected: Vec<u32> = Vec::new();
        let mut start = 0usize;
        while start < range.len() {
            let m = mode(range[start].blend);
            let mut end = start + 1;
            while end < range.len() && mode(range[end].blend) == m {
                end += 1;
            }
            let mut run: Vec<(u64, u32)> = keys[start..end].to_vec();
            run.sort_by_key(|&(k, _)| k); // stable: equal keys keep push order
            expected.extend(run.iter().map(|&(_, i)| i));
            start = end;
        }
        reorder_layered(&mut range);
        let got: Vec<u32> = range.iter().map(|i| i.pos[0] as u32).collect();
        assert_eq!(got, expected, "stable key order inside each blend run");
        // Idempotent re-flush.
        let before = range.clone();
        reorder_layered(&mut range);
        assert_eq!(
            bytemuck::cast_slice::<SpriteInstance, u8>(&range),
            bytemuck::cast_slice::<SpriteInstance, u8>(&before)
        );
        // One 3-cycle (keys [2, 0, 1] -> order [1, 2, 0]).
        let mut cycle = vec![inst(0.0, 0, 2), inst(1.0, 0, 0), inst(2.0, 0, 1)];
        reorder_layered(&mut cycle);
        assert_eq!(
            cycle.iter().map(|i| i.pos[0] as u32).collect::<Vec<_>>(),
            vec![1, 2, 0]
        );
        // Duplicate keys keep push order (stability).
        let mut dup = vec![
            inst(0.0, 0, 5),
            inst(1.0, 0, 1),
            inst(2.0, 0, 5),
            inst(3.0, 0, 1),
            inst(4.0, 0, 5),
        ];
        reorder_layered(&mut dup);
        assert_eq!(
            dup.iter().map(|i| i.pos[0] as u32).collect::<Vec<_>>(),
            vec![1, 3, 0, 2, 4]
        );
        // Degenerate runs.
        let mut empty: Vec<SpriteInstance> = Vec::new();
        reorder_layered(&mut empty);
        let mut one = vec![inst(5.0, 0, 9)];
        reorder_layered(&mut one);
        assert_eq!(one[0].pos[0], 5.0);
    }

    /// AUDIT-5 (C0157): an unchanged G6-kept world range (`dirty == false`)
    /// skips both the layered re-sort and the GPU copy; it is uploaded only
    /// when a world mutation marked it dirty and this call draws the world
    /// half of a non-empty range. The wiring in `draw_ranges` and the world
    /// mutators is pinned by the production-source scan.
    #[test]
    fn a5_c0157_clean_world_skips_sort_and_upload() {
        assert!(world_needs_upload(true, true, 10), "dirty world is uploaded");
        assert!(
            !world_needs_upload(false, true, 10),
            "a clean kept world skips the upload"
        );
        assert!(
            !world_needs_upload(true, false, 10),
            "a map/ui-only half leaves the world dirty"
        );
        assert!(!world_needs_upload(true, true, 0), "empty world uploads nothing");
        assert!(!world_needs_upload(false, false, 0));

        let src = include_str!("sprite.rs").replace("\r\n", "\n");
        let prod = &src[..src.find("#[cfg(test)]\nmod tests {").expect("tests module")];
        // World reorder is gated by the dirty flag; the upload goes to the
        // dedicated persistent `world_gpu` buffer and clears the flag.
        assert!(prod.contains(
            "if self.world_dirty && world_half {\n            reorder_layered(&mut self.world);"
        ));
        assert_eq!(prod.matches("reorder_layered(&mut self.world)").count(), 1);
        assert!(prod.contains(
            "let upload_world = world_needs_upload(self.world_dirty, world_half, self.world.len());"
        ));
        assert!(prod.contains("write_buffer(&self.world_gpu, 0, bytemuck::cast_slice(&self.world));"));
        assert_eq!(prod.matches("self.world_dirty = false;").count(), 1);
        // The world is drawn from its own buffer at first instance 0.
        assert!(prod.contains("pass.set_vertex_buffer(0, self.world_gpu.slice(..));"));
        // Every internal world push routes through `push_world` (marks dirty);
        // clear / batch / restore / strip / grow mark it too.
        assert!(prod.contains(
            "fn push_world(&mut self, inst: SpriteInstance) {\n        self.world_dirty = true;\n        self.world.push(inst);\n    }"
        ));
        assert!(
            !prod.contains("self.world.push(SpriteInstance"),
            "all world pushes must go through push_world"
        );
        assert!(prod.contains("world.retain(|i| !is_between_tiles_key(i.sort));"));
        assert!(prod.contains("strip_between_tiles(&mut self.world, tagged)"));
        assert!(
            prod.matches("world_dirty = true;").count() >= 6,
            "clear_ranges, begin_world_batch, restore_world, strip, grow, push_world"
        );
    }

    /// AUDIT-5 (C0673): the per-frame outline strip is skipped when no
    /// inter-layer outline quad was pushed (`between_tiles_len == 0`), so a
    /// G6-kept frame with no outline never runs the O(N) `retain` over the
    /// whole world range; with outline quads the strip removes exactly those
    /// and reports the change. The counter is kept in sync by every world
    /// clear / park / restore.
    #[test]
    fn a5_c0673_outline_strip_skips_clean_world_scan() {
        let sort = |k: u64| [k as u32, (k >> 32) as u32];
        let inst = |id: f32, k: u64| SpriteInstance {
            pos: [id, 0.0],
            size: [0.0; 2],
            uv0: [0.0; 2],
            uv1: [0.0; 2],
            color: [1.0; 4],
            corners: [[1.0; 4]; 4],
            rot: 0.0,
            paint: 0.0,
            dye: 0,
            layer: 0,
            clip: crate::clip::NO_CLIP,
            blend: 0,
            sort: sort(k),
        };
        let tile = 2u64 << 48;
        let entity = 3u64 << 48;
        let outline = |layer: u32| between_tiles_key(3, layer);
        let mut world = vec![
            inst(0.0, tile),
            inst(1.0, outline(2)),
            inst(2.0, outline(3)),
            inst(3.0, entity),
        ];
        // tagged == 0: the fast path returns before scanning, even though the
        // range happens to hold outline-shaped keys.
        assert!(!strip_between_tiles(&mut world, 0));
        assert_eq!(world.len(), 4, "fast path leaves the range untouched");
        // tagged == 2: exactly the outline quads are stripped, order kept.
        assert!(strip_between_tiles(&mut world, 2));
        assert_eq!(
            world.iter().map(|i| i.pos[0] as u32).collect::<Vec<_>>(),
            vec![0, 3]
        );
        // Nothing tagged in a fresh range: no change, no dirty mark.
        let mut plain = vec![inst(0.0, tile), inst(1.0, entity)];
        assert!(!strip_between_tiles(&mut plain, 1));
        assert_eq!(plain.len(), 2);

        let src = include_str!("sprite.rs").replace("\r\n", "\n");
        let prod = &src[..src.find("#[cfg(test)]\nmod tests {").expect("tests module")];
        assert!(prod.contains(
            "pub fn clear_world_between_tiles_and_entities(&mut self) {\n        // AUDIT-5 (C0673)"
        ));
        assert_eq!(prod.matches("strip_between_tiles(&mut self.world, tagged)").count(), 1);
        assert_eq!(prod.matches("self.between_tiles_len += 1;").count(), 1);
        assert_eq!(
            prod.matches("self.between_tiles_len = 0;").count(),
            4,
            "clear_ranges(World), begin_world_batch, take_world, strip"
        );
        assert!(prod.contains(
            "self.between_tiles_len = world\n            .iter()\n            .filter(|i| is_between_tiles_key(i.sort))\n            .count();"
        ));
    }

    /// AUDIT-5 (C0674): `render_fx_only` parks `back`, `world` AND the style-2
    /// overlay ranges (`overlay_map`/`overlay_ui`) before `draw_ranges`, like
    /// `render_world_only`, and restores them after — a fx-only pass (the
    /// layer path's `DrawProjectiles` prefix or the post-entity tail) must not
    /// paint or duplicate the map overlay (`Main.cs:63940` runs `DrawMap` once
    /// before `DrawProjectiles` :63956).
    #[test]
    fn a5_c0674_fx_only_parks_overlay_ranges() {
        let src = include_str!("sprite.rs").replace("\r\n", "\n");
        let prod = &src[..src.find("#[cfg(test)]\nmod tests {").expect("tests module")];
        let body = |name: &str| {
            let at = prod.find(name).unwrap_or_else(|| panic!("{name}"));
            let tail = &prod[at..];
            let end = tail.find("\n    }\n").expect("fn end");
            &tail[..end]
        };
        let fx = body("pub fn render_fx_only(");
        let draw = fx.find("self.draw_ranges(").expect("draw_ranges call");
        for range in ["overlay_map", "overlay_ui", "back", "world"] {
            let take = format!("let {range} = std::mem::take(&mut self.{range});");
            let restore = format!("self.{range} = {range};");
            let take_at = fx.find(take.as_str()).unwrap_or_else(|| panic!("missing {take}"));
            let restore_at = fx.find(restore.as_str()).unwrap_or_else(|| panic!("missing {restore}"));
            assert!(take_at < draw, "{range} parked before draw_ranges");
            assert!(restore_at > draw, "{range} restored after draw_ranges");
        }
        // `render_world_only` keeps the same parking contract.
        let world_only = body("pub fn render_world_only(");
        assert!(world_only.contains("let overlay_map = std::mem::take(&mut self.overlay_map);"));
        assert!(world_only.contains("let overlay_ui = std::mem::take(&mut self.overlay_ui);"));
    }

    /// AUDIT-5 (C1153): the instance ring starts at 64k per buffer instead of
    /// 262k — the grow path in `draw_ranges` recreates the ring whenever a
    /// scene exceeds it, so startup no longer reserves ~117 MiB of VRAM.
    #[test]
    fn a5_c1153_smaller_initial_ring_capacity() {
        assert_eq!(INITIAL_RING_CAPACITY, 64 * 1024);
        assert!(INITIAL_RING_CAPACITY < 262_144);
        let src = include_str!("sprite.rs").replace("\r\n", "\n");
        let prod = &src[..src.find("#[cfg(test)]\nmod tests {").expect("tests module")];
        assert!(prod.contains("let capacity = INITIAL_RING_CAPACITY;"));
        assert!(!prod.contains("let capacity = 262_144"));
        assert!(prod.contains("(0..RING).map(|_| make_instances(capacity))"));
    }

    /// AUDIT-5 (C1154): `world_draw_runs` no longer allocates a `Vec` per
    /// range per frame — `for_each_world_run` is the allocation-free visitor
    /// (mirrors `for_each_blend_run`), and `draw_world_runs` visits it
    /// directly; the `Vec` collector is test-only.
    #[test]
    fn a5_c1154_world_runs_visited_without_vec() {
        let inst = |blend: u32| SpriteInstance {
            pos: [0.0; 2],
            size: [0.0; 2],
            uv0: [0.0; 2],
            uv1: [0.0; 2],
            color: [1.0; 4],
            corners: [[1.0; 4]; 4],
            rot: 0.0,
            paint: 0.0,
            dye: 0,
            layer: 0,
            clip: crate::clip::NO_CLIP,
            blend,
            sort: [0, 0],
        };
        let mul = BlendMode::Multiply as u32;
        let range = [
            inst(0),
            inst(POINT_CLAMP_TAG),
            inst(POINT_CLAMP_TAG | mul),
        ];
        let mut visited = Vec::new();
        for_each_world_run(&range, false, |sampler, mode, start, end| {
            visited.push((sampler, mode, start, end));
        });
        assert_eq!(
            visited,
            vec![
                (AtlasSampler::PointClamp.index(), 0, 0, 1),
                (AtlasSampler::PointClamp.index(), 0, 1, 2),
                (AtlasSampler::PointClamp.index(), mul, 2, 3),
            ]
        );
        let src = include_str!("sprite.rs").replace("\r\n", "\n");
        let prod = &src[..src.find("#[cfg(test)]\nmod tests {").expect("tests module")];
        assert!(prod.contains("fn for_each_world_run("));
        let draw = prod.find("fn draw_world_runs(").expect("draw_world_runs");
        let tail = &prod[draw..];
        let draw_body = &tail[..tail.find("\n}\n").expect("fn end")];
        assert!(draw_body.contains("for_each_world_run(range, draw_to_screen,"));
        let old_loop = [
            "for (sampler, mode, run_start, run_end) in ",
            "world_draw_runs(range, draw_to_screen) {",
        ]
        .concat();
        assert!(!prod.contains(&old_loop));
    }
}
