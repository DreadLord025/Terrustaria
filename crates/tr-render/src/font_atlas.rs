//! The font atlas: the retail `Fonts/*.xnb` page surfaces packed into a BC2
//! texture array.
//!
//! The game's five `DynamicSpriteFont`s ship ~160 pages each (38 636 glyphs
//! covering Latin, Cyrillic, Greek, the CJK ideographs, Kana and full Hangul);
//! as mip-0 DXT3/BC2 blocks they total ~110 MB — 4x that as decompressed RGBA,
//! which does not fit a 8192-wide RGBA atlas. XNA uploads the same compressed
//! surfaces verbatim (`Texture2D` `SurfaceFormat.Dxt3`), so the port does too:
//! the pages are shelf-packed into 8192x8192 array layers and sampled as
//! `Bc2RgbaUnormSrgb`, reproducing the vanilla pixels exactly.
//!
//! Pages land at block-aligned shelf positions like [`crate::atlas::Atlas`]'s
//! shelf builder, so the layout is reproducible across runs (the glyph UVs
//! derive from it).

/// One packed layer's edge (`Atlas::build`'s `max_width`).
const LAYER_SIZE: u32 = 8192;

/// One font page as uploaded: the shipped mip-0 BC2 blocks.
///
/// `blocks` must be a complete BC2 surface for `width`x`height`:
/// `ceil(width/4) * ceil(height/4) * 16` bytes (XNA stores DXT surfaces as
/// whole 4x4 blocks, padding the edges; `font.rs:183-194`). Any other layout
/// (RGBA32, DXT1's 8-byte blocks, a truncated buffer) is rejected by
/// [`FontAtlas`]'s validation instead of being copied as BC2.
#[derive(Clone, Debug)]
pub struct FontPageData {
    pub width: u32,
    pub height: u32,
    /// BC2 blocks, `ceil(w/4) * ceil(h/4) * 16` bytes.
    pub blocks: Vec<u8>,
}

impl FontPageData {
    /// The page's block grid, or `None` unless `blocks` is exactly a BC2
    /// surface for `width`x`height`.
    fn bc2_grid(&self) -> Option<(u32, u32)> {
        if self.width == 0 || self.height == 0 {
            return None;
        }
        let bw = self.width.div_ceil(4);
        let bh = self.height.div_ceil(4);
        let len = (bw as usize)
            .checked_mul(bh as usize)?
            .checked_mul(16)?;
        (self.blocks.len() == len).then_some((bw, bh))
    }
}

/// Where one page landed inside the array.
#[derive(Clone, Copy, Debug)]
pub struct PageRect {
    /// 1-based instance layer (0 is reserved for the main atlas); the shader
    /// subtracts 1 before indexing the array. In [`FontAtlas::rects`] a 0 is
    /// the skipped-page sentinel: the page has no array layer and consumers
    /// must not draw its glyphs (`uv` stays `[0.0; 4]`).
    pub layer: u32,
    /// Normalized uv rect inside the layer.
    pub uv: [f32; 4],
}

/// One layer's shelf cursor plus its packed BC2 bytes. The cursor and the
/// page positions work in 4x4 block units — a compressed texture can only be
/// written at block-aligned origins, so the packer rounds every position to
/// a block boundary (the guard band is one block, 4 px).
struct Layer {
    x_blocks: u32,
    y_blocks: u32,
    row_height_blocks: u32,
    data: Vec<u8>,
}

/// Blocks per layer edge (8192 / 4).
const BLOCKS: u32 = LAYER_SIZE / 4;

impl Layer {
    fn new() -> Self {
        // BC2 stores 16 bytes per 4x4 block = 1 byte per pixel.
        Layer {
            x_blocks: 1,
            y_blocks: 1,
            row_height_blocks: 0,
            data: vec![0u8; (LAYER_SIZE * LAYER_SIZE) as usize],
        }
    }

