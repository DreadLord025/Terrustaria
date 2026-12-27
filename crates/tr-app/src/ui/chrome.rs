//! Inventory chrome: the equipment page tabs, the defence counter, the guide/craft
//! text, the PVP/team icons and the hotbar-lock icon.
//!
//! Ported from `Main.DrawPageIcons` (`Main.cs:43920`), `Main.DrawDefenseCounter`
//! (`Main.cs:43233`), `Main.DrawGuideCraftText` (`Main.cs:43310`),
//! `Main.DrawPVPIcons` (`Main.cs:43787`) and `Main.DrawHotbarLockIcon`
//! (`Main.cs:43612`). Every literal mirrors the cited line; `Frame(cols, rows,
//! frameX, frameY)` follows `Utils.Frame` (`Utils.cs:1356`): integer cell sizes
//! `tex.Width / horizontalFrames`, `tex.Height / verticalFrames`.

use std::cell::Cell;

use glam::Vec2;
use tr_render::{SheetRect, SpriteRenderer};

use super::text::{hud_text, hud_text_width, line_height};
use crate::assets;

/// `Main.OurFavoriteColor = new Color(255, 231, 69)` (`Main.cs:892`): the glow
/// behind a hovered page tab (`Main.cs:43932,43944,43956`).
const FAVORITE: [f32; 4] = [255.0 / 255.0, 231.0 / 255.0, 69.0 / 255.0, 1.0];
const WHITE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
/// `Color.Red` (`Main.cs:43958`): the capture-mode tab while `CaptureModeDisabled`.
const RED: [f32; 4] = [1.0, 0.0, 0.0, 1.0];

/// A sheet sub-frame: its atlas UV plus the frame's native (unscaled) size.
#[derive(Clone, Copy)]
struct Frame {
    uv: [f32; 4],
    w: f32,
    h: f32,
}

/// `Utils.Frame(horizontalFrames, verticalFrames, frameX, frameY)` (`Utils.cs:1356`):
/// `num = tex.Width / horizontalFrames`, `num2 = tex.Height / verticalFrames`,
/// rect = `(num * frameX, num2 * frameY, num, num2)` (integer division).
fn frame(rect: &SheetRect, atlas: (u32, u32), cols: u32, rows: u32, fx: u32, fy: u32) -> Frame {
    let w = rect.width / cols.max(1);
    let h = rect.height / rows.max(1);
    let x0 = rect.x + fx * w;
    let y0 = rect.y + fy * h;
    Frame {
        uv: [
            x0 as f32 / atlas.0 as f32,
            y0 as f32 / atlas.1 as f32,
            (x0 + w) as f32 / atlas.0 as f32,
            (y0 + h) as f32 / atlas.1 as f32,
        ],
        w: w as f32,
        h: h as f32,
    }
}

/// A whole sheet drawn at its native size (no frame grid): the accessory
/// visible/hidden ticks (`Main.cs:42549` — `spriteBatch.Draw(value3, new
/// Vector2(num44, num45), Color.White * 0.7f)`).
pub fn sheet_frame(rect: &SheetRect, atlas: (u32, u32)) -> ([f32; 4], f32, f32) {
    let f = frame(rect, atlas, 1, 1, 0, 0);
    (f.uv, f.w, f.h)
}

// ---------------------------------------------------------------------------
// Page icons — `Main.DrawPageIcons` (`Main.cs:43920-44002`)
// ---------------------------------------------------------------------------

/// The three tab anchors. Tab order is 2 (misc/equipment), 1 (housing),
/// 3 (camera), matching the draw/click order in the original.
const PAGE_TABS: [i32; 3] = [2, 1, 3];

/// `Main.cs:43923-43924`: `vector = (screenWidth - 162, yPos); vector.X += 82f`
/// → the first tab is at `screenWidth - 80`, each following tab `- 48`.
pub fn page_tab_x(screen_w: f32, index: usize) -> f32 {
    (screen_w - 162.0 + 82.0) - index as f32 * 48.0
}

/// `Main.cs:43925,43937,43949`: the `UI/DisplaySlots_*` sheet for a tab, honouring
/// the currently selected equipment page.
fn page_icon_index(tab: i32, equip_page: i32) -> usize {
    match tab {
        2 => {
            if equip_page == 2 {
                3
            } else {
                2
            }
        } // EquipPage[(EquipPage == 2) ? 3 : 2]
        1 => {
            if equip_page == 1 {
                5
            } else {
                4
            }
        } // [(EquipPage == 1) ? 5 : 4]
        _ => {
            if equip_page == 3 {
                10
            } else {
                8
            }
        } // [(EquipPage == 3) ? 10 : 8]
    }
}

/// The hover glow sheet for a tab (`DisplaySlots_6`/`_7`/`_9`).
fn page_highlight_index(tab: i32) -> usize {
    match tab {
        2 => 6,
        1 => 7,
        _ => 9,
    }
}

/// `Main.DrawPageIcons` (`Main.cs:43920`): the three equipment-page tabs at
/// `screenWidth - 80 / -128 / -176`, `y = yPos`, scale `0.9`. Returns the hovered
/// tab number (1/2/3) or `None`.
///
/// The `Main.mouseItem.stack < 1 (|| dye > 0)` guards and
/// `!PlayerInput.IgnoreMouseInterface` (`Main.cs:43926,43938,43950`) gate both
/// the hover highlight and the tab, exactly like [`page_tab_hit`].
/// `Main.CaptureModeDisabled` (`Main.cs:43954-43958`): while set, tab 3 draws
/// no `DisplaySlots_9` highlight and its icon is tinted `Color.Red` instead of
/// `Color.White`. `mouse` is an added trailing parameter (UI coordinates). K10-27.
#[allow(clippy::too_many_arguments)]
pub fn draw_page_icons(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    screen: Vec2,
    equip_page: i32,
    y_pos: f32,
    mouse: Vec2,
    mouse_item: (u16, u32),
    has_dye: bool,
    capture_mode_disabled: bool,
    ignore_mouse_interface: bool,
) -> Option<i32> {
    let mut hovered = None;
    let (_, count) = mouse_item;
    for (i, &tab) in PAGE_TABS.iter().enumerate() {
        let x = page_tab_x(screen.x, i);
        let Some(rect) = lookups.page_icons[page_icon_index(tab, equip_page)] else {
            continue;
        };
        // `Collision.CheckAABBvAABBCollision(vector, value.Size(), mouse, Vec2.One)`
        // (`Main.cs:43926`): the *native* (unscaled) tab rectangle at (x, yPos).
        let geom = mouse.x >= x
            && mouse.x < x + rect.width as f32
            && mouse.y >= y_pos
            && mouse.y < y_pos + rect.height as f32;
        // The same per-tab `Main.mouseItem` gate the click table applies
        // (`:43926`/`:43938`/`:43950`): a populated cursor draws no highlight;
        // `!PlayerInput.IgnoreMouseInterface` suppresses it while using an item.
        let gate = match tab {
            2 => count == 0 || has_dye,
            _ => count == 0,
        };
        let hit = geom && gate && !ignore_mouse_interface;
        if hit {
            hovered = Some(tab);
        }
        // Highlight first, then the icon (`Main.cs:43932-43934` etc): tab 3's
        // glow is skipped while `CaptureModeDisabled` (`:43954`).
        if hit && !(tab == 3 && capture_mode_disabled) {
            if let Some(hl) = lookups.page_icons[page_highlight_index(tab)] {
                // Origin `new Vector2(2f)` for tabs 2/1, `Vector2.Zero` for tab 3.
                let o = if tab == 3 { 0.0 } else { 2.0 };
                let f = frame(&hl, lookups.atlas_size, 1, 1, 0, 0);
                r.push_ui_sprite(
                    [x - o * 0.9, y_pos - o * 0.9],
                    [f.w * 0.9, f.h * 0.9],
                    f.uv,
                    FAVORITE,
                );
            }
        }
        let f = frame(&rect, lookups.atlas_size, 1, 1, 0, 0);
        // `Main.cs:43958`: tab 3 is `Color.Red` while `CaptureModeDisabled`.
        let tint = if tab == 3 && capture_mode_disabled {
            RED
        } else {
            WHITE
        };
        r.push_ui_sprite([x, y_pos], [f.w * 0.9, f.h * 0.9], f.uv, tint);
    }
    hovered
}

thread_local! {
    /// `Main.equipPageMouseOver` (`Main.cs:1422`, reset to `-1` at `:3443`):
    /// the last hovered page tab the `DoStatefulTickSound` int overload
    /// (`:3461-3471`, fed at `:42241`) latches. The fixed `draw_hud` seam carries no per-hover
    /// state, so the latch is parked beside the draw like `ui/bars.rs`.
    static EQUIP_PAGE_MOUSE_OVER: Cell<i32> = const { Cell::new(-1) };
    /// `Main.mapStyleMouseOver` (`Main.cs:41055-41126`'s
    /// `DoStatefulTickSound(ref Main.mapStyleMouseOver, state)` at `:41126`):
    /// the map-style icon row's hover latch, reset with the page latch when
    /// the inventory closes.
    static MAP_STYLE_MOUSE_OVER: Cell<i32> = const { Cell::new(-1) };
}

/// `Main.DoStatefulTickSound(ref int flag, int state)` (`Main.cs:3461-3471`):
/// the latch updates on every change and the 12 cue fires on any state but
/// `-1` (leaving the row is silent, moving between tabs is not).
pub fn stateful_tick_i32(flag: &mut i32, state: i32) -> bool {
    if *flag == state {
        return false;
    }
    *flag = state;
    *flag != -1
}

/// `Main.DoStatefulTickSound(ref Main.equipPageMouseOver, num22)`
/// (`Main.cs:42241`): fed `DrawPageIcons`' return (`:42240`), reports whether the
/// caller plays `PlaySound(12)`.
pub fn page_hover_tick(hovered: Option<i32>) -> bool {
    EQUIP_PAGE_MOUSE_OVER.with(|flag| {
        let mut state = flag.get();
        let tick = stateful_tick_i32(&mut state, hovered.unwrap_or(-1));
        flag.set(state);
        tick
    })
}

/// `Main.equipPageMouseOver = -1` (`Main.cs:3443`, inside the inventory reset):
/// the latch must not survive a closed inventory, otherwise re-opening with the
/// cursor on the same tab would suppress the `PlaySound(12)` enter tick.
/// `Main.mapStyleMouseOver` rides the same reset — `DrawInventory` is the only
/// place either latch is fed.
/// The caller (the HUD's closed-inventory branch) owns the trigger.
pub fn reset_equip_page_hover() {
    EQUIP_PAGE_MOUSE_OVER.with(|flag| flag.set(-1));
    MAP_STYLE_MOUSE_OVER.with(|flag| flag.set(-1));
}

/// `Main.DrawPageIcons`' hit test (`Main.cs:43926`, `:43938`, `:43950`): the
/// tab rectangle is the *native* (unscaled) `EquipPage` sheet at
/// `(page_tab_x(..), yPos)`, and each tab carries its own mouse-item gate:
///
/// * tab 2 — `Main.mouseItem.stack < 1 || Main.mouseItem.dye > 0` (`:43926`),
/// * tab 1 — `Main.mouseItem.stack < 1` (`:43938`),
/// * tab 3 — `Main.mouseItem.stack < 1` (`:43950`).
///
/// All three also require `!PlayerInput.IgnoreMouseInterface` (`:43926`,
/// `:43938`, `:43950`), passed as `ignore_mouse_interface`.
///
/// `mouse_item` is `(kind, count)`; the `dye > 0` half of tab 2's gate is the
/// caller's `has_dye` (the held stack's `Item.dye > 0`).
#[allow(clippy::too_many_arguments)]
pub fn page_tab_hit(
    screen: Vec2,
    y_pos: f32,
    mouse: Vec2,
    mouse_item: (u16, u32),
    has_dye: bool,
    sizes: [(f32, f32); 3],
    ignore_mouse_interface: bool,
) -> Option<i32> {
    if ignore_mouse_interface {
        return None;
    }
    let (_, count) = mouse_item;
    for (i, &tab) in PAGE_TABS.iter().enumerate() {
        let x = page_tab_x(screen.x, i);
        // `Collision.CheckAABBvAABBCollision` against `value.Size()` at `vector`:
        // a half-open native rect (the sheet size, drawn at 0.9).
        let (w, h) = sizes[i];
        let hit = mouse.x >= x && mouse.x < x + w && mouse.y >= y_pos && mouse.y < y_pos + h;
        if !hit {
            continue;
        }
        let gate = match tab {
            2 => count == 0 || has_dye,
            _ => count == 0,
        };
        if gate {
            return Some(tab);
        }
    }
    None
}

/// The three tab sheets' native sizes, for [`page_tab_hit`]. `Main.cs:43925`,
/// `:43937`, `:43949` read `TextureAssets.EquipPage` at fixed indices for each
/// tab, and every state of one tab shares its size, so the plain form is used.
pub fn page_tab_sizes(lookups: &assets::Lookups) -> [(f32, f32); 3] {
    let pick = |i: usize| {
        lookups.page_icons[i]
            .map(|s| (s.width as f32, s.height as f32))
            .unwrap_or((0.0, 0.0))
    };
    [pick(2), pick(4), pick(8)]
}

