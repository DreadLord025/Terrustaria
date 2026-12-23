//! The loadout buttons beside the equipment column — `Main.DrawLoadoutButtons`
//! (`Main.cs:43033-43089`). Three 32x32 buttons on the `Extra_259` sheet
//! (`Frame(3, 3, frameX, i)`: frameX 0 idle / 1 active / 2 hover-overlay,
//! frameY the loadout index), drawn at `screenWidth - 40` (anchor X
//! `screenWidth - 44`, width 4: `Main.cs:43045`, `:43049`, `:43058`), stacked
//! 36 px apart from `inventoryTop`. Hovering shows the `UI.LoadoutN` mouse text
//! and the `OurFavoriteColor` overlay; a left press-edge switches the set
//! (`Player.TrySwitchingLoadout`, `Player.cs:5658`). The hover state drives the
//! 12 cue through `Main.DoStatefulTickSound` (`Main.cs:3449-3471`). The per-button
//! `UILinkPointNavigator.SetPosition(312 + i, centre)` (`Main.cs:43086`) has no
//! consumer while the navigator is unported (see [`button_center`]).

use tr_render::SpriteRenderer;

use crate::assets;
use crate::ui::color;

/// `Main.cs:43052-43053`: `num5 = 32` (button size), `num6 = 4` (gap).
const BUTTON: f32 = 32.0;
const GAP: f32 = 4.0;
/// `Main.cs:42103`: `Main.inventoryScale = 0.85f`.
const INVENTORY_SCALE: f32 = 0.85;

/// `Main.DrawLoadoutButtons`'s row count (`Main.cs:43035-43044`):
/// `int num = 10; if (!demonHeartSlotAvailable) num--; if (!masterModeSlotAvailable) num--;`
/// — the live flags are `ExtraAccessoryShow::of(player).demon_heart`/`.master`
/// (`ui/inventory.rs:173-192`, `Main.cs:42470-42471`).
pub fn row_count(demon_heart_slot_available: bool, master_mode_slot_available: bool) -> i32 {
    let mut num = 10;
    if !demon_heart_slot_available {
        num -= 1;
    }
    if !master_mode_slot_available {
        num -= 1;
    }
    num
}

/// `Main.cs:43045-43049`: the button column's anchor rectangle —
/// `x = screenWidth - 58 + 14`, `y = inventoryTop - 2 + 2`, width 4, height
/// `rows * 56 * inventoryScale` (`rows` is [`row_count`]). The buttons hang off
/// its right edge.
fn anchor_rect(screen_w: f32, base_y: f32, rows: i32) -> [f32; 4] {
    let x = screen_w - 58.0 + 14.0;
    let num2 = (base_y - 2.0) as i32 as f32; // `+ 0f * inventoryScale`
    let num3 = (base_y - 2.0 + (rows as f32 * 56.0) * INVENTORY_SCALE) as i32 as f32;
    [x, num2 + 2.0, 4.0, num3 - num2]
}

/// `Main.cs:43056-43058`: button `i`'s rect — `(rectangle.X + rectangle.Width,
/// rectangle.Y + (num5 + num6) * i, 32, num5)`. `rows` is [`row_count`]; the
/// visible rects read only the anchor's X/Y/Width, so only its height follows
/// the extra-accessory rows.
pub fn button_rect(screen_w: f32, base_y: f32, rows: i32, i: usize) -> [f32; 4] {
    let a = anchor_rect(screen_w, base_y, rows);
    [
        a[0] + a[2],
        a[1] + (BUTTON + GAP) * i as f32,
        BUTTON,
        BUTTON,
    ]
}

/// `rectangle2.Contains(Main.MouseScreen.ToPoint()) &&
/// !PlayerInput.IgnoreMouseInterface` (`Main.cs:43063`): `Rectangle.Contains`
/// excludes the right/bottom edges and `ToPoint()` truncates the mouse to
/// integers; `None` while the interface ignores the mouse. `rows` is
/// [`row_count`].
pub fn button_hit_rows(
    screen_w: f32,
    base_y: f32,
    rows: i32,
    mouse: [f32; 2],
    ignore_mouse_interface: bool,
) -> Option<usize> {
    if ignore_mouse_interface {
        return None;
    }
    let (mx, my) = (mouse[0] as i32, mouse[1] as i32);
    for i in 0..3 {
        let r = button_rect(screen_w, base_y, rows, i);
        let (rx, ry) = (r[0] as i32, r[1] as i32);
        if mx >= rx && mx < rx + r[2] as i32 && my >= ry && my < ry + r[3] as i32 {
            return Some(i);
        }
    }
    None
}

