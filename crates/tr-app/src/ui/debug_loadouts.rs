//! The debug loadouts list (`UIDebugLoadoutsList`,
//! `GameContent/UI/States/UIDebugLoadoutsList.cs:14-146`) and its row element
//! (`UIDebugLoadoutItem`, `Elements/UIDebugLoadoutItem.cs:12-149`) — W4-d85
//! row 8 (+ the row-9 element half). The commands list's twin page: the same
//! container/panel/search geometry, the "Loadouts" title, the 70 px rows
//! with the four `UIItemIcon` groups, and the static `_lastSearch` the page
//! re-seeds its search bar with (`:20`, `:85`).
//!
//! Opened by `/loadouts` (`ToolkitDebugCommands.cs:884-889`). A row click
//! closes the overlay, applies the loadout to the player and appends the
//! yellow "Loadout {name} set!" notice (`UIDebugLoadoutItem.LeftClick`,
//! `:149-154`).
//!
//! Deviations (docs/ANALYSIS.md "Debug lists (W4-d85)"): the hover tooltip
//! (`MouseOver`'s hardcoded "test" wrap, `:137`) is not drawn; the
//! minion respawn half of `Apply` is deferred (see `loadout.rs`).

use std::cell::RefCell;
use std::collections::HashMap;

use glam::Vec2;
use tr_render::SpriteRenderer;

use super::text::{self, BorderFont};
use super::uistate;
use super::{color, in_rect, panel};
use crate::assets::Lookups;
use crate::item::ItemSlot;
use crate::lang;
use crate::loadout::ScenarioTestLoadout;

/// One `UIDebugLoadoutItem` — the parsed config plus the friendly name
/// (`new FileInfo(path).Name.Replace(".json", "")`, `UIDebugLoadoutsList.
/// cs:140`).
#[derive(Clone, Debug, PartialEq)]
pub struct LoadoutEntry {
    pub name: String,
    pub loadout: ScenarioTestLoadout,
}

/// `PopulateLoadouts` (`UIDebugLoadoutsList.cs:134-145`): every `*json`
/// file under `Main.SavePath/Loadouts` that parses; unreadable files are
/// skipped (`TryReadFromFilePath`'s catch).
pub fn populate(dir: &std::path::Path) -> Vec<LoadoutEntry> {
    let mut out = Vec::new();
    for path in crate::loadout::find_all(dir) {
        let Some(loadout) = crate::loadout::try_read_from_file_path(&path) else {
            continue;
        };
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .replace(".json", "");
        out.push(LoadoutEntry { name, loadout });
    }
    out
}

/// `UIDebugLoadoutItem`'s row height — `Height.Set(70f, 0f)` (`:35`).
pub const ROW_H: f32 = 70.0;
/// `ListPadding = 5f` (`UIDebugLoadoutsList.cs:60`).
pub const LIST_PADDING: f32 = 5.0;
/// The row stride (`UIList.RecalculateChildren`, `UIList.cs:119-127`).
pub const ROW_PITCH: f32 = ROW_H + LIST_PADDING;

/// `DoesCommandMatchSearch` (`UIDebugLoadoutsList.cs:107-114`): the name
/// only (the loadouts twin has no description/help fields).
pub fn loadout_matches(lower_contents: &str, entry: &LoadoutEntry) -> bool {
    entry.name.to_lowercase().contains(lower_contents)
}

/// `searchbar_OnSearchContentsChanged` (`:88-105`): the same null → "" →
/// lower+trim → whitespace-shows-all shape as the commands list. The returned
/// row indices are in display order: every `UIList.Add` runs `UpdateOrder` →
/// `SortMethod` → `UIDebugLoadoutItem.CompareTo` (`UIList.cs:82-88`,
/// `:147-163`; `UIDebugLoadoutItem.cs:26-29`), i.e. `Name.CompareTo` order.
pub fn visible_loadouts(entries: &[LoadoutEntry], search: &str) -> Vec<usize> {
    let text = search.to_lowercase();
    let text = text.trim();
    let all = text.is_empty();
    let mut rows: Vec<usize> = entries
        .iter()
        .enumerate()
        .filter(|(_, e)| all || loadout_matches(text, e))
        .map(|(i, _)| i)
        .collect();
    // `UIList.UpdateOrder` sorts `_items` with `UIDebugLoadoutItem.CompareTo`
    // (`Name.CompareTo`, `UIList.cs:147-163`, `UIDebugLoadoutItem.cs:26-29`);
    // `ui::debug_items::loadout_compare` matches its culture order
    // (case-insensitive primary, lowercase-first case tie-break).
    rows.sort_by(|&a, &b| {
        super::debug_items::loadout_compare(&entries[a].name, &entries[b].name)
    });
    rows
}

// --- Geometry (`BuildPage`, `UIDebugLoadoutsList.cs:31-86`) -------------------
//
// The container/panel/search/list/scrollbar/title/back chain is the commands
// list's byte-for-byte (`:34-83` vs `UIDebugCommandsList.cs:33-82`); the
// shared rects live on `debug_commands` and are re-exported here so each
// screen keeps its own module surface.

pub use super::debug_commands::{
    back_rect, container_rect, list_rect, panel_rect, scrollbar_rect, search_button_rect,
    search_cancel_rect, search_rect, search_text_pos, title_rect,
};

/// The row rect at `index` — the 70 px lattice.
pub fn row_rect(list: &[f32; 4], index: usize) -> [f32; 4] {
    [list[0], list[1] + index as f32 * ROW_PITCH, list[2], ROW_H]
}

/// The list content height (`UIList.cs:119-127`): N*(70+5); one row 70.
pub fn content_height(rows: usize) -> f32 {
    match rows {
        0 => 0.0,
        1 => ROW_H,
        n => n as f32 * ROW_PITCH,
    }
}

/// The row indices whose shifted rects intersect the list rect
/// (`UIInnerList.DrawChildren`, `UIList.cs:21-34`: every row whose AABB
/// collides with the list is drawn and clipped by `OverflowHidden`). A fixed
/// slot count skipped the partially visible bottom row whenever
/// `scroll % 75 > 39`.
pub fn visible_row_slots(list: &[f32; 4], scroll: f32, rows: usize) -> std::ops::Range<usize> {
    let first = (scroll / ROW_PITCH).floor().max(0.0) as usize;
    let mut end = first;
    let bottom = list[1] + list[3];
    while end < rows && list[1] + end as f32 * ROW_PITCH - scroll < bottom {
        end += 1;
    }
    first..end
}