/// The click arm of `Main.DrawPageIcons` (`Main.cs:43963-43993`): the newly
/// selected page, or `None` when the press is not a page switch.
///
/// The C# toggles: pressing the already-selected tab falls back to page 0
/// (`:43982-43989`), otherwise the pressed tab becomes the selection. Tab 3 is
/// the capture-mode entry (`:43966-43981`) and is **not** a page switch, so it
/// returns `None` here — the capture-mode arm itself runs in
/// `App::handle_inventory_clicks` before this call.
pub fn page_tab_click(tab: i32, selected: i32) -> Option<i32> {
    if tab == 3 {
        return None;
    }
    Some(if selected == tab { 0 } else { tab })
}

/// `ItemSlot.SelectEquipPage` (`UI/ItemSlot.cs:4657-4687`): the page the held item
/// forces, or `-1` for "no opinion" — in which case `Main.cs:43996-44000` falls
/// back to `Main.EquipPageSelected`.
///
/// Arm order, first match wins (`ItemSlot.cs:4660-4685`): air (`:4660` → `-1`),
/// `Main.projHook[item.shoot]` (`:4662` → 2), `mountType != -1` (`:4666` → 2),
/// `vanityPet` (`:4670` → 2), `lightPet` (`:4674` → 2), `dye > 0` with
/// `EquipPageSelected == 1` (`:4678` → 0), then armour / accessory
/// (`:4682-4685` → 0).
pub fn select_equip_page(kind: u16, count: u32, selected: i32) -> i32 {
    if count == 0 || kind == 0 {
        return -1; // `item.IsAir` (`:4660`)
    }
    let Some(d) = crate::itemdata::ITEMS.get(kind as usize) else {
        return -1; // out of range: C# clamps `type >= ItemID.Count` to air (`Item.SetDefaults`)
    };
    if let Some(shoot) = d.projectile {
        if crate::projectile_id::is_hook_projectile(shoot as i32) {
            return 2; // `Main.projHook[item.shoot]` (`:4662`)
        }
    }
    if d.mount_type != -1 {
        return 2; // `item.mountType` (`:4666`)
    }
    if d.buff_type > 0 && crate::buffs::is_vanity_pet(d.buff_type) {
        return 2; // `Main.vanityPet[item.buffType]` (`:4670`)
    }
    if d.buff_type > 0 && crate::buffs::is_light_pet(d.buff_type) {
        return 2; // `Main.lightPet[item.buffType]` (`:4674`)
    }
    if d.dye > 0 && selected == 1 {
        return 0; // `item.dye > 0 && Main.EquipPageSelected == 1` (`:4678`)
    }
    if d.head_slot != -1 || d.body_slot != -1 || d.leg_slot != -1 || d.accessory {
        return 0; // `:4682-4685`
    }
    -1
}

// ---------------------------------------------------------------------------
// Defence counter — `Main.DrawDefenseCounter` (`Main.cs:43233-43308`)
// ---------------------------------------------------------------------------

/// `Main.cs:43235`: the shield's top-left anchor is the inventory origin shifted by
/// `- 10 - 47 - 47 - 14`, and vertically by half the `Inventory_Back` sheet height.
fn defense_shield_pos(x: f32, y: f32, back_height: f32) -> Vec2 {
    Vec2::new(x - 10.0 - 47.0 - 47.0 - 14.0, y + back_height * 0.5)
}

/// `Main.cs:43266` (`legendaryModeColor = Color.LimeGreen`, `Main.cs:990`):
/// `Color.Lerp(legendaryModeColor, legendaryModeColor * 0.8f, sin)`. `Color *
/// float` scales ALL four channels before its byte cast (`A = (byte)(255 *
/// 0.8f) = 204`) and `Color.Lerp` clamps the amount and lerps every channel —
/// alpha included (`ui::color::lerp`) — so the pulse swings the alpha between
/// 255 (`sin <= 0`) and 204 (`sin = 1`) as well as the RGB, instead of a
/// pinned 1.0. Returns the normalised renderer tint.
#[cfg(test)]
fn legendary_defense_tint(t: f32) -> [f32; 4] {
    super::color::tint(legendary_defense_bytes(t))
}

/// The byte-space colour of the legendary pulse (`Main.cs:43266`) before the
/// `color *= fade` multiply (`Color * float` truncates each byte channel).
fn legendary_defense_bytes(t: f32) -> [u8; 4] {
    let lime = [50, 205, 50, 255]; // `Color.LimeGreen`
    let dim = [40, 164, 40, 204]; // `lime * 0.8f` (every channel truncated)
    super::color::lerp(lime, dim, t.clamp(0.0, 1.0))
}

/// `Main.cs:43285` (`DrawDefenseCounter`): `Utils.CenteredRectangle(vector,
/// rectangle.Size()).Contains(new Point(mouseX, mouseY))` gated on
/// `!PlayerInput.IgnoreMouseInterface`. `vector` is the shield anchor
/// [`defense_shield_pos`]; the box is the UNSCALED `Frame(3, 2)` cell around
/// it and `Rectangle.Contains` is half-open on the far edges over the integer
/// pointer. Shared by the draw's hover text and `App::mouse_interface_now`'s
/// `mouseInterface` claim (A08-0022). Missing sheet: nothing to hover.
pub fn defense_shield_hit(
    lookups: &assets::Lookups,
    x: f32,
    y: f32,
    mouse: Vec2,
    ignore_mouse_interface: bool,
) -> bool {
    if ignore_mouse_interface {
        return false;
    }
    let Some(rect) = lookups.ui_defense_shield.as_ref() else {
        return false;
    };
    let back_h = lookups
        .ui_back
        .as_ref()
        .map(|s| s.height as f32)
        .unwrap_or(52.0);
    let pos = defense_shield_pos(x, y, back_h);
    let fw = (rect.width / 3) as i32;
    let fh = (rect.height / 2) as i32;
    let rx = (pos.x - fw as f32 * 0.5) as i32;
    let ry = (pos.y - fh as f32 * 0.5) as i32;
    let mx = mouse.x as i32;
    let my = mouse.y as i32;
    mx >= rx && mx < rx + fw && my >= ry && my < ry + fh
}

/// `Main.DrawDefenseCounter` (`Main.cs:43233`): the `Extra_58` shield
/// `Frame(3, 2, num)` centred on its origin at `scale`, the difficulty tint
/// (`Frame(3, 2, num, 1)` overlay, `:43251-43279`), and the defence number
/// centred over it.
///
/// `difficulty` is `Main.Difficulty` (`Main.cs:2901-2923`:
/// `GameDifficultyLevel` Classic 1, Expert 2, Master 3, Legendary 4 under
/// For-the-Worthy). Returns the shield's hover text —
/// `"<n> Defense\n<damage reduction>"` plus the difficulty line
/// (`:43285-43306`) — when the integer pointer sits in
/// `Utils.CenteredRectangle(vector, rectangle.Size())`, else `None`. The
/// caller prints it through the pending-mouse-text layer and suppresses the
/// slot tooltip under it, which is the C#'s
/// `Main.player[myPlayer].mouseInterface = true` (`:43287`). K10-31.
#[allow(clippy::too_many_arguments)]
pub fn draw_defense_counter(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    x: f32,
    y: f32,
    defense: i32,
    difficulty: f32,
    disco: [u8; 3],
    global_time: f32,
    scale: f32,
    mouse: Vec2,
    ignore_mouse_interface: bool,
) -> Option<String> {
    // `TextureAssets.InventoryBack.Height()` (`Main.cs:43235`); the retail sheet
    // is 52 px (`inventory::SLOT_FALLBACK_PX`, `chest::CELL_PX`).
    let back_h = lookups
        .ui_back
        .as_ref()
        .map(|s| s.height as f32)
        .unwrap_or(52.0);
    let pos = defense_shield_pos(x, y, back_h);
    // `Main.cs:43241-43250`: `num3` is the difficulty's statDefense factor
    // (`masterMode` 1.0 / `expertMode` 0.75 / else 0.5; `:2901-2923`'s
    // `Difficulty` maps them to `Difficulty >= 3` / `>= 2`), and
    // `num4 = Ceiling(statDefense * num3)`.
    let num3 = if difficulty >= 3.0 {
        1.0
    } else if difficulty >= 2.0 {
        0.75
    } else {
        0.5
    };
    let num4 = (defense as f32 * num3).ceil() as i32;
    // `:43252-43272`: num 1 at Expert, 2 at Master+, plus the pulse tint. The
    // colour stays in XNA byte space: the `Color(...)` ctor casts each channel
    // to a byte (`:43255`, `:43261`'s `(byte)` green) and `Color * float`
    // truncates every channel (`:43272`).
    let mut num = 0;
    let mut color = [0u8; 4]; // `Color.Transparent`
    if difficulty >= 2.0 {
        num = 1;
        color = [disco[0], disco[1], disco[2], 255]; // `new Color((byte)DiscoR, ..., DiscoB)`
    }
    if difficulty >= 3.0 {
        num = 2;
        let pulse =
            ((global_time % 6.0) / 6.0 * std::f32::consts::TAU).sin() * 0.5 + 0.5;
        color = [255, (pulse * 120.0) as u8, 0, 255]; // `:43261`
    }
    if difficulty >= 4.0 {
        num = 2;
        let t = ((global_time % 6.0) / 6.0 * std::f32::consts::TAU).sin();
        color = legendary_defense_bytes(t);
    }
    if num == 0 || defense == 0 {
        color = [0; 4]; // `:43268-43271`
    }
    // `color *= Utils.Remap(Clamp(sin(GlobalTimeWrappedHourly % 3 / 3 * 2π), 0, 1), 0, 1, 0.4, 1)`
    // (`:43272`) — XNA `Color * float`, every channel truncated to a byte.
    let phase = ((global_time % 3.0) / 3.0 * std::f32::consts::TAU).sin().clamp(0.0, 1.0);
    let fade = 0.4 + (1.0 - 0.4) * phase;
    let color = super::color::mul(color, fade);
    let color_tint = super::color::tint(color);
    if let Some(rect) = lookups.ui_defense_shield.as_ref() {
        let f = frame(rect, lookups.atlas_size, 3, 2, num, 0);
        // Origin `rectangle.Size() / 2f`, scale `Main.inventoryScale` (`Main.cs:43275-43276`).
        r.push_ui_sprite(
            [pos.x - f.w * 0.5 * scale, pos.y - f.h * 0.5 * scale],
            [f.w * scale, f.h * scale],
            f.uv,
            WHITE,
        );
        // `:43277-43280`: the tinted second pass while the colour is not
        // `Color.Transparent`. After the byte `color *= fade` every
        // non-transparent colour keeps a positive alpha (the legendary pulse's
        // lerped alpha is at least 204/255 and `fade` is 0.4..=1) and
        // `Color.Transparent` is all zero, so the alpha test is the C#
        // inequality — a black-but-opaque tint still draws (the old RGB sum
        // test skipped it).
        if color[3] > 0 {
            let f = frame(rect, lookups.atlas_size, 3, 2, num, 1);
            r.push_ui_sprite(
                [pos.x - f.w * 0.5 * scale, pos.y - f.h * 0.5 * scale],
                [f.w * scale, f.h * scale],
                f.uv,
                color_tint,
            );
        }
    }
    // `ChatManager.DrawColorCodedStringWithShadow` (`ChatManager.cs:333`): the text
    // is centred via `position - MeasureString * 0.5 * scale + (0, 2) * scale`
    // (`Main.cs:43282-43284`), with a 4-direction black shadow at spread 2.
    let text = defense.to_string();
    // `MeasureString(text)` is the UNSCALED width (`:43282`); the position
    // multiplies the measured half-width by `Main.inventoryScale` (`:43284`),
    // so measure at scale 1 and scale the centre once.
    let tw = hud_text_width(r, lookups, &text, 1.0);
    let tx = pos.x - tw * 0.5 * scale;
    let ty = pos.y - line_height(lookups) * 0.5 * scale + 2.0 * scale;
    for (ox, oy) in [(-2.0f32, 0.0f32), (2.0, 0.0), (0.0, -2.0), (0.0, 2.0)] {
        hud_text(
            r,
            lookups,
            tx + ox,
            ty + oy,
            scale,
            [0.0, 0.0, 0.0, 1.0],
            &text,
        );
    }
    hud_text(r, lookups, tx, ty, scale, WHITE, &text);
    // `Main.cs:43285-43306`: the hover text, gated `!PlayerInput.IgnoreMouseInterface`
    // (`:43285`) through the shared `defense_shield_hit` geometry.
    if !defense_shield_hit(lookups, x, y, mouse, ignore_mouse_interface) {
        return None; // missing sheet / outside the box: nothing to hover
    }
    // `text + " " + Lang.inter[10] + "\n" + UI.DefenseDamageReduction(num4)`
    // (`:43289`), then the difficulty line (`:43290-43301`).
    let mut hover = format!("{text} {}\n", crate::lang::inter(10));
    hover.push_str(&crate::lang::text_args(
        "UI.DefenseDamageReduction",
        &[num4.to_string()],
    ));
    let difficulty_line = if difficulty >= 4.0 {
        Some(crate::lang::text("UI.Legendary"))
    } else if difficulty >= 3.0 {
        Some(crate::lang::text("UI.Master"))
    } else if difficulty >= 2.0 {
        Some(crate::lang::text("UI.Expert"))
    } else {
        None
    };
    if let Some(line) = difficulty_line {
        hover.push('\n');
        hover.push_str(&line);
    }
    Some(hover)
}