/// [`button_hit_rows`] with the row count, mouse and
/// `PlayerInput.IgnoreMouseInterface` supplied by the caller (the live
/// `ExtraAccessoryShow::of(player)` flags give `rows`).
pub fn button_hit(
    screen_w: f32,
    base_y: f32,
    rows: i32,
    mouse: [f32; 2],
    ignore_mouse_interface: bool,
) -> Option<usize> {
    button_hit_rows(screen_w, base_y, rows, mouse, ignore_mouse_interface)
}

/// `ItemSlot.ShiftHueByLoadout` (`ItemSlot.cs:2835-2838`):
/// `(hue + loadoutIndex / 8f) % 1f`.
pub fn shift_hue_by_loadout(hue: f32, loadout_index: usize) -> f32 {
    (hue + loadout_index as f32 / 8.0) % 1.0
}

/// `ItemSlot.GetLoadoutColor` (`ItemSlot.cs:2840-2843`):
/// `Main.hslToRgb(ShiftHueByLoadout(0.41f, i), 0.7f, 0.5f)`.
pub fn loadout_color(loadout_index: usize) -> [u8; 4] {
    color::hsl_to_rgb(shift_hue_by_loadout(0.41, loadout_index) as f64, 0.7, 0.5, 255)
}

/// `Utils.Frame(3, 3, frameX, frameY)` (`Utils.cs:1381`) over the `Extra_259`
/// sheet, drawn centred in `rect` at scale 1 (`Main.cs:43079-43085`).
fn draw_button_frame(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    sheet: &tr_render::SheetRect,
    rect: [f32; 4],
    frame_x: u32,
    frame_y: u32,
    tint: [f32; 4],
) {
    let w = sheet.width / 3;
    let h = sheet.height / 3;
    let x0 = sheet.x + frame_x * w;
    let y0 = sheet.y + frame_y * h;
    let (aw, ah) = (lookups.atlas_size.0 as f32, lookups.atlas_size.1 as f32);
    let uv = [
        x0 as f32 / aw,
        y0 as f32 / ah,
        (x0 + w) as f32 / aw,
        (y0 + h) as f32 / ah,
    ];
    // `rectangle2.Center - rectangle3.Size() / 2` (origin = half the frame,
    // scale 1) — the frame's native size centred in the 32x32 rect.
    let cx = rect[0] + rect[2] * 0.5;
    let cy = rect[1] + rect[3] * 0.5;
    r.push_ui_sprite(
        [cx - w as f32 * 0.5, cy - h as f32 * 0.5],
        [w as f32, h as f32],
        uv,
        tint,
    );
}

/// `Main.DrawLoadoutButtons` (`Main.cs:43033-43089`): the three buttons. The
/// base frame is drawn in `Color.White` (`:43080`); a hovered button overlays
/// frame 2 in `Main.OurFavoriteColor` (`:43083-43084`) only while
/// `!PlayerInput.IgnoreMouseInterface` (`:43063`). Returns the hovered index
/// (`state`, -1 = none) for `DoStatefulTickSound` (`:43088`). The
/// `UILinkPointNavigator.SetPosition(312 + i, centre)` call (`:43086`) awaits
/// the unported navigator; [`button_center`] exposes the centres for it.
#[allow(clippy::too_many_arguments)]
pub fn draw(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    screen_w: f32,
    base_y: f32,
    rows: i32,
    current_loadout: usize,
    mouse: [f32; 2],
    ignore_mouse_interface: bool,
) -> i32 {
    draw_rows(
        r,
        lookups,
        screen_w,
        base_y,
        rows,
        current_loadout,
        mouse,
        ignore_mouse_interface,
    )
}

