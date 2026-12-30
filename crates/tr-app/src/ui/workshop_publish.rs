//! The three Workshop list screens (`GameContent/UI/States/`):
//! `UIWorkshopSelectResourcePackToPublish` (:17-235, W4-d84 row 2),
//! `UIWorkshopSelectWorldToPublish` (:16-233, row 3) and
//! `UIWorkshopWorldImport` (:18-251, row 4). They share one chrome — the
//! 650-max root at Top 220, the `(-110, 1)` container panel, the `UIList`
//! with the `Recalculate` scrollbar-attach branch, the centred title and
//! Back panels (`workshop_kit`'s geometry helpers) — and differ only in
//! their rows and their `OnActivate` populate.
//!
//! Deviations (docs/ANALYSIS.md "The Workshop/ResourcePack screens"):
//! - The Publish tail is a notice: `WorkshopPublishInfoStateForResourcePack`
//!   / `ForWorld` (the Steam publish form,
//!   `UIWorkshopPublishResourcePackListItem.cs:129`) are out of the d84
//!   range; the click sets `front_hint` (the world-select rejection's
//!   convention).
//! - No Steam: the import screen's subscribed-world list is always empty
//!   (`UpdateWorkshopWorldList`, `UIWorkshopWorldImport.cs:142-153`), and
//!   the pack rows' `canPublish` is always true (no zip packs), so the
//!   grey row colours and the zip rejection menu stay unreachable —
//!   ported for the record, exercised by tests only.
//! - The gamepad snap points (`SetupGamepadPoints`) are out of scope (§J.3).

use glam::Vec2;
use tr_render::SpriteRenderer;

use crate::assets;
use crate::resource_pack::ResourcePackList;
use crate::ui::text::{self, font_width};
use crate::ui::uistate;
use crate::ui::{color, framework, panel, save_list, workshop_kit as kit};

/// The pack-publish screen's own state — `_entries`
/// (`UIWorkshopSelectResourcePackToPublish.cs:31`, the publishable list),
/// the `UIScrollbar.ViewPosition` and the `_menuToGoBackTo` target (`:29`).
/// The hub is the only opener (`Click_OpenResourcePackPublishMenu`,
/// `UIWorkshopHub.cs:156-160`), so `back` parks it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct PublishPacksState {
    /// `_entries` — `AssetInitializer.CreatePublishableResourcePacksList`
    /// filtered to `Branding == None` and ordered by `IsCompressed`
    /// (`PopulateEntries`, `:137-151`).
    pub packs: ResourcePackList,
    /// The `_entryList` row order (`PopulateEntries`, `:146-150`) — store
    /// indices, re-derived by [`Self::populate`].
    pub(crate) view: Vec<usize>,
    /// The list's `UIScrollbar.ViewPosition`.
    pub scroll: f32,
    /// `_menuToGoBackTo` (`:29`) — `HandleBackButtonUsage` (`:109-113`)
    /// restores it verbatim.
    pub back: Option<Box<crate::app::flow::FrontScreen>>,
}

impl PublishPacksState {
    /// `PopulateEntries` (`:137-151`): the publishable list (no saved
    /// state — `ResourcePackList.Publishable`, `IO/ResourcePackList.cs:68-79`),
    /// `where Branding == None` (always true without Steam) `orderby
    /// IsCompressed` (a stable sort; all false in the port, so the
    /// `AllPacks` name/version/file order survives).
    pub(crate) fn populate(&mut self) {
        let mut view = self.packs.all_packs();
        view.sort_by_key(|&i| self.packs.packs[i].is_compressed);
        // The view order IS the row order; the store keeps discovery order.
        self.view = view;
    }

    /// The row order `PopulateEntries` produced (store indices).
    pub(crate) fn rows(&self) -> &[usize] {
        &self.view
    }
}

/// Every static rect the three list screens share (`OnInitialize`,
/// `UIWorkshopSelectResourcePackToPublish.cs:40-82` and twins). `attached`
/// carries the `Recalculate` branch (`:84-102`): the list width drops 25
/// while the scrollbar is a panel child.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ListLayout {
    /// The 80%-wide, 650-max root at Top 220 (`:42-47`).
    pub root: [f32; 4],
    /// The container panel, `Height (-110, 1)` (`:48-51`).
    pub panel: [f32; 4],
    /// The `UIList` — `Width (0, 1)` detached / `(-25, 1)` attached
    /// (`:55`, `:92/:98`), `Height (0, 1)` of the panel inner.
    pub list: [f32; 4],
    /// The scrollbar attach rect (`:59-62`): `Width 20`, `HAlign 1`.
    pub scrollbar: [f32; 4],
    /// The centred Back panel (`:70-75`).
    pub back: [f32; 4],
    /// `Recalculate`'s `_isScrollbarAttached` (`:88-99`).
    pub attached: bool,
}

/// The shared chrome for `rows` rows of `row_h` px cards at the 5 px
/// `ListPadding` pitch (`UIList.cs:120-128`). The attach test is
/// `UIList.UpdateScrollbar`'s `SetView` + `CanScroll`
/// (`kit::list_scrollbar_attaches`).
pub(crate) fn list_layout(screen: Vec2, rows: usize, row_h: f32) -> ListLayout {
    let root = kit::workshop_root(screen);
    let panel = kit::workshop_panel(root);
    let panel_inner = uistate::inner(panel, [12.0; 4]);
    let content_h = content_height(rows, row_h);
    let attached = kit::list_scrollbar_attaches(panel_inner[3], content_h);
    // `:55` / `:98` — the list keeps the full inner width detached, drops
    // 25 attached; its height is the inner height either way (`:56`).
    let list = [
        panel_inner[0],
        panel_inner[1],
        panel_inner[2] - if attached { 25.0 } else { 0.0 },
        panel_inner[3],
    ];
    let scrollbar = kit::workshop_scrollbar(panel_inner);
    let back = kit::workshop_back(root);
    ListLayout { root, panel, list, scrollbar, back, attached }
}

/// The `UIList` content height for `rows` cards of `row_h` px
/// (`UIList.cs:120-128`): one 5 px `ListPadding` per row, a single row
/// drops it. 82 px publish rows (`kit::publish_content_height`) and 96 px
/// import rows are the two callers.
pub(crate) fn content_height(rows: usize, row_h: f32) -> f32 {
    match rows {
        0 => 0.0,
        1 => row_h,
        n => n as f32 * (row_h + 5.0),
    }
}

/// The element ids the pointer machine needs — the publish/import rows'
/// `OnLeftDoubleClick` subscriptions (`UIWorkshopPublishResourcePackListItem.cs:56/:82`,
/// `UIWorkshopPublishWorldListItem.cs:35/:42`,
/// `UIWorkshopImportWorldListItem.cs:39/:46`) fire on the same element
/// twice inside 500 ms, the `select_hit` pattern.
pub(crate) const BACK: u32 = 1;
/// The inert centred title panel (`UIWorkshopSelectResourcePackToPublish.cs:
/// 64-69` and twins): appended to the root after the container and before
/// Back, so the reverse walk tests Back, then the title, then the rows and
/// lets it swallow the ~3.6 px overlap strip over the list top (c1204/c1206).
/// No handlers -> the click is dead; kept clear of Back/SCROLLBAR/row ids.
pub(crate) const TITLE: u32 = u32::MAX;
/// Row `i`'s body, icon and action button occupy
/// `ROW_BASE + i*ROW_PARTS .. +ROW_PARTS`.
pub(crate) const ROW_BASE: u32 = 2;
/// The card `UIPanel` itself (`OnLeftDoubleClick`).
pub(crate) const PART_BODY: u32 = 0;
/// The Publish / Play button (`OnLeftClick`).
pub(crate) const PART_ACTION: u32 = 1;
/// The icon area (`_iconArea`/`_worldIcon` — its own `OnLeftDoubleClick`
/// element, `UIWorkshopPublishResourcePackListItem.cs:49-56`,
/// `UIWorkshopPublishWorldListItem.cs:33-37`,
/// `UIWorkshopImportWorldListItem.cs:38-41`; c1205).
pub(crate) const PART_ICON: u32 = 2;
/// The parts per row (body, action, icon).
pub(crate) const ROW_PARTS: u32 = 3;

pub(crate) const fn row_part(row: usize, part: u32) -> u32 {
    ROW_BASE + row as u32 * ROW_PARTS + part
}

/// What a click on a list screen hit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Click {
    None,
    /// `GoBackClick` → `HandleBackButtonUsage` (`:104-113` and twins).
    Back,
    /// The Publish button (single click) or the card/icon double-click
    /// (`PublishButtonClick_ImportResourcePackToLocalFiles`, `:125-131`;
    /// the world twin `:73-79`).
    Publish(usize),
    /// The import row's play button / double-click
    /// (`ImportButtonClick_ImportWorldToLocalFiles`,
    /// `UIWorkshopImportWorldListItem.cs:96-105`).
    Import(usize),
}

/// The title panel's rect over the headless font metrics — the hit table's
/// twin of `draw_chrome_title_back`'s `kit::workshop_title(l.root, title_w)`.
pub(crate) fn title_rect(
    l: &ListLayout,
    lookups: &assets::Lookups,
    title_key: &str,
) -> [f32; 4] {
    let title = crate::lang::text(title_key);
    let title_w = match &lookups.death_font {
        Some(f) => font_width(f, &title, 1.0),
        None => title.chars().count() as f32 * 8.0,
    };
    kit::workshop_title(l.root, title_w)
}

/// The flat element list in the C# append order: the rows (body first, then
/// the icon area and the action button — both appended children, so the
/// reverse walk tests the button, then the icon, then the body), then the
/// inert title panel, then Back (appended to the root after the container,
/// `UIWorkshopSelectResourcePackToPublish.cs:64-80`). `action_rect` /
/// `icon_rect` pick the row's button and icon-area rects.
#[allow(clippy::too_many_arguments)]
fn elements(
    l: &ListLayout,
    rows: usize,
    row_h: f32,
    scroll: f32,
    action_rect: impl Fn([f32; 4], usize) -> [f32; 4],
    icon_rect: impl Fn([f32; 4], usize) -> [f32; 4],
    title: [f32; 4],
) -> Vec<framework::Element> {
    let mut out = Vec::with_capacity(rows * 3 + 2);
    // The rows ride the translated inner list (`UIList.cs:181`); the
    // viewport stays the `UIList`'s own rect (`UIList.cs:59`).
    let row_rect = [l.list[0], l.list[1] - scroll, l.list[2], l.list[3]];
    for i in 0..rows {
        let card = [row_rect[0], row_rect[1] + i as f32 * (row_h + 5.0), row_rect[2], row_h];
        let body = row_part(i, PART_BODY);
        out.push(framework::Element::row(card, body, l.list));
        out.push(framework::Element::row_child(
            icon_rect(row_rect, i),
            row_part(i, PART_ICON),
            body,
            l.list,
        ));
        out.push(framework::Element::row_child(
            action_rect(row_rect, i),
            row_part(i, PART_ACTION),
            body,
            l.list,
        ));
    }
    // The inert title panel (`:64-69`): appended after the container and
    // before Back, so the reverse walk tests Back, then title, then rows.
    out.push(framework::Element::hit(title, TITLE));
    out.push(framework::Element::hit(l.back, BACK));
    out
}

