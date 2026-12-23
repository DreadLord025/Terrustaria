//! The dynamic item grid — W4-d82 (research/18b row 30):
//! `UIDynamicItemCollection<TEntry>`
//! (`GameContent/UI/Elements/UIDynamicItemCollection.cs:14-171`), the abstract
//! 44×44-slot grid `UICreativeItemGrid` (row 23) and the bestiary/creative
//! collections subclass. The port carries the *geometry + draw budget* as pure
//! code; the per-entry `DrawSlot` stays the subclass's seam.
//!
//! The grid centres its columns in the element rect, culls rows against the
//! parent `UIList`'s view area (`GetViewCullingArea`, `UIElement.cs:365-368`),
//! and budgets texture loads per frame: one slot per column for draws, four
//! per load for the prefetch pass (`:44-70`).
//!
//! W4-d83 (research/18b row 39): `UIItemIcon` (`UIItemIcon.cs:7-26`) — the
//! 32×32 single-item icon element whose whole draw is one context-31
//! `ItemSlot.DrawItemIcon` call.

/// `sizePerEntryX`/`sizePerEntryY` (`UIDynamicItemCollection.cs:20-22`).
pub const SLOT: i32 = 44;

/// `SnapPointName_ItemSlot` (`:12`) — the gamepad anchor name (gamepad unported).
pub const SNAP_POINT_NAME: &str = "DynamicItemCollectionSlot";

/// `DrawSelf`'s scale pin (`:41`): `Main.inventoryScale = 3465f / 4095f`.
pub fn inventory_scale() -> f32 {
    3465.0 / 4095.0
}

/// C# `int / int` truncates toward zero (unlike Rust floor-div for negatives).
fn cdiv(a: i32, b: i32) -> i32 {
    a / b
}

/// `UpdateSize` (`:165-170`): `_itemsPerLine = rect.Width / 44` (the rect is
/// `ToRectangle()`, so the width is already truncated), `MinHeight =
/// 44 * ceil(count / itemsPerLine)`. Returns `(items_per_line, min_height_px)`.
/// A width under 44 gives 0 columns: the C# divisions are float (`Count / 0f`
/// -> Infinity/NaN, `Ceiling` does not throw) and the unchecked float->int cast
/// yields an architecture-dependent `int.MinValue` (`44 * int.MinValue` wraps
/// to 0 on x64, -44 on ARM64); the port pins `(0, 0)` and the caller must not
/// lay out.
pub fn update_size(rect_w: f32, count: usize) -> (i32, f32) {
    let per_line = cdiv(rect_w as i32, SLOT);
    if per_line <= 0 {
        return (0, 0.0);
    }
    let rows = (count as f32 / per_line as f32).ceil();
    (per_line, (SLOT as f32) * rows)
}

/// `GetGridParameters` (`:85-102`) — the visible window. `rect` is the element's
/// `ToRectangle()` (truncated ints), `cull` the parent's view-culling rect.
/// Returns `(start_x, start_y, start_item_index, end_item_index)`.
pub fn grid_parameters(
    rect: [i32; 4],
    cull: [i32; 4],
    items_per_line: i32,
    count: usize,
) -> (i32, i32, i32, i32) {
    // `:89-90`: `int x = rectangle.Center.X;` — XNA's `Rectangle.Center.X`
    // is `X + Width / 2` (integer division, truncating toward zero) — then
    // `startX = x - (int)((float)(44 * _itemsPerLine) * 0.5f)`; `44 * perLine`
    // is even, so the integer half is the same value.
    let center_x = rect[0] + rect[2] / 2;
    let start_x = center_x - (SLOT * items_per_line) / 2;
    let mut start_y = rect[1];
    let mut start_index = 0i32;
    let mut end_index = count as i32;
    // `:89-91` — rows scrolled above the view's top: num is <= 0, the grid
    // shifts DOWN by -num rows and skips -num*perLine entries.
    let num = cdiv(rect[1].min(cull[1]) - cull[1], SLOT);
    start_y += -num * SLOT;
    start_index += -num * items_per_line;
    // `:92-96` — the view holds ceil(height/44) rows plus one spare row.
    let num2 = (cull[3] as f32 / SLOT as f32).ceil() as i32 * items_per_line;
    if end_index > num2 + start_index + items_per_line {
        end_index = num2 + start_index + items_per_line;
    }
    (start_x, start_y, start_index, end_index)
}