/// `UIElement.GetElementAt` (`UIElement.cs:333-348,360-363`) descends into a
/// row only when every ancestor (the `UIList` included) contains the pointer.
pub fn row_hovered(list: &[f32; 4], shifted: &[f32; 4], mouse: Vec2) -> bool {
    in_rect(mouse, *list) && in_rect(mouse, *shifted)
}

/// The four `PositionItems` groups (`UIDebugLoadoutItem.cs:92-95`):
/// `(horizontalStart, horizontalEnd, vertical)` per group — hotbar
/// (0..5), ammo (54..58), armor head/body/legs (0..3), accessories (3..10).
/// The single source is `crate::ui::debug_items::LOADOUT_BANDS` (a12-s31-2);
/// this accessor keeps the call sites' tuple shape.
pub fn icon_groups() -> [(f32, f32, f32); 4] {
    let b = crate::ui::debug_items::LOADOUT_BANDS;
    [
        (b[0][0], b[0][1], b[0][2]),
        (b[1][0], b[1][1], b[1][2]),
        (b[2][0], b[2][1], b[2][2]),
        (b[3][0], b[3][1], b[3][2]),
    ]
}

/// The item arrays a row previews (`UIDebugLoadoutItem` ctor, `:47-87`):
/// the inventory with `Items_Inventory` then `Items_Ammo` applied, the
/// armor with `Items_Armor`. Returned as the four icon groups' resolved
/// `ItemSlot`s (a `None` cell draws no icon, the C#'s null check `:56`).
pub fn preview_groups(loadout: &ScenarioTestLoadout) -> [Vec<ItemSlot>; 4] {
    let mut inventory = vec![None; 59];
    let mut armor = vec![None; 20];
    // `loadout.Apply` calls `Item.Prefix` (`ScenarioTestLoadout.cs:193`) whose
    // invalid-prefix reroll draws from `Main.rand`; the port caches this
    // preview per entry (C0529), and a local stream keeps the icon pass
    // deterministic (a rerolled prefix never changes the icon, `UIItemIcon.cs:16-25`).
    let mut rng = tr_core::UnifiedRandom::new(0);
    crate::loadout::apply_items_sparse(&mut inventory, &loadout.items_inventory, 0, &mut rng);
    crate::loadout::apply_items_sparse(&mut inventory, &loadout.items_ammo, 0, &mut rng);
    crate::loadout::apply_items_sparse(&mut armor, &loadout.items_armor, 0, &mut rng);
    let group = |slots: &[Option<ItemSlot>], range: std::ops::Range<usize>| -> Vec<ItemSlot> {
        range.filter_map(|i| slots.get(i).copied().flatten()).collect()
    };
    [
        group(&inventory, 0..5),
        group(&inventory, 54..58),
        group(&armor, 0..3),
        group(&armor, 3..10),
    ]
}

thread_local! {
    /// C0529: `UIDebugLoadoutItem` builds its preview `Item[]` arrays once in
    /// the ctor (`UIDebugLoadoutItem.cs:47`). The port's `LoadoutEntry` is a
    /// plain struct also built outside this module, so the resolved groups are
    /// cached by entry address and invalidated when the loadout differs.
    static PREVIEW_CACHE: RefCell<HashMap<usize, (ScenarioTestLoadout, [Vec<ItemSlot>; 4])>> =
        RefCell::new(HashMap::new());
}

/// Runs `f` with the entry's cached preview groups, computing them only on the
/// first draw (or after the loadout contents change).
fn with_preview_groups<R>(entry: &LoadoutEntry, f: impl FnOnce(&[Vec<ItemSlot>; 4]) -> R) -> R {
    let key = entry as *const LoadoutEntry as usize;
    PREVIEW_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        let stale = match cache.get(&key) {
            Some((cached, _)) => cached != &entry.loadout,
            None => true,
        };
        if stale {
            let groups = preview_groups(&entry.loadout);
            cache.insert(key, (entry.loadout.clone(), groups));
        }
        f(&cache[&key].1)
    })
}

/// One icon's centre in a group (`PositionItems`, `UIDebugLoadoutItem.cs:
/// 94-112`): the group element spans `[start, end]` of `parent`'s width at
/// `vertical` of its height; icon i sits at `HAlign = i/(n-1)` (0.5 when
/// alone), each icon 32x32 (`UIItemIcon.cs:16-17`). `PositionItems` appends
/// the group to the row `UIPanel` (`:97`), so `parent` is that panel's
/// **inner** rect: `SetPadding(6)` insets the row by 6 on every side
/// (`UIDebugLoadoutItem.cs:37`, `UIElement.cs:287,298-303`).
pub fn icon_center(parent: &[f32; 4], group: usize, i: usize, n: usize) -> (f32, f32) {
    let (start, end, vertical) = icon_groups()[group];
    let gx = parent[0] + start * parent[2];
    let gw = (end - start) * parent[2];
    // The shared element body owns the HAlign spread (`position_items`,
    // `UIDebugLoadoutItem.cs:94-112`; a12-s31-2 single source).
    let h_align = crate::ui::debug_items::position_items(n, start, end, vertical)
        .1
        .get(i)
        .copied()
        .unwrap_or(0.5);
    // The icon element's own 32 px width rides the alignment shift
    // (`UIElement.cs:319`).
    let x = gx + gw * h_align - 32.0 * h_align + 16.0;
    // `Top = vertical%` of the parent; the 32 px icon has no VAlign, so its
    // centre is top + 16.
    let y = parent[1] + vertical * parent[3] + 16.0;
    (x, y)
}

// --- Hits --------------------------------------------------------------------

/// What a press does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Click {
    /// `GoBackClick` → `IngameFancyUI.Close()` (`:116-119`).
    Back,
    /// The search box (`Click_SearchArea`).
    Search,
    /// The cancel cross (`searchCancelButton_OnClick`).
    SearchCancel,
    /// A loadout row (`UIDebugLoadoutItem.LeftClick`, `:149-154`) — the
    /// index into the entries vector.
    Row(usize),
    /// The attached `UIScrollbar`'s press (`UIScrollbar.LeftMouseDown`,
    /// `UIScrollbar.cs:127-143`) — carries the resulting view position and the
    /// drag latch: the track arm jumps (`drag: None`); the handle arm keeps
    /// the current view and latches `mouse.y - handle.Y` (`drag: Some`).
    Scrollbar { pos: f32, drag: Option<f32> },
    None,
}