/// The element under the pointer — `App::front_hit`'s feed for the
/// pointer machine (the double-click identity).
#[allow(clippy::too_many_arguments)]
pub(crate) fn hit_element(
    l: &ListLayout,
    lookups: &assets::Lookups,
    title_key: &str,
    rows: usize,
    row_h: f32,
    scroll: f32,
    action_rect: impl Fn([f32; 4], usize) -> [f32; 4],
    icon_rect: impl Fn([f32; 4], usize) -> [f32; 4],
    mouse: Vec2,
) -> Option<u32> {
    let title = title_rect(l, lookups, title_key);
    framework::get_element_at(
        &elements(l, rows, row_h, scroll, action_rect, icon_rect, title),
        mouse,
    )
}

/// The click table over the scrolled list. `double_click` is the pointer
/// machine's `DoubleClick` for this press — the card body's and the icon
/// area's `OnLeftDoubleClick` publish/import exactly like the button.
#[allow(clippy::too_many_arguments)]
pub(crate) fn click_at(
    l: &ListLayout,
    lookups: &assets::Lookups,
    title_key: &str,
    rows: usize,
    row_h: f32,
    scroll: f32,
    action_rect: impl Fn([f32; 4], usize) -> [f32; 4],
    icon_rect: impl Fn([f32; 4], usize) -> [f32; 4],
    mouse: Vec2,
    double_click: bool,
    import: bool,
) -> Click {
    let Some(id) =
        hit_element(l, lookups, title_key, rows, row_h, scroll, action_rect, icon_rect, mouse)
    else {
        return Click::None;
    };
    if id == BACK {
        return Click::Back;
    }
    // The inert title panel swallows its overlap band (`:64-69`).
    if id == TITLE || id < ROW_BASE {
        return Click::None;
    }
    let row = ((id - ROW_BASE) / ROW_PARTS) as usize;
    let part = (id - ROW_BASE) % ROW_PARTS;
    match part {
        PART_ACTION => {
            if import { Click::Import(row) } else { Click::Publish(row) }
        }
        // The body and the icon area: only the double-click subscription
        // fires (`base.OnLeftDoubleClick`, `:82` and twins; `_iconArea`
        // `:56`, `_worldIcon` `UIWorkshopPublishWorldListItem.cs:36`).
        PART_BODY | PART_ICON if double_click => {
            if import { Click::Import(row) } else { Click::Publish(row) }
        }
        _ => Click::None,
    }
}

// --- The publish rows (82 px) ------------------------------------------------

/// One publish row's geometry — `UIWorkshopPublishResourcePackListItem`
/// (`:41-101`, `DrawSelf` `:187-215`) and its world twin
/// (`UIWorkshopPublishWorldListItem.cs:25-59`, `:107-139`). The card is
/// 82 px, `SetPadding(6)`; the icon block sits `Left 4`, `VAlign 0.5`;
/// the Publish button `HAlign 1`, `VAlign 1`; the two info plates split
/// the space between the icon and the button.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PublishRow {
    /// The 82 px card panel (`:97-99`).
    pub card: [f32; 4],
    /// The icon element — 72x72 for packs, clamped by `Recalculate` to the
    /// panel's 70 px inner height (`UIElement.cs:35,322`; A08-0394), the
    /// 60x58 world icon for worlds (`UIWorkshopPublishWorldListItem.cs:32-34`).
    pub icon: [f32; 4],
    /// The pack icon's inner `UIImage` — `(-6, 1)` centred, `ScaleToFit`
    /// (`:57-66`); `None` on world rows.
    pub pack_icon: Option<[f32; 4]>,
    /// The pack icon's `Achievement_Borders` frame, centred
    /// (`:67-72`); `None` on world rows.
    pub icon_border: Option<[f32; 4]>,
    /// The Publish button — `HAlign 1`, `VAlign 1` of the inner
    /// (`:79-80`), sized by `kit::publish_button_size`.
    pub publish: [f32; 4],
    /// The name position — packs `(icon right + 8, inner.Y + 3)`
    /// (`:193`), worlds `(icon right + 6, inner.Y + 3)` (`:116`).
    pub name_pos: [f32; 2],
    /// The first info plate (author / difficulty) — `num2` wide at the
    /// button's height, bottom-aligned (`:194-198` / `:114-118`).
    pub plate1: [f32; 4],
    /// The second plate (version / size) — `+ num2 + 5` (`:205-207` /
    /// `:126-132`); the world size plate grows 40 px off-English.
    pub plate2: [f32; 4],
}

/// Row `index`'s publish geometry. `icon_w`/`icon_h` are 72/72 for packs
/// and 60/58 for worlds; `btn` is the measured Publish button size;
/// `size_plate_extra` is the non-English `+40f`
/// (`UIWorkshopPublishWorldListItem.cs:128-131`), 0 for packs.
pub(crate) fn publish_row(
    row_rect: [f32; 4],
    index: usize,
    icon_w: f32,
    icon_h: f32,
    btn: [f32; 2],
    size_plate_extra: f32,
) -> PublishRow {
    let card = super::workshop_rows::row_card(row_rect, index, 82.0, 87.0);
    let inner = uistate::inner(card, [6.0; 4]);
    // `Height 72` is clamped by `UIElement.Recalculate` to the panel's 70 px
    // inner height (`MaxHeight = Fill`; `UIElement.cs:35,312-322`):
    // `UIWorkshopPublishResourcePackListItem.cs:49-66`, A08-0394.
    let area_h = icon_h.min(inner[3]);
    // `Left 4`, `VAlign 0.5` of the inner (`:53-54` / `:33-34`).
    let icon = [
        inner[0] + 4.0,
        inner[1] + (inner[3] - area_h) * 0.5,
        icon_w,
        area_h,
    ];
    let pack_icon = if icon_w == 72.0 {
        // `(-6, 1)` centred in the clamped 72x70 area (`:59-62`).
        Some([icon[0] + 3.0, icon[1] + 3.0, icon_w - 6.0, area_h - 6.0])
    } else {
        None
    };
    let icon_border = if icon_w == 72.0 {
        // The 72x72 frame: `ScaleToFit` is false on the border `UIImage`
        // (`UIWorkshopPublishResourcePackListItem.cs:67-72`, `UIImage.cs:102`),
        // so it paints its natural 72x72 texture at the icon area origin and
        // overflows the clamped 72x70 area by 2 px instead of squashing (C0998).
        Some([icon[0], icon[1], icon_w, icon_h])
    } else {
        None
    };
    let publish = [
        inner[0] + inner[2] - btn[0],
        inner[1] + inner[3] - btn[1],
        btn[0],
        btn[1],
    ];
    // The name anchor + the two info plates come from the row model
    // (`ui/workshop_rows.rs`, a11-wrow-01-1): packs and worlds differ only in
    // the name gap (+8 / +6) and the world size plate's culture delta.
    let (name_pos, plate1, plate2) = if icon_w == 72.0 {
        let l = super::workshop_rows::WorkshopPublishPackRow::info_layout(inner, icon_w, btn);
        (l.name_pos, l.author_panel, l.version_panel)
    } else {
        let l = super::workshop_rows::WorkshopPublishWorldRow::info_layout(
            inner,
            icon_w,
            btn,
            size_plate_extra == 0.0,
        );
        (l.name_pos, l.difficulty_panel, l.size_panel)
    };
    PublishRow { card, icon, pack_icon, icon_border, publish, name_pos, plate1, plate2 }
}

/// The publish rows' hover colours (`SetColorsToHovered`/`ToNotHovered`,
/// `UIWorkshopPublishResourcePackListItem.cs:103-123`; the world twin has
/// no grey arm, `:61-71`). `can_publish` is `!IsCompressed` — always true
/// in the port (no zips), so the grey pair is unreachable live; ported
/// for the record. XNA byte truncation throughout.
pub(crate) fn publish_row_colors(hover: bool, can_publish: bool) -> ([u8; 4], [u8; 4]) {
    if can_publish {
        if hover {
            ([73, 94, 171, 255], [89, 116, 213, 255]) // `:105-106`
        } else {
            (
                color::mul([63, 82, 151, 255], 0.7), // `:116`
                color::mul([89, 116, 213, 255], 0.7), // `:117`
            )
        }
    } else if hover {
        // `:109-110` — border (150,150,150), bg Lerp(hover, (120,120,120), .5).
        (
            color::lerp([73, 94, 171, 255], [120, 120, 120, 255], 0.5),
            [150, 150, 150, 255],
        )
    } else {
        // `:120-121` — border (127,127,127)*0.7, bg Lerp(rest, (80,80,80), .5)*0.7.
        (
            color::mul(color::lerp([63, 82, 151, 255], [80, 80, 80, 255], 0.5), 0.7),
            color::mul([127, 127, 127, 255], 0.7),
        )
    }
}

/// The Publish button size without a renderer — the click table's twin
/// of `kit::publish_button_size` (the bitmap fallback estimates 8 px per
/// char, the `pack_info_desc_height` convention).
pub(crate) fn publish_button_size_headless(lookups: &assets::Lookups) -> [f32; 2] {
    let title = crate::lang::text("Workshop.Publish");
    let title_w = match &lookups.ui_font {
        Some(f) => font_width(f, &title, 1.0),
        None => title.chars().count() as f32 * 8.0,
    };
    match lookups.workshop_publish_icon {
        Some(icon) => [
            title_w + icon.width as f32 + 26.0,
            16.0f32.max(icon.height as f32) + 16.0,
        ],
        None => [44.0, 34.0],
    }
}

/// The pack row's Publish button rect for the click table / hit ids.
pub(crate) fn pack_action_rect(lookups: &assets::Lookups, row_rect: [f32; 4], i: usize) -> [f32; 4] {
    publish_row(row_rect, i, 72.0, 72.0, publish_button_size_headless(lookups), 0.0).publish
}

/// The pack row's `_iconArea` rect for the click table (72x72, `Left 4`,
/// `UIWorkshopPublishResourcePackListItem.cs:49-55`; c1205).
pub(crate) fn pack_icon_rect(lookups: &assets::Lookups, row_rect: [f32; 4], i: usize) -> [f32; 4] {
    publish_row(row_rect, i, 72.0, 72.0, publish_button_size_headless(lookups), 0.0).icon
}

// --- The pack-publish screen's draw ------------------------------------------

