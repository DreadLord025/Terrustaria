//! Inventory and hotbar slots: a faithful port of `ItemSlot.Draw`
//! (`decompiled/Terraria/UI/ItemSlot.cs:2083-2782`, w4-c23209).
//!
//! Covered contexts (the ones the P2 inventory panels use): 0 (main grid/hotbar),
//! 1 (coins), 2 (ammo), 3 (the world-chest panel, `Inventory_Back5`), 5 (reforge),
//! 6 (trash), 7 (guide), 8-12 (armour/vanity/dye), 13 (the closed hotbar,
//! `GUIHotbarDrawInner`), 21 (the mouse-carried item, no background —
//! `Main.cs:46359`), 22 (crafting materials, `Inventory_Back4`), 16-20 (misc
//! equips) and 33 (misc dyes).

use tr_render::{SheetRect, SpriteRenderer};

use super::coin_slot::{draw_item_coin, draw_item_coin_pulse, CoinDrawState, CoinSlotState};
use super::text::hud_item_text;
use crate::assets;
use crate::item::ItemSlot;

/// `ItemSlot.cs:2126-2286`: which `Inventory_Back*` sheet a slot uses.
///
/// The numbers are indices into this port's sheet set: `0` `Inventory_Back`,
/// `1` `Inventory_Back9`, `2` `Inventory_Back4`, `3` `Inventory_Back7`,
/// `4` `Inventory_Back13`, `5` `Inventory_Back3`, `6` `Inventory_Back12`,
/// `7` `Inventory_Back18`, `8` `Inventory_Back5`, `9` `Inventory_Back10`,
/// `10` `Inventory_Back6`, `11` `Inventory_Back2`, `12` `Inventory_Back8`.
/// Tests assert on this because `SheetRect` has no `PartialEq`.
fn context_texture_index(context: i32, index: i32) -> u8 {
    match context {
        // `ItemSlot.cs:2152-2155`: context 0, slot < 10 is `Inventory_Back9`.
        0 if index < 10 => 1,
        // `ItemSlot.cs:2126`: the default `value` (no switch case for these):
        // context 0 slot >= 10, coins (1) and ammo (2) keep `Inventory_Back`.
        0 | 1 | 2 => 0,
        // `ItemSlot.cs:2195-2197`: the world-chest slots (3) are
        // `Inventory_Back5`.
        3 => 8,
        // W4-g56 — `ItemSlot.cs:2198-2201`: the bank (4) AND void-vault (32)
        // slots are `Inventory_Back2`.
        4 | 32 => 11,
        // `ItemSlot.cs:2202-2205`: reforge (5) and guide (7) are `Inventory_Back4`.
        5 | 7 => 2,
        // `ItemSlot.cs:2244-2247`: crafting materials (22) are `Inventory_Back4`;
        // 42/43 share the C# case group but override to `Inventory_Back18`
        // (`:2248-2258`, handled below), so 22 keeps this sheet.
        22 => 2,
        // `ItemSlot.cs:2206-2208`: trash (6) is `Inventory_Back7`.
        6 => 3,
        // `ItemSlot.cs:2156-2160`: context 28 is `Inventory_Back7`; the C# also
        // forces `color2 = Color.White` there (draw-site tint, unported here).
        28 => 3,
        // `ItemSlot.cs:2169-2173`, `:2181-2185`, `:2191-2194`: armour (8/10),
        // vanity (9/11) and dye (12) are `Inventory_Back13`.
        8..=12 => 4,
        // `ItemSlot.cs:2161-2164`: misc equips (16-20) are `Inventory_Back3`.
        16..=20 => 5,
        // `ItemSlot.cs:2186-2190`: misc dyes (25/27/33) are `Inventory_Back12`.
        25 | 27 | 33 => 6,
        // `ItemSlot.cs:2174-2180`: equipment / display-doll contexts 23/24/26/
        // 38/39 are `Inventory_Back8`.
        23 | 24 | 26 | 38 | 39 => 12,
        // `ItemSlot.cs:2268-2278`: context 35 (`DrawGoldBGForCraftingMaterial`)
        // is `Inventory_Back2`.
        35 => 11,
        // `ItemSlot.cs:2244-2258` / `:2279-2284`: crafting contexts 41/42/43 end
        // up on `Inventory_Back18` (42/43 start on `_4` and are then overridden).
        41 | 42 | 43 => 7,
        // `ItemSlot.cs:2233-2240`: the Journey duplication grid — 29 (fully
        // researched) and 34 (partial) both ride `Inventory_Back18`.
        29 | 34 => 7,
        // `ItemSlot.Draw`'s context-15 arm (`ItemSlot.cs:2230-2232`): the
        // shop cells ride `Inventory_Back6`.
        15 => 10,
        // Contexts outside the ported set keep the default `Inventory_Back`.
        _ => 0,
    }
}

/// `ItemSlot.Draw`: the background sheet for a slot (`ItemSlot.cs:2126-2286`).
pub(crate) fn background_for(
    lookups: &assets::Lookups,
    context: i32,
    index: i32,
) -> Option<SheetRect> {
    match context_texture_index(context, index) {
        1 => lookups.ui_back_hotbar, // Inventory_Back9
        2 => lookups.ui_back4,       // Inventory_Back4
        3 => lookups.ui_back7,       // Inventory_Back7
        4 => lookups.ui_inv_bg13,    // Inventory_Back13
        5 => lookups.ui_back3,       // Inventory_Back3
        6 => lookups.ui_back12,      // Inventory_Back12
        7 => lookups.ui_back18,      // Inventory_Back18
        8 => lookups.ui_back5,       // Inventory_Back5
        9 => lookups.ui_back10,      // Inventory_Back10
        10 => lookups.ui_back6,      // Inventory_Back6
        11 => lookups.ui_back2,      // Inventory_Back2 (banks/vault, W4-g56)
        12 => lookups.ui_back8,      // Inventory_Back8 (23/24/26/38/39)
        _ => lookups.ui_back,        // Inventory_Back
    }
}

/// `ItemSlot.cs:2250-2252` (42/43, then `:2253-2258` overrides to Back18) /
/// `:2280-2282` (41): the `Inventory_Back18` tint for the crafting-recipe
/// slots (contexts 41/42/43) =
/// `ShiftBlueToCyanTheme(new Color(16, 36, 56, 180) * 0.9f)`.
///
/// `ItemSlot.cs:2324-2327` then multiplies it by `lightColor`; the crafting panel
/// passes `Color.White` (`NewCraftingUI.cs:563`), so this is applied as-is.
pub fn craft_slot_tint() -> [f32; 4] {
    super::color::tint(super::color::shift_blue_to_cyan(super::color::mul(
        [16, 36, 56, 180],
        0.9,
    )))
}

/// `ItemSlot.cs:2130-2137`'s favorited-background arm gate:
/// `!item.IsAir && item.favorited && ItemSlot.retainFavoriteOnMoveAt[context]`
/// (the contexts whose moves keep the flag — `chest::retain_favorite_on_move_at`).
/// Non-air is `count > 0` (the port's implicit-air shape).
pub(crate) fn favorited_background_active(context: i32, favorited: bool, item: &ItemSlot) -> bool {
    favorited && item.count > 0 && crate::chest::retain_favorite_on_move_at(context)
}

/// `ItemSlot.cs:2132-2136`: the sheet the favorited arm swaps in — the gold
/// `Inventory_Back10`, or `Inventory_Back19` for context 32 (the void
/// vault's purple frame, W4-g56). The tint stays `Main.inventoryBack`;
/// `Main.OurFavoriteColor` (`Main.cs:66748`) colours the tooltip name, not
/// the frame.
pub(crate) fn favorited_background_for(
    lookups: &assets::Lookups,
    context: i32,
) -> Option<SheetRect> {
    if context == 32 {
        // `:2133-2136` — the vault favorite frame; the packed sheet may be
        // absent (a content-less build), the gold frame stands in then.
        lookups.ui_back19.or(lookups.ui_back10)
    } else {
        lookups.ui_back10
    }
}

/// `ItemSlot.cs:2387-2454`: the `Extra_54` frame index for an empty equipment
/// slot (`num15`), or `-1` when the context has no glyph.
fn equip_glyph_index(context: i32, index: i32) -> i32 {
    match context {
        // `case 8:` and `case 23:` (`ItemSlot.cs:2390-2404`) — slot 0/1/2 ->
        // 0/6/12.
        8 | 23 => match index {
            0 => 0,
            1 => 6,
            2 => 12,
            _ => -1,
        },
        // `case 26:` (`:2405-2407`) — the single `0` glyph.
        26 => 0,
        // `case 9:` (`:2408-2421`) — slot 10/11/12 -> 3/9/15.
        9 => match index {
            10 => 3,
            11 => 9,
            12 => 15,
            _ => -1,
        },
        // `case 10:` and `case 24:` (`:2422-2425`) -> 11.
        10 | 24 => 11,
        // `case 11:` (`:2426-2428`) -> 2.
        11 => 2,
        // `case 12:`, `case 25:`, `case 27:` and `case 33:` (`:2429-2434`) -> 1.
        12 | 25 | 27 | 33 => 1,
        // `case 16:` (`:2435-2437`) -> 4.
        16 => 4,
        // `case 17:` and `case 39:` (`:2438-2441`) -> 13.
        17 | 39 => 13,
        // `case 18:` (`:2445-2447`) -> 7.
        18 => 7,
        // `case 19:` (`:2442-2444`) -> 10.
        19 => 10,
        // `case 20:` (`:2448-2450`) -> 17.
        20 => 17,
        // `case 7:` (`:2451-2453`) -> 18.
        7 => 18,
        // Contexts the C# switch has no `case` for keep the `-1` sentinel
        // (`int num15 = -1;`, `:2387`).
        _ => -1,
    }
}

/// `ItemSlot.cs:2478-2480`: the source sub-rect of the `Extra_54` sheet for glyph
/// `num15` — `Frame(3, 7, num15 % 3, num15 / 3)` with `Width`/`Height` shrunk by
/// 2 px. Returns `(offset_x, offset_y, width, height)` inside the sheet.
fn glyph_frame(sheet_w: u32, sheet_h: u32, num15: i32) -> Option<(u32, u32, u32, u32)> {
    if num15 < 0 || sheet_w < 3 || sheet_h < 7 {
        return None;
    }
    let fw = sheet_w / 3;
    let fh = sheet_h / 7;
    if fw < 3 || fh < 3 {
        return None;
    }
    Some((
        (num15 % 3) as u32 * fw,
        (num15 / 3) as u32 * fh,
        fw - 2,
        fh - 2,
    ))
}

/// `ItemSlot.cs:2759-2777`: the hotbar label is `slot + 1`, except slot 10 which
/// is drawn as `"0"`.
fn hotbar_digit(index: i32) -> String {
    let text = format!("{}", index + 1);
    if text == "10" {
        "0".to_string()
    } else {
        text
    }
}

/// `ItemSlot.cs:2761-2776`: the hotbar digit sits at
/// `position + (6, 4 + num29) * inventoryScale` with `num29 = selected ? -2 : 0`
/// and origin zero.
fn hotbar_digit_offset(x: f32, y: f32, selected: bool, scale: f32) -> (f32, f32) {
    let num29 = if selected { -2.0f32 } else { 0.0 };
    (x + 6.0 * scale, y + (4.0 + num29) * scale)
}

/// `ItemSlot.cs:2701-2709`: the closed-hotbar (context 13) digit sits at
/// `position + (8, 4) * inventoryScale` — unlike the context-0 row it never
/// lifts 2 px and is tinted by the caller's `lightColor`, not `Main.inventoryBack`.
fn closed_hotbar_digit_offset(x: f32, y: f32, scale: f32) -> (f32, f32) {
    (x + 8.0 * scale, y + 4.0 * scale)
}

/// `GUIHotbarDrawInner` (`Main.cs:44760-44761`): the `lightColor` every context-13
/// element is tinted by — `new Color(255, 255, 255, (int)(75f + 150f * scale))`,
/// so the item, its stack text and the digit fade with the slot's animation scale.
fn closed_hotbar_light_color(scale: f32) -> [f32; 4] {
    // `(int)(75f + 150f * num2)` (`Main.cs:44760`) — the C# truncates the alpha
    // to a byte BEFORE building the Color, so the port must truncate too (K1-20).
    [1.0, 1.0, 1.0, (75.0 + 150.0 * scale) as i32 as f32 / 255.0]
}

/// `GUIHotbarDrawInner` (`Main.cs:44758-44785`): the closed hotbar's per-slot
/// metrics at `scale` — the draw row `y` `(int)(20 + 22 * (1 - scale))` (`:44759`),
/// the x advance `(int)(InventoryBack.Width() * scale) + 4` (the retail sheet is 52 px
/// wide, `:44785`) and the untruncated `Width * scale` hover size the C# hit test uses
/// (`Main.cs:44762`). Returns `(y, x_advance, hover_size)`.
pub(crate) fn closed_hotbar_metrics(scale: f32) -> (f32, f32, f32) {
    let y = (20.0 + 22.0 * (1.0 - scale)) as i32 as f32;
    let advance = (52.0 * scale) as i32 as f32 + 4.0;
    (y, advance, 52.0 * scale)
}

/// `ItemSlot.cs:2209-2224`: the closed-hotbar (context 13) background — the
/// selected slot is the yellow `Inventory_Back14` at full white; the slot at
/// `Main.LocalPlayer.selectedItemState.Hotbar` (the last hotbar cell < 10 the
/// player stood on, `Player.cs:472-475`) is the white `Inventory_Back20` at
/// full white; every other slot stays on the default `Inventory_Back` at
/// `new Color(200, 200, 200, 200)`. `selected` is applied AFTER the Back20
/// arm, as in the C#.
pub(crate) fn closed_hotbar_background(
    lookups: &assets::Lookups,
    slot_index: usize,
    hotbar: usize,
    selected: bool,
) -> (Option<SheetRect>, [f32; 4]) {
    let mut sheet = lookups.ui_back;
    let mut b = 200.0 / 255.0;
    if slot_index == hotbar {
        sheet = lookups.ui_back20;
        b = 1.0;
    }
    if selected {
        sheet = lookups.ui_back_sel;
        b = 1.0;
    }
    (sheet, [b; 4])
}

/// `ItemSlot.cs:2691-2699`: the stack count's net top-left. The C# draws at
/// `position + (10, 26 + LineSpacing) * inventoryScale` with origin
/// `(0, LineSpacing)` and scale `num23 = inventoryScale * stackTextScale`;
/// `DrawString` scales the origin (`DynamicSpriteFont.cs:194`), so the net y
/// is `y + (26 + ls) * scale - ls * num23`. At rest (`stackTextScale = 1`)
/// the ls terms cancel and the count sits at `(10, 26) * scale`; during the
/// coin-jump text pulse the count lifts. Context 43 shifts `(-5, +7)` and
/// scales `num23` by 1.2 (`:2693-2697`).
fn stack_number_pos(
    x: f32,
    y: f32,
    scale: f32,
    line_spacing: f32,
    text_scale: f32,
    context: i32,
) -> (f32, f32) {
    let (mut ox, mut oy) = (10.0, 26.0 + line_spacing);
    let mut num23 = scale * text_scale;
    if context == 43 {
        ox += -5.0;
        oy += 7.0;
        num23 *= 1.2;
    }
    (x + ox * scale, y + oy * scale - line_spacing * num23)
}

/// `ChatManager.DrawColorCodedStringWithShadow` (`ChatManager.cs:335-355`): four
/// copies offset by `spread` along `±x`/`±y` (`ShadowDirections`,
/// `ChatManager.cs:30`), then the coloured text on top. The shadow colour is
/// `baseColor.MultiplyRGBA(Color.Black)` — black with the base colour's own alpha
/// (`ChatManager.cs:337`), so a slot faded by `lightColor` fades its shadow too.
fn hud_item_text_shadowed(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    x: f32,
    y: f32,
    scale: f32,
    color: [f32; 4],
    spread: f32,
    text: &str,
) {
    let shadow = [0.0, 0.0, 0.0, color[3]];
    for (dx, dy) in [(-1.0f32, 0.0f32), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
        hud_item_text(
            r,
            lookups,
            x + dx * spread,
            y + dy * spread,
            scale,
            shadow,
            text,
        );
    }
    hud_item_text(r, lookups, x, y, scale, color, text);
}

/// The item's own icon rect at a live animation frame — `Item_<id>` first, the
/// plain 16 px sheet as the fallback (the `draw_item_icon` lookup, shared with
/// the cursor interact-icon pass, `Main.DrawInterface_40_InteractItemIcon`).
/// `ticks` is the persistent 60 Hz `Main.itemAnimations[*].Frame` tick
/// ([`item_anim_tick`] — one increment per `Main.Update` from launch, NOT
/// `Player.miscCounter`, which resets at 300); a caller that draws a static
/// frame passes 0. Context `-1` is the non-31 arm of `ItemSlot.cs:2862-2871`
/// (the 5644 override-0 rule).
pub(crate) fn item_icon_rect(
    lookups: &assets::Lookups,
    kind: u16,
    ticks: u32,
) -> Option<([f32; 4], f32, f32)> {
    item_source_rect(lookups, kind, ticks, -1)
}

/// `Texture2D.Frame(1, rows, 0, frame_y, 0, -trim)` (`Utils.cs:1381-1386`):
/// the row height is the INTEGER `Height / rows`, then `Height -= trim`
/// (`DrawAnimationVertical.cs:56-57`; `DrawAnimationScryingOrb.cs:65` passes
/// `-2`), as the `(uv, w, h)` source rect. `h` is clamped at 0 only.
fn frame_rect(
    uv: [f32; 4],
    w: f32,
    h: f32,
    rows: u32,
    frame_y: u32,
    trim: i32,
) -> ([f32; 4], f32, f32) {
    let rows = rows.max(1) as i32;
    let row_h = h as i32 / rows;
    let visible_h = (row_h - trim).max(0);
    let px_v = (uv[3] - uv[1]) / h.max(1.0);
    let v0 = uv[1] + px_v * (frame_y as i32 * row_h) as f32;
    let v1 = v0 + px_v * visible_h as f32;
    ([uv[0], v0, uv[2], v1], w, visible_h as f32)
}

/// `Item.GetDrawHitbox(type, null).Size()` (`Item.cs:41787-41824`): the size the
/// cursor interact icon centres on (`Main.cs:46256-46257`). Food is one row of
/// the `Frame(1,3,0,1)` strip (`:41794-41797`); 75's `Frame(1,8)` and the
/// `Frame(1,4)` animation set are the first frame cell of that many rows
/// (`:41798-41816`); any other `Main.itemAnimations` entry (5644) is its live
/// `GetFrame` rect with the `Height -= 2` trim (`:41818-41820`,
/// `DrawAnimationVertical.cs:56-57`); everything else is `Frame()`, the whole
/// texture (`:41822`).
pub(crate) fn item_draw_hitbox_size(lookups: &assets::Lookups, kind: u16) -> Option<(f32, f32)> {
    let (_, w, h) = match lookups.item_icon(kind) {
        Some(v) => v,
        None => lookups.plain_tex(kind).map(|t| (t.uv, 16.0, 16.0))?,
    };
    let h_px = h as i32;
    if crate::sortdata::IS_FOOD.get(kind) {
        return Some((w, (h_px / 3) as f32));
    }
    match kind {
        // `Frame(1, 8)` (`Item.cs:41800-41801`).
        75 => return Some((w, (h_px / 8) as f32)),
        // `Frame(1, 4)` (`Item.cs:41802-41816`).
        520 | 521 | 547 | 548 | 549 | 575 | 3453 | 3454 | 3455 | 3580 | 3581 | 4068 | 4069
        | 4070 => return Some((w, (h_px / 4) as f32)),
        _ => {}
    }
    if let Some((_, frames, _, _)) = item_animation(kind) {
        let row_h = h_px / frames.max(1) as i32;
        return Some((w, (row_h - 2) as f32));
    }
    Some((w, h))
}

/// `Item.GetDrawHitbox(type, null)` (`Item.cs:41787-41824`) as the
/// `(uv, w, h)` source rect: the same arms as [`item_draw_hitbox_size`], with
/// the UV slice — food's `Frame(1, 3, 0, 1)` is row 1 of 3, 75's `Frame(1, 8)`
/// and the 520-series' `Frame(1, 4)` are row 0, 5644 is its live
/// `GetFrame` rect `Frame(1, 9, 0, frameY, 0, -2)` (`Height -= 2`), everything
/// else the whole sheet (`Frame()`, `:41822`).
pub(crate) fn item_draw_hitbox_rect(
    lookups: &assets::Lookups,
    kind: u16,
) -> Option<([f32; 4], f32, f32)> {
    let (uv, w, h) = match lookups.item_icon(kind) {
        Some(v) => v,
        None => lookups.plain_tex(kind).map(|t| (t.uv, 16.0, 16.0))?,
    };
    if crate::sortdata::IS_FOOD.get(kind) {
        return Some(frame_rect(uv, w, h, 3, 1, 0));
    }
    match kind {
        75 => return Some(frame_rect(uv, w, h, 8, 0, 0)),
        520 | 521 | 547 | 548 | 549 | 575 | 3453 | 3454 | 3455 | 3580 | 3581 | 4068
        | 4069 | 4070 => return Some(frame_rect(uv, w, h, 4, 0, 0)),
        _ => {}
    }
    if kind == 5644 {
        return Some(frame_rect(uv, w, h, 9, scrying_orb_frame(), 2));
    }
    Some((uv, w, h))
}

/// `Main.InitializeItemAnimations` (`Main.cs:3847-3893`, 1.4.6.2) reduced to
/// the inventory-affecting arms (K1-11). `ticks` = `DrawAnimationVertical`'s
/// `TicksPerFrame`, `frames` its `FrameCount`; `ping_pong`/`frozen` mirror the
/// two flags. The `IsFood` arm is `DrawAnimationVertical(int.MaxValue, 3)`;
/// 5644 is `DrawAnimationScryingOrb { TicksPerFrame = 7, FrameCount = 9 }`
/// (`Main.cs:3888-3892`) — its frame is the stateful [`ScryingOrbAnim`] (not a
/// vertical clock), so `frozen` keeps [`item_anim_frame`] at 0 and
/// [`item_anim_frame_ctx`] feeds the live orb frame in context 31; the
/// multi-row crop still applies (the whole strip must not be drawn).
fn item_animation(kind: u16) -> Option<(u32, u32, bool, bool)> {
    Some(match kind {
        // `Main.cs:3854-3868` — the (ticks, frames) rows.
        3581 => (4, 4, false, false),
        3580 => (6, 4, false, false),
        75 => (5, 8, true, false), // PingPong
        575 | 547 | 520 | 548 | 521 | 549 | 3453 | 3454 | 3455 => (6, 4, false, false),
        // `Main.cs:3869-3880` — `NotActuallyAnimating`: the frame stays 0.
        4068 | 4069 | 4070 => (6, 4, false, true),
        // `Main.cs:3881-3887` — the `IsFood` registration (int.MaxValue, 3);
        // `Main.cs:3888-3892` — the 5644 `DrawAnimationScryingOrb` (9 rows,
        // stateful [`ScryingOrbAnim`]): `item_anim_frame` stays 0, cropped to
        // one row.
        5644 => (u32::MAX, 9, false, true),
        _ if crate::sortdata::IS_FOOD.get(kind) => (u32::MAX, 3, false, true),
        _ => return None,
    })
}

/// `DrawAnimationScryingOrb` (`DataStructures/DrawAnimationScryingOrb.cs:6-67`,
/// `TicksPerFrame = 7`, `FrameCount = 9`): one animator per item TYPE
/// (`Main.itemAnimations[5644]`), advanced by `Update()` once per game update
/// from `Main.DoUpdate_AnimateItemIcons` (`Main.cs:17004-17014`, call `:17426`)
/// on `Main.rand`. `State` is 0 `Moving`, 1 `Frozen`, 2 `FrozenCenter`; the
/// C# field initialisers are `_dir = 1`, everything else 0.
#[derive(Clone, Copy, Debug)]
struct ScryingOrbAnim {
    state: u8,
    next_state_counter: i32,
    dir: i32,
    frame: i32,
    frame_counter: i32,
}

impl ScryingOrbAnim {
    const TICKS_PER_FRAME: i32 = 7;
    const FRAME_COUNT: i32 = 9;

    /// `DrawAnimationScryingOrb.Update` (`DrawAnimationScryingOrb.cs:21-57`).
    fn update(&mut self, rng: &mut tr_core::UnifiedRandom) {
        self.frame_counter += 1;
        if self.frame_counter < Self::TICKS_PER_FRAME {
            return;
        }
        self.frame_counter = 0;
        self.next_state_counter -= 1;
        if self.next_state_counter <= 0 {
            if self.state != 0 {
                self.state = 0;
                self.next_state_counter = rng.next_range(3, 9);
                if rng.next_max(4) == 0 {
                    self.dir *= -1;
                }
            } else {
                self.state = if rng.next_max(4) != 0 { 1 } else { 2 };
                self.next_state_counter = rng.next_range(7, 10);
            }
        } else if self.state == 0 {
            self.frame += self.dir;
            if self.frame >= Self::FRAME_COUNT {
                self.frame = 1;
            } else if self.frame <= 0 {
                self.frame = Self::FRAME_COUNT - 1;
            }
        }
    }

    /// `DrawAnimationScryingOrb.GetFrame`'s `frameY` with no override
    /// (`DrawAnimationScryingOrb.cs:59-66`): `FrozenCenter` draws frame 0.
    fn frame_y(&self) -> u32 {
        if self.state == 2 { 0 } else { self.frame.max(0) as u32 }
    }
}

/// The single `Main.itemAnimations[5644]` instance (`Main.InitializeItemAnimations`
/// registers one animator per type, `Main.cs:3888-3892`).
static SCRYING_ORB: std::sync::Mutex<ScryingOrbAnim> = std::sync::Mutex::new(ScryingOrbAnim {
    state: 0,
    next_state_counter: 0,
    dir: 1,
    frame: 0,
    frame_counter: 0,
});