/// The click table — the commands list's shape over the 70 px lattice. The
/// `OnLeftClick` rows are latched on the press and fired on the release
/// inside the latched element (A08-0035); the scrollbar's `LeftMouseDown`
/// acts on the press.
pub fn click_at(screen: Vec2, mouse: Vec2, scroll: f32, rows: &[usize]) -> Click {
    let container = container_rect(screen);
    let panel = panel_rect(&container);
    if in_rect(mouse, back_rect(&container)) {
        return Click::Back;
    }
    let search = search_rect(&panel);
    if in_rect(mouse, search) {
        let box_x = search[0] + SEARCH_BUTTON_W + 3.0;
        let box_w = search[2] - SEARCH_BUTTON_W - 3.0;
        // The cancel button is the 24x24 `UI/SearchCancel` sheet
        // (`UIWrappedSearchBar.cs:143`), so the hit rect must match the
        // drawn cross (the draw uses `sheet.width` = 24).
        let cancel = [
            box_x + box_w - SEARCH_CANCEL_W - 2.0,
            search[1],
            SEARCH_CANCEL_W,
            search[3],
        ];
        if in_rect(mouse, cancel) {
            return Click::SearchCancel;
        }
        // A08-0319: the magnifier (`OnLeftClick`, `UIWrappedSearchBar.cs:107`)
        // and the box panel (`:136`) are separate subscribers; the 3 px gap
        // between them (`Width (-buttonW - 3, 1)`, `:113`) has no handler.
        if in_rect(mouse, search_button_rect(&panel))
            || in_rect(mouse, [box_x, search[1], box_w, search[3]])
        {
            return Click::Search;
        }
        return Click::None;
    }
    let list = list_rect(&panel);
    // The attached `UIScrollbar` takes the press on its own rect first
    // (`evt.Target == this`, `UIScrollbar.cs:129`): a handle press keeps the
    // view, a track press jumps (`:137-141`).
    let content = content_height(rows.len());
    if content > list[3] && in_rect(mouse, scrollbar_rect(&panel)) {
        let bar = scrollbar_rect(&panel);
        let handle = panel::scrollbar_handle_at(bar, list[3], content, scroll);
        if in_rect(mouse, handle) {
            return Click::Scrollbar {
                pos: scroll,
                drag: Some(mouse.y - handle[1]),
            };
        }
        return Click::Scrollbar {
            pos: panel::scrollbar_jump_value(bar, list[3], content, handle[3], mouse.y),
            drag: None,
        };
    }
    if in_rect(mouse, list) {
        let idx = ((mouse.y - list[1] + scroll) / ROW_PITCH) as usize;
        if let Some(&row) = rows.get(idx) {
            let rect = row_rect(&list, idx);
            let shifted = [rect[0], rect[1] - scroll, rect[2], rect[3]];
            if in_rect(mouse, shifted) {
                return Click::Row(row);
            }
        }
    }
    Click::None
}

/// `UIWrappedSearchBar.SearchBox_OnRightClick` (`UIWrappedSearchBar.cs:231-238`):
/// only the box panel (`_searchBoxPanel`, `:111-117`) subscribes
/// `OnRightClick` — it spans the search bar minus the magnifier button column
/// (`Width = -buttonW - 3`, HAlign 1); the magnifier has no right handler
/// (`:103-110`).
pub fn search_box_hit(screen: Vec2, mouse: Vec2) -> bool {
    let panel = panel_rect(&container_rect(screen));
    let search = search_rect(&panel);
    let box_x = search[0] + SEARCH_BUTTON_W + 3.0;
    let box_w = search[2] - SEARCH_BUTTON_W - 3.0;
    in_rect(mouse, [box_x, search[1], box_w, search[3]])
}

/// The wheel target: the list rect only. The attached `UIScrollbar` is a
/// sibling of the list on the panel (`UIDebugLoadoutsList.cs:57-61,78-83`)
/// with no `ScrollWheel` override (`UIScrollbar.cs:103-151` overrides only
/// `DrawSelf`/`LeftMouseDown`/`LeftMouseUp`); `UserInterface.Update`
/// dispatches the wheel to `GetElementAt` (`UserInterface.cs:223-226`), so a
/// notch over the bar targets the scrollbar and `UIElement.ScrollWheel`
/// bubbles to the parent panel (`UI/UIElement.cs:542-551`), never to the
/// sibling `UIList` (`UIList.cs:109-115`). c2475.
pub fn wheel_target(screen: Vec2, mouse: Vec2, _rows: usize) -> bool {
    let container = container_rect(screen);
    let panel = panel_rect(&container);
    let list = list_rect(&panel);
    in_rect(mouse, list)
}

/// `UIScrollbar.SetView`'s clamp (`UIScrollbar.cs:72-78`) after a search
/// change — the retained `ViewPosition` is clamped, not reset (`UIList.Clear`
/// never touches the scrollbar, `UIList.cs:97-101`; a13-click-03-3).
pub fn clamp_view(scroll: f32, rows: usize, screen: Vec2) -> f32 {
    let panel = panel_rect(&container_rect(screen));
    let list = list_rect(&panel);
    scroll.clamp(0.0, (content_height(rows) - list[3]).max(0.0))
}

// --- Draw --------------------------------------------------------------------