/// `UIWorkshopSelectResourcePackToPublish.Draw` (`:153-162` → `base.Draw`):
/// the shared chrome plus one `UIWorkshopPublishResourcePackListItem` per
/// publishable pack. `mouse` drives the row hover and the Back panel.
pub(crate) fn draw_publish_packs(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    state: &PublishPacksState,
    screen: Vec2,
    mouse: Vec2,
    scroll_drag: bool,
) {
    let rows = state.rows();
    let l = list_layout(screen, rows.len(), 82.0);
    // The container `UIPanel` is appended to the root before the title and
    // Back (`UIWorkshopSelectResourcePackToPublish.cs:48-52,64-80`), and
    // `UIElement.Draw` paints a child's `DrawSelf` then its children
    // (`UIElement.cs:224-234`): panel bg -> UIList rows -> attached scrollbar
    // -> title -> Back. (Before the reorder the whole chrome preceded the
    // rows, so the title's 3.6 px overlap band under-painted the list.)
    draw_chrome_panel(r, lookups, &l);
    let btn = kit::publish_button_size(r, lookups);
    // The inert title panel's rect (`:64-69`): it sits over the list's top
    // edge and swallows the overlap band's hover (c1206).
    let title = crate::lang::text("UI.WorkshopSelectResourcePackToPublishMenuTitle");
    let title_w = match &lookups.death_font {
        Some(f) => font_width(f, &title, 1.0),
        None => r.text_width(&title, 1.0),
    };
    let title_rect = kit::workshop_title(l.root, title_w);
    let row_rect = [l.list[0], l.list[1] - state.scroll, l.list[2], l.list[3]];
    // `UIList`'s `OverflowHidden` scissor (`UIList.cs:54-60`,
    // `UIElement.cs:222-237`): a straddling row clips at the list edge and
    // never paints over the chrome title. K9-3.
    r.push_clip(l.list);
    for (i, &store) in rows.iter().enumerate() {
        let row = publish_row(row_rect, i, 72.0, 72.0, btn, 0.0);
        // The viewport filter (`UIList.cs:59`'s OverflowHidden).
        if row.card[1] + row.card[3] <= l.list[1] || row.card[1] >= l.list[1] + l.list[3] {
            continue;
        }
        let pack = &state.packs.packs[store];
        // The row hover comes from the UIList's own hit test (`UIElement.cs:
        // 330-357`): a card scrolled under the list's top edge is not
        // reachable, so the raw card rect must be intersected with the
        // viewport (`a11-wpub-01-3`).
        let hover = crate::ui::in_rect(mouse, row.card)
            && crate::ui::in_rect(mouse, l.list)
            && !crate::ui::in_rect(mouse, title_rect);
        // `canPublish = !entry.IsCompressed` (`:149`) — always true here.
        let (bg, border) = publish_row_colors(hover, !pack.is_compressed);
        panel::draw_panel(r, lookups, lookups.ui_panel_bg, row.card, color::tint(bg));
        panel::draw_panel(r, lookups, lookups.ui_panel_border, row.card, color::tint(border));
        // The icon block (`:57-74`): the pack's own decoded icon when present
        // (`CreateIcon`), else the fallback, scaled into the 66x66 inner box;
        // the Achievement_Borders frame over it. K9-13.
        let icon = lookups
            .pack_icons
            .get(&pack.file_name)
            .or(lookups.default_pack_icon.as_ref());
        if let (Some(icon), Some(rect)) = (icon, row.pack_icon) {
            crate::ui::push_whole(r, lookups, icon, rect, [1.0; 4]);
        }
        if let (Some(borders), Some(rect)) = (lookups.ach_borders, row.icon_border) {
            crate::ui::push_whole(r, lookups, &borders, rect, [1.0; 4]);
        }
        // The name (`:193`): White, `(icon right + 8, inner.Y + 3)`.
        text::border_string(r, lookups, row.name_pos[0], row.name_pos[1], [1.0; 4], &pack.name);
        // The two info plates (`:194-214`): author then version, centred
        // with the `+3` y offset, at the button's height.
        kit::draw_info_plate(r, lookups, row.plate1);
        let author = kit::author_line(pack);
        draw_plate_text(r, lookups, row.plate1, &author, [1.0; 4], false);
        kit::draw_info_plate(r, lookups, row.plate2);
        let version = kit::version_line(pack);
        draw_plate_text(r, lookups, row.plate2, &version, [1.0; 4], false);
        // The Publish button (`:78-84`), its own hover state.
        kit::draw_publish_button(r, lookups, row.publish, hover && crate::ui::in_rect(mouse, row.publish));
    }
    r.pop_clip();
    draw_list_scrollbar(r, lookups, &l, rows.len(), 82.0, state.scroll, mouse, scroll_drag);
    draw_chrome_title_back(
        r,
        lookups,
        &l,
        "UI.WorkshopSelectResourcePackToPublishMenuTitle",
        mouse,
    );
}

/// The container panel's 9-slice background + border: the `UIPanel` appended
/// to the root **first** (`UIWorkshopSelectResourcePackToPublish.cs:48-52`,
/// `UIWorkshopSelectWorldToPublish.cs:45-49`,
/// `UIWorkshopWorldImport.cs:51-55`), so it paints before its list/scrollbar
/// children and the title/Back siblings.
fn draw_chrome_panel(r: &mut SpriteRenderer, lookups: &assets::Lookups, l: &ListLayout) {
    panel::draw_panel(r, lookups, lookups.ui_panel_bg, l.panel, color::tint(kit::CLUSTER_PANEL_BG));
    panel::draw_panel(r, lookups, lookups.ui_panel_border, l.panel, color::tint(uistate::TEXT_PANEL_BORDER));
}

/// The centred title (`:64-69`) and the Back panel (`:70-80`, `FadedMouseOver`/
/// `Out`): appended to the root **after** the container panel and its list
/// (`:69`, `:79`), so `UIElement.Draw`'s in-order children pass
/// (`UIElement.cs:224-234`) paints them over the list rows and the scrollbar
/// — the title top `Top -40` + `MinHeight 55.6` reaches `root.y + 15.6` into
/// the list's `root.y + 12` top, and in C# that overlap band belongs to the
/// title for `ContainsPoint` too.
fn draw_chrome_title_back(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    l: &ListLayout,
    title_key: &str,
    mouse: Vec2,
) {
    let title = crate::lang::text(title_key);
    let title_w = match &lookups.death_font {
        Some(f) => font_width(f, &title, 1.0),
        None => r.text_width(&title, 1.0),
    };
    let title_rect = kit::workshop_title(l.root, title_w);
    uistate::draw_text_panel(
        r, lookups, title_rect,
        &uistate::TextPanelStyle {
            text_scale: 0.8,
            large: true,
            padding: 15.0,
            bg: kit::TITLE_BG,
            border: uistate::TEXT_PANEL_BORDER,
        },
        &title, title_w, false,
    );
    let back_text = crate::lang::text("UI.Back");
    let back_w = match &lookups.death_font {
        Some(f) => font_width(f, &back_text, 1.0),
        None => r.text_width(&back_text, 1.0),
    };
    uistate::draw_text_panel(
        r, lookups, l.back,
        &uistate::TextPanelStyle {
            text_scale: 0.7,
            large: true,
            padding: 12.0,
            bg: uistate::TEXT_PANEL_BG,
            border: uistate::TEXT_PANEL_BORDER,
        },
        &back_text, back_w, crate::ui::in_rect(mouse, l.back),
    );
}

/// The attached scrollbar (`Recalculate`, `:84-102` — drawn only while
/// attached; `AutoHide` stays false, `UIScrollbar.cs:29`).
///
/// All three screens build the bar with a bare `new UIScrollbar()`
/// (`UIWorkshopSelectResourcePackToPublish.cs:59`,
/// `UIWorkshopSelectWorldToPublish.cs:56`, `UIWorkshopWorldImport.cs:62`):
/// the default **Blue** theme reads `Images/UI/Scrollbar` (`:61`), the Cyan
/// `Scrollbar2` is the `ColorTheme.Cyan` arm only (`:62-65`). The handle
/// tint is `White * ((_isDragging || _isHoveringOverHandle) ? 1 : 0.85)`
/// (`:116-122`). `_isDragging` rides the App's `front_scroll_drag` latch
/// (`app/flow.rs`, `front_workshop_scrollbar_press`/`_drag`) passed in as
/// `dragging`, or'd with the per-frame hover arm (c1141).
fn draw_list_scrollbar(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    l: &ListLayout,
    rows: usize,
    row_h: f32,
    scroll: f32,
    mouse: Vec2,
    dragging: bool,
) {
    if l.attached {
        let view = l.list[3];
        let max_view = content_height(rows, row_h);
        let (hovering, _) =
            panel::scrollbar_hover_tick(l.scrollbar, view, max_view, scroll, mouse, false);
        let alpha = if dragging || hovering { 1.0 } else { 0.85 };
        panel::draw_scrollbar_themed(
            r,
            lookups,
            l.scrollbar,
            view,
            max_view,
            scroll,
            false,
            lookups.ui_scrollbar_blue,
            alpha,
        );
    }
}

/// The world rows' shrink-to-fit scale: `num5 = (x > num4) ? num4 / x : 1f`
/// with `num4 = plateW - 6f` (`UIWorkshopPublishWorldListItem.cs:121-129`;
/// the import twin is `num3 = 100 - 6` at
/// `UIWorkshopImportWorldListItem.cs:174-180`).
fn plate_label_scale(text_w: f32, plate_w: f32) -> f32 {
    let max_w = plate_w - 6.0;
    if text_w > max_w && text_w > 0.0 {
        max_w / text_w
    } else {
        1.0
    }
}

/// One info plate's centred label — `vector + (plateW/2 - textW*scale/2,
/// plateH/2 - textH*scale/2 + 3)` (`UIWorkshopPublishResourcePackListItem.cs:
/// 202-207`). `clamp` selects the world rows' shrink-to-fit arm
/// (`UIWorkshopPublishWorldListItem.cs:121-132`): the pack rows' author and
/// version labels keep scale 1.
fn draw_plate_text(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    plate: [f32; 4],
    label: &str,
    tint: [f32; 4],
    clamp: bool,
) {
    let w = text::hud_text_width(r, lookups, label, 1.0);
    let h = text::line_height(lookups);
    let scale = if clamp { plate_label_scale(w, plate[2]) } else { 1.0 };
    text::draw_border_string_faded(
        r,
        lookups,
        text::BorderFont::Ui,
        plate[0] + plate[2] * 0.5 - w * scale * 0.5,
        plate[1] + plate[3] * 0.5 - h * scale * 0.5 + 3.0,
        scale,
        &text::BORDER_STRING_SHADOW,
        tint,
        label,
    );
}

/// The non-English size plate's `+40f`
/// (`UIWorkshopPublishWorldListItem.cs:128-131`,
/// `UIWorkshopImportWorldListItem.cs:182-185`):
/// `!GameCulture.English.IsActive`.
pub(crate) fn size_plate_extra() -> f32 {
    if crate::lang::active_culture() == tr_core::localization::GameCulture::English {
        0.0
    } else {
        40.0
    }
}

/// `UIWorkshopSelectWorldToPublish.PopulateEntries` (`:134-149`):
/// `Main.LoadWorlds`, drop `!IsValid`, `orderby IsFavorite descending,
/// Name, GetFileName()` — NOT the world-select sort (no Journey key).
///
/// The `Name` and `GetFileName()` keys go through `Comparer<string>.Default`
/// (culture-sensitive `String.CompareTo` through the LINQ `orderby`);
/// `Enumerable.ThenBy` uses the same default comparer. The port has no ICU
/// dependency, so both keys use the same case-folded approximation as the
/// world-select list: `save_list::compare_names` (lowercase primary +
/// lowercase-first tie-break, matching en-US ASCII order; accented/non-ASCII
/// collation stays unmodelled — recorded in `docs/ANALYSIS.md`). Thus
/// `"apple" < "Banana"`, unlike ordinal `str::cmp`.
pub(crate) fn sort_publish_worlds(worlds: &mut [save_list::WorldEntry]) {
    worlds.sort_by(|a, b| {
        b.is_favorite
            .cmp(&a.is_favorite)
            .then_with(|| save_list::compare_names(&a.name, &b.name))
            .then_with(|| {
                let fa = a.path.as_deref().and_then(std::path::Path::file_name);
                let fb = b.path.as_deref().and_then(std::path::Path::file_name);
                match (fa, fb) {
                    (Some(fa), Some(fb)) => save_list::compare_names(
                        &fa.to_string_lossy(),
                        &fb.to_string_lossy(),
                    ),
                    _ => fa.cmp(&fb),
                }
            })
    });
}