/// `Main.DoUpdate_AnimateItemIcons` (`Main.cs:17004-17014`, call `:17426`):
/// each registered `Main.itemAnimations` entry's `Update()` once per game
/// update. Every `DrawAnimationVertical` increments its own `FrameCounter`
/// each call and `Frame` forever after (`DrawAnimationVertical.cs:21-39`),
/// from the `Main.InitializeItemAnimations` zero state (`Main.cs:6845`, once
/// at startup, never reset on world load), so one monotonic tick fed to
/// [`item_anim_frame`] reproduces their `Frame` exactly; the stateful 5644
/// `DrawAnimationScryingOrb` is ticked here on `Main.rand`.
static ITEM_ANIMATION_TICK: std::sync::atomic::AtomicU32 =
    std::sync::atomic::AtomicU32::new(0);

/// The monotonic 60 Hz `Main.itemAnimations[*]` tick — one increment per game
/// update by [`update_item_animations`], never wrapped at 3600 s.
pub(crate) fn item_animation_tick() -> u32 {
    ITEM_ANIMATION_TICK.load(std::sync::atomic::Ordering::Relaxed)
}

/// `Main.DoUpdate_AnimateItemIcons` (`Main.cs:17004-17014`): each registered
/// `Main.itemAnimations` entry's `Update()` once per game update, in
/// registration order (the vertical animations draw no RNG; the stateful 5644
/// `DrawAnimationScryingOrb` is last and draws `Main.rand`).
pub(crate) fn update_item_animations(rng: &mut tr_core::UnifiedRandom) {
    ITEM_ANIMATION_TICK.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    SCRYING_ORB
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .update(rng);
}

/// The live `DrawAnimationScryingOrb.Frame` (`_state != FrozenCenter ? Frame : 0`).
pub(crate) fn scrying_orb_frame() -> u32 {
    SCRYING_ORB
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .frame_y()
}

/// `Main.itemAnimations[*].Frame`'s clock: `pulse.item_anim_ticks` carries the
/// monotonic update tick (`item_animation_tick()`, advanced once per game
/// update by [`update_item_animations`] like `DoUpdate_AnimateItemIcons`,
/// `Main.cs:17004-17014` / `:17426`), NOT `pulse.global_time * 60` (wrapped at
/// 3600 s) and NOT `Player.miscCounter` (resets at 300 and is a different
/// phase). The tick is 0 for a static-frame pulse (`UiPulse::default()`).
fn item_anim_tick(pulse: super::UiPulse) -> u32 {
    pulse.item_anim_ticks
}

/// `DrawItemIcon`'s per-context frame rule (`ItemSlot.cs:2862-2871`, 1.4.6.2):
/// `frameCounterOverride = 0` only for the 5644 scrying orb outside context 31
/// (and while nobody is spectated — spectating is unported, so the local
/// player always takes the `!AnyoneToSpectate()` arm); every other animated
/// kind and 5644 in context 31 read the live `DrawAnimation` frame. The
/// scrying orb's `Main.rand` state machine is [`ScryingOrbAnim`], ticked once
/// per game update by [`update_item_animations`].
fn item_anim_frame_ctx(kind: u16, ticks: u32, context: i32) -> Option<u32> {
    if kind == 5644 {
        return Some(if context == 31 { scrying_orb_frame() } else { 0 });
    }
    item_anim_frame(kind, ticks)
}

/// `DrawAnimationVertical.GetFrame` (`DrawAnimationVertical.cs:41-68`) for the
/// live (`frameCounterOverride = -1`) arm: the animation's own `Frame` advances
/// once every `TicksPerFrame` game ticks; a ping-pong style folds past
/// `FrameCount`. `ticks` is the monotonic update tick ([`item_anim_tick`]), NOT
/// `Player.miscCounter` (which resets at 300 and is a different phase).
pub(crate) fn item_anim_frame(kind: u16, ticks: u32) -> Option<u32> {
    let (tpf, frames, ping_pong, frozen) = item_animation(kind)?;
    if frozen || tpf == 0 || frames == 0 {
        return Some(0);
    }
    let period = if ping_pong { frames * 2 - 2 } else { frames };
    if period == 0 {
        return Some(0);
    }
    let mut f = (ticks / tpf) % period;
    if ping_pong && f >= frames {
        f = frames * 2 - 2 - f;
    }
    Some(f)
}

/// `DrawItemIcon`'s source rect (`ItemSlot.cs:2854-2871`, 1.4.6.2):
/// `value.Frame()` for a static icon, else `Main.itemAnimations[type]`
/// `.GetFrame(value, frameCounterOverride)` — one of `FrameCount` rows with
/// `Height -= 2` (`DrawAnimationVertical.cs:56-57`). `context` feeds the 5644
/// override rule ([`item_anim_frame_ctx`]).
fn item_source_rect(
    lookups: &assets::Lookups,
    kind: u16,
    ticks: u32,
    context: i32,
) -> Option<([f32; 4], f32, f32)> {
    let (uv, w, h) = match lookups.item_icon(kind) {
        Some(v) => v,
        None => {
            // A08-0312 / `ItemSlot.cs:2860`: `TextureAssets.Item[type]`; the
            // port's tile fallback must index the TILE list by the item's
            // `createTile` (`registry::get(kind).tile`), not by the item id.
            let tile = crate::registry::get(kind).and_then(|d| d.tile)?;
            lookups.plain_tex(tile).map(|t| (t.uv, 16.0, 16.0))?
        }
    };
    let Some((_, frames, _, _)) = item_animation(kind) else {
        return Some((uv, w, h));
    };
    let frame = item_anim_frame_ctx(kind, ticks, context)?;
    Some(frame_rect(uv, w, h, frames, frame, 2))
}

/// `DrawItem_GetColorAndScale`'s size clamp (`ItemSlot.cs:2978-2981`): the
/// longest side over `size_limit` scales by `size_limit / longest`, under it
/// stays 1. The slot draws pass 32 (`ItemSlot.cs:2506`), the cursor icon pass
/// 9999 (`Main.cs:46257` — effectively no clamp).
pub(crate) fn icon_size_limit_scale(w: f32, h: f32, size_limit: f32) -> f32 {
    let longest = w.max(h);
    if longest > size_limit { size_limit / longest } else { 1.0 }
}

/// `ItemSlot.DrawItemIcon` (`ItemSlot.cs:2854-2963`, 1.4.6.2) with the live HUD
/// pulse (essScale/disco/gFade) and the monotonic `Main.itemAnimations` frame
/// clock ([`item_anim_tick`]). The item's own texture is centred on `center`,
/// its longest side clamped to `size_limit` px before the inventory scale
/// ([`icon_size_limit_scale`]), tinted through the full
/// `DrawItem_GetColorAndScale` → `GetItemLight` → `GetAlpha` chain
/// (`ItemSlot.cs:2880/2972-2987/2887`, K1-10) and the animation frame
/// (`:2861-2871`, K1-11). Context `-1` (no `ItemSlot.Draw` context): the
/// context-13 `item.color` `A = 255` override (`:2892-2894`) and the
/// 5667/6174 context-13 notification tail (`:2955-2961`) stay off.
///
/// Returns `finalDrawScale` (`ItemSlot.cs:2886,2951`), which the Cd ring and
/// the `expertOnly` marker reuse (`:2719-2731`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_item_icon_pulse(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    item: &ItemSlot,
    center: (f32, f32),
    scale: f32,
    tint: [f32; 4],
    size_limit: f32,
    item_fade: f32,
    pulse: super::UiPulse,
) -> f32 {
    // No context: only context 13 (the closed hotbar) forces the `item.color`
    // second-pass `A = 255` override and the notification tail; the slot path
    // passes the live context and notify flag.
    draw_item_icon_pulse_ctx(
        r, lookups, item, center, scale, tint, size_limit, item_fade, pulse, -1, false,
    )
}

/// [`draw_item_icon_pulse`] with the `ItemSlot.Draw` context, needed for the
/// `item.color` second pass's context-13 `A = 255` override
/// (`ItemSlot.cs:2892-2894`), the 5644 context-31 frame rule (`:2866-2869`)
/// and the 5667/6174 context-13 notification tail (`:2955-2961`; `notify_icon`
/// is `Main.LocalPlayer.ownedProjectileCounts[1098] > 0 || [1123] > 0`).
#[allow(clippy::too_many_arguments)]
fn draw_item_icon_pulse_ctx(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    item: &ItemSlot,
    center: (f32, f32),
    scale: f32,
    tint: [f32; 4],
    size_limit: f32,
    item_fade: f32,
    pulse: super::UiPulse,
    context: i32,
    notify_icon: bool,
) -> f32 {
    let (uv, iw, ih) = match item_source_rect(
        lookups,
        item.kind,
        item_anim_tick(pulse),
        context,
    ) {
        Some(v) => v,
        // No icon sheet: nothing is drawn, and the caller's ring falls back to
        // the plain `inventoryScale` (the C# always has a texture, `:2860`).
        None => return scale,
    };
    // `ItemSlot.DrawItem_GetColorAndScale` (`:2961-2976`): `itemLight` starts as
    // the caller's `currentWhite` (the port's normalised `tint`), `GetItemLight`
    // may tint/scale it, and `finalDrawScale = scale * sizeLimit-fit * scale2`.
    let (item_light, s) = crate::render::te_furniture::draw_item_color_and_scale(
        item.kind,
        scale,
        color_bytes(tint),
        size_limit,
        iw as i32,
        ih as i32,
        pulse.ess_scale,
        pulse.disco,
    );
    // `:2881`: `item.GetAlpha(itemLight).MultiplyRGBA(White) * itemFade`.
    // `Item.alpha` is the `SetDefaults` value (`itemdata.rs`, e.g. Gel 23 =
    // 175, Gem 177 = 50); `item_get_alpha`'s default arm (`Item.cs:41515-41531`)
    // scales RGB by `(255-alpha)/255` and subtracts alpha from A.
    let item_alpha = crate::registry::get(item.kind).map(|d| d.alpha).unwrap_or(0);
    let alpha = crate::render::te_furniture::item_get_alpha(
        item.kind,
        item_alpha,
        pulse.g_fade,
        pulse.disco,
        item_light,
    );
    let (w, h) = (iw * s, ih * s);
    let c = [
        alpha[0] as f32 / 255.0 * item_fade,
        alpha[1] as f32 / 255.0 * item_fade,
        alpha[2] as f32 / 255.0 * item_fade,
        alpha[3] as f32 / 255.0 * item_fade,
    ];
    r.push_ui_sprite([center.0 - w * 0.5, center.1 - h * 0.5], [w, h], uv, c);
    // `ItemSlot.cs:2889-2897`: a non-`Color.Transparent` `item.color` draws the
    // icon a second time, tinted `item.GetColor(newColor).MultiplyRGBA(White) *
    // itemFade`, with context 13 forcing `newColor.A = 255` (`:2892-2894`).
    // The gate is `item.color != Color.Transparent` (`:2889`), where XNA's
    // `Color.Transparent` / `Item.ResetStats`'s `color = default`
    // (`Item.cs:41195`) is `(0, 0, 0, 0)` — the `(255, 255, 255, 0)` rows are
    // NOT Transparent and draw an alpha-0 env-light copy ([`item_color`]).
    let item_color = item_color(item.kind, pulse.player_colors);
    if item_color != [0, 0, 0, 0] {
        let mut new_color = color_bytes(tint);
        if context == 13 {
            new_color[3] = 255;
        }
        let g = crate::render::te_furniture::item_get_color(item_color, new_color);
        let c2 = [
            g[0] as f32 / 255.0 * item_fade,
            g[1] as f32 / 255.0 * item_fade,
            g[2] as f32 / 255.0 * item_fade,
            g[3] as f32 / 255.0 * item_fade,
        ];
        r.push_ui_sprite([center.0 - w * 0.5, center.1 - h * 0.5], [w, h], uv, c2);
    }
    // `ItemSlot.cs:2898-2933`: the glowMask overlay is drawn INSIDE
    // `DrawItemIcon`, so every caller (slot, cursor, crafting product, loadout
    // ghost) gets it. It rides the icon frame and the same `finalDrawScale`
    // (`s`) plus `itemFade`, `ItemSlot.cs:2926,2929`.
    draw_item_glow(r, lookups, item, center, s, pulse, item_fade, context);
    // `ItemSlot.cs:2941-2954`: the TrapSigned wire badge + the `Extra[258]`
    // unsafe badge, drawn after the glowmask at the icon frame's top-right.
    draw_item_icon_badges(r, lookups, item, center, iw, ih, s, tint, item_fade);
    // `ItemSlot.cs:2955-2961`: the third tail — the 5667/6174 context-13
    // notification bubble (`Extra[304]` force-load + `Utils.DrawNotificationIcon`)
    // while the local player owns projectile 1098 or 1123.
    if item_notify_icon_active(item.kind, context, notify_icon) {
        draw_item_notify_icon(r, lookups, center, scale, pulse.global_time);
    }
    // `DrawItemIcon` returns `finalDrawScale` (`:2951`).
    s
}

/// `ItemSlot.cs:2955-2961` (1.4.6.2): the third `DrawItemIcon` tail gate —
/// `(item.type == 5667 || item.type == 6174) && context == 13 &&
/// (Main.LocalPlayer.ownedProjectileCounts[1098] > 0 ||
/// ownedProjectileCounts[1123] > 0)`. `owns_notify_projectile` is that live
/// player bool, threaded from `draw_hud` (the port keeps it off until the
/// caller passes the counts).
fn item_notify_icon_active(kind: u16, context: i32, owns_notify_projectile: bool) -> bool {
    matches!(kind, 5667 | 6174) && context == 13 && owns_notify_projectile
}

/// `ItemSlot.cs:2955-2961` + `Utils.DrawNotificationIcon` (`Utils.cs:445-465`,
/// 1.4.6.2): the `UI_quickicon1` bubble at
/// `screenPositionForItemCenter + (14, -8) * scale`, rotation 0
/// (`rotationMultiplier = 0f`), origin `(w/2, h - 4)`, scale multiplier
/// `scale` (the `DrawItemIcon` parameter, not `finalDrawScale`). Its alpha is
/// `Color.Lerp(White, White with A = 255/2 = 127, sin(2π·(t % 1))·0.5 + 0.5)`
/// — the per-byte XNA Lerp (`ui::color::lerp`). Returns
/// `(top_left, size, tint)` for a sheet of `sheet` px.
fn item_notify_icon_draw(
    center: (f32, f32),
    sheet: (f32, f32),
    scale: f32,
    global_time: f32,
) -> ([f32; 2], [f32; 2], [f32; 4]) {
    let (w, h) = sheet;
    let amount = (std::f32::consts::TAU * (global_time % 1.0)).sin() * 0.5 + 0.5;
    let c = super::color::tint(super::color::lerp(
        [255, 255, 255, 255],
        [255, 255, 255, 127],
        amount,
    ));
    let px = center.0 + 14.0 * scale;
    let py = center.1 - 8.0 * scale;
    let origin = (w * 0.5 * scale, (h - 4.0) * scale);
    (
        [px - origin.0, py - origin.1],
        [w * scale, h * scale],
        c,
    )
}

/// Draw the 5667/6174 context-13 notification bubble through
/// [`item_notify_icon_draw`] (the `Extra[304]` force-load has no drawn quad of
/// its own; `Utils.DrawNotificationIcon` draws `Images/UI/UI_quickicon1`).
fn draw_item_notify_icon(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    center: (f32, f32),
    scale: f32,
    global_time: f32,
) {
    let Some(sheet) = lookups.ui_quickicon1 else {
        return;
    };
    let Some(uv) = lookups.hud_uv(Some(&sheet)) else {
        return;
    };
    let (pos, size, tint) = item_notify_icon_draw(
        center,
        (sheet.width as f32, sheet.height as f32),
        scale,
        global_time,
    );
    r.push_ui_sprite(pos, size, uv, tint);
}

/// `DrawItemIcon`'s two badge tails (`UI/ItemSlot.cs:2941-2954`):
///
/// * `ItemID.Sets.TrapSigned[item.type]` — the `Wires` sheet's `(4,58,8,8)`
///   cell at `Center + frame.Size()*0.45*(1,-1)*finalDrawScale`, origin
///   `(4,4)`, tint `environmentColor * itemFade` (`:2941-2946`);
/// * `ItemID.Sets.DrawUnsafeIndicator[item.type]` — the `Extra[258]` whole
///   frame at `Center + (frame.Size()*0.45 + (-4,-4))*(1,-1)*finalDrawScale`,
///   origin `frame.Size()/2`, same tint (`:2947-2954`).
///
/// The third tail (the 5667/6174 context-13 notification icon, `:2955-2961`)
/// rides right after these in `draw_item_icon_pulse_ctx`.
#[allow(clippy::too_many_arguments)]
fn draw_item_icon_badges(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    item: &ItemSlot,
    center: (f32, f32),
    iw: f32,
    ih: f32,
    final_scale: f32,
    tint: [f32; 4],
    item_fade: f32,
) {
    let fade = [
        tint[0] * item_fade,
        tint[1] * item_fade,
        tint[2] * item_fade,
        tint[3] * item_fade,
    ];
    let (fw, fh) = (iw, ih);
    if crate::id_tables::item_trap_signed(item.kind) {
        if let Some(wire) = lookups.wire.as_ref() {
            // `new Rectangle(4, 58, 8, 8)` on `TextureAssets.Wire`.
            let uv = crate::assets::uv_rect(wire, lookups.atlas_size, 4, 58, 8, 8);
            let s = 8.0 * final_scale;
            let px = center.0 + fw * 0.45 * final_scale;
            let py = center.1 - fh * 0.45 * final_scale;
            // Origin `(4,4)` in source pixels.
            r.push_ui_sprite(
                [px - 4.0 * final_scale, py - 4.0 * final_scale],
                [s, s],
                uv,
                fade,
            );
        }
    }
    if crate::id_tables::item_draw_unsafe_indicator(item.kind) {
        if let Some(rect) = lookups.extra_258.as_ref() {
            if let Some(uv) = lookups.hud_uv(Some(rect)) {
                let px = center.0 + (fw * 0.45 - 4.0) * final_scale;
                let py = center.1 - (fh * 0.45 - 4.0) * final_scale;
                let w = rect.width as f32 * final_scale;
                let h = rect.height as f32 * final_scale;
                // `frame2.Size() / 2` origin → centred on the anchor point.
                r.push_ui_sprite([px - w * 0.5, py - h * 0.5], [w, h], uv, fade);
            }
        }
    }
}

/// The C# `Color` byte view of the port's normalised tint (`Color.White` →
/// `[255;4]`).
fn color_bytes(c: [f32; 4]) -> [u8; 4] {
    [
        (c[0] * 255.0).round() as u8,
        (c[1] * 255.0).round() as u8,
        (c[2] * 255.0).round() as u8,
        (c[3] * 255.0).round() as u8,
    ]
}

/// `Item.SetDefaults`'s non-`Color.Transparent` `item.color` rows — the kinds
/// whose `DrawItemIcon` second pass renders (`ItemSlot.cs:2889`), with RAW
/// `Item.SetDefaults` colours (`Item.GetColor`, `Item.cs:41535-41574`, then
/// applies the environment light):
///   * 22 `[160,145,130,110]` (`Item.cs:1600`), 23 Gel `[0,80,255,100]`
///     (`:1614`), 65 `[150,150,150,0]` (`:2028`), 319 `[123,167,163,255]`
///     (`:4546`);
///   * 282/286/823/3002/3112/4776 `[255,255,255,0]`
///     (`Item.cs:4164/4204/9438/23336/24285/33220`) — NOT `Color.Transparent`
///     (that is `(0,0,0,0)`, the `ResetStats` `color = default` at `:41195`):
///     `item.color != Color.Transparent` is true, so the second pass draws the
///     alpha-0 env-light copy;
///   * 269 (shirt, `Item.cs:4008`), 270 (pants, `:4014`), 271 (hair, `:4020`),
///     5104-5106 (hair, `:34619`), 5136 (`:34843`) and 5305 (`:35638`): the
///     `Main.player[Main.myPlayer]` live colours carried by
///     [`super::PlayerColors`] (`Item.SetDefaults` copies them into
///     `item.color`, alpha 255).
///
/// `[0, 0, 0, 0]` is `Color.Transparent` (skip; do not use `Option::is_some`).
pub(super) fn item_color(kind: u16, pc: super::PlayerColors) -> [u8; 4] {
    if let Some(color) = crate::registry::get(kind).and_then(|d| d.color) {
        return color;
    }
    use crate::itemdata::PlayerColorSource::{Hair, Pants, Shirt, Skin};
    match crate::itemdata::player_color_source(kind) {
        Some(Shirt) => pc.shirt,
        Some(Pants) => pc.pants,
        Some(Hair) => pc.hair,
        Some(Skin) => pc.skin,
        None => [0, 0, 0, 0],
    }
}

/// `ItemSlot.cs:2921-2925` (case 3858, the Monk Staff T3): the `Glow_233`
/// overlay is `Frame(1, 3, 0, LocalPlayer.miscCounter % 15 / 5)` with
/// `Height -= 2`. Returns the `(sx, sy, w, h)` cell of the 1x3 `sheet`.
fn monk_staff_glow_cell(sheet_w: u32, sheet_h: u32, misc_counter: u32) -> (i32, i32, u32, u32) {
    let row_h = sheet_h / 3;
    let row = (misc_counter % 15 / 5) as i32;
    (0, row * row_h as i32, sheet_w, row_h.saturating_sub(2))
}

/// `ItemSlot.cs:2898-2939` (1.4.6.2, W4-g35): the item's glowMask overlay, drawn
/// at the icon's own centre/scale with `origin = rectangle.Size() / 2`. The
/// rect is the icon frame — the `Main.itemAnimations` frame when the kind is
/// animated (K1-11, `:2900` `rectangle = frame`, same per-context rule as the
/// icon) — EXCEPT the Monk Staff T3 3858's
/// `Glow_233.Frame(1, 3, 0, LocalPlayer.miscCounter % 15 / 5)` with
/// `Height -= 2` (`:2921-2925`). The 5670/5671 pair draws TWICE (`:2934-2939`):
/// the phase colour, then the `drawColor: true` copy (A 127). The context-37
/// `num` stays 1 (no overdraw system). Every quad is scaled by `item_fade`
/// (`:2936,2939`). Returns the quad count.
#[allow(clippy::too_many_arguments)]
fn draw_item_glow(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    item: &ItemSlot,
    center: (f32, f32),
    final_scale: f32,
    pulse: super::UiPulse,
    item_fade: f32,
    context: i32,
) -> u32 {
    if !item_glow_active(item.kind) {
        return 0;
    }
    let def = crate::registry::get(item.kind).expect("the gate read the row");
    // The icon's own animated frame + clamp (the glow rides the same frame as
    // its icon, `:2900`), from the global `DrawAnimation` clock.
    let (_, iw, ih) = match item_source_rect(
        lookups,
        item.kind,
        item_anim_tick(pulse),
        context,
    ) {
        Some(v) => v,
        None => return 0,
    };
    // `:2926,2929`: the glow uses the SAME `finalDrawScale` as the icon.
    let s = final_scale;
    let name = format!("Glow_{}", def.glow_mask);
    let shoot = def.projectile.unwrap_or(0);
    let tint = item_glow_tint(item.kind, shoot, pulse);
    // `ItemSlot.cs:2926,2929`: every glow quad is `color * itemFade`, so a
    // dimmed slot (0.5) fades its glow too (K1-9). `draw_shared_item` reaches
    // this through `draw_item_icon_pulse`, so the loadout ghost glows too.
    let f = |c: [u8; 4]| {
        [
            c[0] as f32 / 255.0 * item_fade,
            c[1] as f32 / 255.0 * item_fade,
            c[2] as f32 / 255.0 * item_fade,
            c[3] as f32 / 255.0 * item_fade,
        ]
    };
    let mut quads = 0;
    // The 3858 rect override: the Glow_233 3-row strip, the miscCounter row.
    if item.kind == 3858 {
        let Some(rect) = lookups.glow_sheets.get("Glow_233") else {
            return 0;
        };
        let (sx, sy, sw, sh) = monk_staff_glow_cell(rect.width, rect.height, pulse.misc_counter);
        let Some(uv) = lookups.glow_uv("Glow_233", sx, sy, sw, sh) else {
            return 0;
        };
        let (w, h) = (sw as f32 * s, sh as f32 * s);
        r.push_ui_sprite([center.0 - w * 0.5, center.1 - h * 0.5], [w, h], uv, f(tint));
        return 1;
    }
    let frame = item_anim_frame_ctx(item.kind, item_anim_tick(pulse), context).unwrap_or(0);
    let frame_h = ih + 2.0;
    let sy = (frame as f32 * frame_h) as i32;
    let Some(uv) = lookups.glow_uv(&name, 0, sy, iw as u32, ih as u32) else {
        return 0;
    };
    let (w, h) = (iw * s, ih * s);
    let tl = [center.0 - w * 0.5, center.1 - h * 0.5];
    if matches!(item.kind, 5670 | 5671) {
        // `ItemSlot.cs:2934-2939`: the first copy at the phase colour, then
        // the `drawColor: true` A-127 copy.
        r.push_ui_sprite(tl, [w, h], uv, f(tint));
        let second = phase_color(shoot, pulse.misc_counter, true);
        r.push_ui_sprite(tl, [w, h], uv, f(second));
        quads += 2;
    } else {
        r.push_ui_sprite(tl, [w, h], uv, f(tint));
        quads += 1;
    }
    quads
}

