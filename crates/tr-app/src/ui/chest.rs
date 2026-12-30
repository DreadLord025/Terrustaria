//! The chest panel: the draw half of `Terraria/UI/ChestUI.cs` (1.4.5.8) — the
//! name line, the rename text buttons and the 10×4 slot window over the open
//! world chest. There is no panel background texture: the panel is text and
//! `Inventory_Back*` slot frames drawn over the inventory area (the research
//! doc §3; grep: no `Chest_Container` asset exists).
//!
//! State shape: the C# panel reads `Main.*`/`Chest` statics; the port threads
//! them through [`PanelState`], built once per frame at the `draw_hud` call
//! site (`app/frame.rs`). The click dispatch inside `ChestUI.DrawButton`
//! (`:277-303`) is `app/clicks.rs`'s — the rename pair (5/6) landed with
//! phase 5, the M3-STORE-2 transfers (0-3) with M3-CHEST-INT, and Sort (4)
//! with S1-H-8. The per-slot
//! `ItemSlot.Handle` hover dispatch (`:381`) is phase 4. The inline-edit
//! caret arm of `DrawName` (`:160-179`) is phase 5's rename flow.
//!
//! Out of this phase: the bank contexts (4/32, M3-STORE-1), the quick-stack
//! glow (`ItemSlot.PrepareForChest`, `ItemSlot.cs:439-464` — a glow-array
//! resize the port's glow system does not carry), tooltips (M7-UI-6).

use glam::Vec2;
use tr_render::SpriteRenderer;

use super::{slot, text};
use crate::assets;
use crate::audio;
#[cfg(test)]
use crate::chest::DEFAULT_MAX_ITEMS;
use crate::item::{EMPTY_SLOT, ItemSlot};

/// `ChestUI.ButtonID.Count` (`ChestUI.cs:36`): LootAll 0, DepositAll 1,
/// QuickStack 2, Restock 3, Sort 4, RenameChest 5, RenameChestCancel 6.
pub(crate) const BUTTON_COUNT: usize = 7;
/// `ChestUI.ButtonID.Sort` (`ChestUI.cs:30`) — the button id the chest Sort
/// row dispatches to `ItemSorting.SortChest` (`ChestUI.cs:299-301`).
pub(crate) const BUTTON_SORT: usize = 4;
/// `ChestUI.ButtonID.RenameChest` (`ChestUI.cs:32`).
pub(crate) const BUTTON_RENAME: usize = 5;
/// `ChestUI.ButtonID.RenameChestCancel` (`ChestUI.cs:34`).
pub(crate) const BUTTON_RENAME_CANCEL: usize = 6;

/// `Main.instance.invBottom` (`Main.cs:6893`, set once at world load) — the
/// panel's base row. The port's trash slot reads the same constant
/// (`ui/inventory.rs` `TRASH_Y`, `Main.cs:43486`).
pub(crate) const INV_BOTTOM: f32 = 258.0;
/// `ChestUI.cs:83`/`:358`: `Main.inventoryScale = 0.755f` for the whole panel.
pub(crate) const CHEST_SCALE: f32 = 0.755;
/// `ChestUI.cs:326-327`: `num = 10` columns, `num2 = 4` visible rows.
const COLS: usize = 10;
const VISIBLE_ROWS: usize = 4;
/// `ChestUI.cs:375`: the grid origin x; the 56 px layout pitch rides in the
/// position formulas (`:375-376`).
const GRID_X: f32 = 73.0;
const PITCH: f32 = 56.0;
/// `ChestUI.cs:39-41`: `buttonScaleMinimum` / `buttonScaleMaximum`.
pub(crate) const BUTTON_SCALE_MIN: f32 = 0.75;
const BUTTON_SCALE_MAX: f32 = 1.0;
/// `Main.cs:892`: `Main.OurFavoriteColor = new Color(255, 231, 69)` — the
/// hovered button's tint (`ChestUI.cs:238`).
const OUR_FAVORITE_COLOR: [f32; 4] = [1.0, 231.0 / 255.0, 69.0 / 255.0, 1.0];
/// The retail `Inventory_Back` sheet is 52×52 — the hit-test cell the C#
/// derives from `TextureAssets.InventoryBack.Width()` (`ChestUI.cs:378`; the
/// `52.0` fallback is `ui/slot.rs`'s `SLOT_FALLBACK_PX` precedent).
const CELL_PX: f32 = 52.0;
/// The built-in bitmap font's per-glyph advance (px): the `8` in `SpriteRenderer::new(…, 8, …)`
/// (`app/loop.rs:353`) and `atlas.rs::font_sheet`'s 8-px glyph. The draw fallback
/// (`SpriteRenderer::text_width`) multiplies the char count by this — the hit test must match
/// (`ChestUI.cs:225` measures once and uses it for both).
const BITMAP_GLYPH_PX: f32 = 8.0;
/// `Main.cs:2549`: `Main.inventoryBack = new Color(220, 220, 220, 220)` — the
/// slot background tint (`ItemSlot.cs`'s `color2` default). Shared with the
/// inventory panel (`ui/inventory.rs` `INVENTORY_BACK`).
const SLOT_TINT: [f32; 4] = [220.0 / 255.0; 4];

/// The `Main.*`/`Chest` state `ChestUI.Draw` reads, threaded from the App
/// (the `draw_hud` call site): the open chest's index/origin/tile, its slots,
/// the button/scroll state and the audio for the Menu_Tick cues. The plan's
/// `draw(app)` shape collapses into this bundle for the same borrow reason
/// phase 2 recorded — the draw site borrows `App` fields disjointly, and the
/// per-frame mutable button state cannot re-enter `&mut App` from inside
/// `draw_hud`.
pub(crate) struct PanelState<'a> {
    /// `Main.player[Main.myPlayer].chest` (`Player.cs:2860`) — the unified
    /// open-container index (M3-CHEST-INT): `-1` closed, `-2..-5` the banks
    /// (whose panel is the STORE-1 row — this one draws for `>= 0` only),
    /// `>= 0` the world-chest store index.
    pub(crate) chest: i32,
    /// `Player.chestX/chestY` (`Player.cs:2862`/:2864`) — the 2×2's origin.
    pub(crate) origin: (i32, i32),
    /// The active tile at the origin: `(kind, frameX)` — the name default's
    /// lookup piece (`ChestUI.cs:119-135`).
    pub(crate) tile: Option<(u16, i16)>,
    /// `Main.chest[chest].item` while a world chest is open (`chest > -1`) —
    /// full `ItemSlot`s since the M3-CHEST-INT upgrade. The bank slots
    /// (`chest < -1`) are M3-STORE-1's.
    pub(crate) slots: Option<&'a [ItemSlot]>,
    /// `NewCraftingUI.Visible` — the covering-crafting gate (`ChestUI.cs:81`).
    pub(crate) crafting_open: bool,
    /// `Main.editChest` (`Main.cs:1848`) — the live chest-rename editor (the
    /// port's shape: the chest-rename keyboard session is open).
    pub(crate) editing: bool,
    /// `Main.chest[chest].name` while a world chest is open (`ChestUI.cs:
    /// 113-116`) — the `WorldChest` entity's own name (the M6-SAVE-1 phase-3
    /// fold retired the `App.chest_names` side map), "" until renamed. A
    /// `.wld` load restores it from the file.
    pub(crate) name: &'a str,
    /// `Main.chest[chest].maxItems` (`Chest.cs:62`) — the per-chest slot count
    /// the grid window and the scroll clamp measure (`ChestUI.cs:357`/`:373`):
    /// the file's own value for a loaded chest, the default 40 otherwise.
    pub(crate) max_items: u32,
    /// `Main.npcChatText` while the editor is live (`ChestUI.cs:108` — the
    /// keyboard's live text, `UIVirtualKeyboard.cs:1061-1067`'s sync).
    pub(crate) edit_text: &'a str,
    /// `Main.instance.textBlinkerCount/State` (`Main.cs:2469-2471`) — the
    /// DrawName caret's blinker, advanced only while the editor draws.
    pub(crate) blinker: &'a mut TextBlinker,
    /// `ChestUI.StartingRowForDrawing` (`ChestUI.cs:47`).
    pub(crate) scroll_row: &'a mut i32,
    /// `ChestUI.ButtonScale` (`ChestUI.cs:43`; the field initializer's
    /// `new float[7]` starts at **0.0** — the first drawn frame sits
    /// at 0 before `UpdateHover` clamps to 0.75, kept 1:1).
    pub(crate) button_scales: &'a mut [f32; BUTTON_COUNT],
    /// `ChestUI.ButtonHovered` (`ChestUI.cs:45`).
    pub(crate) button_hovered: &'a mut [bool; BUTTON_COUNT],
    /// W4-g56 — the chest-glow state (`ItemSlot.Draw:2297-2310`): the open
    /// world chest's per-slot glow time/hue (context 3). `None` keeps the
    /// plain background.
    pub(crate) glow: Option<&'a crate::ui::glow::GlowState>,
    /// The `SoundEngine.PlaySound(12)` cues (`ChestUI.cs:59`/:320).
    pub(crate) audio: &'a mut audio::Audio,
    /// The `CoinSlot` machine (`ui/coin_slot.rs`): the chest slots draw at
    /// context 3, so `ItemSlot.Draw`'s `CoinSlot.UpdateDrawState`
    /// (`ItemSlot.cs:2333`) feeds the chest array (W4-d122 S1-H-9 follow-up).
    pub(crate) coin_slot: &'a mut super::coin_slot::CoinSlotState,
}

