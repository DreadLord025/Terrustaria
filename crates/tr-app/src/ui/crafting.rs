//! The modern crafting panel: a faithful port of `NewCraftingUI`
//! (`decompiled/Terraria/GameContent/UI/NewCraftingUI.cs`) drawn as static chrome.
//!
//! P3 scope (spec §9.2): the cyan 9-slice frame, the title, the search bar, the
//! 11-tab filter strip, the separator, the recipe grid + auto-hidden
//! scrollbar, the detail area and the two toggles with their selected-crafting
//! indicator. The grid's entries are live (i46 craft): each cell runs the
//! `ItemGrid.DrawSlot` machine through [`super::crafting_grid`] (W4-f23
//! wiring) — the hover gate, the `Available` tint and the selected-recipe
//! `Inventory_Back24` overlay (`NewCraftingUI.cs:55-75`, `ItemSlot.cs:2355-2358`).
//!
//! Geometry: children are laid out against their parent's *inner* dimensions
//! (`UIElement.cs:287` `Recalculate`), i.e. the outer rect offset by the padding.

use glam::Vec2;
use tr_render::{SheetRect, SpriteRenderer};

use super::color;
use super::in_rect;
use super::panel;
use super::slot;
use super::text::{draw_border_string, draw_border_string_faded, hud_text_width, BorderFont};
use crate::assets;
use crate::item::{EMPTY_SLOT, ItemSlot};

/// Every static rectangle of the panel, derived from `screen` exactly as the
/// `UIElement` layout pass does (`UIElement.cs:306-322`). Kept pure for tests.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    /// `NewCraftingUI` itself: `20, 312, 490, screenH-350`
    /// (`NewCraftingUI.cs:300-306`, `Height = (-350, 1)` fill).
    pub state: [f32; 4],
    /// The background `UIPanel`'s outer rect (`:319-325`).
    pub panel: [f32; 4],
    /// The panel's content rect — padding 12 (`UIPanel.cs:32`), right 8
    /// (`NewCraftingUI.cs:324`).
    pub inner: [f32; 4],
    /// `UIText` draw origin, already shifted by `Y -= 2*textScale`
    /// (`:331-337`, `UIText.cs:138`).
    pub title: [f32; 2],
    /// `UIWrappedSearchBar` outer rect (`:338-342`, `UIWrappedSearchBar.cs:81`).
    pub search: [f32; 4],
    /// `UIImageButton` (`Button_Search_2`, 22x22, `UIImageButton.cs:31-32`).
    pub search_button: [f32; 4],
    /// The inner `UIPanel` — the text field (`UIWrappedSearchBar.cs:110-116`).
    pub search_box: [f32; 4],
    /// `SearchCancel` (24x24), a child of the *box* (`:142-147`).
    pub search_cancel: [f32; 4],
    /// `UICreativeItemsInfiniteFilteringOptions`
    /// (`UICreativeItemsInfiniteFilteringOptions.cs:40-44`).
    pub filter_strip: [f32; 4],
    /// `_gridContainer` (`:352-357` + `:407-415`).
    pub grid: [f32; 4],
    /// The `UIHorizontalSeparator` (`:359-363`).
    pub separator: [f32; 4],
    /// The `UIList` (`:367-373`).
    pub list: [f32; 4],
    /// The `UIScrollbar` (`:375-383`).
    pub scrollbar: [f32; 4],
    /// The detail-area origin = state inner TL + (24, 73) (`:438`).
    pub detail: [f32; 2],
    /// The grid toggle centre, `(42, 285)` or `(82, 285)` (`:484-490`).
    pub grid_toggle: [f32; 2],
    /// The nearby-chests toggle centre, 40 px right of the grid toggle
    /// (`:491-494`).
    pub nearby_toggle: [f32; 2],
}

/// `title_width` is `UIText("Crafting")`'s measured `_textSize.X`
/// (`NewCraftingUI.cs:424`), i.e. `hud_text_width(r, lookups, "Crafting", 1.0)`
/// (`crates/tr-app/src/ui/text.rs:67`). It is the only input beyond `screen`,
/// because the search bar is right-aligned and inset by the title (`:424-425`).
pub fn layout(screen: Vec2, title_width: f32, difficulty_3_and_creative_unblocked: bool) -> Layout {
    layout_with_guide(
        screen,
        title_width,
        difficulty_3_and_creative_unblocked,
        false,
    )
}

/// [`layout`] with the guide-menu grid height: `UpdateCraftAreaSize` sizes the
/// grid container `Height = -num` with `num = Main.InGuideCraftMenu ? 130 : 77`
/// (`NewCraftingUI.cs:407-417`), so the guide slot at `detail + (0, 58)` does
/// not overlap the first recipe rows. The legacy [`layout`] keeps the non-guide
/// height (the port cannot open guide mode yet — `ui/mod.rs:1827-1828`).
pub fn layout_with_guide(
    screen: Vec2,
    title_width: f32,
    difficulty_3_and_creative_unblocked: bool,
    guide_mode: bool,
) -> Layout {
    // `NewCraftingUI` (`:300-306`): Left 20, Top 312, Width 490, Height (-350, 1)
    // fill, padding 0. The parent state covers the whole screen
    // (`Main.cs:41706-41709`).
    let state = [20.0, 312.0, 490.0, screen.y - 350.0];
    let state_h = state[3];
    // The state's single child, `totalContainer`, fills it with no padding
    // (`:307-314`).

    // `uIPanel` (`:319-325`): Width fill (490), Height (-38, 1), Top 38,
    // `PaddingRight = 8`.
    let panel = [20.0, 312.0 + 38.0, 490.0, state_h - 38.0];
    // Panel padding: `SetPadding(_cornerSize = 12)` (`UIPanel.cs:32`), then
    // `PaddingRight = 8` (`NewCraftingUI.cs:324`).
    let inner = [
        panel[0] + 12.0,
        panel[1] + 12.0,
        panel[2] - 12.0 - 8.0,
        panel[3] - 12.0 - 12.0,
    ];

    // `UIText _text` (`:331-335`): Left -1, Top -2 inside the panel's inner rect;
    // `UIText.DrawSelf` then draws at `position.Y -= 2f * _textScale`
    // (`UIText.cs:138`).
    let title = [inner[0] - 1.0, inner[1] - 2.0 - 2.0];

    // `UIWrappedSearchBar` (`:338-342`): H 24 (`UIWrappedSearchBar.cs:81`), Top -4,
    // HAlign 1; Width = (-titleWidth - 10, 1) (`NewCraftingUI.cs:424`).
    let search_w = inner[2] - title_width - 10.0;
    let search = [
        inner[0] + inner[2] - search_w,
        inner[1] - 4.0,
        search_w,
        24.0,
    ];
    // The search button (`UIWrappedSearchBar.cs:102-105`): the 22x22
    // `Button_Search_2` (`UIImageButton.cs:31-32`), HAlign 0, VAlign 0.5.
    let search_button = [
        search[0],
        search[1] + (24.0 - 22.0) * 0.5,
        22.0,
        22.0,
    ];
    // The box panel (`:110-116`): W = (-22 - 3, 1), VAlign 0.5, HAlign 1.
    let box_w = search_w - 22.0 - 3.0;
    let search_box = [
        search[0] + search[2] - box_w,
        search[1],
        box_w,
        24.0,
    ];
    // The cancel button (`:142-147`): a child of the *box* (padding 0, `:124`),
    // 24x24 sheet, HAlign 1, VAlign 0.5, Left -2 — hence the fixed x.
    let search_cancel = [
        search_box[0] + search_box[2] - 24.0 - 2.0,
        search_box[1],
        24.0,
        24.0,
    ];

    // `_gridContainer` (`:352-357`): fill both, VAlign 1; Height = (-num, 1)
    // with `num = Main.InGuideCraftMenu ? 130 : 77` (`:407-417`,
    // `UpdateCraftAreaSize`).
    let grid_h = inner[3] - if guide_mode { 130.0 } else { 77.0 };
    let grid = [
        inner[0],
        inner[1] + inner[3] - grid_h,
        inner[2],
        grid_h,
    ];

    // `UIHorizontalSeparator` (`:359-363`): W = (-8, 1), HAlign 0.5; H is the
    // sheet's height, 4 (`UIHorizontalSeparator.cs:28`).
    let sep_w = grid[2] - 8.0;
    let separator = [
        grid[0] + grid[2] * 0.5 - sep_w * 0.5,
        grid[1],
        sep_w,
        4.0,
    ];

    // The `UIList` (`:367-373`): W = (-20, 1), H = (-7, 1), VAlign 1, HAlign 0.
    let list_h = grid[3] - 7.0;
    let list = [
        grid[0],
        grid[1] + grid[3] - list_h,
        grid[2] - 20.0,
        list_h,
    ];

    // The `UIScrollbar` (`:375-383`): W 20 (`UIScrollbar.cs:59`), H = (-4*2 - 11, 1)
    // (`:379` with `num = 4f`, `:375`), Top -4, VAlign 1, HAlign 1.
    let sb_h = grid[3] - 19.0;
    let scrollbar = [
        grid[0] + grid[2] - 20.0,
        grid[1] + grid[3] - sb_h - 4.0,
        20.0,
        sb_h,
    ];

    // The filter strip (`:387-390`): HAlign 0.5 on `totalContainer`; H 40,
    // W 40 * 11 filters, Top 4
    // (`UICreativeItemsInfiniteFilteringOptions.cs:40-44`).
    let strip_w = 40.0 * 11.0;
    let filter_strip = [
        20.0 + 490.0 * 0.5 - strip_w * 0.5,
        312.0 + 4.0,
        strip_w,
        40.0,
    ];

    // The detail-area origin (`:438`): the state's inner TL + (24, 73); the state
    // has no padding, so inner == outer.
    let detail = [state[0] + 24.0, state[1] + 73.0];

    // The toggles (`:484-495`): `num2 = 42`, `num3 = 285`; `num2 += 40` when
    // `Main.LocalPlayer.difficulty == 3 && !Main.CreativeMenu.Blocked` (`:486-489`),
    // and the nearby toggle follows another 40 px right (`:491`).
    let toggle_x = if difficulty_3_and_creative_unblocked {
        42.0 + 40.0
    } else {
        42.0
    };
    let grid_toggle = [toggle_x, 285.0];
    let nearby_toggle = [toggle_x + 40.0, 285.0];

    Layout {
        state,
        panel,
        inner,
        title,
        search,
        search_button,
        search_box,
        search_cancel,
        filter_strip,
        grid,
        separator,
        list,
        scrollbar,
        detail,
        grid_toggle,
        nearby_toggle,
    }
}

/// `Main.OurFavoriteColor` (`Main.cs:66748`).
const FAVORITE_COLOR: [u8; 4] = [255, 231, 69, 255];
/// [`FAVORITE_COLOR`] as the renderer's float tint — the focused search box's
/// border (`UIWrappedSearchBar.cs:201`).
const FAVORITE_COLOR_F32: [f32; 4] = [1.0, 231.0 / 255.0, 69.0 / 255.0, 1.0];
/// The indicator's `num = 16` offset (`Utils.cs:2899`).
const INDICATOR_BASE: f32 = 16.0;

/// `Utils.DrawSelectedCraftingBarIndicator` (`Utils.cs:2897-2908`): sixteen `32 x 2`
/// fade bars stacked upward from `craftY + 16`, then the solid `32 x 4` bar, in
/// draw order — `k = 16..=1` (later, brighter bars overpaint earlier ones), then
/// the solid bar. `FAVORITE_COLOR * m` goes through [`color::mul`] for the XNA
/// `Color * float` truncation.
///
/// The port has no `BlackTile`; push each piece on [`SpriteRenderer::white_uv`].
pub fn indicator_bars(craft_x: f32, craft_y: f32) -> [([f32; 4], [f32; 4]); 17] {
    let mut bars = [([0.0f32; 4], [0.0f32; 4]); 17];
    // `for (float num3 = num2; num3 > 0f; num3--)` (`Utils.cs:2902`).
    for i in 0..16usize {
        let num3 = (16 - i) as f32;
        // `new Rectangle(craftX - 16, craftY + num + (int)num3 * -1, 32, 2)`
        // (`:2905`), with `num = 16` (`:2899`).
        let rect = [craft_x - 16.0, craft_y + INDICATOR_BASE - num3, 32.0, 2.0];
        // `ourFavoriteColor * ((1f - num3 / num2) * 0.6f)` (`:2904`).
        let m = (1.0 - num3 / 16.0) * 0.6;
        bars[i] = (rect, color::tint(color::mul(FAVORITE_COLOR, m)));
    }
    // The solid `32 x 4` bar at `craftY + num` in `OurFavoriteColor` (`:2907`).
    bars[16] = (
        [craft_x - 16.0, craft_y + INDICATOR_BASE, 32.0, 4.0],
        color::tint(FAVORITE_COLOR),
    );
    bars
}

/// The toggle hover test: `mouseX > craftX - 15 && mouseX < craftX + 15 &&
/// mouseY > craftY - 15 && mouseY < craftY + 15`
/// (`CraftingUI.cs:274`, `:339`) — strict on both sides.
/// `CraftingUI.mouseX`/`mouseY` are `int` (`Main.cs:523-525`), so the pointer is
/// truncated **before** the comparison (a fractional 26.9 is `26`, not `26.9`).
fn toggle_hover(mouse_pos: Vec2, x: f32, y: f32) -> bool {
    let (mx, my) = (mouse_pos.x as i32, mouse_pos.y as i32);
    let (cx, cy) = (x as i32, y as i32);
    mx > cx - 15 && mx < cx + 15 && my > cy - 15 && my < cy + 15
}

/// `NewCraftingUI.cs:486-489`'s toggle gate: `LocalPlayer.difficulty == 3 &&
/// !Main.CreativeMenu.Blocked`. While the modern panel is visible
/// (`CreativeUI.Blocked`, `CreativeUI.cs:47-65`), `Blocked` reduces to
/// `talkNPC != -1` — no NPC talk then shifts both toggles 40 px right.
pub(crate) fn journey_toggle_shift(difficulty: u8, talk_npc: bool) -> bool {
    difficulty == 3 && !talk_npc
}

/// The click test for the `DrawCraftFromNearbyChestsToggle` button
/// (`CraftingUI.cs:336-355`): the same ±15 px square on the layout's
/// `nearby_toggle` position. `shift` is [`journey_toggle_shift`].
pub(crate) fn nearby_toggle_hit(
    screen: Vec2,
    mouse_pos: Vec2,
    shift: bool,
) -> bool {
    let l = layout(screen, 0.0, shift);
    toggle_hover(mouse_pos, l.nearby_toggle[0], l.nearby_toggle[1])
}

/// The click test for `CraftingUI.DrawGridToggle` (`CraftingUI.cs:267-334`):
/// the same strict ±15 px square on the layout's `grid_toggle` position
/// (`:274`). `shift` is [`journey_toggle_shift`].
pub(crate) fn grid_toggle_hit(
    screen: Vec2,
    mouse_pos: Vec2,
    shift: bool,
) -> bool {
    let l = layout(screen, 0.0, shift);
    toggle_hover(mouse_pos, l.grid_toggle[0], l.grid_toggle[1])
}

/// `Main.DrawInventory`'s CraftToggle centre while the modern panel is CLOSED
/// (`Main.cs:42819-42820`): `num67 = 94`, `num68 = (InGuideCraftMenu ? 300 :
/// 450) + num53` with `num53 = (screenHeight - 600) / 2`, or
/// `(screenHeight - 508) / 2` below 700 px (`Main.cs:42621-42627`). The
/// `Main.InGuideCraftMenu` variant (base `300`) is
/// [`inventory_grid_toggle_for`]. Calling this function on the
/// `NewCraftingUI.Visible` arm instead uses [`Layout::grid_toggle`] at
/// `(42, 285)` (`NewCraftingUI.cs:484-490`).
pub(crate) fn inventory_grid_toggle(screen: Vec2) -> [f32; 2] {
    inventory_grid_toggle_for(screen, false)
}

/// C0526/C0111 — `Main.cs:42815-42818`: while the modern panel is hidden
/// (`!InGuideCraftMenu`) and `!ChestOrShopUIVisible`, `PlayerInput.UsingGamepad
/// || PlayerInput.SteamDeckIsUsed` subtracts 132 from `num53` before the
/// closed toggles' `(94, 450 + num53)` anchor. `UsingGamepad` is always false
/// in the port; `SteamDeckIsUsed` is [`crate::ui::ingame_options::steam_deck_used`].
pub(crate) fn inventory_toggle_shift(
    guide_mode: bool,
    chest_or_shop_ui_visible: bool,
    gamepad_or_steam_deck: bool,
) -> i32 {
    if !guide_mode && !chest_or_shop_ui_visible && gamepad_or_steam_deck {
        -132
    } else {
        0
    }
}

/// [`inventory_grid_toggle_for`] with the `Main.cs:42815` gate's two inputs
/// explicit: `chest_or_shop_ui_visible` (`Main.ChestOrShopUIVisible`,
/// `Main.cs:3151-3164`) and `gamepad_or_steam_deck`
/// (`PlayerInput.UsingGamepad || PlayerInput.SteamDeckIsUsed`).
pub(crate) fn inventory_grid_toggle_for_state(
    screen: Vec2,
    guide_mode: bool,
    chest_or_shop_ui_visible: bool,
    gamepad_or_steam_deck: bool,
) -> [f32; 2] {
    let h = screen.y as i32;
    let num50 = if h < 700 {
        (h - 508) / 2
    } else {
        (h - 600) / 2
    };
    let num53 = num50
        + inventory_toggle_shift(guide_mode, chest_or_shop_ui_visible, gamepad_or_steam_deck);
    let base = if guide_mode { 300 } else { 450 };
    [94.0, (base + num53) as f32]
}

/// [`inventory_grid_toggle`] with the `Main.InGuideCraftMenu` base (`300`
/// instead of `450`, `Main.cs:42820`): the guide menu shifts the closed
/// CraftToggle up 150 px. The `ChestOrShopUIVisible` input is not threaded
/// through this legacy signature (callers in other files keep it); when the
/// chest/shop is closed this matches C# on Steam Deck via the env gate.
pub(crate) fn inventory_grid_toggle_for(screen: Vec2, guide_mode: bool) -> [f32; 2] {
    inventory_grid_toggle_for_state(
        screen,
        guide_mode,
        false,
        crate::ui::ingame_options::steam_deck_used(),
    )
}

/// `Main.cs:42822-42825`: the closed-state nearby-chests toggle is 40 px
/// BELOW the grid toggle (`DrawCraftFromNearbyChestsToggle(..., num68 + 40,
/// ...)`), gated `!InGuideCraftMenu && InPipCrafting`, unlike the open
/// panel's horizontal `+40` (`NewCraftingUI.cs:491-494`).
/// [`inventory_nearby_toggle_for`] returns `None` in the guide menu (the C#
/// skips the toggle there).
pub(crate) fn inventory_nearby_toggle(screen: Vec2) -> [f32; 2] {
    let g = inventory_grid_toggle(screen);
    [g[0], g[1] + 40.0]
}

/// [`inventory_nearby_toggle`] with the `!InGuideCraftMenu` gate
/// (`Main.cs:42822`).
pub(crate) fn inventory_nearby_toggle_for(screen: Vec2, guide_mode: bool) -> Option<[f32; 2]> {
    inventory_nearby_toggle_for_state(
        screen,
        guide_mode,
        false,
        crate::ui::ingame_options::steam_deck_used(),
    )
}

/// [`inventory_nearby_toggle_for`] with the `Main.cs:42815` gate's two inputs
/// explicit (see [`inventory_grid_toggle_for_state`]).
pub(crate) fn inventory_nearby_toggle_for_state(
    screen: Vec2,
    guide_mode: bool,
    chest_or_shop_ui_visible: bool,
    gamepad_or_steam_deck: bool,
) -> Option<[f32; 2]> {
    if guide_mode {
        return None;
    }
    let g = inventory_grid_toggle_for_state(
        screen,
        guide_mode,
        chest_or_shop_ui_visible,
        gamepad_or_steam_deck,
    );
    Some([g[0], g[1] + 40.0])
}

/// Left-press hit test for [`inventory_grid_toggle`] — the same strict ±15 px
/// square as the open-state toggle (`CraftingUI.cs:274`).
pub(crate) fn inventory_grid_toggle_hit(screen: Vec2, mouse_pos: Vec2) -> bool {
    inventory_grid_toggle_hit_for(screen, mouse_pos, false)
}

/// [`inventory_grid_toggle_hit`] with the `Main.InGuideCraftMenu` base
/// (`300` vs `450`, `Main.cs:42820`).
pub(crate) fn inventory_grid_toggle_hit_for(
    screen: Vec2,
    mouse_pos: Vec2,
    guide_mode: bool,
) -> bool {
    let p = inventory_grid_toggle_for(screen, guide_mode);
    toggle_hover(mouse_pos, p[0], p[1])
}

/// [`inventory_grid_toggle_hit_for`] with the `Main.cs:42815` gate's two
/// inputs explicit. The `_state` hit twins are the seams for callers that own
/// `ChestOrShopUIVisible`; until those call sites migrate they are exercised
/// by the tests below.
#[allow(dead_code)]
pub(crate) fn inventory_grid_toggle_hit_for_state(
    screen: Vec2,
    mouse_pos: Vec2,
    guide_mode: bool,
    chest_or_shop_ui_visible: bool,
    gamepad_or_steam_deck: bool,
) -> bool {
    let p = inventory_grid_toggle_for_state(
        screen,
        guide_mode,
        chest_or_shop_ui_visible,
        gamepad_or_steam_deck,
    );
    toggle_hover(mouse_pos, p[0], p[1])
}

/// Left-press hit test for [`inventory_nearby_toggle`]
/// (`CraftingUI.cs:339`'s strict ±15 px square).
pub(crate) fn inventory_nearby_toggle_hit(screen: Vec2, mouse_pos: Vec2) -> bool {
    inventory_nearby_toggle_hit_for(screen, mouse_pos, false)
}

/// [`inventory_nearby_toggle_hit`] with the `!InGuideCraftMenu` gate
/// (`Main.cs:42822`): the guide menu never draws the toggle, so it never
/// hit-tests there.
pub(crate) fn inventory_nearby_toggle_hit_for(
    screen: Vec2,
    mouse_pos: Vec2,
    guide_mode: bool,
) -> bool {
    let Some(p) = inventory_nearby_toggle_for(screen, guide_mode) else {
        return false;
    };
    toggle_hover(mouse_pos, p[0], p[1])
}

/// [`inventory_nearby_toggle_hit_for`] with the `Main.cs:42815` gate's two
/// inputs explicit (see [`inventory_grid_toggle_hit_for_state`]).
#[allow(dead_code)]
pub(crate) fn inventory_nearby_toggle_hit_for_state(
    screen: Vec2,
    mouse_pos: Vec2,
    guide_mode: bool,
    chest_or_shop_ui_visible: bool,
    gamepad_or_steam_deck: bool,
) -> bool {
    let Some(p) = inventory_nearby_toggle_for_state(
        screen,
        guide_mode,
        chest_or_shop_ui_visible,
        gamepad_or_steam_deck,
    ) else {
        return false;
    };
    toggle_hover(mouse_pos, p[0], p[1])
}

/// Whether the filter tab `i` is under `mouse_pos`. The tab frame is 40x46 but
/// its parent strip is only 40 px tall (`UICreativeItemsInfiniteFilteringOptions.cs:40-57`);
/// `UIElement.GetElementAt` descends only when the parent `ContainsPoint`
/// (`UIElement.cs:315-352`), so the 6 px that overflow the strip's bottom are
/// NOT hit-testable (and do not draw the hover frame, `UpdateVisuals` reads
/// `button.IsMouseHovering`). W6-UI-CRAFT: shared with the Journey duplication
/// strip, which is the same `UICreativeItemsInfiniteFilteringOptions` widget in
/// the Blue theme.
pub(crate) fn filter_button_hovered(strip: [f32; 4], i: usize, mouse: Vec2) -> bool {
    in_rect(mouse, strip) && in_rect(mouse, filter_button_rect(strip, i))
}

/// The index of the filter tab under `mouse_pos`, if any — each tab is its
/// `filter_button_rect` square (`UICreativeItemsInfiniteFilteringOptions.cs:56-57`:
/// the 40 px pitch with the 46 px-tall frame hung off the strip's top), clipped
/// by the strip's own 40 px `ContainsPoint` ([`filter_button_hovered`]).
pub(crate) fn filter_hit(screen: Vec2, mouse_pos: Vec2) -> Option<usize> {
    let l = layout(screen, 0.0, false);
    (0..11).find(|&i| filter_button_hovered(l.filter_strip, i, mouse_pos))
}

/// The empty recipe slot: `Main.guideItem` / `recipe.createItem` carry no data in
/// P3, so every slot draws the empty `Inventory_Back18` background.
fn empty_slot() -> ItemSlot {
    EMPTY_SLOT
}

/// `ChatManager.DrawColorCodedStringWithShadow` (`ChatManager.cs:335-355`): four
/// `baseColor.MultiplyRGBA(Color.Black)` shadow copies (`:337`, so the shadow
/// alpha follows the text alpha) offset by `spread` along ±x/±y, then the
/// coloured text on top — `ui/text.rs`'s shared pass loop over the ui font.
fn hud_text_shadowed(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    x: f32,
    y: f32,
    scale: f32,
    color: [f32; 4],
    spread: f32,
    text: &str,
) {
    draw_border_string_faded(
        r,
        lookups,
        BorderFont::Ui,
        x,
        y,
        scale,
        &[[-spread, 0.0], [spread, 0.0], [0.0, -spread], [0.0, spread]],
        color,
        text,
    );
}

/// One centred toggle icon: `spriteBatch.Draw(tex, new Vector2(x, y), null,
/// Color.White, 0f, tex.Size() / 2f, 1f, ...)` (`CraftingUI.cs:290`, `:341`).
fn draw_centered_toggle(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    sheet: Option<SheetRect>,
    x: f32,
    y: f32,
) {
    let Some(sheet) = sheet else {
        return;
    };
    let Some(uv) = lookups.hud_uv(Some(&sheet)) else {
        return;
    };
    let w = sheet.width as f32;
    let h = sheet.height as f32;
    r.push_ui_sprite([x - w * 0.5, y - h * 0.5], [w, h], uv, [1.0; 4]);
}

/// `Lang.inter[25].Value` — the panel title (`NewCraftingUI.cs:419`): "Crafting"
/// in en-US, "Создание" in ru-RU. Resolved through the `LanguageManager`
/// (`lang::inter`, `Lang.cs:485`) so the measured width, the draw origin and
/// the search bar's right-aligned inset all track the active culture.
pub fn title_text() -> String {
    title_text_for(None)
}