/// `UIItemIcon.DrawSelf` (`UIItemIcon.cs:21-25`): `ItemSlot.DrawItemIcon(
/// item, 31, sb, dimensions.Center(), item.scale, 32f, White)` — the debug
/// loadout rows' and bestiary info lines' 32 px preview icons (W4-d85). The
/// item's own `scale` is the `ItemDef.scale` the registry carries.
/// `UIItemIcon.DrawSelf` sets `_blackedOut ? Black : White` (the port's callers
/// draw only the white arm) and `ItemSlot.DrawItemIcon` then reads the live
/// `Main.itemAnimations` frame, the `GetItemLight` `Main.essScale`/`Main.
/// DiscoR/G/B` feeds, `Main.gFade` and `Main.GlobalTimeWrappedHourly`
/// (`ItemSlot.cs:2862-2871`, `:2880-2939`). Context 31 is also the one arm
/// where the 5644 scrying orb's `frameCounterOverride` stays `-1` (`:2866`).
/// Callers thread the `draw_hud` pulse (`ui/bestiary.rs` info rows and
/// `ui/debug_loadouts.rs` rows).
pub(crate) fn draw_item_icon_32_pulse(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    item: &ItemSlot,
    center: (f32, f32),
    pulse: super::UiPulse,
) {
    let scale = crate::registry::get(item.kind).map(|d| d.scale).unwrap_or(1.0);
    // `UIItemIcon`'s draw passes `32f` as the size limit and no fade.
    draw_item_icon_pulse_ctx(
        r, lookups, item, center, scale, [1.0; 4], 32.0, 1.0, pulse, 31, false,
    );
}

/// `ItemSlot.cs:2898`'s gate (W4-g35): the glow overlay draws for every
/// `item.glowMask != -1` EXCEPT the Spirit Flame 3779, the Light's Bane 46
/// and the Dead Cells Flint 5462 (their slashes draw their own glows).
pub(crate) fn item_glow_active(kind: u16) -> bool {
    if matches!(kind, 3779 | 46 | 5462) {
        return false;
    }
    crate::registry::get(kind).is_some_and(|d| d.glow_mask != -1)
}

/// `Item.GetPhaseColorDirect` (`Item.cs:41302-41359`): the nine-entry
/// `_phaseColors` ramp (`:41247-41258` — 1059-1064, 1071, 1075, 1059 again).
/// `new Color(float, float, float)` (`Item.cs:41358`) is FNA's
/// `Math.Round(MathHelper.Clamp(v, 0f, 1f) * 255f)` — **banker's rounding**
/// (0.1 → 25.5 → 26, 0.5 → 127.5 → 128, 0.9 → 229.5 → 230; the 1.2/1.05
/// channels clamp to 255), A = 255. Same palette as `proj_lights_a.rs:1123`.
const PHASE_COLORS: [[u8; 4]; 9] = [
    [26, 128, 255, 255],  // 1059: (0.1, 0.5, 1.2)
    [255, 51, 26, 255],   // 1060: (1, 0.2, 0.1)
    [26, 255, 51, 255],   // 1061: (0.1, 1, 0.2)
    [204, 26, 255, 255],  // 1062: (0.8, 0.1, 1)
    [204, 230, 255, 255], // 1063: (0.8, 0.9, 1)
    [204, 204, 0, 255],   // 1064: (0.8, 0.8, 0)
    [230, 128, 0, 255],   // 1071: (0.9, 0.5, 0)
    [255, 26, 102, 255],  // 1075: (1.05, 0.1, 0.4)
    [26, 128, 255, 255],  // 1059 again
];

/// `Utils.MultiLerp` (`Utils.cs:292-303`) over [`PHASE_COLORS`]: the segment
/// walk stops at index 7, and `Color.Lerp` clamps `amount` to `[0, 1]` (FNA
/// `Color.Lerp`), so a `percent > 1` saturates at the last colour and a
/// negative one at the first (`A08-0384`).
/// The caller passes [`Item.GetPhaseColor`]'s wrapped
/// `miscCounterNormalized = miscCounter / 300f` (`Player.cs:3376`, the
/// `miscCounter` resets at 300 — `Player.cs:29538-29544`), so `percent` stays in
/// `[0, 1)`.
fn phase_multi_lerp(percent: f32) -> [u8; 4] {
    let num = 1.0 / (PHASE_COLORS.len() as f32 - 1.0);
    let mut num2 = num;
    let mut num3 = 0usize;
    while percent / num2 > 1.0 && num3 < PHASE_COLORS.len() - 2 {
        num2 += num;
        num3 += 1;
    }
    // FNA `Color.Lerp` clamps `amount` to 0..1 (`A08-0384 / Utils.cs:302`).
    let amount = ((percent - num * num3 as f32) / num).clamp(0.0, 1.0);
    let (a, b) = (PHASE_COLORS[num3], PHASE_COLORS[num3 + 1]);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * amount) as i32 as u8;
    [l(a[0], b[0]), l(a[1], b[1]), l(a[2], b[2]), l(a[3], b[3])]
}

/// `Item.GetPhaseColor` (`Item.cs:41243-41300`): the fixed-colour arms for the
/// phaseblades / phasesabers (1059/1065, 1060/1066, 1061/1067, 1062/1068,
/// 1063/1069, 1064/1070, 1071/1072, 1075/1076 → `PHASE_COLORS[0..7]`); the
/// rainbow pair (1101/1102) reads the MultiLerp and `drawColor: true` forces
/// A = 127 (`:41290-41294`). Every other id keeps White (`:41297-41298`).
pub(crate) fn phase_color(shoot: u16, misc_counter: u32, draw_color: bool) -> [u8; 4] {
    match shoot {
        1059 | 1065 => PHASE_COLORS[0],
        1060 | 1066 => PHASE_COLORS[1],
        1061 | 1067 => PHASE_COLORS[2],
        1062 | 1068 => PHASE_COLORS[3],
        1063 | 1069 => PHASE_COLORS[4],
        1064 | 1070 => PHASE_COLORS[5],
        1071 | 1072 => PHASE_COLORS[6],
        1075 | 1076 => PHASE_COLORS[7],
        1101 | 1102 => {
            // `Player.miscCounter` resets at 300 (`Player.cs:29538-29544`); the port's
            // counter keeps incrementing, so `% 300` recovers the C# normaliser.
            let mut c = phase_multi_lerp((misc_counter % 300) as f32 / 300.0);
            if draw_color {
                c[3] = 127;
            }
            c
        }
        _ => [255, 255, 255, 255],
    }
}

/// `Utils.WrappedLerp` (`Utils.cs:305-313`): the percent folds at 0.5.
fn wrapped_lerp(v1: f32, v2: f32, percent: f32) -> f32 {
    let mut num = percent * 2.0;
    if num > 1.0 {
        num = 2.0 - num;
    }
    v1 + (v2 - v1) * num
}

/// `ItemSlot.GetTrustyPalGlowColor` (`ItemSlot.cs:2965-2970`): the pal
/// accessories' (6148-6151/6174) hue ramp — `hslToRgb((0.04 + 0.07·num) % 1,
/// 1, 0.5, 127) * 0.5 * num2`, `num = WrappedLerp(0, 1, (t/3) % 1)`,
/// `num2 = Remap(num, 0.2, 1, 0, 1)` clamped. The two float scales ride the
/// XNA per-byte truncation (`xna_scale_color`'s convention).
pub(crate) fn trusty_pal_glow_color(global_time: f32) -> [u8; 4] {
    let num = wrapped_lerp(0.0, 1.0, (global_time / 3.0) % 1.0);
    let num2 = ((num - 0.2) / (1.0 - 0.2)).clamp(0.0, 1.0);
    let rgb = tr_core::tile_light::hsl_to_rgb((0.04 + 0.07 * num) % 1.0, 1.0, 0.5);
    // `hslToRgb(..., 127)` is a Color (bytes); each `Color * float` truncates
    // per channel to a byte BEFORE the next multiply — `* 0.5f` then `* num2`
    // (a10-s05-1), so the two steps must not be folded into one scale.
    let base = [
        (rgb[0] * 255.0) as i32 as u8,
        (rgb[1] * 255.0) as i32 as u8,
        (rgb[2] * 255.0) as i32 as u8,
        127,
    ];
    let half = crate::render::special_tiles::xna_scale_color(base, 0.5);
    crate::render::special_tiles::xna_scale_color(half, num2)
}

/// `ItemSlot.cs:2898-2933`'s per-type glow tint (W4-g35). `shoot` is the
/// item's `Item.shoot` (the 5670/5671 phase pair reads it); the 5462 arm is
/// dead code in the C# (the `:2898` gate excludes 5462) — kept verbatim.
/// The 5669 arm's `color.A = (byte)item.alpha` reads the `SetDefaults` alpha
/// row (`itemdata.rs`; 0 for 5669 — `SetDefaults` leaves it unset,
/// `Item.cs:37628-37646`).
pub(crate) fn item_glow_tint(
    kind: u16,
    shoot: u16,
    pulse: super::UiPulse,
) -> [u8; 4] {
    match kind {
        5670 | 5671 => phase_color(shoot, pulse.misc_counter, false),
        5146 => [pulse.disco[0], pulse.disco[1], pulse.disco[2], 255],
        5462 => [255, 140, 0, 5],
        5669 => {
            // `Color.Lerp(White, (180,85,30), WrappedLerp(0.5, 1,
            // (miscCounter % 100) / 100))`, A = `(byte)item.alpha`
            // (`ItemSlot.cs:2908-2909`; the `SetDefaults` alpha row).
            let amount = wrapped_lerp(
                0.5,
                1.0,
                (pulse.misc_counter % 100) as f32 / 100.0,
            );
            let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * amount) as u8;
            let item_alpha = crate::registry::get(kind).map(|d| d.alpha as u8).unwrap_or(0);
            [l(255, 180), l(255, 85), l(255, 30), item_alpha]
        }
        // `(255,255,255,63) * 0.75` — the per-byte truncating scale.
        3858 => [191, 191, 191, 47],
        6148 | 6149 | 6150 | 6151 | 6174 => trusty_pal_glow_color(pulse.global_time),
        _ => [255, 255, 255, 255],
    }
}


/// `ItemSlot.cs:2490-2498`: the empty-equipment glyph — `Extra_54`,
/// `Frame(3, 7, num15 % 3, num15 / 3)`, shrunk 2 px, drawn centred on
/// `position + value.Size() / 2 * inventoryScale` in `White * 0.35`.
fn draw_equip_glyph(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    context: i32,
    index: i32,
    center: (f32, f32),
    scale: f32,
    item_fade: f32,
) {
    let num15 = equip_glyph_index(context, index);
    if num15 < 0 {
        return;
    }
    let Some(rect) = lookups.ui_equip_glyph else {
        return;
    };
    let Some((ox, oy, w, h)) = glyph_frame(rect.width, rect.height, num15) else {
        return;
    };
    let u0 = rect.x as f32 + ox as f32;
    let v0 = rect.y as f32 + oy as f32;
    let (aw, ah) = (lookups.atlas_size.0 as f32, lookups.atlas_size.1 as f32);
    let uv = [
        u0 / aw,
        v0 / ah,
        (u0 + w as f32) / aw,
        (v0 + h as f32) / ah,
    ];
    let sw = w as f32 * scale;
    let sh = h as f32 * scale;
    r.push_ui_sprite(
        [center.0 - sw * 0.5, center.1 - sh * 0.5],
        [sw, sh],
        uv,
        [0.35 * item_fade; 4], // `Color.White * (0.35f * itemFade)` (`ItemSlot.cs:2497`)
    );
}

/// `ItemSlot.Draw`: one inventory/equipment slot — background, empty glyph or the
/// item icon, the stack count and (for the hotbar) the index digit. `tint` is the
/// C# `color2` (`Main.inventoryBack` and its per-context overrides). The C#
/// `lightColor` parameter is derived here: every caller omits it (`Color.White`,
/// `ItemSlot.cs:2109-2112`) except `GUIHotbarDrawInner`, whose context-13
/// `lightColor` is `Color(255, 255, 255, (int)(75 + 150 * inventoryScale))`
/// (`Main.cs:44760,44791`) — a pure function of the `inventoryScale` this port
/// already receives, with no other context-13 call site (`Main.cs:44787-44796`
/// is the context-36 override slot, not ported). The item, its stack text and the closed-hotbar
/// digit are tinted by it.
///
/// `coin_slot` is the `CoinSlot` machine (`ui/coin_slot.rs`): the C# calls
/// `CoinSlot.UpdateDrawState(slot, context, item)` on EVERY slot draw
/// (`ItemSlot.cs:2349`), so the port threads `Some(&mut state)` plus the
/// cell's VANILLA slot index (`vanilla_slot` — the coin/ammo rows draw at
/// `Player.inventory[50..57]`, `Main.cs:41757/:41775`, while the glyph keeps
/// the display index). Contexts outside 0/1/2/3/4 get the neutral state and
/// may pass `None` (the machine is untouched). `mouse_air` is
/// `Main.mouseItem.IsAir` for the mouse-item dim (`GetDimSlotForMouseItem`,
/// `ItemSlot.cs:1336`); the port dims only the dye contexts (12/33) whose
/// gate needs no equip-validation system (the rest stay 1 — a recorded
/// deviation, the dim needs `CanEquipInArmorSlot`/mount/pet tables).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_slot(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    item: &ItemSlot,
    x: f32,
    y: f32,
    context: i32,
    index: i32,
    selected: bool,
    scale: f32,
    tint: [f32; 4],
    pulse: super::UiPulse,
    coin_slot: Option<&mut CoinSlotState>,
    vanilla_slot: i32,
    mouse_air: bool,
    mouse_is_dye: bool,
) {
    draw_slot_flagged(
        r, lookups, item, x, y, context, index, selected, scale, tint, false,
        pulse, None, coin_slot, vanilla_slot, mouse_air, mouse_is_dye, false, -1, None, None,
        false, None, None, usize::MAX, false, None,
    );
}

/// [`draw_slot`] with `ItemSlot.DrawNewAndShinyHighlightOverride`
/// (`UICreativeItemGrid.cs:31-33`): a newly researched cell swaps to the
/// `Inventory_Back15` frame and scales `Main.inventoryBack` by
/// `mouseTextColor/255*0.2 + 0.8` (`ItemSlot.cs:2160-2165`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_slot_new_shiny(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    item: &ItemSlot,
    x: f32,
    y: f32,
    context: i32,
    index: i32,
    selected: bool,
    scale: f32,
    tint: [f32; 4],
    pulse: super::UiPulse,
    coin_slot: Option<&mut CoinSlotState>,
    vanilla_slot: i32,
    mouse_air: bool,
    mouse_is_dye: bool,
    mouse_text_color: u8,
) {
    draw_slot_flagged(
        r, lookups, item, x, y, context, index, selected, scale, tint, false,
        pulse, None, coin_slot, vanilla_slot, mouse_air, mouse_is_dye, false, -1, None,
        Some(mouse_text_color), false, None, None, usize::MAX, false, None,
    );
}

/// [`draw_slot`] with `suppress_glyph` for the shared-loadout ghost (K1-7).
/// Forwards `highlight_mouse = false`; callers that know the held cursor item
/// call [`draw_slot_shared_ghost_highlighted`].
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_slot_shared_ghost(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    item: &ItemSlot,
    x: f32,
    y: f32,
    context: i32,
    index: i32,
    selected: bool,
    scale: f32,
    tint: [f32; 4],
    pulse: super::UiPulse,
    coin_slot: Option<&mut CoinSlotState>,
    vanilla_slot: i32,
    mouse_air: bool,
    mouse_is_dye: bool,
    // K1-4/a10-s07-6: `GetDimSlotForMouseItem`'s `itemFade`, computed by the
    // caller exactly as the non-ghost row does (`ItemSlot.cs:2335-2336`); the
    // ghost's background, icon and badge all ride it.
    dim_fade: f32,
) {
    draw_slot_shared_ghost_highlighted(
        r, lookups, item, x, y, context, index, selected, scale, tint, pulse, coin_slot,
        vanilla_slot, mouse_air, mouse_is_dye, dim_fade, false, None,
    );
}

/// [`draw_slot_shared_ghost`] with `ShouldHighlightSlotForMouseItem`'s
/// `Inventory_Back22` highlight (`ItemSlot.cs:2360-2382`): the C# evaluates
/// that gate at `:2360` BEFORE substituting the shared item at `:2458-2468`,
/// so an air local slot still matches a compatible cursor item
/// (`:1286-1287` reads `LocalPlayer.armor[slot].type != checkItem.type` and the
/// equip validation, not the shared ghost). Cross-file seam: the three
/// `ui/inventory.rs` shared-ghost branches (`:1362-1375`, `:1470-1480`,
/// `:1544-1554`) compute the same `should_highlight_slot_for_mouse_item` bool
/// the non-ghost arm passes and call this; the plain wrapper keeps `false`
/// until they do.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_slot_shared_ghost_highlighted(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    item: &ItemSlot,
    x: f32,
    y: f32,
    context: i32,
    index: i32,
    selected: bool,
    scale: f32,
    tint: [f32; 4],
    pulse: super::UiPulse,
    coin_slot: Option<&mut CoinSlotState>,
    vanilla_slot: i32,
    mouse_air: bool,
    mouse_is_dye: bool,
    dim_fade: f32,
    highlight_mouse: bool,
    // K1-5 / c23256: raw `LoadoutSlotColors` RGB for the Back13 highlight
    // (`ui::inventory::loadout_highlight_rgb`); `None` for non-equip callers.
    back13_rgb: Option<[u8; 3]>,
) {
    draw_slot_flagged(
        r, lookups, item, x, y, context, index, selected, scale, tint, false,
        pulse, None, coin_slot, vanilla_slot, mouse_air, mouse_is_dye, true, -1, Some(dim_fade),
        None, highlight_mouse, None, None, usize::MAX, false, back13_rgb,
    );
}

/// [`draw_slot`] with a caller-computed `itemFade` (K1-4): the equip rows pass
/// `get_dim_item_fade` so an incompatible held item dims the slot.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_slot_dimmed(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    item: &ItemSlot,
    x: f32,
    y: f32,
    context: i32,
    index: i32,
    selected: bool,
    scale: f32,
    tint: [f32; 4],
    pulse: super::UiPulse,
    coin_slot: Option<&mut CoinSlotState>,
    vanilla_slot: i32,
    mouse_air: bool,
    mouse_is_dye: bool,
    dim_fade: f32,
    // K1-5: `ShouldHighlightSlotForMouseItem` (`ItemSlot.cs:1274-1334`) — the
    // caller precomputes the equip-validation gate (it owns the player/armour).
    highlight_mouse: bool,
    // K1-5 / c23256: raw `LoadoutSlotColors` RGB for the Back13 highlight
    // (`ui::inventory::loadout_highlight_rgb`); `None` for non-equip callers.
    back13_rgb: Option<[u8; 3]>,
) {
    draw_slot_flagged(
        r, lookups, item, x, y, context, index, selected, scale, tint, false,
        pulse, None, coin_slot, vanilla_slot, mouse_air, mouse_is_dye, false, -1,
        Some(dim_fade),
        None,
        highlight_mouse, None, None, usize::MAX, false, back13_rgb,
    );
}

/// [`draw_slot`] for the closed hotbar (context 13) with the `num22`
/// remaining-ammo/placeable count (`ItemSlot.cs:2604-2684`, K1-12).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_closed_hotbar_slot(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    item: &ItemSlot,
    x: f32,
    y: f32,
    context: i32,
    index: i32,
    selected: bool,
    scale: f32,
    tint: [f32; 4],
    pulse: super::UiPulse,
    coin_slot: Option<&mut CoinSlotState>,
    vanilla_slot: i32,
    mouse_air: bool,
    mouse_is_dye: bool,
    hotbar_count: i64,
    // G4-9: `Player.potionDelay`/`potionDelayTime`/`manaPotionDelay` for the
    // sickness Cd rings.
    potion: PotionDelays,
    // `Player.selectedItemState.Hotbar` (`Player.cs:472-475`) — the closed
    // hotbar's white `Inventory_Back20` cell (`ItemSlot.cs:2210-2216`).
    hotbar_slot: usize,
) {
    draw_closed_hotbar_slot_notify(
        r, lookups, item, x, y, context, index, selected, scale, tint, pulse, coin_slot,
        vanilla_slot, mouse_air, mouse_is_dye, hotbar_count, potion, hotbar_slot, false,
    );
}

/// [`draw_closed_hotbar_slot`] with `ItemSlot.cs:2955-2961`'s 5667/6174
/// notification gate: `owns_notify_projectile` is
/// `Main.LocalPlayer.ownedProjectileCounts[1098] > 0 || [1123] > 0`. Cross-file
/// seam: `draw_hud` (`ui/mod.rs`, it holds `player` `Option<&Player>`) must
/// pass that bool at its two context-13 call sites; until then the plain
/// [`draw_closed_hotbar_slot`] wrapper keeps `false`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_closed_hotbar_slot_notify(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    item: &ItemSlot,
    x: f32,
    y: f32,
    context: i32,
    index: i32,
    selected: bool,
    scale: f32,
    tint: [f32; 4],
    pulse: super::UiPulse,
    coin_slot: Option<&mut CoinSlotState>,
    vanilla_slot: i32,
    mouse_air: bool,
    mouse_is_dye: bool,
    hotbar_count: i64,
    potion: PotionDelays,
    hotbar_slot: usize,
    owns_notify_projectile: bool,
) {
    draw_slot_flagged(
        r, lookups, item, x, y, context, index, selected, scale, tint, false,
        pulse, None, coin_slot, vanilla_slot, mouse_air, mouse_is_dye, false, hotbar_count, None,
        None, false, None, Some(potion), hotbar_slot, owns_notify_projectile, None,
    );
}

/// `ItemSlot.cs:2604-2684`: the closed-hotbar `num22` — the remaining
/// `useAmmo` total, the bait total, the tile-wand total, or the wire count
/// (`509|851|850|3612|3625|3611` are the wrenches, `530` is Wire). `-1` when
/// no arm applies (the C# leaves it at its initial value). The arms run in
/// the C#'s order (DD2 -> useAmmo -> fishingPole -> tileWand -> flexible ->
/// paint/coating -> Wire); each overwrites the previous value.
pub(crate) fn hotbar_ammo_count(
    kind: u16,
    inv: &[ItemSlot],
    coins: &[ItemSlot],
    ammo: &[ItemSlot],
) -> i64 {
    hotbar_ammo_count_with_mouse(kind, inv, coins, ammo, None)
}

/// [`hotbar_ammo_count`] with `Player.inventory[58]` — the C#
/// `dropItemCheck` clones `Main.mouseItem` there (`Player.cs:5125`).
/// `TryGetPlacementOption` (`FlexibleTileWand.cs:182`) scans `i < 58 + 1`, so
/// slot 58 (the held cursor stack) takes part in the flexible-wand kind
/// choice; the `CountItem` total still stops at `i != 58` (`Player.cs:9324`).
pub(crate) fn hotbar_ammo_count_with_mouse(
    kind: u16,
    inv: &[ItemSlot],
    coins: &[ItemSlot],
    ammo: &[ItemSlot],
    mouse: Option<&ItemSlot>,
) -> i64 {
    let def = crate::registry::get(kind);
    let mut num22: i64 = -1;
    // `:2615-2628` - the DD2 sentry summon counts the 3822 crystals, then
    // the `num22 >= 0` arm adds the `+1` (the initial -1 makes one stack of
    // N read N, and no stack read -1).
    if def.is_some_and(|d| d.dd2_summon) {
        for slot in inventory58(inv, coins, ammo) {
            if slot.kind == 3822 {
                num22 += slot.count as i64;
            }
        }
        if num22 >= 0 {
            num22 += 1;
        }
    }
    if let Some(d) = def {
        if d.use_ammo > 0 {
            num22 = 0;
            for slot in inventory58(inv, coins, ammo) {
                if crate::itemdata::ITEMS[slot.kind as usize].ammo == d.use_ammo {
                    num22 += slot.count as i64;
                }
            }
        }
        if d.fishing_pole > 0 {
            num22 = 0;
            for slot in inventory58(inv, coins, ammo) {
                let b = crate::itemdata::ITEMS[slot.kind as usize].bait;
                if b > 0 {
                    num22 += slot.count as i64;
                }
            }
        }
        if d.tile_wand > 0 {
            let tile_wand = d.tile_wand;
            num22 = 0;
            for slot in inventory58(inv, coins, ammo) {
                if slot.kind as i32 == tile_wand {
                    num22 += slot.count as i64;
                }
            }
        }
    }
    // `:2664-2671` - `TryGetFlexibleWandAvailableUsageCount` picks the
    // first accepted non-air item (slots 50..53 skipped; slot 58 = the held
    // mouse item, `FlexibleTileWand.cs:182` `i < 58 + 1`) and counts that
    // kind; when no option exists the `ShowsHoverAmmoIcon` else-arm sets 0.
    if let Some((types, shows_hover_icon)) = flexible_wand_consumables(kind) {
        let chosen = inventory58(inv, coins, ammo)
            .enumerate()
            .chain(mouse.into_iter().map(|m| (58usize, m)))
            .find(|(i, s)| !(50..54).contains(i) && s.count > 0 && types.contains(&s.kind))
            .map(|(_, s)| s.kind);
        match chosen {
            // `Player.cs:41970` `amount = CountItem(itemToConsume.type)` with
            // the default `stopCountingAt = 0` (`Player.cs:9321-9333`): the
            // first matching stack already trips `num >= 0`, so CountItem
            // returns that single stack's count — not the sum of all stacks.
            Some(t) => {
                num22 = inventory58(inv, coins, ammo)
                    .find(|s| s.count > 0 && s.kind == t)
                    .map(|s| s.count as i64)
                    .unwrap_or(0);
            }
            // `:2668-2671` - the `ShowsHoverAmmoIcon` else-arm only zeroes
            // the count for icon-showing wands. The SandCastle Bucket (4460)
            // is `.WithoutAmmoIcon()` (`FlexibleTileWand.cs:382`), so a miss
            // leaves the sentinel (no printed count).
            None if shows_hover_icon => num22 = 0,
            None => {}
        }
    }
    // `:2672-2680` - the paint tools (1071/1072/1543/1544) count the first
    // paint/coating stack.
    if matches!(kind, 1071 | 1072 | 1543 | 1544) {
        if let Some(count) = find_paint_or_coating(inv, coins, ammo) {
            num22 = count as i64;
        }
    }
    // `:2681-2691` - the wrenches count the Wire (530) stack.
    if matches!(kind, 509 | 851 | 850 | 3612 | 3625 | 3611) {
        num22 = 0;
        for slot in inventory58(inv, coins, ammo) {
            if slot.kind == 530 {
                num22 += slot.count as i64;
            }
        }
    }
    num22
}