// ---------------------------------------------------------------------------
// PVP / team icons — `Main.DrawPVPIcons` (`Main.cs:43787-43918`)
// ---------------------------------------------------------------------------

/// `Main.cs:43798-43804`: `num = (int)(52 * 0.6) = 31`, the shared x anchor
/// `707 - num * 4 + screenWidth - 800`, plus `num + num / 2` on the misc-equip page.
fn pvp_anchor_x(screen_w: f32, equip_page: i32) -> i32 {
    let num = (52.0 * 0.6) as i32; // 31
    let mut num2 = 707 - num * 4 + screen_w as i32 - 800;
    if equip_page == 2 {
        num2 += num + num / 2;
    }
    num2
}

/// `Main.cs:43801,43833`: the PVP toggle's top-left `(num2 - 10, num3)`.
pub fn pvp_icon_xy(screen_w: f32, equip_page: i32, m_h: f32) -> (f32, f32) {
    let num = (52.0 * 0.6) as i32;
    let num3 = 114 + m_h as i32 + num * 2 + num / 2 - 12;
    (
        (pvp_anchor_x(screen_w, equip_page) - 10) as f32,
        num3 as f32,
    )
}

/// `Main.cs:43842-43852`: the six team icons, `num3 += 60; num2 -= 10`, then
/// `(num2 + i % 2 * 20, num3 + i / 2 * 20)`.
fn pvp_team_xy(screen_w: f32, equip_page: i32, m_h: f32, i: i32) -> (f32, f32) {
    let (x, y) = pvp_icon_xy(screen_w, equip_page, m_h);
    (x + (i % 2) as f32 * 20.0, y + 60.0 + (i / 2) as f32 * 20.0)
}

/// `Main.teamCooldownLen` (`Main.cs:1050`): 300 ticks = 5 s between PVP/team
/// changes. `Main.teamCooldown` (`Main.cs:1048`) counts down once per update
/// (`Main.cs:17325`, `teamCooldown--`).
pub const TEAM_COOLDOWN_LEN: i32 = 300;

/// `PlayerTeamID.Count` (`PlayerTeamID.cs`) — the six teams 0..=5, used as the
/// `Frame(2, 7)` row count minus the hover row (`Main.cs:43837`'s
/// `rectangle.Y = rectangle.Height * PlayerTeamID.Count` is the row-6 hover cell).
pub const PLAYER_TEAM_COUNT: i32 = 6;

/// The PVP/team icon state `Main.DrawPVPIcons` reads, passed by value so the
/// geometry stays testable without an `App` (`Main.cs:43787-43918`).
pub struct PvpIconState {
    /// `Main.netMode == 1` (`Main.cs:2909` `ShouldPVPDraw`).
    pub pvp_draw: bool,
    /// `Main.ShouldTeamSelectDraw` (`Main.cs:2911-2919`): always with the PVP
    /// icon, else only on a team-based-spawns seed.
    pub team_select_draw: bool,
    /// `Main.hidePVPAndTeamIcons` (`Main.cs:43789-43796`): the NPC-heads column
    /// overflow sets it; the draw returns early while set, and every
    /// non-`EquipPage == 1` call clears it.
    pub hide: bool,
    /// `player[myPlayer].hostile` — the `Frame(2, 7)` column (`:43808`).
    pub hostile: bool,
    /// `player[myPlayer].team` — the `Frame(2, 7)` row (`:43832`).
    pub team: i32,
    /// `Main.teamCooldown` (`:43805`): dims both icon groups to `White * 0.25`
    /// while non-zero and gates every hover/click.
    pub team_cooldown: i32,
}

/// `Main.cs:43810`: the PVP toggle's hover box, `num2 - 7 < x < num2 + 25`,
/// `num3 - 2 < y < num3 + 37` — strict on all four edges. The source compares
/// its **int** `Main.mouseX`/`mouseY`, so the continuous pointer is truncated
/// first (F4: the sub-pixel band moved a pixel).
fn pvp_hover(x: f32, y: f32, num2: i32, num3: i32) -> bool {
    let (mx, my) = (x as i32, y as i32);
    mx > num2 - 7 && mx < num2 + 25 && my > num3 - 2 && my < num3 + 37
}

/// The C#'s per-cell team hit `r.Contains(Main.MouseScreen.ToPoint())`
/// (`Main.cs:43855`): the rect is `(num2 + i%2*20, num3 + i/2*20)` sized
/// `(width, height)` for `i == 0`; `rectangle2.Width - 2` is assigned to
/// `r.Width` at the END of each iteration (`:43908`), so only the FOLLOWING
/// iterations read the narrowed width. `Rectangle.Contains` is half-open on
/// the far edges (right/bottom exclusive). K10-23.
fn team_hover(mouse: Vec2, num2: i32, num3: i32, i: i32, w: i32, h: i32) -> bool {
    let x = (num2 + i % 2 * 20) as f32;
    let y = (num3 + i / 2 * 20) as f32;
    let cell_w = if i == 0 { w } else { w - 2 };
    mouse.x >= x && mouse.x < x + cell_w as f32 && mouse.y >= y && mouse.y < y + h as f32
}

/// The hit-tested ids for the click dispatch: `PvpToggle` when the PVP icon's
/// hover box holds the pointer, and `Team(i)` for the six team cells. The
/// callers re-check the cooldown gates (`Main.cs:43822`, `:43886`).
pub enum PvpHit {
    PvpToggle,
    Team(i32),
}

/// `Main.DrawPVPIcons`'s hit test, split from the draw so `App::handle_inventory_clicks`
/// can route a press through the same geometry (`Main.cs:43810-43828`,
/// `:43855-43861`). Returns `None` while `hide` is set — the C# returns before
/// either test. The PVP toggle's box exists only inside `if (Main.ShouldPVPDraw)`
/// (`:43806-43829`), but the team grid below it is gated by
/// `ShouldTeamSelectDraw` alone (`:43844-43848`), so the cells stay live when
/// the PVP icon is off (B8). `team_cell` is one `PVP_1` frame's
/// `(width, height)`; `None` falls back to the 20 px grid step the cell spacing
/// is built from (`:43852`'s `i%2*20`/`i/2*20`).
pub fn pvp_hit(
    screen: Vec2,
    equip_page: i32,
    m_h: f32,
    state: &PvpIconState,
    mouse: Vec2,
    team_cell: Option<(i32, i32)>,
) -> Option<PvpHit> {
    if state.hide {
        return None;
    }
    let (x, y) = pvp_icon_xy(screen.x, equip_page, m_h);
    // `Main.cs:43810`: the toggle's hover box is built from `num2` itself
    // (`num2 - 7 .. num2 + 25`), i.e. 10 px right of the sprite at `num2 - 10`.
    let num2 = x as i32 + 10;
    let num3 = y as i32;
    if state.pvp_draw && pvp_hover(mouse.x, mouse.y, num2, num3) {
        return Some(PvpHit::PvpToggle);
    }
    if !state.team_select_draw {
        return None;
    }
    // `Main.cs:43842-43843`: `num2 -= 10` before the team grid, so the cells start at
    // the sprite's own x.
    let team_num2 = num2 - 10;
    let team_num3 = num3 + 60;
    let (w, h) = team_cell.unwrap_or((20, 20));
    for i in 0..PLAYER_TEAM_COUNT {
        if team_hover(mouse, team_num2, team_num3, i, w, h) {
            return Some(PvpHit::Team(i));
        }
    }
    None
}

/// The `PVP_1` cell size from the sheet (`Frame(6)` splits the width into six).
pub fn pvp_team_cell(lookups: &assets::Lookups) -> Option<(i32, i32)> {
    lookups
        .pvp
        .get(1)
        .and_then(|r| r.as_ref())
        .map(|rect| ((rect.width / 6) as i32, rect.height as i32))
}

/// `Main.DrawPVPIcons` (`Main.cs:43787-43918`): the PVP toggle
/// `PVP_0.Frame(2, 7)` at `(hostile, team)` plus the row-6 hover cell, and the six
/// team squares `PVP_1.Frame(6)` with the `PVP_2` hover ring.
///
/// Both groups are drawn at scale 1 (`Vector2.One`); `inventoryScale = 0.6`
/// (`:43797`) only feeds the `num` position maths, so no global is mutated here.
/// `num4` (`:43805`) dims both to `White * 0.25` while `teamCooldown` runs, and a
/// hovered icon under a live cooldown draws no highlight (the flag needs
/// `teamCooldown == 0`, `:43813-43821` / `:43858-43863`). The hover tests carry
/// `!PlayerInput.IgnoreMouseInterface` (`:43810`, `:43855`).
///
/// The hover tooltip (`MouseTextHackZoom`, `UI.PvpIcon_*` / `UI.TeamIcon*`) is
/// drawn by `App`'s mouse-text pass from the same hit test, not from here.
#[allow(clippy::too_many_arguments)]
pub fn draw_pvp_icons(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    screen: Vec2,
    equip_page: i32,
    m_h: f32,
    state: &PvpIconState,
    mouse: Vec2,
    ignore_mouse_interface: bool,
) {
    if state.hide {
        return;
    }
    let (x, y) = pvp_icon_xy(screen.x, equip_page, m_h);
    let num2 = x as i32 + 10;
    let num3 = y as i32;
    // `:43805`: `float num4 = ((Main.teamCooldown == 0) ? 1f : 0.25f)`, then
    // `Color.White * num4` (`:43834`, `:43915`) — XNA byte truncation:
    // `255 * 0.25 = 63.75 -> 63` (63/255), not 0.25.
    let dim = if state.team_cooldown == 0 {
        1.0f32
    } else {
        0.25
    };
    let tint = super::color::tint(super::color::mul([255; 4], dim));
    if state.pvp_draw {
        let hovered = state.team_cooldown == 0
            && !ignore_mouse_interface
            && pvp_hover(mouse.x, mouse.y, num2, num3);
        if let Some(rect) = lookups.pvp[0].as_ref() {
            let fx = u32::from(state.hostile);
            let fy = state.team.clamp(0, PLAYER_TEAM_COUNT - 1) as u32;
            let f = frame(rect, lookups.atlas_size, 2, 7, fx, fy);
            r.push_ui_sprite([x, y], [f.w, f.h], f.uv, tint);
            if hovered {
                // `:43835-43838`: the row-`PlayerTeamID.Count` cell, at full white.
                let hf = frame(rect, lookups.atlas_size, 2, 7, fx, PLAYER_TEAM_COUNT as u32);
                r.push_ui_sprite([x, y], [hf.w, hf.h], hf.uv, WHITE);
            }
        }
    }
    if !state.team_select_draw {
        return;
    }
    if let Some(rect) = lookups.pvp[1].as_ref() {
        let cw = (rect.width / 6) as i32;
        let ch = rect.height as i32;
        // `Main.cs:43842-43843`: `num3 += 60; num2 -= 10` before the grid.
        let team_num2 = num2 - 10;
        let team_num3 = num3 + 60;
        for i in 0..PLAYER_TEAM_COUNT {
            let (tx, ty) = pvp_team_xy(screen.x, equip_page, m_h, i);
            let f = frame(rect, lookups.atlas_size, 6, 1, i as u32, 0);
            // `:43855`: the hover test carries `!PlayerInput.IgnoreMouseInterface`;
            // the flag needs the cooldown clear (`:43858-43861`).
            let hovered = state.team_cooldown == 0
                && !ignore_mouse_interface
                && team_hover(mouse, team_num2, team_num3, i, cw, ch);
            if hovered {
                if let Some(ring) = lookups.pvp[2].as_ref() {
                    // `:43909-43911`: the ring is the whole `PVP_2` sheet at
                    // `r.Location.ToVector2() + new Vector2(-2f)` — XNA
                    // `Vector2(float)` sets BOTH axes, so `Location + (-2, -2)`.
                    // Full frame size, no narrowing; the `- 2` below is the
                    // team cell's *source* rect.
                    let rf = frame(ring, lookups.atlas_size, 1, 1, 0, 0);
                    r.push_ui_sprite([tx - 2.0, ty - 2.0], [rf.w, rf.h], rf.uv, WHITE);
                }
            }
            // `:43908` + `:43913-43915`: `value = rectangle2; value.Width -= 2;
            // Draw(..., value, ...)` narrows the **source** rect by 2, so the
            // last 2 px of the cell are clipped (B6) — the frame is not
            // squeezed into `cw - 2`. The source rect is in texture pixels, so
            // the UV edge is in atlas units (`atlas_size.0`), not sheet units.
            let cell_w = (cw - 2) as f32;
            let uv = [
                f.uv[0],
                f.uv[1],
                f.uv[0] + cell_w / lookups.atlas_size.0 as f32,
                f.uv[3],
            ];
            r.push_ui_sprite([tx, ty], [cell_w, f.h], uv, tint);
        }
    }
}

