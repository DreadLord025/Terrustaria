//! The bestiary screen (`UIBestiaryTest.cs`, opened through
//! `Main.DrawBestiaryIcon`'s inventory button) — the entry grid
//! (`UIBestiaryEntryGrid`/`UIBestiaryEntryButton`), the per-entry info page
//! (`UIBestiaryEntryInfoPage`'s stat rows) and the unlock-tier gating
//! (`CommonEnemyUICollectionInfoProvider` via `tr_core::bestiary`).
//!
//! The geometry constants follow the source: the 72 px cells
//! (`UIBestiaryEntryButton.cs:27-28`), the 72 px grid division
//! (`UIBestiaryEntryGrid.cs:79-86`), the inventory button's
//! `(498, 278) 30x30` hover rect (`Main.cs:43565-43566`).

use glam::Vec2;
use tr_render::SpriteRenderer;

use tr_core::bestiary::{UnlockState, WorldBestiary};

use super::push_whole;
use super::text;
use super::uistate::{self, Style};
use crate::assets::Lookups;
use crate::npc::NpcKind;

/// `UIBestiaryEntryButton`'s 72 px cell (`:27-28`).
pub const CELL: f32 = 72.0;

/// The inventory's emote button — `DrawEmoteBubblesButton`'s rect
/// (`Main.cs:43502-43554`, `:43510-43511`: num=534, num2=244+30+4=278, the
/// 30x30 box).
pub const EMOTE_BUTTON_RECT: [f32; 4] = [534.0, 278.0, 30.0, 30.0];

/// `DrawEmoteBubblesButton`'s live rect (`Main.cs:43512-43522`): the base
/// `(534, 278)` box, then `if (Main.ChestOrShopUIVisible) { num2 += 168;
/// num += 5; }` and `if (Main.editChest) { num2 += 24; }`. K1-1.
pub fn emote_button_rect(chest_or_shop: bool, edit_chest: bool) -> [f32; 4] {
    let (mut x, mut y) = (EMOTE_BUTTON_RECT[0], EMOTE_BUTTON_RECT[1]);
    if chest_or_shop {
        x += 5.0; // `num += 5` (`:43516`)
        y += 168.0; // `num2 += 168` (`:43514`)
    }
    if edit_chest {
        y += 24.0; // `num2 += 24` (`:43521`)
    }
    [x, y, EMOTE_BUTTON_RECT[2], EMOTE_BUTTON_RECT[3]]
}

/// `true` while the cursor is over the emote button (`:43526`'s
/// `rectangle.Contains` — half-open: left/top inclusive, right/bottom
/// excluded), in the live chest/shop/edit-shifted rect.
pub fn emote_button_hit(mouse: Vec2, chest_or_shop: bool, edit_chest: bool) -> bool {
    let r = emote_button_rect(chest_or_shop, edit_chest);
    super::in_rect(mouse, r)
}

/// The inventory button's base hover rect — `DrawBestiaryIcon`'s
/// `rectangle = new Rectangle(num, num2, 30, 30)` with the sheet-position
/// constants resolved (`Main.cs:43565-43566`: num=498, num2=244+30+4=278).
pub const BUTTON_RECT: [f32; 4] = [498.0, 278.0, 30.0, 30.0];

/// `DrawBestiaryIcon`'s live rect (`Main.cs:43567-43576`): the base
/// `(498, 278)` box with the same chest/shop + edit shift as the emote button
/// (`num += 5`, `num2 += 168`, `num2 += 24`). K1-1.
pub fn bestiary_button_rect(chest_or_shop: bool, edit_chest: bool) -> [f32; 4] {
    let (mut x, mut y) = (BUTTON_RECT[0], BUTTON_RECT[1]);
    if chest_or_shop {
        x += 5.0; // `num += 5` (`:43571`)
        y += 168.0; // `num2 += 168` (`:43569`)
    }
    if edit_chest {
        y += 24.0; // `num2 += 24` (`:43576`)
    }
    [x, y, BUTTON_RECT[2], BUTTON_RECT[3]]
}

/// `BuildPage`'s outer container (`UIBestiaryTest.cs:71-79`), resolved through
/// the layout pass (`UIElement.cs:306-322`) instead of by hand:
///
/// ```text
/// Width  (0, 0.875)   MaxWidth 900   MinWidth 700   (`:74-76`)
/// Top    180          Height (-220, 1)              HAlign 0.5   (`:77-79`)
/// ```
///
/// `800 + Utils.ToInt(true) * 100` is the C#'s 900/700 pair (`:72`), the
/// non-zero/zero-style modes' widths. The container's **height** is the source's
/// `screenH − 220` — the previous hand-written rect subtracted the 180 top a
/// second time (`screenH − 400`, 180 px short at the bottom); the layout pass is
/// the faithful form, so the panel now ends at `screenH − 40`.
pub fn panel_rect(screen: Vec2) -> [f32; 4] {
    uistate::resolve(
        super::state_root::root_rect([0.0, 0.0, screen.x, screen.y]), // the `UIState` root (`UIState.cs:9-11`)
        Style::px(0.0),                 // `Left` unset (`StyleDimension.Empty`)
        Style::px(180.0),               // `Top.Set(180f, 0f)` (`:77`)
        Style::new(0.0, 0.875),         // `Width.Set(0f, 0.875f)` (`:74`)
        Style::new(-220.0, 1.0),        // `Height.Set(-220f, 1f)` (`:78`)
        0.5,                            // `HAlign = 0.5f` (`:79`)
        0.0,                            // `VAlign` unset
        700.0,                          // `MinWidth` (`:76`)
        0.0,                            // `MinHeight` unset
        900.0,                          // `MaxWidth` (`:75`)
        [0.0; 4],                       // the container carries no padding
    )
}

/// The `Back` panel — `MakeExitButton` (`:368-383`): 50 px tall, bottom
/// -25, centred, `Width (-10, 0.5)` — `-10 + 0.5*panelW` (K6-18).
pub fn back_rect(panel: &[f32; 4]) -> [f32; 4] {
    let w = panel[2] * 0.5 - 10.0;
    [
        panel[0] + (panel[2] - w) * 0.5,
        panel[1] + panel[3] - 25.0 - 50.0,
        w,
        50.0,
    ]
}

/// The `GetDimensionsBasedOnParentDimensions` height clamp
/// (`UIElement.cs:317-322`): `Height.GetValue(parentH)` is clamped to
/// `MinHeight.GetValue(parentH)` (default `StyleDimension.Empty` = 0,
/// `:39`) and `MaxHeight.GetValue(parentH)` (default `StyleDimension.Fill`
/// = the parent height, `:35`): a derived height never goes below 0 or
/// above its parent. `MathHelper.Clamp` is `Math.Max(min, Math.Min(max,
/// value))` (`xna_clamp`): with a negative parent the min 0 wins.
fn clamp_child_height(value: f32, parent_h: f32) -> f32 {
    if value.is_nan() || parent_h.is_nan() {
        return f32::NAN;
    }
    let mut v = value;
    if v > parent_h {
        v = parent_h;
    }
    if v < 0.0 {
        v = 0.0;
    }
    v
}

/// The main `UIPanel` — `BuildPage` (`UIBestiaryTest.cs:81-87`):
/// `Width (0, 1)`, `Height (-90, 1)` inside the outer container, the
/// `(33, 43, 79) * 0.8` background. The port draws it as a flat quad (the
/// full-screen states' panel style). The height rides the UIElement clamp
/// (`UIElement.cs:319-322`, c2386): `panel[3] - 90` floored at 0.
pub fn inner_panel(panel: &[f32; 4]) -> [f32; 4] {
    let h = clamp_child_height(panel[3] - 90.0, panel[3]);
    [panel[0], panel[1], panel[2], h]
}

/// The panel's inner rect — `UIPanel`'s default 12 px padding with
/// `PaddingTop/Bottom -= 4` (`:86-87`): `(12, 8, 12, 8)`.
pub fn panel_inner(panel: &[f32; 4]) -> [f32; 4] {
    let p = inner_panel(panel);
    uistate::inner(p, [12.0, 8.0, 12.0, 8.0])
}

/// The top strip — `uIElement2` (`:88-96`): `Width (0, 1)`, `Height 24`,
/// `VAlign 0`, padding 0, inside the panel's inner rect.
pub fn top_strip(panel: &[f32; 4]) -> [f32; 4] {
    let inner = panel_inner(panel);
    // A08-0269 — `UIElement.cs:319-326`: Height 24 rides the clamp
    // `[MinHeight 0, MaxHeight fill = inner[3]]` before VAlign.
    let h = clamp_child_height(24.0, inner[3]);
    [inner[0], inner[1], inner[2], h]
}

/// The middle container — `uIElement3` (`:113-122`):
/// `Height (-24 - 6 - 20, 1)`, `VAlign 1`, `Top -20`, padding 0. The height
/// is clamped to `[0, inner[3]]` by the UIElement pass (`UIElement.cs:319-322`,
/// c2386).
pub fn middle_rect(panel: &[f32; 4]) -> [f32; 4] {
    let inner = panel_inner(panel);
    let h = clamp_child_height(inner[3] - 24.0 - 6.0 - 20.0, inner[3]);
    [inner[0], inner[1] + inner[3] - 20.0 - h, inner[2], h]
}

/// The bestiary space — `uIElement5` (`:132-140`):
/// `Width (-12 - 230, 1)` (the info page's 230 px,
/// `UIBestiaryEntryInfoPage.cs:30`), `Height (-4, 1)`, `VAlign 1`,
/// padding 0, inside the middle container. The grid fills it
/// (`UIBestiaryEntryGrid` ctor `:23-24`). The height is clamped to
/// `[0, mid[3]]` (`UIElement.cs:319-322`, c2386).
pub fn bestiary_space(panel: &[f32; 4]) -> [f32; 4] {
    let mid = middle_rect(panel);
    let h = clamp_child_height(mid[3] - 4.0, mid[3]);
    [mid[0], mid[1] + mid[3] - h, mid[2] - 12.0 - 230.0, h]
}

/// The info page's rect — `UIBestiaryEntryInfoPage` (`:97-101` +
/// `UIBestiaryEntryInfoPage.cs:30-31`): `Width 230`, `Height (12, 1)`,
/// `HAlign 1` inside the middle container (`:145`). The page is ALWAYS
/// present beside the grid; an empty selection leaves its list empty
/// (`FillInfoForEntry(null)`, `UIBestiaryTest.cs:498`; the method is
/// `UIBestiaryEntryInfoPage.cs:111-119`).
pub fn info_page_rect(panel: &[f32; 4]) -> [f32; 4] {
    let mid = middle_rect(panel);
    // `Height = (12, 1)` = parentH + 12, but `UIElement.MaxHeight` defaults
    // to Fill and the layout pass clamps to the parent (`UIElement.cs:313-316`),
    // so the source's real height is exactly `mid[3]` — the +12 is dead.
    [mid[0] + mid[2] - 230.0, mid[1], 230.0, mid[3]]
}

/// `GetEntriesToShow` (`UIBestiaryEntryGrid.cs:79-86`): the space divided
/// by 72 — no row growth, no minimum; the roster pages instead
/// (`OffsetLibraryByPages`). Zero-sized axes stay zero (the C# has no
/// `.max(1)` — an empty space shows no entries).
pub fn grid_metrics(rect: &[f32; 4]) -> (usize, usize) {
    ((rect[2] / CELL) as usize, (rect[3] / CELL) as usize)
}

/// The working-set slot under the cursor — the same fractional placement the
/// draw uses (`grid_cell_rect` / `FillBestiarySpaceWithEntries`, K6-1).
/// Returns the slot index `0..cols*rows`, NOT the entry index — the caller
/// maps it through the page start (`_atEntryIndex`) and the working set.
///
/// The cells are spread across the whole space (`Left = k/cols - 0.5 +
/// 0.5/cols`), not packed on a raw 72 px lattice, so a point in the gap
/// between two cells hits no button: `GetElementAt` returns the grid itself,
/// which carries no click handler (`UIBestiaryEntryGrid.cs:50-66`).
pub fn grid_slot_at(screen: Vec2, mouse: Vec2) -> Option<usize> {
    let panel = panel_rect(screen);
    let rect = bestiary_space(&panel);
    let (cols, rows) = grid_metrics(&rect);
    if cols == 0 || rows == 0 {
        return None;
    }
    for row in 0..rows {
        for col in 0..cols {
            let cell = grid_cell_rect(&rect, cols, rows, col, row);
            if super::in_rect(mouse, cell) {
                return Some(row * cols + col);
            }
        }
    }
    None
}

/// `UIBestiaryEntryGrid.GetRangeText` (`UIBestiaryEntryGrid.cs:87-93`):
/// `"{min(at + 1, last)}-{last} ({total})"` where
/// `last = min(total, at + capacity)`. The empty roster prints `"0-0 (0)"`
/// (`Math.Min(1, 0)` is 0).
pub fn grid_range_text(at: usize, capacity: usize, total: usize) -> String {
    let last = total.min(at + capacity);
    format!("{}-{} ({})", (at + 1).min(last), last, total)
}

/// `UIBestiaryEntryGrid.FixBestiaryRange` (`UIBestiaryEntryGrid.cs:116-123`):
/// `Utils.Clamp(at + offset, 0, max(0, total - capacity))` — the page index
/// never runs past the last full page, and a roster smaller than one page
/// pins to 0. `OffsetLibraryByPages` (`:103-107`) passes
/// `pages * capacity` as the offset.
pub fn fix_grid_range(at: usize, offset: i64, capacity: usize, total: usize) -> usize {
    let max = total.saturating_sub(capacity);
    (at as i64 + offset).clamp(0, max as i64) as usize
}

// --- The element classes' missing pure halves (W4-d81 census rows 7-9) ---------
//
// The grid draw/hit/range/clamp are pre-landed above; the card draw
// (`draw_card`) covers the ctor's layer stack. These port the remaining
// stateless pieces the screens adopt later (the 18b convention).

/// `UIBestiaryEntryGrid.OffsetLibraryByPages` (`UIBestiaryEntryGrid.cs:103-107`):
/// the page buttons pass `howManyPages * maxEntriesToHave` to `OffsetLibrary`
/// (`:109-114`), which clamps through `FixBestiaryRange` and refills.
pub fn offset_library_by_pages(at: usize, pages: i64, capacity: usize, total: usize) -> usize {
    fix_grid_range(at, pages * capacity as i64, capacity, total)
}

/// `FillBestiarySpaceWithEntries`' cell placement
/// (`UIBestiaryEntryGrid.cs:50-66`): the button is 72x72, `HAlign/VAlign 0.5`,
/// `Left (0, k/cols - 0.5 + 0.5/cols)`, `Top (0, j/rows - 0.5 + 0.5/rows)` —
/// the fractional offsets centre the lattice inside the grid rect even when
/// the space is not a whole multiple of 72. The draw (`draw_grid`) and the
/// hit test (`grid_slot_at`) both use this same placement (K6-1).
pub fn grid_cell_rect(
    rect: &[f32; 4],
    cols: usize,
    rows: usize,
    col: usize,
    row: usize,
) -> [f32; 4] {
    let num3 = 0.5 / cols as f32; // `:51`
    let num4 = 0.5 / rows as f32; // `:52`
    let left_pct = col as f32 / cols as f32 - 0.5 + num3; // `:65`
    let top_pct = row as f32 / rows as f32 - 0.5 + num4; // `:66`
    [
        rect[0] + (rect[2] - CELL) * 0.5 + left_pct * rect[2],
        rect[1] + (rect[3] - CELL) * 0.5 + top_pct * rect[3],
        CELL,
        CELL,
    ]
}

/// `UIBestiaryEntryButton`'s border layer order (`MouseOver`/`MouseOut`,
/// `UIBestiaryEntryButton.cs:150-169`): hovered draws `Slot_Front` then
/// `Slot_Selection` (the overlay is removed, `:153-157`); idle draws
/// `Slot_Overlay` then `Slot_Front` (no glow, `:163-167`). Returns
/// `(draw_overlay, draw_glow)`. The pretty-portrait ctor removes the overlay
/// outright (`:93-96`). The current `draw_card` keeps the overlay under the
/// hover stack — a documented deviation until the adoption.
pub fn entry_button_border_layers(hovered: bool, pretty_portrait: bool) -> (bool, bool) {
    if pretty_portrait {
        return (false, false); // `:93-96` — the overlay never draws
    }
    if hovered {
        (false, true) // `:153-157`
    } else {
        (true, false) // `:163-167`
    }
}

/// `TryGettingBackgroundImageProvider` (`UIBestiaryEntryButton.cs:104-129`):
/// the first preference-matched provider with a non-null background image
/// wins (`:112-119`); failing that, the first provider with one in entry
/// order (`:120-127`). The port models each provider as
/// `(matches_a_preference, has_image)`; the bestiary entries carry no
/// background providers yet (the pretty-portrait backgrounds defer).
#[allow(dead_code)] // no background providers on the port's entries yet
pub fn pick_background_provider(providers: &[(bool, bool)]) -> Option<usize> {
    for (i, &(matched, has_image)) in providers.iter().enumerate() {
        if matched && has_image {
            return Some(i); // `:112-119`
        }
    }
    for (i, &(_, has_image)) in providers.iter().enumerate() {
        if has_image {
            return Some(i); // `:120-127`
        }
    }
    None // `:128`
}

/// `TryGettingDisplayIndex` (`UIBestiaryEntryButton.cs:131-140`): the first
/// `IBestiaryEntryDisplayIndex` in `entry.Info` supplies the corner number
/// (`None` = no number drawn, `:61-70`). The port's `draw_card` prints
/// `NpcBestiarySortingId` (`bestiary_filter::sorting_id`), the same value
/// (`NPCNetIdBestiaryInfoElement.cs:10`); this is the source's lookup shape.
pub fn first_display_index(info_display_indices: &[Option<i32>]) -> Option<i32> {
    info_display_indices.iter().find_map(|x| *x) // `FirstOrDefault` (`:134`)
}

// --- the biome portrait backdrops (W4-e23 remainder) ----------------------------

/// The world-evil preference rows (`BestiaryDatabaseNPCsPopulator.cs:546`/
/// `:548`): the Desert Djinn 533 and the Tomb Crawler 529 wrap a
/// `BestiaryPortraitBackgroundBasedOnWorldEvilProviderPreferenceInfoElement`
/// (CorruptUndergroundDesert, CrimsonUndergroundDesert) instead of the plain
/// preference wrap. `Matches` picks the corrupt provider when
/// `!WorldGen.crimson`, the crimson one otherwise
/// (`BestiaryPortraitBackgroundBasedOnWorldEvilProviderPreferenceInfoElement.cs:22-29`).
/// The port passes the flag through [`portrait_backdrop_for_evil`]; the plain
/// [`portrait_backdrop`] entry point keeps the `WorldGen.crimson == false`
/// corrupt default for call sites that do not thread the world state yet.
///
/// NOTE: the two wraps are materialized by `tools/gen_bestiary_tags.py` in
/// `bestiary_tags::WORLD_EVIL_PREFERENCE` (`(net id, corrupt tag id, crimson
/// tag id)`, parsed from `ModifyEntriesThatNeedIt:546`/`:548`) — a DIFFERENT
/// Info object from the spawn-condition tags, so the world-evil arm is
/// matched by tag id, not by the `preferred` flag.

/// The Moon Lord's own background provider
/// (`MoonLordPortraitBackgroundProviderBestiaryInfoElement.cs:10-18`, added
/// at `BestiaryDatabaseNPCsPopulator.cs:551`): `MapBG1` at `Color.Black`.
/// It is a plain (non-preferred) provider appended last, so it supplies the
/// portrait COLOR even when a preferred tag won the image
/// (`NPCPortraitInfoElement.cs:71-75`).
const MOON_LORD_NET_ID: i32 = 398;

/// The portrait backdrop pick (`NPCPortraitInfoElement.ProvideUIElement`,
/// `NPCPortraitInfoElement.cs:36-84`): the first PREFERENCE-matched provider
/// with a background image wins the image (`:43-57`); failing that the LAST
/// provider with one in entry order (`:58-70`, no null guard, so every one
/// overwrites). The portrait COLOR is the LAST provider (in entry order)
/// that carries a `GetBackgroundColor`, regardless of which image won
/// (`:71-75`) — White when none does.
/// Returns `(sheet_name, tint)`; `None` when the entry draws no backdrop
/// image (the grid card then keeps its `Slot_Back` plate, the info page its
/// flat panel — only `UIBestiaryEntryButton.cs:40` appends that plate).
///
/// The port's providers are the entry's tag rows (the generated
/// `bestiary_tags` bg/bg_color data) plus the Moon Lord's own provider; the
/// preference wraps are the `preferred` flags (and the two world-evil rows).
/// The decorative overlays (`Visuals.*`) and the `SpawnConditionBestiaryOverlayInfoElement`
/// rows carry no background image and are skipped here (the overlay draw is
/// a separate, still-deferred layer — `UIBestiaryNPCEntryPortrait.cs:42-55`).
pub fn portrait_backdrop(net_id: i32) -> Option<(&'static str, [u8; 4])> {
    portrait_backdrop_for_evil(net_id, false)
}

/// [`portrait_backdrop`] with the world-evil flag (`WorldGen.crimson`): the
/// Desert Djinn 533 / Tomb Crawler 529 pick the crimson underground-desert
/// provider (tag 35, MapBG41) when `crimson` is true, the corrupt one
/// (tag 30, MapBG40) otherwise
/// (`BestiaryPortraitBackgroundBasedOnWorldEvilProviderPreferenceInfoElement.cs:22-29`).
pub fn portrait_backdrop_for_evil(net_id: i32, crimson: bool) -> Option<(&'static str, [u8; 4])> {
    let tags = crate::bestiary_tags::entry_tags(net_id);
    // The preference-matched tag ids, in entry order. A plain `preferred`
    // row matches its own tag; a world-evil row matches the world's arm.
    let evil = crate::bestiary_tags::WORLD_EVIL_PREFERENCE
        .iter()
        .find(|&&(id, _, _)| id == net_id);
    let matched = |t: &crate::bestiary_tags::EntryTag| -> bool {
        if let Some(&(_, corrupt, crimson_tag)) = evil {
            // `BestiaryPortraitBackgroundBasedOnWorldEvilProviderPreferenceInfoElement`
            // `Matches`: `WorldGen.crimson` → the crimson provider, else the
            // corrupt one. The generated wrap is a separate object, so match
            // the arm's tag id directly — the plain-wrap `preferred` flag
            // never marks it.
            t.tag == if crimson { crimson_tag } else { corrupt }
        } else {
            t.preferred
        }
    };
    // Pass 1: the first matched provider with an image (`:43-57`).
    let mut image: Option<&'static str> = None;
    for t in tags {
        if matched(t) {
            if let Some(bg) = crate::bestiary_tags::TAGS[t.tag as usize].bg {
                image = Some(bg);
                break;
            }
        }
    }
    let matched_won = image.is_some();
    // Pass 2: every provider in entry order (`:58-76`): null images are
    // skipped (`continue`, `:63-66`), the LAST non-null image wins only when
    // no preference-matched provider won (`if (!flag2)`, `:67-70` — `flag2`
    // is set only by pass 1 and never inside this loop), and the LAST
    // non-null background color wins across all image providers (`:71-75`,
    // even after a preference match in pass 1 set the color).
    let mut color: Option<[u8; 4]> = None;
    for t in tags {
        let def = &crate::bestiary_tags::TAGS[t.tag as usize];
        if let Some(bg) = def.bg {
            if !matched_won {
                image = Some(bg);
            }
            if let Some(c) = def.bg_color {
                color = Some(c);
            }
        }
    }
    // The Moon Lord's own provider (appended last, `:639`): MapBG1 + Black.
    if net_id == MOON_LORD_NET_ID {
        if !matched_won {
            image = Some("MapBG1");
        }
        color = Some([0, 0, 0, 255]); // `GetBackgroundColor` = Color.Black
    }
    image.map(|sheet| (sheet, color.unwrap_or([255, 255, 255, 255])))
}

/// `NPCPortraitInfoElement.cs:35-84`: `bool flag = info.UnlockState >
/// NotKnownAtAll_0;` guards the WHOLE backdrop/overlay construction. At tier
/// 0 the portrait element is built with a null background and an empty
/// overlay list (`:85`), so only `UIBestiaryEntryIcon`'s `Icon_Locked` draws
/// inside the bare portrait element (the page panel; the grid card's
/// `Slot_Back` comes from `UIBestiaryEntryButton.cs:40`). Returns
/// `(backdrop, overlays)`.
fn portrait_decorations(
    net_id: i32,
    state: UnlockState,
    crimson: bool,
) -> (
    Option<(&'static str, [u8; 4])>,
    Vec<(&'static str, Option<[u8; 4]>)>,
) {
    if !state.known() {
        return (None, Vec::new());
    }
    // `WorldGen.crimson` picks the desert world-evil arm
    // (`BestiaryPortraitBackgroundBasedOnWorldEvilProviderPreferenceInfoElement.
    // cs:22-28`, a11-best-07-1).
    let backdrop = if crimson {
        portrait_backdrop_for_evil(net_id, true)
    } else {
        // `portrait_backdrop` is the `WorldGen.crimson == false` form (the
        // same function at `false`).
        portrait_backdrop(net_id)
    };
    (backdrop, portrait_overlays(net_id, crimson))
}

/// `UIBestiaryEntryIcon`'s hover gate (`UIBestiaryEntryIcon.cs:38`, `:52`):
/// `IsMouseHovering || ForceHover` — the button's `MouseOver` sets
/// `ForceHover` on its icon (`UIBestiaryEntryButton.cs:158`/`:168`) because
/// the icon itself ignores mouse interaction (`:24`).
pub fn icon_is_hovered(is_mouse_hovering: bool, force_hover: bool) -> bool {
    is_mouse_hovering || force_hover
}

/// The icon's walk gate (`UnlockableNPCEntryIcon.cs:100-109`): without a
/// `Frame` override, a portrait OR hovered icon runs
/// `velocity.X = direction * Velocity` + `FindFrame` (the walk cycle); with
/// one, the frame pins to `frame.Height * num` (`:105-109`). The port's
/// immediate draw rests on frame 0 (no NPC cache to simulate — the documented
/// deviation); this pins the gate for the animation's landing.
pub fn icon_walks(frame_override: Option<i32>, is_portrait: bool, is_hovered: bool) -> bool {
    frame_override.is_none() && (is_portrait || is_hovered) // `:100`
}

// --- UIBestiaryEntryInfoPage (W4-d81 census row 10) ------------------------------
//
// The port's info page draws its rows directly (`draw_info_page`); these port
// the C# page's list-building state machine for the adoption.

/// The ctor's panel colours (`UIBestiaryEntryInfoPage.cs:33-34`): border
/// `(89, 116, 213)`, background `(73, 94, 171)` — no opacity multiply (the
/// power strip's 0.9 pair is a different panel).
pub fn info_page_colors() -> ([u8; 4], [u8; 4]) {
    ([89, 116, 213, 255], [73, 94, 171, 255])
}

/// The ctor's list insets (`UIBestiaryEntryInfoPage.cs:40-45`):
/// `SetPadding(2)` with `PaddingTop/Bottom 4`, `ListPadding 4`. Returns
/// `(left, top, right, bottom, list_padding)`.
pub const INFO_PAGE_LIST_PADDING: [f32; 5] = [2.0, 4.0, 2.0, 4.0, 4.0];

/// The scrollbar's box (`UIBestiaryEntryInfoPage.cs:47-52`): `Height (-20, 1)`,
/// `HAlign 1`, `VAlign 0.5`, `Left (-6, 0)` inside the 230 px page — 20 px
/// shorter than the page, centred vertically, 6 px in from the right edge.
pub fn info_page_scrollbar_rect(page: [f32; 4], scrollbar_w: f32) -> [f32; 4] {
    // A08-0269 — `UIElement.cs:319-326`: `Height (-20, 1)` = `page[3] - 20`
    // clamped to `[0, page[3]]` before the VAlign 0.5 centred placement.
    let h = clamp_child_height(page[3] - 20.0, page[3]);
    [
        page[0] + page[2] - scrollbar_w - 6.0,
        page[1] + (page[3] - h) * 0.5,
        scrollbar_w,
        h,
    ]
}

/// `UpdateScrollbar` (`UIBestiaryEntryInfoPage.cs:59-65`):
/// `ViewPosition -= scrollWheelValue`.
pub fn info_page_scroll(view_position: f32, wheel: f32) -> f32 {
    view_position - wheel
}

/// `UIList.RecalculateChildren`' row stack (`UIList.cs:118-130`): each row
/// sits at the running height, `ListPadding` between rows (a single row
/// takes no padding, `:124`). Returns `(row_tops, total_height)` — the
/// total is `UIList.GetTotalHeight` (`:65-68`), the scrollbar's
/// `maxViewSize` (`UIList.UpdateScrollbar:132-139`).
pub fn info_page_row_layout(heights: &[f32], list_padding: f32) -> (Vec<f32>, f32) {
    let mut tops = Vec::with_capacity(heights.len());
    let mut y = 0.0;
    for (i, &h) in heights.iter().enumerate() {
        tops.push(y);
        let pad = if heights.len() == 1 { 0.0 } else { list_padding }; // `:124`
        y += h + pad; // `:127`
    }
    (tops, y)
}

/// The info page's list view height — the page's inner height after the
/// `(2, 4, 2, 4)` list padding (`UIBestiaryEntryInfoPage.cs:40-42`): the
/// scrollbar's `viewSize` (`UIList.UpdateScrollbar` reads
/// `GetInnerDimensions().Height`, `UIList.cs:136`).
pub fn info_page_view_height(page: [f32; 4]) -> f32 {
    page[3] - INFO_PAGE_LIST_PADDING[1] - INFO_PAGE_LIST_PADDING[3]
}

/// `UIScrollbar.SetView` (`UIScrollbar.cs:72-78`): the view clamps into
/// `[0, maxViewSize]`, the position into `[0, maxViewSize - viewSize]`.
/// Returns `(view, position)`.
pub fn info_page_set_view(view: f32, max_view: f32, position: f32) -> (f32, f32) {
    let view = view.clamp(0.0, max_view); // `:74`
    let position = position.clamp(0.0, max_view - view); // `:75`
    (view, position)
}

/// The info-page scrollbar's press (`UIScrollbar.LeftMouseDown`,
/// `UIScrollbar.cs:127-145`) — the shared [`super::panel`] helpers over
/// the page's bar rect. Returns `(new position, drag latch)`; `None` when
/// the press is off the bar. The bar is always attached (`CheckScrollBar`
/// forces `canScroll`, `:95`), so there is no detach gate here.
pub fn info_page_scrollbar_press(
    bar: [f32; 4],
    view: f32,
    max_view: f32,
    position: f32,
    mouse: Vec2,
) -> Option<(f32, Option<f32>)> {
    if !super::in_rect(mouse, bar) {
        return None;
    }
    let handle = super::panel::scrollbar_handle_at(bar, view, max_view, position);
    if super::in_rect(mouse, handle) {
        Some((position, Some(mouse.y - handle[1]))) // `:134-135`
    } else {
        Some((
            super::panel::scrollbar_jump_value(bar, view, max_view, handle[3], mouse.y),
            None,
        )) // `:137-141`
    }
}

/// `CheckScrollBar` (`UIBestiaryEntryInfoPage.cs:90-109`): the C# reads
/// `bool canScroll = _scrollbar.CanScroll;` and immediately overwrites it
/// `canScroll = true;` (`:94-95`), so the detach arm (`attached && !canScroll`,
/// `:96-101`) is dead: the list is always attached and its width always
/// `(-20, 1)` (`:102-107`). `_attached` is the carried
/// `_isScrollbarAttached` state; both values land on `(true, -20.0)`.
/// Returns `(attached, list_width_px_offset)`.
pub fn info_page_check_scrollbar(_attached: bool) -> (bool, f32) {
    (true, -20.0) // `:95`, `:102-107`
}

/// `BestiaryInfoCategory` (`UIBestiaryEntryInfoPage.cs:11-20`) — the group
/// order `AddInfoToList` sorts by (`orderby x.Key`, `:131-133`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[allow(dead_code)] // the immediate draw pins its own row order
pub enum BestiaryInfoCategory {
    Nameplate,
    Portrait,
    FlavorText,
    Stats,
    ItemsFromCatchingNpc,
    ItemsFromDrops,
    Misc,
}

/// `GetBestiaryInfoCategory` (`UIBestiaryEntryInfoPage.cs:174-201`): the
/// element-type dispatch, in C# if-order. The port models the element kinds
/// as this enum's input tags (the info-element trait system is not ported).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)] // the immediate draw pins its own row order
pub enum BestiaryInfoElementKind {
    NpcPortrait,
    FlavorText,
    NamePlate,
    ItemFromCatchingNpc,
    ItemDrop,
    NpcStatsReport,
    NpcKillCounter,
    Other,
}

/// The category dispatch (`:174-201`).
#[allow(dead_code)] // the immediate draw pins its own row order
pub fn bestiary_info_category(kind: BestiaryInfoElementKind) -> BestiaryInfoCategory {
    use BestiaryInfoCategory as C;
    use BestiaryInfoElementKind as K;
    match kind {
        K::NpcPortrait => C::Portrait,                     // `:176-179`
        K::FlavorText => C::FlavorText,                    // `:180-183`
        K::NamePlate => C::Nameplate,                      // `:184-187`
        K::ItemFromCatchingNpc => C::ItemsFromCatchingNpc, // `:188-191`
        K::ItemDrop => C::ItemsFromDrops,                  // `:192-195`
        K::NpcStatsReport | K::NpcKillCounter => C::Stats, // `:196-199`
        K::Other => C::Misc,                               // `:200`
    }
}

/// `AddInfoToList`'s ordering (`UIBestiaryEntryInfoPage.cs:128-163`): group by
/// category (ascending), within a group order by `OrderPriority` DESCENDING
/// (`GetIndividualElementPriority`, `:165-172` — 0 for non-prioritized
/// elements; `OrderByDescending` is stable, so ties keep entry order). A
/// separator follows every non-empty group (`:151-160`) except the last
/// (`_list.Remove(item)`, `:162`). Input: `(kind, priority, produced_a_row)`
/// per info element in entry order; output: the row indices in draw order
/// plus the separator cut positions: a separator is inserted before
/// `order[separators[k]]` (the C# appends it right after the group,
/// `UIBestiaryEntryInfoPage.cs:158`).
#[allow(dead_code)] // the immediate draw pins its own row order
pub fn info_page_row_order(
    elements: &[(BestiaryInfoElementKind, f32, bool)],
) -> (Vec<usize>, Vec<usize>) {
    let mut groups: Vec<(BestiaryInfoCategory, Vec<usize>)> = Vec::new();
    for (i, &(kind, _, produced)) in elements.iter().enumerate() {
        if !produced {
            continue; // `ProvideUIElement` returned null (`:144-149`)
        }
        let cat = bestiary_info_category(kind);
        match groups.iter_mut().find(|(c, _)| *c == cat) {
            Some((_, rows)) => rows.push(i),
            None => groups.push((cat, vec![i])),
        }
    }
    groups.sort_by_key(|(c, _)| *c); // `orderby x.Key` (`:132`)
    let mut order = Vec::new();
    let mut separators = Vec::new();
    let n_groups = groups.len();
    for (g, (_, rows)) in groups.into_iter().enumerate() {
        // Stable descending priority (`:142`).
        let mut rows = rows;
        rows.sort_by(|&a, &b| elements[b].1.partial_cmp(&elements[a].1).unwrap());
        order.extend(rows);
        if g + 1 < n_groups {
            separators.push(order.len()); // the separator after this group
        }
    }
    (order, separators)
}

// --- UIBestiaryFilteringOptionsGrid (W4-d81 census row 11) -----------------------

/// `GetDisplaySettings` (`UIBestiaryFilteringOptionsGrid.cs:159-173`): the
/// 32x32 buttons on a 34 px pitch (`num = 2`), `perRow` hard-overwritten to
/// 12 (`:167` — the sqrt walk is dead), `howManyRows = ceil(count / 12)`,
/// the offsets hard-overwritten to 6 (`:171-172` — the centring walk dead).
/// Returns `(per_row, rows, offset_left, offset_top)`.
pub fn filter_grid_display_settings(count: usize) -> (usize, usize, f32, f32) {
    let per_row = 12usize; // `:167`
    let rows = count.div_ceil(per_row); // `:168`
    (per_row, rows, 6.0, 6.0) // `:171-172`
}

/// `BuildContainer`'s panel size (`UIBestiaryFilteringOptionsGrid.cs:46-56`):
/// `Width = perRow * 34 + 10`, `Height = rows * 34 + 10`, `HAlign 1`,
/// border/background the power-strip pair `(89,116,213)*0.9` /
/// `(73,94,171)*0.9`. Returns `(width, height)`.
pub fn filter_grid_container_size(count: usize) -> [f32; 2] {
    let (per_row, rows, _, _) = filter_grid_display_settings(count);
    [per_row as f32 * 34.0 + 10.0, rows as f32 * 34.0 + 10.0]
}

/// Filter button `i`'s top-left inside the container
/// (`UIBestiaryFilteringOptionsGrid.cs:90-102`):
/// `Top = 6 + (i / 12) * 34`, `Left = 6 + (i % 12) * 34`.
pub fn filter_button_top_left(i: usize) -> [f32; 2] {
    let (_, _, left, top) = filter_grid_display_settings(0);
    [left + (i % 12) as f32 * 34.0, top + (i / 12) as f32 * 34.0]
}

/// `UpdateButtonSelections` (`UIBestiaryFilteringOptionsGrid.cs:175-190`):
/// active filters take `(152, 175, 235)` at opacity 1, inactive the
/// `InventoryDefaultColor` at 0.7; `SetCurrentOption(active ? i : -1)` drives
/// `IsSelected`. Returns `(color, opacity, current_option)`.
pub fn filter_button_selection(active: bool, option: i32) -> ([u8; 4], f32, i32) {
    if active {
        ([152, 175, 235, 255], 1.0, option) // `:181-184`
    } else {
        (uistate::INVENTORY_DEFAULT_COLOR, 0.7, -1) // `:185-188`
    }
}

/// `GetIsFilterAvailableForEntries` (`UIBestiaryFilteringOptionsGrid.cs:192-207`):
/// `ForcedDisplay` wins when set (`:194-198`); else any entry that fits the
/// filter AND is known past tier 0 (`:199-205`). The port models the test
/// list as `(fits, unlock_state_above_zero)` pairs.
pub fn filter_is_available(forced: Option<bool>, tests: &[(bool, bool)]) -> bool {
    if let Some(f) = forced {
        return f; // `:194-198`
    }
    tests.iter().any(|&(fits, known)| fits && known) // `:199-206`
}

/// The unavailable button's state (`UIBestiaryFilteringOptionsGrid.cs:118-146`):
/// option `-2`, `FadeFromBlack = 0.5`, the `Icon_Tags_Shadow` frame
/// `(16, 5, col 0, row 4)` at `White * 0.2`; the filter is removed from
/// `ActiveFilters` (`:120`). Returns `(option, fade_from_black, icon_tint)`.
pub fn unavailable_filter_button() -> (i32, f32, [u8; 4]) {
    (-2, 0.5, super::color::mul([255, 255, 255, 255], 0.2))
}

// --- UIBestiaryInfoItemLine (W4-d81 census row 12) -------------------------------
//
// `drop_rate_text` above ports `GetDropInfo`'s rate column; these are the
// line's remaining halves.

/// The ctor's geometry (`UIBestiaryInfoItemLine.cs:26-31`): `Width (-14, 1)`,
/// `Height 32`, `Left 5`, `PaddingLeft/Right 10`, `SetPadding(0)` first.
/// Returns the line rect inside the list's content box.
pub fn info_item_line_rect(content: [f32; 4]) -> [f32; 4] {
    [content[0] + 5.0, content[1], content[2] - 14.0, 32.0]
}

/// The locked line's icon (`UIBestiaryInfoItemLine.cs:36-55`): below tier 3
/// the whole line is the `Icon_Locked` texture at `ImageScale 0.55`, centred
/// (`HAlign/VAlign 0.5` in a full-size container). Returns the drawn rect for
/// a texture of `tex_size` centred in `line`.
pub fn info_item_locked_icon_rect(line: [f32; 4], tex_size: [f32; 2]) -> [f32; 4] {
    let (w, h) = (tex_size[0] * 0.55, tex_size[1] * 0.55);
    [
        line[0] + (line[2] - w) * 0.5,
        line[1] + (line[3] - h) * 0.5,
        w,
        h,
    ]
}

/// The unlocked line's `UIItemIcon` box (`UIBestiaryInfoItemLine.cs:57-63`):
/// a 32x32 box at `HAlign 0`, `Left 4` inside the row's 10 px padding, so
/// `line.x + 14` from the row's edge. `DrawItemIcon` centres the item
/// texture in this box (scale 1, the 32 px size limit).
pub fn info_item_icon_rect(line: [f32; 4]) -> [f32; 4] {
    [line[0] + 10.0 + 4.0, line[1], 32.0, 32.0]
}

/// The unlocked line's rate text position (`UIBestiaryInfoItemLine.cs:66-75`
/// + `UITextPanel.TextDrawPosition`): the draw-panel-less `UITextPanel` is
/// `HAlign 1`, `Top -4`, with the default 12 px padding inside the row's
/// 10 px padding — the text's right edge sits at `line.right - 22` and its
/// top at `line.y + 8 - 2*textScale`. Returns the text's top-left.
pub fn info_item_rate_pos(line: [f32; 4], text_w: f32, text_scale: f32) -> [f32; 2] {
    [
        line[0] + line[2] - 22.0 - text_w,
        line[1] + 8.0 - 2.0 * text_scale,
    ]
}

/// The border colour pair (`UIBestiaryInfoItemLine.cs:34`, `MouseOver`/
/// `MouseOut` `:161-170`): idle `(89, 116, 213)`, hovered
/// `Colors.FancyUIFatButtonMouseOver`. The C# `MouseOver` handler also fires
/// sound 12 (`:163`); `BestiaryHoverSounds::info_row` + `tick_info_row`
/// (`ui/bestiary_hover.rs:72-80`) implement that edge and the frame tick feeds
/// the hovered row through `info_page_hovered_row` (`app/frame/world.rs:72-99`).
pub fn info_item_line_border(hovered: bool) -> [u8; 4] {
    if hovered {
        uistate::FANCY_UI_FAT_BUTTON_MOUSE_OVER // `:164`
    } else {
        [89, 116, 213, 255] // `:34`/`:169`
    }
}

/// `SetBestiaryNotesOnItemCache` (`UIBestiaryInfoItemLine.cs:140-158`): the
/// non-null, non-whitespace condition descriptions joined with `"\n"`; a
/// null condition list leaves the notes untouched (the port returns the
/// empty string — the C# `string.Join` over an empty list is `""` too).
/// The result rides the line's display item (`Item.BestiaryNotes`) into
/// the hover tooltip (`Main.cs:21334-21342` — `tooltip::bestiary_note_rows`).
pub fn bestiary_notes(conditions: &[Option<&str>]) -> String {
    let mut list = Vec::new();
    for c in conditions {
        if let Some(desc) = c {
            if !desc.trim().is_empty() {
                list.push(*desc); // `:149-155`
            }
        }
    }
    list.join("\n") // `:155`
}

/// `DrawSelf`'s hover gate (`UIBestiaryInfoItemLine.cs:112-119`): the item
/// tooltip (`Main.HoverItem`, `:121-126`) shows only while hovered AND the
/// line is not the locked variant (`_hideMouseOver`, `:38` — set below
/// tier 3). The W4-e23 final phase wires it: the drop-row draw feeds
/// `draw_item_tooltip` through this gate (the f28c compose contract's
/// writer half — `HoverFlags.bestiary_notes`' source).
pub fn info_item_shows_tooltip(hovered: bool, hide_mouse_over: bool) -> bool {
    hovered && !hide_mouse_over
}

// --- UIBestiaryInfoLine (W4-d81 census row 13) -----------------------------------
//
// `compare_manual_order` (elements.rs, batch 1) ports `CompareTo` (`:92-99`).

/// `SetText` (`UIBestiaryInfoLine.cs:73-81`): the measured size is
/// `(MouseText.MeasureString(text).X, 16) * textScale`; the element's
/// `MinWidth/MinHeight` are the size plus the padding pair. Returns
/// `(text_size, min_width, min_height)` for a measured text width and the
/// four paddings.
#[allow(dead_code)] // the immediate stat rows keep their own pitch
pub fn info_line_text_size(
    measured_w: f32,
    text_scale: f32,
    padding: [f32; 4],
) -> ([f32; 2], f32, f32) {
    let size = [measured_w * text_scale, 16.0 * text_scale]; // `:75`
    (
        size,
        size[0] + padding[0] + padding[2], // `MinWidth` (`:79`)
        size[1] + padding[1] + padding[3], // `MinHeight` (`:80`)
    )
}

/// `DrawSelf`'s text position (`UIBestiaryInfoLine.cs:83-90`):
/// `pos = inner.Position()`, `Y -= 2 * textScale`, `X += (inner.Width -
/// textSize.X) * 0.5` — the line centres its text horizontally and rides
/// 2 px up per scale unit.
#[allow(dead_code)] // the immediate stat rows keep their own placement
pub fn info_line_text_pos(inner: [f32; 4], text_size: [f32; 2], text_scale: f32) -> [f32; 2] {
    [
        inner[0] + (inner[2] - text_size[0]) * 0.5, // `:88`
        inner[1] - 2.0 * text_scale,                // `:87`
    ]
}

// --- UIBestiaryNPCEntryPortrait (W4-d81 census row 14) ---------------------------
//
// The info-page portrait card (`draw_info_page`) draws the C# element's
// 193x112 geometry (W4-e23 adopted it).

/// The ctor's size (`UIBestiaryNPCEntryPortrait.cs:17-18`): 193x112,
/// `SetPadding(0)`.
pub const NPC_PORTRAIT_SIZE: [f32; 2] = [193.0, 112.0];

/// The inner container (`UIBestiaryNPCEntryPortrait.cs:20-28`):
/// `Width/Height (-4, 1)`, centred, `OverflowHidden` — the same 2 px inset
/// box the entry button uses, over the 193x112 card.
pub fn npc_portrait_inner(card: [f32; 4]) -> [f32; 4] {
    [card[0] + 2.0, card[1] + 2.0, card[2] - 4.0, card[3] - 4.0]
}

/// The overlay tint fallback (`UIBestiaryNPCEntryPortrait.cs:53`): an
/// overlay without its own colour takes `Color.Lerp(Color.White,
/// portraitColor, 0.5)` — the XNA byte-space lerp (`ui/color.rs::lerp`,
/// `(byte)(a + (b - a) * amount)`; c2388).
pub fn npc_portrait_overlay_color(
    overlay_color: Option<[u8; 4]>,
    portrait_color: [u8; 4],
) -> [u8; 4] {
    overlay_color.unwrap_or_else(|| {
        super::color::lerp([255, 255, 255, 255], portrait_color, 0.5)
    })
}

/// The portrait's decorative overlays (`NPCPortraitInfoElement.cs:77-83`):
/// while NO preference-matched provider won the background image (`!flag2`,
/// `:77`), every `IBestiaryBackgroundOverlayAndColorProvider` in entry order
/// with a non-null overlay image joins the list, then `OrderBy` the
/// `DisplayPriority` (`:82-83`, `GetSortingValueForElement:97-104` — a stable
/// ascending sort, ties keep entry order). The port's providers are the
/// tag rows' overlay columns (the decorations pass's Visuals rows +
/// Events.Sandstorm); the Visuals rows all carry priority 1, Sandstorm 0.
/// Returns `(sheet_name, overlay_color)` pairs in draw order; the color's
/// `None` rides [`npc_portrait_overlay_color`]'s Lerp fallback at the draw.
pub fn portrait_overlays(net_id: i32, crimson: bool) -> Vec<(&'static str, Option<[u8; 4]>)> {
    let tags = crate::bestiary_tags::entry_tags(net_id);
    // `flag2` — a preference-matched provider with an image won (`:43-57`),
    // the same pass-1 pick `portrait_backdrop` runs.
    let evil = crate::bestiary_tags::WORLD_EVIL_PREFERENCE
        .iter()
        .find(|&&(id, _, _)| id == net_id);
    let matched_won = tags.iter().any(|t| {
        // A08-0270 — the generated world-evil wrap matches by tag id (it is a
        // separate Info object, not a `preferred` row), and `Matches`
        // (`BestiaryPortraitBackgroundBasedOnWorldEvilProviderPreferenceInfoElement.cs:22-29`)
        // picks the crimson arm when `WorldGen.crimson` is set.
        let matched = if let Some(&(_, corrupt, crimson_tag)) = evil {
            t.tag == if crimson { crimson_tag } else { corrupt }
        } else {
            t.preferred
        };
        matched && crate::bestiary_tags::TAGS[t.tag as usize].bg.is_some()
    });
    if matched_won {
        return Vec::new(); // `:77` — the overlays only ride the fallback arm
    }
    let mut list: Vec<(f32, usize, &'static str, Option<[u8; 4]>)> = Vec::new();
    for (i, t) in tags.iter().enumerate() {
        let def = &crate::bestiary_tags::TAGS[t.tag as usize];
        if let Some(overlay) = def.overlay {
            list.push((def.display_priority, i, overlay, def.overlay_color));
        }
    }
    // `OrderBy` is stable (`:82`); the entry-order index breaks ties.
    list.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap().then(a.1.cmp(&b.1)));
    list.into_iter().map(|(_, _, s, c)| (s, c)).collect()
}

// --- UIBestiarySortingOptionsGrid (W4-d81 census row 15) -------------------------

/// `BuildGrid`'s container (`UIBestiarySortingOptionsGrid.cs:37-61`):
/// `num = 2`, `num2 = 28` pitch; the panel is `Width 126`,
/// `Height = visible_count * 28 + 5 + 3`, `HAlign 1`, `Left -118`. Only
/// steps with `!HiddenFromSortOptions` count (`:42-48`). Returns
/// `(width, height)`.
pub fn sort_grid_container_size(visible_count: usize) -> [f32; 2] {
    [126.0, visible_count as f32 * 28.0 + 5.0 + 3.0] // `:51-52`
}

/// Sort button `n`'s rect inside the container
/// (`UIBestiarySortingOptionsGrid.cs:68-74`): `Width 114`, `Height 26`
/// (`num2 - num`), `HAlign 0.5`, `Top = 5 + 28 * n`.
pub fn sort_button_rect(container: [f32; 4], n: usize) -> [f32; 4] {
    [
        container[0] + (container[2] - 114.0) * 0.5,
        container[1] + 5.0 + 28.0 * n as f32,
        114.0,
        26.0,
    ]
}

/// `ClickOption` (`UIBestiarySortingOptionsGrid.cs:89-115`): clicking the
/// already-selected step falls back to `_defaultStepIndex` (`:92-95`);
/// the clicked step takes `(152, 175, 235)` at opacity 1, the rest the
/// `InventoryDefaultColor` at 0.7 (`:96-108` — the same pair the filtering
/// grid's `UpdateButtonSelections` uses). Returns the new selected index.
pub fn sort_click_option(clicked: i32, current_selected: i32, default_step: i32) -> i32 {
    if clicked == current_selected {
        default_step // `:92-95`
    } else {
        clicked
    }
}

/// The sort button's colour pair (`UIBestiarySortingOptionsGrid.cs:100-107`)
/// — the C# duplicates the filtering grid's `UpdateButtonSelections` walk
/// per class; the port shares the one helper (house style).
pub fn sort_button_colors(selected: bool) -> ([u8; 4], f32) {
    let (color, opacity, _) = filter_button_selection(selected, 0);
    (color, opacity)
}

/// `GetEntriesToShow` (`UIBestiarySortingOptionsGrid.cs:117-122`): one
/// column, one row per visible button.
pub fn sort_grid_entries_to_show(visible_count: usize) -> (usize, usize, usize) {
    (1, visible_count, visible_count)
}

/// The completion bar's rect — `FillProgressBottomBar`
/// (`UIBestiaryTest.cs:158-179`): the `UIColoredSliderSimple` fills the
/// bottom strip (`Width (0, 1)`, `Height 15`, `VAlign 1`, `:168-171`); the
/// strip itself is the panel's bottom 20 px row (`BuildPage`, `:123-131`),
/// `VAlign 1` inside the panel's inner rect (the 8 px bottom padding).
pub fn progress_bar_rect(panel: &[f32; 4]) -> [f32; 4] {
    let inner = panel_inner(panel);
    [inner[0], inner[1] + inner[3] - 15.0, inner[2], 15.0]
}

/// A08-0271 — `UIColoredSliderSimple.DrawValueBarDynamicWidth`
/// (`UIColoredSliderSimple.cs:23-36`): `GetDimensions().ToRectangle()`
/// truncates the slider box to an int `Rectangle` BEFORE the `(5, 4, 4, 4)`
/// inset (`rectangle3.X += Left`, `Width -= Right` = 9, `Height -= Bottom` = 8)
/// and the `(int)(width * FillPercent)` fill cut. Returns `(inset, fill)`.
fn completion_bar_quads(bar: [f32; 4], pct: f32) -> ([f32; 4], [f32; 4]) {
    let rect = [
        bar[0].trunc(),
        bar[1].trunc(),
        bar[2].trunc(),
        bar[3].trunc(),
    ];
    let inset = [rect[0] + 5.0, rect[1] + 4.0, rect[2] - 9.0, rect[3] - 8.0];
    let fill_w = (inset[2] * pct.clamp(0.0, 1.0)).trunc();
    (inset, [inset[0], inset[1], fill_w, inset[3]])
}

/// `GetCompletionPercentText` (`UIBestiaryTest.cs:192-199`):
/// `Language.GetTextValueWith("BestiaryInfo.PercentCollected", { Percent =
/// Utils.PrettifyPercentDisplay(report.CompletionPercent, "P2") })` — the
/// "{Percent} Collected" row with the trimmed two-decimal share.
pub fn completion_percent_text(fraction: f32) -> String {
    // `GetTextValueWith` is `GetText(key).FormatWith(obj)` (`Language.cs:40-43`),
    // a NAMED substitution — `text_args` only fills numeric `{0}` holes, so the
    // `{Percent}` row would print literally through it.
    crate::lang::text_format_with(
        "BestiaryInfo.PercentCollected",
        &[(
            "Percent",
            tr_core::localization::Substitution::Text(prettify_completion_percent(fraction)),
        )],
    )
}

/// `NPCKillCounterInfoElement.ProvideUIElement`'s hover line
/// (`NPCKillCounterInfoElement.cs:92-98`): the kill count's tooltip is
/// `BestiaryInfo.Slain` ("Slain"), the count itself is the raw integer
/// (`:46`, `:69` — scale 0.85) beside the grave icon (item 321, `:78-80`).
/// `GetKillCount` (`:100-103`) returns null/0 before the first kill and the
/// element is skipped (`:27-31`).
pub fn kill_counter_text(kills: i32) -> Option<String> {
    if kills < 1 {
        return None;
    }
    Some(kills.to_string())
}

/// `NPCStatsReportInfoElement`'s knockback label
/// (`NPCStatsReportInfoElement.cs:124-136`): `> 0.8` High, `> 0.4` Med,
/// `<= 0` None, else Low (`BestiaryInfo.Knockback{High,Medium,None,Low}`).
/// Below tier 2 the whole stats block prints "???" (`:137-141`).
pub fn knockback_label(resist: f32, stats_known: bool) -> String {
    if !stats_known {
        return "???".to_string();
    }
    let key = if resist > 0.8 {
        "BestiaryInfo.KnockbackHigh"
    } else if resist > 0.4 {
        "BestiaryInfo.KnockbackMedium"
    } else if !(resist > 0.0) {
        "BestiaryInfo.KnockbackNone"
    } else {
        "BestiaryInfo.KnockbackLow"
    };
    crate::lang::text(key)
}

// --- NPCStatsReportInfoElement's 2x2 grid + coin row (W4-e23 remainder) ---------

/// The stat icons' natural size (`Stat_HP`/`Attack`/`Defense`/`Knockback`
/// are 96x31 sheets; `UIImage` keeps the texture size,
/// `UIImage.cs:52-56`).
pub const STAT_ICON_SIZE: [f32; 2] = [96.0, 31.0];

/// The coin icons' natural size (`Stat_Platinum/Gold/Silver/Copper`,
/// 47x31).
pub const COIN_ICON_SIZE: [f32; 2] = [47.0, 31.0];

/// `ProvideUIElement`'s 2x2 icon lattice (`NPCStatsReportInfoElement.cs:69-97`):
/// `num = 99` column pitch, `num2 = 35` row pitch, `num3 = 3` left inset,
/// `num4 = 0` top. Append order: HP (3, 0), Attack (3, 35),
/// Defense (102, 35), Knockback (102, 0). `origin` is the block's top-left.
pub fn stats_grid_rects(origin: [f32; 2]) -> [[f32; 4]; 4] {
    let (num, num2, num3, num4) = (99.0, 35.0, 3.0, 0.0); // `:70-73`
    [
        [origin[0] + num3, origin[1] + num4, STAT_ICON_SIZE[0], STAT_ICON_SIZE[1]], // HP `:74-78`
        [origin[0] + num3, origin[1] + num4 + num2, STAT_ICON_SIZE[0], STAT_ICON_SIZE[1]], // Attack `:79-83`
        [origin[0] + num3 + num, origin[1] + num4 + num2, STAT_ICON_SIZE[0], STAT_ICON_SIZE[1]], // Defense `:84-88`
        [origin[0] + num3 + num, origin[1] + num4, STAT_ICON_SIZE[0], STAT_ICON_SIZE[1]], // Knockback `:89-93`
    ]
}

/// The value `UIText`'s draw position inside a stat/coin icon
/// (`:142-177`, `:229-258`): `HAlign 1`, `VAlign 0.5`, `Left = left`
/// (-10 for the grid, -7 for the coins), scale `text_scale`. The element
/// is `text_w x 16*scale` (`UIText.InternalSetText:186` pins the
/// non-wrapped height at 16), centred vertically, then `DrawSelf` rides
/// `Y -= 2 * textScale` (`UIText.cs:138`).
pub fn stat_value_pos(icon: [f32; 4], text_w: f32, text_scale: f32, left: f32) -> [f32; 2] {
    [
        icon[0] + icon[2] - text_w + left,
        icon[1] + (icon[3] - 16.0 * text_scale) * 0.5 - 2.0 * text_scale,
    ]
}

/// The coin row's four denomination strings
/// (`NPCStatsReportInfoElement.cs:100-120`): `(int)MonetaryValue` split
/// into platinum/gold/silver/copper, each clamped (999/99/99/99), a
/// denomination whose division is `< 1` prints `"-"`. Below tier 2 (or
/// `HideStats`) all four become `"?"` (`:137-141`).
pub fn coin_strings(value: f32, stats_known: bool) -> [String; 4] {
    let num7 = value as i32; // `:100`
    let mut out = [
        (num7 / 1000000).clamp(0, 999).to_string(),
        (num7 % 1000000 / 10000).clamp(0, 99).to_string(),
        (num7 % 10000 / 100).clamp(0, 99).to_string(),
        (num7 % 100).clamp(0, 99).to_string(),
    ];
    if num7 / 1000000 < 1 {
        out[0] = "-".to_string(); // `:105-108`
    }
    if num7 / 10000 < 1 {
        out[1] = "-".to_string(); // `:109-112`
    }
    if num7 / 100 < 1 {
        out[2] = "-".to_string(); // `:113-116`
    }
    if num7 < 1 {
        out[3] = "-".to_string(); // `:117-120`
    }
    if !stats_known {
        out = ["?".to_string(), "?".to_string(), "?".to_string(), "?".to_string()]; // `:140`
    }
    out
}

/// The coin row's icon rects (`:190-228`): `num9 = num3 = 3` left,
/// `num10 = num8 + 8 = 78` top (the separator sits at 70, `num8` took
/// `+4` at `:189`), `num11 = 49` pitch — platinum 3, gold 52, silver
/// 102 (`+1`), copper 151 (`+1`). Only denominations whose string is not
/// `"-"` append their icon (`:213-228`); the caller gates the whole row
/// on `value > 0` (`:179`).
pub fn coin_row_rects(origin: [f32; 2]) -> [[f32; 4]; 4] {
    let (num9, num10, num11) = (3.0, 78.0, 49.0);
    [
        [origin[0] + num9, origin[1] + num10, COIN_ICON_SIZE[0], COIN_ICON_SIZE[1]],
        [origin[0] + num9 + num11, origin[1] + num10, COIN_ICON_SIZE[0], COIN_ICON_SIZE[1]],
        [origin[0] + num9 + num11 * 2.0 + 1.0, origin[1] + num10, COIN_ICON_SIZE[0], COIN_ICON_SIZE[1]],
        [origin[0] + num9 + num11 * 3.0 + 1.0, origin[1] + num10, COIN_ICON_SIZE[0], COIN_ICON_SIZE[1]],
    ]
}

/// The stats block's height (`:178`, `:263-266`): `num8 = 66`, `+4` for
/// the coin separator and `+34` for the coin row when `value > 0`, then
/// `Height.Pixels = num8 + 4` — 70 without coins, 108 with.
pub fn stats_block_height(has_coins: bool) -> f32 {
    let mut num8 = 66.0;
    if has_coins {
        num8 += 4.0; // `:189`
        num8 += 34.0; // `:263`
    }
    num8 + 4.0 // `:266`
}

/// `NPCKillCounterInfoElement.ProvideUIElement`'s panel
/// (`NPCKillCounterInfoElement.cs:44-66`): the row is 30 tall (`num3`),
/// the `Stat_Panel` panel `Width (-8 + num4, 1)` with `num4 = -3`
/// (`:52`), `Height 30`, `Left -8`, `HAlign 1`, bg `(43, 56, 101)`,
/// `PaddingRight 5` (`:66`). `content` is the list's content box,
/// `row_top` the row's y.
pub fn kill_counter_panel_rect(content: [f32; 4], row_top: f32) -> [f32; 4] {
    let w = content[2] - 8.0 + -3.0; // `:57`
    [content[0] + content[2] - 8.0 - w, row_top, w, 30.0] // `:61-62`
}


/// `UIBestiaryInfoItemLine.GetDropInfo`'s rate column
/// (`UIBestiaryInfoItemLine.cs:92-109`): tier 4 prints the stack range + the
/// prettified rate ("P4" under 0.1 %, "100%" at the full rate); tier 3
/// prints "???" and drops the stack range (`:105-109`). Below tier 3 the
/// whole line is the locked icon (`:36-55`), never a text row.
pub fn drop_rate_text(state: UnlockState, rate: f32, stack_min: i32, stack_max: i32) -> String {
    if state < UnlockState::CanShowDropsWithoutDropRates {
        return String::new();
    }
    let stack_range = if stack_min != stack_max {
        format!(" ({stack_min}-{stack_max})")
    } else if stack_min == 1 {
        String::new()
    } else {
        format!(" ({stack_min})")
    };
    let rate_text = if rate != 1.0 {
        prettify_percent_display(rate)
    } else {
        "100%".to_string()
    };
    if state != UnlockState::CanShowDropsWithDropRates {
        return "???".to_string();
    }
    // `:64-67`: the stack range prefixes the rate with one space.
    if stack_range.is_empty() {
        rate_text
    } else {
        format!("{stack_range} {rate_text}")
    }
}

/// `ModifyEntriesThatNeedIt_NameOverride` + the Moon Lord inline override
/// (`BestiaryDatabaseNPCsPopulator.cs:505-510`, `:550-560`): the four entries
/// whose NamePlate AND icon use a non-`NPCName.*` language key. The key is
/// resolved with `Language.GetTextValue` (`UnlockableNPCEntryIcon.cs:209-220`,
/// `NamePlateInfoElement.cs:19-31`), so the override is used for the card
/// hover, the Nameplate row and the search string alike.
const NAME_OVERRIDES: &[(i32, &str)] = &[
    (398, "Enemies.MoonLord"),
    (637, "Friends.TownCat"),
    (638, "Friends.TownDog"),
    (656, "Friends.TownBunny"),
];

/// `UIBestiaryEntryIcon.GetHoverText` → `UnlockableNPCEntryIcon.GetHoverText`
/// (`UIBestiaryEntryIcon.cs:69-72`, `UnlockableNPCEntryIcon.cs:209-221`):
/// `Lang.GetNPCNameValue(netID)` (or the populator's name override) once the
/// entry is known, "???" while it is not — the card hover's `MouseText`
/// (`UIBestiaryEntryButton.cs:142-148`).
pub fn entry_hover_text(entry: &crate::bestiary::BestiaryEntryDef, state: UnlockState) -> String {
    if !state.known() {
        return "???".to_string();
    }
    if let Some((_, key)) = NAME_OVERRIDES.iter().find(|(net, _)| *net == entry.net_id) {
        return crate::lang::text(key);
    }
    crate::lang::npc_name_or(entry.net_id, entry.name)
}

/// `Lang.GetNPCName(netID)`'s `NPCName.<Const>` tail — the `NPCID` constant
/// spelling (`NPCID.Search.GetName`, `Lang.cs:180-191`/`:474-553`), NOT the
/// (possibly remapped) bestiary credit. The generated `lang_tables::NPC_ID`
/// carries the same const rows, including the negative slime aliases.
fn npc_const_name(net_id: i32) -> Option<&'static str> {
    crate::lang_tables::NPC_ID
        .iter()
        .find(|(net, _)| *net == net_id)
        .map(|(_, name)| *name)
}

/// The flavor-text language key (`BestiaryEntry.cs:46`, also `:69`/`:92`):
/// the NPC's **const name**, not the (possibly remapped) bestiary credit.
fn flavor_text_key(entry: &crate::bestiary::BestiaryEntryDef) -> String {
    let const_name = npc_const_name(entry.net_id).unwrap_or(entry.credit_id);
    format!("Bestiary_FlavorText.npc_{const_name}")
}

/// `BestiaryEntry.CommonEnemy`'s flavor-text key
/// (`BestiaryEntry.cs:46-50`, also `:69`/`:92`): `"Bestiary_FlavorText.npc_" +
/// Lang.GetNPCName(netID).Key.Replace("NPCName.", "")`, added only when
/// `Language.Exists` — the key rides the NPC **const name**, not the
/// (possibly remapped) bestiary credit (`ContentSamples.cs:862-873`).
/// `FlavorTextBestiaryInfoElement` shows it from tier 2
/// (`FlavorTextBestiaryInfoElement.cs:20-23`).
///
/// The biome-flavor fallback (`TryGivingEntryFlavorTextIfItIsMissing`,
/// `BestiaryDatabaseNPCsPopulator.cs:685-714`, run at `:549`): entries whose
/// factory found no per-NPC row carry a `Bestiary_BiomeText.biome_<Tail>`
/// element instead — the generated `FLAVOR_FALLBACK` table replays the
/// preference-first / highest-`DisplayTextPriority` pick. That element is
/// added WITHOUT an Exists check (`:712`), so the fallback row shows from
/// tier 2 unconditionally (`Language.GetText` prints the key itself when
/// the translation is missing — `lang::text`'s same contract).
pub fn flavor_text(entry: &crate::bestiary::BestiaryEntryDef, state: UnlockState) -> Option<String> {
    if state < UnlockState::CanShowStats {
        return None;
    }
    let key = flavor_text_key(entry);
    if crate::lang::exists(&key) {
        return Some(crate::lang::text(&key));
    }
    crate::bestiary_tags::flavor_fallback_key(entry.net_id).map(crate::lang::text)
}

/// `true` while the cursor is over the Back panel (`MakeExitButton`'s
/// `OnLeftMouseDown` -> `Click_GoBack`).
pub fn back_hit(screen: Vec2, mouse: Vec2) -> bool {
    let panel = panel_rect(screen);
    let r = back_rect(&panel);
    // `MakeExitButton` is a plain `UIPanel`, so its hit test is
    // `UIElement.ContainsPoint` (`UIElement.cs:354-357`): the int-truncated,
    // half-open `Rectangle.Contains` — the same `in_rect` as `button_hit`
    // below, not the old float/inclusive four-edge compare (F5).
    super::in_rect(mouse, r)
}

/// `true` while the cursor is over the inventory's bestiary button
/// (`Main.cs:43581`'s `rectangle.Contains(mouse)` — half-open edges), in the
/// live chest/shop/edit-shifted rect (K1-1).
pub fn button_hit(mouse: Vec2, chest_or_shop: bool, edit_chest: bool) -> bool {
    let r = bestiary_button_rect(chest_or_shop, edit_chest);
    super::in_rect(mouse, r)
}

/// `DrawBestiaryIcon` (`Main.cs:43556-43610`): the 2-frame `Images/UI/Bestiary`
/// sheet drawn frame-hover, inset 2 px per side, centred in the 30x30 rect.
/// A08-0138 — the C# hover `flag` is gated on `!PlayerInput.IgnoreMouseInterface
/// && !LocalPlayerHasPendingInventoryActions()` (`Main.cs:43581`), so the
/// hover frame stays off while that gate fails.
pub fn draw_inventory_button(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    mouse: Vec2,
    chest_or_shop: bool,
    edit_chest: bool,
    ignore_mouse_interface: bool,
    pending_inventory_actions: bool,
) {
    let Some(sheet) = lookups.ui_bestiary_button else {
        return;
    };
    let hover = !ignore_mouse_interface
        && !pending_inventory_actions
        && button_hit(mouse, chest_or_shop, edit_chest);
    // `value.Frame(2, 1, flag ? 1 : 0)`, `rectangle2.Width -= 2` (`:43599-43601`).
    draw_two_frame_button(
        r,
        lookups,
        &sheet,
        bestiary_button_rect(chest_or_shop, edit_chest),
        hover,
    );
}

/// `DrawEmoteBubblesButton` (`Main.cs:43502-43554`): the same two-frame
/// button treatment at `EMOTE_BUTTON_RECT` — `TextureAssets.EmoteMenuButton`
/// (`AssetInitializer.cs:313`: `Images\UI\Emotes`), frame 1 while the
/// pointer is inside `rectangle` (`:43526`), inset 2 px per side
/// (`:43543-43545`). The draw call was missing entirely before §14: the
/// button had a hitbox and a click handler but no sprite.
/// A08-0138 — same hover gate as the bestiary twin (`Main.cs:43526`).
pub fn draw_emote_button(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    mouse: Vec2,
    chest_or_shop: bool,
    edit_chest: bool,
    ignore_mouse_interface: bool,
    pending_inventory_actions: bool,
) {
    let Some(sheet) = lookups.ui_emote_button else {
        return;
    };
    let hover = !ignore_mouse_interface
        && !pending_inventory_actions
        && emote_button_hit(mouse, chest_or_shop, edit_chest);
    draw_two_frame_button(
        r,
        lookups,
        &sheet,
        emote_button_rect(chest_or_shop, edit_chest),
        hover,
    );
}

/// The shared `value.Frame(2, 1, flag ? 1 : 0)` + the 2 px inset body of
/// `DrawBestiaryIcon` (`:43599-43601`) and `DrawEmoteBubblesButton`
/// (`:43543-43545`) — both sheets are horizontal 2-frame strips, so the
/// frame is a column slice, never a row one.
fn draw_two_frame_button(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    sheet: &tr_render::SheetRect,
    rect: [f32; 4],
    hover: bool,
) {
    let dst = two_frame_dst(sheet, rect);
    // `DrawBestiaryIcon` (`Main.cs:43599-43604`) crops the SOURCE rect by
    // 2 px (`rectangle2.Width -= 2; .Height -= 2`) and draws it at scale 1
    // into the matching destination — the frame is not scaled down.
    let uv = two_frame_button_uv(sheet, lookups.atlas_size, hover);
    r.push_ui_sprite([dst[0], dst[1]], [dst[2], dst[3]], uv, [1.0; 4]);
}

/// The source uv of a `Frame(2, 1, flag ? 1 : 0)` button sheet after the C#
/// `rectangle2.Width -= 2; .Height -= 2` crop (`Main.cs:43543-43548`,
/// `:43599-43604`): column `hover as usize` of the integer `width / 2` strip,
/// its right/bottom edges pulled in by 2 px.
pub(crate) fn two_frame_button_uv(
    sheet: &tr_render::SheetRect,
    atlas: (u32, u32),
    hover: bool,
) -> [f32; 4] {
    let mut uv = sheet_frame_uv(sheet, atlas, 2, 1, hover as usize);
    uv[2] -= 2.0 / atlas.0 as f32;
    uv[3] -= 2.0 / atlas.1 as f32;
    uv
}

/// Where a 2-frame button sheet lands inside its rect: the source frame
/// (`width / 2`, the full height) cropped by 2 px on the right/bottom and
/// drawn 1:1, centred (`DrawBestiaryIcon`'s `rectangle2.Width -= 2;
/// .Height -= 2`).
pub(crate) fn two_frame_dst(sheet: &tr_render::SheetRect, rect: [f32; 4]) -> [f32; 4] {
    let frame_w = (sheet.width / 2) as f32;
    let frame_h = sheet.height as f32;
    let cx = rect[0] + rect[2] * 0.5;
    let cy = rect[1] + rect[3] * 0.5;
    [
        cx - (frame_w - 2.0) * 0.5,
        cy - (frame_h - 2.0) * 0.5,
        frame_w - 2.0,
        frame_h - 2.0,
    ]
}

thread_local! {
    /// `UIBestiaryTest`'s Back panel `FadedMouseOut` latch
    /// (`UIBestiaryTest.cs:378-379`, `:471-475`): `Main.BestiaryUI` is built
    /// once (`Main.cs:6866`) and `BuildPage` runs `MakeExitButton` once
    /// (`:81`), so the first hover-out sticks the `*0.8` background for the
    /// rest of the session. `draw_screen`'s fixed seam carries `BestiaryUi`
    /// by shared ref, so the latch is parked beside the draw like
    /// `ui/chrome.rs`/`ui/bars.rs`.
    static BACK_PANEL_HOVERED_EVER: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The Back panel style with its first-hover-out latch: the ctor's `*0.7`
/// background (`UIPanel.cs:20`, [`super::cards::fat_button_style`]) until the
/// panel has been hovered once, then `FadedMouseOut`'s
/// `new Color(63, 82, 151) * 0.8f` restore with `Color.Black` border
/// (`UIBestiaryTest.cs:471-475`, [`super::cards::fat_button_style_after_hover_out`]).
fn back_panel_style(ever_hovered: &mut bool, hovered: bool) -> uistate::TextPanelStyle {
    if hovered {
        *ever_hovered = true;
    }
    if *ever_hovered {
        super::cards::fat_button_style_after_hover_out()
    } else {
        super::cards::fat_button_style()
    }
}

/// The whole screen: the dim backdrop, the container panel, the top strip
/// (page buttons, range panel, sort/filter toggles, search bar), the paged
/// entry grid beside the info page, the option grid overlay, the completion
/// bar and the Back panel. `ui` is the [`super::bestiary_screen::BestiaryUi`]
/// working-set state; `selected` indexes `ENTRIES` (the info page's entry).
pub fn draw_screen(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    screen: Vec2,
    tracker: &WorldBestiary,
    ui: &super::bestiary_screen::BestiaryUi,
    selected: Option<usize>,
    mouse: Vec2,
) {
    draw_screen_pulsed(
        r,
        lookups,
        screen,
        tracker,
        ui,
        selected,
        mouse,
        super::UiPulse::default(),
        true,
    );
}

/// [`draw_screen`] with the frame's live `UiPulse` and
/// `Main.SettingsEnabled_OpaqueBoxBehindTooltips` (`Main.cs:272`, read by
/// `MouseText_DrawItemTooltip` at `:20720`): with the setting off the `+8/+2`
/// origin shift / 18 px clamp margin (`:20777-20782`) and the `DrawInvBG` box
/// (`:20794-20799`) are skipped. The HUD's `draw_hud` holds both values
/// (`ui/mod.rs:1216`, `:1422`); the info-page drop tooltip (c2411), the
/// filter-grid hover (F539 c2423, queued by `draw_option_grid_pulsed` and
/// replayed at the tail, A08-0283) and the 32 px row icon (F353 c2594) read
/// them here. [`draw_screen`] keeps the old 7-argument shape with
/// `UiPulse::default()` and the C# static `true` default (`Main.cs:272`)
/// until `ui/mod.rs:1422` forwards the two values (cross-file residual).
#[allow(clippy::too_many_arguments)]
pub fn draw_screen_pulsed(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    screen: Vec2,
    tracker: &WorldBestiary,
    ui: &super::bestiary_screen::BestiaryUi,
    selected: Option<usize>,
    mouse: Vec2,
    pulse: super::UiPulse,
    opaque_tooltip_box: bool,
) {
    // `UIBestiaryTest.Draw` (`:519+`) only draws the state; `IngameFancyUI.
    // Draw` hides the HUD and leaves the world at full brightness — there is
    // NO backdrop (K6-17).
    // c21956/c21957 — the icon halo rides `Main.GlobalTimeWrappedHourly`.
    ICON_GLOBAL_TIME.with(|c| c.set(pulse.global_time));
    // A08-0100 — the Faeling's colour/wing pulse rides `Main.timeForVisualEffects`
    // (the 60 Hz update-tick counter); `item_anim_ticks` is the port's tick clock.
    ICON_TIME_FOR_VISUALS.with(|c| c.set(pulse.item_anim_ticks as f32));
    draw_panel_chrome(r, lookups, screen);

    // The grid and the info page draw SIDE BY SIDE (`BuildPage:132-146`):
    // the space holds the grid, the 230 px page rides `HAlign 1` beside it
    // whether or not an entry is selected (`FillInfoForEntry(null)` empties
    // the list, `UIBestiaryTest.cs:498`).
    // `UIBestiaryEntryButton.DrawSelf` (`UIBestiaryEntryButton.cs:143-149`)
    // only queues the hovered card's icon text via `Main.MouseText`, so the
    // card hover is returned and replayed in the deferred
    // `DrawPendingMouseText` pass (`Main.cs:46185-46198`) with the other
    // hovers — never painted inline inside the grid loop.
    let grid_hover = draw_grid(r, lookups, screen, tracker, ui, mouse);
    // c2409 — the info-page hover tooltips do not paint inside the list's
    // `OverflowHidden` scissor (`UIList.cs:61`): the C# rows only fill
    // `Main._mouseTextCache` via `MouseText` (`UIBestiaryInfoItemLine.cs:124-129`,
    // `NPCStatsReportInfoElement.cs:274-304`, `NPCKillCounterInfoElement.cs:92-98`,
    // `FilterProviderInfoElement.cs:105-112`, `Main.cs:20447-20466`), and
    // `DrawPendingMouseText` paints them after the state (`Main.cs:46185-46198`).
    // So the page queues its hovers and the state replays them at the tail.
    let mut info_hovers: Vec<InfoHover> = Vec::new();
    draw_info_page(
        r,
        lookups,
        screen,
        tracker,
        selected,
        mouse,
        ui.info_scroll,
        ui.info_scroll_drag.is_some(),
        ui.stats_scaling(),
        ui.crimson,
        &mut info_hovers,
        pulse,
    );
    super::bestiary_screen_draw::draw_top_strip(r, lookups, screen, ui, mouse);
    // The option grid overlays the bestiary space (`:401-415`). A hovered
    // filter button only queues its label (`ShowButtonName` -> `MouseText`,
    // `UIBestiaryFilteringOptionsGrid.cs:218-225`), replayed in the deferred
    // `DrawPendingMouseText` tail below (A08-0283).
    let option_hover = super::bestiary_screen_draw::draw_option_grid_pulsed(
        r,
        lookups,
        screen,
        tracker,
        ui,
        mouse,
    );

    // The completion bar — `FillProgressBottomBar` (`UIBestiaryTest.cs:159-181`)
    // + `ShowStats_Completion`/`GetCompletionPercentText` (`:183-199`):
    // `GetUnlockProgress` (`:501-517`) counts every entry past
    // `NotKnownAtAll_0` over the ORIGINAL roster — NOT the working set and
    // NOT only the fully-unlocked ones; `CompletionPercent`
    // (`BestiaryUnlockProgressReport.cs:9-19`) is that share, 1 for an empty
    // roster. The bar: `UIColoredSliderSimple` 15 px tall, full width, bottom
    // of the 20 px bottom strip (`:169-177`), FilledColor (51, 137, 255),
    // EmptyColor (35, 43, 81); the percent label rides the hover
    // (`ShowStats_Completion` -> `MouseText`, `:183-190`).
    // `DrawValueBarDynamicWidth` (`UIColoredSliderSimple.cs:20-37`): the `Images/UI/ColorBar` spliced
    // panel (frame 5/4/4/4) over the whole 15 px rect, then the inset rect
    // (x+5, w-4, y+4, h-4) filled Empty/Filled.
    let panel = panel_rect(screen);
    let pct = crate::bestiary::completion_percent_world(tracker);
    let bar = progress_bar_rect(&panel);
    super::uistate::draw_spliced_panel(
        r,
        lookups,
        lookups.ui_color_bar,
        bar,
        5.0,
        4.0,
        4.0,
        4.0,
        [1.0; 4],
    );
    // A08-0271 — `rectangle3` (`UIColoredSliderSimple.cs:26-36`) derives from
    // the int-truncated `GetDimensions().ToRectangle()`: inset `(x+5, y+4,
    // w-9, h-8)` and `(int)(width * FillPercent)` fill. `rectangle2.Right = 9`
    // / `.Bottom = 8` (the 9-slice centre cell, not the 4/4 border ends).
    let (inset, fill) = completion_bar_quads(bar, pct);
    r.push_ui_sprite(
        [inset[0], inset[1]],
        [inset[2], inset[3]],
        r.white_uv(),
        super::color::tint([35, 43, 81, 255]),
    );
    r.push_ui_sprite(
        [fill[0], fill[1]],
        [fill[2], fill[3]],
        r.white_uv(),
        super::color::tint([51, 137, 255, 255]),
    );
    // `ShowStats_Completion` (`UIBestiaryTest.cs:183-190`) only queues the
    // label via `Main.MouseText`; it is replayed by the deferred pass below.
    let bar_hover = if super::in_rect(mouse, bar) {
        // `Language.GetTextValueWith("BestiaryInfo.PercentCollected", {Percent})`
        // (`:194-198`) — "{Percent} Collected", the P2-prettified share.
        Some(completion_percent_text(pct))
    } else {
        None
    };

    // `MakeExitButton` (`:368-383`): the 0.7-large Back panel; `FadedMouseOut`
    // (`:471-475`, c2389) latches the `*0.8` restore after the first hover.
    let r0 = back_rect(&panel);
    let back_hovered = back_hit(screen, mouse);
    let style = BACK_PANEL_HOVERED_EVER.with(|latch| {
        let mut ever_hovered = latch.get();
        let style = back_panel_style(&mut ever_hovered, back_hovered);
        latch.set(ever_hovered);
        style
    });
    let back_label = crate::lang::text("UI.Back");
    let text_w = text::large_text_width(r, lookups, &back_label);
    super::uistate::draw_text_panel(
        r,
        lookups,
        r0,
        &style,
        &back_label,
        text_w,
        back_hovered,
    );
    // The deferred `DrawPendingMouseText` pass (`Main.cs:46185-46198`): the
    // hovered card (`UIBestiaryEntryButton.DrawSelf`, `UIBestiaryEntryButton.cs:143-149`),
    // the completion bar (`ShowStats_Completion`, `UIBestiaryTest.cs:183-190`),
    // the hovered filter option (`ShowButtonName`, `UIBestiaryFilteringOptionsGrid.cs:218-225`)
    // and the queued info-page hovers all only fill `Main._mouseTextCache`
    // (`Main.cs:20447-20466`, last `MouseText` wins) and replay unclipped
    // after the state, over the page border and the rest of the UI.
    if let Some(label) = option_hover {
        draw_info_hover(r, lookups, mouse, screen, InfoHover::Text(label), pulse, opaque_tooltip_box);
    }
    if let Some(label) = bar_hover {
        draw_info_hover(r, lookups, mouse, screen, InfoHover::Text(label), pulse, opaque_tooltip_box);
    }
    if let Some(label) = grid_hover {
        draw_info_hover(r, lookups, mouse, screen, InfoHover::Text(label), pulse, opaque_tooltip_box);
    }
    for hover in info_hovers {
        draw_info_hover(r, lookups, mouse, screen, hover, pulse, opaque_tooltip_box);
    }
}

fn draw_panel_chrome(r: &mut SpriteRenderer, lookups: &Lookups, screen: Vec2) {
    // The panel body: `UIPanel`'s `BackgroundColor = (33, 43, 79) * 0.8`
    // (`UIBestiaryTest.cs:84-88`), `Height (-90, 1)` (`:83`) drawn as the
    // 9-slice background, then the black `BorderColor` pass (`UIPanel.cs:68-77`)
    // — the same pair as the sibling full-screen states
    // (`char_select.rs:1207-1208`).
    let p = inner_panel(&panel_rect(screen));
    super::panel::draw_panel(
        r,
        lookups,
        lookups.ui_panel_bg,
        p,
        super::color::tint([26, 34, 63, 204]), // (33, 43, 79) * 0.8
    );
    super::panel::draw_panel(
        r,
        lookups,
        lookups.ui_panel_border,
        p,
        super::color::tint(uistate::TEXT_PANEL_BORDER),
    );
}

fn draw_grid(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    screen: Vec2,
    tracker: &WorldBestiary,
    ui: &super::bestiary_screen::BestiaryUi,
    mouse: Vec2,
) -> Option<String> {
    let panel = panel_rect(screen);
    let rect = bestiary_space(&panel);
    let (cols, rows) = grid_metrics(&rect);
    if cols == 0 || rows == 0 {
        return None;
    }
    let capacity = cols * rows;
    // `FillBestiarySpaceWithEntries` (`UIBestiaryEntryGrid.cs:37-71`): the
    // page start is the state's clamped `_atEntryIndex`; the fill walks
    // `min(_lastEntry, at + capacity)` over the WORKING SET.
    // Both option grids are full-bestiary-space `UIPanel`s appended last
    // (`UIBestiaryFilteringOptionsGrid.cs:34-39`, `UIBestiaryTest.cs:401-415`):
    // while one is open it owns the pointer, so no card is hovered — the
    // `Slot_Selection` glow and the NPC-name tooltip below are gated with it
    // (F4).
    let hovered = if ui.options == super::bestiary_screen::OptionsGrid::None {
        grid_slot_at(screen, mouse)
    } else {
        None
    };
    for slot in 0..capacity {
        let Some(idx) = ui.entry_at_slot(slot) else {
            break; // `num2 >= list.Count` (`:57-60`)
        };
        let entry = &crate::bestiary::ENTRIES[idx];
        let col = slot % cols;
        let row = slot / cols;
        // `FillBestiarySpaceWithEntries` (`UIBestiaryEntryGrid.cs:50-66`): the
        // 72x72 button centred on the fractional lattice cell, so the cells
        // spread across the whole space (K6-1).
        let cell = grid_cell_rect(&rect, cols, rows, col, row);
        draw_card(r, lookups, cell, entry, tracker, idx, hovered == Some(slot));
    }
    // `UIBestiaryEntryButton.DrawSelf` (`UIBestiaryEntryButton.cs:143-149`):
    // the hovered card queues the icon's hover text — the NPC name once
    // known, "???" while locked (`UnlockableNPCEntryIcon.GetHoverText`,
    // `:209-221`). `Main.MouseText` only fills `_mouseTextCache`
    // (`Main.cs:20447-20466`), so it is returned to the deferred
    // `DrawPendingMouseText` replay instead of drawn here.
    if let Some(idx) = hovered.and_then(|s| ui.entry_at_slot(s)) {
        let entry = &crate::bestiary::ENTRIES[idx];
        let state = crate::bestiary::unlock_state_gate(entry, tracker);
        return Some(entry_hover_text(entry, state));
    }
    None
}

/// One `UIBestiaryEntryButton` (`:20-102`): the inner 68 px box holds
/// `Slot_Back` + the portrait (or the 15 % white `Icon_Locked`); the
/// `Slot_Overlay` (60 % white) / `Slot_Front` / `Slot_Selection` are
/// children of the OUTER 72 px element, centred (`HAlign/VAlign 0.5`,
/// `:71-91`) — the 70x70 sheets sit 1 px in. The border stack swaps on
/// hover (`MouseOver`/`MouseOut`, `:150-169`): idle overlay-then-front,
/// hovered front-then-glow (no overlay). The display index prints at
/// (10, 10) scale 0.9 (`:61-70`) — `NpcBestiarySortingId`, not the roster
/// position (`NPCNetIdBestiaryInfoElement.cs:10`).
fn draw_card(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    cell: [f32; 4],
    entry: &crate::bestiary::BestiaryEntryDef,
    tracker: &WorldBestiary,
    idx: usize,
    hover: bool,
) {
    let inner = inner_box(cell);
    // c21945 — `UIBestiaryEntryIcon.Update` passes `iconbox =
    // dimensions.ToRectangle()` (`UnlockableNPCEntryIcon.cs:37`,
    // `CalculatedStyle.cs:15-18`): the XNA `(int)` construction truncates
    // X/Y/W/H, and `GetClippingRectangle` (`UIElement.cs:256-262`) truncates
    // the `OverflowHidden` scissor too. The locked icon keeps the float
    // `dimensions.Center()` below.
    let iconbox = [
        inner[0].trunc(),
        inner[1].trunc(),
        inner[2].trunc(),
        inner[3].trunc(),
    ];
    let state = crate::bestiary::unlock_state_gate(entry, tracker);
    // The inner container is `OverflowHidden = true`
    // (`UIBestiaryEntryButton.cs:30-38`): the back, the portrait and the
    // locked icon are its children and clip to the 68 px box; the overlay /
    // front / selection are appended to the *outer* element (`:84-91`) and
    // draw unclipped. `push_clip` is `UIElement.Draw`'s scissor enter
    // (`UIElement.cs:222-237`).
    r.push_clip(iconbox);
    if let Some(sheet) = lookups.ui_bestiary_slot_back {
        push_whole(r, lookups, &sheet, inner, [1.0; 4]);
    }
    if state.known() {
        draw_portrait(r, lookups, entry, iconbox, false);
    } else if let Some(locked) = lookups.ui_bestiary_locked {
        // `UIBestiaryEntryIcon.DrawSelf`'s locked branch (`:62-66`): the
        // texture at white * 0.15, drawn at `dimensions.Center()` with
        // origin = size/2 — natural size, centred, never stretched.
        let (lw, lh) = (locked.width as f32, locked.height as f32);
        let dst = [
            inner[0] + (inner[2] - lw) * 0.5,
            inner[1] + (inner[3] - lh) * 0.5,
            lw,
            lh,
        ];
        push_whole(r, lookups, &locked, dst, [0.15; 4]);
    }
    r.pop_clip();
    // The display index (`UIBestiaryEntryButton.cs:61-70`): appended to the
    // OUTER element after the inner container, i.e. BEFORE `_bordersOverlay`
    // (`:77-84`) and `_borders` (`:85-92`) — vanilla draws the 60%-white
    // overlay over the semi-transparent number. `TryGettingDisplayIndex` ->
    // `NPCNetIdBestiaryInfoElement.BestiaryDisplayIndex`; `UIText.DrawSelf`
    // lifts by `2*textScale` (`UIText.cs:126-139`, K6-16) and paints the
    // 1.5-spread black shadow first (`:156-159`, A08-0272).
    shadowed_ui_text(
        r,
        lookups,
        cell[0] + 10.0,
        cell[1] + 10.0 - 2.0 * 0.9,
        0.9,
        [1.0; 4],
        &format!("{}", crate::bestiary_filter::sorting_id(entry.net_id)),
    );
    // The outer border layers: the 70x70 sheets centred in the 72 px cell
    // (`HAlign/VAlign 0.5` on the outer element). The layer ORDER is the
    // MouseOver/MouseOut swap (`entry_button_border_layers`).
    let centred = [cell[0] + 1.0, cell[1] + 1.0, cell[2] - 2.0, cell[3] - 2.0];
    let (draw_overlay, draw_glow) = entry_button_border_layers(hover, false);
    if draw_overlay {
        if let Some(overlay) = lookups.ui_bestiary_slot_overlay {
            push_whole(r, lookups, &overlay, centred, [0.6; 4]);
        }
    }
    if let Some(front) = lookups.ui_bestiary_slot_front {
        push_whole(r, lookups, &front, centred, [1.0; 4]);
    }
    if draw_glow {
        if let Some(sel) = lookups.ui_bestiary_slot_selection {
            push_whole(r, lookups, &sel, centred, [1.0; 4]);
        }
    }
}

/// The entry's own bestiary NPC sheet, resolved through
/// `Lookups::bestiary_sheet_index` — the `BESTIARY_NPC_SHEET_IDS` order
/// table paired with `bestiary_npc_sheets`, keyed by the entry's vanilla
/// `net_id`. The literal `bestiary_npc_sheets[<slot>]` reads that used to
/// stand at every call site drifted as the table grew (the appended Old
/// One's Army rows shifted each one) and the Solar Selenian arm's `[174]`
/// ran one past the 174-entry table entirely, so the page panicked
/// (`BUG_REPORT.md` §15).
/// C0969 — reverse of `BESTIARY_NPC_SHEET_IDS` built once: net id -> sheet
/// slot in O(1) instead of the `Lookups::bestiary_sheet_index` linear
/// 537-entry scan performed several times per visible card every frame.
fn bestiary_sheet_slot(net_id: u16) -> Option<usize> {
    use std::collections::HashMap;
    use std::sync::OnceLock;
    static SLOTS: OnceLock<HashMap<u16, usize>> = OnceLock::new();
    let slots = SLOTS.get_or_init(|| {
        let mut map = HashMap::with_capacity(crate::assets::BESTIARY_NPC_SHEET_IDS.len());
        for (slot, &id) in crate::assets::BESTIARY_NPC_SHEET_IDS.iter().enumerate() {
            map.entry(id).or_insert(slot);
        }
        map
    });
    slots.get(&net_id).copied()
}

/// C0969 — `Lookups::bestiary_sheet_index` with the positive-id scan replaced
/// by [`bestiary_sheet_slot`]. Negative net ids (`>= 0xFFBF`, the two's
/// complement `-65..=-1` range) still unwind through `NET_ID_MAP` via the
/// original helper.
fn entry_sheet_slot(lookups: &Lookups, net_id: i32) -> Option<usize> {
    let raw = net_id as u16;
    let slot = if raw >= 0xFFBF {
        lookups.bestiary_sheet_index(raw)?
    } else {
        bestiary_sheet_slot(raw)?
    };
    lookups.bestiary_npc_sheets.get(slot)?.as_ref().map(|_| slot)
}

fn entry_sheet<'a>(
    lookups: &'a Lookups,
    entry: &crate::bestiary::BestiaryEntryDef,
) -> Option<&'a tr_render::SheetRect> {
    let slot = entry_sheet_slot(lookups, entry.net_id)?;
    lookups.bestiary_npc_sheets.get(slot)?.as_ref()
}

/// The humanoid icons' draw frame — the C# `NPC.SetFrameSize`
/// (`NPC.cs:67525-67533`): `frame = (0, 0, TextureAssets.Npc[type].Width(),
/// TextureAssets.Npc[type].Height() / Main.npcFrameCount[type])`. Both terms
/// are integer (`(170/3) == 56`, the 2 px tail dropped), the sheet's own
/// width and its row height (56 px for most humanoids, the Tim's 70). The
/// retired v1 38x48 (40x38) box stretched every humanoid and sliced
/// `frames_y` at `sheetH/48` (F1).
fn humanoid_frame(
    lookups: &Lookups,
    entry: &crate::bestiary::BestiaryEntryDef,
) -> (f32, f32) {
    entry_sheet(lookups, entry)
        .map(|s| {
            let rows = portrait_rows(entry.net_id);
            (s.width as f32, (s.height / rows) as f32)
        })
        .unwrap_or((38.0, 48.0))
}

/// `NPC.SetFrameSize`'s frame (`NPC.cs:67525-67533`) for an entry whose sheet
/// is loaded: `frame = (0, 0, tex.Width(), tex.Height() / npcFrameCount)`.
/// The division is integer (`(170/3) == 56`), the same form as
/// `humanoid_frame`. `fallback` is the `SetDefaults` box that stays as the
/// anchor while the sheet is deferred (the draw returns early then).
fn npc_frame_size(
    lookups: &Lookups,
    entry: &crate::bestiary::BestiaryEntryDef,
    fallback: (f32, f32),
) -> (f32, f32) {
    entry_sheet(lookups, entry)
        .map(|s| {
            let rows = portrait_rows(entry.net_id);
            (s.width as f32, (s.height / rows) as f32)
        })
        .unwrap_or(fallback)
}

/// `NPCID.FromNetId` (`ID/NPCID.cs:12478-12485`, the 65-entry `NetIdMap` at
/// `:10451-10460`) unwound for the `Main.npcFrameCount` divisor: the
/// catalogue's slime variants carry negative net ids whose portrait draws the
/// base sheet (-1/-2 -> 81 the Corrupt Slime, -3..=-10 -> 1 the base slime —
/// the same unwind `Lookups::bestiary_sheet_index` does; a11-best-02-4).
fn portrait_rows(net_id: i32) -> u32 {
    let base = match net_id {
        -1 | -2 => 81u16,
        -10..=-3 => 1u16,
        id if id >= 0 => id as u16,
        _ => return 1,
    };
    crate::render::entities::npc_rows(base).max(1)
}

/// A08-0273 — the icon cache's `SetDefaults` anchor box
/// (`UnlockableNPCEntryIcon.cs:24-28`): `NPC.cs:17854-17855` bakes the scale
/// into `width`/`height`, so a slime variant uses its own `hitbox()`
/// (`crate::npc::SlimeVariant::hitbox`: the `SetDefaults_ForNetId` scale, 16/32 +1 fix-up)
/// rather than the base `NpcKind::Slime` 24x18 box.
fn portrait_hitbox(entry: &crate::bestiary::BestiaryEntryDef) -> (f32, f32) {
    match (entry.kind, entry.variant) {
        (NpcKind::Slime, Some(v)) => {
            let (bw, bh) = v.hitbox();
            (bw as f32, bh as f32)
        }
        _ => entry.kind.size(),
    }
}

/// A08-0274 — `Main.cs:25807-25811`: `frame6.Height -= 2` for Floaty Gross
/// (182) and Giant Cursed Skull (289); A08-0275 — `Main.cs:25857-25860`:
/// `frame6.Height--` for Butterfly (356). The default draw (`:26089`) uses
/// that trimmed frame (source height and natural destination height shrink by
/// `trim * scale`, the top-left anchor stays the full-frame one).
fn portrait_frame_trim(net_id: i32) -> f32 {
    match net_id {
        182 | 289 => 2.0,
        356 => 1.0,
        _ => 0.0,
    }
}

/// C0518 — `UnlockableNPCEntryIcon`'s `_npcCache` (`:23-29`) is created once,
/// not per draw: the port's portrait helpers need only a few static fields of
/// a fresh `SetDefaults` NPC (scale, anchor nudge and first-hover frame row),
/// so cache them per (net id / kind, scale) instead of rebuilding a full `Npc`
/// for every visible card every frame.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct FirstHoverKey {
    net_id: i32,
    row: usize,
    direction: i32,
    velocity: u32,
    is_wet: bool,
    rotation: u32,
    sprite_dir: i32,
    scale: u32,
}

#[derive(Default)]
struct PortraitNpcCache {
    scales: std::collections::HashMap<i32, f32>,
    nudges: std::collections::HashMap<(usize, Option<u32>), f32>,
    rest_frames: std::collections::HashMap<FirstHoverKey, usize>,
}

std::thread_local! {
    static PORTRAIT_NPC_CACHE: std::cell::RefCell<PortraitNpcCache> =
        std::cell::RefCell::new(PortraitNpcCache::default());
}

#[cfg(test)]
std::thread_local! {
    // Per-thread so the cache test's delta cannot race other tests' threads.
    static PORTRAIT_NPC_BUILDS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// c21960 — `UnlockableNPCEntryIcon.Update` (`UnlockableNPCEntryIcon.cs:52-59`):
/// the cache is `new NPC(); SetDefaults(netId)` (`:26-28`), so without an
/// `NPCBestiaryDrawOffset` row its `scale` keeps the `SetDefaults` value
/// (`NPC.cs:9017` 16 = 1.25f, `:9566` 59 = 1.1f, `:9750` 71 = 1.25f,
/// `:9890` 81 = 1.1f, `:10801` 138 = 1.05f, `:10828` 141 = 1.1f,
/// `:11384` 183 = 1.1f, `:11394` 184 = 1.1f, `:11659` 204 = 1.15f), never
/// a flat 1.0. `Npc::new` applies the same kind-level SetDefaults rows.
fn default_portrait_scale(net_id: i32) -> f32 {
    if let Some(scale) = PORTRAIT_NPC_CACHE.with(|c| c.borrow().scales.get(&net_id).copied()) {
        return scale;
    }
    #[cfg(test)]
    PORTRAIT_NPC_BUILDS.with(|c| c.set(c.get() + 1));
    let scale = crate::npc::kind_from_net_id(net_id)
        .map(|(kind, _)| crate::npc::Npc::new(kind, 0.0, 0.0, 1, 0.0).scale)
        .unwrap_or(1.0);
    PORTRAIT_NPC_CACHE.with(|c| {
        c.borrow_mut().scales.insert(net_id, scale);
    });
    scale
}

/// The entry button's inner container — `Width/Height (-4, 1)` centred in
/// the 72 px cell (`UIBestiaryEntryButton.cs:30-38`): the 68 px box, inset
/// 2 px per side. The `OverflowHidden` scissor rect and the icon box are
/// this same rect (`UIBestiaryEntryIcon.Update`'s `dimensions.ToRectangle()`).
fn inner_box(cell: [f32; 4]) -> [f32; 4] {
    [cell[0] + 2.0, cell[1] + 2.0, cell[2] - 4.0, cell[3] - 4.0]
}

/// The draw geometry of `UnlockableNPCEntryIcon.Update`/`UpdatePosition`
/// (`UnlockableNPCEntryIcon.cs:52-82`, `:112-123`) with the
/// `NPCID.Sets.NPCBestiaryDrawOffset` row applied: the NPC's position inside
/// the icon box, its scale and its draw frame. Pure so the tests can check
/// the per-NPC rows without a renderer.
///
/// `hit_w`/`hit_h` are the icon cache's `SetDefaults` `width`/`height`
/// (the `NPC.Bottom`/`Center` anchor, `Entity.cs:122-132`), **not** the
/// sprite frame: `SetFrameSize` only rewrites `frame`, so the humanoid
/// portrait anchors on the 18x40 hitbox while the draw is the sheet's own
/// ~40x56 frame (F3).
///
/// `is_portrait` selects the `PortraitScale` /
/// `PortraitPositionX-YOverride` arms (`:56-59`, `:66-73`); the grid icon
/// passes `false` (`UIBestiaryEntryGrid.cs:61` — `isAPrettyPortrait: false`),
/// the info-page portrait `true` (`UIBestiaryNPCEntryPortrait.cs:56`).
fn portrait_layout(
    net_id: i32,
    floats: bool,
    hit_w: f32,
    hit_h: f32,
    iconbox: [f32; 4],
    is_portrait: bool,
) -> ([f32; 2], f32, usize) {
    // c21960 — with no `NPCBestiaryDrawOffset` row the cache keeps the
    // `SetDefaults` scale (`UnlockableNPCEntryIcon.cs:52-59`), not 1.0.
    let mut scale = default_portrait_scale(net_id);
    let mut offset = [0.0f32; 2];
    let mut frame_override: Option<i32> = None;
    let mut is_wet = false;
    // A08-0091 — the same draw-offset row feeds SimulateFirstHover's FindFrame.
    let mods = super::bestiary_draw_offsets::get(net_id);
    if let Some(m) = mods {
        // `:54-64`: rotation/scale first, then the portrait-scale override.
        scale = m.scale;
        if is_portrait {
            if let Some(ps) = m.portrait_scale {
                scale = ps;
            }
        }
        offset = m.position;
        frame_override = m.frame;
        // `:63-65`: the wet flag rides `NPCBestiaryDrawOffset.IsWet`
        // (`NPCID.cs:31`). `UnlockableNPCEntryIcon.Update` copies it onto
        // the cache (`:65`, `:97`), so `DrawNPCDirect`'s wet arms see it.
        is_wet = m.is_wet;
        if is_portrait {
            if let Some(x) = m.portrait_position_x_override {
                offset[0] = x;
            }
            if let Some(y) = m.portrait_position_y_override {
                offset[1] = y;
            }
        }
    }
    // `UpdatePosition` (`:112-123`): `noGravity` NPCs centre on the box,
    // the rest bottom-anchor at `topLeft + size*(0.5, 1) + (0, -8)`; the
    // offset rides both, then `position.Floor()` (`:122`). The anchor uses
    // the NPC's unscaled `width`/`height` (`NPC.Bottom`/`Center` are
    // `position + width/height`, scale is draw-only). c2390 —
    // `settings.iconbox.Center` is `Rectangle.Center`, the INTEGER
    // `(X + Width/2, Y + Height/2)` (`UnlockableNPCEntryIcon.cs:116`), not
    // the continuous `(X + W/2)`: `Center.ToVector2()` then the `Center`
    // setter subtracts the float `width/2, height/2` (`Entity.cs:54-59`).
    let (x, y) = if floats {
        (
            iconbox[0] + (iconbox[2] * 0.5).trunc() - hit_w * 0.5 + offset[0],
            iconbox[1] + (iconbox[3] * 0.5).trunc() - hit_h * 0.5 + offset[1],
        )
    } else {
        (
            iconbox[0] + iconbox[2] * 0.5 - hit_w * 0.5 + offset[0],
            iconbox[1] + iconbox[3] - hit_h - 8.0 + offset[1],
        )
    };
    // `:100-109`/`:125-192`: `AdjustSpecialSpawnRulesForVisuals` (`:149-163`)
    // runs first (the portrait bump below), then `SimulateFirstHover` runs one
    // `FindFrame` with `velocity.X = direction * Velocity` (`:180-190`), and an
    // explicit `Frame` override pins `frame.Y = frame.Height * num` (`:105-109`).
    //
    // `a11-best-03-4` — the remaining `AdjustSpecialSpawnRulesForVisuals`
    // arms are per-tick cache state and stay unported here: the 244 rainbow
    // colour (`AI_001_SetRainbowSlimeColor`), the 636 `Opacity`/`localAI[0]`
    // counter, the 656/670 `townNpcVariationIndex` sheet pick, the
    // `SpecialSpawningRules == 0` ai seed (`:126-131`) and the
    // `IsPortrait || IsHovered` velocity + per-tick `FindFrame` walk
    // (`:100-104`) all need a persistent per-card clock the pure
    // `portrait_layout` does not own. The alpha = 0 set
    // (330/372/586/587/619/620) is a no-op for the port: `GetAlpha` forces
    // White for the bestiary dummy (`NPC.cs:94691-94694`).
    //
    // Follow-up precision: the 356 `ai[2] = 1` arm and the
    // `SpecialSpawningRules == 0` ai seed (`:126-131`) only feed
    // `FindFrame`; 244's `AI_001_SetRainbowSlimeColor` reads `Main.DiscoR/G/B`
    // plus a clock, and 636's `localAI[0]` counter is `++` per Update, so
    // both need the per-card clock as well.
    let mut frame = frame_override.filter(|f| *f >= 0).unwrap_or(0) as usize;
    // c21951/c21952 — the `FindFrame` icon-dummy rest rows: `SimulateFirstHover`
    // (`UnlockableNPCEntryIcon.cs:180-190`) runs `SetFrameSize` + `FindFrame`
    // once with `velocity.X = direction * Velocity`, so the Mimic 85 rests on
    // row 6 (`NPC.cs:74455-74458`, `IsABestiaryIconDummy && type == 85`), the
    // Wolf 155 on row 3 (`NPC.cs:75259-75321`, `num288 = 3`), the Scutlix
    // Rider 390 on row 2 (`NPC.cs:72718-72725`, `ai[2] == 0`), the Solar
    // Drakomire Rider 416 on row 2 (`NPC.cs:71088-71101`, dummy) and the
    // Lunatic Cultist 439 on row 4 (`NPC.cs:72963-72978`, dummy). An explicit
    // `Frame` override wins over these (`:105-109`).
    if frame_override.filter(|f| *f >= 0).is_none() {
        // K6-23 — `AdjustSpecialSpawnRulesForVisuals` (`:149-163`) sets the
        // portrait row BEFORE SimulateFirstHover's FindFrame (`:159-162`).
        if is_portrait
            && matches!(net_id, 299 | 538 | 539 | 639 | 640 | 641 | 642 | 643 | 644 | 645)
        {
            frame = 1;
        }
        frame = match net_id {
            85 => 6,
            155 => 3,
            390 => 2,
            416 => 2,
            439 => 4,
            // A08-0091 — Psycho 466: the C# FindFrame dummy skips the
            // `ai[2] <= 0` stealth arm (`!IsABestiaryIconDummy`, `NPC.cs:76419`)
            // and settles on the grounded walk row 4 (`:76458-76461`).
            466 => 4,
            // A08-0091/A08-0092/A08-0093 — the port's `Npc::find_frame` is the
            // same FindFrame machine, so the icon's rest row is what a
            // SetDefaults-only dummy lands on after one call at
            // `direction * Velocity` (humanoids row 2, town pets row 1 / dog
            // row 9, Sharkron 372/373 row 1, Deerclops 668 cell 2, ...).
            _ => match mods {
                Some(m) if m.velocity > 0.0 => {
                    first_hover_rest_frame(net_id, frame, m, scale)
                }
                _ => frame,
            },
        };
    }
    // `FindFrame`'s `case 694` (the Water Bolt Mimic, `NPC.cs:78155-78239`):
    // with `ai[3] == 0` the rest row clamps into `17..=23` and starts at 17.
    if net_id == 694 && frame == 0 {
        frame = 17;
    }
    // K6-23 — `DrawNPCDirect`'s wet-dependent anchor arm (`Main.cs:23512-23514`).
    let wet_y = bestiary_wet_y_shift(net_id, is_wet);
    ([x.floor(), y.floor() + wet_y], scale, frame)
}

/// A08-0091/A08-0092/A08-0093 — `UnlockableNPCEntryIcon.SimulateFirstHover`
/// (`UnlockableNPCEntryIcon.cs:180-192`): the icon cache is a
/// `SetDefaults`-only dummy, so after `SetFrameSize` the icon rests on ONE
/// `FindFrame` call with `velocity.X = direction * Velocity` (`:186-190`).
/// The port's `Npc::find_frame` is the same machine; run it on a fresh dummy
/// (seeded with the row `AdjustSpecialSpawnRulesForVisuals` left) and return
/// the resulting frame row.
fn first_hover_rest_frame(
    net_id: i32,
    row: usize,
    m: &super::bestiary_draw_offsets::BestiaryDrawModifiers,
    scale: f32,
) -> usize {
    let direction = m.direction.unwrap_or(-1);
    let sprite_dir = m.sprite_direction.or(m.direction).unwrap_or(-1);
    let key = FirstHoverKey {
        net_id,
        row,
        direction,
        velocity: m.velocity.to_bits(),
        is_wet: m.is_wet,
        rotation: m.rotation.to_bits(),
        sprite_dir,
        scale: scale.to_bits(),
    };
    if let Some(frame) = PORTRAIT_NPC_CACHE.with(|c| c.borrow().rest_frames.get(&key).copied()) {
        return frame;
    }
    let result = (|| {
        let Some((kind, _)) = crate::npc::kind_from_net_id(net_id) else {
            return row;
        };
        #[cfg(test)]
        PORTRAIT_NPC_BUILDS.with(|c| c.set(c.get() + 1));
        let mut dummy = crate::npc::Npc::new(kind, 0.0, 0.0, direction, 0.0);
        dummy.frame = row as u32;
        dummy.frame_counter = 0.0;
        dummy.vx = direction as f32 * m.velocity;
        dummy.vy = 0.0;
        dummy.wet = m.is_wet;
        dummy.rotation = m.rotation;
        dummy.scale = scale;
        dummy.sprite_dir = sprite_dir;
        dummy.find_frame();
        dummy.frame as usize
    })();
    PORTRAIT_NPC_CACHE.with(|c| {
        c.borrow_mut().rest_frames.insert(key, result);
    });
    result
}

/// K6-23 — the only `Main.DrawNPCDirect` arm that reads `npc.wet` AND can
/// fire for a bestiary icon: the Orca (692) `num46 = wet ? 6 : 10`
/// (`Main.cs:23512-23514`), i.e. the icon rises 4 px when wet. The bestiary
/// cache's `wet` is `NPCBestiaryDrawOffset.IsWet` (`NPCID.cs:31`;
/// `UnlockableNPCEntryIcon.cs:65`, `:97`). The Seahorse pair (626/627,
/// `Main.cs:23500-23511`) checks `wet` too, but neither row sets `IsWet`,
/// so their arm can never fire here. The other twelve `IsWet` rows
/// (55/57/58/65/102/157/241/465/592/607/615/688) have no wet draw arm.
fn bestiary_wet_y_shift(net_id: i32, is_wet: bool) -> f32 {
    if is_wet && net_id == 692 {
        -4.0
    } else {
        0.0
    }
}

/// `Main.DrawNPCDirect`'s `num47`/`num46` anchor nudge for the bestiary
/// dummy (c2392): `UnlockableNPCEntryIcon.Update` overwrites
/// `_npcCache.scale` from the `NPCBestiaryDrawOffset` row's `Scale` (or the
/// portrait `PortraitScale`, `:55-59`) BEFORE `DrawNPCDirect` reads
/// `NPCAddHeight`'s `num * scale` (`Main.cs:22606`) and the `50 * scale`
/// arm (`:23087-23089`). Without a row the cache keeps `SetDefaults`' scale
/// (`:52` gate), so `icon_scale` is `None` and the `Npc::new` scale stands.
fn portrait_anchor_nudge(kind: NpcKind, icon_scale: Option<f32>) -> f32 {
    let key = (kind as usize, icon_scale.map(f32::to_bits));
    if let Some(nudge) = PORTRAIT_NPC_CACHE.with(|c| c.borrow().nudges.get(&key).copied()) {
        return nudge;
    }
    #[cfg(test)]
    PORTRAIT_NPC_BUILDS.with(|c| c.set(c.get() + 1));
    let mut dummy = crate::npc::Npc::new(kind, 0.0, 0.0, 1, 0.0);
    if let Some(scale) = icon_scale {
        dummy.scale = scale;
    }
    let nudge = crate::render::entities::npc_anchor_nudge(&dummy);
    PORTRAIT_NPC_CACHE.with(|c| {
        c.borrow_mut().nudges.insert(key, nudge);
    });
    nudge
}

/// `UnlockableNPCEntryIcon.Draw` (`:194-207`) — the NPC drawn through
/// `Main.DrawNPCDirect` at the icon box with the
/// `NPCID.Sets.NPCBestiaryDrawOffset` row's scale/position/frame
/// (`portrait_layout`); spill is clipped by the caller's `OverflowHidden`
/// scissor, never fit-scaled. The UI draws with full light; the portrait tint
/// is White — `GetBestiaryEntryColor()` returns White unconditionally and
/// `GetAlpha` forces White for `IsABestiaryIconDummy` (`NPC.cs:94684-94694`,
/// `a11-best-03-7`), so the slime variants' `NPC.color` never reaches the icon.
///
/// c21956/c21957 — `Main.GlobalTimeWrappedHourly` for the icon's time-driven
/// arms (`Main.cs:24423-24453`): `draw_screen_pulsed` parks the frame's
/// `UiPulse::global_time` here because `draw_portrait` is reached through the
/// fixed-arity `draw_card`/`draw_info_row` seams.
thread_local! {
    static ICON_GLOBAL_TIME: std::cell::Cell<f32> = const { std::cell::Cell::new(0.0) };
    /// A08-0100 — `Main.timeForVisualEffects` (ticks): the Faeling arm's
    /// hue/wing clock, fed the frame's `UiPulse::item_anim_ticks`.
    static ICON_TIME_FOR_VISUALS: std::cell::Cell<f32> = const { std::cell::Cell::new(0.0) };
}

fn draw_portrait(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    entry: &crate::bestiary::BestiaryEntryDef,
    iconbox: [f32; 4],
    is_portrait: bool,
) {
    // c21945 — `UnlockableNPCEntryIcon.Update` hands the layout the integer
    // `dimensions.ToRectangle()` (`:37`, `CalculatedStyle.cs:15-18`); the
    // info-page card's X can be fractional, so truncate here for both callers.
    let iconbox = [
        iconbox[0].trunc(),
        iconbox[1].trunc(),
        iconbox[2].trunc(),
        iconbox[3].trunc(),
    ];
    let mods = super::bestiary_draw_offsets::get(entry.net_id);
    // `sheet_i` is the derived slot `portrait_data` reports; the sheet
    // itself comes back through `entry_sheet` (the same derivation, the
    // bounds-checked form), so the index is not read again here. The draw
    // frame size is read from the sheet below, not from the tuple's
    // `portrait_data` box (c2391).
    let (_sheet_i, _frame_h, _w, _h, tint) = portrait_data(entry, lookups);
    // `UpdatePosition` (`UnlockableNPCEntryIcon.cs:112-123`) centres the icon
    // when `_npcCache.noGravity` is set, else bottom-anchors it. The cache runs
    // `SetDefaults` only, so the floater set is the generated `NO_GRAVITY`
    // table (NPC.cs SetDefaults type/aiStyle blocks) — not a hand-picked pair.
    let floats = super::bestiary_draw_offsets::no_gravity(entry.net_id);
                                                           // The NPC cache keeps its `SetDefaults` box even with a custom texture
                                                           // — `UpdatePosition` anchors on it, not on the portrait's size.
    // `_npcCache.SetDefaults(entry.netID)` gives the icon cache its anchor
    // box (`UnlockableNPCEntryIcon.cs:24-28`); `SetFrameSize` never touches
    // `width`/`height`, so humanoids anchor on their 18x40 hitbox while
    // drawing the sheet's own ~40x56 frame (F3). A08-0273 — the slime
    // variants' `SetDefaults_ForNetId` box is the variant's scale-baked
    // hitbox (`NPC.cs:17854-17855`), not the 24x18 base box.
    let (hit_w, hit_h) = portrait_hitbox(entry);
    let ([x, y], scale, frame) =
        portrait_layout(entry.net_id, floats, hit_w, hit_h, iconbox, is_portrait);
    // The custom single-frame portrait (`:74-81` load, `:197-201` draw):
    // drawn centred on the NPC position, rotation 0, origin = size/2,
    // `Color.White` — the NPC tint does not apply to it.
    if let Some(sheet) = mods
        .and_then(|m| m.custom_texture_path)
        .and_then(|_| lookups.bestiary_custom_portraits.get(&entry.net_id))
    {
        let (cw, ch) = (sheet.width as f32 * scale, sheet.height as f32 * scale);
        let dst = [x + hit_w * 0.5 - cw * 0.5, y + hit_h * 0.5 - ch * 0.5, cw, ch];
        push_whole(r, lookups, sheet, dst, [1.0; 4]);
        return;
    }
    let Some(sheet) = entry_sheet(lookups, entry) else {
        return;
    };
    let sprite_dir = mods
        .and_then(|m| m.sprite_direction.or(m.direction))
        .unwrap_or(-1);
    let rotation = mods.map(|m| m.rotation).unwrap_or(0.0);
    let icon_time = ICON_GLOBAL_TIME.with(|c| c.get());
    let icon_tve = ICON_TIME_FOR_VISUALS.with(|c| c.get());
    // A08-0096 — `Main.cs:24003-24070`: Betsy (551) dedicated arm.
    if entry.net_id == 551 {
        draw_betsy_portrait(
            r,
            lookups,
            sheet,
            [x, y],
            hit_w,
            hit_h,
            frame,
            sprite_dir,
            rotation,
        );
        return;
    }
    // A08-0097 — `Main.cs:24101-24266`: Queen Slime (657) dedicated arm.
    if entry.net_id == 657 {
        draw_queen_slime_portrait(
            r,
            lookups,
            sheet,
            [x, y],
            hit_w,
            hit_h,
            scale,
            frame,
            sprite_dir,
            rotation,
            tint,
        );
        return;
    }
    // A08-0098 — `Main.cs:24267-24312`: the DD2 Ogres (576/577) dedicated arm.
    if matches!(entry.net_id, 576 | 577) {
        let (uv, size, origin) = ogre_portrait_cell(sheet, lookups.atlas_size, frame, sprite_dir);
        let uv = crate::render::entities::flip_uv(uv, sprite_dir != 1);
        let bottom = [x + hit_w, y + hit_h];
        // The `localAI[3] < 60` materialise copies (`:24289-24310`) draw
        // through `GetAlpha` on `color21 = Lerp(Transparent, White, 0)` and
        // `* (1 - num108)` with `num108 = 1` (dummy `localAI[3] = 0`): alpha 0.
        push_xna_draw(
            r,
            bottom,
            [size[0] * scale, size[1] * scale],
            [origin[0] * scale, origin[1] * scale],
            uv,
            tint,
            rotation,
        );
        return;
    }
    // A08-0099 — `Main.cs:27083-27269` (`case 636` at `:24668-24670`):
    // DrawNPCDirect_HallowBoss for the bestiary dummy.
    if entry.net_id == 636 {
        draw_empress_portrait(
            r,
            lookups,
            sheet,
            [x, y],
            hit_w,
            hit_h,
            scale,
            frame,
            sprite_dir,
            rotation,
            tint,
        );
        return;
    }
    // `DrawNPCDirect_Deerclops` (`Main.cs:26930-27015`): the 1090x1200
    // sheet is a 5x5 grid of 218x240 cells drawn through
    // `value.Frame(5, 5, frame.Y / 5, frame.Y % 5, 2, 2)` (the 220x242
    // rect), anchored on `NPC.Bottom` with `origin = rect.Size() * (0.5, 1)`,
    // `origin.Y -= 4` and `origin.X = spriteDirection == 1 ? 106 :
    // rect.Width - 106`. The arm draws with `npcSpriteEffect ^
    // SpriteEffects.FlipHorizontally`, so the icon's default
    // `spriteDirection == -1` flips the cell (c2393).
    if entry.net_id == 668 {
        let sprite_direction = mods
            .and_then(|m| m.sprite_direction.or(m.direction))
            .unwrap_or(-1);
        let (uv, size, origin) =
            deerclops_portrait_cell(sheet, lookups.atlas_size, frame, sprite_direction);
        let uv = crate::render::entities::flip_uv(uv, sprite_direction != 1);
        let bottom = [x + hit_w * 0.5, y + hit_h];
        let dst = [
            bottom[0] - origin[0] * scale,
            bottom[1] - origin[1] * scale,
        ];
        r.push_ui_sprite(dst, [size[0] * scale, size[1] * scale], uv, tint);
        return;
    }
    // c2396/c21956/c21957 — `Main.cs:24374-24454`: the Dark Mage pair
    // (564/565) has its own `DrawNPCDirect` arm: `value.Frame(5, 9, frame.Y /
    // 9, frame.Y % 9)` (the 120x108 cell of the 600x972 sheet — `FindFrame`'s
    // 80x80 `frame` rect is not what the arm samples), anchored on
    // `NPC.Bottom` with `origin = (52 | width - 52, height - 10)` and
    // `spriteEffects ^ FlipHorizontally` (the icon's default
    // `spriteDirection == -1` flips). The `localAI[3] < 60` first glow pass
    // (`:24397-24419`) is alpha 0 for the ctor-zeroed cache (`num115 == 1`),
    // invisible. The 4-copy halo (`:24420-24433`) and the `Opacity > 0`
    // `GlowMask[225]` pass (`:24435-24454`) ride `GlobalTimeWrappedHourly`
    // (`ICON_GLOBAL_TIME`); `GetAlpha` is White for the dummy (`NPC.cs:94691`).
    if matches!(entry.net_id, 564 | 565) {
        let sprite_direction = mods
            .and_then(|m| m.sprite_direction.or(m.direction))
            .unwrap_or(-1);
        let (uv, size, origin) =
            dark_mage_portrait_cell(sheet, lookups.atlas_size, frame, sprite_direction);
        let uv = crate::render::entities::flip_uv(uv, sprite_direction != 1);
        let bottom = [x + hit_w * 0.5, y + hit_h];
        let dst = [
            bottom[0] - origin[0] * scale,
            bottom[1] - origin[1] * scale,
        ];
        let time = ICON_GLOBAL_TIME.with(|c| c.get());
        let num115 = 0.625
            + (time * std::f32::consts::TAU * 0.75 + std::f32::consts::PI).sin() * 0.125;
        let size_px = [size[0] * scale, size[1] * scale];
        // `:24424-24433`: four halo copies at radius `4 * num115`, alpha
        // `1 - num115` (visible even for the white dummy).
        let halo_a = 1.0 - num115;
        let halo_tint = [
            tint[0] * halo_a,
            tint[1] * halo_a,
            tint[2] * halo_a,
            tint[3] * halo_a,
        ];
        for i in 0..4 {
            let ang = i as f32 / 4.0 * std::f32::consts::TAU;
            let (s, c) = ang.sin_cos();
            r.push_ui_sprite(
                [dst[0] + c * 4.0 * num115, dst[1] + s * 4.0 * num115],
                size_px,
                uv,
                halo_tint,
            );
        }
        r.push_ui_sprite(dst, size_px, uv, tint);
        // `:24435-24454`: `Opacity > 0` (the dummy's default `1 - alpha/255`)
        // draws `GlowMask[225]` at half alpha plus its four glow copies.
        if let Some(glow_sheet) = lookups.glow_sheets.get("Glow_225").copied() {
            let (guv, gsize, _) =
                dark_mage_portrait_cell(&glow_sheet, lookups.atlas_size, frame, sprite_direction);
            let guv = crate::render::entities::flip_uv(guv, sprite_direction != 1);
            let glow_tint = [1.0, 1.0, 1.0, 127.0 / 255.0];
            let gsize_px = [gsize[0] * scale, gsize[1] * scale];
            r.push_ui_sprite(dst, gsize_px, guv, glow_tint);
            let num115g = 0.5 + (time * std::f32::consts::TAU * 0.75).sin() * 0.5;
            let ga = (127.0 / 255.0) * 0.35 * (1.0 - num115g);
            let glow_halo = [0.35, 0.35, 0.35, ga];
            for i in 0..4 {
                let ang = i as f32 / 4.0 * std::f32::consts::TAU;
                let (s, c) = ang.sin_cos();
                r.push_ui_sprite(
                    [dst[0] + c * 4.0 * num115g, dst[1] + s * 4.0 * num115g],
                    gsize_px,
                    guv,
                    glow_halo,
                );
            }
        }
        return;
    }
    // `NPC.SetFrameSize` (`NPC.cs:67530`, run at the top of `DrawNPCDirect`,
    // `Main.cs:22939`): `frame = new Rectangle(0, 0,
    // TextureAssets.Npc[type].Width(), TextureAssets.Npc[type].Height() /
    // Main.npcFrameCount[type])`. The drawn frame is always the loaded
    // sheet's own width and integer row height — never a `portrait_data`
    // literal (c2391: the stale boss boxes clipped SkeletronHand to 52 vs
    // 58x78, WallOfFleshEye to 100 vs 130x106, the Prime parts to 52 vs
    // 38x76/38x78/40x70/40x62 and Eye of Cthulhu to 100 vs 110x166).
    let frame_h = (sheet.height / portrait_rows(entry.net_id)) as f32;
    let (fw, fh) = (sheet.width as f32, frame_h);
    // The slime variants' `SetDefaultsFromNetId` sets `npc.scale`
    // (`NPC.cs:7695+`'s `SetDefaults_ForNetId(..., scale)`), which in C#
    // multiplies the sheet frame at draw time (`DrawNPCDirect`,
    // `Main.cs:26088`); with no `NPCBestiaryDrawOffset` row the icon draws
    // at that variant scale (`UnlockableNPCEntryIcon.Update`, `:52-59`).
    let (w, h) = match (entry.kind, entry.variant) {
        (NpcKind::Slime, Some(v)) => {
            let s = v.stats().scale;
            (fw * s, fh * s)
        }
        _ => (fw, fh),
    };
    let (dw, dh) = (w * scale, h * scale);
    // c21958 — `Main.cs:25179`: the Y anchor uses the FLOAT
    // `texH * scale / npcFrameCount` (the integer `frame_h` above stays the
    // UV/frame height only), so a sheet whose height is not a multiple of the
    // row count (e.g. 170 / 3 = 56.667 vs 56) anchors on the exact height.
    let row_scale = match (entry.kind, entry.variant) {
        (NpcKind::Slime, Some(v)) => v.stats().scale,
        _ => 1.0,
    };
    let dh_float =
        (sheet.height as f32 / portrait_rows(entry.net_id) as f32) * row_scale * scale;
    // `DrawNPCDirect`'s generic arm (`Main.cs:25511-25512`): the X centres the
    // scaled frame on the hitbox; the Y is the hitbox bottom minus the scaled
    // frame plus the source's `4f` lift (`UpdatePosition` already put `y` at
    // `iconbox.bottom - height - 8`, `UnlockableNPCEntryIcon.cs:120`).
    //
    // `a11-best-03-2`: the source draw also adds `num47 = Main.NPCAddHeight(npc)`
    // (`Main.cs:23433`) and the per-type `num46` nudges (`:23435-23489`) at the
    // draw (`Main.cs:25179`'s `... + 4f + num47 + num46`). The cached icon NPC
    // is the `SetDefaults`-only body (all `ai`/`localAI` zero), so a fresh
    // `Npc` for the entry's kind reproduces the C# chain; `npc_anchor_nudge`
    // folds `num47 + num46` (its `num45` X term is always 0 here — it rides
    // `npc_anchor_nudge_x`). The 694 case below already carries its own
    // `num46 -= 2` (`Main.cs:23100-23114`), so it skips the nudge.
    let nudge = if entry.net_id == 694 {
        0.0
    } else {
        // c2392 — the icon cache's scale is the resolved `portrait_layout`
        // scale (`UnlockableNPCEntryIcon.cs:55-59`) when the net id has a
        // draw-offset row; otherwise `SetDefaults`' scale stands (`:52`).
        let icon_scale = mods.map(|_| scale);
        portrait_anchor_nudge(entry.kind, icon_scale)
    };
    // c21962 — `Main.cs:23609-23869`: the afterglow types never reach the
    // generic arm; they draw the body at `rCurrentNPC.Center` with
    // `origin = halfSize` (so `Center - frame*scale/2 + nudge`, no `+4`), and
    // `:23772` shifts the Goblin Shark's origin X by `-4 * spriteDirection`
    // (the top-left moves `+4 * spriteDirection * scale`). The 568-571 XOR
    // flip is applied below. A08-0095: the trail/glow rings `:23836-24001`
    // are drawn below through `afterglow_dummy_params` with `icon_time`
    // (`ICON_GLOBAL_TIME` = GlobalTimeWrappedHourly).
    let afterglow = matches!(
        entry.net_id,
        426..=428
            | 521
            | 523
            | 541..=546
            | 552..=563
            | 566..=575
            | 578
            | 581
            | 583..=585
            | 618
            | 620
            | 661
    );
    let shark_x = if entry.net_id == 620 {
        4.0 * sprite_dir as f32 * scale
    } else {
        0.0
    };
    // A08-0101/A08-0102 — the dedicated `DrawNPCDirect` cases for Duke
    // Fishron/Sharkron (370/372/373, `Main.cs:25007-25010`) and the four
    // Lunar pillars (422/493/507/517, `Main.cs:24683-24687`) also draw at
    // `rCurrentNPC.Center` with `origin = halfSize` (`Center - frame*scale/2
    // + nudge`, no `+4`), so they take the same centre-anchored branch.
    let center_anchor =
        afterglow || matches!(entry.net_id, 370 | 372 | 373 | 422 | 493 | 507 | 517);
    // `NPC.position` (the floored cache position) for the 124 headgear
    // overlay below (`NPC.Bottom`); `x`/`y` are overwritten with the draw
    // top-left right here.
    let (npc_x, npc_y) = (x, y);
    let (x, y) = if center_anchor {
        (
            x + hit_w * 0.5 - dw * 0.5 + shark_x,
            y + hit_h * 0.5 - dh * 0.5 + nudge,
        )
    } else {
        // c21961 — `Main.cs:26088`: `(float)(rCurrentNPC.width / 2)` truncates
        // the integer half; the Y keeps the hitbox-bottom anchor.
        (
            x + (hit_w as i32 / 2) as f32 - dw * 0.5,
            y + hit_h - dh_float + 4.0 + nudge,
        )
    };
    // `DrawNPCDirect`'s `case 694` (`Main.cs:23100-23114`): `num46 -= 2` and
    // `num45 += direction`; the icon's default direction is -1
    // (`UnlockableNPCEntryIcon.cs:92-96`). `ai[3] == 0` (the icon's ctor), so
    // the closed/wake-up adds do not fire.
    let (x, y) = if entry.net_id == 694 {
        (x - 1.0, y - 2.0)
    } else {
        (x, y)
    };
    // `DrawNPCDirect` draws the NPC's single `npc.frame` rect
    // (`UnlockableNPCEntryIcon.cs:194-207`), never the whole animation
    // sheet: `FindFrame` leaves `frame.Height` at one frame and the idle
    // icon rests on frame 0 (`Update`, `:100-109`). The sheet's row count
    // comes from the `SetFrameSize` row height above.
    let frames_y = portrait_frames_y(sheet.height, frame_h);
    let mut uv = sheet_frame_uv(&sheet, lookups.atlas_size, 1, frames_y, frame);
    // A08-0274 — `Main.cs:25808-25811`: `frame6.Height -= 2` trims the bottom
    // 2 source rows (the v-max of the frame's atlas rect).
    let trim = portrait_frame_trim(entry.net_id);
    if trim > 0.0 {
        uv[3] -= trim / lookups.atlas_size.1 as f32;
    }
    // `UnlockableNPCEntryIcon.Update` sets `spriteDirection = SpriteDirection ??
    // Direction ?? -1` (`:92-96`); `DrawNPCDirect` flips the sprite when it is
    // 1 (`Main.cs:23124-23128`, K6-23).
    // `Main.cs:23681/23686`: the afterglow arm unconditionally xors
    // FlipHorizontally for 568-571 (c21962).
    if portrait_flip(entry.net_id) ^ (afterglow && matches!(entry.net_id, 568..=571)) {
        uv = crate::render::entities::flip_uv(uv, true);
    }
    // A08-0100 — `Main.cs:27025-27081` (`case 677` at `:24671-24673`):
    // `DrawNPCDirect_Faeling`, the 4x5 22x22-cell arm at `NPC.Center`.
    if entry.net_id == 677 {
        draw_faeling_portrait(
            r,
            lookups,
            sheet,
            [x, y],
            hit_w,
            hit_h,
            scale,
            frame,
            sprite_dir,
            rotation,
            icon_tve,
        );
        return;
    }
    // A08-0101 — `Main.cs:24883-25065` (`case 370/372/373` at `:24883-24886`):
    // Duke Fishron / Sharkron centre-anchored body + oldPos trail copies.
    if matches!(entry.net_id, 370 | 372 | 373) {
        draw_fishron_portrait(r, entry.net_id, [x, y], dw, dh, uv, rotation);
        return;
    }
    // A08-0102 — `Main.cs:24677-24793` (`case 422/493/507/517` at
    // `:24677-24681`): the four Lunar pillars + their 4 GlowMask copies.
    if matches!(entry.net_id, 422 | 493 | 507 | 517) {
        draw_tower_portrait(r, lookups, entry.net_id, [x, y], dw, dh, frame, uv, rotation);
        return;
    }
    // A08-0103 — `Main.cs:25646-25679` (`if (type == 399)` in the default
    // arm): Martian Probe's Extra[27] bars, GlowMask[100], Extra[20] face
    // and GlowMask[101] twin.
    if entry.net_id == 399 {
        draw_martian_probe_portrait(
            r,
            lookups,
            [npc_x, npc_y],
            hit_w,
            hit_h,
            scale,
            frame,
            [x, y],
            dw,
            dh,
            tint,
            uv,
            rotation,
            icon_time,
            portrait_flip(entry.net_id),
        );
        return;
    }
    // A08-0095 — `Main.cs:23609-23869`: the afterglow block evaluated for the
    // bestiary icon dummy (ai/localAI zero, npcColor/GetAlpha White).
    let afterglow_dummy = if afterglow {
        afterglow_dummy_params(entry.net_id, icon_time, scale)
    } else {
        None
    };
    if let Some(ag) = afterglow_dummy.as_ref() {
        draw_afterglow_pre(
            r,
            entry.net_id,
            [npc_x, npc_y],
            hit_w,
            hit_h,
            scale,
            fw,
            fh,
            [x, y],
            uv,
            nudge,
            ag,
        );
    }
    // c21963 — `Main.cs:23571-23607`: the Mechanic cache is
    // `SetDefaults(124)` (`localAI[0] == 0`, `townNpcVariationIndex == 0`), so
    // `DrawNPCDirect` draws the Projectile[582] headgear before the body at
    // `NPC.Bottom + zero3` with origin `(0, texH / 2)`, the same scale/flip.
    if entry.net_id == 124 {
        if let Some(p) = lookups.proj_sheets.get(&582u16) {
            let sd = sprite_dir as f32;
            let tex_w = p.width as f32;
            let tex_h = p.height as f32;
            // frame.Y == 0 -> `OffsetsPlayerHeadgear[0].Y`.
            let headgear = crate::player::offsets_player_headgear_y(0);
            let mut zero_x = -((p.width / 2) as f32) - 3.0 * sd;
            let mut zero_y = nudge + headgear - ((hit_h as i32 / 2) as f32) - 1.0;
            zero_x *= scale;
            zero_y *= scale;
            if scale == 2.0 {
                zero_y -= 6.0;
            } else if scale == 3.0 {
                zero_y -= 12.0;
            }
            let dst = [
                npc_x + hit_w + zero_x,
                npc_y + hit_h + zero_y - tex_h * 0.5 * scale,
            ];
            let (aw, ah) = (
                lookups.atlas_size.0 as f32,
                lookups.atlas_size.1 as f32,
            );
            let mut p_uv = [
                p.x as f32 / aw,
                p.y as f32 / ah,
                (p.x + p.width) as f32 / aw,
                (p.y + p.height) as f32 / ah,
            ];
            if portrait_flip(entry.net_id) {
                p_uv = crate::render::entities::flip_uv(p_uv, true);
            }
            let sz = [tex_w * scale, tex_h * scale];
            if rotation == 0.0 {
                r.push_ui_sprite(dst, sz, p_uv, tint);
            } else {
                let orig = [0.0, tex_h * 0.5 * scale];
                let (s, c) = rotation.sin_cos();
                let tl = [
                    dst[0] + orig[0] - (orig[0] * c - orig[1] * s),
                    dst[1] + orig[1] - (orig[0] * s + orig[1] * c),
                ];
                r.push_ui_sprite_rot(tl, sz, p_uv, tint, rotation);
            }
        }
    }
    // A08-0104 — `Main.cs:22977-23084` (`if (type == 101)` / `else if
    // (rCurrentNPC.aiStyle == 13)`): the stalk-chain pre-pass drawn ahead of
    // the body for the Clinger and the man-eater family.
    draw_stalk_chains(
        r,
        lookups,
        entry.net_id,
        entry.kind.ai_style(),
        [npc_x, npc_y],
        hit_w,
        hit_h,
        rotation,
    );
    // A08-0106 — `Main.cs:23085-23092`: the Pumpking (327) cloak pre-pass
    // ahead of the body.
    if entry.net_id == 327 {
        draw_pumpking_cloak_pre(r, lookups, [npc_x, npc_y], hit_w, hit_h);
    }
    // A08-0095 — `GetAlpha`'s 521 arm (`NPC.cs:94780-94786`) returns White with
    // A = 150 for the body too (the dummy `GetAlpha` resets to White first).
    let body_tint = if entry.net_id == 521 {
        [tint[0], tint[1], tint[2], tint[3] * 150.0 / 255.0]
    } else {
        tint
    };
    // A08-0274 — the trimmed source frame draws at its natural height
    // `(frame_h - trim) * scale` (full height unless 182/289).
    let draw_dh = dh - trim * scale;
    if rotation == 0.0 {
        r.push_ui_sprite([x, y], [dw, draw_dh], uv, body_tint);
    } else {
        // `DrawNPCDirect` draws at the NPC centre with origin = frame/2
        // (`Main.cs:22513+`, the `npc.rotation` arm): rotate about the
        // frame centre. `push_ui_sprite_rot` pivots the top-left, so shift
        // it by `origin − R(rot)·origin` (the `push_sprite_origin_rot`
        // form, `sprite.rs:786-801`).
        // `Main.cs:23491-23498` overrides `halfSize` to (55, 107) for the Eye
        // of Cthulhu (4) and the Twins (125/126); the draw's origin is
        // `halfSize * npc.scale`, so the pivot is (55, 107)*scale, not the
        // frame centre (`Main.cs:25179`, `:26848`).
        let origin = if matches!(entry.net_id, 4 | 125 | 126) {
            // `halfSize = new Vector2(55f, 107f)` (`Main.cs:23491-23498`); XNA
            // applies `npc.scale` to the origin, so both axes scale.
            [55.0 * scale, 107.0 * scale]
        } else if entry.net_id == 620 {
            // `Main.cs:23772`: `frame.Size() * 0.5 + (-4 * spriteDirection, 0)`.
            [dw * 0.5 - shark_x, dh * 0.5]
        } else {
            [dw * 0.5, dh * 0.5]
        };
        let (s, c) = rotation.sin_cos();
        let tl = [
            x + origin[0] - (origin[0] * c - origin[1] * s),
            y + origin[1] - (origin[0] * s + origin[1] * c),
        ];
        r.push_ui_sprite_rot(tl, [dw, draw_dh], uv, body_tint, rotation);
    }
    // A08-0105/A08-0106 — `Main.cs:26143-26543` / `:26664-26894`: the default
    // arm's post-body overlays (GlowMask switch + named-sheet rows).
    draw_portrait_overlays(
        r,
        lookups,
        entry,
        mods,
        [npc_x, npc_y],
        [hit_w, hit_h],
        [x, y],
        [dw, dh],
        fw,
        fh,
        frame,
        scale,
        rotation,
        portrait_flip(entry.net_id) ^ (afterglow && matches!(entry.net_id, 568..=571)),
    );
    if let Some(ag) = afterglow_dummy.as_ref() {
        draw_afterglow_post(
            r,
            lookups,
            entry.net_id,
            [npc_x, npc_y],
            hit_w,
            hit_h,
            scale,
            fw,
            fh,
            frame,
            [x, y],
            uv,
            nudge,
            sprite_dir,
            ag,
        );
    }
}

/// The icon's horizontal flip — `UnlockableNPCEntryIcon.Update` writes
/// `direction = spriteDirection = Direction ?? -1` then lets `SpriteDirection`
/// override (`:92-96`), and `DrawNPCDirect` mirrors when the final value is 1
/// (`Main.cs:23124-23128`). K6-23.
fn portrait_flip(net_id: i32) -> bool {
    super::bestiary_draw_offsets::get(net_id)
        .is_some_and(|m| m.sprite_direction.or(m.direction) == Some(1))
}

/// The default-mask `BodyGlowPlan` tint under the bestiary dummy (`alpha ==
/// 0`, `GetAlpha(White) == White`): the `Main.cs:25511-26894` bytes.
fn portrait_glow_tint(tint: crate::npc_glow::NpcGlowTint) -> [f32; 4] {
    use crate::npc_glow::NpcGlowTint as T;
    match tint {
        T::Grey255A0 | T::Crawltipede => [1.0, 1.0, 1.0, 0.0],
        T::Grey255A255 => [1.0, 1.0, 1.0, 1.0],
        T::Grey128A0 | T::Grey128A0Shimmer => {
            [128.0 / 255.0, 128.0 / 255.0, 128.0 / 255.0, 0.0]
        }
        T::Grey127A0 => [127.0 / 255.0, 127.0 / 255.0, 127.0 / 255.0, 0.0],
        T::WhiteA0 => [1.0, 1.0, 1.0, 0.0],
        T::WhiteA100 => [1.0, 1.0, 1.0, 100.0 / 255.0],
        T::Grey200A100 => [
            200.0 / 255.0,
            200.0 / 255.0,
            200.0 / 255.0,
            100.0 / 255.0,
        ],
        T::Grey200A200 => [
            200.0 / 255.0,
            200.0 / 255.0,
            200.0 / 255.0,
            200.0 / 255.0,
        ],
        T::Grey200A0 => [200.0 / 255.0, 200.0 / 255.0, 200.0 / 255.0, 0.0],
        T::White200 => [1.0, 1.0, 1.0, 200.0 / 255.0],
        T::Grey200A100Half => [
            100.0 / 255.0,
            100.0 / 255.0,
            100.0 / 255.0,
            50.0 / 255.0,
        ],
        T::Turret387 => [0.75, 0.75, 0.75, 0.75],
    }
}

/// A08-0105/A08-0106 — the `rCurrentNPC.frame` pixel rect `(0, frame*fh, fw,
/// fh)` sampled from a keyed sheet (`Images/<name>`), flipped when the body
/// is (`spriteEffects`).
fn portrait_overlay_uv(
    lookups: &Lookups,
    name: &str,
    frame: usize,
    fw: f32,
    fh: f32,
    flip: bool,
) -> Option<[f32; 4]> {
    let sy = (frame as f32 * fh).round() as i32;
    let uv = lookups.glow_uv(name, 0, sy, fw.max(0.0) as u32, fh.max(0.0) as u32)?;
    Some(if flip {
        crate::render::entities::flip_uv(uv, true)
    } else {
        uv
    })
}

/// UV, width and height of a whole keyed sheet (`sourceRectangle: null`).
fn portrait_full_uv(lookups: &Lookups, name: &str, flip: bool) -> Option<([f32; 4], f32, f32)> {
    let (uv, w, h) = lookups.glow_frame_uv(name)?;
    Some((
        if flip {
            crate::render::entities::flip_uv(uv, true)
        } else {
            uv
        },
        w,
        h,
    ))
}

/// Deterministic stand-in for the `Main.rand.Next(-10, 11) * 0.2` jitter of
/// the Pumpking / TreeFace ghost copies (`Main.cs:26260`/`:26270`): the UI
/// draw owns no `Main.rand` stream, so a hash of the icon clock + copy index
/// drives the ±2 px offset instead.
fn portrait_jitter(seed: u32) -> [f32; 2] {
    let mut h = seed.wrapping_mul(1664525).wrapping_add(1013904223);
    h ^= h >> 13;
    let x = (h % 21) as i32 - 10;
    h = h.wrapping_mul(1664525).wrapping_add(1013904223);
    h ^= h >> 13;
    let y = (h % 21) as i32 - 10;
    [x as f32 * 0.2, y as f32 * 0.2]
}

/// A08-0106 — `Main.cs:23085-23092`: the Pumpking (327) cloak pre-pass
/// (`localAI[1] == 0` row of the 5-row strip, `Center + (0, 80)`, origin =
/// half the row, `GetBestiaryEntryColor()` = White).
fn draw_pumpking_cloak_pre(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    npc: [f32; 2],
    hit_w: f32,
    hit_h: f32,
) {
    let Some(rect) = lookups.glow_sheets.get("PumpkingCloak") else {
        return;
    };
    let row_h = (rect.height / 5).max(1);
    let Some(uv) = lookups.glow_uv("PumpkingCloak", 0, 0, rect.width, row_h) else {
        return;
    };
    let (w, h) = (rect.width as f32, row_h as f32);
    let cx = npc[0] + hit_w * 0.5;
    let cy = npc[1] + hit_h * 0.5 + 80.0;
    r.push_ui_sprite([cx - w * 0.5, cy - h * 0.5], [w, h], uv, [1.0; 4]);
}

/// A08-0105/A08-0106 — the `DrawNPCDirect` default arm's post-body overlays
/// for the bestiary icon dummy (`Main.cs:26143-26543` and the
/// `:26664-26894` switch):
/// * the GlowMask switch through [`crate::npc_glow::body_glow_plan`] plus the
///   416 rider arm (`:25638-25642`) which the entity renderer draws via 415;
/// * the Fire Imp / gem critter / Firefly / Lavafly / Martian / Knight
///   named-sheet rows;
/// * Retinazer's EyeLaser (125), the Probe (139), Pumpking (327 face),
///   Mourning Wood (325 TreeFace), Ice Queen (345), Brain Scrambler (381
///   Extra[0] + GlowMask[24]), Ray Gunner (382 Extra[1]), Martian Walker
///   (520 GlowMask[164] + Extra[56] + GlowMask[165]) and King Slime (50
///   Extra[39]).
/// Skipped: the Reaper/Wraith/Chaos oldPos trails (their dummy oldPos is the
/// standing position and the C# byte-wrap colours come from `Main.rand`-style
/// draws the UI does not own). The 327/325 ghost jitter uses [`portrait_jitter`].
#[allow(clippy::too_many_arguments)]
fn draw_portrait_overlays(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    entry: &crate::bestiary::BestiaryEntryDef,
    mods: Option<&super::bestiary_draw_offsets::BestiaryDrawModifiers>,
    npc: [f32; 2],
    hit: [f32; 2],
    body_tl: [f32; 2],
    body_size: [f32; 2],
    fw: f32,
    fh: f32,
    frame: usize,
    scale: f32,
    rotation: f32,
    flip: bool,
) {
    use crate::npc_glow::{NpcGlowGhosts, body_glow_plan};
    let net_id = entry.net_id;
    let [x, y] = body_tl;
    let [dw, dh] = body_size;
    if rotation != 0.0 {
        // Only Retinazer (125, rotation -0.75) carries a draw-offset
        // rotation: its EyeLaser (`Main.cs:26159-26161`) draws at the same
        // rotated anchor/origin (55, 107) as the body.
        if net_id == 125 {
            if let Some(euv) = portrait_overlay_uv(lookups, "Eye_Laser", frame, fw, fh, flip) {
                let origin = [55.0 * scale, 107.0 * scale];
                let (s, c) = rotation.sin_cos();
                let tl = [
                    x + origin[0] - (origin[0] * c - origin[1] * s),
                    y + origin[1] - (origin[0] * s + origin[1] * c),
                ];
                r.push_ui_sprite_rot(tl, [dw, dh], euv, [1.0, 1.0, 1.0, 0.0], rotation);
            }
        }
        return;
    }
    let ghost_tint = [64.0 / 255.0, 64.0 / 255.0, 64.0 / 255.0, 0.0];
    // The dummy velocity `(-Velocity, 0)` (`direction = Direction ?? -1`,
    // `UnlockableNPCEntryIcon.cs:92-96,180-190`).
    let vx = mods
        .map(|m| m.velocity * m.direction.unwrap_or(-1) as f32)
        .unwrap_or(0.0);
    // `Main.cs:26664-26894`: the type switch. 392/394/395 use the
    // centre-floored arm (not this anchor) and are skipped.
    if net_id == 416 {
        // `Main.cs:25638-25642`: the rider's GlowMask[156] + 4 ghosts; the
        // dummy has no mount (`ai[0] == 0`), so the ghosts stay put.
        if let Some(gname) = crate::render::entities::npc_glow_sheet_name(156) {
            if let Some(guv) = portrait_overlay_uv(lookups, gname, frame, fw, fh, flip) {
                r.push_ui_sprite([x, y], [dw, dh], guv, [1.0; 4]);
                for _ in 0..4 {
                    r.push_ui_sprite([x, y], [dw, dh], guv, ghost_tint);
                }
            }
        }
    } else if let Some(plan) = body_glow_plan(net_id as u16, 0, 0).filter(|p| !p.centre_anchor) {
        if let Some(gname) = crate::render::entities::npc_glow_sheet_name(plan.mask) {
            if let Some(guv) = portrait_overlay_uv(lookups, gname, frame, fw, fh, flip) {
                let gtint = portrait_glow_tint(plan.tint);
                let tl = [x - plan.origin_x * scale, y + (plan.y_plus - 4.0)];
                let size = [dw, dh];
                // `GetAlpha(White) - 0.5` length = sqrt(3 * 0.25).
                let len = (3.0f32 * 0.25).sqrt();
                let radius = plan.ghost_base + len * plan.ghost_base;
                let ghost_at = |idx: u32| -> [f32; 2] {
                    let a = idx as f32 * std::f32::consts::FRAC_PI_2;
                    let (s, c) = a.sin_cos();
                    if plan.ghosts == NpcGlowGhosts::UnitXBefore {
                        [tl[0] + c * plan.ghost_base, tl[1] + s * plan.ghost_base]
                    } else if plan.ghosts == NpcGlowGhosts::UnitXAfter {
                        [tl[0] + c * 4.0, tl[1] + s * 4.0]
                    } else {
                        [tl[0] + vx * c * radius, tl[1] + vx * s * radius]
                    }
                };
                if plan.ghosts == NpcGlowGhosts::UnitXBefore {
                    for i in 0..4u32 {
                        r.push_ui_sprite(ghost_at(i), size, guv, ghost_tint);
                    }
                }
                r.push_ui_sprite(tl, size, guv, gtint);
                if matches!(plan.ghosts, NpcGlowGhosts::Velocity | NpcGlowGhosts::UnitXAfter) {
                    for i in 0..4u32 {
                        r.push_ui_sprite(ghost_at(i), size, guv, ghost_tint);
                    }
                }
                // `Main.cs:26585-26586`: CultistTablet 437 then draws
                // GlowMask[108] on the FULL sheet at the same anchor.
                if net_id == 437 {
                    if let Some((full_uv, gw, gh)) = portrait_full_uv(lookups, "Glow_108", flip) {
                        r.push_ui_sprite(
                            tl,
                            [gw * scale, gh * scale],
                            full_uv,
                            [1.0, 1.0, 1.0, 200.0 / 255.0],
                        );
                    }
                }
            }
        }
    }
    // `Main.cs:26163-26166`: the Probe (139) named sheet.
    if net_id == 139 {
        if let Some(uvp) = portrait_overlay_uv(lookups, "Probe", frame, fw, fh, flip) {
            r.push_ui_sprite([x, y], [dw, dh], uvp, [1.0, 1.0, 1.0, 0.0]);
        }
    }
    // `Main.cs:26666-26694` (`case 50`): King Slime's Extra[39] after the
    // body (`Center - (70 - num307) * scale`, drawn at scale 1, centred).
    if net_id == 50 {
        if let Some((euv, ew, eh)) = portrait_full_uv(lookups, "Extra_39", false) {
            let num307 = match frame {
                0 => 2.0,
                1 => -6.0,
                2 => 2.0,
                3 => 10.0,
                4 => 2.0,
                5 => 0.0,
                _ => 0.0,
            };
            let c = [
                npc[0] + hit[0] * 0.5,
                npc[1] + hit[1] * 0.5 - (70.0 - num307) * scale,
            ];
            r.push_ui_sprite([c[0] - ew * 0.5, c[1] - eh * 0.5], [ew, eh], euv, [1.0; 4]);
        }
    }
    // `Main.cs:26254-26262` / `:26264-26272`: Pumpking face and Mourning
    // Wood's TreeFace, both White plus 9 ghost copies `(110 - i*10)` with the
    // ±2 px jitter (portrait_jitter stand-in for `rand.Next(-10, 11) * 0.2`).
    if net_id == 327 || net_id == 325 {
        let name = if net_id == 327 { "PumpkingFace" } else { "TreeFace" };
        if let Some(uvf) = portrait_overlay_uv(lookups, name, frame, fw, fh, flip) {
            r.push_ui_sprite([x, y], [dw, dh], uvf, [1.0; 4]);
            let clock = (ICON_GLOBAL_TIME.with(|c| c.get()) * 60.0) as u32;
            for i in 1..10u32 {
                let v = (110 - i as i32 * 10) as f32 / 255.0;
                let j = portrait_jitter(
                    clock ^ (net_id as u32).rotate_left(16) ^ i,
                );
                r.push_ui_sprite([x + j[0], y + j[1]], [dw, dh], uvf, [v, v, v, v]);
            }
        }
    }
    // `Main.cs:26274-26280`: Ice Queen's white sprite + four trail copies
    // `- velocity * i * 0.2` at `(100 - i*10)` all-channel grey.
    if net_id == 345 {
        if let Some(uvi) = portrait_overlay_uv(lookups, "IceQueen", frame, fw, fh, flip) {
            r.push_ui_sprite([x, y], [dw, dh], uvi, [1.0; 4]);
            for i in 1..5u32 {
                let c = (100 - i as i32 * 10) as f32 / 255.0;
                r.push_ui_sprite(
                    [x - vx * i as f32 * 0.2, y],
                    [dw, dh],
                    uvi,
                    [c, c, c, c],
                );
            }
        }
    }
    // `Main.cs:26282-26289`: Firefly (355) / Lightning Bug (358).
    if matches!(net_id, 355 | 358) {
        let name = if net_id == 355 { "Firefly" } else { "LightningBug" };
        if let Some(uvf) = portrait_overlay_uv(lookups, name, frame, fw, fh, flip) {
            r.push_ui_sprite([x, y], [dw, dh], uvf, [1.0, 1.0, 1.0, 0.0]);
        }
    }
    // `Main.cs:26366-26520`: Brain Scrambler (381 Extra[0] + GlowMask[24])
    // and Ray Gunner (382 Extra[1]) rider frames: per-row offsets, fixed
    // 32x42 / 30x42 source cells, `num273 = 2` (ai[2] == 0, velocity.Y == 0)
    // → rect y = 88, origin (8, 20), centred on the hitbox.
    if matches!(net_id, 381 | 382) {
        let (name, glows, rect_w, rect_h, offsets): (&str, bool, f32, f32, &[(f32, f32)]) =
            if net_id == 381 {
                (
                    "Extra_0",
                    true,
                    32.0,
                    42.0,
                    &[
                        (8.0, 32.0),
                        (6.0, 72.0),
                        (8.0, 126.0),
                        (6.0, 174.0),
                        (6.0, 224.0),
                        (8.0, 272.0),
                        (10.0, 318.0),
                        (14.0, 366.0),
                        (10.0, 414.0),
                    ],
                )
            } else {
                (
                    "Extra_1",
                    false,
                    30.0,
                    42.0,
                    &[
                        (8.0, 30.0),
                        (6.0, 68.0),
                        (8.0, 120.0),
                        (6.0, 166.0),
                        (6.0, 214.0),
                        (8.0, 260.0),
                        (14.0, 304.0),
                        (14.0, 350.0),
                        (10.0, 396.0),
                    ],
                )
            };
        if let Some(euv) = lookups.glow_uv(name, 0, 88, rect_w as u32, rect_h as u32) {
            let (off_x, off_y) = offsets.get(frame).copied().unwrap_or((0.0, 0.0));
            let half_w = (fw as i32 / 2) as f32;
            let half_h = (fh as i32 / 2) as f32;
            let mut px = off_x - half_w;
            if flip {
                px *= -1.0;
            }
            let py = off_y - (fh as i32) as f32 * frame as f32 - half_h;
            let draw_pos = [npc[0] + hit[0] * 0.5 + px, npc[1] + hit[1] * 0.5 + py];
            let ox = if flip { rect_w - 8.0 } else { 8.0 };
            let tl = [draw_pos[0] - ox * scale, draw_pos[1] - 20.0 * scale];
            let size = [rect_w * scale, rect_h * scale];
            let euv = if flip {
                crate::render::entities::flip_uv(euv, true)
            } else {
                euv
            };
            r.push_ui_sprite(tl, size, euv, [1.0; 4]);
            if glows {
                if let Some(gname) = crate::render::entities::npc_glow_sheet_name(24) {
                    if let Some(guv) = lookups.glow_uv(gname, 0, 88, rect_w as u32, rect_h as u32)
                    {
                        let guv = if flip {
                            crate::render::entities::flip_uv(guv, true)
                        } else {
                            guv
                        };
                        r.push_ui_sprite(tl, size, guv, [1.0, 1.0, 1.0, 0.0]);
                    }
                }
            }
        }
    }
    // `Main.cs:26521-26542`: Martian Walker's GlowMask[164] plus the
    // Extra[56] antenna and its GlowMask[165] at `Top + (0, 20)`, origin
    // (4, 4), whole-sheet draws (`localAI[3] == 0`).
    if net_id == 520 {
        if let Some(gname) = crate::render::entities::npc_glow_sheet_name(164) {
            if let Some(uvi) = portrait_overlay_uv(lookups, gname, frame, fw, fh, flip) {
                r.push_ui_sprite([x, y], [dw, dh], uvi, [1.0, 1.0, 1.0, 0.0]);
            }
        }
        if !flip {
            if let Some((euv, ew, eh)) = portrait_full_uv(lookups, "Extra_56", false) {
                let tl = [
                    npc[0] + hit[0] * 0.5 - 4.0 * scale,
                    npc[1] + 20.0 - 4.0 * scale,
                ];
                r.push_ui_sprite(tl, [ew * scale, eh * scale], euv, [1.0; 4]);
                if let Some((guv, gw, gh)) = portrait_full_uv(lookups, "Glow_165", false) {
                    r.push_ui_sprite(
                        tl,
                        [gw * scale, gh * scale],
                        guv,
                        [1.0, 1.0, 1.0, 0.0],
                    );
                }
            }
        }
    }
}

/// The sheet's vertical frame count for a portrait: `sheet.height /
/// frame.Height` (`NPC.SetFrameSize`/`FindFrame`, used by
/// `UnlockableNPCEntryIcon.Update`, `UnlockableNPCEntryIcon.cs:100-109`).
/// At least one frame; a single-frame sheet stays whole.
fn portrait_frames_y(sheet_h: u32, frame_h: f32) -> usize {
    if frame_h > 0.0 {
        ((sheet_h as f32 / frame_h).round() as usize).max(1)
    } else {
        1
    }
}

/// `DrawNPCDirect_Deerclops`'s 5x5 grid cell (`Main.cs:26933-26945`):
/// `value.Frame(5, 5, frame.Y / 5, frame.Y % 5, 2, 2)` — the sheet's
/// integer `width/5` x `height/5` cell plus `Utils.Frame`'s +2/+2 padding
/// (`Utils.cs:1381-1386`) — and its `rect.Size() * (0.5, 1)` origin with
/// `Y -= 4` and `X = spriteDirection == 1 ? 106 : rect.Width - 106`.
/// Returns `(uv, rect size, origin)`.
fn deerclops_portrait_cell(
    sheet: &tr_render::SheetRect,
    atlas: (u32, u32),
    frame: usize,
    sprite_direction: i32,
) -> ([f32; 4], [f32; 2], [f32; 2]) {
    let cw = sheet.width / 5;
    let ch = sheet.height / 5;
    let fx = (frame / 5) as u32;
    let fy = (frame % 5) as u32;
    let x0 = sheet.x + cw * fx;
    let y0 = sheet.y + ch * fy;
    let (w, h) = ((cw + 2) as f32, (ch + 2) as f32);
    let uv = [
        x0 as f32 / atlas.0 as f32,
        y0 as f32 / atlas.1 as f32,
        (x0 + cw + 2) as f32 / atlas.0 as f32,
        (y0 + ch + 2) as f32 / atlas.1 as f32,
    ];
    let origin_x = if sprite_direction == 1 {
        106.0
    } else {
        w - 106.0
    };
    (uv, [w, h], [origin_x, h - 4.0])
}

/// `Main.cs:24374-24389` — the Dark Mage pair's dedicated `DrawNPCDirect` arm
/// (`type == 564 || type == 565`): `rectangle10 = value.Frame(5, 9, frame.Y /
/// 9, frame.Y % 9)` — `Utils.Frame` INTEGER-divides the 600x972 sheet into
/// 120x108 cells — with `origin = rect.Size() * (0.5, 1)`, `origin.Y -= 10`
/// and `origin.X = spriteDirection == 1 ? 52 : rect.Width - 52`. `cell` is
/// `npc.frame.Y` (the FindFrame 564/565 `y3` ladder, 0 at rest for the icon).
fn dark_mage_portrait_cell(
    sheet: &tr_render::SheetRect,
    atlas: (u32, u32),
    cell: usize,
    sprite_direction: i32,
) -> ([f32; 4], [f32; 2], [f32; 2]) {
    let cw = sheet.width / 5;
    let ch = sheet.height / 9;
    let col = (cell / 9) as u32;
    let row = (cell % 9) as u32;
    let x0 = sheet.x + cw * col;
    let y0 = sheet.y + ch * row;
    let uv = [
        x0 as f32 / atlas.0 as f32,
        y0 as f32 / atlas.1 as f32,
        (x0 + cw) as f32 / atlas.0 as f32,
        (y0 + ch) as f32 / atlas.1 as f32,
    ];
    let origin_x = if sprite_direction == 1 {
        52.0
    } else {
        cw as f32 - 52.0
    };
    (uv, [cw as f32, ch as f32], [origin_x, ch as f32 - 10.0])
}

/// `Utils.Frame(cols, rows, col, row)` over a packed sheet: the source rect
/// divides the sheet by INTEGER cell size (`width / cols`, `height / rows`),
/// returned as atlas UV + the unscaled cell size in pixels.
fn sheet_cell_uv(
    sheet: &tr_render::SheetRect,
    atlas: (u32, u32),
    cols: u32,
    rows: u32,
    col: u32,
    row: u32,
) -> ([f32; 4], [f32; 2]) {
    let cols = cols.max(1);
    let rows = rows.max(1);
    let cw = sheet.width / cols;
    let ch = sheet.height / rows;
    let x0 = sheet.x + cw * col.min(cols - 1);
    let y0 = sheet.y + ch * row.min(rows - 1);
    (
        [
            x0 as f32 / atlas.0 as f32,
            y0 as f32 / atlas.1 as f32,
            (x0 + cw) as f32 / atlas.0 as f32,
            (y0 + ch) as f32 / atlas.1 as f32,
        ],
        [cw as f32, ch as f32],
    )
}

/// XNA `SpriteBatch.Draw(tex, position, frame, color, rotation, origin,
/// scale, effects)`: `pivot` is the XNA `position` the scaled `origin` lands
/// on; `size`/`origin` are already scaled. Rotation 0 takes the top-left path.
fn push_xna_draw(
    r: &mut SpriteRenderer,
    pivot: [f32; 2],
    size: [f32; 2],
    origin: [f32; 2],
    uv: [f32; 4],
    tint: [f32; 4],
    rotation: f32,
) {
    if rotation == 0.0 {
        r.push_ui_sprite(
            [pivot[0] - origin[0], pivot[1] - origin[1]],
            size,
            uv,
            tint,
        );
    } else {
        let (s, c) = rotation.sin_cos();
        let tl = [
            pivot[0] - (origin[0] * c - origin[1] * s),
            pivot[1] - (origin[0] * s + origin[1] * c),
        ];
        r.push_ui_sprite_rot(tl, size, uv, tint, rotation);
    }
}

fn byte_tint(c: [u8; 4]) -> [f32; 4] {
    [
        c[0] as f32 / 255.0,
        c[1] as f32 / 255.0,
        c[2] as f32 / 255.0,
        c[3] as f32 / 255.0,
    ]
}

fn rotate_vec(v: [f32; 2], rotation: f32) -> [f32; 2] {
    let (s, c) = rotation.sin_cos();
    [v[0] * c - v[1] * s, v[0] * s + v[1] * c]
}

fn rotate_about(p: [f32; 2], origin: [f32; 2], rotation: f32) -> [f32; 2] {
    let d = rotate_vec([p[0] - origin[0], p[1] - origin[1]], rotation);
    [origin[0] + d[0], origin[1] + d[1]]
}

/// XNA `Color.Lerp` over byte colours (truncating channel cast).
fn lerp_byte_color(a: [u8; 4], b: [u8; 4], t: f32) -> [u8; 4] {
    let ch = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    [
        ch(a[0], b[0]),
        ch(a[1], b[1]),
        ch(a[2], b[2]),
        ch(a[3], b[3]),
    ]
}

/// A08-0096 — `Main.cs:24014-24045`: the Betsy arm's fixed origins/offsets,
/// with the `spriteEffects2` (`spriteEffects ^ FlipHorizontally`) horizontal
/// mirror applied (`:24021-24045`). Returns `(body_origin, back_origin,
/// front_origin, back_offset, front_offset)` (back = Extra[82], front =
/// Extra[81], offsets = `spinningpoint2` / `spinningpoint`).
fn betsy_portrait_origins(
    frame_w: f32,
    back_w: f32,
    front_w: f32,
    flip: bool,
) -> ([f32; 2], [f32; 2], [f32; 2], [f32; 2], [f32; 2]) {
    // vector15 = Lerp((171, 44), (230, 52), 0.5) + (-50, 30).
    let base = [150.5f32, 78.0];
    let back_off = [79.5f32, -26.0]; // vector14 - vector15
    let front_off = [20.5f32, -34.0]; // vector13 - vector15
    if flip {
        (
            [frame_w - base[0], base[1]],
            [back_w - 16.0, 176.0],
            [front_w - 215.0, 170.0],
            [-back_off[0], back_off[1]],
            [-front_off[0], front_off[1]],
        )
    } else {
        (base, [16.0, 176.0], [215.0, 170.0], back_off, front_off)
    }
}

/// A08-0096 — `Main.cs:24003-24070`: Betsy (551) dedicated `DrawNPCDirect`
/// arm for the bestiary icon dummy (`localAI = 0` -> wing frame 0,
/// `oldPos[i] = position` because `TrailingMode[551] = 7`; the arm's draw
/// scale is the literal `1f`, not `npc.scale`).
#[allow(clippy::too_many_arguments)]
fn draw_betsy_portrait(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    sheet: &tr_render::SheetRect,
    pos: [f32; 2],
    hit_w: f32,
    hit_h: f32,
    frame: usize,
    sprite_dir: i32,
    rotation: f32,
) {
    let center = [pos[0] + hit_w * 0.5, pos[1] + hit_h * 0.5];
    let flip = sprite_dir != 1;
    let rows = portrait_rows(551) as usize;
    let body_uv = crate::render::entities::flip_uv(
        sheet_frame_uv(sheet, lookups.atlas_size, 1, rows, frame),
        flip,
    );
    let body_w = sheet.width as f32;
    let body_h = (sheet.height / rows.max(1) as u32) as f32;
    let back = lookups.glow_sheets.get("Extra_82").copied();
    let front = lookups.glow_sheets.get("Extra_81").copied();
    let (back_uv, back_size) = match back {
        Some(s) => {
            let (uv, size) = sheet_cell_uv(&s, lookups.atlas_size, 2, 5, 0, 0);
            (Some(crate::render::entities::flip_uv(uv, flip)), size)
        }
        None => (None, [0.0, 0.0]),
    };
    let (front_uv, front_size) = match front {
        Some(s) => {
            let (uv, size) = sheet_cell_uv(&s, lookups.atlas_size, 2, 5, 0, 0);
            (Some(crate::render::entities::flip_uv(uv, flip)), size)
        }
        None => (None, [0.0, 0.0]),
    };
    let (body_origin, back_origin, front_origin, back_off, front_off) =
        betsy_portrait_origins(body_w, back_size[0], front_size[0], flip);
    let white = [1.0, 1.0, 1.0, 1.0];
    let back_pivot = [
        center[0] + rotate_vec(back_off, rotation)[0],
        center[1] + rotate_vec(back_off, rotation)[1],
    ];
    let front_pivot = [
        center[0] + rotate_vec(front_off, rotation)[0],
        center[1] + rotate_vec(front_off, rotation)[1],
    ];
    // Trail copies (`:24056-24065`): num90 = 9, 6, 3, oldPos[i] = position.
    for step in [9i32, 6, 3] {
        let c = crate::render::special_tiles::xna_scale_color(
            [255, 255, 255, 255],
            1.0 - step as f32 / 10.0,
        );
        let mut c = crate::render::special_tiles::xna_scale_color(c, 0.35);
        c[3] /= 2;
        let col = byte_tint(c);
        if let Some(uv) = back_uv {
            push_xna_draw(r, back_pivot, back_size, back_origin, uv, col, rotation);
        }
        push_xna_draw(
            r,
            center,
            [body_w, body_h],
            body_origin,
            body_uv,
            col,
            rotation,
        );
        if let Some(uv) = front_uv {
            push_xna_draw(r, front_pivot, front_size, front_origin, uv, col, rotation);
        }
    }
    // `:24066-24069`: Extra[82], body, GlowMask[226], Extra[81].
    if let Some(uv) = back_uv {
        push_xna_draw(r, back_pivot, back_size, back_origin, uv, white, rotation);
    }
    push_xna_draw(
        r,
        center,
        [body_w, body_h],
        body_origin,
        body_uv,
        white,
        rotation,
    );
    if let Some(glow) = lookups.glow_sheets.get("Glow_226") {
        let guv = crate::render::entities::flip_uv(
            sheet_frame_uv(glow, lookups.atlas_size, 1, rows, frame),
            flip,
        );
        // color17 = Lerp(White, White, 0.6) with A = 66; `lerpValue2` is
        // forced to `2f` (`:24051`), so the glow scales by 1.3.
        let gcol = byte_tint(crate::render::special_tiles::xna_scale_color(
            [255, 255, 255, 66],
            1.3,
        ));
        push_xna_draw(
            r,
            center,
            [body_w, body_h],
            body_origin,
            guv,
            gcol,
            rotation,
        );
    }
    if let Some(uv) = front_uv {
        push_xna_draw(r, front_pivot, front_size, front_origin, uv, white, rotation);
    }
}

/// A08-0097 — `Main.cs:24108-24110`: the Queen Slime's 2x16 cell
/// (`value17.Frame(2, 16, cell / 16, cell % 16)`) with `Inflate(0, -2)`
/// (top +2, height -4) and `origin = rect.Size() * (0.5, 1)`.
fn queen_slime_portrait_cell(
    sheet: &tr_render::SheetRect,
    atlas: (u32, u32),
    cell: usize,
) -> ([f32; 4], [f32; 2], [f32; 2]) {
    let cols = 2u32;
    let rows = 16u32;
    let cw = sheet.width / cols;
    let ch = sheet.height / rows;
    let col = ((cell / rows as usize) as u32).min(cols - 1);
    let row = ((cell % rows as usize) as u32).min(rows - 1);
    let x0 = sheet.x + cw * col;
    let y0 = sheet.y + ch * row + 2;
    let w = cw;
    let h = ch.saturating_sub(4);
    (
        [
            x0 as f32 / atlas.0 as f32,
            y0 as f32 / atlas.1 as f32,
            (x0 + w) as f32 / atlas.0 as f32,
            (y0 + h) as f32 / atlas.1 as f32,
        ],
        [w as f32, h as f32],
        [w as f32 * 0.5, h as f32],
    )
}

/// `Main.cs:24120-24162`: the Extra[186] slime-blob Y offset per frame row.
fn queen_slime_blob_offset(cell: usize) -> f32 {
    match cell {
        1 | 6 => -10.0,
        3 | 5 => 10.0,
        4 | 12 | 13 | 14 | 15 => 18.0,
        7 | 8 => -14.0,
        9 => -16.0,
        10 => -18.0,
        11 => 20.0,
        20 => -14.0,
        21 | 23 => -18.0,
        22 => -22.0,
        _ => 0.0,
    }
}

/// `Main.cs:24217-24259`: the Extra[177] crown Y offset per frame row.
fn queen_slime_crown_offset(cell: usize) -> f32 {
    match cell {
        1 => -10.0,
        3 | 5 | 6 => 10.0,
        4 | 12 | 13 | 14 | 15 => 18.0,
        7 | 8 => -14.0,
        9 => -16.0,
        10 => -18.0,
        11 => 20.0,
        20 => -14.0,
        21 | 23 => -18.0,
        22 => -22.0,
        _ => 0.0,
    }
}

/// A08-0097 — `Main.cs:24101-24266`: Queen Slime (657) dedicated
/// `DrawNPCDirect` arm for the bestiary dummy (`life == lifeMax`, so the
/// `life <= lifeMax / 2` wings arm never fires; `ai = localAI = 0`,
/// `color19 = Lerp(White, npcColor, 0.5) = White`).
#[allow(clippy::too_many_arguments)]
fn draw_queen_slime_portrait(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    sheet: &tr_render::SheetRect,
    pos: [f32; 2],
    hit_w: f32,
    hit_h: f32,
    scale: f32,
    cell: usize,
    sprite_dir: i32,
    rotation: f32,
    tint: [f32; 4],
) {
    let flip = sprite_dir != 1;
    let center = [pos[0] + hit_w * 0.5, pos[1] + hit_h * 0.5];
    let bottom = [pos[0] + hit_w, pos[1] + hit_h];
    let (uv, size, origin) = queen_slime_portrait_cell(sheet, lookups.atlas_size, cell);
    let uv = crate::render::entities::flip_uv(uv, flip);
    // `:24116-24197`: the Extra[186] slime blob at Center.Y + num101(cell).
    if let Some(blob) = lookups.glow_sheets.get("Extra_186") {
        let (buv, bsize) = sheet_cell_uv(blob, lookups.atlas_size, 1, 1, 0, 0);
        let buv = crate::render::entities::flip_uv(buv, flip);
        let mut pivot = [center[0], center[1] + queen_slime_blob_offset(cell)];
        if rotation != 0.0 {
            pivot = rotate_about(pivot, bottom, rotation);
        }
        push_xna_draw(
            r,
            pivot,
            bsize,
            [bsize[0] * 0.5, bsize[1] * 0.5],
            buv,
            tint,
            rotation,
        );
    }
    // `:24204-24206`: the body at Bottom + (0, 2), origin rect.Size() * (0.5, 1).
    push_xna_draw(
        r,
        [bottom[0], bottom[1] + 2.0],
        [size[0] * scale, size[1] * scale],
        [origin[0] * scale, origin[1] * scale],
        uv,
        tint,
        rotation,
    );
    // `:24213-24265`: the Extra[177] crown at
    // (Center.X, Top.Y - rect.Bottom + 44 + num105(cell)).
    if let Some(crown) = lookups.glow_sheets.get("Extra_177") {
        let (cuv, csize) = sheet_cell_uv(crown, lookups.atlas_size, 1, 1, 0, 0);
        let cuv = crate::render::entities::flip_uv(cuv, flip);
        let mut pivot = [
            center[0],
            pos[1] - csize[1] + 44.0 + queen_slime_crown_offset(cell),
        ];
        if rotation != 0.0 {
            pivot = rotate_about(pivot, bottom, rotation);
        }
        push_xna_draw(
            r,
            pivot,
            csize,
            [csize[0] * 0.5, csize[1] * 0.5],
            cuv,
            tint,
            rotation,
        );
    }
}

/// A08-0098 — `Main.cs:24271-24282`: the Ogre's 5x10 grid cell
/// (`value21.Frame(5, 10, frame.Y / 10, frame.Y % 10)`; `frame.Y` is the raw
/// FindFrame cell for 576/577) with `origin = rect.Size() * (0.5, 1)`,
/// `origin.Y -= 4`, `origin.X = spriteDirection == 1 ? 94 : rect.Width - 94`.
fn ogre_portrait_cell(
    sheet: &tr_render::SheetRect,
    atlas: (u32, u32),
    cell: usize,
    sprite_direction: i32,
) -> ([f32; 4], [f32; 2], [f32; 2]) {
    let (uv, size) = sheet_cell_uv(sheet, atlas, 5, 10, (cell / 10) as u32, (cell % 10) as u32);
    let ox = if sprite_direction == 1 {
        94.0
    } else {
        size[0] - 94.0
    };
    (uv, size, [ox, size[1] - 4.0])
}

/// A08-0099 — `Main.cs:27083-27269`: `DrawNPCDirect_HallowBoss` for the
/// bestiary dummy. `ai[0] = 0` -> no ghost ring (`num5 = num6 = 0`),
/// `AI_120_HallowBoss_IsInPhase2()` is `ai[3] == 1/3` (`NPC.cs:46375-46382`)
/// so `flag = false`, `Opacity = 1` (`UnlockableNPCEntryIcon.cs:165`),
/// `localAI[0] = 0` (the per-card counter is an accepted deviation,
/// `a11-best-03-4`) -> wing frame `(0 / 4) % 11 = 0`; arms via
/// `hallow_boss_arm_frame(0, 0, 0, false)` -> frames 1/1; every colour is
/// `GetAlpha(White) = White`.
#[allow(clippy::too_many_arguments)]
fn draw_empress_portrait(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    sheet: &tr_render::SheetRect,
    pos: [f32; 2],
    hit_w: f32,
    hit_h: f32,
    scale: f32,
    frame: usize,
    sprite_dir: i32,
    rotation: f32,
    tint: [f32; 4],
) {
    use crate::render::empress_draw::{
        empress_half_size, hallow_boss_arm_draws, hallow_boss_arm_frame, hallow_boss_wing_frame,
    };
    let center = [pos[0] + hit_w * 0.5, pos[1] + hit_h * 0.5];
    let flip = sprite_dir == 1; // `npcSpriteEffect = spriteEffects` (no XOR)
    let (arm_count, _left, _right) = hallow_boss_arm_frame(0.0, 0.0, 0.0, false);
    let wing_row = hallow_boss_wing_frame(0.0, 11).max(0) as u32;
    // `:27211` Extra[159] (wings) then `:27217` Extra[157] (shader-pass copy),
    // both Frame(1, 11, 0, (int)(localAI[0] / 4) % 11), origin = rect.Size()/2,
    // scale = npc.scale * 2.
    for name in ["Extra_159", "Extra_157"] {
        if let Some(ws) = lookups.glow_sheets.get(name) {
            let (wuv, wsize) = sheet_cell_uv(ws, lookups.atlas_size, 1, 11, 0, wing_row);
            let wuv = crate::render::entities::flip_uv(wuv, flip);
            let s2 = scale * 2.0;
            push_xna_draw(
                r,
                center,
                [wsize[0] * s2, wsize[1] * s2],
                [wsize[0] * 0.5 * s2, wsize[1] * 0.5 * s2],
                wuv,
                tint,
                rotation,
            );
        }
    }
    // `:27248`: the body at Center, origin halfSize, scale.
    let rows = portrait_rows(636) as usize;
    let body_uv = crate::render::entities::flip_uv(
        sheet_frame_uv(sheet, lookups.atlas_size, 1, rows, frame),
        flip,
    );
    let body_w = sheet.width as f32;
    let body_h = (sheet.height / rows.max(1) as u32) as f32;
    let half = empress_half_size(body_w, body_h, scale);
    push_xna_draw(
        r,
        center,
        [body_w * scale, body_h * scale],
        half,
        body_uv,
        tint,
        rotation,
    );
    // `:27258-27268`: the arm pair, Frame(1, armFrame_Count, 0, armFrame).
    for (is_left, row) in hallow_boss_arm_draws(0.0, 0.0, 0.0, false) {
        let name = if is_left { "Extra_158" } else { "Extra_160" };
        if let Some(asheet) = lookups.glow_sheets.get(name) {
            let (auv, asize) = sheet_cell_uv(
                asheet,
                lookups.atlas_size,
                1,
                arm_count.max(1) as u32,
                0,
                row.max(0) as u32,
            );
            let auv = crate::render::entities::flip_uv(auv, flip);
            push_xna_draw(
                r,
                center,
                [asize[0] * scale, asize[1] * scale],
                [asize[0] * 0.5 * scale, asize[1] * 0.5 * scale],
                auv,
                tint,
                rotation,
            );
        }
    }
}

/// A08-0095 — `Main.cs:23609-23835`'s afterglow switch evaluated for the
/// bestiary icon dummy: `ai`/`localAI` are zero and `npcColor`/`GetAlpha`
/// are White (`NPC.cs:94691-94694`). `localAI[3] = 0` also arms the
/// `localAI[3] < 60` materialise override of the 552-557/561-563/568-573
/// cases (transparent `color11`, `num58 = 1` -> alpha-0 ring copies).
struct AfterglowDummy {
    num52: i32,
    num53: i32,
    num54: i32,
    num55: i32,
    value4: f32,
    num57: i32,
    num58: f32,
    num59: f32,
    color10: [u8; 4],
    amount2: f32,
    materialised: bool,
}

fn afterglow_dummy_params(net_id: i32, global_time: f32, scale: f32) -> Option<AfterglowDummy> {
    let global = global_time % 3600.0;
    let cos_pulse = |period: f32| {
        ((global % period) / period * std::f32::consts::TAU).cos() / 2.0 + 0.5
    };
    let hotpink = |a: u8| [255u8, 105, 180, a];
    let gold = [255u8, 215, 0, 255];
    let turquoise = [64u8, 224, 208, 255];
    let mut p = AfterglowDummy {
        num52: 0,
        num53: 0,
        num54: 1,
        num55: 15,
        value4: scale,
        num57: 0,
        num58: 0.0,
        num59: 0.0,
        color10: [255, 255, 255, 255],
        amount2: 0.0,
        materialised: false,
    };
    match net_id {
        // `case 426` (`:23720-23729`).
        426 => {
            p.num57 = 4;
            p.num59 = 4.0;
            p.num58 = cos_pulse(1.2);
            p.color10 = turquoise;
            p.num52 = 6;
            p.num53 = 2;
            p.num55 = 6;
        }
        // `case 427` (`:23730-23734`).
        427 => {
            p.num52 = 8;
            p.num53 = 2;
            p.num55 = 24;
        }
        // `case 521` (`:23753-23759`).
        521 => {
            p.num52 = 10;
            p.num53 = 2;
            p.num55 = 10;
            p.value4 = 0.3;
        }
        // `case 523` (`:23760-23769`); num60 = localAI[0] = 0, num58 = localAI[1] = 0.
        523 => {
            p.num57 = 3;
            p.num59 = 10.0 * scale;
            p.color10 = hotpink(128);
            p.amount2 = 0.8;
        }
        // `case 541` (`:23706-23712`).
        541 => {
            p.num57 = 4;
            p.num59 = 6.0;
            p.num58 = cos_pulse(2.4);
            p.color10 = gold;
        }
        // `case 542..545` (`:23740-23747`).
        542..=545 => {
            p.num52 = 6;
            p.num53 = 3;
            p.num55 = 12;
        }
        // `case 546` (`:23735-23739`).
        546 => {
            p.num52 = 8;
            p.num53 = 2;
            p.num55 = 24;
        }
        // 552-557/561-563/568-573: the `localAI[3] < 60` materialise override
        // (`:23695-23704`) — num72 = 0 -> num57 = 3, num58 = 1, num59 = 8,
        // color10 = (127, 0, 255, 0), amount2 = 1; color11 = Transparent.
        552..=557 | 561..=563 | 568..=573 => {
            p.num57 = 3;
            p.num58 = 1.0;
            p.num59 = 8.0;
            p.color10 = [127, 0, 255, 0];
            p.amount2 = 1.0;
            p.materialised = true;
        }
        // 558-560/574-575 (`ai[0] != 2` -> num52 = 0), 566/567/578, 583-585,
        // 618 (`ai[0] == 0`), 428: the default zero ring/trail.
        558..=560 | 566 | 567 | 574 | 575 | 578 | 583..=585 | 618 | 428 => {}
        // `case 581` (`:23748-23752`).
        581 => {
            p.num52 = 6;
            p.num53 = 2;
            p.num55 = 18;
        }
        // `case 620` (`:23770-23782`).
        620 => {
            p.num57 = 4;
            p.num59 = 6.0;
            p.num58 = cos_pulse(2.4);
            p.color10 = gold;
            p.num52 = 6;
            p.num53 = 2;
            p.num55 = 18;
        }
        // `case 661` (`:23713-23719`); ai[2] = 0 -> max(cos_pulse, 0).
        661 => {
            p.num57 = 6;
            p.num59 = 6.0;
            p.num58 = cos_pulse(2.4).max(0.0);
        }
        _ => return None,
    }
    Some(p)
}

/// A08-0095 — the afterglow block's pre-body copies (`Main.cs:23836-23865`)
/// for the bestiary dummy: the oldPos trail copies (`num52/num53/num54/
/// num55`, all at `oldPos[i] = position`) and the `num57` ring copies.
/// `body_tl` is the drawn body top-left; `pos` the floored hitbox top-left;
/// `fw`/`fh` the unscaled frame.
#[allow(clippy::too_many_arguments)]
fn draw_afterglow_pre(
    r: &mut SpriteRenderer,
    net_id: i32,
    pos: [f32; 2],
    hit_w: f32,
    hit_h: f32,
    scale: f32,
    fw: f32,
    fh: f32,
    body_tl: [f32; 2],
    uv: [f32; 4],
    nudge: f32,
    ag: &AfterglowDummy,
) {
    // `GetAlpha` on the dummy: White, except 521 (`NPC.cs:94780-94786`,
    // A = 150); every afterglow kind's other arms resolve to White too.
    let base = if net_id == 521 {
        [255u8, 255, 255, 150]
    } else {
        [255u8, 255, 255, 255]
    };
    if ag.num52 > ag.num54 && ag.num53 > 0 {
        let mut i = ag.num54;
        while i < ag.num52 {
            let k = (ag.num52 - i) as f32 / ag.num55 as f32;
            let col = byte_tint(crate::render::special_tiles::xna_scale_color(base, k));
            let scale3 = scale + (ag.value4 - scale) * (1.0 - k);
            let tl = [
                pos[0] + hit_w * 0.5 - fw * scale3 * 0.5,
                pos[1] + hit_h * 0.5 - fh * scale3 * 0.5 + nudge,
            ];
            r.push_ui_sprite(tl, [fw * scale3, fh * scale3], uv, col);
            i += ag.num53;
        }
    }
    if ag.num57 > 0 && !ag.materialised {
        // GetAlpha(Lerp(npcColor, color10, amount)) = White; then
        // Lerp(White, color10, amount2) * (1 - num58) (`:23856-23860`).
        let lerped = lerp_byte_color([255, 255, 255, 255], ag.color10, ag.amount2);
        let scaled =
            crate::render::special_tiles::xna_scale_color(lerped, (1.0 - ag.num58).max(0.0));
        let col = byte_tint(scaled);
        let size = [fw * scale, fh * scale];
        for k in 0..ag.num57 {
            let ang = k as f32 / ag.num57 as f32 * std::f32::consts::TAU;
            let (s, c) = ang.sin_cos();
            let off = [c * ag.num59 * ag.num58, s * ag.num59 * ag.num58];
            let tl = [body_tl[0] + off[0], body_tl[1] + off[1]];
            r.push_ui_sprite(tl, size, uv, col);
        }
    }
}

/// A08-0095 — the afterglow block's post-body overlays (`Main.cs:23870-
/// 24001`) for the bestiary dummy: 427/426 GlowMask[152]/[153], 541
/// GlowMask[216] ring + centre, 661 afterimage ring + `White * 0.1`, 546
/// Extra[76], 618 Extra[129]. The `localAI[3]` gated bits (`568/569`
/// GlowMask[224] + Extra[89] at >= 60, `566/567` Extra[80] at >= 115) and
/// the `ai[0]`-gated 618 ring / 661 num60 are zero for the dummy.
#[allow(clippy::too_many_arguments)]
fn draw_afterglow_post(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    net_id: i32,
    pos: [f32; 2],
    hit_w: f32,
    hit_h: f32,
    scale: f32,
    fw: f32,
    fh: f32,
    frame: usize,
    body_tl: [f32; 2],
    uv: [f32; 4],
    nudge: f32,
    sprite_dir: i32,
    ag: &AfterglowDummy,
) {
    let size = [fw * scale, fh * scale];
    if matches!(net_id, 426 | 427) {
        let name = if net_id == 427 {
            "Glow_152"
        } else {
            "Glow_153"
        };
        if let Some(g) = lookups.glow_sheets.get(name) {
            let rows = portrait_rows(net_id) as usize;
            let guv = crate::render::entities::flip_uv(
                sheet_frame_uv(g, lookups.atlas_size, 1, rows, frame),
                sprite_dir == 1,
            );
            let c = if net_id == 427 {
                [255u8, 255, 255, 0]
            } else {
                [128u8, 128, 128, 0]
            };
            // `:23873/:23876`: Bottom + (-W*scale/2, -rowH*scale + 4 + num47).
            let tl = [
                pos[0] + hit_w - fw * scale * 0.5,
                pos[1] + hit_h - fh * scale + 4.0 + nudge,
            ];
            r.push_ui_sprite(tl, size, guv, byte_tint(c));
        }
    }
    if net_id == 541 {
        if let Some(g) = lookups.glow_sheets.get("Glow_216") {
            let rows = portrait_rows(541) as usize;
            let guv = crate::render::entities::flip_uv(
                sheet_frame_uv(g, lookups.atlas_size, 1, rows, frame),
                sprite_dir == 1,
            );
            // Ring copies: GetAlpha -> White, then `* (1 - num58)`.
            let ring = byte_tint(crate::render::special_tiles::xna_scale_color(
                [255, 255, 255, 255],
                (1.0 - ag.num58).max(0.0),
            ));
            let radius = 4.0 * ag.num58 + 2.0;
            for k in 0..ag.num57 {
                let ang = k as f32 / ag.num57 as f32 * std::f32::consts::TAU;
                let (s, c) = ang.sin_cos();
                let tl = [body_tl[0] + c * radius, body_tl[1] + s * radius];
                r.push_ui_sprite(tl, size, guv, ring);
            }
            // The centre copy uses color12 itself:
            // `Color(127,127,127,0).MultiplyRGBA(Gold)` = (127, 107, 0, 0).
            r.push_ui_sprite(body_tl, size, guv, byte_tint([127, 107, 0, 0]));
        }
    }
    if net_id == 661 {
        // `GetAlpha` resets the hsl colour to White; then `*= 1 - num58*0.5`
        // and `A = 0` (`:23899-23902`); radius `(2 + ai[2]) * num58 + 2`.
        let dim =
            crate::render::special_tiles::xna_scale_color([255, 255, 255, 255], 1.0 - ag.num58 * 0.5);
        let ring = byte_tint([dim[0], dim[1], dim[2], 0]);
        let radius = 2.0 * ag.num58 + 2.0;
        for k in 0..ag.num57 {
            let ang = k as f32 / ag.num57 as f32 * std::f32::consts::TAU;
            let (s, c) = ang.sin_cos();
            let tl = [body_tl[0] + c * radius, body_tl[1] + s * radius];
            r.push_ui_sprite(tl, size, uv, ring);
        }
        // `new Color(255, 255, 255, 0) * 0.1f` = (25, 25, 25, 0).
        let center =
            byte_tint(crate::render::special_tiles::xna_scale_color([255, 255, 255, 0], 0.1));
        r.push_ui_sprite(body_tl, size, uv, center);
    }
    if net_id == 546 {
        if let Some(extra) = lookups.glow_sheets.get("Extra_76") {
            let rows = portrait_rows(546) as usize;
            let euv = crate::render::entities::flip_uv(
                sheet_frame_uv(extra, lookups.atlas_size, 1, rows, frame),
                sprite_dir == 1,
            );
            r.push_ui_sprite(body_tl, size, euv, byte_tint([255, 255, 255, 200]));
        }
    }
    if net_id == 618 {
        if let Some(extra) = lookups.glow_sheets.get("Extra_129") {
            let rows = portrait_rows(618) as usize;
            let euv = crate::render::entities::flip_uv(
                sheet_frame_uv(extra, lookups.atlas_size, 1, rows, frame),
                sprite_dir == 1,
            );
            r.push_ui_sprite(body_tl, size, euv, [1.0, 1.0, 1.0, 1.0]);
        }
    }
}

/// A08-0100 — `Main.cs:27031`: `num2 = (whoAmI * 0.11f + timeForVisualEffects
/// / 360f) % 1f` with `whoAmI = 0` for the bestiary cache.
fn faeling_hue(tve: f32) -> f32 {
    (tve / 360.0) % 1.0
}

/// A08-0100 — `Main.cs:27025-27081`: `DrawNPCDirect_Faeling` for the
/// bestiary dummy. The 88x110 sheet is a 4x5 grid of 22x22 cells drawn at
/// `NPC.Center` with `origin = cell/2`. `oldPos.Length` is 10 (`NPC.cs:6133`)
/// so the `num13 = 4; num13 >= 5` step-3 trail loop never runs; the drawn
/// layers are `Frame(4,5,2)` additive white (`Color(255,255,255,0)`),
/// `Frame(4,5,1,frame)` White A=127, `Frame(4,5,0,frame)` hsl(tve/360, 1,
/// 0.65) A=127, and the two unflipped `Frame(4,5,3,0)` / `Frame(4,5,3,1)`
/// wings pulsing with `scale * num17` (`SpriteEffects.None`).
#[allow(clippy::too_many_arguments)]
fn draw_faeling_portrait(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    sheet: &tr_render::SheetRect,
    pos: [f32; 2],
    hit_w: f32,
    hit_h: f32,
    scale: f32,
    frame: usize,
    sprite_dir: i32,
    rotation: f32,
    tve: f32,
) {
    let center = [pos[0] + hit_w * 0.5, pos[1] + hit_h * 0.5];
    let flip = sprite_dir == 1;
    let row = (frame as u32).min(4);
    let cell = |col: u32, r: u32| sheet_cell_uv(sheet, lookups.atlas_size, 4, 5, col, r);
    let (uv2, cell_size) = cell(2, 0);
    let (uv3, _) = cell(1, row);
    let (uv0, _) = cell(0, row);
    let (uv4, _) = cell(3, 0);
    let (uv5, _) = cell(3, 1);
    let (cw, ch) = (cell_size[0], cell_size[1]);
    let size = [cw * scale, ch * scale];
    let origin = [cw * 0.5 * scale, ch * 0.5 * scale];
    let flip_uv = |uv: [f32; 4]| crate::render::entities::flip_uv(uv, flip);
    // `:27032-27033`: hslToRgb(num2, 1f, 0.65f); color.A /= 2.
    let body = crate::ui::color::hsl_to_rgb(faeling_hue(tve) as f64, 1.0, 0.65, 255);
    let body = [body[0], body[1], body[2], body[3] / 2];
    // `:27038-27039, 27067`: Frame(4,5,2) with `Color(255,255,255,0)` (XNA
    // premultiplied additive white).
    push_xna_draw(
        r,
        center,
        size,
        origin,
        flip_uv(uv2),
        [1.0, 1.0, 1.0, 0.0],
        rotation,
    );
    // `:27068-27071`: Frame(4,5,1,frame), White with A /= 2.
    push_xna_draw(
        r,
        center,
        size,
        origin,
        flip_uv(uv3),
        [1.0, 1.0, 1.0, 127.0 / 255.0],
        rotation,
    );
    // `:27072`: Frame(4,5,0,frame) in the hsl colour (A = 127).
    push_xna_draw(
        r,
        center,
        size,
        origin,
        flip_uv(uv0),
        crate::ui::color::tint(body),
        rotation,
    );
    // `:27073-27080`: num16 = Clamp(Sin(tve / 60) * 0.3 + 0.3, 0, 1),
    // num17 = 0.8 + Sin(tve / 15 * 2*PI) * 0.3; `Lerp(color,
    // Color(255,255,255,0), 0.5) * num16`; both wings `SpriteEffects.None`.
    let num16 = (((tve as f64) / 60.0).sin() as f32 * 0.3 + 0.3).clamp(0.0, 1.0);
    let num17 = 0.8 + ((tve as f64) / 15.0 * 6.2831854820251465).sin() as f32 * 0.3;
    let wing = crate::ui::color::mul(
        crate::ui::color::lerp(body, [255, 255, 255, 0], 0.5),
        num16,
    );
    let wing_tint = crate::ui::color::tint(wing);
    let wsz = [cw * scale * num17, ch * scale * num17];
    let worigin = [cw * 0.5 * scale * num17, ch * 0.5 * scale * num17];
    push_xna_draw(r, center, wsz, worigin, uv4, wing_tint, rotation);
    push_xna_draw(r, center, wsz, worigin, uv5, wing_tint, rotation);
}

/// A08-0101 — `Main.cs:24883-25065`: the Duke Fishron / Sharkron
/// (370/372/373) oldPos trail fade factors. The bestiary dummy has
/// `ai[0..3] = 0`, so 370 takes `num335 = 7` (`ai[0] == 0`) and 372/373
/// `num335 = 10`; `num337` walks `1, 3, ... < num335` and each copy is
/// `White * (num335 - num337) / 15f`.
fn fishron_trail_fades(net_id: i32) -> Vec<f32> {
    let num335: i32 = if net_id == 370 { 7 } else { 10 };
    (1..num335)
        .step_by(2)
        .map(|num337| (num335 - num337) as f32 / 15.0)
        .collect()
}

/// A08-0101 — `Main.cs:25007-25051`: the centre-anchored body plus its
/// oldPos copies at the same top-left (`oldPos[i] = position` for the
/// dummy: `TrailingMode` 1, `UnlockableNPCEntryIcon.cs:85-91`). `num338`
/// is 0 and the `ai[0] >= 4` DukeFishron aura/glow pass never fires.
fn draw_fishron_portrait(
    r: &mut SpriteRenderer,
    net_id: i32,
    body_tl: [f32; 2],
    dw: f32,
    dh: f32,
    uv: [f32; 4],
    rotation: f32,
) {
    let size = [dw, dh];
    let origin = [dw * 0.5, dh * 0.5];
    let pivot = [body_tl[0] + origin[0], body_tl[1] + origin[1]];
    for fade in fishron_trail_fades(net_id) {
        let col = crate::ui::color::tint(crate::render::special_tiles::xna_scale_color(
            [255, 255, 255, 255],
            fade,
        ));
        push_xna_draw(r, pivot, size, origin, uv, col, rotation);
    }
    push_xna_draw(r, pivot, size, origin, uv, [1.0, 1.0, 1.0, 1.0], rotation);
}

/// A08-0102 — `Main.cs:24688-24730`: the Lunar pillar's GlowMask sheet
/// (493 Stardust GlowMask[132], 507 Nebula [143], 422 Vortex [149],
/// 517 Solar [162]).
fn tower_glow_sheet_name(net_id: i32) -> &'static str {
    match net_id {
        493 => "Glow_132",
        507 => "Glow_143",
        422 => "Glow_149",
        517 => "Glow_162",
        _ => "",
    }
}

/// A08-0102 — `Main.cs:24693/24703/24713/24723`: `num = base + |GetAlpha
/// (White).ToVector3() - (0.5,0.5,0.5)| * k` (`base, k` = 4, 4 for the
/// first three pillars, 2, 9 for Solar; |(0.5,0.5,0.5)| = sqrt(0.75)).
fn tower_glow_radius(net_id: i32) -> f32 {
    let len = (3.0f32 * 0.5 * 0.5).sqrt();
    if net_id == 517 {
        2.0 + len * 9.0
    } else {
        4.0 + len * 4.0
    }
}

/// A08-0102 — `Main.cs:24677-24793`: the four Lunar pillars draw the body
/// centre-anchored (`Center - frame*scale/2 + nudge`) and four additive
/// `Color(64,64,64,0) * Opacity` copies of their own glow mask at
/// `velocity.RotatedBy(i * PI/2) * num` (Solar adds `UnitX * 2`). The
/// dummy's draw modifiers carry no `Velocity`, so the four copies coincide
/// on the body (Solar shifted 2 px right); `IsABestiaryIconDummy` breaks
/// before the shield/forcefield pass (`:24753-24756`).
fn draw_tower_portrait(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    net_id: i32,
    body_tl: [f32; 2],
    dw: f32,
    dh: f32,
    frame: usize,
    uv: [f32; 4],
    rotation: f32,
) {
    let size = [dw, dh];
    let origin = [dw * 0.5, dh * 0.5];
    let center = [body_tl[0] + origin[0], body_tl[1] + origin[1]];
    push_xna_draw(r, center, size, origin, uv, [1.0, 1.0, 1.0, 1.0], rotation);
    let Some(g) = lookups.glow_sheets.get(tower_glow_sheet_name(net_id)) else {
        return;
    };
    let rows = portrait_rows(net_id) as usize;
    let guv = crate::render::entities::flip_uv(
        sheet_frame_uv(g, lookups.atlas_size, 1, rows, frame),
        portrait_flip(net_id),
    );
    let radius = tower_glow_radius(net_id);
    let vel = [0.0f32, 0.0f32]; // the pillars' draw modifiers set no Velocity
    let tint = byte_tint([64, 64, 64, 0]);
    for i in 0..4 {
        let off = rotate_vec(vel, i as f32 * std::f32::consts::FRAC_PI_2);
        let gtl = [
            body_tl[0] + off[0] * radius + if net_id == 517 { 2.0 } else { 0.0 },
            body_tl[1] + off[1] * radius,
        ];
        push_xna_draw(
            r,
            [gtl[0] + origin[0], gtl[1] + origin[1]],
            size,
            origin,
            guv,
            tint,
            rotation,
        );
    }
}

/// A08-0103 — `Main.cs:25650-25668`: `num201 = 5`; for each bar
/// `num203 = 1 - ((GlobalTimeWrappedHourly + i) % 5) / 5`, the tint is
/// `LimeGreen * (1 - num203)` with `A = 0` (premultiplied additive: RGB
/// only) and the draw scale is `num203 * 4`. The dummy's `ai[0]` is 0, so
/// the `ai[0] == 1/2` Lerp-to-Red arms never fire. Returns `(num203, tint)`.
fn probe_bar_phase(i: usize, global_time: f32) -> (f32, [f32; 4]) {
    let num203 = 1.0 - ((global_time + i as f32) % 5.0) / 5.0;
    let c = crate::render::special_tiles::xna_scale_color([50, 205, 50, 255], 1.0 - num203);
    (
        num203,
        [
            c[0] as f32 / 255.0,
            c[1] as f32 / 255.0,
            c[2] as f32 / 255.0,
            0.0,
        ],
    )
}

/// A08-0103 — `Main.cs:25646-25679`: Martian Probe (399) in the default
/// arm. Five iterations × two identical Extra[27] energy bars at
/// `Center + (0, 2)`, rotation PI/2, origin (10, 48), scale `num203 * 4`;
/// the generic bottom-anchored body; `GlowMask[100]` over the body frame
/// with `(127,127,127,0)`; then `Extra[20]` `Frame(1, 4, 0, ai[0]+1)`
/// (dummy row 1) at the body top-left Y + 24 and its `GlowMask[101]` twin.
#[allow(clippy::too_many_arguments)]
fn draw_martian_probe_portrait(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    pos: [f32; 2],
    hit_w: f32,
    hit_h: f32,
    scale: f32,
    frame: usize,
    body_tl: [f32; 2],
    dw: f32,
    dh: f32,
    tint: [f32; 4],
    uv: [f32; 4],
    rotation: f32,
    global_time: f32,
    flip: bool,
) {
    let center = [pos[0] + hit_w * 0.5, pos[1] + hit_h * 0.5];
    if let Some(bar) = lookups.glow_sheets.get("Extra_27") {
        let buv = crate::assets::uv_rect(bar, lookups.atlas_size, 0, 0, bar.width, bar.height);
        let pivot = [center[0], center[1] + 2.0];
        for i in 0..5usize {
            let (num203, col) = probe_bar_phase(i, global_time);
            let s = num203 * 4.0;
            let size = [bar.width as f32 * s, bar.height as f32 * s];
            let origin = [10.0 * s, 48.0 * s];
            for _ in 0..2 {
                push_xna_draw(
                    r,
                    pivot,
                    size,
                    origin,
                    buv,
                    col,
                    std::f32::consts::FRAC_PI_2,
                );
            }
        }
    }
    // `:25670`: the probe body at the generic bottom anchor.
    let body_size = [dw, dh];
    let body_origin = [dw * 0.5, dh * 0.5];
    let body_pivot = [body_tl[0] + body_origin[0], body_tl[1] + body_origin[1]];
    push_xna_draw(r, body_pivot, body_size, body_origin, uv, tint, rotation);
    // `:25671-25672`: GlowMask[100], `(127 - alpha/2, ..., 0)`.
    let rows = portrait_rows(399) as usize;
    if let Some(g) = lookups.glow_sheets.get("Glow_100") {
        let guv = crate::render::entities::flip_uv(
            sheet_frame_uv(g, lookups.atlas_size, 1, rows, frame),
            flip,
        );
        push_xna_draw(
            r,
            body_pivot,
            body_size,
            body_origin,
            guv,
            byte_tint([127, 127, 127, 0]),
            rotation,
        );
    }
    // `:25673-25678`: Extra[20] `Frame(1, 4, 0, (int)ai[0] + 1)` + GlowMask[101].
    if let Some(extra) = lookups.glow_sheets.get("Extra_20") {
        let row = 1u32; // dummy ai[0] = 0 -> Frame(1, 4, 0, 1)
        let (euv, esize) = sheet_cell_uv(extra, lookups.atlas_size, 1, 4, 0, row);
        let top = [
            pos[0] + (hit_w as i32 / 2) as f32 - extra.width as f32 * scale * 0.5,
            body_tl[1] + 24.0,
        ];
        let sz = [esize[0] * scale, esize[1] * scale];
        let epivot = [top[0] + sz[0] * 0.5, top[1] + sz[1] * 0.5];
        push_xna_draw(
            r,
            epivot,
            sz,
            [sz[0] * 0.5, sz[1] * 0.5],
            crate::render::entities::flip_uv(euv, flip),
            tint,
            rotation,
        );
        if let Some(g) = lookups.glow_sheets.get("Glow_101") {
            let (guv, gsize) = sheet_cell_uv(g, lookups.atlas_size, 1, 4, 0, row);
            push_xna_draw(
                r,
                epivot,
                [gsize[0] * scale, gsize[1] * scale],
                [sz[0] * 0.5, sz[1] * 0.5],
                crate::render::entities::flip_uv(guv, flip),
                byte_tint([127, 127, 127, 0]),
                rotation,
            );
        }
    }
}

/// A08-0104 — `UnlockableNPCEntryIcon.AdjustSpecialSpawnRulesForVisuals`
/// (`UnlockableNPCEntryIcon.cs:126-132`): the six `SpecialSpawningRules == 0`
/// ids (43/56/101/175/259/260, `NPCID.cs:206-214`) seed `ai[0]/ai[1]` with
/// `(position - rotation.ToRotationVector2() * -1600f).ToTileCoordinates()`,
/// i.e. `(int)(position.X + cos(rotation)*1600) >> 4` and the same for Y
/// (`Utils.cs:1891-1894`). Other ids keep the ctor zeros.
fn stalk_chain_seed(pos: [f32; 2], rotation: f32, net_id: i32) -> (f32, f32) {
    if !matches!(net_id, 43 | 56 | 101 | 175 | 259 | 260) {
        return (0.0, 0.0);
    }
    let rv = rotate_vec([1.0, 0.0], rotation);
    let px = pos[0] + rv[0] * 1600.0;
    let py = pos[1] + rv[1] * 1600.0;
    (((px as i32) >> 4) as f32, ((py as i32) >> 4) as f32)
}

/// A08-0104 — `Main.cs:22977-23084`: the stalk-chain pre-pass ahead of the
/// body. `type == 101` (Clinger) alternates `Chain10`/`Chain11` (starting
/// with `Chain11`), step `20 * 0.75`, rect `(0, 0, Chain10.Width(), height)`,
/// origin `Chain10.Size()/2`, scale 0.75. `aiStyle == 13` (43/56/175/259/260)
/// steps `num7` px (`28`; 259/260 `12`) toward the seed tile drawing `Chain5`
/// (56, with `Chain4`'s rect/origin), `Chain14` (175), `Chain24` (259),
/// `Chain25` (260) or `Chain4` (43). The dummy uses `GetBestiaryEntryColor`
/// = White for every link (the lighting lookup is skipped).
fn draw_stalk_chains(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    net_id: i32,
    ai_style: u8,
    pos: [f32; 2],
    hit_w: f32,
    hit_h: f32,
    rotation: f32,
) {
    if net_id != 101 && ai_style != 13 {
        return;
    }
    let (ai0, ai1) = stalk_chain_seed(pos, rotation, net_id);
    let target = [ai0 * 16.0 + 8.0, ai1 * 16.0 + 8.0];
    let mut vx = pos[0] + (hit_w as i32 / 2) as f32;
    let mut vy = pos[1] + (hit_h as i32 / 2) as f32;
    let mut dx = target[0] - vx;
    let mut dy = target[1] - vy;
    let rot = dy.atan2(dx) - 1.57;
    let white = [1.0, 1.0, 1.0, 1.0];
    if net_id == 101 {
        let Some(c10) = lookups.glow_sheets.get("Chain10").copied() else {
            return;
        };
        let c11 = lookups.glow_sheets.get("Chain11").copied();
        let (rw, rh) = (c10.width as f32, c10.height as f32);
        let mut flag3 = true;
        let mut flag4 = true;
        let mut guard = 0u32;
        while flag4 && guard < 4096 {
            guard += 1;
            let scale3 = 0.75f32;
            let mut height = 28i32;
            let mut dist = (dx * dx + dy * dy).sqrt();
            if dist < 28.0 * scale3 {
                height = (dist as i32) - 40 + 28;
                flag4 = false;
            }
            if dist <= 0.0 {
                break;
            }
            dist = 20.0 * scale3 / dist;
            dx *= dist;
            dy *= dist;
            vx += dx;
            vy += dy;
            dx = target[0] - vx;
            dy = target[1] - vy;
            let tex = if !flag3 {
                flag3 = true;
                Some(c10)
            } else {
                flag3 = false;
                c11
            };
            let Some(tex) = tex else { continue };
            if height <= 0 {
                continue;
            }
            let uv = crate::assets::uv_rect(
                &tex,
                lookups.atlas_size,
                0,
                0,
                rw as u32,
                height as u32,
            );
            push_xna_draw(
                r,
                [vx, vy],
                [rw * scale3, height as f32 * scale3],
                [rw * 0.5 * scale3, rh * 0.5 * scale3],
                uv,
                white,
                rot,
            );
        }
    } else {
        let chain = match net_id {
            56 => lookups.glow_sheets.get("Chain5").copied().map(|t| {
                let c4 = lookups.glow_sheets.get("Chain4").copied().unwrap_or(t);
                (t, c4.width as f32, c4.height as f32)
            }),
            175 => lookups
                .glow_sheets
                .get("Chain14")
                .copied()
                .map(|t| (t, t.width as f32, t.height as f32)),
            259 => lookups
                .glow_sheets
                .get("Chain24")
                .copied()
                .map(|t| (t, t.width as f32, t.height as f32)),
            260 => lookups
                .glow_sheets
                .get("Chain25")
                .copied()
                .map(|t| (t, t.width as f32, t.height as f32)),
            _ => lookups
                .glow_sheets
                .get("Chain4")
                .copied()
                .map(|t| (t, t.width as f32, t.height as f32)),
        };
        let Some((tex, rw, rh)) = chain else {
            return;
        };
        let thin = matches!(net_id, 259 | 260);
        let mut flag5 = true;
        let mut guard = 0u32;
        while flag5 && guard < 4096 {
            guard += 1;
            let (mut num7, num8): (i32, i32) = if thin { (12, 20) } else { (28, 40) };
            let mut dist = (dx * dx + dy * dy).sqrt();
            if dist < num8 as f32 {
                num7 = (dist as i32) - num8 + num7;
                flag5 = false;
            }
            if dist <= 0.0 {
                break;
            }
            let k = num7 as f32 / dist;
            dx *= k;
            dy *= k;
            vx += dx;
            vy += dy;
            dx = target[0] - vx;
            dy = target[1] - vy;
            if num7 <= 0 {
                continue;
            }
            let uv = crate::assets::uv_rect(
                &tex,
                lookups.atlas_size,
                0,
                0,
                rw as u32,
                num7 as u32,
            );
            push_xna_draw(
                r,
                [vx, vy],
                [rw, num7 as f32],
                [rw * 0.5, rh * 0.5],
                uv,
                white,
                rot,
            );
        }
    }
}

/// The portrait parameters — the `NpcAssets` table's sizes
/// (`render/entities.rs::draw_npcs`) restated per entry; the humanoid arm
/// takes the sheet's own frame (`humanoid_frame`, the C# `SetFrameSize`)
/// and the slime frames are 32x26 scaled by the variant's size scale but
/// drawn `White` (`GetBestiaryEntryColor`, `a11-best-03-7`).
#[allow(clippy::type_complexity)]
fn portrait_data(
    entry: &crate::bestiary::BestiaryEntryDef,
    lookups: &Lookups,
) -> (usize, f32, f32, f32, [f32; 4]) {
    // The sheet index rides `Lookups::bestiary_sheet_index` — the port's
    // order table `BESTIARY_NPC_SHEET_IDS` paired with the vec, derived
    // from the entry's own vanilla `net_id` (the hand-maintained table
    // that used to stand here had drifted twice: the frost trio's, the
    // boss rows' and finally the martian sheets' inserts shifted it).
    // Every sheet read below rides the same helper (`entry_sheet`): the
    // per-arm literal slots that survived here drifted the same way (the
    // Solar Selenian arm read `bestiary_npc_sheets[174]` — one past the
    // 174-entry table's last slot, so its page panicked).
    let sheet_i = entry_sheet_slot(lookups, entry.net_id).unwrap_or(0);
    let white = [1.0, 1.0, 1.0, 1.0];
    let data = match (entry.kind, entry.variant) {
        // `NPC.SetFrameSize` (`NPC.cs:67530`, run at the top of
        // `DrawNPCDirect`, `Main.cs:22939`): the frame is the sheet's own
        // width x its integer `height / npcFrameCount` row. The old
        // literals here were stale (c2391): Golem 245 (186x1218 / 7 ->
        // 186x174, was 140), GolemHead 246 (112x708 / 6 -> 112x118, was
        // 70), the fists 247/248 (50x40, was 40x30), GolemHeadFree 249
        // (112x276 / 2 -> 112x138, was 70), Deerclops 668 (1090x1200 / 8
        // -> 1090x150, was 60x154), SkeletronHand 36 (58x156 / 2 ->
        // 58x78, was 52), WallOfFleshEye 114 (130x212 / 2 -> 130x106, was
        // 100), PrimeCannon 128 (38x76), PrimeSaw 129 (38x156 / 2 ->
        // 38x78), PrimeVice 130 (40x140 / 2 -> 40x70), PrimeLaser 131
        // (40x62) — all were the 52x52 box.
        (NpcKind::Golem, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (186.0, 174.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::GolemHead, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (112.0, 118.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::GolemFistLeft, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (50.0, 40.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::GolemFistRight, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (50.0, 40.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::GolemHeadFree, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (112.0, 138.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::Deerclops, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (1090.0, 150.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::SkeletronHand, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (58.0, 78.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::WallOfFleshEye, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (130.0, 106.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::PrimeCannon, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (38.0, 76.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::PrimeSaw, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (38.0, 78.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::PrimeVice, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (40.0, 70.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::PrimeLaser, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (40.0, 62.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::Slime, Some(v)) => {
            let s = v.stats();
            // `GetBestiaryEntryColor()` returns `Color.White` unconditionally and
            // `GetAlpha` forces white for `IsABestiaryIconDummy`
            // (`NPC.cs:94684-94694`); the variant `NPC.color` tint is NOT applied
            // to the icon (`a11-best-03-7`). The per-variant box stays.
            (sheet_i, 26.0, 32.0 * s.scale, 26.0 * s.scale, white)
        }
        // The hungry (3 frames) / the leech segments (1): the sheet's own
        // frame (NPC_115 44x114 / 3 -> 44x38; NPC_117-119 18x30 / 1).
        (NpcKind::Hungry, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (44.0, 38.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::LeechHead, _) | (NpcKind::LeechBody, _) | (NpcKind::LeechTail, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (18.0, 30.0));
            (sheet_i, h, w, h, white)
        }
        // The eye: the 6-frame sheet's frame (`SetFrameSize`,
        // `NPC.cs:67530`): NPC_4 110x996 / 6 -> 110x166 (c2394 — the width
        // was the stale 100).
        (NpcKind::EyeOfCthulhu, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (110.0, 166.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::ServantOfCthulhu, _) => (sheet_i, 20.0, 20.0, 20.0, white),
        (NpcKind::Slime, None) => (sheet_i, 26.0, 32.0, 26.0, white),
        (NpcKind::DemonEye, _) => (sheet_i, 24.0, 38.0, 24.0, white),
        (NpcKind::WanderingEye, _) => {
            // The 4-frame sheet's frame height rides the sheet itself
            // (`draw_npcs`'s `t.h / 4`).
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 4) as f32)
                .unwrap_or(24.0);
            (sheet_i, h, 38.0, h, white)
        }
        // F1 — the humanoids ride the C# `SetFrameSize` (`NPC.cs:67525-67533`):
        // the sheet's own width and its integer `height / Main.npcFrameCount`
        // row (56 px for most, the Tim's 70), never the retired v1 38x48
        // (40x38) box. One body for every walker; the old per-kind arms and
        // their merge-side duplicates were the same pattern (F2).
        (
            NpcKind::Zombie
            | NpcKind::Guide
            | NpcKind::Skeleton
            | NpcKind::UndeadMiner
            | NpcKind::GoblinSorcerer
            | NpcKind::Tim
            | NpcKind::DarkCaster
            | NpcKind::FireImp
            | NpcKind::Merchant
            | NpcKind::Dryad
            | NpcKind::Nurse
            | NpcKind::ArmsDealer
            | NpcKind::Demolitionist
            | NpcKind::Painter
            | NpcKind::WitchDoctor
            | NpcKind::Clothier
            | NpcKind::TravellingMerchant
            | NpcKind::Angler
            | NpcKind::Wizard
            | NpcKind::Mechanic
            | NpcKind::BoundWizard
            | NpcKind::BoundMechanic
            | NpcKind::Stylist
            | NpcKind::TaxCollector
            | NpcKind::Golfer
            | NpcKind::Zoologist
            | NpcKind::Princess
            | NpcKind::DyeTrader
            | NpcKind::PartyGirl
            | NpcKind::SleepingGolfer
            | NpcKind::WebbedStylist
            | NpcKind::GoblinPeon
            | NpcKind::GoblinThief
            | NpcKind::GoblinWarrior
            | NpcKind::GoblinArcher
            | NpcKind::GoblinTinkerer
            | NpcKind::AngryBones
            | NpcKind::OldMan
            | NpcKind::SantaClaus
            | NpcKind::Truffle
            | NpcKind::Steampunker
            | NpcKind::Cyborg,
            _,
        ) => {
            let (fw, fh) = humanoid_frame(lookups, entry);
            (sheet_i, fh, fw, fh, white)
        }
        (NpcKind::CaveBat, _) => (sheet_i, 18.0, 26.0, 18.0, white),
        (NpcKind::JungleBat, _) => (sheet_i, 18.0, 26.0, 18.0, white),
        (NpcKind::Hellbat, _) => (sheet_i, 18.0, 26.0, 18.0, white),
        (NpcKind::VoodooDemon, _) => (sheet_i, 18.0, 26.0, 18.0, white),
        (NpcKind::EaterOfSouls, _) => (sheet_i, 30.0, 30.0, 30.0, white),
        (NpcKind::Hornet, _) => (sheet_i, 32.0, 34.0, 32.0, white),
        // The volley bees (S1-D-3 W-3): the 4-row strips
        // (`Main.npcFrameCount[210/211] = 4`, `Main.cs:67082`); the frame
        // height rides the sheet itself (`draw_npcs`'s generic anchor).
        (NpcKind::Bee | NpcKind::BeeSmall, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 4) as f32)
                .unwrap_or(12.0);
            (sheet_i, h, h, h, white)
        }
        (NpcKind::MeteorHead, _) => (sheet_i, 22.0, 22.0, 22.0, white),
        // The Desert Djinn: the 16-frame NPC_533 strip's own row height.
        (NpcKind::DesertDjinn, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 16) as f32)
                .unwrap_or(62.0);
            (sheet_i, h, 30.0, h, white)
        }
        (NpcKind::ChaosBall, _) => (sheet_i, 16.0, 16.0, 16.0, white),
        (NpcKind::BurningSphere, _) => (sheet_i, 16.0, 16.0, 16.0, white),
        (NpcKind::WaterSphere, _) => (sheet_i, 16.0, 16.0, 16.0, white),
        (NpcKind::Goldfish, _) => (sheet_i, 18.0, 20.0, 18.0, white),
        (NpcKind::Piranha, _) => (sheet_i, 20.0, 18.0, 20.0, white),
        (NpcKind::Shark, _) => (sheet_i, 24.0, 100.0, 24.0, white),
        // W4-e21 — the bunny pair's portrait: the 18x20 `SetDefaults` box
        // (`NPC.cs:9338-9339`) over the 7-row NPC_46/NPC_540 strips; the
        // frame height rides the sheet itself (the Goldfish's shape).
        (NpcKind::Bunny | NpcKind::PartyBunny, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 7) as f32)
                .unwrap_or(20.0);
            (sheet_i, h, 18.0, h, white)
        }
        // The worm segments: the square sheets.
        (NpcKind::DevourerHead, _) => (sheet_i, 22.0, 22.0, 22.0, white),
        (NpcKind::DevourerBody, _) => (sheet_i, 22.0, 22.0, 22.0, white),
        (NpcKind::DevourerTail, _) => (sheet_i, 22.0, 22.0, 22.0, white),
        (NpcKind::GiantWormHead, _) => (sheet_i, 14.0, 14.0, 14.0, white),
        (NpcKind::GiantWormBody, _) => (sheet_i, 14.0, 14.0, 14.0, white),
        (NpcKind::GiantWormTail, _) => (sheet_i, 14.0, 14.0, 14.0, white),
        (NpcKind::EaterOfWorldsHead, _) => (sheet_i, 38.0, 38.0, 38.0, white),
        (NpcKind::EaterOfWorldsBody, _) => (sheet_i, 38.0, 38.0, 38.0, white),
        (NpcKind::EaterOfWorldsTail, _) => (sheet_i, 38.0, 38.0, 38.0, white),
        // The wyvern head's portrait: the 32x32 single-frame box
        // (`NPC.cs:9943-9944`, `Main.npcFrameCount[87]` = 1). The sheet
        // itself is deferred (the ~71-px atlas headroom, ANALYSIS "The
        // Wyvern family") — `entry_sheet` returns None and the portrait
        // draw skips until the repack; the vanilla's draw modifiers
        // (`NPCID.cs:1811-1819`: the NPC_87 custom path, Position
        // (55, 15), the portrait overrides (4, 10)) ride that wave too.
        // The segments never reach this arm through the catalog (the
        // head's fold, `NPCID.cs:1821-1856`'s `Hide = true`) — the rows
        // exist for the match's exhaustiveness, the same 32x32 box.
        (NpcKind::WyvernHead, _) => (sheet_i, 32.0, 32.0, 32.0, white),
        (NpcKind::WyvernLegs, _)
        | (NpcKind::WyvernBody, _)
        | (NpcKind::WyvernBody2, _)
        | (NpcKind::WyvernBody3, _)
        | (NpcKind::WyvernTail, _) => (sheet_i, 32.0, 32.0, 32.0, white),
        (NpcKind::SleepingAngler, _) => (sheet_i, 8.0, 34.0, 8.0, white),
        // W4-g10 lane 3 — the town pets: the sheet's own row height over
        // the pet strip (28/28/27/14 rows, `Main.npcFrameCount`), the
        // sheet's own width — the `humanoid_draw` shape the world draw
        // rides (`render/entities.rs`'s pet arms).
        (
            NpcKind::TownCat
            | NpcKind::TownDog
            | NpcKind::TownBunny
            | NpcKind::TownSlimeBlue
            | NpcKind::TownSlimeGreen
            | NpcKind::TownSlimeOld
            | NpcKind::TownSlimePurple
            | NpcKind::TownSlimeRainbow
            | NpcKind::TownSlimeRed
            | NpcKind::TownSlimeYellow
            | NpcKind::TownSlimeCopper,
            _,
        ) => {
            let rows = entry.kind.humanoid_frame_count();
            let (fw, fh) = entry_sheet(lookups, entry)
                .map(|s| (s.width as f32, (s.height / rows) as f32))
                .unwrap_or((38.0, 48.0));
            (sheet_i, fh, fw, fh, white)
        }
        // `SetFrameSize` (`NPC.cs:67525-67533`) + `Main.cs:25179`: the draw
        // frame is the SHEET's own width and `height / npcFrameCount`, not the
        // `SetDefaults` hitbox the old literals carried (a09/best-03-1).
        (NpcKind::QueenBee, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (66.0, 66.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::SkeletronHead, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (80.0, 102.0));
            (sheet_i, h, w, h, white)
        }
        // `NPC.SetFrameSize` (`NPC.cs:67530`, c2395): the sheet's own width x
        // integer `height / npcFrameCount` row — WoF 113 142x212 / 2 ->
        // 142x106, Destroyer 134 50x102 / 1 -> 50x102, Fishron 370
        // 202x1298 / 8 -> 202x162, Sharkron 372 120x296 / 4 -> 120x74; the
        // old literals were the SetDefaults hitboxes.
        (NpcKind::WallOfFlesh, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (142.0, 106.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::TheDestroyer, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (50.0, 102.0));
            (sheet_i, h, w, h, white)
        }
        // The segments fold onto the head's entry (never drawn alone);
        // the arms keep the match exhaustive at the SetDefaults boxes.
        (NpcKind::TheDestroyerBody | NpcKind::TheDestroyerTail, _) => {
            (sheet_i, 48.0, 48.0, 48.0, white)
        }
        (NpcKind::Probe, _) => (sheet_i, 30.0, 30.0, 30.0, white),
        // S1-D-3 W-9 fishron: the boss + the Sharkron have their own
        // bestiary entries; the Hide=true hazards fold onto the boss
        // (never drawn alone) — the arms keep the match exhaustive at
        // the SetDefaults boxes (the destroyer-segment precedent).
        (NpcKind::DukeFishron, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (202.0, 162.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::DetonatingBubble, _) => (sheet_i, 36.0, 36.0, 36.0, white),
        (NpcKind::Sharkron, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (120.0, 74.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::Sharkron2, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (120.0, 74.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::SkeletronPrime, _) => {
            // The Prime's own 6-row NPC_127 strip (`Main.npcFrameCount[127]`
            // = 6, 140x940): the sheet frame, not the 102x80 hitbox.
            let (w, h) = npc_frame_size(lookups, entry, (80.0, 102.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::Retinazer, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (100.0, 110.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::Spazmatism, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (100.0, 110.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::Plantera, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (86.0, 86.0));
            (sheet_i, h, w, h, white)
        }
        // The Plantera minions (S1-D-3-wire-plantera-minions): the
        // portrait rests each kind's `SetDefaults` box
        // (`NPC.cs:12364-12437`) - the pumpkin/frost arms' shape.
        (NpcKind::FungiSpore, _) => (sheet_i, 12.0, 12.0, 12.0, white),
        (NpcKind::PlanterasHook, _) => (sheet_i, 40.0, 40.0, 40.0, white),
        (NpcKind::PlanterasTentacle, _) => (sheet_i, 24.0, 24.0, 24.0, white),
        (NpcKind::Spore, _) => (sheet_i, 18.0, 18.0, 18.0, white),
        (NpcKind::BrainOfCthulhu, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (160.0, 110.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::Creeper, _) => (sheet_i, 30.0, 30.0, 30.0, white),
        (NpcKind::BoundGoblin, _) => (sheet_i, 48.0, 34.0, 54.0, white),
        // The frost trio: the 4/5/7-frame strips over the 26x40 frames.
        (NpcKind::SnowmanGangsta, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 4) as f32)
                .unwrap_or(40.0);
            (sheet_i, h, 26.0, h, white)
        }
        (NpcKind::MisterStabby, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 5) as f32)
                .unwrap_or(40.0);
            (sheet_i, h, 26.0, h, white)
        }
        (NpcKind::SnowBalla, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 7) as f32)
                .unwrap_or(40.0);
            (sheet_i, h, 26.0, h, white)
        }
        // The martians: the 9-frame strips over the 18x40 frames (the
        // walker's 8-frame 34x110 sheet, `Main.npcFrameCount[520]` = 8).
        (NpcKind::MartianOfficer, _)
        | (NpcKind::GrayGrunt, _)
        | (NpcKind::GigaZapper, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 9) as f32)
                .unwrap_or(40.0);
            (sheet_i, h, 18.0, h, white)
        }
        // c21966 — `Main.npcFrameCount[386]` = 11 (`Main.cs:2087`), unlike
        // the other martians' 9 rows: `NPC.SetFrameSize` divides by 11.
        (NpcKind::MartianEngineer, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (18.0, 40.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::MartianWalker, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 8) as f32)
                .unwrap_or(110.0);
            (sheet_i, h, 34.0, h, white)
        }
        // The probe: the 8-frame NPC_399 strip over the 42x72 frames.
        (NpcKind::MartianProbe, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 8) as f32)
                .unwrap_or(72.0);
            (sheet_i, h, 42.0, h, white)
        }
        // The drone: the 2-frame NPC_388 strip over the 40x30 frames.
        (NpcKind::MartianDrone, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 2) as f32)
                .unwrap_or(30.0);
            (sheet_i, h, 40.0, h, white)
        }
        // The Tesla Turret (S1-F-13d): the 2-frame NPC_387 strip over the
        // 20x50 frames.
        (NpcKind::MartianTurret, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 2) as f32)
                .unwrap_or(50.0);
            (sheet_i, h, 20.0, h, white)
        }
        // The bubble: hidden in the bestiary (`NPCID.cs:3766-3770`'s
        // `Hide = true`) — it folds onto the Officer's entry, so this arm
        // never renders; the SetDefaults box (18x40, `NPC.cs:13885`/
        // `:13887`) stands as the shape.
        (NpcKind::ForceBubble, _) => (sheet_i, 40.0, 18.0, 40.0, white),
        // The shooters: the 9-frame NPC_381/382 strips over the 18x40
        // frames.
        (NpcKind::BrainScrambler | NpcKind::RayGunner, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 9) as f32)
                .unwrap_or(40.0);
            (sheet_i, h, 18.0, h, white)
        }
        // The rider: the 5-frame NPC_390 strip over the 18x40 frames.
        (NpcKind::ScutlixRider, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 5) as f32)
                .unwrap_or(40.0);
            (sheet_i, h, 18.0, h, white)
        }
        // The carrier: the 6-frame NPC_391 strip over the 60x40 frames.
        (NpcKind::Scutlix, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 6) as f32)
                .unwrap_or(40.0);
            (sheet_i, h, 60.0, h, white)
        }
        // The saucer family: the shell 4-frame, the turret 18-frame, the
        // cannon 8-frame, the core 11-frame strips.
        (NpcKind::MartianSaucer, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 4) as f32)
                .unwrap_or(80.0);
            (sheet_i, h, 150.0, h, white)
        }
        (NpcKind::MartianSaucerTurret, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 18) as f32)
                .unwrap_or(16.0);
            (sheet_i, h, 40.0, h, white)
        }
        (NpcKind::MartianSaucerCannon, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 8) as f32)
                .unwrap_or(36.0);
            (sheet_i, h, 46.0, h, white)
        }
        (NpcKind::MartianSaucerCore, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 11) as f32)
                .unwrap_or(90.0);
            (sheet_i, h, 120.0, h, white)
        }
        // The Dutchman: the 1-frame ship strip + the cannons' 9-frame.
        (NpcKind::FlyingDutchman, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| s.height as f32)
                .unwrap_or(120.0);
            (sheet_i, h, 350.0, h, white)
        }
        (NpcKind::FlyingDutchmanCannon, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 9) as f32)
                .unwrap_or(30.0);
            (sheet_i, h, 30.0, h, white)
        }
        // The DD2 goblins: the 14-frame NPC_552-554 strips over the 18x40
        // frames.
        (NpcKind::DD2GoblinT1 | NpcKind::DD2GoblinT2 | NpcKind::DD2GoblinT3, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 14) as f32)
                .unwrap_or(40.0);
            (sheet_i, h, 18.0, h, white)
        }
        // The support family: the bombers'/skeletons' 18x40 and the
        // javelin throwers' 26x52 strips — `NPC.SetFrameSize`
        // (`NPC.cs:67530`): the bombers (555-557) divide by 17 and the
        // skeletons (566/567) by 9 (`Main.cs:2104-2105`).
        (
            NpcKind::DD2GoblinBomberT1
            | NpcKind::DD2GoblinBomberT2
            | NpcKind::DD2GoblinBomberT3,
            _,
        ) => {
            let (w, h) = npc_frame_size(lookups, entry, (18.0, 40.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::DD2SkeletonT1 | NpcKind::DD2SkeletonT3, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (18.0, 40.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::DD2JavelinT1 | NpcKind::DD2JavelinT2 | NpcKind::DD2JavelinT3, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 14) as f32)
                .unwrap_or(52.0);
            (sheet_i, h, 26.0, h, white)
        }
        // The Dark Mage pair: `NPC_564/565` are 600x972 sheets. `NPC.SetFrameSize`
        // gives 600 x `972 / 9 = 108`; `FindFrame` case 564/565 (`NPC.cs:68877-
        // 68882`) overrides `frame` to 80x80, and the dedicated `DrawNPCDirect`
        // arm (`Main.cs:24374-24434`) then draws the 5x9 grid cell 120x108
        // (`Frame(5, 9, frame.Y / 9, frame.Y % 9)`) — see `dark_mage_portrait_cell`.
        (NpcKind::DD2DarkMage, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (600.0, 108.0));
            (sheet_i, h, w, h, white)
        }
        // Betsy: the 11-frame NPC_551 strip over the 190x90 frames.
        (NpcKind::DD2Betsy, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 11) as f32)
                .unwrap_or(90.0);
            (sheet_i, h, 190.0, h, white)
        }
        // The WitherBeast: the 17-frame NPC_568 strip over the 18x40 frames
        // (`Main.npcFrameCount[568]` = 17, `Main.cs:2105`).
        (NpcKind::DD2WitherBeast, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (18.0, 40.0));
            (sheet_i, h, w, h, white)
        }
        // The tavernkeeper: the 25-frame NPC_550 strip over the 18x40
        // (`Main.npcFrameCount[550]` = 25, `Main.cs:2104`).
        (NpcKind::DD2Bartender, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (18.0, 40.0));
            (sheet_i, h, w, h, white)
        }
        // The crystal: the NPC_548 strip over the 40x40 frames.
        (NpcKind::DD2EterniaCrystal, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| s.height as f32)
                .unwrap_or(40.0);
            (sheet_i, h, 40.0, h, white)
        }
        // fix15 H34 — the Lunatic Cultist's own NPC_439 strip: sixteen
        // 46x64 rows (`Main.npcFrameCount[439]` = 16, `Main.cs:2092`),
        // frame 0 at the `NPCID.Sets.NPCBestiaryDrawOffset[439]` row
        // (`NPCID.cs:4161-4167`: Velocity 1, scale 1, no frame override).
        (NpcKind::AncientCultist, _) => {
            let (fw, fh) = entry_sheet(lookups, entry)
                .map(|s| (s.width as f32, (s.height / 16) as f32))
                .unwrap_or((46.0, 64.0));
            (sheet_i, fh, fw, fh, white)
        }
        // The towers: the 1-frame NPC_493/507/517 strips.
        // The four pillars: the single 174x364 frames (the sheet's own
        // height — the hand-held 270 read of `bestiary_npc_sheets[111]`
        // was the Stardust row for every kind).
        (
            NpcKind::StardustTower
            | NpcKind::NebulaTower
            | NpcKind::SolarTower
            | NpcKind::VortexTower,
            _,
        ) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| s.height as f32)
                .unwrap_or(364.0);
            (sheet_i, h, 174.0, h, white)
        }
        // The Old One's Army's lane gate (M4-EVENT-18): the 78x130 NPC_549
        // frame — `NPC.SetFrameSize` (`NPC.cs:67530`) divides the sheet by
        // `Main.npcFrameCount[549]` = 8 (`Main.cs:2103`).
        (NpcKind::DD2LanePortal, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (78.0, 130.0));
            (sheet_i, h, w, h, white)
        }
        // The Old One's Army's tier-2/3 families (M4-EVENT-19):
        // their own sheets and `Main.npcFrameCount` rows.
        (NpcKind::DD2WyvernT1, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 5) as f32)
                .unwrap_or(38.0);
            (sheet_i, h, 38.0, h, white)
        }
        (NpcKind::DD2WyvernT2, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 5) as f32)
                .unwrap_or(38.0);
            (sheet_i, h, 38.0, h, white)
        }
        (NpcKind::DD2WyvernT3, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 5) as f32)
                .unwrap_or(38.0);
            (sheet_i, h, 38.0, h, white)
        }
        // The Dark Mage T3 shares `FindFrame` case 564/565 and the dedicated
        // `DrawNPCDirect` arm (`Main.cs:24374-24434`): cell 120x108 on the
        // 600x972 sheet, origin `(68 | 52, 98)`, anchored on the icon bottom.
        (NpcKind::DD2DarkMageT3, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (600.0, 108.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::DD2WitherBeastT3, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 17) as f32)
                .unwrap_or(40.0);
            (sheet_i, h, 18.0, h, white)
        }
        (NpcKind::DD2DrakinT2, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 16) as f32)
                .unwrap_or(58.0);
            (sheet_i, h, 42.0, h, white)
        }
        (NpcKind::DD2DrakinT3, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 16) as f32)
                .unwrap_or(58.0);
            (sheet_i, h, 42.0, h, white)
        }
        (NpcKind::DD2KoboldWalkerT2, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 18) as f32)
                .unwrap_or(40.0);
            (sheet_i, h, 18.0, h, white)
        }
        (NpcKind::DD2KoboldWalkerT3, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 18) as f32)
                .unwrap_or(40.0);
            (sheet_i, h, 18.0, h, white)
        }
        (NpcKind::DD2KoboldFlyerT2, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 10) as f32)
                .unwrap_or(38.0);
            (sheet_i, h, 38.0, h, white)
        }
        (NpcKind::DD2KoboldFlyerT3, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 10) as f32)
                .unwrap_or(38.0);
            (sheet_i, h, 38.0, h, white)
        }
        (NpcKind::DD2OgreT2, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 10) as f32)
                .unwrap_or(124.0);
            (sheet_i, h, 96.0, h, white)
        }
        (NpcKind::DD2OgreT3, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 10) as f32)
                .unwrap_or(124.0);
            (sheet_i, h, 96.0, h, white)
        }
        // The shards' portraits — `NPC.SetFrameSize` (`NPC.cs:67530`):
        // sheet width x its integer `height / npcFrameCount` row (c2397:
        // NPC_405 52x216 / 4 -> 52x54, was w44; 406 30x60 / 2 -> 30x30,
        // was w22; 407 70x370 / 5 -> 70x74, was w40; 411 46x726 / 11 ->
        // 46x66, was /5 w22).
        (NpcKind::StardustCellBig, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (52.0, 54.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::StardustCellSmall, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (30.0, 30.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::StardustJellyfishBig, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (70.0, 74.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::NebulaBeast, _) => {
            // NPC_423 68x648 / 12 -> 68x54 (c2399: was w50).
            let (w, h) = npc_frame_size(lookups, entry, (68.0, 54.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::VortexRifleman, _) => {
            // NPC_425 52x910 / 13 -> 52x70 (c2399: was w30).
            let (w, h) = npc_frame_size(lookups, entry, (52.0, 70.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::VortexSoldier, _) => {
            // NPC_429 46x660 / 10 -> 46x66 (c2399: was /13 w30 -> 30x50).
            let (w, h) = npc_frame_size(lookups, entry, (46.0, 66.0));
            (sheet_i, h, w, h, white)
        }
        // The pirates: the 16/20-frame strips over the 18x40 frames.
        // The Moon Lord family's portraits over the 396 sheet's rows.
        // The vortex trio's portraits over the 426 sheet's 15 rows.
        // The nebula trio's portraits over the 420 sheet's rows.
        // The tower mobs' portraits — `SetFrameSize` (`NPC.cs:67530`): the
        // sheet's own width x integer row height (c2397/c2398). NPC_409
        // 46x420 / 11 -> 46x38 (was /4 w34); 410 26x100 / 5 -> 26x20 (was
        // /11 w22); 411 46x726 / 11 -> 46x66 (was /5 w22); 415 102x560 /
        // 10 -> 102x56 (was full height w60); 416 138x800 / 10 -> 138x80
        // (was /13 w18); 417 56x1080 / 15 -> 56x72 (was /10 w46); 418
        // 52x416 / 8 -> 52x52 (was /15 w38).
        (NpcKind::StardustSpiderBig, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (46.0, 38.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::StardustSpiderSmall, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (26.0, 20.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::StardustSoldier, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (46.0, 66.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::SolarDrakomire, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (102.0, 56.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::SolarDrakomireRider, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (138.0, 80.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::SolarSroller, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (56.0, 72.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::SolarCorite, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (52.0, 52.0));
            (sheet_i, h, w, h, white)
        }
        // The pillar worms' portraits over the 412 sheet's rows.
        (NpcKind::SolarCrawltipedeHead, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| s.height as f32)
                .unwrap_or(20.0);
            (sheet_i, h, 20.0, h, white)
        }
        (NpcKind::SolarCrawltipedeBody, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| s.height as f32)
                .unwrap_or(20.0);
            (sheet_i, h, 20.0, h, white)
        }
        (NpcKind::SolarCrawltipedeTail, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| s.height as f32)
                .unwrap_or(20.0);
            (sheet_i, h, 20.0, h, white)
        }
        (NpcKind::StardustWormHead, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| s.height as f32)
                .unwrap_or(32.0);
            (sheet_i, h, 32.0, h, white)
        }
        (NpcKind::SolarSpearman, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 10) as f32)
                .unwrap_or(56.0);
            (sheet_i, h, 22.0, h, white)
        }
        // The Selenian (`NPCID.SolarSolenian`, `NPCID.cs:11515` — net id 419,
        // the bestiary entry's own `net_id`): the 17-row NPC_419 strip
        // (`Main.npcFrameCount[419] = 17`) of 76x1224 -> 76x72 frames
        // (`SetFrameSize`, `NPC.cs:67530`; c2399 — was /8 w22). The literal
        // `bestiary_npc_sheets[174]` that stood here was one past the table's
        // last slot (174 entries, 0..=173) and panicked the page (§15).
        (NpcKind::SolarSelenian, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (76.0, 72.0));
            (sheet_i, h, w, h, white)
        }
        // The nebula/vortex pillar mobs — `SetFrameSize` (`NPC.cs:67530`):
        // 420 44x312 / 6 -> 44x52 (was w40); 421 50x252 / 6 -> 50x42 (was
        // w44); 424 50x792 / 12 -> 50x66 (was w22); 426 66x1050 / 15 ->
        // 66x70 (was w50); 427 48x396 / 9 -> 48x44 (was w40); 428 44x170 /
        // 5 -> 44x34 (was w24).
        (NpcKind::NebulaFloater, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (44.0, 52.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::BrainSuckler, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (50.0, 42.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::Predictor, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (50.0, 66.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::VortexHunter, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (66.0, 70.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::VortexAlien, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (48.0, 44.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::VortexHeadcrab, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (44.0, 34.0));
            (sheet_i, h, w, h, white)
        }
        // The Moon Lord family: `NPC.SetFrameSize` (`NPC.cs:67530`) — the
        // rows `Main.npcFrameCount` 396/397/398/400/401 = 1/4/5/4/1
        // (`Main.cs:2088-2089`).
        (NpcKind::MoonLordHead, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (38.0, 56.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::MoonLordHand, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (46.0, 66.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::MoonLordCore, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (46.0, 66.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::MoonLordFreeEye, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (60.0, 60.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::MoonLordLeechBlob, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (30.0, 30.0));
            (sheet_i, h, w, h, white)
        }
        // `NPC.SetFrameSize` (`NPC.cs:67530`, c2401): the pirates' frames are
        // the sheet's own width x `height / npcFrameCount` (212/213 16 rows
        // -> 40x56 / 60x56; 214-216 20 rows -> 60x60), not the 18x40 box.
        (NpcKind::PirateDeckhand, _)
        | (NpcKind::PirateCaptainsMate, _)
        | (NpcKind::PirateArcher, _)
        | (NpcKind::PirateCorsair, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (40.0, 56.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::PirateCaptain, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (60.0, 60.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::KingSlime, _) => (sheet_i, 120.0, 174.0, 120.0, white),
        // The goblin summoner's 20-frame strip (`Main.npcFrameCount[471]`);
        // the rest of the goblin family is covered by the shared humanoid arm
        // above (the merge-side duplicates here were dead arms, F2).
        (NpcKind::GoblinSummoner, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 20) as f32)
                .unwrap_or(48.0);
            (sheet_i, h, 38.0, h, white)
        }
        // The Pumpkin Moon family (`S1-F-13b`, c2400): `NPC.SetFrameSize`
        // (`NPC.cs:67530`) draws the sheet's own width x integer
        // `height / npcFrameCount` row — 305-309 44x420 / 6 -> 44x70,
        // 310-313 42x840 / 15 -> 42x56, 314 42x870 / 15 -> 42x58 — never
        // the SetDefaults hitboxes the old literals carried.
        (NpcKind::Scarecrow1
        | NpcKind::Scarecrow2
        | NpcKind::Scarecrow3
        | NpcKind::Scarecrow4
        | NpcKind::Scarecrow5, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (44.0, 70.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::Scarecrow6
        | NpcKind::Scarecrow7
        | NpcKind::Scarecrow8
        | NpcKind::Scarecrow9, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (42.0, 56.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::Scarecrow10, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (42.0, 58.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::Splinterling, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (36.0, 56.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::HeadlessHorseman, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (116.0, 90.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::MourningWood, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (248.0, 188.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::Pumpking, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (102.0, 114.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::Hellhound, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (68.0, 44.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::Poltergeist, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (72.0, 82.0));
            (sheet_i, h, w, h, white)
        }
        // The Frost Moon wave family (`S1-F-13c` slice B, c2400): the sheet
        // frame via `NPC.SetFrameSize` (`NPC.cs:67530`) — IceQueen 345
        // 250x1260 / 6 -> 250x210, SantaNK1 346 126x1440 / 9 -> 126x160,
        // ElfCopter 347 84x480 / 8 -> 84x60, ElfArcher 350 46x960 / 20 ->
        // 46x48, Krampus 351 82x1340 / 10 -> 82x134, Flocko 352 58x348 / 6
        // -> 58x58, the Nutcracker pair 66x98.
        (NpcKind::IceQueen, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (250.0, 210.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::SantaNK1, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (126.0, 160.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::ElfCopter, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (84.0, 60.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::Nutcracker, _) | (NpcKind::NutcrackerSpinning, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (66.0, 98.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::ElfArcher, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (46.0, 48.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::Krampus, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (82.0, 134.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::Flocko, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (58.0, 58.0));
            (sheet_i, h, w, h, white)
        }
        // The Frost Moon family, slice A (`S1-F-13c`, c2400/c2401): the same
        // `SetFrameSize` (`NPC.cs:67530`) sheet frames — the Zombie Elf trio
        // 338-340 46x720 / 15 -> 46x48, PresentMimic 341 32x288 / 6 ->
        // 32x48, GingerbreadMan 342 36x144 / 3 -> 36x48, Yeti 343 82x900 /
        // 10 -> 82x90, Everscream 344 240x1900 / 10 -> 240x190.
        (NpcKind::ZombieElf, _)
        | (NpcKind::ZombieElfBeard, _)
        | (NpcKind::ZombieElfGirl, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (46.0, 48.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::PresentMimic, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (32.0, 48.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::GingerbreadMan, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (36.0, 48.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::Yeti, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (82.0, 90.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::Everscream, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (240.0, 190.0));
            (sheet_i, h, w, h, white)
        }
        // S1-D-3ff wave A: the portrait rests the kind's `SetDefaults` box
        // (`npc/data.rs::size`, the C# rows cited there).
        (NpcKind::MotherSlime | NpcKind::DungeonSlime, _) => (sheet_i, 24.0, 36.0, 24.0, white),
        (NpcKind::LavaSlime | NpcKind::IlluminantSlime | NpcKind::IceSlime | NpcKind::SpikedIceSlime, _) => {
            (sheet_i, 18.0, 24.0, 18.0, white)
        }
        (NpcKind::CorruptSlime | NpcKind::Crimslime, _) => (sheet_i, 30.0, 40.0, 30.0, white),
        (NpcKind::UmbrellaSlime, _) => (sheet_i, 26.0, 38.0, 26.0, white),
        // `NPC.SetFrameSize` (`NPC.cs:67530`, c2401): the eye variants' 2-row
        // sheets (190-192 38x48 -> 38x24, 193/194 36x48 -> 36x24) and the
        // zombie variants' 3-row 34-px sheets (52/200 34x156 -> 34x52,
        // 53 34x162 -> 34x54, 132 34x126 -> 34x42, 161/186-189/223 34x144
        // -> 34x48) are drawn at the sheet frame, not the old literals.
        (NpcKind::CataractEye
        | NpcKind::SleepyEye
        | NpcKind::DialatedEye
        | NpcKind::GreenEye
        | NpcKind::PurpleEye, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (38.0, 24.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::DoctorBones
        | NpcKind::TheGroom
        | NpcKind::BaldZombie
        | NpcKind::ZombieEskimo
        | NpcKind::PincushionZombie
        | NpcKind::SlimedZombie
        | NpcKind::SwampZombie
        | NpcKind::TwiggyZombie
        | NpcKind::FemaleZombie
        | NpcKind::ZombieRaincoat, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (34.0, 48.0));
            (sheet_i, h, w, h, white)
        }
        // The small-kinds wiring wave (S1-D-3-wire-smallkinds): the four
        // wired kinds' portraits — the sheet's own row height over
        // `Main.npcFrameCount[type]` (72/250 four frames, 288 three, 384
        // one; `Main.cs:2047-2119`), the frame width the sheet's own.
        (NpcKind::BlazingWheel, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 4) as f32)
                .unwrap_or(40.0);
            (sheet_i, h, 40.0, h, white)
        }
        (NpcKind::AngryNimbus, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 4) as f32)
                .unwrap_or(30.0);
            (sheet_i, h, 38.0, h, white)
        }
        (NpcKind::DungeonSpirit, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 3) as f32)
                .unwrap_or(26.0);
            (sheet_i, h, 26.0, h, white)
        }
        // W4-c3: the WaterBoltMimic's portrait - the sheet's own row
        // height over `Main.npcFrameCount[694]` = 30 (`Main.cs:2118`),
        // the frame width the sheet's own (the small-kinds arm's shape).
        // The 34/289 portrait arms dropped per E8 (d34/d38's arms own).
        (NpcKind::WaterBoltMimic, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 30) as f32)
                .unwrap_or(44.0);
            (sheet_i, h, 44.0, h, white)
        }
        // W4-e26 — the luck critter portraits (E8 keep-one): the sheet's
        // own row height over `Main.npcFrameCount[type]` (361 thirteen,
        // 604/605 eight — `Main.cs:2047-2119`), the frame width the sheet's
        // own — the small-kinds rows' shape. The Duck dropped to c10.
        (NpcKind::Frog, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 13) as f32)
                .unwrap_or(10.0);
            (sheet_i, h, 12.0, h, white)
        }
        (NpcKind::LadyBug | NpcKind::GoldLadyBug, _) => {
            // c2402 — `SetFrameSize` (`NPC.cs:67530`): NPC_604/NPC_605 are
            // 26x160 strips over `Main.npcFrameCount[604..=605] = 8`
            // (`Main.cs:2109`) -> 26x20; was a 10-px fit.
            let (w, h) = entry_sheet(lookups, entry)
                .map(|s| (s.width as f32, (s.height / 8) as f32))
                .unwrap_or((10.0, 10.0));
            (sheet_i, h, w, h, white)
        }
        // W4-c4: the style-44 swimmers' portraits — the sheet's own row
        // height over `Main.npcFrameCount[type]` (224/587 four frames,
        // 509/581 nine; `Main.cs:2047-2119`), the frame width the sheet's own
        // (NPC_224/587 40×128, NPC_509 138×522, NPC_581 100×378 — the
        // small-kinds arms' shape).
        // E8 merge: FlyingFish's portrait is d37's arm below.
        (NpcKind::EyeballFlyingFish, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 4) as f32)
                .unwrap_or(32.0);
            (sheet_i, h, 40.0, h, white)
        }
        (NpcKind::GiantFlyingAntlion, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 9) as f32)
                .unwrap_or(58.0);
            (sheet_i, h, 138.0, h, white)
        }
        (NpcKind::FlyingAntlion, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 9) as f32)
                .unwrap_or(42.0);
            (sheet_i, h, 100.0, h, white)
        }
        // W4-c4: the style-16 swimmers' portraits — the sheet's own row
        // height over `Main.npcFrameCount[type]` (57/241/465/592/607 six
        // frames, 157 six, 615 five, 688 six, 692 sixteen; `Main.cs:2047-2119`),
        // the frame width the sheet's own (NPC_57/465/592/607 38×168,
        // NPC_241 36×180, NPC_157 84×168, NPC_615 66×210, NPC_688 46×252 —
        // the style-44 arms' shape). The Orca's sheet is atlas-deferred —
        // `entry_sheet` returns None and the portrait draw skips until the
        // repack (the wyvern precedent); the 136×62 frame box stands.
        // E8 merge: CorruptGoldfish's portrait is d34's arm below.
        (NpcKind::CrimsonGoldfish | NpcKind::GoldGoldfish | NpcKind::Pupfish, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 6) as f32)
                .unwrap_or(28.0);
            (sheet_i, h, 38.0, h, white)
        }
        // E8 merge: BloodFeeder's portrait is d37's arm below.
        (NpcKind::Arapaima, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 6) as f32)
                .unwrap_or(28.0);
            (sheet_i, h, 84.0, h, white)
        }
        (NpcKind::Dolphin, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 5) as f32)
                .unwrap_or(42.0);
            (sheet_i, h, 66.0, h, white)
        }
        // c2407: the Pufferfish (688) and Orca (692) ride their own
        // SetFrameSize arms above — the E8-merge drop comment stays for the
        // NPC-module kinds (d43), not the portrait frames.
        // W4-d33 — the dragonfly family's portrait: the visible Red 599
        // card's sheet row height over `Main.npcFrameCount[599]` = 4
        // (`Main.cs:2108`), the frame width the sheet's own — the
        // small-kinds rows' shape. The four Hide=true colours never
        // reach the grid through their own cards (the catalog folds
        // them onto 599); the arms keep the match exhaustive at the
        // shared 10x10 box (the wyvern-segment precedent).
        (NpcKind::RedDragonfly, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (10.0, 10.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::BlackDragonfly, _)
        | (NpcKind::BlueDragonfly, _)
        | (NpcKind::GreenDragonfly, _)
        | (NpcKind::OrangeDragonfly, _)
        | (NpcKind::YellowDragonfly, _) => (sheet_i, 10.0, 10.0, 10.0, white),
        // The Gold 601's own visible card: the same 4-row strip shape.
        (NpcKind::GoldDragonfly, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (10.0, 10.0));
            (sheet_i, h, w, h, white)
        }
        // W4-d33 wiring — the fairy critters' portraits: their OWN
        // visible cards' sheet row height over
        // `Main.npcFrameCount[583..585]` = 4 (`Main.cs:2107`), the
        // frame width the sheet's own — the dragonfly rows' shape.
        // d42 batch-2/3's rows, constants-copy (keep-one d37c-E3).
        (NpcKind::FairyCritterPink, _)
        | (NpcKind::FairyCritterGreen, _)
        | (NpcKind::FairyCritterBlue, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (18.0, 20.0));
            (sheet_i, h, w, h, white)
        }
        // W4-d33 wiring — the windy balloon's card draws the
        // CustomTexturePath single-frame portrait
        // (`bestiary_custom_portraits`, `NPCID.cs:5232-5239` — the
        // draw arm returns before the sheet read); the row keeps the
        // match exhaustive at the 20x20 SetDefaults box.
        (NpcKind::WindyBalloon, _) => (sheet_i, 20.0, 20.0, 20.0, white),
        // W4-c7 / c2403 — the firefly family's portraits: `NPC.SetFrameSize`
        // (`NPC.cs:67530`) keeps the sheet's own width and divides its height
        // by `Main.npcFrameCount` (all four 4). The real strips are NPC_355
        // 10x64, NPC_358/654 14x64 and NPC_677 88x110 -> frames 10x16, 14x16,
        // 14x16 and 88x27 (the width was the frame height `h` before).
        (NpcKind::Firefly | NpcKind::LightningBug | NpcKind::Lavafly | NpcKind::Shimmerfly, _) => {
            let fallback = match entry.kind {
                NpcKind::Firefly => (10.0, 16.0),
                NpcKind::LightningBug | NpcKind::Lavafly => (14.0, 16.0),
                _ => (88.0, 27.0),
            };
            let (w, h) = npc_frame_size(lookups, entry, fallback);
            (sheet_i, h, w, h, white)
        },
        // The man-eater family (W4-d23, c2405): `NPC.SetFrameSize`
        // (`NPC.cs:67530`) — the sheet's own width x `height / 3`
        // (43/56 52x108 -> 52x36, 175 56x141 -> 56x47), not the 34-px
        // SetDefaults width.
        (NpcKind::ManEater | NpcKind::Snatcher, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (52.0, 36.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::AngryTrapper, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (56.0, 47.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::Clinger, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (62.0, 42.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::FungiBulb, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (28.0, 32.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::GiantFungiBulb, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (46.0, 46.0));
            (sheet_i, h, w, h, white)
        }
        // The aiStyle-9 spit/flare family (W4-d23): the spits rest the
        // single-frame 16x16 sheet (`Main.npcFrameCount[112/666]` = 1);
        // the flare the 4-row strip over the 26x26 box
        // (`Main.npcFrameCount[516]` = 4 - `Main.cs:2047-2119`).
        (NpcKind::VileSpit | NpcKind::VileSpitEoW, _) => (sheet_i, 16.0, 16.0, 16.0, white),
        (NpcKind::SolarFlare, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 4) as f32)
                .unwrap_or(26.0);
            (sheet_i, h, 26.0, h, white)
        }
        // The aiStyle-14 flyer family (W4-d23): the portraits rest the
        // sheet's own row height over `Main.npcFrameCount[type]`
        // (48 six, 62/156/634 five, 93/121/137/150/151/152/158/226/660
        // four, 159 fifteen - `Main.cs:2047-2119`), the frame width the
        // sheet's own.
        (NpcKind::Harpy, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 6) as f32)
                .unwrap_or(34.0);
            (sheet_i, h, 34.0, h, white)
        }
        (NpcKind::Demon | NpcKind::RedDevil, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 5) as f32)
                .unwrap_or(48.0);
            (sheet_i, h, 48.0, h, white)
        }
        (NpcKind::SporeBat, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 5) as f32)
                .unwrap_or(18.0);
            (sheet_i, h, 26.0, h, white)
        }
        (NpcKind::GiantBat | NpcKind::IlluminantBat, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (44.0, 32.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::Slimer | NpcKind::QueenSlimeMinionPurple, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (90.0, 42.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::IceBat | NpcKind::Lavabat | NpcKind::VampireBat, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 4) as f32)
                .unwrap_or(22.0);
            (sheet_i, h, 26.0, h, white)
        }
        (NpcKind::GiantFlyingFox, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 4) as f32)
                .unwrap_or(34.0);
            (sheet_i, h, 42.0, h, white)
        }
        (NpcKind::FlyingSnake, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (64.0, 62.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::Vampire, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 15) as f32)
                .unwrap_or(40.0);
            (sheet_i, h, 38.0, h, white)
        }
        // S1-D-3z / c2404 — the holiday zombies' and the blood moon zombie's
        // packed sheets draw through `NPC.SetFrameSize` (`NPC.cs:67530`):
        // 319/320/331/332 34x144 / 3 -> 34x48, 321 38x144 / 3 -> 38x48,
        // 489 40x414 / 9 -> 40x46.
        (NpcKind::ZombieDoctor
        | NpcKind::ZombieSuperman
        | NpcKind::ZombiePixie
        | NpcKind::ZombieXmas
        | NpcKind::ZombieSweater, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (34.0, 48.0));
            (sheet_i, h, w, h, white)
        }
        // S1-D-3z — the blood-moon pair's portrait: 489 the sheet's 40x46
        // frame (`NPC.cs:67530`), 490 the 28x30 flyer box
        // (`:14621-14622`).
        (NpcKind::BloodZombie, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (40.0, 46.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::Drippler, _) => (sheet_i, 30.0, 28.0, 30.0, white),
        // W4-d34 kinds 1-70: the portrait rests the kind's SetDefaults box /
        // the sheet's own row height (the generic-anchor convention). The
        // AngryBones/OldMan/ManEater/Harpy/Bunny/Snatcher copies that used
        // to sit here were dead arms — the live bodies own those patterns
        // (F2).
        (NpcKind::CursedSkull, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 3) as f32)
                .unwrap_or(28.0);
            (sheet_i, h, 26.0, h, white)
        }
        // W4-d34: the Bone Serpent's square 22x22 segments (the Devourer
        // precedent); the CorruptBunny the 7-row hop strip.
        (NpcKind::BoneSerpentHead | NpcKind::BoneSerpentBody | NpcKind::BoneSerpentTail, _) =>
            (sheet_i, 22.0, 22.0, 22.0, white),
        (NpcKind::CorruptBunny, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 7) as f32)
                .unwrap_or(20.0);
            (sheet_i, h, 18.0, h, white)
        }
        // W4-d34 (phase 3): the CorruptGoldfish the 6-row fish strip; the
        // Vulture the 6-row flap (row 0 is the perch); the Demon the 5-row
        // flap; the BlueJellyfish the 7-row pulse strip (the classic rows
        // 0..3).
        (NpcKind::CorruptGoldfish, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 6) as f32)
                .unwrap_or(20.0);
            (sheet_i, h, 18.0, h, white)
        }
        // W4-d41 — the cavern crawdads'/shellies' portraits: the sheet's
        // own row height over `Main.npcFrameCount[type]` (494/495 eight
        // frames, 496/497 twelve; `Main.cs:2047-2119`), the frame width the
        // sheet's own — the small-kinds wave's shape. The 2-variants
        // fold onto the 1-variants' entries (`entry_for_npc`), so the
        // catalog only ever shows the 1-variant rows; the arms exist
        // for the match's exhaustiveness.
        (NpcKind::Crawdad, _) | (NpcKind::Crawdad2, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 8) as f32)
                .unwrap_or(22.0);
            (sheet_i, h, 28.0, h, white)
        }
        (NpcKind::GiantShelly, _) | (NpcKind::GiantShelly2, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 12) as f32)
                .unwrap_or(22.0);
            (sheet_i, h, 28.0, h, white)
        }
        // W4-d41 — the salamanders' portrait: the 11-row NPC_499 strip
        // (the entry's own sheet; every colour folds onto it), the frame
        // width the sheet's own. The other colours' arms exist for the
        // match's exhaustiveness (the catalog only shows the 499 row).
        (NpcKind::Salamander, _)
        | (NpcKind::Salamander2, _)
        | (NpcKind::Salamander3, _)
        | (NpcKind::Salamander4, _)
        | (NpcKind::Salamander5, _)
        | (NpcKind::Salamander6, _)
        | (NpcKind::Salamander7, _)
        | (NpcKind::Salamander8, _)
        | (NpcKind::Salamander9, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 11) as f32)
                .unwrap_or(44.0);
            (sheet_i, h, 24.0, h, white)
        }
        // W4-d41 — the desert antlions' portraits: the sheet's own row
        // height over `Main.npcFrameCount[type]` (508 six, 509 nine),
        // the frame width the sheet's own.
        (NpcKind::GiantWalkingAntlion, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 6) as f32)
                .unwrap_or(31.0);
            (sheet_i, h, 50.0, h, white)
        }
        // W4-d41 — the Dune Splicer's portrait: the single-frame NPC_510
        // sheet (the entry's own; the segments fold onto it). The
        // segments' arms exist for the match's exhaustiveness.
        (NpcKind::DuneSplicerHead, _)
        | (NpcKind::DuneSplicerBody, _)
        | (NpcKind::DuneSplicerTail, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| s.height as f32)
                .unwrap_or(34.0);
            (sheet_i, h, 34.0, h, white)
        }
        // W4-d41 — the Tomb Crawler's portrait: the single-frame NPC_513
        // sheet (the entry's own; the segments fold onto it).
        (NpcKind::TombCrawlerHead, _)
        | (NpcKind::TombCrawlerBody, _)
        | (NpcKind::TombCrawlerTail, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| s.height as f32)
                .unwrap_or(22.0);
            (sheet_i, h, 22.0, h, white)
        }
        // W4-d41 — the solar fragments have no bestiary entries (the
        // catalog never shows them); the arms exist for the match's
        // exhaustiveness — the SetDefaults box. SolarFlare has its own arm
        // (`NpcKind::SolarFlare`) above, so only SolarGoop remains here.
        (NpcKind::SolarGoop, _) => {
            (sheet_i, 26.0, 26.0, 26.0, white)
        }
        // W4-d41 — the ancient orbs have no bestiary entries (the
        // catalog never shows them); the arms exist for the match's
        // exhaustiveness — the SetDefaults box.
        (NpcKind::AncientLight, _) => (sheet_i, 26.0, 26.0, 26.0, white),
        (NpcKind::AncientDoom, _) => (sheet_i, 42.0, 42.0, 42.0, white),
        // W4-d41 — the desert ghouls' portraits: the 8-row strips over
        // the 24x44 frames, the frame width the sheet's own.
        (NpcKind::DesertGhoul, _)
        | (NpcKind::DesertGhoulCorruption, _)
        | (NpcKind::DesertGhoulCrimson, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 8) as f32)
                .unwrap_or(44.0);
            (sheet_i, h, 24.0, h, white)
        }
        // W4-d41 — the hallowed ghoul's portrait: the 8-row strip.
        (NpcKind::DesertGhoulHallow, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 8) as f32)
                .unwrap_or(44.0);
            (sheet_i, h, 24.0, h, white)
        }
        // W4-d41 — the lamias' portraits: the 9-row strips.
        (NpcKind::DesertLamiaLight, _) | (NpcKind::DesertLamiaDark, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 9) as f32)
                .unwrap_or(44.0);
            (sheet_i, h, 24.0, h, white)
        }
        // W4-d41 — the sand poacher's portrait: the 5-row NPC_530 strip
        // (the entry's own sheet). The wall form has
        // its own 4-row NPC_531 strip (`Main.npcFrameCount[531] = 4`,
        // `Main.cs:67082`; NPC_531 is 58x320), not the walker's five.
        (NpcKind::DesertScorpionWalk, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 5) as f32)
                .unwrap_or(20.0);
            (sheet_i, h, 50.0, h, white)
        }
        // c21989 — the wall form's `NPC.SetFrameSize` (`NPC.cs:67530`):
        // NPC_531 is 58x320 over `Main.npcFrameCount[531] = 4`
        // (`Main.cs:2047-2119`) -> 58x80, not the 50-px walker width.
        (NpcKind::DesertScorpionWall, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (58.0, 80.0));
            (sheet_i, h, w, h, white)
        }
        // W4-d41 — the basilisk's portrait: the 8-row strip.
        (NpcKind::DesertBeast, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 8) as f32)
                .unwrap_or(31.0);
            (sheet_i, h, 32.0, h, white)
        }
        // W4-d41 — the tortured soul's portrait: the 8-row humanoid
        // strip.
        (NpcKind::DemonTaxCollector, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 8) as f32)
                .unwrap_or(40.0);
            (sheet_i, h, 18.0, h, white)
        }
        // W4-d41 — the bride's portrait: the 3-row walker strip.
        (NpcKind::TheBride, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 3) as f32)
                .unwrap_or(40.0);
            (sheet_i, h, 18.0, h, white)
        }
        // W4-d41 — the sand slime's portrait: the 3-row hop strip.
        (NpcKind::SandSlime, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 3) as f32)
                .unwrap_or(24.0);
            (sheet_i, h, 30.0, h, white)
        }
        // W4-d41 — the spiked slime has no bestiary entry (the catalog
        // never shows it); the arm exists for the match's
        // exhaustiveness — the SetDefaults box.
        (NpcKind::SlimeSpiked, _) => (sheet_i, 18.0, 24.0, 18.0, white),
        // W4-d41 — the critters' portraits: the 6/7-row hop strips over
        // the 18x20 frames, the frame width the sheet's own.
        (NpcKind::SquirrelRed, _) | (NpcKind::SquirrelGold, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 6) as f32)
                .unwrap_or(20.0);
            (sheet_i, h, 18.0, h, white)
        }
        // W4-f42 — the sandstorm debris + desert family's portraits: the
        // sheet's own row height over `Main.npcFrameCount[type]`
        // (`Main.cs:67082`: 546 one frame, 61 six, 69 five, the mummies
        // sixteen, 580 six, 581 nine); the frame width the sheet's own.
        // W4-d41 / c2404 / c2405 — the tumbler's portrait: the single-frame
        // NPC_546 sheet (`SetFrameSize`, `NPC.cs:67530`: 42x42), not the
        // 30x42 SetDefaults hitbox.
        (NpcKind::Tumbleweed, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (42.0, 42.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::Vulture, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 6) as f32)
                .unwrap_or(36.0);
            (sheet_i, h, 36.0, h, white)
        }
        (NpcKind::BlueJellyfish, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 7) as f32)
                .unwrap_or(26.0);
            (sheet_i, h, 26.0, h, white)
        }
        // W4-d34 (phase 4, merge-side): the Crab the 8-row walk strip; the
        // Dungeon Guardian the single-frame 80x102 head. PinkJellyfish/
        // Antlion/SpikeBall dropped with the g8-owned dups (367 §1).
        (NpcKind::Crab, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 8) as f32)
                .unwrap_or(20.0);
            (sheet_i, h, 28.0, h, white)
        }
        (NpcKind::DungeonGuardian, _) => (sheet_i, 102.0, 80.0, 102.0, white),
        // W4-d38 crossnote — the wave's 35 portraits ride the sheet's own
        // row height over `Main.npcFrameCount[type]` (the c4 swimmers' /
        // d35 sheets-phase shape); the frame width the sheet's own. The
        // fallbacks rest the SetDefaults boxes the wiring batches pinned
        // (`npc/data.rs::size`, the C# rows cited there). The 286 row is
        // INTEGER division (170/3 = 56, the 2 px tail dropped —
        // `NPC.SetFrameSize`, `NPC.cs:67525-67533`), the 328 row the whole
        // single-frame sheet (`npcFrameCount[328] = 1`).
        // b7 — rows 2 (333-336), 7 (337).
        (NpcKind::SlimeRibbonWhite
        | NpcKind::SlimeRibbonYellow
        | NpcKind::SlimeRibbonGreen
        | NpcKind::SlimeRibbonRed, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 2) as f32)
                .unwrap_or(18.0);
            (sheet_i, h, 38.0, h, white)
        }
        // c2404 — PossessedArmor's loaded NPC_140 sheet is 40x840 / 15 ->
        // 40x56 (`NPC.SetFrameSize`, `NPC.cs:67530`), not the 18x40 box.
        (NpcKind::PossessedArmor, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (40.0, 56.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::BunnyXmas, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 7) as f32)
                .unwrap_or(20.0);
            (sheet_i, h, 48.0, h, white)
        }
        // b6 — rows 2 (318), 16/15/16 (322-324), 1 (328).
        (NpcKind::DemonEyeSpaceship, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 2) as f32)
                .unwrap_or(32.0);
            (sheet_i, h, 40.0, h, white)
        }
        (NpcKind::SkeletonTopHat, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 16) as f32)
                .unwrap_or(40.0);
            (sheet_i, h, 32.0, h, white)
        }
        (NpcKind::SkeletonAlien, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 16) as f32)
                .unwrap_or(40.0);
            (sheet_i, h, 36.0, h, white)
        }
        (NpcKind::SkeletonAstonaut, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 15) as f32)
                .unwrap_or(40.0);
            (sheet_i, h, 42.0, h, white)
        }
        (NpcKind::PumpkingBlade, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| s.height as f32)
                .unwrap_or(80.0);
            (sheet_i, h, 106.0, h, white)
        }
        // b5 — rows 2 (302/304), 7 (303), 4 (316), 2 (317).
        (NpcKind::SlimeMasked, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 2) as f32)
                .unwrap_or(18.0);
            (sheet_i, h, 40.0, h, white)
        }
        (NpcKind::HoppinJack, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 2) as f32)
                .unwrap_or(28.0);
            (sheet_i, h, 48.0, h, white)
        }
        (NpcKind::BunnySlimed, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 7) as f32)
                .unwrap_or(20.0);
            (sheet_i, h, 48.0, h, white)
        }
        (NpcKind::Ghost, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 4) as f32)
                .unwrap_or(44.0);
            (sheet_i, h, 40.0, h, white)
        }
        (NpcKind::DemonEyeOwl, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 2) as f32)
                .unwrap_or(32.0);
            (sheet_i, h, 48.0, h, white)
        }
        // b4 — rows 5 (297/298/301), 6 (299/300).
        (NpcKind::BirdBlue | NpcKind::BirdRed, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 5) as f32)
                .unwrap_or(14.0);
            (sheet_i, h, 30.0, h, white)
        }
        (NpcKind::Squirrel, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 6) as f32)
                .unwrap_or(20.0);
            (sheet_i, h, 50.0, h, white)
        }
        (NpcKind::Mouse, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 6) as f32)
                .unwrap_or(12.0);
            (sheet_i, h, 20.0, h, white)
        }
        (NpcKind::Raven, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 5) as f32)
                .unwrap_or(26.0);
            (sheet_i, h, 44.0, h, white)
        }
        // b3 — rows 21 (292), 20 (293), 16 (294), 15 (295/296).
        (NpcKind::TacticalSkeleton, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 21) as f32)
                .unwrap_or(40.0);
            (sheet_i, h, 60.0, h, white)
        }
        (NpcKind::SkeletonCommando, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 20) as f32)
                .unwrap_or(40.0);
            (sheet_i, h, 60.0, h, white)
        }
        (NpcKind::AngryBonesBig, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 16) as f32)
                .unwrap_or(40.0);
            (sheet_i, h, 40.0, h, white)
        }
        (NpcKind::AngryBonesBigMuscle | NpcKind::AngryBonesBigHelmet, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 15) as f32)
                .unwrap_or(40.0);
            (sheet_i, h, 40.0, h, white)
        }
        // b2 — rows 3 (286, the integer division), 16 (287), 6 (289),
        // 12 (290), 21 (291).
        (NpcKind::DiabolistWhite, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height as i32 / 3) as f32)
                .unwrap_or(40.0);
            (sheet_i, h, 40.0, h, white)
        }
        (NpcKind::BoneLee, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 16) as f32)
                .unwrap_or(40.0);
            (sheet_i, h, 44.0, h, white)
        }
        (NpcKind::GiantCursedSkull, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 6) as f32)
                .unwrap_or(44.0);
            (sheet_i, h, 52.0, h, white)
        }
        (NpcKind::Paladin, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 12) as f32)
                .unwrap_or(62.0);
            (sheet_i, h, 66.0, h, white)
        }
        (NpcKind::SkeletonSniper, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 21) as f32)
                .unwrap_or(40.0);
            (sheet_i, h, 68.0, h, white)
        }
        // b1 — rows 3 (281-285).
        (NpcKind::RaggedCaster | NpcKind::RaggedCasterOpenCoat | NpcKind::Necromancer, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 3) as f32)
                .unwrap_or(40.0);
            (sheet_i, h, 40.0, h, white)
        }
        (NpcKind::NecromancerArmored, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 3) as f32)
                .unwrap_or(40.0);
            (sheet_i, h, 44.0, h, white)
        }
        (NpcKind::DiabolistRed, _) => {
            let h = entry_sheet(lookups, entry)
                .map(|s| (s.height / 3) as f32)
                .unwrap_or(40.0);
            (sheet_i, h, 42.0, h, white)
        }
        // W4-d37 / c2405 — the NPCID 211-280 band's portraits follow
        // `NPC.SetFrameSize` (`NPC.cs:67530`): the sheet's own width x
        // integer `height / npcFrameCount` row, never the SetDefaults
        // hitbox width the old literals carried (217-220 34/32/46-px strips,
        // 221 40x44, 224 40x32, 229 40x56, 231-235 46/44/48-px strips,
        // 237/238 60x62, 240 68x68, 241 36x30, 242 50x56, 243 78x128,
        // 244 74x52, 251-260 the 34/42/38/44-px strips, 268 72x86,
        // 269-280 the 40..52-px 15/16-row strips). The three Hide=true
        // folds (230/236/239) ride their twin's entry kind, so they never
        // reach this match.
        (NpcKind::CochinealBeetle | NpcKind::CyanBeetle | NpcKind::LacBeetle | NpcKind::SeaSnail, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (34.0, 24.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::Squid, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (40.0, 44.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::FlyingFish, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (40.0, 32.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::Pirate, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (40.0, 56.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::HornetFatty | NpcKind::HornetHoney | NpcKind::HornetLeafy | NpcKind::HornetSpikey | NpcKind::HornetStingy, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (46.0, 40.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::JungleCreeperWall | NpcKind::BlackRecluseWall | NpcKind::BloodCrawlerWall, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (60.0, 62.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::BloodFeeder, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (36.0, 30.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::BloodJelly, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (50.0, 56.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::IceGolem, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (78.0, 128.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::RainbowSlime, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (74.0, 52.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::Eyezor | NpcKind::ZombieMushroom | NpcKind::ZombieMushroomHat, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (34.0, 48.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::Parrot, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (44.0, 44.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::Reaper, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (34.0, 78.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::FungoFish, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (34.0, 43.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::AnomuraFungus, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (54.0, 42.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::MushiLadybug, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (46.0, 38.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::IchorSticker, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (72.0, 86.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::RustyArmoredBonesAxe
        | NpcKind::RustyArmoredBonesFlail
        | NpcKind::RustyArmoredBonesSword
        | NpcKind::RustyArmoredBonesSwordNoArmor
        | NpcKind::BlueArmoredBones
        | NpcKind::BlueArmoredBonesMace
        | NpcKind::BlueArmoredBonesSword
        | NpcKind::HellArmoredBones
        | NpcKind::HellArmoredBonesSpikeShield
        | NpcKind::HellArmoredBonesMace
        | NpcKind::HellArmoredBonesSword, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (46.0, 56.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::BlueArmoredBonesNoPants, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (46.0, 62.0));
            (sheet_i, h, w, h, white)
        }
        // c21992 — the packed sheets draw `NPC.SetFrameSize` (`NPC.cs:67530`):
        // DD2LightningBug 578 48x160 / 4 -> 48x40 (SetDefaults box 30x24
        // stays the deferred-sheet fallback).
        (NpcKind::DD2LightningBug, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (30.0, 24.0));
            (sheet_i, h, w, h, white)
        }
        // The Walking Antlion's sheet is loaded (NPC_580): the frame is the
        // sheet's own 66x32 row (`Main.npcFrameCount[580] = 6`,
        // `Main.cs:67082`), not the 26x26 `SetDefaults` box.
        (NpcKind::WalkingAntlion, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (26.0, 26.0));
            (sheet_i, h, w, h, white)
        }
        // c2404 — LarvaeAntlion's NPC_582 sheet is 34x144 / 6 -> 34x24
        // (`NPC.SetFrameSize`, `NPC.cs:67530`), not the 18x18 box.
        (NpcKind::LarvaeAntlion, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (34.0, 24.0));
            (sheet_i, h, w, h, white)
        }
        // c21992 — the packed sheets draw `NPC.SetFrameSize` (`NPC.cs:67530`):
        // ZombieMerman 586 60x840 / 14 -> 60x60 (box 18x40 fallback),
        // TorchZombie 590 38x144 / 3 -> 38x48 (box 18x40 fallback),
        // GoldGoldfishWalker 593 25x180 / 6 -> 25x30 (box 18x20 fallback).
        (NpcKind::ZombieMerman, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (18.0, 40.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::TorchZombie, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (18.0, 40.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::GoldGoldfishWalker, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (18.0, 20.0));
            (sheet_i, h, w, h, white)
        }
        // The Seagull's sheet is NPC_602, a 15-row 44x540 strip: the drawn
        // frame is the sheet's own 44x36 (`NPC.SetFrameSize`,
        // `Main.cs:67082`), not the 22x26 `SetDefaults` box.
        (NpcKind::Seagull, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (22.0, 26.0));
            (sheet_i, h, w, h, white)
        }
        // The Grebe's sheet is NPC_608 (52x600, 15 rows): the 52x40 frame.
        (NpcKind::Grebe, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (22.0, 26.0));
            (sheet_i, h, w, h, white)
        }
        // c21992 — the packed sheets draw `NPC.SetFrameSize` (`NPC.cs:67530`):
        // Rat 610 20x96 / 6 -> 20x16, Owl 611 40x520 / 13 -> 40x40,
        // WaterStrider/GoldWaterStrider 612/613 28x70 / 5 -> 28x14,
        // ExplosiveBunny 614 48x280 / 7 -> 48x40; the SetDefaults boxes
        // stay the deferred-sheet fallback.
        (NpcKind::Rat, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (14.0, 12.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::Owl, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (18.0, 34.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::WaterStrider, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (10.0, 10.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::GoldWaterStrider, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (10.0, 10.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::ExplosiveBunny, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (18.0, 20.0));
            (sheet_i, h, w, h, white)
        }
        // c21992 — the packed sheets draw `NPC.SetFrameSize` (`NPC.cs:67530`):
        // Turtle/TurtleJungle 616/617 50x364 / 14 -> 50x26 (box 22x20
        // fallback), BloodNautilus 618 150x528 / 4 -> 150x132 (box 100x100
        // fallback).
        (NpcKind::Turtle, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (22.0, 20.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::TurtleJungle, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (22.0, 20.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::BloodNautilus, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (100.0, 100.0));
            (sheet_i, h, w, h, white)
        }
        // F2 — the Blood Squid's sheet is NPC_619, a 6-row 48x444 strip:
        // `SetFrameSize` makes the frame 48x74 (`Main.npcFrameCount[619] = 6`,
        // `Main.cs:67145`), not the literal 44x44 box.
        (NpcKind::BloodSquid, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (44.0, 44.0));
            (sheet_i, h, w, h, white)
        }
        // c21992 — GoblinShark 620 102x1764 / 21 -> 102x84
        // (`NPC.SetFrameSize`, `NPC.cs:67530`; box 34x58 fallback).
        (NpcKind::GoblinShark, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (34.0, 58.0));
            (sheet_i, h, w, h, white)
        }
        // c2404 — the packed blood-moon/desert sheets' `NPC.SetFrameSize`
        // (`NPC.cs:67530`) frames, not the SetDefaults hitboxes: BloodEelHead
        // 621 38x74 / 1 -> 38x74, Gnome 624 32x462 / 11 -> 32x42, SeaTurtle
        // 625 56x360 / 12 -> 56x30, Seahorse/GoldSeahorse 626/627 20x132 /
        // 6 -> 20x22, Dandelion 628 70x782 / 17 -> 70x46, IceMimic 629
        // 32x276 / 6 -> 32x46.
        (NpcKind::BloodEelHead, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (38.0, 74.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::Gnome, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (32.0, 42.0));
            (sheet_i, h, w, h, white)
        }
        // SeaTurtle 625 56x360 / 12 -> 56x30 (`NPC.SetFrameSize`,
        // `NPC.cs:67530`; box 56x30 fallback).
        (NpcKind::SeaTurtle, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (56.0, 30.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::Seahorse, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (20.0, 22.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::GoldSeahorse, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (20.0, 22.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::Dandelion, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (70.0, 46.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::IceMimic, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (32.0, 46.0));
            (sheet_i, h, w, h, white)
        }
        // The Blood Mummy's sheet (NPC_630, 40x896, 16 rows): the 40x56
        // frame, not the 18x40 `SetDefaults` box.
        (NpcKind::BloodMummy, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (18.0, 40.0));
            (sheet_i, h, w, h, white)
        }
        // W4-c8 — the crawling critters' portraits: the sheet's own frame
        // width and row height over `Main.npcFrameCount[type]` (357/448/484
        // two frames, 485/486/487 four — `Main.cs:67082`); the SetDefaults
        // width/height stays the anchor box (`NPC.cs:13545-13557`,
        // `:14332-14589`).
        (NpcKind::Worm | NpcKind::GoldWorm | NpcKind::EnchantedNightcrawler, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (10.0, 4.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::Maggot, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (10.0, 10.0));
            (sheet_i, h, w, h, white)
        }
        // The waterfowl's 15-row strips (`Main.cs:67082`): the frame is the
        // sheet's own width x height/15, not the walkers' 22x26 or the
        // swimmers' 28x22 SetDefaults boxes (`NPC.cs:13613-13660`,
        // `:16739-16832`).
        (NpcKind::Duck | NpcKind::DuckWhite, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (22.0, 26.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::Duck2 | NpcKind::DuckWhite2 | NpcKind::Seagull2 | NpcKind::Grebe2, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (28.0, 22.0));
            (sheet_i, h, w, h, white)
        }
        // W4-c9/c10 + c2406: the gold critters' portraits are the sheet's own
        // frame — `SetFrameSize` (`NPC.cs:67525-67533`) and the SetDefaults
        // tail (`NPC.cs:17828-17831`) overwrite `frame` with
        // `(tex.Width(), tex.Height() / Main.npcFrameCount[type])`: 442
        // 30x120/5 -> 30x24, 443 48x280/7 -> 48x40, 444 24x74/3 -> 24x24,
        // 445 26x286/13 -> 26x22, 446 18x24/2 -> 18x12, 447 20x96/6 ->
        // 20x16. The SetDefaults boxes stay the deferred-sheet fallback.
        (NpcKind::GoldBird, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (14.0, 14.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::GoldBunny, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (18.0, 20.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::GoldButterfly, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (10.0, 10.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::GoldFrog, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (12.0, 10.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::GoldGrasshopper, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (14.0, 10.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::GoldMouse, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (14.0, 12.0));
            (sheet_i, h, w, h, white)
        }
        // The grub trio's sheets are NPC_485/486/487 (18x72, four rows): the
        // 18x18 frame, not the 10x4 `SetDefaults` box.
        (NpcKind::Grubby | NpcKind::Sluggy | NpcKind::Buggy, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (10.0, 4.0));
            (sheet_i, h, w, h, white)
        }
        // The four town kinds (SantaClaus/Truffle/Steampunker/Cyborg) are
        // covered by the shared humanoid arm above. The bound Tavernkeep
        // folds onto the Tavernkeep's entry (never drawn alone) — its arm
        // keeps the match exhaustive at the flat 34x8 box.
        (NpcKind::BartenderUnconscious, _) => (sheet_i, 8.0, 34.0, 8.0, white),
        // W4-d125 + c2407 — the Empress of Light (636, 2-row `Main.cs:67147`),
        // the Prismatic Lacewing (661, 3-row `:67150`; the roster row's kind is
        // `PrismaticLacewing`, `bestiary_roster.rs:535`, while
        // `EmpressButterfly` is the 1.4.5.8-style alias — both ride the same
        // sheet frame) and the two style-16 swimmers (Pufferfish 688,
        // 46x252 / 6 -> 46x42; Orca 692, 136x992 / 16 -> 136x62): SetFrameSize
        // keeps the sheet width and divides the height by the frame count
        // (`NPC.cs:67525-67533`); the draw box is that frame.
        (NpcKind::EmpressOfLight, _) => {
            let (w, h) = entry_sheet(lookups, entry)
                .map(|s| (s.width as f32, (s.height / 2) as f32))
                .unwrap_or((166.0, 176.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::EmpressButterfly | NpcKind::PrismaticLacewing, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (24.0, 24.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::Pufferfish, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (46.0, 42.0));
            (sheet_i, h, w, h, white)
        }
        (NpcKind::Orca, _) => {
            let (w, h) = npc_frame_size(lookups, entry, (136.0, 62.0));
            (sheet_i, h, w, h, white)
        }
        // The rest of the roster draws the sheet's own `SetFrameSize` frame
        // (`NPC.cs:67530`); the 32x32 box is only the deferred-sheet anchor.
        _ => {
            let (w, h) = npc_frame_size(lookups, entry, (32.0, 32.0));
            (sheet_i, h, w, h, white)
        }
    };
    // A08-0276 — every sheet-backed entry's frame is `NPC.SetFrameSize`'s
    // `(tex.Width(), tex.Height() / Main.npcFrameCount[type])`
    // (`NPC.cs:67525-67533`, `:17828-17831`; the counts are `Main.cs:2047-2119`
    // via `portrait_rows`), not the stale `SetDefaults` box many arms above
    // still carry as a deferred-sheet fallback. Only the CustomTexturePath
    // rows (which C# draws from a separate single-frame texture) and the
    // scaled slime variants (whose box already rides the variant scale) keep
    // their arm's values.
    let keep_arm = matches!(entry.kind, NpcKind::Slime)
        || super::bestiary_draw_offsets::get(entry.net_id)
            .and_then(|m| m.custom_texture_path)
            .is_some();
    if !keep_arm {
        if let Some(s) = entry_sheet(lookups, entry) {
            let rows = portrait_rows(entry.net_id);
            let (fw, fh) = (s.width as f32, (s.height / rows) as f32);
            return (data.0, fh, fw, fh, data.4);
        }
    }
    data
}

/// One info-page row (`AddInfoToList`'s `_list` items,
/// `UIBestiaryEntryInfoPage.cs:128-163`): the category-ordered elements
/// plus the `UIHorizontalSeparator` between groups. The port keeps the
/// pre-existing row conventions for the nameplate/portrait/flavor/drop
/// rows (documented); the stats block is the C#'s 2x2 grid + coin row.
enum InfoRow {
    /// `NamePlateInfoElement` — a 24 px row (`NamePlateInfoElement.cs:28`).
    Nameplate,
    /// `NPCPortraitInfoElement` — the 112 px card row (`:26`).
    Portrait,
    /// `FlavorTextBestiaryInfoElement` — the wrapped panel: the lines are
    /// wrapped once when the row list is built (`flavor_row_height`'s measured
    /// height + 16), never re-wrapped per draw frame.
    Flavor(Vec<String>),
    /// `NPCStatsReportInfoElement` — the 2x2 grid + coin row.
    Stats,
    /// `NPCKillCounterInfoElement` — the 30 px panel row (`:84`).
    KillCounter(String),
    /// `ItemDropBestiaryInfoElement` — one `UIBestiaryInfoItemLine`. The
    /// `item_id`/`notes` ride the hover (`DrawMouseOver:121-126` sets
    /// `Main.HoverItem` to the line's display item, whose `BestiaryNotes`
    /// the ctor cached, `:137-156`).
    Drop { item_id: i32, rate: String, locked: bool, notes: String },
    /// `FilterProviderInfoElement.ProvideUIElement` (`:55-95`) — the Misc
    /// category's spawn-condition row: the framed tag icon + the display
    /// name (`HideInPortraitInfo` rows never produce one, `:57-60`).
    SpawnCondition { tag: u32 },
    /// `UIHorizontalSeparator` (`:153-158`).
    Separator,
}

/// `UIHorizontalSeparator`'s row height — the `Separator1` sheet's height
/// (`UIHorizontalSeparator.cs:27-28`), 4 px. K6-14.
fn info_separator_height(lookups: &Lookups) -> f32 {
    lookups
        .ui_separator
        .map(|s| s.height as f32)
        .unwrap_or(4.0)
}

/// The Stats category's rows (`UIBestiaryEntryInfoPage.cs:128-163` +
/// `BestiaryEntry.cs:24-103`): the kill counter first (stable
/// `OrderByDescending(priority)` over equal priority 0, K6-5), then the
/// `NPCStatsReportInfoElement` **only for entries whose factory adds it** —
/// `Enemy` does, `TownNPC`/`Critter` do not (K6-2). The kill counter gates
/// only on `killCount >= 1` with no unlock-state check
/// (`NPCKillCounterInfoElement.cs:24-30`), so it survives tier 0; the stats
/// provider returns null at tier 0 (`NPCStatsReportInfoElement.cs:57-62`).
/// The `Main` stat-card scaling inputs (`NPC.ScaleStats`, `NPC.cs:18190-18213`):
/// `Main.Difficulty`, `Main.hardMode`, `NPC.downedPlantBoss`, `Main.getGoodWorld`
/// and the live `NPC.AnyNPCs(type)` id list (`NPC.cs:91133-91143`).
/// A10-0009: `net_mode` (`Main.netMode`) and `player_slots` (the `(active,
/// ghost)` rows of `Main.player`) feed `NPC.GetActivePlayerCount`
/// (`NPC.cs:18540-18555`) → `ScaleStats_ByPlayerCount`. `From<f32>`
/// keeps the bare-difficulty callers (`hard_mode`/`downed_plant_boss`/
/// `get_good_world` false, no live NPCs, single-player `net_mode` 0).
#[derive(Clone, Copy, Debug)]
pub struct StatsScaling<'a> {
    pub difficulty: f32,
    pub hard_mode: bool,
    pub downed_plant_boss: bool,
    pub get_good_world: bool,
    pub live_npcs: &'a [i32],
    pub net_mode: i32,
    pub player_slots: &'a [(bool, bool)],
    /// A08-0107 — the `NPC.SetDefaults` seed tail flags (`NPC.cs:17883-17890`):
    /// `Main.zenithWorld` / `Main.remixWorld` / `Main.tenthAnniversaryWorld`.
    pub zenith_world: bool,
    pub remix_world: bool,
    pub tenth_anniversary: bool,
    /// The live world snapshot the drop-row `ShouldShowItem` (`CanShowItemDropInUI`)
    /// gate and the `BestiaryNotes` master check read.
    pub drop_world: crate::bestiary_filter::DropUiWorld,
}

impl<'a> Default for StatsScaling<'a> {
    fn default() -> Self {
        Self {
            difficulty: 1.0,
            hard_mode: false,
            downed_plant_boss: false,
            get_good_world: false,
            live_npcs: &[],
            net_mode: 0,
            player_slots: &[],
            zenith_world: false,
            remix_world: false,
            tenth_anniversary: false,
            drop_world: crate::bestiary_filter::DropUiWorld::default(),
        }
    }
}

impl<'a> From<f32> for StatsScaling<'a> {
    fn from(difficulty: f32) -> Self {
        Self { difficulty, ..Self::default() }
    }
}

/// The `NPCStatsReportInfoElement.RefreshStats` sample under the live world
/// flags (`bestiary_stats_env`: `SetDefaults` → `ScaleStats` with
/// `Main.hardMode`, `NPC.downedPlantBoss`, `Main.getGoodWorld`,
/// `NPC.AnyNPCs`, `Main.netMode` and the player slots for
/// `NPC.GetActivePlayerCount`, A10-0009).
fn stats_with_scaling(
    entry: &crate::bestiary::BestiaryEntryDef,
    env: StatsScaling<'_>,
) -> crate::npc::EntryStats {
    let any_npcs = |t: i32| env.live_npcs.contains(&t);
    // A08-0107 — `SetDefaults`' seed tail runs before `ScaleStats`.
    let seed_adjust = crate::npc::SeedAdjust {
        zenith: env.zenith_world,
        get_good: env.get_good_world,
        tenth: env.tenth_anniversary,
        remix: env.remix_world,
    };
    crate::bestiary::bestiary_stats_env_seeded(
        entry,
        env.difficulty,
        env.hard_mode,
        env.downed_plant_boss,
        seed_adjust,
        &any_npcs,
        env.net_mode,
        env.player_slots,
    )
}

fn stats_group_rows<'a>(
    entry: &crate::bestiary::BestiaryEntryDef,
    state: UnlockState,
    kills: i32,
    env: impl Into<StatsScaling<'a>>,
) -> Vec<(InfoRow, f32)> {
    let env = env.into();
    let mut g = Vec::new();
    // `BestiaryDatabaseNPCsPopulator.cs:555-557`: 664 and 687 had their
    // `NPCKillCounterInfoElement` removed, so no kill row even with a kill.
    if !crate::bestiary::hides_kill_counter(entry.net_id) {
        if let Some(count) = kill_counter_text(kills) {
            g.push((InfoRow::KillCounter(count), 30.0));
        }
    }
    if state.known() && crate::bestiary::entry_has_stats(entry) {
        let stats = stats_with_scaling(entry, env);
        g.push((InfoRow::Stats, stats_block_height((stats.value as i32) > 0)));
    }
    g
}

/// `IItemDropRuleCondition.GetConditionDescription` (`Conditions.cs` per
/// condition): the localized description `UIBestiaryInfoItemLine.
/// SetBestiaryNotesOnItemCache` (`UIBestiaryInfoItemLine.cs:140-159`) joins
/// into the hover item's `BestiaryNotes`. `master` mirrors `Main.masterMode`
/// (`IsExpert`'s two-key override, `Conditions.cs:684-690`). `None` is the
/// C# `null` description (the un-described conditions).
fn condition_description(c: tr_core::loot::Cond, master: bool) -> Option<String> {
    use tr_core::loot::Cond;
    let key = match c {
        Cond::FrostMoonDropGatingChance | Cond::PumpkinMoonDropGatingChance => {
            "Bestiary_ItemDropConditions.WaveBasedDrop"
        }
        Cond::FromCertainWaveAndAbove(wave) => {
            return Some(crate::lang::text_args(
                "Bestiary_ItemDropConditions.PastWaveBasedDrop",
                &[wave.to_string()],
            ));
        }
        Cond::PirateMap => "Bestiary_ItemDropConditions.PirateMap",
        Cond::IsChristmas => "Bestiary_ItemDropConditions.IsChristmas",
        Cond::NotExpert => "Bestiary_ItemDropConditions.NotExpert",
        Cond::NotMasterMode => "Bestiary_ItemDropConditions.NotMasterMode",
        Cond::EmpressOfLightIsGenuinelyEnraged => {
            "Bestiary_ItemDropConditions.EmpressOfLightOnlyTookDamageWhileEnraged"
        }
        Cond::RedHatSkeletron => "Bestiary_ItemDropConditions.RedHatSkeletron",
        Cond::LegacyHack_IsBossAndExpert => "Bestiary_ItemDropConditions.LegacyHack_IsBossAndExpert",
        Cond::LegacyHack_IsBossAndNotExpert => {
            "Bestiary_ItemDropConditions.LegacyHack_IsBossAndNotExpert"
        }
        Cond::IsExpert => {
            if master {
                "Bestiary_ItemDropConditions.IsMasterMode"
            } else {
                "Bestiary_ItemDropConditions.IsExpert"
            }
        }
        Cond::IsMasterMode => "Bestiary_ItemDropConditions.IsMasterMode",
        Cond::IsCrimsonAndNotExpert => "Bestiary_ItemDropConditions.IsCrimsonAndNotExpert",
        Cond::IsCorruptionAndNotExpert => "Bestiary_ItemDropConditions.IsCorruptionAndNotExpert",
        Cond::HalloweenWeapons => "Bestiary_ItemDropConditions.HalloweenWeapons",
        Cond::SoulOfNight => "Bestiary_ItemDropConditions.SoulOfNight",
        Cond::SoulOfLight => "Bestiary_ItemDropConditions.SoulOfLight",
        Cond::NotFromStatue => "Bestiary_ItemDropConditions.NotFromStatue",
        Cond::HalloweenGoodieBagDrop => "Bestiary_ItemDropConditions.HalloweenGoodieBagDrop",
        Cond::XmasPresentDrop => "Bestiary_ItemDropConditions.XmasPresentDrop",
        Cond::LivingFlames => "Bestiary_ItemDropConditions.LivingFlames",
        Cond::NamedNPC => "Bestiary_ItemDropConditions.NamedNPC",
        Cond::HallowKeyCondition => "Bestiary_ItemDropConditions.HallowKeyCondition",
        Cond::JungleKeyCondition => "Bestiary_ItemDropConditions.JungleKeyCondition",
        Cond::CorruptKeyCondition => "Bestiary_ItemDropConditions.CorruptKeyCondition",
        Cond::CrimsonKeyCondition => "Bestiary_ItemDropConditions.CrimsonKeyCondition",
        Cond::FrozenKeyCondition => "Bestiary_ItemDropConditions.FrozenKeyCondition",
        Cond::DesertKeyCondition => "Bestiary_ItemDropConditions.DesertKeyCondition",
        Cond::BeatAnyMechBoss => "Bestiary_ItemDropConditions.BeatAnyMechBoss",
        Cond::YoyoCascade => "Bestiary_ItemDropConditions.YoyoCascade",
        Cond::YoyosAmarok => "Bestiary_ItemDropConditions.YoyosAmarok",
        Cond::YoyosYelets => "Bestiary_ItemDropConditions.YoyosYelets",
        Cond::YoyosHelFire => "Bestiary_ItemDropConditions.YoyosHelFire",
        Cond::WindyEnoughForKiteDrops => "Bestiary_ItemDropConditions.IsItAHappyWindyDay",
        // The rest return null in the C# (`Conditions.cs`).
        _ => return None,
    };
    Some(crate::lang::text(key))
}

/// `ItemDropBestiaryInfoElement.ShouldShowItem` (`ItemDropBestiaryInfoElement.cs:31-46`):
/// a drop row survives only when every condition's `CanShowItemDropInUI()`
/// is true for the live world.
fn drop_row_visible(
    row: &tr_core::loot::DropRateInfo,
    world: &crate::bestiary_filter::DropUiWorld,
) -> bool {
    let expert = world.difficulty >= crate::npc_scaling::EXPERT;
    let master = world.difficulty >= crate::npc_scaling::MASTER;
    row.conditions.iter().all(|c| {
        c.can_show_item_drop_in_ui(&world.flags, expert, master, world.extra_gel, world.difficulty)
    })
}

/// The Misc spawn-condition tag rows of `AddInfoToList` (`:142`,
/// `GetIndividualElementPriority:165-172`): the plain `FilterProviderInfoElement`
/// rows only (`FilterProviderInfoElement.ProvideUIElement:57-64`: from tier 1,
/// not `HideInPortraitInfo`, no Visuals/wrapped rows), ordered by
/// `IBestiaryPrioritizedElement.OrderPriority` descending, stable by entry order.
fn spawn_condition_tag_rows(net_id: i32, state: UnlockState) -> Vec<u32> {
    if !state.known() {
        return Vec::new();
    }
    let mut rows: Vec<(f32, usize, u32)> = Vec::new();
    for (i, t) in crate::bestiary_tags::entry_tags(net_id).iter().enumerate() {
        let def = &crate::bestiary_tags::TAGS[t.tag as usize];
        if t.preferred || def.key.is_empty() || def.hide_in_portrait_info {
            continue;
        }
        rows.push((def.order_priority, i, t.tag));
    }
    rows.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap().then(a.1.cmp(&b.1)));
    rows.into_iter().map(|(_, _, tag)| tag).collect()
}

/// `AddInfoToList`'s row build (`UIBestiaryEntryInfoPage.cs:128-163`):
/// the category order Nameplate → Portrait → FlavorText → Stats →
/// ItemsFromDrops, a separator after every non-empty group except the
/// last (`:151-162`). The stats row's height is resolved here (the coin
/// gate) and carried alongside.
fn build_info_rows<'a>(
    r: &SpriteRenderer,
    lookups: &Lookups,
    entry: &crate::bestiary::BestiaryEntryDef,
    state: UnlockState,
    tracker: &WorldBestiary,
    content_w: f32,
    env: impl Into<StatsScaling<'a>>,
) -> Vec<(InfoRow, f32)> {
    let env = env.into();
    let mut groups: Vec<Vec<(InfoRow, f32)>> = Vec::new();
    // 1. Nameplate — always produced (`NamePlateInfoElement.cs:19-31`).
    groups.push(vec![(InfoRow::Nameplate, 24.0)]);
    // 2. Portrait — always produced (`NPCPortraitInfoElement.cs:21-95`).
    groups.push(vec![(InfoRow::Portrait, NPC_PORTRAIT_SIZE[1])]);
    // 3. FlavorText — tier 2+ and the language row exists.
    if let Some(flavor) = flavor_text(entry, state) {
        // `FlavorTextBestiaryInfoElement.AddDynamicResize` (`:47-53`): the C#
        // sets the panel's height to `UIText.MinHeight` = wrapped text height +
        // `WrappedTextBottomPadding 20 * 0.8` = +16 (`UIText.cs:182-189`,
        // K6-15). The wrapped lines ride the cached row so `draw_info_row`
        // never re-wraps (C0519/C0520).
        let lines = wrap_text(r, lookups, &flavor, 0.8, content_w - 11.0 - 8.0);
        let h = lines.len() as f32 * (text::line_height(lookups) * 0.8) + 16.0;
        groups.push(vec![(InfoRow::Flavor(lines), h)]);
    }
    // 4. Stats — the group's element order is KillCounter THEN StatsReport:
    // `BestiaryEntry.Enemy` lists the kill counter first (`BestiaryEntry.cs:
    // 24-31`) and `OrderByDescending(priority)` is stable over equal priority
    // 0 (`UIBestiaryEntryInfoPage.cs:142`, `:165-172`). K6-5.
    let (kills, _needed) = crate::bestiary::kill_progress(entry, &tracker.kills);
    let stats_rows = stats_group_rows(entry, state, kills, env);
    if !stats_rows.is_empty() {
        groups.push(stats_rows);
    }
    // 5. ItemsFromDrops — tier 2+ (`ItemDropBestiaryInfoElement.cs:20-23`).
    if state >= UnlockState::CanShowStats {
        let rows = crate::loot_db::drop_rows(entry.net_id);
        let master = env.drop_world.difficulty >= crate::npc_scaling::MASTER;
        let mut g = Vec::new();
        for row in &rows {
            // `ShouldShowItem` (`ItemDropBestiaryInfoElement.cs:31-46`): the
            // rows whose conditions' `CanShowItemDropInUI()` fails are not
            // built into a `UIBestiaryInfoItemLine` at all.
            if !drop_row_visible(row, &env.drop_world) {
                continue;
            }
            let rate = drop_rate_text(state, row.drop_rate, row.stack_min, row.stack_max);
            let locked = state < UnlockState::CanShowDropsWithoutDropRates;
            // `UIBestiaryInfoItemLine`'s ctor pins `Height 32` in both arms
            // (`:29`); the locked icon and the text row share it (K6-3).
            let h = 32.0;
            // `SetBestiaryNotesOnItemCache` (`:140-159`): every condition's
            // `GetConditionDescription()` (non-empty) joined with `"\n"`.
            let descs: Vec<Option<String>> = row
                .conditions
                .iter()
                .map(|c| condition_description(*c, master))
                .collect();
            let desc_refs: Vec<Option<&str>> = descs.iter().map(|d| d.as_deref()).collect();
            let notes = bestiary_notes(&desc_refs);
            g.push((
                InfoRow::Drop {
                    item_id: row.item_id,
                    rate,
                    locked,
                    notes,
                },
                h,
            ));
        }
        if !g.is_empty() {
            groups.push(g);
        }
    }
    // 6. Misc — the spawn-condition tag rows
    // (`FilterProviderInfoElement.ProvideUIElement:57-64`), built and
    // ordered by `spawn_condition_tag_rows` (from tier 1;
    // `UIBestiaryEntryInfoPage.cs:142`, `GetIndividualElementPriority:165-172`).
    let spawn_tags = spawn_condition_tag_rows(entry.net_id, state);
    if !spawn_tags.is_empty() {
        groups.push(
            spawn_tags
                .into_iter()
                .map(|tag| (InfoRow::SpawnCondition { tag }, 34.0))
                .collect(),
        );
    }
    // Interleave the separators between groups, none after the last.
    let mut out = Vec::new();
    let n = groups.len();
    for (i, g) in groups.into_iter().enumerate() {
        out.extend(g);
        if i + 1 < n {
            out.push((InfoRow::Separator, info_separator_height(lookups)));
        }
    }
    out
}

/// C0519/C0520 — `UIBestiaryEntryInfoPage.FillInfoForEntry` (`:111-118`) builds
/// the row list once per selection/content change; only `UIList.Recalculate` /
/// `SetView` run per frame (`UIList.cs:177-186`). The port's row model is
/// cached on every input that feeds it: the selected entry, unlock tier, kill
/// count, content width, the live stats/drop environment, and the renderer /
/// lookups whose metrics measured the flavor wrap. A one-slot thread-local is
/// enough: content height, hover hit-test and the draw all ask for the same
/// selected entry within a frame.
#[derive(Clone, Debug, PartialEq, Eq)]
struct InfoRowsKey {
    idx: usize,
    state: UnlockState,
    kills: i32,
    content_w: u32,
    difficulty: u32,
    hard_mode: bool,
    downed_plant_boss: bool,
    get_good_world: bool,
    live_npcs: Vec<i32>,
    net_mode: i32,
    player_slots: Vec<(bool, bool)>,
    zenith_world: bool,
    remix_world: bool,
    tenth_anniversary: bool,
    drop_world: String,
    lookups: usize,
    renderer: usize,
}

struct InfoRowsCache {
    key: InfoRowsKey,
    rows: Vec<(InfoRow, f32)>,
    tops: Vec<f32>,
    total_h: f32,
    stats: Option<crate::npc::EntryStats>,
}

fn info_rows_key(
    idx: usize,
    state: UnlockState,
    kills: i32,
    content_w: f32,
    env: StatsScaling<'_>,
    lookups: usize,
    renderer: usize,
) -> InfoRowsKey {
    InfoRowsKey {
        idx,
        state,
        kills,
        content_w: content_w.to_bits(),
        difficulty: env.difficulty.to_bits(),
        hard_mode: env.hard_mode,
        downed_plant_boss: env.downed_plant_boss,
        get_good_world: env.get_good_world,
        live_npcs: env.live_npcs.to_vec(),
        net_mode: env.net_mode,
        player_slots: env.player_slots.to_vec(),
        zenith_world: env.zenith_world,
        remix_world: env.remix_world,
        tenth_anniversary: env.tenth_anniversary,
        drop_world: format!("{:?}", env.drop_world),
        lookups,
        renderer,
    }
}

std::thread_local! {
    static INFO_ROWS_CACHE: std::cell::RefCell<Option<std::rc::Rc<InfoRowsCache>>> =
        const { std::cell::RefCell::new(None) };
}

fn cached_info_rows(
    r: &SpriteRenderer,
    lookups: &Lookups,
    idx: usize,
    state: UnlockState,
    tracker: &WorldBestiary,
    content_w: f32,
    env: StatsScaling<'_>,
) -> std::rc::Rc<InfoRowsCache> {
    let entry = &crate::bestiary::ENTRIES[idx];
    let kills = crate::bestiary::kill_progress(entry, &tracker.kills).0;
    let key = info_rows_key(
        idx,
        state,
        kills,
        content_w,
        env,
        lookups as *const Lookups as usize,
        r as *const SpriteRenderer as usize,
    );
    if let Some(hit) = INFO_ROWS_CACHE.with(|c| {
        c.borrow()
            .as_ref()
            .filter(|cache| cache.key == key)
            .cloned()
    }) {
        return hit;
    }
    let rows = build_info_rows(r, lookups, entry, state, tracker, content_w, env);
    let heights: Vec<f32> = rows.iter().map(|(_, h)| *h).collect();
    let (tops, total_h) = info_page_row_layout(&heights, INFO_PAGE_LIST_PADDING[4]);
    let stats = rows
        .iter()
        .any(|(row, _)| matches!(row, InfoRow::Stats))
        .then(|| stats_with_scaling(entry, env));
    let cache = std::rc::Rc::new(InfoRowsCache {
        key,
        rows,
        tops,
        total_h,
        stats,
    });
    INFO_ROWS_CACHE.with(|c| *c.borrow_mut() = Some(cache.clone()));
    cache
}

/// The info page's total content height — `UIList.GetTotalHeight`
/// (`UIList.cs:63-66`) over the built rows, the scrollbar's `maxViewSize`.
/// The wheel handler and the draw share this so the clamp matches.
pub fn info_page_content_height<'a>(
    r: &SpriteRenderer,
    lookups: &Lookups,
    screen: Vec2,
    tracker: &WorldBestiary,
    selected: Option<usize>,
    env: impl Into<StatsScaling<'a>>,
) -> f32 {
    let Some(idx) = selected else {
        return 0.0; // `FillInfoForEntry(null)` — the empty list.
    };
    let page = info_page_rect(&panel_rect(screen));
    let content_w = page[2] - 4.0 - 20.0;
    let entry = &crate::bestiary::ENTRIES[idx];
    let state = crate::bestiary::unlock_state_gate(entry, tracker);
    let cache = cached_info_rows(r, lookups, idx, state, tracker, content_w, env.into());
    cache.total_h
}

/// The info-page drop row target under `mouse` — the `UIBestiaryInfoItemLine`
/// `MouseOver` hit-test (`:32` wires `OnMouseOver += MouseOver`
/// unconditionally; the handler at `:160-163` opens with
/// `SoundEngine.PlaySound(12)`). Only the drop lines are
/// `UIBestiaryInfoItemLine`s, so only a `InfoRow::Drop` index is returned; the
/// latch wants the row's identity, not the pointer position. The rows are
/// stacked exactly as `draw_info_page` lays them out (the `(2, 4, 2, 4)`
/// content box, `info_page_row_layout`, the `-_viewPosition` ride). Hit-
/// testing follows C#'s `UIElement.ContainsPoint`/`GetElementAt`: the point
/// must be inside the `UIList`'s outer `_dimensions` rect (`page` minus the
/// 20 px scrollbar column; padding included), while the `OverflowHidden`
/// scissor (`UIList.cs:61`) clips drawing only (`UIInnerList.ContainsPoint`
/// always returns true, `:16-19`). `None` when nothing is selected or the
/// rows cannot be measured.
///
/// A08-0280: returns `(row index, lock_icon)`. Below tier 3 the row appends
/// a full-size container holding a `UIImage` lock icon
/// (`UIBestiaryInfoItemLine.cs:36-55`), neither setting
/// `IgnoresMouseInteraction` (unlike the unlocked arm's `UIItemIcon`/
/// `UITextPanel`, `:59-77`), so `GetElementAt` returns the image when the
/// pointer is on it and the container elsewhere in the row; crossing between
/// them re-raises the row's `MouseOver`. The `UIImage` element is the
/// unscaled texture size (`UIImage.cs:52-56`, `ImageScale` is draw-only)
/// centred in the container, i.e. centred on the line.
pub fn info_page_hovered_row<'a>(
    r: &SpriteRenderer,
    lookups: &Lookups,
    screen: Vec2,
    tracker: &WorldBestiary,
    selected: Option<usize>,
    env: impl Into<StatsScaling<'a>>,
    mouse: Vec2,
    scroll: f32,
) -> Option<(usize, bool)> {
    let idx = selected?;
    let page = info_page_rect(&panel_rect(screen));
    let content = [
        page[0] + 2.0,
        page[1] + 4.0,
        page[2] - 4.0 - 20.0,
        page[3] - 8.0,
    ];
    // `UIList.ContainsPoint` is the list's outer `_dimensions` rect
    // (`UIBestiaryEntryInfoPage.CheckScrollBar` sets `Width.Set(-20f, 1f)`):
    // padding included, full page height. The `OverflowHidden` scissor only
    // clips drawing.
    let list = [page[0], page[1], page[2] - 20.0, page[3]];
    if !super::in_rect(mouse, list) {
        return None;
    }
    let entry = &crate::bestiary::ENTRIES[idx];
    let state = crate::bestiary::unlock_state_gate(entry, tracker);
    let cache = cached_info_rows(r, lookups, idx, state, tracker, content[2], env.into());
    let (_, pos) = info_page_set_view(info_page_view_height(page), cache.total_h, scroll);
    for (n, ((row, _), &top)) in cache.rows.iter().zip(cache.tops.iter()).enumerate() {
        let InfoRow::Drop { locked, .. } = row else {
            continue;
        };
        let ty = content[1] + top - pos;
        let line = info_item_line_rect([content[0], ty, content[2], 32.0]);
        if super::in_rect(mouse, line) {
            let lock_icon = *locked
                && lookups.ui_bestiary_locked.is_some_and(|sheet| {
                    let (w, h) = (sheet.width as f32, sheet.height as f32);
                    super::in_rect(
                        mouse,
                        [
                            line[0] + (line[2] - w) * 0.5,
                            line[1] + (line[3] - h) * 0.5,
                            w,
                            h,
                        ],
                    )
                });
            return Some((n, lock_icon));
        }
    }
    None
}

/// The info page (`UIBestiaryEntryInfoPage`) — the 230 px panel beside the
/// grid (`info_page_rect`), border `(89, 116, 213)` / bg `(73, 94, 171)`
/// (`:33-34`). `FillInfoForEntry(null)` empties the list (`:111-119`), so
/// `None` draws just the panel chrome and the always-attached scrollbar
/// (`CheckScrollBar` forces `canScroll = true`, `:90-109`; `AutoHide` stays
/// false, `UIScrollbar.cs:105`). The rows follow `AddInfoToList`'s category
/// order (`:128-163`): Nameplate → Portrait → FlavorText → Stats →
/// ItemsFromDrops, a separator between groups (`:151-160`). The list's
/// `(2, 4, 2, 4)` padding + `ListPadding 4` (`:40-45`) and the scrollbar's
/// `-20` width set the content box. `scroll` is the scrollbar's
/// `ViewPosition` — the rows ride `-_viewPosition` (`UIList.DrawSelf:181`)
/// inside the list's `OverflowHidden` clip, and the thumb draws over the
/// reserved 20 px column. `dragging` is `_isDragging` (the handle alpha,
/// `UIScrollbar.cs:122`, K6-20).
fn draw_info_page(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    screen: Vec2,
    tracker: &WorldBestiary,
    selected: Option<usize>,
    mouse: Vec2,
    scroll: f32,
    dragging: bool,
    env: StatsScaling<'_>,
    crimson: bool,
    hovers: &mut Vec<InfoHover>,
    pulse: super::UiPulse,
) {
    let page = info_page_rect(&panel_rect(screen));
    // The panel body + border (`UIPanel.DrawSelf`, the ctor colours): the
    // default `Images/UI/PanelBackground` 9-slice for the body
    // (`UIPanel.cs:30,70-73`) and `PanelBorder` for the border
    // (`UIPanel.cs:26,74-77`), both at the 12/4 corner/bar sizes.
    let (border, bg) = info_page_colors();
    super::panel::draw_panel(
        r,
        lookups,
        lookups.ui_panel_bg,
        page,
        super::color::tint(bg),
    );
    super::panel::draw_panel(
        r,
        lookups,
        lookups.ui_panel_border,
        page,
        super::color::tint(border),
    );
    // The scrollbar box and its live handle alpha. The bestiary's
    // `UIScrollbar` is the default Blue theme (`UIBestiaryEntryInfoPage.cs:47`
    // — `new UIScrollbar()`), so the track is `Images/UI/Scrollbar`.
    let bar = info_page_scrollbar_rect(page, 20.0);
    let view_h = info_page_view_height(page);
    let alpha_for = |view: f32, total: f32, pos: f32| {
        let handle = super::panel::scrollbar_handle_at(bar, view, total, pos);
        if dragging || super::in_rect(mouse, handle) {
            1.0
        } else {
            0.85
        }
    };
    let Some(idx) = selected else {
        // Empty list: `UIList.SetView` clamps the view size to the 0 max, and
        // `UIScrollbar.GetHandleRectangle`'s (0,0) special case draws a
        // full-height handle (`UIScrollbar.cs:88-93`). K6-9.
        let (view, pos) = info_page_set_view(view_h, 0.0, scroll);
        let alpha = alpha_for(view, 0.0, pos);
        super::panel::draw_scrollbar_themed(
            r,
            lookups,
            bar,
            view,
            0.0,
            pos,
            false,
            lookups.ui_scrollbar_blue,
            alpha,
        );
        // `AppendBorderOverEverything` (`:56,67-78`): the ctor appends a
        // transparent-background `UIPanel` last, so the page's border paints
        // above the scrollbar.
        super::panel::draw_panel(
            r,
            lookups,
            lookups.ui_panel_border,
            page,
            super::color::tint(border),
        );
        return;
    };
    let entry = &crate::bestiary::ENTRIES[idx];
    let state = crate::bestiary::unlock_state_gate(entry, tracker);
    // The list content box: padding (2, 4, 2, 4) + the scrollbar's -20 width.
    let content = [page[0] + 2.0, page[1] + 4.0, page[2] - 4.0 - 20.0, page[3] - 8.0];
    let cache = cached_info_rows(r, lookups, idx, state, tracker, content[2], env);
    let (view, pos) = info_page_set_view(view_h, cache.total_h, scroll);
    // The list's `OverflowHidden` scissor (`UIList.cs:59`) — the rows clip
    // to the content box while they ride `-_viewPosition`. Their hover
    // tooltips are queued, never drawn here: C# records them in the global
    // `MouseText` pass (`UIBestiaryInfoItemLine.cs:124-129`), outside the clip.
    r.push_clip(content);
    for ((row, _), &top) in cache.rows.iter().zip(cache.tops.iter()) {
        let ty = content[1] + top - pos;
        draw_info_row(
            r,
            lookups,
            row,
            content,
            ty,
            entry,
            state,
            tracker,
            mouse,
            env,
            cache.stats.as_ref(),
            crimson,
            hovers,
            pulse,
        );
    }
    r.pop_clip();
    // The scrollbar thumb (`UIScrollbar.DrawSelf`, `UIScrollbar.cs:103-124`)
    // over the reserved column — the shared g53 pattern.
    let alpha = alpha_for(view, cache.total_h, pos);
    super::panel::draw_scrollbar_themed(
        r,
        lookups,
        bar,
        view,
        cache.total_h,
        pos,
        false,
        lookups.ui_scrollbar_blue,
        alpha,
    );
    // `AppendBorderOverEverything` (`:56,67-78`): a transparent-background
    // `UIPanel` appended after the list, so the border repaints above the
    // scrolled rows and the scrollbar.
    super::panel::draw_panel(
        r,
        lookups,
        lookups.ui_panel_border,
        page,
        super::color::tint(border),
    );
}



/// The `Images/UI/Bestiary/Stat_Panel` `UIPanel` 9-slice:
/// `new UIPanel(Stat_Panel, null, 12, 7)` (`NPCKillCounterInfoElement.cs:55`,
/// `FlavorTextBestiaryInfoElement.cs:25`, `FilterProviderInfoElement.cs:65`).
/// `UIPanel.DrawPanel` (`UIPanel.cs:50-66`) draws 12x12 corners (source x/y
/// `0` / `corner + bar` = 19 on the 31x31 sheet), 12 px-tall top/bottom and
/// 12 px-wide side strips read from the 7 px `bar` band, and the `7x7` centre
/// — exactly `Utils.DrawSplicedPanel`'s 12/12/12/12 split. (The old
/// 12/12/7/7 call made 12x7 corners and read 17 px-tall side strips.)
fn draw_stat_panel(r: &mut SpriteRenderer, lookups: &Lookups, rect: [f32; 4], rgb: [u8; 4]) {
    uistate::draw_spliced_panel(
        r,
        lookups,
        lookups.ui_bestiary_stat_panel,
        rect,
        12.0,
        12.0,
        12.0,
        12.0,
        super::color::tint(rgb),
    );
}

/// A deferred info-page hover, replayed by [`draw_info_hover`] at the end of
/// [`draw_screen`] — the C# rows never draw their tooltip inside the list's
/// `OverflowHidden` scissor: `UIBestiaryInfoItemLine.DrawMouseOver` sets
/// `Main.HoverItem` and calls `Main.instance.MouseText("", 0, 0)` (`:124-129`),
/// the stats (`NPCStatsReportInfoElement.cs:274-304`), kill counter
/// (`NPCKillCounterInfoElement.cs:92-98`) and tag
/// (`FilterProviderInfoElement.cs:105-112`) hovers call `MouseText(label)`.
/// `MouseText` only fills `_mouseTextCache` (`Main.cs:20447-20466`), which
/// `DrawPendingMouseText` paints after the state (`Main.cs:46185-46198`),
/// outside any scissor.
enum InfoHover {
    Item { item_id: i32, notes: String },
    Text(String),
}

/// `DrawPendingMouseText`'s `MouseTextInner` arms for the queued info-page
/// hovers (`Main.cs:46185-46198`, `:20468-20503`): the item row's tooltip
/// (`HoverItem.type > 0` -> `MouseText_DrawItemTooltip`) or the plain label
/// text, drawn unclipped after the state. `pulse` is the live
/// `mouseTextColor`/`ThickMouse` feed, and `opaque_tooltip_box` is
/// `Main.SettingsEnabled_OpaqueBoxBehindTooltips` (`Main.cs:20720`, the
/// `+8/+2` / 18 px clamp margin at `:20777-20782` and the `DrawInvBG` box at
/// `:20794-20799`; c2411).
fn draw_info_hover(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    mouse: Vec2,
    screen: Vec2,
    hover: InfoHover,
    pulse: super::UiPulse,
    opaque_tooltip_box: bool,
) {
    match hover {
        InfoHover::Item { item_id, notes } => {
            let hover_item = crate::item::ItemSlot {
                kind: item_id as u16,
                name: crate::registry::name(item_id as u16),
                count: 1,
                prefix: 0,
            };
            super::tooltip::draw_item_tooltip(
                r,
                lookups,
                mouse,
                Some(&hover_item),
                screen,
                pulse,
                super::tooltip::TooltipContext {
                    bestiary_notes: Some(notes.as_str()),
                    ..Default::default()
                },
                opaque_tooltip_box,
            );
        }
        InfoHover::Text(label) => {
            super::tooltip::draw_mouse_text(
                r,
                lookups,
                mouse,
                &label,
                screen,
                pulse,
            );
        }
    }
}

/// `UIText.DrawSelf`'s shadowed label (`UIText.cs:156-159`): the four
/// `ChatManager.ShadowDirections` passes at `spread = 1.5f`
/// (`ChatManager.cs:30-36`, `:202-208`) in `_shadowColor * (color.A / 255f)`
/// (default `_shadowColor = Color.Black`, `UIText.cs:25`) through
/// `FontAssets.MouseText`, then the text pass. The spread is NOT scaled by
/// `textScale` (`position + ShadowDirections[i] * spread`, `ChatManager.cs:206`).
fn shadowed_ui_text(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    x: f32,
    y: f32,
    scale: f32,
    color: [f32; 4],
    text_in: &str,
) {
    let shadow = [0.0, 0.0, 0.0, color[3]];
    text::draw_border_string_shadow(
        r,
        lookups,
        text::BorderFont::Ui,
        x,
        y,
        scale,
        &text::BORDER_STRING_SHADOW,
        shadow,
        color,
        text_in,
    );
}

/// One info-page row's draw at its scrolled top `ty`.
fn draw_info_row(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    row: &InfoRow,
    content: [f32; 4],
    ty: f32,
    entry: &crate::bestiary::BestiaryEntryDef,
    state: UnlockState,
    tracker: &WorldBestiary,
    mouse: Vec2,
    env: StatsScaling<'_>,
    cached_stats: Option<&crate::npc::EntryStats>,
    crimson: bool,
    hovers: &mut Vec<InfoHover>,
    pulse: super::UiPulse,
) {
    let tx = content[0];
    // The hover hit-test follows C#'s UI hit-test: `GetElementAt` reaches a
    // row only when the point is inside the `UIList`'s outer `_dimensions`
    // rect (`[page.x, page.y, page.w - 20, page.h]` = the `(2, 4, 2, 4)`
    // content box plus its padding). `UIInnerList.ContainsPoint` always
    // returns true (`UIList.cs:16-19`), so the `OverflowHidden` scissor
    // never clips hit-testing: a row scrolled out of the list rect cannot
    // be hovered, one in the padding band still can.
    let hit = super::in_rect(
        mouse,
        [
            content[0] - 2.0,
            content[1] - 4.0,
            content[2] + 4.0,
            content[3] + 8.0,
        ],
    );
    match row {
        InfoRow::Nameplate => {
            // `NamePlateInfoElement.cs:19-31`: the name centred
            // (`HAlign/VAlign 0.5`, `Top 2`), "???" below tier 1.
            let shown_name = entry_hover_text(entry, state);
            let nw = text::hud_text_width(r, lookups, &shown_name, 1.0);
            // `NamePlateInfoElement.cs:21` builds a `UIText` — `DrawSelf`
            // paints the 1.5 spread shadow first (`UIText.cs:156-159`, c2410).
            shadowed_ui_text(
                r,
                lookups,
                content[0] + (content[2] - nw) * 0.5,
                ty + 2.0 + (24.0 - 16.0) * 0.5 - 2.0, // `UIText.DrawSelf` (`:138`, K6-16); the box is 16*scale (`UIText.cs:187`), not the 29 px line spacing
                1.0,
                [1.0; 4],
                &shown_name,
            );
        }
        InfoRow::Portrait => {
            // `NPCPortraitInfoElement.cs:21-95`: the 193x112 card at
            // `Left 4` (`:87`), the icon `isPortrait: true`.
            let card = [content[0] + 4.0, ty, NPC_PORTRAIT_SIZE[0], NPC_PORTRAIT_SIZE[1]];
            let inner = npc_portrait_inner(card);
            r.push_clip(inner);
            // F3 — vanilla's `NPCPortraitInfoElement`/`UIBestiaryNPCEntryPortrait`
            // never append `Slot_Back` (only the grid button does,
            // `UIBestiaryEntryButton.cs:40`); the page panel shows behind the
            // portrait (NPCPortraitInfoElement.cs:85-89).
            // The biome backdrop (`UIBestiaryNPCEntryPortrait.cs:30-41`):
            // the preference-picked provider's image, `ScaleToFit` over the
            // inner box, tinted by the portrait color. `UIImage.ScaleToFit`
            // draws the texture into the element's FULL rect (`UIImage.cs:
            // 82-85`), so `push_whole` is the faithful form (K6-24's
            // "uniform scale" reading does not hold against the source).
            // `:35-84`: tier 0 builds neither the backdrop nor the overlays
            // (the whole block is inside `if (flag)`), so a locked entry
            // shows only `Icon_Locked` over that panel.
            let (backdrop, overlays) = portrait_decorations(entry.net_id, state, crimson);
            let portrait_color = backdrop
                .map(|(_, tint)| tint)
                .unwrap_or([255, 255, 255, 255]);
            if let Some((sheet_name, tint)) = backdrop {
                if let Some(sheet) = lookups.map_bg_sheet(sheet_name) {
                    push_whole(r, lookups, sheet, inner, super::color::tint(tint));
                }
            }
            // The decorative overlays (`UIBestiaryNPCEntryPortrait.cs:42-55`,
            // W4-e23 final phase): each provider's image `ScaleToFit` over the
            // same inner box, its own color or the White/portraitColor Lerp
            // (`:53`), in the DisplayPriority order (`:82-83`). They draw
            // BETWEEN the backdrop and the icon (`:56` appends the icon last).
            for (sheet_name, overlay_color) in overlays {
                if let Some(sheet) = lookups.map_bg_sheet(sheet_name) {
                    let tint = npc_portrait_overlay_color(overlay_color, portrait_color);
                    push_whole(r, lookups, sheet, inner, super::color::tint(tint));
                }
            }
            if state.known() {
                draw_portrait(r, lookups, entry, inner, true);
            } else if let Some(locked) = lookups.ui_bestiary_locked {
                let (lw, lh) = (locked.width as f32, locked.height as f32);
                push_whole(
                    r,
                    lookups,
                    &locked,
                    [inner[0] + (inner[2] - lw) * 0.5, inner[1] + (inner[3] - lh) * 0.5, lw, lh],
                    [0.15; 4],
                );
            }
            r.pop_clip();
            if let Some(front) = lookups.ui_bestiary_portrait {
                push_whole(r, lookups, &front, card, [1.0; 4]);
            }
            // The rarity stars (`CreateStarsContainer`, `:106-145`): the
            // container is appended to the provider's row element, a sibling of
            // the portrait card (`Left 4`), so its origin is the row + (10, 6) —
            // not the card + (10, 6) (`NPCPortraitInfoElement.cs:85-93`).
            if state.known() {
                draw_stars(r, lookups, [content[0] + 10.0, ty + 6.0], crate::bestiary_data::rarity_stars(entry));
            }
        }
        InfoRow::Flavor(lines) => {
            // `FlavorTextBestiaryInfoElement.cs:20-53`: the (43, 56, 101)
            // panel at `Left 3`, `Width (-11, 1)`, 12 px top/bottom + 4 px
            // left/right padding; the wrapped text's `UIText.DrawSelf` sits at
            // panel + 4 x, panel.y + 12 − 2*0.8 y; the panel height is the
            // text's MinHeight (wrapped height + 16). K6-15. The lines were
            // wrapped once in `build_info_rows` (C0519/C0520).
            let panel_w = content[2] - 11.0;
            let px = content[0] + 3.0;
            let line_h = text::line_height(lookups) * 0.8;
            let h = lines.len() as f32 * line_h + 16.0;
            // `new UIPanel(Stat_Panel, null, 12, 7)` (`:24-33`): the `UIPanel`
            // 12/7 9-slice (corner 12, bar 7) with the `(43, 56, 101)`
            // background and the transparent border.
            draw_stat_panel(r, lookups, [px, ty, panel_w, h], [43, 56, 101, 255]);
            // `UIText.DrawSelf` (`UIText.cs:154-155`): `TextOriginX = 0.5`
            // centres the wrapped block on its widest laid-out line
            // (`ChatManager.GetStringSize`, `ChatManager.cs:191-199`), inside
            // the 187 px = `panel_w - 8` text box.
            let block_w = lines
                .iter()
                .map(|line| text::hud_text_width(r, lookups, line, 0.8))
                .fold(0.0_f32, f32::max);
            let line_x = px + 4.0 + (panel_w - 8.0 - block_w) * 0.5;
            for (i, line) in lines.iter().enumerate() {
                // `FlavorTextBestiaryInfoElement.cs:35` wraps a `UIText`
                // (c2410): the shadow passes ride inside `ColorCodedStringShadow`
                // at the same layout position (`UIText.cs:158`).
                shadowed_ui_text(
                    r,
                    lookups,
                    line_x,
                    ty + 12.0 + i as f32 * line_h - 2.0 * 0.8,
                    0.8,
                    [1.0; 4],
                    line,
                );
            }
        }
        InfoRow::Stats => {
            // `a11-best-05-1`: `RefreshStats` calls `SetDefaults` (`NPC.cs:8466`)
            // → `ScaleStats_ByDifficulty` (`:18215-18224`) keyed on
            // `Main.Difficulty`, so HP ×2 / damage ×2 / money ×2.5 / KB ×0.9 at
            // Expert (×3 / ×3 / ×2.5 / ×0.8 at Master); `bestiary_stats` now
            // takes that difficulty and applies the `npc_scaling` curves.
            // `NPCStatsReportInfoElement.cs:124-128`: at/above tier 2 the real
            // values, below it "???". The Torch God 664's `HideStats` forces
            // "???" even at tier 4
            // (`BestiaryDatabaseNPCsPopulator.cs:669-675`).
            let known = state >= UnlockState::CanShowStats
                && !crate::bestiary::hides_stats(entry.net_id);
            // C0519/C0520: the scaled stats were computed with the cached row
            // list; only recompute for a direct caller without a cache entry.
            if let Some(stats) = cached_stats {
                draw_stats_block(
                    r, lookups, [tx, ty], content[2], stats, known, mouse, hit, hovers,
                );
            } else {
                let stats = stats_with_scaling(entry, env);
                draw_stats_block(
                    r, lookups, [tx, ty], content[2], &stats, known, mouse, hit, hovers,
                );
            }
        }
        InfoRow::KillCounter(count) => {
            draw_kill_counter(r, lookups, content, ty, count, mouse, hit, hovers);
        }
        InfoRow::Drop { item_id, rate, locked, notes } => {
            // `UIBestiaryInfoItemLine` (`:21-76`): a `UIPanel` row —
            // `Width (-14, 1)`, `Height 32`, `Left 5` — with the default
            // `(63, 82, 151) * 0.7` background and the `(89, 116, 213)`
            // border (hovered: `FancyUIFatButtonMouseOver`). Below tier 3 the
            // row is the centred `Icon_Locked` at `ImageScale 0.55`; tier 3+
            // shows a 32x32 `UIItemIcon` at `Left 4`, and tier 4's stack +
            // rate as a draw-panel-less right-aligned `UITextPanel`
            // (`HAlign 1`, `Top -4`). The item **name** is never printed —
            // it rides the hover tooltip only. K6-3.
            let line = info_item_line_rect([content[0], ty, content[2], 32.0]);
            let hovered = hit && super::in_rect(mouse, line);
            super::panel::draw_panel(
                r,
                lookups,
                lookups.ui_panel_bg,
                line,
                super::color::tint(uistate::TEXT_PANEL_BG),
            );
            super::panel::draw_panel(
                r,
                lookups,
                lookups.ui_panel_border,
                line,
                super::color::tint(info_item_line_border(hovered)),
            );
            if *locked {
                if let Some(locked_sheet) = lookups.ui_bestiary_locked {
                    let dst = info_item_locked_icon_rect(
                        line,
                        [locked_sheet.width as f32, locked_sheet.height as f32],
                    );
                    push_whole(r, lookups, &locked_sheet, dst, [1.0; 4]);
                }
            } else {
                // `UIItemIcon` (`HAlign 0`, `Left 4`, 32x32) inside the row's
                // 10 px padding; `UIItemIcon.DrawSelf` (`UIItemIcon.cs:21-25`)
                // calls `DrawItemIcon(item, 31, ..., Center(), item.scale,
                // 32f, White)`, so the icon rides the item's own `scale` and
                // `Main.itemAnimations` frame through the full
                // `DrawItem_GetColorAndScale` / `GetItemLight` chain — with
                // the live HUD `pulse` (`draw_item_icon_32_pulse`, F353
                // c2594: the animation/light clocks read `miscCounter`,
                // `essScale`, `DiscoR/G/B` and `GlobalTimeWrappedHourly`).
                let icon_box = info_item_icon_rect(line);
                let centre = (icon_box[0] + 16.0, icon_box[1] + 16.0);
                let icon = crate::item::ItemSlot {
                    kind: *item_id as u16,
                    name: crate::registry::name(*item_id as u16),
                    count: 1,
                    prefix: 0,
                };
                super::slot::draw_item_icon_32_pulse(r, lookups, &icon, centre, pulse);
                // The rate column's `UITextPanel` has no drawn panel and the
                // default 12 px padding; with the row's 10 px padding and
                // `Top -4`, `TextDrawPosition` puts the text's right edge at
                // `line.right - 22` and its top at `line.y + 8 - 2*scale`.
                let text_scale = 1.0;
                let w = text::hud_text_width(r, lookups, rate, text_scale);
                let p = info_item_rate_pos(line, w, text_scale);
                // `UIBestiaryInfoItemLine.cs:70` builds a `UITextPanel` of the
                // small arm: `DrawText` calls `Utils.DrawBorderString`
                // (`UITextPanel.cs:160-169`), i.e. the 1.5 spread shadow
                // (`Utils.cs` DrawBorderString -> `ChatManager.cs:335-346`,
                // c2410) through `FontAssets.MouseText`.
                text::draw_border_string_faded(
                    r,
                    lookups,
                    text::BorderFont::Ui,
                    p[0],
                    p[1],
                    text_scale,
                    &text::BORDER_STRING_SHADOW,
                    [1.0; 4],
                    rate,
                );
            }
            // `DrawSelf:112-126`: the hovered, non-locked line sets
            // `Main.HoverItem` to its display item (a fresh
            // `SetDefaults(itemId)`, count 1 — `:23-24`) and calls
            // `MouseText("", 0, 0)`; the tooltip prints the item's rows
            // plus the cached `BestiaryNotes` (`Main.cs:21334-21342`).
            // The locked variant's `_hideMouseOver` (`:38`) suppresses the
            // tooltip but not the border's hover colour. The hover is queued
            // for the global `MouseText` pass (`draw_info_hover`), not drawn
            // inside the list's scissor.
            if info_item_shows_tooltip(hovered, *locked) {
                hovers.push(InfoHover::Item {
                    item_id: *item_id,
                    notes: notes.clone(),
                });
            }
        }
        InfoRow::SpawnCondition { tag } => {
            // `FilterProviderInfoElement.ProvideUIElement` (`:55-95`): the
            // (-14, 1) x 34 panel at Left 5, bg (43, 56, 101), transparent
            // border; the framed tag icon at Left 5 VAlign 0.5 (`:75-77`),
            // the 0.8 display name at PaddingLeft 38 VAlign 0.5 with
            // `DynamicallyScaleDownToWidth` (`:78-87`); the hover prints the
            // name (`ShowButtonName:105-112`).
            let def = &crate::bestiary_tags::TAGS[*tag as usize];
            let panel = [content[0] + 5.0, ty, content[2] - 14.0, 34.0];
            // `new UIPanel(Stat_Panel, null, 12, 7)` (`:65-72`): the `UIPanel`
            // 12/7 9-slice, bg `(43, 56, 101)`, transparent border.
            draw_stat_panel(r, lookups, panel, [43, 56, 101, 255]);
            if let Some(sheet) = lookups.ui_bestiary_tag_icons {
                let (fw, fh) = (sheet.width as f32 / 16.0, sheet.height as f32 / 5.0);
                let dst = [panel[0] + 5.0, panel[1] + (34.0 - fh) * 0.5, fw, fh];
                super::bestiary_screen_draw::draw_tag_frame(r, lookups, &sheet, def.frame, dst, [1.0; 4]);
            }
            let label = crate::lang::text(def.key);
            let avail = panel[2] - 38.0 - 5.0; // PaddingLeft 38, PaddingRight 5 (`:74`/`:81`)
            let w = text::hud_text_width(r, lookups, &label, 0.8);
            let scale = if w > avail { 0.8 * avail / w } else { 0.8 };
            // `UIText.MinHeight` is the fixed `16 * textScale` box
            // (`UIText.cs:181-190`), and `VAlign = 0.5` centres it before
            // `DrawSelf` subtracts `2 * textScale` (`UIElement.cs:319-326`);
            // the `DynamicallyScaleDownToWidth` shrink only changes the DRAW
            // scale, not the seat (`UIText.cs:143-153`, `a11-best-05-3`).
            let lh = 16.0 * 0.8;
            // `FilterProviderInfoElement.cs:78` builds a `UIText` — the
            // shadowed DrawSelf (`UIText.cs:156-159`, c2410).
            shadowed_ui_text(
                r,
                lookups,
                panel[0] + 38.0,
                ty + (34.0 - lh) * 0.5 - 2.0 * 0.8, // `UIText.DrawSelf` (`:138`, K6-16)
                scale,
                [1.0; 4],
                &label,
            );
            if hit && super::in_rect(mouse, panel) {
                hovers.push(InfoHover::Text(label));
            }
        }
        InfoRow::Separator => {
            // `UIHorizontalSeparator`, `(89, 116, 213) * 0.9` (`:153-157`):
            // the `Separator1` 9-slice line through `Utils.DrawPanel(tex, 2, 0)`
            // (`:31-35`). `DrawSelf` floors `dimensions.Position()`
            // (`UIHorizontalSeparator.cs:34`), so a fractional row top (the
            // flavor's 12.8 px lines) snaps down. K6-14.
            super::panel::draw_horizontal_separator(
                r,
                lookups,
                content[0].floor(),
                ty.floor(),
                content[2],
                super::color::tint(super::color::mul([89, 116, 213, 255], 0.9)),
            );
        }
    }
}

/// One rarity star's destination rect (`NPCPortraitInfoElement.CreateStarsContainer`,
/// `:106-145`). `num = num2 = 14` (the star size), `num3 = -4`, so
/// `num4 = 14 + num3 = 10` is the pitch; `num8 = num4*min(5,5) - num3 = 54`
/// and `num9 = num4*ceil(5/5) - num3 = 14`. The container is `num8+2` wide
/// and `num9+2` tall (the `num7 = 1` border inset), and star `i` is placed
/// at `Left = 10*(i%5) - num8*0.5 + 7`, `Top = 10*(i/5) - num9*0.5 + 7`
/// with `HAlign/VAlign 0.5` — i.e. `10i + 1` from the container's left edge
/// (one row, +1 from the top). `origin` is the container's top-left
/// (`Left 10, Top 6` inside the provider's row element), so star 0 lands at
/// row +(11, 7); the card starts at row +4, so that is card +(7, 7) — the C#
/// appends the container as the portrait's **sibling**, not its child
/// (`NPCPortraitInfoElement.cs:85-93`). K6-4.
fn star_rect(origin: [f32; 2], i: usize) -> [f32; 4] {
    let num = 14.0;
    let num2 = 14.0;
    let num3 = -4.0;
    let num4 = num + num3; // 10
    let num6 = 5.0;
    let num8 = num4 * 5.0_f32.min(num6) - num3; // 54
    let num9 = num4 * (5.0_f32 / num6).ceil() - num3; // 14
    let container_w = num8 + 2.0; // `Width = num8 + num7*2`
    let container_h = num9 + 2.0; // `Height = num9 + num7*2`
    let left = num4 * (i % 5) as f32 - num8 * 0.5 + num * 0.5;
    let top = num4 * (i / 5) as f32 - num9 * 0.5 + num2 * 0.5;
    [
        origin[0] + left + container_w * 0.5 - num * 0.5,
        origin[1] + top + container_h * 0.5 - num2 * 0.5,
        num,
        num2,
    ]
}

/// `NPCPortraitInfoElement.CreateStarsContainer` (`:131-143`):
/// `Icon_Rank_Light` below the filled count, `Icon_Rank_Dim` at/above it.
/// The container's `(Left 10, Top 6)` offset is applied by the caller;
/// `origin` here is the container's top-left.
fn draw_stars(r: &mut SpriteRenderer, lookups: &Lookups, origin: [f32; 2], filled: i32) {
    // `NPCPortraitInfoElement.cs:131` builds the stars in a REVERSE loop
    // (`for (int num10 = num5 - 1; num10 >= 0; num10--)`), so child order is
    // [4,3,2,1,0] and star 0 is pushed LAST — it wins the 4 px overlap with
    // its right neighbour (`a11-best-06-1`).
    for i in (0..5usize).rev() {
        let sheet = if (i as i32) < filled {
            lookups.ui_bestiary_star_light
        } else {
            lookups.ui_bestiary_star_dim
        };
        let Some(sheet) = sheet else { continue };
        push_whole(r, lookups, &sheet, star_rect(origin, i), [1.0; 4]);
    }
}

/// `UIText`'s wrapped text (`UIText.cs:170-189` → `ChatManager.LayoutSnippets`
/// `:151-172` → `DynamicSpriteFont.CreateWrappedText` `:329-341`): the
/// ReLogic `WrappedTextBuilder` (`ui/text_wrap.rs`), run at `max_w` screen px
/// (the builder wants the width divided by `scale`, `DynamicSpriteFont.cs:326`).
/// The builder hard-breaks a word wider than the line and treats `\n` as a hard
/// break (`WrappedTextBuilder.cs:117-149`, `:155-168`). `LayoutSnippets` keeps
/// one row per `\n`-separated run but emits nothing for an empty tail, so a
/// trailing newline adds no row.
fn wrap_text(
    _r: &SpriteRenderer,
    lookups: &Lookups,
    text_in: &str,
    scale: f32,
    max_w: f32,
) -> Vec<String> {
    let wrapped = super::text_wrap::create_wrapped_text(
        lookups.ui_font.as_ref(),
        text_in,
        max_w / scale,
        crate::lang::active_culture(),
    );
    split_wrapped_lines(&wrapped)
}

/// The `LayoutSnippets` newline split (`ChatManager.cs:157-171`): one row per
/// non-empty `\n`-run, trailing empty rows dropped. A08-0278 — the C# emits
/// nothing for an empty tail AND nothing at all when every run is empty
/// (`""` / `"\n"`-only), so `GetStringSize.Y` is 0 and the wrapped panel is
/// just the 16 px bottom padding (`WrappedTextBottomPadding 20 * 0.8`).
fn split_wrapped_lines(wrapped: &str) -> Vec<String> {
    let mut lines: Vec<String> = wrapped.split('\n').map(str::to_string).collect();
    while lines.len() > 1 && lines.last().is_some_and(|line| line.is_empty()) {
        lines.pop();
    }
    if lines.iter().all(|line| line.is_empty()) {
        lines.clear();
    }
    lines
}

/// `NPCStatsReportInfoElement.ProvideUIElement`'s draw
/// (`NPCStatsReportInfoElement.cs:64-256`): the 2x2 icon grid with the
/// value texts right-aligned inside each icon (`HAlign 1`, `Left -10`,
/// scale 1), the coin separator + row when the value is positive
/// (denomination texts at scale 0.85, `Left -7`), and the four hover
/// tooltips (`ShowStats_Life/Attack/Defense/Knockback`, `:259-289`).
fn draw_stats_block(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    origin: [f32; 2],
    block_w: f32,
    stats: &crate::npc::EntryStats,
    known: bool,
    mouse: Vec2,
    hit: bool,
    hovers: &mut Vec<InfoHover>,
) {
    let masked = |v: String| if known { v } else { "???".to_string() };
    let icons = stats_grid_rects(origin);
    let sheets = [
        lookups.ui_bestiary_stat_hp,
        lookups.ui_bestiary_stat_attack,
        lookups.ui_bestiary_stat_defense,
        lookups.ui_bestiary_stat_knockback,
    ];
    let values = [
        masked(format!("{}", stats.hp)),
        masked(format!("{}", stats.damage)),
        masked(format!("{}", stats.defense)),
        knockback_label(stats.kb, known),
    ];
    // The hover labels (`:252-255` OnUpdate order: Attack, Defense, Life,
    // Knockback — the first hovered icon wins the MouseText).
    let hover_keys = [
        "BestiaryInfo.Life",
        "BestiaryInfo.Attack",
        "BestiaryInfo.Defense",
        "BestiaryInfo.Knockback",
    ];
    let mut hover: Option<&str> = None;
    for i in 0..4 {
        if let Some(sheet) = sheets[i] {
            push_whole(r, lookups, &sheet, icons[i], [1.0; 4]);
        }
        let w = text::hud_text_width(r, lookups, &values[i], 1.0);
        let p = stat_value_pos(icons[i], w, 1.0, -10.0); // `num5` (`:97`)
        // `NPCStatsReportInfoElement.cs:142-177` appends `UIText` labels —
        // shadowed DrawSelf (`UIText.cs:156-159`, c2410).
        shadowed_ui_text(r, lookups, p[0], p[1], 1.0, [1.0; 4], &values[i]);
        if hit && hover.is_none() && super::in_rect(mouse, icons[i]) {
            hover = Some(hover_keys[i]);
        }
    }
    // `int num7 = (int)this.MonetaryValue; if (num7 > 0)` (`:99,166`): the
    // gate truncates the float, so a sub-1 value draws no coin row.
    if (stats.value as i32) > 0 {
        // The coin separator (`:168-174`): a `UIHorizontalSeparator` at Top 70
        // (`num6 + num2*2`), `Width (0, 1)` — the block's full width — the
        // same `Separator1` 9-slice and `(89, 116, 213) * 0.9` the list
        // separators use. `DrawSelf` floors the position (`:34`).
        super::panel::draw_horizontal_separator(
            r,
            lookups,
            origin[0].floor(),
            (origin[1] + 70.0).floor(),
            block_w,
            super::color::tint(super::color::mul([89, 116, 213, 255], 0.9)),
        );
        let coins = coin_strings(stats.value, known);
        let rects = coin_row_rects(origin);
        let coin_sheets = [
            lookups.ui_bestiary_stat_platinum,
            lookups.ui_bestiary_stat_gold,
            lookups.ui_bestiary_stat_silver,
            lookups.ui_bestiary_stat_copper,
        ];
        for i in 0..4 {
            if coins[i] == "-" {
                continue; // `:199-214` — the icon only appends when shown
            }
            if let Some(sheet) = coin_sheets[i] {
                push_whole(r, lookups, &sheet, rects[i], [1.0; 4]);
            }
            let w = text::hud_text_width(r, lookups, &coins[i], 0.85);
            let p = stat_value_pos(rects[i], w, 0.85, -7.0); // `num12` (`:215`)
            // `NPCStatsReportInfoElement.cs:231-250` `UIText` labels (c2410).
            shadowed_ui_text(r, lookups, p[0], p[1], 0.85, [1.0; 4], &coins[i]);
        }
    }
    if let Some(key) = hover {
        hovers.push(InfoHover::Text(crate::lang::text(key)));
    }
}

/// `NPCKillCounterInfoElement.ProvideUIElement`'s draw
/// (`NPCKillCounterInfoElement.cs:54-87`): the `Stat_Panel` panel
/// (12/7 splices, bg `(43, 56, 101)`, border transparent), the item-321
/// grave icon at scale 0.8 in a 32x32 `UIItemIcon` (`HAlign 0`,
/// `Left -1`), the count text right-aligned at scale 0.85 (`Left -3`,
/// `PaddingRight 5`), and the "Slain" hover (`ShowDescription`, `:90-96`).
fn draw_kill_counter(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    content: [f32; 4],
    row_top: f32,
    count: &str,
    mouse: Vec2,
    hit: bool,
    hovers: &mut Vec<InfoHover>,
) {
    let panel = kill_counter_panel_rect(content, row_top);
    draw_stat_panel(r, lookups, panel, [43, 56, 101, 255]);
    // The grave icon (`:75-83`): `UIItemIcon` is a 32x32 box at HAlign 0,
    // Left -1 inside the panel; `DrawItemIcon` centres the item texture on
    // the box centre at `item.scale = 0.8` with the 32 px size limit.
    let icon_box = [panel[0] - 1.0, panel[1], 32.0, 32.0];
    let centre = (icon_box[0] + 16.0, icon_box[1] + 16.0);
    if let Some((uv, iw, ih)) = lookups.item_icon(321) {
        let longest = iw.max(ih);
        let limit = if longest > 32.0 { 32.0 / longest } else { 1.0 };
        let s = 0.8 * limit;
        let (w, h) = (iw * s, ih * s);
        r.push_ui_sprite([centre.0 - w * 0.5, centre.1 - h * 0.5], [w, h], uv, [1.0; 4]);
    }
    // The count (`:68-74`): HAlign 1 inside the panel's inner box
    // (PaddingRight 5), Left -3, VAlign 0.5, scale 0.85.
    let w = text::hud_text_width(r, lookups, count, 0.85);
    let inner_right = panel[0] + panel[2] - 5.0;
    let ty = panel[1] + (panel[3] - 16.0 * 0.85) * 0.5 - 2.0 * 0.85;
    // `NPCKillCounterInfoElement.cs:70-76` builds a `UIText` count (c2410).
    shadowed_ui_text(r, lookups, inner_right - w - 3.0, ty, 0.85, [1.0; 4], count);
    if hit && super::in_rect(mouse, panel) {
        hovers.push(InfoHover::Text(crate::lang::text("BestiaryInfo.Slain")));
    }
}

/// `Utils.Frame(horizontalFrames, verticalFrames, frameX, frameY)`
/// (`Utils.cs:1356-1363` / `:1381-1386`): `w = tex.Width / horizontalFrames`,
/// `h = tex.Height / verticalFrames`, rect `(w * frameX, h * frameY, w, h)`
/// in **integer** division (the same helper `ui::chrome::frame` ports). The
/// linear `frame` unpacks as `frameX = frame % frames_x`,
/// `frameY = frame / frames_x`, so a horizontal 2-frame strip
/// (`Images/UI/Bestiary`, `Images/UI/Emotes`) slices a **column** half:
/// `w / 2`, the full height. The old single-frame vertical slice read the
/// whole strip for frame 0 (both button frames squashed into the 30x30 box)
/// and one full sheet height past the sheet's bottom for the hover frame,
/// which is the squeezed-button half of `BUG_REPORT.md` §14.
fn sheet_frame_uv(
    sheet: &tr_render::SheetRect,
    atlas: (u32, u32),
    frames_x: usize,
    frames_y: usize,
    frame: usize,
) -> [f32; 4] {
    let cols = frames_x.max(1);
    let rows = frames_y.max(1);
    let w = sheet.width / cols as u32;
    let h = sheet.height / rows as u32;
    let x0 = sheet.x + (frame % cols) as u32 * w;
    let y0 = sheet.y + (frame / cols) as u32 * h;
    [
        x0 as f32 / atlas.0 as f32,
        y0 as f32 / atlas.1 as f32,
        (x0 + w) as f32 / atlas.0 as f32,
        (y0 + h) as f32 / atlas.1 as f32,
    ]
}

/// One frame of a multi-frame sheet drawn into `dst` — the atlas-space
/// source rect is the `(frames_x, frames_y, frame)` cell of the sheet
/// (`sheet_frame_uv`).
fn draw_sheet_frame(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    sheet: &tr_render::SheetRect,
    frames_x: usize,
    frames_y: usize,
    frame: usize,
    dst: [f32; 4],
    tint: [f32; 4],
) {
    let uv = sheet_frame_uv(sheet, lookups.atlas_size, frames_x, frames_y, frame);
    r.push_ui_sprite([dst[0], dst[1]], [dst[2], dst[3]], uv, tint);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slice<'a>(src: &'a str, from: &str, to: &str) -> &'a str {
        let start = src.find(from).unwrap_or_else(|| panic!("missing {from}"));
        let rest = &src[start..];
        let end = rest.find(to).unwrap_or_else(|| panic!("missing {to}"));
        &rest[..end]
    }

    #[test]
    fn the_stat_panel_rides_the_ui_panel_12_7_nine_slice() {
        // `new UIPanel(Images/UI/Bestiary/Stat_Panel, null, 12, 7)`
        // (`NPCKillCounterInfoElement.cs:55`): `UIPanel.DrawPanel`
        // (`UIPanel.cs:50-66`) over the 31x31 sheet — point2 =
        // (x + w - 12, y + h - 12), edge w/h = size - 24, corners 12x12 with
        // src x/y 0 or 12 + 7 = 19, edges src (12, 0, 7, 12) / (12, 19, 7, 12) /
        // (0, 12, 12, 7) / (19, 12, 12, 7), centre src (12, 12, 7, 7).
        let rect = [100.0, 50.0, 234.0, 34.0];
        let (dst, src) = uistate::spliced_rects(rect, 12.0, 12.0, 12.0, 12.0, 31.0, 31.0);
        let ui_panel_dst = [
            [100.0, 50.0, 12.0, 12.0],
            [100.0 + 234.0 - 12.0, 50.0, 12.0, 12.0],
            [100.0, 50.0 + 34.0 - 12.0, 12.0, 12.0],
            [100.0 + 234.0 - 12.0, 50.0 + 34.0 - 12.0, 12.0, 12.0],
            [100.0 + 12.0, 50.0, 234.0 - 24.0, 12.0],
            [100.0 + 12.0, 50.0 + 34.0 - 12.0, 234.0 - 24.0, 12.0],
            [100.0, 50.0 + 12.0, 12.0, 34.0 - 24.0],
            [100.0 + 234.0 - 12.0, 50.0 + 12.0, 12.0, 34.0 - 24.0],
            [100.0 + 12.0, 50.0 + 12.0, 234.0 - 24.0, 34.0 - 24.0],
        ];
        let ui_panel_src = [
            [0.0, 0.0, 12.0, 12.0],
            [19.0, 0.0, 12.0, 12.0],
            [0.0, 19.0, 12.0, 12.0],
            [19.0, 19.0, 12.0, 12.0],
            [12.0, 0.0, 7.0, 12.0],
            [12.0, 19.0, 7.0, 12.0],
            [0.0, 12.0, 12.0, 7.0],
            [19.0, 12.0, 12.0, 7.0],
            [12.0, 12.0, 7.0, 7.0],
        ];
        // `spliced_rects` order: TL, top, TR, left, centre, right, BL, bottom, BR.
        let order = [0usize, 2, 6, 8, 1, 7, 3, 5, 4];
        for (i, &j) in order.iter().enumerate() {
            assert_eq!(dst[j], ui_panel_dst[i], "dst {i}");
            assert_eq!(src[j], ui_panel_src[i], "src {i}");
        }
    }

    #[test]
    fn the_page_offset_multiplies_the_capacity() {
        // `OffsetLibraryByPages` (`UIBestiaryEntryGrid.cs:103-107`) +
        // `FixBestiaryRange` (`:116-123`): 2 pages of 20 over 55 entries
        // clamps to 35 (55 - 20), never past the last full page.
        assert_eq!(offset_library_by_pages(0, 2, 20, 55), 35);
        assert_eq!(offset_library_by_pages(10, -1, 20, 55), 0);
        // A roster smaller than a page pins to 0.
        assert_eq!(offset_library_by_pages(0, 3, 20, 5), 0);
    }

    #[test]
    fn the_fractional_cell_placement_centres_the_lattice() {
        // `FillBestiarySpaceWithEntries` (`:50-66`): a 200x150 rect fits
        // 2x2 cells; the fractional offsets centre the 144x144 lattice —
        // cell (0,0) at (28, 3), cell (1,1) at (100, 75).
        let rect = [0.0, 0.0, 200.0, 150.0];
        // `UIElement.GetDimensionsBasedOnParentDimensions` (`UIElement.cs:
        // 306-321`): `X = Left%*W + (W - 72)*HAlign`, so a 2x2 grid over
        // 200x150 puts cell 0 at 14/1.5 (the lattice is NOT pre-centred).
        assert_eq!(grid_cell_rect(&rect, 2, 2, 0, 0), [14.0, 1.5, 72.0, 72.0]);
        assert_eq!(grid_cell_rect(&rect, 2, 2, 1, 1), [114.0, 76.5, 72.0, 72.0]);
        // An exact-multiple rect matches the raw CELL lattice the draw uses.
        let rect = [10.0, 20.0, 144.0, 144.0];
        assert_eq!(grid_cell_rect(&rect, 2, 2, 1, 0), [82.0, 20.0, 72.0, 72.0]);
    }

    #[test]
    fn the_border_layers_swap_on_hover_and_drop_for_portraits() {
        // `MouseOver`/`MouseOut` (`UIBestiaryEntryButton.cs:150-169`).
        assert_eq!(entry_button_border_layers(false, false), (true, false));
        assert_eq!(entry_button_border_layers(true, false), (false, true));
        // The pretty-portrait ctor removes the overlay (`:93-96`).
        assert_eq!(entry_button_border_layers(false, true), (false, false));
        assert_eq!(entry_button_border_layers(true, true), (false, false));
    }

    #[test]
    fn the_background_pick_prefers_matched_providers() {
        // `TryGettingBackgroundImageProvider` (`:104-129`): the matched
        // provider with an image wins over an earlier unmatched one.
        let providers = [(false, true), (true, false), (true, true)];
        assert_eq!(pick_background_provider(&providers), Some(2));
        // No matched image: the first image in entry order (`:120-127`).
        assert_eq!(
            pick_background_provider(&[(false, false), (false, true)]),
            Some(1)
        );
        assert_eq!(
            pick_background_provider(&[(true, false), (false, false)]),
            None
        );
        assert_eq!(pick_background_provider(&[]), None);
    }

    #[test]
    fn the_display_index_is_the_first_info_element() {
        // `TryGettingDisplayIndex` (`:131-140`): FirstOrDefault over Info.
        assert_eq!(first_display_index(&[None, Some(7), Some(9)]), Some(7));
        assert_eq!(first_display_index(&[None, None]), None);
        assert_eq!(first_display_index(&[]), None);
    }

    #[test]
    fn the_icon_hover_and_walk_gates_follow_the_source() {
        // `UIBestiaryEntryIcon.cs:38`/`:52`: IsMouseHovering || ForceHover.
        assert!(icon_is_hovered(false, true));
        assert!(icon_is_hovered(true, false));
        assert!(!icon_is_hovered(false, false));
        // `UnlockableNPCEntryIcon.cs:100-109`: no Frame override + (portrait
        // or hovered) walks; a Frame override pins instead.
        assert!(icon_walks(None, false, true));
        assert!(icon_walks(None, true, false));
        assert!(!icon_walks(None, false, false));
        assert!(!icon_walks(Some(2), true, true));
    }

    #[test]
    fn the_info_page_scrollbar_box_and_attach_machine() {
        // `UIBestiaryEntryInfoPage.cs:47-52`: Height -20, VAlign 0.5,
        // HAlign 1, Left -6 inside the 230 px page.
        let page = [100.0, 50.0, 230.0, 400.0];
        assert_eq!(
            info_page_scrollbar_rect(page, 20.0),
            [304.0, 60.0, 20.0, 380.0]
        );
        // `UpdateScrollbar` (`:59-65`): ViewPosition -= wheel.
        assert_eq!(info_page_scroll(100.0, 120.0), -20.0);
        // `CheckScrollBar` (`:90-109`): `canScroll = true` (`:95`) forces the
        // attach — always attached, always shrunk by 20 (the detach arm is
        // dead in the source).
        assert_eq!(info_page_check_scrollbar(false), (true, -20.0));
        assert_eq!(info_page_check_scrollbar(true), (true, -20.0));
        // The ctor colours (`:33-34`) carry no opacity multiply.
        assert_eq!(
            info_page_colors(),
            ([89, 116, 213, 255], [73, 94, 171, 255])
        );
    }

    /// A08-0269 — `UIElement.cs:319-326` / `UIBestiaryEntryInfoPage.cs:49-52`:
    /// the scrollbar height `page[3] - 20` and the top strip's `24` ride the
    /// UIElement clamp `[0, parentH]` — a page shorter than 20 px collapses
    /// the scrollbar to height 0 at `page.y + page.h * 0.5`, not a negative
    /// height above the page.
    #[test]
    fn a08_0269_scrollbar_and_top_strip_clamp_height() {
        // Height 15 → Height (-20, 1) = -5 clamped to 0, VAlign 0.5 → +7.5.
        assert_eq!(
            info_page_scrollbar_rect([100.0, 50.0, 230.0, 15.0], 20.0),
            [304.0, 57.5, 20.0, 0.0]
        );
        assert_eq!(
            info_page_scrollbar_rect([100.0, 50.0, 230.0, 10.0], 20.0),
            [304.0, 55.0, 20.0, 0.0]
        );
        // Height 30 → 10 sits inside [0, 30], centred.
        assert_eq!(
            info_page_scrollbar_rect([100.0, 50.0, 230.0, 30.0], 20.0),
            [304.0, 60.0, 20.0, 10.0]
        );
        // Top strip: normal panel keeps 24; a panel whose inner height is
        // below 24 (`panel[3]=100` → inner panel 10 → padded inner -6)
        // collapses to 0 instead of overflowing to 24.
        assert_eq!(top_strip(&[0.0, 0.0, 800.0, 600.0])[3], 24.0);
        assert_eq!(top_strip(&[0.0, 0.0, 800.0, 100.0])[3], 0.0);
    }

    /// c2389 — `MakeExitButton` (`UIBestiaryTest.cs:378-379`) wires
    /// `FadedMouseOut` (`:471-475`): after the first hover-out the Back panel
    /// keeps `new Color(63, 82, 151) * 0.8f` = (50, 65, 120, 204) with the
    /// black border instead of the ctor's `*0.7`, because `BuildPage` runs
    /// once on the persistent `Main.BestiaryUI` (`Main.cs:6866`, `:81`).
    #[test]
    fn c2389_the_back_panel_hover_out_latch_sticks_the_08_background() {
        let mut ever_hovered = false;
        let idle = back_panel_style(&mut ever_hovered, false);
        assert_eq!(idle.bg, uistate::TEXT_PANEL_BG);
        assert_eq!(idle.border, uistate::TEXT_PANEL_BORDER);
        // First hover arms the latch (the hover frame itself is drawn by
        // `draw_text_panel`'s FadedMouseOver swap).
        let over = back_panel_style(&mut ever_hovered, true);
        assert!(ever_hovered);
        assert_eq!(over.bg, uistate::TEXT_PANEL_BG_AFTER_HOVER_OUT);
        // The first hover-out and every later idle frame keep the *0.8
        // FadedMouseOut restore.
        let after = back_panel_style(&mut ever_hovered, false);
        assert_eq!(after.bg, [50, 65, 120, 204]);
        assert_eq!(after.border, [0, 0, 0, 255]);
    }

    #[test]
    fn the_info_row_order_groups_by_category_then_priority() {
        // `AddInfoToList` (`:128-163`): categories ascending, priorities
        // descending within a group, separators between groups only.
        use BestiaryInfoElementKind as K;
        let elements = [
            (K::ItemDrop, 0.0, true),       // 0: ItemsFromDrops
            (K::NpcPortrait, 0.0, true),    // 1: Portrait
            (K::NpcStatsReport, 5.0, true), // 2: Stats, high priority
            (K::NpcKillCounter, 0.0, true), // 3: Stats, low priority
            (K::FlavorText, 0.0, false),    // 4: produced nothing - skipped
            (K::NamePlate, 0.0, true),      // 5: Nameplate
        ];
        let (order, separators) = info_page_row_order(&elements);
        // Nameplate(0) < Portrait(1) < Stats(3) < ItemsFromDrops(5).
        assert_eq!(order, vec![5, 1, 2, 3, 0]);
        // Separators after the first three groups, none after the last.
        assert_eq!(separators, vec![1, 2, 4]);
        // Ties keep entry order (stable OrderByDescending).
        let elements = [(K::ItemDrop, 1.0, true), (K::ItemDrop, 1.0, true)];
        assert_eq!(info_page_row_order(&elements).0, vec![0, 1]);
        // The category dispatch (`:174-201`).
        assert_eq!(
            bestiary_info_category(K::NpcKillCounter),
            BestiaryInfoCategory::Stats
        );
        assert_eq!(bestiary_info_category(K::Other), BestiaryInfoCategory::Misc);
    }

    #[test]
    fn the_filter_grid_pins_the_hard_overwritten_settings() {
        // `GetDisplaySettings` (`UIBestiaryFilteringOptionsGrid.cs:159-173`):
        // perRow 12 (the sqrt walk dead), offsets 6 (the centring dead).
        assert_eq!(filter_grid_display_settings(25), (12, 3, 6.0, 6.0));
        assert_eq!(filter_grid_display_settings(0), (12, 0, 6.0, 6.0));
        // `BuildContainer` (`:46-49`): 12*34+10 = 418 wide, rows*34+10.
        assert_eq!(filter_grid_container_size(25), [418.0, 112.0]);
        // Button 13 sits on row 1 (`:90-102`).
        assert_eq!(filter_button_top_left(0), [6.0, 6.0]);
        assert_eq!(filter_button_top_left(13), [40.0, 40.0]);
        // `UpdateButtonSelections` (`:175-190`).
        assert_eq!(
            filter_button_selection(true, 4),
            ([152, 175, 235, 255], 1.0, 4)
        );
        assert_eq!(
            filter_button_selection(false, 4),
            (uistate::INVENTORY_DEFAULT_COLOR, 0.7, -1)
        );
        // `GetIsFilterAvailableForEntries` (`:192-207`).
        assert!(filter_is_available(Some(true), &[]));
        assert!(!filter_is_available(Some(false), &[(true, true)]));
        assert!(filter_is_available(None, &[(false, true), (true, true)]));
        assert!(!filter_is_available(None, &[(true, false)]));
        // The unavailable button (`:118-146`): option -2, fade 0.5, the
        // shadow icon at White * 0.2 = (51, 51, 51, 51).
        assert_eq!(unavailable_filter_button(), (-2, 0.5, [51, 51, 51, 51]));
    }

    #[test]
    fn the_info_item_line_geometry_and_hover_pair() {
        // The ctor (`UIBestiaryInfoItemLine.cs:26-31`): Width -14, Left 5,
        // Height 32.
        let content = [100.0, 50.0, 200.0, 32.0];
        assert_eq!(info_item_line_rect(content), [105.0, 50.0, 186.0, 32.0]);
        // The locked icon at 0.55 scale, centred (`:36-55`): a 40x40 texture
        // draws 22x22 at the line's centre.
        let line = [105.0, 50.0, 186.0, 32.0];
        assert_eq!(
            info_item_locked_icon_rect(line, [40.0, 40.0]),
            [187.0, 55.0, 22.0, 22.0]
        );
        // The unlocked row's `UIItemIcon` (`:57-63`): a 32x32 box at HAlign 0,
        // Left 4 inside the row's 10 px padding — line.x + 14.
        assert_eq!(info_item_icon_rect(line), [119.0, 50.0, 32.0, 32.0]);
        // The rate's `UITextPanel` (`:66-75` + `TextDrawPosition`) is right
        // aligned inside the row: a 30 px string at scale 1 ends at
        // line.right - 22 = 269 and starts at y 50 + 8 - 2 = 56 (K6-3).
        let p = info_item_rate_pos(line, 30.0, 1.0);
        assert_eq!(p, [239.0, 56.0]);
        assert_eq!(p[0] + 30.0, line[0] + line[2] - 22.0);
        // The border pair (`:34`, `:158-167`).
        assert_eq!(info_item_line_border(false), [89, 116, 213, 255]);
        assert_eq!(
            info_item_line_border(true),
            uistate::FANCY_UI_FAT_BUTTON_MOUSE_OVER
        );
        // The tooltip gate (`:112-119`): locked lines never show it.
        assert!(info_item_shows_tooltip(true, false));
        assert!(!info_item_shows_tooltip(true, true));
        assert!(!info_item_shows_tooltip(false, false));
    }

    #[test]
    fn the_bestiary_notes_join_the_non_empty_conditions() {
        // `SetBestiaryNotesOnItemCache` (`:137-156`): null and whitespace
        // descriptions drop, the rest join with "\n".
        assert_eq!(
            bestiary_notes(&[Some("Expert only"), None, Some("  "), Some("Master only")]),
            "Expert only\nMaster only"
        );
        assert_eq!(bestiary_notes(&[]), "");
        assert_eq!(bestiary_notes(&[None, Some("")]), "");
    }

    #[test]
    fn the_info_line_measures_and_centres_its_text() {
        // `SetText` (`UIBestiaryInfoLine.cs:73-81`): (measured, 16) * scale,
        // MinWidth/Height add the padding pair.
        let (size, min_w, min_h) = info_line_text_size(100.0, 0.8, [2.0, 4.0, 2.0, 4.0]);
        assert_eq!(size, [80.0, 12.8]);
        assert_eq!(min_w, 84.0);
        assert_eq!(min_h, 20.8);
        // `DrawSelf` (`:83-90`): centred X, Y rides 2*scale up.
        let pos = info_line_text_pos([100.0, 50.0, 200.0, 20.0], [80.0, 12.8], 0.8);
        assert_eq!(pos, [160.0, 48.4]);
    }

    #[test]
    fn the_npc_portrait_card_pins_the_ctor_geometry() {
        // `UIBestiaryNPCEntryPortrait.cs:17-28`: 193x112, the 2 px inset box.
        assert_eq!(NPC_PORTRAIT_SIZE, [193.0, 112.0]);
        let card = [0.0, 0.0, 193.0, 112.0];
        assert_eq!(npc_portrait_inner(card), [2.0, 2.0, 189.0, 108.0]);
        let portrait = [63, 65, 151, 255];
        assert_eq!(
            npc_portrait_overlay_color(Some([1, 2, 3, 4]), portrait),
            [1, 2, 3, 4]
        );
        // The overlay fallback (`:53`): byte-space `Color.Lerp(White,
        // portraitColor, 0.5)` — (255+63)/2 = 159, (255+65)/2 = 160,
        // (255+151)/2 = 203.
        assert_eq!(
            npc_portrait_overlay_color(None, portrait),
            super::super::color::lerp([255, 255, 255, 255], portrait, 0.5)
        );
        assert_eq!(
            npc_portrait_overlay_color(None, portrait),
            [159, 160, 203, 255]
        );
        // c2388 — y = 1 is one of the 16/256 values where the vector-space
        // lerp comes back one ulp low: byte space (255+1)/2 = 128.
        assert_eq!(
            npc_portrait_overlay_color(None, [1, 255, 255, 255]),
            [128, 255, 255, 255]
        );
    }

    #[test]
    fn the_rarity_stars_sit_on_the_c_sharp_grid() {
        // `CreateStarsContainer` (`NPCPortraitInfoElement.cs:106-145`):
        // `num = num2 = 14`, `num3 = -4`, so `num4 = 10`, `num8 = 54`,
        // `num9 = 14`; the container is 56x16 at `Left 10, Top 6`. Star `i`
        // lands at `10i + 1` from the container's left and +1 from its top.
        // The container is a SIBLING of the portrait card (`Left 4`) on the
        // provider's row element (`:85-93`), so the origin is row + (10, 6):
        // star 0 = row +(11, 7) = card +(7, 7), not card +(11, 7). K6-4.
        let row = [100.0, 50.0];
        let container = [row[0] + 10.0, row[1] + 6.0];
        assert_eq!(star_rect(container, 0), [111.0, 57.0, 14.0, 14.0]);
        assert_eq!(star_rect(container, 4), [151.0, 57.0, 14.0, 14.0]);
        // Relative to the row the five stars run 11..65; the 56 px container
        // starts at +10, so each 14 px star is 1 px inside it.
        assert_eq!(star_rect(container, 0)[0] - row[0], 11.0);
        assert_eq!(star_rect(container, 4)[0] - row[0], 51.0);
        // The card at row +4, so star 0 is 7 px into it (the old card-relative
        // origin put it at card +11 = row +15, 4 px right of the C#).
        let card = [row[0] + 4.0, row[1]];
        assert_eq!(star_rect(container, 0)[0] - card[0], 7.0);
    }

    #[test]
    fn the_sort_grid_lays_out_the_visible_steps() {
        // `BuildGrid` (`UIBestiarySortingOptionsGrid.cs:37-74`): 126 wide,
        // count*28+8 tall, buttons 114x26 at Top 5+28n, HAlign 0.5.
        assert_eq!(sort_grid_container_size(4), [126.0, 120.0]);
        let container = [100.0, 50.0, 126.0, 120.0];
        assert_eq!(sort_button_rect(container, 0), [106.0, 55.0, 114.0, 26.0]);
        assert_eq!(sort_button_rect(container, 2), [106.0, 111.0, 114.0, 26.0]);
        // `ClickOption` (`:89-115`): re-click falls back to the default.
        assert_eq!(sort_click_option(3, 3, 0), 0);
        assert_eq!(sort_click_option(2, 3, 0), 2);
        // The colour pair is the filtering grid's shared walk (`:100-107`).
        assert_eq!(sort_button_colors(true), ([152, 175, 235, 255], 1.0));
        assert_eq!(
            sort_button_colors(false),
            (uistate::INVENTORY_DEFAULT_COLOR, 0.7)
        );
        // `GetEntriesToShow` (`:117-122`): one column.
        assert_eq!(sort_grid_entries_to_show(4), (1, 4, 4));
    }

    #[test]
    fn dw_3_1_panel_rect_is_the_c_sharp_container() {
        // `UIBestiaryTest.cs:71-79` at the 1600x900 reference: width 0.875*1600
        // capped to 900, centred; Top 180; Height = screenH - 220 = 680, so the
        // panel ends at 860 (screenH - 40).
        let p = panel_rect(Vec2::new(1600.0, 900.0));
        assert_eq!(p, [350.0, 180.0, 900.0, 680.0]);
        // 1280x720: the same cap, height 720 - 220 = 500.
        let p = panel_rect(Vec2::new(1280.0, 720.0));
        assert_eq!(p, [190.0, 180.0, 900.0, 500.0]);
        // A narrow screen clamps to `MinWidth` 700 (`:73`, 600 + 100) — not the
        // old hand-written 560 floor.
        let p = panel_rect(Vec2::new(640.0, 480.0));
        assert_eq!(p[2], 700.0);
        // The Back panel still sits inside the container.
        let back = back_rect(&p);
        assert!(back[1] + back[3] <= p[1] + p[3]);
    }

    #[test]
    fn c2386_inner_heights_clamp_to_the_parent_instead_of_going_negative() {
        // c2386 — `UIElement.GetDimensionsBasedOnParentDimensions`
        // (`UIElement.cs:317-322`): `result.Height = MathHelper.Clamp(
        // Height.GetValue(parentH), MinHeight.GetValue(parentH),
        // MaxHeight.GetValue(parentH))`; `MinHeight` is `StyleDimension.Empty`
        // = 0 (`UIElement.cs:39`) and `MaxHeight` is `StyleDimension.Fill` =
        // the parent height (`:35`). Derived heights therefore floor at 0 and
        // cap at the parent, the same clamp `uistate::resolve` applies
        // (`uistate.rs:219-220`).
        // Normal screen: unchanged.
        let p = panel_rect(Vec2::new(1280.0, 720.0));
        let inner = inner_panel(&p);
        assert_eq!(inner[3], 500.0 - 90.0);
        let pin = panel_inner(&p);
        assert_eq!(pin[3], 500.0 - 90.0 - 16.0);
        let mid = middle_rect(&p);
        assert_eq!(mid[3], pin[3] - 24.0 - 6.0 - 20.0);
        let space = bestiary_space(&p);
        assert_eq!(space[3], mid[3] - 4.0);
        assert_eq!(info_page_rect(&p)[3], mid[3]);
        // A 150 px panel: inner 150-90 = 60, padded inner 60-16 = 44; the
        // middle's 44-50 = -6 clamps to 0 and the space's -4 clamps to 0 too.
        let small = [0.0, 0.0, 700.0, 150.0];
        assert_eq!(inner_panel(&small)[3], 60.0);
        let mid = middle_rect(&small);
        assert_eq!(mid[3], 0.0);
        assert_eq!(mid[1], 8.0 + 44.0 - 20.0);
        let space = bestiary_space(&small);
        assert_eq!(space[3], 0.0);
        assert_eq!(space[1], mid[1]);
        assert_eq!(info_page_rect(&small)[3], 0.0);
        // A 80 px panel: 80-90 = -10 clamps to 0 before the padding.
        let tiny = [0.0, 0.0, 700.0, 80.0];
        assert_eq!(inner_panel(&tiny)[3], 0.0);
        assert_eq!(middle_rect(&tiny)[3], 0.0);
        assert_eq!(bestiary_space(&tiny)[3], 0.0);
        assert_eq!(info_page_rect(&tiny)[3], 0.0);
        // A screen shorter than the 220 px top offset: the outer container
        // itself clamps to 0 (MinHeight 0 / MaxHeight = screen height), so
        // every derived height is 0 rather than negative.
        let p = panel_rect(Vec2::new(640.0, 200.0));
        assert_eq!(p[3], 0.0);
        assert_eq!(inner_panel(&p)[3], 0.0);
        assert_eq!(middle_rect(&p)[3], 0.0);
        assert_eq!(bestiary_space(&p)[3], 0.0);
        assert_eq!(info_page_rect(&p)[3], 0.0);
    }

    #[test]
    fn the_grid_indexes_match_the_layout() {
        // A 1280x720 screen: the panel is 900 wide (0.875*1280 = 1120 capped);
        // the bestiary space fits 8x4 = 32 cells and the roster PAGES
        // (`OffsetLibraryByPages`), it no longer grows its rows.
        let screen = Vec2::new(1280.0, 720.0);
        let panel = panel_rect(screen);
        assert_eq!(panel[2], 900.0);
        let rect = bestiary_space(&panel);
        let (cols, rows) = grid_metrics(&rect);
        assert_eq!((cols, rows), (8, 4));
        assert_eq!([rect[2], rect[3]], [634.0, 340.0], "the 1280x720 space");
        // K6-1: `FillBestiarySpaceWithEntries` spreads the 72x72 buttons over
        // the whole space (`Left = k/cols - 0.5 + 0.5/cols`), so the first cell
        // sits 3.625 px in and the last column ends 558.375 px along (its right
        // edge 3.625 px short of the space, not 58 px short like the raw
        // lattice). Rows use the same fractional rule (+6.5 at row 0).
        let cell0 = grid_cell_rect(&rect, cols, rows, 0, 0);
        let cell7 = grid_cell_rect(&rect, cols, rows, 7, 0);
        assert_eq!(cell0, [rect[0] + 3.625, rect[1] + 6.5, CELL, CELL]);
        assert_eq!(cell7[0], rect[0] + 558.375);
        // The hit test follows the drawn cells: the last column's centre maps
        // to slot 7, and the gap between the spread columns 6 and 7 is dead
        // (C# `GetElementAt` finds no button there).
        let first_y = cell0[1] + CELL * 0.5;
        assert_eq!(
            grid_slot_at(screen, Vec2::new(cell0[0] + CELL * 0.5, first_y)),
            Some(0)
        );
        assert_eq!(
            grid_slot_at(screen, Vec2::new(cell7[0] + CELL * 0.5, first_y)),
            Some(7)
        );
        assert_eq!(
            grid_slot_at(screen, Vec2::new(rect[0] + 554.75, first_y)),
            None,
            "the 7.25 px inter-cell gap hits no card"
        );
        // Past the space's right edge: no slot (the info page's column).
        assert_eq!(
            grid_slot_at(screen, Vec2::new(rect[0] + rect[2] + 6.0, first_y)),
            None
        );
        // The Back panel sits inside the container above the bottom edge.
        let back = back_rect(&panel);
        assert!(back[1] + back[3] <= panel[1] + panel[3]);
        assert!(back_hit(screen, Vec2::new(back[0] + 10.0, back[1] + 10.0)));
        // The inventory button's hover rect matches the vanilla constants.
        assert!(button_hit(Vec2::new(498.0, 278.0), false, false));
        assert!(!button_hit(Vec2::new(490.0, 278.0), false, false));
    }

    #[test]
    fn the_back_panel_is_half_the_container_minus_ten() {
        // `Width = FromPixelsAndPercent(-10, 0.5)` with `HAlign 0.5`
        // (`UIBestiaryTest.cs:364-373`) — K6-18. At a 900 px panel: 440 wide,
        // x = 190 + (900 - 440) / 2 = 420 (the port used to be 445 at 417.5).
        let panel = [190.0, 180.0, 900.0, 500.0];
        let back = back_rect(&panel);
        assert_eq!(back, [420.0, 605.0, 440.0, 50.0]);
        // A narrow 700 px panel: 340 wide, x = 0 + (700 - 340) / 2 = 180.
        let back = back_rect(&[0.0, 0.0, 700.0, 480.0]);
        assert_eq!([back[0], back[2]], [180.0, 340.0]);
    }

    /// K1-24: both inventory buttons test the rect with XNA
    /// `Rectangle.Contains` (`Main.cs:43581`, `:43526`) — half-open, so the
    /// right/bottom edge pixels belong to neither button (the old inclusive
    /// edges made them 1 px larger than vanilla).
    #[test]
    fn the_inventory_buttons_use_half_open_edges() {
        // Bestiary [498, 278, 30, 30] → x 498..528, y 278..308.
        assert!(button_hit(Vec2::new(498.0, 278.0), false, false));
        assert!(button_hit(Vec2::new(527.99, 307.99), false, false));
        assert!(
            !button_hit(Vec2::new(528.0, 290.0), false, false),
            "right edge excluded"
        );
        assert!(
            !button_hit(Vec2::new(510.0, 308.0), false, false),
            "bottom edge excluded"
        );
        assert!(!button_hit(Vec2::new(497.99, 290.0), false, false));
        // Emote [534, 278, 30, 30] → x 534..564, y 278..308.
        assert!(emote_button_hit(Vec2::new(534.0, 278.0), false, false));
        assert!(emote_button_hit(Vec2::new(563.99, 307.99), false, false));
        assert!(
            !emote_button_hit(Vec2::new(564.0, 290.0), false, false),
            "right edge excluded"
        );
        assert!(
            !emote_button_hit(Vec2::new(540.0, 308.0), false, false),
            "bottom edge excluded"
        );
        // The 6 px gutter: x=528 is the bestiary button's excluded right
        // edge and left of the emote box.
        assert!(!button_hit(Vec2::new(528.0, 290.0), false, false));
        assert!(!emote_button_hit(Vec2::new(528.0, 290.0), false, false));
        assert!(emote_button_hit(Vec2::new(534.0, 290.0), false, false));
    }

    #[test]
    fn every_bestiary_sheet_slot_opens_its_page_without_panicking() {
        // §15: the 441-entry loop over `BESTIARY_NPC_SHEET_IDS` — one open
        // page per row of the runtime table. The Solar Selenian arm used to
        // read `bestiary_npc_sheets[174]`, one past the then-174-entry table
        // (`assets.rs`'s `[u16; 174]`), and panicked the page; every arm now
        // derives its sheet from the entry's own vanilla `net_id` through
        // `Lookups::bestiary_sheet_index` (the helper at `assets.rs:5085`).
        let lk = full_bestiary_lookups();
        assert_eq!(
            lk.bestiary_npc_sheets.len(),
            crate::assets::BESTIARY_NPC_SHEET_IDS.len()
        );
        for &net_id in crate::assets::BESTIARY_NPC_SHEET_IDS.iter() {
            let slot = lk
                .bestiary_sheet_index(net_id)
                .unwrap_or_else(|| panic!("net {net_id} resolves no sheet slot"));
            assert!(
                slot < crate::assets::BESTIARY_NPC_SHEET_IDS.len(),
                "slot {slot} for net {net_id} must be inside the table"
            );
            // `NPCID.SolarSolenian` = 419 (`NPCID.cs:11909`) — the arm whose
            // page panicked. Its derived slot must be a real row, not the
            // one-past-the-end 174 the literal read.
            if net_id == 419 {
                assert_eq!(slot, 98);
                assert!(slot + 1 < crate::assets::BESTIARY_NPC_SHEET_IDS.len());
            }
            // The catalog may not carry an entry for every sheet (the port
            // registers only part of the vanilla NPC set); where it does, the
            // page's portrait arm (the one that indexed the vec directly)
            // must resolve and produce sane frame metrics.
            if let Some(entry) = crate::bestiary::ENTRIES
                .iter()
                .find(|e| e.net_id == net_id as i32)
            {
                assert!(entry_sheet(&lk, entry).is_some(), "net {net_id} sheet");
                let (_sheet_i, frame_h, w, h, tint) = portrait_data(entry, &lk);
                assert!(
                    frame_h > 0.0 && w > 0.0 && h > 0.0,
                    "net {net_id} portrait {frame_h} x {w} x {h}"
                );
                assert!(tint.iter().all(|c| c.is_finite()), "net {net_id} tint");
            }
        }
    }

    #[test]
    fn the_solar_selenian_page_resolves_its_own_sheet() {
        // The Solar Selenian (`NPCID.SolarSolenian` = 419, `NPCID.cs:11909`;
        // the port's `credit_id: "SolarSelenian"`, `bestiary.rs:1238`) opens
        // through the derived helper. `NPC.SetFrameSize` (`NPC.cs:67530`):
        // `frame = new Rectangle(0, 0, TextureAssets.Npc[type].Width(),
        // TextureAssets.Npc[type].Height() / Main.npcFrameCount[type])`;
        // `Main.npcFrameCount[419] = 17` and the real `NPC_419.xnb` is
        // 76x1224, so the frame is 76x72 (c2399 — the old 8-row / 22-px
        // literals gave 22x56; broken witness corrected to the C# truth).
        let mut lk = full_bestiary_lookups();
        let entry = crate::bestiary::ENTRIES
            .iter()
            .find(|e| e.net_id == 419)
            .expect("the Selenian bestiary entry");
        let slot = lk
            .bestiary_sheet_index(419)
            .expect("the Selenian's sheet slot");
        lk.bestiary_npc_sheets[slot] = Some(tr_render::SheetRect {
            x: 0,
            y: 0,
            width: 76,
            height: 1224,
            plain_frame: (0, 0),
        });
        let sheet = entry_sheet(&lk, entry).expect("the Selenian's own sheet");
        assert_eq!((sheet.width, sheet.height), (76, 1224));
        let (_sheet_i, frame_h, w, h, _tint) = portrait_data(entry, &lk);
        assert_eq!((frame_h, w, h), (72.0, 76.0, 72.0));
    }

    /// fix15 H34 follow-up — the Lunatic Cultist's bestiary card resolves
    /// its OWN NPC_439 slot and the C# portrait row: 46x1024 (sixteen
    /// 46x64 frames), `NPCID.Sets.NPCBestiaryDrawOffset[439]` scale 1 with
    /// Velocity 1 and no frame override (`NPCID.cs:8729-8735`), noGravity
    /// so the icon centres on the box (`UnlockableNPCEntryIcon.cs:112-123`).
    #[test]
    fn the_cultist_portrait_uses_npc_439_and_the_csharp_frame() {
        let mut lk = Lookups::default();
        lk.atlas_size = (8192, 8192);
        lk.bestiary_npc_sheets = crate::assets::BESTIARY_NPC_SHEET_IDS
            .iter()
            .map(|&id| {
                let (w, h) = if id == 439 { (46, 1024) } else { (22, 8 * 56) };
                Some(tr_render::SheetRect {
                    x: 0,
                    y: 0,
                    width: w,
                    height: h,
                    plain_frame: (0, 0),
                })
            })
            .collect();
        let entry = crate::bestiary::ENTRIES
            .iter()
            .find(|e| e.net_id == 439)
            .expect("the cultist bestiary entry");
        // `NPCID.CultistBoss = 439` (`ID/NPCID.cs:11947`) is the Lunatic
        // Cultist. The port table puts it at positive-roster slot 364
        // (`assets.rs` pins `BESTIARY_NPC_SHEET_IDS[364] == 439`); the 172
        // appended rows follow it, so the table's `len() - 1` is the appended
        // tail, not this slot.
        assert_eq!(lk.bestiary_sheet_index(439), Some(364));
        let sheet = entry_sheet(&lk, entry).expect("the NPC_439 sheet");
        assert_eq!((sheet.width, sheet.height), (46, 1024));
        // The portrait arm: frame height 1024/16 = 64, frame width 46.
        let (_sheet_i, frame_h, w, h, _tint) = portrait_data(entry, &lk);
        assert_eq!((frame_h, w, h), (64.0, 46.0, 64.0));
        // The C# draw modifiers: scale 1, no Frame override (the dummy
        // `FindFrame` rest row 4, `NPC.cs:72963-72978`), centred (noGravity).
        let mods = crate::ui::bestiary_draw_offsets::get(439).expect("the 439 row");
        assert_eq!((mods.scale, mods.frame, mods.rotation), (1.0, None, 0.0));
        assert_eq!(mods.velocity, 1.0);
        assert!(crate::ui::bestiary_draw_offsets::no_gravity(439));
        let iconbox = [0.0, 0.0, 68.0, 68.0];
        let ([_x, _y], scale, frame) =
            portrait_layout(439, true, w, h, iconbox, true);
        assert_eq!((scale, frame), (1.0, 4));
    }

    #[test]
    fn every_catalog_entry_survives_the_portrait_arm() {
        // The other direction: every entry in the catalog resolves without an
        // out-of-range index. The nine slime variants' NEGATIVE net ids map
        // through `NPCID.FromNetId` (`ID/NPCID.cs:10451-10460`, `:12478-12485`):
        // -1/-2 ride the Corrupt Slime's sheet (81), -3..=-10 the base Slime's
        // (1), so they DO get a portrait (`assets::bestiary_sheet_index`
        // unwinds the two's-complement `net_id as u16`; a11-best-02-4).
        let lk = full_bestiary_lookups();
        for (negative, base) in [
            (u16::MAX, 81u16),     // -1
            (u16::MAX - 1, 81),    // -2
            (0xFFF6, 1),           // -10
            (0xFFFD, 1),           // -3
        ] {
            assert_eq!(
                lk.bestiary_sheet_index(negative),
                lk.bestiary_sheet_index(base),
                "net {negative} must ride the base {base} sheet"
            );
        }
        for entry in crate::bestiary::ENTRIES.iter() {
            let (_sheet_i, frame_h, w, h, tint) = portrait_data(entry, &lk);
            assert!(
                frame_h > 0.0 && w > 0.0 && h > 0.0,
                "{} portrait",
                entry.name
            );
            assert!(tint.iter().all(|c| c.is_finite()), "{} tint", entry.name);
            if entry.net_id < 0 {
                // The slime variants keep their portrait through the FromNetId
                // remap (no more blank `Slot_Back`).
                assert!(
                    entry_sheet(&lk, entry).is_some(),
                    "{} negative net id must resolve a base sheet",
                    entry.name
                );
            }
            if entry.net_id >= 0 {
                // A positive net id resolves a sheet exactly when it is one of
                // the table's 441 rows (the table drives `bestiary_sheet_index`).
                let tabled = crate::assets::BESTIARY_NPC_SHEET_IDS.contains(&(entry.net_id as u16));
                assert_eq!(entry_sheet(&lk, entry).is_some(), tabled, "{}", entry.name);
            }
        }
    }

    #[test]
    fn portrait_source_rect_is_one_animation_frame() {
        // `UnlockableNPCEntryIcon.Draw` (`UnlockableNPCEntryIcon.cs:194-207`)
        // draws the NPC's single `npc.frame`, not the whole animation sheet.
        // An 8-row strip at frame height 56 must slice to 8 rows, and frame
        // 0's source rect covers exactly the sheet's first 56 px.
        let sheet = tr_render::SheetRect {
            x: 100,
            y: 200,
            width: 22,
            height: 8 * 56,
            plain_frame: (0, 0),
        };
        assert_eq!(portrait_frames_y(sheet.height, 56.0), 8);
        // A single-frame sheet stays whole; a bad frame height falls back to 1.
        assert_eq!(portrait_frames_y(48, 48.0), 1);
        assert_eq!(portrait_frames_y(448, 0.0), 1);
        let uv = sheet_frame_uv(&sheet, (8192, 8192), 1, 8, 0);
        assert_eq!(
            uv,
            [
                100.0 / 8192.0,
                200.0 / 8192.0,
                122.0 / 8192.0,
                256.0 / 8192.0
            ]
        );
    }

    /// A08-0095 — `Main.cs:23609-23835`'s afterglow switch for the dummy.
    #[test]
    fn a08_0095_afterglow_dummy_params_match_the_csharp_switch() {
        let t = 0.3f32;
        let p = afterglow_dummy_params(541, t, 1.0).expect("541 afterglow");
        assert_eq!((p.num57, p.num59, p.num52), (4, 6.0, 0));
        let expect = ((t % 2.4) / 2.4 * std::f32::consts::TAU).cos() / 2.0 + 0.5;
        assert!((p.num58 - expect).abs() < 1e-6);
        let p521 = afterglow_dummy_params(521, t, 1.0).expect("521 afterglow");
        assert_eq!(
            (p521.num52, p521.num53, p521.num55, p521.value4),
            (10, 2, 10, 0.3)
        );
        assert_eq!((p521.num57, p521.materialised), (0, false));
        let p426 = afterglow_dummy_params(426, t, 1.0).expect("426 afterglow");
        assert_eq!(
            (p426.num52, p426.num53, p426.num55, p426.num57),
            (6, 2, 6, 4)
        );
        assert_eq!(p426.color10, [64, 224, 208, 255]);
        // 552-573 materialise override: num57 = 3, num58 = 1 (alpha-0 rings).
        for id in [552, 555, 561, 568, 570, 572] {
            let m = afterglow_dummy_params(id, t, 1.0).expect("materialise kind");
            assert_eq!(
                (m.num57, m.num58, m.num59, m.materialised),
                (3, 1.0, 8.0, true),
                "id {id}"
            );
        }
        assert!(afterglow_dummy_params(999, t, 1.0).is_none());
    }

    /// A08-0096 — `Main.cs:24014-24045`: Betsy's flipped origins/offsets.
    #[test]
    fn a08_0096_betsy_portrait_origins_flip_with_the_xor_effect() {
        let (b, back, front, off_b, off_f) = betsy_portrait_origins(190.0, 120.0, 300.0, true);
        assert_eq!(b, [39.5, 78.0]);
        assert_eq!(back, [104.0, 176.0]);
        assert_eq!(front, [85.0, 170.0]);
        assert_eq!(off_b, [-79.5, -26.0]);
        assert_eq!(off_f, [-20.5, -34.0]);
        let (b, back, front, off_b, off_f) = betsy_portrait_origins(190.0, 120.0, 300.0, false);
        assert_eq!(b, [150.5, 78.0]);
        assert_eq!((back, front), ([16.0, 176.0], [215.0, 170.0]));
        assert_eq!((off_b, off_f), ([79.5, -26.0], [20.5, -34.0]));
    }

    /// A08-0097 — `Main.cs:24108-24110`: Queen Slime's 2x16 cell with
    /// `Inflate(0, -2)` and the blob/crown per-row Y offsets.
    #[test]
    fn a08_0097_queen_slime_cell_inflate_and_layer_offsets() {
        let sheet = tr_render::SheetRect {
            x: 0,
            y: 0,
            width: 360,
            height: 1952,
            plain_frame: (0, 0),
        };
        let (uv, size, origin) = queen_slime_portrait_cell(&sheet, (8192, 8192), 0);
        assert_eq!(size, [180.0, 118.0]);
        assert_eq!(origin, [90.0, 118.0]);
        assert_eq!(uv[1], 2.0 / 8192.0);
        assert_eq!(uv[3], 120.0 / 8192.0);
        let (uv3, _, _) = queen_slime_portrait_cell(&sheet, (8192, 8192), 3);
        assert_eq!(uv3[1], 368.0 / 8192.0);
        // Cell 20 opens the 2x16 grid's second column: x = 180, y = 4*122+2.
        let (uv20, _, _) = queen_slime_portrait_cell(&sheet, (8192, 8192), 20);
        assert_eq!(uv20[0], 180.0 / 8192.0);
        assert_eq!(uv20[1], 490.0 / 8192.0);
        assert_eq!(queen_slime_blob_offset(6), -10.0);
        assert_eq!(queen_slime_crown_offset(6), 10.0);
        assert_eq!(queen_slime_blob_offset(5), 10.0);
        assert_eq!(queen_slime_crown_offset(5), 10.0);
        assert_eq!(queen_slime_blob_offset(22), -22.0);
        assert_eq!(queen_slime_crown_offset(22), -22.0);
        assert_eq!(queen_slime_blob_offset(0), 0.0);
        assert_eq!(queen_slime_crown_offset(0), 0.0);
    }

    /// A08-0098 — `Main.cs:24271-24282`: Ogre 5x10 grid cell and dir origin.
    #[test]
    fn a08_0098_ogre_cell_is_the_5x10_grid_with_dir_origin() {
        let sheet = tr_render::SheetRect {
            x: 0,
            y: 0,
            width: 1162,
            height: 1740,
            plain_frame: (0, 0),
        };
        let (uv, size, origin) = ogre_portrait_cell(&sheet, (8192, 8192), 1, -1);
        assert_eq!(size, [232.0, 174.0]);
        assert_eq!(origin, [138.0, 170.0]);
        assert_eq!(uv[1], 174.0 / 8192.0);
        assert_eq!(uv[3], 348.0 / 8192.0);
        let (uv11, _, origin_r) = ogre_portrait_cell(&sheet, (8192, 8192), 11, 1);
        assert_eq!(origin_r, [94.0, 170.0]);
        assert_eq!(uv11[0], 232.0 / 8192.0);
        assert_eq!(uv11[1], 174.0 / 8192.0);
    }

    /// A08-0099 — `Main.cs:27083-27269`: the Empress dummy's layers.
    #[test]
    fn a08_0099_empress_hallow_boss_dummy_layers() {
        use crate::render::empress_draw::{
            empress_half_size, hallow_boss_arm_draws, hallow_boss_arm_frame,
            hallow_boss_wing_frame,
        };
        assert_eq!(hallow_boss_arm_frame(0.0, 0.0, 0.0, false), (7, 1, 1));
        assert_eq!(
            hallow_boss_arm_draws(0.0, 0.0, 0.0, false),
            vec![(true, 1), (false, 1)]
        );
        assert_eq!(hallow_boss_wing_frame(0.0, 11), 0);
        assert_eq!(empress_half_size(166.0, 176.0, 1.0), [83.0, 88.0]);
        let arms = tr_render::SheetRect {
            x: 0,
            y: 0,
            width: 174,
            height: 1204,
            plain_frame: (0, 0),
        };
        assert_eq!(
            sheet_cell_uv(&arms, (8192, 8192), 1, 7, 0, 1).1,
            [174.0, 172.0]
        );
        let wings = tr_render::SheetRect {
            x: 0,
            y: 0,
            width: 195,
            height: 1221,
            plain_frame: (0, 0),
        };
        assert_eq!(
            sheet_cell_uv(&wings, (8192, 8192), 1, 11, 0, 0).1,
            [195.0, 111.0]
        );
    }

    /// A08-0100 — `Main.cs:27025-27081`: Faeling (677) 4x5 cell geometry,
    /// hue clock and the draw_portrait wiring.
    #[test]
    fn a08_0100_faeling_cells_hue_and_wiring() {
        let sheet = tr_render::SheetRect {
            x: 0,
            y: 0,
            width: 88,
            height: 110,
            plain_frame: (0, 0),
        };
        // `value.Frame(4, 5, col, row)` — integer 22x22 cells.
        let (uv, sz) = sheet_cell_uv(&sheet, (8192, 8192), 4, 5, 3, 1);
        assert_eq!(sz, [22.0, 22.0]);
        assert_eq!(
            uv,
            [
                66.0 / 8192.0,
                22.0 / 8192.0,
                88.0 / 8192.0,
                44.0 / 8192.0
            ]
        );
        // `num2 = (whoAmI * 0.11f + tve / 360f) % 1f` with whoAmI = 0.
        assert_eq!(faeling_hue(0.0), 0.0);
        assert!((faeling_hue(180.0) - 0.5).abs() < 1e-6);
        assert!(faeling_hue(360.0).abs() < 1e-6);
        // hslToRgb(num2, 1f, 0.65f) then `color.A /= 2` -> 127.
        let body = crate::ui::color::hsl_to_rgb(faeling_hue(0.0) as f64, 1.0, 0.65, 255);
        assert_eq!(body[0], 255);
        assert_eq!(body[3] / 2, 127);
        fn slice<'a>(src: &'a str, from: &str, to: &str) -> &'a str {
            let start = src.find(from).unwrap_or_else(|| panic!("missing {from}"));
            let rest = &src[start..];
            let end = rest.find(to).unwrap_or_else(|| panic!("missing {to}"));
            &rest[..end]
        }
        let src = include_str!("bestiary.rs");
        let arm = slice(src, "fn draw_faeling_portrait(", "/// A08-0101");
        assert!(arm.contains("sheet_cell_uv(sheet, lookups.atlas_size, 4, 5"));
        assert!(arm.contains("[1.0, 1.0, 1.0, 0.0]"));
        assert!(arm.contains("[1.0, 1.0, 1.0, 127.0 / 255.0]"));
        assert!(arm.contains("crate::ui::color::hsl_to_rgb(faeling_hue(tve)"));
        let draw = slice(src, "fn draw_portrait(", "/// The icon's horizontal flip");
        assert!(draw.contains("if entry.net_id == 677 {"));
        assert!(draw.contains("draw_faeling_portrait("));
    }

    /// A08-0101 — `Main.cs:24883-25065`: Duke Fishron / Sharkron trail fades
    /// and the centre-anchored draw-portrait routing.
    #[test]
    fn a08_0101_fishron_trail_fades_and_center_anchor() {
        let f370 = fishron_trail_fades(370);
        assert_eq!(f370.len(), 3);
        for (got, want) in f370.iter().zip([6.0f32 / 15.0, 4.0 / 15.0, 2.0 / 15.0]) {
            assert!((*got - want).abs() < 1e-6);
        }
        for id in [372, 373] {
            let f = fishron_trail_fades(id);
            assert_eq!(f.len(), 5);
            for (i, got) in f.iter().enumerate() {
                let want = (10 - (1 + 2 * i)) as f32 / 15.0;
                assert!((*got - want).abs() < 1e-6, "id {id} step {i}");
            }
        }
        let src = include_str!("bestiary.rs");
        assert!(src.contains(
            "afterglow || matches!(entry.net_id, 370 | 372 | 373 | 422 | 493 | 507 | 517)"
        ));
        assert!(src.contains(
            "draw_fishron_portrait(r, entry.net_id, [x, y], dw, dh, uv, rotation)"
        ));
    }

    /// A08-0102 — `Main.cs:24677-24793`: Lunar pillar glow-mask mapping and
    /// the additive copy radius.
    #[test]
    fn a08_0102_tower_glow_sheets_and_radius() {
        assert_eq!(tower_glow_sheet_name(493), "Glow_132");
        assert_eq!(tower_glow_sheet_name(507), "Glow_143");
        assert_eq!(tower_glow_sheet_name(422), "Glow_149");
        assert_eq!(tower_glow_sheet_name(517), "Glow_162");
        let len = (0.75f32).sqrt();
        for id in [422, 493, 507] {
            assert!((tower_glow_radius(id) - (4.0 + len * 4.0)).abs() < 1e-5);
        }
        assert!((tower_glow_radius(517) - (2.0 + len * 9.0)).abs() < 1e-5);
        let src = include_str!("bestiary.rs");
        assert!(src.contains(
            "draw_tower_portrait(r, lookups, entry.net_id, [x, y], dw, dh, frame, uv, rotation)"
        ));
    }

    /// A08-0103 — `Main.cs:25646-25679`: Martian Probe bar phase and overlays.
    #[test]
    fn a08_0103_probe_bar_phase_and_overlay_sheets() {
        let (n0, c0) = probe_bar_phase(0, 0.0);
        assert_eq!(n0, 1.0);
        assert_eq!(c0, [0.0, 0.0, 0.0, 0.0]);
        let (n1, c1) = probe_bar_phase(1, 0.0);
        assert!((n1 - 0.8).abs() < 1e-5);
        assert_eq!(c1[3], 0.0);
        assert!(c1[0] > 0.0 && c1[1] > c1[0] && c1[2] == c1[0]);
        let (n2, _) = probe_bar_phase(0, 2.0);
        assert!((n2 - 0.6).abs() < 1e-5);
        let src = include_str!("bestiary.rs");
        assert!(src.contains("lookups.glow_sheets.get(\"Extra_27\")"));
        assert!(src.contains("lookups.glow_sheets.get(\"Glow_100\")"));
        assert!(src.contains("lookups.glow_sheets.get(\"Extra_20\")"));
        assert!(src.contains("lookups.glow_sheets.get(\"Glow_101\")"));
        assert!(src.contains("if entry.net_id == 399 {"));
    }

    /// A08-0104 — `Main.cs:22977-23084`: the stalk-chain seed and chain sheets.
    #[test]
    fn a08_0104_stalk_chain_seed_and_wiring() {
        assert_eq!(stalk_chain_seed([100.0, 200.0], 0.0, 43), (106.0, 12.0));
        for id in [43, 56, 101, 175, 259, 260] {
            let seed = stalk_chain_seed([100.0, 200.0], 0.0, id);
            assert_eq!(seed, (106.0, 12.0), "id {id}");
        }
        assert_eq!(stalk_chain_seed([100.0, 200.0], 0.0, 370), (0.0, 0.0));
        let rot = std::f32::consts::PI * 3.0 / 4.0;
        assert_eq!(stalk_chain_seed([100.0, 200.0], rot, 101), (-65.0, 83.0));
        let src = include_str!("bestiary.rs");
        assert!(src.contains("draw_stalk_chains("));
        for name in [
            "Chain10", "Chain11", "Chain5", "Chain14", "Chain24", "Chain25", "Chain4",
        ] {
            assert!(src.contains(&format!("\"{name}\"")), "missing {name}");
        }
    }

    /// A08-0105 — `Main.cs:26664-26894`: the default-path GlowMask switch
    /// (via `npc_glow::body_glow_plan` + the 416 rider arm) is drawn after
    /// the body for the bestiary icon.
    #[test]
    fn a08_0105_portrait_glow_switch_uses_the_census_plan() {
        use crate::npc_glow::{NpcGlowGhosts, NpcGlowTint, body_glow_plan};
        let p = body_glow_plan(411, 0, 0).unwrap();
        assert_eq!((p.mask, p.tint), (136, NpcGlowTint::Grey128A0));
        assert_eq!(body_glow_plan(405, 0, 0).unwrap().mask, 141);
        assert_eq!(body_glow_plan(407, 0, 0).unwrap().tint, NpcGlowTint::Grey255A255);
        let p = body_glow_plan(418, 0, 0).unwrap();
        assert_eq!((p.ghosts, p.ghost_base), (NpcGlowGhosts::Velocity, 0.25));
        assert_eq!(body_glow_plan(344, 0, 0).unwrap().tint, NpcGlowTint::Grey200A100Half);
        assert_eq!(body_glow_plan(346, 0, 0).unwrap().ghosts, NpcGlowGhosts::UnitXBefore);
        assert_eq!(body_glow_plan(315, 0, 0).unwrap().tint, NpcGlowTint::Grey200A200);
        assert_eq!(body_glow_plan(518, 0, 0).unwrap().origin_x, -10.0);
        assert_eq!(body_glow_plan(533, 0, 0).unwrap().tint, NpcGlowTint::WhiteA100);
        assert_eq!(body_glow_plan(160, 0, 0).unwrap().mask, 166);
        assert_eq!(body_glow_plan(209, 0, 0).unwrap().mask, 167);
        // Dummy tints: alpha 0 -> the literal byte values.
        assert_eq!(portrait_glow_tint(NpcGlowTint::Grey128A0), [128.0 / 255.0, 128.0 / 255.0, 128.0 / 255.0, 0.0]);
        assert_eq!(portrait_glow_tint(NpcGlowTint::Grey200A100Half), [100.0 / 255.0, 100.0 / 255.0, 100.0 / 255.0, 50.0 / 255.0]);
        assert_eq!(portrait_glow_tint(NpcGlowTint::Turret387), [0.75; 4]);
        let src = include_str!("bestiary.rs");
        let draw = slice(src, "fn draw_portrait(", "/// The icon's horizontal flip");
        assert!(draw.contains("draw_portrait_overlays("));
        assert!(src.contains("body_glow_plan(net_id as u16, 0, 0)"));
        assert!(src.contains("npc_glow_sheet_name(156)"));
        assert!(src.contains("\"Glow_108\""));
    }

    /// A08-0106 — `Main.cs:23085-23092` / `:26143-26543`: the named-sheet
    /// overlays (Pumpking cloak/face, TreeFace, IceQueen, fireflies, EyeLaser,
    /// Probe, Brain Scrambler / Ray Gunner riders, Martian Walker, Extra[39]).
    #[test]
    fn a08_0106_portrait_named_overlays_are_wired() {
        let src = include_str!("bestiary.rs");
        let draw = slice(src, "fn draw_portrait(", "/// The icon's horizontal flip");
        assert!(draw.contains("if entry.net_id == 327 {"));
        assert!(draw.contains("draw_pumpking_cloak_pre("));
        for name in [
            "PumpkingCloak",
            "PumpkingFace",
            "TreeFace",
            "IceQueen",
            "Firefly",
            "LightningBug",
            "Eye_Laser",
            "Probe",
            "Extra_0",
            "Extra_1",
            "Extra_56",
            "Extra_39",
            "Glow_165",
        ] {
            assert!(src.contains(&format!("\"{name}\"")), "missing {name}");
        }
        for arm in [
            "if net_id == 139 {",
            "if net_id == 50 {",
            "if net_id == 327 || net_id == 325 {",
            "if net_id == 345 {",
            "if matches!(net_id, 355 | 358) {",
            "if matches!(net_id, 381 | 382) {",
            "if net_id == 520 {",
        ] {
            assert!(src.contains(arm), "missing arm {arm}");
        }
    }

    /// W4-d125 sheets phase: the Empress + Lacewing portraits ride the
    /// sheets' REAL dims (NPC_636 166x352 → 2 rows of 176; NPC_661 24x72 →
    /// 3 rows of 24 — `Main.npcFrameCount` `Main.cs:2047-2119`), frame width = sheet width
    /// (`SetFrameSize`'s `frame.Width = tex.Width()`).
    #[test]
    fn the_d125_portraits_ride_the_real_sheet_dims() {
        let mut lk = Lookups::default();
        lk.atlas_size = (8192, 8192);
        lk.bestiary_npc_sheets = crate::assets::BESTIARY_NPC_SHEET_IDS
            .iter()
            .map(|&id| {
                let (w, h) = match id {
                    636 => (166, 352),
                    661 => (24, 72),
                    _ => (22, 8 * 56),
                };
                Some(tr_render::SheetRect {
                    x: 0,
                    y: 0,
                    width: w,
                    height: h,
                    plain_frame: (0, 0),
                })
            })
            .collect();
        for (net, frame_h, w, kind) in [
            (636, 176.0, 166.0, NpcKind::EmpressOfLight),
            // c2407 — the roster row for net 661 carries
            // `kind: NpcKind::PrismaticLacewing` (`bestiary_roster.rs:535`);
            // the arm now matches both kinds and the frame is the sheet's
            // `24x72 / 3 -> 24x24` (`NPC.cs:67525-67533`, `Main.cs:2047-2119`).
            (661, 24.0, 24.0, NpcKind::PrismaticLacewing),
        ] {
            // 636 still lacks an `ENTRIES` row (`bestiary_data.rs:248`:
            // "no port entry yet"), so exercise the portrait arm with a
            // synthetic entry - the same `UnlockableNPCEntryIcon` ctor the
            // real row feeds. 661's kind is the real roster kind.
            let entry = crate::bestiary::BestiaryEntryDef {
                credit_id: "",
                net_id: net,
                kind,
                variant: None,
                quick_unlock: false,
                name: "",
            };
            let (_sheet_i, fh, pw, ph, _tint) = portrait_data(&entry, &lk);
            assert_eq!((fh, pw, ph), (frame_h, w, frame_h), "net {net} portrait");
        }
    }

    /// c2407 — the Prismatic Lacewing (661), Pufferfish (688) and Orca (692)
    /// roster rows carry the real kinds (`PrismaticLacewing`, `Pufferfish`,
    /// `Orca`): `portrait_data` must return `NPC.SetFrameSize`'s frame
    /// (`NPC.cs:67525-67533`, `NPC.cs:17828-17831`), not the 32x32 wildcard.
    /// The sheets are the measured retail strips: NPC_661 24x72 / 3 -> 24x24,
    /// NPC_688 46x252 / 6 -> 46x42, NPC_692 136x992 / 16 -> 136x62
    /// (`Main.cs:2047-2119`, `Main.cs:67525-67533`).
    #[test]
    fn c2407_the_lacewing_pufferfish_and_orca_portraits_follow_set_frame_size() {
        let mut lk = full_bestiary_lookups();
        let strips: &[(i32, u32, u32)] = &[(661, 24, 72), (688, 46, 252), (692, 136, 992)];
        for &(net, w, h) in strips {
            let slot = lk
                .bestiary_sheet_index(net as u16)
                .unwrap_or_else(|| panic!("net {net} has no sheet slot"));
            lk.bestiary_npc_sheets[slot] = Some(tr_render::SheetRect {
                x: 0,
                y: 0,
                width: w,
                height: h,
                plain_frame: (0, 0),
            });
        }
        for (net, want_w, want_h, want_kind) in [
            (661i32, 24.0f32, 24.0f32, NpcKind::PrismaticLacewing),
            (688, 46.0, 42.0, NpcKind::Pufferfish),
            (692, 136.0, 62.0, NpcKind::Orca),
        ] {
            let entry = crate::bestiary::ENTRIES
                .iter()
                .find(|e| e.net_id == net)
                .unwrap_or_else(|| panic!("net {net} roster entry"));
            assert_eq!(entry.kind, want_kind, "net {net} roster kind");
            let (_sheet_i, frame_h, w, h, _tint) = portrait_data(entry, &lk);
            assert_eq!(
                (frame_h, w, h),
                (want_h, want_w, want_h),
                "net {net} SetFrameSize portrait"
            );
        }
    }

    #[test]
    fn the_draw_offset_table_carries_the_vanilla_rows() {
        use super::super::bestiary_draw_offsets::get;
        // KingSlime (50): `Position (0, 90)`, `PortraitScale 1.1`,
        // `PortraitPositionYOverride 70` (`NPCID.cs:6153-6161`).
        let ks = get(50).expect("KingSlime row");
        assert_eq!(ks.position, [0.0, 90.0]);
        assert_eq!(ks.scale, 1.0);
        assert_eq!(ks.portrait_scale, Some(1.1));
        assert_eq!(ks.portrait_position_y_override, Some(70.0));
        // MoonLordCore (398): `Scale 0.4`, `PortraitScale 0.7`, the
        // dedicated portrait texture (`NPCID.cs:8448-8458`).
        let ml = get(398).expect("MoonLordCore row");
        assert_eq!(ml.scale, 0.4);
        assert_eq!(ml.portrait_scale, Some(0.7));
        assert_eq!(ml.position, [0.0, 5.0]);
        assert_eq!(ml.portrait_position_y_override, Some(0.0));
        assert_eq!(
            ml.custom_texture_path,
            Some("Images/UI/Bestiary/NPCs/NPC_398")
        );
        // The four towers at `Scale 0.4` (`NPCID.cs:8602-8611`,
        // `:9063-9072`, `:9165-9174`, `:9248-9257`).
        for id in [422, 493, 507, 517] {
            let t = get(id).unwrap_or_else(|| panic!("tower {id} row"));
            assert_eq!(t.scale, 0.4, "tower {id} scale");
            assert_eq!(t.position, [1.0, 44.0], "tower {id} position");
        }
        // An id without a row resolves `None` (the `TryGetValue` miss).
        assert!(get(1).is_none());
    }

    #[test]
    fn the_eye_of_cthulhu_icon_uses_frame_4() {
        // EoC (4): `Position (25, -30)`, `Rotation 0.7`, `Frame 4`
        // (`NPCID.cs:5849-5857`) - `frame.Y = frame.Height * 4`
        // (`UnlockableNPCEntryIcon.cs:105-109`). EoC sets `noGravity = true`
        // (`NPC.cs:8754`), so the icon CENTRES (`UpdatePosition`, `:112-118`).
        let iconbox = [100.0, 100.0, 68.0, 68.0];
        let ([x, y], scale, frame) = portrait_layout(4, true, 100.0, 110.0, iconbox, false);
        assert_eq!(frame, 4);
        assert_eq!(scale, 1.0);
        // Centred anchor + offset, floored (`UpdatePosition`, `:112-122`):
        // x = 100 + (68-100)/2 + 25 = 109; y = 100 + (68-110)/2 - 30 = 49.
        assert_eq!([x, y], [109.0, 49.0]);
        // The generated NO_GRAVITY table carries EoC (and the towers/MoonLord).
        assert!(super::super::bestiary_draw_offsets::no_gravity(4));
        assert!(super::super::bestiary_draw_offsets::no_gravity(398));
        assert!(super::super::bestiary_draw_offsets::no_gravity(422));
        // Demon Eye (2) does NOT set noGravity in SetDefaults -> bottom-anchor.
        assert!(!super::super::bestiary_draw_offsets::no_gravity(2));
        // Compound-arm floater (fireflies 583-585, `type == 583 || 584 || 585`).
        assert!(super::super::bestiary_draw_offsets::no_gravity(583));
        // Range-arm floater (`type >= 595 && type <= 601`).
        assert!(super::super::bestiary_draw_offsets::no_gravity(595));
        // AI-only non-floater: Hornet (48, aiStyle 14) sets noGravity only in
        // its runtime AI block, NOT SetDefaults -> bottom-anchor in the cache.
        assert!(!super::super::bestiary_draw_offsets::no_gravity(48));
    }

    #[test]
    fn portrait_scale_and_overrides_apply_per_mode() {
        // KingSlime's `PortraitScale 1.1` + `PortraitPositionYOverride 70`
        // apply only with `IsPortrait` (`UnlockableNPCEntryIcon.cs:56-59`,
        // `:70-73`); the grid icon keeps `Scale 1` and `Position (0, 90)`.
        let iconbox = [0.0, 0.0, 68.0, 68.0];
        let ([_, gy], gs, _) = portrait_layout(50, false, 174.0, 120.0, iconbox, false);
        assert_eq!(gs, 1.0);
        assert_eq!(gy, (68.0f32 - 120.0 - 8.0 + 90.0).floor()); // 30
        let ([_, py], ps, _) = portrait_layout(50, false, 174.0, 120.0, iconbox, true);
        assert_eq!(ps, 1.1);
        assert_eq!(py, (68.0f32 - 120.0 - 8.0 + 70.0).floor()); // 10
                                                             // MoonLordCore: grid 0.4, portrait 0.7 (`NPCID.cs:8448-8458`).
        let (_, gs, _) = portrait_layout(398, false, 46.0, 66.0, iconbox, false);
        let (_, ps, _) = portrait_layout(398, false, 46.0, 66.0, iconbox, true);
        assert_eq!((gs, ps), (0.4, 0.7));
        // An id with no row draws at scale 1, frame 0, no offset.
        let ([x, y], s, f) = portrait_layout(1, false, 32.0, 26.0, iconbox, false);
        assert_eq!((s, f), (1.0, 0));
        assert_eq!([x, y], [18.0, 34.0]); // 34-16, 68-26-8
    }

    /// c2392 — the `noGravity`/bottom anchor nudge reads `_npcCache.scale`,
    /// which `UnlockableNPCEntryIcon.Update` sets from the
    /// `NPCBestiaryDrawOffset` row's `Scale` (or `PortraitScale` for the
    /// portrait, `:55-59`) before `DrawNPCDirect`'s `NPCAddHeight` `num *
    /// scale` (`Main.cs:22606`) and `50 * scale` arms (`:23087-23089`).
    #[test]
    fn c2392_the_portrait_anchor_nudge_uses_the_resolved_icon_scale() {
        let iconbox = [0.0, 0.0, 68.0, 68.0];
        // Hellbat (60): SetDefaults scale 1.1, the row keeps Scale 1.0 ->
        // NPCAddHeight 10 * 1.0 = 10 (the old SetDefaults dummy gave 11).
        let (_, grid_scale, _) = portrait_layout(60, false, 32.0, 32.0, iconbox, false);
        assert_eq!(grid_scale, 1.0);
        assert_eq!(
            portrait_anchor_nudge(NpcKind::Hellbat, Some(grid_scale)),
            10.0
        );
        // Cursed Hammer (83): the row's Scale 0.9 on the grid icon ->
        // 20 * 0.9 = 18 (the old dummy gave 20 * 1.0 = 20); the portrait's
        // `PortraitScale` 1.0 keeps 20.
        let (_, grid_scale, _) = portrait_layout(83, false, 32.0, 32.0, iconbox, false);
        assert_eq!(grid_scale, 0.9);
        assert!(
            (portrait_anchor_nudge(NpcKind::CursedHammer, Some(grid_scale)) - 18.0).abs()
                < 1e-4
        );
        let (_, portrait_scale, _) = portrait_layout(83, false, 32.0, 32.0, iconbox, true);
        assert_eq!(portrait_scale, 1.0);
        assert_eq!(
            portrait_anchor_nudge(NpcKind::CursedHammer, Some(portrait_scale)),
            20.0
        );
        // Without a draw-offset row the cache keeps `SetDefaults`' scale
        // (`:52`): the Hellbat's 1.1 stands.
        assert!(
            (portrait_anchor_nudge(NpcKind::Hellbat, None) - 11.0).abs() < 1e-4
        );
    }

    /// c2390 — `noGravity` centres on `settings.iconbox.Center`, which is the
    /// XNA `Rectangle.Center` integer division `(X + Width/2, Y + Height/2)`
    /// (`UnlockableNPCEntryIcon.cs:116`), not the continuous `X + W/2`. With
    /// the 189 px info portrait inner box and an odd hitbox width the old
    /// formula floored one pixel right of the source.
    #[test]
    fn c2390_the_floater_centre_uses_the_integer_rectangle_center() {
        let iconbox = [100.0, 100.0, 189.0, 108.0];
        // EoC's real box is 100x110 (`NPC.cs:8743-8746`): Center = (100 + 94,
        // 100 + 54) = (194, 154); the Center setter subtracts (50, 55); EoC's
        // offset (25, -30); floor of (169, 69) -> (169, 69).
        let ([x, y], _, _) = portrait_layout(4, true, 100.0, 110.0, iconbox, false);
        assert_eq!([x, y], [169.0, 69.0]);
        // Synthetic odd-width case (not a real NPC box) exercising the integer
        // `Rectangle.Center` rounding: Center = (100 + 94, 100 + 54) =
        // (194, 154); the Center setter subtracts (50.5, 55); EoC's offset
        // (25, -30); floor of (168.5, 69) -> (168, 69).
        let ([x, y], _, _) = portrait_layout(4, true, 101.0, 110.0, iconbox, false);
        assert_eq!([x, y], [168.0, 69.0]);
        // Even widths keep the same result as before (100 + 34 - 50 + 25).
        let ([x, y], _, _) = portrait_layout(
            4,
            true,
            100.0,
            110.0,
            [100.0, 100.0, 68.0, 68.0],
            false,
        );
        assert_eq!([x, y], [109.0, 49.0]);
    }

    #[test]
    fn the_portrait_rows_bump_their_first_frame_only_in_portrait_mode() {
        // `AdjustSpecialSpawnRulesForVisuals` (`UnlockableNPCEntryIcon.cs:149-163`):
        // these ids draw row 1 for the portrait when `frame.Y == 0`; the grid
        // icon keeps row 0 (K6-23).
        let iconbox = [0.0, 0.0, 68.0, 68.0];
        for net in [299, 538, 539, 639, 640, 641, 642, 643, 644, 645] {
            let (_, _, grid_frame) = portrait_layout(net, false, 32.0, 26.0, iconbox, false);
            assert_eq!(grid_frame, 0, "net {net} grid frame");
            let (_, _, portrait_frame) = portrait_layout(net, false, 32.0, 26.0, iconbox, true);
            assert_eq!(portrait_frame, 1, "net {net} portrait frame");
        }
        // A row outside the list is untouched (the Blue Slime's frame 0).
        let (_, _, f) = portrait_layout(1, false, 32.0, 26.0, iconbox, true);
        assert_eq!(f, 0);
    }

    /// A08-0091 — `SimulateFirstHover` (`UnlockableNPCEntryIcon.cs:180-192`)
    /// runs one `FindFrame` at `velocity.X = direction * Velocity`, so the
    /// grid icon's rest row is the FindFrame result, not always row 0: the
    /// shared town/walker humanoids rest on row 2, the town pets row 1 (dog
    /// 638 row 9), Sharkron 372 row 1, Orca 692 wet row 8, Psycho 466 row 4.
    #[test]
    fn a08_0091_first_hover_rest_rows_follow_find_frame() {
        let iconbox = [0.0, 0.0, 68.0, 68.0];
        let frame = |net: i32| portrait_layout(net, false, 18.0, 40.0, iconbox, false).2;
        // Shared humanoid-group walkers (`NPC.cs:70474-70490`: num112 = num*2).
        for net in [17, 22, 78, 124, 441, 663] {
            assert_eq!(frame(net), 2, "net {net} humanoid rest row");
        }
        // Town pets / town slimes (`NPC.cs:70479-70486`: num112 = num).
        for net in [656, 670, 678, 684] {
            assert_eq!(frame(net), 1, "net {net} town-pet rest row");
        }
        assert_eq!(frame(638), 9, "Town Dog walk start row 9");
        assert_eq!(frame(372), 1, "Sharkron `frame.Y = num` (`NPC.cs:73087`)");
        // Orca 692: wet `case 692` flag3 adds npcFrameCount/2 = 8.
        assert_eq!(frame(692), 8, "Orca wet rest row");
        // Psycho 466: the C# dummy skips the stealth arm and walks row 4.
        assert_eq!(frame(466), 4, "Psycho dummy rest row");
        // Ids without a Velocity row keep the frame-0 rest; the explicit
        // Frame override (EoC 4) still wins.
        assert_eq!(frame(1), 0);
        assert_eq!(frame(4), 4);
        // The pre-existing explicit dummy rows are unchanged.
        assert_eq!(frame(85), 6);
        assert_eq!(frame(155), 3);
        assert_eq!(frame(439), 4);
    }

    /// A08-0092 — the residual SimulateFirstHover frame for humanoids and
    /// Deerclops is row 2 (`NPC.cs:70487-70490`, `:67713-67720`), in both
    /// the grid and the info-page portrait (`Velocity` = 1 / 2.5).
    #[test]
    fn a08_0092_humanoid_and_deerclops_rest_on_row_two() {
        let iconbox = [0.0, 0.0, 68.0, 68.0];
        for is_portrait in [false, true] {
            let (_, _, guide) = portrait_layout(22, false, 18.0, 40.0, iconbox, is_portrait);
            let (_, _, merchant) = portrait_layout(17, false, 18.0, 40.0, iconbox, is_portrait);
            let (_, _, deerclops) = portrait_layout(668, false, 80.0, 110.0, iconbox, is_portrait);
            assert_eq!(guide, 2, "Guide is_portrait={is_portrait}");
            assert_eq!(merchant, 2, "Merchant is_portrait={is_portrait}");
            assert_eq!(deerclops, 2, "Deerclops is_portrait={is_portrait}");
        }
    }

    /// A08-0093 — Deerclops 668 rests on FindFrame cell 2 (`NPC.cs:67713`),
    /// which `value.Frame(5, 5, frame.Y / 5, frame.Y % 5, 2, 2)`
    /// (`Main.cs:26936`) draws as grid column 0 / row 2 (source y 480).
    #[test]
    fn a08_0093_deerclops_rest_cell_is_column_0_row_2() {
        let iconbox = [0.0, 0.0, 68.0, 68.0];
        let (_, _, frame) = portrait_layout(668, false, 80.0, 110.0, iconbox, false);
        assert_eq!(frame, 2);
        let sheet = tr_render::SheetRect {
            x: 0,
            y: 0,
            width: 1090,
            height: 1200,
            plain_frame: (0, 0),
        };
        let (uv, size, _) = deerclops_portrait_cell(&sheet, (8192, 8192), frame, -1);
        assert_eq!(size, [220.0, 242.0]);
        assert_eq!(
            uv,
            [0.0, 480.0 / 8192.0, 220.0 / 8192.0, 722.0 / 8192.0]
        );
    }

    #[test]
    fn the_portrait_flip_follows_the_direction_chain() {
        // `SpriteDirection ?? Direction ?? -1 == 1` (`UnlockableNPCEntryIcon.cs:
        // 92-96`, `Main.cs:23124-23128`): the direction-only rows mirror too
        // (K6-23 review) — Duke Fishron 370, Cursed Skull 34/289, Drone 388,
        // Floater 420, Tumbleweed 546, the fairies 583-585, Dandelion 628.
        for net in [34, 289, 370, 388, 420, 546, 583, 584, 585, 628] {
            assert!(portrait_flip(net), "net {net} must flip");
        }
        // `SpriteDirection = -1` cancels even when a Direction row exists.
        for net in [472, 521] {
            assert!(!portrait_flip(net), "net {net} must not flip");
        }
        // No row / a plain row / SpriteDirection 1 rows.
        assert!(!portrait_flip(1));
        assert!(!portrait_flip(4));
        assert!(portrait_flip(390)); // sprite_direction: Some(1)
        assert!(portrait_flip(678));
    }

    /// K6-23 — `NPCBestiaryDrawOffset.IsWet` (`NPCID.cs:31`) flows to
    /// `npc.wet` (`UnlockableNPCEntryIcon.cs:65`, `:97`). Only the Orca
    /// (692) pairs the flag with a wet-draw arm (`Main.cs:23071-23074`):
    /// `num46` 10 dry / 6 wet, so the portrait rises 4 px. The Seahorse
    /// pair (626/627) checks `wet` but has no `IsWet` row; the rest of the
    /// `IsWet` set has no wet arm and must not move.
    #[test]
    fn k6_23_the_is_wet_flag_lifts_the_orca_portrait_only() {
        use super::super::bestiary_draw_offsets::get;
        // The thirteen `NPCBestiaryDrawOffset` rows with IsWet = true.
        for net in [55, 57, 58, 65, 102, 157, 241, 465, 592, 607, 615, 688, 692] {
            assert!(
                get(net).expect("an IsWet row").is_wet,
                "net {net} must carry IsWet"
            );
        }
        // The wet shift fires only for the Orca's wet draw arm.
        assert_eq!(bestiary_wet_y_shift(692, true), -4.0);
        assert_eq!(bestiary_wet_y_shift(692, false), 0.0);
        for net in [55, 57, 58, 65, 102, 157, 241, 465, 592, 607, 615, 688] {
            assert_eq!(bestiary_wet_y_shift(net, true), 0.0, "net {net}");
        }
        assert_eq!(bestiary_wet_y_shift(626, true), 0.0, "Seahorse dry row");
        // Orca 692 is a noGravity row: `UpdatePosition` centres it
        // (`UnlockableNPCEntryIcon.cs:112-118`), then the wet arm lifts 4.
        let iconbox = [0.0, 0.0, 68.0, 68.0];
        assert!(super::super::bestiary_draw_offsets::no_gravity(692));
        let ([_, y], _, _) = portrait_layout(692, true, 120.0, 34.0, iconbox, false);
        // Orca's SetDefaults box is 120x34 (`NPC.cs:17753-17757`):
        // (68 - 34)/2 + Position.Y(4) = 21, floored, then wet -4 = 17.
        assert_eq!(y, 17.0);
    }

    #[test]
    fn the_clip_rect_is_the_inner_68_box_inside_the_cell() {
        // `UIBestiaryEntryButton.cs:30-38`: the `OverflowHidden` container
        // is `Width/Height (-4, 1)` centred — the 68 px box inset 2 px per
        // side, fully inside the 72 px cell.
        let cell = [144.0, 216.0, CELL, CELL];
        let inner = inner_box(cell);
        assert_eq!(inner, [146.0, 218.0, 68.0, 68.0]);
        assert!(inner[0] >= cell[0] && inner[1] >= cell[1]);
        assert!(inner[0] + inner[2] <= cell[0] + cell[2]);
        assert!(inner[1] + inner[3] <= cell[1] + cell[3]);
        // The scissor stack intersects nested rects (`UIElement.cs:265-268`
        // via `ClipStack::push`, the stack behind `push_clip`) — the inner
        // box survives a full-screen clip and pops back to it.
        let mut stack = tr_render::ClipStack::new();
        stack.push([0.0, 0.0, 1600.0, 900.0]);
        stack.push(inner);
        assert_eq!(stack.current(), inner);
        stack.pop();
        assert_eq!(stack.current(), [0.0, 0.0, 1600.0, 900.0]);
        stack.pop();
    }

    #[test]
    fn the_two_inventory_buttons_never_overlap() {
        // §14: `Main.DrawBestiaryIcon` (498,278) and
        // `Main.DrawEmoteBubblesButton` (534,278) (`Main.cs:43556-43610`,
        // `:43502-43554`) — two 30x30 boxes with a 6 px gutter, drawn side by
        // side by `Main.DrawInventory` (`Main.cs:42099-42100`).
        assert_eq!(BUTTON_RECT, [498.0, 278.0, 30.0, 30.0]);
        assert_eq!(EMOTE_BUTTON_RECT, [534.0, 278.0, 30.0, 30.0]);
        assert_eq!(BUTTON_RECT[0] + BUTTON_RECT[2], 528.0, "bestiary 498..528");
        assert_eq!(
            EMOTE_BUTTON_RECT[0] + EMOTE_BUTTON_RECT[2],
            564.0,
            "emote 534..564"
        );
        assert!(BUTTON_RECT[0] + BUTTON_RECT[2] < EMOTE_BUTTON_RECT[0]);
        assert_eq!(
            EMOTE_BUTTON_RECT[0] - (BUTTON_RECT[0] + BUTTON_RECT[2]),
            6.0
        );
        // Same row: the two hover frames stay mutually exclusive at every
        // cursor position, edges included.
        for x in [
            497.0, 498.0, 512.0, 527.0, 528.0, 533.0, 534.0, 549.0, 564.0, 565.0,
        ] {
            let m = Vec2::new(x, 290.0);
            assert!(
                !(button_hit(m, false, false) && emote_button_hit(m, false, false)),
                "x {x} hits both buttons"
            );
        }
    }

    /// K1-1: `Main.ChestOrShopUIVisible` moves both buttons `(+5, +168)`
    /// (`Main.cs:43567-43573`, `:43512-43518`) and `Main.editChest` adds
    /// `+24` y (`:43574-43577`, `:43519-43522`) — draw AND hit use the shifted rect.
    #[test]
    fn chest_shop_and_edit_shift_move_both_buttons() {
        assert_eq!(emote_button_rect(false, false), [534.0, 278.0, 30.0, 30.0]);
        assert_eq!(bestiary_button_rect(false, false), [498.0, 278.0, 30.0, 30.0]);
        // Chest/shop open: y 278 -> 446, x +5.
        assert_eq!(emote_button_rect(true, false), [539.0, 446.0, 30.0, 30.0]);
        assert_eq!(bestiary_button_rect(true, false), [503.0, 446.0, 30.0, 30.0]);
        // Rename editor: +24 y on top.
        assert_eq!(emote_button_rect(false, true), [534.0, 302.0, 30.0, 30.0]);
        assert_eq!(bestiary_button_rect(true, true), [503.0, 470.0, 30.0, 30.0]);
        // The hit test follows: the old (534,278) point misses while shifted,
        // and the shifted point hits.
        let old = Vec2::new(549.0, 293.0);
        let shifted = Vec2::new(554.0, 461.0);
        assert!(emote_button_hit(old, false, false));
        assert!(!emote_button_hit(old, true, false));
        assert!(emote_button_hit(shifted, true, false));
        assert!(!emote_button_hit(shifted, false, false));
        assert!(button_hit(Vec2::new(518.0, 461.0), true, false));
        assert!(!button_hit(Vec2::new(512.0, 293.0), true, false));
        // The shifted row clears the chest grid's bottom (427) so the buttons
        // are no longer drawn under `ui::chest::draw`.
        assert!(emote_button_rect(true, false)[1] > 427.0);
        assert!(bestiary_button_rect(true, false)[1] > 427.0);
    }

    #[test]
    fn the_two_frame_buttons_slice_a_column_half_each() {
        // `value.Frame(2, 1, flag ? 1 : 0)` (`Main.cs:43599`,
        // `:43543`) is `Utils.Frame(2, 1, frameX, 0)` (`Utils.cs:1356`):
        // column `frameX` of a 2-column strip, so each frame is
        // `width / 2` wide and the full height. The old single-frame
        // vertical slice squashed both frames into the 30x30 button (§14).
        let sheet = tr_render::SheetRect {
            x: 40,
            y: 80,
            width: 60,
            height: 30,
            plain_frame: (0, 0),
        };
        let atlas = (1024u32, 1024u32);
        let normal = sheet_frame_uv(&sheet, atlas, 2, 1, 0);
        let hover = sheet_frame_uv(&sheet, atlas, 2, 1, 1);
        assert_eq!(
            normal,
            [40.0 / 1024.0, 80.0 / 1024.0, 70.0 / 1024.0, 110.0 / 1024.0]
        );
        assert_eq!(
            hover,
            [70.0 / 1024.0, 80.0 / 1024.0, 100.0 / 1024.0, 110.0 / 1024.0]
        );
        // Vertical strips keep splitting rows: `Frame(1, 3, 0, 1)` on a
        // 60x30 sheet is row 1 of three 60x10 rows.
        let row1 = sheet_frame_uv(&sheet, atlas, 1, 3, 1);
        assert_eq!(
            row1,
            [40.0 / 1024.0, 90.0 / 1024.0, 100.0 / 1024.0, 100.0 / 1024.0]
        );
        // `Frame(1, 1, 0)` is the whole sheet — the portrait path's mode.
        let whole = sheet_frame_uv(&sheet, atlas, 1, 1, 0);
        assert_eq!(
            whole,
            [40.0 / 1024.0, 80.0 / 1024.0, 100.0 / 1024.0, 110.0 / 1024.0]
        );
        // The button body: the frame cropped by 2 px overall (right/bottom)
        // and centred
        // (`rectangle2.Width -= 2`), so the emote button's 60x30 sheet
        // paints 28x28 at (535, 279).
        let dst = two_frame_dst(&sheet, EMOTE_BUTTON_RECT);
        assert_eq!(dst, [535.0, 279.0, 28.0, 28.0]);
        let dst = two_frame_dst(&sheet, BUTTON_RECT);
        assert_eq!(dst, [499.0, 279.0, 28.0, 28.0]);
    }

    // ---- S1-E-26 wave C: the grid range/clamp, the lock-state text gates
    // and the completion bar. Written in code-only mode — NOT RUN here.

    #[test]
    fn grid_range_text_matches_get_range_text() {
        // `UIBestiaryEntryGrid.GetRangeText` (`UIBestiaryEntryGrid.cs:87-93`):
        // $"{Min(at + 1, last)}-{last} ({total})" with
        // last = Min(total, at + capacity).
        assert_eq!(grid_range_text(0, 36, 174), "1-36 (174)");
        assert_eq!(grid_range_text(36, 36, 174), "37-72 (174)");
        // The last partial page: at 144, capacity 36, total 174 -> 145-174.
        assert_eq!(grid_range_text(144, 36, 174), "145-174 (174)");
        // A roster smaller than one page.
        assert_eq!(grid_range_text(0, 36, 12), "1-12 (12)");
        // The empty roster: Min(1, 0) = 0.
        assert_eq!(grid_range_text(0, 36, 0), "0-0 (0)");
    }

    #[test]
    fn fix_grid_range_clamps_like_utils_clamp() {
        // `FixBestiaryRange` (`UIBestiaryEntryGrid.cs:116-123`):
        // Clamp(at + offset, 0, Max(0, total - capacity)).
        // 174 entries, 36/page -> the last page starts at 138.
        assert_eq!(fix_grid_range(0, 36, 36, 174), 36);
        assert_eq!(fix_grid_range(138, 36, 36, 174), 138, "never past the last page");
        assert_eq!(fix_grid_range(0, -36, 36, 174), 0, "never below 0");
        assert_eq!(fix_grid_range(138, 3600, 36, 174), 138);
        // total < capacity pins the max to 0.
        assert_eq!(fix_grid_range(0, 36, 36, 12), 0);
        assert_eq!(fix_grid_range(0, 0, 36, 0), 0);
    }

    #[test]
    fn the_completion_bar_rides_the_bottom_strip() {
        // `FillProgressBottomBar` (`UIBestiaryTest.cs:158-179`): 15 px tall,
        // VAlign 1 in the 20 px bottom strip; the strip is VAlign 1 in the
        // panel's inner rect — the (-90, 1) panel height (`:83`) and the
        // 8 px bottom padding (`PaddingBottom -= 4`, `:87`) put the bar's
        // bottom at panelBottom - 90 - 8.
        let panel = panel_rect(Vec2::new(1600.0, 900.0));
        let bar = progress_bar_rect(&panel);
        assert_eq!(bar[3], 15.0);
        assert_eq!(bar[0], panel[0] + 12.0);
        assert_eq!(bar[2], panel[2] - 24.0);
        assert_eq!(bar[1] + bar[3], panel[1] + panel[3] - 90.0 - 8.0);
    }

    /// A08-0271 — `UIColoredSliderSimple.cs:23-36`: `ToRectangle()` truncates
    /// the slider box to ints before the (5, 4, 4, 4) inset and the
    /// `(int)(width * FillPercent)` fill cut.
    #[test]
    fn a08_0271_completion_bar_quads_use_the_truncated_slider_rect() {
        let (inset, fill) = completion_bar_quads([62.5625, 100.875, 851.875, 15.0], 0.5);
        assert_eq!(inset, [67.0, 104.0, 842.0, 7.0]);
        assert_eq!(fill, [67.0, 104.0, 421.0, 7.0]);
        // 842 * 0.31 = 261.02 -> (int) 261.
        let (_, fill) = completion_bar_quads([62.5625, 100.875, 851.875, 15.0], 0.31);
        assert_eq!(fill[2], 261.0);
    }

    #[test]
    fn completion_percent_fills_the_named_percent_hole() {
        // `GetTextValueWith` is a NAMED substitution (`UIBestiaryTest.cs:190-196`,
        // `Language.cs:40-43`) over the `{Percent} Collected` row
        // (`Content.en-US.Game.json:1515`); positional `{0}` formatting would
        // print the placeholder literally. `PrettifyPercentDisplay(0.875, "P2")`
        // trims to "87.5%" (`Utils.cs:1132-1136`).
        //
        // The row is a shipped resource, so the singleton must load English the
        // way startup does; otherwise `LanguageManager.GetText` hands back the
        // unknown-key placeholder, i.e. the key itself (`LanguageManager.cs:443`).
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let got = completion_percent_text(0.875);
        assert!(!got.contains('{'), "the named hole leaked: {got}");
        assert_eq!(got, "87.5% Collected");
    }

    #[test]
    fn completion_counts_every_known_entry_not_only_tier_4() {
        // `GetUnlockProgress` (`UIBestiaryTest.cs:497-513`) counts
        // `UnlockState > NotKnownAtAll_0` — one kill of the first entry
        // already moves the bar (the old tier-4-only count did not).
        let mut tracker = WorldBestiary::new();
        let first = crate::bestiary::ENTRIES
            .iter()
            .find(|e| e.net_id == 1)
            .expect("the Blue Slime row");
        assert_eq!(crate::bestiary::completion_percent_world(&tracker), 0.0);
        tracker.kills.register_kill(first.credit_id);
        let pct = crate::bestiary::completion_percent_world(&tracker);
        assert!(pct > 0.0, "one kill must move the completion bar");
        assert_eq!(pct, 1.0 / crate::bestiary::vanilla_roster_len() as f32);
    }

    #[test]
    fn hover_text_is_the_name_or_question_marks() {
        // `UnlockableNPCEntryIcon.GetHoverText`
        // (`UnlockableNPCEntryIcon.cs:209-221`): "???" below tier 1, the
        // NPC name from tier 1 up.
        let entry = crate::bestiary::ENTRIES
            .iter()
            .find(|e| e.net_id == 1)
            .expect("the Blue Slime row");
        assert_eq!(entry_hover_text(entry, UnlockState::NotKnownAtAll), "???");
        let name = entry_hover_text(entry, UnlockState::CanShowPortraitOnly);
        assert_ne!(name, "???");
        assert!(!name.is_empty());
    }

    #[test]
    fn w5_name_overrides_cover_the_moon_lord_and_the_town_pets() {
        // `ModifyEntriesThatNeedIt_NameOverride` + the Moon Lord inline
        // override (`BestiaryDatabaseNPCsPopulator.cs:638-648`): the four
        // entries use `Language.GetText(key)` for BOTH the Nameplate and the
        // icon hover (`UnlockableNPCEntryIcon.cs:209-220`).
        let _guard = crate::lang::test_lock().lock().unwrap();
        for (net, key) in [
            (398, "Enemies.MoonLord"),
            (637, "Friends.TownCat"),
            (638, "Friends.TownDog"),
            (656, "Friends.TownBunny"),
        ] {
            let entry = crate::bestiary::ENTRIES
                .iter()
                .find(|e| e.net_id == net)
                .unwrap_or_else(|| panic!("net {net} has no bestiary entry"));
            assert_eq!(
                entry_hover_text(entry, UnlockState::CanShowPortraitOnly),
                crate::lang::text(key),
                "net {net} uses the override key"
            );
        }
    }

    #[test]
    fn w5_flavor_key_uses_the_npc_const_name_not_the_credit() {
        // `BestiaryEntry.cs:46` (`:69`/`:92` for town/critter):
        // `"Bestiary_FlavorText.npc_" + Lang.GetNPCName(netID).Key...`, i.e.
        // the NPCID const spelling, not the remapped bestiary credit.
        let lost = crate::bestiary::ENTRIES
            .iter()
            .find(|e| e.net_id == 195)
            .expect("the Lost Girl row");
        assert_eq!(lost.credit_id, "Nymph");
        assert_eq!(npc_const_name(195), Some("LostGirl"));
        assert_eq!(flavor_text_key(lost), "Bestiary_FlavorText.npc_LostGirl");

        let lihzahrd = crate::bestiary::ENTRIES
            .iter()
            .find(|e| e.net_id == 198)
            .expect("the Lihzahrd row");
        assert_eq!(lihzahrd.credit_id, "LihzahrdCrawler");
        assert_eq!(npc_const_name(198), Some("Lihzahrd"));
        assert_eq!(
            flavor_text_key(lihzahrd),
            "Bestiary_FlavorText.npc_Lihzahrd"
        );
    }

    #[test]
    fn w5_the_portrait_fallback_takes_the_last_image_and_tier_zero_draws_none() {
        // F2 — `NPCPortraitInfoElement.cs:42-76`: the preference-matched loop
        // (`:43-57`) takes the FIRST non-null provider and breaks (`flag2 =
        // true`); the fallback loop skips null images (`continue`, `:63-66`)
        // and overwrites the image only while `!flag2` (`:67-70`), so with no
        // preference match the LAST non-null image provider wins. 122's tags
        // are NightTime (MapBG1) then TheHallow (MapBG8).
        assert_eq!(portrait_backdrop(122).expect("backdrop").0, "MapBG8");
        // 152: NightTime then Jungle (MapBG9).
        assert_eq!(portrait_backdrop(152).expect("backdrop").0, "MapBG9");
        // 155/161: NightTime then Snow (MapBG12).
        assert_eq!(portrait_backdrop(155).expect("backdrop").0, "MapBG12");
        assert_eq!(portrait_backdrop(161).expect("backdrop").0, "MapBG12");

        // F3 — `NPCPortraitInfoElement.cs:35-84`: tier 0 builds neither the
        // backdrop nor the overlays; the portrait keeps only Slot_Back +
        // Icon_Locked.
        let (backdrop, overlays) = portrait_decorations(122, UnlockState::NotKnownAtAll, false);
        assert!(backdrop.is_none());
        assert!(overlays.is_empty());
        let (backdrop, _) = portrait_decorations(122, UnlockState::CanShowPortraitOnly, false);
        assert_eq!(backdrop.expect("tier 1 backdrop").0, "MapBG8");
    }

    #[test]
    fn w5_torch_god_and_mystic_frog_hide_their_kill_counter() {
        // `BestiaryDatabaseNPCsPopulator.cs:643-645`: 664/687 removed their
        // `NPCKillCounterInfoElement`, so no row even after a kill.
        let torch = crate::bestiary::ENTRIES
            .iter()
            .find(|e| e.net_id == 664)
            .expect("the Torch God row");
        let frog = crate::bestiary::ENTRIES
            .iter()
            .find(|e| e.net_id == 687)
            .expect("the Mystic Frog row");
        for entry in [torch, frog] {
            let rows = stats_group_rows(entry, UnlockState::CanShowDropsWithDropRates, 5, 1.0_f32);
            assert!(
                rows.iter()
                    .all(|(row, _)| !matches!(row, InfoRow::KillCounter(_))),
                "net {} has no kill row",
                entry.net_id
            );
            assert!(crate::bestiary::hides_kill_counter(entry.net_id));
        }
        // The Torch God keeps the stats card but `HideStats` masks it
        // (`:669-675` -> `NPCStatsReportInfoElement.cs:124-128`).
        assert!(crate::bestiary::hides_stats(664));
        assert!(!crate::bestiary::hides_stats(687));
        assert!(!crate::bestiary::hides_kill_counter(1));
    }

    #[test]
    fn w5_the_display_index_draws_before_the_border_layers() {
        // F7 — `UIBestiaryEntryButton.cs:59-92`: inner container, then the
        // UIText index, then `_bordersOverlay`, then `_borders`. A source
        // order check keeps the (visible) overlay above the number.
        let src = include_str!("bestiary.rs");
        let start = src.find("fn draw_card(").expect("draw_card");
        let end = src[start..]
            .find("fn entry_sheet(")
            .map(|i| start + i)
            .expect("the end of draw_card");
        let card = &src[start..end];
        let index = card
            .find("The display index (`UIBestiaryEntryButton.cs:61-70`)")
            .expect("the display-index draw");
        let borders = card
            .find("The outer border layers")
            .expect("the border stack");
        assert!(
            index < borders,
            "the display index must draw under the border overlay/front"
        );
    }

    #[test]
    fn c2409_info_page_tooltips_queue_outside_the_list_scissor() {
        // c2409 — the info-page hovers are a global `MouseText` pass, not
        // draws inside the list's `OverflowHidden` scissor (`UIList.cs:59`):
        // `UIBestiaryInfoItemLine.DrawMouseOver` only sets `Main.HoverItem`
        // and calls `Main.instance.MouseText("", 0, 0)` (`:124-129`), the
        // stats (`NPCStatsReportInfoElement.cs:274-304`), kill-counter
        // (`NPCKillCounterInfoElement.cs:92-98`) and tag
        // (`FilterProviderInfoElement.cs:105-112`) hovers call `MouseText`,
        // which fills `_mouseTextCache` (`Main.cs:20447-20466`); the
        // `DrawPendingMouseText` pass paints it after the state
        // (`Main.cs:46185-46198`), outside any scissor and over the border.
        fn slice<'a>(src: &'a str, from: &str, to: &str) -> &'a str {
            let start = src.find(from).unwrap_or_else(|| panic!("missing {from}"));
            let rest = &src[start..];
            let end = rest.find(to).unwrap_or_else(|| panic!("missing {to}"));
            &rest[..end]
        }
        let src = include_str!("bestiary.rs");
        let screen = slice(src, "pub fn draw_screen(", "fn draw_panel_chrome(");
        let page = slice(src, "fn draw_info_page(", "fn draw_info_row(");
        let row = slice(src, "fn draw_info_row(", "/// One rarity star's destination rect");
        let stats = slice(src, "fn draw_stats_block(", "fn draw_kill_counter(");
        let kill = slice(src, "fn draw_kill_counter(", "fn sheet_frame_uv(");
        // The rows and their helpers only queue the hover; none may paint a
        // tooltip while the list scissor is active.
        for (name, body) in [
            ("draw_info_row", row),
            ("draw_stats_block", stats),
            ("draw_kill_counter", kill),
        ] {
            assert!(
                !body.contains("draw_item_tooltip("),
                "{name} paints the item tooltip inside the list scissor"
            );
            assert!(
                !body.contains("draw_mouse_text("),
                "{name} paints mouse text inside the list scissor"
            );
        }
        assert!(
            row.contains("InfoHover::Item {"),
            "drop rows queue the item tooltip"
        );
        assert!(
            row.contains("InfoHover::Text("),
            "tag rows queue their label"
        );
        assert!(
            stats.contains("InfoHover::Text("),
            "stat icons queue their label"
        );
        assert!(
            kill.contains("InfoHover::Text("),
            "kill counter queues Slain"
        );
        // The rows stay clipped; the border repaints after the pop; the queue
        // replays only at the end of the state draw (`DrawPendingMouseText`),
        // after the Back panel.
        let push = page.find("r.push_clip(content)").expect("push_clip");
        let rows = page.find("draw_info_row(").expect("row loop");
        let pop = page.find("r.pop_clip()").expect("pop_clip");
        // The first `AppendBorderOverEverything` mention is the empty-list
        // branch before the rows; the page's tail border pass is the last.
        let border = page
            .rfind("AppendBorderOverEverything")
            .expect("border pass");
        assert!(
            push < rows && rows < pop,
            "the rows draw inside the list scissor"
        );
        assert!(
            pop < border,
            "the border repaints after the list's pop_clip"
        );
        let draw_page = screen.find("draw_info_page(").expect("info page draw");
        let back = screen.find("MakeExitButton").expect("back panel");
        let replay = screen
            .find("for hover in info_hovers")
            .expect("deferred replay");
        assert!(
            draw_page < back && back < replay,
            "the replay is the state's tail"
        );
        assert!(
            screen.contains("draw_info_hover("),
            "the replay drains the queue"
        );
    }

    #[test]
    fn c2411_c2594_c2423_draw_screen_pulsed_threads_the_live_hud_context() {
        // c2411 — `Main.MouseText_DrawItemTooltip` reads
        // `Main.SettingsEnabled_OpaqueBoxBehindTooltips` (`Main.cs:20720`):
        // off skips the `+8/+2` shift / 18 px clamp margin
        // (`:20777-20782`) and the `DrawInvBG` box (`:20794-20799`). The
        // bestiary info-page drop tooltip is a `DrawPendingMouseText` replay
        // (`UIBestiaryInfoItemLine.cs:115-129`, `Main.cs:46185-46198`), so
        // `draw_info_hover` takes the box setting instead of a literal `true`.
        // F539 c2423 — the filter-grid tooltip reads the pulsing
        // `Main.mouseTextColor` / `Main.ThickMouse` (`Main.cs:20536-20537`,
        // `:20489`), so the option grid draws via `draw_option_grid_pulsed`.
        // F353 c2594 — `UIItemIcon.DrawSelf` (`UIItemIcon.cs:21-25`) calls
        // `ItemSlot.DrawItemIcon(..., 31, ...)` with the live animation/light
        // clocks, so the 32 px row icon calls `draw_item_icon_32_pulse`.
        fn slice<'a>(src: &'a str, from: &str, to: &str) -> &'a str {
            let start = src.find(from).unwrap_or_else(|| panic!("missing {from}"));
            let rest = &src[start..];
            let end = rest.find(to).unwrap_or_else(|| panic!("missing {to}"));
            &rest[..end]
        }
        let src = include_str!("bestiary.rs");
        // The pulsed entry point's full arity/types (compile-time pin).
        let _entry: fn(
            &mut SpriteRenderer,
            &Lookups,
            Vec2,
            &WorldBestiary,
            &crate::ui::bestiary_screen::BestiaryUi,
            Option<usize>,
            Vec2,
            crate::ui::UiPulse,
            bool,
        ) = draw_screen_pulsed;
        let screen = slice(src, "pub fn draw_screen(", "fn draw_panel_chrome(");
        assert!(
            screen.contains("draw_screen_pulsed("),
            "draw_screen forwards to the pulsed entry point"
        );
        let wrapper = slice(src, "pub fn draw_screen(", "pub fn draw_screen_pulsed(");
        assert!(
            wrapper.contains("super::UiPulse::default(),") && wrapper.contains("true,"),
            "draw_screen keeps UiPulse::default() and the C# static true default (`Main.cs:272`)"
        );
        assert!(
            screen.contains("draw_option_grid_pulsed("),
            "the option grid takes the live pulse (F539 c2423)"
        );
        assert!(
            !screen.contains("draw_option_grid("),
            "the pulsed path must not call the default-pulse option wrapper"
        );
        assert!(
            screen.contains("draw_info_hover(r, lookups, mouse, screen, hover, pulse, opaque_tooltip_box)"),
            "the replay forwards pulse and the opaque-box setting"
        );
        let page = slice(src, "fn draw_info_page(", "fn draw_info_row(");
        assert!(
            page.contains("pulse: super::UiPulse,"),
            "draw_info_page accepts the live pulse"
        );
        let row = slice(src, "fn draw_info_row(", "/// One rarity star's destination rect");
        assert!(
            row.contains("draw_item_icon_32_pulse(r, lookups, &icon, centre, pulse)"),
            "the drop row's 32 px icon rides the live pulse (F353 c2594)"
        );
        assert!(
            !row.contains("draw_item_icon_32("),
            "no default-pulse icon call remains in the row"
        );
        let hover = slice(src, "fn draw_info_hover(", "/// `UIText.DrawSelf`'s shadowed label");
        assert!(
            hover.contains("pulse: super::UiPulse,") && hover.contains("opaque_tooltip_box: bool"),
            "draw_info_hover takes the live pulse and the box setting"
        );
        assert!(
            hover.contains("opaque_tooltip_box,"),
            "draw_item_tooltip gets the setting, not a hardcoded true (c2411)"
        );
        assert!(
            !hover.contains("true,"),
            "the hardcoded opaque-box true is gone (c2411)"
        );
        assert!(
            !hover.contains("UiPulse::default()"),
            "both queued hovers use the forwarded pulse"
        );
        assert_eq!(
            hover.matches("pulse,").count(),
            2,
            "item tooltip and label text both receive pulse"
        );
    }

    #[test]
    fn c2413_the_dead_stat_row_helper_stays_removed() {
        // `NPCStatsReportInfoElement.ProvideUIElement`
        // (`NPCStatsReportInfoElement.cs:64-97`) lays the four `Stat_*`
        // `UIImage`s out as a 2x2 grid (`num = 99`, `num2 = 35`, `num3 = 3`,
        // `num4 = 0`), which the port's `stats_grid_rects` / `STAT_ICON_SIZE`
        // = 96x31 (`draw_stats_block`) already implement. The old 20x20 icon
        // + `tx + 28` text helper had no caller and no C# counterpart.
        let src = include_str!("bestiary.rs");
        let def = ["fn stat_", "row("].concat();
        assert!(!src.contains(&def), "the legacy 20x20 stat helper is gone");
        let call = ["stat_", "row("].concat();
        assert!(!src.contains(&call), "no caller reintroduced the dead helper");
    }

    #[test]
    fn c2410_info_page_texts_draw_the_uittext_and_uittext_panel_shadows() {
        // c2410 — every info-page text is a `UIText` (`UIText.cs:156-159`
        // calls `ChatManager.DrawColorCodedStringShadow(..., spread: 1.5f)`
        // before the glyph pass) or, for the drop rate, a small
        // `UITextPanel` (`UITextPanel.cs:160-169` -> `Utils.DrawBorderString`,
        // the same four 1.5 px shadow passes). No info-page row may call the
        // bare `text::hud_text` glyph pass.
        fn slice<'a>(src: &'a str, from: &str, to: &str) -> &'a str {
            let start = src.find(from).unwrap_or_else(|| panic!("missing {from}"));
            let rest = &src[start..];
            let end = rest.find(to).unwrap_or_else(|| panic!("missing {to}"));
            &rest[..end]
        }
        let src = include_str!("bestiary.rs");
        let helper = slice(src, "fn shadowed_ui_text(", "/// One info-page row's draw");
        assert!(
            helper.contains("text::draw_border_string_shadow("),
            "the UIText helper uses the border-string shadow passes"
        );
        assert!(
            helper.contains("text::BORDER_STRING_SHADOW"),
            "the four 1.5 spread shadow directions"
        );
        assert!(
            helper.contains("text::BorderFont::Ui"),
            "FontAssets.MouseText (`UIText.cs:157`)"
        );
        let row = slice(src, "fn draw_info_row(", "/// One rarity star's destination rect");
        let stats = slice(src, "fn draw_stats_block(", "fn draw_kill_counter(");
        let kill = slice(src, "fn draw_kill_counter(", "fn sheet_frame_uv(");
        for (name, body) in [
            ("draw_info_row", row),
            ("draw_stats_block", stats),
            ("draw_kill_counter", kill),
        ] {
            assert!(
                !body.contains("text::hud_text("),
                "{name} still paints an unshadowed glyph pass"
            );
        }
        // Nameplate + flavor + spawn tag use the UIText shadow helper; the
        // drop rate is the small UITextPanel's DrawBorderString.
        assert_eq!(row.matches("shadowed_ui_text(").count(), 3, "UIText sites");
        assert_eq!(row.matches("text::draw_border_string_faded(").count(), 1, "UITextPanel rate");
        // Stats: 4 stat values + 4 coin values.
        assert_eq!(stats.matches("shadowed_ui_text(").count(), 2, "stats + coins");
        // Kill counter: the count.
        assert_eq!(kill.matches("shadowed_ui_text(").count(), 1, "kill count");
    }

    /// A08-0272 — `UIBestiaryEntryButton.cs:64` builds the display index as a
    /// `UIText` (default shadow), so the card's corner number must use the
    /// shadowed helper, never the bare `text::hud_text` pass.
    #[test]
    fn a08_0272_display_index_draws_with_the_uittext_shadow() {
        let src = include_str!("bestiary.rs");
        let start = src.find("fn draw_card(").unwrap();
        let end = start + src[start..].find("/// The entry's own bestiary NPC sheet").unwrap();
        let card = &src[start..end];
        assert!(card.contains("shadowed_ui_text("), "display index uses UIText shadow");
        assert!(!card.contains("text::hud_text("), "no bare glyph pass in draw_card");
    }

    #[test]
    fn kill_counter_needs_a_first_kill() {
        // `NPCKillCounterInfoElement.ProvideUIElement` (`:26-30`): null
        // below 1, the raw count string above (no "/needed" fraction).
        assert_eq!(kill_counter_text(0), None);
        assert_eq!(kill_counter_text(-3), None);
        assert_eq!(kill_counter_text(1), Some("1".to_string()));
        assert_eq!(kill_counter_text(999_999_999), Some("999999999".to_string()));
    }

    #[test]
    fn drop_rate_text_gates_by_tier() {
        // `UIBestiaryInfoItemLine.GetDropInfo` (`:78-109`).
        use UnlockState::*;
        // Tier 4: stack range + prettified rate.
        assert_eq!(drop_rate_text(CanShowDropsWithDropRates, 1.0, 1, 1), "100%");
        assert_eq!(
            drop_rate_text(CanShowDropsWithDropRates, 0.5, 2, 4),
            " (2-4) 50%"
        );
        assert_eq!(drop_rate_text(CanShowDropsWithDropRates, 0.25, 3, 3), " (3) 25%");
        // Tier 3: "???" and no stack range (`:105-109`).
        assert_eq!(drop_rate_text(CanShowDropsWithoutDropRates, 0.5, 2, 4), "???");
        // Below tier 3 the line is the locked icon, never text (`:36-55`).
        assert_eq!(drop_rate_text(CanShowStats, 1.0, 1, 1), "");
        assert_eq!(drop_rate_text(NotKnownAtAll, 1.0, 1, 1), "");
    }

    #[test]
    fn knockback_label_matches_the_four_way_gate() {
        // `NPCStatsReportInfoElement.cs:123`: > 0.8 High, > 0.4 Med,
        // <= 0 None, else Low; below tier 2 "???" (`:124-128`). The labels
        // are localized, so the assertions pin the GATE (four distinct
        // branches, the boundary values, the negative arm), not the words.
        let _guard = crate::lang::test_lock().lock().unwrap();
        assert_eq!(knockback_label(1.0, false), "???");
        assert_eq!(knockback_label(0.0, false), "???");
        let high = knockback_label(0.9, true);
        let med = knockback_label(0.5, true);
        let low = knockback_label(0.2, true);
        let none = knockback_label(0.0, true);
        let neg = knockback_label(-0.5, true);
        assert!(!high.is_empty() && !med.is_empty() && !low.is_empty() && !none.is_empty());
        assert_ne!(high, med);
        assert_ne!(med, low);
        assert_ne!(low, none);
        assert_eq!(none, neg, "negative resist is the None arm (!(x > 0))");
        // The exact boundaries: 0.8 is NOT > 0.8 (Med), 0.4 is NOT > 0.4 (Low).
        assert_eq!(knockback_label(0.8, true), med);
        assert_eq!(knockback_label(0.4, true), low);
        // The keys are the C#'s four (resolvable or the key placeholder).
        assert!(high == crate::lang::text("BestiaryInfo.KnockbackHigh"));
        assert!(none == crate::lang::text("BestiaryInfo.KnockbackNone"));
    }

    #[test]
    fn flavor_text_gates_at_tier_2_and_the_language_key() {
        // `FlavorTextBestiaryInfoElement.cs:20-23`: null below CanShowStats.
        let _guard = crate::lang::test_lock().lock().unwrap();
        let entry = crate::bestiary::ENTRIES
            .iter()
            .find(|e| e.net_id == 1)
            .expect("the Blue Slime row");
        assert!(flavor_text(entry, UnlockState::NotKnownAtAll).is_none());
        assert!(flavor_text(entry, UnlockState::CanShowPortraitOnly).is_none());
        // From tier 2: Some iff Language.Exists("Bestiary_FlavorText.npc_<id>")
        // (`BestiaryEntry.cs:46-50`) — without the resource files the manager
        // has no keys and the element is absent, exactly like a culture
        // missing the row.
        let got = flavor_text(entry, UnlockState::CanShowStats);
        let key = flavor_text_key(entry);
        assert_eq!(got.is_some(), crate::lang::exists(&key));
    }

    #[test]
    fn prettify_percent_display_trims_like_utils() {
        // `Utils.PrettifyPercentDisplay` (`Utils.cs:1132-1136`) — the
        // TrimStart('0', ' ') quirk is kept 1:1: a sub-1 % value loses its
        // leading zero (".01%"), and 0 trims to the bare "%".
        assert_eq!(prettify_percent_display(1.0), "100%");
        assert_eq!(prettify_percent_display(0.5), "50%");
        assert_eq!(prettify_percent_display(0.1429), "14.29%");
        assert_eq!(prettify_percent_display(0.0001), ".01%");
        assert_eq!(prettify_percent_display(0.0), "%");
    }

    // ---- W4-e23 remainder: the 2x2 stat grid + coin row. Written in
    // code-only mode — NOT RUN here.

    #[test]
    fn the_stat_grid_lays_out_the_two_by_two_lattice() {
        // `NPCStatsReportInfoElement.cs:69-96`: num=99 column pitch,
        // num2=35 row pitch, num3=3 left, num4=0 top. Append order:
        // HP (3,0), Attack (3,35), Defense (102,35), Knockback (102,0).
        let rects = stats_grid_rects([100.0, 50.0]);
        assert_eq!(rects[0], [103.0, 50.0, 96.0, 31.0]); // HP
        assert_eq!(rects[1], [103.0, 85.0, 96.0, 31.0]); // Attack
        assert_eq!(rects[2], [202.0, 85.0, 96.0, 31.0]); // Defense
        assert_eq!(rects[3], [202.0, 50.0, 96.0, 31.0]); // Knockback
        assert_eq!(STAT_ICON_SIZE, [96.0, 31.0]);
    }

    #[test]
    fn the_stat_value_rides_right_aligned_and_two_up() {
        // `:129-160`: HAlign 1, VAlign 0.5, Left -10, scale 1; the UIText
        // box is text_w x 16, DrawSelf rides Y -= 2*scale (`UIText.cs:138`).
        // A 40-wide text in the HP icon at (103, 50): x = 103+96-40-10 = 149,
        // y = 50 + (31-16)/2 - 2 = 55.5.
        let icon = [103.0, 50.0, 96.0, 31.0];
        assert_eq!(stat_value_pos(icon, 40.0, 1.0, -10.0), [149.0, 55.5]);
        // The coin texts (`:215-244`): Left -7, scale 0.85 — the box is
        // 16*0.85 = 13.6 tall, Y -= 1.7. A 20-wide text in a 47x31 coin at
        // (103, 128): x = 103+47-20-7 = 123, y = 128+(31-13.6)/2-1.7 = 135.
        let coin = [103.0, 128.0, 47.0, 31.0];
        assert_eq!(stat_value_pos(coin, 20.0, 0.85, -7.0), [123.0, 135.0]);
    }

    #[test]
    fn the_coin_strings_split_and_dash_like_the_source() {
        // `:99-119`: (int)value split into p/g/s/c, clamped 999/99/99/99,
        // a denomination whose division is < 1 prints "-".
        // 1 gold 23 silver 45 copper = 12345.
        assert_eq!(coin_strings(12345.0, true), ["-", "1", "23", "45"]);
        // 1 platinum 2 gold 3 silver 4 copper = 1020304.
        assert_eq!(coin_strings(1020304.0, true), ["1", "2", "3", "4"]);
        // 50 copper only.
        assert_eq!(coin_strings(50.0, true), ["-", "-", "-", "50"]);
        // Zero: every denomination dashes.
        assert_eq!(coin_strings(0.0, true), ["-", "-", "-", "-"]);
        // The platinum clamp: 1000 platinum reads 999 (`:100`).
        assert_eq!(coin_strings(1_000_000_000.0, true)[0], "999");
        // Below tier 2 all four become "?" (`:126`).
        assert_eq!(coin_strings(12345.0, false), ["?", "?", "?", "?"]);
    }

    #[test]
    fn the_coin_row_lays_out_the_four_denominations() {
        // `:176-198`: num9=3 left, num10=78 top, num11=49 pitch — the
        // silver/copper columns take the extra +1 (`:192`/`:197`).
        let rects = coin_row_rects([100.0, 50.0]);
        assert_eq!(rects[0], [103.0, 128.0, 47.0, 31.0]); // platinum
        assert_eq!(rects[1], [152.0, 128.0, 47.0, 31.0]); // gold
        assert_eq!(rects[2], [202.0, 128.0, 47.0, 31.0]); // silver (+1)
        assert_eq!(rects[3], [251.0, 128.0, 47.0, 31.0]); // copper (+1)
        assert_eq!(COIN_ICON_SIZE, [47.0, 31.0]);
    }

    #[test]
    fn the_stats_block_height_takes_the_coin_row() {
        // `:165`/`:249-251`: num8=66, +4 separator +34 coins when value>0,
        // Height = num8+4 — 70 without coins, 108 with.
        assert_eq!(stats_block_height(false), 70.0);
        assert_eq!(stats_block_height(true), 108.0);
    }

    #[test]
    fn the_stats_grid_only_draws_for_enemy_entries() {
        // K6-2: `BestiaryEntry.Enemy` appends `NPCStatsReportInfoElement`
        // (`:24-31`); `TownNPC`/`Critter` do not (`:59-103`), so the town and
        // critter pages must not get the 2x2 grid / coin row. They still keep
        // the `NPCKillCounterInfoElement` (all three factories add it).
        let guide = crate::bestiary::ENTRIES
            .iter()
            .find(|e| e.credit_id == "Guide")
            .expect("the Guide row");
        let squirrel = crate::bestiary::ENTRIES
            .iter()
            .find(|e| e.net_id == 299)
            .expect("the Squirrel row");
        let slime = crate::bestiary::ENTRIES
            .iter()
            .find(|e| e.credit_id == "BlueSlime")
            .expect("the Blue Slime row");
        assert!(!crate::bestiary::entry_has_stats(guide));
        assert!(!crate::bestiary::entry_has_stats(squirrel));
        assert!(crate::bestiary::entry_has_stats(slime));

        let known = UnlockState::CanShowStats;
        // No kills: the whole Stats category is empty for town/critter.
        assert!(stats_group_rows(guide, known, 0, 1.0_f32).is_empty());
        assert!(stats_group_rows(squirrel, known, 0, 1.0_f32).is_empty());
        // With kills the town page keeps only the kill counter — no Stats.
        let g = stats_group_rows(guide, known, 5, 1.0_f32);
        assert_eq!(g.len(), 1);
        assert!(matches!(g[0].0, InfoRow::KillCounter(_)));
        // An enemy page gets the kill counter then the stats grid (K6-5).
        let g = stats_group_rows(slime, known, 5, 1.0_f32);
        assert_eq!(g.len(), 2);
        assert!(matches!(g[0].0, InfoRow::KillCounter(_)));
        assert!(matches!(g[1].0, InfoRow::Stats));
        assert_eq!(
            g[1].1,
            stats_block_height(crate::bestiary::bestiary_stats(slime, 1.0).value > 0.0)
        );
        // Tier 0: `NPCKillCounterInfoElement.cs:24-30` gates only on
        // `killCount >= 1` (no unlock-state), so a critter killed without a
        // sight registration (tier 0, 5 kills) still shows its counter but no
        // stats grid — the reachable tier-0-with-kills case.
        let g = stats_group_rows(squirrel, UnlockState::NotKnownAtAll, 5, 1.0_f32);
        assert_eq!(g.len(), 1);
        assert!(matches!(g[0].0, InfoRow::KillCounter(_)));
        // An enemy at tier 0 has no kill, so nothing at all (the stats
        // provider returns null below tier 1, `NPCStatsReportInfoElement.cs:
        // 57-62`).
        assert!(stats_group_rows(slime, UnlockState::NotKnownAtAll, 0, 1.0_f32).is_empty());
    }

    #[test]
    fn the_kill_counter_panel_is_right_aligned_and_30_tall() {
        // `NPCKillCounterInfoElement.cs:54-65`: Width (-8 + -3, 1) = the
        // content width - 11, Height 30, Left -8, HAlign 1. A 206-wide
        // content box at x 100: the panel is 195 wide, its right edge at
        // 100+206-8 = 298, so x = 103.
        let content = [100.0, 50.0, 206.0, 300.0];
        assert_eq!(kill_counter_panel_rect(content, 400.0), [103.0, 400.0, 195.0, 30.0]);
    }

    // ---- W4-e23 remainder: the info-page scrollbar thumb. Written in
    // code-only mode — NOT RUN here.

    #[test]
    fn the_row_layout_stacks_with_list_padding() {
        // `UIList.RecalculateChildren` (`UIList.cs:116-128`): each row at
        // the running height, ListPadding between rows; a single row takes
        // no padding (`:122`). The total is GetTotalHeight (`:63-66`).
        let (tops, total) = info_page_row_layout(&[24.0, 112.0, 70.0], 4.0);
        assert_eq!(tops, vec![0.0, 28.0, 144.0]);
        assert_eq!(total, 24.0 + 4.0 + 112.0 + 4.0 + 70.0 + 4.0);
        // One row: no trailing padding.
        let (tops, total) = info_page_row_layout(&[24.0], 4.0);
        assert_eq!(tops, vec![0.0]);
        assert_eq!(total, 24.0);
        // Empty list: zero height.
        assert_eq!(info_page_row_layout(&[], 4.0), (vec![], 0.0));
    }

    #[test]
    fn the_view_height_drops_the_list_padding() {
        // The list's (2, 4, 2, 4) padding (`UIBestiaryEntryInfoPage.cs:40-42`):
        // the view height is the page height - 8.
        let page = [100.0, 50.0, 230.0, 400.0];
        assert_eq!(info_page_view_height(page), 392.0);
    }

    #[test]
    fn set_view_clamps_like_the_scrollbar() {
        // `UIScrollbar.SetView` (`UIScrollbar.cs:72-78`): the view clamps
        // into [0, max], the position into [0, max - view].
        assert_eq!(info_page_set_view(500.0, 300.0, 100.0), (300.0, 0.0));
        assert_eq!(info_page_set_view(100.0, 300.0, 500.0), (100.0, 200.0));
        assert_eq!(info_page_set_view(100.0, 300.0, -5.0), (100.0, 0.0));
        // A view taller than the content pins to the content, position 0.
        assert_eq!(info_page_set_view(400.0, 300.0, 50.0), (300.0, 0.0));
    }

    #[test]
    fn the_scrollbar_press_grabs_the_handle_or_jumps_the_track() {
        // `UIScrollbar.LeftMouseDown` (`UIScrollbar.cs:126-143`). The bar
        // at (304, 60) 20x380: inner y 65, inner h 370. With view 100,
        // max 1000, pos 0 the handle sits at y 65-3 = 62, h 37+7 = 44.
        let bar = [304.0, 60.0, 20.0, 380.0];
        let handle = super::super::panel::scrollbar_handle_at(bar, 100.0, 1000.0, 0.0);
        // A press inside the handle grabs it: position unchanged, the drag
        // offset is mouse.y - handle.y.
        let grab = info_page_scrollbar_press(bar, 100.0, 1000.0, 0.0, Vec2::new(310.0, handle[1] + 10.0));
        assert_eq!(grab, Some((0.0, Some(10.0))));
        // A press on the track (below the handle) jumps the view, no latch.
        let jump = info_page_scrollbar_press(bar, 100.0, 1000.0, 0.0, Vec2::new(310.0, 300.0));
        assert!(jump.is_some());
        assert_eq!(jump.unwrap().1, None);
        // Off the bar: no press.
        assert_eq!(info_page_scrollbar_press(bar, 100.0, 1000.0, 0.0, Vec2::new(100.0, 300.0)), None);
    }

    // ---- W4-e23 remainder: the biome portrait backdrops. Written in
    // code-only mode — NOT RUN here.

    #[test]
    fn the_backdrop_prefers_the_matched_provider() {
        // `NPCPortraitInfoElement.cs:43-57`: the first preference-matched
        // provider with an image wins. The Eater of Souls (6) carries
        // TheCorruption (tag 26, MapBG6) plain + preferred and
        // UndergroundCorruption (tag 27, MapBG23) plain — the preferred
        // TheCorruption wins both image and color (200, 200, 200).
        assert_eq!(portrait_backdrop(6), Some(("MapBG6", [200, 200, 200, 255])));
        // The Corrupt Slime (81) carries the same rows (TheCorruption plain +
        // preferred, UndergroundCorruption plain): the preference-matched
        // TheCorruption supplies the image and color.
        assert_eq!(portrait_backdrop(81), Some(("MapBG6", [200, 200, 200, 255])));
    }

    #[test]
    fn the_backdrop_falls_back_to_the_last_image_in_entry_order() {
        // `:58-76`: no preference match (`flag2 == false`) → every non-null
        // provider overwrites the image, so the LAST one with an image wins;
        // the color is the last non-null color among image providers, even
        // when a preferred provider matched. The multi-provider 122
        // (NightTime MapBG1 → TheHallow MapBG8) pins the order.
        assert_eq!(portrait_backdrop(122).expect("backdrop").0, "MapBG8");
        // Doctor Bones (52) carries Jungle (tag 20, MapBG9, no color) plain +
        // preferred, UndergroundJungle (tag 21), NightTime (tag 5, tint
        // (35, 40, 40)) and the Moon overlay: the preferred provider wins the
        // image while the plain tag's color still lands (`:71-75`).
        assert_eq!(
            portrait_backdrop(52),
            Some(("MapBG9", [35, 40, 40, 255]))
        );
        // The Guide (22) carries only Surface (tag 0, MapBG1, no color) → White.
        assert_eq!(portrait_backdrop(22), Some(("MapBG1", [255, 255, 255, 255])));
        // The Demon Eye (2) carries only NightTime (tag 5, MapBG1, the
        // (35, 40, 40) night tint).
        assert_eq!(portrait_backdrop(2), Some(("MapBG1", [35, 40, 40, 255])));
        // The Hornet (48) carries Sky (tag 25 in the port's table, MapBG33):
        // the C# populator registers `Biomes.Sky` for NPC 48
        // (`BestiaryDatabaseNPCsPopulator.cs:1567`), not UndergroundMushroom.
        assert_eq!(portrait_backdrop(48), Some(("MapBG33", [255, 255, 255, 255])));
    }

    #[test]
    fn the_world_evil_preference_picks_the_corrupt_arm() {
        // `BestiaryPortraitBackgroundBasedOnWorldEvilProviderPreferenceInfoElement.cs:22-29`:
        // the Desert Djinn (533) / Tomb Crawler (529) wrap the corrupt +
        // crimson underground-desert providers; the default `crimson == false`
        // picks the corrupt arm (tag 30, MapBG40).
        assert_eq!(portrait_backdrop(533), Some(("MapBG40", [255, 255, 255, 255])));
        assert_eq!(portrait_backdrop(529), Some(("MapBG40", [255, 255, 255, 255])));
        // `WorldGen.crimson == true` picks the crimson provider (tag 35,
        // MapBG41) — the same `Matches` arm.
        assert_eq!(
            portrait_backdrop_for_evil(533, true),
            Some(("MapBG41", [255, 255, 255, 255]))
        );
        assert_eq!(
            portrait_backdrop_for_evil(529, true),
            Some(("MapBG41", [255, 255, 255, 255]))
        );
        // The live info-page path threads the same flag
        // (`portrait_decorations` -> `draw_info_row`, a11-best-07-1), so the
        // rendered backdrop follows the world evil rather than the corrupt
        // default.
        let (backdrop, _) = portrait_decorations(533, UnlockState::CanShowPortraitOnly, true);
        assert_eq!(backdrop, Some(("MapBG41", [255, 255, 255, 255])));
        let (backdrop, _) = portrait_decorations(533, UnlockState::CanShowPortraitOnly, false);
        assert_eq!(backdrop, Some(("MapBG40", [255, 255, 255, 255])));
    }

    #[test]
    fn the_moon_lord_provider_paints_black() {
        // `MoonLordPortraitBackgroundProviderBestiaryInfoElement.cs:10-18`
        // (added at `BestiaryDatabaseNPCsPopulator.cs:550-551`): MapBG1 at
        // Color.Black. The Moon Lord (398) carries no tag rows, so its own
        // provider supplies both image and color.
        assert_eq!(portrait_backdrop(398), Some(("MapBG1", [0, 0, 0, 255])));
    }

    #[test]
    fn an_entry_without_providers_draws_no_backdrop() {
        // An id the populator tags with no background provider (the Rain
        // overlay element carries no image) — the pick is None and the
        // portrait rests on Slot_Back alone. The Goldfish (55) carries
        // Surface, so it DOES draw; a tagless id draws nothing.
        assert_eq!(portrait_backdrop(55), Some(("MapBG1", [255, 255, 255, 255])));
        // The Moon Lord's tagless roster neighbours: an id with no tag row
        // and no own provider (e.g. 999, outside the catalog) → None.
        assert_eq!(portrait_backdrop(999), None);
    }

    // --- W4-e23 final phase: the decorative overlays + the biome flavor -----

    /// `AddNPCBiomeRelationships_AddDecorations_Automated` (`:1942-1985`):
    /// the Demon Eye (2) carries NightTime → Visuals.Moon (tag 61); the
    /// Blue Slime (1) carries DayTime → Visuals.Sun (tag 60); the Worm
    /// (357) carries Rain (no Snow) → Visuals.Rain (tag 66). WRITTEN, NOT
    /// RUN (code-only mode).
    #[test]
    fn the_decorations_pass_appends_the_visuals_rows() {
        let tags = crate::bestiary_tags::entry_tags(2);
        assert!(tags.iter().any(|t| t.tag == 61), "the Demon Eye's moon");
        let tags = crate::bestiary_tags::entry_tags(1);
        assert!(tags.iter().any(|t| t.tag == 60), "the Blue Slime's sun");
        let tags = crate::bestiary_tags::entry_tags(357);
        assert!(tags.iter().any(|t| t.tag == 66), "the Worm's rain");
        // The Meteor Head (23) carries the Meteor biome → BOTH the moon
        // and the meteor overlays (`:1979-1983`), in that order.
        let tags = crate::bestiary_tags::entry_tags(23);
        let visual: Vec<u32> = tags.iter().map(|t| t.tag).filter(|&t| t >= 60).collect();
        assert_eq!(visual, vec![61, 65]);
    }

    /// `NPCPortraitInfoElement.cs:77-83` + `UIBestiaryNPCEntryPortrait.cs:42-55`:
    /// the overlays draw only when no preference-matched provider won the
    /// image, ordered by DisplayPriority (the Meteor Head's moon+meteor both
    /// carry 1 — entry order stands). WRITTEN, NOT RUN.
    #[test]
    fn the_portrait_overlays_ride_the_fallback_arm() {
        // The Demon Eye: NightTime's MapBG1 wins un-preferred, so the moon
        // overlay draws (MapBGOverlay4, White).
        assert_eq!(portrait_overlays(2, false), vec![("MapBGOverlay4", Some([255, 255, 255, 255]))]);
        // The Meteor Head: moon then meteor (stable DisplayPriority 1 ties).
        assert_eq!(
            portrait_overlays(23, false),
            vec![
                ("MapBGOverlay4", Some([255, 255, 255, 255])),
                ("MapBGOverlay7", Some([255, 255, 255, 255])),
            ]
        );
        // The Eater of Souls (6) carries a PREFERENCE-matched Corruption
        // provider with an image → flag2 true → NO overlays (`:77`).
        assert!(portrait_overlays(6, false).is_empty());
        // The Rain visual's tint is (200, 200, 200), not White
        // (`BestiaryDatabaseNPCsPopulator.cs:227`).
        assert_eq!(portrait_overlays(357, false), vec![("MapBGOverlay2", Some([200, 200, 200, 255]))]);
    }

    /// A08-0270 — `BestiaryPortraitBackgroundBasedOnWorldEvilProviderPreferenceInfoElement.
    /// Matches` (`:22-29`): the world-evil arm rides `WorldGen.crimson` (tag 35
    /// crimson / tag 30 corrupt), so the overlay fallback gate must use the
    /// same arm as `portrait_backdrop_for_evil`.
    #[test]
    fn a08_0270_portrait_overlays_follow_the_world_evil_arm() {
        for net in [529, 533] {
            assert!(portrait_overlays(net, false).is_empty());
            assert!(portrait_overlays(net, true).is_empty());
        }
        let src = include_str!("bestiary.rs").replace("\r\n", "\n");
        let start = src.find("pub fn portrait_overlays(").unwrap();
        let end = start + src[start..].find("\n}\n").unwrap();
        let body = &src[start..end];
        assert!(
            body.contains("t.tag == if crimson { crimson_tag } else { corrupt }"),
            "portrait_overlays must match the WorldGen.crimson arm"
        );
        assert!(
            src.contains("portrait_overlays(net_id, crimson)"),
            "portrait_decorations must pass crimson"
        );
    }

    /// A08-0273 — the icon anchor box is the `_npcCache.SetDefaults` width/height
    /// (`NPC.cs:17854-17855` scale bake): slime variants use their
    /// `SetDefaults_ForNetId` boxes, and the seven scaled kinds of A02-0007 use
    /// the baked `NpcKind::size` boxes.
    #[test]
    fn a08_0273_portrait_hitbox_uses_the_variant_and_baked_sizes() {
        let hit = |net_id: i32| {
            let e = crate::bestiary::ENTRIES
                .iter()
                .find(|e| e.net_id == net_id)
                .unwrap_or_else(|| panic!("missing entry {net_id}"));
            portrait_hitbox(e)
        };
        for (net_id, want) in [
            (1, (24.0, 18.0)),
            (-1, (24.0, 18.0)),
            (-3, (21.0, 17.0)),
            (-4, (14.0, 10.0)),
            (-5, (21.0, 17.0)),
            (-6, (25.0, 18.0)),
            (-7, (28.0, 21.0)),
            (-8, (24.0, 18.0)),
            (-9, (28.0, 21.0)),
            (-10, (26.0, 19.0)),
        ] {
            assert_eq!(hit(net_id), want, "slime net {net_id}");
        }
        for (net_id, want) in [
            (304, (37.0, 30.0)),
            (324, (18.0, 42.0)),
            (334, (21.0, 16.0)),
            (335, (25.0, 18.0)),
            (336, (20.0, 15.0)),
            (339, (18.0, 42.0)),
            (340, (16.0, 36.0)),
        ] {
            assert_eq!(hit(net_id), want, "baked kind net {net_id}");
        }
    }

    /// A08-0274 — `Main.cs:25807-25811`: only Floaty Gross (182) and Giant
    /// Cursed Skull (289) get `frame6.Height -= 2`; draw_portrait trims both the
    /// uv v-max and the drawn height.
    #[test]
    fn a08_0274_frame_trim_only_for_182_and_289() {
        assert_eq!(portrait_frame_trim(182), 2.0);
        assert_eq!(portrait_frame_trim(289), 2.0);
        assert_eq!(portrait_frame_trim(181), 0.0);
        assert_eq!(portrait_frame_trim(290), 0.0);
        let src = include_str!("bestiary.rs");
        let start = src.find("fn draw_portrait(").unwrap();
        let end = start + src[start..].find("\nfn ").unwrap();
        let body = &src[start..end];
        assert!(body.contains("uv[3] -= trim"), "source frame trimmed");
        assert!(body.contains("let draw_dh = dh - trim * scale"), "drawn height trimmed");
    }

    /// A08-0275 — `Main.cs:25857-25860`: the Butterfly (356) arm is
    /// `frame6.Height--`; draw_portrait applies the trim to both the uv
    /// v-max and the drawn height through `portrait_frame_trim`.
    #[test]
    fn a08_0275_butterfly_frame_trim_is_one_px() {
        assert_eq!(portrait_frame_trim(356), 1.0);
        assert_eq!(portrait_frame_trim(182), 2.0);
        assert_eq!(portrait_frame_trim(289), 2.0);
        assert_eq!(portrait_frame_trim(444), 0.0);
    }

    /// A08-0276 — `NPC.SetFrameSize` (`NPC.cs:67525-67533`, `:17828-17831`):
    /// portrait_data reports the loaded sheet's own frame
    /// `(width, height / npcFrameCount)` for the arms that used to return stale
    /// `SetDefaults` boxes (ServantOfCthulhu 20x20, EaterOfSouls 30x30,
    /// Harpy 34-wide, Shark 100x24).
    #[test]
    fn a08_0276_portrait_data_follows_set_frame_size() {
        let mut lk = full_bestiary_lookups();
        let strips: &[(i32, u32, u32)] = &[
            (5, 20, 64),
            (6, 42, 80),
            (48, 100, 516),
            (65, 120, 492),
        ];
        for &(net, w, h) in strips {
            let slot = lk.bestiary_sheet_index(net as u16).expect("sheet slot");
            lk.bestiary_npc_sheets[slot] = Some(tr_render::SheetRect {
                x: 0,
                y: 0,
                width: w,
                height: h,
                plain_frame: (0, 0),
            });
        }
        for &(net, w, h) in strips {
            let entry = crate::bestiary::ENTRIES
                .iter()
                .find(|e| e.net_id == net)
                .expect("bestiary entry");
            let rows = portrait_rows(net);
            let want_h = (h / rows) as f32;
            let (_sheet_i, frame_h, pw, ph, _tint) = portrait_data(entry, &lk);
            assert_eq!(
                (frame_h, pw, ph),
                (want_h, w as f32, want_h),
                "net {net} SetFrameSize frame"
            );
        }
        // The retail examples called out by the finding: NPC_5 20x64 / 2,
        // NPC_48 100x516 / 6.
        let e5 = crate::bestiary::ENTRIES
            .iter()
            .find(|e| e.net_id == 5)
            .unwrap();
        assert_eq!(portrait_rows(5), 2);
        assert_eq!(portrait_data(e5, &lk).1, 32.0);
        let e48 = crate::bestiary::ENTRIES
            .iter()
            .find(|e| e.net_id == 48)
            .unwrap();
        assert_eq!(portrait_rows(48), 6);
        let (_i, fh, pw, ph, _t) = portrait_data(e48, &lk);
        assert_eq!((pw, fh, ph), (100.0, 86.0, 86.0));
    }

    /// A08-0278 — `ChatManager.cs:157-171`: an empty or newline-only flavor
    /// string yields no snippets (`GetStringSize.Y == 0` -> panel height 16 px
    /// = `WrappedTextBottomPadding 20 * 0.8`), not one empty 24 px row.
    #[test]
    fn a08_0278_empty_flavor_wrap_has_no_lines() {
        assert!(split_wrapped_lines("").is_empty());
        assert!(split_wrapped_lines("\n").is_empty());
        assert!(split_wrapped_lines("\n\n").is_empty());
        assert_eq!(split_wrapped_lines("a"), vec!["a".to_string()]);
        assert_eq!(split_wrapped_lines("a\n"), vec!["a".to_string()]);
        assert_eq!(
            split_wrapped_lines("a\nb"),
            vec!["a".to_string(), "b".to_string()]
        );
    }

    /// `UIBestiaryNPCEntryPortrait.cs:53`: an overlay without its own color
    /// takes `Color.Lerp(White, portraitColor, 0.5)` — the byte-space
    /// truncating lerp (`ui/color.rs::lerp`, c2388). WRITTEN, NOT RUN.
    #[test]
    fn the_overlay_color_lerps_toward_the_portrait_color() {
        // The night portrait color (35, 40, 40): (255+35)/2 = 145,
        // (255+40)/2 = 147.5 → 147 (the byte-space truncating lerp).
        assert_eq!(
            npc_portrait_overlay_color(None, [35, 40, 40, 255]),
            [145, 147, 147, 255]
        );
        // An own color wins outright.
        assert_eq!(
            npc_portrait_overlay_color(Some([1, 2, 3, 255]), [35, 40, 40, 255]),
            [1, 2, 3, 255]
        );
    }

    /// `TryGivingEntryFlavorTextIfItIsMissing` (`BestiaryDatabaseNPCsPopulator.cs:685-714`,
    /// run by `ApplyPass` at `:549`): the pass walks only the registered
    /// `_entries`, and every one of the 546 roster entries already carries a
    /// `Bestiary_FlavorText.npc_<Const>` row — the factory adds the element, so
    /// `:687-690` returns early and the biome fallback never fires for a
    /// visible entry. The hidden ids (`25`/`30`/`128`, `Hide = true`) are
    /// never registered: `FindEntryByNPCID` hands them the shared, cleared
    /// `_trashEntry` (`BestiaryDatabase.cs:52-60`), so `flavor_fallback_key`
    /// returns `None` for them too.
    #[test]
    fn the_biome_flavor_fallback_is_dead_for_hidden_ids() {
        use crate::bestiary_tags::flavor_fallback_key;
        assert_eq!(flavor_fallback_key(25), None);
        assert_eq!(flavor_fallback_key(30), None);
        assert_eq!(flavor_fallback_key(128), None);
        assert_eq!(flavor_fallback_key(22), None);
        assert_eq!(flavor_fallback_key(23), None);
        // A visible entry's factory key exists (`:687-690` early return): the
        // Guide (22) carries its own per-NPC row, not a biome fallback.
        let entry = crate::bestiary::ENTRIES.iter().find(|e| e.net_id == 22).unwrap();
        assert_eq!(flavor_text_key(entry), "Bestiary_FlavorText.npc_Guide");
        assert!(crate::bestiary_tags::entry_tags(25).is_empty());
    }

    /// The Misc spawn-condition row contract: the gate is
    /// `FilterProviderInfoElement.ProvideUIElement` (`:57-64` — null when
    /// `HideInPortraitInfo` or `UnlockState == NotKnownAtAll_0`), and the group
    /// is ordered by `UIBestiaryEntryInfoPage.AddInfoToList` (`:142`) through
    /// `GetIndividualElementPriority` (`:165-172`) over
    /// `IBestiaryPrioritizedElement.OrderPriority`
    /// (`SpawnConditionBestiaryInfoElement.cs:13`; the -1f/-2f values are set
    /// in `BestiaryDatabaseNPCsPopulator.cs:36-91`, `:185`, `:191`): the biome
    /// rows (0) before the Times (-1) before the Events (-2). `order_priority`
    /// is the port of `OrderPriority`, NOT `DisplayTextPriority`.
    #[test]
    fn the_spawn_condition_rows_order_and_gate() {
        let tags = crate::bestiary_tags::TAGS;
        assert!(tags[58].hide_in_portrait_info, "Events.Blizzard hides");
        assert!(!tags[4].hide_in_portrait_info, "Events.Rain shows");
        assert_eq!(tags[0].order_priority, 0.0); // Biomes.Surface
        assert_eq!(tags[1].order_priority, -1.0); // Times.DayTime
        assert_eq!(tags[4].order_priority, -2.0); // Events.Rain
        // The Blue Slime (1): the production row builder returns Surface (0)
        // then DayTime (-1), skipping the Visuals.Sun row (empty key).
        assert_eq!(
            spawn_condition_tag_rows(1, UnlockState::CanShowStats),
            vec![0, 1]
        );
        // The Meteor Head (23): only its biome row; the Visuals rows (61/65,
        // empty key) never produce a spawn-condition row.
        let meteor = spawn_condition_tag_rows(23, UnlockState::CanShowStats);
        assert_eq!(meteor, vec![22]);
        assert!(meteor.iter().all(|&t| t != 61 && t != 65), "no Visuals row");
        // Tier 0 (`NotKnownAtAll_0`) produces no spawn-condition row at all.
        assert!(spawn_condition_tag_rows(1, UnlockState::NotKnownAtAll).is_empty());
        assert!(spawn_condition_tag_rows(23, UnlockState::NotKnownAtAll).is_empty());
    }

    /// W4-e23 final 2 — the bestiary NOTES compose contract
    /// (`UIBestiaryInfoItemLine.cs:140-159` -> `Item.BestiaryNotes` ->
    /// `Main.cs:21752-21760`): the writer joins the non-whitespace
    /// condition descriptions with `"\n"`, the tooltip tail splits them
    /// back into white rows; a whitespace-only cache prints nothing
    /// (`IsNullOrWhiteSpace`); the hover gate refuses the locked line
    /// (`_hideMouseOver`, `:38`/`:115`). The f28 salvage's
    /// `HoverFlags.bestiary_notes` consumes the SAME string — this pins
    /// the e23 writer half of the f28c compose. WRITTEN, NOT RUN.
    #[test]
    fn the_bestiary_notes_compose_contract() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        // The writer: two conditions + a whitespace one dropped.
        let notes = bestiary_notes(&[Some("Expert only"), Some("  "), Some("Master only")]);
        assert_eq!(notes, "Expert only\nMaster only");
        // The reader: one white row per line, in order.
        let rows = crate::ui::tooltip::bestiary_note_rows(Some(&notes));
        assert_eq!(
            rows,
            vec![
                ("Expert only".to_string(), [1.0, 1.0, 1.0, 1.0]),
                ("Master only".to_string(), [1.0, 1.0, 1.0, 1.0]),
            ]
        );
        // The empty/whitespace cache prints nothing (`:21753`).
        assert!(crate::ui::tooltip::bestiary_note_rows(Some("")).is_empty());
        assert!(crate::ui::tooltip::bestiary_note_rows(Some(" \n ")).is_empty());
        assert!(crate::ui::tooltip::bestiary_note_rows(None).is_empty());
        // The gate: hovered + unlocked shows, locked never does.
        assert!(info_item_shows_tooltip(true, false));
        assert!(!info_item_shows_tooltip(true, true));
        assert!(!info_item_shows_tooltip(false, false));
        // The full pipeline through item_tooltip_lines: the notes ride
        // the context onto the tail (the last rows after the item's own).
        let d = crate::registry::get(23).expect("the gel row");
        let lines = crate::ui::tooltip::item_tooltip_lines(
            23,
            d,
            crate::ui::tooltip::TooltipContext {
                bestiary_notes: Some(&notes),
                ..Default::default()
            },
        );
        let tail: Vec<&str> = lines.iter().rev().take(2).map(|(s, _)| s.as_str()).collect();
        assert_eq!(tail, vec!["Master only", "Expert only"]);
    }
}

/// A `Lookups` with the full 441-slot `bestiary_npc_sheets` table
/// (`Lookups::default()` leaves it empty) — the exact runtime length, so
/// an index past the table's end panics the way the Solar Selenian arm's
/// `[174]` did (`BUG_REPORT.md` §15). The sheet sizes are a stand-in for
/// the content (each 22x448); tests that pin a real strip override its
/// slot (`the_solar_selenian_page_resolves_its_own_sheet`). Module-level
/// (not inside `tests`) so the portrait-tail witnesses below share it.
#[cfg(test)]
fn full_bestiary_lookups() -> Lookups {
    let mut lk = Lookups::default();
    lk.atlas_size = (8192, 8192);
    lk.bestiary_npc_sheets = crate::assets::BESTIARY_NPC_SHEET_IDS
        .iter()
        .map(|_| {
            Some(tr_render::SheetRect {
                x: 0,
                y: 0,
                width: 22,
                height: 8 * 56,
                plain_frame: (0, 0),
            })
        })
        .collect();
    lk
}

/// `Utils.PrettifyPercentDisplay` (`Utils.cs:1132-1136`) for a drop-rate
/// value: the C# call site picks `"P4"` under 0.1 % and the default `"P"`
/// (two decimals) otherwise (`UIBestiaryInfoItemLine.cs:95-99`), and only
/// the `dropRate == 1f` case bypasses the formatter for a literal "100%"
/// (`:100-107`). The trailing zeros are trimmed.
/// .NET Framework `Single.ToString("P"/"P2"/"P4")` rounds a tie half away from
/// zero (`0.125` -> `0.13%`, `6.25` -> `6.3%`): Rust's `{:.2}` is ties-to-even
/// (`0.12%`). The percent is scaled in `f32` first (`1/800f32 * 100f32` is
/// exactly `0.125f32`), then rounded half away from zero and trimmed through
/// [`trim_percent`].
fn format_percent_half_away(percent: f32, decimals: usize) -> String {
    let scaled = (percent * 100.0) as f64;
    let m = 10f64.powi(decimals as i32);
    // Percentages here are never negative; floor(x + 0.5) is half-away-from-zero.
    let rounded = (scaled * m + 0.5).floor() / m;
    trim_percent(&format!("{:.*}%", decimals, rounded))
}

fn prettify_percent_display(rate: f32) -> String {
    if rate == 1.0 {
        return "100%".to_string();
    }
    if rate < 0.001 {
        return format_percent_half_away(rate, 4);
    }
    format_percent_half_away(rate, 2)
}

/// `Utils.PrettifyPercentDisplay(report.CompletionPercent, "P2")`
/// (`UIBestiaryTest.cs:192-199`): the completion share is ALWAYS formatted
/// with the two-decimal `"P2"` spec — the drop-rate `"P4"` sub-0.1 %
/// branch (`UIBestiaryInfoItemLine.cs:95-99`) never applies here, even
/// though the current 546-entry roster's smallest step (0.183 %) keeps the
/// difference latent.
fn prettify_completion_percent(fraction: f32) -> String {
    format_percent_half_away(fraction, 2)
}

/// The trailing-zero trim of `PrettifyPercentDisplay`: `TrimEnd('0', '%', ' ')`
/// then `TrimEnd('.', ' ')` then `TrimStart('0', ' ')`.
fn trim_percent(s: &str) -> String {
    let trimmed = s
        .trim_end_matches(['0', '%', ' '])
        .trim_end_matches(['.', ' ']);
    format!("{}%", trimmed.trim_start_matches(['0', ' ']))
}

    /// W4-c10 roster tail — the twelve critters' portrait arms: each
    /// entry resolves its own sheet slot (the table grew 189 → 201), and
    /// the portrait frame rides `NPC.SetFrameSize` (`NPC.cs:67525-67533`)
    /// plus the SetDefaults tail's overwrite (`NPC.cs:17828-17831`):
    /// `frame = new Rectangle(0, 0, TextureAssets.Npc[type].Width(),
    /// TextureAssets.Npc[type].Height() / Main.npcFrameCount[type])`.
    /// The six gold critters therefore draw the sheet's own width and
    /// row height (2/5/7/3/13/2/6 rows, `Main.cs:67082`) — never the
    /// SetDefaults hitbox (c2406/c2414; the fixture sheet is 22x448).
    /// The worm/grub arms ride the same rule.
    #[test]
    fn w4_c10_tail_the_critter_portraits_rest_their_set_defaults_boxes() {
        let lk = full_bestiary_lookups();
        // (net id, rows, frame w, frame h). All twelve draw the sheet's
        // frame: width 22, `448 / rows` integer-divided.
        let rows = [
            (357, 2.0, 22.0, 224.0),
            (442, 5.0, 22.0, 89.0),
            (443, 7.0, 22.0, 64.0),
            (444, 3.0, 22.0, 149.0),
            (445, 13.0, 22.0, 34.0),
            (446, 2.0, 22.0, 224.0),
            (447, 6.0, 22.0, 74.0),
            (448, 2.0, 22.0, 224.0),
            (484, 2.0, 22.0, 224.0),
            (485, 4.0, 22.0, 112.0),
            (486, 4.0, 22.0, 112.0),
            (487, 4.0, 22.0, 112.0),
        ];
        for (net_id, count, bw, bh) in rows {
            let entry = crate::bestiary::ENTRIES
                .iter()
                .find(|e| e.net_id == net_id)
                .unwrap_or_else(|| panic!("net {net_id} critter entry"));
            let slot = lk
                .bestiary_sheet_index(net_id as u16)
                .unwrap_or_else(|| panic!("net {net_id} sheet slot"));
            assert!(slot < crate::assets::BESTIARY_NPC_SHEET_IDS.len());
            assert!(entry_sheet(&lk, entry).is_some(), "net {net_id} sheet");
            let (_sheet_i, frame_h, w, h, tint) = portrait_data(entry, &lk);
            assert_eq!((w, h), (bw, bh), "net {net_id} box");
            // `SetFrameSize`'s integer division (`NPC.cs:67525-67533`):
            // 448 / 5 = 89, not 89.6.
            assert_eq!(
                frame_h,
                (448.0f32 / count as f32).floor(),
                "net {net_id} the {count}-row frame"
            );
            assert!(tint.iter().all(|c| c.is_finite()), "net {net_id} tint");
        }
        assert_eq!(
            lk.bestiary_npc_sheets.len(),
            crate::assets::BESTIARY_NPC_SHEET_IDS.len()
        );
    }

    /// W4-c10 — the waterfowl family's portrait arms: the four visible entries
    /// resolve their own sheet slot and draw the sheet's own frame —
    /// `SetFrameSize` sets `(texture.Width, texture.Height /
    /// npcFrameCount)` (`NPC.cs:67525-67533`), an INTEGER division, so the
    /// 22x448 fixture gives 22x29. The 22x26/28x22 SetDefaults rects
    /// (`NPC.cs:13615-13660`/`:16741-16762`) are only the anchor hitbox.
    #[test]
    fn w4_c10_the_waterfowl_portraits_rest_their_set_defaults_boxes() {
        let lk = full_bestiary_lookups();
        for (net_id, bw, bh, kind) in [
            (362, 22.0, 29.0, NpcKind::Duck),
            (364, 22.0, 29.0, NpcKind::DuckWhite),
            (602, 22.0, 29.0, NpcKind::Seagull),
            (608, 22.0, 29.0, NpcKind::Grebe),
        ] {
            // Only the four visible cards have slots; 363/365/603/609 are
            // `Hide = true` folds onto them (`NPCID.cs:8186-8202`, c3823) and
            // carry no bestiary card or sheet slot.
            let entry = crate::bestiary::ENTRIES
                .iter()
                .find(|e| e.net_id == net_id)
                .unwrap_or_else(|| panic!("net {net_id} waterfowl entry"));
            assert_eq!(entry.kind, kind, "net {net_id} waterfowl kind");
            // The sheet slot resolves (the table carries the id now).
            let slot = lk
                .bestiary_sheet_index(net_id as u16)
                .unwrap_or_else(|| panic!("net {net_id} sheet slot"));
            assert!(slot < crate::assets::BESTIARY_NPC_SHEET_IDS.len());
            assert!(entry_sheet(&lk, &entry).is_some(), "net {net_id} sheet");
            let (_sheet_i, frame_h, w, h, tint) = portrait_data(&entry, &lk);
            assert_eq!((w, h), (bw, bh), "net {net_id} box");
            // `frame.Height = texture.Height / npcFrameCount` (`NPC.cs:66666`)
            // is int division: 448/15 = 29.
            assert_eq!(frame_h, 29.0, "net {net_id} the 15-row frame");
            assert!(tint.iter().all(|c| c.is_finite()), "net {net_id} tint");
        }
        // The table and the vec stay the same length (the drift guard).
        assert_eq!(
            lk.bestiary_npc_sheets.len(),
            crate::assets::BESTIARY_NPC_SHEET_IDS.len()
        );
    }

    /// W4-d38 crossnote — the portrait-slot gap close (research/108 §5's
    /// d38 half): the wave's visible entries each resolve their OWN sheet
    /// slot (appended in ENTRIES order), and the portrait rides the sheet's
    /// row height over the verbatim `Main.npcFrameCount` value — the
    /// real-dims strips (`tools/_d38_dims.json`, the `d38_sheet_tests`
    /// STRIPS table). The 286 row is the INTEGER division 170/3 = 56 (the
    /// 2 px tail dropped, `NPC.SetFrameSize` `NPC.cs:66661-66669`).
    /// The Pumpking Blade (328) is Hide=true and has no database row, so it
    /// has no portrait either — its row is culled with the hidden kinds.
    #[test]
    fn w4_d38_crossnote_the_portrait_slots_ride_the_real_strips() {
        // (net id, sheet w, sheet h, npcFrameCount) — the real .xnb dims.
        let strips: &[(i32, u32, u32, u32)] = &[
            (281, 40, 168, 3), (282, 40, 168, 3), (283, 40, 168, 3),
            (284, 44, 168, 3), (285, 42, 168, 3), (286, 40, 170, 3),
            (287, 44, 896, 16), (289, 52, 384, 6), (290, 66, 816, 12),
            (291, 68, 1260, 21), (292, 60, 1260, 21), (293, 60, 1200, 20),
            (294, 40, 896, 16), (295, 40, 840, 15), (296, 40, 840, 15),
            (297, 30, 120, 5), (298, 30, 120, 5), (299, 50, 192, 6),
            (300, 20, 96, 6), (301, 44, 270, 5), (302, 40, 56, 2),
            (303, 48, 280, 7), (304, 48, 80, 2), (316, 40, 224, 4),
            (317, 48, 64, 2), (318, 40, 64, 2), (322, 32, 896, 16),
            (323, 42, 840, 15), (324, 36, 896, 16),
            (333, 38, 76, 2), (334, 38, 76, 2), (335, 38, 76, 2),
            (336, 38, 76, 2), (337, 48, 280, 7),
        ];
        assert_eq!(strips.len(), 34);
        let mut lk = full_bestiary_lookups();
        // The real dims per slot (the stand-in table above is uniform).
        for &(net, w, h, _rows) in strips {
            let slot = lk.bestiary_sheet_index(net as u16)
                .unwrap_or_else(|| panic!("NPC_{net} has no portrait slot"));
            lk.bestiary_npc_sheets[slot] = Some(tr_render::SheetRect {
                x: 0, y: 0, width: w, height: h, plain_frame: (0, 0),
            });
        }
        for &(net, w, h, rows) in strips {
            let entry = crate::bestiary::ENTRIES.iter()
                .find(|e| e.net_id == net)
                .unwrap_or_else(|| panic!("NPC_{net} has no bestiary entry"));
            assert!(entry_sheet(&lk, entry).is_some(), "NPC_{net} sheet resolves");
            let (_i, frame_h, fw, fh, _tint) = portrait_data(entry, &lk);
            let want = (h as i32 / rows as i32) as f32;
            assert_eq!(frame_h, want, "NPC_{net} row height (SetFrameSize)");
            assert_eq!(fw, w as f32, "NPC_{net} frame keeps the sheet width");
            assert_eq!(fh, want, "NPC_{net} draw height == row height");
            // The portrait's source rect is exactly one row of the strip.
            let sheet = entry_sheet(&lk, entry).unwrap();
            let frames_y = portrait_frames_y(sheet.height, frame_h);
            let uv = sheet_frame_uv(sheet, lk.atlas_size, 1, frames_y, 0);
            assert!((uv[3] - uv[1] - frame_h / lk.atlas_size.1 as f32).abs() < 1e-6,
                "NPC_{net} frame-0 UV spans one row");
        }
    }

    /// c2391/c2394/c2397/c2398/c2399/c2403 — the boss / Lunar-pillar /
    /// firefly portrait arms follow `NPC.SetFrameSize` (`NPC.cs:67530`,
    /// run at the top of `DrawNPCDirect`, `Main.cs:22939`):
    /// `frame = new Rectangle(0, 0, TextureAssets.Npc[type].Width(),
    /// TextureAssets.Npc[type].Height() / Main.npcFrameCount[type])`.
    /// The real retail `.xnb` dims are pinned per strip below; the row
    /// count comes from `Main.npcFrameCount` (`portrait_rows`).
    #[test]
    fn the_boss_and_pillar_portrait_frames_follow_set_frame_size() {
        // (net id, kind, sheet w, sheet h, C# frame w, C# frame h)
        let rows: &[(i32, NpcKind, u32, u32, f32, f32)] = &[
            (4, NpcKind::EyeOfCthulhu, 110, 996, 110.0, 166.0),
            (245, NpcKind::Golem, 186, 1218, 186.0, 174.0),
            (668, NpcKind::Deerclops, 1090, 1200, 1090.0, 150.0),
            (355, NpcKind::Firefly, 10, 64, 10.0, 16.0),
            (358, NpcKind::LightningBug, 14, 64, 14.0, 16.0),
            (654, NpcKind::Lavafly, 14, 64, 14.0, 16.0),
            (677, NpcKind::Shimmerfly, 88, 110, 88.0, 27.0),
            (405, NpcKind::StardustCellBig, 52, 216, 52.0, 54.0),
            (406, NpcKind::StardustCellSmall, 30, 60, 30.0, 30.0),
            (407, NpcKind::StardustJellyfishBig, 70, 370, 70.0, 74.0),
            (409, NpcKind::StardustSpiderBig, 46, 420, 46.0, 38.0),
            (411, NpcKind::StardustSoldier, 46, 726, 46.0, 66.0),
            (415, NpcKind::SolarDrakomire, 102, 560, 102.0, 56.0),
            (416, NpcKind::SolarDrakomireRider, 138, 800, 138.0, 80.0),
            (417, NpcKind::SolarSroller, 56, 1080, 56.0, 72.0),
            (418, NpcKind::SolarCorite, 52, 416, 52.0, 52.0),
            (419, NpcKind::SolarSelenian, 76, 1224, 76.0, 72.0),
            (420, NpcKind::NebulaFloater, 44, 312, 44.0, 52.0),
            (421, NpcKind::BrainSuckler, 50, 252, 50.0, 42.0),
            (423, NpcKind::NebulaBeast, 68, 648, 68.0, 54.0),
            (424, NpcKind::Predictor, 50, 792, 50.0, 66.0),
            (425, NpcKind::VortexRifleman, 52, 910, 52.0, 70.0),
            (426, NpcKind::VortexHunter, 66, 1050, 66.0, 70.0),
            (427, NpcKind::VortexAlien, 48, 396, 48.0, 44.0),
            (428, NpcKind::VortexHeadcrab, 44, 170, 44.0, 34.0),
            (429, NpcKind::VortexSoldier, 46, 660, 46.0, 66.0),
            // Default arm (no per-kind arm, e.g. Butcher 460): the sheet
            // frame replaces the 32x32 stand-in once the sheet loads.
            (460, NpcKind::Butcher, 48, 832, 48.0, 52.0),
        ];
        let mut lk = full_bestiary_lookups();
        for &(net, _, w, h, _, _) in rows {
            if let Some(slot) = lk.bestiary_sheet_index(net as u16) {
                lk.bestiary_npc_sheets[slot] = Some(tr_render::SheetRect {
                    x: 0,
                    y: 0,
                    width: w,
                    height: h,
                    plain_frame: (0, 0),
                });
            }
        }
        for &(net, kind, _, _, want_w, want_h) in rows {
            let entry = crate::bestiary::BestiaryEntryDef {
                credit_id: "",
                net_id: net,
                kind,
                variant: None,
                quick_unlock: false,
                name: "",
            };
            let (_sheet_i, frame_h, w, h, tint) = portrait_data(&entry, &lk);
            assert_eq!(
                (frame_h, w, h),
                (want_h, want_w, want_h),
                "net {net} {kind:?} frame (SetFrameSize)"
            );
            assert!(tint.iter().all(|c| c.is_finite()));
        }
        // `NPCID.FromNetId` unwinds the negative slime net ids for the
        // frame divisor (`-1/-2` -> 81, `-3..=-10` -> 1; both two-row
        // strips), and the pillar mobs ride `Main.npcFrameCount`.
        assert_eq!(portrait_rows(-1), 2);
        assert_eq!(portrait_rows(-3), 2);
        assert_eq!(portrait_rows(419), 17);
    }

    /// c2393 — `DrawNPCDirect_Deerclops` (`Main.cs:26930-27015`) draws the
    /// 1090x1200 NPC_668 sheet as a 5x5 grid: `value.Frame(5, 5,
    /// frame.Y / 5, frame.Y % 5, 2, 2)` is the 218x240 cell plus
    /// `Utils.Frame`'s +2/+2 size offset = 220x242; `origin =
    /// rectangle.Size() * (0.5, 1)`, `origin.Y -= 4`, and `origin.X` is 106
    /// for `spriteDirection == 1` else `rectangle.Width - 106` (the icon's
    /// default -1 -> 114).
    #[test]
    fn the_deerclops_portrait_uses_the_5x5_grid_cell() {
        let sheet = tr_render::SheetRect {
            x: 0,
            y: 0,
            width: 1090,
            height: 1200,
            plain_frame: (0, 0),
        };
        let (uv, size, origin) = deerclops_portrait_cell(&sheet, (8192, 8192), 0, -1);
        assert_eq!(size, [220.0, 242.0]);
        assert_eq!(origin, [114.0, 238.0]);
        assert_eq!(uv, [0.0, 0.0, 220.0 / 8192.0, 242.0 / 8192.0]);
        // Cell 7 is column 1 / row 2 (x 218, y 480); the +1 facing arm uses
        // origin.X = 106.
        let (uv, _, origin) = deerclops_portrait_cell(&sheet, (8192, 8192), 7, 1);
        assert_eq!(origin, [106.0, 238.0]);
        assert_eq!(
            uv,
            [
                218.0 / 8192.0,
                480.0 / 8192.0,
                438.0 / 8192.0,
                722.0 / 8192.0
            ]
        );
    }

    /// c2396 (a04-084) — the Dark Mage pair (564/565) does not draw its
    /// `FindFrame` 80x80 `frame` rect: `DrawNPCDirect`'s dedicated arm
    /// (`Main.cs:24374-24389`) samples the 5x9 grid cell 120x108 of the
    /// 600x972 sheet (`Frame(5, 9, frame.Y / 9, frame.Y % 9)`, `Utils.Frame`
    /// integer-divides), anchored on `NPC.Bottom` with origin
    /// `(52 | width - 52, height - 10)`. The old portrait_data arms gave a
    /// 34x48.6 frame.
    #[test]
    fn the_dark_mage_pair_draws_the_5x9_grid_cell() {
        let sheet = tr_render::SheetRect {
            x: 0,
            y: 0,
            width: 600,
            height: 972,
            plain_frame: (0, 0),
        };
        let (uv, size, origin) = dark_mage_portrait_cell(&sheet, (8192, 8192), 0, -1);
        assert_eq!(size, [120.0, 108.0]);
        assert_eq!(origin, [68.0, 98.0]);
        assert_eq!(uv, [0.0, 0.0, 120.0 / 8192.0, 108.0 / 8192.0]);
        // Cell 10 is column 1 (`frame.Y / 9`) and row 1 (`frame.Y % 9`).
        let (uv, _, origin) = dark_mage_portrait_cell(&sheet, (8192, 8192), 10, 1);
        assert_eq!(origin, [52.0, 98.0]);
        assert_eq!(
            uv,
            [
                120.0 / 8192.0,
                108.0 / 8192.0,
                240.0 / 8192.0,
                216.0 / 8192.0
            ]
        );
        // The arm draws `spriteEffects ^ FlipHorizontally`: the icon's default
        // `spriteDirection == -1` flips, direction 1 cancels the flip.
        let flipped = crate::render::entities::flip_uv(uv, -1 != 1);
        assert_eq!(
            flipped,
            [
                240.0 / 8192.0,
                108.0 / 8192.0,
                120.0 / 8192.0,
                216.0 / 8192.0
            ]
        );
        // portrait_data now reports `SetFrameSize` (600x972 / 9 = 600x108),
        // not the stale 34x48.6.
        let mut lk = full_bestiary_lookups();
        // 564 is `Hide = true` (c3823 — no bestiary card/slot); 565 is the
        // visible T3 Dark Mage card.
        for net in [565i32] {
            let slot = lk.bestiary_sheet_index(net as u16).expect("sheet slot");
            lk.bestiary_npc_sheets[slot] = Some(sheet);
        }
        for (net, kind) in [(565i32, NpcKind::DD2DarkMageT3)] {
            let entry = crate::bestiary::BestiaryEntryDef {
                credit_id: "",
                net_id: net,
                kind,
                variant: None,
                quick_unlock: false,
                name: "",
            };
            let (_i, frame_h, w, h, _tint) = portrait_data(&entry, &lk);
            assert_eq!((frame_h, w, h), (108.0, 600.0, 108.0), "net {net}");
        }
    }

    /// c2395/c2400/c2401/c2404/c2405 — `NPC.SetFrameSize`
    /// (`NPC.cs:67530`, run at the top of `DrawNPCDirect`, `Main.cs:22939`):
    /// `frame = new Rectangle(0, 0, TextureAssets.Npc[type].Width(),
    /// TextureAssets.Npc[type].Height() / Main.npcFrameCount[type])`.
    /// The sheet dims below are the measured retail `NPC_<id>.xnb` sizes
    /// and the divisor is `Main.npcFrameCount` (`Main.cs:2047-2119`, via
    /// `portrait_rows`). The old literals were the `SetDefaults` hitboxes.
    #[test]
    fn the_f273_sheet_frame_portraits_follow_set_frame_size() {
        // (net id, kind, sheet w, sheet h, C# frame w, C# frame h)
        let rows: &[(i32, NpcKind, u32, u32, f32, f32)] = &[
            // c2395 — boss / fishron arms
            (113, NpcKind::WallOfFlesh, 142, 212, 142.0, 106.0),
            (134, NpcKind::TheDestroyer, 50, 102, 50.0, 102.0),
            (370, NpcKind::DukeFishron, 202, 1298, 202.0, 162.0),
            (372, NpcKind::Sharkron, 120, 296, 120.0, 74.0),
            // c2400 — Pumpkin Moon family
            (305, NpcKind::Scarecrow1, 44, 420, 44.0, 70.0),
            (306, NpcKind::Scarecrow2, 44, 420, 44.0, 70.0),
            (307, NpcKind::Scarecrow3, 44, 420, 44.0, 70.0),
            (308, NpcKind::Scarecrow4, 44, 420, 44.0, 70.0),
            (309, NpcKind::Scarecrow5, 44, 420, 44.0, 70.0),
            (310, NpcKind::Scarecrow6, 42, 840, 42.0, 56.0),
            (311, NpcKind::Scarecrow7, 42, 840, 42.0, 56.0),
            (312, NpcKind::Scarecrow8, 42, 840, 42.0, 56.0),
            (313, NpcKind::Scarecrow9, 42, 840, 42.0, 56.0),
            (314, NpcKind::Scarecrow10, 42, 870, 42.0, 58.0),
            (326, NpcKind::Splinterling, 36, 784, 36.0, 56.0),
            (315, NpcKind::HeadlessHorseman, 116, 990, 116.0, 90.0),
            (325, NpcKind::MourningWood, 248, 1880, 248.0, 188.0),
            (327, NpcKind::Pumpking, 102, 1368, 102.0, 114.0),
            (329, NpcKind::Hellhound, 68, 440, 68.0, 44.0),
            (330, NpcKind::Poltergeist, 72, 656, 72.0, 82.0),
            // c2400/c2401 — Frost Moon family
            (345, NpcKind::IceQueen, 250, 1260, 250.0, 210.0),
            (346, NpcKind::SantaNK1, 126, 1440, 126.0, 160.0),
            (347, NpcKind::ElfCopter, 84, 480, 84.0, 60.0),
            (349, NpcKind::NutcrackerSpinning, 66, 784, 66.0, 98.0),
            (350, NpcKind::ElfArcher, 46, 960, 46.0, 48.0),
            (351, NpcKind::Krampus, 82, 1340, 82.0, 134.0),
            (352, NpcKind::Flocko, 58, 348, 58.0, 58.0),
            (338, NpcKind::ZombieElf, 46, 720, 46.0, 48.0),
            (339, NpcKind::ZombieElfBeard, 46, 720, 46.0, 48.0),
            (340, NpcKind::ZombieElfGirl, 46, 720, 46.0, 48.0),
            (341, NpcKind::PresentMimic, 32, 288, 32.0, 48.0),
            (342, NpcKind::GingerbreadMan, 36, 144, 36.0, 48.0),
            (343, NpcKind::Yeti, 82, 900, 82.0, 90.0),
            (344, NpcKind::Everscream, 240, 1900, 240.0, 190.0),
            // c2401 — zombie / pirate / eye arms
            (52, NpcKind::DoctorBones, 34, 156, 34.0, 52.0),
            (53, NpcKind::TheGroom, 34, 162, 34.0, 54.0),
            (132, NpcKind::BaldZombie, 34, 126, 34.0, 42.0),
            (161, NpcKind::ZombieEskimo, 34, 144, 34.0, 48.0),
            (186, NpcKind::PincushionZombie, 34, 144, 34.0, 48.0),
            (187, NpcKind::SlimedZombie, 34, 144, 34.0, 48.0),
            (188, NpcKind::SwampZombie, 34, 144, 34.0, 48.0),
            (189, NpcKind::TwiggyZombie, 34, 144, 34.0, 48.0),
            (200, NpcKind::FemaleZombie, 34, 156, 34.0, 52.0),
            (223, NpcKind::ZombieRaincoat, 34, 144, 34.0, 48.0),
            (212, NpcKind::PirateDeckhand, 40, 896, 40.0, 56.0),
            (213, NpcKind::PirateCaptainsMate, 60, 896, 60.0, 56.0),
            (214, NpcKind::PirateArcher, 60, 1200, 60.0, 60.0),
            (215, NpcKind::PirateCorsair, 60, 1200, 60.0, 60.0),
            (216, NpcKind::PirateCaptain, 60, 1200, 60.0, 60.0),
            (190, NpcKind::CataractEye, 38, 48, 38.0, 24.0),
            (191, NpcKind::SleepyEye, 38, 48, 38.0, 24.0),
            (192, NpcKind::DialatedEye, 38, 48, 38.0, 24.0),
            (193, NpcKind::GreenEye, 36, 48, 36.0, 24.0),
            (194, NpcKind::PurpleEye, 36, 48, 36.0, 24.0),
            // c2404 — literal arms over packed sheets
            (140, NpcKind::PossessedArmor, 40, 840, 40.0, 56.0),
            (582, NpcKind::LarvaeAntlion, 34, 144, 34.0, 24.0),
            (621, NpcKind::BloodEelHead, 38, 74, 38.0, 74.0),
            (624, NpcKind::Gnome, 32, 462, 32.0, 42.0),
            (625, NpcKind::SeaTurtle, 56, 360, 56.0, 30.0),
            (626, NpcKind::Seahorse, 20, 132, 20.0, 22.0),
            (627, NpcKind::GoldSeahorse, 20, 132, 20.0, 22.0),
            (628, NpcKind::Dandelion, 70, 782, 70.0, 46.0),
            (629, NpcKind::IceMimic, 32, 276, 32.0, 46.0),
            (546, NpcKind::Tumbleweed, 42, 42, 42.0, 42.0),
            (319, NpcKind::ZombieDoctor, 34, 144, 34.0, 48.0),
            (320, NpcKind::ZombieSuperman, 34, 144, 34.0, 48.0),
            (321, NpcKind::ZombiePixie, 38, 144, 38.0, 48.0),
            (331, NpcKind::ZombieXmas, 34, 144, 34.0, 48.0),
            (332, NpcKind::ZombieSweater, 34, 144, 34.0, 48.0),
            (489, NpcKind::BloodZombie, 40, 414, 40.0, 46.0),
            // c2405 — W4-d37/d41 arms passing the hitbox width
            (43, NpcKind::ManEater, 52, 108, 52.0, 36.0),
            (56, NpcKind::Snatcher, 52, 108, 52.0, 36.0),
            (175, NpcKind::AngryTrapper, 56, 141, 56.0, 47.0),
            (101, NpcKind::Clinger, 62, 210, 62.0, 42.0),
            (259, NpcKind::FungiBulb, 28, 128, 28.0, 32.0),
            (260, NpcKind::GiantFungiBulb, 46, 92, 46.0, 46.0),
            (93, NpcKind::GiantBat, 44, 128, 44.0, 32.0),
            (137, NpcKind::IlluminantBat, 44, 128, 44.0, 32.0),
            (121, NpcKind::Slimer, 90, 168, 90.0, 42.0),
            (660, NpcKind::QueenSlimeMinionPurple, 90, 168, 90.0, 42.0),
            (226, NpcKind::FlyingSnake, 64, 248, 64.0, 62.0),
            (224, NpcKind::FlyingFish, 40, 128, 40.0, 32.0),
            (229, NpcKind::Pirate, 40, 1456, 40.0, 56.0),
            (243, NpcKind::IceGolem, 78, 1920, 78.0, 128.0),
            (244, NpcKind::RainbowSlime, 74, 208, 74.0, 52.0),
            (268, NpcKind::IchorSticker, 72, 344, 72.0, 86.0),
            (217, NpcKind::CochinealBeetle, 34, 48, 34.0, 24.0),
            (218, NpcKind::CyanBeetle, 34, 44, 34.0, 22.0),
            (219, NpcKind::LacBeetle, 32, 56, 32.0, 28.0),
            (220, NpcKind::SeaSnail, 46, 56, 46.0, 28.0),
            (221, NpcKind::Squid, 40, 352, 40.0, 44.0),
            (231, NpcKind::HornetFatty, 46, 120, 46.0, 40.0),
            (232, NpcKind::HornetHoney, 44, 114, 44.0, 38.0),
            (233, NpcKind::HornetLeafy, 44, 144, 44.0, 48.0),
            (234, NpcKind::HornetSpikey, 46, 126, 46.0, 42.0),
            (235, NpcKind::HornetStingy, 48, 120, 48.0, 40.0),
            (237, NpcKind::JungleCreeperWall, 60, 248, 60.0, 62.0),
            (238, NpcKind::BlackRecluseWall, 60, 248, 60.0, 62.0),
            (240, NpcKind::BloodCrawlerWall, 68, 272, 68.0, 68.0),
            (241, NpcKind::BloodFeeder, 36, 180, 36.0, 30.0),
            (242, NpcKind::BloodJelly, 50, 392, 50.0, 56.0),
            (251, NpcKind::Eyezor, 34, 144, 34.0, 48.0),
            (252, NpcKind::Parrot, 44, 220, 44.0, 44.0),
            (253, NpcKind::Reaper, 34, 234, 34.0, 78.0),
            (254, NpcKind::ZombieMushroom, 42, 138, 42.0, 46.0),
            (255, NpcKind::ZombieMushroomHat, 38, 156, 38.0, 52.0),
            (256, NpcKind::FungoFish, 34, 172, 34.0, 43.0),
            (257, NpcKind::AnomuraFungus, 54, 210, 54.0, 42.0),
            (258, NpcKind::MushiLadybug, 46, 228, 46.0, 38.0),
            (269, NpcKind::RustyArmoredBonesAxe, 46, 842, 46.0, 56.0),
            (270, NpcKind::RustyArmoredBonesFlail, 46, 842, 46.0, 56.0),
            (271, NpcKind::RustyArmoredBonesSword, 40, 872, 40.0, 58.0),
            (272, NpcKind::RustyArmoredBonesSwordNoArmor, 46, 870, 46.0, 58.0),
            (273, NpcKind::BlueArmoredBones, 40, 840, 40.0, 56.0),
            (274, NpcKind::BlueArmoredBonesMace, 40, 872, 40.0, 58.0),
            (275, NpcKind::BlueArmoredBonesNoPants, 46, 992, 46.0, 62.0),
            (276, NpcKind::BlueArmoredBonesSword, 50, 840, 50.0, 56.0),
            (277, NpcKind::HellArmoredBones, 50, 842, 50.0, 56.0),
            (278, NpcKind::HellArmoredBonesSpikeShield, 46, 870, 46.0, 58.0),
            (279, NpcKind::HellArmoredBonesMace, 52, 870, 52.0, 58.0),
            (280, NpcKind::HellArmoredBonesSword, 44, 870, 44.0, 58.0),
        ];
        let mut lk = full_bestiary_lookups();
        for &(net, _, w, h, _, _) in rows {
            let slot = lk
                .bestiary_sheet_index(net as u16)
                .unwrap_or_else(|| panic!("net {net} has no sheet slot"));
            lk.bestiary_npc_sheets[slot] = Some(tr_render::SheetRect {
                x: 0,
                y: 0,
                width: w,
                height: h,
                plain_frame: (0, 0),
            });
        }
        for &(net, kind, _, _, want_w, want_h) in rows {
            let entry = crate::bestiary::BestiaryEntryDef {
                credit_id: "",
                net_id: net,
                kind,
                variant: None,
                quick_unlock: false,
                name: "",
            };
            let (_sheet_i, frame_h, w, h, tint) = portrait_data(&entry, &lk);
            assert_eq!(
                (frame_h, w, h),
                (want_h, want_w, want_h),
                "net {net} {kind:?} frame (SetFrameSize)"
            );
            assert!(tint.iter().all(|c| c.is_finite()));
        }
    }

    /// c2402 — the Ladybug pair (604/605) draws the sheet's 26x20 frame, not
    /// a 10-px fit: `SetFrameSize` (`NPC.cs:67530`) gives `width = sheet.Width`
    /// and `height / npcFrameCount`; NPC_604/NPC_605 are 26x160 with
    /// `Main.npcFrameCount[604..=605] = 8` (`Main.cs:2109`) -> 26x20.
    #[test]
    fn c2402_the_ladybug_pair_draws_the_26_px_sheet_frame() {
        let mut lk = full_bestiary_lookups();
        let rows = [
            (604, NpcKind::LadyBug, 26u32, 160u32),
            (605, NpcKind::GoldLadyBug, 26, 160),
        ];
        for &(net, _, w, h) in &rows {
            let slot = lk
                .bestiary_sheet_index(net as u16)
                .unwrap_or_else(|| panic!("net {net} has no sheet slot"));
            lk.bestiary_npc_sheets[slot] = Some(tr_render::SheetRect {
                x: 0,
                y: 0,
                width: w,
                height: h,
                plain_frame: (0, 0),
            });
        }
        for &(net, kind, _, _) in &rows {
            let entry = crate::bestiary::ENTRIES
                .iter()
                .find(|e| e.net_id == net)
                .unwrap_or_else(|| panic!("net {net} ladybug entry"));
            assert_eq!(entry.kind, kind, "net {net} kind");
            let (_sheet_i, frame_h, w, h, _tint) = portrait_data(entry, &lk);
            assert_eq!((frame_h, w, h), (20.0, 26.0, 20.0), "net {net} 26x160/8");
        }
        // Without a loaded sheet the arm keeps the 10x10 fallback box.
        let slot = lk.bestiary_sheet_index(604).unwrap();
        lk.bestiary_npc_sheets[slot] = None;
        let entry = crate::bestiary::ENTRIES
            .iter()
            .find(|e| e.net_id == 604)
            .expect("net 604 ladybug entry");
        let (_sheet_i, frame_h, w, h, _tint) = portrait_data(entry, &lk);
        assert_eq!((frame_h, w, h), (10.0, 10.0, 10.0));
    }

    /// c2406 — the six gold critters (442-447) draw the sheet frame, not the
    /// `SetDefaults` hitbox: `NPC.SetDefaults` ends with
    /// `frame = new Rectangle(0, 0, TextureAssets.Npc[type].Width(),
    /// TextureAssets.Npc[type].Height() / Main.npcFrameCount[type])`
    /// (`NPC.cs:17828-17831`) and `SetFrameSize` repeats the same rect once
    /// the texture is loaded (`NPC.cs:67525-67533`). The retail
    /// `NPC_<id>.xnb` strips: 442 30x120 / 5 -> 30x24, 443 48x280 / 7 ->
    /// 48x40, 444 24x74 / 3 -> 24x24, 445 26x286 / 13 -> 26x22,
    /// 446 18x24 / 2 -> 18x12, 447 20x96 / 6 -> 20x16.
    #[test]
    fn c2406_the_gold_critters_draw_the_sheet_frame_not_their_set_defaults_box() {
        let mut lk = full_bestiary_lookups();
        let strips: &[(i32, NpcKind, u32, u32, f32, f32)] = &[
            (442, NpcKind::GoldBird, 30, 120, 30.0, 24.0),
            (443, NpcKind::GoldBunny, 48, 280, 48.0, 40.0),
            (444, NpcKind::GoldButterfly, 24, 74, 24.0, 24.0),
            (445, NpcKind::GoldFrog, 26, 286, 26.0, 22.0),
            (446, NpcKind::GoldGrasshopper, 18, 24, 18.0, 12.0),
            (447, NpcKind::GoldMouse, 20, 96, 20.0, 16.0),
        ];
        for &(net, _, w, h, _, _) in strips {
            let slot = lk
                .bestiary_sheet_index(net as u16)
                .unwrap_or_else(|| panic!("net {net} has no sheet slot"));
            lk.bestiary_npc_sheets[slot] = Some(tr_render::SheetRect {
                x: 0,
                y: 0,
                width: w,
                height: h,
                plain_frame: (0, 0),
            });
        }
        for &(net, kind, _, _, want_w, want_h) in strips {
            let entry = crate::bestiary::ENTRIES
                .iter()
                .find(|e| e.net_id == net)
                .unwrap_or_else(|| panic!("net {net} critter entry"));
            assert_eq!(entry.kind, kind, "net {net} kind");
            let (_sheet_i, frame_h, w, h, _tint) = portrait_data(entry, &lk);
            assert_eq!(
                (frame_h, w, h),
                (want_h, want_w, want_h),
                "net {net} sheet frame (NPC.cs:17828-17831, 67525-67533)"
            );
        }
    }

    /// C0517 — every bestiary percent goes through the .NET-Framework
    /// half-away-from-zero formatter: the 1/800 drop (`rate * 100f32` is
    /// exactly `0.125f32`) prints `.13%`, not Rust's ties-to-even `.12%`.
    #[test]
    fn a5_c0517_percent_rounding_is_half_away_from_zero() {
        let rate = 1.0f32 / 800.0f32;
        assert_eq!(rate * 100.0f32, 0.125f32);
        assert_eq!(prettify_percent_display(rate), ".13%");
        assert_eq!(
            drop_rate_text(UnlockState::CanShowDropsWithDropRates, rate, 1, 1),
            ".13%"
        );
        assert_eq!(
            drop_rate_text(UnlockState::CanShowDropsWithDropRates, rate, 2, 3),
            " (2-3) .13%"
        );
        // The completion percent shares the helper (`"P2"`).
        assert_eq!(prettify_completion_percent(rate), ".13%");
        // 6.25 -> "6.3%" at one decimal (the ANALYSIS.md tie example).
        assert_eq!(format_percent_half_away(0.0625, 1), "6.3%");
        // The P4 sub-0.1 % branch and the trim quirks still hold.
        assert_eq!(prettify_percent_display(0.0001), ".01%");
        assert_eq!(prettify_percent_display(1.0), "100%");
        assert_eq!(prettify_percent_display(0.0), "%");
    }

    /// C0518 — the portrait scale/nudge/first-hover-frame helpers reuse their
    /// cached `Npc`-derived values instead of constructing a full `Npc` on
    /// every visible card every frame (`UnlockableNPCEntryIcon._npcCache`).
    #[test]
    fn a5_c0518_portrait_helpers_cache_their_npc_derived_values() {
        let builds = || PORTRAIT_NPC_BUILDS.with(|c| c.get());
        // default_portrait_scale: matches a direct `Npc::new` and is cached.
        let direct = crate::npc::Npc::new(
            crate::npc::kind_from_net_id(4).expect("net 4 kind").0,
            0.0,
            0.0,
            1,
            0.0,
        )
        .scale;
        let _ = default_portrait_scale(4);
        let before = builds();
        assert_eq!(default_portrait_scale(4), direct);
        assert_eq!(
            builds(),
            before,
            "default_portrait_scale rebuilds Npc on a cache hit"
        );
        // portrait_anchor_nudge: repeated calls hit the cache.
        let _ = portrait_anchor_nudge(NpcKind::Hellbat, Some(1.25));
        let before = builds();
        let n1 = portrait_anchor_nudge(NpcKind::Hellbat, Some(1.25));
        let n2 = portrait_anchor_nudge(NpcKind::Hellbat, Some(1.25));
        assert_eq!(n1, n2);
        assert_eq!(
            builds(),
            before,
            "portrait_anchor_nudge rebuilds Npc on a cache hit"
        );
        // first_hover_rest_frame: the FindFrame row is cached per key.
        let mods = super::bestiary_draw_offsets::get(17).expect("net 17 modifiers");
        let _ = first_hover_rest_frame(17, 0, mods, 1.0);
        let before = builds();
        let f1 = first_hover_rest_frame(17, 0, mods, 1.0);
        let f2 = first_hover_rest_frame(17, 0, mods, 1.0);
        assert_eq!(f1, f2);
        assert_eq!(
            builds(),
            before,
            "first_hover_rest_frame rebuilds Npc on a cache hit"
        );
    }

    /// C0519/C0520 — the info-row cache key changes with every input that
    /// feeds the row build (selection, tier, kill count, width, stats env).
    #[test]
    fn a5_c0519_info_rows_cache_key_tracks_inputs() {
        let env = StatsScaling::default();
        let k = info_rows_key(0, UnlockState::CanShowStats, 0, 200.0, env, 11, 22);
        assert_eq!(
            k,
            info_rows_key(0, UnlockState::CanShowStats, 0, 200.0, env, 11, 22)
        );
        assert_ne!(
            k,
            info_rows_key(1, UnlockState::CanShowStats, 0, 200.0, env, 11, 22)
        );
        assert_ne!(
            k,
            info_rows_key(0, UnlockState::CanShowPortraitOnly, 0, 200.0, env, 11, 22)
        );
        assert_ne!(
            k,
            info_rows_key(0, UnlockState::CanShowStats, 1, 200.0, env, 11, 22)
        );
        assert_ne!(
            k,
            info_rows_key(0, UnlockState::CanShowStats, 0, 201.0, env, 11, 22)
        );
        let mut other = StatsScaling::default();
        other.difficulty = 2.0;
        assert_ne!(
            k,
            info_rows_key(0, UnlockState::CanShowStats, 0, 200.0, other, 11, 22)
        );
        assert_ne!(
            k,
            info_rows_key(0, UnlockState::CanShowStats, 0, 200.0, env, 12, 22)
        );
    }

    /// C0519/C0520 — source-scan: content height, hover hit-test and the draw
    /// all share `cached_info_rows`, the draw no longer re-wraps the flavor
    /// text or recomputes the scaled stats, and `build_info_rows` wraps once.
    #[test]
    fn a5_c0519_info_rows_are_built_once_per_selection() {
        fn slice<'a>(src: &'a str, from: &str, to: &str) -> &'a str {
            let start = src.find(from).unwrap_or_else(|| panic!("missing {from}"));
            let rest = &src[start..];
            let end = rest.find(to).unwrap_or_else(|| panic!("missing {to}"));
            &rest[..end]
        }
        let src = include_str!("bestiary.rs");
        let height = slice(src, "pub fn info_page_content_height", "pub fn info_page_hovered_row");
        assert!(height.contains("cached_info_rows("));
        assert!(!height.contains("build_info_rows("));
        let hover = slice(src, "pub fn info_page_hovered_row", "fn draw_info_page(");
        assert!(hover.contains("cached_info_rows("));
        assert!(!hover.contains("build_info_rows("));
        let page = slice(src, "fn draw_info_page(", "fn draw_info_row(");
        assert!(page.contains("cached_info_rows("));
        assert!(!page.contains("build_info_rows("));
        let row = slice(src, "fn draw_info_row(", "/// One rarity star's destination rect");
        assert!(!row.contains("wrap_text("), "draw_info_row re-wraps flavor");
        assert!(
            !row.contains("stats_with_scaling(entry, env)") || row.contains("cached_stats"),
            "draw uses the cached scaled stats"
        );
        let build = slice(src, "fn build_info_rows", "struct InfoRowsKey");
        assert!(build.contains("wrap_text("), "build wraps the flavor text once");
        assert!(build.contains("InfoRow::Flavor(lines)"));
    }

/// C0969 — the per-card sheet lookup uses a once-built reverse table instead
/// of the 537-entry linear scan, and matches `Lookups::bestiary_sheet_index`.
#[test]
fn a5_c0969_sheet_slot_lookup_matches_the_table() {
    use crate::assets::BESTIARY_NPC_SHEET_IDS;
    for (slot, &id) in BESTIARY_NPC_SHEET_IDS.iter().enumerate() {
        assert_eq!(bestiary_sheet_slot(id), Some(slot), "net {id}");
    }
    for probe in [0u16, 65534] {
        assert_eq!(
            bestiary_sheet_slot(probe),
            BESTIARY_NPC_SHEET_IDS.iter().position(|&x| x == probe)
        );
    }
    let lk = full_bestiary_lookups();
    for &id in BESTIARY_NPC_SHEET_IDS.iter() {
        assert_eq!(entry_sheet_slot(&lk, id as i32), lk.bestiary_sheet_index(id));
    }
    for net in [-1i32, -2, -10, 0, 9999] {
        assert_eq!(
            entry_sheet_slot(&lk, net),
            lk.bestiary_sheet_index(net as u16),
            "net {net}"
        );
    }
    // Source scan: entry_sheet and portrait_data both route through it.
    let src = include_str!("bestiary.rs").replace("\r\n", "\n");
    let entry = src
        .split("fn entry_sheet<'a>(")
        .nth(1)
        .expect("entry_sheet");
    let entry = &entry[..entry.find("\n/// The humanoid").expect("end of entry_sheet")];
    assert!(entry.contains("entry_sheet_slot("));
    assert!(!entry.contains("bestiary_sheet_index("));
    let data = src
        .split("fn portrait_data(")
        .nth(1)
        .expect("portrait_data");
    let data = &data[..data.find("\n}\n").expect("portrait_data end") + 1];
    assert!(data.contains("entry_sheet_slot("));
    assert!(!data.contains("bestiary_sheet_index("));
}

/// C0970 — repeated per-frame portrait data/layout calls reuse the cached
/// Npc-derived scale/nudge/rest-frame (`_npcCache` in C#) instead of building
/// a fresh `Npc`/`FindFrame` per visible card.
#[test]
fn a5_c0970_portrait_layout_reuses_cached_npc_per_frame() {
    let lk = full_bestiary_lookups();
    let builds = || PORTRAIT_NPC_BUILDS.with(|c| c.get());
    let mut tested = 0;
    for entry in crate::bestiary::ENTRIES.iter() {
        let has_velocity = super::bestiary_draw_offsets::get(entry.net_id)
            .map_or(false, |m| m.velocity > 0.0);
        if !has_velocity && tested > 0 {
            continue;
        }
        let (hit_w, hit_h) = portrait_hitbox(entry);
        let (_i, _fh, _w, _h, _tint) = portrait_data(entry, &lk);
        let _ = portrait_layout(
            entry.net_id,
            false,
            hit_w,
            hit_h,
            [0.0, 0.0, 72.0, 72.0],
            false,
        );
        let before = builds();
        let (_i, _fh, _w, _h, _tint) = portrait_data(entry, &lk);
        let _ = portrait_layout(
            entry.net_id,
            false,
            hit_w,
            hit_h,
            [0.0, 0.0, 68.0, 68.0],
            false,
        );
        let _ = portrait_layout(
            entry.net_id,
            false,
            hit_w,
            hit_h,
            [0.0, 0.0, 72.0, 72.0],
            true,
        );
        assert_eq!(
            builds(),
            before,
            "net {} rebuilds Npc on a repeat per-frame portrait pass",
            entry.net_id
        );
        tested += 1;
        if tested >= 8 {
            break;
        }
    }
    assert!(tested > 0, "roster should have at least one portrait entry");
}