/// The panel background — `new Color(33, 43, 79) * 0.95f` (`:45`).
const PANEL_BG: [u8; 4] = [31, 40, 75, 242];
/// The title background — `new Color(73, 94, 171)` (`:66`).
const TITLE_BG: [u8; 4] = [73, 94, 171, 255];
/// The search box panel (`UIWrappedSearchBar.cs:117-118`).
const SEARCH_BG: [u8; 4] = [35, 40, 83, 255];
/// The row idle pair — `(76,90,149)*0.2` / `(50,60,86)*0.2`
/// (`UIDebugLoadoutItem.cs:38-39`, XNA byte truncation).
const ROW_BG: [u8; 4] = [15, 18, 29, 51];
const ROW_BORDER: [u8; 4] = [10, 12, 17, 51];
/// The row hover pair (`MouseOver`, `:134-135`).
const ROW_HOVER_BG: [u8; 4] = [76, 90, 149, 255];
const ROW_HOVER_BORDER: [u8; 4] = [50, 60, 86, 255];
/// The magnifier button's width (`Button_Search` / `Button_Search_2`, 22x22
/// — texture-sized, `UIImageButton.cs:30-33`). `UIWrappedSearchBar.cs:110-116`
/// sizes the box panel `Width (-buttonW-3, 1)`, hence the `+25` box origin.
const SEARCH_BUTTON_W: f32 = 22.0;
/// The cancel button's size — `UI/SearchCancel` is the 24x24 sheet
/// (`UIWrappedSearchBar.cs:143`, `UIImageButton.cs:30-33`).
const SEARCH_CANCEL_W: f32 = 24.0;

/// `UIDebugLoadoutsList.Draw` — the state has no `Draw`/`DrawSelf` override
/// (`UIDebugLoadoutsList.cs:14-146`) and `IngameFancyUI.Draw`
/// (`IngameFancyUI.cs:190-230`) adds no full-screen dim: the page paints
/// straight over the rendered frame (no backdrop, F541/c2471 twin).
pub fn draw_screen(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    screen: Vec2,
    entries: &[LoadoutEntry],
    search: &str,
    scroll: f32,
    mouse: Vec2,
    pulse: super::UiPulse,
    dragging: bool,
    search_focused: bool,
    back_faded: bool,
) {
    let container = container_rect(screen);
    let panel = panel_rect(&container);

    // Drop cached previews whose entry address is no longer in the list.
    PREVIEW_CACHE.with(|cache| {
        cache.borrow_mut().retain(|key, (cached, _)| {
            entries
                .iter()
                .any(|e| e as *const LoadoutEntry as usize == *key && &e.loadout == &*cached)
        });
    });

    panel::draw_panel(r, lookups, lookups.ui_panel_bg, panel, color::tint(PANEL_BG));
    panel::draw_panel(
        r,
        lookups,
        lookups.ui_panel_border,
        panel,
        color::tint(uistate::TEXT_PANEL_BORDER),
    );

    draw_search_bar(r, lookups, &panel, search, mouse, search_focused);
    draw_title(r, lookups, &container);
    draw_back(r, lookups, &container, mouse, back_faded);

    let rows = visible_loadouts(entries, search);
    let list = list_rect(&panel);
    r.push_clip(list);
    for index in visible_row_slots(&list, scroll, rows.len()) {
        let row = rows[index];
        let rect = row_rect(&list, index);
        let shifted = [rect[0], rect[1] - scroll, rect[2], rect[3]];
        draw_row(
            r,
            lookups,
            shifted,
            &entries[row],
            row_hovered(&list, &shifted, mouse),
            pulse,
        );
    }
    r.pop_clip();

    // The attached `UIScrollbar` (`new UIScrollbar()` — `AutoHide == false`,
    // `UIDebugLoadoutsList.cs:78-83`; `UIScrollbar.cs:29`): `DrawSelf` draws
    // the track + handle always (`if (!AutoHide || CanScroll)`, `:105`), and
    // `SetView` clamps `viewSize` to `maxViewSize` (`UIList.cs:130-137`,
    // `UIScrollbar.cs:72-78` — folded into `scrollbar_rects_at`). The ctor's
    // default theme is Blue (`Images/UI/Scrollbar`, `:56-66`).
    let content = content_height(rows.len());
    // Only the handle-hover tint is draw state; the sound-12 enter edge is
    // consumed by `App::debug_loadouts_hover_tick`.
    let (hovering, _) = panel::scrollbar_hover_tick(
        scrollbar_rect(&panel),
        list[3],
        content,
        scroll,
        mouse,
        false,
    );
    panel::draw_scrollbar_themed(
        r,
        lookups,
        scrollbar_rect(&panel),
        list[3],
        content,
        scroll,
        false,
        lookups.ui_scrollbar_blue,
        panel::scrollbar_handle_tint(dragging, hovering)[0],
    );
}