/// `GetItemSlotHitbox` (`:77-83`): slot `i`'s 44×44 rect in the visible window.
pub fn item_slot_hitbox(
    start_x: i32,
    start_y: i32,
    start_index: i32,
    i: i32,
    per_line: i32,
) -> [i32; 4] {
    let num = i - start_index;
    [
        start_x + num % per_line * SLOT,
        start_y + num / per_line * SLOT,
        SLOT,
        SLOT,
    ]
}

/// The `DrawSelf` budget walk (`:41-70`) as a pure plan. `loaded[i]` says the
/// entry's item texture is resident and `types[i]` is its `item.type` (the
/// key of `TextureAssets.Item[type].State`). Returns `(drawn, to_load)`: the
/// indices drawn this frame (hover flag computed by the caller per slot) and
/// the indices the prefetch pass requests (`LoadItem`, `:67`).
///
/// Pass 1 (`:44-57`): budget = `items_per_line`; each visible entry draws; an
/// unloaded texture costs one extra budget unit (`:48-51`); the walk breaks at
/// budget <= 0 *after* the draw. Pass 2 (`:58-70`): starting at `end_index`,
/// wrap through the whole list; each unloaded entry is queued and costs 4.
/// `LoadItem` requests with `ImmediateLoad` (`Main.cs:60717-60724`), so a type
/// requested earlier in the SAME pass is already non-zero when it repeats and
/// charges no budget again.
pub fn draw_plan(
    loaded: &[bool],
    types: &[i32],
    start_index: i32,
    end_index: i32,
    items_per_line: i32,
) -> (Vec<usize>, Vec<usize>) {
    let count = loaded.len();
    let mut budget = items_per_line;
    let mut drawn = Vec::new();
    // Per-TYPE resident state (`TextureAssets.Item[type].State != 0`): seeded
    // from `loaded`, then extended by pass 1's `DrawSlot` -> `LoadItem` with
    // `ImmediateLoad` (`:49-54`), so pass 2 sees the types pass 1 loaded.
    let mut resident: Vec<i32> = Vec::new();
    for i in start_index..end_index {
        let idx = i as usize;
        if idx >= count {
            break;
        }
        let ty = types.get(idx).copied().unwrap_or(-1 - idx as i32);
        if !resident.contains(&ty) {
            resident.push(ty);
            if !loaded[idx] {
                budget -= 1; // `:49-51`
            }
        }
        drawn.push(idx); // `:52` DrawSlot (loads the texture)
        if budget <= 0 {
            break; // `:55-58`
        }
    }
    let mut to_load = Vec::new();
    // `:66-70`: the C# reads `TextureAssets.Item[item.type].State == 0`; types
    // made resident by pass 1 or an earlier request in this pass are no longer
    // queued or charged.
    if count > 0 {
        for j in 0..count {
            if budget <= 0 {
                break; // `:62-65`
            }
            let idx = (j + end_index as usize) % count; // `:66`
            let ty = types.get(idx).copied().unwrap_or(-1 - idx as i32);
            // A missing `types` row uses a unique negative sentinel, so each
            // such entry still charges once.
            if !resident.contains(&ty) {
                resident.push(ty);
                if !loaded[idx] {
                    to_load.push(idx); // `:69` LoadItem
                    budget -= 4; // `:70`
                }
            }
        }
    }
    (drawn, to_load)
}