/// [`draw`] with the C# row count (`rows` = [`row_count`] from the live
/// `ExtraAccessoryShow` flags) and `ignore_mouse_interface` =
/// `PlayerInput.IgnoreMouseInterface` (`Main.cs:43063`).
#[allow(clippy::too_many_arguments)]
pub fn draw_rows(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    screen_w: f32,
    base_y: f32,
    rows: i32,
    current_loadout: usize,
    mouse: [f32; 2],
    ignore_mouse_interface: bool,
) -> i32 {
    let Some(sheet) = lookups.extra_259 else {
        return -1;
    };
    let hovered = button_hit_rows(screen_w, base_y, rows, mouse, ignore_mouse_interface);
    for i in 0..3usize {
        let rect = button_rect(screen_w, base_y, rows, i);
        let frame_x = if i == current_loadout { 1 } else { 0 };
        draw_button_frame(r, lookups, &sheet, rect, frame_x, i as u32, [1.0; 4]);
        if hovered == Some(i) {
            // `Main.OurFavoriteColor = (255, 231, 69)` (`Main.cs:892`).
            draw_button_frame(
                r,
                lookups,
                &sheet,
                rect,
                2,
                i as u32,
                color::tint([255, 231, 69, 255]),
            );
        }
    }
    hovered.map_or(-1, |i| i as i32)
}

/// `rectangle2.Center.ToVector2()` — the loadout button `i`'s centre, the
/// position `UILinkPointNavigator.SetPosition(312 + i, ...)` registers each
/// frame (`Main.cs:43086`).
pub fn button_center(screen_w: f32, base_y: f32, rows: i32, i: usize) -> [f32; 2] {
    let r = button_rect(screen_w, base_y, rows, i);
    [r[0] + r[2] * 0.5, r[1] + r[3] * 0.5]
}

/// The hovered button's `UI.LoadoutN` mouse text (`Main.cs:43070`,
/// `Language.GetTextValue("UI.Loadout" + (i + 1))`).
pub fn hover_label(i: usize) -> String {
    crate::lang::text(&format!("UI.Loadout{}", i + 1))
}

/// `ItemSlot.canLoadoutShareAt` (`ItemSlot.cs:367-371`): the equip contexts
/// 8/9/10/11/12 (armour, vanity, accessories, vanity accessories, dye) carry
/// the loadout-share flag in place of the grid favourite.
pub fn can_loadout_share_at(context: i32) -> bool {
    matches!(context, 8 | 9 | 10 | 11 | 12)
}