// --- The world-publish screen (row 3) ----------------------------------------

/// `UIWorkshopSelectWorldToPublish`'s own state — the `_entryList` rows
/// (`PopulateEntries`, `:134-149`: `Main.LoadWorlds`, drop `!IsValid`,
/// the favourite/name/file sort), the list scroll and the
/// `_menuToGoBackTo` target (`:28`).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct PublishWorldsState {
    /// The valid worlds in `PopulateEntries` order.
    pub worlds: Vec<save_list::WorldEntry>,
    /// The list's `UIScrollbar.ViewPosition`.
    pub scroll: f32,
    /// `_menuToGoBackTo` (`:28`) — the hub.
    pub back: Option<Box<crate::app::flow::FrontScreen>>,
    /// A08-0052 — the rows' fresh `UICyclingImage`/`UpdateGlitchAnimation`
    /// walkers (`PopulateEntries` builds new `UIWorkshopPublishWorldListItem`s
    /// on every `OnActivate`, `:134-149`): the frame counter starts at 0 per
    /// activation and ticks once per UI update while the list is live.
    pub icon_state: crate::ui::world_select::WorldIconState,
}

/// The world row's icon dimensions from `GetIconElement`'s texture
/// (`AWorldListItem.cs:171-185`): Zenith 62x60, Hallow hardmode 59x58, else
/// 60x58 (`world_select::world_icon_size`).
pub(crate) fn world_row_icon_size(entry: &save_list::WorldEntry) -> [f32; 2] {
    crate::ui::world_select::world_icon_size(
        &crate::ui::world_select::WorldIconFlags::from_entry(entry),
    )
}

/// The world row's Publish button rect for the click table / hit ids.
pub(crate) fn world_action_rect(lookups: &assets::Lookups, row_rect: [f32; 4], i: usize) -> [f32; 4] {
    world_action_rect_for_entry(lookups, row_rect, i, None)
}

/// Entry-aware [`world_action_rect`] (C0999): uses the world's real icon
/// width (`world_select::world_icon_size`), which feeds the name/plate anchors.
pub(crate) fn world_action_rect_for_entry(
    lookups: &assets::Lookups,
    row_rect: [f32; 4],
    i: usize,
    entry: Option<&save_list::WorldEntry>,
) -> [f32; 4] {
    let [w, h] = entry.map_or([60.0, 58.0], world_row_icon_size);
    publish_row(
        row_rect, i, w, h,
        publish_button_size_headless(lookups),
        size_plate_extra(),
    )
    .publish
}

/// The world row's `_worldIcon` rect for the click table (60x58,
/// `UIWorkshopPublishWorldListItem.cs:33-37`; c1205).
pub(crate) fn world_icon_rect(lookups: &assets::Lookups, row_rect: [f32; 4], i: usize) -> [f32; 4] {
    world_icon_rect_for_entry(lookups, row_rect, i, None)
}

/// Entry-aware [`world_icon_rect`] (C0999): the icon's natural 62x60 / 59x58
/// / 60x58 rect.
pub(crate) fn world_icon_rect_for_entry(
    lookups: &assets::Lookups,
    row_rect: [f32; 4],
    i: usize,
    entry: Option<&save_list::WorldEntry>,
) -> [f32; 4] {
    let [w, h] = entry.map_or([60.0, 58.0], world_row_icon_size);
    publish_row(
        row_rect, i, w, h,
        publish_button_size_headless(lookups),
        size_plate_extra(),
    )
    .icon
}

/// The 60x58 row icon (`GetIconElement`, `AWorldListItem.cs:171-185`): a
/// Zenith world draws the animated 7x16 `IconEverythingAnimated` cell of its
/// per-activation [`GlitchAnimation`](crate::ui::world_select::GlitchAnimation)
/// (`:173-179`), every other world cycles `GetIcons()` on the row list's own
/// `UICyclingImage` clock (`WorldIconState::cycle_time`, 45 updates/step,
/// restarted at 0 per activation — A08-0052). A stripped content pack
/// without the animated/variant sheet keeps the plain icon (`draw_card`'s
/// fallback).
fn draw_row_world_icon(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    icon_state: &crate::ui::world_select::WorldIconState,
    index: usize,
    entry: &save_list::WorldEntry,
    rect: [f32; 4],
) {
    let flags = crate::ui::world_select::WorldIconFlags::from_entry(entry);
    if flags.zenith {
        if let Some(sheet) = lookups
            .world_icons
            .get(crate::ui::world_select::EVERYTHING_ANIMATED_SHEET)
        {
            let glitch = icon_state
                .glitch
                .get(index)
                .copied()
                .flatten()
                .unwrap_or_default();
            let src = glitch.frame_src(sheet);
            let (aw, ah) = (lookups.atlas_size.0 as f32, lookups.atlas_size.1 as f32);
            let x0 = sheet.x as f32 + src[0];
            let y0 = sheet.y as f32 + src[1];
            let uv = [x0 / aw, y0 / ah, (x0 + src[2]) / aw, (y0 + src[3]) / ah];
            r.push_ui_sprite([rect[0], rect[1]], [src[2], src[3]], uv, [1.0; 4]);
            return;
        }
    } else {
        let icon_name = crate::ui::world_select::world_icon_sheet_name(
            &flags,
            icon_state.cycle_time(),
        );
        if let Some(sheet) = lookups
            .world_icons
            .get(&icon_name)
            .or(lookups.ui_world_icon.as_ref())
        {
            crate::ui::push_whole(r, lookups, sheet, rect, [1.0; 4]);
            return;
        }
    }
    if let Some(sheet) = lookups.ui_world_icon.as_ref() {
        crate::ui::push_whole(r, lookups, sheet, rect, [1.0; 4]);
    }
}

/// `UIWorkshopSelectWorldToPublish.Draw` (`:151-160` → `base.Draw`): the
/// shared chrome plus one `UIWorkshopPublishWorldListItem` per valid
/// world (`:107-139`'s DrawSelf — the name, the difficulty/size plates,
/// the Publish button).
pub(crate) fn draw_publish_worlds(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    state: &PublishWorldsState,
    screen: Vec2,
    mouse: Vec2,
    scroll_drag: bool,
) {
    let l = list_layout(screen, state.worlds.len(), 82.0);
    draw_chrome_panel(r, lookups, &l);
    let btn = kit::publish_button_size(r, lookups);
    let extra = size_plate_extra();
    // The inert title panel's rect: it swallows the overlap band's hover
    // (c1206).
    let title = crate::lang::text("UI.WorkshopSelectWorldToPublishMenuTitle");
    let title_w = match &lookups.death_font {
        Some(f) => font_width(f, &title, 1.0),
        None => r.text_width(&title, 1.0),
    };
    let title_rect = kit::workshop_title(l.root, title_w);
    let row_rect = [l.list[0], l.list[1] - state.scroll, l.list[2], l.list[3]];
    // The `UIList` scissor (`UIList.cs:54-60`, `UIElement.cs:222-237`). K9-3.
    r.push_clip(l.list);
    for (i, entry) in state.worlds.iter().enumerate() {
        let [icon_w, icon_h] = world_row_icon_size(entry);
        let row = publish_row(row_rect, i, icon_w, icon_h, btn, extra);
        if row.card[1] + row.card[3] <= l.list[1] || row.card[1] >= l.list[1] + l.list[3] {
            continue;
        }
        // The row hover comes from the UIList's own hit test (`UIElement.cs:
        // 330-357`): a card scrolled under the list's top edge is not
        // reachable, so the raw card rect must be intersected with the
        // viewport (`a11-wpub-01-3`).
        let hover = crate::ui::in_rect(mouse, row.card)
            && crate::ui::in_rect(mouse, l.list)
            && !crate::ui::in_rect(mouse, title_rect);
        // The world twin has no grey arm (`:61-71`) — every valid row
        // publishes.
        let (bg, border) = publish_row_colors(hover, true);
        panel::draw_panel(r, lookups, lookups.ui_panel_bg, row.card, color::tint(bg));
        panel::draw_panel(r, lookups, lookups.ui_panel_border, row.card, color::tint(border));
        // The 60x58 world icon (`GetIconElement`, `AWorldListItem.cs:171-185`):
        // the seed/evil/hardmode cycling sheet (or the Zenith glitch cell) of
        // this list's own per-activation icon state. A08-0052.
        draw_row_world_icon(r, lookups, &state.icon_state, i, entry, row.icon);
        // The name (`:115-116`): White (the rows are all valid — the Gray arm
        // is unreachable after PopulateEntries' RemoveAll), cropped at
        // 494 px (`GetWorldName(allowCropping: true)`, `WorldFileData.cs:
        // 119-132`) like the sibling world-select card (K5-15).
        let cropped = crate::ui::world_select::create_cropped_text(
            &entry.name,
            crate::ui::world_select::WORLD_NAME_CROP_WIDTH,
            |s| text::hud_text_width(r, lookups, s, 1.0),
        );
        text::border_string(r, lookups, row.name_pos[0], row.name_pos[1], [1.0; 4], &cropped);
        // The difficulty plate (`:119-125`): GetDifficulty's label+colour.
        kit::draw_info_plate(r, lookups, row.plate1);
        let (diff_text, diff_color) = crate::ui::world_select::difficulty_text_with_ftw(
            entry.difficulty,
            crate::ui::world_select::WorldIconFlags::from_entry(entry).ftw,
        );
        draw_plate_text(r, lookups, row.plate1, &diff_text, color::tint(diff_color), true);
        // The size plate (`:126-137`): "{0} World", White.
        kit::draw_info_plate(r, lookups, row.plate2);
        let size_text = crate::lang::text_args(
            "UI.WorldSizeFormat",
            &[crate::ui::world_select::size_name(entry.size_id)],
        );
        draw_plate_text(r, lookups, row.plate2, &size_text, [1.0; 4], false);
        kit::draw_publish_button(r, lookups, row.publish, hover && crate::ui::in_rect(mouse, row.publish));
    }
    r.pop_clip();
    draw_list_scrollbar(r, lookups, &l, state.worlds.len(), 82.0, state.scroll, mouse, scroll_drag);
    draw_chrome_title_back(
        r,
        lookups,
        &l,
        "UI.WorkshopSelectWorldToPublishMenuTitle",
        mouse,
    );
}

// --- The world-import screen (row 4) -----------------------------------------