/// The search bar — the commands list's copy (`UIWrappedSearchBar`'s
/// box/magnifier/cancel trio).
fn draw_search_bar(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    panel: &[f32; 4],
    search: &str,
    mouse: Vec2,
    search_focused: bool,
) {
    let rect = search_rect(panel);
    // The box panel: `Width (-buttonW-3, 1)`, `HAlign 1` (`:110-116`); the
    // magnifier is texture-sized 22 (`Button_Search`).
    let box_rect = [
        rect[0] + SEARCH_BUTTON_W + 3.0,
        rect[1],
        rect[2] - SEARCH_BUTTON_W - 3.0,
        rect[3],
    ];
    panel::draw_panel(r, lookups, lookups.ui_panel_bg, box_rect, color::tint(SEARCH_BG));
    // `OnStartTakingInput`/`OnEndTakingInput` (`UIWrappedSearchBar.cs:200-212`):
    // while the search text is being edited the box border is
    // `Main.OurFavoriteColor`, else the idle `(35, 40, 83)`.
    panel::draw_panel(
        r,
        lookups,
        lookups.ui_panel_border,
        box_rect,
        color::tint(if search_focused {
            uistate::OUR_FAVORITE_COLOR
        } else {
            SEARCH_BG
        }),
    );
    let (text, tint) = if search.is_empty() {
        (lang::text("UI.PlayerNameSlot"), color::tint([128, 128, 128, 255]))
    } else {
        (search.to_string(), [1.0; 4])
    };
    // `UISearchBar.SetContents` → `TrimDisplayIfOverElementDimensions(0)`
    // (`UISearchBar.cs:83, 91-114`): `_text.MinWidth` adds the panel's 12 px
    // padding on both sides (`UITextPanel.cs:132-134`, `UIPanel.cs:32`), so
    // the displayed string is trimmed while `box.x + width + 24 > box.right`,
    // i.e. to `box.width - 24`. The stored/filtering query stays untrimmed.
    let shown = super::crafting::trim_search_display(
        &text,
        (box_rect[2] - 24.0).max(0.0),
        r,
        lookups,
        0.8,
    );
    let (tx, ty) = search_text_pos(box_rect);
    // A08-0320: `UITextBox` is a `UITextPanel<string>` (`UISearchBar.cs:52`),
    // whose `DrawText` calls `Utils.DrawBorderString` (`UITextPanel.cs:168`);
    // its four ±1.5 px shadow passes fade with the text alpha.
    text::draw_border_string_faded(
        r,
        lookups,
        BorderFont::Ui,
        tx,
        ty,
        0.8,
        &text::BORDER_STRING_SHADOW,
        tint,
        &shown,
    );
    // The magnifier (`UIImageButton`): `UIDebugLoadoutsList.cs:47-55` builds
    // `new UIWrappedSearchBar(...)` with the default Blue theme
    // (`UIWrappedSearchBar.cs:77`), so the base sheet is `Button_Search`
    // (`:98`), not the Red `Button_Search_2` (`:101`). `SetVisibility(1f, 1f)`
    // (`:109`) draws it full White idle and hovered (`UIImageButton.cs:51`);
    // the hovered `Button_Search_Border` (`:108`) draws OVER the base image
    // (`UIImageButton.cs:52-55`), not instead of it.
    let button = [
        rect[0],
        rect[1] + (rect[3] - SEARCH_BUTTON_W) * 0.5,
        SEARCH_BUTTON_W,
        SEARCH_BUTTON_W,
    ];
    if let Some(sheet) = lookups.ui_search_icon_blue {
        super::push_whole(r, lookups, &sheet, button, [1.0; 4]);
    }
    if in_rect(mouse, button) {
        if let Some(sheet) = lookups.ui_search_border {
            super::push_whole(r, lookups, &sheet, button, [1.0; 4]);
        }
    }
    // The cancel cross never calls `SetVisibility`, so idle is
    // `White * _visibilityInactive` (0.4) (`UIImageButton.cs:15,51`).
    if let Some(sheet) = lookups.ui_search_cancel {
        let w = sheet.width as f32;
        let h = sheet.height as f32;
        let dst = [box_rect[0] + box_rect[2] - w - 2.0, rect[1] + (rect[3] - h) * 0.5, w, h];
        super::push_whole(
            r,
            lookups,
            &sheet,
            dst,
            if in_rect(mouse, dst) {
                [1.0; 4]
            } else {
                color::tint(color::mul([255, 255, 255, 255], 0.4))
            },
        );
    }
}

/// The "Loadouts" title (`UITextPanel<string>("Loadouts", 1f, large)`,
/// `SetPadding(13)`, `:62-67`).
fn draw_title(r: &mut SpriteRenderer, lookups: &Lookups, container: &[f32; 4]) {
    let label = "Loadouts";
    let w = match &lookups.death_font {
        Some(f) => text::font_width(f, label, 1.0),
        None => r.text_width(label, 1.0),
    };
    let rect = title_rect(container, w);
    let style = uistate::TextPanelStyle {
        text_scale: 1.0,
        large: true,
        padding: 13.0,
        bg: TITLE_BG,
        border: uistate::TEXT_PANEL_BORDER,
    };
    uistate::draw_text_panel(r, lookups, rect, &style, label, w, false);
}

/// The Back panel (`UI.Back`, 0.7 large, the faded pair, `:68-77`).
/// `back_faded` is the `FadedMouseOut` latch: the panel starts at
/// `UIPanel.cs:20`'s `*0.7` and keeps the `*0.8` restore
/// (`fat_button_style_after_hover_out`) after the first mouse-out
/// (`UIDebugLoadoutsList.cs:128-132`), A08-0321.
fn draw_back(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    container: &[f32; 4],
    mouse: Vec2,
    back_faded: bool,
) {
    let rect = back_rect(container);
    let label = lang::text("UI.Back");
    let style = if back_faded {
        super::cards::fat_button_style_after_hover_out()
    } else {
        super::cards::fat_button_style()
    };
    // `UITextPanel<LocalizedText>(..., 0.7f, large: true)` measures the
    // DeathText font (`UITextPanel.cs:80-90`, `:126-133`), unscaled.
    let w = text::large_text_width(r, lookups, &label);
    uistate::draw_text_panel(r, lookups, rect, &style, &label, w, in_rect(mouse, rect));
}