/// `ChestUI.cs:154-156`/`:222-224`: `Color.White * factor` — and
/// `Color.White * 0.97f * factor` for the buttons (`dim`) — in XNA byte space:
/// every `Color * float` truncates the channel to a byte (`White * 0.97` =
/// 247 first), then `color.A = byte.MaxValue` restores the opaque alpha.
/// A08-0310.
pub(crate) fn text_pulse_color(pulse: super::UiPulse, dim: bool) -> [f32; 4] {
    // `(255f - (float)(int)Main.mouseTextColor) / 255f * 0.5f` — recover the
    // integer `mouseTextColor` from `pulse.text` to keep the C# float order.
    let m = (pulse.text * 255.0).round().clamp(0.0, 255.0);
    let factor = 1.0 - (255.0 - m) / 255.0 * 0.5;
    let white = [255u8, 255, 255, 255];
    let mut rgb = if dim {
        super::color::mul(super::color::mul(white, 0.97), factor)
    } else {
        super::color::mul(white, factor)
    };
    rgb[3] = 255;
    super::color::tint(rgb)
}

/// `ChestUI.Draw` (`ChestUI.cs:79-100`): the whole panel runs while a chest
/// is open and the crafting panel is closed (`!NewCraftingUI.Visible`; the
/// gamepad `PipsUseGrid` arm is unported). Closed — or covered — every
/// button decays back to its idle state (`:92-99`). The C# gate is
/// `chest != -1` for every container kind; the port's panel is the
/// world-chest surface (the STORE-1 two-panel shape — the banks keep their
/// `ui/inventory.rs` row), so the gate is `chest >= 0`. An open BANK keeps the
/// shared button pair for `ui/inventory.rs`'s row to animate, so only a
/// closed chest / the crafting overlay resets it here (a10-s03-2).
/// The panel's visibility gate (`ChestUI.cs:81`'s `chest != -1` read through
/// the port's two-panel ownership, Phase-1 decision #2): the world-chest
/// surface draws (and dispatches) for `chest >= 0` only, and never under the
/// crafting panel — the bank values fall to the idle reset.
pub(crate) fn panel_visible(chest: i32, crafting_open: bool) -> bool {
    chest >= 0 && !crafting_open
}

pub(crate) fn draw(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    mut p: PanelState<'_>,
    pulse: super::UiPulse,
    mouse: Vec2,
    // A08-0309: the chest-rename IME pair — `Platform.Get<IImeService>().CompositionString`
    // (`ChatMonitor::ime_composition`) and the `SetIMEPanelAnchor(vector + (0, 56), 0)`
    // target (`ChestUI.cs:163-169`), recorded for the window layer's `set_ime_cursor_area`.
    ime_composition: &str,
    ime_anchor: &mut Option<(f32, f32)>,
) {
    if panel_visible(p.chest, p.crafting_open) {
        draw_name(r, lookups, &mut p, pulse, ime_composition, ime_anchor);
        draw_buttons(r, lookups, &mut p, pulse, mouse);
        draw_slots(r, lookups, &mut p, pulse);
    } else if p.chest == crate::bank::CHEST_CLOSED || p.crafting_open {
        // `ChestUI.cs:92-99` — the closed reset. `Main.ChestUI.Draw`'s
        // condition is `chest != -1`, so an open BANK (`-2..-5`) is NOT the
        // reset arm: its transfer row lives in `ui/inventory.rs` and animates
        // this same shared `ButtonScale` pair (one static array in the C#,
        // `ChestUI.cs:43-45`). Only a closed chest or the crafting overlay
        // resets here (a10-s03-2).
        for i in 0..BUTTON_COUNT {
            p.button_scales[i] = BUTTON_SCALE_MIN;
            p.button_hovered[i] = false;
        }
    }
}

/// `Main.instance.textBlinkerCount/State` (`Main.cs:2469`/`:2471`) — the caret
/// blinker `ChestUI.DrawName`'s edit arm advances once per drawn frame
/// (`ChestUI.cs:170-174`).
///
/// In the C# those two ints are **one** instance-wide pair: this chest rename,
/// the chat input (`Main.cs:42019-42030`) and the menu text prompts
/// (`:49900-49911`, `:50023-50034`, `:52192-52204`) all advance and read the
/// same counter, so the blink phase carries across editors. The port keeps
/// that one pair in `App::text_blinker` (c22228): the chest rename, the chat
/// draw (`ui::draw_chat`), the chat-input hit test and the sign keyboard's
/// inline line all advance/read it. `NPCChatPanel`'s private
/// `textBlinkerCount/State` (`NPCChatPanel.cs:20-22`, `:256-260`) is a
/// separate pair kept in `App::npc_chat_blinker` (A08-0369).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct TextBlinker {
    /// `textBlinkerCount`.
    pub(crate) count: u32,
    /// `textBlinkerState` — the caret draws while `true` (`:175`).
    pub(crate) on: bool,
}

impl TextBlinker {
    /// `ChestUI.cs:170-174`: `if (++textBlinkerCount >= 20) { toggle
    /// textBlinkerState; textBlinkerCount = 0; }` — the 20-frame half-period
    /// of the 40-frame blink.
    pub(crate) fn advance(&mut self) {
        self.count += 1;
        if self.count >= 20 {
            self.on = !self.on;
            self.count = 0;
        }
    }
}

/// `ChestUI.DrawName`'s text chain (`ChestUI.cs:106-153`): the live edit text
/// while `Main.editChest` (:106-109), else the stored `Chest.name`, else the
/// tile-style default (:113-135).
pub(crate) fn draw_name_text(
    editing: bool,
    edit_text: &str,
    name: &str,
    tile: Option<(u16, i16)>,
) -> String {
    if editing {
        return edit_text.to_string();
    }
    if !name.is_empty() {
        return name.to_string(); // `:113-116`
    }
    match tile {
        Some((kind, frame_x)) => crate::chest::default_chest_name(kind, frame_x),
        None => String::new(),
    }
}