/// The C# scans `Player.inventory[0..58]` (`ItemSlot.cs:2617`+): the port
/// splits that array as the 50-slot grid + 4 coin rows + 4 ammo rows
/// (`inv.rs`'s `EquipSlots`), so stitch them back in the vanilla order.
fn inventory58<'a>(
    inv: &'a [ItemSlot],
    coins: &'a [ItemSlot],
    ammo: &'a [ItemSlot],
) -> impl Iterator<Item = &'a ItemSlot> {
    inv.iter()
        .take(crate::item::INV)
        .chain(coins.iter())
        .chain(ammo.iter())
}

/// The consumable item types the *consuming* flexible wands accept
/// (`FlexibleTileWand.cs`'s `CreateRubblePlacer*` / `CreateMiteyTitey` /
/// `CreateSingleTileWand(169, ...)` (SandCastleBucket) / `CreatePortableKiln`
/// `AddVariations` keys). Non-consuming wands (`WithoutAmmoConsumption`)
/// never take the arm because `TryGetFlexibleWandAvailableUsageCount` returns
/// false and their `ShowsHoverAmmoIcon` is false.
const RUBBLE_SMALL_ITEMS: [u16; 19] = [
    3, 2, 154, 9, 593, 664, 150, 3271, 3086, 3081, 62, 169, 276, 5114, 5333, 208, 331, 223,
    165,
];
const RUBBLE_MEDIUM_ITEMS: [u16; 24] = [
    195, 62, 331, 3, 154, 71, 72, 73, 181, 180, 177, 179, 178, 182, 593, 9, 150, 3271, 3086,
    3081, 169, 276, 1291, 5667,
];
const RUBBLE_LARGE_ITEMS: [u16; 24] = [
    154, 3, 71, 72, 73, 9, 593, 183, 195, 174, 4144, 150, 989, 1101, 3271, 3086, 3081, 62,
    331, 501, 276, 369, 2171, 59,
];
const MITEY_TITEY_ITEMS: [u16; 13] =
    [664, 3, 1124, 409, 61, 836, 3271, 3086, 3081, 834, 833, 835, 150];
const PORTABLE_KILN_ITEMS: [u16; 12] =
    [133, 664, 4564, 154, 173, 61, 150, 836, 3272, 1101, 3081, 3271];

/// `Item.GetFlexibleTileWand()` (`Item.cs:49506-49541`) narrowed to the
/// wands that consume an ammo item; their accepted item-type sets feed
/// `TryGetFlexibleWandAvailableUsageCount` (`Player.cs:41555-41573`), and
/// the bool is `ShowsHoverAmmoIcon` (`ItemSlot.cs:2668-2671`'s else arm).
fn flexible_wand_consumables(kind: u16) -> Option<(&'static [u16], bool)> {
    match kind {
        5324 => Some((&RUBBLE_SMALL_ITEMS, true)),
        5329 => Some((&RUBBLE_MEDIUM_ITEMS, true)),
        5330 => Some((&RUBBLE_LARGE_ITEMS, true)),
        5464 => Some((&MITEY_TITEY_ITEMS, true)),
        // SandCastleBucket: `WithoutAmmoIcon()` (`FlexibleTileWand.cs:382`).
        4460 => Some((&[169], false)),
        5481 => Some((&PORTABLE_KILN_ITEMS, true)),
        _ => None,
    }
}

/// `Player.FindPaintOrCoating` (`Player.cs:41927-41944`): the first
/// `stack > 0` slot whose item is `PaintOrCoating` (`Item.cs:353-362`), ammo
/// slots 54..57 first. Returns the slot's stack, if any.
fn find_paint_or_coating(
    inv: &[ItemSlot],
    coins: &[ItemSlot],
    ammo: &[ItemSlot],
) -> Option<u32> {
    let paint_item = |slot: &ItemSlot| {
        slot.count > 0
            && (crate::itemdata::ITEMS[slot.kind as usize].paint > 0
                || crate::itemdata::ITEMS[slot.kind as usize].paint_coating > 0)
    };
    // `:41929-41942` - the ammo rows first, then the 0..57 sweep
    // (grid 0..49, coin rows 50..53).
    ammo.iter()
        .chain(inv.iter().take(crate::item::INV))
        .chain(coins.iter())
        .find(|s| paint_item(s))
        .map(|s| s.count)
}

/// [`draw_slot`] with the favorite flag the C# reads from the item
/// (`item.favorited`): the port keeps favorites in a side set (`App`'s
/// `favorites`), so the caller passes the bit in.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_slot_favorited(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    item: &ItemSlot,
    x: f32,
    y: f32,
    context: i32,
    index: i32,
    selected: bool,
    scale: f32,
    tint: [f32; 4],
    pulse: super::UiPulse,
    coin_slot: Option<&mut CoinSlotState>,
    vanilla_slot: i32,
    mouse_air: bool,
    mouse_is_dye: bool,
    // K1-23: the blocked-slot pulse `(colour, t)` for this slot (contexts
    // 32/0/2/1), or `None`.
    slot_pulse: Option<([f32; 4], f32)>,
) {
    draw_slot_flagged(
        r, lookups, item, x, y, context, index, selected, scale, tint, true,
        pulse, None, coin_slot, vanilla_slot, mouse_air, mouse_is_dye, false, -1, None, None,
        false, slot_pulse, None, usize::MAX, false, None,
    );
}

/// W4-g56 — [`draw_slot_favorited`] with the chest-glow entries
/// (`ItemSlot.Draw:2314-2326`): a glowing (`time > 0`) non-air non-favorited
/// slot in context 3/4/32 swaps to `Inventory_Back13` and lerps the base tint
/// toward `hslToRgb(hue, 1, 0.5)` by `t²/2`. `glow` is `Some((time, hue))` for
/// the open-container slots (the caller reads `App.slot_glow`'s chest pair);
/// `None` keeps the plain background. The favorite arm still wins (the C#
/// glow gate reads `!inv[slot].favorited`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_slot_glow(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    item: &ItemSlot,
    x: f32,
    y: f32,
    context: i32,
    index: i32,
    selected: bool,
    scale: f32,
    tint: [f32; 4],
    pulse: super::UiPulse,
    favorite: bool,
    glow: Option<(i32, f32)>,
    coin_slot: Option<&mut CoinSlotState>,
    vanilla_slot: i32,
    mouse_air: bool,
    mouse_is_dye: bool,
    // K1-23: the blocked-slot pulse `(colour, t)` for this slot (context 32).
    slot_pulse: Option<([f32; 4], f32)>,
) {
    draw_slot_flagged(
        r, lookups, item, x, y, context, index, selected, scale, tint, favorite,
        pulse, glow, coin_slot, vanilla_slot, mouse_air, mouse_is_dye, false, -1, None, None,
        false, slot_pulse, None, usize::MAX, false, None,
    );
}

/// K1-21 — [`draw_slot`] with the player-grid/ammo glow arm
/// (`ItemSlot.cs:2305-2313`): a glowing non-air non-favorited slot in context
/// 0/2 swaps to `Inventory_Back13` and lerps `(63,65,151)` toward
/// `hslToRgb(hue,1,0.5)` by `t²/2` (`ItemSlot.Draw`). `glow` is
/// `(inventoryGlowTime[slot], inventoryGlowHue[slot])`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_slot_grid_glow(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    item: &ItemSlot,
    x: f32,
    y: f32,
    context: i32,
    index: i32,
    selected: bool,
    scale: f32,
    tint: [f32; 4],
    pulse: super::UiPulse,
    glow: Option<(i32, f32)>,
    coin_slot: Option<&mut CoinSlotState>,
    vanilla_slot: i32,
    mouse_air: bool,
    mouse_is_dye: bool,
    // K1-23: the blocked-slot pulse `(colour, t)` for this slot (contexts 0/2).
    slot_pulse: Option<([f32; 4], f32)>,
) {
    draw_slot_flagged(
        r, lookups, item, x, y, context, index, selected, scale, tint, false,
        pulse, glow, coin_slot, vanilla_slot, mouse_air, mouse_is_dye, false, -1, None, None,
        false, slot_pulse, None, usize::MAX, false, None,
    );
}

/// `ItemSlot.cs:2287-2296` (1.4.6.2): the player-grid/ammo glow tint. Base
/// `(63,65,151)` for contexts 0/2, lerped toward `hslToRgb(hue,1,0.5)` by
/// `t²/2`; `inv_alpha` is `num6 = Main.invAlpha / 255f` and BOTH endpoints are
/// byte-scaled by it BEFORE the Lerp (`new Color(63,65,151,255) * num6`,
/// `Main.hslToRgb(...) * num6`, XNA truncation; `Color.Lerp(value2, value3,
/// num7 / 2f)` after). `inv_alpha` is the RAW `pulse.inv_alpha` =
/// `Main.invAlpha / 255f` (`ui/inv_pulse.rs::inv_alpha`), not the
/// byte-truncated `inventory_back[0]`.
fn grid_glow_tint(context: i32, time: i32, hue: f32, inv_alpha: f32) -> Option<[f32; 4]> {
    if !matches!(context, 0 | 2) || time <= 0 {
        return None;
    }
    let base: [u8; 4] = [63, 65, 151, 255];
    let hsl = super::color::hsl_to_rgb(hue as f64, 1.0, 0.5, 255);
    let t = time as f32 / 300.0;
    let amount = t * t / 2.0;
    // `new Color(...) * num6`: byte truncation of each channel, then the
    // byte-space `Color.Lerp` (`ui::color::lerp`).
    let value2 = super::color::mul(base, inv_alpha);
    let value3 = super::color::mul(hsl, inv_alpha);
    Some(super::color::tint(super::color::lerp(value2, value3, amount)))
}

/// The neutral `CoinDrawState` for contexts outside the machine's arrays
/// (`CoinSlot.UpdateDrawState`'s tail, `CoinSlot.cs:306-311`) — used when a
/// caller passes no machine (`None`).
fn neutral_draw_state() -> CoinDrawState {
    CoinDrawState {
        coin_anim_frame: 0,
        coin_y_offset: 0.0,
        stack_text_scale: 1.0,
        stack_text_draw_fade_overload: -1.0,
        fade_item: 0,
        fade_scale: 1.0,
    }
}

/// `ItemSlot.cs:2490-2498`: the `Extra_54` glyph draws only on an air slot and
/// is suppressed for the shared-loadout ghost (`num15 = -1`, `:2480`; K1-7).
pub(crate) fn draws_equip_glyph(item: &ItemSlot, shared_ghost: bool) -> bool {
    item.count == 0 && !shared_ghost
}

/// `ItemSlot.cs:2748-2751`: the empty trash slot (context 6, no item) draws the
/// `Trash` glyph (K1-14).
pub(crate) fn shows_empty_trash_icon(context: i32, has_item: bool) -> bool {
    context == 6 && !has_item
}

/// `ItemSlot.GetDimSlotForMouseItem` (`ItemSlot.cs:1336-1397`) for the ported
/// contexts: with a non-air mouse item the dye slots (12/33) dim to 0.5 when
/// the carried item is not a dye (`checkItem.dye <= 0`). This is the fallback
/// when no caller-supplied fade is available; the equip rows use
/// [`get_dim_item_fade`].
fn dim_slot_item_fade(context: i32, mouse_air: bool, mouse_is_dye: bool) -> f32 {
    if !mouse_air && matches!(context, 12 | 33) && !mouse_is_dye {
        // `ItemSlot.cs:1418-1420`: `if (flag) itemFade = 0.5f;` (K1-3).
        0.5
    } else {
        1.0
    }
}

/// K1-4 — the full `GetDimSlotForMouseItem` (`ItemSlot.cs:1336-1397`) for the
/// armour/vanity/dye rows and the misc-equip pet/mount rows, over the port's
/// equip machinery (`app::equip_swap::can_equip_in_armor_slot`,
/// `Player::is_item_slot_unlocked_and_usable`). Contexts 8/9/10/11 need the
/// worn `armor`; 12 needs the unlock + a dye; 23/25/26/27/33 the dye/armour
/// slot; 16-20 the mount/hook/pet tables (`sortdata::MOUNT_CART`/
/// `PROJ_HOOK`, `buffs::is_vanity_pet`/`is_light_pet`); 24 the display-doll
/// accessory slots (`CanEquipAccessoryInSlot` over `TEDisplayDoll.AccSlots`,
/// via [`get_dim_item_fade_with_doll`]); 38 the display-doll weapon gate.
/// `0.5` when the held item cannot go there.
pub(crate) fn get_dim_item_fade(
    context: i32,
    index: i32,
    mouse: &ItemSlot,
    player: &crate::player::Player,
    armor: &[ItemSlot; crate::inv::ARMOR],
) -> f32 {
    get_dim_item_fade_with_doll(context, index, mouse, player, armor, None)
}

/// [`get_dim_item_fade`] with the open display doll's `AccSlots`
/// (`_equip[3..8]`, `TEDisplayDoll.cs:48`) for context 24
/// (`ItemSlot.cs:1382-1386`: `!checkItem.accessory ||
/// !CanEquipAccessoryInSlot(checkItem, vanity: true, tEDisplayDoll.AccSlots,
/// slot)`). `None` = no active doll (the C# reads the doll from
/// `Main.LocalPlayer.tileEntityAnchor`): with no worn accessories the
/// collision test is vacuous, leaving the `accessory` gate.
pub(crate) fn get_dim_item_fade_with_doll(
    context: i32,
    index: i32,
    mouse: &ItemSlot,
    player: &crate::player::Player,
    armor: &[ItemSlot; crate::inv::ARMOR],
    doll_acc: Option<&[ItemSlot]>,
) -> f32 {
    if mouse.count == 0 {
        return 1.0;
    }
    let d = &crate::itemdata::ITEMS[mouse.kind as usize];
    let projectile = mouse.kind != 0 && d.projectile.map_or(false, |p| {
        crate::sortdata::PROJ_HOOK.get(p)
    });
    let cart = d.mount_type >= 0 && crate::sortdata::MOUNT_CART.get(d.mount_type as u16);
    let flag = match context {
        8 | 9 | 10 | 11 => {
            let slot = index as usize;
            !player.is_item_slot_unlocked_and_usable(slot)
                || !crate::app::equip_swap::can_equip_in_armor_slot(mouse, slot, player, armor)
        }
        12 => {
            !player.is_item_slot_unlocked_and_usable(index as usize)
                || d.dye <= 0
        }
        // `:1375-1377` — head/body/leg preview columns.
        23 => {
            (d.head_slot <= 0 || index != 0)
                && (d.body_slot <= 0 || index != 1)
                && (d.leg_slot <= 0 || index != 2)
        }
        26 => d.head_slot <= -1,
        25 | 27 | 33 => d.dye <= 0,
        // `:1389-1391` — mount slot: a mount OR a hook projectile.
        16 => d.mount_type != -1 || !projectile,
        // `:1392-1406` — cart / pet / light-pet rows.
        17 | 39 => d.mount_type == -1 || cart,
        18 => d.mount_type == -1 || !cart,
        19 => {
            d.buff_type <= 0
                || !crate::buffs::is_vanity_pet(d.buff_type)
                || crate::buffs::is_light_pet(d.buff_type)
        }
        20 => d.buff_type <= 0 || !crate::buffs::is_light_pet(d.buff_type),
        // `:1407-1412` — the doll's accessory / weapon slots. Context 24:
        // `!checkItem.accessory || !CanEquipAccessoryInSlot(checkItem,
        // vanity: true, tEDisplayDoll.AccSlots, slot)`; context 38:
        // `TEDisplayDoll.AcceptedInWeaponSlot`.
        24 => {
            !d.accessory
                || !doll_acc.map_or(true, |acc| {
                    doll_can_equip_accessory_in_slot(mouse, acc, index)
                })
        }
        38 => !doll_accepted_in_weapon_slot(mouse.kind),
        _ => false,
    };
    if flag {
        0.5
    } else {
        1.0
    }
}

/// `TEDisplayDoll.AcceptedInWeaponSlot` (`TEDisplayDoll.cs:687-694`): a
/// weaponless/mount item needs a `holdStyle`, everything else is accepted.
fn doll_accepted_in_weapon_slot(kind: u16) -> bool {
    let d = &crate::itemdata::ITEMS[kind as usize];
    if d.use_style == 0 || d.mount_type != -1 {
        d.hold_style != 0
    } else {
        true
    }
}

/// `TEDisplayDoll.AccSlots` (`TEDisplayDoll.cs:48`):
/// `new ArraySegment<Item>(_equip, 3, 5)` — the doll's five accessory slots
/// are `_equip[3..8]`, and the C# context-24 slot index is the absolute
/// `_equip` index 3..7 (`TEDisplayDoll.cs:578` `DrawSlotPairSet(..., 3, ..., 24)`).
pub(crate) const DOLL_ACC_SLOTS_OFFSET: i32 = 3;

/// `ItemSlot.CanEquipAccessoryInSlot(checkItem, vanity: true,
/// tEDisplayDoll.AccSlots, slot)` (`ItemSlot.cs:3556-3563`, used at
/// `:1325` and `:1385`): `HasIncompatibleAccessory` returns the first
/// colliding accessory's absolute `_equip` index (`3 + i`); only that slot
/// itself may take the item, otherwise any slot may. `doll_acc` is the
/// doll's `_equip[3..8]` slice (clamped to 5 entries).
fn doll_can_equip_accessory_in_slot(mouse: &ItemSlot, doll_acc: &[ItemSlot], slot: i32) -> bool {
    let acc = &doll_acc[..doll_acc.len().min(5)];
    match crate::app::equip_swap::has_incompatible_accessory(mouse, true, acc) {
        Some(rel) => slot == rel as i32 + DOLL_ACC_SLOTS_OFFSET,
        None => true,
    }
}

/// The closed hotbar's potion/mana-sickness ring inputs (`ItemSlot.cs:2717-2723`,
/// G4-9): `delay` is `Player.potionDelay`, `time` its `potionDelayTime`
/// (rebuilt each tick, `Player.cs:25478-25486`) and `mana` the
/// `manaPotionDelay`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PotionDelays {
    pub delay: i32,
    pub time: i32,
    pub mana: i32,
}

impl Default for PotionDelays {
    fn default() -> Self {
        // `Player.cs:2886` — `potionDelayTime = Item.potionDelay` (3600).
        Self { delay: 0, time: 3600, mana: 0 }
    }
}

/// `Color * float` (the XNA per-channel multiply with truncation) for the
/// Cd ring tints.
fn mul_tint(c: [f32; 4], f: f32) -> [f32; 4] {
    [
        (c[0] * 255.0 * f) as u8 as f32 / 255.0,
        (c[1] * 255.0 * f) as u8 as f32 / 255.0,
        (c[2] * 255.0 * f) as u8 as f32 / 255.0,
        (c[3] * 255.0 * f) as u8 as f32 / 255.0,
    ]
}

/// `item.GetAlpha(color)` as a normalised tint for the Cd rings
/// (`ItemSlot.cs:2713/2719/2725`, A08-0387): the live `Main.gFade` /
/// `Main.DiscoR/G/B` come from `UiPulse` (`Item.cs:41443/41494`).
fn cd_ring_base_tint(kind: u16, item_alpha: i32, pulse: super::UiPulse, new_color: [u8; 4]) -> [f32; 4] {
    let ga = crate::render::te_furniture::item_get_alpha(
        kind,
        item_alpha,
        pulse.g_fade,
        pulse.disco,
        new_color,
    );
    [
        ga[0] as f32 / 255.0,
        ga[1] as f32 / 255.0,
        ga[2] as f32 / 255.0,
        ga[3] as f32 / 255.0,
    ]
}

/// `spriteBatch.Draw(TextureAssets.Cd, position + value.Size()*inventoryScale/2
/// - Cd.Size()*inventoryScale/2, ..., color, ..., scale)` (`ItemSlot.cs:2719-2731`):
/// the cooldown ring centred on the slot cell (`inventoryScale`) but drawn at
/// the `finalDrawScale` returned by `DrawItemIcon`/`DrawItemCoin` (`:2951`).
/// `center` already carries the `inventoryScale` cell.
fn draw_cd_ring(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    center: (f32, f32),
    draw_scale: f32,
    cell_scale: f32,
    color: [f32; 4],
) -> bool {
    let Some(cd) = lookups.ui_cd.as_ref() else {
        return false;
    };
    let Some(uv) = lookups.hud_uv(Some(cd)) else {
        return false;
    };
    // `:2712`: the top-left offset uses `inventoryScale` (the Cd cell), while
    // the drawn quad size uses `scale` (finalDrawScale) — two different scales.
    let (w, h) = (cd.width as f32 * draw_scale, cd.height as f32 * draw_scale);
    let (cw, ch) = (cd.width as f32 * cell_scale, cd.height as f32 * cell_scale);
    r.push_ui_sprite([center.0 - cw * 0.5, center.1 - ch * 0.5], [w, h], uv, color);
    true
}

/// K1-5 — `ShouldHighlightSlotForMouseItem` (`ItemSlot.cs:1274-1334`): the
/// turquoise/green/blue `Inventory_Back22` frame a slot shows when the carried
/// item could be dropped into it. Covers every C# context: 8-12, 16-20, 23,
/// 25/27/33, 26, 39, and the TEDisplayDoll 24 (`accessory &&
/// CanEquipAccessoryInSlot(..., true, AccSlots, slot)`, via
/// [`should_highlight_slot_for_mouse_item_with_doll`]) / 38
/// (`AcceptedInWeaponSlot`).
pub(crate) fn should_highlight_slot_for_mouse_item(
    context: i32,
    index: i32,
    mouse: &ItemSlot,
    player: &crate::player::Player,
    armor: &[ItemSlot; crate::inv::ARMOR],
) -> bool {
    should_highlight_slot_for_mouse_item_with_doll(context, index, mouse, player, armor, None)
}

/// [`should_highlight_slot_for_mouse_item`] with the open display doll's
/// `AccSlots` (`_equip[3..8]`) for context 24 (`ItemSlot.cs:1322-1327`:
/// `checkItem.accessory && CanEquipAccessoryInSlot(checkItem, vanity: true,
/// tEDisplayDoll.AccSlots, slot)`). `None` = no active doll: no worn
/// accessories, so the collision test passes and only `accessory` remains.
pub(crate) fn should_highlight_slot_for_mouse_item_with_doll(
    context: i32,
    index: i32,
    mouse: &ItemSlot,
    player: &crate::player::Player,
    armor: &[ItemSlot; crate::inv::ARMOR],
    doll_acc: Option<&[ItemSlot]>,
) -> bool {
    if mouse.count == 0 {
        return false;
    }
    let def = &crate::itemdata::ITEMS[mouse.kind as usize];
    let slot = index as usize;
    match context {
        8 | 9 | 10 | 11 => {
            def.vanity == (slot >= 10)
                && armor.get(slot).map_or(true, |a| a.kind != mouse.kind)
                && player.is_item_slot_unlocked_and_usable(slot)
                && crate::app::equip_swap::can_equip_in_armor_slot(mouse, slot, player, armor)
        }
        12 => player.is_item_slot_unlocked_and_usable(slot) && def.dye > 0,
        25 | 27 | 33 => def.dye > 0,
        16 => {
            def.mount_type == -1
                && crate::sortdata::PROJ_HOOK.get(def.projectile.unwrap_or(0))
        }
        17 => def.mount_type != -1 && !crate::sortdata::MOUNT_CART.get(def.mount_type as u16),
        39 => def.mount_type != -1,
        18 => def.mount_type != -1 && crate::sortdata::MOUNT_CART.get(def.mount_type as u16),
        19 => {
            let b = def.buff_type;
            b > 0 && crate::buffs::is_vanity_pet(b) && !crate::buffs::is_light_pet(b)
        }
        20 => def.buff_type > 0 && crate::buffs::is_light_pet(def.buff_type),
        23 => {
            (def.head_slot > 0 && index == 0)
                || (def.body_slot > 0 && index == 1)
                || (def.leg_slot > 0 && index == 2)
        }
        26 => def.head_slot > -1,
        // `ItemSlot.cs:1322-1327`: doll accessory slot — `checkItem.accessory
        // && CanEquipAccessoryInSlot(checkItem, true, tEDisplayDoll.AccSlots,
        // slot)`; slot is the absolute `_equip` index 3..7.
        24 => {
            def.accessory
                && doll_acc.map_or(true, |acc| {
                    doll_can_equip_accessory_in_slot(mouse, acc, index)
                })
        }
        // `:1328-1330`: `TEDisplayDoll.AcceptedInWeaponSlot(checkItem)`.
        38 => doll_accepted_in_weapon_slot(mouse.kind),
        _ => false,
    }
}

