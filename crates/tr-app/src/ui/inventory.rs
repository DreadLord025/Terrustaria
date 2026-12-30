//! Inventory panels: the geometry half of `Main.DrawInventory`
//! (`decompiled/Terraria/Main.cs:42087-42999`).
//!
//! Covers the 10x5 main grid, the coin and ammo columns, the three equipment
//! columns (`EquipPage == 0`), the NPC housing page (`EquipPage == 1`, see
//! `ui::housing`), the misc-equip / misc-dye page (`EquipPage == 2`), the trash
//! slot and the three `Lang.inter` labels. The interaction
//! (`ItemSlot.Handle`) lives elsewhere; this module only resolves the hovered
//! slot so the controller can wire tooltips (`InventoryHit`).
//!
//! Scope note (plan Task 3): the reforge/guide slots, the page icons, the defence
//! counter, the guide text, the PVP icons and the hotbar lock are Tasks 4/5.

use glam::Vec2;
use tr_render::SpriteRenderer;

use super::housing;
use super::{bestiary, chest, slot, text};
use crate::assets;
use crate::inv::EquipSlots;
use crate::item::{ItemSlot, INV};

// ---------------------------------------------------------------------------
// Constants (every literal carries its `Main.cs` line)
// ---------------------------------------------------------------------------

/// `Main.cs:42103`: `Main.inventoryScale = 0.85f` for the grid and equipment.
pub(crate) const INVENTORY_SCALE: f32 = 0.85;
/// `Main.cs:42846`: `Main.inventoryScale = 0.6f` for the coin column.
const COIN_SCALE: f32 = 0.6;
/// `Main.cs:42864`: `Main.inventoryScale = 0.6f` for the ammo column.
const AMMO_SCALE: f32 = 0.6;
/// `Main.cs:42112-42113`: grid pivot `(20, 20)` and layout pitch `56f`.
const GRID_PIVOT: f32 = 20.0;
const GRID_PITCH: f32 = 56.0;
/// `Main.cs:42108-42114`: 10 columns x 5 rows, slot `i + j*10`.
const GRID_COLS: usize = 10;
const GRID_ROWS: usize = 5;
/// `Main.cs:42232`: `num20 = 174 + Main.mH` — the `174` base; `m_h` threads in
/// as an `equip_base_y` parameter (`0`, or `256` while the minimap HUD is live,
/// `Main.cs:47007`).
const EQUIP_BASE_Y: f32 = 174.0;
/// `Main.cs:42233,42235-42238`: `num21 = 950`; below it a `>= 10`-slot stack is
/// pulled up by `(int)(56 * inventoryScale * (num19 - 9))`.
const EQUIP_COLLAPSE_SCREEN_H: f32 = 950.0;
/// `Main.cs:42462`: `num35 = 4` — the extra offset of the accessory rows.
const EQUIP_ROW_SHIFT: f32 = 4.0;
/// `Main.cs:42309`: `r.Y = num24 + m * 47`.
const MISC_PITCH: f32 = 47.0;
/// `Main.cs:43485-43486`: `num = 448`, `num2 = 258` (pivot `(0, 0)`).
const TRASH_X: f32 = 448.0;
const TRASH_Y: f32 = 258.0;
/// `Main.cs:2549`: `Main.inventoryBack = new Color(220, 220, 220, 220)` — the
/// static initializer. Kept as the tests' known baseline; the live draws read
/// the pulsing `inv_back` parameter (K1-2).
#[cfg(test)]
const INVENTORY_BACK: [f32; 4] = [220.0 / 255.0; 4];
/// `Main.cs:42842-42864`: the Coins/Ammo labels are width-fitted to their
/// English originals — `num66 = MeasureString("Coins").X /
/// MeasureString(Lang.inter[26]).X`. The port measures with the same
/// `MouseText` font the label is drawn with (K1-17).
fn label_width_ratio(
    r: &SpriteRenderer,
    lookups: &assets::Lookups,
    english: &str,
    localized: &str,
) -> f32 {
    let base = text::hud_text_width(r, lookups, english, 1.0);
    let current = text::hud_text_width(r, lookups, localized, 1.0);
    if current > 0.0 {
        base / current
    } else {
        1.0
    }
}

/// `Main.cs:42845,42863`: `y = 84 + (v2.Y - v2.Y * num66) / 2`, where `v2`
/// is the English label's measured height (`MeasureString(english).Y`, with
/// the glyph `Padding.Height` floor — A08-0390).
fn label_fit_y(lookups: &assets::Lookups, english: &str, ratio: f32) -> f32 {
    let h = text::ui_font_text_height(lookups, english, 1.0)
        .unwrap_or_else(|| text::line_height(lookups));
    84.0 + (h - h * ratio) * 0.5
}

/// `Main.cs:42102`/`:42845`/`:42863`: the inventory/coin/ammo labels are
/// `new Color(mouseTextColor, ×4)` — every channel, alpha included, pulses.
pub(crate) fn label_color(pulse: super::UiPulse) -> [f32; 4] {
    [pulse.text; 4]
}

/// `UI/ChestUI.cs:154-156`: the chest/bank title is
/// `White * (1 - (255 - mouseTextColor)/255 * 0.5)` in XNA byte space (each
/// `Color * float` truncates the channel to a byte) with `A = 255` — RGB
/// 222..255, opaque (unlike the inventory labels). K1-16 review fix;
/// A08-0310 byte truncation.
pub(crate) fn chest_label_color(pulse: super::UiPulse) -> [f32; 4] {
    chest::text_pulse_color(pulse, false)
}

/// `Main.ChestOrShopUIVisible` (`Main.cs:3151-3165`): the modern crafting UI
/// (`NewCraftingUI.Visible`; `Main.PipsUseGrid` has no port field) hides the
/// chest/shop shift entirely; otherwise any non-`-1` `player.chest` (the banks
/// `-2..-5`) is visible, else an open shop. Used for the trash/button shift.
pub fn chest_or_shop_ui_visible(chest: i32, shop_open: bool, crafting_open: bool) -> bool {
    if crafting_open {
        return false; // `NewCraftingUI.Visible || Main.PipsUseGrid`
    }
    if chest == crate::bank::CHEST_CLOSED {
        return shop_open; // `Main.npcShop > 0`
    }
    true
}

/// The raw `chest != -1 || npcShop > 0` gate the quick-stack/sort row reads
/// (`Main.cs:42930`'s `chest == -1 && npcShop == 0`), independent of the
/// crafting-visibility early-return.
pub fn chest_or_shop_open(chest: i32, shop_open: bool) -> bool {
    chest != crate::bank::CHEST_CLOSED || shop_open
}
/// Fallback cell size when `Inventory_Back` is absent (`ItemSlot.cs:2499` uses
/// `TextureAssets.InventoryBack.Size()`; the retail sheet is 52x52).
const SLOT_FALLBACK_PX: f32 = 52.0;

/// The reforge menu's input-slot hit box (`Main.cs:42767`):
/// `mouseX >= num51 && mouseX <= num51 + InventoryBack.Width() * inventoryScale`
/// and the same for Y with `num52`, where `num51 = 50`, `num52 = 270`
/// (`Main.cs:42674-42675`) and `inventoryScale = 0.85` (`Main.cs:42103`, restored
/// at `Main.cs:42674-42767` before the reforge block). The C# compares are inclusive on the
/// right/bottom. Neither coordinate rides `Main.mH` — the reforge block uses the
/// literal `(50, 270)`; `mH` only shifts the equipment column's `num20`
/// (`Main.cs:42232`). `cell` is the `Inventory_Back` width (52 px retail).
pub(crate) fn reforge_slot_hit(mouse: Vec2, cell: f32) -> bool {
    let (x, y) = (50.0_f32, 270.0_f32); // `Main.cs:42674-42675`
    mouse.x >= x
        && mouse.x <= x + cell * INVENTORY_SCALE
        && mouse.y >= y
        && mouse.y <= y + cell * INVENTORY_SCALE
}

/// The reforge button's hit box (`Main.cs:42733-42735`): the centre is
/// `(num59, num60) = (num51 + 70, num52 + 40) = (120, 310)` and the test is the
/// STRICT `mouseX > num59 - 15 && mouseX < num59 + 15` (and Y), i.e. the open
/// interval `(105, 135) x (295, 325)`. Like the slot it does not ride `Main.mH`.
pub(crate) fn reforge_button_hit(mouse: Vec2) -> bool {
    let (cx, cy) = (120.0_f32, 310.0_f32); // `Main.cs:42733-42734`
    mouse.x > cx - 15.0 && mouse.x < cx + 15.0 && mouse.y > cy - 15.0 && mouse.y < cy + 15.0
}

/// `Main.cs:42470-42471`: `CanDemonHeartAccessoryBeShown()` and
/// `CanMasterModeAccessoryBeShown()` — now LIVE per-player reads
/// (`Player.cs:4276-4292`, W4-g87): the Demon Heart's `extraAccessory` +
/// expert unlock, or a stored item in `armor[8]`/`armor[18]`/`dye[8]`, shows
/// the row; master mode is unported so slot 9 shows only while occupied.
/// The pair rides every column loop (`Main.cs:42487,42564,42597`) and the
/// row count (`num19`, `:42231`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ExtraAccessoryShow {
    /// `flag4` — the Demon Heart row (armor 8 / vanity 18 / dye 8).
    pub demon_heart: bool,
    /// `flag5` — the master-mode row (armor 9 / vanity 19 / dye 9).
    pub master: bool,
    /// `flag6`/`flag7`/`flag8` — `IsItemSlotUnlockedAndUsable(8)`/`(9)`
    /// (`Main.cs:42492`/`:42567`/`:42600`): a shown-but-locked row draws the
    /// dim background and refuses the interact (`:42543`'s `flag6 ||
    /// Main.mouseItem.IsAir`). Both bits are the same per-slot value across
    /// the three columns (the C# re-reads the same fn per loop).
    pub slot8_unlocked: bool,
    pub slot9_unlocked: bool,
}

impl ExtraAccessoryShow {
    /// The per-frame snapshot off the local player (`Main.LocalPlayer`,
    /// `Main.cs:42470-42471` + the per-loop `flag6/7/8` reads). No player
    /// (the front end) shows neither and keeps the plain background.
    pub fn of(player: Option<&crate::player::Player>) -> Self {
        match player {
            Some(p) => Self {
                demon_heart: p.can_demon_heart_accessory_be_shown(),
                master: p.can_master_mode_accessory_be_shown(),
                slot8_unlocked: p.is_item_slot_unlocked_and_usable(8),
                slot9_unlocked: p.is_item_slot_unlocked_and_usable(9),
            },
            None => Self {
                slot8_unlocked: true,
                slot9_unlocked: true,
                ..Self::default()
            },
        }
    }

    /// `Player.GetAmountOfExtraAccessorySlotsToShow` (`Player.cs:4294-4306`).
    pub fn count(self) -> i32 {
        i32::from(self.demon_heart) + i32::from(self.master)
    }

    /// The column loops' skip test (`Main.cs:42487`/`:42564`/`:42597`):
    /// `idx` is the loop variable in each column's own index space
    /// (armor 0..9, vanity 10..19, dye 0..9).
    fn hides(self, idx: usize) -> bool {
        (matches!(idx, 8 | 18) && !self.demon_heart) || (matches!(idx, 9 | 19) && !self.master)
    }

    /// `IsItemSlotUnlockedAndUsable(idx)` for the drawn row (`Main.cs:42492`
    /// `flag6` / `:42567` `flag7` / `:42600` `flag8`); every other row is
    /// unlocked (the port's slot-9 master lock folds into `slot9_unlocked`).
    pub fn slot_unlocked(self, idx: usize) -> bool {
        match idx {
            8 | 18 => self.slot8_unlocked,
            9 | 19 => self.slot9_unlocked,
            _ => true,
        }
    }
}

/// `Main.cs:42231`: `num19 = 8 + GetAmountOfExtraAccessorySlotsToShow()`.
pub(crate) const BASE_ACCESSORY_SLOTS: i32 = 8;

/// `Main.EquipPage == 2`: the misc-equip / misc-dye page.
pub const EQUIP_PAGE_MISC: i32 = 2;
/// `EquipPage == 1` (`Main.cs:42456`): the NPC housing page.
const EQUIP_PAGE_HOUSING: i32 = 1;

/// `ItemSlot.LoadoutSlotColors` (`ItemSlot.cs:365-382`) — the three loadout
/// palettes (green / blue / red), each `[armor, vanity, dye]`.
/// `TryGetSlotColor` (`ItemSlot.cs:2807-2819`) maps context 8/10
/// (armour/accessory) to 0, 9/11 (vanity) to 1 and 12 (dye) to 2. A fresh
/// character is on loadout 0 (the green row).
const LOADOUT_SLOT_COLORS: [[[f32; 3]; 3]; 3] = [
    [
        [50.0 / 255.0, 106.0 / 255.0, 64.0 / 255.0],
        [46.0 / 255.0, 106.0 / 255.0, 98.0 / 255.0],
        [45.0 / 255.0, 85.0 / 255.0, 105.0 / 255.0],
    ],
    [
        [35.0 / 255.0, 106.0 / 255.0, 126.0 / 255.0],
        [50.0 / 255.0, 89.0 / 255.0, 140.0 / 255.0],
        [57.0 / 255.0, 70.0 / 255.0, 128.0 / 255.0],
    ],
    [
        [122.0 / 255.0, 63.0 / 255.0, 83.0 / 255.0],
        [104.0 / 255.0, 46.0 / 255.0, 85.0 / 255.0],
        [84.0 / 255.0, 37.0 / 255.0, 87.0 / 255.0],
    ],
];

/// `ItemSlot.GetColorByLoadout` (`ItemSlot.cs:2778-2792`): the equipment/vanity/dye
/// backgrounds are `Inventory_Back13` (a white sheet) tinted by
/// `loadoutColor * Main.inventoryBack`, lerped toward white by the loadout-change
/// flash (`num`, normally 0 once 30 frames have passed). Contexts without a loadout
/// colour keep `inventoryBack` unchanged. `flash` is the precomputed
/// `num * num * num` lerp factor (`Utils.Remap(timeSinceChange, 0, 30, 0.5, 0)`,
/// cubed; 0 when `FlashyEffectsInterface` is off or 30 frames have passed).
fn equip_tint(context: i32, inv_back: [f32; 4], loadout: usize, flash: f32) -> [f32; 4] {
    let idx = match context {
        8 | 10 => 0,
        9 | 11 => 1,
        12 => 2,
        _ => return inv_back,
    };
    // `ItemSlot.cs:2799-2805`: `TryGetSlotColor` returns `false` for an
    // out-of-range loadout index, so `GetColorByLoadout` keeps
    // `color = Color.White` (`:2780`) — the plain `inventoryBack` gradient,
    // no palette row. (Negative indexes cannot reach here: the caller's
    // `usize` field.)
    let c = LOADOUT_SLOT_COLORS
        .get(loadout)
        .map_or([1.0, 1.0, 1.0], |row| row[idx]);
    // A08-0334 / `ItemSlot.cs:2791`: `new Color(color.ToVector4() *
    // Main.inventoryBack.ToVector4())` — the `Color(Vector4)` ctor quantises
    // the product to bytes (clamp 0..1, `* 255` truncation), not a raw float.
    let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u8;
    let base: [u8; 4] = [
        q(c[0] * inv_back[0]),
        q(c[1] * inv_back[1]),
        q(c[2] * inv_back[2]),
        q(inv_back[3]),
    ];
    // `Color.Lerp(value, Color.White, num * num * num)` (`:2791`) in XNA's
    // byte space (`ui::color::lerp`).
    super::color::tint(super::color::lerp(base, [255; 4], flash))
}

/// `ItemSlot.TryGetSlotColor` (`ItemSlot.cs:2805-2833`) raw RGB for the
/// `Inventory_Back22` mouse-fit highlight (`ItemSlot.cs:2375-2379`: the palette
/// row's bytes REPLACE `color2`'s RGB, then `color4 *= 2f`; `color4.A =
/// color2.A`). Contexts 8/10 -> col 0, 9/11 -> col 1, 12 -> col 2; `None`
/// outside those or for an out-of-range loadout index (`TryGetSlotColor` false).
pub(crate) fn loadout_highlight_rgb(loadout: usize, context: i32) -> Option<[u8; 3]> {
    let col = match context {
        8 | 10 => 0,
        9 | 11 => 1,
        12 => 2,
        _ => return None,
    };
    let c = LOADOUT_SLOT_COLORS.get(loadout)?[col];
    Some([
        (c[0] * 255.0).round() as u8,
        (c[1] * 255.0).round() as u8,
        (c[2] * 255.0).round() as u8,
    ])
}

/// The loadout-change flash factor (`ItemSlot.cs:2786-2791`):
/// `num = Utils.Remap(timeForVisualEffects - lastChange, 0, 30, 0.5, 0)` (clamped),
/// then `num^3`. `Main.FlashyEffectsInterface` off forces 0. The C# static
/// starts at 0, so a fresh session flashes for its first 30 ticks; a
/// never-changed `NEG_INFINITY` stamp yields 0.
pub fn loadout_flash(last_change: f32, time_for_visuals: f32, flashy: bool) -> f32 {
    if !flashy || !last_change.is_finite() {
        return 0.0;
    }
    let elapsed = time_for_visuals - last_change;
    // `Utils.GetLerpValue(0, 30, elapsed, clamped: true)` then `Lerp(0.5, 0, t)`.
    let t = (elapsed / 30.0).clamp(0.0, 1.0);
    let num = 0.5 + (0.0 - 0.5) * t;
    num * num * num
}