/// `NewCraftingUI.UpdateText`'s title (`:419-421`): with a station filter open
/// the filter's `GetWindowDescription()` replaces `Lang.inter[25]`. Every
/// `TileBasedRecipeFilter` describes itself as
/// `Lang.GetMapObjectName(MapHelper.TileToLookup(tileType, tileStyle))`
/// formatted through `CombineFormat.Crafting` (`:102-106`) — en-US
/// `"{0} {$LegacyInterface.25}"` → "Work Bench Crafting". The
/// [`crate::craft::CraftingFilter`] carries the clicked tile's `style`
/// (`MapHelper.GetTileBaseOption`, `Player.cs:33633`/`:33639`), read here so
/// style-split stations (tile 26 style 0/1, 133, 134) get their own legend
/// name (`Lang.cs:644-645`). The draw pass and the
/// App-side layout builders thread `App.craft_filter` in here, so an open
/// station filter retitles the panel and re-insets the search bar
/// (a10-s08-1 / a10-s09-3).
pub(crate) fn title_text_for(filter: Option<&crate::craft::CraftingFilter>) -> String {
    let Some(filter) = filter else {
        return crate::lang::inter(25);
    };
    let (tile, style) = match *filter {
        crate::craft::CraftingFilter::Station { tile, style }
        | crate::craft::CraftingFilter::WaterSource { tile, style } => (tile, style),
    };
    crate::lang::text_args(
        "CombineFormat.Crafting",
        &[crate::lang::map_object_name_for_tile(tile, style)],
    )
}

/// The measured `UIText("Crafting")` width without a renderer — the click
/// path's hit-test must agree with the draw pass's layout. The no-font
/// fallback estimates the 8-px bitmap grid (hit-test tolerance only).
/// `filter` mirrors `NewCraftingUI.UpdateText` (`:421`): an active station
/// filter swaps in its `GetWindowDescription()` title.
fn title_width(lookups: &assets::Lookups, filter: Option<&crate::craft::CraftingFilter>) -> f32 {
    let title = title_text_for(filter);
    match &lookups.ui_font {
        Some(f) => super::text::font_width(f, &title, 1.0),
        None => 8.0 * title.chars().count() as f32,
    }
}

/// [`title_width`] for the App-side layout builders (the scroll frame in
/// `frame/draw.rs`) — the same measurement the draw and click paths use.
pub(crate) fn title_width_for(
    lookups: &assets::Lookups,
    filter: Option<&crate::craft::CraftingFilter>,
) -> f32 {
    title_width(lookups, filter)
}

/// The `i`-th recipe cell's origin and 44x44 hover/click rect —
/// `UIDynamicItemCollection.GetGridParameters` (`:81-97`) +
/// `GetItemSlotHitbox` (`:75-79`): the grid element fills the `UIList`'s
/// inner list (`UIList.cs:57` Width/Height fill, `:122-123` single item at
/// Top 0) lifted by `-ViewPosition` (`UIList.cs:181`); `startX = Center.X -
/// (int)(44 * _itemsPerLine * 0.5f)` (the rows are centred, int-truncated),
/// each cell is `startX + num % cols * 44, startY + num / cols * 44` —
/// **integer** division (toward zero, so rows above the cull start keep
/// their hitboxes), 44x44 (`:78`). `scroll` is the live
/// `UIScrollbar.ViewPosition`; the shared geometry for the draw pass and
/// `hit_test`.
pub fn recipe_cell(l: &Layout, i: usize, scroll: f32) -> [f32; 4] {
    let (start_x, start_y, start) = grid_start(l, scroll);
    let cols = grid_cols(l) as i32;
    let num = i as i32 - start;
    [
        start_x + (num % cols) as f32 * 44.0,
        (start_y + num / cols * 44) as f32,
        44.0,
        44.0,
    ]
}

/// `UIDynamicItemCollection.UpdateSize` (`UIDynamicItemCollection.cs:160-165`):
/// `_itemsPerLine = Width / 44` (int division) and `MinHeight = 44 *
/// ceil(count / itemsPerLine)`. The grid element fills the `UIList`'s inner
/// list, so its width is [`Layout::list`]'s.
pub fn grid_cols(l: &Layout) -> usize {
    ((l.list[2] as i32) / 44).max(1) as usize
}

/// The `UIList`'s `_innerListHeight` for `n` shown recipes: the single grid
/// child's outer height (`UIList.RecalculateChildren` `UIList.cs:116-128` —
/// one item, no `ListPadding`), which is the fill height raised to the
/// grid's `MinHeight` (`UpdateSize` `:164`). Never below the list's own
/// height, so a short grid never scrolls.
pub fn grid_content_height(l: &Layout, n: usize) -> f32 {
    let cols = grid_cols(l);
    let rows = (n + cols - 1) / cols;
    l.list[3].max(44.0 * rows as f32)
}

/// `GetGridParameters`' start half (`UIDynamicItemCollection.cs:83-91`):
/// `(startX, startY, startItemIndex)` for the scrolled grid. `rect` is the
/// grid's rect — the inner list lifted by `-ViewPosition`
/// (`UIList.DrawSelf` `UIList.cs:181`); `viewCullingArea` is the list's own
/// rect (`UIInnerList.GetViewCullingArea` `UIList.cs:34-37`). Both truncate
/// to ints (`ToRectangle`), and `num = (min(cullTop, rectTop) - cullTop) / 44`
/// is C# int division (toward zero). The start row snaps in 44 px steps
/// while `startY` rides the truncated lifted top — the fractional scroll
/// remainder shifts every drawn cell.
fn grid_start(l: &Layout, scroll: f32) -> (f32, i32, i32) {
    let (rx, rw) = (l.list[0] as i32, l.list[2] as i32);
    let cols = grid_cols(l) as i32;
    // `startX = rectangle.Center.X - (int)(44 * _itemsPerLine * 0.5f)` (`:85`).
    let start_x = rx as f32 + rw as f32 * 0.5 - (44 * cols) as f32 * 0.5;
    let rect_top = (l.list[1] - scroll) as i32;
    let cull_top = l.list[1] as i32;
    let num = (cull_top.min(rect_top) - cull_top) / 44;
    (start_x, rect_top - num * 44, -num * cols)
}

/// `GetGridParameters`' culling window (`UIDynamicItemCollection.cs:87-96`):
/// `[startItemIndex, endItemIndex)` — the rows `DrawSelf` walks (and so the
/// only cells whose `DrawSlot` hover/click fires). `endItemIndex =
/// min(count, ceil(cullHeight / 44) * cols + startItemIndex + cols)` (`:92-96`).
/// The quirk is faithful: a top row with only a sub-44px sliver visible is
/// culled until the scroll crosses the next 44 px step.
pub fn grid_cull_range(l: &Layout, n: usize, scroll: f32) -> (usize, usize) {
    let cols = grid_cols(l) as i32;
    let (_, _, start) = grid_start(l, scroll);
    let cull_h = l.list[3] as i32;
    // `(int)Math.Ceiling(cullHeight / 44f) * cols` (`:92`).
    let num2 = ((cull_h as f32 / 44.0).ceil() as i32) * cols;
    let end = (n as i32).min(num2 + start + cols);
    ((start.max(0) as usize).min(n), (end.max(0) as usize).min(n))
}

/// `UIDynamicItemCollection.DrawSelf` (`UIDynamicItemCollection.cs:40`):
/// `Main.inventoryScale = 3465f / 4095f` — the grid's slot scale for the
/// whole walk. 3465/4095 = 11/13 exactly, so the 52 px `Inventory_Back*`
/// sheets draw at 52 * 11/13 = 44 px — the cell background fills the 44x44
/// hitbox with no stretch (`ItemSlot.cs:2355`).
pub const GRID_INVENTORY_SCALE: f32 = 3465.0 / 4095.0;

/// The recipe grid cell the mouse is over, mapped back to the available
/// recipe list (`NewCraftingUI`'s clickable recipe slots). Cells are 44x44 on
/// a 44 px pitch, centred on the list rect ([`recipe_cell`]) and lifted by
/// the live scroll; only the `GetGridParameters` culling window is walked
/// (`DrawSlot` — and so `HandleCraftSlot` — never fires outside it), and a
/// cell must sit inside the list rect: `base.IsMouseHovering`
/// (`UIDynamicItemCollection.cs:52`) walks up through the `UIList`'s
/// `ContainsPoint` (`UIElement.cs:354-357`), which the lifted grid does not
/// override (`UIInnerList`'s always-true `ContainsPoint` is the inner
/// list's, one level below the grid).
pub(crate) fn hit_test(
    screen: Vec2,
    lookups: &assets::Lookups,
    mouse: Vec2,
    available: &[usize],
    scroll: f32,
    filter: Option<&crate::craft::CraftingFilter>,
) -> Option<usize> {
    hit_test_with_ignore(screen, lookups, mouse, available, scroll, filter, false)
}

/// [`hit_test`] with `PlayerInput.IgnoreMouseInterface` (`UIDynamicItemCollection.cs:53`:
/// `bool hovering = IsMouseHovering && itemSlotHitbox.Contains(value) &&
/// !PlayerInput.IgnoreMouseInterface`). While it is true no cell hovers.
pub(crate) fn hit_test_with_ignore(
    screen: Vec2,
    lookups: &assets::Lookups,
    mouse: Vec2,
    available: &[usize],
    scroll: f32,
    filter: Option<&crate::craft::CraftingFilter>,
    ignore_mouse_interface: bool,
) -> Option<usize> {
    hit_test_with_ignore_for(
        screen,
        lookups,
        mouse,
        available,
        scroll,
        filter,
        ignore_mouse_interface,
        false,
    )
}

/// [`hit_test_with_ignore`] with the `Main.InGuideCraftMenu` grid height
/// (`130` vs `77`, `NewCraftingUI.cs:411`): the guide layout lifts the grid's
/// top edge by 53 px, so the cell hit boxes must use the same layout the draw
/// pass builds.
#[allow(clippy::too_many_arguments)]
pub(crate) fn hit_test_with_ignore_for(
    screen: Vec2,
    lookups: &assets::Lookups,
    mouse: Vec2,
    available: &[usize],
    scroll: f32,
    filter: Option<&crate::craft::CraftingFilter>,
    ignore_mouse_interface: bool,
    guide_mode: bool,
) -> Option<usize> {
    let l = layout_with_guide(
        screen,
        title_width(lookups, filter),
        false,
        guide_mode,
    );
    let scroll = clamp_scroll(scroll, &l, available.len());
    let (start, end) = grid_cull_range(&l, available.len(), scroll);
    if ignore_mouse_interface || !in_rect(mouse, l.list) {
        return None;
    }
    for i in start..end {
        // The base walk's hover gate (`UIDynamicItemCollection.cs:52` via
        // `crafting_grid::slot_hovering`): int-truncated mouse, exclusive
        // right/bottom, on the same 44x44 cell rect the draw hovers.
        if super::crafting_grid::slot_hovering(
            true,
            recipe_cell(&l, i, scroll).map(|v| v as i32),
            [mouse.x, mouse.y],
            ignore_mouse_interface,
        ) {
            return Some(available[i]);
        }
    }
    None
}

/// `UIScrollbar.ViewPosition`'s clamp for the craft grid — the shared
/// `char_select::clamp_scroll` over the grid's content height
/// ([`grid_content_height`], `UIList.UpdateScrollbar` `:130-137` →
/// `SetView` `UIScrollbar.cs:72-78`).
pub(crate) fn clamp_scroll(scroll: f32, l: &Layout, n: usize) -> f32 {
    super::char_select::clamp_scroll(scroll, l.list[3], grid_content_height(l, n))
}

/// `UIList.ScrollWheel` (`UIList.cs:107-114`) for the craft grid:
/// `ViewPosition -= evt.ScrollWheelValue`, one notch = 120 raw units
/// (`char_select::WHEEL_STEP`), clamped by `SetView`.
pub(crate) fn scroll_wheel(scroll: f32, delta: i32, l: &Layout, n: usize) -> f32 {
    super::char_select::scroll_wheel(scroll, delta, l.list[3], grid_content_height(l, n))
}

/// Whether the wheel reaches the craft grid — `UserInterface.Update`
/// dispatches to `GetElementAt` (`:219-221`), i.e. the topmost element under
/// the pointer. The list's inner rect owns the wheel (`UIInnerList`'s
/// always-true `ContainsPoint`, `UIList.cs:16-19`); `UIScrollbar` is a
/// SIBLING of the list (`NewCraftingUI.cs:376-386`), so a wheel over the bar
/// bubbles up the grid-container/panel chain and never reaches the `UIList`
/// (it has no `ScrollWheel` override, `UIScrollbar.cs:103-149`).
pub(crate) fn wheel_target(l: &Layout, _n: usize, mouse: Vec2) -> bool {
    in_rect(mouse, l.list)
}

/// `UIScrollbar.LeftMouseDown` (`UIScrollbar.cs:127-145`) for the craft
/// grid's bar: `(new ViewPosition, drag latch)` — `Some(offset)` grabs the
/// handle (`_dragYOffset = mouse.Y - handle.Y`, `:135-136`), `None` is the
/// track jump (`:138-142`). `None` overall = the press was not the bar's.
/// C# has no `AutoHide`/`CanScroll` guard here: a detached bar is still an
/// appended, hit-testable child (`NewCraftingUI.cs:386`) and
/// `GetHandleRectangle` (`:85-94`) spans the whole bar (`view == max`), so the
/// press latches `_isDragging` with no visible effect (`DrawSelf` skips the
/// drag update while hidden, `:105`); the clamp keeps the view at 0.
pub(crate) fn scrollbar_press(
    l: &Layout,
    n: usize,
    scroll: f32,
    mouse: Vec2,
) -> Option<(f32, Option<f32>)> {
    let content_h = grid_content_height(l, n);
    if !in_rect(mouse, l.scrollbar) {
        return None;
    }
    let handle = panel::scrollbar_handle_at(l.scrollbar, l.list[3], content_h, scroll);
    if in_rect(mouse, handle) {
        return Some((scroll, Some(mouse.y - handle[1])));
    }
    Some((
        panel::scrollbar_jump_value(l.scrollbar, l.list[3], content_h, handle[3], mouse.y),
        None,
    ))
}

/// The drag frame (`UIScrollbar.DrawSelf`, `UIScrollbar.cs:109-112`): while
/// `_isDragging` the position follows the pointer with the latched offset.
pub(crate) fn scrollbar_drag(l: &Layout, n: usize, drag_offset: f32, mouse_y: f32) -> f32 {
    panel::scrollbar_drag_value(
        l.scrollbar,
        l.list[3],
        grid_content_height(l, n),
        drag_offset,
        mouse_y,
    )
}

// ---- Task 10: the search state and the detail-slot hit boxes ----
//
// `NewCraftingUI._searchBar` (`:206`) is a per-instance `UIWrappedSearchBar`
// whose `UISearchBar.actualContents` (`UISearchBar.cs:17`) holds the typed
// query; `OnSearchContentsChanged` (`:643-647`) runs
// `_filterer.SetSearchFilter(contents)` + `ResetRecipes()`. The C# instance is
// the process-wide `NewCraftingUI._instance` static (`:190`), so the port keeps
// the same singleton semantics in a thread-local store rather than threading a
// new field through the `App` (the file ownership split keeps `app/mod.rs` out
// of this task). The real game runs update/draw/click on one thread, while the
// parallel test binary's tests each get a fresh panel instance.
std::thread_local! {
    /// The search filter query — `OnContentsChanged(contents)`
    /// (`UISearchBar.cs:84-87`) / `NewCraftingUI.OnSearchContentsChanged`
    /// -> `_filterer.SetSearchFilter(contents)` (`NewCraftingUI.cs:649-653`):
    /// the UNTRIMMED `SetContents` argument.
    static SEARCH_TEXT: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
    /// `UISearchBar.actualContents` (`UISearchBar.cs:17`) — the editable /
    /// displayed buffer, rewritten to the surviving prefix by the trim loop
    /// (`UISearchBar.cs:111` `actualContents = _text.Text;`), separate from the
    /// untrimmed filter query above.
    static SEARCH_ACTUAL: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
    /// `UISearchBar.IsWritingText` (`UISearchBar.cs:25`) — the focus latch.
    static SEARCH_FOCUS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// `UITextBox._frameCount` (`UITextBox.cs:99-100`): advanced only while
    /// `ShowInputTicker` is on; `% 40 <= 20` draws the caret.
    static SEARCH_CARET_FRAMES: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    /// A08-0316 — `TrimDisplayIfOverElementDimensions(0)` runs only inside
    /// `UISearchBar.SetContents` (`UISearchBar.cs:83`), so a real contents
    /// change arms one trim; layout-only redraws do not rewrite
    /// `actualContents`.
    static SEARCH_TRIM_PENDING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// `UISearchBar.IsWritingText` (`UISearchBar.cs:25`).
/// `OnStartTakingInput` (`UIWrappedSearchBar.cs:200-203`) swaps the box border
/// to `Main.OurFavoriteColor`; `OnEndTakingInput` restores the theme colour
/// (`:205-212`).
pub fn search_focused() -> bool {
    SEARCH_FOCUS.with(|c| c.get())
}

/// `UISearchBar.ToggleTakingText` (`UISearchBar.cs:169-188`).
pub fn set_search_focused(focused: bool) {
    SEARCH_FOCUS.with(|c| c.set(focused));
}

/// The stored search filter query (`OnSearchContentsChanged` ->
/// `_filterer.SetSearchFilter(contents)`, `NewCraftingUI.cs:649-653`).
pub fn search_text() -> String {
    SEARCH_TEXT.with(|s| s.borrow().clone())
}

/// `UISearchBar.actualContents` (`UISearchBar.cs:17`) / `HasContents`
/// (`:23`): the editable/displayed buffer the trim loop shortens.
pub fn search_actual_contents() -> String {
    SEARCH_ACTUAL.with(|s| s.borrow().clone())
}

/// `UISearchBar.SetContents` (`UISearchBar.cs:67-89`) — the shared
/// `OnContentsChanged`/`OnSearchContentsChanged` hook (the filter re-derives
/// every frame, so the C# `ResetRecipes` falls out). A new contents string
/// resets both the filter query and `actualContents`. A08-0120: an equal
/// `actualContents` is a no-op (`:69` `if (!(actualContents == contents) ||
/// forced)`), so a no-op `GetInputText` (Ctrl+C, empty paste) keeps the
/// untrimmed filter query.
pub fn set_search_text(text: &str) {
    set_search_contents(text, false);
}

/// `UISearchBar.SetContents(contents, forced)` (`UISearchBar.cs:67-89`).
fn set_search_contents(text: &str, forced: bool) {
    let same = SEARCH_ACTUAL.with(|s| s.borrow().as_str() == text);
    if same && !forced {
        return;
    }
    SEARCH_TEXT.with(|s| *s.borrow_mut() = text.to_string());
    SEARCH_ACTUAL.with(|s| *s.borrow_mut() = text.to_string());
    SEARCH_TRIM_PENDING.with(|c| c.set(true));
}

/// `TrimDisplayIfOverElementDimensions`'s `actualContents = _text.Text`
/// (`UISearchBar.cs:111`): the trimmed prefix replaces only the edited buffer.
fn set_search_actual(trimmed: &str) {
    SEARCH_ACTUAL.with(|s| *s.borrow_mut() = trimmed.to_string());
}

/// A08-0316 — drains the one-shot trim latch armed by [`set_search_contents`]
/// (`UISearchBar.SetContents` → `TrimDisplayIfOverElementDimensions(0)`,
/// `UISearchBar.cs:83`). False on a layout-only redraw (longer filter title
/// `NewCraftingUI.UpdateText` `:419-429`, window resize), where C# keeps
/// `actualContents` untouched.
fn take_search_trim_pending() -> bool {
    SEARCH_TRIM_PENDING.with(|c| c.replace(false))
}

/// `UIWrappedSearchBar.searchCancelButton_OnClick` (`:153-164`): the cancel
/// clears the contents (`SetContents(null, forced: true)`).
pub fn clear_search() {
    set_search_contents("", true);
}

/// `ItemFilters.BySearch.FitsFilter` (`ItemFilters.cs:28-48`): the search
/// string is matched `OrdinalIgnoreCase` against EVERY line
/// `Main.MouseText_DrawItemTooltip_GetLinesInfo` produces (up to 30: the name,
/// damage/crit/knockback/use-time, defence, "Material", "Can be placed", …).
/// The port already builds that same line set in
/// [`super::tooltip::item_tooltip_lines`], so reuse it instead of the old
/// name + flavour-tooltip-only match (a reduced recall).
///
/// c2460 — `FitsFilter` (`ItemFilters.cs:34-39`) calls
/// `Main.MouseText_DrawItemTooltip_GetLinesInfo` against the LIVE
/// `Main.LocalPlayer` state (`HasItem(905)` coin gun at `Main.cs:21072`,
/// `GetWeaponDamageMultiplier` at `:21081`, the held crit/kind and the
/// difficulty/research gate), so the caller that owns the hover tooltip's
/// live state passes the SAME [`super::tooltip::TooltipContext`] it builds
/// for `draw_item_tooltip` ([`search_shown_with`]). The `player`-only form
/// fills what a bare `Player` carries (`player` + `difficulty`); the
/// App-side fields (`held_crit`, `held_kind`, `inventory`, `has_coin_gun`,
/// `research`, `world`) need the caller's context.
#[cfg(test)]
fn search_player_ctx<'a>(
    player: Option<&'a crate::player::Player>,
) -> super::tooltip::TooltipContext<'a> {
    super::tooltip::TooltipContext {
        player,
        // `Main.cs:21736` — `Main.LocalPlayer.difficulty` gates the research
        // rows (`Player.difficulty` is the live field).
        difficulty: player.map_or(0, |p| p.difficulty),
        ..Default::default()
    }
}

fn recipe_matches_search_ctx(
    recipe: usize,
    needle_lower: &str,
    ctx: &super::tooltip::TooltipContext<'_>,
) -> bool {
    let Some(recipe) = crate::craft::RECIPES.get(recipe) else {
        return false;
    };
    let kind = recipe.create.0;
    // A10-0017 — `FitsFilter(recipe.createItem)` (`NewCraftingUI.cs:638`)
    // reads the refreshed variant-layered product row (`Recipe.cs:535-547`).
    let Some(def) = crate::registry::get(kind) else {
        return false;
    };
    // `entry.stack = 1` (`ItemFilters.cs:36-39`): the search tooltip never shows
    // the product's stack suffix. `Main.MouseText_DrawItemTooltip_GetLinesInfo`
    // reads the live player state through `ctx`, so the player-dependent rows
    // (damage/crit/knockback/use-time/research) are built with it too.
    let mut ctx = ctx.clone();
    ctx.stack = 1;
    // c22352 — `FitsFilter` (`ItemFilters.cs:34-46`) scans ONLY the
    // `GetLinesInfo` lines. `AddShopLines` (`Main.cs:20361-20362`) and
    // `NewCraftingUI.AddTooltipLines` (`:20363-20366`) run afterwards inside
    // `MouseText_DrawItemTooltip`, never inside `GetLinesInfo`, so the
    // hover-only shop price and missing-requirements rows must not match.
    ctx.shop_lines = None;
    ctx.crafting_missing_reason = None;
    super::tooltip::item_tooltip_lines(kind, def, ctx)
        .iter()
        .any(|(line, _)| contains_ignore_case(line, needle_lower))
}

#[cfg(test)]
fn recipe_matches_search(
    recipe: usize,
    needle_lower: &str,
    player: Option<&crate::player::Player>,
) -> bool {
    recipe_matches_search_ctx(recipe, needle_lower, &search_player_ctx(player))
}

/// Simple per-character invariant upper fold equivalent to .NET
/// `StringComparison.OrdinalIgnoreCase` (each char folded once, never
/// expanded): `U+0131` dotless i → `I`, `U+017F` long s → `S`; a char whose
/// full upper mapping is multi-char (`ß` → `SS`) keeps its own simple char,
/// and `İ` (U+0130) stays `İ` so it never matches `i` (c22303/c22304).
fn ordinal_ignore_case_fold(c: char) -> char {
    match c {
        '\u{0131}' => 'I', // dotless i, `ToUpperInvariant` → I
        '\u{017F}' => 'S', // long s
        _ => {
            let mut up = c.to_uppercase();
            match (up.next(), up.next()) {
                (Some(u), None) => u,
                _ => c,
            }
        }
    }
}

/// `string.IndexOf(needle, StringComparison.OrdinalIgnoreCase) != -1`
/// (`ItemFilters.cs:42`) as a substring test. The needle is already folded
/// once by [`search_shown_with`] with [`ordinal_ignore_case_fold`]; ASCII
/// lines compare byte-wise, non-ASCII lines fold per char with the same
/// simple 1:1 map (no `to_lowercase` expansion, so `İ` does not match `i`
/// and `ſ`/`ς` match `s`/`Σ` like .NET OrdinalIgnoreCase).
fn contains_ignore_case(haystack: &str, needle_folded: &str) -> bool {
    if haystack.is_ascii() && needle_folded.is_ascii() {
        if needle_folded.is_empty() {
            return true;
        }
        return haystack
            .as_bytes()
            .windows(needle_folded.len())
            .any(|w| w.eq_ignore_ascii_case(needle_folded.as_bytes()));
    }
    let needle: Vec<char> = needle_folded.chars().map(ordinal_ignore_case_fold).collect();
    if needle.is_empty() {
        return true;
    }
    let hay: Vec<char> = haystack.chars().map(ordinal_ignore_case_fold).collect();
    hay.windows(needle.len()).any(|w| w == needle.as_slice())
}

/// `NewCraftingUI.UpdateContents`'s shown list (`:596-611`) after the
/// `EntryFilterer`'s search half (`EntryFilterer.cs:30-55` → `BySearch`),
/// with the caller's live [`super::tooltip::TooltipContext`] (c2460): the
/// same context the hover tooltip builds (`ui/mod.rs`'s `draw_item_tooltip`).
/// `shown` is the filter-tab narrowing; the query narrows it further.
/// `EntryFilterer.SetSearchFilter` (`:85-94`) maps a WHITESPACE-ONLY query to
/// "no filter" but stores a real query verbatim — it never trims it, so
/// `" iron"` must not match `iron` (`ItemFilters.cs:42`'s `IndexOf`).
/// C0525/C0527 — `NewCraftingUI.OnSearchContentsChanged` (`:649-653`) runs
/// `ResetRecipes` only when the query/filter changes; per-frame drawing reuses
/// `_filteredRecipes` (`UpdateContents`, `:589-634`, only tests new recipes).
/// Cache the filtered list keyed by the query, the shown (tab/station) list
/// and the live tooltip inputs so an open panel with an active query does not
/// rebuild every recipe's tooltip lines on every frame. The player/research/
/// inventory references are keyed by identity (C# likewise refreshes only on
/// query/filter change, not on every player stat change).
#[derive(Clone, PartialEq, Eq)]
struct SearchCtxKey {
    prefix: u16,
    held_crit: i32,
    context: i32,
    favorited: bool,
    social: bool,
    worn_armor: bool,
    shared_from_loadout: Option<usize>,
    expert_mode: bool,
    downed_plant_boss: bool,
    downed_dd2_any: bool,
    tenth_anniversary: bool,
    get_good_world: bool,
    mechdusa: bool,
    npc_shop: bool,
    master_color: u32,
    disco: [u8; 3],
    has_coin_gun: bool,
    held_kind: u16,
    open_chest: i32,
    shift_in_use: bool,
    tooltip_slot: i32,
    show_loadout_share_hint: bool,
    diff: u8,
    difficulty: u8,
    name_override: Option<String>,
    bestiary_notes: Option<String>,
    player: usize,
    research: usize,
    inventory: (usize, usize),
}