/// `ItemSlot.cs:2360-2382` (1.4.6.2): the `Inventory_Back22` highlight tint
/// for a slot `ShouldHighlightSlotForMouseItem` matched. `color4` starts as
/// `color2` (`bg_tint`, already `*= itemFade` at `:2336`) and is swapped for:
/// * `Inventory_Back3` (16-20): `(50, 106, 46, color2.A)` (`:2363-2366`);
/// * `Inventory_Back8` (23/24/26/38/39): `(46, 106, 98, color2.A)`
///   (`:2367-2370`, A08-0385);
/// * `Inventory_Back12` (33): `(45, 85, 105, color2.A)` (`:2371-2374`);
/// * `Inventory_Back13` (8-12): `TryGetSlotColor(CurrentLoadoutIndex,
///   context, out color4)` — the RAW `LoadoutSlotColors[loadout][col]` RGB
///   with `color4.A = color2.A` (`:2375-2379`). `back13_rgb` is that palette
///   entry (threaded by the inventory equip rows via
///   `ui::inventory::loadout_highlight_rgb`); when `TryGetSlotColor` fails
///   (`None`) `color4` stays C#'s `default` `(0,0,0)` RGB with `color4.A =
///   color2.A` — never `color2`/`bg_tint` (K1-5 / c23256, c23307).
/// Then `color4 *= 2f` (`:2380`) per channel, clamped to the 0..1 render tint.
fn highlight_frame_tint(
    back: Option<SheetRect>,
    lookups: &assets::Lookups,
    bg_tint: [f32; 4],
    back13_rgb: Option<[u8; 3]>,
) -> [f32; 4] {
    // `ItemSlot.cs:2363-2379` compares the chosen VALUE (the sheet), not a
    // single coordinate. `SheetRect` has no `PartialEq`, so compare the
    // full atlas region: two different 52x52 sheets can share `x` but not
    // the whole `(x,y,w,h)` tuple.
    let same_sheet = |a: Option<SheetRect>, b: Option<SheetRect>| {
        matches!((a, b), (Some(a), Some(b))
            if a.x == b.x && a.y == b.y && a.width == b.width && a.height == b.height)
    };
    let a = bg_tint[3];
    let (r0, g0, b0) = if same_sheet(back, lookups.ui_back3) {
        (50.0, 106.0, 46.0) // `ItemSlot.cs:2363-2366` (contexts 16-20)
    } else if same_sheet(back, lookups.ui_back8) {
        (46.0, 106.0, 98.0) // `:2367-2370` (contexts 23/24/26/38/39, A08-0385)
    } else if same_sheet(back, lookups.ui_back12) {
        (45.0, 85.0, 105.0) // `:2371-2374` (context 33)
    } else if same_sheet(back, lookups.ui_inv_bg13) {
        match back13_rgb {
            // `TryGetSlotColor` raw palette (`:2375-2379`).
            Some([r, g, b]) => (r as f32, g as f32, b as f32),
            // `TryGetSlotColor` false leaves `color4 = default` (`:2807`):
            // RGB (0,0,0), A from `color2` (`:2378`); never `color2` RGB.
            None => (0.0, 0.0, 0.0),
        }
    } else {
        (bg_tint[0] * 255.0, bg_tint[1] * 255.0, bg_tint[2] * 255.0)
    };
    [
        (r0 / 255.0 * 2.0).clamp(0.0, 1.0),
        (g0 / 255.0 * 2.0).clamp(0.0, 1.0),
        (b0 / 255.0 * 2.0).clamp(0.0, 1.0),
        (a * 2.0).clamp(0.0, 1.0),
    ]
}

/// `ItemSlot.cs:2141-2143` (1.4.6.2): the new-and-shiny `Inventory_Back15`
/// tint — `color2 = Main.inventoryBack.MultiplyRGBA(new Color(n, n, n))` with
/// `n = mouseTextColor / 255 * 0.2 + 0.8`. FNA's 3-arg `Color(float)` is
/// `Math.Round(MathHelper.Clamp(v, 0, 1) * 255f)` — **banker's rounding**
/// (same rule as `PHASE_COLORS` above) — and keeps A = 255, so
/// `Utils.MultiplyRGBA` (`Utils.cs:2108-2111`) scales ONLY RGB
/// (`(byte)((ib * s) / 255f)`, `s = (byte)Math.Round(n * 255f)`) and leaves the
/// alpha at `inventory_back[3]` (no alpha reduction by `n`).
fn new_and_shiny_scale(ib: [f32; 4], mouse_text_color: u8) -> [f32; 4] {
    let n = mouse_text_color as f32 / 255.0 * 0.2 + 0.8;
    let to_byte = |c: f32| (c * 255.0).round() as u8;
    // A08-0386: FNA `Color(float, float, float)` rounds ties-to-even after
    // clamping, e.g. m = 193 -> n * 255 = 242.6 -> 243 (not trunc 242).
    let s = (n.clamp(0.0, 1.0) * 255.0).round_ties_even() as u8;
    let scaled = super::color::multiply_rgba(
        [to_byte(ib[0]), to_byte(ib[1]), to_byte(ib[2]), to_byte(ib[3])],
        [s, s, s, 255],
    );
    super::color::tint(scaled)
}

/// `ItemSlot.cs:2350-2351` (1.4.6.2): the blocked-slot pulse tint.
/// `pulseEffect.color` is byte-backed (the port carries it as `byte / 255`
/// tint channels) and EACH XNA `Color * float` truncates every channel to a
/// byte: `color3 = pulseEffect.color * (0.5 + 0.2*(0 - cos(t*2π*0.5 + π)))`,
/// then `color3 *= 1 - t^4` — two byte truncations, not one folded float
/// product (`1/255`-level difference only).
fn blocked_pulse_tint(color: [f32; 4], t: f32) -> [f32; 4] {
    let t = t.clamp(0.0, 1.0);
    let angle = t * std::f32::consts::PI * 2.0 * 0.5 + std::f32::consts::PI;
    let f = 0.5 + 0.2 * (0.0 - angle.cos());
    let to_byte = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round() as u8;
    let c1 = super::color::mul(
        [to_byte(color[0]), to_byte(color[1]), to_byte(color[2]), to_byte(color[3])],
        f,
    );
    super::color::tint(super::color::mul(c1, 1.0 - t * t * t * t))
}

/// `ItemSlot.cs:2568-2602`: the `Extra[308]` row for the four Ammo Cycler
/// items — 6168 → 0, 6169 → 1, 6193 → 2, 6194 → 3; `None` for every other kind.
fn extra_308_marker_row(kind: u16) -> Option<u32> {
    match kind {
        6168 => Some(0),
        6169 => Some(1),
        6193 => Some(2),
        6194 => Some(3),
        _ => None,
    }
}

/// Geometry of the `Extra[308]` marker (`ItemSlot.cs:2566-2602`): the draw
/// position is `position + (39,40)*inventoryScale`, the origin stays the
/// FULL-row centre while the source rect is `Height - 1` tall (`Height--`).
fn extra_308_marker_geometry(
    x: f32,
    y: f32,
    scale: f32,
    fw: f32,
    fh: f32,
) -> ([f32; 2], [f32; 2]) {
    let cx = x + 39.0 * scale;
    let cy = y + 40.0 * scale;
    let tl = [
        cx - fw * 0.5 * scale,
        cy - fh * 0.5 * scale,
    ];
    let size = [fw * scale, (fh - 1.0).max(0.0) * scale];
    (tl, size)
}