/// `UIWorkshopWorldImport`'s own state — the `_worldList` rows
/// (`UpdateWorldsList`, `UIWorkshopWorldImport.cs:155-166`: the static
/// `WorkshopWorldList` sorted favourite/name/file), the list scroll and the
/// `_uiStateToGoBackTo` target (`:32`). Without Steam
/// `UpdateWorkshopWorldList` (`:142-153`) returns early, so the list is
/// always empty live — the rows are ported for the record.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ImportWorldsState {
    /// The subscribed worlds in `UpdateWorldsList` order (always empty in
    /// the port — no Steam).
    pub worlds: Vec<save_list::WorldEntry>,
    /// The list's `UIScrollbar.ViewPosition`.
    pub scroll: f32,
    /// `_uiStateToGoBackTo` (`:32`) — the hub.
    pub back: Option<Box<crate::app::flow::FrontScreen>>,
    /// A08-0052 — the rows' per-activation `UICyclingImage`/
    /// `UpdateGlitchAnimation` walkers (`UpdateWorldsList` builds new
    /// `UIWorkshopImportWorldListItem`s on every `OnActivate`, `:155-166`).
    pub icon_state: crate::ui::world_select::WorldIconState,
}

/// One import row's geometry — `UIWorkshopImportWorldListItem`
/// (`UIWorkshopImportWorldListItem.cs:30-71`, `DrawSelf` `:151-198`). The
/// card is 96 px, `SetPadding(6)`; the 60x58 world icon sits `Left 4` at
/// the inner TOP (no VAlign — the publish twin's 0.5 is absent); the play
/// `UIImageButton` `VAlign 1`, `Left 4`; the plates ride a 3-slice
/// horizontal `DrawPanel` (`:144-149`) at the sheet's own height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ImportRow {
    /// The 96 px card panel (`:68-70`).
    pub card: [f32; 4],
    /// The 60x58 world icon at `inner + (4, 0)` (`:37-38`).
    pub icon: [f32; 4],
    /// The play button — `VAlign 1`, `Left 4` (`:42-44`), sheet-sized
    /// (`UIImageButton.cs:31-32`).
    pub play: [f32; 4],
    /// The hover label's draw position — `Left 28`, `VAlign 1`, `Top -3`
    /// (`:50-54`) minus the small-UIText `2*scale` shift (`UIText.cs:138`).
    pub label_pos: [f32; 2],
    /// The workshop badge — `(card.right - w - 3, card.y + 2)` (`:168`).
    pub badge: [f32; 4],
    /// The divider — `(icon right, inner.Y + 21)`, stretched to the card's
    /// right edge (`:169`).
    pub divider: [f32; 4],
    /// The difficulty plate — 100 wide at the inner-panel sheet height
    /// (`:170-172`).
    pub plate1: [f32; 4],
    /// The size plate — 150 wide (+40 off-English, `:181-185`).
    pub plate2: [f32; 4],
    /// The created plate — the rest of the inner width (`:192-193`).
    pub plate3: [f32; 4],
}

/// Row `index`'s import geometry. `btn` is the ButtonPlay sheet size
/// (22x22), `badge` the Extra_243 size, `divider_h`/`plate_h` the sheet
/// heights (4 / 27 fallbacks).
pub(crate) fn import_row(
    row_rect: [f32; 4],
    index: usize,
    btn: [f32; 2],
    badge: [f32; 2],
    divider_h: f32,
    plate_h: f32,
    size_plate_extra: f32,
    icon_w: f32,
    icon_h: f32,
) -> ImportRow {
    let card = super::workshop_rows::row_card(row_rect, index, 96.0, 101.0);
    let inner = uistate::inner(card, [6.0; 4]);
    let icon = [inner[0] + 4.0, inner[1], icon_w, icon_h];
    let play = [inner[0] + 4.0, inner[1] + inner[3] - btn[1], btn[0], btn[1]];
    // The label element: VAlign 1 of its 16 px MinHeight, Top -3 (`:52-54`);
    // the small UIText draws 2 px above (`UIText.cs:138`).
    let label_pos = [inner[0] + 28.0, inner[1] + inner[3] - 16.0 - 3.0 - 2.0];
    let badge_rect = [
        card[0] + card[2] - badge[0] - 3.0,
        card[1] + 2.0,
        badge[0],
        badge[1],
    ];
    // The `DrawSelf` panel walk (`:172-199`) comes from the row model
    // (`ui/workshop_rows.rs`, a11-wrow-01-1); the plate heights are the
    // caller's measured sheet height (`draw_import_plate` uses it directly),
    // not the model's 0 stub.
    let icon_right = icon[0] + icon[2];
    let mut l = super::workshop_rows::WorkshopImportWorldRow::info_layout(
        icon_right,
        inner[1],
        inner,
        card,
        // `_worldSizeName != null` (`:184`): `SetWorldSize` fills it in all
        // four arms, Unknown included (`WorldFileData.cs:339-348`), so the
        // port's parsed entries always carry one.
        true,
        size_plate_extra == 0.0,
    );
    let divider = [
        l.divider_pos[0],
        l.divider_pos[1],
        l.divider_scale_x * 8.0,
        divider_h,
    ];
    l.difficulty[3] = plate_h;
    let plate1 = l.difficulty;
    let mut plate2 = l.world_size.expect("the model always carries the size panel");
    plate2[3] = plate_h;
    let mut plate3 = l.date;
    plate3[3] = plate_h;
    ImportRow { card, icon, play, label_pos, badge: badge_rect, divider, plate1, plate2, plate3 }
}

/// The import row's play-button rect for the click table / hit ids — the
/// headless ButtonPlay size (the sheet, or the 22x22 ctor fallback).
pub(crate) fn import_action_rect(lookups: &assets::Lookups, row_rect: [f32; 4], i: usize) -> [f32; 4] {
    import_action_rect_for_entry(lookups, row_rect, i, None)
}

/// Entry-aware [`import_action_rect`] (C0999).
pub(crate) fn import_action_rect_for_entry(
    lookups: &assets::Lookups,
    row_rect: [f32; 4],
    i: usize,
    entry: Option<&save_list::WorldEntry>,
) -> [f32; 4] {
    let btn = lookups.card_buttons[0]
        .map_or([22.0, 22.0], |s| [s.width as f32, s.height as f32]);
    let [w, h] = entry.map_or([60.0, 58.0], world_row_icon_size);
    import_row(row_rect, i, btn, [0.0, 0.0], 4.0, 27.0, size_plate_extra(), w, h).play
}

/// The import row's `_worldIcon` rect for the click table (60x58 at the
/// inner top, `UIWorkshopImportWorldListItem.cs:38-41`; c1205).
pub(crate) fn import_icon_rect(_lookups: &assets::Lookups, row_rect: [f32; 4], i: usize) -> [f32; 4] {
    import_icon_rect_for_entry(_lookups, row_rect, i, None)
}

/// Entry-aware [`import_icon_rect`] (C0999): the world icon's natural size.
pub(crate) fn import_icon_rect_for_entry(
    _lookups: &assets::Lookups,
    row_rect: [f32; 4],
    i: usize,
    entry: Option<&save_list::WorldEntry>,
) -> [f32; 4] {
    let [w, h] = entry.map_or([60.0, 58.0], world_row_icon_size);
    import_row(row_rect, i, [22.0, 22.0], [0.0, 0.0], 4.0, 27.0, size_plate_extra(), w, h).icon
}

/// `UIWorkshopImportWorldListItem.DrawPanel` (`:144-149`): the
/// InnerPanelBackground's 3-slice horizontal strip — the left/right 8 px
/// columns at the sheet's full height, the middle 8 px column stretched to
/// `width - 16` (NOT the publish rows' 10-slice `DrawSplicedPanel`).
fn draw_import_plate(r: &mut SpriteRenderer, lookups: &assets::Lookups, rect: [f32; 4]) {
    let Some(sheet) = lookups.ui_inner_panel else { return };
    let (aw, ah) = (lookups.atlas_size.0 as f32, lookups.atlas_size.1 as f32);
    let h = sheet.height as f32;
    let mut piece = |dx: f32, dw: f32, sx: f32| {
        if dw <= 0.0 {
            return;
        }
        let uv = [
            (sheet.x as f32 + sx) / aw,
            sheet.y as f32 / ah,
            (sheet.x as f32 + sx + 8.0) / aw,
            (sheet.y as f32 + h) / ah,
        ];
        r.push_ui_sprite([rect[0] + dx, rect[1]], [dw, h], uv, [1.0; 4]);
    };
    piece(0.0, 8.0, 0.0);
    piece(8.0, rect[2] - 16.0, 8.0);
    piece(rect[2] - 8.0, 8.0, 16.0);
}

/// The import plate's centred label — `vector + (plateW/2 - textW*scale/2, 3)`
/// (`UIWorkshopImportWorldListItem.cs:177/:189/:196`: the y offset is a flat
/// +3, not the publish plates' height-centred form). `clamp` is the
/// difficulty plate's `num3 = 100 - 6` shrink arm (`:174-182`); the size and
/// created plates draw at scale 1.
fn draw_import_plate_text(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    plate: [f32; 4],
    label: &str,
    tint: [f32; 4],
    clamp: bool,
) {
    let w = text::hud_text_width(r, lookups, label, 1.0);
    let scale = if clamp { plate_label_scale(w, plate[2]) } else { 1.0 };
    text::draw_border_string_faded(
        r,
        lookups,
        text::BorderFont::Ui,
        plate[0] + plate[2] * 0.5 - w * scale * 0.5,
        plate[1] + 3.0,
        scale,
        &text::BORDER_STRING_SHADOW,
        tint,
        label,
    );
}

/// `UIWorkshopImportWorldListItem`'s play button: `UIImageButton.DrawSelf`
/// (`UIImageButton.cs:48-56`) with the field-default `Color = Color.White`
/// (`:23`) multiplied by the hover-active / inactive pair 1 / 0.4
/// (`:13-15`). XNA's `Color * float` scales **all four** channels, so idle is
/// `(102,102,102,102)` = `[0.4, 0.4, 0.4, 0.4]` — RGB dimmed too, not just
/// alpha.
fn import_play_tint(hovered: bool) -> [f32; 4] {
    let v = if hovered { 1.0 } else { 0.4 };
    [v, v, v, v]
}

