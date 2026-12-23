//! The `TileBatch` layered-batch sort (S1-G-11, research/41 D-3/D-11).
//!
//! XNA's `SpriteSortMode.Deferred` does **not** sort: it flushes sprites in
//! submission order (`Immediate` does the same per draw; only `Texture`,
//! `BackToFront` and `FrontToBack` reorder, and the Terraria sources use none
//! of them — the whole game runs `Deferred`/`Immediate`). The vanilla
//! composite-order change that the atlas would otherwise lose comes from
//! `TileBatch`'s **layered** mode instead (`TileBatch.cs:35-67`, `:421-536`,
//! `:672-725`):
//!
//! * `SetLayer(layer, stack)` arms a one-shot `LayerStack = layer << 8 | stack`
//!   for the next draw (`TileBatch.cs:235-255`);
//! * a draw whose texture differs from the current batch **without** an armed
//!   layer auto-increments the layer (`TileBatch.cs:433-436` — this is what
//!   lifts glow/flame overlays above the tile sprites);
//! * draws are bucketed per `(LayerStack, Texture)` (`SwitchBatch`/`CreateBatch`,
//!   `:485-536`), keeping push order inside a bucket;
//! * `End()` sorts the buckets by `SortKey = (LayerStack << 16) | textureId`
//!   (`:49`, `:674`), where `textureId` is the texture's **first-use ordinal
//!   within the pass** (`:513-521`), then flushes them in that order.
//!
//! The port reproduces that on top of the single atlas: instances carry a
//! `sort` key and the draw ranges are stably reordered by it before upload
//! (`sprite.rs::draw_ranges`). Instances with `sort == 0` keep push order
//! relative to each other; the sort is stable, so an unlayered range is
//! byte-identical to the pre-S1-G-11 output (the frozen default).
//!
//! One documented deviation from the C# mechanism:
//!
//! **`LayerBatchKey.Equals` ignores `Texture`** (`TileBatch.cs:75-78`) while
//! `GetHashCode` includes it (`:80-83`): same-layer different-texture draws
//! merge into one bucket only when the two references' hash codes collide
//! — nondeterministic in the vanilla itself. The port keys by
//! `(LayerStack, Texture)` always, the collision-free reading.
//!
//! The texture id itself matches C#: the low 16 bits of the sort key are the
//! sheet's first-use ordinal within the pass (`TileBatch.cs:513-521`, reset
//! in `FlushLayered` `:723-724`), assigned on first push in
//! [`crate::sprite::SpriteRenderer`]'s tile-batch state from the stable
//! per-sheet id ([`crate::sprite::SpriteRenderer::sheet_batch_id`]), which is
//! kept only as the batch identity.

/// `TileDrawing`'s layer constants (`TileDrawing.cs:797-800`).
pub const LAYER_LIQUID_BEHIND_TILES: u32 = 0;
pub const LAYER_BEHIND_TILES: u32 = 1;
pub const LAYER_TILES: u32 = 2;
pub const LAYER_OVER_TILES: u32 = 3;

/// `WaterfallManager`'s own pass-local layers (`WaterfallManager.cs:70-72`):
/// its `Begin`/`End` is a separate `TileBatch` pass, so these restart at 0.
pub const WATERFALL_LAYER_RAIN: u32 = 0;
pub const WATERFALL_LAYER_FALLS: u32 = 1;

/// `TileBatch.SetLayer` (`TileBatch.cs:235-242`): `layer < 2^24`, stack a byte.
/// The C# throws `ArgumentOutOfRangeException("Max Layer Exceeded")` for
/// `layer >= 16777216` in every build; the port panics unconditionally so a
/// release build cannot silently truncate the high bits.
pub fn layer_stack(layer: u32, stack: u8) -> u32 {
    assert!(layer < 1 << 24, "Max Layer Exceeded");
    (layer << 8) | stack as u32
}