/// `ChestUI.DrawName` (`ChestUI.cs:102-180`): the chest's name line at
/// (504, invBottom) — the stored name, else the tile-style default, and the
/// inline edit text with the blinking caret while `Main.editChest` is live.
fn draw_name(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    p: &mut PanelState<'_>,
    pulse: super::UiPulse,
    ime_composition: &str,
    ime_anchor: &mut Option<(f32, f32)>,
) {
    let text = draw_name_text(p.editing, p.edit_text, p.name, p.tile);
    // A08-0310 / `ChestUI.cs:154-156`: `Color.White * (1f - (255f -
    // mouseTextColor) / 255f * 0.5f)` in XNA byte space, alpha forced opaque.
    let color = text_pulse_color(pulse, false);
    // `ChestUI.cs:158-159`: `DrawColorCodedStringWithShadow(..., (504, invBottom),
    // origin zero, scale one, spread 1.5)`.
    hud_text_shadowed(r, lookups, 504.0, INV_BOTTOM, 1.0, color, &text);
    if p.editing {
        // `ChestUI.cs:160-179` — the caret after the text (`vector.X +=
        // MeasureString(text).X`); the IME panel anchor (:163) and live
        // composition (:164-169) precede the blinker (:170-174) and the
        // composition advances the caret x (:168). A08-0309.
        let mut x = 504.0 + text::hud_text_width(r, lookups, &text, 1.0);
        *ime_anchor = Some((x, INV_BOTTOM + 56.0)); // `:163` vector + (0, 56)
        if !ime_composition.is_empty() {
            let ime_rgb = super::IME_COMPOSITION_STRING_COLOR;
            let ime_color = [
                ime_rgb[0] as f32 / 255.0,
                ime_rgb[1] as f32 / 255.0,
                ime_rgb[2] as f32 / 255.0,
                1.0,
            ];
            hud_text_shadowed(r, lookups, x, INV_BOTTOM, 1.0, ime_color, ime_composition);
            x += text::hud_text_width(r, lookups, ime_composition, 1.0);
        }
        p.blinker.advance();
        if p.blinker.on {
            hud_text_shadowed(r, lookups, x, INV_BOTTOM, 1.0, color, "|");
        }
    }
}

/// `ChestUI.DrawButtons` (`ChestUI.cs:182-188`): every button anchor sits at
/// (506, invBottom + 40) plus `ID * 26` rows (`:198`).
fn draw_buttons(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    p: &mut PanelState<'_>,
    pulse: super::UiPulse,
    mouse: Vec2,
) {
    for id in 0..BUTTON_COUNT {
        draw_button(r, lookups, p, pulse, mouse, id, 506.0, INV_BOTTOM + 40.0);
    }
}

/// `ChestUI.DrawButton` (`ChestUI.cs:190-304`): one text button — the
/// visibility rules (`:193-197`), the centred label, the hover rect + the
/// `OurFavoriteColor` tint (`:231-238`) and the `UpdateHover` animation. The
/// click dispatch (`:277-303`) is `app/clicks.rs`'s (the rename pair landed
/// with phase 5, the M3-STORE-2 transfers with M3-CHEST-INT).
fn draw_button(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    p: &mut PanelState<'_>,
    pulse: super::UiPulse,
    mouse: Vec2,
    id: usize,
    x: f32,
    y: f32,
) {
    // `ChestUI.cs:193-197`: the rename pair's visibility — rename hides for
    // the bank slots (`chest < -1`, M3-STORE-1) and cancel hides unless the
    // rename editor is live (phase 5's `Main.editChest`).
    if !button_visible(id, p.chest, p.editing) {
        update_hover(p, id, false);
        return;
    }
    // `ChestUI.cs:198`: the per-id row advance. Every id in `button_label`'s
    // table draws — Sort 4 (`inter[122]`) included; the `None` arm below only
    // catches ids outside the table (none in `BUTTON_COUNT`), keeping the
    // hover/scale state alive without drawing.
    let y = y + id as f32 * 26.0; // `ChestUI.cs:198`
    let Some(label) = button_label(id, p.editing) else {
        update_hover(p, id, false);
        return;
    };
    let num = p.button_scales[id];
    // `ChestUI.cs:225`: `MeasureString(text)` feeds both the width and the
    // vertical centring (Y floors with the glyph `Padding.Height`,
    // `DynamicSpriteFont.cs:311`, A08-0390) — same measure as the bank row.
    let w = text::hud_text_width(r, lookups, &label, 1.0);
    let h = button_text_height(lookups, &label);
    // A08-0310 / `ChestUI.cs:226-228`: `Color.White * 0.97f * (1 - (255 -
    // mouseTextColor) / 255 * 0.5)` in XNA byte space, alpha forced opaque.
    let mut color = text_pulse_color(pulse, true);
    // `ChestUI.cs:229-230`: `num2 = (int)(vector.X * num / 2)` — the X advance
    // and the `origin = vector / 2` draw cancel, so the label's left edge sits
    // on x=506 and it is vertically centred on the row anchor.
    let num2 = (w * num / 2.0) as i32 as f32;
    let x = x + num2;
    // `ChestUI.cs:231-235`: the hover rect, widened once already hovered (the
    // re-hover rect keeps the edge-hugging cursor on the button).
    let rect = if p.button_hovered[id] {
        [x - num2 - 10.0, y - 12.0, w * num + 16.0, 24.0]
    } else {
        [x - num2, y - 12.0, w * num, 24.0]
    };
    let hovering = float_contains(mouse, rect);
    if hovering {
        color = OUR_FAVORITE_COLOR; // `ChestUI.cs:238`
    }
    // `ChestUI.cs:240`: the centred draw — top-left
    // `(X, Y) - vector/2 * num`.
    hud_text_shadowed(
        r,
        lookups,
        x - w * num / 2.0,
        y - h * num / 2.0,
        num,
        color,
        &label,
    );
    // `ChestUI.cs:266-271` + `UpdateHover` (`:53-77`): the hover-start edge
    // plays 12 (`SoundID.MenuTick`, `SoundID.cs:46`). (The click dispatch
    // `:277-303` joins phase 5 / M3-STORE-2.)
    let sound = update_hover(p, id, hovering);
    if sound != 0 {
        p.audio.play_menu("Menu_Tick");
    }
}

/// `ChestUI.DrawSlots` (`ChestUI.cs:324-387`): the 10×4 slot window over the
/// chest's items — context 3, the `(int)`-truncated cell positions, the
/// per-frame scroll clamp (`:364-366`) and the `num4 < item.Length` bound
/// (`:373`; the array length is [`crate::chest::DEFAULT_MAX_ITEMS`] until M6-SAVE-2's
/// `Resize`, decision #3).
fn draw_slots(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    p: &mut PanelState<'_>,
    pulse: super::UiPulse,
) {
    // The bank slots (`chest == -2..-5`) are M3-STORE-1's — the port never
    // carries their `slots` yet.
    let Some(slots) = p.slots else {
        return;
    };
    // `ChestUI.cs:364-366`: the per-frame window clamp.
    *p.scroll_row = clamp_scroll_row(*p.scroll_row, p.max_items);
    for i in 0..COLS {
        for j in 0..VISIBLE_ROWS {
            // `ChestUI.cs:372-373`: the absolute chest slot; `item.Length` is
            // the chest's own `maxItems` (`p.max_items`) — the 40-slot default
            // until a `.wld` record resizes it.
            let abs = i + j * COLS + *p.scroll_row as usize * COLS;
            if abs >= p.max_items as usize {
                continue;
            }
            let pos = slot_pos(i, j);
            // The store slot IS the draw view since the M3-CHEST-INT upgrade —
            // the fabricated view is gone; the implicit airs beyond
            // `slots.len()` are the C#'s air items (the `chest.rs` indexed
            // encoding).
            let view = slots.get(abs).copied().unwrap_or(EMPTY_SLOT);
            // W4-g56 — the chest-glow entries (`ItemSlot.Draw:2297-2310`):
            // the world-chest context (3) glows when the Sort feedback armed
            // it; the chest slots cannot favorite, so the favorite flag is
            // always false here.
            let slot_glow = p.glow.map(|g| (g.chest_time_at(abs), g.chest_hue_at(abs)));
            slot::draw_slot_glow(
                r,
                lookups,
                &view,
                pos.x,
                pos.y,
                3,
                abs as i32,
                false,
                CHEST_SCALE,
                SLOT_TINT,
                pulse,
                false,
                slot_glow,
                Some(&mut *p.coin_slot),
                abs as i32,
                true,
                false,
                None,
            );
        }
    }
}