/// `UIItemIcon` (`GameContent/UI/Elements/UIItemIcon.cs:7-26`), research/18b
/// row 39 (W4-d83): a 32×32 element drawing one item icon. The item itself is
/// the caller's (the C# holds the live `Item`); this carries the ctor's size
/// pin, the `blackedOut` tint pick and the draw-centre call's parameters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ItemIconElement {
    /// `Width`/`Height` — `Set(32f, 0f)` both (`UIItemIcon.cs:16-17`).
    pub size: [f32; 2],
    /// `_blackedOut` (`:11`, ctor `:18`): the draw tint is Black, not White.
    pub blacked_out: bool,
}

impl ItemIconElement {
    /// The ctor (`:13-19`): 32×32, the blackout flag as given.
    pub fn new(blacked_out: bool) -> Self {
        Self {
            size: [32.0, 32.0],
            blacked_out,
        }
    }

    /// `DrawSelf`'s single call (`:21-25`):
    /// `ItemSlot.DrawItemIcon(_item, 31, sb, dimensions.Center(), _item.scale,
    /// 32f, _blackedOut ? Black : White)` — context 31, the float centre
    /// (`CalculatedStyle.cs:27`, no truncation), the item's own scale and the
    /// 32 px size limit (`slot.rs::draw_item_icon` pins the same limit).
    pub fn icon_draw(&self, rect: [f32; 4], item_scale: f32) -> ([f32; 2], f32, [u8; 4]) {
        let center = [rect[0] + rect[2] * 0.5, rect[1] + rect[3] * 0.5];
        let tint = if self.blacked_out {
            [0, 0, 0, 255] // `Color.Black`
        } else {
            [255, 255, 255, 255]
        };
        (center, item_scale, tint)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `UIItemIcon` (`UIItemIcon.cs:13-25`): 32×32 ctor, the centre is the
    /// float midpoint and the tint flips Black on the blackout flag.
    #[test]
    fn the_item_icon_pins_32_and_draws_context_31_at_the_centre() {
        let icon = ItemIconElement::new(false);
        assert_eq!(icon.size, [32.0, 32.0]);
        let (center, scale, tint) = icon.icon_draw([10.0, 20.0, 32.0, 32.0], 0.8);
        assert_eq!(center, [26.0, 36.0]);
        assert_eq!(scale, 0.8, "the item's own scale rides through (`:24`)");
        assert_eq!(tint, [255, 255, 255, 255]);
        // Odd sizes keep the half pixel — Center() is float (`:23-24`).
        let black = ItemIconElement::new(true);
        let (c2, _, t2) = black.icon_draw([0.0, 0.0, 31.0, 33.0], 1.0);
        assert_eq!(c2, [15.5, 16.5]);
        assert_eq!(t2, [0, 0, 0, 255], "blackedOut draws Color.Black (`:24`)");
    }

    /// `UpdateSize` (`:165-170`): 400 px holds 9 columns; 20 entries need 3 rows.
    #[test]
    fn the_size_pins_columns_and_min_height() {
        assert_eq!(update_size(400.0, 20), (9, 132.0));
        assert_eq!(update_size(440.0, 10), (10, 44.0));
        assert_eq!(
            update_size(43.9, 5),
            (0, 0.0),
            "under one column: no layout"
        );
        assert_eq!(inventory_scale(), 3465.0 / 4095.0);
    }

    /// `GetGridParameters` (`:85-102`): a 400-wide rect centred at x=300 with 9
    /// columns starts at 300 - 198 = 102; a view scrolled 88 px (2 rows) into
    /// the list skips 18 entries and shifts the grid down 88.
    #[test]
    fn the_grid_window_culls_and_centres() {
        let rect = [100, 0, 400, 400];
        let cull = [0, 88, 800, 200];
        let (sx, sy, si, ei) = grid_parameters(rect, cull, 9, 100);
        assert_eq!(sx, 300 - 198);
        assert_eq!(sy, 88);
        assert_eq!(si, 18);
        // ceil(200/44)=5 rows * 9 + 9 spare + 18 start = 72.
        assert_eq!(ei, 72);
        // Unscrolled: start at the rect top, index 0.
        let (sx2, sy2, si2, _) = grid_parameters(rect, [0, 0, 800, 200], 9, 100);
        assert_eq!((sx2, sy2, si2), (102, 0, 0));
        // c2506 — `:89-90`: `rectangle.Center.X` is XNA's integer
        // `X + Width / 2`; with X = -101, W = 5 → -101 + 2 = -99 (not the
        // float-centred -101 + 2.5 = -98.5 → -98), startX = -99 - 22 = -121.
        let (sx3, _, _, _) = grid_parameters([-101, 0, 5, 400], [0, 0, 800, 200], 1, 5);
        assert_eq!(sx3, -121);
    }

    /// `GetItemSlotHitbox` (`:77-83`): row-major 44 px cells.
    #[test]
    fn the_hitboxes_are_row_major_44_cells() {
        assert_eq!(item_slot_hitbox(102, 0, 0, 0, 9), [102, 0, 44, 44]);
        assert_eq!(item_slot_hitbox(102, 0, 0, 9, 9), [102, 44, 44, 44]);
        assert_eq!(item_slot_hitbox(102, 0, 0, 10, 9), [146, 44, 44, 44]);
    }

    /// The budget walk (`:44-70`): the budget only DROPS on an unloaded
    /// texture, so a fully loaded 12-slot page draws every slot (no break);
    /// the prefetch pass charges 4 per load from the starting budget.
    #[test]
    fn the_draw_budget_charges_loads() {
        let loaded = [true; 12];
        let types = [1i32; 12];
        let (drawn, to_load) = draw_plan(&loaded, &types, 0, 12, 3);
        assert_eq!(drawn, (0..12).collect::<Vec<_>>());
        assert!(to_load.is_empty());
        // Slot 1 unloaded: budget 3 → 2 at slot 1, never <= 0, so all draw;
        // DrawSlot loads slot 1's texture with ImmediateLoad (`:54`), so pass
        // 2 sees it resident and queues nothing.
        let mut l2 = [true; 12];
        l2[1] = false;
        let (d2, t2) = draw_plan(&l2, &types, 0, 12, 3);
        assert_eq!(d2, (0..12).collect::<Vec<_>>());
        assert!(
            t2.is_empty(),
            "pass 1 loaded slot 1; pass 2 loads nothing"
        );
        // An unloaded entry outside the pass-1 window is still prefetched.
        let mut l3 = [true; 12];
        l3[11] = false;
        let distinct: Vec<i32> = (0..12).collect();
        let (d3, t3) = draw_plan(&l3, &distinct, 0, 10, 9);
        assert_eq!(d3, (0..10).collect::<Vec<_>>());
        assert_eq!(t3, vec![11]);
    }

    /// c2507 — `:66-70`: `LoadItem` (`Main.cs:60717-60724`) uses
    /// `ImmediateLoad`, so `TextureAssets.Item[type].State` stops being 0 for
    /// the rest of the same prefetch pass: a duplicate item type neither
    /// re-queues nor charges the 4-unit budget again.
    #[test]
    fn c2507_duplicate_types_charge_the_prefetch_budget_once() {
        // `items_per_line = 9` → budget 9, start=end=0 so pass 1 draws nothing.
        // Types: 10,10,20,20,30,30 → unique loads at 0, 2, 4 (9→5→1→-3);
        // the old per-entry walk charged 4 for every slot (0,1,2).
        let loaded = [false; 6];
        let types = [10, 10, 20, 20, 30, 30];
        let (drawn, to_load) = draw_plan(&loaded, &types, 0, 0, 9);
        assert!(drawn.is_empty());
        assert_eq!(to_load, vec![0, 2, 4]);
        // A repeated type alone charges once and leaves the rest of the
        // budget untouched.
        let loaded2 = [false; 2];
        let types2 = [5, 5];
        let (_, t2) = draw_plan(&loaded2, &types2, 0, 0, 9);
        assert_eq!(t2, vec![0]);
        // Distinct types still queue every unloaded entry.
        let types3 = [5, 6];
        let (_, t3) = draw_plan(&loaded2, &types3, 0, 0, 9);
        assert_eq!(t3, vec![0, 1]);
    }
}