/// `LayerBatch.SortKey` (`TileBatch.cs:49`): `((ulong)LayerStack << 16) | Texture`.
/// `Texture` is a `ushort` (`TileBatch.cs:39`, assigned in `CreateBatch`,
/// `:513-521`), so the C# layout is texture in bits 0..15, `LayerStack` in
/// bits 16..47 (bits 48..63 stay free for `sprite.rs`'s pass epoch). The
/// port's stable per-sheet ids are `u32`, so an id above `u16::MAX` is
/// rejected instead of spilling into the layer bits.
///
/// `texture_id` is the batch texture's first-use ordinal within the pass
/// (`TileBatch.cs:513-521`), 0-based like C# `_passTextureCount` (see
/// [`crate::sprite::SpriteRenderer::sheet_batch_id`] for the stable sheet id
/// that serves as the batch identity).
///
/// # Panics
/// Panics when `texture_id > u16::MAX`.
pub fn sort_key(layer_stack: u32, texture_id: u32) -> u64 {
    let texture = u16::try_from(texture_id)
        .expect("TileBatch texture id exceeds the 16-bit Texture field");
    ((layer_stack as u64) << 16) | texture as u64
}

/// The armed-layer state between draws — `TileBatch.GetNextSpriteIndex`'s
/// `_nextLayerStack` handling (`TileBatch.cs:421-439`). Pure so the state
/// machine is unit-testable without a renderer.
#[derive(Default, Clone, Copy, Debug)]
pub struct BatchCursor {
    /// The one-shot layer armed by `SetLayer` (`_nextLayerStack`).
    pub next_layer: Option<u32>,
    /// The current batch's `LayerStack` (`_currentBatchKey.LayerStack`).
    pub current_layer: u32,
    /// The current batch's texture id (`_currentBatchKey.Texture`); `None`
    /// until the first draw (the C#'s null `Texture2D` reference).
    pub current_texture: Option<u32>,
}

impl BatchCursor {
    /// `SetLayerStack` (`TileBatch.cs:244-255`): arm the next draw's layer.
    pub fn set_layer(&mut self, stack: u32) {
        self.next_layer = Some(stack);
    }

    /// The layer a draw with `texture` lands on (`TileBatch.cs:425-437`):
    /// the armed layer wins; else a texture change bumps the current layer
    /// by one; else the draw joins the current batch. Consumes the arming.
    pub fn take_layer(&mut self, texture: u32) -> u32 {
        let layer = if let Some(armed) = self.next_layer.take() {
            armed
        } else if self.current_texture != Some(texture) {
            // TileBatch.cs:435 — unchecked uint addition wraps at u32::MAX.
            self.current_layer.wrapping_add(1)
        } else {
            self.current_layer
        };
        self.current_layer = layer;
        self.current_texture = Some(texture);
        layer
    }
}

/// Stable-sort instance indices by their `sort` key (0 = unlayered, keeps
/// push order among the zeros — `TileBatch.End`'s layered flush,
/// `TileBatch.cs:672-725`, applied to the port's fused range). Pure: takes
/// the keys, returns the draw order. A key list that is already ascending
/// (the frozen default: all zeros) returns the identity permutation.
///
/// Reference/test-only: the production flush (`crate::sprite::reorder_layered`)
/// inlines the equivalent `sort_by_key`; this pure form pins the C# behaviour
/// (`Array.Sort(_batches, 0, _batchCount);`, `TileBatch.cs:675`).
pub fn sorted_draw_order(keys: &[u64]) -> Vec<u32> {
    let mut order: Vec<u32> = (0..keys.len() as u32).collect();
    order.sort_by_key(|&i| keys[i as usize]);
    order
}

/// Whether the sort would move anything (all-zero / already-ascending keys
/// mean the upload can stay the pre-S1-G-11 straight copy).
///
/// Test-only companion to [`sorted_draw_order`]: the production flush inlines
/// the same `windows(2).any(...)` check rather than calling this.
pub fn needs_reorder(keys: &[u64]) -> bool {
    keys.windows(2).any(|w| w[0] > w[1])
}

/// Half-texel-slack containment for the uv0 → sheet reverse lookup (the pure
/// form of [`crate::sprite::SpriteRenderer`]'s `sheet_id_at`): the low edges
/// get half a texel of slack because `uv`'s `(x0+sx)/aw` round-trip can land
/// one ulp outside the sheet rect stored as `v.x/aw`; the high edges stay
/// exclusive so adjacent sheets never both claim a boundary uv.
pub fn sheet_rect_contains(rect: &[f32; 4], uv0: [f32; 2], atlas: (u32, u32)) -> bool {
    let eu = 0.5 / atlas.0 as f32;
    let ev = 0.5 / atlas.1 as f32;
    uv0[0] >= rect[0] - eu && uv0[0] < rect[2] && uv0[1] >= rect[1] - ev && uv0[1] < rect[3]
}