/// `ChestUI.UpdateHover` (`ChestUI.cs:53-77`): the ±0.05 scale animation
/// between [`BUTTON_SCALE_MIN`] and [`BUTTON_SCALE_MAX`] and the hover-start
/// `SoundEngine.PlaySound(12)` (`:59`). Returns the legacy sound id the C#
/// plays — 12 on the hover edge, 0 for silence — so the caller plays it and
/// the tests pin it (the phase-2 `toggle_open` pattern).
fn update_hover(p: &mut PanelState<'_>, id: usize, hovering: bool) -> u32 {
    if hovering {
        let edge = !p.button_hovered[id]; // `:57-60` — the hover-start arm
        p.button_hovered[id] = true;
        p.button_scales[id] = (p.button_scales[id] + 0.05).min(BUTTON_SCALE_MAX); // `:62-66`
        if edge {
            return 12; // `:59` — `SoundEngine.PlaySound(12)`
        }
        0
    } else {
        p.button_hovered[id] = false;
        p.button_scales[id] = (p.button_scales[id] - 0.05).max(BUTTON_SCALE_MIN); // `:71-75`
        0
    }
}

/// `Main.DoScrollingInInventory`'s chest arm (`Main.cs:17689-17741`) +
/// `ChestUI.Scroll` (`ChestUI.cs:306-322`): wheel notches scroll the slot
/// window while a chest is open, the window can move (`LastHighestChestRow >
/// 0`) and the pointer is inside [`display_rectangle`]; a changed row plays
/// 12 (`:320`). Returns whether the wheel was consumed — the C# `flag = false`
/// that stops the crafting-list scroll (`Main.cs:17723`).
pub(crate) fn scroll(app: &mut crate::app::App, notches: i32, mouse: Vec2) -> bool {
    // `Main.cs:17712` — `chest != -1 && ChestUI.LastHighestChestRow > 0`. The
    // row count is a pure function of the open chest's `maxItems`
    // (`ChestUI.cs:357`'s `Main.chest[chest].maxItems`) — the default 40
    // makes the gate dead, exactly like the C#'s for a full-size chest. The
    // port's scrollable grid is the world-chest panel's — bank values refuse
    // (the STORE-1 two-panel shape, `ui::chest::draw`'s gate).
    let max_items = crate::chest::chest_max_items(&app.world_chests, app.open_container());
    if app.open_container() < 0 || highest_scroll_row(max_items) <= 0 {
        return false;
    }
    // `Main.cs:17721` — `LastChestDisplayRectangle.Contains(MouseScreen)`.
    if !super::in_rect(mouse, display_rectangle()) {
        return false;
    }
    // `ChestUI.cs:309-316`: wheel up scrolls up one row per notch (the C#
    // `while num != 0 { Scroll(num); num -= sign }` loop — only the sign
    // reaches `Scroll`).
    for _ in 0..notches.unsigned_abs() {
        if scroll_notch(&mut app.chest_scroll_row, notches > 0, max_items) {
            // `ChestUI.cs:320` — `SoundEngine.PlaySound(12)`.
            app.audio.play_menu("Menu_Tick");
        }
    }
    true // `Main.cs:17723` — `flag = false`
}

/// `ChestUI.Scroll` (`ChestUI.cs:306-322`) for one wheel notch: ∓1 row,
/// clamped to `0..=ceil(maxItems/10) - 4`; `true` when the row changed (the
/// caller plays 12). `max_items` rides in for the tests and M6-SAVE-2's
/// `Resize`.
fn scroll_notch(row: &mut i32, wheel_up: bool, max_items: u32) -> bool {
    let before = *row;
    *row += if wheel_up { -1 } else { 1 };
    *row = (*row).clamp(0, highest_scroll_row(max_items));
    *row != before
}

/// `ChestUI.cs:359`: `LastChestDisplayRectangle = new Rectangle(73,
/// invBottom, (int)(10*56*scale), (int)(4*56*scale))` — the wheel gate and
/// phase 4's click area. `[x, y, w, h]`.
pub(crate) fn display_rectangle() -> [f32; 4] {
    [
        GRID_X,
        INV_BOTTOM,
        (COLS as f32 * PITCH * CHEST_SCALE) as i32 as f32,
        (VISIBLE_ROWS as f32 * PITCH * CHEST_SCALE) as i32 as f32,
    ]
}

/// `ChestUI.cs:372-383`: the grid hit-test — the absolute chest slot under the
/// cursor, `None` off-grid. The C# tests the drawn (truncated) cells, unlike
/// the inventory panel's untruncated math (`app/clicks.rs:24-34`).
///
/// `max_items` is the open chest's `maxItems` (`Chest.cs:62`) — the same window
/// bound [`draw_slots`] paints and shows (`ChestUI.cs:372-373`'s `item.Length`),
/// so the hit test answers exactly the drawn cells: a `< 40`-slot chest's
/// unpainted cells are not clickable and a `> 40`-slot chest's later rows are.
pub(crate) fn slot_at_with_max_items(
    mouse: Vec2,
    scroll_row: i32,
    max_items: u32,
) -> Option<usize> {
    // `ChestUI.cs:364-366`: the C# clamps `StartingRowForDrawing` to
    // `0..=ceil(maxItems/10) - 4` in `DrawSlots` before `ItemSlot.Handle`; a
    // negative row would wrap to a huge `usize` and a stale row above the
    // bound would hit-test cells the draw never paints.
    let scroll_row = clamp_scroll_row(scroll_row, max_items) as usize;
    for i in 0..COLS {
        for j in 0..VISIBLE_ROWS {
            let abs = i + j * COLS + scroll_row * COLS;
            // `ChestUI.cs:373`: `num4 < item.Length` — the chest's own count,
            // not the 40-slot default (the draw uses the same bound).
            if abs >= max_items as usize {
                continue;
            }
            let p = slot_pos(i, j);
            // `ChestUI.cs:378`: `Utils.FloatIntersect` against the drawn cell
            // (`InventoryBack.Size() * scale` — the 52×52 retail sheet).
            if float_contains(
                mouse,
                [p.x, p.y, CELL_PX * CHEST_SCALE, CELL_PX * CHEST_SCALE],
            ) {
                return Some(abs);
            }
        }
    }
    None
}

/// The default 40-slot chest's hit test — the tests' entry point; the click
/// sites pass the open chest's `maxItems` via [`slot_at_with_max_items`].
#[cfg(test)]
pub(crate) fn slot_at(mouse: Vec2, scroll_row: i32) -> Option<usize> {
    slot_at_with_max_items(mouse, scroll_row, DEFAULT_MAX_ITEMS)
}