    /// Places the page if it fits below the current shelf row, wrapping to a
    /// new row first (`Atlas::build`'s cursor walk). The page must carry a
    /// complete BC2 payload for its dimensions; its grid is the padded block
    /// grid (`ceil(w/4) x ceil(h/4)`), so sizes that are not multiples of 4
    /// still pack on block boundaries (`font.rs:129` accepts 8..=4096).
    fn place(&mut self, page: &FontPageData) -> Option<PageRect> {
        let (bw, bh) = page.bc2_grid()?;
        // A page larger than a whole layer can never fit at any block origin.
        if bw > BLOCKS || bh > BLOCKS {
            return None;
        }
        // Work on a candidate shelf cursor and commit it only once the page is
        // actually placed: a page rejected by the height check must leave the
        // layer's cursor (and the free width of its current row) untouched.
        let (mut x, mut y, mut row_height) =
            (self.x_blocks, self.y_blocks, self.row_height_blocks);
        let fresh = x == 1 && y == 1 && row_height == 0;
        if x + bw + 1 > BLOCKS {
            x = 1;
            y += row_height + 1;
            row_height = 0;
            // A full-width page leaves no room for the trailing guard on a
            // fresh row, so pin it to the row origin to keep the copy inside
            // the stride (`bw == BLOCKS` would otherwise write past the row).
            if bw + 1 > BLOCKS {
                x = 0;
            }
        }
        // Mirror the full-width pin for height: a page as tall as the whole
        // layer has no room for the top/bottom guard blocks, so it is pinned
        // to the layer origin and fits only on a fresh layer (y = 0 there is
        // addressable and nothing sits above it).
        if bh == BLOCKS {
            if !fresh {
                return None;
            }
            y = 0;
        }
        if y + bh + u32::from(bh < BLOCKS) > BLOCKS {
            return None;
        }
        let stride = (BLOCKS * 16) as usize;
        let src_stride = (bw * 16) as usize;
        for row in 0..bh as usize {
            let src = row * src_stride;
            let dst = (y as usize + row) * stride + x as usize * 16;
            self.data[dst..dst + src_stride].copy_from_slice(&page.blocks[src..src + src_stride]);
        }
        self.x_blocks = x + bw + 1;
        self.y_blocks = y;
        self.row_height_blocks = row_height.max(bh);
        Some(PageRect {
            layer: 0,
            uv: [
                (x * 4) as f32 / LAYER_SIZE as f32,
                (y * 4) as f32 / LAYER_SIZE as f32,
                ((x + bw) * 4) as f32 / LAYER_SIZE as f32,
                ((y + bh) * 4) as f32 / LAYER_SIZE as f32,
            ],
        })
    }
}

/// Why [`FontAtlas::try_build`] refused a page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FontAtlasError {
    /// Index of the offending page in the input list.
    pub page: usize,
    /// Human-readable reason.
    pub reason: &'static str,
}

impl std::fmt::Display for FontAtlasError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "font page {}: {}", self.page, self.reason)
    }
}

impl std::error::Error for FontAtlasError {}

pub struct FontAtlas {
    /// Packed BC2 bytes per 8192x8192 layer, in layer order.
    pub layers: Vec<Vec<u8>>,
    /// One `PageRect` per input page, in input order.
    pub rects: Vec<PageRect>,
}

impl FontAtlas {
    /// Shelf-packs `pages` (tallest first) into `LAYER_SIZE` layers. A page
    /// whose `blocks` is not a complete BC2 surface for its dimensions (or
    /// one larger than a layer) is skipped: it keeps the layer-0 placeholder
    /// rect (`layer: 0`, `uv: [0.0; 4]` — no array layer, so callers skip
    /// its glyphs) instead of panicking or copying a mismatched layout.
    /// [`FontAtlas::try_build`] reports such a page as an error instead.
    pub fn build(pages: Vec<FontPageData>) -> Self {
        // `strict = false` skips invalid pages, so this never yields `Err`.
        Self::pack(pages, false).unwrap_or_else(|_| FontAtlas {
            layers: Vec::new(),
            rects: Vec::new(),
        })
    }

    /// [`FontAtlas::build`], rejecting the first page that cannot be packed
    /// as BC2 instead of skipping it.
    pub fn try_build(pages: Vec<FontPageData>) -> Result<Self, FontAtlasError> {
        Self::pack(pages, true)
    }