/// `Main.cs:43864-43883`: the hover text key for a team cell — `UI.TeamIcon`
/// plus the colour name, `_Active` when it is the player's own team else
/// `_Inactive`. Team 0 is `None`; 1..=5 are Red/Green/Blue/Yellow/Pink.
pub fn team_hover_key(i: i32, current_team: i32) -> String {
    let colour = match i {
        1 => "Red",
        2 => "Green",
        3 => "Blue",
        4 => "Yellow",
        5 => "Pink",
        _ => "None",
    };
    let suffix = if current_team == i {
        "_Active"
    } else {
        "_Inactive"
    };
    format!("UI.TeamIcon{colour}{suffix}")
}

/// `Main.cs:43817`: the PVP toggle's hover key from `hostile`.
pub fn pvp_hover_key(hostile: bool) -> &'static str {
    if hostile {
        "UI.PvpIcon_Active"
    } else {
        "UI.PvpIcon_Inactive"
    }
}

/// What a PVP/team cell press does — the effect half of
/// `Main.DrawPVPIcons`'s click arms (`Main.cs:43822-43828`, `:43886-43905`).
pub enum PvpClick {
    /// `hostile = !hostile` (`:43826`).
    ToggleHostile,
    /// `player.team = i` (`:43896`).
    SetTeam(i32),
}

/// The click gate chain, pure so the cooldown/team checks are testable without a
/// live net client:
///
/// * PVP toggle — `Main.mouseLeft && Main.mouseLeftRelease && Main.teamCooldown == 0`
///   (`:43822`); the state gates are already applied by [`pvp_hit`].
/// * team cell — the same mouse/cooldown pair plus
///   `player.team != i` (`:43886`) and `Player.TeamChangeAllowed()`, which is a
///   `return true` stub (`Player.cs:4506-4509`), so the
///   `Lang.misc[84]` refusal (`:43888-43890`) is unreachable and absent here.
pub fn pvp_click(state: &PvpIconState, hit: &PvpHit) -> Option<PvpClick> {
    if state.team_cooldown != 0 {
        return None;
    }
    match *hit {
        PvpHit::PvpToggle => Some(PvpClick::ToggleHostile),
        PvpHit::Team(i) => (state.team != i).then_some(PvpClick::SetTeam(i)),
    }
}

// ---------------------------------------------------------------------------
// Hotbar lock icon — `Main.DrawHotbarLockIcon` (`Main.cs:43612-43649`)
// ---------------------------------------------------------------------------

/// `Main.cs:43614-43619`: `num = 21 + pivotTopLeftY` (here `0`), or the pivot
/// itself when the side tools are pushed up.
fn hotbar_lock_y(push_side_tools_up: bool) -> f32 {
    if push_side_tools_up {
        0.0
    } else {
        21.0
    }
}

/// `Main.DrawHotbarLockIcon(0, 0, pushSideToolsUp)` (`Main.cs:43612-43649`,
/// called from `DrawInventory` at `:42132`).
///
/// W4-g21 batch 5 host 71: the icon now draws. `TextureAssets.HbLock[hbLocked
/// ? 0 : 1]` = `Images/Lock_0`/`Lock_1` (`AssetInitializer.cs:475-476`), sliced
/// `Frame(2)` (two horizontal frames, the idle column 0); the hover overlay is
/// `Frame(2, 1, 1)` (column 1) in `Main.OurFavoriteColor` (`:43646`). Scale 0.9
/// (`:43620`). The hover-edge tick (`DoStatefulTickSound(ref hotbarLockMouseOver,
/// flag)`, `:43648`) is returned for the caller to play (the audio borrow stays
/// with the chest panel during the draw). `hb_locked` is `Player.hbLocked`.
///
/// On hover the C# also claims `player[myPlayer].mouseInterface = true`
/// (`:43627`), calls `MouseText(Lang.inter[5/6].Value, 0, 0)` (`:43628-43635`,
/// the label from [`hotbar_lock_hover_text`]) and sets `mouseText = true`
/// (`:43636`); wiring the label into the pending-mouse-text pass and the
/// `mouseText`/`mouseInterface` frame claims is the caller's half (`ui/mod.rs`,
/// cross-file — F590 c2458). The hover carries `!PlayerInput.IgnoreMouseInterface`
/// (`:43624`), passed as `ignore_mouse_interface`.
pub fn draw_hotbar_lock(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    push_side_tools_up: bool,
    hb_locked: bool,
    mouse: Vec2,
    hover: &mut bool,
    ignore_mouse_interface: bool,
) -> bool {
    let y = hotbar_lock_y(push_side_tools_up);
    // `value.Frame(2)` (`:43622`): the sheet halved into two columns; the idle
    // draw uses column 0, the hover overlay column 1 (`:43646`).
    let Some(rect) = lookups.hb_lock[if hb_locked { 0 } else { 1 }] else {
        return false;
    };
    let f = frame(&rect, lookups.atlas_size, 2, 1, 0, 0);
    // `:43624`: the hover box is the FRAME size × 0.9, strict on all edges,
    // gated `!PlayerInput.IgnoreMouseInterface`. The C# compares its int
    // `Main.mouseX`/`mouseY` against these bounds, so the continuous pointer
    // is truncated first (F4).
    let (mx, my) = (mouse.x as i32, mouse.y as i32);
    let hovered = !ignore_mouse_interface
        && mx > 0
        && (mx as f32) < f.w * 0.9
        && my > y as i32
        && (my as f32) < y + f.h * 0.9;
    r.push_ui_sprite([0.0, y], [f.w * 0.9, f.h * 0.9], f.uv, WHITE);
    if hovered {
        let hl = frame(&rect, lookups.atlas_size, 2, 1, 1, 0);
        r.push_ui_sprite([0.0, y], [hl.w * 0.9, hl.h * 0.9], hl.uv, FAVORITE);
    }
    // `DoStatefulTickSound(ref hotbarLockMouseOver, flag)` (`:43648` → `:3449-3459`).
    stateful_tick(hover, hovered)
}

/// `Main.DrawHotbarLockIcon`'s hover label (`Main.cs:43628-43635`): inside the
/// hover block (`flag`, `:43624`) the C# sets
/// `player[myPlayer].mouseInterface = true` (`:43627`), then
/// `if (!player[myPlayer].hbLocked) MouseText(Lang.inter[5].Value, 0, 0);
/// else MouseText(Lang.inter[6].Value, 0, 0);` and `mouseText = true`
/// (`:43636`). `Lang.inter[5]` is "Hotbar unlocked", `[6]` "Hotbar locked"
/// (`LegacyInterface.5/6`, `Terraria.Localization.Content.en-US.Legacy.json`).
/// `None` off-hover; the caller prints it through
/// `tooltip::draw_mouse_text` (pending-mouse-text layer) and folds it into the
/// frame's `mouseText` / `mouseInterface` claims (F590 c2458).
pub fn hotbar_lock_hover_text(hovered: bool, hb_locked: bool) -> Option<String> {
    hovered.then(|| crate::lang::inter(if hb_locked { 6 } else { 5 }))
}

/// `Main.DoStatefulTickSound(ref bool flag, bool state)`
/// (`Main.cs:3449-3459`): the latch updates on every change; the tick
/// (`PlaySound(12)`, `:3456`) fires on the ENTER edge only — `if (flag)`
/// gates the play, so the exit edge is silent. Pure so the edge is testable
/// without a GPU renderer. W4-g21 batch 5.
pub fn stateful_tick(hover: &mut bool, hovered: bool) -> bool {
    let tick = *hover != hovered && hovered;
    *hover = hovered;
    tick
}

/// `Main.DrawBlockReplacementIcon(0, 0, pushSideToolsUp, 0)`
/// (`Main.cs:43651-43689`). W4-g21 batch 5 host 72.
///
/// `TextureAssets.blockReplaceIcon[0]` (`Images/UI/BlockReplace_0`) sliced
/// `Frame(3, 1, enabled ? 0 : 1)` — column 0 when replacement is ON
/// (`builderAccStatus[10] == 0`), column 1 when OFF; the hover overlay is
/// column 2 in `OurFavoriteColor` (`:43685`). `y = 44` (or `23` pushed up),
/// scale 0.9. Returns whether hovered (the caller feeds the shared
/// `toggleAccMouseOver` latch, `:48901-48914`). The hover carries
/// `!PlayerInput.IgnoreMouseInterface` (`:43669`).
pub fn draw_block_replace_icon(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    push_side_tools_up: bool,
    enabled: bool,
    mouse: Vec2,
    ignore_mouse_interface: bool,
) -> bool {
    let y = if push_side_tools_up { 23.0 } else { 44.0 };
    let Some(rect) = lookups.block_replace else {
        return false;
    };
    let (col, hover_col) = block_replace_frame_columns(enabled);
    let f = frame(&rect, lookups.atlas_size, 3, 1, col, 0);
    // The C# compares its int `Main.mouseX`/`mouseY` against these bounds and
    // gates the hover on `!PlayerInput.IgnoreMouseInterface` (`:43669`), so the
    // continuous pointer is truncated first (F4).
    let (mx, my) = (mouse.x as i32, mouse.y as i32);
    let hovered = !ignore_mouse_interface
        && mx > 0
        && (mx as f32) < f.w * 0.9
        && my > y as i32
        && (my as f32) < y + f.h * 0.9;
    r.push_ui_sprite([0.0, y], [f.w * 0.9, f.h * 0.9], f.uv, WHITE);
    if hovered {
        let hl = frame(&rect, lookups.atlas_size, 3, 1, hover_col, 0);
        r.push_ui_sprite([0.0, y], [hl.w * 0.9, hl.h * 0.9], hl.uv, FAVORITE);
    }
    hovered
}

/// `Main.cs:43667,43685`: `Frame(3, 1, enabled ? 0 : 1)` idle column and the
/// column-2 hover overlay.
fn block_replace_frame_columns(enabled: bool) -> (u32, u32) {
    (if enabled { 0 } else { 1 }, 2)
}

/// `Main.DrawTorchBiomeSwapIcon(0, 0, pushSideToolsUp, 1)`
/// (`Main.cs:43691-43729`). W4-g21 batch 5 host 73.
///
/// `TextureAssets.Extra[211]` sliced `Frame(4, 1, enabled ? 1 : 0)` — column 1
/// when the biome swap is ON (`builderAccStatus[11] == 0`), column 0 when OFF;
/// the hover overlay is `Frame(4, 1, enabled ? 3 : 2)` (`:43725`). `y = 68`
/// (or `47` pushed up), scale 0.9. The icon draws only while
/// `unlockedBiomeTorches` (`Main.cs:48906`). Returns whether hovered; the
/// hover carries `!PlayerInput.IgnoreMouseInterface` (`:43709`).
pub fn draw_torch_biome_icon(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    push_side_tools_up: bool,
    enabled: bool,
    mouse: Vec2,
    ignore_mouse_interface: bool,
) -> bool {
    let y = if push_side_tools_up { 47.0 } else { 68.0 };
    let Some(rect) = lookups.torch_biome else {
        return false;
    };
    let (col, hover_col) = torch_biome_frame_columns(enabled);
    let f = frame(&rect, lookups.atlas_size, 4, 1, col, 0);
    // The C# compares its int `Main.mouseX`/`mouseY` against these bounds and
    // gates the hover on `!PlayerInput.IgnoreMouseInterface` (`:43709`), so the
    // continuous pointer is truncated first (F4).
    let (mx, my) = (mouse.x as i32, mouse.y as i32);
    let hovered = !ignore_mouse_interface
        && mx > 0
        && (mx as f32) < f.w * 0.9
        && my > y as i32
        && (my as f32) < y + f.h * 0.9;
    r.push_ui_sprite([0.0, y], [f.w * 0.9, f.h * 0.9], f.uv, WHITE);
    if hovered {
        let hl = frame(&rect, lookups.atlas_size, 4, 1, hover_col, 0);
        r.push_ui_sprite([0.0, y], [hl.w * 0.9, hl.h * 0.9], hl.uv, FAVORITE);
    }
    hovered
}

/// `Main.cs:43707,43725`: `Frame(4, 1, enabled ? 1 : 0)` idle column and the
/// `Frame(4, 1, enabled ? 3 : 2)` hover overlay column.
fn torch_biome_frame_columns(enabled: bool) -> (u32, u32) {
    (if enabled { 1 } else { 0 }, if enabled { 3 } else { 2 })
}