// ---------------------------------------------------------------------------
// Hover result
// ---------------------------------------------------------------------------

/// The inventory panel a hovered slot belongs to; the controller maps this to the
/// tooltip item (plan Task 5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoverRef {
    /// Main 10x5 grid slot, `0..49`.
    Grid(usize),
    /// `Player.inventory[50..53]`, `0..3`.
    Coin(usize),
    /// `Player.inventory[54..57]`, `0..3`.
    Ammo(usize),
    /// The open bank's slot (`Player.bank[1..4]`, M3-STORE-1).
    Bank(usize),
    /// The transfer button row (M3-STORE-2): the `ChestUI.ButtonID` 0-3.
    BankButton(u8),
    /// `Player.armor[0..19]` (armour and accessories columns).
    Armor(usize),
    /// `Player.dye[0..9]`.
    Dye(usize),
    /// `Player.miscEquips[0..4]`.
    MiscEquip(usize),
    /// The accessory "hide the visuals" tick next to `Player.armor[i]`
    /// (`Main.cs:42518-42538`). Carries the armour index, `3..=9`.
    HideAccessory(usize),
    /// The misc-equip page's pet/light tick (`Main.cs:42312-42342`), rows 0/1.
    HideMisc(usize),
    /// The misc-equip page's super-cart tick (`Main.cs:42344-42369`), row 2.
    SuperCart,
    /// `Player.miscDyes[0..4]`.
    MiscDye(usize),
    /// The quick-stack-all button (`Main.cs:42930-42965`, W4-g21 batch 3).
    QuickStackButton,
    /// The sort-inventory button (`Main.cs:42967-42995`, W4-g21 batch 3).
    SortButton,
    /// `Player.trashItem`.
    Trash,
}

/// What the pointer is over after the panels were laid out.
#[derive(Clone, Copy, Debug)]
pub struct InventoryHit {
    pub hovered: Option<HoverRef>,
    /// `(x, y)` to pass to `chrome::draw_defense_counter`, i.e. the armour column
    /// origin and the `num35` defence row's `y` (`Main.cs:42462-42475`,
    /// `:42510-42513`, where `num37 == num35`): normally the last accessory row,
    /// one row up when `_settingsButtonIsPushedToSide` moved the Settings button
    /// beside the column (`:46745-46752`). `None` on the misc page, where the
    /// counter is not drawn.
    pub defense_anchor: Option<(f32, f32)>,
    /// The hovered housing cell as `(head, npc)` (`Main.cs:43148-43152`) — the
    /// tooltip layer turns it into a name (`housing::label`). Copy-friendly, so
    /// the hit stays `Copy`.
    pub housing: Option<(usize, Option<usize>)>,
    /// `Main.hidePVPAndTeamIcons` (`Main.cs:43142-43145`) — set by the housing
    /// page once its columns reach the PVP icons. The live draw does NOT read
    /// this field: [`crate::app::App::pvp_icon_state`] recomputes the same
    /// gesture from this module's housing layout, because `Main.DrawPVPIcons`
    /// runs before the housing walk (`Main.cs:43789-43796`, a13-mod-05-4).
    pub hide_pvp_icons: bool,
    /// The misc page's hovered buff slot (`DrawBuffIcon`'s `drawBuffText`,
    /// `Main.cs:42423-42434`): the name/tooltip block draws from it. `None`
    /// on every other page and off the grid.
    pub buff_hover: Option<usize>,
    /// The quick-stack/sort buttons' hover-edge tick count (`DoStatefulTickSound`,
    /// `Main.cs:42963/42988` → `:3456`): the caller plays this many `Menu_Tick`
    /// cues after the draw (the audio borrow stays with the chest panel during
    /// the call, W4-g21 batch 3).
    pub hover_ticks: u32,
    /// The hovered loadout button (`Main.DrawLoadoutButtons`' `state`,
    /// `Main.cs:43033-43089`), -1 = none. Drives the `DoStatefulTickSound` 12
    /// cue and the `UI.LoadoutN` mouse text.
    pub loadout_hover: i32,
}

impl Default for InventoryHit {
    fn default() -> Self {
        Self {
            hovered: None,
            defense_anchor: None,
            housing: None,
            hide_pvp_icons: false,
            buff_hover: None,
            hover_ticks: 0,
            // A08-0129 / `Main.cs:43054`: `int state = -1`. `DrawLoadoutButtons`
            // only runs on the equipment page (`:42483`), so the housing/misc
            // pages must leave this at -1 instead of claiming "Loadout 1".
            loadout_hover: -1,
        }
    }
}

// ---------------------------------------------------------------------------
// Pure geometry (unit-tested)
// ---------------------------------------------------------------------------

/// `Main.cs:42112-42113`: a grid cell's top-left, `(int)(20 + n*56*scale)`.
fn grid_pos(i: usize, j: usize, scale: f32) -> Vec2 {
    Vec2::new(
        (GRID_PIVOT + i as f32 * GRID_PITCH * scale) as i32 as f32,
        (GRID_PIVOT + j as f32 * GRID_PITCH * scale) as i32 as f32,
    )
}

/// `Main.cs:42850,42868`: `(int)(85 + row*56*scale + 20)` — coins and ammo share
/// the row formula.
fn coin_ammo_y(row: usize, scale: f32) -> f32 {
    (85.0 + row as f32 * GRID_PITCH * scale + 20.0) as i32 as f32
}

/// The three right-anchored equipment columns (`EquipPage == 0`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EquipColumn {
    /// Armour + accessories, `Player.armor[0..9]`.
    Armor,
    /// Vanity set, `Player.armor[10..19]`.
    Vanity,
    /// Dyes, `Player.dye[0..9]`.
    Dye,
}

/// `Main.cs:42493,42568,42601`: `screenWidth - 64 - 28 - 47*k`.
fn equip_column_x(column: EquipColumn, screen_w: f32) -> f32 {
    match column {
        // `Main.cs:42493`: `Main.screenWidth - 64 - 28`.
        EquipColumn::Armor => screen_w - 92.0,
        // `Main.cs:42568`: `Main.screenWidth - 64 - 28 - 47`.
        EquipColumn::Vanity => screen_w - 139.0,
        // `Main.cs:42601`: `Main.screenWidth - 64 - 28 - 47 - 47`.
        EquipColumn::Dye => screen_w - 186.0,
    }
}

/// `Main.cs:42232-42239`: `num20 = 174 + Main.mH`, including the
/// `screenHeight < 950 && n >= 10` collapse (dead at 1600x900 with `n = 8`,
/// kept for fidelity). `m_h` is `Main.mH` (`Main.cs:42232`) — `256` while the
/// minimap HUD is live (`Main.cs:47007`), `0` otherwise.
fn equip_base_y(screen_h: f32, m_h: f32, n: i32, scale: f32) -> f32 {
    let mut y = EQUIP_BASE_Y + m_h;
    if screen_h < EQUIP_COLLAPSE_SCREEN_H && n >= 10 {
        // `num20 -= (int)(56f * Main.inventoryScale * (float)(num19 - 9));`
        y -= (GRID_PITCH * scale * (n - 9) as f32) as i32 as f32;
    }
    y
}

/// `Main.cs:42494,42497`: `(int)(num20 + row*56*scale)`, `+4` for the lower
/// block (`num38 > 2` / `num44 > 12` / `num47 > 2`, `Main.cs:42462`).
fn equip_row_y(base_y: f32, row: usize, lower: bool, scale: f32) -> f32 {
    let y = (base_y + row as f32 * GRID_PITCH * scale) as i32;
    (y + if lower { EQUIP_ROW_SHIFT as i32 } else { 0 }) as f32
}

/// `Main.cs:42309`: `r.Y = num24 + m * 47` (integer arithmetic, no truncation).
fn misc_row_y(base_y: f32, m: usize) -> f32 {
    base_y + m as f32 * MISC_PITCH
}

/// The misc page's buff grid (`Main.cs:42397-42416`): the rows per column
/// (`num29 = 3`, `+1` per `630`/`680`/`730` threshold shifted by
/// `260 * (mapStyle == 1)`) and the grid's top-left (`num23 = screenWidth - 92
/// + 8`, `num24 = num20 + 247`). Shared by the draw and
/// [`misc_buff_slot_at`] so the icon rects cannot drift.
pub(crate) fn misc_buff_grid(screen: Vec2, base_y: f32, map_style: i32) -> (usize, Vec2) {
    let map_shift = if map_style == 1 { 260.0 } else { 0.0 }; // `num30`
    let mut rows = 3usize; // `num29 = 3`
    for threshold in [630.0f32, 680.0, 730.0] {
        if screen.y > threshold + map_shift {
            rows += 1;
        }
    }
    (rows, Vec2::new(screen.x - 84.0, base_y + 247.0))
}

/// The misc page's buff icon under `mouse` — `DrawBuffIcon`'s strict inside
/// test (`Main.cs:44474`: `mouseX > x && mouseX < x + width && …`) over the
/// grid [`misc_buff_grid`] lays out, skipping empty `buffType` slots. The C#
/// sets `player.mouseInterface` there (`:44489`), so
/// `App::mouse_interface_now` reads this too. `slot` indexes `Player.buffType`.
pub(crate) fn misc_buff_slot_at(
    lookups: &assets::Lookups,
    buffs: &[i32; crate::buffs::MAX_BUFFS],
    screen: Vec2,
    base_y: f32,
    map_style: i32,
    mouse: Vec2,
) -> Option<usize> {
    let (rows, origin) = misc_buff_grid(screen, base_y, map_style);
    let mut drawn = 0usize;
    for (i, &bt) in buffs.iter().enumerate() {
        if bt == 0 {
            continue;
        }
        let x = origin.x + (drawn / rows) as f32 * -46.0;
        let y = origin.y + (drawn % rows) as f32 * 46.0;
        drawn += 1;
        // The icon's own box (`TextureAssets.Buff[num]`), the 32 px grey
        // stand-in when the sheet is not extracted (`resources::draw_buff_icon`).
        let (w, h) = lookups
            .buff_icons
            .get(&(bt as u16))
            .map_or((32.0, 32.0), |r| (r.width as f32, r.height as f32));
        if mouse.x > x && mouse.x < x + w && mouse.y > y && mouse.y < y + h {
            return Some(i);
        }
    }
    None
}

/// The accessory "hide the visuals" tick (`Main.cs:42518-42547`):
///
/// ```csharp
/// int num41 = Main.screenWidth - 58;
/// int num42 = (int)((float)(num20 - 2) + (float)(num37 * 56) * Main.inventoryScale);
/// ... if (num38 > 2) { num40 += num33; num42 += num33; }
/// ```
///
/// `row` is the drawn row index (`num37`, which skips the un-unlocked slots) and
/// `lower` the `num38 > 2` shift — the same pair `equip_row_y` takes, but the
/// `- 2` is applied **before** the truncation, so the tick and its slot can
/// differ by a pixel.
pub fn tick_pos(screen_w: f32, base_y: f32, row: usize, lower: bool) -> Vec2 {
    let y = (base_y - 2.0 + row as f32 * GRID_PITCH * INVENTORY_SCALE) as i32 as f32;
    Vec2::new(
        screen_w - 58.0,
        y + if lower { EQUIP_ROW_SHIFT as i32 as f32 } else { 0.0 },
    )
}

/// `rectangle.Contains(new Point(Main.mouseX, Main.mouseY))`
/// (`Main.cs:42523`): the tick sheet is **not** scaled, so the box is its native
/// size, and `Rectangle.Contains` excludes the right/bottom edges.
pub fn tick_rect(pos: Vec2, tick: (f32, f32)) -> [f32; 4] {
    [pos.x, pos.y, tick.0, tick.1]
}

fn in_tick(mouse: Vec2, rect: [f32; 4]) -> bool {
    mouse.x >= rect[0]
        && mouse.x < rect[0] + rect[2]
        && mouse.y >= rect[1]
        && mouse.y < rect[1] + rect[3]
}

/// `Main.cs:42232`: the equipment columns' origin, `174 + Main.mH` shifted up
/// while the screen is too short for the full column (`equip_base_y`).
/// `extra` is the LIVE `GetAmountOfExtraAccessorySlotsToShow()` pair.
pub fn equip_page_base_y(screen_h: f32, m_h: f32, extra: ExtraAccessoryShow) -> f32 {
    equip_base_y(
        screen_h,
        m_h,
        BASE_ACCESSORY_SLOTS + extra.count(),
        INVENTORY_SCALE,
    )
}

/// `Main.DrawDefenseCounter`'s `(inventoryX, inventoryY)` anchor
/// (`Main.cs:43235`, called at `:42510-42513` with `num42 = screenWidth - 64 -
/// 28` and `num43 = (int)(num20 + lastRow*56*inventoryScale)` plus the 4 px
/// lower-block shift): the armour column x and the defence counter's row,
/// including the `_settingsButtonIsPushedToSide` row drop (`:42468-42475`).
/// Shared by the inventory draw (`InventoryHit::defense_anchor`) and
/// `App::mouse_interface_now`'s shield-hover claim (A08-0022).
pub(crate) fn defense_anchor(
    screen: Vec2,
    m_h: f32,
    player_dead: bool,
    extra: ExtraAccessoryShow,
) -> (f32, f32) {
    let base_y = equip_page_base_y(screen.y, m_h, extra);
    let armor_x = equip_column_x(EquipColumn::Armor, screen.x);
    let mut last_row = (BASE_ACCESSORY_SLOTS + extra.count() - 1) as usize;
    let (_pos, settings_pushed_to_side) = super::ingame_options::settings_button_pos(
        screen,
        m_h,
        player_dead,
        false,
        extra.count(),
        false,
    );
    if settings_pushed_to_side {
        last_row = last_row.saturating_sub(1);
    }
    (armor_x, equip_row_y(base_y, last_row, true, INVENTORY_SCALE))
}

/// Every accessory tick of the equipment page as `(Player.armor index, rect)`,
/// in the order `ItemSlot.Draw` lays the column out — `Main.cs:42518-42547`'s
/// `num41/num42` for the `num38 > 2` slots only (armour slots 0..2 carry none).
pub fn accessory_tick_rects(
    screen: Vec2,
    base_y: f32,
    tick: (f32, f32),
    extra: ExtraAccessoryShow,
) -> Vec<(usize, [f32; 4])> {
    let mut out = Vec::new();
    let mut row = 0usize;
    for idx in 0..10usize {
        if extra.hides(idx) {
            continue;
        }
        if idx > 2 {
            // `num38 > 2`: the accessories are the `lower` rows (`num33 = 4`).
            out.push((idx, tick_rect(tick_pos(screen.x, base_y, row, true), tick)));
        }
        row += 1;
    }
    out
}

/// `Main.cs:42518-42547`: a press on an accessory tick flips
/// `Player.hideVisibleAccessory[i]` (and nothing else — the tick is checked
/// before the slot, and the vanilla's `Main.mouseItem.IsAir` gate keeps it inert
/// while the cursor holds a stack).
pub fn accessory_tick_click(
    screen: Vec2,
    base_y: f32,
    mouse: Vec2,
    tick: (f32, f32),
    mouse_air: bool,
    extra: ExtraAccessoryShow,
) -> Option<usize> {
    if !mouse_air {
        return None;
    }
    accessory_tick_rects(screen, base_y, tick, extra)
        .into_iter()
        .find(|(_, r)| in_tick(mouse, *r))
        .map(|(i, _)| i)
}

/// `Main.cs:42312`: the misc tick box sits at `(r.Left + 34, r.Top - 2)` in
/// the slot's NATIVE tick size (`Rectangle.Contains` — half-open edges).
pub fn misc_tick_pos(screen_w: f32, base_y: f32, m: usize) -> Vec2 {
    let x = screen_w - 92.0; // `Main.cs:42263`
    Vec2::new(x + 34.0, misc_row_y(base_y, m) - 2.0)
}

/// `Main.cs:42351-42352`: the super-cart tick box recentres on the pet tick's
/// box — `r2 = (X + W/2, Y + H/2, W, H)` then `Offset(-W/2, -H/2)`. The two
/// integer half-width offsets cancel exactly, so the box lands on the same
/// `(r.Left + 34, r.Top - 2)` anchor as the pet/light ticks (row 2).
pub fn super_cart_tick_pos(screen_w: f32, base_y: f32, _tick: (f32, f32)) -> Vec2 {
    misc_tick_pos(screen_w, base_y, 2)
}

/// `Main.cs:42311-42312` + `:42344-42353`: the super-cart hover box is the
/// `InventoryTickOn` `r2` built before the `Extra[255]/[256]` sprite swap —
/// the `flag2` arm only recentres it (`:42351-42352`, integer half-offsets
/// cancel) and draws `value2` at `r2.TopLeft()` (`:42388`), never resizing.
pub fn super_cart_tick_hit(mouse: Vec2, pos: Vec2, tick: (f32, f32)) -> bool {
    in_tick(mouse, tick_rect(pos, tick))
}

/// The misc-page tick hit (`Main.cs:42314-42369`), in the C#'s order: the
/// pet/light tick first (rows 0/1, `num25 != -1`), then the super-cart tick
/// (row 2, `flag2 = unlockedSuperCart`). Returns `(row, super_cart)`.
/// `mouse_air` gates both (`Main.mouseItem.IsAir`, `:42314/:42344`).
pub fn misc_tick_click(
    screen_w: f32,
    base_y: f32,
    mouse: Vec2,
    tick: (f32, f32),
    mouse_air: bool,
    unlocked_super_cart: bool,
) -> Option<(usize, bool)> {
    if !mouse_air {
        return None;
    }
    for m in 0..2usize {
        if in_tick(mouse, tick_rect(misc_tick_pos(screen_w, base_y, m), tick)) {
            return Some((m, false));
        }
    }
    if unlocked_super_cart
        && super_cart_tick_hit(mouse, super_cart_tick_pos(screen_w, base_y, tick), tick)
    {
        return Some((2, true));
    }
    None
}