/// One `UIDebugLoadoutItem` (`DrawSelf`, `:118-129` + the ctor's icon
/// groups): the tinted panel, the name at inner + (12, -2) scale 1.1, and
/// the four `UIItemIcon` groups (`ItemSlot.DrawItemIcon`, ctx 31, size 32).
fn draw_row(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    rect: [f32; 4],
    entry: &LoadoutEntry,
    hover: bool,
    pulse: super::UiPulse,
) {
    let (bg, border) = if hover {
        (ROW_HOVER_BG, ROW_HOVER_BORDER)
    } else {
        (ROW_BG, ROW_BORDER)
    };
    panel::draw_panel(r, lookups, lookups.ui_panel_bg, rect, color::tint(bg));
    panel::draw_panel(r, lookups, lookups.ui_panel_border, rect, color::tint(border));
    let inner = uistate::inner(rect, [6.0; 4]);
    text::draw_border_string(
        r,
        lookups,
        BorderFont::Ui,
        inner[0] + 12.0,
        inner[1] - 2.0,
        1.1,
        &text::BORDER_STRING_SHADOW,
        [1.0; 4],
        &entry.name,
    );
    // The icon groups (`PositionItems` + `UIItemIcon.DrawSelf`,
    // `UIItemIcon.cs:21-25`: `DrawItemIcon(item, 31, center, item.scale,
    // 32, White)`). Each group is appended to the row panel, so its
    // percentages resolve against the panel's inner (6 px inset) rect. The
    // preview arrays are built once per entry in the C# ctor (`:47-87`); the
    // cache keeps the same once-per-entry cost here (C0529).
    with_preview_groups(entry, |groups| {
        for (g, items) in groups.iter().enumerate() {
            for (i, item) in items.iter().enumerate() {
                let center = icon_center(&inner, g, i, items.len());
                super::slot::draw_item_icon_32_pulse(r, lookups, item, center, pulse);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loadout::{deserialize, ItemRecord};

    fn entry(name: &str) -> LoadoutEntry {
        LoadoutEntry {
            name: name.into(),
            loadout: ScenarioTestLoadout::default(),
        }
    }

    /// The search matches the NAME only (`DoesCommandMatchSearch`,
    /// `UIDebugLoadoutsList.cs:107-114`) — unlike the commands list — and the
    /// rows come back in `UIDebugLoadoutItem.CompareTo` order
    /// (`UIDebugLoadoutItem.cs:26-29`, `UIList.UpdateOrder` `UIList.cs:147-163`):
    /// `Name.CompareTo` is culture-sensitive (case-insensitive primary), so
    /// `arena` (1) < `BossArena` (2) < `BossTest` (0).
    #[test]
    fn the_search_filter_matches_the_name_only() {
        let entries = vec![entry("BossTest"), entry("arena"), entry("BossArena")];
        assert_eq!(visible_loadouts(&entries, ""), vec![1, 2, 0]);
        assert_eq!(visible_loadouts(&entries, "BOSS"), vec![2, 0]);
        assert_eq!(visible_loadouts(&entries, "  "), vec![1, 2, 0]);
        assert!(visible_loadouts(&entries, "zzz").is_empty());
    }

    /// c2474: `UIList.UpdateOrder` sorts through `UIDebugLoadoutItem.CompareTo`
    /// (`Name.CompareTo`, `UIDebugLoadoutItem.cs:26-29`) on every add, so the
    /// display/click order is the name order regardless of directory order.
    #[test]
    fn the_rows_are_sorted_by_name_like_ui_list_update_order() {
        let entries = vec![entry("zeta"), entry("Beta"), entry("alpha")];
        // CurrentCulture order: alpha (2) < Beta (1) < zeta (0).
        assert_eq!(visible_loadouts(&entries, ""), vec![2, 1, 0]);
        // The filter keeps the same sorted order.
        assert_eq!(visible_loadouts(&entries, "a"), vec![2, 1, 0]);
    }

    /// The 70 px row lattice and the shared container geometry.
    #[test]
    fn the_row_lattice_is_70_plus_5() {
        let screen = Vec2::new(1600.0, 900.0);
        let c = container_rect(screen);
        let p = panel_rect(&c);
        let list = list_rect(&p);
        assert_eq!(row_rect(&list, 0), [412.0, 292.0, 751.0, 70.0]);
        assert_eq!(row_rect(&list, 1), [412.0, 367.0, 751.0, 70.0]);
        assert_eq!(content_height(0), 0.0);
        assert_eq!(content_height(1), 70.0);
        assert_eq!(content_height(4), 300.0);
    }

    /// `PositionItems`' group geometry (`UIDebugLoadoutItem.cs:92-95`,
    /// `:106-113`): a lone icon centres (HAlign 0.5), two icons ride the
    /// group's edges.
    #[test]
    fn the_icon_groups_follow_position_items() {
        let row = [0.0, 0.0, 100.0, 70.0];
        // Group 0: [10, 30] wide 20, vertical 0.75 → y = 52.5 + 16.
        let (x, y) = icon_center(&row, 0, 0, 1);
        assert_eq!((x, y), (20.0, 68.5));
        // Two icons: HAlign 0 → x = 10 + 16 = 26; HAlign 1 → 30 - 32 + 16
        // = 14, with `(0.3f - 0.1f) * 100` = 20.000002 in f32.
        assert_eq!(icon_center(&row, 0, 0, 2).0, 26.0);
        assert_eq!(icon_center(&row, 0, 1, 2).0, 10.0 + (0.3f32 - 0.1f32) * 100.0 - 32.0 + 16.0);
        // Group 2 (armor): vertical 0.25 → y = 17.5 + 16 = 33.5.
        assert_eq!(icon_center(&row, 2, 0, 1).1, 33.5);
    }

    /// C0529 — the preview groups are built once per entry (C# ctor,
    /// `UIDebugLoadoutItem.cs:47`) and reused across frames; a loadout change
    /// at the same entry address invalidates the cached arrays.
    #[test]
    fn a5_c0529_preview_cache_reuses_groups_until_loadout_changes() {
        let mut e = entry("cached");
        e.loadout.items_inventory = vec![ItemRecord {
            index: 0,
            kind_name: "CopperShortsword".into(),
            prefix: 0,
            stack: 1,
        }];
        let first = with_preview_groups(&e, |g| (g[0].as_ptr() as usize, g[0].len()));
        let again = with_preview_groups(&e, |g| (g[0].as_ptr() as usize, g[0].len()));
        assert_eq!(first, again, "same entry reuses the cached preview groups");
        assert_eq!(first.1, 1);
        e.loadout.items_inventory.push(ItemRecord {
            index: 1,
            kind_name: "CopperShortsword".into(),
            prefix: 0,
            stack: 1,
        });
        let changed = with_preview_groups(&e, |g| g[0].len());
        assert_eq!(changed, 2, "changed loadout rebuilds the preview");
    }

    /// The preview groups apply inventory THEN ammo onto the same array
    /// (the ctor's `:49-50`), and the ammo group reads indices 54..57.
    #[test]
    fn the_preview_groups_apply_both_item_lists() {
        let mut l = ScenarioTestLoadout::default();
        l.items_inventory = vec![
            ItemRecord { index: 0, kind_name: "CopperShortsword".into(), prefix: 0, stack: 1 },
            ItemRecord { index: 54, kind_name: "MusketBall".into(), prefix: 0, stack: 99 },
        ];
        l.items_ammo = vec![
            ItemRecord { index: 55, kind_name: "WoodenArrow".into(), prefix: 0, stack: 250 },
        ];
        l.items_armor = vec![
            ItemRecord { index: 0, kind_name: "CopperHelmet".into(), prefix: 0, stack: 1 },
        ];
        let groups = preview_groups(&l);
        assert_eq!(groups[0].len(), 1); // the hotbar group: slot 0 only
        assert_eq!(groups[1].len(), 2); // ammo: 54 (from inventory) + 55
        assert_eq!(groups[1][0].count, 99);
        assert_eq!(groups[1][1].count, 250);
        assert_eq!(groups[2].len(), 1); // armor head
        assert_eq!(groups[3].len(), 0); // no accessories
    }

    /// c2476: the list's `new UIScrollbar()` never sets `AutoHide`
    /// (`UIDebugLoadoutsList.cs:78-83`), so `DrawSelf` draws the bar even when
    /// the content does not overflow (`UIScrollbar.cs:105`), with the
    /// `SetView`-clamped full-height handle (`UIScrollbar.cs:72-78`). The old
    /// `if content > list[3]` gate hid it on a short list.
    #[test]
    fn the_scrollbar_geometry_holds_on_a_non_overflowing_list() {
        let screen = Vec2::new(1600.0, 900.0);
        let pnl = panel_rect(&container_rect(screen));
        let list = list_rect(&pnl);
        let content = content_height(1); // 70 < 486 viewport
        assert!(content < list[3]);
        assert_eq!(panel::clamp_view(list[3], content), (content, content));
        // inner height = 546 - 10 = 536; handle spans the inner height + 7,
        // from inner.Y - 3 = 232 + 5 - 3 = 234.
        assert_eq!(
            panel::scrollbar_handle_at(scrollbar_rect(&pnl), list[3], content, 0.0),
            [1168.0, 234.0, 20.0, 543.0]
        );
    }

    /// A row click resolves through the 70 px lattice with the scroll.
    #[test]
    fn the_row_click_respects_the_scroll() {
        let screen = Vec2::new(1600.0, 900.0);
        let rows = vec![0, 1, 2];
        // Row 1 at scroll 0: y 367..437.
        assert_eq!(click_at(screen, Vec2::new(500.0, 400.0), 0.0, &rows), Click::Row(1));
        // Scrolled 75: row 2 lands at 367..437.
        assert_eq!(click_at(screen, Vec2::new(500.0, 400.0), 75.0, &rows), Click::Row(2));
        assert_eq!(click_at(screen, Vec2::new(700.0, 820.0), 0.0, &rows), Click::Back);
    }

    /// `UIInnerList.DrawChildren` (`UIList.cs:21-34`) draws every row whose
    /// AABB intersects the 486 px list rect (clipped by `OverflowHidden`), so
    /// the 8th row draws partially once `scroll % 75 > 39` (e.g. 74.9 → 35.9 px).
    #[test]
    fn the_row_culling_keeps_the_partial_bottom_row() {
        let screen = Vec2::new(1600.0, 900.0);
        let pnl = panel_rect(&container_rect(screen));
        let list = list_rect(&pnl);
        assert_eq!(list[3], 486.0);
        assert_eq!(visible_row_slots(&list, 0.0, 8), 0..7);
        assert_eq!(visible_row_slots(&list, 74.9, 8), 0..8);
        assert_eq!(visible_row_slots(&list, 114.0, 8), 1..8);
        assert_eq!(visible_row_slots(&list, 120.0, 8), 1..8);
        // Short lists draw every row; an empty list draws none.
        assert_eq!(visible_row_slots(&list, 0.0, 3), 0..3);
        assert_eq!(visible_row_slots(&list, 0.0, 0), 0..0);
    }

    /// `UIElement.GetElementAt` (`UIElement.cs:333-348,360-363`): a row
    /// scrolled partly outside the `UIList` only hovers inside the list rect.
    #[test]
    fn the_row_hover_is_gated_by_the_list_rect() {
        let screen = Vec2::new(1600.0, 900.0);
        let pnl = panel_rect(&container_rect(screen));
        let list = list_rect(&pnl);
        let rect = row_rect(&list, 0);
        let shifted = [rect[0], rect[1] - 40.0, rect[2], rect[3]];
        assert!(in_rect(Vec2::new(500.0, 280.0), shifted));
        assert!(!row_hovered(&list, &shifted, Vec2::new(500.0, 280.0)));
        assert!(row_hovered(&list, &shifted, Vec2::new(500.0, 320.0)));
    }

    /// c2475: `UserInterface.Update` dispatches the wheel to `GetElementAt`
    /// (`UserInterface.cs:223-226`); the attached `UIScrollbar` has no
    /// `ScrollWheel` override (`UIScrollbar.cs:103-151`), so a notch over it
    /// bubbles to the parent panel (`UIElement.cs:542-551`) and never reaches
    /// the sibling `UIList` (`UIList.cs:109-115`). Only the list rect is a
    /// wheel target.
    #[test]
    fn the_wheel_targets_the_list_but_not_the_attached_scrollbar() {
        let screen = Vec2::new(1600.0, 900.0);
        let panel = panel_rect(&container_rect(screen));
        let list = list_rect(&panel);
        let bar = scrollbar_rect(&panel);
        assert_eq!(list, [412.0, 292.0, 751.0, 486.0]);
        assert_eq!(bar, [1168.0, 232.0, 20.0, 546.0]);
        // 8 rows (600 px) overflow the 486 px viewport, so the bar is attached.
        assert!(content_height(8) > list[3]);
        assert!(wheel_target(screen, Vec2::new(500.0, 400.0), 8));
        assert!(!wheel_target(screen, Vec2::new(bar[0] + 10.0, 400.0), 8));
        assert!(!wheel_target(screen, Vec2::new(200.0, 400.0), 8));
    }

    /// `UITextPanel.TextDrawPosition` (`UITextPanel.cs:92-109`): the search
    /// box's contents draw at `box + (12, 4)` — the 12 px `UIPanel` padding
    /// plus the `MinHeight` 36.8 field (`box.y - 6.4` outer + 12 inner -
    /// `2 * 0.8` shift), not the old `box + (4, 5)` (`HAlign 0`,
    /// `UISearchBar.cs:60`).
    #[test]
    fn the_search_text_origin_is_the_uitextpanel_inner_origin() {
        let screen = Vec2::new(1600.0, 900.0);
        let p = panel_rect(&container_rect(screen));
        let search = search_rect(&p);
        let box_rect = [
            search[0] + SEARCH_BUTTON_W + 3.0,
            search[1],
            search[2] - SEARCH_BUTTON_W - 3.0,
            search[3],
        ];
        assert_eq!(box_rect, [437.0, 252.0, 175.0, 24.0]);
        assert_eq!(search_text_pos(box_rect), (449.0, 256.0));
        // The cancel hit box matches the drawn 24x24 cross at the box's right
        // edge (`HAlign 1`, `Left -2`, `UIWrappedSearchBar.cs:143-148`).
        assert_eq!(
            click_at(screen, Vec2::new(586.5, 264.0), 0.0, &[]),
            Click::SearchCancel
        );
        assert_eq!(
            click_at(screen, Vec2::new(609.5, 264.0), 0.0, &[]),
            Click::SearchCancel
        );
    }

    /// c2478 + c2477/F541 twin: the search bar draws the Blue
    /// `Button_Search` sheet with the hover `Button_Search_Border` overlay
    /// (`UIWrappedSearchBar.cs:77,98,108`), trims the shown text to the box
    /// (`UISearchBar.cs:83,91-114`), the list scrollbar uses the default Blue
    /// sheet (`UIScrollbar.cs:56-66`, `UIDebugLoadoutsList.cs:78`), and the
    /// state paints no full-screen backdrop (`UIDebugLoadoutsList.cs:14-146`,
    /// `IngameFancyUI.cs:190-230`; F541 c2471 twin).
    #[test]
    fn c2477_c2478_the_draw_uses_the_blue_sheets_trim_and_no_backdrop() {
        fn slice<'a>(src: &'a str, from: &str, to: &str) -> &'a str {
            let start = src.find(from).unwrap_or_else(|| panic!("missing {from}"));
            let rest = &src[start..];
            let end = rest.find(to).unwrap_or_else(|| panic!("missing {to}"));
            &rest[..end]
        }
        let src = include_str!("debug_loadouts.rs");
        let screen = slice(src, "pub fn draw_screen(", "fn draw_search_bar(");
        assert!(!screen.contains("BACKDROP"), "no full-screen dim in the C#");
        assert!(
            !screen.contains("white_uv()"),
            "the removed backdrop was the only white_uv() use"
        );
        assert!(
            screen.contains("lookups.ui_scrollbar_blue"),
            "new UIScrollbar() is the Blue theme (UIScrollbar.cs:56-66)"
        );
        assert!(
            !screen.contains("draw_scrollbar_handle_alpha"),
            "the Cyan-hardcoded helper must not draw this bar"
        );
        assert!(
            !screen.contains("if content > list[3]"),
            "AutoHide is false: the bar draws even when the list fits"
        );
        assert!(
            screen.contains("search_focused"),
            "the search-box focus state reaches draw_search_bar"
        );
        let search = slice(src, "fn draw_search_bar(", "fn draw_title(");
        assert!(
            search.contains("OUR_FAVORITE_COLOR"),
            "focused border is Main.OurFavoriteColor (UIWrappedSearchBar.cs:200-212)"
        );
        assert!(
            search.contains("lookups.ui_search_icon_blue"),
            "Blue Button_Search sheet (UIWrappedSearchBar.cs:98)"
        );
        assert!(
            search.contains("lookups.ui_search_border"),
            "Button_Search_Border hover overlay (:108)"
        );
        assert!(
            !search.contains("lookups.ui_search_icon {"),
            "the Red Button_Search_2 sheet (:101) must be gone"
        );
        assert!(
            search.contains("trim_search_display"),
            "TrimDisplayIfOverElementDimensions(0) (UISearchBar.cs:83,91-114)"
        );
        assert!(
            search.contains("search_text_pos("),
            "UITextPanel.TextDrawPosition origin (UITextPanel.cs:92-109)"
        );
        assert!(!search.contains("box_rect[0] + 4.0"));
    }

    /// A08-0319: the 3 px gap between the 22 px magnifier button and the box
    /// panel (`UIWrappedSearchBar.cs:103-117,136`) has no `OnLeftClick`
    /// handler in C#; only the magnifier and the box open the keyboard.
    #[test]
    fn a08_0319_click_in_search_gap_is_none() {
        let screen = Vec2::new(1600.0, 900.0);
        // search = [412, 252, 200, 24], box_x = 412 + 22 + 3 = 437.
        assert_eq!(
            click_at(screen, Vec2::new(423.0, 264.0), 0.0, &[]),
            Click::Search
        );
        assert_eq!(
            click_at(screen, Vec2::new(435.0, 264.0), 0.0, &[]),
            Click::None
        );
        assert_eq!(
            click_at(screen, Vec2::new(500.0, 264.0), 0.0, &[]),
            Click::Search
        );
    }

    /// A08-0320: `UITextBox` draws through `UITextPanel.DrawText` →
    /// `Utils.DrawBorderString` (`UITextPanel.cs:160-169`), i.e. the bordered
    /// text with the four ±1.5 px shadow passes, not the single-pass HUD text.
    #[test]
    fn a08_0320_search_text_uses_bordered_text_with_shadow() {
        fn slice<'a>(src: &'a str, from: &str, to: &str) -> &'a str {
            let start = src.find(from).unwrap_or_else(|| panic!("missing {from}"));
            let rest = &src[start..];
            let end = rest.find(to).unwrap_or_else(|| panic!("missing {to}"));
            &rest[..end]
        }
        let src = include_str!("debug_loadouts.rs");
        let search = slice(src, "fn draw_search_bar(", "fn draw_title(");
        assert!(search.contains("draw_border_string_faded("));
        assert!(search.contains("BORDER_STRING_SHADOW"));
        assert!(!search.contains("hud_text("));
    }

    /// A08-0321: the Back panel's `FadedMouseOut` latch switches
    /// `draw_back` to the `(63,82,151)*0.8` style after the first hover-out
    /// (`UIDebugLoadoutsList.cs:128-132`), matching the commands twin.
    #[test]
    fn a08_0321_back_faded_latch_selects_hover_out_style() {
        fn slice<'a>(src: &'a str, from: &str, to: &str) -> &'a str {
            let start = src.find(from).unwrap_or_else(|| panic!("missing {from}"));
            let rest = &src[start..];
            let end = rest.find(to).unwrap_or_else(|| panic!("missing {to}"));
            &rest[..end]
        }
        let src = include_str!("debug_loadouts.rs");
        let screen = slice(src, "pub fn draw_screen(", "fn draw_search_bar(");
        assert!(screen.contains("back_faded: bool"));
        assert!(screen.contains("draw_back(r, lookups, &container, mouse, back_faded)"));
        let back = slice(src, "fn draw_back(", "fn draw_row(");
        assert!(back.contains("fat_button_style_after_hover_out()"));
        assert!(back.contains("if back_faded"));
        let clicks = include_str!("../app/clicks.rs");
        assert!(clicks.contains("if self.debug_loadouts_back_sounded && !back_hover {"));
        assert!(clicks.contains("self.debug_loadouts_back_faded = true;"));
    }
}