/// Draws the `Extra[308]` shared-loadout marker for 6168/6169/6193/6194
/// (`ItemSlot.cs:2564-2603`): tint `color * itemFade`. Shared by the normal
/// `flag4` tail (`draw_slot_flagged`) and the shared-loadout ghost
/// (`draw_shared_item`, A08-0388).
fn draw_extra_308_marker(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    kind: u16,
    x: f32,
    y: f32,
    scale: f32,
    color: [f32; 4],
    item_fade: f32,
) {
    let Some(row) = extra_308_marker_row(kind) else {
        return;
    };
    let Some((uv, fw, fh)) = lookups.extra_308_frame(row) else {
        return;
    };
    let (tl, size) = extra_308_marker_geometry(x, y, scale, fw, fh);
    r.push_ui_sprite(
        tl,
        size,
        uv,
        [
            color[0] * item_fade,
            color[1] * item_fade,
            color[2] * item_fade,
            color[3] * item_fade,
        ],
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_slot_flagged(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    item: &ItemSlot,
    x: f32,
    y: f32,
    context: i32,
    index: i32,
    selected: bool,
    scale: f32,
    tint: [f32; 4],
    favorite: bool,
    pulse: super::UiPulse,
    glow: Option<(i32, f32)>,
    coin_slot: Option<&mut CoinSlotState>,
    vanilla_slot: i32,
    mouse_air: bool,
    mouse_is_dye: bool,
    // K1-7: an AIR equip slot whose item is shared from another loadout draws
    // the shared ghost instead of the `Extra_54` glyph (`ItemSlot.cs:2477-2489`
    // sets `num15 = -1` when the ghost is substituted).
    shared_ghost: bool,
    // K1-12: the context-13 "remaining ammo / placeable count" (`num22`,
    // `ItemSlot.cs:2604-2684`); -1 = the plain stack arm.
    hotbar_count: i64,
    // K1-4: a caller-computed `itemFade` (the equip rows know the mouse item +
    // player); `None` falls back to `dim_slot_item_fade`.
    dim_override: Option<f32>,
    // K7-12: `ItemSlot.DrawNewAndShinyHighlightOverride` (the duplication grid
    // sets it from the tracker); `Some(mouseTextColor)` swaps to Back15.
    new_shiny: Option<u8>,
    // K1-5: `ShouldHighlightSlotForMouseItem` — the caller precomputed gate.
    highlight_mouse: bool,
    // K1-23: the blocked-slot pulse `(colour, t)` (`ItemSlot.cs:2355-2369`).
    slot_pulse: Option<([f32; 4], f32)>,
    // G4-9: the closed-hotbar potion/mana Cd ring inputs; `None` for every
    // other context (context 34's white half-ring needs none).
    potion: Option<PotionDelays>,
    // `Player.selectedItemState.Hotbar` for the context-13
    // `Inventory_Back20` arm (`ItemSlot.cs:2210-2216`); `usize::MAX`
    // everywhere else.
    hotbar_slot: usize,
    // `ItemSlot.cs:2955-2961`: `Main.LocalPlayer.ownedProjectileCounts[1098]
    // > 0 || ownedProjectileCounts[1123] > 0` (the 5667/6174 context-13
    // notification tail); the slot wrappers pass the caller's bool, `false`
    // until `draw_hud` threads the counts.
    notify_icon: bool,
    // K1-5 / c23256: the RAW `LoadoutSlotColors[current_loadout][col]` RGB
    // (`TryGetSlotColor`, `ItemSlot.cs:2375-2379`) for the `Inventory_Back22`
    // mouse-fit highlight when `back` is `Inventory_Back13` (contexts 8-12);
    // `None` (`TryGetSlotColor` false) gives C#'s default `(0,0,0)` RGB.
    back13_rgb: Option<[u8; 3]>,
) {
    // `ItemSlot.cs:2109-2112` + `Main.cs:44760`: the derived `lightColor`.
    let light_color = if context == 13 {
        closed_hotbar_light_color(scale)
    } else {
        [1.0; 4]
    };
    // `ItemSlot.cs:2149`: `color2 = Main.inventoryBack` for the container
    // contexts (3 the world chest, 4 the bank, 32 the void vault) — none takes
    // a loadout, crafting or Journey tint. Read the live value off the pulse;
    // `chest::draw` passes a constant `(220,)*4` stand-in (`ui/chest.rs:71`,
    // B17), so the chest slots would otherwise never pulse 180…240.
    let tint = if matches!(context, 3 | 4 | 32) {
        pulse.inventory_back
    } else {
        tint
    };
    // `ItemSlot.cs:2232-2242`: the closed hotbar (context 13) picks its own
    // background and hardcodes the tint, ignoring `Main.inventoryBack`.
    // `ItemSlot.cs:2145-2151`: the DpadRadial hotbar-highlight arm
    // (`!HighlightThingsForMouse && num != 0`, `num = player.DpadRadial.GetDrawMode(slot)`
    // under `PlayerInput.UsingGamepadUI`) is UNPORTED — the port has no
    // `UsingGamepadUI` / `DpadRadial` draw-mode state, so `num` is always 0
    // (recorded gap, c23258).
    let favorited_arm = favorited_background_active(context, favorite, item);
    let (back, tint) = if context == 13 {
        closed_hotbar_background(lookups, index as usize, hotbar_slot, selected)
    } else if favorited_arm {
        // `ItemSlot.cs:2149-2156`: the favorited arm sits at the head of the
        // C# sheet chain — it beats the hotbar row frame (`context == 0 && slot
        // < 10` → `Inventory_Back9`) and the new-and-shiny arm below.
        (favorited_background_for(lookups, context), tint)
    } else {
        (background_for(lookups, context, index), tint)
    };
    // `ItemSlot.cs:2160-2165`: the new-and-shiny arm (the duplication grid's
    // override). It sits in the same if/else chain as the context pick, so the
    // context 29/34 tint is skipped and `color2` is `Main.inventoryBack`
    // (the oscillating 180…240 grey, `Main.cs:45708`) scaled by
    // `mouseTextColor/255*0.2 + 0.8`.
    // K1-6 — `:2138` (1.4.6.2): `!item.IsAir && (DrawNewAndShinyHighlightOverride
    // || (Options.HighlightNewItems && item.newAndShiny &&
    // !hideNewAndShinyHighlightAt[context] &&
    // !NeverAppearsAsNewInInventory[type]))`. The arm is the C# chain's second
    // `else if`, so a favorited slot never reaches it; the override and the
    // natural row both require a non-air item. The port carries a per-vanilla-
    // slot `new_and_shiny` bit (`App.new_and_shiny`, 58 slots = grid + coins +
    // ammo, `Player.inventory`), so the natural row reads the grid cells
    // (context 0) and the coin/ammo rows (contexts 1/2, not in the hide table)
    // at their vanilla index; a container/crafting cell at index i never
    // misreads the player inventory's bit i. The hide table is
    // {13,21,37,14,22,35} (`ItemSlot.cs:417-422`) and the coin exclusion
    // {71,72,73,74} (`ItemID.cs:1100`).
    let new_shiny = new_shiny
        .filter(|_| item.count > 0 && !favorited_arm)
        .or_else(|| {
            let shiny_slot = if context == 0
                && (0..crate::item::INV as i32).contains(&index)
            {
                Some(index as usize)
            } else if matches!(context, 1 | 2)
                && (0..crate::inv::INV_SLOTS as i32).contains(&vanilla_slot)
            {
                Some(vanilla_slot as usize)
            } else {
                None
            };
            let shiny = shiny_slot.is_some_and(|slot| {
                // `ItemSlot.cs:2130-2144`: the favorited arm is first in the
                // if/else chain, so a favorited slot never reaches the
                // new-and-shiny arm (c23261).
                !favorited_arm
                    && pulse.highlight_new_items
                    && pulse.new_and_shiny[slot]
                    && item.count > 0
                    && !matches!(item.kind, 71 | 72 | 73 | 74)
                    && !matches!(context, 13 | 21 | 37 | 14 | 22 | 35)
            });
            if shiny {
                Some((pulse.text * 255.0).round() as u8)
            } else {
                None
            }
        });
    let (back, tint) = if let Some(mouse_text_color) = new_shiny {
        (
            lookups.ui_back15,
            new_and_shiny_scale(pulse.inventory_back, mouse_text_color),
        )
    } else {
        (back, tint)
    };
    // W4-g56 — `ItemSlot.cs:2287-2310` (1.4.6.2): the grid/chest glow arm runs
    // AFTER the sheet chain (new-and-shiny included) and overrides it (a
    // glowing non-air non-favorited slot swaps to `Inventory_Back13` + the
    // lerped tint). The favorite gate (`!inv[slot].favorited`) and the air gate
    // (`!inv[slot].IsAir`) match the C#; the favorite arm above already won
    // for a favorited slot, so this only fires for the plain ones.
    let (back, tint) = if !favorite && item.count > 0 {
        if matches!(context, 0 | 2) {
            // `ItemSlot.cs:2289-2294`: the grid arm pre-scales BOTH endpoints
            // by `num6 = Main.invAlpha / 255f` and byte-Lerps them — no
            // post-multiply. `pulse.inv_alpha` is the RAW float
            // `Main.invAlpha / 255f` (not the byte-truncated inventory_back).
            match glow.and_then(|(time, hue)| {
                grid_glow_tint(context, time, hue, pulse.inv_alpha)
            }) {
                Some(glow_tint) => (lookups.ui_inv_bg13, glow_tint),
                None => (back, tint),
            }
        } else {
            // `ItemSlot.cs:2297-2310`: the chest arm pre-scales BOTH endpoints
            // by `num8 = Main.invAlpha / 255f` (byte-truncating `Color * float`)
            // BEFORE the byte-space `Color.Lerp` — `chest_glow_tint_scaled`
            // takes the raw `pulse.inv_alpha` (`Main.invAlpha / 255f`); no
            // post-multiply.
            let chest = glow.and_then(|(time, hue)| {
                super::glow::chest_glow_tint_scaled(context, time, hue, pulse.inv_alpha)
            });
            match chest {
                Some(glow_tint) => (lookups.ui_inv_bg13, glow_tint),
                None => (back, tint),
            }
        }
    } else {
        (back, tint)
    };
    // `ItemSlot.cs:2499`: cell = `value.Size()`, the chosen sheet's native size
    // (the retail `Inventory_Back*` sheets are 52x52; the 56 px is the layout
    // pitch, `Main.cs:41026`). Contexts 14/21/37 (`flag3`, `ItemSlot.cs:2236-2240`)
    // draw no background at all — the mouse item rides on them — but still centre
    // on `InventoryBack.Size()`.
    let cell = back.map(|b| b.width as f32).unwrap_or(52.0);
    // `ItemSlot.cs:2261-2263`: context 30 (the Journey sacrifice slot) sets
    // `flag3 = !flag2` — with no gamepad highlight it draws no background at
    // all, like the mouse-item contexts.
    let no_background = matches!(context, 14 | 21 | 30 | 37);

    // `ItemSlot.cs:2349`: `CoinSlot.UpdateDrawState(slot, context, item, out
    // drawState)` runs on EVERY slot draw, BEFORE the background. Contexts
    // 0/1/2 feed the inventory array, 3/4 the chest array; the rest get the
    // neutral state (`CoinSlot.cs:292-312`).
    let draw_state = match coin_slot {
        Some(cs) => cs.update_draw_state(vanilla_slot, context, item.kind, item.count),
        None => neutral_draw_state(),
    };
    // `ItemSlot.cs:2350-2352`: `GetDimSlotForMouseItem` → `itemFade`, and the
    // BACKGROUND tint `color2 *= itemFade`.
    let item_fade = dim_override.unwrap_or_else(|| dim_slot_item_fade(context, mouse_air, mouse_is_dye));
    let bg_tint = [tint[0] * item_fade, tint[1] * item_fade, tint[2] * item_fade, tint[3] * item_fade];
    if !no_background {
        if let Some(uv) = lookups.hud_uv(back.as_ref()) {
            r.push_ui_sprite([x, y], [cell * scale, cell * scale], uv, bg_tint);
        }
    }
    // K1-23 — `ItemSlot.cs:2355-2369`: the blocked-slot pulse. Contexts
    // 32/0/2/1 read `playerSlotPulseEffects` and draw `Inventory_Back21` on
    // top of the background with `0.5 + 0.2*(0 - cos(t*2π*0.5 + π))`, then
    // `*= 1 - t^4`.
    if let (Some((color, t)), true) = (slot_pulse, matches!(context, 32 | 0 | 2 | 1)) {
        let pulse_tint = blocked_pulse_tint(color, t);
        if let Some(uv) = lookups.hud_uv(lookups.ui_back21.as_ref()) {
            r.push_ui_sprite([x, y], [cell * scale, cell * scale], uv, pulse_tint);
        }
    }
    // K1-5 — `ItemSlot.cs:2360-2382` (1.4.6.2): the carried item fits this
    // slot → `Inventory_Back22` at `color4 = <base> * 2f`. The base is the
    // sheet-specific colour (`Back3`/`Back12`) or, for `Back13`, the RAW
    // `LoadoutSlotColors[current][col]` palette RGB (`TryGetSlotColor`,
    // `:2375-2379`); [`highlight_frame_tint`] owns the rule, and the equip
    // rows thread the palette as `back13_rgb` (c23256).
    if highlight_mouse {
        let hi = highlight_frame_tint(back, lookups, bg_tint, back13_rgb);
        if let Some(uv) = lookups.hud_uv(lookups.ui_back22.as_ref()) {
            r.push_ui_sprite([x, y], [cell * scale, cell * scale], uv, hi);
        }
    }

    // `ItemSlot.cs:2499`: `vector = value.Size() * inventoryScale`; both the icon
    // and the empty glyph are centred on `position + vector / 2`.
    let center = (x + cell * 0.5 * scale, y + cell * 0.5 * scale);

    // `ItemSlot.cs:2490-2498`: glyphs are only drawn on an empty slot, and the
    // shared-loadout ghost suppresses the glyph (`num15 = -1`, `:2480`; K1-7).
    if draws_equip_glyph(item, shared_ghost) {
        draw_equip_glyph(r, lookups, context, index, center, scale, item_fade);
    }

    // `ItemSlot.cs:2500`: `flag4 = (item.type > 0 && item.stack > 0) ||
    // drawState.fadeItem > 0` — a fading-out coin keeps drawing its icon and
    // stack text after the slot went air. (The `_nextTickDrawAvailable`
    // throttle, `:2503-2511`, is unported.)
    let has_item = (item.kind > 0 && item.count > 0) || draw_state.fade_item > 0;
    // `ItemSlot.cs:2515`: `scale` is the `finalDrawScale` that `DrawItemIcon` /
    // `CoinSlot.DrawItemCoin` return (`:2951`); the Cd rings and the
    // `expertOnly` marker reuse it while their positions stay on
    // `InventoryBack.Size() * inventoryScale`.
    let mut icon_scale = scale;
    if has_item {
        // `ItemSlot.cs:2515`: the icon. A coin (or a fading coin) rides the
        // SPIN strip via `CoinSlot.DrawItemCoin` at `sizeLimit = 32`, lifted
        // by `coinYOffset * inventoryScale` and faded by `itemFade *
        // fadeScale`; the medal 3817 keeps its STATIC icon but still rides
        // the jump (the third arm); every other item is the plain icon.
        let is_coin = (71..=74).contains(&item.kind);
        if is_coin || draw_state.fade_item > 0 {
            let kind = if draw_state.fade_item > 0 { draw_state.fade_item } else { item.kind };
            let coin_center = (center.0, center.1 - draw_state.coin_y_offset * scale);
            // `DrawItemCoin` returns `scale * sizeFit` (`CoinSlot.cs:246-253`;
            // no `GetItemLight` multiplier for the coin sheet).
            icon_scale = lookups
                .coin_anim_uv((kind - 71) as usize, draw_state.coin_anim_frame)
                .map(|(_, w, h)| scale * icon_size_limit_scale(w, h, 32.0))
                .unwrap_or(scale);
            draw_item_coin_pulse(
                r, lookups, coin_center, (kind - 71) as usize, draw_state.coin_anim_frame,
                scale, 32.0, light_color, item_fade * draw_state.fade_scale, pulse,
            );
        } else if item.kind == 3817 {
            let medal_center = (center.0, center.1 - draw_state.coin_y_offset * scale);
            icon_scale = draw_item_icon_pulse_ctx(
                r, lookups, item, medal_center, scale, light_color, 32.0, item_fade, pulse,
                context, notify_icon,
            );
        } else {
            icon_scale = draw_item_icon_pulse_ctx(
                r, lookups, item, center, scale, light_color, 32.0, item_fade, pulse,
                context, notify_icon,
            );
        }
        // The glowMask overlay and the `item.color` second pass are now drawn
        // inside `draw_item_icon_pulse` (`ItemSlot.cs:2889-2929`, as C# does in
        // `DrawItemIcon`).
        // `ItemSlot.cs:2544-2570`: the Rubblemaker's placement-size marker.
        // `TextureAssets.Extra[257]` is a 3x1 strip whose cell the item type
        // picks (5324 small -> frame 2, 5329 medium -> 1, 5330 large -> 0),
        // drawn at `position + (2,-6)*inventoryScale + (40,40)*inventoryScale`
        // with the frame centre as origin and scale 1 (`color * itemFade`).
        let rubble_frame = match item.kind {
            5324 => Some(2u32),
            5329 => Some(1),
            5330 => Some(0),
            _ => None,
        };
        if let Some(frame) = rubble_frame {
            if let Some((uv, fw, fh)) = lookups.extra_257_frame(frame) {
                let cx = x + (2.0 + 40.0) * scale;
                let cy = y + (-6.0 + 40.0) * scale;
                r.push_ui_sprite(
                    [cx - fw * 0.5, cy - fh * 0.5],
                    [fw, fh],
                    uv,
                    [
                        light_color[0] * item_fade,
                        light_color[1] * item_fade,
                        light_color[2] * item_fade,
                        light_color[3] * item_fade,
                    ],
                );
            }
        }
        // `ItemSlot.cs:2564-2603`: the `Extra[308]` shared-loadout marker for
        // 6168/6169/6193/6194 — `Frame(1, 4, 0, row)` (row 0..3 by type) at
        // `position + (39,40)*inventoryScale`, origin the FULL row centre,
        // `Height--` on the source rect, scale `inventoryScale`,
        // `color * itemFade`.
        draw_extra_308_marker(r, lookups, item.kind, x, y, scale, light_color, item_fade);
        // `ItemSlot.cs:2685-2688`: the context-13 remaining-ammo/placeable
        // count at `position + (8,30)*scale`, scale `inventoryScale*0.8`,
        // spread `inventoryScale` (K1-12).
        if hotbar_count != -1 {
            let (nx, ny) = (x + 8.0 * scale, y + 30.0 * scale);
            hud_item_text_shadowed(
                r,
                lookups,
                nx,
                ny,
                scale * 0.8,
                light_color,
                scale,
                &hotbar_count.to_string(),
            );
        }
        // `ItemSlot.cs:2689-2700`: the stack count, context != 37, drawn when
        // `stack > 1 || stackTextDrawFadeOverload > 0`; scale
        // `inventoryScale * stackTextScale`, tint `color * (overload > 0 ?
        // overload : 1)`. `num22 != -1` suppresses the plain stack count.
        if context != 37
            && (item.count > 1 || draw_state.stack_text_draw_fade_overload > 0.0)
            && hotbar_count == -1
        {
            let line_spacing = lookups
                .item_font
                .as_ref()
                .map(|f| f.line_spacing)
                .unwrap_or(0.0);
            // `ItemSlot.cs:2692-2699`: context 43 multiplies `num23` by 1.2
            // and the draw passes that same `num23` as both the glyph scale
            // and the shadow spread; `stack_number_pos` repeats the factor for
            // the scaled origin's y term.
            let text_scale = scale
                * draw_state.stack_text_scale
                * if context == 43 { 1.2 } else { 1.0 };
            let (tx, ty) = stack_number_pos(x, y, scale, line_spacing, draw_state.stack_text_scale, context);
            let overload = if draw_state.stack_text_draw_fade_overload > 0.0 {
                draw_state.stack_text_draw_fade_overload
            } else {
                1.0
            };
            let text_color = [
                light_color[0] * overload, light_color[1] * overload,
                light_color[2] * overload, light_color[3] * overload,
            ];
            let text = item.count.to_string();
            hud_item_text_shadowed(r, lookups, tx, ty, text_scale, text_color, text_scale, &text);
        }
        // K1-13 — `ItemSlot.cs:2728-2733`: the `expertOnly` marker in the
        // accessory slots 10/18 while the world is not Expert. The potion /
        // mana / context-34 rings live in the single `:2710-2727` block below
        // (they were drawn twice here, and this copy's mana factor was the
        // inverse of `Utils.Remap`).
        if let Some(cd) = lookups.ui_cd {
            let def = &crate::itemdata::ITEMS[item.kind as usize];
            // `:2730-2732`: the mark's DRAWN size rides `finalDrawScale` (the
            // `DrawItemIcon` return), but its centred top-left offsets by the
            // Cd cell at `inventoryScale` (`position + value.Size()*inventoryScale
            // / 2 - Cd.Size()*inventoryScale / 2`), not `finalDrawScale`.
            let (cw, ch) = (cd.width as f32 * icon_scale, cd.height as f32 * icon_scale);
            let (co_w, co_h) = (cd.width as f32 * scale, cd.height as f32 * scale);
            let cd_tl = [center.0 - co_w * 0.5, center.1 - co_h * 0.5];
            if matches!(context, 10 | 18) && def.expert_only && !pulse.expert_mode {
                // `:2732`: `Color.White * itemFade`.
                if let Some(uv) = lookups.hud_uv(Some(&cd)) {
                    r.push_ui_sprite(cd_tl, [cw, ch], uv, [item_fade; 4]);
                }
            }
        }
    } else if shows_empty_trash_icon(context, has_item) {
        // `ItemSlot.cs:2753-2758`: an empty trash slot draws the `Trash` glyph
        // centred on the cell at `new Color(100, 100, 100, 100)` (K1-14).
        if let Some(t) = lookups.ui_trash {
            if let Some(uv) = lookups.hud_uv(Some(&t)) {
                let (tw, th) = (t.width as f32 * scale, t.height as f32 * scale);
                r.push_ui_sprite(
                    [center.0 - tw * 0.5, center.1 - th * 0.5],
                    [tw, th],
                    uv,
                    [100.0 / 255.0; 4],
                );
            }
        }
    }

    // `ItemSlot.cs:2701-2709`: the closed-hotbar digits are drawn inside the
    // item block (`flag4`), so an empty slot shows no number.
    if context == 13 && has_item {
        let (dx, dy) = closed_hotbar_digit_offset(x, y, scale);
        let text = hotbar_digit(index);
        hud_item_text_shadowed(r, lookups, dx, dy, scale, light_color, scale, &text);
    }

    // `ItemSlot.cs:2710-2727` (G4-9): the cooldown rings over the icon.
    if has_item {
        if context == 13 {
            if let Some(p) = potion {
                let d = &crate::itemdata::ITEMS[item.kind as usize];
                let cb = [
                    (light_color[0] * 255.0) as u8,
                    (light_color[1] * 255.0) as u8,
                    (light_color[2] * 255.0) as u8,
                    (light_color[3] * 255.0) as u8,
                ];
                // `item.GetAlpha(color)` with the live `Main.gFade` /
                // `Main.DiscoR/G/B` from `UiPulse` (`A08-0387 / :2713`).
                let base = cd_ring_base_tint(item.kind, d.alpha, pulse, cb);
                if d.potion {
                    // `(float)potionDelay / (float)potionDelayTime`.
                    let f = if p.time > 0 {
                        (p.delay as f32 / p.time as f32).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    draw_cd_ring(r, lookups, center, icon_scale, scale, mul_tint(base, f));
                }
                if d.heal_mana > 0 {
                    // `Utils.Remap(manaPotionDelay, 300, 0, 1, 0)` = x/300.
                    let f = (p.mana as f32 / 300.0).clamp(0.0, 1.0);
                    draw_cd_ring(r, lookups, center, icon_scale, scale, mul_tint(base, f));
                }
            }
        } else if context == 34 {
            // `:2722-2727`: `item.GetAlpha(color) * 0.5f` — no `itemFade` and
            // no White override; `color` is the caller's `lightColor`, with
            // the live `Main.gFade` / `Main.DiscoR/G/B` (`A08-0387`).
            let d = &crate::itemdata::ITEMS[item.kind as usize];
            let base = cd_ring_base_tint(
                item.kind,
                d.alpha,
                pulse,
                color_bytes(light_color),
            );
            draw_cd_ring(r, lookups, center, icon_scale, scale, mul_tint(base, 0.5));
        }
    }

    // `ItemSlot.cs:2759-2777`: the open-inventory hotbar digits (context 0,
    // slot < 10 only) — always drawn, empty slot or not.
    if context == 0 && (0..10).contains(&index) {
        // `Color baseColor = Main.inventoryBack;` unless selected (`Color.White`,
        // `A = 200`). The C# reads `Main.inventoryBack` here, NOT the tint the
        // grid-glow / new-and-shiny arms already modified (`tint`), so use the
        // live pulse value (a10-s07-5).
        let color = if selected {
            [1.0, 1.0, 1.0, 200.0 / 255.0]
        } else {
            pulse.inventory_back
        };
        let (dx, dy) = hotbar_digit_offset(x, y, selected, scale);
        let text = hotbar_digit(index);
        // NOTE: `ItemSlot.cs:2761,2774,2776` computes `num29 = inventoryScale * 1.4f`
        // for the selected slot but the draw call passes `new Vector2(inventoryScale)`,
        // so the digit is not actually enlarged.
        hud_item_text_shadowed(r, lookups, dx, dy, scale, color, scale, &text);
    }
}

/// `ItemSlot.Draw`'s share-badge corner draw (`ItemSlot.cs:2734-2742` /
/// `:2743-2751`): `spriteBatch.Draw(value12, position, value12.Frame(),
/// Color.White * (0.7f * num17), 0f, Vector2.Zero, 1f * inventoryScale, ...)`
/// — the sheet's whole frame at the slot's top-left `position`, native size
/// times `inventoryScale`, white scaled on all four RGBA channels at
/// `0.7 * num17` (`num17` is the pre-0.6 itemFade, 1 outside the fade
/// animations — so 0.7 for both the live-item badge `num18 != -1` and the
/// shared-ghost badge `num16 != -1`).
pub(crate) fn share_badge_draw(
    sheet: &SheetRect,
    x: f32,
    y: f32,
    scale: f32,
) -> ([f32; 2], [f32; 2], [f32; 4]) {
    (
        [x, y],
        [sheet.width as f32 * scale, sheet.height as f32 * scale],
        // XNA `Color.White * 0.7f` scales every channel with byte truncation
        // (255 * 0.7 = 178.5 -> 178), not just alpha (`ItemSlot.cs:2741`/`:2750`).
        crate::ui::color::tint(crate::ui::color::mul([255; 4], 0.7)),
    )
}

/// Draw one share badge (`Extra_310..315`, the `lookups.loadout_share_badges`
/// table) at the slot corner through [`share_badge_draw`].
pub(crate) fn draw_share_badge(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    badge: usize,
    x: f32,
    y: f32,
    scale: f32,
    // a10-s07-6: the `num17` fade factor (`Color.White * (0.7f * num17)`); 1.0
    // for the live-item badge, the slot's `itemFade` for the shared ghost.
    fade: f32,
) {
    let Some(sheet) = lookups.loadout_share_badges.get(badge).and_then(|s| s.as_ref()) else {
        return;
    };
    let (pos, size, _) = share_badge_draw(sheet, x, y, scale);
    // `ItemSlot.cs:2741`/`:2750`: `Color.White * (0.7f * num17)` scales RGB
    // and alpha alike (XNA byte truncation), so fade every channel.
    let tint = crate::ui::color::tint(crate::ui::color::mul([255; 4], 0.7 * fade));
    let (uv, _, _) = super::chrome::sheet_frame(sheet, lookups.atlas_size);
    r.push_ui_sprite(pos, size, uv, tint);
}

/// `ItemSlot.Draw`'s shared-loadout overlay (`ItemSlot.cs:2461-2468` +
/// `:2743-2751`): an AIR equip slot whose item is shared from another loadout
/// draws that item's icon at 0.6 fade (no empty glyph — `num15 = -1`), plus
/// the sharing loadout's corner badge (`num16 = sharedFromLoadout` →
/// `Clamp(313 + num16, 313, 315)`, drawn at `0.7 * num17` where `num17` is the
/// pre-0.6 fade). `shared` is the effective item, `from_loadout` the sharing
/// set's index.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_shared_item(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    shared: &ItemSlot,
    from_loadout: usize,
    x: f32,
    y: f32,
    scale: f32,
    // a10-s07-6: the caller's `GetDimSlotForMouseItem` fade (`num17`); the icon
    // draws at `0.6 * fade` (`:2467`/`:2506`) and the badge at `0.7 * fade`.
    fade: f32,
    pulse: super::UiPulse,
    context: i32,
) {
    if shared.count == 0 {
        return;
    }
    let cell = lookups.ui_back.map(|b| b.width as f32).unwrap_or(52.0);
    let center = (x + cell * 0.5 * scale, y + cell * 0.5 * scale);
    // `itemFade *= 0.6f` (`:2467`) then `DrawItemIcon(..., itemFade)` (`:2506`)
    // — the shared icon carries its glowMask too (drawn inside
    // `draw_item_icon_pulse`, `:2898-2940`).
    let icon_scale =
        draw_item_icon_pulse(r, lookups, shared, center, scale, [1.0; 4], 32.0, 0.6 * fade, pulse);
    // `ItemSlot.cs:2564-2603`: the substituted shared item re-enters the
    // `flag4` tail, so the `Extra[308]` marker for 6168/6169/6193/6194 also
    // draws over the ghost icon at the post-0.6 `itemFade` (`A08-0388`).
    draw_extra_308_marker(r, lookups, shared.kind, x, y, scale, [1.0; 4], 0.6 * fade);
    // `ItemSlot.cs:2689-2700`: because the C# substitutes the shared item at
    // `:2463` and then re-enters the normal `flag4` tail, a ghost with
    // `stack > 1` also draws its stack count. The ghost contexts are 8-12, so
    // the `context == 37` suppression and the context-43 shift never apply,
    // and the neutral draw state's `stackTextScale` is 1 / overload 0.
    if shared.count > 1 {
        let line_spacing = lookups
            .item_font
            .as_ref()
            .map(|f| f.line_spacing)
            .unwrap_or(0.0);
        // `-1` selects `stack_number_pos`'s base row (no 43 shift).
        let (tx, ty) = stack_number_pos(x, y, scale, line_spacing, 1.0, -1);
        hud_item_text_shadowed(
            r,
            lookups,
            tx,
            ty,
            scale,
            [1.0; 4],
            scale,
            &shared.count.to_string(),
        );
    }
    // `ItemSlot.cs:2728-2733`: the normal `flag4` tail also draws the
    // `expertOnly` Cd marker in contexts 10/18 on a non-Expert world, using
    // the substituted shared item and the post-0.6 `itemFade`.
    if matches!(context, 10 | 18)
        && shared.kind > 0
        && crate::itemdata::ITEMS[shared.kind as usize].expert_only
        && !pulse.expert_mode
    {
        draw_cd_ring(r, lookups, center, icon_scale, scale, [0.6 * fade; 4]);
    }
    // `:2743-2751` — the ghost's badge rides `num17` (the fade captured
    // BEFORE the 0.6 multiply, `:2465`), so it stays at `0.7 * fade` on all
    // four channels.
    draw_share_badge(
        r,
        lookups,
        super::loadout::share_badge_index(from_loadout, true),
        x,
        y,
        scale,
        fade,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: u32) -> SheetRect {
        SheetRect {
            x,
            y: 0,
            width: 52,
            height: 52,
            plain_frame: (0, 0),
        }
    }

    fn approx(a: (f32, f32), b: (f32, f32)) {
        assert!(
            (a.0 - b.0).abs() < 1e-4 && (a.1 - b.1).abs() < 1e-4,
            "{a:?} != {b:?}"
        );
    }

    /// W4-g55 — the share-badge draw geometry (`ItemSlot.cs:2734-2742`/`:2743-2751`):
    /// the sheet's whole frame at the slot `position`, `1f * inventoryScale`
    /// size, `Color.White * (0.7f * num17)` — `num17` is 1 outside the fade
    /// animations, so both badges draw at 0.7 on every channel (the ghost
    /// badge's fade was captured BEFORE the 0.6 multiply, `:2465`).
    #[test]
    fn w4_g55_the_share_badge_draws_at_the_corner_in_white_07() {
        let sheet = SheetRect {
            x: 64,
            y: 128,
            width: 20,
            height: 20,
            plain_frame: (0, 0),
        };
        let (pos, size, tint) = share_badge_draw(&sheet, 500.0, 200.0, 0.85);
        assert_eq!(pos, [500.0, 200.0], "position, no centring offset");
        assert_eq!(size, [17.0, 17.0], "native 20 px * inventoryScale 0.85");
        assert_eq!(
            tint,
            [178.0 / 255.0; 4],
            "Color.White * 0.7 scales all four channels: 255 * 0.7 = 178.5 -> 178"
        );
    }

    #[test]
    fn background_texture_per_context() {
        // `ItemSlot.cs:2152-2155`: context 0 is `Inventory_Back9` for slot < 10.
        assert_eq!(context_texture_index(0, 0), 1);
        assert_eq!(context_texture_index(0, 9), 1);
        assert_eq!(context_texture_index(0, 10), 0);
        assert_eq!(context_texture_index(0, 49), 0);
        // coins (1) and ammo (2) use the plain grid background.
        assert_eq!(context_texture_index(1, 0), 0);
        assert_eq!(context_texture_index(2, 3), 0);
        // reforge (5) and guide (7) share `Inventory_Back4`.
        assert_eq!(context_texture_index(5, 0), 2);
        assert_eq!(context_texture_index(7, 0), 2);
        // crafting materials (22) are `Inventory_Back4` (`ItemSlot.cs:2244-2247`).
        assert_eq!(context_texture_index(22, 0), 2);
        assert_eq!(context_texture_index(22, 5), 2);
        // trash (6) is `Inventory_Back7`.
        assert_eq!(context_texture_index(6, 0), 3);
        // armour / vanity / dye (8-12) are `Inventory_Back13`.
        for c in 8..=12 {
            assert_eq!(context_texture_index(c, 0), 4, "context {c}");
        }
        // misc equips (16-20) are `Inventory_Back3`.
        for c in 16..=20 {
            assert_eq!(context_texture_index(c, 0), 5, "context {c}");
        }
        // misc dye (33) is `Inventory_Back12`.
        assert_eq!(context_texture_index(33, 0), 6);
        // the world-chest panel (3) is `Inventory_Back5` (`ItemSlot.cs:2195-2197`).
        assert_eq!(context_texture_index(3, 0), 8);
        assert_eq!(context_texture_index(3, 39), 8);
        // W4-g56 — the bank (4) / void-vault (32) slots are `Inventory_Back2`
        // (`ItemSlot.cs:2198-2201`), index 11.
        assert_eq!(context_texture_index(4, 0), 11);
        assert_eq!(context_texture_index(32, 0), 11);
        // c23197/c23203 — `ItemSlot.cs:2174-2180`: equipment / display-doll
        // contexts 23/24/26/38/39 are `Inventory_Back8` (index 12).
        for c in [23, 24, 26, 38, 39] {
            assert_eq!(context_texture_index(c, 0), 12, "context {c}");
        }
        // `ItemSlot.cs:2186-2190`: misc dyes 25/27 join 33 on `Inventory_Back12`.
        for c in [25, 27] {
            assert_eq!(context_texture_index(c, 0), 6, "context {c}");
        }
        // `ItemSlot.cs:2156-2160`: context 28 is `Inventory_Back7` (index 3).
        assert_eq!(context_texture_index(28, 0), 3);
        // `ItemSlot.cs:2268-2278`: context 35 is `Inventory_Back2` (index 11).
        assert_eq!(context_texture_index(35, 0), 11);
    }

    #[test]
    fn background_for_selects_the_sheet_per_context() {
        // `Lookups::default()` has every sheet `None`, so set discriminating
        // sheets and compare the chosen rect's `x`.
        let mut lk = assets::Lookups::default();
        lk.ui_back = Some(rect(10));
        lk.ui_back_hotbar = Some(rect(11));
        lk.ui_back4 = Some(rect(12));
        lk.ui_back7 = Some(rect(13));
        lk.ui_inv_bg13 = Some(rect(14));
        lk.ui_back3 = Some(rect(15));
        lk.ui_back12 = Some(rect(16));
        lk.ui_back5 = Some(rect(17));
        lk.ui_back8 = Some(rect(18));
        lk.ui_back2 = Some(rect(19));

        let pick = |c, i| background_for(&lk, c, i).map(|r| r.x);
        assert_eq!(pick(0, 5), Some(11)); // hotbar row
        assert_eq!(pick(0, 15), Some(10)); // main grid
        assert_eq!(pick(1, 0), Some(10)); // coins
        assert_eq!(pick(2, 0), Some(10)); // ammo
        assert_eq!(pick(3, 0), Some(17)); // the chest panel
        assert_eq!(pick(5, 0), Some(12)); // reforge
        assert_eq!(pick(7, 0), Some(12)); // guide
        assert_eq!(pick(6, 0), Some(13)); // trash
        assert_eq!(pick(10, 0), Some(14)); // accessory
        assert_eq!(pick(20, 0), Some(15)); // misc equip
        assert_eq!(pick(22, 0), Some(12)); // crafting material (`Inventory_Back4`)
        assert_eq!(pick(33, 0), Some(16)); // misc dye
        assert_eq!(pick(23, 0), Some(18)); // equipment (`Inventory_Back8`)
        assert_eq!(pick(39, 0), Some(18)); // loadout 3 accessory
        assert_eq!(pick(25, 0), Some(16)); // misc dye 25 (`Inventory_Back12`)
        assert_eq!(pick(27, 0), Some(16)); // misc dye 27
        assert_eq!(pick(28, 0), Some(13)); // context 28 (`Inventory_Back7`)
        assert_eq!(pick(35, 0), Some(19)); // context 35 (`Inventory_Back2`)
    }

    #[test]
    fn background_for_is_none_when_the_sheet_is_absent() {
        let lk = assets::Lookups::default();
        assert!(background_for(&lk, 0, 0).is_none());
        assert!(background_for(&lk, 33, 0).is_none());
        assert!(background_for(&lk, 3, 0).is_none());
    }

    #[test]
    fn stack_number_offset_uses_the_source_formula() {
        // `ItemSlot.cs:2689-2700`: at rest (stackTextScale 1) the net top-left
        // is `(10, 26) * scale`, independent of `LineSpacing` (it cancels with
        // the scaled origin).
        approx(stack_number_pos(0.0, 0.0, 0.85, 17.0, 1.0, 0), (8.5, 22.1));
        approx(stack_number_pos(100.0, 200.0, 0.6, 30.0, 1.0, 0), (106.0, 215.6));
        approx(stack_number_pos(0.0, 0.0, 1.0, 5.0, 1.0, 0), (10.0, 26.0));
        approx(stack_number_pos(0.0, 0.0, 1.0, 40.0, 1.0, 0), (10.0, 26.0));
        // The text pulse (stackTextScale 1.25): num23 = scale*1.25, so the net
        // y lifts by ls*(num23 - scale) = ls*0.25*scale. At scale 1, ls 20:
        // y = (26+20) - 20*1.25 = 21 (5 px up from the rest 26).
        approx(stack_number_pos(0.0, 0.0, 1.0, 20.0, 1.25, 0), (10.0, 21.0));
        // Context 43 shifts (-5, +7) and scales num23 by 1.2: at rest
        // num23 = 1.2, y = (26+7+20) - 20*1.2 = 29, x = (10-5) = 5.
        approx(stack_number_pos(0.0, 0.0, 1.0, 20.0, 1.0, 43), (5.0, 29.0));
    }

    /// K1-21 / c2596 — `ItemSlot.cs:2287-2296`: the grid/ammo glow pre-scales
    /// both endpoints by `num6 = Main.invAlpha / 255f` (XNA byte truncation),
    /// then byte-Lerps `(63,65,151)` toward `hslToRgb(hue,1,0.5)` by `t²/2`.
    #[test]
    fn k1_21_the_grid_glow_lerps_like_the_csharp() {
        assert!(grid_glow_tint(0, 0, 0.0, 1.0).is_none(), "time 0 does not glow");
        assert!(grid_glow_tint(1, 300, 0.0, 1.0).is_none(), "the coin context never glows");
        // t = 1 → amount 0.5; hsl(0) is red → (159,32,75) at num6 = 1.
        let full = grid_glow_tint(0, 300, 0.0, 1.0).expect("the grid glows");
        assert_eq!(full, crate::ui::color::tint([159, 32, 75, 255]));
        // t = 1/2 → amount 1/8: 63→87, 65→56, 151→132.
        let mid = grid_glow_tint(2, 150, 0.0, 1.0).expect("the ammo context glows");
        assert_eq!(mid, crate::ui::color::tint([87, 56, 132, 255]));
        // c2596 — num6 = 204/255: both endpoints are byte-scaled FIRST:
        // (63,65,151,255)*num6 = (50,52,120,204), red*num6 = (204,0,0,204);
        // then Lerp 0.5 = (127,26,60,204). (The old post-lerp multiply gave
        // the unscaled [159,32,75] times the truncated byte: 1 g lower.)
        let scaled = grid_glow_tint(0, 300, 0.0, 204.0 / 255.0).expect("the grid glows");
        assert_eq!(scaled, crate::ui::color::tint([127, 26, 60, 204]));
    }

    /// K1-12 — `ItemSlot.cs:2604-2684`: the closed-hotbar `num22`.
    #[test]
    fn k1_12_hotbar_num22_counts_ammo_and_wire() {
        let mut inv = [crate::item::EMPTY_SLOT; crate::item::INV];
        // A bow (id 39, `useAmmo = 40`) with two arrow stacks (id 40, `ammo = 40`).
        inv[0] = ItemSlot { kind: 39, name: "", count: 1, prefix: 0 };
        inv[1] = ItemSlot { kind: 40, name: "", count: 100, prefix: 0 };
        inv[2] = ItemSlot { kind: 40, name: "", count: 23, prefix: 0 };
        assert_eq!(hotbar_ammo_count(39, &inv, &[], &[]), 123);
        // A wrench (509) counts the `530` Wire stack.
        inv[3] = ItemSlot { kind: 530, name: "", count: 7, prefix: 0 };
        assert_eq!(hotbar_ammo_count(509, &inv, &[], &[]), 7);
        // A plain item keeps the sentinel and falls back to the stack count.
        assert_eq!(hotbar_ammo_count(9, &inv, &[], &[]), -1);
        // Air is -1.
        assert_eq!(hotbar_ammo_count(0, &inv, &[], &[]), -1);
    }

    /// G4-6 - `ItemSlot.cs:2604-2688`: the DD2 crystal, paint/coating and
    /// flexible-wand arms (the ammo/bait/tile-wand/Wire arms above).
    #[test]
    fn g4_6_hotbar_num22_counts_dd2_paint_and_flexible_wands() {
        let slot = |kind: u16, count: u32| ItemSlot {
            kind,
            name: "",
            count,
            prefix: 0,
        };
        let none = [crate::item::EMPTY_SLOT; 4];
        // DD2 sentry summon (3818): -1 + (2 + 3) + 1 = 5 crystals.
        let mut inv = [crate::item::EMPTY_SLOT; crate::item::INV];
        inv[0] = slot(3818, 1);
        inv[1] = slot(3822, 2);
        inv[2] = slot(3822, 3);
        assert_eq!(hotbar_ammo_count(3818, &inv, &none, &none), 5);
        // No crystals: the initial -1 stays.
        inv[1] = crate::item::EMPTY_SLOT;
        inv[2] = crate::item::EMPTY_SLOT;
        assert_eq!(hotbar_ammo_count(3818, &inv, &none, &none), -1);

        // The ammo rows (54..57) are part of the C#'s 0..58 scan: a bow
        // (39, `useAmmo = 40`) counts an arrow stack in an ammo cell.
        let mut ammo = none;
        ammo[1] = slot(40, 77);
        assert_eq!(hotbar_ammo_count(39, &[], &none, &ammo), 77);

        // A paint tool (1071) counts the first paint item's stack (1073 Red
        // Paint, `paint > 0`); the ammo rows are swept FIRST.
        let mut inv = [crate::item::EMPTY_SLOT; crate::item::INV];
        inv[0] = slot(1073, 17);
        assert_eq!(hotbar_ammo_count(1071, &inv, &none, &none), 17);
        let mut ammo = none;
        ammo[2] = slot(1073, 42);
        assert_eq!(
            hotbar_ammo_count(1071, &inv, &none, &ammo),
            42,
            "the ammo-row paint wins the first sweep"
        );
        inv[0] = crate::item::EMPTY_SLOT;
        assert_eq!(
            hotbar_ammo_count(1543, &inv, &none, &none),
            -1,
            "no paint/coating anywhere"
        );

        // The Rubblemaker Small (5324) accepts 9 (Wood) and 3 (Dirt): the
        // first accepted slot picks the kind [CountItem(type, 0)] returns the
        // FIRST matching stack (4), not the sum of every Wood stack
        // (`Player.cs:9321-9333`: stopCountingAt = 0 returns at the first hit).
        let mut inv = [crate::item::EMPTY_SLOT; crate::item::INV];
        inv[0] = slot(9, 4); // accepted first (Wood)
        inv[1] = slot(3, 60); // accepted but later
        inv[2] = slot(9, 6); // a second Wood stack does not add
        assert_eq!(hotbar_ammo_count(5324, &inv, &none, &none), 4);
        // `FlexibleTileWand.cs:182` scans `i < 58 + 1`: slot 58 is the held
        // mouse item (`Player.cs:5125` `inventory[58] = Main.mouseItem.Clone()`),
        // so a cursor consumable with no stack in 0..57 still selects the kind;
        // CountItem sweeps only 0..58, so the total is 0. Visible on the
        // icon-less SandCastleBucket (4460): 0 prints where a miss leaves -1.
        let plain_hold = [crate::item::EMPTY_SLOT; crate::item::INV];
        let held_sand = slot(169, 2);
        assert_eq!(
            hotbar_ammo_count_with_mouse(4460, &plain_hold, &none, &none, Some(&held_sand)),
            0,
            "slot 58 selects Sand Block; CountItem(169) over 0..58 = 0"
        );
        assert_eq!(
            hotbar_ammo_count_with_mouse(4460, &plain_hold, &none, &none, None),
            -1,
            "no slot 58 and no sand => the sentinel stays"
        );
        // No accepted item: the `ShowsHoverAmmoIcon` else-arm sets 0.
        let plain = [crate::item::EMPTY_SLOT; crate::item::INV];
        assert_eq!(hotbar_ammo_count(5324, &plain, &none, &none), 0);
        // A non-consuming wand (Garden Gnome 4609) leaves the sentinel.
        assert_eq!(hotbar_ammo_count(4609, &plain, &none, &none), -1);
        // SandCastleBucket (4460) consumes 169 (Sand Block) but is
        // `.WithoutAmmoIcon()`: with sand it prints the count, without sand
        // it prints NOTHING (the sentinel stays -1).
        let mut inv = [crate::item::EMPTY_SLOT; crate::item::INV];
        inv[3] = slot(169, 33);
        assert_eq!(hotbar_ammo_count(4460, &inv, &none, &none), 33);
        assert_eq!(
            hotbar_ammo_count(4460, &plain, &none, &none),
            -1,
            "no sand + ShowsHoverAmmoIcon=false => no count"
        );
        // PortableKiln (5481) accepts 133 (Clay Block).
        let mut inv = [crate::item::EMPTY_SLOT; crate::item::INV];
        inv[4] = slot(133, 77);
        assert_eq!(hotbar_ammo_count(5481, &inv, &none, &none), 77);
    }

    /// `ItemSlot.GetDimSlotForMouseItem` (`ItemSlot.cs:1336`): the dye contexts
    /// dim to 0.5 with a non-dye mouse item; an air cursor never dims.
    #[test]
    fn the_dye_slots_dim_for_a_non_dye_mouse_item() {
        assert_eq!(dim_slot_item_fade(12, false, false), 0.5);
        assert_eq!(dim_slot_item_fade(33, false, false), 0.5);
        assert_eq!(dim_slot_item_fade(12, false, true), 1.0, "a dye does not dim");
        assert_eq!(dim_slot_item_fade(12, true, false), 1.0, "an air cursor never dims");
        assert_eq!(dim_slot_item_fade(0, false, false), 1.0, "the grid is unported-dim");
    }

    /// c23245-c23252 — `ItemSlot.cs:1322-1327, 1382-1386`: context 24 is the
    /// display doll's accessory slot (absolute slot 3..7 = `_equip[3..8]`,
    /// `TEDisplayDoll.AccSlots`): an accessory colliding with a worn doll
    /// accessory (two wings) only fits the collision slot; elsewhere it dims
    /// and never highlights. Context 38 is `AcceptedInWeaponSlot`.
    #[test]
    fn c23245_the_doll_contexts_check_the_acc_slots_and_weapon_gate() {
        let slot = |kind: u16, count: u32| ItemSlot { kind, name: "", count, prefix: 0 };
        let w = tr_core::world::World::new("t".into(), 64, 800);
        let p = crate::player::Player::spawn(&w);
        let armor = [crate::item::EMPTY_SLOT; crate::inv::ARMOR];
        // `_equip[3..8]`: slot 3 wears Demon Wings (492).
        let mut equip = [crate::item::EMPTY_SLOT; 9];
        equip[3] = slot(492, 1);
        let doll = &equip[3..8];
        // Angel Wings (493) collide with the worn wings at `_equip[3]`:
        // CanEquipAccessoryInSlot admits only slot == collisionSlot (3).
        let angel = slot(493, 1);
        assert!(doll_can_equip_accessory_in_slot(&angel, doll, 3), "the collision slot itself takes it");
        assert!(!doll_can_equip_accessory_in_slot(&angel, doll, 4), "another doll slot refuses");
        assert!(!doll_can_equip_accessory_in_slot(&angel, doll, 8), "outside AccSlots refuses");
        // A non-colliding accessory (Copper Watch 15) fits any doll slot.
        assert!(doll_can_equip_accessory_in_slot(&slot(15, 1), doll, 4));
        // An empty doll accepts any accessory.
        let empty_arr = [crate::item::EMPTY_SLOT; 5];
        let empty = &empty_arr[..];
        assert!(doll_can_equip_accessory_in_slot(&angel, empty, 6));

        // Context 24: colliding accessory dims at slot 4 (0.5) and stays
        // highlighted at slot 3; non-accessories always dim.
        assert_eq!(get_dim_item_fade_with_doll(24, 4, &angel, &p, &armor, Some(doll)), 0.5);
        assert_eq!(get_dim_item_fade_with_doll(24, 3, &angel, &p, &armor, Some(doll)), 1.0);
        assert_eq!(get_dim_item_fade_with_doll(24, 4, &slot(4, 1), &p, &armor, Some(doll)), 0.5);
        assert!(!should_highlight_slot_for_mouse_item_with_doll(24, 4, &angel, &p, &armor, Some(doll)));
        assert!(should_highlight_slot_for_mouse_item_with_doll(24, 3, &angel, &p, &armor, Some(doll)));
        // No active doll (`None`): the collision test is vacuous (accessory gate).
        assert_eq!(get_dim_item_fade_with_doll(24, 4, &angel, &p, &armor, None), 1.0);
        assert!(should_highlight_slot_for_mouse_item_with_doll(24, 4, &angel, &p, &armor, None));
        // Context 38: `TEDisplayDoll.AcceptedInWeaponSlot` (Iron Broadsword 4
        // has useStyle 1 → accepted; Dirt Block 2 has useStyle 1 too; a
        // useStyle-0, holdStyle-0 item such as 0... Iron Pickaxe has holdStyle 0
        // and useStyle 1 → accepted; Torch 8 holdStyle 1).
        assert_eq!(get_dim_item_fade_with_doll(38, 0, &slot(4, 1), &p, &armor, None), 1.0);
        assert!(should_highlight_slot_for_mouse_item_with_doll(38, 0, &slot(4, 1), &p, &armor, None));
    }

    /// The neutral state matches `CoinSlot.UpdateDrawState`'s tail
    /// (`CoinSlot.cs:324-329`): no jump, no pulse, no fade, scale 1.
    #[test]
    fn the_neutral_draw_state_matches_the_csharp_tail() {
        let n = neutral_draw_state();
        assert_eq!(n.coin_anim_frame, 0);
        assert_eq!(n.coin_y_offset, 0.0);
        assert_eq!(n.stack_text_scale, 1.0);
        assert_eq!(n.stack_text_draw_fade_overload, -1.0);
        assert_eq!(n.fade_item, 0);
        assert_eq!(n.fade_scale, 1.0);
    }

    #[test]
    fn hotbar_digit_renders_ten_as_zero() {
        assert_eq!(hotbar_digit(0), "1");
        assert_eq!(hotbar_digit(8), "9");
        assert_eq!(hotbar_digit(9), "0");
    }

    #[test]
    fn hotbar_digit_offset_moves_up_when_selected() {
        approx(hotbar_digit_offset(0.0, 0.0, false, 0.85), (5.1, 3.4));
        approx(hotbar_digit_offset(0.0, 0.0, true, 0.85), (5.1, 1.7));
    }

    #[test]
    fn closed_hotbar_digit_offset_is_eight_four() {
        // `ItemSlot.cs:2708`: context 13 digits sit at `(8, 4) * scale` and
        // never lift on the selected slot (that is the context-0 row's rule).
        approx(closed_hotbar_digit_offset(0.0, 0.0, 0.85), (6.8, 3.4));
        approx(closed_hotbar_digit_offset(100.0, 200.0, 1.0), (108.0, 204.0));
    }

    #[test]
    fn closed_hotbar_light_color_fades_with_the_scale() {
        // `Main.cs:44760`: `new Color(255, 255, 255, (int)(75f + 150f * num2))` —
        // the alpha is truncated to 187 at the 0.75 idle scale (K1-20), 225 when
        // selected.
        let idle = closed_hotbar_light_color(0.75);
        assert!((idle[3] - 187.0 / 255.0).abs() < 1e-6);
        assert_eq!(idle[0], 1.0);
        assert_eq!(closed_hotbar_light_color(1.0)[3], 225.0 / 255.0);
    }

    #[test]
    fn closed_hotbar_metrics_match_guihotbardrawinner() {
        // `Main.cs:44759-44761,44785`: y `(int)(20 + 22 * (1 - scale))`, advance
        // `(int)(52 * scale) + 4`, hover size the untruncated `52 * scale`.
        // Steady states: the selected slot at 1.0 and the rest at 0.75.
        assert_eq!(closed_hotbar_metrics(1.0), (20.0, 56.0, 52.0));
        assert_eq!(closed_hotbar_metrics(0.75), (25.0, 43.0, 39.0));
        // Mid-lerp the ints truncate: 52 * 0.8 = 41.6 -> 41.
        let (y, advance, size) = closed_hotbar_metrics(0.8);
        assert_eq!((y, advance), (24.0, 45.0));
        assert!((size - 41.6).abs() < 1e-4);
    }

    #[test]
    fn closed_hotbar_background_is_back14_when_selected_back20_on_hotbar_back_at_200_otherwise() {
        // `ItemSlot.cs:2209-2224`: `b = 200`; the Back20 arm (`slot ==
        // selectedItemState.Hotbar`) sets `b = 255`, then `flag` (selected)
        // overrides it with `Inventory_Back14` at `b = 255`.
        let mut lk = assets::Lookups::default();
        lk.ui_back = Some(rect(10));
        lk.ui_back_sel = Some(rect(14));
        lk.ui_back20 = Some(rect(20));
        let (sheet, tint) = closed_hotbar_background(&lk, 3, 3, true);
        assert_eq!(sheet.map(|s| s.x), Some(14));
        assert_eq!(tint, [1.0; 4]);
        let (sheet, tint) = closed_hotbar_background(&lk, 3, 3, false);
        assert_eq!(sheet.map(|s| s.x), Some(20));
        assert_eq!(tint, [1.0; 4]);
        let (sheet, tint) = closed_hotbar_background(&lk, 4, 3, false);
        assert_eq!(sheet.map(|s| s.x), Some(10));
        assert_eq!(tint, [200.0 / 255.0; 4]);
    }

    #[test]
    fn equip_glyph_index_map() {
        // `ItemSlot.cs:2390-2404` context 8: slot 0/1/2 -> 0/6/12.
        assert_eq!(equip_glyph_index(8, 0), 0);
        assert_eq!(equip_glyph_index(8, 1), 6);
        assert_eq!(equip_glyph_index(8, 2), 12);
        assert_eq!(equip_glyph_index(8, 3), -1);
        // `ItemSlot.cs:2408-2421` context 9: slot 10/11/12 -> 3/9/15.
        assert_eq!(equip_glyph_index(9, 10), 3);
        assert_eq!(equip_glyph_index(9, 11), 9);
        assert_eq!(equip_glyph_index(9, 12), 15);
        assert_eq!(equip_glyph_index(9, 13), -1);
        // The single-value contexts.
        assert_eq!(equip_glyph_index(10, 0), 11);
        assert_eq!(equip_glyph_index(11, 0), 2);
        assert_eq!(equip_glyph_index(12, 0), 1);
        assert_eq!(equip_glyph_index(16, 0), 4);
        assert_eq!(equip_glyph_index(17, 0), 13);
        assert_eq!(equip_glyph_index(18, 0), 7);
        assert_eq!(equip_glyph_index(19, 0), 10);
        assert_eq!(equip_glyph_index(20, 0), 17);
        assert_eq!(equip_glyph_index(33, 0), 1);
        assert_eq!(equip_glyph_index(7, 0), 18);
        // No glyph for contexts outside the table.
        assert_eq!(equip_glyph_index(0, 0), -1);
    }

    #[test]
    fn glyph_frame_is_frame_3_7_minus_two() {
        // A 168x392 sheet is 3x7 cells of 56; each frame loses 2 px on each side.
        assert_eq!(glyph_frame(168, 392, 0), Some((0, 0, 54, 54)));
        assert_eq!(glyph_frame(168, 392, 12), Some((0, 224, 54, 54)));
        assert_eq!(glyph_frame(168, 392, 17), Some((112, 280, 54, 54)));
        assert_eq!(glyph_frame(168, 392, 18), Some((0, 336, 54, 54)));
        // Out-of-range / degenerate sheets yield nothing.
        assert_eq!(glyph_frame(168, 392, -1), None);
        assert_eq!(glyph_frame(2, 392, 0), None);
    }

    #[test]
    fn crafting_contexts_use_inventory_back18() {
        // `ItemSlot.cs:2244-2247`: 42/43 start on `Inventory_Back4` then override to
        // `Inventory_Back18` (`:2248-2258`); `:2279-2284`: 41 is `Inventory_Back18`
        // outright.
        for c in [41, 42, 43] {
            assert_eq!(context_texture_index(c, 0), 7, "context {c}");
            assert_eq!(context_texture_index(c, 5), 7, "context {c} slot 5");
        }
        // `ItemSlot.cs:2244-2247`: `case 22: case 42: case 43:
        // value = TextureAssets.InventoryBack4.Value;` — only 42/43 are then
        // overridden to `Inventory_Back18` (`:2248-2258`), so context 22
        // (crafting material) stays on `Inventory_Back4` (index 2).
        assert_eq!(context_texture_index(22, 0), 2);
        assert_eq!(context_texture_index(22, 5), 2);
        // 34 rides `Inventory_Back18` (`ItemSlot.cs:2237-2240`).
        assert_eq!(context_texture_index(34, 0), 7);
    }

    #[test]
    fn crafting_contexts_pick_the_back18_sheet() {
        let mut lk = assets::Lookups::default();
        lk.ui_back = Some(rect(10));
        lk.ui_back4 = Some(rect(12));
        lk.ui_back18 = Some(rect(18));
        let pick = |c| background_for(&lk, c, 0).map(|r| r.x);
        assert_eq!(pick(41), Some(18));
        assert_eq!(pick(42), Some(18));
        assert_eq!(pick(43), Some(18));
    }

    #[test]
    fn craft_slot_tint_is_the_shifted_recolour() {
        // `ItemSlot.cs:2250-2252` / `:2280-2282`:
        // `ShiftBlueToCyanTheme((16,36,56,180) * 0.9f)` = `[10,58,74,162]`.
        assert_eq!(craft_slot_tint(), [
            10.0 / 255.0,
            58.0 / 255.0,
            74.0 / 255.0,
            162.0 / 255.0,
        ]);
    }

    // M3-CHEST-INT phase 4 — the favorited slot's draw args (DW-4.5).

    #[test]
    fn test_DW_4_5_favorited_background_gate_matches_the_csharp_arm() {
        // `ItemSlot.cs:2130-2136`: `!item.IsAir && item.favorited &&
        // ItemSlot.retainFavoriteOnMoveAt[context]`.
        let item = ItemSlot {
            kind: 9,
            name: "Wood",
            count: 3,
            prefix: 0,
        };
        let air = crate::item::EMPTY_SLOT;
        assert!(favorited_background_active(0, true, &item));
        assert!(favorited_background_active(32, true, &item));
        assert!(favorited_background_active(5, true, &item), "retain[5] = true");
        assert!(
            !favorited_background_active(0, true, &air),
            "IsAir returns before the arm"
        );
        assert!(!favorited_background_active(0, false, &item));
        assert!(
            !favorited_background_active(3, true, &item),
            "ctx 3 is not in the retain table"
        );
        assert!(
            !favorited_background_active(6, true, &item),
            "the trash slot is not retained either"
        );
        assert!(!favorited_background_active(13, true, &item));
    }

    #[test]
    fn test_DW_4_5_favorited_slot_uses_the_gold_sheet() {
        // `ItemSlot.cs:2130-2137`: the favorited arm swaps the sheet to the
        // gold `Inventory_Back10` and keeps `Main.inventoryBack` as the tint.
        let mut lk = assets::Lookups::default();
        lk.ui_back = Some(rect(0));
        lk.ui_back_hotbar = Some(rect(9));
        lk.ui_back10 = Some(rect(10));
        let favorited = ItemSlot {
            kind: 9,
            name: "Wood",
            count: 3,
            prefix: 0,
        };
        let pick = |c, f| {
            if favorited_background_active(c, f, &favorited) {
                favorited_background_for(&lk, c)
            } else {
                background_for(&lk, c, 0)
            }
        };
        assert_eq!(pick(0, true).map(|r| r.x), Some(10), "gold, not the hotbar row");
        assert_eq!(pick(1, true).map(|r| r.x), Some(10));
        assert_eq!(pick(5, true).map(|r| r.x), Some(10));
        assert_eq!(pick(0, false).map(|r| r.x), Some(9), "unfavorited hotbar row");
    }

    /// W4-g79 - `DrawItem_GetColorAndScale`'s clamp (`ItemSlot.cs:2972-2987`):
    /// the longest side over `sizeLimit` scales by `sizeLimit / longest`,
    /// under it stays 1. The slot draws pass 32 (`ItemSlot.cs:2506`), the
    /// cursor icon pass 9999 (`Main.cs:46257` - effectively no clamp).
    #[test]
    fn w4_g79_the_icon_size_limit_clamps_only_the_longer_side() {
        // A 40x24 icon at the 32 limit: 32/40 = 0.8 (the width is longest).
        assert!((icon_size_limit_scale(40.0, 24.0, 32.0) - 0.8).abs() < 1e-6);
        // A 24x40 icon: 32/40 = 0.8 (the height is longest).
        assert!((icon_size_limit_scale(24.0, 40.0, 32.0) - 0.8).abs() < 1e-6);
        // A 24x24 icon stays 1.
        assert_eq!(icon_size_limit_scale(24.0, 24.0, 32.0), 1.0);
        // The 9999 cursor limit never clamps a real icon.
        assert_eq!(icon_size_limit_scale(40.0, 40.0, 9999.0), 1.0);
    }

    // W4-g35 - the item-slot glow overlay (`ItemSlot.cs:2898-2940`).

    #[test]
    fn w4_g35_the_glow_gate_excludes_the_three_slash_items() {
        // `:2898`: `item.glowMask != -1 && type != 3779 && type != 46 &&
        // type != 5462`. All three carry a non-stock glowMask in the table
        // (3779/218, 46/328, 5462/355) — the gate, not the data, excludes them.
        assert!(!item_glow_active(3779));
        assert!(!item_glow_active(46));
        assert!(!item_glow_active(5462));
        // A non-stock row draws; the stock -1 stays dark.
        assert!(item_glow_active(2757)); // Vortex Helmet, glow 26
        assert!(item_glow_active(5146)); // the rainbow bobber, glow 324
        assert!(!item_glow_active(1)); // Iron Pickaxe, stock -1
        assert!(!item_glow_active(0)); // air
    }

    #[test]
    fn w4_g35_the_phase_colour_ramp_matches_get_phase_color_direct() {
        // `Item.cs:41302-41359` — the nine `Color(num, num2, num3)` rows:
        // FNA `Math.Round(Clamp(v,0,1)*255)` banker's rounding (0.1→26,
        // 0.5→128, 0.9→230), the 1.2/1.05 channels clamping to 255.
        assert_eq!(PHASE_COLORS[0], [26, 128, 255, 255]);
        assert_eq!(PHASE_COLORS[3], [204, 26, 255, 255]);
        assert_eq!(PHASE_COLORS[6], [230, 128, 0, 255]);
        assert_eq!(PHASE_COLORS[7], [255, 26, 102, 255]);
        assert_eq!(PHASE_COLORS[8], PHASE_COLORS[0], "the 1059 repeat");
        // `MultiLerp(0)` = the first colour; `MultiLerp(1)` = the last.
        assert_eq!(phase_multi_lerp(0.0), PHASE_COLORS[0]);
        assert_eq!(phase_multi_lerp(1.0), PHASE_COLORS[8]);
        // FNA `Color.Lerp` clamps `amount` to 0..1 (A08-0384 / `Utils.cs:302`):
        // the segment walk stops at index 7 and 1.25 / negative saturate at the
        // last / first colour instead of extrapolating and wrapping.
        assert_eq!(
            phase_multi_lerp(1.25),
            PHASE_COLORS[8],
            "past the last pair saturates at the end colour"
        );
        assert_eq!(
            phase_multi_lerp(-0.5),
            PHASE_COLORS[0],
            "negative percent clamps to the first colour"
        );
        // `GetPhaseColor`: the fixed-colour arms return `_phaseColors[0..7]`
        // (`Item.cs:41262-41285`), the 1101/1102 pair reads the ramp and
        // `drawColor: true` forces A = 127 (`:41290-41294`).
        assert_eq!(phase_color(1059, 0, false), PHASE_COLORS[0]);
        assert_eq!(phase_color(1070, 0, false), PHASE_COLORS[5]);
        assert_eq!(phase_color(1076, 0, false), PHASE_COLORS[7]);
        assert_eq!(phase_color(1101, 0, false), PHASE_COLORS[0]);
        assert_eq!(phase_color(1102, 0, true)[3], 127);
        assert_eq!(phase_color(1, 0, false), [255, 255, 255, 255]);
    }

    /// A08-0384 — FNA `Color.Lerp` clamps `amount` to `[0, 1]` (`Utils.cs:302`),
    /// so `Utils.MultiLerp` saturates outside `[0, 1]` instead of extrapolating.
    #[test]
    fn a08_0384_phase_multi_lerp_clamps_amount_like_color_lerp() {
        assert_eq!(phase_multi_lerp(1.25), PHASE_COLORS[8]);
        assert_eq!(phase_multi_lerp(2.0), PHASE_COLORS[8]);
        assert_eq!(phase_multi_lerp(-0.25), PHASE_COLORS[0]);
        assert_eq!(phase_multi_lerp(0.5), PHASE_COLORS[4]);
    }

    #[test]
    fn w4_g35_the_glow_tints_match_the_itemslot_switch() {
        let pulse = crate::ui::UiPulse {
            misc_counter: 0,
            disco: [10, 20, 30],
            global_time: 0.0,
            ..Default::default()
        };
        // `:2909`: the rainbow bobber reads Main.DiscoR/G/B, A 255.
        assert_eq!(item_glow_tint(5146, 0, pulse), [10, 20, 30, 255]);
        // `:2912`: the dead 5462 arm (the gate excludes it) — verbatim.
        assert_eq!(item_glow_tint(5462, 0, pulse), [255, 140, 0, 5]);
        // `:2922-2924` (case 3858): `(255,255,255,63) * 0.75` truncates per byte.
        assert_eq!(item_glow_tint(3858, 0, pulse), [191, 191, 191, 47]);
        // `:2916-2918`: miscCounter 0 → WrappedLerp(0.5, 1, 0) = 0.5 → the
        // White→(180,85,30) midpoint, A = item.alpha (stock 0).
        assert_eq!(item_glow_tint(5669, 0, pulse), [217, 170, 142, 0]);
        // miscCounter 50 → percent 0.5 → WrappedLerp folds to 1 → the end.
        let p50 = crate::ui::UiPulse { misc_counter: 50, ..pulse };
        assert_eq!(item_glow_tint(5669, 0, p50), [180, 85, 30, 0]);
        // The default arm keeps White (`:2901`).
        assert_eq!(item_glow_tint(2757, 0, pulse), [255, 255, 255, 255]);
        // `:2906`: the phase pair reads the item's shoot through the ramp.
        assert_eq!(item_glow_tint(5670, 1101, pulse), PHASE_COLORS[0]);
    }

    #[test]
    fn w4_g35_the_trusty_pal_glow_ramp_matches_the_source() {
        // `ItemSlot.cs:2965-2970`: t = 0 → num = WrappedLerp(0,1,0) = 0,
        // num2 = Remap(0, 0.2, 1, 0, 1) clamps to 0 → the whole colour is 0.
        assert_eq!(trusty_pal_glow_color(0.0), [0, 0, 0, 0]);
        // t = 1.5 → (1.5/3) % 1 = 0.5 → WrappedLerp folds to 1 → num = 1,
        // num2 = 1 → `hslToRgb(0.11, 1, 0.5)` is a Color, then `* 0.5f`
        // per byte (A 127 → 63) and `* num2` (1, unchanged) — two sequential
        // truncating multiplies, not one folded scale.
        let c = trusty_pal_glow_color(1.5);
        assert_eq!(c[3], 63);
        let rgb = tr_core::tile_light::hsl_to_rgb(0.11, 1.0, 0.5);
        let byte = |x: f32| (x * 255.0) as i32 as u8;
        let half = |x: f32| (byte(x) as f32 * 0.5) as i32 as u8;
        assert_eq!(c[0], half(rgb[0]));
        assert_eq!(c[1], half(rgb[1]));
        assert_eq!(c[2], half(rgb[2]));
        // The hue stays in the 0.04..0.11 band (the % 1 never wraps there).
        let mid = trusty_pal_glow_color(0.75); // num = 0.5, num2 = 0.375
        assert!(mid[0] > 0 && mid[3] > 0, "the ramp is live mid-cycle");
    }

    #[test]
    fn w4_g35_the_monk_staff_rect_is_the_three_row_strip() {
        // `ItemSlot.cs:2921-2925` (case 3858): `(255,255,255,63) * 0.75`,
        // `Glow_233.Frame(1, 3, 0, miscCounter % 15 / 5)`, `Height -= 2`.
        // The row pick cycles 0/1/2 every 5 ticks; each cell loses 2 px.
        for (c, want_row) in [(0, 0), (4, 0), (5, 1), (10, 2), (14, 2), (15, 0)] {
            let (sx, sy, sw, sh) = monk_staff_glow_cell(30, 90, c);
            assert_eq!((sx, sy), (0, want_row * 30), "miscCounter {c}");
            assert_eq!((sw, sh), (30, 28), "Height -= 2 (miscCounter {c})");
        }
        // The strip's tint is the byte-truncated `(255,255,255,63) * 0.75`.
        let pulse = crate::ui::UiPulse { misc_counter: 0, ..Default::default() };
        assert_eq!(item_glow_tint(3858, 0, pulse), [191, 191, 191, 47]);
    }

    /// W4-g56 - `ItemSlot.cs:2133-2136`: the context-32 favorite swaps to
    /// `Inventory_Back19` (the vault's purple frame), not the gold one; the
    /// unpacked sheet falls back to the gold frame.
    #[test]
    fn w4_g56_the_vault_favorite_uses_inventory_back19() {
        let mut lk = assets::Lookups::default();
        lk.ui_back10 = Some(rect(10));
        assert_eq!(
            favorited_background_for(&lk, 32).map(|r| r.x),
            Some(10),
            "the unpacked _19 falls back to the gold frame"
        );
        lk.ui_back19 = Some(rect(19));
        assert_eq!(favorited_background_for(&lk, 32).map(|r| r.x), Some(19));
        assert_eq!(
            favorited_background_for(&lk, 0).map(|r| r.x),
            Some(10),
            "the grid keeps the gold frame"
        );
        // `ItemSlot.cs:2198-2201`: contexts 4 AND 32 draw Inventory_Back2.
        lk.ui_back2 = Some(rect(2));
        assert_eq!(background_for(&lk, 4, 0).map(|r| r.x), Some(2));
        assert_eq!(background_for(&lk, 32, 7).map(|r| r.x), Some(2));
    }

    /// K1-7 — the shared-loadout ghost suppresses the empty-slot glyph.
    #[test]
    fn k1_7_the_shared_ghost_suppresses_the_equip_glyph() {
        let air = crate::item::EMPTY_SLOT;
        let live = ItemSlot { kind: 9, name: "", count: 1, prefix: 0 };
        assert!(draws_equip_glyph(&air, false), "an air slot shows the glyph");
        assert!(!draws_equip_glyph(&air, true), "the ghost suppresses it (:2480)");
        assert!(!draws_equip_glyph(&live, false), "a live item never shows it");
    }

    /// K1-14 — only an EMPTY context-6 trash slot draws the bin glyph.
    #[test]
    fn k1_14_only_an_empty_trash_slot_shows_the_bin() {
        assert!(shows_empty_trash_icon(6, false));
        assert!(!shows_empty_trash_icon(6, true), "a held item covers it");
        assert!(!shows_empty_trash_icon(0, false), "the grid has no bin");
    }

    /// K1-22 / c23266 — the chest glow (`ItemSlot.cs:2299-2308`) pre-scales BOTH
    /// endpoints by `Main.invAlpha / 255` (byte-truncating `Color * float`)
    /// BEFORE the byte-space `Color.Lerp`, the same order as the grid arm —
    /// no post-multiply of the already-lerped tint.
    #[test]
    fn k1_22_the_glow_scales_by_the_live_inv_alpha() {
        // num8 = 204/255: vault base (130,62,102,255)*0.8 = (104,49,81,204),
        // hsl(0,1,0.5)*0.8 = (204,0,0,204); Lerp 0.5 -> (154,24,40,204).
        let scaled =
            super::super::glow::chest_glow_tint_scaled(4, 300, 0.0, 204.0 / 255.0)
                .expect("the vault glows");
        assert_eq!(
            scaled,
            [154.0 / 255.0, 24.0 / 255.0, 40.0 / 255.0, 204.0 / 255.0]
        );
        // A static white caller (`invAlpha = 255`) leaves the endpoints unscaled.
        let full = super::super::glow::chest_glow_tint_scaled(4, 300, 0.0, 1.0)
            .expect("the vault glows");
        assert_eq!(
            full,
            [192.0 / 255.0, 31.0 / 255.0, 51.0 / 255.0, 1.0]
        );
    }

    /// c23267 — `ItemSlot.cs:2350-2351`: the blocked-slot pulse applies TWO XNA
    /// `Color * float` byte truncations (`pulseEffect.color * cosFactor`, then
    /// `*= 1 - t^4`), not one folded float product.
    #[test]
    fn c23267_the_blocked_pulse_tint_truncates_after_each_color_scale() {
        let color = [250.0 / 255.0, 40.0 / 255.0, 40.0 / 255.0, 1.0];
        // t = 0.25: factor = 0.5 + 0.2*(0 - cos(1.25π)) = 0.6414; trunc(250*f) = 160,
        // trunc(40*f) = 25, trunc(255*f) = 163; then *(1 - t^4) = *0.99609:
        // 159, 24, 24, 162.
        assert_eq!(
            blocked_pulse_tint(color, 0.25),
            [159.0 / 255.0, 24.0 / 255.0, 24.0 / 255.0, 162.0 / 255.0]
        );
        // t = 1: the `1 - t^4` factor zeroes every channel.
        assert_eq!(blocked_pulse_tint(color, 1.0), [0.0; 4]);
    }

    /// c23264 / c23265 — `ItemSlot.cs:2141-2143`: the new-and-shiny background
    /// tint scales ONLY RGB by `n = mouseTextColor/255*0.2 + 0.8` (through
    /// `MultiplyRGBA((n,n,n))`: the 3-arg `Color` has A = 255), so the alpha
    /// stays `pulse.inventory_back[3]` (never reduced by `n`).
    #[test]
    fn c23264_new_and_shiny_scales_rgb_only_and_keeps_alpha() {
        let ib = [220.0 / 255.0; 4];
        // mouseTextColor 0: n = 0.8, s = trunc(204) = 204,
        // (220 * 204) / 255 = 176; alpha stays 220.
        assert_eq!(
            new_and_shiny_scale(ib, 0),
            [176.0 / 255.0, 176.0 / 255.0, 176.0 / 255.0, 220.0 / 255.0]
        );
        // mouseTextColor 255: n = 1.0, s = 255 -> unchanged (alpha 220).
        assert_eq!(new_and_shiny_scale(ib, 255), ib);
    }

    /// A08-0386 — `ItemSlot.cs:2143`: FNA `new Color(float, float, float)`
    /// rounds ties-to-even (`Math.Round`), so `s = Round(n * 255)` not trunc.
    #[test]
    fn a08_0386_new_and_shiny_color_scale_rounds_like_fna() {
        let ib = [220.0 / 255.0; 4];
        // mouseTextColor 193: n = 193/255*0.2+0.8 = 0.95137256, *255 = 242.6
        // -> s = 243 (truncation gave 242); (220*243)/255 = 209.647 -> 209.
        assert_eq!(
            new_and_shiny_scale(ib, 193),
            crate::ui::color::tint([209, 209, 209, 220])
        );
        // 194: *255 = 242.8 -> 243; 191: *255 = 242.2 -> 242.
        assert_eq!(
            new_and_shiny_scale(ib, 194),
            crate::ui::color::tint([209, 209, 209, 220])
        );
        assert_eq!(
            new_and_shiny_scale(ib, 191),
            crate::ui::color::tint([208, 208, 208, 220])
        );
    }

    /// A08-0387 — `ItemSlot.cs:2710-2726`: the Cd rings call
    /// `item.GetAlpha(color)` with the live `Main.gFade` / `Main.DiscoR/G/B`
    /// from `UiPulse`, not the 0 / `[0; 3]` placeholders.
    #[test]
    fn a08_0387_cd_ring_base_reads_pulse_g_fade_and_disco() {
        let pulse = crate::ui::UiPulse {
            g_fade: 120,
            disco: [10, 20, 30],
            ..Default::default()
        };
        // 1446 (ghost tool arm): RGB = new colour, A = Main.gFade.
        assert_eq!(
            cd_ring_base_tint(1446, 0, pulse, [255, 255, 255, 255]),
            [1.0, 1.0, 1.0, 120.0 / 255.0]
        );
        // 5128 (shimmer bait): per-channel max with Disco RGB, A floor 200.
        assert_eq!(
            cd_ring_base_tint(5128, 0, pulse, [5, 255, 5, 100]),
            [
                10.0 / 255.0,
                255.0 / 255.0,
                30.0 / 255.0,
                200.0 / 255.0,
            ]
        );
    }

    /// A08-0388 — `ItemSlot.cs:2564-2603`: the `Extra[308]` shared-loadout
    /// marker rows (6168/6169/6193/6194) and geometry (`position +
    /// (39,40)*scale`, FULL-row origin, drawn height `fh - 1`).
    #[test]
    fn a08_0388_extra_308_marker_rows_and_geometry() {
        assert_eq!(extra_308_marker_row(6168), Some(0));
        assert_eq!(extra_308_marker_row(6169), Some(1));
        assert_eq!(extra_308_marker_row(6193), Some(2));
        assert_eq!(extra_308_marker_row(6194), Some(3));
        assert_eq!(extra_308_marker_row(1), None);
        assert_eq!(extra_308_marker_row(6167), None);
        // 32x32 row at scale 0.5, slot origin (100, 50):
        // anchor = (100 + 19.5, 50 + 20) = (119.5, 70); origin = full-row
        // centre (8, 8); size = (32 * 0.5, (32 - 1) * 0.5) = (16, 15.5).
        let (tl, size) = extra_308_marker_geometry(100.0, 50.0, 0.5, 32.0, 32.0);
        approx((tl[0], tl[1]), (111.5, 62.0));
        approx((size[0], size[1]), (16.0, 15.5));
    }

    /// `ItemSlot.DrawItemIcon`'s second pass (`ItemSlot.cs:2889`): the
    /// `(255, 255, 255, 0)` `SetDefaults` rows are NOT `Color.Transparent`
    /// `(0, 0, 0, 0)` (`Item.cs:41195`), so they draw the alpha-0 env-light
    /// copy through `Item.GetColor` (`Item.cs:41535-41574`); an unset colour
    /// (and the still-cross-file player-colour rows) stays transparent.
    #[test]
    fn k1_item_color_second_pass_includes_the_alpha_zero_rows() {
        let stock = crate::ui::PlayerColors::default();
        assert_eq!(item_color(22, stock), [160, 145, 130, 110]);
        assert_eq!(item_color(23, stock), [0, 80, 255, 100]);
        assert_eq!(item_color(65, stock), [150, 150, 150, 0]);
        assert_eq!(item_color(319, stock), [123, 167, 163, 255]);
        for kind in [282, 286, 823, 3002, 3112, 4776] {
            assert_eq!(item_color(kind, stock), [255, 255, 255, 0], "kind {kind}");
            assert_ne!(item_color(kind, stock), [0, 0, 0, 0], "not Color.Transparent");
            assert_eq!(
                crate::render::te_furniture::item_get_color(
                    item_color(kind, stock),
                    [200, 150, 100, 255]
                ),
                [200, 150, 100, 0],
                "GetColor keeps the env-light RGB at alpha 0"
            );
        }
        assert_eq!(item_color(1, stock), [0, 0, 0, 0], "plain item: Transparent");
        // `Item.cs:4008/4014/4020` (269 shirt, 270 pants, 271 hair),
        // `:34619` (5104-5106 hair), `:34843`/`:35638` (5136/5305 skin): the
        // local player's live colours ride `UiPulse::player_colors`.
        let pc = crate::ui::PlayerColors {
            hair: [1, 2, 3, 255],
            skin: [4, 5, 6, 255],
            shirt: [7, 8, 9, 255],
            pants: [10, 11, 12, 255],
        };
        assert_eq!(item_color(269, pc), [7, 8, 9, 255]);
        assert_eq!(item_color(270, pc), [10, 11, 12, 255]);
        assert_eq!(item_color(271, pc), [1, 2, 3, 255]);
        for kind in [5104, 5105, 5106] {
            assert_eq!(item_color(kind, pc), [1, 2, 3, 255], "kind {kind}");
        }
        assert_eq!(item_color(5136, pc), [4, 5, 6, 255]);
        assert_eq!(item_color(5305, pc), [4, 5, 6, 255]);
        // Stock defaults (`Player.cs:2538-2548`) keep the second pass live.
        assert_eq!(item_color(269, stock), [175, 165, 140, 255]);
        assert_eq!(item_color(5136, stock), [255, 125, 90, 255]);
    }

    /// c2591/c23218 — `Main.DoUpdate_AnimateItemIcons` (`Main.cs:17004-17014`):
    /// `Main.itemAnimations[*].Frame` advances once per game update from load,
    /// independent of `Player.miscCounter` (which resets at 300,
    /// `Player.cs:29538-29544`) and of the 3600 s-wrapped
    /// `Main.GlobalTimeWrappedHourly`; the pulse carries the monotonic update
    /// tick in `item_anim_ticks` ([`item_animation_tick`]).
    #[test]
    fn c2591_the_item_animation_clock_is_monotonic_not_wrapped() {
        let at = |global_time: f32, misc_counter: u32| crate::ui::UiPulse {
            global_time,
            misc_counter,
            ..Default::default()
        };
        // Only the monotonic tick field moves the animation; neither the
        // wrapped global clock nor the 300-reset miscCounter drives it.
        assert_eq!(item_anim_tick(at(0.0, 0)), 0);
        assert_eq!(item_anim_tick(at(1.0, 0)), 0);
        assert_eq!(item_anim_tick(at(3600.0, 7)), 0);
        let pulse = crate::ui::UiPulse {
            global_time: 3600.0,
            misc_counter: 1,
            item_anim_ticks: 66,
            ..Default::default()
        };
        assert_eq!(item_anim_tick(pulse), 66);
        // The monotonic tick advances once per game update.
        let mut rng = tr_core::UnifiedRandom::new(7);
        let before = item_animation_tick();
        update_item_animations(&mut rng);
        assert!(item_animation_tick() != before, "one increment per update");
        // 3580 `DrawAnimationVertical(6, 4)` (`Main.cs:3855`): 6 ticks/row;
        // at tick 300 (the old %300 reset point) row (300/6)%4 = 2.
        assert_eq!(item_anim_frame(3580, 300), Some(2));
        assert_eq!(item_anim_frame(3580, 0), Some(0));
        assert_eq!(item_anim_frame(3580, 5), Some(0));
        assert_eq!(item_anim_frame(3580, 6), Some(1));
        assert_eq!(item_anim_frame(3580, 18), Some(3));
        assert_eq!(item_anim_frame(3580, 24), Some(0));
        // 75 is the ping-pong `(5, 8)` (`Main.cs:3856-3859`): 14-frame live
        // period, folded past FrameCount (0..7, 6..1).
        assert_eq!(item_anim_frame(75, 35), Some(7));
        assert_eq!(item_anim_frame(75, 40), Some(6));
        assert_eq!(item_anim_frame(75, 70), Some(0));
        // 3600 s wrap witness: tick 216000 is not a multiple of the 70-tick
        // period (216000 % 70 = 50), so C# keeps frame 4 (folded from 10)
        // while a 3600 s-wrapped clock would jump to frame 0.
        assert_eq!(item_anim_frame(75, 215_999), Some(5));
        assert_eq!(item_anim_frame(75, 216_000), Some(4));
    }

    /// c2594 — `ItemSlot.cs:2862-2871`: the 5644 scrying orb forces
    /// `frameCounterOverride = 0` outside context 31; context 31 (`UIItemIcon`,
    /// `UIItemIcon.cs:24`) reads the live `DrawAnimationScryingOrb` frame
    /// ([`update_item_animations`]), and the ordinary `DrawAnimationVertical`
    /// set is live in every context.
    #[test]
    fn c2594_the_5644_context_31_frame_rule_and_live_pulse() {
        assert_eq!(item_anim_frame_ctx(5644, 63, 13), Some(0), "override 0");
        assert_eq!(
            item_anim_frame_ctx(5644, 63, 31),
            Some(scrying_orb_frame()),
            "live DrawAnimationScryingOrb frame"
        );
        assert_eq!(item_anim_frame_ctx(3580, 6, 31), Some(1));
        assert_eq!(item_anim_frame_ctx(3580, 6, 13), Some(1));
        // The live pulse (`UIItemIcon`'s seam, `draw_item_icon_32_pulse`)
        // drives the context-31 frame off the monotonic item-animation tick.
        let pulse = crate::ui::UiPulse {
            global_time: 3600.0,
            item_anim_ticks: 66,
            ess_scale: 1.25,
            disco: [10, 20, 30],
            ..Default::default()
        };
        assert_eq!(item_anim_tick(pulse), 66);
        assert_eq!(item_anim_frame_ctx(3580, item_anim_tick(pulse), 31), Some(3));
    }

    /// c23219 — `DrawAnimationScryingOrb` (`DrawAnimationScryingOrb.cs:21-66`):
    /// `TicksPerFrame = 7`, `FrameCount = 9`; the first state flip fires on the
    /// 7th `Update`, `Moving` walks `Frame += _dir` with wraparound
    /// (`>= 9` → 1, `<= 0` → 8), `FrozenCenter` draws frame 0, and only the
    /// state transitions draw `Main.rand` (`Next(3,9)`, `Next(4)`, `Next(4)`,
    /// `Next(7,10)`).
    #[test]
    fn c23219_the_scrying_orb_state_machine_walks_frames() {
        let mut rng = tr_core::UnifiedRandom::new(12345);
        let mut orb = ScryingOrbAnim {
            state: 0,
            next_state_counter: 0,
            dir: 1,
            frame: 0,
            frame_counter: 0,
        };
        for _ in 0..6 {
            orb.update(&mut rng);
        }
        assert_eq!(orb.frame_counter, 6, "6 ticks < TicksPerFrame 7");
        assert_eq!(orb.state, 0);
        // 7th tick: FrameCounter resets, --_nextStateCounter (-1) <= 0, the
        // Moving arm draws Next(4) + Next(7, 10).
        orb.update(&mut rng);
        assert_eq!(orb.frame_counter, 0);
        assert!(orb.state == 1 || orb.state == 2, "Frozen arms");
        assert!((7..10).contains(&orb.next_state_counter));
        let mut seen_nonzero = false;
        for _ in 0..4000 {
            orb.update(&mut rng);
            if orb.state == 2 {
                assert_eq!(orb.frame_y(), 0, "FrozenCenter draws frame 0");
            }
            assert!(orb.frame_y() < 9, "0..FrameCount");
            if orb.frame_y() > 0 {
                seen_nonzero = true;
            }
        }
        assert!(seen_nonzero, "the orb walks frames 1..8 while Moving");
    }

    /// c2592 — `ItemSlot.cs:2955-2961`: the third `DrawItemIcon` tail —
    /// 5667/6174 in context 13 while the local player owns projectile 1098 or
    /// 1123 draws the `Utils.DrawNotificationIcon` bubble.
    #[test]
    fn c2592_the_5667_6174_context_13_notification_tail() {
        assert!(item_notify_icon_active(5667, 13, true));
        assert!(item_notify_icon_active(6174, 13, true));
        assert!(!item_notify_icon_active(5667, 13, false), "no owned projectile");
        assert!(!item_notify_icon_active(5667, 0, true), "other context");
        assert!(!item_notify_icon_active(9, 13, true), "other item");
        // `Utils.DrawNotificationIcon` (`Utils.cs:445-465`) with
        // `rotationMultiplier = 0f`: center + (14,-8)*scale, origin
        // `(w/2, h-4)` scaled, `scaleMultiplier = scale`, rotation 0; alpha =
        // byte Lerp(255, 127, sin(2π·(t % 1))·0.5 + 0.5).
        let center = (100.0, 50.0);
        let sheet = (20.0, 20.0);
        let (pos, size, tint) = item_notify_icon_draw(center, sheet, 0.75, 0.0);
        approx((pos[0], pos[1]), (103.0, 32.0));
        approx((size[0], size[1]), (15.0, 15.0));
        approx((tint[0], tint[1]), (1.0, 1.0));
        assert!((tint[3] - 191.0 / 255.0).abs() < 1e-6, "{tint:?}");
        let (_, _, tint) = item_notify_icon_draw(center, sheet, 1.0, 0.25);
        assert!((tint[3] - 127.0 / 255.0).abs() < 1e-6, "{tint:?}");
        let (_, _, tint) = item_notify_icon_draw(center, sheet, 1.0, 0.75);
        assert!((tint[3] - 1.0).abs() < 1e-6, "{tint:?}");
    }

    /// c2597 — `ItemSlot.cs:2360-2382`: Back3/Back12 fixed RGB, Back13 the
    /// RAW `LoadoutSlotColors[loadout][col]` (`TryGetSlotColor`) RGB with
    /// `color2.A`, then `color4 *= 2f`.
    #[test]
    fn c2597_the_back13_highlight_uses_the_raw_loadout_palette() {
        let mut lk = assets::Lookups::default();
        lk.ui_back3 = Some(rect(15));
        lk.ui_back8 = Some(rect(17));
        lk.ui_back12 = Some(rect(16));
        lk.ui_inv_bg13 = Some(rect(14));
        lk.ui_back = Some(rect(10));
        let bg = [0.5, 0.25, 0.75, 0.8];
        let close = |a: [f32; 4], b: [f32; 4]| {
            a.iter().zip(b.iter()).all(|(x, y)| (x - y).abs() < 1e-6)
        };
        // Back3 (contexts 16-20): (50,106,46) doubled = (100,212,92).
        assert!(close(
            highlight_frame_tint(lk.ui_back3, &lk, bg, None),
            [100.0 / 255.0, 212.0 / 255.0, 92.0 / 255.0, 1.0]
        ));
        // Back8 (contexts 23/24/26/38/39, A08-0385): (46,106,98) doubled =
        // (92,212,196), not the bg_tint fallback.
        assert!(close(
            highlight_frame_tint(lk.ui_back8, &lk, bg, None),
            [92.0 / 255.0, 212.0 / 255.0, 196.0 / 255.0, 1.0]
        ));
        // Back12 (context 33): (45,85,105) doubled = (90,170,210).
        assert!(close(
            highlight_frame_tint(lk.ui_back12, &lk, bg, None),
            [90.0 / 255.0, 170.0 / 255.0, 210.0 / 255.0, 1.0]
        ));
        // Back13 (contexts 8-12): raw loadout 1 armour palette (35,106,126)
        // doubled = (70,212,252), NOT the bg_tint fallback.
        assert!(close(
            highlight_frame_tint(lk.ui_inv_bg13, &lk, bg, Some([35, 106, 126])),
            [70.0 / 255.0, 212.0 / 255.0, 252.0 / 255.0, 1.0]
        ));
        // `TryGetSlotColor` false (None / invalid loadout or context) leaves
        // `color4` at C#'s `default` `(0,0,0)`, then `color4.A = color2.A`
        // and `*= 2f`: RGB stays 0, A = 0.8*2 clamped to 1. Never bg_tint.
        assert!(close(
            highlight_frame_tint(lk.ui_inv_bg13, &lk, bg, None),
            [0.0, 0.0, 0.0, 1.0]
        ));
        // Any other sheet keeps color2 doubled.
        assert!(close(
            highlight_frame_tint(lk.ui_back, &lk, bg, None),
            [1.0, 0.5, 1.0, 1.0]
        ));
    }

    /// c23210 — `Texture2D.Frame` (`Utils.cs:1383-1385`) truncates the row
    /// height with INTEGER division; `Height -= trim` loses the trim off the
    /// bottom without re-deriving the UV row pitch.
    #[test]
    fn c23210_frame_rect_uses_integer_row_height() {
        let uv = [0.0, 0.0, 1.0, 1.0];
        // 17 px / 3 rows = 5 px (not 5.667); food row 1 starts at 5 px.
        let (r_uv, w, h) = frame_rect(uv, 16.0, 17.0, 3, 1, 0);
        assert_eq!((w, h), (16.0, 5.0));
        approx((r_uv[1], r_uv[3]), (5.0 / 17.0, 10.0 / 17.0));
        // Animated vertical row: 16 / 4 = 4, Height -= 2 -> 2 px tall.
        let (r_uv, _, h) = frame_rect(uv, 16.0, 16.0, 4, 2, 2);
        assert_eq!(h, 2.0);
        approx((r_uv[1], r_uv[3]), (8.0 / 16.0, 10.0 / 16.0));
    }

    /// A08-0312 — `ItemSlot.DrawItemIcon` (`ItemSlot.cs:2860`): the port's
    /// `Item_<id>` fallback indexes the TILE list by the item's `createTile`
    /// (`registry::get(kind).tile`), not by the item id.
    #[test]
    fn a08_0312_item_source_rect_falls_back_to_the_items_tile() {
        let mut lk = assets::Lookups::default();
        lk.tiles = vec![None; 64];
        let kind = 9u16; // Wood
        let tile = crate::registry::get(kind)
            .and_then(|d| d.tile)
            .expect("Wood places tile 30");
        assert_ne!(tile, kind, "the regression case: item id != tile id");
        let uv = [0.25, 0.5, 0.25 + 16.0 / 1024.0, 0.5 + 16.0 / 1024.0];
        lk.tiles[tile as usize] = Some(assets::TypeTex {
            sheet: "Tiles_30".into(),
            plain_uv: uv,
            plain_opaque: true,
            cols: 1,
            rows: 1,
            frames: Vec::new(),
        });
        let (got, w, h) = item_source_rect(&lk, kind, 0, -1).expect("tile fallback");
        assert_eq!(got, uv);
        assert_eq!((w, h), (16.0, 16.0));
        // The old `plain_tex(kind)` lookup read tiles[9] (None) and drew nothing.
        assert!(lk.tiles[kind as usize].is_none());
    }
}