/// `Main.GetBuilderAccsCountToShow` (`Main.cs:48918-48923`): the total icon
/// count the `pushSideToolsUp` gate reads (`totalDrawnIcons >= 10`,
/// `:42129`/`:48682`). Exact C# sum: `InfoAccMechShowWires*6 + rulerLine +
/// rulerGrid + autoActuator + autoPaint + blockReplaceIcons(1) +
/// torchGodIcons(0|1)` — max 12. `ruler_line` starts ON (`ResetEffects`,
/// `Player.cs:18693`), `ruler_grid`/`auto_paint` re-derive per tick from the
/// Ruler/Laser Ruler/paint-sprayer grants (`:12805-12816`). The wire icons
/// ride `info_acc_mech_show_wires` (6), the actuator icon `auto_actuator` (1).
pub fn builder_accs_count_to_show(
    info_acc_mech_show_wires: bool,
    ruler_line: bool,
    ruler_grid: bool,
    auto_actuator: bool,
    auto_paint: bool,
    unlocked_biome_torches: bool,
) -> i32 {
    let block_replace_icons = 1;
    let torch_god_icons = if unlocked_biome_torches { 1 } else { 0 };
    (if info_acc_mech_show_wires { 6 } else { 0 })
        + (if ruler_line { 1 } else { 0 })
        + (if ruler_grid { 1 } else { 0 })
        + (if auto_actuator { 1 } else { 0 })
        + (if auto_paint { 1 } else { 0 })
        + block_replace_icons
        + torch_god_icons
}

/// The hotbar-lock icon's hover box (`Main.cs:43624`): the `Frame(2)` cell
/// size × 0.9 at `(0, hotbar_lock_y)`, strict on all edges, gated
/// `!PlayerInput.IgnoreMouseInterface`. The click handler shares the draw's
/// geometry. W4-g21 batch 5 host 71.
pub fn hotbar_lock_hit(
    lookups: &assets::Lookups,
    push_side_tools_up: bool,
    mouse: Vec2,
    ignore_mouse_interface: bool,
) -> bool {
    if ignore_mouse_interface {
        return false;
    }
    let Some(rect) = lookups.hb_lock[0].or(lookups.hb_lock[1]) else {
        return false;
    };
    let w = (rect.width / 2) as f32;
    let h = rect.height as f32;
    let y = hotbar_lock_y(push_side_tools_up);
    // `Main.cs:43624` reads the int `Main.mouseX`/`mouseY` (F4).
    let (mx, my) = (mouse.x as i32, mouse.y as i32);
    mx > 0 && (mx as f32) < w * 0.9 && my > y as i32 && (my as f32) < y + h * 0.9
}

/// The block-replacement icon's hover box (`Main.cs:43669`): the `Frame(3,1)`
/// cell size × 0.9 at `(0, 44|23)`, strict on all edges, gated
/// `!PlayerInput.IgnoreMouseInterface`. W4-g21 batch 5 host 72.
pub fn block_replace_hit(
    lookups: &assets::Lookups,
    push_side_tools_up: bool,
    mouse: Vec2,
    ignore_mouse_interface: bool,
) -> bool {
    if ignore_mouse_interface {
        return false;
    }
    let Some(rect) = lookups.block_replace else {
        return false;
    };
    let w = (rect.width / 3) as f32;
    let h = rect.height as f32;
    let y = if push_side_tools_up { 23.0 } else { 44.0 };
    // `Main.cs:43669` reads the int `Main.mouseX`/`mouseY` (F4).
    let (mx, my) = (mouse.x as i32, mouse.y as i32);
    mx > 0 && (mx as f32) < w * 0.9 && my > y as i32 && (my as f32) < y + h * 0.9
}

/// The torch-biome-swap icon's hover box (`Main.cs:43709`): the `Frame(4,1)`
/// cell size × 0.9 at `(0, 68|47)`, strict on all edges, gated
/// `!PlayerInput.IgnoreMouseInterface`. W4-g21 batch 5 host 73.
pub fn torch_biome_hit(
    lookups: &assets::Lookups,
    push_side_tools_up: bool,
    mouse: Vec2,
    ignore_mouse_interface: bool,
) -> bool {
    if ignore_mouse_interface {
        return false;
    }
    let Some(rect) = lookups.torch_biome else {
        return false;
    };
    let w = (rect.width / 4) as f32;
    let h = rect.height as f32;
    let y = if push_side_tools_up { 47.0 } else { 68.0 };
    // `Main.cs:43709` reads the int `Main.mouseX`/`mouseY` (F4).
    let (mx, my) = (mouse.x as i32, mouse.y as i32);
    mx > 0 && (mx as f32) < w * 0.9 && my > y as i32 && (my as f32) < y + h * 0.9
}

// ---------------------------------------------------------------------------
// Map-style icon row — `Main.DrawInventory` (`Main.cs:42141-42212`)
// ---------------------------------------------------------------------------

/// `Main.cs:42173`: the hover/click test is `32` px wide and `30` px tall (the
/// C# literals), inclusive on every edge (`mouseX >= num16 && mouseX <= num16
/// + 32 && mouseY >= num17 && mouseY <= num17 + 30`).
pub const MAP_ICON_HIT: [f32; 2] = [32.0, 30.0];

/// `Main.cs:42145-42161`: icon `k`'s top-left. At 1600x900 (>= 940 width):
/// `(screenWidth - 440 + k*32 - num14, 40)` with `num14 = 0` (`:42145-42146`,
/// `:42156`, `:42160-42161`). The `< 940` branch (`:42147-42154,42162-42166`)
/// stacks vertically at `(screenWidth - 40, -200 + k*32)`, kept for fidelity.
pub fn map_icon_rect(k: usize, screen: Vec2) -> [f32; 2] {
    // `if (screenWidth < 940) flag = true` (`:42147-42150`).
    map_icon_rect_flag(k, screen, screen.x < 940.0)
}

/// The branched form, with `flag` the source's local (`:42144,42149`), so the
/// kept-dead `< 940` geometry stays testable at the 1600x900 reference frame.
fn map_icon_rect_flag(k: usize, screen: Vec2, flag: bool) -> [f32; 2] {
    // `int num12 = num3 - 440; int num13 = 40 + num4` (`:42145-42146`, `num3 =
    // screenWidth`, `num4 = 0`); the flag branch rewrites both
    // (`num12 = num5 - 40; num13 = num6 - 200`, `:42153-42154`, `num5 =
    // screenWidth`, `num6 = 0`). `num3`/`num5` are C# **ints**, so the logical
    // (`physical / UIScale`) screen truncates before the arithmetic — the hit
    // box and the sprite then share one integral origin.
    let sw = screen.x as i32 as f32;
    let (num12, num13) = if flag {
        (sw - 40.0, -200.0)
    } else {
        (sw - 440.0, 40.0)
    };
    // `int num14 = 0` (`:42156`): never reassigned in the loop (`:42157-42210`).
    let num14 = 0.0;
    if flag {
        // `num16 = num12; num17 = num13 + k * 32 - num14` (`:42164-42165`).
        [num12, num13 + k as f32 * 32.0 - num14]
    } else {
        // `num16 = num12 + k * 32 - num14; num17 = num13` (`:42160-42161`).
        [num12 + k as f32 * 32.0 - num14, num13]
    }
}

/// The `Color(num15, num15, num15, num15)` tint and the `MapIcon[num18]` sheet
/// index of one icon (`Main.cs:42167-42176,42209`): `120` base, `200` when the
/// icon is the active style (`k > 0 && Main.mapStyle == k - 1`,
/// `:42169-42172` — `k = 0` is never "active"), `255` + the `Map_{k+4}` sheet
/// while hovered (`:42173-42176`). The sheet index indexes `Lookups::map_icons`
/// (`Images/Map_0..7`, `AssetInitializer.cs:386-389`).
pub fn map_icon_appearance(k: usize, map_style: i32, hovered: bool) -> ([f32; 4], usize) {
    // `int num18 = k` (`:42167`); hovered adds 4 (`num18 += 4`, `:42176`).
    let sheet = if hovered { k + 4 } else { k };
    // `num15 = 120` (`:42168`), `num15 = 200` (`:42171`), `num15 = 255`
    // (`:42175`).
    let byte = if hovered {
        255
    } else if k > 0 && map_style == k as i32 - 1 {
        200
    } else {
        120
    };
    let c = byte as f32 / 255.0;
    ([c, c, c, c], sheet)
}

/// `Main.DoStatefulTickSound(ref Main.mapStyleMouseOver, num19)`
/// (`Main.cs:42212`): fed the hovered icon's index (`-1` when none — the C#
/// ticks the state even while `Main.mapEnabled` is false). Reports whether the
/// caller plays `PlaySound(12)` on the enter edge.
pub fn map_style_hover_tick(hovered: Option<usize>) -> bool {
    MAP_STYLE_MOUSE_OVER.with(|flag| {
        let mut state = flag.get();
        let tick = stateful_tick_i32(&mut state, hovered.map_or(-1, |k| k as i32));
        flag.set(state);
        tick
    })
}

/// `Main.DrawInventory`'s row (`Main.cs:42141-42212`): the four `MapIcon[k]`
/// sheets (fullscreen map, map off, the minimap, the overlay) at
/// `map_icon_rect`, tinted per `map_icon_appearance`, drawn with the full-frame
/// source rect at scale 1 (`:42209`). `map_style` is `Main.mapStyle` and
/// `map_enabled` is `Main.mapEnabled` — the whole row sits behind
/// `if (Main.mapEnabled)` (`:42142`), so a disabled map draws nothing (B4).
///
/// Returns the hover latch's enter-edge tick (`DoStatefulTickSound(ref
/// Main.mapStyleMouseOver, state)`, `:42212`); the caller plays `PlaySound(12)`.
/// The latch is fed `-1` when the row is disabled or nothing is hovered. The
/// clicks' `PlaySound(10)/(12)` (`:42186,42195,42200,42205`) landed with W4-g21
/// in `app/clicks.rs`'s map-icon arm.
pub fn draw_map_style_icons(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    screen: Vec2,
    map_style: i32,
    mouse_pos: Vec2,
    map_enabled: bool,
    ignore_mouse_interface: bool,
) -> bool {
    let mut hover: i32 = -1;
    if map_enabled {
        for k in 0..4usize {
            let pos = map_icon_rect(k, screen);
            // `Main.cs:42173`: inclusive on all four edges, gated
            // `!PlayerInput.IgnoreMouseInterface`.
            let hovered = map_icon_hovered(k, screen, mouse_pos, ignore_mouse_interface);
            if hovered {
                hover = k as i32;
            }
            let (tint, sheet) = map_icon_appearance(k, map_style, hovered);
            let Some(rect) = lookups.map_icons.get(sheet).and_then(|s| s.as_ref()) else {
                continue; // missing sheets draw nothing (`Lookups::default()`)
            };
            let Some(uv) = lookups.hud_uv(Some(rect)) else {
                continue;
            };
            // `spriteBatch.Draw(..., new Vector2(num16, num17), Rectangle(0, 0,
            // Width, Height), Color(num15, ...))` (`:42209`): scale 1, whole sheet.
            r.push_ui_sprite(pos, [rect.width as f32, rect.height as f32], uv, tint);
        }
    }
    map_style_hover_tick((hover >= 0).then_some(hover as usize))
}

/// `Main.cs:42173`: icon `k`'s inclusive 32x30 hover box on the int-truncated
/// pointer, gated `!PlayerInput.IgnoreMouseInterface`.
fn map_icon_hovered(k: usize, screen: Vec2, mouse_pos: Vec2, ignore_mouse_interface: bool) -> bool {
    if ignore_mouse_interface {
        return false;
    }
    let pos = map_icon_rect(k, screen);
    let (mx, my) = (mouse_pos.x as i32, mouse_pos.y as i32);
    let (x, y) = (pos[0] as i32, pos[1] as i32);
    mx >= x
        && mx <= x + MAP_ICON_HIT[0] as i32
        && my >= y
        && my <= y + MAP_ICON_HIT[1] as i32
}

/// The fullscreen map's close button (`Main.DrawMap`, `Main.cs:57548-57556`):
/// `int num87 = 10; int num88 = screenHeight - 40; if (showFrameRate) num88 -=
/// 15;` (`:57548-57553`). The block runs after `PlayerInput.SetZoom_UI()`
/// (`:57545` → `PlayerInput.cs:2537-2540,2579-2587`), which sets the INT
/// `Main.screenHeight = (int)((float)_originalScreenHeight * (1f / Main.UIScale))`
/// (`PlayerInput.cs:2586`), so the `- 40` / `-= 15` subtraction is integer
/// math on the truncated logical screen height. The click path
/// (`app/clicks.rs`) passes the untruncated `physical / scale`, so truncate
/// here exactly like the `(int)` cast (K10-6r / K10-28).
pub fn fullmap_close_button_pos(screen: Vec2, show_frame_rate: bool) -> [f32; 2] {
    let mut y = screen.y as i32 - 40;
    if show_frame_rate {
        y -= 15;
    }
    [10.0, y as f32]
}