fn search_ctx_key(ctx: &super::tooltip::TooltipContext<'_>) -> SearchCtxKey {
    SearchCtxKey {
        prefix: ctx.prefix,
        held_crit: ctx.held_crit,
        context: ctx.flags.context,
        favorited: ctx.flags.favorited,
        social: ctx.flags.social,
        worn_armor: ctx.flags.worn_armor,
        shared_from_loadout: ctx.flags.shared_from_loadout,
        expert_mode: ctx.world.expert_mode,
        downed_plant_boss: ctx.world.downed_plant_boss,
        downed_dd2_any: ctx.world.downed_dd2_any,
        tenth_anniversary: ctx.world.tenth_anniversary,
        get_good_world: ctx.world.get_good_world,
        mechdusa: ctx.world.mechdusa,
        npc_shop: ctx.world.npc_shop,
        master_color: ctx.world.master_color.to_bits(),
        disco: ctx.world.disco,
        has_coin_gun: ctx.has_coin_gun,
        held_kind: ctx.held_kind,
        open_chest: ctx.open_chest,
        shift_in_use: ctx.shift_in_use,
        tooltip_slot: ctx.tooltip_slot,
        show_loadout_share_hint: ctx.show_loadout_share_hint,
        diff: ctx.diff,
        difficulty: ctx.difficulty,
        name_override: ctx.name_override.map(str::to_string),
        bestiary_notes: ctx.bestiary_notes.map(str::to_string),
        player: ctx.player.map_or(0, |p| p as *const _ as usize),
        research: ctx.research.map_or(0, |p| p as *const _ as usize),
        inventory: ctx
            .inventory
            .map_or((0, 0), |s| (s.as_ptr() as usize, s.len())),
    }
}

struct SearchShownCache {
    query: String,
    shown: Vec<usize>,
    ctx: SearchCtxKey,
    out: Vec<usize>,
}