/// The uv0 → `(sheet id, normalized rect)` reverse lookup over
/// `(stable id, rect)` entries — the port's stand-in for the C#'s
/// `Texture2D` reference identity (`TileBatch.cs:428/433` compare texture
/// references; the atlas erased them, so the source sheet is recovered from
/// the uv). The lowest id wins on the impossible overlap so the result never
/// depends on `HashMap` iteration order; `None` = no sheet claims the uv
/// (the caller maps that to id 0, "no sheet").
pub fn sheet_at<'a, I>(entries: I, uv0: [f32; 2], atlas: (u32, u32)) -> Option<(u32, [f32; 4])>
where
    I: IntoIterator<Item = (u32, &'a [f32; 4])>,
{
    let mut best: Option<(u32, [f32; 4])> = None;
    for (id, rect) in entries {
        if sheet_rect_contains(rect, uv0, atlas) && best.map_or(true, |(b, _)| id < b) {
            best = Some((id, *rect));
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layer_stack_and_sort_key_match_the_csharp_composition() {
        // TileBatch.cs:241 — (layer << 8) | stack.
        assert_eq!(layer_stack(LAYER_TILES, 0), 0x200);
        assert_eq!(layer_stack(LAYER_TILES, 1), 0x201);
        // TileBatch.cs:49 — (LayerStack << 16) | Texture.
        assert_eq!(sort_key(0x200, 5), 0x0200_0005);
        // Layer dominates texture: any texture on layer 3 sorts after every
        // texture on layer 2 (the glow-over-tiles invariant).
        assert!(sort_key(layer_stack(3, 0), 0) > sort_key(layer_stack(2, 1), u16::MAX as u32));
        // Stack breaks ties inside a layer before the texture id does
        // (glow stack 1 over every stack-0 tile of the same layer).
        assert!(sort_key(layer_stack(2, 1), 0) > sort_key(layer_stack(2, 0), u16::MAX as u32));
    }

    #[test]
    fn sort_key_keeps_the_16_bit_texture_slot() {
        // TileBatch.cs:39,49 — Texture is a ushort: bits 0..15, LayerStack above.
        assert_eq!(sort_key(0x200, u16::MAX as u32), 0x0200_FFFF);
    }

    #[test]
    #[should_panic(expected = "16-bit Texture field")]
    fn sort_key_rejects_a_texture_id_that_does_not_fit_the_ushort_slot() {
        // A texture id >= 65536 must not spill into the LayerStack bits.
        let _ = sort_key(layer_stack(LAYER_TILES, 0), 1 << 16);
    }

    #[test]
    fn layer_stack_accepts_the_largest_valid_layer() {
        // TileBatch.cs:237-241 — layer < 16777216, stack a byte.
        assert_eq!(layer_stack((1 << 24) - 1, 0xFF), u32::MAX);
    }

    #[test]
    #[should_panic(expected = "Max Layer Exceeded")]
    fn layer_stack_rejects_a_layer_at_2_pow_24() {
        // TileBatch.cs:237-240 — SetLayer throws in every build; a release
        // build must panic too instead of truncating the high bits.
        let _ = layer_stack(1 << 24, 0);
    }

    #[test]
    fn armed_layer_wins_then_texture_change_auto_increments() {
        // TileBatch.cs:425-437.
        let mut c = BatchCursor::default();
        c.set_layer(layer_stack(LAYER_TILES, 0));
        assert_eq!(c.take_layer(10), 0x200);
        // Same texture, no arming: same batch.
        assert_eq!(c.take_layer(10), 0x200);
        // Texture change without SetLayer: layer + 1 (the glow lift).
        assert_eq!(c.take_layer(11), 0x201);
        assert_eq!(c.take_layer(11), 0x201);
        // Re-arming returns to the named layer regardless of texture.
        c.set_layer(layer_stack(LAYER_TILES, 0));
        assert_eq!(c.take_layer(12), 0x200);
        // Back to the previous texture without arming bumps again — the
        // C# compares against the CURRENT batch only, not a history.
        assert_eq!(c.take_layer(10), 0x201);
    }

    #[test]
    fn texture_change_wraps_the_max_layer_like_the_csharp_uint() {
        // TileBatch.cs:435 — unchecked uint `_currentBatchKey.LayerStack + 1`
        // wraps u32::MAX to 0 instead of panicking under overflow checks.
        let mut c = BatchCursor::default();
        c.set_layer(u32::MAX);
        assert_eq!(c.take_layer(10), u32::MAX);
        assert_eq!(c.take_layer(11), 0);
        assert_eq!(c.take_layer(12), 1);
    }

    #[test]
    fn stable_sort_keeps_push_order_inside_a_batch() {
        // Three buckets: layer-2 texture 7, layer-2 texture 3, layer-3
        // texture 7. Within-bucket order must survive the sort.
        let keys = [
            sort_key(0x200, 7), // 0
            sort_key(0x200, 3), // 1
            sort_key(0x200, 7), // 2
            sort_key(0x300, 7), // 3
            sort_key(0x200, 3), // 4
        ];
        assert!(needs_reorder(&keys));
        assert_eq!(sorted_draw_order(&keys), vec![1, 4, 0, 2, 3]);
    }

    #[test]
    fn unlayered_ranges_are_the_identity_permutation() {
        // The frozen default: every sort key 0 keeps push order exactly.
        let keys = [0u64; 9];
        assert!(!needs_reorder(&keys));
        assert_eq!(sorted_draw_order(&keys), (0..9).collect::<Vec<u32>>());
        assert_eq!(sorted_draw_order(&[]), Vec::<u32>::new());
    }

    /// The reverse lookup's half-texel slack: `uv`'s `(x0+sx)/aw` round-trip
    /// can land one ulp below the sheet rect's stored `v.x/aw` — the low
    /// edges forgive that, the high edges stay exclusive so a boundary uv
    /// never lands in two sheets.
    #[test]
    fn sheet_containment_forgives_one_ulp_at_the_low_edges_only() {
        let atlas = (8192u32, 8192u32);
        let rect = [0.25, 0.5, 0.5, 0.75];
        let eps = 0.5 / 8192.0;
        // Inside, and exactly on the stored low edges.
        assert!(sheet_rect_contains(&rect, [0.25, 0.5], atlas));
        assert!(sheet_rect_contains(&rect, [0.3, 0.6], atlas));
        // One ulp below the low edge: still inside (the slack).
        let u_low = 0.25f32 - f32::EPSILON * 0.25;
        assert!(sheet_rect_contains(&rect, [u_low, 0.5], atlas));
        // A full half-texel below the low edge: outside (the slack bound).
        assert!(!sheet_rect_contains(&rect, [0.25 - eps * 1.5, 0.5], atlas));
        // The high edges are exclusive — no slack there.
        assert!(!sheet_rect_contains(&rect, [0.5, 0.6], atlas));
        assert!(!sheet_rect_contains(&rect, [0.3, 0.75], atlas));
    }

    /// The scan picks the lowest id on an (impossible) overlap and `None`
    /// when no sheet claims the uv — never `HashMap` iteration order.
    #[test]
    fn sheet_at_picks_the_lowest_id_and_reports_unknown() {
        let atlas = (100u32, 100u32);
        let a = [0.0, 0.0, 0.4, 0.4];
        let b = [0.2, 0.2, 0.6, 0.6]; // overlaps a on purpose
        let entries = [(7u32, &b), (3u32, &a)];
        // uv inside both: the lowest id (3, sheet a) wins regardless of the
        // entry order.
        assert_eq!(
            sheet_at(entries.iter().copied(), [0.3, 0.3], atlas),
            Some((3, a))
        );
        assert_eq!(
            sheet_at(entries.iter().copied().rev(), [0.3, 0.3], atlas),
            Some((3, a))
        );
        // Inside b only.
        assert_eq!(sheet_at(entries.iter().copied(), [0.5, 0.5], atlas), Some((7, b)));
        // Outside everything: None (the caller maps it to id 0).
        assert_eq!(sheet_at(entries.iter().copied(), [0.9, 0.9], atlas), None);
        assert_eq!(sheet_at(std::iter::empty(), [0.1, 0.1], atlas), None);
    }
}