/// `ChestUI.cs:231-235` + the click dispatch `:277-303`: the button row's
/// hit-test for `handle_chest_clicks` — every visible, labelled button's rect
/// (the transfers 0-3, Sort 4, the rename pair 5/6). Generalised from the
/// rename pair's test (the same rect + widen rules, `:231-235`): the C#
/// answers the possibly widened re-hover rect (`flag`) per visible button, in
/// the `DrawButtons` id order.
pub(crate) fn chest_button_hit(
    lookups: &assets::Lookups,
    mouse: Vec2,
    scales: &[f32; BUTTON_COUNT],
    hovered: &[bool; BUTTON_COUNT],
    chest: i32,
    editing: bool,
) -> Option<usize> {
    for id in 0..BUTTON_COUNT {
        if !button_visible(id, chest, editing) {
            continue; // `ChestUI.cs:193-197`
        }
        let Some(label) = button_label(id, editing) else {
            continue; // ids outside `button_label`'s table take no clicks
        };
        let w = button_text_width(lookups, &label);
        let (_, y) = button_anchor(id);
        let num = scales[id];
        // `ChestUI.cs:231-235`: `(X - num2, Y - 12, vector.X * num, 24)` — the
        // X advance cancels against the centred draw, so the rect's left edge
        // is x=506; the already-hovered rect widens by (−10, +16) (`:234`).
        let rect = if hovered[id] {
            [506.0 - 10.0, y - 12.0, w * num + 16.0, 24.0]
        } else {
            [506.0, y - 12.0, w * num, 24.0]
        };
        if float_contains(mouse, rect) {
            return Some(id);
        }
    }
    None
}

// --- Shared pieces -----------------------------------------------------------

/// `ChestUI.cs:186`/`:198`: the button anchor — `(506, invBottom + 40 +
/// ID * 26)`.
fn button_anchor(id: usize) -> (f32, f32) {
    (506.0, INV_BOTTOM + 40.0 + id as f32 * 26.0)
}

/// `ChestUI.cs:193-197`: the rename pair's visibility — rename hides for the
/// bank slots (`chest < -1`, M3-STORE-1), cancel hides unless the rename
/// editor is live.
fn button_visible(id: usize, chest: i32, editing: bool) -> bool {
    !((id == BUTTON_RENAME && chest < -1) || (id == BUTTON_RENAME_CANCEL && !editing))
}

/// `ChestUI.DrawButton`'s label switch (`ChestUI.cs:200-224`): every row reads
/// `Lang.inter[...]` live each draw — transfers 0-3 are `[29]/[30]/[31]/[82]`
/// (`:204`/`:207`/`:210`/`:213`), Sort (4) is `[122]` (`:222`), the rename
/// pair is `[Main.editChest ? 47 : 61]`/`[63]` (`:216`/`:219`). The port's
/// `lang::inter` reads the same `LegacyInterface.N` rows the bank row uses
/// (`ui/inventory.rs:1699-1706`).
fn button_label(id: usize, editing: bool) -> Option<String> {
    match id {
        // `Lang.inter[29]` (:204).
        0 => Some(crate::lang::inter(29)),
        // `Lang.inter[30]` (:207).
        1 => Some(crate::lang::inter(30)),
        // `Lang.inter[31]` (:210).
        2 => Some(crate::lang::inter(31)),
        // `Lang.inter[82]` (:213).
        3 => Some(crate::lang::inter(82)),
        // `Lang.inter[122]` (:222) — "Sort Items".
        BUTTON_SORT => Some(crate::lang::inter(122)),
        // `Lang.inter[Main.editChest ? 47 : 61]` (:216).
        BUTTON_RENAME => Some(crate::lang::inter(if editing { 47 } else { 61 })),
        // `Lang.inter[63]` (:219).
        BUTTON_RENAME_CANCEL => Some(crate::lang::inter(63)),
        _ => None,
    }
}

/// `FontAssets.MouseText.Value.MeasureString(text).Y` (`ChestUI.cs:225`) —
/// the full line box including the glyph `Padding.Height` floor
/// (`DynamicSpriteFont.cs:311`, A08-0390), matching the bank row
/// (`ui/inventory.rs:1820-1821`); the bitmap fallback keeps `line_height`.
fn button_text_height(lookups: &assets::Lookups, label: &str) -> f32 {
    text::ui_font_text_height(lookups, label, 1.0)
        .unwrap_or_else(|| text::line_height(lookups))
}

/// `ChestUI.cs:225` (`MeasureString`) without a renderer — the hit tests read
/// the font directly so event-time routing (phase 5) needs no draw pass; the
/// bitmap-font fallback estimates the built-in advance.
pub(crate) fn button_text_width(lookups: &assets::Lookups, label: &str) -> f32 {
    match lookups.ui_font.as_ref() {
        Some(f) => text::font_width(f, label, 1.0),
        // `ChestUI.cs:225`: the same measure feeds the rect and the draw; the
        // bitmap-font fallback's advance is [`BITMAP_GLYPH_PX`], not a guess.
        None => BITMAP_GLYPH_PX * label.chars().count() as f32,
    }
}

/// `ChestUI.cs:364-366`: the per-frame window clamp —
/// `Utils.Clamp(StartingRowForDrawing, 0, ceil(maxItems/10) - 4)`.
fn clamp_scroll_row(row: i32, max_items: u32) -> i32 {
    row.clamp(0, highest_scroll_row(max_items))
}

/// `ChestUI.cs:364`: `num3 = (int)Math.Max(0.0, Math.Ceiling(maxItems / 10f)
/// - 4.0)` — the last scroll row (0 while every row fits on screen). Reads
/// `maxItems` dynamically (decision #3).
fn highest_scroll_row(max_items: u32) -> i32 {
    ((max_items as f32 / COLS as f32).ceil() - VISIBLE_ROWS as f32).max(0.0) as i32
}

/// `ChestUI.cs:375-376`: a slot cell's top-left — `(int)(73 + i*56*scale)` and
/// `(int)(invBottom + j*56*scale)`.
pub(crate) fn slot_pos(i: usize, j: usize) -> Vec2 {
    Vec2::new(
        (GRID_X + i as f32 * PITCH * CHEST_SCALE) as i32 as f32,
        (INV_BOTTOM + j as f32 * PITCH * CHEST_SCALE) as i32 as f32,
    )
}

/// `Utils.FloatIntersect` with the zero-size mouse rect (`ChestUI.cs:84`,
/// `:231`, `:378`): a degenerate rect touching the edge still intersects, so
/// the test is inclusive on every edge — unlike `ui::in_rect`'s
/// `Rectangle.Contains`.
fn float_contains(mouse: Vec2, rect: [f32; 4]) -> bool {
    mouse.x >= rect[0]
        && mouse.x <= rect[0] + rect[2]
        && mouse.y >= rect[1]
        && mouse.y <= rect[1] + rect[3]
}