std::thread_local! {
    static SEARCH_SHOWN_CACHE: std::cell::RefCell<Option<SearchShownCache>> =
        const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
std::thread_local! {
    // Per-thread so the cache test's delta cannot race other tests' threads.
    static SEARCH_FILTER_EVALS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub fn search_shown_with(
    shown: &[usize],
    query: &str,
    ctx: &super::tooltip::TooltipContext<'_>,
) -> Vec<usize> {
    if query.trim().is_empty() {
        return shown.to_vec();
    }
    let ctx_key = search_ctx_key(ctx);
    if let Some(hit) = SEARCH_SHOWN_CACHE.with(|c| {
        c.borrow()
            .as_ref()
            .filter(|cache| {
                cache.query.as_str() == query
                    && cache.shown.as_slice() == shown
                    && cache.ctx == ctx_key
            })
            .map(|cache| cache.out.clone())
    }) {
        return hit;
    }
    // Fold the query once per update (C# `_search` is stored as-is and each
    // `IndexOf` folds lazily); the per-recipe fold the old path did was O(recipes).
    // `.NET OrdinalIgnoreCase` is a per-char simple fold (no expansions).
    let needle: String = query.chars().map(ordinal_ignore_case_fold).collect();
    #[cfg(test)]
    SEARCH_FILTER_EVALS.with(|c| c.set(c.get() + 1));
    let out: Vec<usize> = shown
        .iter()
        .copied()
        .filter(|&r| recipe_matches_search_ctx(r, &needle, ctx))
        .collect();
    SEARCH_SHOWN_CACHE.with(|c| {
        *c.borrow_mut() = Some(SearchShownCache {
            query: query.to_string(),
            shown: shown.to_vec(),
            ctx: ctx_key,
            out: out.clone(),
        });
    });
    out
}

/// [`search_shown_with`] with the player-only context
/// ([`search_player_ctx`]) — test-only: the live App callers (`app/clicks.rs`,
/// `ui/mod.rs`) pass their full live context through [`search_shown_with`].
#[cfg(test)]
pub fn search_shown(
    shown: &[usize],
    query: &str,
    player: Option<&crate::player::Player>,
) -> Vec<usize> {
    if query.trim().is_empty() {
        return shown.to_vec();
    }
    search_shown_with(shown, query, &search_player_ctx(player))
}

/// The craft slot's 52x52 hit rect (`NewCraftingUI.cs:456, 566`: `DrawRecipeSlot`
/// tests `new Rectangle((int)pos.X, (int)pos.Y, InventoryBack.Width * scale,
/// InventoryBack.Height * scale).Contains(Main.MouseScreen.ToPoint())` at
/// scale 1). A click inside runs `HandleCraftSlot(recipeEntry, 42)` (`:456-459`).
pub fn detail_slot_rect(l: &Layout) -> [f32; 4] {
    [l.detail[0], l.detail[1], 52.0, 52.0]
}

/// The search-hit layout with the active station filter's title width
/// (`NewCraftingUI.UpdateText`, `NewCraftingUI.cs:419-427`): one tree serves
/// draw and hit tests, so an open filter must inset the search bar identically.
fn search_layout(
    screen: Vec2,
    lookups: &assets::Lookups,
    filter: Option<&crate::craft::CraftingFilter>,
) -> Layout {
    layout(screen, title_width(lookups, filter), false)
}

/// The search area's three click targets (`UIWrappedSearchBar.cs:102-150`):
/// the magnifier button, the box panel (the whole `UISearchBar` area) and the
/// cancel button. `in_rect` is the port's `Rectangle.Contains` convention
/// (`UIElement.ContainsPoint`, `UIElement.cs:354-357`).
///
/// The `_for` forms take the active `CraftingFilter`; the plain forms keep
/// the unfiltered layout (`filter == None`).
pub fn search_button_hit(screen: Vec2, lookups: &assets::Lookups, mouse: Vec2) -> bool {
    search_button_hit_for(screen, lookups, None, mouse)
}

pub fn search_button_hit_for(
    screen: Vec2,
    lookups: &assets::Lookups,
    filter: Option<&crate::craft::CraftingFilter>,
    mouse: Vec2,
) -> bool {
    let l = search_layout(screen, lookups, filter);
    in_rect(mouse, l.search_button)
}

pub fn search_box_hit(screen: Vec2, lookups: &assets::Lookups, mouse: Vec2) -> bool {
    search_box_hit_for(screen, lookups, None, mouse)
}

pub fn search_box_hit_for(
    screen: Vec2,
    lookups: &assets::Lookups,
    filter: Option<&crate::craft::CraftingFilter>,
    mouse: Vec2,
) -> bool {
    let l = search_layout(screen, lookups, filter);
    in_rect(mouse, l.search_box)
}

pub fn search_cancel_hit(screen: Vec2, lookups: &assets::Lookups, mouse: Vec2) -> bool {
    search_cancel_hit_for(screen, lookups, None, mouse)
}

pub fn search_cancel_hit_for(
    screen: Vec2,
    lookups: &assets::Lookups,
    filter: Option<&crate::craft::CraftingFilter>,
    mouse: Vec2,
) -> bool {
    let l = search_layout(screen, lookups, filter);
    in_rect(mouse, l.search_cancel)
}

/// The craft slot's hit test ([`detail_slot_rect`]).
pub fn detail_slot_hit(screen: Vec2, lookups: &assets::Lookups, mouse: Vec2) -> bool {
    let l = layout(screen, title_width(lookups, None), false);
    in_rect(mouse, detail_slot_rect(&l))
}

/// The Guide crafting slot's 52x52 hit rect (`NewCraftingUI.cs:441-446`:
/// `DrawRecipeSlot(spriteBatch, Main.guideItem, 7, vector + new Vector2(0f,
/// 58f), enabled: true, 1f)` — `DrawRecipeSlot`'s `scale` argument is 1f, so
/// the hit rect is `new Rectangle((int)pos.X, (int)pos.Y, 52, 52)` at
/// `detail + (0, 58)`, `:566-572`). A hit runs `ItemSlot.Handle(ref
/// Main.guideItem, 7)`. A08-0006.
pub fn guide_slot_rect(l: &Layout) -> [f32; 4] {
    [l.detail[0], l.detail[1] + 58.0, 52.0, 52.0]
}

/// The Guide slot's hit test ([`guide_slot_rect`]).
pub fn guide_slot_hit(screen: Vec2, lookups: &assets::Lookups, mouse: Vec2, guide_mode: bool) -> bool {
    let l = layout_with_guide(screen, title_width(lookups, None), false, guide_mode);
    in_rect(mouse, guide_slot_rect(&l))
}

/// A08-0139 — `Main.DrawInventory`'s classic Guide slot (`Main.cs:42786-42795`):
/// `(num65, num66) = (73, 331 + num53)` with `num53 = (screenHeight - 600) / 2`
/// (`(screenHeight - 508) / 2` below 700 px, `Main.cs:42621-42627`) and the
/// `inventoryScale = 0.85` cell (`Main.cs:42103`). The C# hit test compares
/// inclusively on all four edges (`Main.cs:42789`).
pub fn classic_guide_slot_rect(screen: Vec2, cell: f32) -> [f32; 4] {
    let h = screen.y as i32;
    let num53 = if h < 700 { (h - 508) / 2 } else { (h - 600) / 2 };
    let side = cell * super::inventory::INVENTORY_SCALE;
    [73.0, (331 + num53) as f32, side, side]
}

/// The classic Guide slot's hit test ([`classic_guide_slot_rect`]).
pub fn classic_guide_slot_hit(screen: Vec2, lookups: &assets::Lookups, mouse: Vec2) -> bool {
    let cell = lookups.ui_back.map_or(52.0, |b| b.width as f32);
    let r = classic_guide_slot_rect(screen, cell);
    mouse.x >= r[0]
        && mouse.x <= r[0] + r[2]
        && mouse.y >= r[1]
        && mouse.y <= r[1] + r[3]
}

/// `Main.guideItem` context-7 hit in whichever guide layout is live: the modern
/// panel's detail slot while `crafting_open` (`NewCraftingUI.cs:441-446`), else
/// the classic `(73, 331 + num53)` slot (`Main.cs:42789`). A08-0139.
pub fn guide_item_hit(
    screen: Vec2,
    lookups: &assets::Lookups,
    mouse: Vec2,
    crafting_open: bool,
) -> bool {
    if crafting_open {
        guide_slot_hit(screen, lookups, mouse, true)
    } else {
        classic_guide_slot_hit(screen, lookups, mouse)
    }
}

/// `Main.DrawGuideCraftText` (`Main.cs:43310-43327`) for the classic guide slot
/// (`Main.cs:42788`): air → `Lang.inter[24]` at `(x + 50, y + 12)`; otherwise
/// `Lang.inter[21] + " " + guideItem.Name` at `(x + 50, y - 2)` and the focused
/// recipe's `GetRecipeRequirementsText(recipe, explicitNone: true)` 26 px below.
/// `focus_recipe` is the raw `recipe[]` index `availableRecipe[focusRecipe]`.
#[allow(clippy::too_many_arguments)]
pub fn draw_classic_guide_text(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    x: f32,
    y: f32,
    guide_item: &ItemSlot,
    focus_recipe: Option<usize>,
    world_crimson: bool,
    pulse: super::UiPulse,
) {
    // `new Color(mouseTextColor, ×4)` (`Main.cs:43312`).
    let color = [pulse.text; 4];
    let tx = x + 50.0;
    match guide_display_name(guide_item) {
        None => {
            super::text::hud_text(
                r,
                lookups,
                tx,
                y + 12.0,
                1.0,
                color,
                &crate::lang::inter(24),
            );
        }
        Some(name) => {
            let label = guide_label(Some(name.as_str()));
            // `:43323-43324`: `vector.Y -= 14f`.
            super::text::hud_text(r, lookups, tx, y + 12.0 - 14.0, 1.0, color, &label);
            if let Some(recipe) = focus_recipe.and_then(|idx| crate::craft::RECIPES.get(idx)) {
                // `:43325-43326`: the requirements line at `vector + (0, 26)`.
                let req = recipe_requirements_text(recipe, true, world_crimson);
                super::text::hud_text(
                    r,
                    lookups,
                    tx,
                    y + 12.0 - 14.0 + 26.0,
                    1.0,
                    color,
                    &req,
                );
            }
        }
    }
}

/// `NewCraftingUI`'s state rect (`NewCraftingUI.cs:300-306`) — `Draw` sets
/// `Main.LocalPlayer.mouseInterface` for the whole `base.IsMouseHovering`
/// region (`:395-400`), so a press anywhere on the panel is swallowed there
/// rather than leaking into the world.
pub fn panel_hit(screen: Vec2, lookups: &assets::Lookups, mouse: Vec2) -> bool {
    let l = layout(screen, title_width(lookups, None), false);
    in_rect(mouse, l.state)
}

/// Draws the whole panel in the source's z-order. `mouse_pos` only feeds the hover
/// frames; `guide_mode` selects the `Main.InGuideCraftMenu` variants;
/// `filter_flags` is `EntryFilterer.ActiveFilters` as the strip's eleven slots
/// (`UICreativeItemsInfiniteFilteringOptions.cs:104-110`).
/// `craft_raw` is `Main.availableRecipe[..numAvailableRecipes]` (the RAW list,
/// `Recipe.UpdateRecipeList`), `craft_shown` its `_filteredRecipes` narrowing
/// (`NewCraftingUI.UpdateContents` `:596-611` — the caller applies the live tab
/// AND search filter once, see `ui::mod.rs`; with no filter the two are equal).
/// `selected_recipe_index` is `NewCraftingUI._selectedRecipeIndex`
/// (`:196`, `int?` — the port derives it from `Main.focusRecipe` via
/// `availableRecipe[focusRecipe]`, `OnActivate` `:904`) and `inventory_back`
/// is `Main.inventoryBack`, the selected-cell overlay's tint
/// (`ItemSlot.cs:2357`). `scroll` is the live `UIScrollbar.ViewPosition`
/// (`UIList.cs:181` lifts the grid by it) and `scroll_hover` is the
/// `_isDragging || _isHoveringOverHandle` latch (`UIScrollbar.cs:122`).
#[allow(clippy::too_many_arguments)]
pub fn draw(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    screen: Vec2,
    mouse_pos: Vec2,
    craft_raw: &[usize],
    craft_shown: &[usize],
    // `Recipe._ownedItems` (`Recipe.cs:313-320`, filled by
    // `CollectItemsToCraftWithFrom` `:366-373`): the folded per-requirement
    // counts the detail's material row reads for its owned number + `enough`
    // flag (`NewCraftingUI.cs:469-480`, K2-1).
    craft_owned: &std::collections::HashMap<u16, u32>,
    guide_mode: bool,
    // `Main.guideItem` (`NewCraftingUI.cs:441-448`): the guide-mode slot's item
    // and its label source.
    guide_item: &ItemSlot,
    // `WorldGen.crimson` (`Recipe.cs:16738-16749`): `GetRequiredTileStyle`'s
    // tile-26 style split for the guide requirements line.
    world_crimson: bool,
    difficulty_3_and_creative_unblocked: bool,
    filter_flags: [bool; 11],
    // W4-g35: the item-slot glow clocks (`ItemSlot.cs:488-525` `UpdateInterface`).
    pulse: super::UiPulse,
    selected_recipe_index: Option<usize>,
    inventory_back: [f32; 4],
    scroll: f32,
    scroll_hover: bool,
    craft_from_nearby_chests: bool,
    // `NewCraftingUI._filter` (`:421`): a station filter retitles the panel
    // (`<Station> Crafting`) and re-insets the search bar.
    filter: Option<&crate::craft::CraftingFilter>,
    // `PlayerInput.IgnoreMouseInterface` (`UserInterface.cs:200-206`):
    // `uIElement = null` — no element is hovered; the grid draw's hover gate
    // (`UIDynamicItemCollection.cs:53`) is off too.
    ignore_mouse_interface: bool,
) {
    // `UserInterface.Update` (`:206`): no element under the pointer while
    // `IgnoreMouseInterface` (no hover frames/labels, `MouseOut` on all).
    let mouse_pos = if ignore_mouse_interface {
        Vec2::new(-1.0e6, -1.0e6)
    } else {
        mouse_pos
    };
    // `UpdateText` (`:417-427`): the search bar's width is inset by the title's
    // measured outer width, so measure it before building the layout. The C#
    // title is `_filter.GetWindowDescription()` when a station filter is open,
    // else `Lang.inter[25]` (`:419-421`), never the hardcoded English word.
    let title = title_text_for(filter);
    let title_width = hud_text_width(r, lookups, &title, 1.0);
    let l = layout_with_guide(
        screen,
        title_width,
        difficulty_3_and_creative_unblocked,
        guide_mode,
    );

    // 1. The panel frame (`UIPanel.cs:68-77`): background, then border.
    //    bg = `ShiftBlueToCyanTheme((63,82,151) * 0.7f) * 0.8f`
    //    (`UIPanel.cs:20` default, `NewCraftingUI.cs:326,328`).
    let bg = color::tint(color::mul(
        color::shift_blue_to_cyan(color::mul([63, 82, 151, 255], 0.7)),
        0.8,
    ));
    //    border = `ShiftBlueToCyanTheme(Color.Black) * 0.8f`
    //    (`UIPanel.cs:24` default, `NewCraftingUI.cs:327,329`).
    let border = color::tint(color::mul(color::shift_blue_to_cyan([0, 0, 0, 255]), 0.8));
    panel::draw_panel(r, lookups, lookups.ui_panel_bg, l.panel, bg);
    panel::draw_panel(r, lookups, lookups.ui_panel_border, l.panel, border);

    // 2. The title, `_text` = `Lang.inter[25]` (`:419` — "Crafting" /
    //    "Создание"), drawn before the search bar (`:336` vs `:350`), white with
    //    a 4-direction black shadow at spread 1.5 (`UIText.cs:158`).
    hud_text_shadowed(
        r,
        lookups,
        l.title[0],
        l.title[1],
        1.0,
        [1.0; 4],
        1.5,
        &title,
    );

    // 3. The search bar (`:338-342`): the magnifier button, the box panel, the
    //    `UI.PlayerNameSlot` placeholder (or the typed contents) and the cancel
    //    button (`UIWrappedSearchBar.cs`). The query narrows the grid exactly
    //    like `OnSearchContentsChanged` → `EntryFilterer.SetSearchFilter`
    //    (`NewCraftingUI.cs:643-647`). The drawn/edited text is
    //    `UISearchBar.actualContents`; the filter query is `search_text()`
    //    (untrimmed, `OnContentsChanged(contents)`).
    let search = search_actual_contents();
    draw_search_bar(r, lookups, &l, mouse_pos, &search);

    // 4. The separator (`:359-365`): colour =
    //    `ShiftBlueToCyanTheme(new Color(89, 116, 213, 255) * 0.9f)`.
    panel::draw_horizontal_separator(
        r,
        lookups,
        l.separator[0],
        l.separator[1],
        l.separator[2],
        color::tint(color::shift_blue_to_cyan(color::mul([89, 116, 213, 255], 0.9))),
    );

    // 5. The grid area (`UIDynamicItemCollection.cs:38-71`): the shown recipes
    //    (`_filteredRecipes`) as 44x44 cells centred on the list rect
    //    (`GetGridParameters` `:85-86` + `GetItemSlotHitbox` `:75-79` — integer
    //    `num / _itemsPerLine`) — the same cells `hit_test` maps clicks back to
    //    ([`recipe_cell`]). Each cell runs the nested `ItemGrid.DrawSlot`
    //    machine (`NewCraftingUI.cs:55-75`, W4-f23 wiring): `RecipeEntry`
    //    carries the raw index + the RAW `availableRecipe` position
    //    (`UpdateContents` `:610` — the shown position only with no filter),
    //    the base walk's hover gate decides the hover, and the machine picks
    //    the selection overlay + the White-vs-DisabledSlotColor tint. The port
    //    is mouse-only (`using_gamepad = false`, `current_point = 0` — gamepad
    //    unported, research/18 dev. 10). The cells ride the live scroll: the
    //    grid rect is the inner list lifted by `-ViewPosition`
    //    (`UIList.cs:181`), `GetGridParameters` culls to the visible window
    //    (`:87-96`) and the `UIList`'s `OverflowHidden` scissor
    //    (`UIList.cs:59`, `UIElement.cs:222-237`) clips the straddling rows.
    // `EntryFilterer`'s search half (`ItemFilters.BySearch`, `ItemFilters.cs:
    // 399-415`) narrows `_filteredRecipes` (`UpdateContents` `:604-607`); the
    // search text rides the panel singleton ([`search_text`]).
    // The caller (`ui::mod.rs`) already ran [`search_shown`] over the tab+search
    // filters for this same frame — `craft_shown` is that filtered list, so do
    // not re-filter it here (the old path ran the whole `BySearch` scan twice
    // per frame; B4).
    let shown: &[usize] = craft_shown;
    let scroll = clamp_scroll(scroll, &l, shown.len());
    let (start, end) = grid_cull_range(&l, shown.len(), scroll);
    // `NewCraftingUI.DrawChildren:431` clears `_hoveredEntry`, then
    // `ItemGrid.DrawSlot:69-73` sets it for the hovered cell (K2-2). Kept
    // alongside the draw walk so the detail block below sees the SAME frame's
    // hover.
    let mut hovered_entry: Option<super::crafting_grid::RecipeEntry> = None;
    // C0978: build the raw `availableRecipe` index once per frame —
    // `NewCraftingUI.cs:616` stamps `recipeEntry.availableIndex = i` on the
    // persistent entry in `UpdateContents`, not per visible cell per draw.
    let available_lookup = available_index_lookup(craft_raw);
    r.push_clip(l.list);
    for i in start..end {
        let recipe_idx = shown[i];
        let cell = recipe_cell(&l, i, scroll);
        let mut entry = super::crafting_grid::RecipeEntry::new(recipe_idx);
        // `UpdateContents` `:610`: `availableIndex = i` walks the RAW
        // `Main.availableRecipe` list — with a filter active the shown
        // position diverges from it (W4-f23 deviation fix).
        entry.available_index = available_lookup.get(&recipe_idx).copied().unwrap_or(-1);
        entry.grid_index = i as i32; // `:606` (the shown list is `_filteredRecipes`)
        // `base.IsMouseHovering` needs the pointer inside the LIST too
        // (`UIElement.ContainsPoint` up the parent chain) — a cell lifted
        // above the list's top is drawn clipped but not hoverable.
        let hovering = in_rect(mouse_pos, l.list)
            && super::crafting_grid::slot_hovering(
                true,
                cell.map(|v| v as i32),
                [mouse_pos.x, mouse_pos.y],
                ignore_mouse_interface,
            );
        let d = super::crafting_grid::draw_slot(&entry, selected_recipe_index, false, 0, hovering);
        // `:69-73`: `if (hovering) { _hoveredEntry = entry; ... }`.
        if d.hovered {
            hovered_entry = Some(entry);
        }
        // `ItemSlot.Draw`'s context-41 background (`ItemSlot.cs:2279-2284`,
        // `:2324-2327`, `:2355-2358`): `Inventory_Back18` at the hitbox's TopLeft,
        // tint `ShiftBlueToCyanTheme((16,36,56,180)*0.9f)` × lightColor — the
        // DrawSlot lightColor is `entry.Available ? White : DisabledSlotColor`
        // (`NewCraftingUI.cs:74`), multiplied per-channel `(a*b)/255`
        // (`Utils.MultiplyRGBA`, `Utils.cs:2108-2111`). `Main.inventoryScale = 3465/4095`
        // (`UIDynamicItemCollection.cs:40`) makes the 52 px sheet exactly
        // 44 px — the cell fills its hitbox, no stretch.
        let back_tint = color::tint(color::multiply_rgba(
            color::shift_blue_to_cyan(color::mul([16, 36, 56, 180], 0.9)),
            d.tint,
        ));
        slot::draw_slot(
            r,
            lookups,
            &empty_slot(),
            cell[0],
            cell[1],
            41,
            0,
            false,
            GRID_INVENTORY_SCALE,
            back_tint,
            pulse,
            None,
            -1,
            true,
            false,
        );
        // `DrawSelectionHighlightForGridSlot` (`:66`) → the context-41
        // `Inventory_Back24` overlay in `Main.inventoryBack`
        // (`ItemSlot.cs:2355-2358`), at the slot position × inventoryScale.
        if d.grid_selection_highlight {
            draw_grid_selection_overlay(r, lookups, cell, inventory_back);
        }
        // `HandleCraftSlot` (`:72`) fires on the hover edge; the port's hover
        // cue is the item tooltip (`draw_hud`'s `hit_test`), so the hover
        // itself draws nothing extra.
        let recipe = entry.recipe();
        // No `Item_*` sheets are extracted yet: placeable items fall back to
        // the tile's plain 16x16 frame, the same fallback the world drops use
        // (`item.rs`'s drop draw).
        let icon = lookups
            .item_icon(recipe.create.0)
            .or_else(|| {
                let t = crate::registry::get(recipe.create.0)?.tile?;
                Some((lookups.plain_tex(t)?.uv, 16.0, 16.0))
            });
        if icon.is_some() {
            // K2-15 — the shared `DrawItemIcon` pass: the animation frame
            // (`ItemSlot.cs:2862-2871`), the `GetItemLight` pulse/disco tint
            // and scale (`:3785-3797`) and the `GetAlpha` chain
            // (`:2887`). The tint is the slot's `lightColor` (`:2324-2327`).
            let product = crate::item::ItemSlot {
                kind: recipe.create.0,
                name: "",
                count: 1,
                prefix: 0,
            };
            super::slot::draw_item_icon_pulse(
                r,
                lookups,
                &product,
                (
                    cell[0] + cell[2] * 0.5,
                    cell[1] + cell[3] * 0.5,
                ),
                GRID_INVENTORY_SCALE,
                super::crafting_grid::slot_tint(&entry),
                32.0,
                1.0,
                pulse,
            );
        } else {
            // Items without an extracted sprite (the atlas carries only the
            // world's used tile frames): a grey placeholder standing in for
            // `DrawItemIcon`. `ItemSlot.cs:2506` draws the sprite at
            // `position + vector / 2` with `inventoryScale` and the 32 px
            // `sizeLimit`, so the placeholder is a `32 * scale` box centred on
            // the cell — not a fixed 32 px box at `cell + 6` (only correct at
            // the full 44 px cell scale). Documented in docs/ANALYSIS.md.
            let s = GRID_INVENTORY_SCALE;
            r.push_ui_sprite(
                [
                    cell[0] + cell[2] * 0.5 - 16.0 * s,
                    cell[1] + cell[3] * 0.5 - 16.0 * s,
                ],
                [32.0 * s, 32.0 * s],
                r.white_uv(),
                [0.5; 4],
            );
        }
        // `ItemSlot.cs:2689-2700`: a `create.stack > 1` product draws its count
        // in the cell's bottom-right (the port passed an empty slot before, so
        // the number was always absent — K2-4). The tint is the same
        // White-vs-DisabledSlotColor lightColor as the icon.
        if recipe.create.1 > 1 {
            draw_stack_count(
                r,
                lookups,
                cell[0],
                cell[1],
                GRID_INVENTORY_SCALE,
                super::crafting_grid::slot_tint(&entry),
                recipe.create.1,
                41,
            );
        }
    }
    r.pop_clip();

    // 6. The scrollbar (`:376-384`): `UIList.UpdateScrollbar`
    //    (`UIList.cs:130-137`) feeds `SetView(listHeight, innerListHeight)`
    //    — the grid's content height ([`grid_content_height`]) — and
    //    `AutoHide` hides the bar when it cannot scroll
    //    (`UIScrollbar.cs:105`, `CanScroll` `:49`). The handle rides the
    //    live `ViewPosition` and the hover/drag latch's 1-vs-0.85 alpha
    //    (`:122`).
    let content_h = grid_content_height(&l, shown.len());
    panel::draw_scrollbar_handle_alpha(
        r,
        lookups,
        l.scrollbar,
        l.list[3],
        content_h,
        scroll,
        true,
        if scroll_hover { 1.0 } else { 0.85 },
    );

    // 7. The filter strip (`:387-392`), drawn over the panel subtree, matching
    //    `totalContainer`'s child order (`:330`, `:392`); `active` is the
    //    filterer's `ActiveFilters` as `UpdateVisuals` reads it (`:104`).
    draw_filter_strip(r, lookups, &l, mouse_pos, filter_flags);

    // 8. The detail area (`DrawChildren`, `:438-482`), drawn after the base pass so
    //    it sits on top of everything. The selected recipe's product fills the
    //    craft slot (`:447-460`, `recipeEntry = _hoveredEntry ?? SelectedEntry`).
    //    `recipeEntry.Available` drives the White-vs-DisabledSlotColor tint
    //    (`:456`, `:563`); the shown entry's availableIndex is its position in
    //    the RAW list (`UpdateContents` `:610`).
    let detail_entry = detail_recipe_entry_from_lookup(
        hovered_entry,
        selected_recipe_index,
        &available_lookup,
    );
    draw_detail_area(
        r,
        lookups,
        &l,
        guide_mode,
        guide_item,
        world_crimson,
        pulse,
        detail_entry,
        craft_owned,
    );

    // 9. The toggles (`:484-495`).
    draw_toggles(
        r,
        lookups,
        &l,
        screen,
        mouse_pos,
        pulse,
        guide_mode,
        craft_from_nearby_chests,
    );
}

/// The selected-recipe cell's `Inventory_Back24` overlay
/// (`ItemSlot.cs:2355-2358`): `context == 41 &&
/// ItemSlot.DrawSelectionHighlightForGridSlot` draws the sheet at the slot
/// position in `Main.inventoryBack` at `Main.inventoryScale`. The grid's
/// scale is 3465/4095 = 11/13 (`UIDynamicItemCollection.cs:40`), so the 52 px
/// sheet draws at exactly the 44x44 cell — no stretch.
fn draw_grid_selection_overlay(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    cell: [f32; 4],
    inventory_back: [f32; 4],
) {
    let Some(sheet) = lookups.ui_back24 else {
        return;
    };
    super::push_whole(r, lookups, &sheet, cell, inventory_back);
}

/// C0978 — the raw-list position lookup `available_position` computes, built
/// once for a frame (`NewCraftingUI.cs:616` stamps `availableIndex = i` into
/// the persistent `RecipeEntry`; first occurrence wins, absent ⇒ -1).
fn available_index_lookup(available: &[usize]) -> std::collections::HashMap<usize, i32> {
    let mut map = std::collections::HashMap::with_capacity(available.len());
    for (i, &r) in available.iter().enumerate() {
        map.entry(r).or_insert(i as i32);
    }
    map
}

/// The lookup-driven twin of [`detail_recipe_entry`]: the hovered entry
/// already carries its `available_index`; the selected fallback resolves from
/// the frame's prebuilt raw-list lookup instead of rescanning `available`.
pub(crate) fn detail_recipe_entry_from_lookup(
    hovered: Option<super::crafting_grid::RecipeEntry>,
    selected: Option<usize>,
    lookup: &std::collections::HashMap<usize, i32>,
) -> Option<super::crafting_grid::RecipeEntry> {
    hovered.or_else(|| {
        selected.map(|idx| {
            let mut entry = super::crafting_grid::RecipeEntry::new(idx);
            entry.available_index = lookup.get(&idx).copied().unwrap_or(-1);
            entry
        })
    })
}

/// `NewCraftingUI.cs:451`: `RecipeEntry recipeEntry = this._hoveredEntry ??
/// this.SelectedEntry;` — the hovered grid cell wins over the selected entry,
/// with the selected one as the fallback (K2-2). The fallback entry's
/// `availableIndex` is resolved against the RAW `availableRecipe` list the
/// same way `NewCraftingUI.cs:616` stamps it (`>= 0` ⇒ `Available`).
/// `SelectedEntry` (`:242-251`) is `_recipeListLookup[_selectedRecipeIndex]`:
/// `UpdateContents` (`:596-599`) only resets every persistent entry's
/// `availableIndex` to -1 and keeps lapsed entries in the lookup, so a
/// selected recipe whose ingredients ran out stays selected with
/// `Available == false` — drawn grey in the detail (`:460`, DisabledSlotColor)
/// and its craft-slot click takes the select arm (`HandleCraftSlot`
/// `:507-522`), not dropped (A08-0015).
pub(crate) fn detail_recipe_entry(
    hovered: Option<super::crafting_grid::RecipeEntry>,
    selected: Option<usize>,
    available: &[usize],
) -> Option<super::crafting_grid::RecipeEntry> {
    detail_recipe_entry_from_lookup(hovered, selected, &available_index_lookup(available))
}

/// `DrawRecipeSlot`'s material-row placement (`NewCraftingUI.cs:464-473`):
/// after the product slot the origin becomes `detail + (72, 22)`, then
/// `num = Math.Min(11f / (float)i, 1f)` and each material sits at
/// `origin + (j*34, -16) * num`; returns the position and `num` (the slot
/// scale is `0.7 * num`, the owned-count scale is `num`). Pure so the geometry
/// can be pinned behaviourally.
pub(crate) fn material_slot_placement(
    detail: [f32; 2],
    material_count: usize,
    j: usize,
) -> ([f32; 2], f32) {
    // `Math.Min(11f / i, 1f)`: i == 0 divides by zero (infinity), which the
    // clamp maps to 1 without ever running the loop body.
    let num = if material_count == 0 {
        1.0
    } else {
        (11.0 / material_count as f32).min(1.0)
    };
    (
        [
            detail[0] + 72.0 + (j as f32 * 34.0) * num,
            detail[1] + 22.0 - 16.0 * num,
        ],
        num,
    )
}

/// `DrawRecipeSlot`'s returned hit rect for material `j`
/// (`NewCraftingUI.cs:563-573`): `new Rectangle((int)pos.X, (int)pos.Y,
/// (int)(52 * 0.7 * num), (int)(52 * 0.7 * num)).Contains(mouse)`, the
/// `0.7 * num` scale `DrawChildren` passes at `:477`. `ItemSlot.HoverOverrideClick(item, 43)`
/// (`:478-481`) reads it for the material tooltip; returns the requirement
/// index under `mouse`.
pub(crate) fn material_slot_hit(
    detail: [f32; 2],
    material_count: usize,
    mouse: Vec2,
) -> Option<usize> {
    (0..material_count).find(|&j| {
        let (pos, num) = material_slot_placement(detail, material_count, j);
        let side = 52.0 * 0.7 * num;
        in_rect(mouse, [pos[0], pos[1], side, side])
    })
}

/// `Recipe.ProcessGroupsForText` (`Recipe.cs:155-172`): the first accepted
/// group among the recipe's requirements whose `ValidItems` contains `kind`,
/// returning the group's `GetText()` (`RecipeGroup.cs:21-32`:
/// `CombineFormat.RecipeGroup` over the group name). Shared with the
/// `ui/mod.rs` material hover pass (`item.SetNameOverride(theText)`).
pub(crate) fn recipe_process_groups_for_text(recipe: &crate::craft::Recipe, kind: u16) -> Option<String> {
    for req in recipe.required {
        if req.group == crate::craft::NO_GROUP {
            continue;
        }
        let members = crate::craft::group(req.group)?.members;
        if members.contains(&kind) {
            return recipe_group_text(req.group);
        }
    }
    None
}

/// `RecipeGroup.GetText` (`RecipeGroup.cs:21-32`): the
/// `CombineFormat.RecipeGroup` format ("{$LegacyMisc.37} {0}" = "Any {0}")
/// over the group's localized name (`Recipe.SetupRecipeGroups`,
/// `Recipe.cs:499-533`: the `NPCName.*` / `Misc.*` / `ItemName.*` keys and
/// the `Lang.misc[i]` rows).
fn recipe_group_text(id: u16) -> Option<String> {
    // The single source of the group keys is `craft::GROUPS` (`key` quotes the
    // C# `RecipeGroup` ctor argument: a descriptor key, `Lang.misc[i]`, or
    // `Lang.GetNPCNameValue(616)` -> `NPCName.Turtle`).
    let key = crate::craft::group(id)?.key;
    let name = if let Some(rest) = key.strip_prefix("Lang.misc[") {
        let i: usize = rest.strip_suffix(']')?.parse().ok()?;
        crate::lang::misc(i)
    } else if key == "Lang.GetNPCNameValue(616)" {
        crate::lang::text("NPCName.Turtle")
    } else {
        crate::lang::text(key)
    };
    Some(crate::lang::text_args("CombineFormat.RecipeGroup", &[name]))
}

/// `CraftingUI.SetRecipeMaterialDisplayName` (`CraftingUI.cs:430-444`): the
/// material row's hover name — the plain item name, overridden by
/// `ProcessGroupsForText`'s group text when the recipe's accepted group
/// contains the material (`item.SetNameOverride(theText)`), then the
/// ` (stack)` suffix when `material.stack > 1`. (`ItemSlot.MouseHover(item,
/// 22)` sets `Main.HoverItem` with `tooltipContext = 22`; the tooltip body
/// is the caller's existing `draw_item_tooltip`.)
pub(crate) fn material_display_name(
    recipe: &crate::craft::Recipe,
    material_kind: u16,
    stack: u32,
) -> String {
    let mut name = recipe_process_groups_for_text(recipe, material_kind)
        .unwrap_or_else(|| crate::lang::item_name(material_kind));
    if stack > 1 {
        name.push_str(&format!(" ({stack})"));
    }
    name
}

/// `NewCraftingUI.DrawChildren`'s material-row hover (`NewCraftingUI.cs:470-481`):
/// `DrawRecipeSlot` (`:563-573`) returns true for the material slot under the
/// pointer, and the C# then runs `ItemSlot.HoverOverrideClick(item, 43)` +
/// `CraftingUI.SetRecipeMaterialDisplayName(recipe, item)` (`:478-481`).
/// Returns `(requirement index, requirement, hover name)`. Called from
/// `ui/mod.rs`'s crafting hover pass (the material hover wins over the grid
/// cell hover, as the detail area draws after `base.DrawChildren`); the
/// SetNameOverride group text comes from [`recipe_process_groups_for_text`].
pub(crate) fn material_hover(
    detail: [f32; 2],
    recipe_idx: usize,
    mouse: Vec2,
) -> Option<(usize, crate::craft::Requirement, String)> {
    let recipe = crate::craft::RECIPES.get(recipe_idx)?;
    let count = recipe.required.len().min(crate::craft::MAX_REQUIREMENTS);
    let j = material_slot_hit(detail, count, mouse)?;
    let req = recipe.required[j];
    Some((j, req, material_display_name(recipe, req.item, req.stack)))
}

/// A08-0313 — `Main.guideItem.Name` (`Item.cs:331` `_nameOverride ??
/// Lang.GetItemNameValue(type)`): the localized `ItemName.*` value, not the
/// port's `ItemSlot.name` (`registry::name`, the derived English heuristic).
/// `None` for air (the `Lang.inter[24]` arm).
pub(crate) fn guide_display_name(guide_item: &ItemSlot) -> Option<String> {
    (!guide_item.is_air()).then(|| {
        let localized = crate::lang::item_name(guide_item.kind);
        if localized.is_empty() {
            crate::registry::name(guide_item.kind).to_string()
        } else {
            localized
        }
    })
}

/// `DrawChildren`'s guide-mode label (`NewCraftingUI.cs:447`):
/// `Main.guideItem.IsAir ? Lang.inter[24] : Lang.inter[21] + " " +
/// Main.guideItem.Name`. The draw pass threads the live `App.guide_item`
/// (`Main.guideItem`), so `None` is the air arm and `Some(name)` is the
/// non-air guide item's `Item.Name`.
pub(crate) fn guide_label(guide_item_name: Option<&str>) -> String {
    match guide_item_name {
        None => crate::lang::inter(24),
        Some(name) => format!("{} {name}", crate::lang::inter(21)),
    }
}

/// `NewCraftingUI.cs:448`: the guide label anchor `vector + (52, 73)` at
/// scale `One`, spread 1 (replaces the old in-slot `dx+4, dy+76` at 0.75).
pub(crate) fn guide_label_pos(detail: [f32; 2]) -> (f32, f32) {
    (detail[0] + 52.0, detail[1] + 73.0)
}

/// `NewCraftingUI.cs:455-459`: the guide requirements line anchor
/// `vector + (52, 36)` at scale `One`, spread 1.
pub(crate) fn guide_requirements_pos(detail: [f32; 2]) -> (f32, f32) {
    (detail[0] + 52.0, detail[1] + 36.0)
}

/// `Main.GetRecipeRequirementsText` (`Main.cs:43329-43368`): `Lang.inter[22]`
/// ("Required objects:") + the comma-joined gate list, in the C#'s order:
/// the `requiredTile` legend name (`GetRequiredTileName` — `GetRequiredTileStyle`
/// splits only tile 26 on the world evil), then water/honey/lava, the snow
/// and graveyard zones, the Torch God's Favor, and — when `explicit_none` is
/// set (`Main.cs:43322` passes true; the guide line `NewCraftingUI.cs:457`
/// passes false) — `Lang.inter[23]` ("None") for an empty list.
pub(crate) fn recipe_requirements_text(
    recipe: &crate::craft::Recipe,
    explicit_none: bool,
    crimson: bool,
) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(&tile) = recipe.stations.first() {
        // `Recipe.GetRequiredTileStyle` (`Recipe.cs:16738-16749`).
        let style: u8 = if tile == 26 && crimson { 1 } else { 0 };
        parts.push(crate::lang::map_object_name_for_tile(tile, style));
    }
    if recipe.need_water {
        parts.push(crate::lang::inter(53));
    }
    if recipe.need_honey {
        parts.push(crate::lang::inter(58));
    }
    if recipe.need_lava {
        parts.push(crate::lang::inter(56));
    }
    if recipe.need_snow {
        parts.push(crate::lang::inter(123));
    }
    if recipe.need_graveyard {
        parts.push(crate::lang::inter(124));
    }
    if recipe.need_torch_gods_favor {
        parts.push(crate::lang::inter(125));
    }
    if explicit_none && parts.is_empty() {
        parts.push(crate::lang::inter(23));
    }
    format!("{} {}", crate::lang::inter(22), parts.join(", "))
}

/// `DrawChildren`'s detail area (`NewCraftingUI.cs:438-482`): the craft slot,
/// the `Images/UI/Craft` icon, the material row and the guide-mode slot/label.
///
/// `DrawRecipeSlot` (`:557-567`) multiplies `Main.inventoryScale` by its `scale`
/// argument. Every detail-area call passes `1f`, and the item grid's
/// `DrawSelf` already set the leftover `Main.inventoryScale = 3465f/4095f`
/// earlier in `base.DrawChildren` (`UIDynamicItemCollection.cs:40`), so the
/// 52 px background and product draw at 52 * 11/13 = 44 px, centred on
/// `vector + (22, 22)`. The hit rect still uses the `scale` parameter (1) and
/// stays 52 px (`:566`).
fn draw_detail_area(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    l: &Layout,
    guide_mode: bool,
    guide_item: &ItemSlot,
    world_crimson: bool,
    pulse: super::UiPulse,
    detail_entry: Option<super::crafting_grid::RecipeEntry>,
    craft_owned: &std::collections::HashMap<u16, u32>,
) {
    let (dx, dy) = (l.detail[0], l.detail[1]);

    // Guide variants come first (`:439-446`).
    if guide_mode {
        // `DrawRecipeSlot(spriteBatch, Main.guideItem, 7, vector + (0,58), true, 1f)`
        // (`:441`). `DrawRecipeSlot` draws with `Main.inventoryBack = Color.White *
        // (191f / 255f)` (`:560`), which context 7 picks up (`NewCraftingUI.cs:565-571`).
        let guide_tint = [191.0 / 255.0; 4];
        slot::draw_slot(
            r,
            lookups,
            guide_item,
            dx,
            dy + 58.0,
            7,
            -1,
            false,
            GRID_INVENTORY_SCALE,
            guide_tint,
            pulse,
            None,
            -1,
            true,
            false,
        );
        // `NewCraftingUI.cs:447-448`: `Main.guideItem.IsAir ? Lang.inter[24] :
        // Lang.inter[21] + " " + Main.guideItem.Name`, drawn at
        // `vector + (52, 73)` — immediately right of the guide slot — in
        // `Color.White`, scale `One`, spread `1f` (`:448`).
        // A08-0313: `Main.guideItem.Name` is `Lang.GetItemNameValue(type)`
        // (`Item.cs:331`), not the port's derived `ItemSlot.name`.
        let guide_name = guide_display_name(guide_item);
        let place_label = guide_label(guide_name.as_deref());
        let (lx, ly) = guide_label_pos([dx, dy]);
        hud_text_shadowed(
            r,
            lookups,
            lx,
            ly,
            1.0,
            [1.0; 4],
            1.0,
            &place_label,
        );
    }

    // `:447-460`: `recipeEntry = _hoveredEntry ?? SelectedEntry`; vanilla draws
    // the craft slot, the product and the craft arrow only when `recipeEntry !=
    // null` (`:449`). With no hovered/selected entry the area stays empty
    // (K2-14).
    let Some(entry) = detail_entry else {
        return;
    };
    let Some(recipe) = crate::craft::RECIPES.get(entry.index) else {
        return;
    };
    // `NewCraftingUI.cs:455-459`: in the guide menu the selected recipe's
    // requirements line (`Main.GetRecipeRequirementsText(recipe, explicitNone:
    // false)`) draws at `vector + (52, 36)`, white, scale `One`, spread `1f`.
    // `crimson` is the live `WorldGen.crimson` for `GetRequiredTileStyle`'s
    // tile-26 split.
    if guide_mode {
        let (rx, ry) = guide_requirements_pos([dx, dy]);
        let requirements = recipe_requirements_text(recipe, false, world_crimson);
        hud_text_shadowed(
            r,
            lookups,
            rx,
            ry,
            1.0,
            [1.0; 4],
            1.0,
            &requirements,
        );
    }
    // `DrawRecipeSlot`'s `lightColor` = `recipeEntry.Available ? White :
    // DisabledSlotColor` (`NewCraftingUI.cs:456,563`). Context 42 builds the
    // cyan `Inventory_Back18` tint and then multiplies it by `lightColor`
    // (`ItemSlot.cs:2248-2257,2324-2327`), so the BACKGROUND must be the
    // multiplied colour too — not the plain cyan (K2-2 review).
    let light_rgba = if entry.available() {
        [255, 255, 255, 255]
    } else {
        super::crafting_grid::DISABLED_SLOT_COLOR
    };
    let light = color::tint(light_rgba);
    let craft_back = color::tint(color::multiply_rgba(
        color::shift_blue_to_cyan(color::mul([16, 36, 56, 180], 0.9)),
        light_rgba,
    ));

    // The craft slot (`:456`): `DrawRecipeSlot(..., recipe.createItem, 42, vector,
    // ..., 1f)` — the `Inventory_Back18` crafting tint already multiplied by
    // `lightColor` (`:563`, `ItemSlot.cs:2324-2327`).
    slot::draw_slot(
        r,
        lookups,
        &empty_slot(),
        dx,
        dy,
        42,
        -1,
        false,
        GRID_INVENTORY_SCALE,
        craft_back,
        pulse,
        None,
        -1,
        true,
        false,
    );

    // The product icon (`:456`, `recipe.createItem`) at the 44 px slot, then the
    // stack count (`ItemSlot.cs:2689-2700`) for a `create.stack > 1` product.
    let cell = [dx, dy, 52.0 * GRID_INVENTORY_SCALE, 52.0 * GRID_INVENTORY_SCALE];
    draw_recipe_product(
        r,
        lookups,
        recipe.create.0,
        cell,
        GRID_INVENTORY_SCALE,
        light,
        pulse,
    );
    if recipe.create.1 > 1 {
        draw_stack_count(
            r,
            lookups,
            dx,
            dy,
            GRID_INVENTORY_SCALE,
            light,
            recipe.create.1,
            42,
        );
    }

    // `Images/UI/Craft` at `vector + (47, 13)`, scale 0.8, White (`:460`).
    if let Some(sheet) = lookups.ui_craft_icon.as_ref() {
        if let Some(uv) = lookups.hud_uv(Some(sheet)) {
            r.push_ui_sprite(
                [dx + 47.0, dy + 13.0],
                [sheet.width as f32 * 0.8, sheet.height as f32 * 0.8],
                uv,
                [1.0; 4],
            );
        }
    }

    // `:461-482`: the material row — every non-air `recipe.requiredItem[i]`
    // drawn at context 43 with `flag = InGuideCraftMenu || owned >= stack`,
    // followed by `DrawOwnedItemCount` (`:551-555`).
    let material_count = recipe
        .required
        .len()
        .min(crate::craft::MAX_REQUIREMENTS);
    for j in 0..material_count {
        let req = &recipe.required[j];
        let owned = crate::craft::available_item_count(req, craft_owned);
        let enough = guide_mode || owned >= req.stack;
        let (pos, num) = material_slot_placement(l.detail, material_count, j);
        // `DrawRecipeSlot` multiplies the leftover GRID_INVENTORY_SCALE by its
        // `scale` argument (`:561-563`), so context 43 draws at
        // `GRID_INVENTORY_SCALE * (0.7 * num)`.
        let scale = GRID_INVENTORY_SCALE * 0.7 * num;
        let mat_light_rgba = if enough {
            [255, 255, 255, 255]
        } else {
            super::crafting_grid::DISABLED_SLOT_COLOR
        };
        let mat_light = color::tint(mat_light_rgba);
        // Context 43 overwrites `color2` with the same cyan Back18 tint as 42
        // (`ItemSlot.cs:2248-2257`) and then applies `* lightColor`
        // (`:2324-2327`). `Main.inventoryBack`'s 191-gray is NOT used here.
        let mat_back = color::tint(color::multiply_rgba(
            color::shift_blue_to_cyan(color::mul([16, 36, 56, 180], 0.9)),
            mat_light_rgba,
        ));
        // The background only: the icon + required stack are drawn manually so
        // their tint is `lightColor` (White / DisabledSlotColor) — context 43
        // multiplies the ICON by `lightColor` too (`ItemSlot.cs:2089-2091`),
        // while `slot::draw_slot` hardcodes White for non-hotbar contexts.
        slot::draw_slot(
            r,
            lookups,
            &empty_slot(),
            pos[0],
            pos[1],
            43,
            -1,
            false,
            scale,
            mat_back,
            pulse,
            None,
            -1,
            true,
            false,
        );
        let mat_cell = [pos[0], pos[1], 52.0 * scale, 52.0 * scale];
        draw_recipe_product(r, lookups, req.item, mat_cell, scale, mat_light, pulse);
        // `ItemSlot.Draw`'s context-43 stack text (`ItemSlot.cs:2689-2700`):
        // the authored requirement count lives on `requiredItem[j].stack`.
        if req.stack > 1 {
            draw_stack_count(
                r,
                lookups,
                pos[0],
                pos[1],
                scale,
                mat_light,
                req.stack,
                43,
            );
        }
        // `DrawOwnedItemCount` (`NewCraftingUI.cs:551-555`): the inventory
        // stock at `pos + (3, 32) * num`, `ItemStack` at `0.8 * num`, green
        // when enough / pink when short, `"999+"` above 999. Skipped in guide
        // mode (`:478-481`).
        if !guide_mode {
            draw_owned_item_count(r, lookups, pos, num, owned, enough);
        }
    }
}

/// `DrawOwnedItemCount` (`NewCraftingUI.cs:551-555`): `mpos += (3, 32) *
/// mscale`, the green `(144,238,144)` / pink `(255,140,160)` count (clamped to
/// `"999+"`), `ItemStack` at `0.8 * mscale`, spread 1.
fn draw_owned_item_count(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    pos: [f32; 2],
    mscale: f32,
    owned: u32,
    enough: bool,
) {
    let x = pos[0] + 3.0 * mscale;
    let y = pos[1] + 32.0 * mscale;
    let color = if enough {
        [144.0 / 255.0, 238.0 / 255.0, 144.0 / 255.0, 1.0]
    } else {
        [255.0 / 255.0, 140.0 / 255.0, 160.0 / 255.0, 1.0]
    };
    let text = if owned > 999 {
        "999+".to_string()
    } else {
        owned.to_string()
    };
    draw_border_string(
        r,
        lookups,
        BorderFont::Item,
        x,
        y,
        0.8 * mscale,
        &[[-1.0, 0.0], [1.0, 0.0], [0.0, -1.0], [0.0, 1.0]],
        color,
        &text,
    );
}

/// `ItemSlot.DrawItemIcon`'s `DrawSlot` product half (`ItemSlot.cs:2506`,
/// `:2880-2887` via `DrawItem_GetColorAndScale` `:2972-2987`): the item's
/// sprite centred on `cell`'s centre at `scale * fit`, where `fit` shrinks a
/// sprite that exceeds the 32 px size limit, tinted by the slot's `lightColor`.
/// Mirrors the grid loop's icon arm; a sprite-less item falls back to the tile
/// frame, then the grey placeholder.
fn draw_recipe_product(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    kind: u16,
    cell: [f32; 4],
    scale: f32,
    light: [f32; 4],
    pulse: super::UiPulse,
) {
    let icon = lookups.item_icon(kind).or_else(|| {
        let t = crate::registry::get(kind)?.tile?;
        Some((lookups.plain_tex(t)?.uv, 16.0, 16.0))
    });
    if icon.is_none() {
        // Sprite-less placeholder mirroring `DrawItemIcon`'s anchor
        // (`ItemSlot.cs:2506`): a `32 * scale` box centred on the cell, so the
        // sub-44 material cells (`scale = 0.7 * num`) shrink it too.
        r.push_ui_sprite(
            [
                cell[0] + cell[2] * 0.5 - 16.0 * scale,
                cell[1] + cell[3] * 0.5 - 16.0 * scale,
            ],
            [32.0 * scale, 32.0 * scale],
            r.white_uv(),
            [0.5; 4],
        );
        return;
    }
    // K2-15 — the shared `DrawItemIcon` pass (animation frame, GetItemLight
    // pulse/disco + scale, GetAlpha); see `draw_recipe_product`'s grid twin.
    let product = crate::item::ItemSlot {
        kind,
        name: "",
        count: 1,
        prefix: 0,
    };
    super::slot::draw_item_icon_pulse(
        r,
        lookups,
        &product,
        (
            cell[0] + cell[2] * 0.5,
            cell[1] + cell[3] * 0.5,
        ),
        scale,
        light,
        32.0,
        1.0,
        pulse,
    );
}

/// `ItemSlot.cs:2689-2700`: the stack count for `item.stack > 1`. The C# draws
/// `item.stack.ToString()` with `FontAssets.ItemStack` at
/// `position + (10, 26 + LineSpacing) * inventoryScale`, origin `(0,
/// LineSpacing)`, scale `inventoryScale * stackTextScale` and spread the same
/// scale. At rest (`stackTextScale = 1`, contexts 41/42) the origin cancels:
/// the glyph top-left is `(x + 10s, y + 26s)`. Context 43 adds `(-5,+7)` and
/// scales by 1.2 (`:2693-2697`), the material row.
fn draw_stack_count(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    x: f32,
    y: f32,
    scale: f32,
    light: [f32; 4],
    count: u32,
    context: i32,
) {
    let line_spacing = lookups
        .item_font
        .as_ref()
        .map(|f| f.line_spacing)
        .unwrap_or(0.0);
    let (mut ox, mut oy) = (10.0, 26.0 + line_spacing);
    let mut text_scale = scale;
    if context == 43 {
        ox += -5.0;
        oy += 7.0;
        text_scale *= 1.2;
    }
    // `position + (ox, oy) * inventoryScale`, origin `(0, LineSpacing)` —
    // `DrawString` scales the origin, so the net top-left subtracts
    // `line_spacing * text_scale`.
    let tx = x + ox * scale;
    let ty = y + oy * scale - line_spacing * text_scale;
    let text = count.to_string();
    draw_border_string(
        r,
        lookups,
        BorderFont::Item,
        tx,
        ty,
        text_scale,
        &[
            [-text_scale, 0.0],
            [text_scale, 0.0],
            [0.0, -text_scale],
            [0.0, text_scale],
        ],
        light,
        &text,
    );
}

/// `Main.MouseTextNoOverride` (`Main.cs:20413-20416`) for the toggle labels:
/// the `GameUI.*` strings carry a `\n` (title + input hint), so split them into
/// tooltip lines instead of measuring only the first line.
fn draw_toggle_label(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    mouse_pos: Vec2,
    screen: Vec2,
    pulse: super::UiPulse,
    text: &str,
) {
    let lines: Vec<(String, [f32; 4])> = text
        .split('\n')
        .map(|line| (line.to_string(), [1.0; 4]))
        .collect();
    super::tooltip::draw_mouse_text_block(r, lookups, mouse_pos, &lines, screen, pulse);
}

/// `CraftingUI.DrawGridToggle` (`CraftingUI.cs:267-334`) for one toggle centre.
/// `frame_base` is `4` while `NewCraftingUI.Visible` (`:281-284`) and `2` while
/// the classic pips list owns the toggle (`Main.DrawInventory`, `:42819-42820`);
/// `+1` when hovered (`:289`). The selected-crafting indicator always draws in
/// the port because `Main.PipsCurrentPage == Recipes` is the only page
/// (`:275-277`).
fn draw_grid_toggle(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    screen: Vec2,
    mouse_pos: Vec2,
    pulse: super::UiPulse,
    x: f32,
    y: f32,
    frame_base: usize,
) {
    let hover = toggle_hover(mouse_pos, x, y);
    for (rect, col) in indicator_bars(x, y) {
        r.push_ui_sprite([rect[0], rect[1]], [rect[2], rect[3]], r.white_uv(), col);
    }
    let num = frame_base + hover as usize;
    draw_centered_toggle(r, lookups, lookups.craft_toggles[num], x, y);
    if hover {
        // `:293` `MouseTextNoOverride(Language.GetTextValue(CraftingWindowTextTipKey))`
        // — the modern grid's key is `GameUI.CraftingWindowTip`
        // (`CraftingUI.cs:100-110`).
        draw_toggle_label(
            r,
            lookups,
            mouse_pos,
            screen,
            pulse,
            &crate::lang::text("GameUI.CraftingWindowTip"),
        );
    }
}

/// `DrawCraftFromNearbyChestsToggle` (`CraftingUI.cs:336-356`) for one centre.
fn draw_nearby_toggle(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    screen: Vec2,
    mouse_pos: Vec2,
    pulse: super::UiPulse,
    x: f32,
    y: f32,
    craft_from_nearby_chests: bool,
) {
    let hover = toggle_hover(mouse_pos, x, y);
    // `num = 2 - CraftFromNearbyChests.ToInt() * 2 + hover`
    // (`CraftingUI.cs:340`): ON → 0/1 (the open chest), OFF → 2/3 (the
    // closed chest). The setting defaults to true (`Player.cs:356`) but
    // the toggle flips it, so the frame reads the LIVE setting — the old
    // `num = hover` stand-in drew the open chest even when the setting
    // was off (W4-f23 closeout item 4).
    let num = 2 - (craft_from_nearby_chests as usize) * 2 + hover as usize;
    draw_centered_toggle(r, lookups, lookups.chest_craft[num], x, y);
    if hover {
        // `:345`: `GameUI.CraftFromNearbyChestsOn` / `Off`.
        let key = if craft_from_nearby_chests {
            "GameUI.CraftFromNearbyChestsOn"
        } else {
            "GameUI.CraftFromNearbyChestsOff"
        };
        draw_toggle_label(
            r,
            lookups,
            mouse_pos,
            screen,
            pulse,
            &crate::lang::text(key),
        );
    }
}

/// `DrawChildren`'s toggles (`NewCraftingUI.cs:488-499`): the grid toggle with its
/// selected-crafting indicator, then the nearby-chests toggle (hidden in the guide
/// menu, `:495-498`).
fn draw_toggles(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    l: &Layout,
    screen: Vec2,
    mouse_pos: Vec2,
    pulse: super::UiPulse,
    guide_mode: bool,
    craft_from_nearby_chests: bool,
) {
    let (gx, gy) = (l.grid_toggle[0], l.grid_toggle[1]);
    draw_grid_toggle(r, lookups, screen, mouse_pos, pulse, gx, gy, 4);

    // `DrawCraftFromNearbyChestsToggle` (`CraftingUI.cs:336-356`), only outside the
    // guide menu (`NewCraftingUI.cs:495-498`).
    if !guide_mode {
        draw_nearby_toggle(
            r,
            lookups,
            screen,
            mouse_pos,
            pulse,
            l.nearby_toggle[0],
            l.nearby_toggle[1],
            craft_from_nearby_chests,
        );
    }
}

/// The closed-panel toggles (`Main.cs:42804-42830`; the grid toggle at
/// `:42819-42820` and the nearby toggle at `:42822-42825`, the `else` arm of
/// `if (NewCraftingUI.Visible)`): `Main.DrawInventory` draws the same pips
/// CraftToggle at `(94, num68)` (`num68 = (InGuideCraftMenu ? 300 : 450) +
/// num53`) and the nearby-chests toggle 40 px below it while the panel is not
/// visible. This is the K2-8 open path — the toggle the player presses to bring
/// the panel back.
pub fn draw_inventory_toggles(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    screen: Vec2,
    mouse_pos: Vec2,
    pulse: super::UiPulse,
    craft_from_nearby_chests: bool,
    ignore_mouse_interface: bool,
    guide_mode: bool,
) {
    // `CraftingUI.cs:274`/`:339`: both toggle hover flags end
    // `&& !PlayerInput.IgnoreMouseInterface`.
    let mouse_pos = if ignore_mouse_interface {
        Vec2::new(-1.0e6, -1.0e6)
    } else {
        mouse_pos
    };
    // `Main.cs:42819-42820`: `(94, (InGuideCraftMenu ? 300 : 450) + num53)`.
    let g = inventory_grid_toggle_for(screen, guide_mode);
    // `num = 2` when the modern grid is not visible (`CraftingUI.cs:281-283`).
    draw_grid_toggle(r, lookups, screen, mouse_pos, pulse, g[0], g[1], 2);
    // `Main.cs:42822`: the nearby toggle only draws outside the guide menu.
    if let Some(n) = inventory_nearby_toggle_for(screen, guide_mode) {
        draw_nearby_toggle(
            r,
            lookups,
            screen,
            mouse_pos,
            pulse,
            n[0],
            n[1],
            craft_from_nearby_chests,
        );
    }
}

/// `Main.DoStatefulTickSound(ref bool flag, bool state)` (`Main.cs:3449-3458`):
/// the latch follows the state, and the enter edge (`false → true`) plays
/// `SoundEngine.PlaySound(12)`. The nearby-chests toggle's hover cue
/// (`CraftingUI.cs:355`, `ref Main.nearbyCraftingMouseOver`) rides it.
/// Returns whether the cue plays so the caller owns the audio side effect.
pub fn stateful_tick_sound(flag: &mut bool, state: bool) -> bool {
    if *flag != state {
        *flag = state;
        if *flag {
            return true; // `:3456` — SoundEngine.PlaySound(12)
        }
    }
    false
}

std::thread_local! {
    /// `Main.GridToggleMouseOverCrafting` (`CraftingUI.cs:333`) — the grid
    /// toggle's `DoStatefulTickSound` latch.
    static GRID_TOGGLE_MOUSE_OVER: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The modern panel's last-frame visibility (`crafting_open &&
    /// inventory_open`) — the `OnActivate` rising-edge latch for K2-13.
    /// Starts `true` because the search store starts empty and a session's
    /// first open needs no reset; only a real close→open edge does.
    static PANEL_WAS_VISIBLE: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
    /// The hovered sound-emitting element as a bitmask (bit 0 magnifier,
    /// bit 1 cancel, bits 2..=12 the eleven filter tabs) — the `MouseOver`
    /// event latch (`UIImageButton.cs:58-62`, `UISearchBar.cs:116-120`,
    /// `UIWrappedSearchBar.cs:167-170`,
    /// `UICreativeItemsInfiniteFilteringOptions.cs:60,76-79`).
    static UI_HOVER_LATCH: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    /// `UserInterface.InputPointerCache.LastDown` (`UI/UserInterface.cs:238`),
    /// one cache per button (`LeftMouse` / `RightMouse`, `:220-221`): the UI
    /// element the CURRENT press of that button landed on. The release half
    /// (`:247-256`) fires `ClickEvent` → `OnLeftClick`/`OnRightClick` only on
    /// that element and only while the pointer is still inside it
    /// (`lastDown.ContainsPoint`). Encoding (see `clicks.rs`'s press block):
    /// 0 = magnifier, 102 = search box, 1 = cancel, `2 + i` = filter tab `i`,
    /// 100 = box right-click, 101 = right press swallowed. `None` = none.
    static LAST_DOWN_LEFT: std::cell::Cell<Option<u16>> = const { std::cell::Cell::new(None) };
    static LAST_DOWN_RIGHT: std::cell::Cell<Option<u16>> = const { std::cell::Cell::new(None) };
}

/// Record the element a LEFT press landed on (see [`LAST_DOWN_LEFT`]'s
/// encoding). `None` clears both pointer caches (state deactivate / activate).
pub(crate) fn set_last_down(value: Option<u16>) {
    LAST_DOWN_LEFT.with(|c| c.set(value));
    if value.is_none() {
        LAST_DOWN_RIGHT.with(|c| c.set(None));
    }
}

/// Record the element a RIGHT press landed on (see [`LAST_DOWN_RIGHT`]'s
/// encoding).
pub(crate) fn set_last_down_right(value: Option<u16>) {
    LAST_DOWN_RIGHT.with(|c| c.set(value));
}

/// The recorded LEFT press element, consumed — the C# clears `cache.LastDown`
/// on the release (`UI/UserInterface.cs:256`).
pub(crate) fn take_last_down() -> Option<u16> {
    LAST_DOWN_LEFT.with(|c| c.take())
}

/// The recorded RIGHT press element, consumed (`RightMouse.LastDown`).
pub(crate) fn take_last_down_right() -> Option<u16> {
    LAST_DOWN_RIGHT.with(|c| c.take())
}

/// `CraftingUI.cs:333`'s `DoStatefulTickSound(ref Main.GridToggleMouseOverCrafting,
/// flag)` for the on-screen grid toggle. The latch runs every frame the toggle
/// is on screen — from `NewCraftingUI.DrawChildren` while the panel is open
/// (`(42/82, 285)`) and from `Main.DrawInventory` while it is closed (`(94,
/// 450 + num50)`) — so `panel_open` selects the centre. Returns whether the
/// enter-edge cue (sound 12) plays.
pub(crate) fn grid_toggle_tick_cue(
    screen: Vec2,
    mouse: Vec2,
    shift: bool,
    panel_open: bool,
    ignore_mouse_interface: bool,
    guide_mode: bool,
) -> bool {
    grid_toggle_tick_cue_state(
        screen,
        mouse,
        shift,
        panel_open,
        ignore_mouse_interface,
        guide_mode,
        false,
        crate::ui::ingame_options::steam_deck_used(),
    )
}

/// [`grid_toggle_tick_cue`] with the closed-state `Main.cs:42815` gate's two
/// inputs explicit (see [`inventory_grid_toggle_hit_for_state`]).
#[allow(dead_code)]
pub(crate) fn grid_toggle_tick_cue_state(
    screen: Vec2,
    mouse: Vec2,
    shift: bool,
    panel_open: bool,
    ignore_mouse_interface: bool,
    guide_mode: bool,
    chest_or_shop_ui_visible: bool,
    gamepad_or_steam_deck: bool,
) -> bool {
    let hovered = !ignore_mouse_interface
        && if panel_open {
            grid_toggle_hit(screen, mouse, shift)
        } else {
            inventory_grid_toggle_hit_for_state(
                screen,
                mouse,
                guide_mode,
                chest_or_shop_ui_visible,
                gamepad_or_steam_deck,
            )
        };
    GRID_TOGGLE_MOUSE_OVER.with(|f| {
        let mut flag = f.get();
        let cue = stateful_tick_sound(&mut flag, hovered);
        f.set(flag);
        cue
    })
}

/// A08-0314 — `Main.ResetInventoryState` (`Main.cs:3438`
/// `GridToggleMouseOverCrafting = false`), called on inventory open/close.
pub(crate) fn reset_grid_toggle_latch() {
    GRID_TOGGLE_MOUSE_OVER.with(|f| f.set(false));
}

/// The modern panel's state edges: `OnActivate` (`NewCraftingUI.cs:907-915`)
/// and `OnDeactivate` (`:917-924`). `panel_state` is `NewCraftingUI.Visible` —
/// the port's `crafting_open`, NOT `inventory_open`: the caller closes the
/// panel quietly whenever `inventory_open` is false (`Main.cs:46902-46909`,
/// `NewCraftingUI.Close(quiet: true)`), so hiding the inventory (e.g. the
/// fullscreen map) drops the latch and the next Open runs `OnActivate`.
/// Returns `(just_opened, just_closed)`; the open
/// edge runs the search/tab reset and the close edge clears the station filter
/// (`OnDeactivate`'s `_filter = null`).
pub(crate) fn panel_transition(panel_state: bool) -> (bool, bool) {
    PANEL_WAS_VISIBLE.with(|c| {
        let was = c.replace(panel_state);
        (panel_state && !was, !panel_state && was)
    })
}

/// The `MouseOver` cue bits for this frame (`UIImageButton.MouseOver` and the
/// filter tab handler). Returns only the newly-entered elements, so the caller
/// plays sound 12 once per entry. Bit 0 = magnifier, bit 1 = cancel (the C#
/// fires that one twice), bits 2..=12 = tabs 0..=10.
///
/// The plain form keeps the unfiltered layout; [`hover_sound_cues_for`] takes
/// the active station filter (`NewCraftingUI.UpdateText`, `:419-427`).
pub(crate) fn hover_sound_cues(
    screen: Vec2,
    lookups: &assets::Lookups,
    mouse: Vec2,
) -> u32 {
    hover_sound_cues_for(screen, lookups, None, mouse)
}

/// Filter-aware [`hover_sound_cues`]: the magnifier's hover bit rides the same
/// filtered layout as the draw pass (`search_layout`).
pub(crate) fn hover_sound_cues_for(
    screen: Vec2,
    lookups: &assets::Lookups,
    filter: Option<&crate::craft::CraftingFilter>,
    mouse: Vec2,
) -> u32 {
    let l = search_layout(screen, lookups, filter);
    let mut now = 0u32;
    if in_rect(mouse, l.search_button) {
        now |= 1 << 0;
    }
    if in_rect(mouse, l.search_cancel) {
        now |= 1 << 1;
    }
    for i in 0..11 {
        if filter_button_hovered(l.filter_strip, i, mouse) {
            now |= 1 << (2 + i);
        }
    }
    UI_HOVER_LATCH.with(|c| {
        let prev = c.replace(now);
        now & !prev
    })
}

/// Clear the search-control hover latch on `OnActivate`. The grid toggle's
/// `Main.GridToggleMouseOverCrafting` latch intentionally SURVIVES a close
/// (`CraftingUI.cs:333` runs only while the panel draws), so resetting it
/// would manufacture an extra enter tick when the pointer is still on it.
pub(crate) fn reset_hover_latches() {
    UI_HOVER_LATCH.with(|c| c.set(0));
}

// ---- Task 3: the filter strip and the search bar ----

/// The icon frame of each of the 11 filters, in `NewCraftingUI`'s order —
/// Weapon, Armor, Vanity, BuildingBlock, Furniture, Accessories,
/// MiscAccessories, Consumables, Tools, Materials, MiscFallback
/// (`NewCraftingUI.cs:284-300`) — from `ItemFilters.GetImage`:
/// Weapon `ItemFilters.cs:206` `Frame(11)`, Armor `:241` `Frame(11, 1, 2)`,
/// Vanity `:264` 8, BuildingBlock `:98` 4, Furniture `:126` 7, Accessories
/// `:319` 1, MiscAccessories `:342` 9, Consumables `:375` 3, Tools `:183` 6,
/// Materials `:458` 10, MiscFallback `:435` 5. Not sequential.
pub const FILTER_ICON_K: [usize; 11] = [0, 2, 8, 4, 7, 1, 9, 3, 6, 10, 5];

/// The `i`-th filter button (`:58` `Left.Set(num * i, 0f)` with `num = 40`,
/// `:40`): 40 px pitch, and the 40x46 tab frame (`:56-57`
/// `Frame(2, 4).OffsetSize(-2, -2)` on the 84x192 `Infinite_Tabs_B_2` sheet) hung
/// off the strip's top — it overflows the 40 px-tall strip by 6 px.
pub fn filter_button_rect(strip: [f32; 4], i: usize) -> [f32; 4] {
    [strip[0] + 40.0 * i as f32, strip[1], 40.0, 46.0]
}

/// The filter's icon inside button `i`: 28x30 (`ItemFilters.GetImage`
/// `Frame(11, 1, k).OffsetSize(-2, 0)` on the 330x30 `Infinite_Icons` sheet),
/// `Left 6` and `HAlign 0` (`UICreativeItemsInfiniteFilteringOptions.cs:65-66`),
/// `VAlign 0.5` from the `GetImage()` object initializers
/// (`ItemFilters.cs:101-102` and every other `GetImage`) — hence 8 px below the
/// button top: `(46 - 30) / 2`.
pub fn filter_icon_rect(strip: [f32; 4], i: usize) -> [f32; 4] {
    let b = filter_button_rect(strip, i);
    [b[0] + 6.0, b[1] + (46.0 - 30.0) * 0.5, 28.0, 30.0]
}

/// `UpdateVisuals` (`UICreativeItemsInfiniteFilteringOptions.cs:107-109`):
/// `SetFrame(2, 4, flag.ToInt(), flag.ToInt() * 2 + isMouseHovering.ToInt(), -2, -2)`
/// — the frame column is the active flag, the row is `active*2 + hover`.
pub fn filter_frame_col_row(active: bool, hover: bool) -> (usize, usize) {
    let flag = active as usize;
    (flag, flag * 2 + hover as usize)
}

/// The `Infinite_Tabs_B_2` source rect for frame `(col, row)`:
/// `SetFrame(2, 4, ...)` cells are 42x48 on the 84x192 sheet (`:28-30`
/// `barFramesX = 2`, `barFramesY = 4`), and `OffsetSize(-2, -2)` (`:107-109`,
/// `UIImageFramed.cs:40-43`) trims them to 40x46.
pub fn filter_button_src(col: usize, row: usize) -> [f32; 4] {
    [42.0 * col as f32, 48.0 * row as f32, 40.0, 46.0]
}

/// The `Infinite_Icons` source rect for icon `k`: `Frame(11, 1, k)` cells are
/// 30x30 on the 330x30 sheet, and `OffsetSize(-2, 0)` trims them to 28x30
/// (`ItemFilters.cs:98` and every other `GetImage`).
pub fn filter_icon_src(k: usize) -> [f32; 4] {
    [30.0 * k as f32, 0.0, 28.0, 30.0]
}

/// The `Name:` placeholder's draw position (`UITextPanel.TextDrawPosition`,
/// `UITextPanel.cs:92-109`). The inner `UITextBox` fills the 24 px box
/// (`UIWrappedSearchBar.cs:129-135`) but `SetText` pins
/// `MinHeight = 16*0.8 + 12 + 12 = 36.8` (`UITextPanel.cs:132-134`), which clamps
/// the 24 px height up to 36.8; `VAlign 0.5` (`UIWrappedSearchBar.cs:132`) centres
/// that in the box, the
/// box's own padding puts the text 12 px in (`UIPanel.cs:32` — the box
/// `SetPadding(0)`s itself, `UIWrappedSearchBar.cs:125`, but the `UITextBox` keeps
/// the `UIPanel` default), and the draw shifts `Y -= 2*0.8` (`UITextPanel.cs:105`):
/// `y = box.y + (24 - 36.8)/2 + 12 - 1.6 = box.y + 4.0`, `x = box.x + 12`.
pub fn search_text_pos(l: &Layout) -> (f32, f32) {
    (l.search_box[0] + 12.0, l.search_box[1] + 4.0)
}

/// Pushes one sprite cut out of `sheet` by `src` (in the sheet's own pixels) at
/// the destination `dst` (`[x, y, w, h]`). Draws nothing for a missing sheet, so
/// `Lookups::default()` renders a blank frame (the `panel.rs` pattern).
fn push_sheet_rect(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    sheet: Option<&SheetRect>,
    dst: [f32; 4],
    src: [f32; 4],
    color: [f32; 4],
) {
    let Some(sheet) = sheet else {
        return;
    };
    let (aw, ah) = (lookups.atlas_size.0 as f32, lookups.atlas_size.1 as f32);
    let x0 = sheet.x as f32 + src[0];
    let y0 = sheet.y as f32 + src[1];
    let uv = [x0 / aw, y0 / ah, (x0 + src[2]) / aw, (y0 + src[3]) / ah];
    r.push_ui_sprite([dst[0], dst[1]], [dst[2], dst[3]], uv, color);
}

/// A08-0315 — `UISearchBar.cs:97-112`: the C# builds integer `Point`/`Rectangle`
/// right edges, so the fit test is `(int)(textWidth + 24) <= (int)boxWidth`
/// (`max_width` is `boxWidth - 24`). Comparing the raw floats trims one extra
/// character in the sub-pixel band at the boundary.
fn search_text_fits(text_width: f32, max_width: f32) -> bool {
    (text_width + 24.0) as i32 <= (max_width + 24.0) as i32
}

/// `UISearchBar.TrimDisplayIfOverElementDimensions(0)` (`UISearchBar.cs:83`,
/// body `:91-114`): drop the last character until the measured text fits the
/// text field's right edge. The C# compares against `_text.MinWidth`, which
/// includes the panel's 12 px padding on BOTH sides (`UITextPanel.cs:132-134`,
/// `UIPanel.cs:10,32`), so the effective bound is `box.width - 24`. The port's
/// text origin is 12 px into the box (`UITextPanel.cs:92-134`).
///
/// c2464 — the C# trim loop also writes `actualContents = _text.Text`
/// (`UISearchBar.cs:111`), so overflowing characters leave the edited buffer,
/// while `OnContentsChanged(contents)` (`:86`) keeps the untrimmed argument as
/// the filter query; the crafting draw site writes the visible prefix back
/// with [`commit_trimmed_search`]. This helper stays pure (the Journey
/// duplication / bestiary / debug callers own their own stores — W6-UI-CRAFT).
pub(crate) fn trim_search_display(
    text: &str,
    max_width: f32,
    r: &SpriteRenderer,
    lookups: &assets::Lookups,
    scale: f32,
) -> String {
    let mut shown = text.to_string();
    while !shown.is_empty()
        && !search_text_fits(hud_text_width(r, lookups, &shown, scale), max_width)
    {
        // `Utils.TrimLastCharacter` (`UISearchBar.cs:105`).
        shown.pop();
    }
    shown
}

/// c2464 — `UISearchBar.TrimDisplayIfOverElementDimensions` writes the
/// surviving prefix back into `actualContents` inside the trim loop
/// (`UISearchBar.cs:111` `actualContents = _text.Text;`), while
/// `SetContents` fires `OnContentsChanged(contents)` with the original
/// untrimmed argument (`:84-87`) -> `NewCraftingUI.OnSearchContentsChanged`
/// -> `_filterer.SetSearchFilter(contents)` (`:649-653`). Only the editable
/// buffer is shortened; the stored filter query keeps the untrimmed string.
/// `trimmed` is the [`trim_search_display`] result; a fitting query leaves the
/// buffer untouched. Returns the text to draw.
pub(crate) fn commit_trimmed_search(contents: &str, trimmed: &str) -> String {
    if trimmed != contents {
        set_search_actual(trimmed);
    }
    trimmed.to_string()
}

/// A whole sheet at `dst` (source rect = the full sheet).
fn push_full_sheet(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    sheet: Option<&SheetRect>,
    dst: [f32; 4],
    color: [f32; 4],
) {
    let Some(s) = sheet else {
        return;
    };
    push_sheet_rect(
        r,
        lookups,
        Some(s),
        dst,
        [0.0, 0.0, s.width as f32, s.height as f32],
        color,
    );
}

/// `UICreativeItemsInfiniteFilteringOptions` (`:36-74`): 11 buttons, 40 px each.
/// `active[i]` is `EntryFilterer.IsFilterActive(i)`; all false by default.
pub fn draw_filter_strip(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    layout: &Layout,
    mouse_pos: Vec2,
    active: [bool; 11],
) {
    let strip = layout.filter_strip;
    for (i, &flag) in active.iter().enumerate() {
        let button = filter_button_rect(strip, i);
        // The tab: `UIImageFramed` draws at its default `Color = Color.White`
        // (`UIImageFramed.cs:22`), unlit or hovered alike (`UIImageFramed.cs:45-49`'s
        // DrawSelf).
        let (col, row) = filter_frame_col_row(flag, filter_button_hovered(strip, i, mouse_pos));
        push_sheet_rect(
            r,
            lookups,
            lookups.ui_infinite_tabs_b2.as_ref(),
            button,
            filter_button_src(col, row),
            [1.0; 4],
        );
        // The icon: `colorable.Color = (flag ? Color.White : (Color.White * 0.5f))`
        // (`UICreativeItemsInfiniteFilteringOptions.cs:110-113`).
        let tint = if flag {
            [1.0; 4]
        } else {
            color::tint(color::mul([255, 255, 255, 255], 0.5))
        };
        push_sheet_rect(
            r,
            lookups,
            lookups.ui_infinite_icons.as_ref(),
            filter_icon_rect(strip, i),
            filter_icon_src(FILTER_ICON_K[i]),
            tint,
        );
    }
}

/// `UIWrappedSearchBar` (`UIWrappedSearchBar.cs:77-152`) + its inner `UIPanel`.
/// `layout` supplies `search` / `search_button` / `search_box` / `search_cancel`.
///
/// The plan assumed vanilla hides the cancel icon while the box is empty; it does
/// not: `UIImageButton` in 1.4.5.8 never hides (`_visibilityInactive = 0.4f`,
/// `UIImageButton.cs:13-15`) and draws always, `White * 0.4` at rest and `White`
/// on hover (`:51`) — which is exactly what the port does. The search bar has no
/// state in P3 (`UIWrappedSearchBar.cs:154-165` only reacts to clicks).
pub fn draw_search_bar(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    layout: &Layout,
    mouse_pos: Vec2,
    contents: &str,
) {
    // 1. The magnifier button (`:103-110`): the 22x22 `Button_Search_2` sheet
    //    (`:101`, `UIImageButton.cs:31-32`). `SetVisibility(1f, 1f)`
    //    (`UIWrappedSearchBar.cs:109`) means it draws at full White hovered or
    //    not (`UIImageButton.cs:51`); the `Button_Search_Border` hover frame is
    //    drawn *over* the base image, not instead of it
    //    (`UIImageButton.cs:52-55`).
    let button = layout.search_button;
    push_full_sheet(r, lookups, lookups.ui_search_icon.as_ref(), button, [1.0; 4]);
    if in_rect(mouse_pos, button) {
        push_full_sheet(
            r,
            lookups,
            lookups.ui_search_border.as_ref(),
            button,
            [1.0; 4],
        );
    }

    // 2. The text-field panel (`:111-125`): the default `PanelBackground` /
    //    `PanelBorder` sheets with `SetPadding(0)` (`:125`), both colours
    //    `ShiftBlueToCyanTheme(new Color(35, 40, 83))` (`:118-124`, the Red theme)
    //    = `(27, 56, 111, 255)`; background, then border (`UIPanel.cs:68-77`).
    //    `OnStartTakingInput` (`:200-203`) swaps the border to
    //    `Main.OurFavoriteColor`; `OnEndTakingInput` (`:205-212`) restores it.
    let field = color::tint(color::shift_blue_to_cyan([35, 40, 83, 255]));
    let border = if search_focused() {
        FAVORITE_COLOR_F32
    } else {
        field
    };
    let box_rect = layout.search_box;
    panel::draw_panel(r, lookups, lookups.ui_panel_bg, box_rect, field);
    panel::draw_panel(r, lookups, lookups.ui_panel_border, box_rect, border);

    // 3. `UISearchBar.SetContents` (`UISearchBar.cs:67-89`): an empty box draws
    //    the `UI.PlayerNameSlot` placeholder (`UIWrappedSearchBar.cs:81`) in
    //    `Color.Gray`; non-empty contents draw in `Color.White`. Both at scale
    //    0.8 (`:127`, `UISearchBar.cs:52`) through `DrawBorderString`'s 4-way
    //    shadow at spread 1.5 (`UITextPanel.cs:160-169`).
    let (tx, ty) = search_text_pos(layout);
    let placeholder = crate::lang::text("UI.PlayerNameSlot");
    let trim_pending = take_search_trim_pending();
    let shown = if contents.is_empty() {
        String::new()
    } else if trim_pending {
        let trimmed = trim_search_display(
            contents,
            (layout.search_box[2] - 24.0).max(0.0),
            r,
            lookups,
            0.8,
        );
        // c2464 — `actualContents = _text.Text` (`UISearchBar.cs:111`): the
        // trimmed visible prefix replaces only the edited buffer; the filter
        // query (`OnContentsChanged(contents)`, `:86`) stays untrimmed.
        commit_trimmed_search(contents, &trimmed)
    } else {
        // A08-0316 — `TrimDisplayIfOverElementDimensions(0)` runs only in
        // `SetContents` (`UISearchBar.cs:83`): C# keeps `actualContents` and
        // `_text.Text` untouched when the box narrows (filter title, resize)
        // and draws the stored text overflowing the box.
        contents.to_string()
    };
    if contents.is_empty() {
        hud_text_shadowed(
            r,
            lookups,
            tx,
            ty,
            0.8,
            color::tint([128, 128, 128, 255]),
            1.5,
            &placeholder,
        );
    } else {
        // `UISearchBar.cs:83`'s `TrimDisplayIfOverElementDimensions(0)` — a
        // ≤50-char query must not reach the box's right edge. The C# trims while
        // `box.x + textWidth + 24 > box.right` (12 px padding on both sides), so
        // the effective width is `box.width - 24`. The trim feedback
        // (`commit_trimmed_search`) already shortened the edited buffer to
        // `shown` on a fresh `SetContents`; the filter query keeps the
        // untrimmed `contents` (A08-0316: no re-trim on layout-only redraws).
        hud_text_shadowed(
            r,
            lookups,
            tx,
            ty,
            0.8,
            [1.0; 4],
            1.5,
            &shown,
        );
    }
    // `UITextBox.DrawSelf` (`UITextBox.cs:88-113`, `ShowInputTicker` set by
    // `UISearchBar.ToggleTakingText`, `UISearchBar.cs:169-188`): the blinking
    // caret at `_frameCount % 40 <= 20`, offset by the measured prefix
    // (`Font.MeasureString(Text) * TextScale`) plus `6 - 4 * scale`. On an
    // empty box the C# `base.Text` is the placeholder, so the caret sits after
    // "Name:" and takes its Gray text colour. The ticker advances only while
    // the box takes input, like the Journey duplication twin
    // (`ui/journey.rs`'s `caret_frames` arm).
    if search_focused() {
        let frame = SEARCH_CARET_FRAMES.with(|c| {
            let f = (c.get() + 1) % 40;
            c.set(f);
            f
        });
        if frame <= 20 {
            let (displayed, caret_color) = if contents.is_empty() {
                (placeholder.as_str(), color::tint([128, 128, 128, 255]))
            } else {
                (shown.as_str(), [1.0; 4])
            };
            let w = hud_text_width(r, lookups, displayed, 0.8);
            let x = tx + w + 6.0 - 4.0 * 0.8;
            hud_text_shadowed(r, lookups, x, ty, 0.8, caret_color, 1.5, "|");
        }
    }

    // 4. The cancel button (`:143-151`): the 24x24 `SearchCancel` sheet. Unlike the
    //    magnifier it never calls `SetVisibility`, so it draws at the
    //    `_visibilityInactive = 0.4f` dim until hovered (`UIImageButton.cs:13-15`,
    //    `:51`). Drawn always — see the deviation note above.
    let cancel = layout.search_cancel;
    let cancel_tint = if in_rect(mouse_pos, cancel) {
        [1.0; 4]
    } else {
        color::tint(color::mul([255, 255, 255, 255], 0.4))
    };
    push_full_sheet(
        r,
        lookups,
        lookups.ui_search_cancel.as_ref(),
        cancel,
        cancel_tint,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: f32 = 50.0;

    #[test]
    fn layout_matches_the_source_table_at_1600x900() {
        let l = layout(Vec2::new(1600.0, 900.0), W, false);
        // `NewCraftingUI.cs:300-306`: H = 900 - 350.
        assert_eq!(l.state, [20.0, 312.0, 490.0, 550.0]);
        // `:319-325`: Top 38, H = 550 - 38.
        assert_eq!(l.panel, [20.0, 350.0, 490.0, 512.0]);
        // `UIPanel.cs:32` + `NewCraftingUI.cs:324`: 490 - 12 - 8 = 470.
        assert_eq!(l.inner, [32.0, 362.0, 470.0, 488.0]);
        // `:331-337` + `UIText.cs:138`.
        assert_eq!(l.title, [31.0, 358.0]);
        // `:338-342` + `:424`: x = 42 + 50, w = 470 - 50 - 10.
        assert_eq!(l.search, [92.0, 358.0, 410.0, 24.0]);
        // `UIWrappedSearchBar.cs:102-105`.
        assert_eq!(l.search_button, [92.0, 359.0, 22.0, 22.0]);
        // `:110-116`: w = 410 - 25, x = 92 + 410 - 385.
        assert_eq!(l.search_box, [117.0, 358.0, 385.0, 24.0]);
        // `:142-147`: a child of the box, so x is fixed regardless of the title.
        assert_eq!(l.search_cancel, [476.0, 358.0, 24.0, 24.0]);
        // `:387-390` + `UICreativeItemsInfiniteFilteringOptions.cs:40-44`.
        assert_eq!(l.filter_strip, [45.0, 316.0, 440.0, 40.0]);
        // `:352-357` + `:407-415`: H = 488 - 77, VAlign 1.
        assert_eq!(l.grid, [32.0, 439.0, 470.0, 411.0]);
        // `:359-363` + `UIHorizontalSeparator.cs:28`.
        assert_eq!(l.separator, [36.0, 439.0, 462.0, 4.0]);
        // `:367-373`.
        assert_eq!(l.list, [32.0, 446.0, 450.0, 404.0]);
        // `:375-383` + `UIScrollbar.cs:59`.
        assert_eq!(l.scrollbar, [482.0, 454.0, 20.0, 392.0]);
        // `:438`.
        assert_eq!(l.detail, [44.0, 385.0]);
        // `:484-495`.
        assert_eq!(l.grid_toggle, [42.0, 285.0]);
        assert_eq!(l.nearby_toggle, [82.0, 285.0]);
    }

    /// a10-s08-2 — `UpdateCraftAreaSize` (`NewCraftingUI.cs:407-417`):
    /// `int num = (Main.InGuideCraftMenu ? 130 : 77)`; the grid container is
    /// bottom-anchored (`:352-357`), so guide mode lifts its top by 53 px.
    #[test]
    fn the_guide_layout_shortens_the_grid_by_130() {
        let plain = layout(Vec2::new(1600.0, 900.0), W, false);
        let guide = layout_with_guide(Vec2::new(1600.0, 900.0), W, false, true);
        assert_eq!(plain.grid, [32.0, 439.0, 470.0, 411.0]);
        // H = 488 - 130 = 358, top = bottom - H.
        assert_eq!(guide.grid, [32.0, 492.0, 470.0, 358.0]);
        // The separator and list follow the shifted grid top (VAlign 1).
        assert_eq!(guide.separator, [36.0, 492.0, 462.0, 4.0]);
        assert_eq!(guide.list, [32.0, 499.0, 450.0, 351.0]);
        assert_eq!(plain.grid[3] - guide.grid[3], 53.0);
    }

    #[test]
    fn layout_tracks_the_screen_height_through_the_fills() {
        // The `-350` / `-38` / `-77` / `-7` / `-19` fills all read the parent
        // height, so a taller screen grows the panel downward from y = 350.
        let l = layout(Vec2::new(1600.0, 1080.0), W, false);
        assert_eq!(l.state, [20.0, 312.0, 490.0, 730.0]);
        assert_eq!(l.panel, [20.0, 350.0, 490.0, 692.0]);
        assert_eq!(l.inner, [32.0, 362.0, 470.0, 668.0]);
        // The title and search row hang off the panel's top: unchanged.
        assert_eq!(l.title, [31.0, 358.0]);
        assert_eq!(l.search, [92.0, 358.0, 410.0, 24.0]);
        assert_eq!(l.search_cancel, [476.0, 358.0, 24.0, 24.0]);
        // The VAlign-1 bottom of the panel moves: grid H = 668 - 77.
        assert_eq!(l.grid, [32.0, 439.0, 470.0, 591.0]);
        assert_eq!(l.separator, [36.0, 439.0, 462.0, 4.0]);
        assert_eq!(l.list, [32.0, 446.0, 450.0, 584.0]);
        assert_eq!(l.scrollbar, [482.0, 454.0, 20.0, 572.0]);
        // The detail origin and the toggles are absolute: unchanged.
        assert_eq!(l.detail, [44.0, 385.0]);
        assert_eq!(l.grid_toggle, [42.0, 285.0]);
        // The filter strip hangs off `totalContainer`'s top: unchanged.
        assert_eq!(l.filter_strip, [45.0, 316.0, 440.0, 40.0]);
    }

    #[test]
    fn difficulty_3_shifts_both_toggles_right_by_40() {
        // `NewCraftingUI.cs:486-491`: `num2 += 40` before the grid toggle and again
        // before the nearby toggle.
        let l = layout(Vec2::new(1600.0, 900.0), W, true);
        assert_eq!(l.grid_toggle, [82.0, 285.0]);
        assert_eq!(l.nearby_toggle, [122.0, 285.0]);
    }

    #[test]
    fn search_geometry_shrinks_with_the_measured_title() {
        // A different title width shifts the right-aligned bar and the box, but the
        // cancel button (a child of the box, right-aligned) stays put.
        let w = 80.0;
        let l = layout(Vec2::new(1600.0, 900.0), w, false);
        assert_eq!(l.search, [42.0 + w, 358.0, 470.0 - w - 10.0, 24.0]);
        assert_eq!(l.search_button, [42.0 + w, 359.0, 22.0, 22.0]);
        assert_eq!(l.search_box, [67.0 + w, 358.0, 435.0 - w, 24.0]);
        assert_eq!(l.search_cancel, [476.0, 358.0, 24.0, 24.0]);
    }

    #[test]
    fn indicator_bars_stack_the_fade_then_the_solid_bar() {
        // `Utils.cs:2897-2908` at the default toggle (42, 285): k = 16..=1 puts
        // `32 x 2` bars from y = 285 down to y = 300, then the `32 x 4` solid bar.
        let bars = indicator_bars(42.0, 285.0);
        assert_eq!(bars.len(), 17);
        // k = 16 (first drawn): multiplier 0.
        let (rect, col) = bars[0];
        assert_eq!(rect, [26.0, 285.0, 32.0, 2.0]);
        assert_eq!(col, color::tint(color::mul(FAVORITE_COLOR, 0.0)));
        assert_eq!(col, [0.0, 0.0, 0.0, 0.0]);
        // k = 8 (mid): m = (1 - 8/16) * 0.6 = 0.3, truncated per channel.
        let (rect, col) = bars[8];
        assert_eq!(rect, [26.0, 293.0, 32.0, 2.0]);
        assert_eq!(col, [76.0 / 255.0, 69.0 / 255.0, 20.0 / 255.0, 76.0 / 255.0]);
        // k = 1 (last fade): m = (15/16) * 0.6 = 0.5625.
        let (rect, col) = bars[15];
        assert_eq!(rect, [26.0, 300.0, 32.0, 2.0]);
        assert_eq!(
            col,
            [
                143.0 / 255.0,
                129.0 / 255.0,
                38.0 / 255.0,
                143.0 / 255.0
            ]
        );
        // The solid bar in `OurFavoriteColor`.
        let (rect, col) = bars[16];
        assert_eq!(rect, [26.0, 301.0, 32.0, 4.0]);
        assert_eq!(col, color::tint([255, 231, 69, 255]));
    }

    #[test]
    fn toggle_hover_is_a_strict_15px_square() {
        let c = Vec2::new(42.0, 285.0);
        assert!(toggle_hover(c, 42.0, 285.0));
        assert!(toggle_hover(Vec2::new(56.9, 285.0), 42.0, 285.0));
        assert!(toggle_hover(Vec2::new(28.0, 299.5), 42.0, 285.0));
        // Exactly 15 px away is outside (`CraftingUI.cs:274` uses strict `<`).
        assert!(!toggle_hover(Vec2::new(57.0, 285.0), 42.0, 285.0));
        assert!(!toggle_hover(Vec2::new(27.0, 285.0), 42.0, 285.0));
        assert!(!toggle_hover(Vec2::new(42.0, 300.0), 42.0, 285.0));
        assert!(!toggle_hover(Vec2::new(42.0, 270.0), 42.0, 285.0));
    }

    /// W4-f23 closeout item 4 — the nearby-chests toggle's frame pick
    /// (`CraftingUI.cs:340`): `num = 2 - CraftFromNearbyChests.ToInt() * 2 +
    /// hover`. ON draws the open chest (0/1), OFF the closed chest (2/3);
    /// the old `num = hover` stand-in drew the open chest even when the
    /// setting was off.
    #[test]
    fn the_nearby_toggle_frame_reads_the_live_setting() {
        let frame = |on: bool, hover: bool| 2 - (on as usize) * 2 + hover as usize;
        assert_eq!(frame(true, false), 0, "ON, idle: ChestCraft_0 (open)");
        assert_eq!(frame(true, true), 1, "ON, hovered: ChestCraft_1");
        assert_eq!(frame(false, false), 2, "OFF, idle: ChestCraft_2 (closed)");
        assert_eq!(frame(false, true), 3, "OFF, hovered: ChestCraft_3");
    }

    /// `Main.DoStatefulTickSound(ref bool, bool)` (`Main.cs:3449-3458`): the
    /// latch follows the state; only the enter edge (`false → true`) plays
    /// the cue. Held-hover and leave are silent; a re-enter plays again.
    #[test]
    fn the_stateful_tick_sound_fires_only_on_the_enter_edge() {
        let mut flag = false;
        assert!(stateful_tick_sound(&mut flag, true), "enter: cue");
        assert!(flag);
        assert!(!stateful_tick_sound(&mut flag, true), "held: silent");
        assert!(!stateful_tick_sound(&mut flag, false), "leave: silent");
        assert!(!flag);
        assert!(stateful_tick_sound(&mut flag, true), "re-enter: cue");
    }

    // ---- Task 3: the filter strip and the search bar ----

    #[test]
    fn filter_buttons_and_icons_match_the_source_table() {
        let l = layout(Vec2::new(1600.0, 900.0), W, false);
        assert_eq!(l.filter_strip, [45.0, 316.0, 440.0, 40.0]);
        for i in 0..11usize {
            // `UICreativeItemsInfiniteFilteringOptions.cs:57` + `:55-56`.
            assert_eq!(
                filter_button_rect(l.filter_strip, i),
                [45.0 + 40.0 * i as f32, 316.0, 40.0, 46.0]
            );
            // `:65-66` + the `ItemFilters.GetImage()` `VAlign = 0.5f`.
            assert_eq!(
                filter_icon_rect(l.filter_strip, i),
                [45.0 + 40.0 * i as f32 + 6.0, 316.0 + 8.0, 28.0, 30.0]
            );
        }
        // The last button ends at x = 485, inside the 490-wide panel.
        assert_eq!(filter_button_rect(l.filter_strip, 10), [445.0, 316.0, 40.0, 46.0]);
        assert_eq!(filter_icon_rect(l.filter_strip, 10), [451.0, 324.0, 28.0, 30.0]);
    }

    #[test]
    fn filter_icons_use_the_non_sequential_frame_table() {
        // `ItemFilters.GetImage`: Weapon `:206` `Frame(11)`, Armor `:241` 2,
        // Vanity `:264` 8, BuildingBlock `:98` 4, Furniture `:126` 7, Accessories
        // `:319` 1, MiscAccessories `:342` 9, Consumables `:375` 3, Tools `:183` 6,
        // Materials `:458` 10, MiscFallback `:435` 5.
        assert_eq!(FILTER_ICON_K, [0, 2, 8, 4, 7, 1, 9, 3, 6, 10, 5]);
        // Every filter maps to a distinct cell of the 11-frame sheet.
        let mut seen = [false; 11];
        for &k in FILTER_ICON_K.iter() {
            assert!(!seen[k]);
            seen[k] = true;
        }
        for k in 0..11usize {
            // `Frame(11, 1, k).OffsetSize(-2, 0)` on the 330x30 sheet.
            assert_eq!(filter_icon_src(k), [30.0 * k as f32, 0.0, 28.0, 30.0]);
        }
    }

    #[test]
    fn filter_frames_cover_all_active_hover_combinations() {
        // `:106` `SetFrame(2, 4, flag, flag * 2 + hover, -2, -2)`.
        assert_eq!(filter_frame_col_row(false, false), (0, 0));
        assert_eq!(filter_frame_col_row(false, true), (0, 1));
        assert_eq!(filter_frame_col_row(true, false), (1, 2));
        assert_eq!(filter_frame_col_row(true, true), (1, 3));
        // `Frame(2, 4)` cells on the 84x192 sheet are 42x48 (`:28-30`), trimmed to
        // 40x46 by `OffsetSize(-2, -2)` (`:55-56`).
        assert_eq!(filter_button_src(0, 0), [0.0, 0.0, 40.0, 46.0]);
        assert_eq!(filter_button_src(0, 1), [0.0, 48.0, 40.0, 46.0]);
        assert_eq!(filter_button_src(1, 2), [42.0, 96.0, 40.0, 46.0]);
        assert_eq!(filter_button_src(1, 3), [42.0, 144.0, 40.0, 46.0]);
    }

    #[test]
    fn recipe_cells_share_a_row_y_on_a_constant_44px_pitch() {
        // `UIDynamicItemCollection.cs:75-79`: integer `num / _itemsPerLine`
        // gives every recipe in a row the same Y; `:21-23` the pitch is 44;
        // `:162` `_itemsPerLine = Width / 44` — the grid fills the UIList's
        // inner list (450 wide at 1600x900), so 450 / 44 = 10 columns.
        // `GetGridParameters` (`:85-86`): startX = Center.X - 44*cols/2 =
        // (32 + 225) - 220 = 37, startY = the list's Top = 446.
        let l = layout(Vec2::new(1600.0, 900.0), W, false);
        let cols = 10usize; // 450 / 44, integer division (C# `:162`)
        let n = 25usize; // two full rows plus a partial third
        for i in 0..n {
            let cell = recipe_cell(&l, i, 0.0);
            let row = i / cols;
            let col = i % cols;
            // Y is a pure function of the row index: top + row * 44.
            assert_eq!(cell[1], 446.0 + row as f32 * 44.0, "recipe {i}");
            // X wraps left-to-right on the same pitch from the centred start.
            assert_eq!(cell[0], 37.0 + col as f32 * 44.0, "recipe {i}");
            // The hitbox is the full 44x44 cell (`:78`), not a 40x40 inset.
            assert_eq!([cell[2], cell[3]], [44.0, 44.0]);
            assert_eq!(cell[1] - 446.0, row as f32 * 44.0);
        }
        // Every recipe of the first row shares one Y, the second row the
        // next pitch — no per-iteration accumulation (the old float
        // `i as f32 / cols` drifted each icon by 44/cols = 4.4 px).
        for i in 0..cols {
            assert_eq!(recipe_cell(&l, i, 0.0)[1], 446.0);
        }
        for i in cols..2 * cols {
            assert_eq!(recipe_cell(&l, i, 0.0)[1], 490.0);
        }
        assert_eq!(recipe_cell(&l, 2 * cols, 0.0)[1], 534.0);
        // The centred rows leave a 5 px margin each side: 37 + 10*44 = 477,
        // and the list spans [32, 482] (`:85`'s integer-halved centre).
        assert_eq!(recipe_cell(&l, 9, 0.0)[0] + 44.0, 477.0);
    }

    #[test]
    fn recipe_hit_test_matches_the_drawn_cells() {
        // The click path maps through the same `recipe_cell` rects the draw
        // pass uses: the centre of cell i selects recipe i, for cells beyond
        // the first row too.
        let screen = Vec2::new(1600.0, 900.0);
        let lookups = assets::Lookups::default();
        let l = layout(screen, title_width(&lookups, None), false);
        let available: Vec<usize> = (0..25).collect();
        for (i, &recipe) in available.iter().enumerate() {
            let [x, y, _, _] = recipe_cell(&l, i, 0.0);
            let centre = Vec2::new(x + 22.0, y + 22.0);
            assert_eq!(
                hit_test(screen, &lookups, centre, &available, 0.0, None),
                Some(recipe),
                "cell {i}"
            );
        }
        // The 44x44 hitboxes tile the row with no gap (`:78` pitch == size):
        // one px left of the centred start hits nothing, and the boundary
        // between cells 0 and 1 belongs to cell 1 (exclusive left of it).
        let [x, y, _, _] = recipe_cell(&l, 0, 0.0);
        assert_eq!(
            hit_test(screen, &lookups, Vec2::new(x - 1.0, y + 20.0), &available, 0.0, None),
            None
        );
        assert_eq!(
            hit_test(screen, &lookups, Vec2::new(x + 44.0, y + 20.0), &available, 0.0, None),
            Some(available[1])
        );
    }

    /// W4-f23 wiring: `hit_test` rides the base walk's hover gate
    /// (`crafting_grid::slot_hovering`, `UIDynamicItemCollection.cs:52`) —
    /// int-truncated mouse, EXCLUSIVE right/bottom edges (the old inclusive
    /// `<=` test accepted the exact edge pixel).
    #[test]
    fn grid_hover_uses_the_base_walks_exclusive_edges() {
        let screen = Vec2::new(1600.0, 900.0);
        let lookups = assets::Lookups::default();
        let l = layout(screen, title_width(&lookups, None), false);
        let available: Vec<usize> = (0..25).collect();
        let [x, y, _, _] = recipe_cell(&l, 0, 0.0);
        // Just inside the right/bottom edges: still cell 0 (truncation).
        assert_eq!(
            hit_test(screen, &lookups, Vec2::new(x + 43.9, y + 43.9), &available, 0.0, None),
            Some(available[0])
        );
        // Exactly ON the right edge (x+44): outside cell 0 — the next cell
        // starts there, so the point lands on cell 1 (`Rectangle.Contains`).
        assert_eq!(
            hit_test(screen, &lookups, Vec2::new(x + 44.0, y + 20.0), &available, 0.0, None),
            Some(available[1])
        );
        // Exactly ON the bottom edge (y+44): the row below starts there.
        assert_eq!(
            hit_test(screen, &lookups, Vec2::new(x + 20.0, y + 44.0), &available, 0.0, None),
            Some(available[10])
        );
        // Below the last shown row: nothing (the shown list ends at row 2).
        assert_eq!(
            hit_test(screen, &lookups, Vec2::new(x + 20.0, y + 3.0 * 44.0), &available, 0.0, None),
            None
        );
    }

    /// W4-f23 wiring: the grid loop's per-cell machine
    /// (`NewCraftingUI.cs:55-75` via `crafting_grid::draw_slot`): a shown
    /// entry is available (`availableIndex` = its RAW `availableRecipe`
    /// position `>= 0`, `:610`) so the tint is White; the selection overlay
    /// marks ONLY the focused raw index (`OnActivate` `:904`'s
    /// `availableRecipe[focusRecipe]`), and the gamepad arm stays off
    /// (mouse-only port).
    #[test]
    fn the_grid_machine_marks_only_the_focused_recipe() {
        use super::super::crafting_grid::{RecipeEntry, available_position, draw_slot, slot_tint};
        // Raw availableRecipe = [7, 3, 12]; a filter shows only [7, 12].
        let raw = [7usize, 3, 12];
        let shown = [7usize, 12];
        // focus_recipe = 1 → availableRecipe[1] = 3 — filtered OUT of the
        // grid, so no shown cell carries the overlay (`:66` compares the
        // entry's raw recipe index against _selectedRecipeIndex).
        let selected = Some(raw[1]);
        for (i, &idx) in shown.iter().enumerate() {
            let mut e = RecipeEntry::new(idx);
            e.available_index = available_position(&raw, idx);
            e.grid_index = i as i32;
            assert!(e.available());
            assert_eq!(e.available_index, if idx == 7 { 0 } else { 2 });
            assert_eq!(slot_tint(&e), [1.0; 4], "shown entries draw White");
            let d = draw_slot(&e, selected, false, 0, false);
            assert!(!d.grid_selection_highlight, "recipe {idx} not selected");
            assert!(!d.gamepad_selected_highlight, "mouse-only");
            assert!(!d.hovered);
        }
        // With no filter shown == raw and the focused cell marks itself.
        let e = RecipeEntry::new(3);
        assert!(draw_slot(&e, Some(3), false, 0, false).grid_selection_highlight);
        // No focus (focusRecipe out of range → null, `:904`/`:614`): no overlay.
        assert!(!draw_slot(&e, None, false, 0, false).grid_selection_highlight);
    }

    /// W4-f23 doc-sweep: the grid's scroll geometry — `UpdateSize`
    /// (`UIDynamicItemCollection.cs:165-170`), `GetGridParameters`' culling
    /// window (`:85-102`) and the `UIList.cs:181` lift.
    #[test]
    fn grid_content_height_and_culling_match_the_source() {
        let l = layout(Vec2::new(1600.0, 900.0), W, false);
        // 450 / 44 = 10 columns; the list is 404 tall at 1600x900.
        assert_eq!(grid_cols(&l), 10);
        // 25 recipes = 3 rows = 132 < 404: the fill height wins, no scroll.
        assert_eq!(grid_content_height(&l, 25), l.list[3]);
        assert_eq!(clamp_scroll(50.0, &l, 25), 0.0);
        // 110 recipes = 11 rows = 484 > 404: MinHeight is the content.
        assert_eq!(grid_content_height(&l, 110), 484.0);
        assert_eq!(clamp_scroll(999.0, &l, 110), 80.0);
        // Unscrolled: start 0, end = min(110, ceil(404/44)*10 + 0 + 10) = 110
        // (`UIDynamicItemCollection.cs:94-101`: start at :94-96, the +cols
        // slack at :97-101 keeps the whole list).
        assert_eq!(grid_cull_range(&l, 110, 0.0), (0, 110));
        // Fully scrolled (80): num = (min(446, 366) - 446)/44 = -1 (C# int
        // division toward zero) → start 10, startY 410; end = min(110,
        // 100 + 10 + 10) = 110.
        assert_eq!(grid_cull_range(&l, 110, 80.0), (10, 110));
        // The first visible cell of row 1 sits at the lifted top + 44:
        // (446 - 80) trunc 366, -(-1)*44 → 410, row (10-10)/10 = 0 → 410.
        assert_eq!(recipe_cell(&l, 10, 80.0)[1], 410.0);
        // Row 0's cells keep their hitboxes ABOVE the list (num negative,
        // toward-zero division) — drawn clipped, not hoverable.
        assert_eq!(recipe_cell(&l, 0, 80.0)[1], 366.0);
    }

    /// W4-f23 doc-sweep: `UIList.ScrollWheel` (`:107-114`) — one notch is
    /// 120 raw units (`char_select::WHEEL_STEP`), wheel-up walks the view
    /// back, `SetView` clamps both rails.
    #[test]
    fn the_wheel_scrolls_120px_per_notch_and_clamps() {
        let l = layout(Vec2::new(1600.0, 900.0), W, false);
        // 110 recipes → 80 px of travel.
        assert_eq!(scroll_wheel(0.0, -1, &l, 110), 80.0, "down clamps at 80");
        assert_eq!(scroll_wheel(80.0, 1, &l, 110), 0.0, "up clamps at 0");
        // A short list never scrolls (the clamp range is empty).
        assert_eq!(scroll_wheel(0.0, -5, &l, 25), 0.0);
        // The wheel target is the list rect ONLY: the scrollbar is a sibling of
        // the `UIList` and its inherited `UIElement.ScrollWheel` bubbles up the
        // grid-container/panel chain, never into the list (K2-6).
        assert!(wheel_target(&l, 110, Vec2::new(200.0, 500.0)));
        assert!(
            !wheel_target(&l, 110, Vec2::new(490.0, 500.0)),
            "a wheel over the bar does not scroll the grid"
        );
        assert!(!wheel_target(&l, 25, Vec2::new(490.0, 500.0)), "detached bar");
        assert!(!wheel_target(&l, 110, Vec2::new(600.0, 500.0)), "outside");
    }

    /// W4-f23 doc-sweep: the scrolled hit-test — a cell lifted above the
    /// list's top is not hoverable (`base.IsMouseHovering` needs the
    /// pointer inside the `UIList`), and the culling window bounds the walk.
    #[test]
    fn scrolled_hit_test_stays_inside_the_list() {
        let screen = Vec2::new(1600.0, 900.0);
        let lookups = assets::Lookups::default();
        let l = layout(screen, title_width(&lookups, None), false);
        let available: Vec<usize> = (0..110).collect();
        // Row 0's cell 0 at scroll 80 draws at y 366 — above the list top
        // 446. Its centre (388) is outside the list: no hit.
        let c0 = recipe_cell(&l, 0, 80.0);
        assert_eq!(
            hit_test(screen, &lookups, Vec2::new(c0[0] + 22.0, c0[1] + 22.0), &available, 80.0, None),
            None
        );
        // Cell 10 (row 1) straddles the list top at scroll 80: it draws at
        // y 410..454, only the 446..454 sliver is inside the list. A click
        // in that sliver hits (`IsMouseHovering` needs the pointer in the
        // list; the hitbox itself spans the full 44).
        let c10 = recipe_cell(&l, 10, 80.0);
        assert_eq!(c10[1], 410.0);
        assert_eq!(
            hit_test(screen, &lookups, Vec2::new(c10[0] + 22.0, 450.0), &available, 80.0, None),
            Some(10)
        );
        // The cell's centre (432) is above the list top: not hoverable.
        assert_eq!(
            hit_test(screen, &lookups, Vec2::new(c10[0] + 22.0, c10[1] + 22.0), &available, 80.0, None),
            None
        );
        // The last row's cells still hit inside the list.
        let c109 = recipe_cell(&l, 109, 80.0);
        assert_eq!(
            hit_test(screen, &lookups, Vec2::new(c109[0] + 22.0, c109[1] + 22.0), &available, 80.0, None),
            Some(109)
        );
    }

    /// W4-f23 doc-sweep: `UIScrollbar.LeftMouseDown` (`:127-145`) — the
    /// handle grab latches the offset, the track press centres the handle.
    #[test]
    fn the_bar_press_grabs_the_handle_or_jumps_the_track() {
        let l = layout(Vec2::new(1600.0, 900.0), W, false);
        // Detached (25 recipes): `AutoHide` gates only the draw
        // (`UIScrollbar.cs:105`); `LeftMouseDown` has no `CanScroll` guard and
        // `GetHandleRectangle` (`:85-94`) spans the whole bar (view == max), so
        // the press still latches the drag offset (no visible movement).
        let detached = panel::scrollbar_handle_at(
            l.scrollbar,
            l.list[3],
            grid_content_height(&l, 25),
            0.0,
        );
        assert_eq!(
            scrollbar_press(&l, 25, 0.0, Vec2::new(490.0, 500.0)),
            Some((0.0, Some(500.0 - detached[1])))
        );
        // Attached (110 recipes): the handle at pos 0 spans the bar's top.
        let handle = panel::scrollbar_handle_at(l.scrollbar, l.list[3], 484.0, 0.0);
        let grab = Vec2::new(handle[0] + 10.0, handle[1] + 5.0);
        assert_eq!(
            scrollbar_press(&l, 110, 0.0, grab),
            Some((0.0, Some(5.0))),
            "the grab keeps mouse.Y - handle.Y"
        );
        // A track press below the handle jumps the view (no latch).
        let track = Vec2::new(handle[0] + 10.0, l.scrollbar[1] + l.scrollbar[3] - 10.0);
        let jumped = scrollbar_press(&l, 110, 0.0, track).expect("the track takes it");
        assert_eq!(jumped.1, None);
        assert!(jumped.0 > 0.0 && jumped.0 <= 80.0);
        // The drag frame follows the pointer with the latched offset:
        // the same pointer that jumped the track drags to the same value
        // when the latch is the track jump's centring offset.
        let dragged = scrollbar_drag(&l, 110, (handle[3] as i32 >> 1) as f32, track.y);
        assert_eq!(dragged, jumped.0);
    }

    #[test]
    fn the_recipe_list_clip_rect_bounds_the_grid_content() {
        // `UIList.OverflowHidden = true` (`UIList.cs:61`) + `GetClippingRectangle`
        // reading `_innerDimensions` (`UIElement.cs:256-258`): the crafting list
        // sets no padding (`NewCraftingUI.cs:367-373`), so the scissor is the
        // list rect itself. At 1600x900 the 404 px view holds 9 whole 44 px
        // rows; row 9 (cell y 842..882) straddles the 850 bottom edge and is
        // cut mid-cell — the C# device scissor behaviour, pinned here (W4-d67).
        let l = layout(Vec2::new(1600.0, 900.0), W, false);
        let view = l.list;
        assert_eq!(view, [32.0, 446.0, 450.0, 404.0]);
        let view_bottom = view[1] + view[3];
        assert_eq!(view_bottom, 850.0);
        // Row 0 starts exactly at the list top — below the separator, which
        // owns the container's top 7 px (439..446).
        assert_eq!(recipe_cell(&l, 0, 0.0)[1], view[1]);
        assert!(recipe_cell(&l, 0, 0.0)[1] > l.separator[1] + l.separator[3]);
        // The first cell past the bottom edge: row 9 straddles (starts 842,
        // ends 882 > 850), row 10 is fully hidden.
        let straddler = recipe_cell(&l, 9 * 10, 0.0);
        assert!(straddler[1] < view_bottom && straddler[1] + 40.0 > view_bottom);
        assert!(recipe_cell(&l, 10 * 10, 0.0)[1] >= view_bottom);
    }

    #[test]
    fn clipped_recipe_cells_are_unreachable() {
        // The clipped-ancestor rule (`UIElement.cs:327-341`): a cell whose
        // centre is below the list bottom is clipped away, so `hit_test`
        // must not select it even though the point is inside its own rect.
        let screen = Vec2::new(1600.0, 900.0);
        let lookups = assets::Lookups::default();
        let l = layout(screen, title_width(&lookups, None), false);
        let available: Vec<usize> = (0..110).collect();
        // Row 9's centre y = 842 + 20 = 862 > 850 (the list bottom).
        let clipped = recipe_cell(&l, 9 * 10, 0.0);
        assert_eq!(
            hit_test(screen, &lookups, Vec2::new(clipped[0] + 20.0, clipped[1] + 20.0), &available, 0.0, None),
            None,
            "the point is inside cell 90 but outside the OverflowHidden list"
        );
        // Row 8's centre y = 798 + 20 = 818 < 850: still reachable.
        let visible = recipe_cell(&l, 8 * 10, 0.0);
        assert_eq!(
            hit_test(screen, &lookups, Vec2::new(visible[0] + 20.0, visible[1] + 20.0), &available, 0.0, None),
            Some(80)
        );
        // Outside the list horizontally: also unreachable.
        assert_eq!(
            hit_test(screen, &lookups, Vec2::new(l.list[0] + l.list[2] + 2.0, 500.0), &available, 0.0, None),
            None
        );
    }

    #[test]
    fn search_bar_geometry_and_text_pos_match_the_source() {
        let l = layout(Vec2::new(1600.0, 900.0), W, false);
        // Already covered by `layout_matches_the_source_table_at_1600x900`; repeated
        // here so the Task 3 oracle is self-contained.
        assert_eq!(l.search, [92.0, 358.0, 410.0, 24.0]);
        assert_eq!(l.search_button, [92.0, 359.0, 22.0, 22.0]);
        assert_eq!(l.search_box, [117.0, 358.0, 385.0, 24.0]);
        assert_eq!(l.search_cancel, [476.0, 358.0, 24.0, 24.0]);
        // `UITextPanel.cs:105` + `:132-134`:
        // y = box.y + (24 - 36.8)/2 + 12 - 1.6 = box.y + 4.0.
        assert_eq!(
            search_text_pos(&l),
            (l.search_box[0] + 12.0, l.search_box[1] + 4.0)
        );
        assert_eq!(search_text_pos(&l), (129.0, 362.0));
    }

    /// Task 9/10 localization: the panel title and the search placeholder go
    /// through the `LanguageManager` (`Lang.inter[25]`, `UI.PlayerNameSlot`)
    /// instead of the hardcoded English words. `NewCraftingUI.cs:419` reads
    /// `Lang.inter[25]`; `UIWrappedSearchBar.cs:80` defaults to
    /// `Language.GetText("UI.PlayerNameSlot")`.
    #[test]
    fn the_title_and_search_placeholder_follow_the_active_culture() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::Russian);
        assert_eq!(title_text(), "Создание", "ru-RU LegacyInterface.25");
        assert_eq!(crate::lang::inter(4), "Инвентарь", "ru-RU LegacyInterface.4");
        assert_eq!(crate::lang::inter(26), "Монеты", "ru-RU LegacyInterface.26");
        assert_eq!(crate::lang::inter(27), "Снаряды", "ru-RU LegacyInterface.27");
        assert_eq!(
            crate::lang::text("UI.PlayerNameSlot"),
            "Имя:",
            "ru-RU UI.PlayerNameSlot"
        );
        assert_eq!(crate::lang::inter(24), "Поместите сюда материал");
        crate::lang::init(tr_core::localization::GameCulture::English);
        assert_eq!(title_text(), "Crafting");
    }

    /// Task 10: the detail slot's hit rect is `DrawRecipeSlot`'s 52x52
    /// `Rectangle` (`NewCraftingUI.cs:460, 572`), and the search elements'
    /// hit boxes are the layout's boxes (`UIWrappedSearchBar.cs:102-150`).
    #[test]
    fn the_detail_slot_and_search_targets_match_the_layout() {
        let screen = Vec2::new(1600.0, 900.0);
        let lookups = assets::Lookups::default();
        let l = layout(screen, title_width(&lookups, None), false);
        assert_eq!(detail_slot_rect(&l), [l.detail[0], l.detail[1], 52.0, 52.0]);
        assert!(detail_slot_hit(
            screen,
            &lookups,
            Vec2::new(l.detail[0] + 1.0, l.detail[1] + 1.0)
        ));
        assert!(!detail_slot_hit(
            screen,
            &lookups,
            Vec2::new(l.detail[0] + 52.0, l.detail[1] + 10.0)
        ));
        assert!(search_button_hit(
            screen,
            &lookups,
            Vec2::new(l.search_button[0] + 1.0, l.search_button[1] + 1.0)
        ));
        assert!(search_box_hit(
            screen,
            &lookups,
            Vec2::new(l.search_box[0] + 1.0, l.search_box[1] + 1.0)
        ));
        assert!(search_cancel_hit(
            screen,
            &lookups,
            Vec2::new(l.search_cancel[0] + 1.0, l.search_cancel[1] + 1.0)
        ));
        assert!(!search_box_hit(screen, &lookups, Vec2::new(0.0, 0.0)));
    }

    /// `NewCraftingUI.UpdateText` (`NewCraftingUI.cs:419-427`): an active
    /// station filter retitles the panel (`_filter.GetWindowDescription()`)
    /// and right-insets the search bar by the measured title, so the hit boxes
    /// and the hover cue must be built from the same filtered layout as draw.
    #[test]
    fn the_station_filter_title_re_insets_the_search_hit_boxes() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let screen = Vec2::new(1600.0, 900.0);
        let lookups = assets::Lookups::default();
        let filter = crate::craft::CraftingFilter::Station { tile: 18, style: 0 };
        let plain = layout(screen, title_width(&lookups, None), false);
        let filtered = layout(screen, title_width(&lookups, Some(&filter)), false);
        assert!(
            title_width(&lookups, Some(&filter)) > title_width(&lookups, None),
            "the work-bench title is wider than Lang.inter[25]"
        );
        // Wider title -> narrower bar -> the search row's left edge moves right.
        let moved = filtered.search_button[0] - plain.search_button[0];
        assert!(
            moved > 22.0,
            "the filtered title must move the magnifier clear of the unfiltered button"
        );
        let button = Vec2::new(
            filtered.search_button[0] + 1.0,
            filtered.search_button[1] + 1.0,
        );
        assert!(search_button_hit_for(screen, &lookups, Some(&filter), button));
        assert!(
            !search_button_hit(screen, &lookups, button),
            "the unfiltered layout puts the magnifier elsewhere"
        );
        // A point in the unfiltered box that the filtered bar no longer covers:
        // the stale helper says box, the filtered one does not.
        let stale_box = Vec2::new(plain.search_box[0] + 1.0, plain.search_box[1] + 1.0);
        assert!(search_box_hit(screen, &lookups, stale_box));
        assert!(!search_box_hit_for(screen, &lookups, Some(&filter), stale_box));
        let filtered_box = Vec2::new(filtered.search_box[0] + 1.0, filtered.search_box[1] + 1.0);
        assert!(search_box_hit_for(screen, &lookups, Some(&filter), filtered_box));
        // The cancel cross is anchored to the box's right edge, which does not
        // move with the title width.
        assert_eq!(filtered.search_cancel, plain.search_cancel);
        let cancel = Vec2::new(
            filtered.search_cancel[0] + 1.0,
            filtered.search_cancel[1] + 1.0,
        );
        assert!(search_cancel_hit_for(screen, &lookups, Some(&filter), cancel));
        assert!(search_cancel_hit(screen, &lookups, cancel));
        // The magnifier's hover bit follows the same filtered rect.
        reset_hover_latches();
        assert_ne!(
            hover_sound_cues_for(screen, &lookups, Some(&filter), button) & 1,
            0
        );
        reset_hover_latches();
        assert_eq!(
            hover_sound_cues(screen, &lookups, button) & 1,
            0,
            "the unfiltered magnifier is inset to the right of the filtered one"
        );
        reset_hover_latches();
    }

    /// Task 10: `ItemFilters.BySearch.FitsFilter` (`ItemFilters.cs:28-48`)
    /// — the empty query is `_search == null` (everything passes), and a
    /// non-empty query narrows the shown grid to products whose localized name
    /// (or tooltip) contains it OrdinalIgnoreCase.
    #[test]
    fn the_search_query_narrows_the_shown_grid() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let shown: Vec<usize> = (0..crate::craft::RECIPES.len().min(80)).collect();
        set_search_text("");
        assert_eq!(search_shown(&shown, "", None), shown, "no query passes all");
        let name = crate::lang::item_name(crate::craft::RECIPES[shown[0]].create.0);
        let needle: String = name.chars().take(3).collect();
        let hit = search_shown(&shown, &needle, None);
        assert!(hit.contains(&shown[0]), "the product name matches {needle:?}");
        assert!(
            search_shown(&shown, "zzzznotanitem", None).is_empty(),
            "an impossible query shows nothing"
        );
        set_search_text("");
    }

    /// K2-7: the tab frame is 40x46 but the strip is only 40 px tall; the 6 px
    /// that overflow the strip's bottom are outside `GetElementAt`'s descent
    /// (`UIElement.cs:315-352`), so they neither hit nor draw the hover frame.
    #[test]
    fn filter_tabs_are_clipped_to_the_strip_height() {
        let screen = Vec2::new(1600.0, 900.0);
        let l = layout(screen, W, false);
        let b = filter_button_rect(l.filter_strip, 3);
        let inside = Vec2::new(b[0] + 20.0, b[1] + 20.0);
        assert_eq!(filter_hit(screen, inside), Some(3));
        assert!(filter_button_hovered(l.filter_strip, 3, inside));
        // y = 359: inside the 316..362 button frame, below the 356 strip bottom.
        let overflow = Vec2::new(b[0] + 20.0, l.filter_strip[1] + l.filter_strip[3] + 3.0);
        assert!(in_rect(overflow, b), "still inside the drawn button frame");
        assert_eq!(filter_hit(screen, overflow), None);
        assert!(!filter_button_hovered(l.filter_strip, 3, overflow));
    }

    /// K2-5: the Journey (difficulty 3, no NPC talk) shift applies to BOTH the
    /// draw layout and the click hit-tests (`NewCraftingUI.cs:488-499`).
    #[test]
    fn journey_shift_moves_both_toggle_hitboxes() {
        let screen = Vec2::new(1600.0, 900.0);
        assert!(journey_toggle_shift(3, false));
        assert!(!journey_toggle_shift(3, true), "talking blocks the shift");
        assert!(!journey_toggle_shift(0, false));
        // Default: (42,285) and (82,285).
        assert!(grid_toggle_hit(screen, Vec2::new(42.0, 285.0), false));
        assert!(nearby_toggle_hit(screen, Vec2::new(82.0, 285.0), false));
        assert!(!grid_toggle_hit(screen, Vec2::new(82.0, 285.0), false));
        // Journey: (82,285) and (122,285).
        assert!(grid_toggle_hit(screen, Vec2::new(82.0, 285.0), true));
        assert!(nearby_toggle_hit(screen, Vec2::new(122.0, 285.0), true));
        assert!(!grid_toggle_hit(screen, Vec2::new(42.0, 285.0), true));
    }

    /// A10-0017 — `NewCraftingUI.cs:638` + `Recipe.cs:535-547`: the search
    /// filter reads the product's live `SetDefaults` row (`registry::get`), so
    /// Remix's Stronger Wand of Frosting (5147, damage 42 vs base 15) matches
    /// the damage query `"42"`.
    #[test]
    fn a10_0017_crafting_search_reads_variant_product_stats() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let _variants = crate::registry::TestVariantGuard::new();
        let idx = (0..crate::craft::RECIPES.len())
            .find(|&i| crate::craft::RECIPES[i].create.0 == 5147)
            .expect("a recipe for Wand of Frosting (5147)");
        assert!(!recipe_matches_search(idx, "42", None));
        crate::registry::install_variant_flags(crate::variants::SeedFlags {
            remix_world: true,
            ..crate::variants::SeedFlags::none()
        });
        assert!(recipe_matches_search(idx, "42", None));
    }

    /// K2-12: `BySearch` scans every `MouseText_DrawItemTooltip_GetLinesInfo`
    /// line, not just the name / flavour tooltip. A row beyond the name matches.
    #[test]
    fn search_matches_tooltip_rows_beyond_the_name() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut found = None;
        for idx in 0..crate::craft::RECIPES.len() {
            let kind = crate::craft::RECIPES[idx].create.0;
            let Some(def) = crate::registry::get(kind) else {
                continue;
            };
            let name = crate::lang::item_name(kind).to_lowercase();
            let lines = crate::ui::tooltip::item_tooltip_lines(
                kind,
                def,
                crate::ui::tooltip::TooltipContext::default(),
            );
            if let Some((line, _)) = lines
                .iter()
                .skip(1)
                .find(|(t, _)| !t.is_empty() && !name.contains(&t.to_lowercase()))
            {
                found = Some((idx, line.to_lowercase()));
                break;
            }
        }
        let (idx, query) = found.expect("a recipe product with a stat/tool tooltip row");
        assert!(
            !crate::lang::item_name(crate::craft::RECIPES[idx].create.0)
                .to_lowercase()
                .contains(&query),
            "the matched row is not the product name"
        );
        assert!(
            recipe_matches_search(idx, &query, None),
            "a full tooltip row must match ({:?})",
            query
        );
    }

    /// K2-12: `SetSearchFilter` trims only a whitespace-only query
    /// (`EntryFilterer.cs:85-94`); a real query keeps its spaces.
    #[test]
    fn search_does_not_trim_a_real_query() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let kind = crate::craft::RECIPES[0].create.0;
        let name = crate::lang::item_name(kind);
        assert!(!name.is_empty());
        assert_eq!(
            search_shown(&[0], "   ", None),
            vec![0],
            "whitespace-only = no filter"
        );
        assert!(
            !recipe_matches_search(0, &format!(" {name}"), None),
            "a leading space is a real query character (no trim)"
        );
    }

    /// K2-8 review: the closed-panel pips toggle is `Main.DrawInventory`'s
    /// `(num67, num68) = (94, (InGuideCraftMenu ? 300 : 450) + num53)` with
    /// `num53 = (screenHeight - 600) / 2` (`Main.cs:42621`) or
    /// `(screenHeight - 508) / 2` below 700 px (`:42625`)
    /// (`Main.cs:42819-42820`); the nearby toggle is 40 px BELOW it
    /// (`:42822-42825`). Both hit-test the same strict ±15 px square as the
    /// open panel's toggles.
    #[test]
    fn crafting_closed_panel_toggles_sit_where_draw_inventory_draws_them() {
        let screen = Vec2::new(1600.0, 900.0);
        assert_eq!(inventory_grid_toggle(screen), [94.0, 600.0]);
        assert_eq!(inventory_nearby_toggle(screen), [94.0, 640.0]);
        assert!(inventory_grid_toggle_hit(
            screen,
            Vec2::new(94.0, 600.0)
        ));
        assert!(!inventory_grid_toggle_hit(
            screen,
            Vec2::new(109.0, 600.0)
        ));
        assert!(inventory_nearby_toggle_hit(
            screen,
            Vec2::new(94.0, 640.0)
        ));
        // The guide menu (`Main.cs:42820`, `:42822`): base 300 instead of 450
        // (300 + 150 = 450 here) and no nearby toggle at all.
        assert_eq!(
            inventory_grid_toggle_for(screen, true),
            [94.0, 450.0]
        );
        assert_eq!(inventory_nearby_toggle_for(screen, true), None);
        assert!(inventory_grid_toggle_hit_for(
            screen,
            Vec2::new(94.0, 450.0),
            true
        ));
        assert!(!inventory_grid_toggle_hit(
            screen,
            Vec2::new(94.0, 450.0)
        ));
        assert!(!inventory_nearby_toggle_hit_for(
            screen,
            Vec2::new(94.0, 490.0),
            true
        ));
        // The sub-700 branch: `(600 - 508) / 2 = 46` → `450 + 46 = 496`.
        assert_eq!(inventory_grid_toggle(Vec2::new(1600.0, 600.0)), [94.0, 496.0]);
        assert_eq!(
            inventory_grid_toggle(Vec2::new(1920.0, 1080.0)),
            [94.0, 690.0]
        );
    }

    /// K2-1 — `NewCraftingUI.cs:464-473`: the material row origin is
    /// `detail + (72, 22)`, the pitch `(j*34, -16) * num` with
    /// `num = Math.Min(11f / i, 1f)`; the slot scale is `0.7 * num`.
    #[test]
    fn the_material_row_geometry_matches_the_source() {
        let detail = [44.0f32, 385.0];
        // One material: origin = detail + (72,22) = (116,407), then the row's
        // `(j*34, -16) * num` applies at j = 0 too -> (116, 391).
        let (p, n) = material_slot_placement(detail, 1, 0);
        assert_eq!(p, [116.0, 391.0], "detail + (72,22) + (0,-16)");
        assert_eq!(n, 1.0);
        // Two to eleven materials all clamp num to 1.
        for count in 2..=11 {
            let (p0, n) = material_slot_placement(detail, count, 0);
            assert_eq!(p0, [116.0, 391.0]);
            assert_eq!(n, 1.0, "count {count}");
            let (p1, _) = material_slot_placement(detail, count, 1);
            assert_eq!(p1, [116.0 + 34.0, 391.0]);
        }
        // Twelve materials: num = 11/12; the whole row tightens.
        let (p0, n) = material_slot_placement(detail, 12, 0);
        assert!((n - 11.0 / 12.0).abs() < 1e-6);
        assert!((p0[0] - (116.0)).abs() < 1e-6);
        assert!((p0[1] - (407.0 - 16.0 * 11.0 / 12.0)).abs() < 1e-6);
        let (p1, _) = material_slot_placement(detail, 12, 1);
        assert!((p1[0] - (116.0 + 34.0 * 11.0 / 12.0)).abs() < 1e-6);
        // Zero materials: the divide-by-zero clamp is 1, but the loop is empty.
        let (_, n) = material_slot_placement(detail, 0, 0);
        assert_eq!(n, 1.0);
    }

    /// a10-s09-4 — the material slot's hover rect (`NewCraftingUI.cs:563-573`
    /// via `DrawRecipeSlot`'s return at `:477`): `(int)pos` origin and
    /// `(int)(52 * 0.7 * num)` sides, matching the C# `Rectangle.Contains`'s
    /// integer truncation.
    #[test]
    fn the_material_slot_hit_rect_truncates_like_the_draw_return() {
        let detail = [44.0f32, 385.0];
        // One material at (116, 391), 52 * 0.7 = 36.4 -> 36 px.
        assert_eq!(material_slot_hit(detail, 1, Vec2::new(120.0, 395.0)), Some(0));
        // Right edge is exclusive after the truncation (116 + 36 = 152).
        assert_eq!(material_slot_hit(detail, 1, Vec2::new(152.0, 395.0)), None);
        assert_eq!(material_slot_hit(detail, 1, Vec2::new(151.9, 395.0)), Some(0));
        // Two materials: the second starts at 116 + 34 = 150.
        assert_eq!(material_slot_hit(detail, 2, Vec2::new(160.0, 395.0)), Some(1));
        // Above the row: no hit.
        assert_eq!(material_slot_hit(detail, 1, Vec2::new(120.0, 390.0)), None);
        // No materials: nothing to hover.
        assert_eq!(material_slot_hit(detail, 0, Vec2::new(120.0, 395.0)), None);
    }

    /// C0978 — the per-frame raw-list lookup matches `available_position`
    /// (`availableIndex` in `NewCraftingUI.cs:616`): first occurrence wins,
    /// absent recipes stay -1, and the detail fallback is identical.
    #[test]
    fn a5_c0978_available_lookup_matches_available_position() {
        use super::super::crafting_grid::available_position;
        let raw = [7usize, 3, 12, 3];
        let lookup = available_index_lookup(&raw);
        for idx in 0..16 {
            assert_eq!(
                lookup.get(&idx).copied().unwrap_or(-1),
                available_position(&raw, idx),
                "recipe {idx}"
            );
        }
        let picked = detail_recipe_entry_from_lookup(None, Some(12), &lookup).unwrap();
        assert_eq!(picked, detail_recipe_entry(None, Some(12), &raw).unwrap());
        assert_eq!(picked.available_index, 2);
        let lapsed = detail_recipe_entry_from_lookup(None, Some(99), &lookup).unwrap();
        assert_eq!(lapsed.available_index, -1);
        assert!(!lapsed.available());
    }

    /// K2-2 — `NewCraftingUI.cs:451`: `_hoveredEntry ?? SelectedEntry`.
    /// Hovering a grid cell swaps the detail to that entry; without a hover it
    /// falls back to the selected one, whose `Available` comes from the RAW
    /// list (`NewCraftingUI.cs:616`). Both null draws nothing.
    #[test]
    fn the_detail_follows_the_hovered_entry_with_a_selected_fallback() {
        use super::super::crafting_grid::RecipeEntry;
        let available = [7usize, 3, 12];
        // Hovered wins over selected.
        let hovered = RecipeEntry {
            index: 12,
            available_index: 2,
            grid_index: 0,
        };
        let picked = detail_recipe_entry(Some(hovered), Some(7), &available).unwrap();
        assert_eq!(picked.index, 12);
        assert!(picked.available());
        // No hover -> selected, `availableIndex` resolved from the raw list.
        let picked = detail_recipe_entry(None, Some(3), &available).unwrap();
        assert_eq!(picked.index, 3);
        assert_eq!(picked.available_index, 1);
        assert!(picked.available());
        // A selected recipe absent from the raw list is still a persistent
        // `_recipeListLookup` entry with `availableIndex == -1` (`:596-599`):
        // `SelectedEntry` (`NewCraftingUI.cs:242-251`) stays non-null and
        // grey (`Available == false`), it is not dropped (A08-0015; supersedes
        // the earlier c22350 "stays empty" assertion).
        let lapsed = detail_recipe_entry(None, Some(99), &available).unwrap();
        assert_eq!(lapsed.index, 99);
        assert_eq!(lapsed.available_index, -1);
        assert!(!lapsed.available());
        // No hover and no selection -> the area stays empty (`:451-452`).
        assert!(detail_recipe_entry(None, None, &available).is_none());
    }

    /// A08-0015 — a selected recipe whose ingredients ran out stays the
    /// `SelectedEntry` with `Available == false` (`NewCraftingUI.cs:242-251`,
    /// `:596-629`): the detail keeps its product/materials drawn grey
    /// (DisabledSlotColor) instead of dropping or jumping to another recipe.
    #[test]
    fn a08_0015_lapsed_selected_recipe_stays_in_the_detail_greyed() {
        use super::super::crafting_grid::{slot_tint, RecipeEntry};
        let available = [7usize, 3, 12];
        // Selected recipe 3 is still available: raw position 1, white.
        let live = detail_recipe_entry(None, Some(3), &available).unwrap();
        assert_eq!((live.index, live.available_index), (3, 1));
        assert!(live.available());
        assert_eq!(slot_tint(&live), [1.0; 4]);
        // Its ingredients run out: 3 leaves the raw list, the selection stays.
        let lapsed = detail_recipe_entry(None, Some(3), &[7usize, 12]).unwrap();
        assert_eq!(
            lapsed.index, 3,
            "not dropped nor retargeted to another recipe"
        );
        assert_eq!(lapsed.available_index, -1, "unavailable stamp `:598`");
        assert!(!lapsed.available());
        assert_eq!(
            slot_tint(&lapsed),
            [160.0 / 255.0, 160.0 / 255.0, 160.0 / 255.0, 1.0],
            "DisabledSlotColor grey (`:228`, `:460`)"
        );
        // A hovered cell still wins over the lapsed selection (`:451`).
        let hovered = RecipeEntry {
            index: 12,
            available_index: 1,
            grid_index: 1,
        };
        let picked = detail_recipe_entry(Some(hovered), Some(3), &[7usize, 12]).unwrap();
        assert_eq!(picked.index, 12);
        assert!(picked.available());
    }

    /// c2460 / c22352 — `ItemFilters.BySearch.FitsFilter` (`ItemFilters.cs:34-46`)
    /// calls `Main.MouseText_DrawItemTooltip_GetLinesInfo` against the live
    /// player state, so `search_shown_with` takes the caller's
    /// [`super::super::tooltip::TooltipContext`] (the same context the hover
    /// tooltip builds). A `GetLinesInfo` row produced only by the caller's live
    /// state (`Item.GetHoverName`'s override) must match through that path,
    /// while `NewCraftingUI.AddTooltipLines` (`NewCraftingUI.cs:545-553`) and
    /// `AddShopLines` (`Main.cs:20361-20362`) append AFTER `GetLinesInfo` and
    /// are never scanned by `BySearch`. The player-only wrapper's context
    /// carries `difficulty` from the player (`Main.cs:21736`).
    #[test]
    fn the_search_uses_the_callers_tooltip_context() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let idx = crate::craft::RECIPES
            .iter()
            .position(|r| r.create.0 != 0)
            .expect("a non-air product row");
        let ctx = super::super::tooltip::TooltipContext {
            name_override: Some("zz-live-ctx-row"),
            crafting_missing_reason: Some("zz-hover-only-row".to_string()),
            ..Default::default()
        };
        assert_eq!(search_shown_with(&[idx], "zz-live-ctx-row", &ctx), vec![idx]);
        assert!(
            search_shown_with(&[idx], "zz-hover-only-row", &ctx).is_empty(),
            "AddTooltipLines (`NewCraftingUI.cs:545-553`) is appended after GetLinesInfo and is never searched"
        );
        assert!(
            search_shown(&[idx], "zz-live-ctx-row", None).is_empty(),
            "the default context never produces the live-state row"
        );
        let none = search_player_ctx(None);
        assert!(none.player.is_none());
        assert_eq!(none.difficulty, 0);
    }

    /// c22303/c22304 — `ItemFilters.cs:42` matches with
    /// `StringComparison.OrdinalIgnoreCase`, a per-char simple fold: `İ`
    /// (U+0130) does NOT match `i`, while `ſ` (U+017F) matches `s` and final
    /// sigma `ς` matches `Σ`; `ß` never expands to `SS`.
    #[test]
    fn the_search_folds_like_ordinal_ignore_case() {
        let fold = |q: &str| -> String { q.chars().map(ordinal_ignore_case_fold).collect() };
        assert!(!contains_ignore_case("İstanbul", &fold("i")));
        assert!(!contains_ignore_case("istanbul", &fold("İ")));
        assert!(contains_ignore_case("ſhelf", &fold("s")));
        assert!(contains_ignore_case("shelf", &fold("ſ")));
        assert!(contains_ignore_case("ς", &fold("Σ")));
        assert!(!contains_ignore_case("ß", &fold("ss")));
        assert!(contains_ignore_case("Straße", &fold("straße")));
    }

    /// c2462 — `CraftingUI.SetRecipeMaterialDisplayName` (`CraftingUI.cs:430-444`):
    /// the material slot's hover name is the item name, overridden by
    /// `Recipe.ProcessGroupsForText`'s group text (`CombineFormat.RecipeGroup`
    /// → "Any Wood") for a recipe-group requirement, plus ` (stack)` when the
    /// requirement's stack exceeds 1. `material_hover` pairs the slot hit rect
    /// (`NewCraftingUI.cs:470-481`) with that name.
    #[test]
    fn the_material_hover_name_follows_set_recipe_material_display_name() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        // Torch (8): Gel + the Wood recipe group (`Requirement::group(9, ...)`).
        let torch_idx = crate::craft::RECIPES
            .iter()
            .position(|r| r.create.0 == 8)
            .expect("the torch recipe");
        let torch = &crate::craft::RECIPES[torch_idx];
        let wood = torch
            .required
            .iter()
            .find(|r| r.group == crate::craft::RecipeGroups::WOOD)
            .expect("the wood group requirement");
        assert_eq!(material_display_name(torch, wood.item, 1), "Any Wood");
        assert_eq!(material_display_name(torch, wood.item, 2), "Any Wood (2)");
        // A plain requirement keeps the item name (`Item.Name`).
        let bottle = crate::craft::RECIPES
            .iter()
            .find(|r| r.create.0 == 31)
            .expect("the bottle recipe");
        let glass = bottle.required[0];
        assert_eq!(glass.group, crate::craft::NO_GROUP);
        let plain = crate::lang::item_name(glass.item);
        assert_eq!(material_display_name(bottle, glass.item, 1), plain);
        assert_eq!(
            material_display_name(bottle, glass.item, 3),
            format!("{plain} (3)")
        );
        // The hover seam picks the slot under the pointer (slot 1 of the two
        // torch materials) and pairs it with the display name.
        let detail = [44.0f32, 385.0];
        let count = torch.required.len().min(crate::craft::MAX_REQUIREMENTS);
        let (pos, num) = material_slot_placement(detail, count, 1);
        let side = 52.0 * 0.7 * num;
        let hit = Vec2::new(pos[0] + side * 0.5, pos[1] + 1.0);
        let (j, req, name) = material_hover(detail, torch_idx, hit).expect("slot 1 hover");
        assert_eq!(j, 1);
        assert_eq!(req, torch.required[1]);
        assert_eq!(name, material_display_name(torch, req.item, req.stack));
        assert!(
            material_hover(detail, torch_idx, Vec2::new(hit.x, pos[1] - 20.0)).is_none(),
            "above the material row there is no material hover"
        );
    }

    /// c2463 — `NewCraftingUI.cs:441-459`: the guide label sits at
    /// `vector + (52, 73)` (scale `One`, spread 1) with `Lang.inter[24]`
    /// while `Main.guideItem.IsAir` and `Lang.inter[21] + " " + name`
    /// otherwise; the selected recipe's `GetRecipeRequirementsText(recipe,
    /// explicitNone: false)` line draws at `vector + (52, 36)`.
    #[test]
    fn the_guide_label_and_recipe_requirements_match_the_source() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let detail = [44.0f32, 385.0];
        // `vector + (52, 73)` and `vector + (52, 36)` (`:448`, `:458`).
        assert_eq!(guide_label_pos(detail), (96.0, 458.0));
        assert_eq!(guide_requirements_pos(detail), (96.0, 421.0));
        assert_eq!(guide_label(None), crate::lang::inter(24));
        let iron = crate::lang::item_name(22);
        assert_eq!(
            guide_label(Some(iron.as_str())),
            format!("{} {iron}", crate::lang::inter(21))
        );

        // `Main.GetRecipeRequirementsText` (`Main.cs:43329-43368`).
        // Bottle (31): station 17 only (`GetRequiredTileName` legend name).
        let bottle = crate::craft::RECIPES
            .iter()
            .find(|r| r.create.0 == 31)
            .expect("the bottle recipe");
        assert_eq!(
            recipe_requirements_text(bottle, false, false),
            format!(
                "{} {}",
                crate::lang::inter(22),
                crate::lang::map_object_name_for_tile(17, 0)
            )
        );
        // Bottled Water (126): the water gate (`Lang.inter[53]`).
        let water = crate::craft::RECIPES
            .iter()
            .find(|r| r.create.0 == 126)
            .expect("the bottled water recipe");
        assert_eq!(
            recipe_requirements_text(water, false, false),
            format!("{} {}", crate::lang::inter(22), crate::lang::inter(53))
        );
        // Marshmallow on a Stick (968): no station / no gates — the guide
        // call passes `explicitNone: false` (`NewCraftingUI.cs:457`), so the
        // list stays empty; `explicitNone: true` adds `Lang.inter[23]`.
        let none = crate::craft::RECIPES
            .iter()
            .find(|r| r.create.0 == 968)
            .expect("the marshmallow recipe");
        assert_eq!(
            recipe_requirements_text(none, false, false),
            format!("{} ", crate::lang::inter(22))
        );
        assert_eq!(
            recipe_requirements_text(none, true, false),
            format!("{} {}", crate::lang::inter(22), crate::lang::inter(23))
        );
        // `Recipe.GetRequiredTileStyle` (`Recipe.cs:16738-16749`): tile 26
        // (Demon/Crimson Altar) takes style 1 on a `WorldGen.crimson` world.
        let altar = crate::craft::RECIPES
            .iter()
            .find(|r| r.stations.first() == Some(&26))
            .expect("an altar recipe");
        assert_eq!(
            recipe_requirements_text(altar, false, false),
            format!(
                "{} {}",
                crate::lang::inter(22),
                crate::lang::map_object_name_for_tile(26, 0)
            )
        );
        assert_eq!(
            recipe_requirements_text(altar, false, true),
            format!(
                "{} {}",
                crate::lang::inter(22),
                crate::lang::map_object_name_for_tile(26, 1)
            )
        );
        assert_ne!(
            crate::lang::map_object_name_for_tile(26, 0),
            crate::lang::map_object_name_for_tile(26, 1)
        );
    }

    /// c2464 — `UISearchBar.TrimDisplayIfOverElementDimensions` writes the
    /// trimmed text back into `actualContents` inside the loop
    /// (`UISearchBar.cs:103-112`, `:111` `actualContents = _text.Text;`), while
    /// `OnContentsChanged(contents)` (`:86`) keeps the original untrimmed
    /// `SetContents` argument as the filter query. A fitting query is left
    /// untouched.
    #[test]
    fn the_trimmed_search_display_stays_out_of_the_filter_query() {
        set_search_text("a-very-long-query");
        assert_eq!(
            commit_trimmed_search("a-very-long-query", "a-very"),
            "a-very"
        );
        assert_eq!(
            search_text(),
            "a-very-long-query",
            "the filter query keeps the untrimmed contents"
        );
        assert_eq!(
            search_actual_contents(),
            "a-very",
            "actualContents keeps the trimmed prefix"
        );
        set_search_text(" iron");
        assert_eq!(commit_trimmed_search(" iron", " iron"), " iron");
        assert_eq!(search_text(), " iron", "a fitting query is not rewritten");
        assert_eq!(search_actual_contents(), " iron");
        set_search_text("");
    }

    /// A08-0120 — `UISearchBar.SetContents` (`UISearchBar.cs:69`): an equal
    /// `actualContents` is a no-op (no `OnContentsChanged`), so a no-op
    /// `GetInputText` after a trim keeps the untrimmed filter query; the forced
    /// clear (`SetContents(null, forced: true)`) always resets the query.
    #[test]
    fn a08_0120_set_search_text_skips_equal_actual_contents() {
        set_search_text("a-very-long-query");
        commit_trimmed_search("a-very-long-query", "a-very");
        set_search_text("a-very");
        assert_eq!(search_actual_contents(), "a-very");
        assert_eq!(
            search_text(),
            "a-very-long-query",
            "equal actualContents must not rewrite the filter query"
        );
        // A real edit updates both stores.
        set_search_text("a-ver");
        assert_eq!(search_text(), "a-ver");
        assert_eq!(search_actual_contents(), "a-ver");
        // Forced clear resets the query even when actualContents was trimmed to "".
        commit_trimmed_search("a-ver", "");
        assert_eq!(search_actual_contents(), "");
        clear_search();
        assert_eq!(search_text(), "");
        assert_eq!(search_actual_contents(), "");
    }

    /// A08-0313 — `Main.guideItem.Name` is `Lang.GetItemNameValue(type)`
    /// (`Item.cs:331`), not the port's derived `ItemSlot.name`.
    #[test]
    fn a08_0313_guide_display_name_uses_localized_item_name() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let slot = ItemSlot {
            kind: 22,
            name: "Bandof Regeneration",
            count: 1,
            prefix: 0,
        };
        assert_eq!(
            guide_display_name(&slot),
            Some(crate::lang::item_name(22)),
            "the localized ItemName wins over the stored heuristic name"
        );
        assert_ne!(slot.name, crate::lang::item_name(22));
        assert_eq!(guide_display_name(&EMPTY_SLOT), None, "air stays None");
        // Out-of-range id: localization misses -> registry::name fallback.
        let unknown = ItemSlot {
            kind: 60000,
            name: "stale",
            count: 1,
            prefix: 0,
        };
        assert_eq!(
            guide_display_name(&unknown),
            Some(crate::registry::name(60000).to_string())
        );
    }

    /// A08-0314 — `Main.ResetInventoryState` (`Main.cs:3438`) clears the
    /// `GridToggleMouseOverCrafting` latch, so a fresh open re-arms sound 12.
    #[test]
    fn a08_0314_reset_grid_toggle_latch_clears_hover_latch() {
        let screen = Vec2::new(1600.0, 900.0);
        let l = layout(screen, 0.0, false);
        let mouse = Vec2::new(l.grid_toggle[0], l.grid_toggle[1]);
        let _ = grid_toggle_tick_cue(screen, mouse, false, true, false, false);
        assert!(
            !grid_toggle_tick_cue(screen, mouse, false, true, false, false),
            "still hovering: no second cue"
        );
        reset_grid_toggle_latch();
        assert!(
            grid_toggle_tick_cue(screen, mouse, false, true, false, false),
            "the reset latch re-arms the hover edge"
        );
        reset_grid_toggle_latch();
    }

    /// A08-0315 — `UISearchBar.cs:97-112`: the trim compares integer-truncated
    /// right edges `(int)(textWidth + 24) > (int)boxWidth`.
    #[test]
    fn a08_0315_search_trim_uses_integer_truncated_bounds() {
        // boxWidth = 384.5 (max_width = 360.5). A 360.75 px text overflows the
        // raw float bound but (int)384.75 == 384 == (int)384.5, so C# keeps it.
        assert!(search_text_fits(360.75, 360.5));
        assert!(360.75 > 360.5, "the old raw-float comparison would trim");
        // (int)385.0 > (int)384.5 -> trimmed.
        assert!(!search_text_fits(361.0, 360.5));
        // Well below the bound fits.
        assert!(search_text_fits(350.0, 360.5));
    }

    /// A08-0316 — `TrimDisplayIfOverElementDimensions(0)` is called only from
    /// `UISearchBar.SetContents` (`UISearchBar.cs:83`): the draw pass trims and
    /// commits the editable buffer once after a real contents change, never on
    /// a layout-only redraw (longer filter title / window resize).
    #[test]
    fn a08_0316_search_trim_is_armed_only_by_set_contents() {
        let _ = take_search_trim_pending();
        set_search_text("a-long-query");
        assert!(
            take_search_trim_pending(),
            "SetContents arms one trim for the next draw"
        );
        assert!(
            !take_search_trim_pending(),
            "a layout-only redraw must not trim/rewrite actualContents again"
        );
        set_search_text("a-long-query");
        assert!(
            !take_search_trim_pending(),
            "an equal SetContents is a no-op (UISearchBar.cs:69)"
        );
        set_search_text("a-long-query2");
        assert!(
            take_search_trim_pending(),
            "a real contents change arms the trim again"
        );
        set_search_text("");
    }

    /// A08-0139 — `Main.cs:42786-42795`: the classic Guide slot sits at
    /// `(73, 331 + num53)` with `inventoryScale = 0.85` and compares
    /// inclusively on all four edges; the modern panel's slot is the detail
    /// layout (`NewCraftingUI.cs:441-446`).
    #[test]
    fn a08_0139_classic_guide_slot_geometry_matches_csharp() {
        // 900 px tall: num53 = (900 - 600) / 2 = 150 → y = 481.
        let r = classic_guide_slot_rect(Vec2::new(1600.0, 900.0), 52.0);
        assert_eq!(r[0], 73.0);
        assert_eq!(r[1], 481.0);
        assert!((r[2] - 44.2).abs() < 1e-4 && (r[3] - 44.2).abs() < 1e-4);
        // < 700 px: num53 = (600 - 508) / 2 = 46 → y = 377.
        let small = classic_guide_slot_rect(Vec2::new(1024.0, 600.0), 52.0);
        assert_eq!(small[1], 377.0);
        let lookups = crate::assets::Lookups::default();
        let screen = Vec2::new(1600.0, 900.0);
        assert!(classic_guide_slot_hit(screen, &lookups, Vec2::new(73.0, 481.0)));
        assert!(classic_guide_slot_hit(
            screen,
            &lookups,
            Vec2::new(73.0 + 44.2, 481.0 + 44.2)
        ));
        assert!(!classic_guide_slot_hit(screen, &lookups, Vec2::new(72.9, 481.0)));
        // A point inside the classic rect but outside the modern detail slot.
        let classic_only = Vec2::new(73.0 + 40.0, 481.0);
        assert!(guide_item_hit(screen, &lookups, classic_only, false));
        assert!(!guide_item_hit(screen, &lookups, classic_only, true));
    }

    /// C0526/C0111 — `Main.cs:42815-42818`: the closed-state pips toggles
    /// drop 132 px only when `!InGuideCraftMenu && !ChestOrShopUIVisible &&
    /// (UsingGamepad || SteamDeckIsUsed)`; the near-guide/hit-test twins follow
    /// the same shifted centre.
    #[test]
    fn a5_c0526_closed_toggles_shift_132_only_on_the_gamepad_gate() {
        let screen = Vec2::new(1600.0, 900.0);
        // 900 tall: num53 = (900 - 600) / 2 = 150; with -132 -> 18 -> 468.
        assert_eq!(inventory_toggle_shift(false, false, true), -132);
        assert_eq!(
            inventory_grid_toggle_for_state(screen, false, false, true),
            [94.0, 468.0]
        );
        assert_eq!(
            inventory_nearby_toggle_for_state(screen, false, false, true),
            Some([94.0, 508.0])
        );
        assert!(inventory_grid_toggle_hit_for_state(
            screen,
            Vec2::new(94.0, 468.0),
            false,
            false,
            true
        ));
        assert!(!inventory_grid_toggle_hit_for_state(
            screen,
            Vec2::new(94.0, 600.0),
            false,
            false,
            true
        ));
        assert!(inventory_nearby_toggle_hit_for_state(
            screen,
            Vec2::new(94.0, 508.0),
            false,
            false,
            true
        ));
        // `ChestOrShopUIVisible` blocks the shift (`Main.cs:42815`).
        assert_eq!(
            inventory_grid_toggle_for_state(screen, false, true, true),
            [94.0, 600.0]
        );
        assert_eq!(inventory_toggle_shift(false, true, true), 0);
        // `InGuideCraftMenu` blocks the shift and the nearby toggle.
        assert_eq!(
            inventory_grid_toggle_for_state(screen, true, false, true),
            [94.0, 450.0]
        );
        assert_eq!(
            inventory_nearby_toggle_for_state(screen, true, false, true),
            None
        );
        // No gamepad / Steam Deck: unchanged classic placement.
        assert_eq!(
            inventory_grid_toggle_for_state(screen, false, false, false),
            [94.0, 600.0]
        );
        // Sub-700 branch: (600 - 508) / 2 = 46; 450 + 46 - 132 = 364.
        assert_eq!(
            inventory_grid_toggle_for_state(Vec2::new(1600.0, 600.0), false, false, true),
            [94.0, 364.0]
        );
    }

    /// C0525/C0527 — `NewCraftingUI.OnSearchContentsChanged`
    /// (`:649-653`): a stable query over the same shown list retargets the
    /// cached filter result instead of rescanning every recipe's tooltip lines
    /// each frame. Query or live-context changes invalidate; whitespace queries
    /// bypass the scan entirely.
    #[test]
    fn a5_c0525_search_shown_with_caches_by_query_and_context() {
        let evals = || SEARCH_FILTER_EVALS.with(|c| c.get());
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let shown: Vec<usize> = (0..crate::craft::RECIPES.len())
            .filter(|&i| crate::craft::RECIPES[i].create.0 != 0)
            .take(40)
            .collect();
        assert!(!shown.is_empty());
        let ctx = super::super::tooltip::TooltipContext {
            name_override: Some("zz-a5-cache-row"),
            ..Default::default()
        };
        let first = search_shown_with(&shown, "zz-a5-cache-row", &ctx);
        assert_eq!(first, shown, "name override matches every shown recipe");
        let before = evals();
        let second = search_shown_with(&shown, "zz-a5-cache-row", &ctx);
        assert_eq!(second, first);
        assert_eq!(
            evals(),
            before,
            "an identical query/shown/context must hit the cache"
        );
        // Query change -> recompute.
        assert!(search_shown_with(&shown, "zz-a5-cache-miss", &ctx).is_empty());
        assert_eq!(evals(), before + 1);
        // Live context change -> recompute (the override no longer exists).
        let other = super::super::tooltip::TooltipContext::default();
        assert!(search_shown_with(&shown, "zz-a5-cache-row", &other).is_empty());
        // Whitespace/empty query is a no-op for the filter.
        assert_eq!(search_shown_with(&shown, "   ", &ctx), shown);
        let before = evals();
        assert_eq!(search_shown_with(&shown, "", &ctx), shown);
        assert_eq!(evals(), before);
    }
}