/// `Main.cs:42930-42965`: the quick-stack-all button at `(498, 244)` in the
/// `ChestStack[0]` sheet's native size; the hover box is inclusive on every
/// edge (`mouseX >= num79 && mouseX <= num79 + num81`, `:42939`). The sheet
/// fallback is 30x30 (the retail `UI/ChestStack_0` cell).
pub fn quick_stack_button_hit(mouse: Vec2, size: (f32, f32)) -> bool {
    let (x, y) = (498.0, 244.0); // `Main.cs:42933-42934`
    mouse.x >= x && mouse.x <= x + size.0 && mouse.y >= y && mouse.y <= y + size.1
}

/// `Main.cs:42967-42995`: the sort-inventory button at `(534, 244)`, a fixed
/// 30x30 box (`num86 = num87 = 30`, `:42972-42973`), inclusive edges (`:42976`).
pub fn sort_button_hit(mouse: Vec2) -> bool {
    let (x, y) = (534.0, 244.0); // `Main.cs:42970-42971`
    mouse.x >= x && mouse.x <= x + 30.0 && mouse.y >= y && mouse.y <= y + 30.0
}

/// `Main.cs:42539`: `mouseX >= x && mouseX <= x + W*scale && mouseY >= y &&
/// mouseY <= y + H*scale`, with `cell = W = H`. Inclusive on the right/bottom
/// edges too — unlike `ui::in_rect`'s `Rectangle.Contains` (exclusive
/// right/bottom), so the inventory keeps its own comparison instead of the
/// shared helper.
fn hit_test(mouse: Vec2, x: f32, y: f32, scale: f32, cell: f32) -> bool {
    mouse.x >= x && mouse.x <= x + cell * scale && mouse.y >= y && mouse.y <= y + cell * scale
}

/// `Main.cs:42261,42370`: the misc (-equip/-dye) page builds
/// `Rectangle(0, 0, (int)(W*scale), (int)(H*scale))` and tests
/// `r.Contains(value)` — an **int-truncated, half-open** box (exclusive
/// right/bottom), unlike the equipment page's inclusive float test
/// (`:42539` → [`hit_test`]).
fn misc_hit(mouse: Vec2, x: f32, y: f32, cell: f32) -> bool {
    let c = (cell * INVENTORY_SCALE) as i32 as f32;
    mouse.x >= x && mouse.x < x + c && mouse.y >= y && mouse.y < y + c
}

/// `ChatManager.DrawColorCodedStringWithShadow` (`ChatManager.cs:333-353`): the
/// four `±1.5` px black copies then the text — `UI/ChestUI.cs:159` (title) and
/// `:240` (buttons). The same helper is private to `ui/chest.rs` and
/// `ui/crafting.rs`; the shared `text.rs` version is a cleanup outside this
/// cluster's file scope.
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

/// The equipment cell under `mouse` as `(context, index)` — the three
/// right-hand columns of `Main.DrawInventory`'s armour block (`Main.cs:42485-42617`:
/// `Player.armor[0..9]` ctx 8/10, `armor[10..19]` ctx 9/11, `dye[0..9]` ctx 12)
/// and the misc page's two columns (`:42258-42376`: `miscEquips` ctx 16-20,
/// `miscDyes` ctx 33). `index` is the array index the C# passes to
/// `ItemSlot.Handle`. The draw pass hovers with this geometry and the click pass
/// resolves the same cell, so the two copies cannot drift.
///
/// The housing page (`EquipPage == 1`) owns its own cells (`housing::hover`).
pub(crate) fn equip_cell_at(
    mouse: Vec2,
    screen: Vec2,
    m_h: f32,
    equip_page: i32,
    cell: f32,
    extra: ExtraAccessoryShow,
) -> Option<(i32, usize)> {
    let base_y = equip_base_y(
        screen.y,
        m_h,
        BASE_ACCESSORY_SLOTS + extra.count(),
        INVENTORY_SCALE,
    );
    if equip_page == EQUIP_PAGE_MISC {
        // `Main.cs:42263,42276`: misc equips at `screenWidth - 92`, misc dyes
        // one 47 px pitch left.
        let misc_x = screen.x - 92.0;
        // `Main.cs:42282-42308`: context per misc-equip row.
        const MISC_CONTEXT: [i32; crate::inv::MISC] = [19, 20, 18, 17, 16];
        for l in 0..2usize {
            let x = misc_x - l as f32 * MISC_PITCH;
            for m in 0..crate::inv::MISC {
                let y = misc_row_y(base_y, m);
                if misc_hit(mouse, x, y, cell) {
                    return Some(if l == 0 { (MISC_CONTEXT[m], m) } else { (33, m) });
                }
            }
        }
        return None;
    }
    if equip_page == EQUIP_PAGE_HOUSING {
        return None;
    }
    let armor_x = equip_column_x(EquipColumn::Armor, screen.x);
    let vanity_x = equip_column_x(EquipColumn::Vanity, screen.x);
    let dye_x = equip_column_x(EquipColumn::Dye, screen.x);
    // `Main.cs:42485-42556`: `Player.armor[0..9]` (context 8, 10 below row 2).
    let mut row = 0usize;
    for idx in 0..10usize {
        if extra.hides(idx) {
            continue;
        }
        let y = equip_row_y(base_y, row, idx > 2, INVENTORY_SCALE);
        if hit_test(mouse, armor_x, y, INVENTORY_SCALE, cell) {
            return Some((if idx > 2 { 10 } else { 8 }, idx));
        }
        row += 1;
    }
    // `Main.cs:42562-42589`: `Player.armor[10..19]` (context 9, 11 below row 2).
    row = 0;
    for idx in 10..20usize {
        if extra.hides(idx) {
            continue;
        }
        let y = equip_row_y(base_y, row, idx > 12, INVENTORY_SCALE);
        if hit_test(mouse, vanity_x, y, INVENTORY_SCALE, cell) {
            return Some((if idx > 12 { 11 } else { 9 }, idx));
        }
        row += 1;
    }
    // `Main.cs:42595-42617`: `Player.dye[0..9]` (context 12).
    row = 0;
    for idx in 0..crate::inv::DYE {
        if extra.hides(idx) {
            continue;
        }
        let y = equip_row_y(base_y, row, idx > 2, INVENTORY_SCALE);
        if hit_test(mouse, dye_x, y, INVENTORY_SCALE, cell) {
            return Some((12, idx));
        }
        row += 1;
    }
    None
}

/// One coin/ammo cell through the shared draw path: the favorited arm swaps the
/// gold sheet, everything else keeps `Main.inventoryBack`.
fn draw_row_slot(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    item: &crate::item::ItemSlot,
    x: f32,
    y: f32,
    context: i32,
    scale: f32,
    favored: bool,
    pulse: super::UiPulse,
    inv_back: [f32; 4],
    grid_glow: Option<(i32, f32)>,
    coin_slot: &mut super::coin_slot::CoinSlotState,
    vanilla_slot: i32,
    mouse_air: bool,
    mouse_is_dye: bool,
    blocked: Option<([f32; 4], f32)>,
) {
    if favored {
        slot::draw_slot_favorited(
            r, lookups, item, x, y, context, -1, false, scale, inv_back,
            pulse,
            Some(coin_slot), vanilla_slot, mouse_air, mouse_is_dye, blocked,
        );
    } else {
        slot::draw_slot_grid_glow(
            r, lookups, item, x, y, context, -1, false, scale, inv_back,
            pulse, grid_glow,
            Some(coin_slot), vanilla_slot, mouse_air, mouse_is_dye, blocked,
        );
    }
}