/// `ChatManager.DrawColorCodedStringWithShadow` (`ChatManager.cs:335-355`,
/// `ShadowDirections` at `:30-36`): four
/// black-shadowed copies at the ±1.5 px offsets (the C# `spread` argument),
/// then the text — the same structure as `ui/slot.rs`'s item-font twin; the
/// shared `text.rs` helper is a phase-6 cleanup candidate (`text.rs` is
/// outside this phase's file scope).
fn hud_text_shadowed(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    x: f32,
    y: f32,
    scale: f32,
    color: [f32; 4],
    txt: &str,
) {
    let shadow = [0.0, 0.0, 0.0, color[3]];
    for (dx, dy) in [(-1.0f32, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
        text::hud_text(r, lookups, x + dx * 1.5, y + dy * 1.5, scale, shadow, txt);
    }
    text::hud_text(r, lookups, x, y, scale, color, txt);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;

    /// C0977 — `ChestUI.cs:225`/`:240`: the button label's vertical centring
    /// uses `MeasureString(text).Y`, which floors each line with the glyph
    /// `Padding.Height` (`DynamicSpriteFont.cs:311`), not the bare
    /// `LineSpacing`; same rule as the bank row (`inventory.rs:1820-1821`).
    #[test]
    fn a5_c0977_button_text_height_floors_line_with_padding() {
        let mut font = assets::UiFont {
            line_spacing: 16.0,
            spacing: 0.0,
            fallback: '?',
            glyphs: Default::default(),
        };
        for c in ' '..='~' {
            let pad = if c == 'W' { [0.0, 0.0, 8.0, 20.0] } else { [0.0; 4] };
            font.glyphs.insert(
                c,
                assets::FontGlyph {
                    uv: [0.0; 4],
                    w: 8.0,
                    h: 12.0,
                    pad,
                    kerning: [0.0, 8.0, 0.0],
                    layer: 1,
                },
            );
        }
        let mut lookups = assets::Lookups::default();
        lookups.ui_font = Some(font);
        assert_eq!(button_text_height(&lookups, "W"), 20.0);
        assert_eq!(button_text_height(&lookups, "a"), 16.0);
        // Bitmap-only fallback: `line_height` 8 px, matching the bank row.
        assert_eq!(button_text_height(&assets::Lookups::default(), "W"), 8.0);
    }

    #[test]
    fn dw_3_2_row_scroll_math_from_max_items() {
        // `ChestUI.cs:364`: `(int)Math.Max(0.0, Math.Ceiling(maxItems / 10f) - 4.0)`.
        // 40 → 0 scroll; 80 → the clamp bound 4; the boundary 41 → 1.
        assert_eq!(highest_scroll_row(40), 0);
        assert_eq!(highest_scroll_row(41), 1);
        assert_eq!(highest_scroll_row(80), 4);
        assert_eq!(highest_scroll_row(1), 0);
        assert_eq!(highest_scroll_row(0), 0);
        // `ChestUI.cs:365` / `:317`: `Utils.Clamp(row, 0, num3)` — the draw
        // and the wheel share the clamp.
        assert_eq!(clamp_scroll_row(-1, 80), 0);
        assert_eq!(clamp_scroll_row(9, 80), 4);
        assert_eq!(clamp_scroll_row(4, 80), 4);
        // The default 40-item chest never scrolls.
        assert_eq!(clamp_scroll_row(3, 40), 0);
        assert_eq!(clamp_scroll_row(-5, 40), 0);
    }

    #[test]
    fn dw_3_2_scroll_notch_moves_and_clamps_the_window() {
        // `ChestUI.cs:306-322` — one wheel notch per call, clamped, `true`
        // only when the row moved (the sound condition).
        let mut row = 0;
        assert!(scroll_notch(&mut row, false, 80)); // wheel down → row 1
        assert_eq!(row, 1);
        assert!(scroll_notch(&mut row, true, 80)); // wheel up → row 0
        assert_eq!(row, 0);
        assert!(!scroll_notch(&mut row, true, 80)); // the top clamp: no move
        assert_eq!(row, 0);
        let mut row = 4;
        assert!(!scroll_notch(&mut row, false, 80)); // the bottom clamp
        assert_eq!(row, 4);
        assert!(scroll_notch(&mut row, true, 80));
        assert_eq!(row, 3);
        // A full default 40-item chest cannot scroll (`:364`'s bound is 0).
        let mut row = 0;
        assert!(!scroll_notch(&mut row, false, 40));
        assert_eq!(row, 0);
    }

    #[test]
    fn dw_3_2_scroll_wheel_gate_matches_doscrollingininventory() {
        // `Main.cs:17689-17741`: the gate is `chest != -1 &&
        // LastHighestChestRow > 0` and the pointer inside the grid rect;
        // with the default 40-item chest the row gate is dead, so the wheel
        // is not consumed even inside the rect (it falls through to the
        // crafting list, `flag` stays true).
        let mut app = flow_app(None, vec![], vec![]);
        app.player = Some(crate::player::Player::spawn(&app.world));
        let inside = Vec2::new(200.0, 300.0);
        assert!(!scroll(&mut app, 1, inside)); // chest == -1
        app.player.as_mut().unwrap().chest = 0;
        assert!(!scroll(&mut app, 1, inside)); // LastHighestChestRow == 0
        assert_eq!(app.chest_scroll_row, 0);
        // An 80-slot chest (`Chest.maxItems`) lifts the row gate to 4
        // (`ChestUI.cs:364`), so the rect gate is actually exercised: an
        // inside pointer consumes the notch and moves the row, while an
        // outside pointer (`Main.cs:17721`) falls through at the rect gate.
        app.world_chests = vec![crate::chest::WorldChest {
            max_items: 80,
            ..Default::default()
        }];
        // `ChestUI.cs:309-316`: `mouseWheel > 0` is wheel up (`row--`), so a
        // notch up at the top row is still consumed (`Main.cs:17723` sets
        // `flag = false`) but cannot move; a wheel-down notch (`< 0`) advances
        // a row and an outside pointer (`Main.cs:17721`) falls through at the
        // rect gate without moving or consuming.
        assert!(scroll(&mut app, 1, inside));
        assert_eq!(app.chest_scroll_row, 0);
        assert!(scroll(&mut app, -1, inside));
        assert_eq!(app.chest_scroll_row, 1);
        assert!(!scroll(&mut app, -1, Vec2::new(600.0, 300.0)));
        assert_eq!(app.chest_scroll_row, 1);
        assert!(scroll(&mut app, 1, inside));
        assert_eq!(app.chest_scroll_row, 0);
    }

    #[test]
    fn dw_3_4_rename_buttons_render_at_id_slot_positions() {
        // `ChestUI.cs:186`/`:198`: x=506, y = invBottom + 40 + ID * 26.
        assert_eq!(
            button_anchor(BUTTON_RENAME),
            (506.0, 258.0 + 40.0 + 5.0 * 26.0)
        );
        assert_eq!(
            button_anchor(BUTTON_RENAME_CANCEL),
            (506.0, 258.0 + 40.0 + 6.0 * 26.0)
        );
        // The click rects — idle scale 0.75, the left edge on x=506 (the
        // centring advance cancels), 24 px tall centred on the anchor row.
        let scales = [BUTTON_SCALE_MIN; BUTTON_COUNT];
        let idle = [false; BUTTON_COUNT];
        // The headless test has no retail font; `button_text_width` falls
        // back to the estimate, so the probe point sits a few px in.
        let hit = |mouse, hovered: &[bool; BUTTON_COUNT], editing| {
            chest_button_hit(
                &assets::Lookups::default(),
                mouse,
                &scales,
                hovered,
                0,
                editing,
            )
        };
        assert_eq!(
            hit(Vec2::new(510.0, 428.0), &idle, false),
            Some(BUTTON_RENAME)
        );
        assert_eq!(hit(Vec2::new(510.0, 454.0), &idle, false), None);
        // The cancel row answers only while the rename editor is live.
        assert_eq!(
            hit(Vec2::new(510.0, 454.0), &idle, true),
            Some(BUTTON_RENAME_CANCEL)
        );
        // The already-hovered rect widens by (−10, +16) (`ChestUI.cs:234`).
        let mut hovered = [false; BUTTON_COUNT];
        hovered[BUTTON_RENAME] = true;
        assert_eq!(
            hit(Vec2::new(497.0, 428.0), &hovered, false),
            Some(BUTTON_RENAME)
        );
        assert_eq!(hit(Vec2::new(497.0, 428.0), &idle, false), None);
    }

    /// DW-3.5 — the transfer buttons 0-3 and Sort (4) draw their labels
    /// (`ChestUI.cs:201-224`, the en-US strings the bank row already carries
    /// plus `inter[122]`), at the reserved anchors, and their hit regions
    /// answer.
    #[test]
    fn test_DW_3_5_transfer_button_labels_and_hit_regions() {
        // AUDIT-3 c2456: every label is the live `Lang.inter[...]` row
        // (`ChestUI.cs:200-224`), so pin the English culture — `inter[122]`
        // is "Sort Items", not the old hard-coded "Sort".
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        assert_eq!(button_label(0, false).as_deref(), Some("Loot All"));
        assert_eq!(button_label(1, false).as_deref(), Some("Deposit All"));
        assert_eq!(button_label(2, false).as_deref(), Some("Quick Stack"));
        assert_eq!(button_label(3, false).as_deref(), Some("Restock"));
        assert_eq!(button_label(4, false).as_deref(), Some("Sort Items"));
        assert_eq!(button_label(4, true).as_deref(), Some("Sort Items"));
        // The anchors are the reserved rows: (506, invBottom + 40 + ID*26)
        // (`ChestUI.cs:198`).
        assert_eq!(button_anchor(0), (506.0, 298.0));
        assert_eq!(button_anchor(3), (506.0, 376.0));
        // The hit regions fire at each row (idle scale 0.75, a few px in —
        // the headless font estimate).
        let scales = [BUTTON_SCALE_MIN; BUTTON_COUNT];
        let idle = [false; BUTTON_COUNT];
        let hit =
            |mouse| chest_button_hit(&assets::Lookups::default(), mouse, &scales, &idle, 0, false);
        assert_eq!(hit(Vec2::new(510.0, 300.0)), Some(0));
        assert_eq!(hit(Vec2::new(510.0, 326.0)), Some(1));
        assert_eq!(hit(Vec2::new(510.0, 352.0)), Some(2));
        assert_eq!(hit(Vec2::new(510.0, 378.0)), Some(3));
        // Anchor 4's row now answers (the Sort button).
        assert_eq!(hit(Vec2::new(510.0, 404.0)), Some(BUTTON_SORT));
        // Off the row entirely: None.
        assert_eq!(hit(Vec2::new(480.0, 300.0)), None);
    }

    /// DW-3.5 — the chest panel stays hidden for the bank values (the
    /// Phase-1 two-panel ownership, decision #2): the draw gate — and the
    /// dispatch gate that shares it — run for `chest >= 0` only, so an open
    /// bank never draws (or dispatches) a second button row.
    #[test]
    fn test_DW_3_5_bank_values_draw_no_chest_panel() {
        assert!(panel_visible(0, false), "a world chest draws the panel");
        assert!(!panel_visible(-1, false), "closed: the idle reset");
        assert!(
            !panel_visible(-2, false),
            "piggy bank: STORE-1's panel only"
        );
        assert!(
            !panel_visible(-5, false),
            "void vault: STORE-1's panel only"
        );
        assert!(!panel_visible(0, true), "the crafting panel covers it");
    }

    #[test]
    fn dw_3_4_cancel_hidden_unless_editing() {
        // `ChestUI.cs:193-197`.
        assert!(button_visible(BUTTON_RENAME, 0, false));
        assert!(button_visible(BUTTON_RENAME, -1, false));
        assert!(!button_visible(BUTTON_RENAME, -2, false)); // the bank rule
        assert!(!button_visible(BUTTON_RENAME_CANCEL, 0, false));
        assert!(button_visible(BUTTON_RENAME_CANCEL, 0, true));
    }

    #[test]
    fn slot_positions_match_chestui() {
        // `ChestUI.cs:375-376`: `(int)(73 + i*56*0.755)`,
        // `(int)(258 + j*56*0.755)`.
        assert_eq!(slot_pos(0, 0), Vec2::new(73.0, 258.0));
        assert_eq!(slot_pos(1, 0), Vec2::new(115.0, 258.0)); // 73 + 42.28 → 115
        assert_eq!(slot_pos(9, 3), Vec2::new(453.0, 384.0)); // 453.52 / 384.84
        // `ChestUI.cs:359`: the display rectangle (73, 258, 422, 169).
        assert_eq!(display_rectangle(), [73.0, 258.0, 422.0, 169.0]);
    }

    #[test]
    fn slot_at_scrolls_with_the_window() {
        // `ChestUI.cs:372-383`: the drawn cell's rect holds the absolute
        // chest slot.
        assert_eq!(slot_at(Vec2::new(75.0, 260.0), 0), Some(0));
        assert_eq!(slot_at(Vec2::new(160.0, 310.0), 0), Some(12)); // cell (2,1)
        assert_eq!(slot_at(Vec2::new(460.0, 390.0), 0), Some(39)); // cell (9,3)
        assert_eq!(slot_at(Vec2::new(60.0, 260.0), 0), None); // left of the grid
        assert_eq!(slot_at(Vec2::new(200.0, 250.0), 0), None); // above the grid
        // `ChestUI.cs:364-366`: `DrawSlots` clamps `StartingRowForDrawing` to
        // `0..=num3` before the cell loop, so on the default 40-slot chest
        // (highest row 0) a stale row 1 lands on row 0: cell (0,0) = slot 0,
        // cell (9,3) = slot 39. The `num4 < item.Length` bound (`:373`) still
        // cuts the cells past 40 on the scrolling window.
        assert_eq!(slot_at(Vec2::new(75.0, 260.0), 1), Some(0));
        assert_eq!(slot_at(Vec2::new(460.0, 390.0), 1), Some(39));
        // An 80-slot chest can show row 1: cell (0,0) is chest slot 10 and
        // cell (9,3) is slot 49 (`ChestUI.cs:372`).
        assert_eq!(slot_at_with_max_items(Vec2::new(75.0, 260.0), 1, 80), Some(10));
        assert_eq!(slot_at_with_max_items(Vec2::new(460.0, 390.0), 1, 80), Some(49));
        // Row 4 (the bottom of the 80-slot bound) starts at slot 40.
        assert_eq!(slot_at_with_max_items(Vec2::new(75.0, 260.0), 4, 80), Some(40));
    }

    #[test]
    fn slot_at_clamps_stale_scroll_row_to_the_chest_bound() {
        // `ChestUI.cs:364-366`: `Utils.Clamp(StartingRowForDrawing, 0, num3)`
        // runs before `ItemSlot.Handle` — a stale row clamps to the last valid
        // row. 40-slot: 4 → 0; 80-slot: 4 stays 4 (row 4's cell (0,0) = 40).
        assert_eq!(slot_at_with_max_items(Vec2::new(75.0, 260.0), 4, 40), Some(0));
        assert_eq!(slot_at_with_max_items(Vec2::new(75.0, 260.0), 4, 80), Some(40));
        assert_eq!(slot_at_with_max_items(Vec2::new(75.0, 260.0), -3, 80), Some(0));
    }

    #[test]
    fn update_hover_ramps_the_scale_and_pins_the_hover_edge_menu_tick() {
        // `ChestUI.UpdateHover` (`ChestUI.cs:53-77`): the ±0.05 scale
        // animation with its clamps and the hover-start
        // `SoundEngine.PlaySound(12)` (`:59`) — the helper returns the legacy
        // id so the test pins it (the phase-2 `toggle_open` pattern).
        let mut app = flow_app(None, vec![], vec![]);
        let mut p = PanelState {
            chest: 0,
            origin: (0, 0),
            tile: None,
            slots: None,
            crafting_open: false,
            editing: false,
            name: "",
            max_items: DEFAULT_MAX_ITEMS,
            edit_text: "",
            blinker: &mut app.text_blinker,
            scroll_row: &mut app.chest_scroll_row,
            button_scales: &mut app.chest_button_scales,
            button_hovered: &mut app.chest_button_hovered,
            glow: None,
            audio: &mut app.audio,
            coin_slot: &mut app.coin_slot,
        };
        // The field initializer's `new float[7]` (`ChestUI.cs:43`): scale 0.0.
        assert_eq!(p.button_scales[BUTTON_RENAME], 0.0);
        // Entering the rect is the edge: sound 12 (`:59`), +0.05.
        assert_eq!(update_hover(&mut p, BUTTON_RENAME, true), 12);
        assert_eq!(p.button_scales[BUTTON_RENAME], 0.05);
        // Holding the hover ramps without another sound.
        assert_eq!(update_hover(&mut p, BUTTON_RENAME, true), 0);
        assert_eq!(p.button_scales[BUTTON_RENAME], 0.1);
        // The ramp clamps at `buttonScaleMaximum` (`:63-66`).
        for _ in 0..20 {
            assert_eq!(update_hover(&mut p, BUTTON_RENAME, true), 0);
        }
        assert_eq!(p.button_scales[BUTTON_RENAME], BUTTON_SCALE_MAX);
        // Un-hovering decays 0.05 per frame, clamped at `buttonScaleMinimum`
        // (`:71-75`) — never below 0.75, never another sound.
        for _ in 0..30 {
            assert_eq!(update_hover(&mut p, BUTTON_RENAME, false), 0);
        }
        assert_eq!(p.button_scales[BUTTON_RENAME], BUTTON_SCALE_MIN);
        // Leaving and re-entering the rect fires the edge sound again.
        assert_eq!(update_hover(&mut p, BUTTON_RENAME, true), 12);
        assert!((p.button_scales[BUTTON_RENAME] - 0.8).abs() < 1e-6);
    }

    #[test]
    fn draw_name_text_follows_the_draw_name_chain() {
        // `ChestUI.cs:106-153`: the edit text while `Main.editChest`
        // (:106-109), else the stored name (:113-116), else the tile-style
        // default (:119-135). The lang lock pins the manager for the
        // localized default (`Dead Man's Chest`, S1-P-i43).
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        assert_eq!(draw_name_text(true, "Editing", "Old", Some((21, 0))), "Editing");
        assert_eq!(draw_name_text(false, "Editing", "Custom", Some((21, 0))), "Custom");
        assert_eq!(draw_name_text(false, "", "", Some((21, 0))), "Chest");
        assert_eq!(draw_name_text(false, "", "", Some((21, 72))), "Locked Gold Chest");
        assert_eq!(draw_name_text(false, "", "", Some((467, 144))), "Dead Man's Chest");
        assert_eq!(draw_name_text(false, "", "", None), "");
    }

    #[test]
    fn button_label_shows_save_while_editing() {
        // `ChestUI.cs:216`/`:219` — `Lang.inter[Main.editChest ? 47 : 61]`
        // and `Lang.inter[63]`: the labels are the live localized rows
        // (AUDIT-3 c2456), pinned against the English culture.
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        assert_eq!(button_label(BUTTON_RENAME, false).as_deref(), Some("Rename"));
        assert_eq!(button_label(BUTTON_RENAME, true).as_deref(), Some("Save"));
        // `Lang.inter[63]` (:219) — the cancel button's label never changes.
        assert_eq!(
            button_label(BUTTON_RENAME_CANCEL, false).as_deref(),
            Some("Cancel")
        );
        assert_eq!(
            button_label(BUTTON_RENAME_CANCEL, true).as_deref(),
            Some("Cancel")
        );
    }

    #[test]
    fn text_blinker_toggles_every_twentieth_edit_frame() {
        // `ChestUI.cs:170-178` — `++textBlinkerCount >= 20` flips
        // `textBlinkerState`; the caret draws only while the state is 1. The
        // counter starts at 0/state 0 (`Main.cs:2469-2471`'s zero init), so
        // the first 20 editing draws show no caret.
        let mut b = TextBlinker::default();
        assert!(!b.on);
        for _ in 0..19 {
            b.advance();
            assert!(!b.on, "the first 20 draws stay dark");
        }
        b.advance(); // the 20th: count hits 20 → state 1, count resets
        assert!(b.on);
        assert_eq!(b.count, 0);
        for _ in 0..19 {
            b.advance();
            assert!(b.on, "the next 20 draws show the caret");
        }
        b.advance(); // the 40th: state flips back
        assert!(!b.on);
        assert_eq!(b.count, 0);
    }

    /// A08-0310 — `ChestUI.cs:154-156`/`:226-228`: the title and button
    /// tints are `Color.White * factor` / `Color.White * 0.97f * factor` in
    /// XNA byte space: every multiply truncates the channel to a byte
    /// (`White * 0.97` = 247 first) and the alpha is forced back to 255.
    #[test]
    fn a08_0310_chest_tints_truncate_in_byte_space() {
        let at = |m: u8| super::super::UiPulse {
            text: m as f32 / 255.0,
            ..Default::default()
        };
        // Title: `(int)(255 * (255 + m) / 510)`; even m → (255 + m) / 2 floor.
        for (m, byte) in [(190u8, 222u8), (200, 227), (254, 254), (255, 255)] {
            let c = text_pulse_color(at(m), false);
            let t = byte as f32 / 255.0;
            assert_eq!(c, [t, t, t, 1.0], "title byte for mouseTextColor {m}");
        }
        // Buttons: `White * 0.97` = 247 first, then `(int)(247 * factor)`.
        for (m, byte) in [(190u8, 215u8), (200, 220), (254, 246), (255, 247)] {
            let c = text_pulse_color(at(m), true);
            let t = byte as f32 / 255.0;
            assert_eq!(c, [t, t, t, 1.0], "button byte for mouseTextColor {m}");
        }
    }

    /// A08-0309 — `ChestUI.cs:162-169`: the chest-rename branch records the
    /// IME panel anchor `vector + (0, 56)` and draws the live composition
    /// string (`imeCompositionStringColor`, 1.5 px shadow) before the caret,
    /// advancing the caret x by its measured width — in `ui::chest::draw_name`
    /// and the front-keyboard name line (`app/frame/draw.rs`); the anchor is
    /// pushed to the window while `chest_editing()` (`app/loop.rs`).
    #[test]
    fn a08_0309_chest_rename_draws_ime_composition_and_sets_anchor() {
        let chest_src = include_str!("chest.rs").replace("\r\n", "\n");
        let draw_src = include_str!("../app/frame/draw.rs").replace("\r\n", "\n");
        let loop_src = include_str!("../app/loop.rs").replace("\r\n", "\n");
        let anchor = ["*ime_anchor = Some((x, INV_BOTTOM + ", "56.0));"].concat();
        let comp = [
            "hud_text_shadowed(r, lookups, x, INV_BOTTOM, 1.0, ime_color, ",
            "ime_composition);",
        ]
        .concat();
        let adv = [
            "x += text::hud_text_width(r, lookups, ",
            "ime_composition, 1.0);",
        ]
        .concat();
        assert!(chest_src.contains(anchor.as_str()), "draw_name sets the IME anchor");
        assert!(chest_src.contains(comp.as_str()), "draw_name draws the composition");
        assert!(chest_src.contains(adv.as_str()), "the composition advances the caret");
        let front_anchor = ["Some((cx, ui::chest::INV_BOTTOM + ", "56.0))"].concat();
        let front_adv = ["cx += hud_text_width(", "\n"].concat();
        assert!(draw_src.contains(front_anchor.as_str()), "front name line sets the anchor");
        assert!(draw_src.contains(front_adv.as_str()), "front name line advances the caret");
        let gate = ["else if self.sign_editing() || ", "self.chest_editing()"].concat();
        assert!(loop_src.contains(gate.as_str()), "sync_chat_ime pushes the chest anchor");
    }
}