/// The share-badge sheet's slot in `Lookups::loadout_share_badges`
/// (`ItemSlot.cs:2737`/`:2746`): the live-item badge is
/// `(int)MathHelper.Clamp(310 + num18, 310, 312)` with `num18 =
/// CurrentLoadoutIndex` (`:2471`); the shared-ghost badge is
/// `(int)MathHelper.Clamp(313 + num16, 313, 315)` with `num16 =
/// sharedFromLoadout` (`:2466`). The port's table indexes 0..5 = Extra_310..315,
/// so the clamp's upper bound is the `min(2)` here (the indices are 0..2 by
/// construction — the lower bound is a no-op).
pub fn share_badge_index(loadout: usize, ghost: bool) -> usize {
    let i = loadout.min(2);
    if ghost { 3 + i } else { i }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// W4-g55 — the button geometry at 1280x720, `inventoryTop = 174`:
    /// anchor `x = 1280 - 58 + 14 = 1236`, button `x = 1236 + 4 = 1240`,
    /// `y = 174 + 36*i`, 32x32 (`Main.cs:43045-43058`).
    #[test]
    fn w4_g55_the_button_rects_match_the_csharp_layout() {
        let r0 = button_rect(1280.0, 174.0, 8, 0);
        assert_eq!(r0, [1240.0, 174.0, 32.0, 32.0]);
        let r1 = button_rect(1280.0, 174.0, 8, 1);
        assert_eq!(r1, [1240.0, 210.0, 32.0, 32.0]);
        let r2 = button_rect(1280.0, 174.0, 8, 2);
        assert_eq!(r2, [1240.0, 246.0, 32.0, 32.0]);
    }

    /// c2519 (a02-077) — `DrawLoadoutButtons`'s `num` (`Main.cs:43035-43044`):
    /// `int num = 10; if (!demonHeartSlotAvailable) num--; if
    /// (!masterModeSlotAvailable) num--;` with the live `ExtraAccessoryShow`
    /// flags (`ui/inventory.rs:173-192`). The anchor height `num3 - num2`
    /// (`Main.cs:43046-43049`) is `(int)(inventoryTop - 2 + num * 56 *
    /// 0.85) - (inventoryTop - 2)` → 380/428/476 at `inventoryTop = 174`.
    #[test]
    fn c2519_row_count_follows_the_live_extra_accessory_flags() {
        assert_eq!(row_count(false, false), 8);
        assert_eq!(row_count(true, false), 9);
        assert_eq!(row_count(false, true), 9);
        assert_eq!(row_count(true, true), 10);
        for (rows, h) in [(8, 380.0), (9, 428.0), (10, 476.0)] {
            let a = anchor_rect(1280.0, 174.0, rows);
            assert_eq!(a[3], h, "rows={rows}");
        }
        // The visible button rects read only the anchor's X/Y/Width, so they
        // are rows-independent (`Main.cs:43058`).
        assert_eq!(button_rect(1280.0, 174.0, 10, 2), [1240.0, 246.0, 32.0, 32.0]);
    }

    /// W4-g55 — the hit test picks the button under the pointer and excludes
    /// the right/bottom edges (`Rectangle.Contains`).
    #[test]
    fn w4_g55_the_hit_test_picks_the_hovered_button() {
        assert_eq!(button_hit(1280.0, 174.0, 8, [1240.0, 180.0], false), Some(0));
        assert_eq!(button_hit(1280.0, 174.0, 8, [1240.0, 215.0], false), Some(1));
        assert_eq!(button_hit(1280.0, 174.0, 8, [1240.0, 250.0], false), Some(2));
        assert_eq!(button_hit(1280.0, 174.0, 8, [1200.0, 180.0], false), None);
        // The right/bottom edges are excluded (the rect is 1240..1272).
        assert_eq!(button_hit(1280.0, 174.0, 8, [1272.0, 180.0], false), None);
        assert_eq!(button_hit(1280.0, 174.0, 8, [1240.0, 206.0], false), None);
        // `!PlayerInput.IgnoreMouseInterface` (`Main.cs:43063`): the gate
        // suppresses the hit even on a button.
        assert_eq!(button_hit(1280.0, 174.0, 8, [1240.0, 180.0], true), None);
        // `MouseScreen.ToPoint()` truncates: the right edge is an integer.
        assert_eq!(button_hit(1280.0, 174.0, 8, [1271.9, 180.9], false), Some(0));
        // The live row count never moves the visible rects (`Main.cs:43058`).
        assert_eq!(button_hit(1280.0, 174.0, 10, [1240.0, 180.0], false), Some(0));
        // `Main.cs:43086`: link point `312 + i` sits at the button centre.
        assert_eq!(button_center(1280.0, 174.0, 8, 0), [1256.0, 190.0]);
        assert_eq!(button_center(1280.0, 174.0, 8, 2), [1256.0, 262.0]);
    }

    /// W4-g55 — `GetLoadoutColor` shifts the 0.41 hue by `i/8`
    /// (`ItemSlot.cs:2835-2843`); the three buttons are distinct colours.
    #[test]
    fn w4_g55_the_loadout_colours_shift_the_hue() {
        assert_eq!(shift_hue_by_loadout(0.41, 0), 0.41);
        assert!((shift_hue_by_loadout(0.41, 1) - 0.535).abs() < 1e-6);
        assert!((shift_hue_by_loadout(0.41, 2) - 0.66).abs() < 1e-6);
        let c0 = loadout_color(0);
        let c1 = loadout_color(1);
        let c2 = loadout_color(2);
        assert_ne!(c0, c1);
        assert_ne!(c1, c2);
        assert_eq!(c0[3], 255);
    }

    /// W4-g55 — the share-badge sheet pick (`ItemSlot.cs:2737`/`:2746`):
    /// the live-item badge is Extra_310+CurrentLoadoutIndex (table 0..2),
    /// the shared-ghost badge Extra_313+sharedFromLoadout (table 3..5);
    /// both clamp at the 3-loadout bound (`MathHelper.Clamp`).
    #[test]
    fn w4_g55_the_share_badge_sheets_follow_the_loadout_index() {
        for i in 0..3 {
            assert_eq!(share_badge_index(i, false), i, "Extra_{}", 310 + i);
            assert_eq!(share_badge_index(i, true), 3 + i, "Extra_{}", 313 + i);
        }
        // The Clamp upper bound (310+num18 <= 312, 313+num16 <= 315).
        assert_eq!(share_badge_index(7, false), 2);
        assert_eq!(share_badge_index(7, true), 5);
    }
}