/// The ctx-1 (coin) and ctx-2 (ammo) cells as `(context, index)`:
/// `Main.cs:42847-42877` draws the four coins at x 497 and the four ammo cells
/// at x 534, both `inventoryScale` 0.6 with the shared `coin_ammo_y` rows. The
/// draw pass hovers with this and the click pass resolves the same cell, so the
/// two geometry copies cannot drift.
pub(crate) fn coin_ammo_hit(mouse: Vec2, cell: f32) -> Option<(i32, usize)> {
    for k in 0..crate::inv::COINS {
        if hit_test(mouse, 497.0, coin_ammo_y(k, COIN_SCALE), COIN_SCALE, cell) {
            return Some((1, k));
        }
    }
    for k in 0..crate::inv::AMMO {
        if hit_test(mouse, 534.0, coin_ammo_y(k, AMMO_SCALE), AMMO_SCALE, cell) {
            return Some((2, k));
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Draw
// ---------------------------------------------------------------------------

/// `Main.DrawInventory`: the inventory panels (grid, coins, ammo, equipment,
/// misc equips, trash) and their labels. `mouse` resolves the hovered slot.
/// `m_h` is `Main.mH` (`Main.cs:42232`) — the equipment/misc pages sit at
/// `174 + m_h`.
#[allow(clippy::too_many_arguments)]
pub fn draw(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    screen: Vec2,
    inventory: &[ItemSlot; INV],
    favorites: &[usize],
    equip: &EquipSlots,
    selected: usize,
    equip_page: i32,
    npcs: &[crate::npc::Npc],
    mouse: Vec2,
    m_h: f32,
    bank: Option<(&[ItemSlot], i32)>,
    // W4-g56 — the void vault's per-slot favorite bits (`Item.favorited`
    // on `bank4.item`, the `.plr` bools `Player.cs:55495`): context 32's
    // favorited arm swaps to `Inventory_Back19` (`ItemSlot.cs:2155-2158`).
    // `None` for the other banks (their slots cannot favorite).
    bank_favorites: Option<&[bool; crate::bank::BANK_SLOTS]>,
    // `ChestUI.ButtonScale`/`ButtonHovered` (`UI/ChestUI.cs:43-45`) — the ONE
    // static pair both ChestUI panels animate (the world chest's draw reads it
    // through `chest::PanelState`; the bank row below animates it here). The
    // transfer buttons are ids 0-4 in both panels (`UI/ChestUI.cs:190-233`).
    bank_scales: &mut [f32; chest::BUTTON_COUNT],
    bank_hovered: &mut [bool; chest::BUTTON_COUNT],
    // W4-g56 — the chest-glow state (`ItemSlot.Draw:2314-2326`): the open
    // container's per-slot glow time/hue (contexts 4/32 here, 3 in the chest
    // panel). `None` outside the glow system's reach (the closed inventory).
    glow: Option<&crate::ui::glow::GlowState>,
    // `Main.cs:42930`: the raw `chest != -1 || npcShop > 0` gate for the
    // quick-stack/sort buttons.
    chest_or_shop: bool,
    // `Main.ChestOrShopUIVisible` (`Main.cs:3151-3165`, incl. the crafting
    // early-return): the trash/button shift (K1-18).
    trash_shifted: bool,
    // `Main.editChest` (`Main.cs:1848`) — the bestiary/emote buttons' +24 y
    // shift while the chest-rename editor is live (K1-1).
    edit_chest: bool,
    // `Player.hideVisibleAccessory` — the per-accessory visual-hide flags the
    // ticks beside the accessory column read and flip (`Main.cs:42518-42547`).
    hide: &[bool; 10],
    // `Main.mouseItem.IsAir`: every tick draw and hit is gated on it
    // (`Main.cs:42525`, `:42547`).
    mouse_air: bool,
    // `Main.cs:42470-42471`: the LIVE CanDemonHeart/CanMaster accessory-show
    // pair (`Player.cs:4276-4292`) — the slot-8 row joins the columns once
    // the Demon Heart unlock (or a stored item) shows it.
    extra: ExtraAccessoryShow,
    // `Player.hideMisc` + `Player.unlockedSuperCart`/`enabledSuperCart` — the
    // misc-page pet/light/super-cart ticks (`Main.cs:42312-42369`, W4-g21
    // batch 2 hosts 58/59).
    hide_misc: &[bool; 8],
    unlocked_super_cart: bool,
    enabled_super_cart: bool,
    // `Player.Settings.StackToChestsPreferredMode` — the quick-stack button's
    // frame (`Main.cs:42964`, W4-g21 batch 3 host 63).
    stack_to_chests_mode: u8,
    // `Main.allChestStackHover`/`inventorySortMouseOver` (`Main.cs:1398/:1400`):
    // the buttons' hover latches — the draw advances them via
    // `DoStatefulTickSound` (`:42963/:42988`); the hover-edge ticks are returned
    // in `InventoryHit::hover_ticks` for the caller to play (the audio borrow
    // stays with the chest panel during the call).
    all_chest_stack_hover: &mut bool,
    inventory_sort_hover: &mut bool,
    // `Player.CurrentLoadoutIndex` (`Player.cs:3207`) — the equipment-slot
    // palette + the loadout buttons' active frame (`Main.cs:42483,43033-43089`).
    current_loadout: usize,
    // The loadout-change flash factor (`ItemSlot.GetColorByLoadout:2786-2791`,
    // precomputed by `loadout_flash`).
    loadout_flash: f32,
    // `GetEffectiveArmor`/`GetEffectiveDye` (`Player.cs:5690-5764`): the
    // shared item + its source loadout for an AIR equip slot (the ghost icon
    // + the Extra_313-315 badge), `None` when the slot is live or unshared.
    // Computed by the caller from the Player.
    shared_armor: &[Option<(ItemSlot, usize)>; 20],
    shared_dye: &[Option<(ItemSlot, usize)>; 10],
    // The LIVE equip set's share word (`App.equip_share_flags`, bit i =
    // armor[i], bit 20+j = dye[j]) — a non-air favorited slot draws the
    // Extra_310-312 badge (`ItemSlot.cs:2485-2488` + `:2733-2739`).
    equip_share_flags: u32,
    // W4-g35: the item-slot glow clocks (`ItemSlot.cs:2891-2929`) — the
    // miscCounter/disco/global-time trio the glow tints read.
    pulse: super::UiPulse,
    // K1-2: `Main.inventoryBack` — the LIVE `invAlpha` byte colour
    // (`Main.cs:46923-46934`), replacing the static initializer value.
    inv_back: [f32; 4],
    // The `CoinSlot` machine (`ui/coin_slot.rs`) — `ItemSlot.Draw`'s
    // `CoinSlot.UpdateDrawState` (`ItemSlot.cs:2349`) feeds the grid/coin/
    // ammo/bank cells (W4-d122 S1-H-9 follow-up).
    coin_slot: &mut super::coin_slot::CoinSlotState,
    // `Main.mouseItem.dye > 0` — the dye-slot dim gate
    // (`GetDimSlotForMouseItem`, `ItemSlot.cs:1382`).
    mouse_is_dye: bool,
    // `Main.mouseItem` — `GetDimSlotForMouseItem` reads it for the armour rows
    // (`ItemSlot.cs:1373`); K1-4.
    mouse_item: &ItemSlot,
    // `Main.LocalPlayer` — the equip-validation dim needs its unlocked slots
    // and worn armour (`ItemSlot.cs:1373-1382`).
    player: Option<&crate::player::Player>,
    // `Main.buffAlpha` + the cancel seam (`Main.DrawBuffIcon`,
    // `Main.cs:44452-44513`): the misc-equip page's buff grid walks it
    // (`:42416-42431`), exactly like the HUD row does.
    buff_alpha: &mut [f32; crate::buffs::MAX_BUFFS],
    buff_removals: &mut Vec<usize>,
    // `Main.mouseRight && Main.mouseRightRelease` (`:44478`) — the grid's
    // right-click cancel request.
    buff_right_click: bool,
    // `vampireSeed` — the `TryGetBuffTime` sub-10 duration hides
    // (`Main.cs:44442`).
    vampire_seed: bool,
    // `Main.mapStyle` — the grid's rows-per-column thresholds add
    // `260 * (mapStyle == 1)` (`Main.cs:42402-42414`).
    map_style: i32,
    // `PlayerInput.IgnoreMouseInterface`: every `DrawInventory` slot probe
    // (`Main.cs:42116` grid, `:42853` coins, `:42871` ammo, `:42320/:42353`
    // misc ticks, `:42525/:42539/:42580/:42608` equipment, `:43494` trash,
    // `ChestUI.cs:378` bank) and the misc page's `DrawBuffIcon` hover/cancel
    // block (`Main.cs:44474`) are gated on it (A08-0130).
    ignore_mouse_interface: bool,
    // `Main.LocalPlayerHasPendingInventoryActions()` (`Main.cs:43731-43738`):
    // the quick-stack/sort buttons' hover gate (`:41842`/`:41878`) reads this,
    // NOT `Main.mouseItem.IsAir` (c0743).
    pending_inventory_actions: bool,
) -> InventoryHit {
    // `Main.DrawInventory`'s button pair (`Main.cs:42099-42100`):
    // `DrawBestiaryIcon` rides beside `DrawEmoteBubblesButton`. The bestiary
    // icon is drawn by `ui::mod` just before this call; the emote bubbles
    // button lives here — its draw call was missing entirely until §14
    // (`BUG_REPORT.md`: the button had a hitbox and a click handler but no
    // sprite, so it was invisible).
    bestiary::draw_emote_button(
        r,
        lookups,
        mouse,
        trash_shifted,
        edit_chest,
        ignore_mouse_interface,
        pending_inventory_actions,
    );

    // `ItemSlot.cs:2499`: cell = `InventoryBack.Size() * inventoryScale`.
    let cell = lookups
        .ui_back
        .map(|b| b.width as f32)
        .unwrap_or(SLOT_FALLBACK_PX);
    let mut hit = InventoryHit::default();
    // A08-0130 / `Main.cs:42116` (+ `:42853`, `:42871`, `:42320`, `:42353`,
    // `:42525`, `:43494`, `ChestUI.cs:378`): while
    // `PlayerInput.IgnoreMouseInterface` is set (using/reusing an item), none
    // of the slot/tick hover probes runs — no tooltip, no `mouseInterface`.
    let slot_hover = !ignore_mouse_interface;
    // K1-16: `new Color(Main.mouseTextColor, ...)` (`Main.cs:42102,42845,
    // 42863`) — the inventory labels pulse with `mouseTextColor` (190..255).
    let labels = label_color(pulse);

    // `Main.cs:42102`: `Lang.inter[4].Value` ("Inventory" in en-US,
    // "Инвентарь" in ru-RU) at (40, 0), scale 1. The C# reads the active
    // culture's `LegacyInterface.4` row; the port resolves it through the
    // `LanguageManager` (`lang::inter`, `Lang.cs:485`).
    let inventory_label = crate::lang::inter(4);
    text::hud_text(r, lookups, 40.0, 0.0, 1.0, labels, &inventory_label);

    // `Main.cs:42108-42127`: the 10x5 grid, context 0, index = slot.
    for i in 0..GRID_COLS {
        for j in 0..GRID_ROWS {
            let slot_idx = i + j * GRID_COLS;
            let p = grid_pos(i, j, INVENTORY_SCALE);
            // `ItemSlot.cs:2130-2137`: the favorited arm swaps the slot's
            // background to the gold `Inventory_Back10` (`slot::draw_slot_favorited`)
            // and keeps `Main.inventoryBack` as the tint.
            if slot::favorited_background_active(
                0,
                favorites.contains(&slot_idx),
                &inventory[slot_idx],
            ) {
                slot::draw_slot_favorited(
                    r,
                    lookups,
                    &inventory[slot_idx],
                    p.x,
                    p.y,
                    0,
                    slot_idx as i32,
                    slot_idx == selected,
                    INVENTORY_SCALE,
                    inv_back,
                    pulse,
                    Some(&mut *coin_slot),
                    slot_idx as i32,
                    mouse_air,
                    mouse_is_dye,
                    glow.and_then(|g| g.blocked_pulse(0, slot_idx as i32)),
                );
            } else {
                // K1-21: the player-grid glow arm (`ItemSlot.cs:2287-2296`).
                let grid_glow = glow.map(|g| (g.grid_time[slot_idx], g.grid_hue[slot_idx]));
                slot::draw_slot_grid_glow(
                    r,
                    lookups,
                    &inventory[slot_idx],
                    p.x,
                    p.y,
                    0,
                    slot_idx as i32,
                    slot_idx == selected,
                    INVENTORY_SCALE,
                    inv_back,
                    pulse,
                    grid_glow,
                    Some(&mut *coin_slot),
                    slot_idx as i32,
                    mouse_air,
                    mouse_is_dye,
                    glow.and_then(|g| g.blocked_pulse(0, slot_idx as i32)),
                );
            }
            if slot_hover && hit.hovered.is_none() && hit_test(mouse, p.x, p.y, INVENTORY_SCALE, cell) {
                hit.hovered = Some(HoverRef::Grid(slot_idx));
            }
        }
    }

    // `Main.cs:42842-42845`: `Lang.inter[26].Value` ("Coins" / "Монеты") at
    // (496, 84 + nudge), scale `0.75 * MeasureString("Coins")/MeasureString(
    // Lang.inter[26])`; the localized label is width-fitted like the C# (K1-17).
    let coins_label = crate::lang::inter(26);
    let coins_ratio = label_width_ratio(r, lookups, "Coins", &coins_label);
    let coins_y = label_fit_y(lookups, "Coins", coins_ratio);
    text::hud_text(r, lookups, 496.0, coins_y, 0.75 * coins_ratio, labels, &coins_label);
    // `Main.cs:42847-42859`: coins at x 497, context 1, scale 0.6, index -1.
    for k in 0..crate::inv::COINS {
        let y = coin_ammo_y(k, COIN_SCALE);
        // `ItemSlot.cs:2130-2137`: a favorited stack draws the gold sheet; the
        // row's key is its vanilla inventory index (`inv::coin_slot_index`).
        let favored = slot::favorited_background_active(
            1,
            favorites.contains(&crate::inv::coin_slot_index(k)),
            &equip.coins[k],
        );
        draw_row_slot(
            r,
            lookups,
            &equip.coins[k],
            497.0,
            y,
            1,
            COIN_SCALE,
            favored,
            pulse,
            inv_back,
            None,
            coin_slot,
            crate::inv::coin_slot_index(k) as i32,
            mouse_air,
            mouse_is_dye,
            glow.and_then(|g| g.blocked_pulse(1, k as i32)),
        );
        if slot_hover && hit.hovered.is_none() && coin_ammo_hit(mouse, cell) == Some((1, k)) {
            hit.hovered = Some(HoverRef::Coin(k));
        }
    }

    // `Main.cs:42860-42863`: `Lang.inter[27].Value` ("Ammo" / "Снаряды") at
    // (532, 84 + nudge), scale `0.75 * MeasureString("Ammo")/MeasureString(
    // Lang.inter[27])` (K1-17).
    let ammo_label = crate::lang::inter(27);
    let ammo_ratio = label_width_ratio(r, lookups, "Ammo", &ammo_label);
    let ammo_y = label_fit_y(lookups, "Ammo", ammo_ratio);
    text::hud_text(r, lookups, 532.0, ammo_y, 0.75 * ammo_ratio, labels, &ammo_label);
    // `Main.cs:42865-42877`: ammo at x 534, context 2, scale 0.6, index -1.
    for k in 0..crate::inv::AMMO {
        let y = coin_ammo_y(k, AMMO_SCALE);
        let favored = slot::favorited_background_active(
            2,
            favorites.contains(&crate::inv::ammo_slot_index(k)),
            &equip.ammo[k],
        );
        draw_row_slot(
            r,
            lookups,
            &equip.ammo[k],
            534.0,
            y,
            2,
            AMMO_SCALE,
            favored,
            pulse,
            inv_back,
            glow.map(|g| {
                let s = crate::inv::ammo_slot_index(k);
                (g.grid_time[s], g.grid_hue[s])
            }),
            coin_slot,
            crate::inv::ammo_slot_index(k) as i32,
            mouse_air,
            mouse_is_dye,
            glow.and_then(|g| g.blocked_pulse(2, k as i32)),
        );
        if slot_hover && hit.hovered.is_none() && coin_ammo_hit(mouse, cell) == Some((2, k)) {
            hit.hovered = Some(HoverRef::Ammo(k));
        }
    }

    if equip_page == EQUIP_PAGE_MISC {
        // `Main.cs:42258-42309`: misc equips (x screenWidth-92) and misc dyes
        // (x screenWidth-139), pitch 47, contexts 16-20 / 33.
        let base_y = equip_base_y(
            screen.y,
            m_h,
            BASE_ACCESSORY_SLOTS + extra.count(),
            INVENTORY_SCALE,
        );
        let misc_x = screen.x - 92.0; // `Main.cs:42263`
        // `Main.cs:42282-42308`: context per misc-equip row.
        const MISC_CONTEXT: [i32; crate::inv::MISC] = [19, 20, 18, 17, 16];
        for l in 0..2usize {
            // `Main.cs:42276`: `r.X = num23 + l * -47`.
            let x = misc_x - l as f32 * MISC_PITCH;
            for m in 0..crate::inv::MISC {
                let y = misc_row_y(base_y, m);
                if l == 0 {
                    let context = MISC_CONTEXT[m];
                    // K1-4 remainder: the misc-equip rows (16-20) dim/highlight
                    // like the armour rows (`ItemSlot.cs:1389-1406`).
                    let dim_fade = player.map_or(1.0, |p| {
                        slot::get_dim_item_fade(context, m as i32, mouse_item, p, &equip.armor)
                    });
                    let highlight = player.is_some_and(|p| {
                        slot::should_highlight_slot_for_mouse_item(
                            context, m as i32, mouse_item, p, &equip.armor,
                        )
                    });
                    slot::draw_slot_dimmed(
                        r,
                        lookups,
                        &equip.misc_equips[m],
                        x,
                        y,
                        context,
                        m as i32,
                        false,
                        INVENTORY_SCALE,
                        inv_back,
                        pulse,
                        None,
                        m as i32,
                        mouse_air,
                        mouse_is_dye,
                        dim_fade,
                        highlight,
                        None,
                    );
                    if slot_hover && hit.hovered.is_none() && misc_hit(mouse, x, y, cell) {
                        hit.hovered = Some(HoverRef::MiscEquip(m));
                    }
                } else {
                    // `Main.cs:42305`: misc dyes use context 33.
                    let dim_fade = player.map_or(1.0, |p| {
                        slot::get_dim_item_fade(33, m as i32, mouse_item, p, &equip.armor)
                    });
                    let highlight = player.is_some_and(|p| {
                        slot::should_highlight_slot_for_mouse_item(
                            33, m as i32, mouse_item, p, &equip.armor,
                        )
                    });
                    slot::draw_slot_dimmed(
                        r,
                        lookups,
                        &equip.misc_dyes[m],
                        x,
                        y,
                        33,
                        m as i32,
                        false,
                        INVENTORY_SCALE,
                        inv_back,
                        pulse,
                        None,
                        m as i32,
                        mouse_air,
                        mouse_is_dye,
                        dim_fade,
                        highlight,
                        None,
                    );
                    if slot_hover && hit.hovered.is_none() && misc_hit(mouse, x, y, cell) {
                        hit.hovered = Some(HoverRef::MiscDye(m));
                    }
                }
            }
        }
        // `Main.cs:42312-42369`: the misc-page ticks — pet/light rows 0/1
        // (`InventoryTickOn/Off`, `:42311-42319`) at `Color.White * 0.7f`
        // (`:42379`) and the super-cart row 2 (`Extra[255]/[256]`,
        // `:42346-42350`) at opaque `Color.White` (`:42388`), while the cursor
        // holds nothing. The tick box wins the hover over the slot under it
        // (`flag3`, `:42356`).
        if mouse_air {
            let tick = lookups
                .ui_tick_on
                .as_ref()
                .map(|s| (s.width as f32, s.height as f32))
                .unwrap_or((16.0, 16.0));
            for m in 0..2usize {
                let pos = misc_tick_pos(screen.x, base_y, m);
                let sheet = if hide_misc[m] {
                    lookups.ui_tick_off.as_ref()
                } else {
                    lookups.ui_tick_on.as_ref()
                };
                if let Some(rect) = sheet {
                    let (uv, tw, th) = super::chrome::sheet_frame(rect, lookups.atlas_size);
                    r.push_ui_sprite([pos.x, pos.y], [tw, th], uv, super::color::tint(super::color::mul([255; 4], 0.7)));
                    // `Main.cs:42311-42319`: the hit rect is built from
                    // `InventoryTickOn`'s size BEFORE the OFF sprite swap, so
                    // it stays the ON sheet's box even while the OFF one is
                    // drawn.
                    if slot_hover && in_tick(mouse, tick_rect(pos, tick)) {
                        hit.hovered = Some(HoverRef::HideMisc(m));
                    }
                }
            }
            if unlocked_super_cart {
                let pos = super_cart_tick_pos(screen.x, base_y, tick);
                let sheet = if enabled_super_cart {
                    lookups.extra_255.as_ref()
                } else {
                    lookups.extra_256.as_ref()
                };
                if let Some(rect) = sheet {
                    let (uv, tw, th) = super::chrome::sheet_frame(rect, lookups.atlas_size);
                    r.push_ui_sprite([pos.x, pos.y], [tw, th], uv, [1.0; 4]);
                    // c2504 (`Main.cs:42351-42353`): the hit box stays the
                    // `InventoryTickOn`-sized `r2` (`:42312`); the `Extra`
                    // sheet size only controls the drawn sprite.
                    if slot_hover && super_cart_tick_hit(mouse, pos, tick) {
                        hit.hovered = Some(HoverRef::SuperCart);
                    }
                }
            }
        }
        // `Main.cs:42397-42454`: the buff grid that fills the space under the
        // misc/dye columns — `num24 += 247; num23 += 8;` then one
        // `DrawBuffIcon` per occupied `Player.buffType`, `num29` rows per
        // column (3, plus one per `630/680/730 + 260*(mapStyle == 1)`
        // threshold) on a 46 px pitch, columns walking LEFT from
        // `screenWidth - 84`. The hover then prints the buff name/tooltip
        // (`:42434-42454`), consumed through [`InventoryHit::buff_hover`].
        if let Some(p) = player {
            let (rows, origin) = misc_buff_grid(screen, base_y, map_style);
            let buff_x = origin.x; // `num23 = screenWidth - 92; += 8`
            let buff_y = origin.y; // `num24 = num20; += 247`
            let mut drawn = 0usize; // `num28`
            for i in 0..crate::buffs::MAX_BUFFS {
                if p.buffs.buff_type[i] == 0 {
                    continue;
                }
                let col = (drawn / rows) as f32;
                let row = (drawn % rows) as f32;
                let x = buff_x + col * -46.0; // `num23 + num32 * -46`
                let y = buff_y + row * 46.0; // `num24 + num33 * 46`
                drawn += 1;
                if super::resources::draw_buff_icon(
                    r,
                    lookups,
                    p,
                    buff_alpha,
                    i,
                    x,
                    y,
                    mouse,
                    buff_right_click,
                    buff_removals,
                    vampire_seed,
                    ignore_mouse_interface,
                ) {
                    hit.buff_hover = Some(i); // `num27 = DrawBuffIcon(...)`
                }
                // `:42426-42429`: the page raises the alpha to 0.65 AFTER
                // `DrawBuffIcon`'s own hover/decay clamp, so the grid never
                // fades as far as the HUD row.
                if buff_alpha[i] < 0.65 {
                    buff_alpha[i] = 0.65;
                }
            }
        }
    } else if equip_page == EQUIP_PAGE_HOUSING {
        // `Main.cs:43091-43204`: the housing page — one `Inventory_Back11` cell
        // per town NPC type the world holds, in `NPCHeadID.Sets.HeadListOrder`,
        // starting at the equipment columns' top row (`inventoryTop`) on the
        // right edge. Vanilla draws no armour on this page, so the `else` arm
        // below stays page 0/3.
        let base_y = equip_base_y(
            screen.y,
            m_h,
            BASE_ACCESSORY_SLOTS + extra.count(),
            INVENTORY_SCALE,
        );
        let cells = housing::layout(
            &housing::heads_for(npcs),
            [screen.x, screen.y],
            base_y,
            INVENTORY_SCALE,
        );
        housing::draw(r, lookups, &cells, INVENTORY_SCALE, inv_back);
        // `:43148-43168`: the mouse-text probe (`Main.mouseText = true`, then
        // the cell's name). Vanilla also sets `player.mouseInterface`, i.e. this
        // text is the one on screen for the page.
        hit.housing = housing::hover(&cells, [mouse.x, mouse.y], INVENTORY_SCALE);
        hit.hide_pvp_icons = housing::hide_pvp_icons(&cells, screen.x);
    } else {
        // `Main.cs:41372-41524`: equipment columns (`EquipPage == 0`, and the
        // page-3 fallthrough).
        let base_y = equip_base_y(
            screen.y,
            m_h,
            BASE_ACCESSORY_SLOTS + extra.count(),
            INVENTORY_SCALE,
        );
        let armor_x = equip_column_x(EquipColumn::Armor, screen.x);
        let vanity_x = equip_column_x(EquipColumn::Vanity, screen.x);
        let dye_x = equip_column_x(EquipColumn::Dye, screen.x);

        // `Main.DrawLoadoutButtons(num20, flag4, flag5)` (`Main.cs:42483`):
        // the three loadout buttons beside the armour column, drawn before
        // the slots. The hover state rides the hit for the tick sound + text;
        // the row count and `PlayerInput.IgnoreMouseInterface` (`:43063`) follow
        // the live flags.
        hit.loadout_hover = super::loadout::draw(
            r,
            lookups,
            screen.x,
            base_y,
            super::loadout::row_count(extra.demon_heart, extra.master),
            current_loadout,
            [mouse.x, mouse.y],
            ignore_mouse_interface,
        );

        // `Main.cs:41396-41463`: `Player.armor[0..9]` (context 8 / 10).
        let mut row = 0usize;
        for idx in 0..10usize {
            if extra.hides(idx) {
                continue;
            }
            let lower = idx > 2;
            let context = if lower { 10 } else { 8 };
            let y = equip_row_y(base_y, row, lower, INVENTORY_SCALE);
            // `Main.cs:41403`/`:41452`: `flag6 = IsItemSlotUnlockedAndUsable`
            // — a SHOWN-but-locked row (a stored item, no unlock) draws the
            // dim `(80,80,80,80)` background instead of `Main.inventoryBack`.
            let back = if extra.slot_unlocked(idx) {
                inv_back
            } else {
                [80.0 / 255.0; 4] // `Main.cs:41393` color2 (80,80,80,80)
            };
            let shared_ghost = equip.armor[idx].count == 0 && shared_armor[idx].is_some();
            // a10-s07-6: `ItemSlot.cs:2335-2336` computes `itemFade` from
            // `GetDimSlotForMouseItem` before the sheet/bg draw, for ANY slot in
            // contexts 8-12 — the shared ghost's icon (0.6x) and badge (0.7x)
            // ride it, so compute it once here and reuse it in both arms.
            let dim_fade = player.map_or(1.0, |p| {
                slot::get_dim_item_fade(context, idx as i32, mouse_item, p, &equip.armor)
            });
            // K1-4: a held item that cannot go in this row dims the slot
            // (0.5, `ItemSlot.cs:1373-1420`). `ItemSlot.cs:2360` computes the
            // highlight BEFORE substituting the shared item (`:2458-2468`), so
            // the shared-ghost arm takes the same gate (F353 c2595).
            let highlight = player.is_some_and(|p| {
                slot::should_highlight_slot_for_mouse_item(
                    context, idx as i32, mouse_item, p, &equip.armor,
                )
            });
            if shared_ghost {
                slot::draw_slot_shared_ghost_highlighted(
                    r, lookups, &equip.armor[idx], armor_x, y, context, idx as i32, false,
                    INVENTORY_SCALE, equip_tint(context, back, current_loadout, loadout_flash),
                    pulse, None, idx as i32, mouse_air, mouse_is_dye, dim_fade, highlight,
                    loadout_highlight_rgb(current_loadout, context),
                );
            } else {
                slot::draw_slot_dimmed(
                    r,
                    lookups,
                    &equip.armor[idx],
                    armor_x,
                    y,
                    context,
                    idx as i32,
                    false,
                    INVENTORY_SCALE,
                    // ONE tint channel: the loadout palette over the row's
                    // background (the shown-but-locked dim is the `back` local).
                    equip_tint(context, back, current_loadout, loadout_flash),
                    pulse,
                    None,
                    idx as i32,
                    mouse_air,
                    mouse_is_dye,
                    dim_fade,
                    highlight,
                    loadout_highlight_rgb(current_loadout, context),
                );
            }
            // `ItemSlot.cs:2474-2488`: an air slot shared from another loadout
            // draws the shared item's ghost icon over the empty glyph, plus
            // the Extra_313-315 badge; a live shared item gets the
            // Extra_310-312 badge (`:2733-2739`).
            if equip.armor[idx].count == 0 {
                if let Some((shared, from)) = &shared_armor[idx] {
                    slot::draw_shared_item(r, lookups, shared, *from, armor_x, y, INVENTORY_SCALE, dim_fade, pulse, context);
                }
            } else if equip_share_flags & (1 << idx) != 0 {
                slot::draw_share_badge(
                    r,
                    lookups,
                    super::loadout::share_badge_index(current_loadout, false),
                    armor_x,
                    y,
                    INVENTORY_SCALE,
                    1.0,
                );
            }
            if slot_hover && hit.hovered.is_none() && hit_test(mouse, armor_x, y, INVENTORY_SCALE, cell) {
                hit.hovered = Some(HoverRef::Armor(idx));
            }
            // `Main.cs:41425-41460`: the "hide the visuals" tick beside every
            // **accessory** row (`num38 > 2`), drawn only while the cursor holds
            // nothing (`Main.mouseItem.IsAir`) and at `Color.White * 0.7f`. The
            // sheet is not scaled; the off sheet is picked when the accessory is
            // already hidden.
            if idx > 2 && mouse_air {
                let pos = tick_pos(screen.x, base_y, row, lower);
                let sheet = if hide[idx] {
                    lookups.ui_tick_off.as_ref()
                } else {
                    lookups.ui_tick_on.as_ref()
                };
                if let Some(rect) = sheet {
                    let (uv, tw, th) = super::chrome::sheet_frame(rect, lookups.atlas_size);
                    
                    r.push_ui_sprite([pos.x, pos.y], [tw, th], uv, super::color::tint(super::color::mul([255; 4], 0.7)));
                    // `rectangle.Contains(mouse)` (`:41428`) — the tick wins the
                    // hover over the slot under it and swaps the tooltip for the
                    // "Visible" / "Hidden" mouse text (`:41444`).
                    if slot_hover && in_tick(mouse, tick_rect(pos, (tw, th))) {
                        hit.hovered = Some(HoverRef::HideAccessory(idx));
                    }
                }
            }
            row += 1;
        }

        // `Main.cs:41469-41496`: `Player.armor[10..19]` (context 9 / 11).
        row = 0;
        for idx in 10..20usize {
            if extra.hides(idx) {
                continue;
            }
            let lower = idx > 12;
            let context = if lower { 11 } else { 9 };
            let y = equip_row_y(base_y, row, lower, INVENTORY_SCALE);
            // `Main.cs:41474`/`:41493`: `flag7` — the vanity twin of flag6.
            let back = if extra.slot_unlocked(idx) {
                inv_back
            } else {
                [80.0 / 255.0; 4]
            };
            let shared_ghost = equip.armor[idx].count == 0 && shared_armor[idx].is_some();
            // a10-s07-6: the ghost's `itemFade` (see the armor row above).
            let dim_fade = player.map_or(1.0, |p| {
                slot::get_dim_item_fade(context, idx as i32, mouse_item, p, &equip.armor)
            });
            // F353 c2595: the highlight gate runs before the shared-item
            // substitution (`ItemSlot.cs:2360` vs `:2458-2468`), so the ghost
            // arm takes it too.
            let highlight = player.is_some_and(|p| {
                slot::should_highlight_slot_for_mouse_item(
                    context, idx as i32, mouse_item, p, &equip.armor,
                )
            });
            if shared_ghost {
                slot::draw_slot_shared_ghost_highlighted(
                    r, lookups, &equip.armor[idx], vanity_x, y, context, idx as i32, false,
                    INVENTORY_SCALE, equip_tint(context, back, current_loadout, loadout_flash),
                    pulse, None, idx as i32, mouse_air, mouse_is_dye, dim_fade, highlight,
                    loadout_highlight_rgb(current_loadout, context),
                );
            } else {
                slot::draw_slot_dimmed(
                    r,
                    lookups,
                    &equip.armor[idx],
                    vanity_x,
                    y,
                    context,
                    idx as i32,
                    false,
                    INVENTORY_SCALE,
                    // ONE tint channel: the loadout palette over the row's
                    // background (the shown-but-locked dim is the `back` local).
                    equip_tint(context, back, current_loadout, loadout_flash),
                    pulse,
                    None,
                    idx as i32,
                    mouse_air,
                    mouse_is_dye,
                    dim_fade,
                    highlight,
                    loadout_highlight_rgb(current_loadout, context),
                );
            }
            if equip.armor[idx].count == 0 {
                if let Some((shared, from)) = &shared_armor[idx] {
                    slot::draw_shared_item(r, lookups, shared, *from, vanity_x, y, INVENTORY_SCALE, dim_fade, pulse, context);
                }
            } else if equip_share_flags & (1 << idx) != 0 {
                slot::draw_share_badge(
                    r,
                    lookups,
                    super::loadout::share_badge_index(current_loadout, false),
                    vanity_x,
                    y,
                    INVENTORY_SCALE,
                    1.0,
                );
            }
            if slot_hover && hit.hovered.is_none() && hit_test(mouse, vanity_x, y, INVENTORY_SCALE, cell) {
                hit.hovered = Some(HoverRef::Armor(idx));
            }
            row += 1;
        }

        // `Main.cs:41502-41523`: `Player.dye[0..9]` (context 12).
        row = 0;
        for idx in 0..crate::inv::DYE {
            if extra.hides(idx) {
                continue;
            }
            let lower = idx > 2;
            let y = equip_row_y(base_y, row, lower, INVENTORY_SCALE);
            // `Main.cs:41507`/`:41520`: `flag8` — the dye twin of flag6.
            let back = if extra.slot_unlocked(idx) {
                inv_back
            } else {
                [80.0 / 255.0; 4]
            };
            let shared_ghost = equip.dye[idx].count == 0 && shared_dye[idx].is_some();
            // a10-s07-6: the ghost's `itemFade` (context 12/33, see above).
            let dim_fade = player.map_or(1.0, |p| {
                slot::get_dim_item_fade(12, idx as i32, mouse_item, p, &equip.armor)
            });
            // F353 c2595: the highlight gate runs before the shared-item
            // substitution (`ItemSlot.cs:2360` vs `:2458-2468`), so the ghost
            // arm takes it too.
            let highlight = player.is_some_and(|p| {
                slot::should_highlight_slot_for_mouse_item(
                    12, idx as i32, mouse_item, p, &equip.armor,
                )
            });
            if shared_ghost {
                slot::draw_slot_shared_ghost_highlighted(
                    r, lookups, &equip.dye[idx], dye_x, y, 12, idx as i32, false,
                    INVENTORY_SCALE, equip_tint(12, back, current_loadout, loadout_flash),
                    pulse, None, idx as i32, mouse_air, mouse_is_dye, dim_fade, highlight,
                    loadout_highlight_rgb(current_loadout, 12),
                );
            } else {
                slot::draw_slot_dimmed(
                    r,
                    lookups,
                    &equip.dye[idx],
                    dye_x,
                    y,
                    12,
                    idx as i32,
                    false,
                    INVENTORY_SCALE,
                    equip_tint(12, back, current_loadout, loadout_flash),
                    pulse,
                    None,
                    idx as i32,
                    mouse_air,
                    mouse_is_dye,
                    dim_fade,
                    highlight,
                    loadout_highlight_rgb(current_loadout, 12),
                );
            }
            if equip.dye[idx].count == 0 {
                if let Some((shared, from)) = &shared_dye[idx] {
                    slot::draw_shared_item(r, lookups, shared, *from, dye_x, y, INVENTORY_SCALE, dim_fade, pulse, 12);
                }
            } else if equip_share_flags & (1 << (crate::inv::ARMOR + idx)) != 0 {
                slot::draw_share_badge(
                    r,
                    lookups,
                    super::loadout::share_badge_index(current_loadout, false),
                    dye_x,
                    y,
                    INVENTORY_SCALE,
                    1.0,
                );
            }
            if slot_hover && hit.hovered.is_none() && hit_test(mouse, dye_x, y, INVENTORY_SCALE, cell) {
                hit.hovered = Some(HoverRef::Dye(idx));
            }
            row += 1;
        }

        // `Main.cs:41380-41386`: `num35 = num19 - 1`, and `num35--` when
        // `Main._settingsButtonIsPushedToSide` — the Settings button was moved
        // beside the accessory column because it would collide with the column
        // foot on a short screen (`:45505-45520`). `DrawDefenseCounter(num39,
        // num40)` then draws at that row (`:41421-41424`), not the last one.
        // The port latches the same flag in `ingame_options::refresh_button`
        // from `hud_screen_size`/`main_m_h`/the row count; the inventory draw
        // does not receive it, so re-derive it here from this frame's identical
        // `screen`/`m_h`/`extra`/`dead` inputs (`defense_anchor`, shared with
        // `App::mouse_interface_now`). Opening the options window closes the
        // inventory (`IngameOptions::open` clears `inventory_open`), and
        // `PushEquipmentAreaUp` is unmodelled = `false`; both match the frame
        // pass, so this mirrors it exactly.
        hit.defense_anchor = Some(defense_anchor(
            screen,
            m_h,
            player.is_some_and(|p| p.dead),
            extra,
        ));
    }

    // `Main.cs:42349-42366`: the trash slot at (448, 258), context 6, scale
    // 0.85 — (+5, +168) at 0.755 while `Main.ChestOrShopUIVisible` (bug 20).
    let ([trash_x, trash_y, _, _], trash_scale) = trash_rect(trash_shifted);
    slot::draw_slot(
        r,
        lookups,
        &equip.trash,
        trash_x,
        trash_y,
        6,
        -1,
        false,
        trash_scale,
        inv_back,
        pulse,
        None,
        -1,
        mouse_air,
        mouse_is_dye,
    );
    if slot_hover && hit.hovered.is_none() && hit_test(mouse, trash_x, trash_y, trash_scale, cell) {
        hit.hovered = Some(HoverRef::Trash);
    }

    // The bank panel (M3-STORE-1): `ChestUI.Draw`'s 10x4 grid — the SAME
    // geometry as the world-chest panel, `(73, invBottom=258)` at
    // `CHEST_SCALE = 0.755` (`ChestUI.cs:345-397`). The title is
    // `(504, invBottom)` (`:157-164`) and the buttons start at
    // `(506, invBottom+40)` (`:191`). W4-g56: the void vault (chest −5) draws
    // context 32 (`ChestUI.cs:356-359`) — the same `Inventory_Back2` frame,
    // but its slots CAN favorite (`canFavoriteAt[32]`,
    // `ItemSlot.cs:386-394`) and the favorited arm swaps to `Inventory_Back19`
    // (`:2155-2158`).
    // `ChestUI.cs:81`: the WHOLE surface (title, transfer buttons, 10x4 grid)
    // runs only under `player.chest != -1 && !Main.PipsUseGrid &&
    // !NewCraftingUI.Visible`; the else arm (`:94-98`) decays the button state.
    // `trash_shifted` is `Main.ChestOrShopUIVisible` (the crafting
    // early-return included), and with `bank.is_some()` the chest is never
    // `-1`, so this is exactly the `!NewCraftingUI.Visible` term — A10-s03-1.
    if let Some((slots, chest)) = bank.filter(|_| trash_shifted) {
        // `ChestUI.cs:143-158`: the Piggy Bank / Safe rows are `Lang.inter[32]`
        // / `Lang.inter[33]`; the Defender's Forge (3813) and Void Vault
        // (4076) read `Lang.GetItemNameValue` (`lang::item_name`).
        let title = match chest {
            -2 => crate::lang::inter(32),
            -3 => crate::lang::inter(33),
            -4 => crate::lang::item_name(3813),
            _ => crate::lang::item_name(4076),
        };
        let context = if chest == -5 { 32 } else { 4 };
        // `ChestUI.cs:159-164`: `(504, invBottom)`, scale 1, opaque
        // mouseTextColor-tinted (K1-16 review fix — NOT the inventory labels);
        // `ChatManager.DrawColorCodedStringWithShadow` (`:164`).
        hud_text_shadowed(
            r,
            lookups,
            504.0,
            chest::INV_BOTTOM,
            1.0,
            chest_label_color(pulse),
            &title,
        );
        // The transfer button row (`ChestUI.DrawButton`, `ChestUI.cs:187-233`):
        // the labels stacked top-to-bottom from `(506, invBottom+40)`, 26 px
        // apart. RenameChest (5) is bank-hidden (:198 — `chest < -1`); the
        // port's no-world-chest UI shows 0-3 + Sort (4, W4-g56 —
        // `ItemSorting.SortChest` covers every container kind,
        // `ItemSorting.cs:1629-1653`). `ChestUI.cs:208-228`: 0 `Lang.inter[29]`
        // Loot All, 1 `[30]` Deposit All, 2 `[31]` Quick Stack, 3 `[82]`
        // Restock, 4 `[122]` Sort.
        for (id, key) in [
            (0u8, 29usize),
            (1, 30),
            (2, 31),
            (3, 82),
            (4, 122),
        ] {
            let label = crate::lang::inter(key);
            let p = bank_button_pos(id);
            // `ChestUI.cs:225,230`: `MeasureString(text)` feeds both the width
            // and the vertical centring (Y floors with the glyph
            // `Padding.Height`, `DynamicSpriteFont.cs:311`, A08-0390).
            let w = text::hud_text_width(r, lookups, &label, 1.0);
            let h = text::ui_font_text_height(lookups, &label, 1.0)
                .unwrap_or_else(|| text::line_height(lookups));
            // `ChestUI.cs:199`: `float num = ButtonScale[ID]` — the CURRENT
            // frame's scale (the `UpdateHover` ramp runs at `:266-271`, after
            // the draw). `ChestUI.ButtonScale` is one static array shared by
            // the world chest and the bank panel, so the port routes it
            // through the same `App.chest_button_scales` /
            // `chest_button_hovered` pair as `ui/chest.rs`.
            let num = bank_scales[id as usize];
            let x = p.x + (w * num / 2.0) as i32 as f32;
            // `ChestUI.cs:236`: the row's own box is `(X - num2, Y - 12,
            // vector.X * num, 24)` (the `X += num2` at `:234-235` cancels against
            // the centred draw at `:245`), so the 26 px-spaced rows cannot
            // overlap and the label's whole height is live. While the row is
            // already hovered the box widens to `(X - num2 - 10, ..., +16)`
            // (`:234`).
            let hovering = bank_button_hit(mouse, p, w * num, bank_hovered[id as usize]);
            let tint = if hovering {
                BANK_BUTTON_HOVER_COLOR // `ChestUI.cs:243` = `Main.OurFavoriteColor`
            } else {
                // A08-0310 / `ChestUI.cs:227`: `Color.White * 0.97f * factor`
                // in XNA byte space (`White * 0.97` = 247 first), alpha opaque.
                chest::text_pulse_color(pulse, true)
            };
            hud_text_shadowed(
                r,
                lookups,
                x - w * num / 2.0,
                p.y - h * num / 2.0,
                num,
                tint,
                &label,
            );
            // `ChestUI.cs:266-271` + `UpdateHover` (`:53-77`): the ±0.05 scale
            // ramp and the hover-start 12 (`SoundEngine.PlaySound(12)`, `:59`).
            if bank_update_hover(bank_scales, bank_hovered, id as usize, hovering) {
                hit.hover_ticks += 1; // queued for `Menu_Tick` after the draw
            }
            if hovering && hit.hovered.is_none() {
                hit.hovered = Some(HoverRef::BankButton(id));
            }
        }
        // `ChestUI.cs:184-197`: `DrawButtons` walks all of `ButtonID.Count`
        // (0..6); the hidden RenameChest (5, `player.chest < -1`) and
        // RenameChestCancel (6, `!Main.editChest`) still call
        // `UpdateHover(ID, false)`, so decay them rather than freezing.
        bank_decay_hidden_buttons(chest, edit_chest, bank_scales, bank_hovered);
        for idx in 0..crate::bank::BANK_SLOTS {
            let i = idx % 10;
            let j = idx / 10;
            let p = bank_pos(i, j);
            let favored = context == 32
                && bank_favorites.is_some_and(|f| f[idx])
                && slots[idx].count > 0;
            // W4-g56 — the chest-glow entries for this slot (`ItemSlot.Draw:
            // 2314-2326`): the bank/vault contexts (4/32) glow when the Sort
            // feedback armed them; the favorite arm still wins.
            let slot_glow = glow.map(|g| (g.chest_time_at(idx), g.chest_hue_at(idx)));
            // A08-0337 / `ItemSlot.cs:2340-2344`: the blocked pulse is drawn
            // only for contexts 0/1/2/32 (context 4 = piggy/safe/forge has
            // none); context 32 keys by `slot + Bank4_0`, the port keys the
            // map by `(context, local slot)`, so pass the actual context.
            slot::draw_slot_glow(
                r,
                lookups,
                &slots[idx],
                p.x,
                p.y,
                context,
                idx as i32,
                false,
                chest::CHEST_SCALE,
                inv_back,
                pulse,
                favored,
                slot_glow,
                Some(&mut *coin_slot),
                idx as i32,
                mouse_air,
                mouse_is_dye,
                glow.and_then(|g| g.blocked_pulse(context, idx as i32)),
            );
            if slot_hover && hit.hovered.is_none() && hit_test(mouse, p.x, p.y, chest::CHEST_SCALE, cell) {
                hit.hovered = Some(HoverRef::Bank(idx));
            }
        }
    } else if bank.is_some() {
        // `ChestUI.cs:92-99`: while the surface is hidden (`NewCraftingUI.
        // Visible` over the bank) the else arm resets the whole button state
        // every frame — the transfer row would otherwise keep a hover scale
        // across the crafting panel.
        for i in 0..chest::BUTTON_COUNT {
            bank_scales[i] = chest::BUTTON_SCALE_MIN;
            bank_hovered[i] = false;
        }
    }

    // `Main.cs:42930-42995`: the quick-stack-all + sort-inventory buttons —
    // both ride `chest == -1 && npcShop == 0` (the port's `bank.is_none()` +
    // `!chest_or_shop` covers the world-chest/shop case; the bank panel keeps
    // its own transfer row). The hover latches advance via DoStatefulTickSound
    // (`:41865/:41890`), the hover-edge tick plays sound 12.
    if bank.is_none() && !chest_or_shop {
        // The quick-stack button (`:41833-41868`): frame `num78` starts 0,
        // becomes 1 on hover, then `+ (int)mode * 2` (`:41866`).
        let stack_size = lookups
            .chest_stack
            .first()
            .and_then(|s| s.as_ref())
            .map(|s| (s.width as f32, s.height as f32))
            .unwrap_or((30.0, 30.0));
        // `Main.cs:42939`: the hover (and its `DoStatefulTickSound` edge) is
        // gated on `!PlayerInput.IgnoreMouseInterface &&
        // !Main.LocalPlayerHasPendingInventoryActions()` — the latter is an
        // armed banner-claim `FakeCursorItem` only (`Main.cs:43731-43738`); a
        // held `Main.mouseItem` does not gate it (c0743).
        let stack_hover = !pending_inventory_actions
            && !ignore_mouse_interface
            && quick_stack_button_hit(mouse, stack_size);
        let frame = (if stack_hover { 1 } else { 0 }) + (stack_to_chests_mode as usize) * 2;
        if let Some(rect) = lookups.chest_stack.get(frame).and_then(|s| s.as_ref()) {
            let (uv, w, h) = super::chrome::sheet_frame(rect, lookups.atlas_size);
            r.push_ui_sprite([498.0, 244.0], [w, h], uv, [1.0; 4]);
        }
        if stack_hover && hit.hovered.is_none() {
            hit.hovered = Some(HoverRef::QuickStackButton);
        }
        // `DoStatefulTickSound(ref allChestStackHover, state2)` (`:41865`).
        if *all_chest_stack_hover != stack_hover {
            *all_chest_stack_hover = stack_hover;
            if stack_hover {
                hit.hover_ticks += 1; // `:3244`
            }
        }
        // The sort button (`Main.cs:42967-42995`): `InventorySort[hover ? 1 : 0]`.
        // `Main.cs:42976`: the same (`!IgnoreMouseInterface`,
        // `!LocalPlayerHasPendingInventoryActions()`) gate as quick-stack.
        let sort_hover =
            !pending_inventory_actions && !ignore_mouse_interface && sort_button_hit(mouse);
        if let Some(rect) = lookups.inventory_sort[if sort_hover { 1 } else { 0 }].as_ref() {
            let (uv, w, h) = super::chrome::sheet_frame(rect, lookups.atlas_size);
            r.push_ui_sprite([534.0, 244.0], [w, h], uv, [1.0; 4]);
        }
        if sort_hover && hit.hovered.is_none() {
            hit.hovered = Some(HoverRef::SortButton);
        }
        if *inventory_sort_hover != sort_hover {
            *inventory_sort_hover = sort_hover;
            if sort_hover {
                hit.hover_ticks += 1; // `:3244`
            }
        }
    }

    hit
}

/// The bank panel reuses `ChestUI`'s exact geometry (`ui/chest.rs`):
/// `(73, invBottom=258)` at `CHEST_SCALE`, title `(504, invBottom)`, buttons
/// `(506, invBottom+40 + id*26)` (`ChestUI.cs:157-191,345-397`).
pub(crate) const BANK_COLS: usize = 10;
/// The transfer-button row: x 506 (`ChestUI.cs:191`), the 26 px pitch (`:203`),
/// and the hit box's fixed height. C#'s width is the measured label
/// (`:236` `vector.X * num`); both the draw pass and the click path
/// [`bank_button_at`] measure it per label (renderer-free via
/// [`chest::button_text_width`] on the click path) and multiply by the live
/// `ChestUI.ButtonScale`, so only the height stays a constant: C#'s fixed
/// 24 px (`:236`).
pub(crate) const BANK_BUTTON_HIT: f32 = 24.0;
/// `Main.OurFavoriteColor` (`Main.cs:66748`): the `ChestUI.DrawButton` hover
/// tint (`ChestUI.cs:243`) — gold, not white.
const BANK_BUTTON_HOVER_COLOR: [f32; 4] = [1.0, 231.0 / 255.0, 69.0 / 255.0, 1.0];

fn bank_button_pos(id: u8) -> Vec2 {
    Vec2::new(506.0, chest::INV_BOTTOM + 40.0 + id as f32 * 26.0)
}

/// `ChestUI.cs:231-235`: `Utils.FloatIntersect(mouse, 0, 0, X - num2, Y - 12,
/// vector.X * num, 24f)` — the `X += num2` advance (`:234-235`) cancels against
/// the centred draw, so the rect starts at the resting x and spans the measured
/// label width (already multiplied by the live `ButtonScale`) by the fixed
/// 24 px height. The already-hovered form (`:234`) widens it by (−10, +16)
/// under `ChestUI.ButtonHovered`. Not the square `hit_test` cell — that would
/// put the `26` px-spaced rows all inside button 0's box.
fn bank_button_hit(mouse: Vec2, p: Vec2, w: f32, hovered: bool) -> bool {
    let half_h = BANK_BUTTON_HIT * 0.5;
    // `:231` `(X - num2, …)` vs `:234` `(X - num2 - 10, …, vector.X * num + 16)`.
    let (x, width) = if hovered { (p.x - 10.0, w + 16.0) } else { (p.x, w) };
    mouse.x >= x
        && mouse.x <= x + width
        && mouse.y >= p.y - half_h
        && mouse.y <= p.y + half_h
}

/// `ChestUI.UpdateHover` (`ChestUI.cs:53-77`) for the bank row: the ±0.05
/// ramp clamped to `[buttonScaleMinimum, 1.0]` and the hover-START edge (the
/// C# plays `SoundEngine.PlaySound(12)` there, `:59`). Returns `true` on that
/// edge so the caller queues the `Menu_Tick` (`InventoryHit::hover_ticks`).
/// The world-chest panel's twin is `ui/chest.rs::update_hover`.
fn bank_update_hover(
    scales: &mut [f32; chest::BUTTON_COUNT],
    hovered: &mut [bool; chest::BUTTON_COUNT],
    id: usize,
    hovering: bool,
) -> bool {
    if hovering {
        let edge = !hovered[id]; // `:57-60`
        hovered[id] = true;
        scales[id] = (scales[id] + 0.05).min(1.0); // `:62-66` (`buttonScaleMaximum`)
        edge
    } else {
        hovered[id] = false;
        scales[id] = (scales[id] - 0.05).max(chest::BUTTON_SCALE_MIN); // `:71-75`
        false
    }
}

/// `ChestUI.DrawButtons` (`ChestUI.cs:184-197`) iterates `ButtonID.Count`
/// (`0..=6`): `DrawButton` draws 0-4, while the hidden RenameChest (5,
/// `ID == 5 && player.chest < -1` — every bank chest is < -1) and
/// RenameChestCancel (6, `ID == 6 && !Main.editChest`) call
/// `UpdateHover(ID, false)` and return. The bank row draws only 0-4, so the
/// hidden 5/6 entries must still decay by 0.05 toward the 0.75 minimum and
/// clear their hover bit instead of freezing.
fn bank_decay_hidden_buttons(
    chest: i32,
    edit_chest: bool,
    scales: &mut [f32; chest::BUTTON_COUNT],
    hovered: &mut [bool; chest::BUTTON_COUNT],
) {
    // `ChestUI.cs:193-197` visibility: 5 (`chest < -1`), 6 (`!editChest`).
    if chest < -1 {
        bank_update_hover(scales, hovered, 5, false);
    }
    if !edit_chest {
        bank_update_hover(scales, hovered, 6, false);
    }
}

/// The transfer button under `mouse` (`None` off the row). `id` is the
/// `ChestUI.ButtonID` (0 LootAll / 1 DepositAll / 2 QuickStack / 3 Restock /
/// 4 Sort — W4-g56 added the bank Sort row, `ItemSorting.cs:1629-1653`).
///
/// The draw and the click share ONE rect: `scales`/`hovered` are the live
/// `ChestUI.ButtonScale`/`ButtonHovered` the bank row animates
/// (`App.chest_button_scales`/`chest_button_hovered`, the same pair the world
/// chest uses — they are never live together).
pub(crate) fn bank_button_at(
    lookups: &assets::Lookups,
    mouse: Vec2,
    scales: &[f32; chest::BUTTON_COUNT],
    hovered: &[bool; chest::BUTTON_COUNT],
) -> Option<u8> {
    // The same `Lang.inter` table the draw pass uses (`ChestUI.cs:208-228`).
    for (id, key) in [(0u8, 29usize), (1, 30), (2, 31), (3, 82), (4, 122)] {
        // `ChestUI.cs:236`: the hit width is `MeasureString(text).X * num` at
        // the live `ChestUI.ButtonScale` (`:199`), measured without a
        // renderer via `chest::button_text_width`.
        let label = crate::lang::inter(key);
        let w = chest::button_text_width(lookups, &label) * scales[id as usize];
        if bank_button_hit(mouse, bank_button_pos(id), w, hovered[id as usize]) {
            return Some(id);
        }
    }
    None
}

/// `ChestUI.cs:379-380`: a bank cell's top-left — the world-chest grid's own
/// `chest::slot_pos` (`(int)(73 + i*56*0.755)`, `(int)(258 + j*56*0.755)`).
fn bank_pos(i: usize, j: usize) -> Vec2 {
    chest::slot_pos(i, j)
}

/// `TextureAssets.InventoryBack.Width()` — the live sheet cell the draw pass
/// hit-tests with, falling back to the retail 52 px sheet when the asset is
/// absent (`ChestUI.cs:83,378`, `Main.cs:43494`).
fn ui_back_cell(lookups: &assets::Lookups) -> f32 {
    lookups
        .ui_back
        .map(|b| b.width as f32)
        .unwrap_or(SLOT_FALLBACK_PX)
}

/// The bank cell at `mouse` for the click pass (the same `hit_test` shape,
/// App-side). `None` off the grid. Uses the `ChestUI` `CHEST_SCALE` cell and the
/// live `Inventory_Back` width the draw pass uses.
pub(crate) fn bank_slot_at(lookups: &assets::Lookups, mouse: Vec2) -> Option<usize> {
    let cell = ui_back_cell(lookups);
    for idx in 0..crate::bank::BANK_SLOTS {
        let i = idx % 10;
        let j = idx / 10;
        let p = bank_pos(i, j);
        if hit_test(mouse, p.x, p.y, chest::CHEST_SCALE, cell) {
            return Some(idx);
        }
    }
    None
}

/// `Main.DrawTrashItemSlot`'s chest/shop scale (`Main.cs:42353-42356`): with a
/// container open the slot shrinks to 0.755 and shifts (+5, +168).
const TRASH_CHEST_SCALE: f32 = 0.755;
const TRASH_CHEST_DX: f32 = 5.0;
const TRASH_CHEST_DY: f32 = 168.0;

/// The trash slot's draw/hit rect — `(448, 258)` at scale 0.85, or
/// `(453, 426)` at 0.755 with a container open (`Main.cs:42349-42366`'s
/// `Main.ChestOrShopUIVisible` arm).
pub fn trash_rect(chest_or_shop: bool) -> ([f32; 4], f32) {
    if chest_or_shop {
        (
            [TRASH_X + TRASH_CHEST_DX, TRASH_Y + TRASH_CHEST_DY, 0.0, 0.0],
            TRASH_CHEST_SCALE,
        )
    } else {
        ([TRASH_X, TRASH_Y, 0.0, 0.0], INVENTORY_SCALE)
    }
}

/// The trash cell at `mouse` for the click pass — the same `hit_test` shape
/// the draw pass's hover uses, at the same shifted rect (`Main.cs:42359-42365`
/// hit-tests the drawn slot) and the live `Inventory_Back` width.
pub(crate) fn trash_slot_at(
    lookups: &assets::Lookups,
    mouse: Vec2,
    chest_or_shop: bool,
) -> bool {
    let ([x, y, _, _], scale) = trash_rect(chest_or_shop);
    hit_test(mouse, x, y, scale, ui_back_cell(lookups))
}

/// `Main.DrawInventory`'s shop grid (`Main.cs:41798-41818`): the 10×4
/// context-15 cells at `(int)(73 + i*56*0.755)`, `(int)(invBottom +
/// j*56*0.755)` — `Main.invBottom = 258` (`Main.cs:6608`),
/// `Main.inventoryScale = 0.755` (`:41798`). The same layout the chest
/// panel draws at (`ChestUI.cs:379-380`, `ui::chest::slot_pos`).
pub(crate) const SHOP_SCALE: f32 = 0.755;
pub(crate) const SHOP_COLS: usize = 10;
pub(crate) const SHOP_ROWS: usize = 4;

/// One shop cell's top-left — `Main.cs:41807-41808`'s truncated positions.
pub(crate) fn shop_slot_pos(i: usize, j: usize) -> Vec2 {
    Vec2::new(
        (73.0 + i as f32 * GRID_PITCH * SHOP_SCALE) as i32 as f32,
        (258.0 + j as f32 * GRID_PITCH * SHOP_SCALE) as i32 as f32,
    )
}

/// The shop cell under the cursor — `Main.cs:41811`'s per-cell hit test
/// (inclusive on all four edges, the `InventoryBack` size × 0.755), the
/// slot index `i + j*10` (`:41809`). `cell` is the sheet width the draw
/// uses (`lookups.ui_back`, the 52 px retail fallback).
pub(crate) fn shop_slot_at(mouse: Vec2, cell: f32) -> Option<usize> {
    for i in 0..SHOP_COLS {
        for j in 0..SHOP_ROWS {
            let p = shop_slot_pos(i, j);
            let size = cell * SHOP_SCALE;
            if mouse.x >= p.x
                && mouse.x <= p.x + size
                && mouse.y >= p.y
                && mouse.y <= p.y + size
            {
                return Some(i + j * SHOP_COLS);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCALE: f32 = INVENTORY_SCALE; // 0.85
    const SCREEN_W: f32 = 1600.0;
    const SCREEN_H: f32 = 900.0;
    /// The classic no-unlock snapshot (`Main.cs:41381-41382` both false).
    const NO_EXTRA: ExtraAccessoryShow = ExtraAccessoryShow {
        demon_heart: false,
        master: false,
        slot8_unlocked: false,
        slot9_unlocked: false,
    };
    /// The Demon-Heart-used expert snapshot (W4-g87's live grant).
    const DH_EXTRA: ExtraAccessoryShow = ExtraAccessoryShow {
        demon_heart: true,
        master: false,
        slot8_unlocked: true,
        slot9_unlocked: false,
    };

    fn slot_ij(slot: usize) -> (usize, usize) {
        (slot % GRID_COLS, slot / GRID_COLS)
    }

    #[test]
    fn grid_positions_at_1600x900() {
        // Slots 0, 9, 10, 49 at `Main.inventoryScale = 0.85` (`Main.cs:42112`).
        assert_eq!(grid_pos(slot_ij(0).0, slot_ij(0).1, SCALE), Vec2::new(20.0, 20.0));
        assert_eq!(grid_pos(slot_ij(9).0, slot_ij(9).1, SCALE), Vec2::new(448.0, 20.0));
        assert_eq!(grid_pos(slot_ij(10).0, slot_ij(10).1, SCALE), Vec2::new(20.0, 67.0));
        assert_eq!(grid_pos(slot_ij(49).0, slot_ij(49).1, SCALE), Vec2::new(448.0, 210.0));
    }

    #[test]
    fn trash_slot_hit_matches_the_draw_geometry() {
        // `Main.cs:42352-42353`: (448, 258) at scale 0.85, cell 52 —
        // inclusive edges, the same shape the draw pass's hover uses.
        let lookups = assets::Lookups::default();
        assert!(trash_slot_at(&lookups, Vec2::new(448.0, 258.0), false));
        assert!(trash_slot_at(&lookups, Vec2::new(470.0, 280.0), false));
        assert!(trash_slot_at(
            &lookups,
            Vec2::new(448.0 + 52.0 * 0.85, 258.0 + 52.0 * 0.85),
            false
        ));
        assert!(!trash_slot_at(&lookups, Vec2::new(447.9, 280.0), false));
        assert!(!trash_slot_at(&lookups, Vec2::new(470.0, 257.9), false));
        assert!(!trash_slot_at(&lookups, Vec2::new(492.3, 280.0), false));
        assert!(!trash_slot_at(&lookups, Vec2::new(470.0, 302.3), false));
        // A non-52 px sheet: the click box follows the live width, not the
        // 52 px fallback (`TextureAssets.InventoryBack.Width()`).
        let mut wide = assets::Lookups::default();
        wide.ui_back = Some(tr_render::SheetRect {
            x: 0,
            y: 0,
            width: 60,
            height: 60,
            plain_frame: (1, 1),
        });
        let trash_tail_y = 258.0 + 52.0 * 0.85 + 2.0;
        assert!(trash_slot_at(&wide, Vec2::new(448.0, trash_tail_y), false));
        assert!(!trash_slot_at(&lookups, Vec2::new(448.0, trash_tail_y), false));
        let bank_tail_y = 258.0 + 52.0 * 0.755 + 2.0;
        assert!(bank_slot_at(&wide, Vec2::new(73.0, bank_tail_y)).is_some());
        assert!(bank_slot_at(&lookups, Vec2::new(73.0, bank_tail_y)).is_none());
    }

    #[test]
    fn coin_and_ammo_rows() {
        // `Main.cs:41756,41774`: 105, 138, 172, 205 at scale 0.6.
        assert_eq!(coin_ammo_y(0, COIN_SCALE), 105.0);
        assert_eq!(coin_ammo_y(1, COIN_SCALE), 138.0);
        assert_eq!(coin_ammo_y(2, COIN_SCALE), 172.0);
        assert_eq!(coin_ammo_y(3, COIN_SCALE), 205.0);
        // Ammo shares the formula.
        for k in 0..4 {
            assert_eq!(coin_ammo_y(k, AMMO_SCALE), coin_ammo_y(k, COIN_SCALE));
        }
    }

    #[test]
    fn reforge_slot_hit_matches_the_csharp_rect() {
        // `Main.cs:42767`: `mouseX >= 50 && mouseX <= 50 + InventoryBack.Width()
        // * inventoryScale` (and Y with 270) — INCLUSIVE edges, cell 52 at
        // scale 0.85 (`Main.cs:42103`), so the box is [50, 94.2] x [270, 314.2].
        // No `Main.mH` term: the reforge block's coordinates are literal
        // (`Main.cs:42674-42675`); the minimap push shifts only the equipment
        // column's `num20` (`Main.cs:42231`).
        let cell = 52.0;
        assert!(reforge_slot_hit(Vec2::new(50.0, 270.0), cell));
        assert!(reforge_slot_hit(Vec2::new(70.0, 290.0), cell));
        assert!(reforge_slot_hit(Vec2::new(50.0 + 52.0 * 0.85, 270.0 + 52.0 * 0.85), cell));
        assert!(!reforge_slot_hit(Vec2::new(49.9, 290.0), cell));
        assert!(!reforge_slot_hit(Vec2::new(70.0, 269.9), cell));
        assert!(!reforge_slot_hit(Vec2::new(94.3, 290.0), cell));
        assert!(!reforge_slot_hit(Vec2::new(70.0, 314.3), cell));
        // The old port added `(screenHeight - 600) / 2` — at 900 px that
        // pushed the box to y 420..464; the literal rect refuses it.
        assert!(!reforge_slot_hit(Vec2::new(70.0, 440.0), cell));
    }

    #[test]
    fn reforge_button_hit_is_the_strict_30x30() {
        // `Main.cs:41639-41641`: centre (120, 310), STRICT `> cx-15 && < cx+15`
        // (and Y) — the open interval (105, 135) x (295, 325). The edges
        // themselves are OUT (unlike the slot's inclusive compare).
        assert!(reforge_button_hit(Vec2::new(120.0, 310.0)));
        assert!(reforge_button_hit(Vec2::new(105.1, 295.1)));
        assert!(reforge_button_hit(Vec2::new(134.9, 324.9)));
        assert!(!reforge_button_hit(Vec2::new(105.0, 310.0)));
        assert!(!reforge_button_hit(Vec2::new(135.0, 310.0)));
        assert!(!reforge_button_hit(Vec2::new(120.0, 295.0)));
        assert!(!reforge_button_hit(Vec2::new(120.0, 325.0)));
        // No `Main.mH` term here either — the 900-px screen's +150 offset
        // (the old port's shape) misses the literal centre.
        assert!(!reforge_button_hit(Vec2::new(120.0, 460.0)));
    }

    #[test]
    fn equipment_column_x_at_1600() {
        // `Main.cs:42493,42568,42601`: 1600-92, -139, -186.
        assert_eq!(equip_column_x(EquipColumn::Armor, SCREEN_W), 1508.0);
        assert_eq!(equip_column_x(EquipColumn::Vanity, SCREEN_W), 1461.0);
        assert_eq!(equip_column_x(EquipColumn::Dye, SCREEN_W), 1414.0);
    }

    #[test]
    fn equipment_base_y_and_collapse() {
        // `Main.cs:42231`: 174 at 1600x900 with n = 8 and `mH = 0` (no collapse).
        assert_eq!(equip_base_y(SCREEN_H, 0.0, 8, SCALE), 174.0);
        // `Main.cs:41149-41153`: dead at 1600x900 but ported; n = 10 and
        // screenHeight < 950 pulls it up by (int)(56*0.85*1) = 47.
        assert_eq!(equip_base_y(SCREEN_H, 0.0, 10, SCALE), 127.0);
        // `Main.cs:41145`: with all 8 base slots + 2 extras.
        assert_eq!(equip_base_y(1000.0, 0.0, 10, SCALE), 174.0);
    }

    #[test]
    fn m_h_pushes_the_equipment_block_down() {
        // `Main.cs:42231`: `num20 = 174 + Main.mH` — 430 with the minimap HUD
        // live (`mH = 256`, `Main.cs:45780`) and 174 without it.
        assert_eq!(equip_base_y(900.0, 256.0, 8, SCALE), 430.0);
        assert_eq!(equip_base_y(900.0, 0.0, 8, SCALE), 174.0);
    }

    #[test]
    fn equip_tint_uses_loadout1_palette() {
        // `ItemSlot.cs:365-371` row 0 = green/teal/blue; multiplied by
        // `Main.inventoryBack` (`ItemSlot.cs:2785`). No flash (loadout 0).
        let back = INVENTORY_BACK;
        let armor = equip_tint(10, back, 0, 0.0);
        // A08-0334 / `new Color(Vector4)` (`ItemSlot.cs:2791`) truncates the
        // product to a byte: (50,106,64) * 220/255 = (43.14, 91.45, 55.22).
        assert!((armor[0] - 43.0 / 255.0).abs() < 1e-6);
        assert!(armor[1] > armor[0] && armor[1] > armor[2], "armour slot is green");
        let vanity = equip_tint(11, back, 0, 0.0);
        assert!(vanity[2] > vanity[0], "vanity slot is teal");
        let dye = equip_tint(12, back, 0, 0.0);
        assert!(dye[2] > dye[1], "dye slot is blue");
        // Contexts without a loadout colour keep the plain background.
        assert_eq!(equip_tint(16, back, 0, 0.0), back);
        assert_eq!(equip_tint(33, back, 0, 0.0), back);
    }

    /// W4-g55 — the tint follows the current loadout's palette row
    /// (`ItemSlot.LoadoutSlotColors[loadoutIndex]`, `ItemSlot.cs:2825`) and the
    /// change-flash lerps it toward white (`GetColorByLoadout:2791`).
    #[test]
    fn w4_g55_the_tint_follows_the_loadout_and_flash() {
        let back = INVENTORY_BACK;
        // Loadout 1 (blue row): the armour slot's blue channel dominates.
        let l1 = equip_tint(10, back, 1, 0.0);
        assert!(l1[2] > l1[0], "loadout 2 armour is blue");
        // Loadout 2 (red row): the armour slot's red channel dominates.
        let l2 = equip_tint(10, back, 2, 0.0);
        assert!(l2[0] > l2[1] && l2[0] > l2[2], "loadout 3 armour is red");
        // A full flash (factor 1) lerps every channel to white.
        let flashed = equip_tint(10, back, 0, 1.0);
        assert_eq!(flashed, [1.0; 4]);
        // The flash factor decays over 30 frames and is 0 when flashy is off.
        assert_eq!(loadout_flash(0.0, 0.0, true), 0.125); // 0.5^3 at elapsed 0
        assert_eq!(loadout_flash(0.0, 30.0, true), 0.0);
        assert_eq!(loadout_flash(0.0, 0.0, false), 0.0);
        assert_eq!(loadout_flash(f32::NEG_INFINITY, 100.0, true), 0.0);
    }

    /// A08-0129 / `Main.cs:43054`: `int state = -1` — `DrawLoadoutButtons`
    /// only runs on the equipment page (`:42483`), so the default hit must not
    /// claim loadout 0 ("Loadout 1") on the housing/misc pages.
    #[test]
    fn a08_0129_default_loadout_hover_is_minus_one() {
        let hit = InventoryHit::default();
        assert_eq!(hit.loadout_hover, -1);
        assert!(hit.hovered.is_none());
        assert_eq!(hit.hover_ticks, 0);
    }

    /// A08-0130 / `Main.cs:42116` (+ `:42853`, `:42871`, `:42320`, `:42353`,
    /// `:42525`, `:43494`, `ChestUI.cs:378`): every slot/tick hover probe in
    /// `draw` is gated on `!PlayerInput.IgnoreMouseInterface`.
    #[test]
    fn a08_0130_slot_hover_probes_gate_on_ignore_mouse_interface() {
        let src = include_str!("inventory.rs");
        let start = src.find("pub fn draw(").expect("draw");
        let end = src[start..].find("fn bank_button_pos").expect("bank_button_pos") + start;
        let body = &src[start..end];
        assert!(body.contains("let slot_hover = !ignore_mouse_interface;"));
        // Grid, coins, ammo, misc equip/dye, three ticks, armour/vanity/dye,
        // trash and the bank grid.
        assert_eq!(body.matches("if slot_hover &&").count(), 13);
        // No slot probe is left ungated.
        assert!(!body.contains("if hit.hovered.is_none() && hit_test("));
        assert!(!body.contains("if hit.hovered.is_none() && misc_hit("));
        assert!(!body.contains("if hit.hovered.is_none() && coin_ammo_hit("));
    }

    /// A08-0337 / `ItemSlot.cs:2340-2353`: the blocked pulse is drawn only for
    /// contexts 0/1/2/32; the bank panel (context 4 = piggy/safe/forge) must
    /// query its own context, so a (32, idx) pulse never leaks into it.
    #[test]
    fn a08_0337_bank_pulse_uses_slot_context() {
        let src = include_str!("inventory.rs");
        let start = src.find("pub fn draw(").expect("draw");
        let end = src[start..].find("fn bank_button_pos").expect("bank_button_pos") + start;
        let body = &src[start..end];
        assert!(body.contains("glow.and_then(|g| g.blocked_pulse(context, idx as i32))"));
        assert!(!body.contains("g.blocked_pulse(32,"));
        // The pulse map distinguishes the vault key from the bank context.
        let mut g = crate::ui::glow::GlowState::default();
        g.add_blocked_pulse(32, 5);
        assert!(g.blocked_pulse(32, 5).is_some());
        assert!(g.blocked_pulse(4, 5).is_none());
    }

    /// A08-0334 / `ItemSlot.cs:2791-2797`: `GetColorByLoadout` quantises
    /// `color * inventoryBack` through `Color(Vector4)` to bytes and lerps to
    /// white in XNA byte space, not in raw float.
    #[test]
    fn a08_0334_equip_tint_matches_byte_space_color_lerp() {
        let back = [220.0 / 255.0; 4];
        // Base bytes: 50*220/255=43.14->43, 106*220/255=91.45->91,
        // 64*220/255=55.22->55, alpha 220.
        assert_eq!(
            equip_tint(10, back, 0, 0.0),
            super::super::color::tint([43, 91, 55, 220])
        );
        // Half flash: byte-space lerp (43,91,55,220) -> white by 0.5
        // = (149, 173, 155, 237).
        assert_eq!(
            equip_tint(10, back, 0, 0.5),
            super::super::color::tint([149, 173, 155, 237])
        );
    }

    #[test]
    fn equipment_row_shift_of_four() {
        // `Main.cs:41374,41412-41414`: the `> 2` rows drop 4 px.
        assert_eq!(equip_row_y(174.0, 0, false, SCALE), 174.0);
        assert_eq!(equip_row_y(174.0, 2, false, SCALE), 269.0);
        assert_eq!(equip_row_y(174.0, 3, true, SCALE), 320.0);
        assert_eq!(
            equip_row_y(174.0, 3, true, SCALE) - equip_row_y(174.0, 3, false, SCALE),
            EQUIP_ROW_SHIFT
        );
    }

    #[test]
    fn misc_row_pitch_is_47() {
        // `Main.cs:42309`: num24 + m*47, num24 = 174.
        assert_eq!(misc_row_y(174.0, 0), 174.0);
        assert_eq!(misc_row_y(174.0, 1), 221.0);
        assert_eq!(misc_row_y(174.0, 2), 268.0);
        assert_eq!(misc_row_y(174.0, 3), 315.0);
        assert_eq!(misc_row_y(174.0, 4), 362.0);
    }

    /// c2504 (`Main.cs:42311-42312`, `:42351-42353`) — the Super Cart tick's
    /// box is the `InventoryTickOn` 16x12 rect `r2` was built with, NOT the
    /// 18x18 `Extra[255]/[256]` sprite drawn into it (`:42388`): the recentre
    /// only re-anchors it (integer half-offsets cancel exactly).
    #[test]
    fn c2504_super_cart_hit_uses_the_inventory_tick_box() {
        let pos = Vec2::new(14.0, 172.0);
        let tick = (16.0, 12.0);
        assert!(super_cart_tick_hit(
            Vec2::new(pos.x + 15.9, pos.y + 11.9),
            pos,
            tick
        ));
        // Inside the 18x18 Extra sprite but outside the 16x12 box.
        assert!(!super_cart_tick_hit(
            Vec2::new(pos.x + 16.0, pos.y + 6.0),
            pos,
            tick
        ));
        assert!(!super_cart_tick_hit(
            Vec2::new(pos.x + 8.0, pos.y + 12.0),
            pos,
            tick
        ));
        // The click path shares the same box (`:42353`).
        let base_y = 174.0;
        let p = super_cart_tick_pos(1600.0, base_y, tick);
        assert_eq!(
            misc_tick_click(
                1600.0,
                base_y,
                Vec2::new(p.x + 2.0, p.y + 2.0),
                tick,
                true,
                true
            ),
            Some((2, true))
        );
        assert_eq!(
            misc_tick_click(
                1600.0,
                base_y,
                Vec2::new(p.x + tick.0, p.y + 2.0),
                tick,
                true,
                true
            ),
            None
        );
    }

    #[test]
    fn trash_position() {
        // `Main.cs:42352-42353`.
        assert_eq!((TRASH_X, TRASH_Y), (448.0, 258.0));
    }

    /// `Main.cs:41425-41427`: `num41 = screenWidth - 58` and `num42 =
    /// (int)((num20 - 2) + num37*56*scale)`, `+num33` (4) on the accessory rows.
    #[test]
    fn the_accessory_ticks_sit_at_the_vanillas_x_and_row() {
        let base_y = equip_page_base_y(SCREEN_H, 0.0, NO_EXTRA);
        assert_eq!(base_y, 174.0, "`num20 = 174 + Main.mH` at 900 px");
        // Row 0 is the helmet (no tick); the first accessory is row 3, so its
        // tick is row 3's y minus 2, shifted by the 4 px lower block.
        let tick = tick_pos(SCREEN_W, base_y, 0, false);
        assert_eq!(tick, Vec2::new(1542.0, 172.0));
        let rects = accessory_tick_rects(
            Vec2::new(SCREEN_W, SCREEN_H),
            base_y,
            (16.0, 16.0),
            NO_EXTRA,
        );
        // `EQUIP_PAGE_MISC`'s sibling: with neither the Demon Heart nor master
        // mode, `Player.armor[8]`/`[9]` are not drawn, so the column ends at
        // index 7 — five accessories, five ticks (armour 0..2 carry none).
        assert_eq!(rects.len(), 5, "armour 3..=7 carry the ticks");
        assert_eq!(rects[0].0, 3, "the first accessory is `Player.armor[3]`");
        // `(int)(174 - 2 + 3*56*0.85) + 4` = 314 + 4.
        assert_eq!(rects[0].1[0], 1542.0);
        assert_eq!(rects[0].1[1], 318.0);
        // The last row is 7: `(int)(172 + 7*47.6) + 4` = 505 + 4.
        assert_eq!(rects[4].0, 7);
        assert_eq!(rects[4].1[1], 509.0);
    }

    /// `Rectangle.Contains` (`Main.cs:41428`) excludes the right/bottom edges and
    /// the tick is only live while the cursor holds nothing (`:41430`).
    #[test]
    fn the_tick_hit_is_half_open_and_needs_an_air_cursor() {
        let screen = Vec2::new(SCREEN_W, SCREEN_H);
        let base_y = equip_page_base_y(SCREEN_H, 0.0, NO_EXTRA);
        let r = accessory_tick_rects(screen, base_y, (16.0, 16.0), NO_EXTRA)[0].1;
        let inside = Vec2::new(r[0] + 1.0, r[1] + 1.0);
        assert_eq!(
            accessory_tick_click(screen, base_y, inside, (16.0, 16.0), true, NO_EXTRA),
            Some(3)
        );
        // The right and bottom edges are outside the rectangle.
        let edge = Vec2::new(r[0] + r[2], r[1] + 1.0);
        assert_eq!(
            accessory_tick_click(screen, base_y, edge, (16.0, 16.0), true, NO_EXTRA),
            None
        );
        let edge = Vec2::new(r[0] + 1.0, r[1] + r[3]);
        assert_eq!(
            accessory_tick_click(screen, base_y, edge, (16.0, 16.0), true, NO_EXTRA),
            None
        );
        // `Main.mouseItem.IsAir` (`:41430`): a held stack disables every tick.
        assert_eq!(
            accessory_tick_click(screen, base_y, inside, (16.0, 16.0), false, NO_EXTRA),
            None
        );
        // The armour slots 0..2 have no tick at all.
        for (idx, _) in accessory_tick_rects(screen, base_y, (16.0, 16.0), NO_EXTRA) {
            assert!(idx > 2, "slot {idx} must not carry a tick");
        }
    }

    /// The `num38 > 2` gate means the tick rows are offset by the three armour
    /// slots: row 3 of the column is the first accessory.
    #[test]
    fn the_tick_row_follows_the_slot_row() {
        let base_y = equip_page_base_y(SCREEN_H, 0.0, NO_EXTRA);
        for (idx, rect) in accessory_tick_rects(
            Vec2::new(SCREEN_W, SCREEN_H),
            base_y,
            (16.0, 16.0),
            NO_EXTRA,
        ) {
            // The armour column draws rows 0..=7 in `Player.armor` order, so the
            // armour index **is** the drawn row (`num37`).
            let slot_y = equip_row_y(base_y, idx, true, SCALE);
            assert!(
                (rect[1] - (slot_y - 2.0)).abs() <= 1.0,
                "slot {idx}: tick {} vs slot {slot_y}",
                rect[1]
            );
        }
    }

    /// `equip_cell_at` resolves the same cells `draw` hovers: the armour,
    /// vanity and dye columns, the misc page's two columns, and nothing on the
    /// housing page.
    #[test]
    fn equip_cell_at_matches_the_drawn_columns() {
        let screen = Vec2::new(SCREEN_W, SCREEN_H);
        let base_y = equip_page_base_y(SCREEN_H, 0.0, NO_EXTRA);
        let (armor_x, vanity_x, dye_x) = (
            equip_column_x(EquipColumn::Armor, SCREEN_W),
            equip_column_x(EquipColumn::Vanity, SCREEN_W),
            equip_column_x(EquipColumn::Dye, SCREEN_W),
        );
        // The centre of a cell is inside its own rectangle.
        let at = |x: f32, row: usize, lower: bool| {
            Vec2::new(x + 10.0, equip_row_y(base_y, row, lower, SCALE) + 10.0)
        };
        assert_eq!(
            equip_cell_at(at(armor_x, 0, false), screen, 0.0, 0, 52.0, NO_EXTRA),
            Some((8, 0))
        );
        assert_eq!(
            equip_cell_at(at(armor_x, 2, false), screen, 0.0, 0, 52.0, NO_EXTRA),
            Some((8, 2))
        );
        // `num38 > 2` switches to context 10 and the 4 px lower block.
        assert_eq!(
            equip_cell_at(at(armor_x, 3, true), screen, 0.0, 0, 52.0, NO_EXTRA),
            Some((10, 3))
        );
        assert_eq!(
            equip_cell_at(at(armor_x, 7, true), screen, 0.0, 0, 52.0, NO_EXTRA),
            Some((10, 7))
        );
        // Vanity `Player.armor[10..19]`.
        assert_eq!(
            equip_cell_at(at(vanity_x, 0, false), screen, 0.0, 0, 52.0, NO_EXTRA),
            Some((9, 10))
        );
        assert_eq!(
            equip_cell_at(at(vanity_x, 3, true), screen, 0.0, 0, 52.0, NO_EXTRA),
            Some((11, 13))
        );
        // Dyes.
        assert_eq!(
            equip_cell_at(at(dye_x, 0, false), screen, 0.0, 0, 52.0, NO_EXTRA),
            Some((12, 0))
        );
        assert_eq!(
            equip_cell_at(at(dye_x, 3, true), screen, 0.0, 0, 52.0, NO_EXTRA),
            Some((12, 3))
        );
        // Misc page: `miscEquips` at screenWidth-92, `miscDyes` one 47 left.
        let misc_x = SCREEN_W - 92.0;
        let misc = |x: f32, row: usize| Vec2::new(x + 10.0, misc_row_y(base_y, row) + 10.0);
        assert_eq!(
            equip_cell_at(
                misc(misc_x, 0),
                screen,
                0.0,
                EQUIP_PAGE_MISC,
                52.0,
                NO_EXTRA
            ),
            Some((19, 0))
        );
        assert_eq!(
            equip_cell_at(
                misc(misc_x, 4),
                screen,
                0.0,
                EQUIP_PAGE_MISC,
                52.0,
                NO_EXTRA
            ),
            Some((16, 4))
        );
        assert_eq!(
            equip_cell_at(
                misc(misc_x - MISC_PITCH, 2),
                screen,
                0.0,
                EQUIP_PAGE_MISC,
                52.0,
                NO_EXTRA
            ),
            Some((33, 2))
        );
        // The housing page answers `None` (its own cells own the pointer).
        assert_eq!(
            equip_cell_at(
                at(armor_x, 0, false),
                screen,
                0.0,
                EQUIP_PAGE_HOUSING,
                52.0,
                NO_EXTRA
            ),
            None
        );
        // Nothing outside the columns.
        assert_eq!(
            equip_cell_at(Vec2::new(10.0, 10.0), screen, 0.0, 0, 52.0, NO_EXTRA),
            None
        );
    }

    /// W4-g87 — the Demon Heart's slot-8 row JOINS the columns once the
    /// unlock shows it (`Main.cs:41381`/`:41398` flag4): the armour column
    /// gains a 9th drawn row (index 8, drawn row 8), the tick column a 6th
    /// tick, and the defense anchor drops one row (`num35 = num19 - 1 = 8`).
    #[test]
    fn w4_g87_the_demon_heart_row_joins_the_columns() {
        let screen = Vec2::new(SCREEN_W, SCREEN_H);
        let base_y = equip_page_base_y(SCREEN_H, 0.0, DH_EXTRA);
        assert_eq!(base_y, 174.0, "9 rows < 10: no collapse at 900 px");
        let rects = accessory_tick_rects(screen, base_y, (16.0, 16.0), DH_EXTRA);
        assert_eq!(rects.len(), 6, "armour 3..=8 carry the ticks");
        assert_eq!(rects[5].0, 8, "the Demon Heart row is `Player.armor[8]`");
        // Row 8: `(int)(172 + 8*47.6) + 4` = 552 + 4.
        assert_eq!(rects[5].1[1], 556.0);
        // The cell hit resolves row 8 in all three columns.
        let armor_x = equip_column_x(EquipColumn::Armor, SCREEN_W);
        let vanity_x = equip_column_x(EquipColumn::Vanity, SCREEN_W);
        let dye_x = equip_column_x(EquipColumn::Dye, SCREEN_W);
        let at =
            |x: f32, row: usize| Vec2::new(x + 10.0, equip_row_y(base_y, row, true, SCALE) + 10.0);
        assert_eq!(
            equip_cell_at(at(armor_x, 8), screen, 0.0, 0, 52.0, DH_EXTRA),
            Some((10, 8))
        );
        assert_eq!(
            equip_cell_at(at(vanity_x, 8), screen, 0.0, 0, 52.0, DH_EXTRA),
            Some((11, 18))
        );
        assert_eq!(
            equip_cell_at(at(dye_x, 8), screen, 0.0, 0, 52.0, DH_EXTRA),
            Some((12, 8))
        );
        // Slot 9 stays hidden (no master mode).
        assert_eq!(
            equip_cell_at(at(armor_x, 9), screen, 0.0, 0, 52.0, DH_EXTRA),
            None
        );
        // The tick click flips index 8's hide flag target.
        let r = rects[5].1;
        assert_eq!(
            accessory_tick_click(
                screen,
                base_y,
                Vec2::new(r[0] + 1.0, r[1] + 1.0),
                (16.0, 16.0),
                true,
                DH_EXTRA
            ),
            Some(8)
        );
    }

    /// W4-g87 — a SHOWN-but-LOCKED row (a stored item, no unlock: the
    /// `CanDemonHeartAccessoryBeShown` item legs) keeps the dim background
    /// (`Main.cs:41452` flag6 false → color2) while an unlocked row keeps
    /// `Main.inventoryBack`; the classic rows are always unlocked.
    #[test]
    fn w4_g87_a_shown_locked_row_dims() {
        let stored = ExtraAccessoryShow {
            demon_heart: true, // shown by the stored item
            master: false,
            slot8_unlocked: false, // but NOT unlocked (classic world)
            slot9_unlocked: false,
        };
        assert!(!stored.hides(8), "the stored row shows");
        assert!(!stored.slot_unlocked(8), "but it is locked → dim");
        assert!(stored.slot_unlocked(3), "the classic rows stay unlocked");
        assert!(DH_EXTRA.slot_unlocked(8), "the used-heart row is unlocked");
        assert!(
            !DH_EXTRA.slot_unlocked(9),
            "slot 9 stays locked (no master)"
        );
    }

    /// K1-19 — the bank panel is `ChestUI`'s exact grid: `(73, invBottom=258)`
    /// 10×4 at `CHEST_SCALE`, not the old invented `y=470` layout.
    #[test]
    fn k1_19_the_bank_uses_the_chestui_grid() {
        assert_eq!(BANK_COLS, 10);
        assert_eq!(bank_pos(0, 0), Vec2::new(73.0, 258.0));
        // `(int)(73 + 9*56*0.755)` = 453, i.e. the col-9 cell shares the
        // trash's x (the vanilla 1-px overlap), and row 3 ends at 458.
        assert_eq!(bank_pos(9, 0).x, 453.0);
        assert_eq!(bank_pos(0, 3).y, 384.0);
        // The button row starts at `invBottom + 40 = 298`, 26 px apart.
        assert_eq!(bank_button_pos(0), Vec2::new(506.0, 298.0));
        assert_eq!(bank_button_pos(4), Vec2::new(506.0, 402.0));
    }

    /// K1-18 — `Main.ChestOrShopUIVisible`: any non-`-1` chest (the banks too)
    /// shifts the trash, a closed chest defers to the shop, and the crafting UI
    /// hides the shift entirely.
    #[test]
    fn k1_18_the_trash_shift_gate_covers_banks_and_the_crafting_ui() {
        assert!(!chest_or_shop_ui_visible(-1, false, false), "closed → no shift");
        assert!(chest_or_shop_ui_visible(-1, true, false), "shop → shift");
        assert!(chest_or_shop_ui_visible(0, false, false), "world chest → shift");
        for bank in -5..=-2 {
            assert!(chest_or_shop_ui_visible(bank, false, false), "bank {bank} → shift");
            assert!(
                !chest_or_shop_ui_visible(bank, false, true),
                "NewCraftingUI.Visible hides the shift"
            );
        }
        // The raw quick-stack gate ignores crafting visibility.
        assert!(!chest_or_shop_open(-1, false));
        assert!(chest_or_shop_open(-2, false));
    }

    /// K1-16 — the inventory labels pulse all four channels with
    /// `mouseTextColor`; the chest/bank title keeps `A = 255` (`ChestUI.cs:159-161`).
    /// A08-0310: the title arrives in XNA byte space (`(int)(255 * factor)` —
    /// `m = 200` → 227.5 → 227), not as the continuous float.
    #[test]
    fn k1_16_labels_and_the_chest_title_use_the_right_pulse() {
        let pulse = super::super::UiPulse {
            text: 200.0 / 255.0,
            ..Default::default()
        };
        assert_eq!(label_color(pulse), [200.0 / 255.0; 4]);
        let c = chest_label_color(pulse);
        assert_eq!(c[3], 1.0, "the chest title stays opaque");
        let byte = 227.0 / 255.0;
        assert_eq!(c, [byte, byte, byte, 1.0]);
    }

    /// c2505 — `ChestUI.cs:184-197`: while the bank panel is open,
    /// `DrawButtons` walks ids 0..6; the hidden RenameChest (5) and
    /// RenameChestCancel (6) still run `UpdateHover(ID, false)` — clear the
    /// hover bit and decay the scale 0.05 toward 0.75 (`:53-77`).
    #[test]
    fn c2505_hidden_bank_buttons_decay_hover_and_scale() {
        let mut scales = [chest::BUTTON_SCALE_MIN; chest::BUTTON_COUNT];
        let mut hovered = [false; chest::BUTTON_COUNT];
        scales[5] = 1.0;
        hovered[5] = true;
        scales[6] = 0.9;
        hovered[6] = true;
        scales[2] = 0.9; // a visible button's state is untouched by the helper
        hovered[2] = true;
        bank_decay_hidden_buttons(-2, false, &mut scales, &mut hovered);
        assert!(!hovered[5], "hidden id 5 clears its hover bit");
        assert!((scales[5] - 0.95).abs() < 1e-6, "1.0 - 0.05");
        assert!(!hovered[6]);
        assert!((scales[6] - 0.85).abs() < 1e-6, "0.9 - 0.05");
        assert!(hovered[2]);
        assert!((scales[2] - 0.9).abs() < 1e-6, "visible ids 0..4 untouched");
        // `Main.editChest` keeps id 6 visible in the C# (`:193`), so it is
        // not decayed; id 5 still is (`chest < -1`).
        scales[5] = 0.9;
        scales[6] = 0.9;
        hovered[5] = true;
        hovered[6] = true;
        bank_decay_hidden_buttons(-2, true, &mut scales, &mut hovered);
        assert!(!hovered[5]);
        assert!((scales[5] - 0.85).abs() < 1e-6);
        assert!(hovered[6], "editChest shows id 6, so its hover stays");
        assert!((scales[6] - 0.9).abs() < 1e-6);
        // The decay floors at the 0.75 minimum (`:72-75`).
        for _ in 0..10 {
            bank_decay_hidden_buttons(-2, false, &mut scales, &mut hovered);
        }
        assert_eq!(scales[5], chest::BUTTON_SCALE_MIN);
        assert_eq!(scales[6], chest::BUTTON_SCALE_MIN);
    }

    /// c23256/c23257 — `TryGetSlotColor` (`ItemSlot.cs:2805-2833`) mapping:
    /// contexts 8/10 -> palette col 0, 9/11 -> col 1, 12 -> col 2, raw bytes.
    #[test]
    fn loadout_highlight_rgb_maps_contexts_to_the_raw_palette() {
        assert_eq!(loadout_highlight_rgb(0, 8), Some([50, 106, 64]));
        assert_eq!(loadout_highlight_rgb(0, 10), Some([50, 106, 64]));
        assert_eq!(loadout_highlight_rgb(0, 9), Some([46, 106, 98]));
        assert_eq!(loadout_highlight_rgb(0, 11), Some([46, 106, 98]));
        assert_eq!(loadout_highlight_rgb(0, 12), Some([45, 85, 105]));
        assert_eq!(loadout_highlight_rgb(1, 8), Some([35, 106, 126]));
        assert_eq!(loadout_highlight_rgb(2, 12), Some([84, 37, 87]));
        assert_eq!(loadout_highlight_rgb(3, 8), None, "loadout out of range");
        assert_eq!(loadout_highlight_rgb(0, 33), None, "not a Back13 context");
    }

    /// C0530 (`Main.cs:42379`/`:42549`): the misc pet/light ticks and the
    /// accessory visibility tick draw `Color.White * 0.7f` = (178,178,178,178)
    /// — XNA premultiplied tint dims every channel, not just alpha.
    #[test]
    fn a5_c0530_tick_sprites_use_white_times_07_tint() {
        let src = include_str!("inventory.rs").replace("\r\n", "\n");
        let prod = src
            .split("\n#[cfg(test)]\nmod tests {")
            .next()
            .expect("production half");
        assert!(
            !prod.contains("[1.0, 1.0, 1.0, 0.7]"),
            "no alpha-only tick tint left"
        );
        let want = "super::color::tint(super::color::mul([255; 4], 0.7))";
        assert_eq!(
            prod.matches(want).count(),
            2,
            "both tick sites (misc pet/light and accessory visibility) use the XNA multiply"
        );
        assert_eq!(super::super::color::mul([255; 4], 0.7), [178, 178, 178, 178]);
        assert_eq!(
            super::super::color::tint(super::super::color::mul([255; 4], 0.7)),
            [178.0 / 255.0; 4]
        );
    }
}