    fn pack(
        pages: Vec<FontPageData>,
        strict: bool,
    ) -> Result<Self, FontAtlasError> {
        // Tallest first, then widest, then the input order — a deterministic
        // tiebreak so the layout is reproducible across runs.
        let mut order: Vec<usize> = (0..pages.len()).collect();
        order.sort_by(|&a, &b| {
            pages[b]
                .height
                .cmp(&pages[a].height)
                .then(pages[b].width.cmp(&pages[a].width))
                .then(a.cmp(&b))
        });

        let mut layers: Vec<Layer> = Vec::new();
        let mut rects = vec![
            PageRect {
                layer: 0,
                uv: [0.0; 4]
            };
            pages.len()
        ];
        for pi in order {
            let page = &pages[pi];
            // Validate up front, so a foreign payload (DXT1/RGBA32/truncated)
            // never reaches the BC2 copy and never panics the shelf walk.
            if page.bc2_grid().is_none() {
                if strict {
                    return Err(FontAtlasError {
                        page: pi,
                        reason: "not a complete BC2 payload for its dimensions \
                                 (expected ceil(w/4) * ceil(h/4) * 16 bytes)",
                    });
                }
                continue;
            }
            let mut rect = None;
            for (li, layer) in layers.iter_mut().enumerate() {
                if let Some(r) = layer.place(page) {
                    rect = Some((li, r));
                    break;
                }
            }
            let Some((li, mut r)) = rect else {
                let mut layer = Layer::new();
                let Some(mut r) = layer.place(page) else {
                    if strict {
                        return Err(FontAtlasError {
                            page: pi,
                            reason: "page does not fit an empty 8192x8192 layer",
                        });
                    }
                    continue;
                };
                layers.push(layer);
                r.layer = (layers.len()) as u32;
                rects[pi] = r;
                continue;
            };
            r.layer = (li + 1) as u32;
            rects[pi] = r;
        }

        let data = layers.into_iter().map(|l| l.data).collect();
        Ok(Self {
            layers: data,
            rects,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 64x64 page (16x16 blocks = 4 KB) packed with a 32x32 page next to it
    /// in one layer, tallest first.
    #[test]
    fn packs_shelf_layers() {
        let big = FontPageData {
            width: 64,
            height: 64,
            blocks: vec![1u8; 64 * 64],
        };
        let small = FontPageData {
            width: 32,
            height: 32,
            blocks: vec![2u8; 32 * 32],
        };
        let atlas = FontAtlas::build(vec![small, big]);
        assert_eq!(atlas.layers.len(), 1);
        let uv_big = atlas.rects[1].uv;
        assert_eq!(uv_big[0], 4.0 / LAYER_SIZE as f32);
        assert_eq!(uv_big[1], 4.0 / LAYER_SIZE as f32);
        assert_eq!(atlas.rects[1].layer, 1);
        let uv_small = atlas.rects[0].uv;
        assert_eq!(uv_small[0], (4.0 + 64.0 + 4.0) / LAYER_SIZE as f32);
        assert_eq!(atlas.rects[0].layer, 1);
        // The small page's first BC2 block lands at its shelf position.
        let stride = (BLOCKS * 16) as usize;
        let x = ((uv_small[0] * LAYER_SIZE as f32) as usize / 4) * 16;
        let y = (uv_small[1] * LAYER_SIZE as f32) as usize / 4;
        assert_eq!(atlas.layers[0][y * stride + x], 2);
    }

    /// Pages wider than the remaining row wrap to a new row; a full layer
    /// starts the next one.
    #[test]
    fn wraps_rows_then_layers() {
        let pages = (0..3)
            .map(|_| FontPageData {
                width: 4096,
                height: 4096,
                blocks: vec![0u8; 4096 * 4096],
            })
            .collect();
        let atlas = FontAtlas::build(pages);
        assert_eq!(atlas.layers.len(), 3);
        // Layer 1 holds page 0; layer 2 wraps page 1; layer 3 wraps page 2
        // (each page is 4096 tall, so one row per layer).
        assert_eq!(atlas.rects[0].layer, 1);
        assert_eq!(atlas.rects[1].layer, 2);
        assert_eq!(atlas.rects[2].layer, 3);
    }

    /// Unaligned page dimensions use the padded BC2 block grid
    /// (`ceil(w/4) x ceil(h/4)`, `font.rs:183-194`) instead of being
    /// rejected: `font.rs:129` accepts pages down to 8 px that need not be
    /// multiples of 4. A 10x6 page is 3x2 blocks = 96 BC2 bytes and packs to
    /// the 12x8 px block rectangle.
    #[test]
    fn packs_unaligned_page_on_the_block_grid() {
        let page = FontPageData {
            width: 10,
            height: 6,
            blocks: vec![7u8; 3 * 2 * 16],
        };
        let atlas = FontAtlas::build(vec![page]);
        assert_eq!(atlas.layers.len(), 1);
        let uv = atlas.rects[0].uv;
        assert_eq!(uv[2] - uv[0], 12.0 / LAYER_SIZE as f32);
        assert_eq!(uv[3] - uv[1], 8.0 / LAYER_SIZE as f32);
        let stride = (BLOCKS * 16) as usize;
        let x = (uv[0] * LAYER_SIZE as f32) as usize / 4 * 16;
        let y = (uv[1] * LAYER_SIZE as f32) as usize / 4;
        assert_eq!(atlas.layers[0][y * stride + x], 7);
    }

    /// A payload that is not a complete BC2 surface (DXT1's 8-byte blocks,
    /// RGBA32's `w*h*4` bytes, a truncated buffer, or a page larger than a
    /// layer) is refused by `try_build` and skipped by `build` — no panic
    /// and no BC2 copy of foreign bytes.
    #[test]
    fn rejects_a_non_bc2_payload() {
        let pages = [
            FontPageData {
                width: 64,
                height: 64,
                blocks: vec![1u8; 16 * 16 * 8], // DXT1: 8 bytes per block
            },
            FontPageData {
                width: 64,
                height: 64,
                blocks: vec![1u8; 64 * 64 * 4], // RGBA32
            },
            FontPageData {
                width: 64,
                height: 64,
                blocks: vec![1u8; 16 * 16 * 16 - 1], // truncated
            },
            FontPageData {
                width: 8200,
                height: 4,
                blocks: vec![0u8; 2050 * 16], // wider than a layer
            },
        ];
        for (i, page) in pages.into_iter().enumerate() {
            match FontAtlas::try_build(vec![page.clone()]) {
                Err(e) => assert_eq!(e.page, 0, "case {i} reports the page index"),
                Ok(_) => panic!("case {i} must be rejected"),
            }
            let atlas = FontAtlas::build(vec![page]);
            assert!(atlas.layers.is_empty(), "case {i}: no BC2 copy");
            assert_eq!(atlas.rects.len(), 1);
            assert_eq!(atlas.rects[0].uv, [0.0; 4], "case {i}: zeroed placeholder");
            assert_eq!(atlas.rects[0].layer, 0, "case {i}: no layer assigned");
        }
    }

    /// A page as tall as a whole layer (8192 px = 2048 blocks) is pinned to
    /// its layer origin and packs instead of being rejected (c32174); a second
    /// one cannot share that layer and starts the next.
    #[test]
    fn packs_a_full_layer_height_page() {
        let page = |fill: u8| FontPageData {
            width: 64,
            height: 8192,
            blocks: vec![fill; 16 * 2048 * 16],
        };
        let atlas = FontAtlas::try_build(vec![page(3), page(4)])
            .expect("two full-height layers");
        assert_eq!(atlas.layers.len(), 2);
        assert_eq!((atlas.rects[0].layer, atlas.rects[1].layer), (1, 2));
        let uv = atlas.rects[0].uv;
        assert_eq!((uv[1], uv[3]), (0.0, 1.0), "pinned to the origin, full height");
        assert_eq!(uv[0], 4.0 / LAYER_SIZE as f32, "top guard kept on x");
    }

    /// A page rejected by the height check leaves the shelf cursor intact:
    /// the row it would have closed still takes the next small page
    /// (c32175/c32176).
    #[test]
    fn rejected_height_leaves_the_shelf_cursor_intact() {
        let page = |width: u32, height: u32| FontPageData {
            width,
            height,
            blocks: vec![0u8; (width.div_ceil(4) * height.div_ceil(4) * 16) as usize],
        };
        let mut layer = Layer::new();
        // 64x8128 (16x2032 blocks) fills the first row's height.
        assert!(layer.place(&page(64, 8128)).is_some());
        // 8180x56 (2045x14 blocks) wraps to the next row (y = 2034) and then
        // overflows the layer: refused without moving the cursor.
        assert!(layer.place(&page(8180, 56)).is_none());
        assert_eq!((layer.x_blocks, layer.y_blocks), (18, 1), "cursor untouched");
        let r = layer.place(&page(32, 32)).expect("fits the old row");
        assert_eq!(r.uv[0], 72.0 / LAYER_SIZE as f32, "x = 18 blocks");
        assert_eq!(r.uv[1], 4.0 / LAYER_SIZE as f32, "y = 1 block");
    }
}