/// `Main.cs:57556`: the fullscreen close button's inclusive 32x30 hover test —
/// shared by the draw (`app/frame/draw.rs`) and click
/// (`app/clicks.rs`) paths so the two cannot drift. The C# compares the INT
/// `Main.mouseX`/`mouseY` (truncated by `PlayerInput.SetZoom_Scaled`,
/// `PlayerInput.cs:2583-2584`) against the integer box `mouseX >= num87 &&
/// mouseX <= num87 + 32 && mouseY >= num88 && mouseY <= num88 + 30`, so the
/// continuous logical pointer is truncated first (the F4 convention used by
/// `draw_hotbar_lock` / `hotbar_lock_hit`).
pub fn fullmap_close_hover(pos: [f32; 2], mouse: Vec2) -> bool {
    let (mx, my) = (mouse.x as i32, mouse.y as i32);
    let (x, y) = (pos[0] as i32, pos[1] as i32);
    mx >= x
        && mx <= x + MAP_ICON_HIT[0] as i32
        && my >= y
        && my <= y + MAP_ICON_HIT[1] as i32
}

/// `Main.cs:57554-57559`: the hover flips the sheet to `MapIcon[4]` (`Map_4`,
/// the hovered fullscreen-map icon — the same sheet the inventory row's `k=0`
/// hover picks) and the tint to `Color(255, 255, 255, 255)`; unhovered it is
/// `MapIcon[0]` at `Color(130, 130, 130, 130)`.
pub fn fullmap_close_button_appearance(hovered: bool) -> ([f32; 4], usize) {
    let byte = if hovered { 255 } else { 130 };
    let c = byte as f32 / 255.0;
    ([c, c, c, c], if hovered { 4 } else { 0 })
}

/// The close button's draw half (`Main.cs:57567`): the whole `MapIcon[n]`
/// sheet at scale 1, origin zero. The C# batch is `Main.UIScaleMatrix`
/// (`:57544`), so a logical position/size must be scaled back into the
/// physical target (`screen` is logical, `ui_scale` = `Main.UIScale`). The
/// `!UIWorldGenDebug.IsActive` gate (`:57546`) has no port counterpart.
pub fn draw_fullmap_close_button(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    screen: Vec2,
    ui_scale: f32,
    show_frame_rate: bool,
    hovered: bool,
) {
    let (tint, sheet) = fullmap_close_button_appearance(hovered);
    let Some(rect) = lookups.map_icons.get(sheet).and_then(|s| s.as_ref()) else {
        return; // missing sheets draw nothing (`Lookups::default()`)
    };
    let Some(uv) = lookups.hud_uv(Some(rect)) else {
        return;
    };
    let pos = fullmap_close_button_pos(screen, show_frame_rate);
    let origin = fullmap_close_button_origin(pos, ui_scale);
    r.push_ui_sprite(
        origin,
        [rect.width as f32 * ui_scale, rect.height as f32 * ui_scale],
        uv,
        tint,
    );
}