/// `UIWorkshopWorldImport.Draw` (`:168-177` → `base.Draw`): the shared
/// chrome plus one `UIWorkshopImportWorldListItem` per subscribed world
/// (always none without Steam — the rows are ported for the record).
pub(crate) fn draw_import_worlds(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    state: &ImportWorldsState,
    screen: Vec2,
    mouse: Vec2,
    scroll_drag: bool,
) {
    let l = list_layout(screen, state.worlds.len(), 96.0);
    draw_chrome_panel(r, lookups, &l);
    let btn = lookups.card_buttons[0]
        .map_or([22.0, 22.0], |s| [s.width as f32, s.height as f32]);
    let badge = lookups.workshop_icon
        .map_or([0.0, 0.0], |s| [s.width as f32, s.height as f32]);
    let divider_h = lookups.ui_divider.map_or(4.0, |s| s.height as f32);
    let plate_h = lookups.ui_inner_panel.map_or(27.0, |s| s.height as f32);
    let extra = size_plate_extra();
    // The inert title panel's rect: it swallows the overlap band's hover
    // (c1206).
    let title = crate::lang::text("UI.WorkshopImportWorld");
    let title_w = match &lookups.death_font {
        Some(f) => font_width(f, &title, 1.0),
        None => r.text_width(&title, 1.0),
    };
    let title_rect = kit::workshop_title(l.root, title_w);
    let row_rect = [l.list[0], l.list[1] - state.scroll, l.list[2], l.list[3]];
    // The `UIList` scissor (`UIList.cs:54-60`, `UIElement.cs:222-237`). K9-3.
    r.push_clip(l.list);
    for (i, entry) in state.worlds.iter().enumerate() {
        let [icon_w, icon_h] = world_row_icon_size(entry);
        let row = import_row(row_rect, i, btn, badge, divider_h, plate_h, extra, icon_w, icon_h);
        if row.card[1] + row.card[3] <= l.list[1] || row.card[1] >= l.list[1] + l.list[3] {
            continue;
        }
        // The row hover comes from the UIList's own hit test (`UIElement.cs:
        // 330-357`): a card scrolled under the list's top edge is not
        // reachable, so the raw card rect must be intersected with the
        // viewport (`a11-wpub-01-3`).
        let hover = crate::ui::in_rect(mouse, row.card)
            && crate::ui::in_rect(mouse, l.list)
            && !crate::ui::in_rect(mouse, title_rect);
        // The import twin has no grey arm either (`:74-84`).
        let (bg, border) = publish_row_colors(hover, true);
        panel::draw_panel(r, lookups, lookups.ui_panel_bg, row.card, color::tint(bg));
        panel::draw_panel(r, lookups, lookups.ui_panel_border, row.card, color::tint(border));
        // The 60x58 world icon at the inner top (no VAlign): the same
        // per-activation cycling/glitch icon as the publish list and the
        // world-select card. A08-0052.
        draw_row_world_icon(r, lookups, &state.icon_state, i, entry, row.icon);
        // The name (`:157-167`): `GetWorldName(allowCropping: true)` crops it
        // at 494 px (`WorldFileData.cs:126-130`) BEFORE the invalid prefix;
        // White, or Gray with `"(" + StatusID.Search.GetName(LoadStatus) + ") "`
        // using the entry's real `load_status` (0 Ok, 1 LaterVersion,
        // 2 UnknownError — `save_list::WorldEntry` records it; the
        // world-select card passes the same field). Unreachable live — the
        // import list stays empty without Steam.
        let cropped = crate::ui::world_select::create_cropped_text(
            &entry.name,
            crate::ui::world_select::WORLD_NAME_CROP_WIDTH,
            |s| text::hud_text_width(r, lookups, s, 1.0),
        );
        let (name, gray) = crate::ui::char_select::card_name_text(&cropped, entry.load_status);
        let tint = if gray {
            color::tint([128, 128, 128, 255])
        } else {
            [1.0; 4]
        };
        text::border_string(
            r,
            lookups,
            row.icon[0] + row.icon[2] + 6.0,
            row.icon[1] - 2.0,
            tint,
            &name,
        );
        // The workshop badge (`:168`), top-right of the card.
        if let Some(sheet) = lookups.workshop_icon {
            crate::ui::push_whole(r, lookups, &sheet, row.badge, [1.0; 4]);
        }
        // The divider (`:169`): stretched to the card's right edge.
        if let Some(sheet) = lookups.ui_divider {
            crate::ui::push_whole(r, lookups, &sheet, row.divider, [1.0; 4]);
        }
        // The play button (`UIImageButton.DrawSelf`, `UIImageButton.cs:48-56`):
        // `Color * (IsMouseHovering ? 1f : 0.4f)` with the default
        // `Color = Color.White` (`:23`) and the 1 / 0.4 pair (`:13-15`) — XNA
        // scales all four channels, so idle is `(102,102,102,102)`, not alpha
        // alone (the `cards::draw_card_button` twin).
        if let Some(sheet) = lookups.card_buttons[0] {
            let play_hover = hover && crate::ui::in_rect(mouse, row.play);
            crate::ui::push_whole(r, lookups, &sheet, row.play, import_play_tint(play_hover));
            // The hover label (`PlayMouseOver`, `UIWorkshopImportWorldListItem.cs:87-90`):
            // "Import" while the button is hovered, "" otherwise.
            if play_hover {
                let label = crate::lang::text("UI.Import");
                text::border_string(r, lookups, row.label_pos[0], row.label_pos[1], [1.0; 4], &label);
            }
        }
        // The three plates (`:170-197`): difficulty, size, created.
        draw_import_plate(r, lookups, row.plate1);
        let (diff_text, diff_color) = crate::ui::world_select::difficulty_text_with_ftw(
            entry.difficulty,
            crate::ui::world_select::WorldIconFlags::from_entry(entry).ftw,
        );
        draw_import_plate_text(r, lookups, row.plate1, &diff_text, color::tint(diff_color), true);
        draw_import_plate(r, lookups, row.plate2);
        let size_text = crate::lang::text_args(
            "UI.WorldSizeFormat",
            &[crate::ui::world_select::size_name(entry.size_id)],
        );
        draw_import_plate_text(r, lookups, row.plate2, &size_text, [1.0; 4], false);
        draw_import_plate(r, lookups, row.plate3);
        // `UIWorkshopImportWorldListItem.cs:200-204`: the v23 header's
        // `CreationTime` first, the filesystem stamp only as the pre-v23
        // fallback, and `ToShortDateString()` for every non-English culture
        // (a11-wpub-01-5) — the shared `created_text` recipe.
        let created = crate::ui::world_select::created_text(
            entry,
            crate::lang::active_culture() != tr_core::localization::GameCulture::English,
        );
        let created_text = crate::lang::text_args("UI.WorldCreatedFormat", &[created]);
        draw_import_plate_text(r, lookups, row.plate3, &created_text, [1.0; 4], false);
    }
    r.pop_clip();
    draw_list_scrollbar(r, lookups, &l, state.worlds.len(), 96.0, state.scroll, mouse, scroll_drag);
    draw_chrome_title_back(r, lookups, &l, "UI.WorkshopImportWorld", mouse);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resource_pack::{PackVersion, ResourcePack};

    fn pack(name: &str, file: &str) -> ResourcePack {
        ResourcePack {
            file_name: file.into(),
            full_path: file.into(),
            name: name.into(),
            description: String::new(),
            author: "Author".into(),
            version: PackVersion { major: 1, minor: 0 },
            is_enabled: false,
            sorting_order: 0,
            is_compressed: false,
        }
    }

    /// `OnInitialize` (`:42-47`): the root is 80% wide, 650 max, Top 220.
    #[test]
    fn the_root_follows_the_oninitialize_dimensions() {
        let l = list_layout(Vec2::new(1600.0, 900.0), 0, 82.0);
        // 0.8*1600 = 1280 -> 650 max; x = (1600-650)/2 = 475.
        assert_eq!(l.root, [475.0, 220.0, 650.0, 680.0]);
        assert_eq!(l.panel, [475.0, 220.0, 650.0, 570.0]);
        // The list fills the panel inner detached.
        assert_eq!(l.list, [487.0, 232.0, 626.0, 546.0]);
        assert!(!l.attached);
    }

    /// `Recalculate` (`:84-102`): the attach branch drops the list width
    /// 25 while the content exceeds the view (7 rows of 87 > 546).
    #[test]
    fn the_scrollbar_attach_branch_flips_the_list_width() {
        let short = list_layout(Vec2::new(1600.0, 900.0), 6, 82.0);
        assert!(!short.attached, "6*87 = 522 <= 546");
        assert_eq!(short.list[2], 626.0);
        let tall = list_layout(Vec2::new(1600.0, 900.0), 7, 82.0);
        assert!(tall.attached, "7*87 = 609 > 546");
        assert_eq!(tall.list[2], 601.0);
        // The import rows attach one row later (96/101).
        assert!(!list_layout(Vec2::new(1600.0, 900.0), 5, 96.0).attached);
        assert!(list_layout(Vec2::new(1600.0, 900.0), 6, 96.0).attached);
    }

    /// `UIList.cs:120-128`: one row drops the padding.
    #[test]
    fn content_heights_drop_the_padding_for_a_single_row() {
        assert_eq!(content_height(0, 82.0), 0.0);
        assert_eq!(content_height(1, 82.0), 82.0);
        assert_eq!(content_height(3, 82.0), 261.0);
        assert_eq!(content_height(1, 96.0), 96.0);
        assert_eq!(content_height(3, 96.0), 303.0);
    }

    /// The world rows' shrink-to-fit (`UIWorkshopPublishWorldListItem.cs:
    /// 121-129`): `num4 = plateW - 6f`, `num5 = x > num4 ? num4 / x : 1f`.
    /// The pack rows and the import size/created plates pass `clamp = false`.
    #[test]
    fn the_plate_label_scale_shrinks_only_past_the_six_px_margin() {
        // A label that fits keeps scale 1 (the pack rows' 210-wide plates ->
        // `num4 = 210 - 6 = 204`).
        assert_eq!(plate_label_scale(200.0, 210.0), 1.0, "200 <= 210 - 6");
        // `x > num4` is strict: at the boundary the scale is still 1.
        assert_eq!(plate_label_scale(204.0, 210.0), 1.0, "204 == 210 - 6");
        assert_eq!(plate_label_scale(250.0, 256.0), 1.0, "250 <= 256 - 6");
        let s = plate_label_scale(300.0, 256.0);
        assert!((s - 250.0 / 300.0).abs() < 1e-6);
        // The import difficulty plate is 100 wide -> num4 = 94.
        assert!((plate_label_scale(188.0, 100.0) - 94.0 / 188.0).abs() < 1e-6);
    }

    /// `PopulateEntries` (`:137-151`): the stable IsCompressed sort keeps
    /// the AllPacks order when nothing is compressed.
    #[test]
    fn populate_keeps_the_allpacks_order_without_zips() {
        let mut s = PublishPacksState::default();
        s.packs.packs = vec![pack("Beta", "b"), pack("Alpha", "a")];
        s.populate();
        assert_eq!(s.rows(), &[1, 0], "Alpha sorts first by name");
        s.packs.packs[1].is_compressed = true;
        s.populate();
        assert_eq!(s.rows(), &[0, 1], "the compressed pack sinks");
    }

    /// The row geometry (`:49-99`, `:193-207`): the 72x72 icon block at
    /// `Left 4, VAlign 0.5`, the plates split the remaining width.
    #[test]
    fn the_pack_row_geometry_follows_the_ctor() {
        let list = [100.0, 200.0, 626.0, 546.0];
        let row = publish_row(list, 1, 72.0, 72.0, [100.0, 40.0], 0.0);
        assert_eq!(row.card, [100.0, 287.0, 626.0, 82.0]); // 87 pitch
        // inner = (106, 293, 614, 70); the 72 px area clamps to 70, so y =
        // 293 + (70-70)/2 = 293; the inner icon is 66x64 at +3 (`:59-62`).
        assert_eq!(row.icon, [110.0, 293.0, 72.0, 70.0]);
        assert_eq!(row.pack_icon.unwrap(), [113.0, 296.0, 66.0, 64.0]);
        // C0998: the border keeps its natural 72x72 and overflows 2 px.
        assert_eq!(row.icon_border.unwrap(), [110.0, 293.0, 72.0, 72.0]);
        assert_eq!(row.publish, [620.0, 323.0, 100.0, 40.0]);
        assert_eq!(row.name_pos, [190.0, 296.0]);
        // num2 = (614 - 22 - 72 - 100)/2 = 210.
        assert_eq!(row.plate1, [190.0, 323.0, 210.0, 40.0]);
        assert_eq!(row.plate2, [405.0, 323.0, 210.0, 40.0]);
        // The world twin: 60x58 icon, +6 name gap, +40 size plate.
        let w = publish_row(list, 0, 60.0, 58.0, [100.0, 40.0], 40.0);
        // inner y = 206; icon y = 206 + (70-58)/2 = 212.
        assert_eq!(w.icon, [110.0, 212.0, 60.0, 58.0]);
        assert!(w.pack_icon.is_none() && w.icon_border.is_none());
        assert_eq!(w.name_pos, [176.0, 209.0]);
        // num2 = (614 - 22 - 60 - 100)/2 = 216.
        assert_eq!(w.plate2[2], 256.0);
    }

    /// A08-0394 — `_iconArea` is 72x72 but `UIElement.Recalculate` clamps
    /// it to the 70 px panel inner height (`MaxHeight = Fill`,
    /// `UIElement.cs:35,312-322`; `UIWorkshopPublishResourcePackListItem.cs:
    /// 49-66`), and its `(-6, 1)` inner `UIImage` is 66x64 at +3; the pack
    /// icon/border are not 1-2 px taller/higher than vanilla.
    #[test]
    fn a08_0394_pack_icon_area_clamps_to_the_inner_height() {
        let row = publish_row([100.0, 200.0, 626.0, 546.0], 0, 72.0, 72.0, [100.0, 40.0], 0.0);
        // inner = (106, 206, 614, 70): VAlign 0.5 of the clamped 70 px area.
        assert_eq!(row.icon, [110.0, 206.0, 72.0, 70.0]);
        assert_eq!(row.pack_icon.unwrap(), [113.0, 209.0, 66.0, 64.0]);
        // C0998: natural 72x72 border at the clamped area's origin.
        assert_eq!(row.icon_border.unwrap(), [110.0, 206.0, 72.0, 72.0]);
    }

    /// The grey pair (`:109-110`, `:120-121`) — unreachable live (no
    /// zips), pinned for the record.
    #[test]
    fn the_grey_row_colours_match_the_xna_maths() {
        let (bg, border) = publish_row_colors(false, true);
        assert_eq!(bg, [44, 57, 105, 178]);
        assert_eq!(border, [62, 81, 149, 178]);
        let (bg, border) = publish_row_colors(false, false);
        assert_eq!(bg, [49, 56, 80, 178]);
        assert_eq!(border, [88, 88, 88, 178]);
        let (bg, border) = publish_row_colors(true, false);
        assert_eq!(bg, [96, 107, 145, 255]);
        assert_eq!(border, [150, 150, 150, 255]);
    }

    /// The click table: Back, the button's single click, the body's
    /// double-click; a plain body press is dead.
    #[test]
    fn the_click_table_routes_back_button_and_double_click() {
        crate::lang::init(tr_core::localization::GameCulture::English);
        let lookups = assets::Lookups::default();
        let l = list_layout(Vec2::new(1600.0, 900.0), 2, 82.0);
        let action = |rr: [f32; 4], i: usize| pack_action_rect(&lookups, rr, i);
        let icon = |rr: [f32; 4], i: usize| pack_icon_rect(&lookups, rr, i);
        let title = "UI.WorkshopSelectResourcePackToPublishMenuTitle";
        let click = |m: Vec2, dbl: bool, import: bool| {
            click_at(&l, &lookups, title, 2, 82.0, 0.0, action, icon, m, dbl, import)
        };
        let centre = |r: [f32; 4]| Vec2::new(r[0] + r[2] * 0.5, r[1] + r[3] * 0.5);
        assert_eq!(click(centre(l.back), false, false), Click::Back);
        let btn = pack_action_rect(&lookups, l.list, 0);
        assert_eq!(click(centre(btn), false, false), Click::Publish(0));
        // The card body away from the button: dead single, live double.
        let body = Vec2::new(l.list[0] + 200.0, l.list[1] + 10.0);
        assert_eq!(click(body, false, false), Click::None);
        assert_eq!(click(body, true, false), Click::Publish(0));
        // The import flavour names the same hits Import.
        assert_eq!(click(body, true, true), Click::Import(0));
        // The icon area is its own double-click element (c1205): a double
        // click there publishes too, but its id differs from the body's.
        let icon_c = centre(pack_icon_rect(&lookups, l.list, 0));
        assert_eq!(click(icon_c, true, false), Click::Publish(0));
        assert_ne!(
            hit_element(&l, &lookups, title, 2, 82.0, 0.0, action, icon, icon_c),
            hit_element(&l, &lookups, title, 2, 82.0, 0.0, action, icon, body),
        );
        // The title panel's strip over the list top is dead (c1204/c1206).
        let band = Vec2::new(centre(l.root).x, l.list[1] + 1.0);
        assert_eq!(click(band, true, false), Click::None);
        // A scrolled row: the second row's body rides at +87.
        let body2 = Vec2::new(l.list[0] + 200.0, l.list[1] + 97.0);
        assert_eq!(click(body2, true, false), Click::Publish(1));
    }

    /// `PopulateEntries` (`UIWorkshopSelectWorldToPublish.cs:134-149`):
    /// favourites first, then name, then file name — no Journey key.
    #[test]
    fn the_publish_world_sort_is_favorite_name_file() {
        let w = |name: &str, fav: bool, file: &str| save_list::WorldEntry {
            name: name.into(),
            difficulty: 0,
            size_id: 1,
            is_favorite: fav,
            valid: true,
            has_been_played: false,
            path: Some(std::path::PathBuf::from(file)),
            ..save_list::WorldEntry::default()
        };
        let mut worlds = vec![
            w("Beta", false, "b.trwld"),
            w("Alpha", false, "a2.trwld"),
            w("Alpha", false, "a1.trwld"),
            w("Zeta", true, "z.trwld"),
        ];
        sort_publish_worlds(&mut worlds);
        let names: Vec<&str> = worlds.iter().map(|w| w.name.as_str()).collect();
        assert_eq!(names, ["Zeta", "Alpha", "Alpha", "Beta"]);
        assert_eq!(worlds[1].path.as_deref().unwrap().to_str().unwrap(), "a1.trwld");
    }

    /// The `Name`/`GetFileName()` keys use the case-folded
    /// `save_list::compare_names` (culture-sensitive `CompareTo`
    /// approximation), not ordinal bytes: `"apple"` sorts before `"Banana"`.
    #[test]
    fn the_publish_world_sort_folds_case_like_the_world_select_list() {
        let w = |name: &str, file: &str| save_list::WorldEntry {
            name: name.into(),
            path: Some(std::path::PathBuf::from(file)),
            valid: true,
            ..save_list::WorldEntry::default()
        };
        let mut worlds =
            vec![w("Banana", "b.trwld"), w("apple", "a.trwld"), w("apple", "B.trwld")];
        sort_publish_worlds(&mut worlds);
        let pairs: Vec<(&str, &str)> = worlds
            .iter()
            .map(|e| (e.name.as_str(), e.path.as_deref().unwrap().to_str().unwrap()))
            .collect();
        assert_eq!(
            pairs,
            [("apple", "a.trwld"), ("apple", "B.trwld"), ("Banana", "b.trwld")]
        );
    }

    /// Both world rows crop the name at 494 px (`GetWorldName(allowCropping:
    /// true)`) and the import row passes the entry's real `load_status` to
    /// `card_name_text` (AUDIT 4 c23465-c23472).
    #[test]
    fn world_rows_crop_the_name_and_the_import_row_uses_entry_load_status() {
        let src = include_str!("workshop_publish.rs");
        let worlds = &src[src.find("pub(crate) fn draw_publish_worlds(").unwrap()..];
        let worlds = &worlds[..worlds.find("// --- The world-import screen (row 4)").unwrap()];
        assert!(worlds.contains("create_cropped_text("));
        assert!(worlds.contains("WORLD_NAME_CROP_WIDTH"));
        let imports = &src[src.find("pub(crate) fn draw_import_worlds(").unwrap()..];
        let imports = &imports[..imports.find("#[cfg(test)]").unwrap()];
        assert!(imports.contains("create_cropped_text("));
        assert!(imports.contains("card_name_text(&cropped, entry.load_status)"));
        assert!(!imports.contains("else { 2 }"));
    }

    /// The import row geometry (`UIWorkshopImportWorldListItem.cs:30-71`,
    /// `:168-196`): the 96 px card at the 101 pitch, the icon at the inner
    /// top, the play button bottom-left, the 100/150/rest plates.
    #[test]
    fn the_import_row_geometry_follows_the_ctor() {
        let list = [100.0, 200.0, 626.0, 546.0];
        let row = import_row(list, 1, [22.0, 22.0], [22.0, 22.0], 4.0, 27.0, 40.0, 60.0, 58.0);
        assert_eq!(row.card, [100.0, 301.0, 626.0, 96.0]); // 101 pitch
        // inner = (106, 307, 614, 84); the icon rides the inner TOP.
        assert_eq!(row.icon, [110.0, 307.0, 60.0, 58.0]);
        // play: VAlign 1 of the inner, Left 4.
        assert_eq!(row.play, [110.0, 369.0, 22.0, 22.0]);
        // label: Left 28, VAlign 1 of 16, Top -3, minus the 2 px UIText shift.
        assert_eq!(row.label_pos, [134.0, 370.0]);
        // badge: card.right - 22 - 3, card.y + 2.
        assert_eq!(row.badge, [701.0, 303.0, 22.0, 22.0]);
        // divider: icon right, inner.Y + 21, to the card's right edge.
        assert_eq!(row.divider, [170.0, 328.0, 556.0, 4.0]);
        // plates: y = inner.Y + 29; 100 / 150+40 / the rest.
        assert_eq!(row.plate1, [176.0, 336.0, 100.0, 27.0]);
        assert_eq!(row.plate2, [281.0, 336.0, 190.0, 27.0]);
        // plate3: 281 + 190 + 5 = 476; inner right 720 - 476 = 244.
        assert_eq!(row.plate3, [476.0, 336.0, 244.0, 27.0]);
    }

    /// The import click table (`:39/:45/:46`): the play button's single
    /// click and the body's double-click import; the 96 px rows ride the
    /// 101 pitch.
    #[test]
    fn the_import_click_table_routes_the_play_button() {
        crate::lang::init(tr_core::localization::GameCulture::English);
        let lookups = assets::Lookups::default();
        let l = list_layout(Vec2::new(1600.0, 900.0), 2, 96.0);
        let action = |rr: [f32; 4], i: usize| import_action_rect(&lookups, rr, i);
        let icon = |rr: [f32; 4], i: usize| import_icon_rect(&lookups, rr, i);
        let title = "UI.WorkshopImportWorld";
        let click = |m: Vec2, dbl: bool| {
            click_at(&l, &lookups, title, 2, 96.0, 0.0, action, icon, m, dbl, true)
        };
        let centre = |r: [f32; 4]| Vec2::new(r[0] + r[2] * 0.5, r[1] + r[3] * 0.5);
        let play = import_action_rect(&lookups, l.list, 0);
        assert_eq!(click(centre(play), false), Click::Import(0));
        let body = Vec2::new(l.list[0] + 300.0, l.list[1] + 10.0);
        assert_eq!(click(body, false), Click::None);
        assert_eq!(click(body, true), Click::Import(0));
        assert_eq!(click(centre(import_icon_rect(&lookups, l.list, 0)), true), Click::Import(0));
        // The second row rides at +101.
        let body2 = Vec2::new(l.list[0] + 300.0, l.list[1] + 111.0);
        assert_eq!(click(body2, true), Click::Import(1));
    }

    /// C0998 — the pack row's `Achievement_Borders` frame keeps its natural
    /// 72x72 texture at the icon area origin even though the area clamps to
    /// 72x70 (`UIWorkshopPublishResourcePackListItem.cs:67-72`,
    /// `UIImage.cs:102`: `ScaleToFit` is false).
    #[test]
    fn a5_c0998_pack_border_keeps_natural_72x72() {
        let row = publish_row([100.0, 200.0, 626.0, 546.0], 0, 72.0, 72.0, [100.0, 40.0], 0.0);
        assert_eq!(row.icon, [110.0, 206.0, 72.0, 70.0], "area still clamps to 70");
        assert_eq!(row.icon_border.unwrap(), [110.0, 206.0, 72.0, 72.0]);
    }

    /// C0999 — world rows in the publish/import lists take their icon size
    /// from `GetIconElement`'s texture (`world_select::world_icon_size`):
    /// Zenith 62x60, Hallow 59x58, else 60x58; the name/divider/plate anchors
    /// follow the real icon width (`UIWorkshopPublishWorldListItem.cs:112-119`,
    /// `UIWorkshopImportWorldListItem.cs:156-172`, `AWorldListItem.cs:171-185`).
    #[test]
    fn a5_c0999_world_rows_use_natural_world_icon_size() {
        let list = [100.0, 200.0, 626.0, 546.0];
        let lookups = assets::Lookups::default();
        let zenith = save_list::WorldEntry { seeds: 128, ..Default::default() };
        let hallow = save_list::WorldEntry {
            hard_mode: true,
            crimson: false,
            seeds: 0,
            ..Default::default()
        };
        let plain = save_list::WorldEntry::default();
        assert_eq!(world_row_icon_size(&zenith), [62.0, 60.0]);
        assert_eq!(world_row_icon_size(&hallow), [59.0, 58.0]);
        assert_eq!(world_row_icon_size(&plain), [60.0, 58.0]);

        // Publish rows: VAlign 0.5 of the 70 px inner height.
        assert_eq!(
            world_icon_rect_for_entry(&lookups, list, 0, Some(&zenith)),
            [110.0, 211.0, 62.0, 60.0]
        );
        assert_eq!(
            world_icon_rect_for_entry(&lookups, list, 0, Some(&hallow)),
            [110.0, 212.0, 59.0, 58.0]
        );
        let zrow = publish_row(list, 0, 62.0, 60.0, [100.0, 40.0], 0.0);
        assert_eq!(zrow.name_pos, [178.0, 209.0], "62 + 6 name gap");
        let hrow = publish_row(list, 0, 59.0, 58.0, [100.0, 40.0], 0.0);
        assert_eq!(hrow.name_pos, [175.0, 209.0], "59 + 6 name gap");

        // Import rows: icon at inner top, name/divider at icon right + 6/0.
        let irow = import_row(list, 0, [22.0, 22.0], [22.0, 22.0], 4.0, 27.0, 0.0, 62.0, 60.0);
        assert_eq!(irow.icon, [110.0, 206.0, 62.0, 60.0]);
        assert_eq!(irow.divider[0], 172.0, "divider starts at the 62 px icon's right edge");
        assert_eq!(
            import_icon_rect_for_entry(&lookups, list, 0, Some(&zenith)),
            [110.0, 206.0, 62.0, 60.0]
        );
        let src = include_str!("workshop_publish.rs");
        let prod = src
            .split("#[cfg(test)]")
            .next()
            .expect("production section");
        assert!(
            prod.contains("row.icon[0] + row.icon[2] + 6.0"),
            "import name anchor uses the real icon width"
        );
        assert!(
            !prod.contains("publish_row(row_rect, i, 60.0, 58.0"),
            "draw path no longer hard-codes 60x58"
        );
    }

    /// `UIImageButton.cs:51` + `:13-15` + `:23`: the import row's `ButtonPlay`
    /// draws `Color.White * (IsMouseHovering ? 1f : 0.4f)`; XNA's scalar
    /// multiply dims RGB and alpha alike, so idle is `(102,102,102,102)` =
    /// `[0.4; 4]` (the `cards::draw_card_button` twin), not alpha only.
    #[test]
    fn import_play_tint_dims_all_four_channels_like_xna_colour_multiply() {
        assert_eq!(import_play_tint(true), [1.0, 1.0, 1.0, 1.0]);
        assert_eq!(import_play_tint(false), [0.4, 0.4, 0.4, 0.4]);
        assert!(import_play_tint(false).iter().all(|&c| (c - 0.4).abs() < 1e-7));
    }

    /// `UIElement.Draw` (`UIElement.cs:224-234`) paints a child's `DrawSelf`
    /// then its children in `Elements` order. The three Workshop list states
    /// append the `UIPanel` first and the title/Back siblings after it
    /// (`UIWorkshopSelectResourcePackToPublish.cs:48-52,64-80`;
    /// `UIWorkshopSelectWorldToPublish.cs:45-49,61-77`;
    /// `UIWorkshopWorldImport.cs:51-55,67-83`), so the list rows and the
    /// attached scrollbar must paint before the title/Back. Witness the call
    /// order in the three draw functions' source.
    #[test]
    fn the_chrome_title_and_back_paint_after_the_list_and_scrollbar() {
        fn slice<'a>(src: &'a str, from: &str, to: &str) -> &'a str {
            let start = src.find(from).unwrap_or_else(|| panic!("missing {from}"));
            let rest = &src[start..];
            let end = rest.find(to).unwrap_or_else(|| panic!("missing {to}"));
            &rest[..end]
        }
        fn pos(body: &str, name: &str, needle: &str) -> usize {
            body.find(needle)
                .unwrap_or_else(|| panic!("{name}: missing {needle:?}"))
        }
        let src = include_str!("workshop_publish.rs");
        let packs =
            slice(src, "pub(crate) fn draw_publish_packs(", "/// The container panel's 9-slice");
        let worlds = slice(
            src,
            "pub(crate) fn draw_publish_worlds(",
            "// --- The world-import screen (row 4)",
        );
        let imports = slice(src, "pub(crate) fn draw_import_worlds(", "#[cfg(test)]");
        for (name, body) in [
            ("draw_publish_packs", packs),
            ("draw_publish_worlds", worlds),
            ("draw_import_worlds", imports),
        ] {
            let panel = pos(body, name, "draw_chrome_panel(");
            let clip = pos(body, name, "r.push_clip(l.list)");
            let bar = pos(body, name, "draw_list_scrollbar(");
            let head = pos(body, name, "draw_chrome_title_back(");
            assert!(
                panel < clip && clip < bar && bar < head,
                "{name}: chrome order must be panel -> rows -> scrollbar -> title/Back \
                 (panel {panel}, rows {clip}, bar {bar}, head {head})"
            );
        }
    }

    /// A08-0052 — `UIWorkshopSelectWorldToPublish`/`UIWorkshopWorldImport`
    /// build fresh list items on `OnActivate` (`:125-149` / `:131-166`), so
    /// each row's `GetIconElement` (`AWorldListItem.cs:171-185`) restarts its
    /// `UICyclingImage` frame counter at 0 and runs its own
    /// `UpdateGlitchAnimation` for a Zenith world. Both lists carry their own
    /// `icon_state`, which `enter_front` resets and the frame tick advances.
    #[test]
    fn a08_0052_world_rows_use_the_per_activation_icon_state() {
        // Fresh state: the cycling clock starts at 0 (first icon).
        let mut state = PublishWorldsState::default();
        let seeds =
            tr_core::seeds::SeedFlags::ZENITH | tr_core::seeds::SeedFlags::FOR_THE_WORTHY;
        let entry = save_list::WorldEntry {
            seeds,
            ..save_list::WorldEntry::default()
        };
        state.worlds = vec![entry.clone()];
        state.icon_state.reset(&state.worlds);
        assert_eq!(state.icon_state.frames, 0);
        assert!(state.icon_state.glitch[0].is_some(), "a Zenith row gets a walker");
        let mut rng = tr_core::UnifiedRandom::new(7);
        state.icon_state.tick(&state.worlds, &mut rng);
        assert_eq!(state.icon_state.frames, 1, "one tick per MenuUI.Update");
        // 45 updates swap the cycling image (UICyclingImage.cs:20-28).
        for _ in 1..45 {
            state.icon_state.tick(&state.worlds, &mut rng);
        }
        assert_eq!(state.icon_state.cycle_time(), 45.0 / 60.0);
        // The import twin carries the same per-activation state.
        let mut import = ImportWorldsState::default();
        import.worlds = vec![entry];
        import.icon_state.reset(&import.worlds);
        assert_eq!(import.icon_state.frames, 0);
        import.icon_state.tick(&import.worlds, &mut rng);
        assert_eq!(import.icon_state.frames, 1);

        // Source witnesses: the two draw fns read the per-activation state
        // (never a global anim_time) and route both Zenith and cycling icons
        // through the shared GetIconElement model.
        let src = include_str!("workshop_publish.rs");
        let body = &src[..src.find("#[cfg(test)]").unwrap()];
        assert!(
            !body.contains("anim_time"),
            "the workshop row icons must not ride the global clock"
        );
        for name in ["draw_publish_worlds", "draw_import_worlds"] {
            let start = body.find(&format!("pub(crate) fn {name}(")).unwrap();
            let rest = &body[start..];
            let end = rest[1..].find("\npub(crate) fn ").map_or(rest.len(), |i| i + 1);
            let fbody = &rest[..end];
            assert!(
                fbody.contains("draw_row_world_icon(r, lookups, &state.icon_state, i, entry, row.icon)"),
                "{name}: the row icon reads state.icon_state"
            );
        }
        let helper = &body[body.find("fn draw_row_world_icon(").unwrap()..];
        let helper = &helper[..helper.find("\npub(crate) fn draw_publish_worlds(").unwrap()];
        assert!(helper.contains("icon_state.cycle_time()"));
        assert!(helper.contains("EVERYTHING_ANIMATED_SHEET"));
        assert!(helper.contains("glitch"));
    }

    /// A08-0052 wiring witnesses in the App: `enter_front` resets the icon
    /// state at the `OnActivate`/`PopulateEntries`/`UpdateWorldsList` point
    /// and `frame_shared_setup` ticks it once per UI update under the capture
    /// gate.
    #[test]
    fn a08_0052_app_resets_and_ticks_the_workshop_world_icon_state() {
        let app_mod = include_str!("../app/mod.rs");
        let enter = &app_mod[app_mod.find("FrontScreen::WorkshopPublishWorlds(ref mut state) => {").unwrap()..];
        let enter = &enter[..enter.find("FrontScreen::WorkshopHub(_) => {}").unwrap()];
        assert_eq!(
            enter.matches("state.icon_state.reset(&state.worlds);").count(),
            2,
            "both workshop world lists reset the per-activation walkers"
        );
        let frame = include_str!("../app/frame.rs");
        assert!(frame.contains("state.icon_state.tick(&state.worlds, rngs.global());"));
        assert!(frame.contains("FrontScreen::WorkshopPublishWorlds(state)"));
        assert!(frame.contains("FrontScreen::WorkshopImportWorlds(state)"));
    }
}