/// `Main.cs:57567`: the close button's logical position scaled into the
/// physical `UIScaleMatrix` target.
fn fullmap_close_button_origin(pos: [f32; 2], ui_scale: f32) -> [f32; 2] {
    [pos[0] * ui_scale, pos[1] * ui_scale]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// W4-e18 residual census (+ K10-6r/K10-28, F590 c2459): the fullscreen
    /// close button's geometry (`Main.cs:57548-57556`). `int num87 = 10; int
    /// num88 = screenHeight - 40;` (`:57548-57549`) on the INT logical
    /// `screenHeight` produced by `SetZoom_UI` (`PlayerInput.cs:2537-2540`,
    /// `:2586`); `showFrameRate` subtracts another 15 (`:57550-57553`).
    /// The hover test compares the INT `mouseX`/`mouseY` against the inclusive
    /// 32x30 box (`:57556`), so the pointer truncates first.
    #[test]
    fn w4_e18_fullmap_close_button_pos_and_hover_box() {
        let screen = Vec2::new(1600.0, 900.0);
        assert_eq!(fullmap_close_button_pos(screen, false), [10.0, 860.0]);
        assert_eq!(fullmap_close_button_pos(screen, true), [10.0, 845.0]);
        // `screenHeight` is an int before `- 40` (`PlayerInput.cs:2586`):
        // 899.9 truncates to 899 → 859 (and 844 with the FPS shift).
        assert_eq!(
            fullmap_close_button_pos(Vec2::new(1600.0, 899.9), false),
            [10.0, 859.0]
        );
        assert_eq!(
            fullmap_close_button_pos(Vec2::new(1600.0, 899.9), true),
            [10.0, 844.0]
        );
        let [x, y] = fullmap_close_button_pos(screen, false);
        // The four corners are inside (inclusive, `:57556`) — through the same
        // predicate the draw/click paths use.
        for p in [
            Vec2::new(x, y),
            Vec2::new(x + 32.0, y),
            Vec2::new(x, y + 30.0),
            Vec2::new(x + 32.0, y + 30.0),
        ] {
            assert!(
                fullmap_close_hover([x, y], p),
                "{p:?} is inside the close-button box"
            );
        }
        // `Main.cs:57556` reads the INT `Main.mouseX`/`mouseY` (`(int)` cast in
        // `PlayerInput.cs:2583-2584`), so fractional pointers truncate INTO the
        // box: 42.99 → 42 = x + 32 and 890.99 → 890 = y + 30 stay inside.
        for inside in [
            Vec2::new(x + 32.99, y + 15.0),
            Vec2::new(x + 15.0, y + 30.99),
        ] {
            assert!(
                fullmap_close_hover([x, y], inside),
                "{inside:?} truncates inside the close-button box"
            );
        }
        // The first integer past any edge is outside the inclusive 32x30 box;
        // low-side fractions truncate down out of the box too.
        for outside in [
            Vec2::new(x + 33.0, y + 15.0),
            Vec2::new(x - 1.0, y + 15.0),
            Vec2::new(x + 15.0, y + 31.0),
            Vec2::new(x + 15.0, y - 1.0),
            Vec2::new(x - 0.01, y + 15.0),
            Vec2::new(x + 15.0, y - 0.01),
        ] {
            assert!(
                !fullmap_close_hover([x, y], outside),
                "{outside:?} is outside the close-button box"
            );
        }
    }

    /// c2457 (`Main.cs:43266`, `:43272`, `:990`): the Legendary shield tint is
    /// `Color.Lerp(legendaryModeColor, legendaryModeColor * 0.8f, sin)` with
    /// `legendaryModeColor = Color.LimeGreen` `(50, 205, 50, 255)`.
    /// `Color * 0.8f` scales ALL four channels (`A = (byte)(255 * 0.8f) = 204`)
    /// and `Color.Lerp` clamps the amount and lerps every byte channel, alpha
    /// included — so the alpha pulses 255 → 204 → 255 instead of staying 1.0;
    /// the shared `color *= fade` (`:43272`) scales it again afterwards.
    #[test]
    fn c2457_legendary_shield_tint_lerps_alpha_too() {
        let lime = [50.0 / 255.0, 205.0 / 255.0, 50.0 / 255.0, 1.0];
        let dim = [40.0 / 255.0, 164.0 / 255.0, 40.0 / 255.0, 204.0 / 255.0];
        // sin = 0 → the undimmed LimeGreen (alpha 1.0).
        assert_eq!(legendary_defense_tint(0.0), lime);
        // sin = 1 → `lime * 0.8f`, alpha (byte)(255 * 0.8f) = 204.
        assert_eq!(legendary_defense_tint(1.0), dim);
        // sin = 0.5 → byte truncation: A 255 + (204 - 255) * 0.5 = 229.5 → 229,
        // G 205 + (164 - 205) * 0.5 = 184.5 → 184.
        assert_eq!(
            legendary_defense_tint(0.5),
            [45.0 / 255.0, 184.0 / 255.0, 45.0 / 255.0, 229.0 / 255.0]
        );
        // Negative sine: XNA `Color.Lerp` clamps the amount to 0 → full lime,
        // matching the C# rather than wrapping the byte past 255.
        assert_eq!(legendary_defense_tint(-1.0), lime);
        // The alpha is no longer the pinned 1.0 the overlay drew before.
        assert_ne!(legendary_defense_tint(1.0)[3], 1.0);
    }

    /// W4-e18 (written, not run - code-only): `Main.cs:57554-57559,57567` —
    /// unhovered `num87 = 0` / `num88 = 130` (`Map_0`, grey), hovered
    /// `num87 += 4` / `num88 = 255` (`Map_4`, white), tint `Color(n,n,n,n)`.
    #[test]
    fn w4_e18_fullmap_close_button_appearance_matches_the_hover_flip() {
        let (tint, sheet) = fullmap_close_button_appearance(false);
        assert_eq!(sheet, 0);
        assert_eq!(tint, [130.0 / 255.0; 4]);
        let (tint, sheet) = fullmap_close_button_appearance(true);
        assert_eq!(sheet, 4);
        assert_eq!(tint, [1.0; 4]);
    }

    #[test]
    fn page_tab_x_at_1600() {
        // `screenWidth - 80 / -128 / -176` (`Main.cs:43923-43924,43936,43948`).
        assert_eq!(page_tab_x(1600.0, 0), 1520.0);
        assert_eq!(page_tab_x(1600.0, 1), 1472.0);
        assert_eq!(page_tab_x(1600.0, 2), 1424.0);
    }

    /// `Main.cs:43926/43938/43950`: a native 22x18 sheet at `(x, yPos)`, half-open.
    const SIZES: [(f32, f32); 3] = [(22.0, 18.0), (22.0, 18.0), (22.0, 18.0)];

    #[test]
    fn page_tab_hit_finds_each_tab_and_respects_the_half_open_edges() {
        let screen = Vec2::new(1600.0, 900.0);
        let y = 300.0;
        // (x, yPos) is the top-left; `+w` and `+h` are already outside.
        for (i, want) in [2, 1, 3].iter().enumerate() {
            let x = page_tab_x(screen.x, i);
            let inside = Vec2::new(x + 1.0, y + 1.0);
            assert_eq!(
                page_tab_hit(screen, y, inside, (0, 0), false, SIZES, false),
                Some(*want)
            );
            let corner = Vec2::new(x, y);
            assert_eq!(
                page_tab_hit(screen, y, corner, (0, 0), false, SIZES, false),
                Some(*want),
                "`Collision.CheckAABBvAABBCollision` is inclusive at the min corner"
            );
            let past = Vec2::new(x + 22.0, y + 1.0);
            assert_eq!(
                page_tab_hit(screen, y, past, (0, 0), false, SIZES, false),
                None,
                "... and exclusive at the max edge"
            );
            let below = Vec2::new(x + 1.0, y + 18.0);
            assert_eq!(
                page_tab_hit(screen, y, below, (0, 0), false, SIZES, false),
                None
            );
        }
    }

    #[test]
    fn page_tab_hit_gates_on_the_held_stack() {
        let screen = Vec2::new(1600.0, 900.0);
        let y = 300.0;
        let tab2 = Vec2::new(page_tab_x(screen.x, 0) + 4.0, y + 4.0);
        let tab1 = Vec2::new(page_tab_x(screen.x, 1) + 4.0, y + 4.0);
        // Anything held refuses every tab (`:43938`/`:43950`).
        assert_eq!(
            page_tab_hit(screen, y, tab2, (74, 3), false, SIZES, false),
            None
        );
        assert_eq!(
            page_tab_hit(screen, y, tab1, (74, 3), false, SIZES, false),
            None
        );
        // ... except tab 2 for a dye (`:43926` `Main.mouseItem.dye > 0`).
        assert_eq!(
            page_tab_hit(screen, y, tab2, (1007, 3), true, SIZES, false),
            Some(2)
        );
        assert_eq!(
            page_tab_hit(screen, y, tab1, (1007, 3), true, SIZES, false),
            None
        );
        // c22245/c22247: `!PlayerInput.IgnoreMouseInterface` (`Main.cs:43926`,
        // `:43938`, `:43950`) refuses every tab while an item is in use.
        for (x, _) in [(page_tab_x(screen.x, 0), 2), (page_tab_x(screen.x, 1), 1), (page_tab_x(screen.x, 2), 3)] {
            let p = Vec2::new(x + 4.0, y + 4.0);
            assert_eq!(page_tab_hit(screen, y, p, (0, 0), false, SIZES, true), None);
        }
    }

    #[test]
    fn page_tab_click_toggles_back_to_page_zero() {
        // `:43982-43989`: a different tab selects it, the same tab clears to 0.
        assert_eq!(page_tab_click(2, 0), Some(2));
        assert_eq!(page_tab_click(2, 2), Some(0));
        assert_eq!(page_tab_click(1, 0), Some(1));
        assert_eq!(page_tab_click(1, 1), Some(0));
        assert_eq!(page_tab_click(2, 1), Some(2));
        // Tab 3 is the capture-mode entry, not a page switch (`:43966-43981`).
        assert_eq!(page_tab_click(3, 0), None);
        assert_eq!(page_tab_click(3, 3), None);
    }

    #[test]
    fn select_equip_page_follows_the_held_item() {
        // Air has no opinion (`ItemSlot.cs:4657-4687`), so `Main.cs:43996-44000`
        // falls back to `EquipPageSelected`.
        assert_eq!(select_equip_page(0, 0, 2), -1);
        assert_eq!(select_equip_page(1, 0, 1), -1);
        // Armour and accessories force the equipment columns (`:4682-4685`).
        // 1 = Iron Pickaxe (not equipment), 4 = Iron Broadsword-equivalent
        // picks are data-driven below rather than hard-coded.
        let armour = (0u16..6196)
            .find(|&k| crate::itemdata::ITEMS[k as usize].head_slot != -1)
            .expect("a helmet exists");
        let acc = (0u16..6196)
            .find(|&k| crate::itemdata::ITEMS[k as usize].accessory)
            .expect("an accessory exists");
        assert_eq!(select_equip_page(armour, 1, 2), 0);
        assert_eq!(select_equip_page(acc, 1, 2), 0);
        assert_eq!(select_equip_page(1, 1, 2), -1, "a pickaxe forces nothing");
    }

    // A08-0311: a carried item with kind >= ITEMS.len() must not panic; C#
    // clamps invalid `type` to air, which yields no page opinion (`-1`).
    #[test]
    fn a08_0311_select_equip_page_out_of_range_kind_is_air() {
        assert_eq!(select_equip_page(6196, 1, 0), -1);
        assert_eq!(select_equip_page(u16::MAX, 5, 1), -1);
    }

    #[test]
    fn page_icon_selection() {
        assert_eq!(page_icon_index(2, 0), 2);
        assert_eq!(page_icon_index(2, 2), 3);
        assert_eq!(page_icon_index(1, 0), 4);
        assert_eq!(page_icon_index(1, 1), 5);
        assert_eq!(page_icon_index(3, 0), 8);
        assert_eq!(page_icon_index(3, 3), 10);
        assert_eq!(page_highlight_index(2), 6);
        assert_eq!(page_highlight_index(1), 7);
        assert_eq!(page_highlight_index(3), 9);
    }

    #[test]
    fn defense_shield_offset() {
        // `(inventoryX - 10 - 47 - 47 - 14, inventoryY + InventoryBack.Height()*0.5)`
        // (`Main.cs:43235`); the 52 px retail `Inventory_Back` sheet gives `y + 26`.
        let p = defense_shield_pos(100.0, 200.0, 52.0);
        assert_eq!(p, Vec2::new(100.0 - 118.0, 200.0 + 26.0));
    }

    #[test]
    fn pvp_icon_pos_at_1600() {
        // `num = 31`; `num2 = 707 - 124 + 1600 - 800 = 1383`; position `num2 - 10`.
        // `num3 = 114 + 0 + 62 + 15 - 12 = 179`.
        assert_eq!(pvp_anchor_x(1600.0, 0), 1383);
        assert_eq!(pvp_icon_xy(1600.0, 0, 0.0), (1373.0, 179.0));
        // Misc-equip page shifts x by `num + num/2 = 46` (`Main.cs:43801-43804`).
        assert_eq!(pvp_icon_xy(1600.0, 2, 0.0), (1419.0, 179.0));
    }

    #[test]
    fn pvp_team_pos_at_1600() {
        // `num3 += 60; num2 -= 10` then `(num2 + i%2*20, num3 + i/2*20)`.
        assert_eq!(pvp_team_xy(1600.0, 0, 0.0, 0), (1373.0, 239.0));
        assert_eq!(pvp_team_xy(1600.0, 0, 0.0, 1), (1393.0, 239.0));
        assert_eq!(pvp_team_xy(1600.0, 0, 0.0, 5), (1393.0, 279.0));
    }

    /// A state with both gates open and no cooldown — the multiplayer client's
    /// shape (`Main.cs:3121-3136`).
    fn live_state() -> PvpIconState {
        PvpIconState {
            pvp_draw: true,
            team_select_draw: true,
            hide: false,
            hostile: false,
            team: 0,
            team_cooldown: 0,
        }
    }

    #[test]
    fn pvp_toggle_hover_box_is_strict() {
        // At 1600x900 the icon sits at (1373, 179), so `num2 = 1383`, `num3 = 179`
        // and the box is `1383-7 < x < 1383+25`, `179-2 < y < 179+37`
        // (`Main.cs:43810`).
        assert!(pvp_hover(1400.0, 200.0, 1383, 179));
        // The centre of the sprite is `num2 - 10 + 10 = 1383` — inside.
        assert!(pvp_hover(1383.0, 179.0, 1383, 179));
        // Every edge is strict: the four boundary values miss.
        assert!(!pvp_hover(1376.0, 200.0, 1383, 179));
        assert!(!pvp_hover(1408.0, 200.0, 1383, 179));
        assert!(!pvp_hover(1400.0, 177.0, 1383, 179));
        assert!(!pvp_hover(1400.0, 216.0, 1383, 179));
    }

    #[test]
    fn pvp_hit_prefers_the_toggle_then_the_cells() {
        let screen = Vec2::new(1600.0, 900.0);
        let st = live_state();
        // The toggle's own box.
        assert!(matches!(
            pvp_hit(
                screen,
                0,
                0.0,
                &st,
                Vec2::new(1390.0, 190.0),
                Some((20, 20))
            ),
            Some(PvpHit::PvpToggle)
        ));
        // Team cell 0 is at (1373, 239) — its own centre hits `Team(0)`.
        assert!(matches!(
            pvp_hit(
                screen,
                0,
                0.0,
                &st,
                Vec2::new(1380.0, 246.0),
                Some((20, 20))
            ),
            Some(PvpHit::Team(0))
        ));
        // Cell 5 is at (1393, 279) (`i/2 == 2` row).
        assert!(matches!(
            pvp_hit(
                screen,
                0,
                0.0,
                &st,
                Vec2::new(1400.0, 286.0),
                Some((20, 20))
            ),
            Some(PvpHit::Team(5))
        ));
        // The gap between the columns (x in [1393, 1393) is the next cell) and
        // well below the grid miss everything.
        assert!(pvp_hit(
            screen,
            0,
            0.0,
            &st,
            Vec2::new(1300.0, 500.0),
            Some((20, 20))
        )
        .is_none());
    }

    #[test]
    fn pvp_hit_respects_the_draw_gates() {
        let screen = Vec2::new(1600.0, 900.0);
        let over_toggle = Vec2::new(1390.0, 190.0);
        let over_team = Vec2::new(1380.0, 246.0);
        // `Main.ShouldPVPDraw` off (`Main.cs:3121`: `netMode != 1`) hides both.
        let mut st = live_state();
        st.pvp_draw = false;
        st.team_select_draw = false;
        assert!(pvp_hit(screen, 0, 0.0, &st, over_toggle, Some((20, 20))).is_none());
        assert!(pvp_hit(screen, 0, 0.0, &st, over_team, Some((20, 20))).is_none());
        // `Main.hidePVPAndTeamIcons` (`Main.cs:43789-43796`) returns before the tests.
        let mut st = live_state();
        st.hide = true;
        assert!(pvp_hit(screen, 0, 0.0, &st, over_toggle, Some((20, 20))).is_none());
        // The toggle still works without the team grid (`ShouldTeamSelectDraw`
        // off, the single-player arm of `Main.cs:3123-3136`).
        let mut st = live_state();
        st.team_select_draw = false;
        assert!(matches!(
            pvp_hit(screen, 0, 0.0, &st, over_toggle, Some((20, 20))),
            Some(PvpHit::PvpToggle)
        ));
        assert!(pvp_hit(screen, 0, 0.0, &st, over_team, Some((20, 20))).is_none());
    }

    #[test]
    fn pvp_hit_follows_the_misc_equip_page_shift() {
        // `Main.cs:43801-43804`: `EquipPage == 2` moves the whole group right by 46.
        let screen = Vec2::new(1600.0, 900.0);
        let st = live_state();
        let old = Vec2::new(1390.0, 190.0);
        assert!(pvp_hit(screen, 0, 0.0, &st, old, Some((20, 20))).is_some());
        assert!(pvp_hit(screen, 2, 0.0, &st, old, Some((20, 20))).is_none());
        let shifted = Vec2::new(old.x + 46.0, old.y);
        assert!(matches!(
            pvp_hit(screen, 2, 0.0, &st, shifted, Some((20, 20))),
            Some(PvpHit::PvpToggle)
        ));
    }

    #[test]
    fn team_hover_uses_the_narrowed_cell() {
        // `:43850-43908`: cell 0 is the full `rectangle2` width; the
        // `r.Width = rectangle2.Width - 2` assignment at the end of the
        // iteration narrows every LATER cell. K10-23.
        assert!(team_hover(Vec2::new(1373.0, 239.0), 1373, 239, 0, 20, 20));
        assert!(team_hover(Vec2::new(1390.0, 258.0), 1373, 239, 0, 20, 20));
        // Cell 0 keeps the last column (x + w - 1).
        assert!(team_hover(Vec2::new(1392.0, 250.0), 1373, 239, 0, 20, 20));
        assert!(!team_hover(Vec2::new(1393.0, 250.0), 1373, 239, 0, 20, 20));
        assert!(!team_hover(Vec2::new(1380.0, 259.0), 1373, 239, 0, 20, 20));
        // Cell 1 starts one step of 20 px to the right and is narrowed to 18.
        assert!(team_hover(Vec2::new(1393.0, 239.0), 1373, 239, 1, 20, 20));
        assert!(team_hover(Vec2::new(1410.0, 239.0), 1373, 239, 1, 20, 20));
        assert!(!team_hover(Vec2::new(1411.0, 239.0), 1373, 239, 1, 20, 20));
    }

    #[test]
    fn pvp_hover_keys_follow_lang_keys() {
        // `Main.cs:43817`: the toggle says what the click will do.
        assert_eq!(pvp_hover_key(false), "UI.PvpIcon_Inactive");
        assert_eq!(pvp_hover_key(true), "UI.PvpIcon_Active");
        // `Main.cs:43864-43883`: `UI.TeamIcon{None,Red,Green,Blue,Yellow,Pink}`
        // with `_Active` on the player's own team, `_Inactive` otherwise.
        assert_eq!(team_hover_key(0, 0), "UI.TeamIconNone_Active");
        assert_eq!(team_hover_key(0, 3), "UI.TeamIconNone_Inactive");
        assert_eq!(team_hover_key(1, 1), "UI.TeamIconRed_Active");
        assert_eq!(team_hover_key(2, 1), "UI.TeamIconGreen_Inactive");
        assert_eq!(team_hover_key(3, 3), "UI.TeamIconBlue_Active");
        assert_eq!(team_hover_key(4, 0), "UI.TeamIconYellow_Inactive");
        assert_eq!(team_hover_key(5, 5), "UI.TeamIconPink_Active");
    }

    #[test]
    fn pvp_click_gates_on_the_cooldown_and_the_current_team() {
        let st = live_state();
        // `:43822`: the toggle flips whenever the cooldown is clear.
        assert!(matches!(
            pvp_click(&st, &PvpHit::PvpToggle),
            Some(PvpClick::ToggleHostile)
        ));
        // `:43886`: a different team is accepted…
        assert!(matches!(
            pvp_click(&st, &PvpHit::Team(3)),
            Some(PvpClick::SetTeam(3))
        ));
        // …but the player's own team is refused (`player.team != i`).
        assert!(pvp_click(&st, &PvpHit::Team(0)).is_none());
        let mut own = live_state();
        own.team = 3;
        assert!(pvp_click(&own, &PvpHit::Team(3)).is_none());
        assert!(matches!(
            pvp_click(&own, &PvpHit::Team(0)),
            Some(PvpClick::SetTeam(0))
        ));
        // A live `teamCooldown` (`:43805`, 0.25 tint) refuses everything.
        let mut cooling = live_state();
        cooling.team_cooldown = TEAM_COOLDOWN_LEN;
        assert!(pvp_click(&cooling, &PvpHit::PvpToggle).is_none());
        assert!(pvp_click(&cooling, &PvpHit::Team(4)).is_none());
        // One tick left is still closed — the C# compares against 0.
        cooling.team_cooldown = 1;
        assert!(pvp_click(&cooling, &PvpHit::PvpToggle).is_none());
    }

    #[test]
    fn hotbar_lock_y_both_branches() {
        // `num = 21 + pivotTopLeftY` (0), or `pivotTopLeftY` when pushed up.
        assert_eq!(hotbar_lock_y(false), 21.0);
        assert_eq!(hotbar_lock_y(true), 0.0);
    }

    // W4-g21 batch 5 (hosts 71/72/73) — WRITTEN NOT RUN (code-only mode).
    // The icon sheets stand in at synthetic sizes; the geometry is the C#'s
    // `Frame(...)` cell × 0.9 at the literal y, strict on all edges.

    /// A lookups rig with the three batch-5 icon sheets at round sizes:
    /// Lock 20x22 (Frame(2) → 10x22), BlockReplace 36x26 (Frame(3) → 12x26),
    /// Extra_211 52x28 (Frame(4) → 13x28).
    fn icon_lookups() -> assets::Lookups {
        let rect = |w, h| {
            Some(tr_render::SheetRect {
                x: 0,
                y: 0,
                width: w,
                height: h,
                plain_frame: (0, 0),
            })
        };
        let mut lk = assets::Lookups::default();
        lk.atlas_size = (8192, 8192);
        lk.hb_lock = [rect(20, 22), rect(20, 22)];
        lk.block_replace = rect(36, 26);
        lk.torch_biome = rect(52, 28);
        lk
    }

    /// `Main.cs:43624`/`:43669`/`:43709` — the three hover boxes at the
    /// literal ys (21/44/68 idle, 0/23/47 pushed up), cell size × 0.9,
    /// strict on all four edges (the C#'s `>` / `<`, not `>=` / `<=`).
    #[test]
    fn batch5_icon_hit_boxes_match_the_frame_cells() {
        let lk = icon_lookups();
        // Hotbar lock: cell 10x22 → box (0,21)..(9,40.8) idle.
        assert!(hotbar_lock_hit(&lk, false, Vec2::new(4.0, 30.0), false));
        assert!(!hotbar_lock_hit(&lk, false, Vec2::new(0.0, 30.0), false), "x strict");
        assert!(!hotbar_lock_hit(&lk, false, Vec2::new(9.0, 30.0), false), "right strict");
        assert!(!hotbar_lock_hit(&lk, false, Vec2::new(4.0, 21.0), false), "top strict");
        // The C# reads the int `Main.mouseY`, so the first integer at/below
        // the 40.8 bottom edge is 41 (40 still truncates inside the box).
        assert!(!hotbar_lock_hit(&lk, false, Vec2::new(4.0, 41.0), false), "bottom strict");
        // Pushed up: y = 0 (`:43618`).
        assert!(hotbar_lock_hit(&lk, true, Vec2::new(4.0, 5.0), false));
        assert!(!hotbar_lock_hit(&lk, true, Vec2::new(4.0, 30.0), false));
        // Block replace: cell 12x26 → box (0,44)..(10.8,67.4) idle,
        // (0,23)..(10.8,46.4) pushed up (`:43657-43662`).
        assert!(block_replace_hit(&lk, false, Vec2::new(5.0, 50.0), false));
        // Int mouse: 10 truncates inside 10.8; 11 is the first miss.
        assert!(!block_replace_hit(&lk, false, Vec2::new(11.0, 50.0), false));
        assert!(block_replace_hit(&lk, true, Vec2::new(5.0, 30.0), false));
        assert!(!block_replace_hit(&lk, true, Vec2::new(5.0, 50.0), false));
        // Torch biome: cell 13x28 → box (0,68)..(11.7,93.2) idle,
        // (0,47)..(11.7,72.2) pushed up (`:43697-43702`).
        assert!(torch_biome_hit(&lk, false, Vec2::new(5.0, 75.0), false));
        // Int mouse: 11 truncates inside 11.7; 12 is the first miss.
        assert!(!torch_biome_hit(&lk, false, Vec2::new(12.0, 75.0), false));
        assert!(torch_biome_hit(&lk, true, Vec2::new(5.0, 50.0), false));
        assert!(!torch_biome_hit(&lk, true, Vec2::new(5.0, 75.0), false));
        // A missing sheet never hits (the C# would draw nothing).
        let empty = assets::Lookups::default();
        assert!(!hotbar_lock_hit(&empty, false, Vec2::new(4.0, 30.0), false));
        assert!(!block_replace_hit(&empty, false, Vec2::new(5.0, 50.0), false));
        assert!(!torch_biome_hit(&empty, false, Vec2::new(5.0, 75.0), false));
    }

    /// c22262/c22268 - `!PlayerInput.IgnoreMouseInterface` gates the hotbar-lock,
    /// block-replace, torch-biome and map-style hovers (`Main.cs:43624`,
    /// `:43669`, `:43709`, `:42173`): an item in use refuses every hit.
    #[test]
    fn batch5_icon_hits_are_gated_by_ignore_mouse_interface() {
        let lk = icon_lookups();
        assert!(!hotbar_lock_hit(&lk, false, Vec2::new(4.0, 30.0), true));
        assert!(!block_replace_hit(&lk, false, Vec2::new(5.0, 50.0), true));
        assert!(!torch_biome_hit(&lk, false, Vec2::new(5.0, 75.0), true));
        let screen = Vec2::new(1600.0, 900.0);
        // `Main.cs:42141-42173`: icon 0 sits at (1160, 40); its 32x30 box is
        // inclusive and gated `!IgnoreMouseInterface`.
        let inside = Vec2::new(1160.0, 40.0);
        assert!(map_icon_hovered(0, screen, inside, false));
        assert!(!map_icon_hovered(0, screen, inside, true));
        assert!(map_icon_hovered(0, screen, Vec2::new(1160.0 + 32.0, 40.0 + 30.0), false));
        assert!(!map_icon_hovered(0, screen, Vec2::new(1160.0 + 33.0, 40.0), false));
    }

    /// c22271 - `Main.cs:43667,43685`, `:43707,43725`: the idle/hover frame
    /// columns of the block-replace and torch-biome icons.
    #[test]
    fn batch5_toggle_icon_frame_columns() {
        assert_eq!(block_replace_frame_columns(true), (0, 2));
        assert_eq!(block_replace_frame_columns(false), (1, 2));
        assert_eq!(torch_biome_frame_columns(true), (1, 3));
        assert_eq!(torch_biome_frame_columns(false), (0, 2));
    }

    /// c22271 - `Main.cs:42212` `DoStatefulTickSound(ref mapStyleMouseOver,
    /// state)`: the latch ticks on entering an icon (state != -1), stays
    /// silent while held and on the exit to `-1`.
    #[test]
    fn map_style_hover_tick_latches_on_enter() {
        reset_equip_page_hover();
        assert!(!map_style_hover_tick(None));
        assert!(map_style_hover_tick(Some(2)));
        assert!(!map_style_hover_tick(Some(2)));
        assert!(map_style_hover_tick(Some(3)));
        assert!(!map_style_hover_tick(None));
        assert!(map_style_hover_tick(Some(0)));
        reset_equip_page_hover();
        assert!(map_style_hover_tick(Some(0)), "reset clears the latch");
        reset_equip_page_hover();
    }

    /// c22271 - `Main.cs:57567`: the close button's logical position scales by
    /// `Main.UIScale` into the physical target.
    #[test]
    fn fullmap_close_button_origin_scales_by_ui_scale() {
        let pos = fullmap_close_button_pos(Vec2::new(1600.0, 900.0), false);
        assert_eq!(fullmap_close_button_origin(pos, 1.0), [10.0, 860.0]);
        assert_eq!(fullmap_close_button_origin(pos, 2.0), [20.0, 1720.0]);
    }

    /// `Main.GetBuilderAccsCountToShow` (`Main.cs:48918-48923`): the exact
    /// sum `wires*6 + rulerLine + rulerGrid + autoActuator + autoPaint +
    /// blockReplaceIcons(1) + torchGodIcons(0|1)` — max 12. The ruler line
    /// is ON by default (`ResetEffects` re-sets it, `Player.cs:18693`), so
    /// the resting count is 2; the `>= 10` push-up gate
    /// (`:42129`/`:48682`) fires at wires + actuator + torch (6+1+1+1+1).
    #[test]
    fn batch5_builder_accs_count_and_push_gate() {
        // (wires, ruler_line, ruler_grid, actuator, paint, torches).
        // Everything off: block-replace only.
        assert_eq!(builder_accs_count_to_show(false, false, false, false, false, false), 1);
        // The default player: ruler line ON (`Player.cs:18693`) + block replace.
        assert_eq!(builder_accs_count_to_show(false, true, false, false, false, false), 2);
        assert_eq!(builder_accs_count_to_show(false, true, false, false, false, true), 3);
        assert_eq!(builder_accs_count_to_show(true, true, false, false, false, false), 8);
        // 9 < 10: no push-up; wires+actuator+torch with the ruler line = 10.
        assert_eq!(builder_accs_count_to_show(true, true, false, true, false, false), 9);
        assert!(builder_accs_count_to_show(true, true, false, true, false, false) < 10);
        assert_eq!(builder_accs_count_to_show(true, true, false, true, false, true), 10);
        assert!(builder_accs_count_to_show(true, true, false, true, false, true) >= 10);
        // Each extra toggle adds exactly 1; all on = the C# max of 12.
        assert_eq!(builder_accs_count_to_show(true, true, true, true, false, true), 11);
        assert_eq!(builder_accs_count_to_show(true, true, true, true, true, true), 12);
    }

    /// `DoStatefulTickSound(ref bool, bool)` (`Main.cs:3449-3459`) — the
    /// helper `draw_hotbar_lock` returns through: the tick fires on the
    /// ENTER edge only — a held hover and the exit edge are silent, a
    /// re-enter ticks again (`hotbarLockMouseOver`, `:43648`).
    #[test]
    fn batch5_hotbar_lock_hover_ticks_on_the_enter_edge_only() {
        let mut hover = false;
        // Enter: false -> true ticks.
        assert!(stateful_tick(&mut hover, true));
        assert!(hover);
        // Held hover: no tick.
        assert!(!stateful_tick(&mut hover, true));
        // Exit: true -> false is silent (`if (flag)` gates the play).
        assert!(!stateful_tick(&mut hover, false));
        assert!(!hover);
        // Re-enter ticks again.
        assert!(stateful_tick(&mut hover, true));
    }

    /// c2458 (`Main.cs:43628-43635`): on hover `DrawHotbarLockIcon` calls
    /// `MouseText(Lang.inter[5].Value, 0, 0)` while `!player[myPlayer].hbLocked`
    /// ("Hotbar unlocked") and `Lang.inter[6].Value` while locked ("Hotbar
    /// locked"); off-hover no label is queued. The two labels are distinct
    /// `LegacyInterface.5/6` rows (`en-US.Legacy.json`).
    #[test]
    fn c2458_hotbar_lock_hover_label_follows_the_lock_state() {
        assert_eq!(hotbar_lock_hover_text(false, false), None);
        assert_eq!(hotbar_lock_hover_text(false, true), None);
        let unlocked = hotbar_lock_hover_text(true, false);
        let locked = hotbar_lock_hover_text(true, true);
        assert_eq!(unlocked, Some(crate::lang::inter(5)));
        assert_eq!(locked, Some(crate::lang::inter(6)));
        assert_ne!(unlocked, locked, "Inter[5] and Inter[6] are distinct rows");
    }

    #[test]
    fn map_icon_rect_at_1600x900() {
        // `Main.cs:42145-42161`: `num12 = 1600 - 440`, `num13 = 40`,
        // `num16 = num12 + k*32 - num14`, `num14 = 0`.
        assert_eq!(map_icon_rect(0, Vec2::new(1600.0, 900.0)), [1160.0, 40.0]);
        assert_eq!(map_icon_rect(1, Vec2::new(1600.0, 900.0)), [1192.0, 40.0]);
        assert_eq!(map_icon_rect(2, Vec2::new(1600.0, 900.0)), [1224.0, 40.0]);
        assert_eq!(map_icon_rect(3, Vec2::new(1600.0, 900.0)), [1256.0, 40.0]);
        // The branch selector itself (`Main.cs:42147`): a >= 940 width is the
        // horizontal row, a narrower one stacks vertically.
        assert_eq!(map_icon_rect(0, Vec2::new(940.0, 900.0)), [500.0, 40.0]);
        assert_eq!(map_icon_rect(0, Vec2::new(939.0, 900.0)), [899.0, -200.0]);
    }

    #[test]
    fn map_icon_rect_below_940_branch_kept_for_fidelity() {
        // `Main.cs:42153-42165`: `num12 = num5 - 40`, `num13 = num6 - 200`, then
        // `num16 = num12; num17 = num13 + k*32 - num14`. Dead at the port's
        // reference resolutions, tested at 1600x900 through the `flag` form.
        let screen = Vec2::new(1600.0, 900.0);
        assert_eq!(map_icon_rect_flag(0, screen, true), [1560.0, -200.0]);
        assert_eq!(map_icon_rect_flag(1, screen, true), [1560.0, -168.0]);
        assert_eq!(map_icon_rect_flag(2, screen, true), [1560.0, -136.0]);
        assert_eq!(map_icon_rect_flag(3, screen, true), [1560.0, -104.0]);
    }

    #[test]
    fn map_icon_appearance_matches_the_tint_and_sheet_table() {
        // The whole-UI P4 plan's Task 3 table, oracles `Main.cs:42167-42176`.
        let c = |b: f32| [b / 255.0; 4];
        // Hovered: 255 + the `Map_{k+4}` sheet (`:42173-42176`), any style.
        assert_eq!(map_icon_appearance(2, 0, true), (c(255.0), 6));
        // k = 0 is never "active" (`:42169`): 120 (`:42168`).
        assert_eq!(map_icon_appearance(0, 0, false), (c(120.0), 0));
        assert_eq!(map_icon_appearance(0, 2, false), (c(120.0), 0));
        // The active style icon: `k > 0 && mapStyle == k - 1` -> 200
        // (`:42169-42172`).
        assert_eq!(map_icon_appearance(1, 0, false), (c(200.0), 1));
        assert_eq!(map_icon_appearance(2, 1, false), (c(200.0), 2));
        assert_eq!(map_icon_appearance(3, 2, false), (c(200.0), 3));
        // An inactive icon stays 120.
        assert_eq!(map_icon_appearance(1, 1, false), (c(120.0), 1));
    }
}
