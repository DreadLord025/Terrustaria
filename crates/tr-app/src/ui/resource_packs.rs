//! The resource-pack list card — W4-d83 (research/18b row 47):
//! `UIResourcePack` (`GameContent/UI/Elements/UIResourcePack.cs:10-134`),
//! the `UIPanel` subclass the resource-packs screen lists. The port carries
//! the static colour pairs, the fixed 102 px sizing, the `BuildChildren`
//! vertical layout walk and the icon/workshop-badge geometry; the panel
//! background/border draw rides `panel.rs` and the pack data
//! (`Terraria.IO.ResourcePack`) is the caller's.

use super::color;

/// `PANEL_PADDING` (`UIResourcePack.cs:12`) — `SetPadding(5f)` (`:51`).
pub const PANEL_PADDING: f32 = 5.0;
/// `ICON_SIZE` (`:14`) — the pack icon's 64×64 draw.
pub const ICON_SIZE: i32 = 64;
/// `ICON_BORDER_PADDING` (`:16`) — the icon's +4 inset inside the border.
pub const ICON_BORDER_PADDING: i32 = 4;
/// `HEIGHT_FLUFF` (`:18`) — the icon/border stack's +10 top offset (`:112-113`).
pub const HEIGHT_FLUFF: i32 = 10;
/// `HEIGHT` (`:20`) — Height = MinHeight = MaxHeight = 102 (`:46-48`).
pub const HEIGHT: f32 = 102.0;
/// `MIN_WIDTH` (`:22`) — MinWidth 102, Width 100% (`:49-50`).
pub const MIN_WIDTH: f32 = 102.0;

/// `DefaultBackgroundColor` (`:24`): `new Color(26, 40, 89) * 0.8f` —
/// XNA truncates every channel incl. alpha (255 * 0.8 = 204).
pub const DEFAULT_BACKGROUND: [u8; 4] = [20, 32, 71, 204];
/// `DefaultBorderColor` (`:26`): `new Color(13, 20, 44) * 0.8f`.
pub const DEFAULT_BORDER: [u8; 4] = [10, 16, 35, 204];
/// `HoverBackgroundColor` (`:28`): `new Color(46, 60, 119)` — opaque.
pub const HOVER_BACKGROUND: [u8; 4] = [46, 60, 119, 255];
/// `HoverBorderColor` (`:30`): `new Color(20, 30, 56)`.
pub const HOVER_BORDER: [u8; 4] = [20, 30, 56, 255];

/// `UIResourcePack` (`UIResourcePack.cs:10-134`), research/18b row 47
/// (W4-d83): the pack card's state — the hover colour swap and the sort
/// order. The pack itself (name/author/icon/branding) is the caller's data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResourcePackCard {
    /// `Order` (`:36`) — the manual sort key; `CompareTo` (`:116-119`)
    /// compares it ascending.
    pub order: i32,
    /// `BackgroundColor` — starts [`DEFAULT_BACKGROUND`] (`:44`), swaps on
    /// hover (`:121-126`), restores on out (`:128-133`).
    pub background_color: [u8; 4],
    /// `BorderColor` — the same swap (`:45`, `:125`, `:132`).
    pub border_color: [u8; 4],
}

impl ResourcePackCard {
    /// The ctor's state half (`:40-55`): default colours, 102 px fixed
    /// height, 102 px min width, padding 5, `OverflowHidden = true` (`:53`).
    pub fn new(order: i32) -> Self {
        Self {
            order,
            background_color: DEFAULT_BACKGROUND,
            border_color: DEFAULT_BORDER,
        }
    }

    /// `MouseOver` (`:121-126`): base first, then the hover pair.
    pub fn mouse_over(&mut self) {
        self.background_color = HOVER_BACKGROUND;
        self.border_color = HOVER_BORDER;
    }

    /// `MouseOut` (`:128-133`): back to the default pair.
    pub fn mouse_out(&mut self) {
        self.background_color = DEFAULT_BACKGROUND;
        self.border_color = DEFAULT_BORDER;
    }

    /// `DrawIcon` (`:109-114`): from the **inner** dimensions (padding 5
    /// already subtracted), the icon at `(X+4, Y+4+10)` 64×64 and the
    /// `Achievement_Borders` sheet at `(X, Y+10)` 72×72 — both int-truncated
    /// positions, both `Color.White`. Returns `(icon_rect, border_rect)`.
    pub fn icon_rects(inner: [f32; 4]) -> ([i32; 4], [i32; 4]) {
        (
            [
                inner[0] as i32 + ICON_BORDER_PADDING,
                inner[1] as i32 + ICON_BORDER_PADDING + HEIGHT_FLUFF,
                ICON_SIZE,
                ICON_SIZE,
            ],
            [inner[0] as i32, inner[1] as i32 + HEIGHT_FLUFF, 72, 72],
        )
    }

    /// The Steam Workshop badge (`:102-106`): `Extra[243]` at
    /// `(X + Width - badgeW - 3, Y + 2)` from the **outer** dimensions,
    /// `Color.White`, only for `BrandingType.SteamWorkshop`.
    pub fn workshop_badge_pos(rect: [f32; 4], badge_size: [f32; 2]) -> [f32; 2] {
        [rect[0] + rect[2] - badge_size[0] - 3.0, rect[1] + 2.0]
    }
}

/// The `BuildChildren` vertical walk (`:57-96`): the name at (77, 4), the
/// 0.7-scale author line below it (+6 gap), the `Divider` image below that
/// (+10 gap, at Left 72, Width 100% - 80, ScaleToFit), then the content
/// panel filling `92 - top` px. `name_h`/`author_h`/`divider_h` are the
/// measured `GetOuterDimensions().Height`s (the `UIText` metrics are row 53's).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PackChildLayout {
    /// The name `UIText` position (`:59-65`).
    pub name_pos: [f32; 2],
    /// The author `UIText` position (`:67-72`), scale 0.7 (`:68`).
    pub author_pos: [f32; 2],
    /// The divider `UIImage` rect (`:74-86`): Left 72, Width = W - 80.
    pub divider_rect: [f32; 4],
    /// The content panel rect (`:87-95`): Left 77, Height = 92 - top,
    /// Width = W - 77.
    pub content_rect: [f32; 4],
}

/// The layout walk for a card of INNER width `inner_w` (the height is
/// pinned 102; the panel's `SetPadding(5)` (`UIResourcePack.cs:51`) is
/// already subtracted). Positions are relative to the panel's inner origin,
/// like the C#'s `Left`/`Top` styles, and the C#'s percentage `Width`s
/// resolve against `_innerDimensions` — passing the outer card width would
/// over-size the divider and content by `2 * PANEL_PADDING` px.
pub fn pack_child_layout(
    inner_w: f32,
    name_h: f32,
    author_h: f32,
    divider_h: f32,
) -> PackChildLayout {
    let left = 77.0; // `:59`
    let mut top = 4.0; // `:60`
    let name_pos = [left, top];
    top += name_h + 6.0; // `:67`
    let author_pos = [left, top];
    top += author_h + 10.0; // `:74`
    let divider_rect = [72.0, top, inner_w - 80.0, divider_h]; // `:78-82` (-80f, 100%)
    top += divider_h + 5.0; // `:86`
    PackChildLayout {
        name_pos,
        author_pos,
        divider_rect,
        content_rect: [left, top, inner_w - left, 92.0 - top], // `:89-92`
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The static colours (`UIResourcePack.cs:24-30`): the defaults are
    /// the `* 0.8f` truncation (alpha included: 255*0.8 = 204), the hover
    /// pair opaque; the swap round-trips.
    #[test]
    fn the_colour_pairs_match_the_static_ctor() {
        assert_eq!(DEFAULT_BACKGROUND, color::mul([26, 40, 89, 255], 0.8));
        assert_eq!(DEFAULT_BORDER, color::mul([13, 20, 44, 255], 0.8));
        let mut card = ResourcePackCard::new(3);
        assert_eq!(card.order, 3);
        assert_eq!(card.background_color, DEFAULT_BACKGROUND);
        card.mouse_over();
        assert_eq!(card.background_color, [46, 60, 119, 255]);
        assert_eq!(card.border_color, [20, 30, 56, 255]);
        card.mouse_out();
        assert_eq!(card.background_color, DEFAULT_BACKGROUND);
        assert_eq!(card.border_color, DEFAULT_BORDER);
    }

    /// The icon stack (`:109-114`): from the inner rect (10.9, 20.8) the
    /// icon lands at (14, 34) 64×64 and the border at (10, 30) 72×72 —
    /// int truncation before the offsets; the badge rides the outer rect's
    /// right edge minus 3 (`:105`).
    #[test]
    fn the_icon_stack_and_badge_ride_the_csharp_offsets() {
        let (icon, border) = ResourcePackCard::icon_rects([10.9, 20.8, 400.0, 92.0]);
        assert_eq!(icon, [14, 34, 64, 64]);
        assert_eq!(border, [10, 30, 72, 72]);
        assert_eq!(
            ResourcePackCard::workshop_badge_pos([10.0, 20.0, 400.0, 102.0], [22.0, 22.0]),
            [385.0, 22.0]
        );
    }

    /// The child walk (`:57-96`): with a 16 px name, 11.2 px author (0.7
    /// scale) and a 2 px divider the tops walk 4 → 26 → 47.2 → 54.2; the
    /// content panel fills 92 - 54.2 = 37.8 px at width W - 77. The width
    /// argument is the card's INNER width (`UIResourcePack.cs:51`
    /// `SetPadding(5)`), so a 500 px card passes 490.
    #[test]
    fn the_child_layout_walks_the_top_accumulator() {
        let l = pack_child_layout(490.0, 16.0, 11.2, 2.0);
        assert_eq!(l.name_pos, [77.0, 4.0]);
        assert_eq!(l.author_pos, [77.0, 26.0]);
        assert_eq!(l.divider_rect, [72.0, 47.2, 410.0, 2.0]);
        assert_eq!(l.content_rect[0], 77.0);
        assert_eq!(l.content_rect[1], 54.2);
        assert_eq!(l.content_rect[2], 413.0);
        assert_eq!(l.content_rect[3], 92.0 - 54.2);
        assert_eq!((HEIGHT, MIN_WIDTH, PANEL_PADDING), (102.0, 102.0, 5.0));
    }
}
// `UIResourcePackSelectionMenu` (`GameContent/UI/States/
// UIResourcePackSelectionMenu.cs:17-595`) — the two-list resource-pack
// screen: available packs on the left, enabled packs (with the priority
// arrows) on the right, Back + Open Folder below. W4-d84 row 5;
// `FrontScreen::ResourcePackSelection`.
//
// The pack store rides the payload (`_packsList`, `:25`) — the C# mutates
// the shared `ResourcePack` objects in place; the port's rows carry store
// indices into it. `PopulatePackList` (`:60-121`) re-derives the two views
// after every toggle/offset, exactly as the C# rebuilds the element lists.
//
// Deviations (docs/ANALYSIS.md "The Workshop/ResourcePack screens"):
// - `ApplyListChanges` (`:275-278`) feeds `AssetSourceController.
//   UseResourcePacks` — the port has no content-source pipeline, so the
//   Back tail stores the enabled-only list in `Settings.resource_packs`
//   (`Main.SaveSettings`, `:484`) and saves; the asset reload is the
//   documented no-op.
// - `Main.instance.ResetAllContentBasedRenderTargets()` (`:163/:206`) has
//   no port seam (no content render targets) — dropped with the same note.
// - The hover `MouseText` (`DisplayMouseTextIfHovered`, `:532-539`) rides
//   the port's `front_hint` notice channel (the world-select rejection's
//   convention), not a cursor-following tooltip.
// - The gamepad snap points (`:547-594`) are out of scope (§J.3).

use glam::Vec2;
use tr_render::SpriteRenderer;

use crate::assets;
use crate::chat::{ChatSnippetKind, ChatSpan};
use crate::resource_pack::{ResourcePack, ResourcePackList};
use crate::ui::text::{self, font_width};
use crate::ui::uistate::{self, Style};
// `color` is already imported at the top of this spliced module (`use
// super::color`); keep this second header's other imports and drop only the
// duplicate binding (E0252 union fix).
use crate::ui::{panel, workshop_kit as kit};

/// The screen's own state — `_packsList` (`:25`), the two `UIList` scroll
/// offsets (`_availablePacksList`/`_enabledPacksList`, `:21-23`) and the
/// `_uiStateToGoBackTo` target (`:31`). `None` back = the menuMode 11 entry
/// (`Main.OpenResourcePacksMenu(null)`, `Main.cs:48955`); `Some` = the hub
/// (`Click_OpenResourcePacksMenu`, `UIWorkshopHub.cs:128-132`).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct PackSelectionState {
    /// `_packsList` — the flat store the views index into.
    pub packs: ResourcePackList,
    /// The available list's `UIScrollbar.ViewPosition`.
    pub available_scroll: f32,
    /// The enabled list's `UIScrollbar.ViewPosition`.
    pub enabled_scroll: f32,
    /// `_uiStateToGoBackTo` (`:31`) — `None` is the null target (Back runs
    /// `menuMode = 0`, `:490`); `Some` parks the exact screen (the hub).
    pub back: Option<Box<crate::app::flow::FrontScreen>>,
    /// The Back panel's `FadedMouseOut` latch (`:501-505`): false keeps the
    /// ctor 0.7 until the pointer first enters, then the panel settles at
    /// the C#-persistent 0.8.
    pub back_faded: bool,
    /// The Open Folder panel's `FadedMouseOut` latch (`:501-505`).
    pub open_folder_faded: bool,
    /// Set on the parked copy `UIResourcePackInfoMenu.GoBackClick`
    /// (`:170-173`, `Main.MenuUI.SetState(this._resourceMenu)`) hands back.
    /// The C# restores the SAME live `UIResourcePackSelectionMenu` instance,
    /// which has **no `OnActivate` override**, so entering it must not re-run
    /// the ctor's `CreateResourcePackList`/`PopulatePackList` nor reset the two
    /// `UIScrollbar` view positions. `enter_front` reads this flag to keep the
    /// still-edited store and scrolls (L2-4); a fresh open leaves it false.
    pub restored: bool,
    /// c23047 — the `GroupOptionButton.DrawSelf` hover latch (`_soundedHover`,
    /// `GroupOptionButton.cs:212-223`): the `Click` naming the button the
    /// pointer was on at the last draw. The draw plays 12 on the first hovered
    /// frame after it changes (toggle / order arrows); the `OnMouseOver` 12
    /// handlers (`UIResourcePackSelectionMenu.cs:144-147/196-199/258-261`) and
    /// `FadedMouseOver` (`:494-499`) are the generic `front_hover_tick` cue.
    pub group_hover_sounded: Option<Click>,
}

impl PackSelectionState {
    /// The ctor (`:51-58`): `BuildPage` then `_packsList = current` +
    /// `PopulatePackList` — the port's `new` takes the discovered list
    /// (`AssetInitializer.CreateResourcePackList`, `Main.cs:52374`) and
    /// runs the priority cleanup the populate does (`:64`).
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// `PopulatePackList` (`:60-121`): the cleanup (`:64`) then the two
    /// sorted views. The port re-derives the views on demand (the C#
    /// rebuilds the element lists; the indices are the same order).
    pub(crate) fn populate(&mut self) {
        self.packs.clean_up_priority();
    }

    /// The available (disabled) view — `DisabledPacks` (`:66`), store indices.
    pub(crate) fn available(&self) -> Vec<usize> {
        self.packs.disabled_packs()
    }

    /// The enabled view — `EnabledPacks` (`:65`), store indices.
    pub(crate) fn enabled(&self) -> Vec<usize> {
        self.packs.enabled_packs()
    }
}

/// Every static rect of the screen (`BuildPage`, `:290-424`). The two lists
/// keep their own scroll offsets; `available_w`/`enabled_w` carry the
/// `(-25, 1)` widths (the scrollbars are always children here — the C#
/// appends them unconditionally, `:382-389`/`:416-422`, no `Recalculate`
/// detach branch on this screen).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Layout {
    /// The 80%-wide, 800-max/600-min root (`:293-299`).
    pub root: [f32; 4],
    /// The container panel, `Height (-110, 1)`, `PaddingLeft/Right 0`
    /// (`:301-309`).
    pub panel: [f32; 4],
    /// The left column element — `Width (-20, 0.5)`, `Left 10` (`:321-327`).
    pub left_col: [f32; 4],
    /// The right column element — `Width (-20, 0.5)`, `Left -10`,
    /// `HAlign 1` (`:329-336`).
    pub right_col: [f32; 4],
    /// `_availablePacksList` — `Width (-25, 1)`, `HAlign 1` of the left
    /// column (`:338-346`).
    pub available_list: [f32; 4],
    /// `_enabledPacksList` — `Width (-25, 1)`, `HAlign 0` of the right
    /// column (`:347-356`).
    pub enabled_list: [f32; 4],
    /// The available list's scrollbar — `HAlign 0` of the left column
    /// (`:382-389`).
    pub available_bar: [f32; 4],
    /// The enabled list's scrollbar — `HAlign 1` of the right column
    /// (`:416-422`).
    pub enabled_bar: [f32; 4],
    /// The two column titles (`:357-372`): the `UIText` element boxes —
    /// `Top 10`, `Width (-25, 0.5)`, `Left 25` / `-25` with `HAlign 0`/`1`.
    /// The text itself is centred in its box (`UIText.cs:84/93/154`):
    /// `[P+25, 0.5W-25]` and `[P+0.5W, 0.5W-25]`. K9-2.
    pub available_title: [f32; 4],
    pub enabled_title: [f32; 4],
    /// The `UI.ResourcePacks` header panel (`:373-381`): 1.0 large,
    /// `Top -44`, `SetPadding(13)`, bg `TITLE_BG`.
    pub header: [f32; 4],
    /// The vertical separator (`:390-397`): `HAlign 0.5`, `VAlign 1`,
    /// `Height (-12, 1)`, 1 px wide (`UIVerticalSeparator.cs:20`).
    pub separator: [f32; 4],
    /// The Back panel (`:440-452`): `Width (-8, 0.5)`, `Height 50`,
    /// `VAlign 1`, `HAlign 0`, `Top -45`.
    pub back: [f32; 4],
    /// The Open Folder panel (`:453-465`): the Back twin, `HAlign 1`.
    pub open_folder: [f32; 4],
}

/// `AddBackAndFolderButtons`' label scale
/// (`UIResourcePackSelectionMenu.cs:440, 453`:
/// `new UITextPanel<LocalizedText>(text, 0.7f, large: true)`).
const FAT_BUTTON_SCALE: f32 = 0.7;

/// `UITextPanel.SetText`'s minimums (`UITextPanel.cs:132-134`) for a fat
/// button label of unscaled Death width `label_w`: `MinWidth = _textSize.X +
/// PaddingLeft + PaddingRight` = `0.7 * label_w + 12 + 12`, `MinHeight =
/// 32 * 0.7 + 12 + 12` = 46.4 — the `UIPanel` ctor's `SetPadding(12)` and
/// `SetText`'s large `_textSize.Y = 32 * scale`. Returns `(min_w, min_h)`.
pub(crate) fn fat_button_min(label_w: f32) -> (f32, f32) {
    const PADDING: f32 = 12.0;
    (
        label_w * FAT_BUTTON_SCALE + 2.0 * PADDING,
        32.0 * FAT_BUTTON_SCALE + 2.0 * PADDING,
    )
}

/// The screen's layout (`BuildPage`, `:290-424`). `header_w` is the measured
/// `UI.ResourcePacks` Death-font width. Without label measurements the fat
/// buttons carry `SetText`'s bare padding minimums, which never bind (the
/// root's 600 px floor keeps `0.5 * 600 - 8 = 292` above any label).
pub(crate) fn layout(screen: Vec2, header_w: f32) -> Layout {
    layout_with_button_labels(screen, header_w, 0.0, 0.0)
}

/// [`layout`] with the measured unscaled Death widths of the Back / Open
/// Folder labels, feeding `UITextPanel.SetText`'s `MinWidth`/`MinHeight`
/// (`UITextPanel.cs:132-134`) into each fat button's resolve: the C# panels
/// are constructed with the label (`UIResourcePackSelectionMenu.cs:440,
/// 453`), so `Recalculate` clamps their `(-8, 0.5)` box to those minimums.
fn layout_with_button_labels(
    screen: Vec2,
    header_w: f32,
    back_label_w: f32,
    open_folder_label_w: f32,
) -> Layout {
    // `:293-299` — Width (0, 0.8), MaxWidth 800, MinWidth 600, Top 240,
    // Height (-240, 1), HAlign 0.5.
    let root = uistate::resolve(
        [0.0, 0.0, screen.x, screen.y],
        Style::px(0.0),
        Style::px(240.0),
        Style::new(0.0, 0.8),
        Style::new(-240.0, 1.0),
        0.5,
        0.0,
        600.0,
        0.0,
        800.0,
        [0.0; 4],
    );
    // `:301-309` — Width Fill, Height (-110, 1), PaddingLeft/Right 0 (the
    // top/bottom keep UIPanel's 12).
    let panel = uistate::resolve(
        root,
        Style::px(0.0),
        Style::px(0.0),
        Style::new(0.0, 1.0),
        Style::new(-110.0, 1.0),
        0.0,
        0.0,
        0.0,
        0.0,
        root[2],
        [0.0; 4],
    );
    let panel_inner = uistate::inner(panel, [0.0, 12.0, 0.0, 12.0]);
    // `:313-320` — the bottom block: Height (-(30+4+5), 1) = -39, VAlign 1,
    // padding 0.
    let block = uistate::resolve(
        panel_inner,
        Style::px(0.0),
        Style::px(0.0),
        Style::new(0.0, 1.0),
        Style::new(-39.0, 1.0),
        0.0,
        1.0,
        0.0,
        0.0,
        panel_inner[2],
        [0.0; 4],
    );
    // `:321-327` — the left column: Width (-20, 0.5), Height (0, 1), Left 10.
    let left_col = uistate::resolve(
        block,
        Style::px(10.0),
        Style::px(0.0),
        Style::new(-20.0, 0.5),
        Style::new(0.0, 1.0),
        0.0,
        0.0,
        0.0,
        0.0,
        block[2],
        [0.0; 4],
    );
    // `:329-336` — the right column: Width (-20, 0.5), Left -10, HAlign 1.
    let right_col = uistate::resolve(
        block,
        Style::px(-10.0),
        Style::px(0.0),
        Style::new(-20.0, 0.5),
        Style::new(0.0, 1.0),
        1.0,
        0.0,
        0.0,
        0.0,
        block[2],
        [0.0; 4],
    );
    // `:338-346` — the available list: Width (-25, 1), Height (0, 1),
    // HAlign 1 of the left column.
    let available_list = uistate::resolve(
        left_col,
        Style::px(0.0),
        Style::px(0.0),
        Style::new(-25.0, 1.0),
        Style::new(0.0, 1.0),
        1.0,
        0.0,
        0.0,
        0.0,
        left_col[2],
        [0.0; 4],
    );
    // `:347-356` — the enabled list: Width (-25, 1), HAlign 0, Left 0.
    let enabled_list = uistate::resolve(
        right_col,
        Style::px(0.0),
        Style::px(0.0),
        Style::new(-25.0, 1.0),
        Style::new(0.0, 1.0),
        0.0,
        0.0,
        0.0,
        0.0,
        right_col[2],
        [0.0; 4],
    );
    // `:382-389` — the available scrollbar: Height (0, 1), HAlign 0, Left 0.
    let available_bar = uistate::resolve(
        left_col,
        Style::px(0.0),
        Style::px(0.0),
        Style::px(20.0),
        Style::new(0.0, 1.0),
        0.0,
        0.0,
        0.0,
        0.0,
        20.0,
        [0.0; 4],
    );
    // `:416-422` — the enabled scrollbar: Height (0, 1), HAlign 1.
    let enabled_bar = uistate::resolve(
        right_col,
        Style::px(0.0),
        Style::px(0.0),
        Style::px(20.0),
        Style::new(0.0, 1.0),
        1.0,
        0.0,
        0.0,
        0.0,
        20.0,
        [0.0; 4],
    );
    // `:357-372` — the titles: Top 10, Width (-25, 0.5), Left 25 / -25
    // (HAlign 0 / 1). The element box's left edge is the aligned position
    // (`UIElement.cs:319`), so HAlign 1 + Left -25 lands the enabled box at
    // the panel centre, not at the right edge. The text is then centred in
    // that box (`UIText.cs:84/93/154`). K9-2.
    let title_w = panel_inner[2] * 0.5 - 25.0;
    let available_title = [panel_inner[0] + 25.0, panel_inner[1] + 10.0, title_w, 16.0];
    let enabled_title = [panel_inner[0] + panel_inner[2] * 0.5, panel_inner[1] + 10.0, title_w, 16.0];
    // `:373-381` — the header: 1.0 large, HAlign 0.5, Top -44, padding 13.
    let header = uistate::resolve(
        root,
        Style::px(0.0),
        Style::px(-44.0),
        Style::px(0.0),
        Style::px(0.0),
        0.5,
        0.0,
        header_w + 26.0,
        32.0 + 26.0,
        root[2],
        [0.0; 4],
    );
    // `:390-397` — the vertical separator: HAlign 0.5, VAlign 1,
    // Height (-12, 1), 1 px wide (OnePixel).
    let separator = uistate::resolve(
        panel_inner,
        Style::px(0.0),
        Style::px(0.0),
        Style::px(1.0),
        Style::new(-12.0, 1.0),
        0.5,
        1.0,
        0.0,
        0.0,
        1.0,
        [0.0; 4],
    );
    // `:440-452` — Back: Width (-8, 0.5), Height 50, VAlign 1, HAlign 0,
    // Top -45 (of the ROOT); `MinWidth`/`MinHeight` from `SetText`.
    let (back_min_w, back_min_h) = fat_button_min(back_label_w);
    let back = uistate::resolve(
        root,
        Style::px(0.0),
        Style::px(-45.0),
        Style::new(-8.0, 0.5),
        Style::px(50.0),
        0.0,
        1.0,
        back_min_w,
        back_min_h,
        root[2],
        [0.0; 4],
    );
    // `:453-465` — Open Folder: the Back twin, HAlign 1.
    let (open_folder_min_w, open_folder_min_h) = fat_button_min(open_folder_label_w);
    let open_folder = uistate::resolve(
        root,
        Style::px(0.0),
        Style::px(-45.0),
        Style::new(-8.0, 0.5),
        Style::px(50.0),
        1.0,
        1.0,
        open_folder_min_w,
        open_folder_min_h,
        root[2],
        [0.0; 4],
    );
    Layout {
        root,
        panel,
        left_col,
        right_col,
        available_list,
        enabled_list,
        available_bar,
        enabled_bar,
        available_title,
        enabled_title,
        header,
        separator,
        back,
        open_folder,
    }
}

/// One row's button rects inside a `UIResourcePack` card's `ContentPanel`.
/// The available row carries the toggle (right half) + info (left half);
/// the enabled row splits into quarters: toggle, info, order-up, order-down
/// (`PopulatePackList`, `:68-119`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RowButtons {
    /// The enable/disable toggle (`CreatePackToggleButton`, `:177-209`).
    pub toggle: [f32; 4],
    /// The info button (`CreatePackInfoButton`, `:244-264`).
    pub info: [f32; 4],
    /// The order-up arrow (enabled rows only, `CreateOffsetButton(-1)`,
    /// `:106-110`): `Left 2/3`, `Width 1/6`.
    pub order_up: Option<[f32; 4]>,
    /// The order-down arrow (`CreateOffsetButton(1)`, `:111-115`):
    /// `Left 0.8333334`, `Width 1/6`.
    pub order_down: Option<[f32; 4]>,
}

/// The button rects inside a `ContentPanel` rect — the C# `StyleDimension`
/// percents (`PopulatePackList`, `:94-115`). The one copy the click table
/// (via [`row_buttons`]) and the draw share.
pub(crate) fn content_buttons(c: [f32; 4], enabled_row: bool) -> RowButtons {
    if enabled_row {
        // `:94-115` — toggle Left 0 Width 0.5; info Left 0.5 Width 1/6;
        // up Left 2/3 Width 1/6; down Left 0.8333334 Width 1/6.
        RowButtons {
            toggle: [c[0], c[1], c[2] * 0.5, c[3]],
            info: [c[0] + c[2] * 0.5, c[1], c[2] / 6.0, c[3]],
            order_up: Some([c[0] + c[2] * (2.0 / 3.0), c[1], c[2] / 6.0, c[3]]),
            order_down: Some([c[0] + c[2] * 0.8333334, c[1], c[2] / 6.0, c[3]]),
        }
    } else {
        // `:74-81` — the toggle keeps the ctor's Left 0.5 Width 0.5
        // (`:181-182`); the info keeps Width 0.5 (`:247`), Left unset (0).
        RowButtons {
            toggle: [c[0] + c[2] * 0.5, c[1], c[2] * 0.5, c[3]],
            info: [c[0], c[1], c[2] * 0.5, c[3]],
            order_up: None,
            order_down: None,
        }
    }
}

/// The button rects of row `index` in `list_rect` (the scrolled list). The
/// card geometry rides `kit::pack_card`; the content panel's fractions are
/// [`content_buttons`].
pub(crate) fn row_buttons(
    list_rect: [f32; 4],
    index: usize,
    enabled_row: bool,
    divider_h: f32,
) -> RowButtons {
    let card = kit::pack_card(list_rect, index, divider_h);
    content_buttons(card.content, enabled_row)
}

/// What a click on the screen hit — the `Click_*` handlers' targets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Click {
    None,
    /// `GoBackClick` (`:475-478`).
    Back,
    /// `OpenFoldersClick` (`:468-473`).
    OpenFolder,
    /// The toggle on available row `i` (`EnablePackUpdate`'s button, `:75`).
    Enable(usize),
    /// The toggle on enabled row `i` (`DisablePackUpdate`'s button, `:97`).
    Disable(usize),
    /// The info button on row `i` of either list (`Click_Info`, `:266-273`).
    Info(usize),
    /// The order-up arrow on enabled row `i` (`OffsetBackwardUpdate`, `:172`).
    OrderUp(usize),
    /// The order-down arrow on enabled row `i` (`OffsetFrontwardUpdate`, `:168`).
    OrderDown(usize),
}

/// The screen's click table over the two scrolled lists. `available`/
/// `enabled` are the current views (store indices); the row rects ride the
/// 107 px pitch. The scrollbar rects are NOT click targets here — the
/// App's `front_scrollbar_press` takes them first (the `evt.Target == this`
/// gate, `UIScrollbar.cs:126-143`).
pub(crate) fn click_at(
    l: &Layout,
    available: &[usize],
    enabled: &[usize],
    available_scroll: f32,
    enabled_scroll: f32,
    divider_h: f32,
    mouse: Vec2,
) -> Click {
    if crate::ui::in_rect(mouse, l.back) {
        return Click::Back;
    }
    if crate::ui::in_rect(mouse, l.open_folder) {
        return Click::OpenFolder;
    }
    // The available list: the viewport filter (UIList.cs:61's OverflowHidden)
    // then the row's two buttons.
    let avail_rect = [
        l.available_list[0],
        l.available_list[1] - available_scroll,
        l.available_list[2],
        l.available_list[3],
    ];
    if crate::ui::in_rect(mouse, l.available_list) {
        for (row, &store) in available.iter().enumerate() {
            let b = row_buttons(avail_rect, row, false, divider_h);
            if crate::ui::in_rect(mouse, b.toggle) {
                return Click::Enable(store);
            }
            if crate::ui::in_rect(mouse, b.info) {
                return Click::Info(store);
            }
        }
    }
    let en_rect = [
        l.enabled_list[0],
        l.enabled_list[1] - enabled_scroll,
        l.enabled_list[2],
        l.enabled_list[3],
    ];
    if crate::ui::in_rect(mouse, l.enabled_list) {
        for (row, &store) in enabled.iter().enumerate() {
            let b = row_buttons(en_rect, row, true, divider_h);
            if crate::ui::in_rect(mouse, b.toggle) {
                return Click::Disable(store);
            }
            if crate::ui::in_rect(mouse, b.info) {
                return Click::Info(store);
            }
            if b.order_up.is_some_and(|r| crate::ui::in_rect(mouse, r)) {
                return Click::OrderUp(store);
            }
            if b.order_down.is_some_and(|r| crate::ui::in_rect(mouse, r)) {
                return Click::OrderDown(store);
            }
        }
    }
    Click::None
}

/// The hover notice key (`DisplayMouseTextIfHovered`, `:507-539`) — the
/// `OnUpdate` handlers' `MouseText` over the button under the pointer.
pub(crate) fn hover_text_key(
    l: &Layout,
    available: &[usize],
    enabled: &[usize],
    available_scroll: f32,
    enabled_scroll: f32,
    divider_h: f32,
    mouse: Vec2,
) -> Option<&'static str> {
    match click_at(l, available, enabled, available_scroll, enabled_scroll, divider_h, mouse) {
        Click::Enable(_) => Some("UI.EnableTexturePack"),
        Click::Disable(_) => Some("UI.DisableTexturePack"),
        Click::Info(_) => Some("UI.SeeTexturePackInfo"),
        // `OffsetBackwardUpdate`/`OffsetFrontwardUpdate` (`:507-515`): the
        // up arrow shows "Down" (move backwards), the down arrow "Up" —
        // the C# keys are swapped relative to the visual direction.
        Click::OrderUp(_) => Some("UI.OffsetTexturePackPriorityDown"),
        Click::OrderDown(_) => Some("UI.OffsetTexturePackPriorityUp"),
        _ => None,
    }
}

/// The two column titles (`UpdateTitles`, `:426-436`):
/// `UI.AvailableResourcePacksTitle`/`UI.EnabledResourcePacksTitle` with the
/// `{Amount}` substitution.
pub(crate) fn titles(available: usize, enabled: usize) -> (String, String) {
    use tr_core::localization::Substitution;
    (
        crate::lang::text_format_with(
            "UI.AvailableResourcePacksTitle",
            &[("Amount", Substitution::Int(available as i64))],
        ),
        crate::lang::text_format_with(
            "UI.EnabledResourcePacksTitle",
            &[("Amount", Substitution::Int(enabled as i64))],
        ),
    )
}

/// `UIText.DrawSelf`'s horizontal origin (`UIText.cs:84/93/154`):
/// `position.X += (innerWidth - textSize.X) * TextOriginX`, and the ctor pins
/// `TextOriginX = 0.5` (`UIText.cs:84`). The titles are the only labels here
/// that keep the ctor origin, so their text is centred in the element box
/// rather than left/right-aligned. K9-2.
pub(crate) fn centred_x(rect: [f32; 4], text_w: f32) -> f32 {
    rect[0] + (rect[2] - text_w) * 0.5
}

/// K9-1r: `UIScrollbar.ViewPosition`'s setter clamp (`UIScrollbar.cs:43-46`)
/// re-run after `PopulatePackList` reshapes the two views. A toggle/offset
/// moves a row across lists, so the stale offsets may exceed the new
/// `content - view` range; the hit table and the scrolled rows read the raw
/// values, so clamp them at the mutation site. The range is `panel.rs`'s
/// [`crate::ui::panel::clamp_view`] convention through the shared
/// `char_select::clamp_scroll`.
pub(crate) fn clamp_scrolls(state: &mut PackSelectionState, l: &Layout) {
    let available_h = kit::pack_content_height(state.available().len());
    let enabled_h = kit::pack_content_height(state.enabled().len());
    state.available_scroll = crate::ui::char_select::clamp_scroll(
        state.available_scroll,
        l.available_list[3],
        available_h,
    );
    state.enabled_scroll = crate::ui::char_select::clamp_scroll(
        state.enabled_scroll,
        l.enabled_list[3],
        enabled_h,
    );
}

// --- Utils.OpenFolder -------------------------------------------------------

/// The OS shell-open invocation for `path` — the `Process.Start(folderPath)`
/// branch of `Utils.OpenFolder` (`Utils.cs:1187-1206`): Windows opens the
/// folder with Explorer's shell association, macOS with `open`, Linux with
/// `xdg-open` (the C# uses the custom `open-folder` helper there; the port's
/// fallback chain keeps the same "open it in the file manager" behaviour).
#[cfg(target_os = "windows")]
pub(crate) fn folder_command(
    path: &std::path::Path,
) -> (std::ffi::OsString, Vec<std::ffi::OsString>) {
    (
        std::ffi::OsString::from("explorer.exe"),
        vec![path.as_os_str().to_owned()],
    )
}

#[cfg(target_os = "macos")]
pub(crate) fn folder_command(
    path: &std::path::Path,
) -> (std::ffi::OsString, Vec<std::ffi::OsString>) {
    (
        std::ffi::OsString::from("open"),
        vec![path.as_os_str().to_owned()],
    )
}

#[cfg(all(unix, not(target_os = "macos")))]
pub(crate) fn folder_command(
    path: &std::path::Path,
) -> (std::ffi::OsString, Vec<std::ffi::OsString>) {
    (
        std::ffi::OsString::from("xdg-open"),
        vec![path.as_os_str().to_owned()],
    )
}

/// `Utils.OpenFolder`'s `Process.Start` half (`Utils.cs:1187-1206`):
/// fire-and-forget the shell open. The C# only reaches `Process.Start` inside
/// `if (TryCreatingDirectory(folderPath))`; the port's gate is
/// [`open_resource_packs_folder`]. The port never waits for the child (the C#
/// `Process.Start` does not either); an unavailable launcher is reported, not
/// fatal.
pub(crate) fn open_folder(path: &std::path::Path) -> std::io::Result<()> {
    let (program, args) = folder_command(path);
    match std::process::Command::new(&program).args(&args).spawn() {
        Ok(_) => Ok(()),
        Err(primary) => {
            // Portable fallback: `gio open` on a Linux box without xdg-open.
            #[cfg(all(unix, not(target_os = "macos")))]
            {
                if std::process::Command::new("gio")
                    .arg("open")
                    .arg(path)
                    .spawn()
                    .is_ok()
                {
                    return Ok(());
                }
            }
            Err(primary)
        }
    }
}

/// `Utils.TryCreatingDirectory` (`Utils.cs:1169-1185`): an existing directory
/// passes; otherwise `Directory.CreateDirectory` must succeed. An error is
/// the `false` arm that skips `Process.Start` in `Utils.OpenFolder`.
fn try_create_directory(path: &std::path::Path) -> std::io::Result<()> {
    if path.is_dir() {
        return Ok(());
    }
    std::fs::create_dir_all(path)
}

/// `OpenFoldersClick` (`UIResourcePackSelectionMenu.cs:468-473`):
/// `GetResourcePacksFolderPathAndConfirmItExists` + `Utils.OpenFolder`. The
/// C# `OpenFolder` calls `TryCreatingDirectory` again and only starts the
/// launcher when it returns true (`Utils.cs:1189-1205`), so a failed folder
/// creation returns `Err` here instead of spawning the shell.
pub(crate) fn open_resource_packs_folder() -> std::io::Result<()> {
    let Some(dir) = crate::resource_pack::resource_packs_dir() else {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "no save directory for ResourcePacks",
        ));
    };
    try_create_directory(&dir)?;
    open_folder(&dir)
}

/// `FancyErrorPrinter.ShowDirectoryCreationFailError`
/// (`Terraria/UI/FancyErrorPrinter.cs:80-112`): the C# boxes only the
/// UnauthorizedAccess/FileNotFound/DirectoryNotFound exceptions and the
/// first line names the folder with `/` rewritten to `\`. Rust's
/// `create_dir_all` reports those as `PermissionDenied`/`NotFound`; the port
/// surfaces the line through the `front_hint` notice channel instead of a
/// modal box. `None` when the error is not a creation failure the C# would
/// box (or the folder exists — the shell launch failed instead).
pub(crate) fn directory_creation_fail_message(
    err: &std::io::Error,
    folder: &std::path::Path,
) -> Option<String> {
    use std::io::ErrorKind;
    if !matches!(err.kind(), ErrorKind::PermissionDenied | ErrorKind::NotFound) || folder.is_dir() {
        return None;
    }
    let shown = folder.display().to_string().replace('/', "\\");
    Some(format!("Failed to create the folder: \"{shown}\"!"))
}

// --- The draw (UIResourcePackSelectionMenu.Draw -> the element tree) --------

/// `FontAssets.DeathText.MeasureString(text).X` at scale 1 when the retail
/// sheet is loaded, falling back to the renderer's bitmap width.
fn death_width(r: &SpriteRenderer, lookups: &assets::Lookups, text: &str) -> f32 {
    match &lookups.death_font {
        Some(f) => font_width(f, text, 1.0),
        None => r.text_width(text, 1.0),
    }
}

/// `CalculatedStyle.ToRectangle()` (`CalculatedStyle.cs:15-18`):
/// `new Rectangle((int)X, (int)Y, (int)Width, (int)Height)` — truncation
/// toward zero on all four components.
pub(crate) fn trunc_rect(rect: [f32; 4]) -> [f32; 4] {
    [
        rect[0].trunc(),
        rect[1].trunc(),
        rect[2].trunc(),
        rect[3].trunc(),
    ]
}

/// `UIScrollbar.DrawSelf`'s handle alpha (`UIScrollbar.cs:114-123`):
/// `_isHoveringOverHandle = handleRectangle.Contains((int)mouse.X,
/// (int)mouse.Y)` recomputed each frame, then
/// `Color.White * ((_isDragging || _isHoveringOverHandle) ? 1f : 0.85f)`.
fn scrollbar_handle_alpha(
    bar: [f32; 4],
    view: f32,
    max_view: f32,
    scroll: f32,
    mouse: Vec2,
    dragging: bool,
) -> f32 {
    let hovering = panel::scrollbar_hover_tick(bar, view, max_view, scroll, mouse, false).0;
    if dragging || hovering {
        1.0
    } else {
        0.85
    }
}

/// `Draw` (`:541-545` → `base.Draw`): the panel, the two lists of
/// `UIResourcePack` cards, the titles, the header, the separator and the two
/// fat buttons. `mouse` drives the hover colours + the card hover. Returns
/// the per-button MouseText key over the pointer (`DisplayMouseTextIfHovered`
/// via the six `OnUpdate` hooks) for the caller's `front_hint` channel —
/// `None` when no button is hovered — and the count of `GroupOptionButton.
/// DrawSelf` hover-enter 12 cues (`_soundedHover`, `GroupOptionButton.cs:
/// 212-223`) for the caller's audio channel (c23047).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    state: &mut PackSelectionState,
    screen: Vec2,
    mouse: Vec2,
    scroll_drag: bool,
    scroll_drag_enabled: bool,
) -> (Option<&'static str>, u32) {
    let header_text = crate::lang::text("UI.ResourcePacks");
    let header_w = death_width(r, lookups, &header_text);
    // The two fat buttons are `new UITextPanel<LocalizedText>(label, 0.7f,
    // large: true)` (`:440, 453`): `SetText` measures each label on the
    // Death font and sets `MinWidth`/`MinHeight` (`UITextPanel.cs:132-134`).
    let back_label = crate::lang::text("UI.Back");
    let open_folder_label = crate::lang::text("GameUI.OpenFileFolder");
    let l = layout_with_button_labels(
        screen,
        header_w,
        death_width(r, lookups, &back_label),
        death_width(r, lookups, &open_folder_label),
    );
    // `UIList.DrawSelf` (`UIList.cs:179-186`) re-runs the scroll clamp every
    // frame (`UpdateScrollbar` -> `UIScrollbar.SetView`, `:132-139` ->
    // `:72-78`), so the painted rows and the hover/click table read the
    // clamped offset — not only after the three click mutations.
    clamp_scrolls(state, &l);
    let available = state.available();
    let enabled = state.enabled();
    let divider_h = lookups.ui_divider.map_or(4.0, |s| s.height as f32);

    // The container panel (`:301-309`), bg (33,43,79)*0.8.
    panel::draw_panel(r, lookups, lookups.ui_panel_bg, l.panel, color::tint(kit::CLUSTER_PANEL_BG));
    panel::draw_panel(r, lookups, lookups.ui_panel_border, l.panel, color::tint(uistate::TEXT_PANEL_BORDER));

    // The vertical separator (`:390-397`): (89,116,213)*0.9, 1 px wide —
    // the OnePixel sheet's solid quad (UIVerticalSeparator.cs:19-27), the
    // white-uv convention the achievements/bestiary bars use. `DrawSelf`
    // draws `dimensions.ToRectangle()` (`UIVerticalSeparator.cs:26-27`), so
    // all four components truncate to ints (`CalculatedStyle.cs:15-18`).
    let sep_color = color::tint(color::mul([89, 116, 213, 255], 0.9));
    let white = r.white_uv();
    let sep = trunc_rect(l.separator);
    r.push_ui_sprite([sep[0], sep[1]], [sep[2], sep[3]], white, sep_color);

    // The two lists. `scroll_drag_enabled` says which bar the App's drag
    // latch (`front_scroll_drag`) belongs to: false = available, true =
    // enabled (`UIScrollbar._isDragging`, `UIScrollbar.cs:122`).
    draw_list(
        r,
        lookups,
        state,
        &l,
        &available,
        false,
        divider_h,
        mouse,
        scroll_drag && !scroll_drag_enabled,
    );
    draw_list(
        r,
        lookups,
        state,
        &l,
        &enabled,
        true,
        divider_h,
        mouse,
        scroll_drag && scroll_drag_enabled,
    );

    // The titles (`:357-372`, `UpdateTitles`): UIText scale 1, both centred
    // in their half-column boxes (the ctor TextOriginX 0.5, `UIText.cs:84`).
    let (avail_title, en_title) = titles(available.len(), enabled.len());
    let avail_w = text::hud_text_width(r, lookups, &avail_title, 1.0);
    text::border_string(
        r,
        lookups,
        centred_x(l.available_title, avail_w),
        l.available_title[1] - 2.0,
        [1.0; 4],
        &avail_title,
    );
    let en_w = text::hud_text_width(r, lookups, &en_title, 1.0);
    text::border_string(
        r,
        lookups,
        centred_x(l.enabled_title, en_w),
        l.enabled_title[1] - 2.0,
        [1.0; 4],
        &en_title,
    );

    // The header (`:373-381`): 1.0 large, padding 13, TITLE_BG.
    uistate::draw_text_panel(
        r, lookups, l.header,
        &uistate::TextPanelStyle {
            text_scale: 1.0,
            large: true,
            padding: 13.0,
            bg: kit::TITLE_BG,
            border: uistate::TEXT_PANEL_BORDER,
        },
        &header_text, header_w, false,
    );

    // The two fat buttons (`AddBackAndFolderButtons`, `:438-466`): 0.7
    // large, FadedMouseOver/Out. The C# panels start at the ctor 0.7 and
    // settle at 0.8 after the first mouse-out (`:501-505`), so each keeps
    // its own latch.
    draw_fat_button(r, lookups, l.back, "UI.Back", &mut state.back_faded, mouse);
    draw_fat_button(
        r,
        lookups,
        l.open_folder,
        "GameUI.OpenFileFolder",
        &mut state.open_folder_faded,
        mouse,
    );

    // The six `OnUpdate` hooks' `DisplayMouseTextIfHovered` (`:532-539`):
    // the same hit table as the click, so the hint matches what a press
    // would do.
    let key = hover_text_key(
        &l,
        &available,
        &enabled,
        state.available_scroll,
        state.enabled_scroll,
        divider_h,
        mouse,
    );
    // c23047 — `GroupOptionButton.DrawSelf`'s hover latch (`_soundedHover`,
    // `GroupOptionButton.cs:212-223`): the toggle and the two order arrows
    // play 12 on the first drawn frame after the pointer enters them and stay
    // silent while hovered; the latch clears on the first unhovered draw. At
    // most one element is hovered (`UserInterface.cs:206-216`), so the latch
    // is "the hovered button changed since the last frame".
    let click = click_at(
        &l,
        &available,
        &enabled,
        state.available_scroll,
        state.enabled_scroll,
        divider_h,
        mouse,
    );
    let hover_ticks = group_hover_tick(click, &mut state.group_hover_sounded);
    (key, hover_ticks)
}

/// c23047 — `GroupOptionButton.DrawSelf`'s `_soundedHover` latch
/// (`GroupOptionButton.cs:212-223`) over the click table: 1 on the frame the
/// hovered element becomes a `GroupOptionButton` (the pack toggle and the two
/// order arrows, `UIResourcePackSelectionMenu.cs:94-115/177-209/123-175`),
/// 0 while the pointer stays on it or on any other element (the info button
/// is a `UITextPanel`, Back / Open Folder are `UITextPanel`s — no DrawSelf
/// latch). A non-`GroupOptionButton` frame clears the latch like the C#'s
/// unhovered `DrawSelf` (`:220-223`).
fn group_hover_tick(click: Click, sounded: &mut Option<Click>) -> u32 {
    let group = matches!(
        click,
        Click::Enable(_) | Click::Disable(_) | Click::OrderUp(_) | Click::OrderDown(_)
    );
    let tick = u32::from(group && *sounded != Some(click));
    *sounded = group.then_some(click);
    tick
}

/// One `AddBackAndFolderButtons` panel: the 0.7-large, 12-padded
/// `TEXT_PANEL_BG` twin whose `FadedMouseOut` restore is 0.8.
fn draw_fat_button(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    rect: [f32; 4],
    key: &str,
    faded: &mut bool,
    mouse: Vec2,
) {
    let label = crate::lang::text(key);
    let w = death_width(r, lookups, &label);
    uistate::draw_faded_text_panel(
        r,
        lookups,
        rect,
        &uistate::TextPanelStyle {
            text_scale: 0.7,
            large: true,
            padding: 12.0,
            bg: uistate::TEXT_PANEL_BG,
            border: uistate::TEXT_PANEL_BORDER,
        },
        &label,
        w,
        faded,
        mouse,
    );
}

/// One `UIList` of `UIResourcePack` cards (`PopulatePackList`, `:60-121`):
/// the rows at the 107 px pitch, lifted by the list's scroll, clipped to the
/// viewport; each card draws the panel, the icon block, the name/author/
/// divider and the button strip.
#[allow(clippy::too_many_arguments)]
fn draw_list(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    state: &PackSelectionState,
    l: &Layout,
    view: &[usize],
    enabled_list: bool,
    divider_h: f32,
    mouse: Vec2,
    dragging: bool,
) {
    let (list, scroll, bar) = if enabled_list {
        (l.enabled_list, state.enabled_scroll, l.enabled_bar)
    } else {
        (l.available_list, state.available_scroll, l.available_bar)
    };
    let content_h = kit::pack_content_height(view.len());
    let row_rect = [list[0], list[1] - scroll, list[2], list[3]];
    // `UIList`'s `OverflowHidden` scissor (`UIList.cs:56-63`,
    // `UIElement.cs:222-237`): the rows clip at the list's outer rect, so a
    // straddling card cannot paint over the column title above it. K9-3.
    r.push_clip(list);
    for (row, &store) in view.iter().enumerate() {
        let card = kit::pack_card(row_rect, row, divider_h);
        // The viewport filter (UIList.cs:61's OverflowHidden).
        if card.card[1] + card.card[3] <= list[1] || card.card[1] >= list[1] + list[3] {
            continue;
        }
        draw_pack_card(
            r,
            lookups,
            &state.packs.packs[store],
            &card,
            list,
            enabled_list,
            row,
            view.len(),
            mouse,
        );
    }
    r.pop_clip();
    // The scrollbar (always a child on this screen, `:382-389`/`:416-422`;
    // AutoHide is false — the ctor never sets it, `UIScrollbar.cs:29`).
    // Both bars are `new UIScrollbar { ... }` with no theme argument
    // (`:382-387`, `:416-420`), so the ctor default **Blue** theme applies —
    // `Images/UI/Scrollbar` (`UIScrollbar.cs:56-66`), not `draw_scrollbar`'s
    // Cyan `Scrollbar2` default (`panel.rs:345-360`).
    // The handle alpha is live per frame (`UIScrollbar.cs:114-123`): 1.0
    // while the truncated pointer is inside `GetHandleRectangle()` OR while
    // this bar is the one being dragged (`_isDragging`, passed as
    // `dragging` from `front_scroll_drag`/`front_scroll_drag_enabled`), else
    // 0.85 (c1141).
    let handle_alpha = scrollbar_handle_alpha(bar, list[3], content_h, scroll, mouse, dragging);
    panel::draw_scrollbar_themed(
        r,
        lookups,
        bar,
        list[3],
        content_h,
        scroll,
        false,
        lookups.ui_scrollbar_blue,
        handle_alpha,
    );
}

/// A08-0158 — whether the pointer is over the `UIResourcePack` card panel:
/// inside the owning `UIList` and the card. `UserInterface.Update`
/// (`UserInterface.cs:206-216`) hands `MouseOver` to the deepest element
/// under the pointer, and `UIElement.MouseOver` (`UIElement.cs:516-527`)
/// bubbles it up through every `Parent` (`MouseOut` likewise, `:529-540`),
/// so `UIResourcePack.MouseOver` (`UIResourcePack.cs:121-126`) lights the
/// card even when the pointer is on its name/author `UIText`, divider
/// `UIImage` or `ContentPanel` (and `MouseOut`, `:128-133`, resets it when
/// leaving any of them). The list gate mirrors the ancestor
/// `ContainsPoint` walk (`UIElement.cs:330-358`).
fn pack_card_hover(mouse: Vec2, list: [f32; 4], card: &kit::PackCard) -> bool {
    crate::ui::in_rect(mouse, list) && crate::ui::in_rect(mouse, card.card)
}

/// `UIText.InternalSetText` (`UIText.cs:170-179`): the card's name/author are
/// `UIText`s, so their chat markup (`[c/..]`, `[i:..]`, `[g/..]`, ...) is
/// parsed with `ChatManager.ParseMessage` (`_color` = White) instead of being
/// drawn literally. C0992.
fn card_text_spans(text: &str) -> Vec<ChatSpan> {
    crate::chat::parse_message(text, [255, 255, 255])
}

/// `ChatManager.LayoutSnippets`' snippet width at `scale`: `[i:...]` draws the
/// `32 * 0.75` item box, `[g:...]` the `26` px glyph box, text measures on
/// the `Ui` font (`resource_pack_info::snippet_width`'s card twin).
fn card_span_width(
    r: &SpriteRenderer,
    lookups: &assets::Lookups,
    span: &ChatSpan,
    scale: f32,
) -> f32 {
    match span.kind {
        ChatSnippetKind::Item => 24.0 * scale,
        ChatSnippetKind::Glyph { .. } => 26.0 * scale,
        _ => match &lookups.ui_font {
            Some(f) => font_width(f, &span.text, scale),
            None => r.text_width(&span.text, scale),
        },
    }
}

/// `UIText.DrawSelf` + `ChatManager.DrawColorCodedStringShadow` /
/// `DrawColorCodedString` (`UIText.cs:131-160`, `ChatManager.cs:202-239`): the
/// four ±1.5 px black shadow passes (unique item/glyph draws skipped in the
/// shadow pass) then the colour pass over each laid-out snippet. The card
/// text is a non-wrapped `UIText` on the `Ui` font, so every row is the
/// single span list at `(x, y)`.
fn draw_card_text_spans(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    x: f32,
    y: f32,
    scale: f32,
    spans: &[ChatSpan],
) {
    for [dx, dy] in text::BORDER_STRING_SHADOW {
        let mut pen = x + dx;
        for span in spans {
            match span.kind {
                ChatSnippetKind::Item => pen += 24.0 * scale,
                ChatSnippetKind::Glyph { .. } => pen += 26.0 * scale,
                _ => {
                    text::draw_border_string_faded(
                        r,
                        lookups,
                        text::BorderFont::Ui,
                        pen,
                        y + dy,
                        scale,
                        &[],
                        [0.0, 0.0, 0.0, 1.0],
                        &span.text,
                    );
                    pen += card_span_width(r, lookups, span, scale);
                }
            }
        }
    }
    let pulse = super::UiPulse::default();
    let mut pen = x;
    for span in spans {
        let c = match span.kind {
            ChatSnippetKind::Glyph { .. } | ChatSnippetKind::Achievement => {
                let m = (pulse.text * 255.0).round().clamp(0.0, 255.0) as u8;
                super::chat_wave_color(span.color, m)
            }
            _ => [
                span.color[0] as f32 / 255.0,
                span.color[1] as f32 / 255.0,
                span.color[2] as f32 / 255.0,
                1.0,
            ],
        };
        match span.kind {
            ChatSnippetKind::Item => {
                super::draw_chat_item_icon(r, lookups, span, pen, y, scale, pulse);
                pen += 24.0 * scale;
            }
            ChatSnippetKind::Glyph { index, style } => {
                super::draw_chat_glyph(
                    r,
                    lookups,
                    index,
                    style,
                    pen,
                    y,
                    scale,
                    0,
                    pulse.global_time,
                    c,
                );
                pen += 26.0 * scale;
            }
            _ => {
                text::draw_border_string_faded(
                    r,
                    lookups,
                    text::BorderFont::Ui,
                    pen,
                    y,
                    scale,
                    &[],
                    c,
                    &span.text,
                );
                pen += card_span_width(r, lookups, span, scale);
            }
        }
    }
}

/// One `UIResourcePack` card (`UIResourcePack.cs:40-114` +
/// `PopulatePackList`'s buttons). `enabled_row` picks the four-button strip;
/// `row`/`count` feed the offset arrows' dead-end gate (`:131`). `list` is
/// the owning `UIList` rect: the C# hit chain descends only through every
/// ancestor's `ContainsPoint` (`UIElement.cs:330-358`), so a card that
/// straddles the viewport edge is not hoverable from outside the list. The
/// name/author/divider/buttons ride the card's inner clip (`OverflowHidden =
/// true`, `UIResourcePack.cs:53` -> `UIElement.cs:226-241`); the panel,
/// icon and border are `DrawSelf` and stay unclipped.
#[allow(clippy::too_many_arguments)]
fn draw_pack_card(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    pack: &ResourcePack,
    card: &kit::PackCard,
    list: [f32; 4],
    enabled_row: bool,
    row: usize,
    count: usize,
    mouse: Vec2,
) {
    // `UserInterface.cs:206-216` hands `MouseOver` to the single deepest
    // element under the pointer and `UIElement.MouseOver` (`UIElement.cs:
    // 516-527`) bubbles it up through `Parent` to the card, whose override
    // (`UIResourcePack.cs:121-126`) swaps to the hover colours for ANY part
    // of the card (name/author `UIText`s, divider `UIImage`, `ContentPanel`
    // included; the children's own `MouseOver` call `base.MouseOver`), with
    // `MouseOut` (`:128-133`) resetting on leave (A08-0158).
    let author = kit::author_line(pack);
    let hover = pack_card_hover(mouse, list, card);
    let (bg, border) = if hover {
        (kit::PACK_BG_HOVER, kit::PACK_BORDER_HOVER)
    } else {
        (kit::PACK_BG_REST, kit::PACK_BORDER_REST)
    };
    panel::draw_panel(r, lookups, lookups.ui_panel_bg, card.card, color::tint(bg));
    panel::draw_panel(r, lookups, lookups.ui_panel_border, card.card, color::tint(border));
    // The icon block (`DrawIcon`, `:109-114`): the pack's own `icon.png` when
    // decoded, else the fallback icon; then the Achievement_Borders frame. K9-13.
    // `DrawIcon` builds both rectangles from the int-truncated inner origin
    // plus int offsets — `new Rectangle((int)innerDimensions.X + 4,
    // (int)innerDimensions.Y + 4 + 10, 64, 64)` and `new Rectangle((int)
    // innerDimensions.X, (int)innerDimensions.Y + 10, 72, 72)`
    // (`UIResourcePack.cs:111-113`) — the shared `icon_rects` helper.
    let inner = uistate::inner(card.card, [PANEL_PADDING; 4]);
    let (icon_rect, icon_border_rect) = ResourcePackCard::icon_rects(inner);
    let icon_f = [
        icon_rect[0] as f32,
        icon_rect[1] as f32,
        icon_rect[2] as f32,
        icon_rect[3] as f32,
    ];
    let border_f = [
        icon_border_rect[0] as f32,
        icon_border_rect[1] as f32,
        icon_border_rect[2] as f32,
        icon_border_rect[3] as f32,
    ];
    let icon = lookups
        .pack_icons
        .get(&pack.file_name)
        .or(lookups.default_pack_icon.as_ref());
    if let Some(icon) = icon {
        crate::ui::push_whole(r, lookups, icon, icon_f, [1.0; 4]);
    }
    if let Some(borders) = lookups.ach_borders {
        crate::ui::push_whole(r, lookups, &borders, border_f, [1.0; 4]);
    }
    // The children clip at the card's INNER rect (`OverflowHidden = true`,
    // `UIResourcePack.cs:53` + the `UIElement.Draw` scissor,
    // `UIElement.cs:226-241`); nested inside the list scissor the two
    // intersect, so a long name stops at the card edge, not the list edge.
    r.push_clip(inner);
    // Every button probe mirrors the C# hit chain: the list ancestor must
    // contain the pointer too (`UIElement.cs:330-358`).
    let in_list = |rect: [f32; 4]| crate::ui::in_rect(mouse, list) && crate::ui::in_rect(mouse, rect);
    // The name (UIText scale 1, `:61-65`) + the author (0.7, `:68-72`).
    // Both are `UIText`s, so `UIText.InternalSetText` (`UIText.cs:170-179`)
    // parses chat markup (`ChatManager.ParseMessage`) before drawing.
    let name_spans = card_text_spans(&pack.name);
    draw_card_text_spans(
        r,
        lookups,
        card.name_pos[0],
        card.name_pos[1] - 2.0,
        1.0,
        &name_spans,
    );
    // The author is a small `new UIText(..., 0.7f)` (`UIResourcePack.cs:68`);
    // `UIText.DrawSelf` draws `ChatManager.DrawColorCodedStringShadow(...,
    // shadowColor, ..., spread: 1.5f)` (`UIText.cs:156-159`) — the four ±1.5
    // passes of `ShadowDirections` (`ChatManager.cs:30-36`, `:202-207`) with
    // `_shadowColor * A/255` (default Black, `UIText.cs:25,156`), then the
    // colour; `Y -= 2 * scale` (`UIText.cs:138`).
    let author_spans = card_text_spans(&author);
    draw_card_text_spans(
        r,
        lookups,
        card.author_pos[0],
        card.author_pos[1] - 2.0 * 0.7,
        0.7,
        &author_spans,
    );
    // The divider (`:74-86`): ScaleToFit over the (-80, 1) box;
    // `UIImage.DrawSelf` draws `dimensions.ToRectangle()` (`UIImage.cs:86-89`),
    // so the rectangle truncates to ints.
    if let Some(sheet) = lookups.ui_divider {
        crate::ui::push_whole(r, lookups, &sheet, trunc_rect(card.divider), [1.0; 4]);
    }
    // The button strip — the content panel's fractions over the card.
    let b = content_buttons(card.content, enabled_row);
    // The toggle (`CreatePackToggleButton`, `:177-209`): LightGreen when
    // enabled, PaleVioletRed when not, both at 0.7 (`:184`); the icon frame
    // is row 1 of TexturePackButtons, col 0 enabled / col 1 disabled (`:189`).
    let toggle_color = if pack.is_enabled {
        color::tint(color::mul([144, 238, 144, 255], 0.7)) // Color.LightGreen
    } else {
        color::tint(color::mul([219, 112, 147, 255], 0.7)) // Color.PaleVioletRed
    };
    draw_group_button(r, lookups, b.toggle, toggle_color, in_list(b.toggle));
    draw_button_frame(r, lookups, b.toggle, if pack.is_enabled { 0 } else { 1 }, 1);
    // The info button (`CreatePackInfoButton`, `:244-264`): the
    // UIResourcePackInfoButton's PanelGrayscale at Lerp(Black, _color, 0.8)*0.5
    // (`UIResourcePackInfoButton.cs:43`). `_color` is the `UITextPanel`
    // `TextColor`, which this screen never assigns, so it stays White
    // (`UITextPanel.cs:18`) — NOT `Colors.InventoryDefaultColor`.
    let info_hover = in_list(b.info);
    // `UIResourcePackInfoButton<T>.DrawSelf` (`UIResourcePackInfoButton.cs:36-50`)
    // through the shared plan port (audit a12-s15-6): the plan carries the
    // C# `(int)` rect truncation (`:41`), the `Lerp(Black, _color, 0.8)*0.5`
    // tint (`:43`) and the White hover border (`:44-47`).
    let info_plan = crate::ui::text_panels::PackInfoButton::default().draw_plan(b.info, info_hover);
    if let Some((rect, tint)) = info_plan.base {
        let rf = [rect[0] as f32, rect[1] as f32, rect[2] as f32, rect[3] as f32];
        uistate::draw_spliced_panel(
            r,
            lookups,
            lookups.cc_panel_gray,
            rf,
            10.0,
            10.0,
            10.0,
            10.0,
            color::tint(tint),
        );
    }
    if let Some(rect) = info_plan.hover_border {
        let rf = [rect[0] as f32, rect[1] as f32, rect[2] as f32, rect[3] as f32];
        uistate::draw_spliced_panel(
            r,
            lookups,
            lookups.cc_panel_border,
            rf,
            10.0,
            10.0,
            10.0,
            10.0,
            [1.0; 4],
        );
    }
    if let Some(info) = lookups.cc_char_info {
        let ix = b.info[0] + (b.info[2] - info.width as f32) * 0.5;
        let iy = b.info[1] + (b.info[3] - info.height as f32) * 0.5;
        crate::ui::push_whole(r, lookups, &info, [ix, iy, info.width as f32, info.height as f32], [1.0; 4]);
    }
    // The offset arrows (enabled rows only, `CreateOffsetButton`, `:123-175`):
    // LightCyan at 0.7 both states (`:132-133`), the TexturePackButtons row-0
    // frames; the dead-end gate (`:131`) greys nothing — the click just plays
    // 12 without moving (`:149-155`), so the draw is identical.
    if let (Some(up), Some(down)) = (b.order_up, b.order_down) {
        let cyan = color::tint(color::mul([224, 255, 255, 255], 0.7)); // Color.LightCyan
        let _ = (row, count); // the gate is click-side (`:131`), not draw-side
        draw_group_button(r, lookups, up, cyan, in_list(up));
        draw_button_frame(r, lookups, up, 0, 0);
        draw_group_button(r, lookups, down, cyan, in_list(down));
        draw_button_frame(r, lookups, down, 1, 0);
    }
    r.pop_clip();
}

/// `GroupOptionButton.DrawSelf`'s base panel (`GroupOptionButton.cs:233`):
/// the PanelGrayscale 10-slice at `Lerp(Black, color, FadeFromBlack=1) *
/// opacity` — the colour already carries the opacity here. The hover border
/// (`:238-241`) is the CategoryPanelBorder at `_borderColor` (the ctor's
/// `Color.White` default, `:28`... the selection menu never calls
/// SetBorderColor, so the hover border stays the ctor default).
fn draw_group_button(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    rect: [f32; 4],
    tint: [f32; 4],
    hover: bool,
) {
    uistate::draw_spliced_panel(r, lookups, lookups.cc_panel_gray, rect, 10.0, 10.0, 10.0, 10.0, tint);
    if hover {
        uistate::draw_spliced_panel(r, lookups, lookups.cc_panel_border, rect, 10.0, 10.0, 10.0, 10.0, [1.0; 4]);
    }
}

/// The `UIImageFramed` icon centred in the button (`:137-142`/`:189-194`):
/// `asset.Frame(2, 2, col, row)` — the 2x2 TexturePackButtons sheet's quarter.
fn draw_button_frame(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    rect: [f32; 4],
    col: i32,
    row: i32,
) {
    let Some(sheet) = lookups.texture_pack_buttons else { return };
    let fw = sheet.width as f32 / 2.0;
    let fh = sheet.height as f32 / 2.0;
    let (aw, ah) = (lookups.atlas_size.0 as f32, lookups.atlas_size.1 as f32);
    let x0 = sheet.x as f32 + fw * col as f32;
    let y0 = sheet.y as f32 + fh * row as f32;
    let uv = [x0 / aw, y0 / ah, (x0 + fw) / aw, (y0 + fh) / ah];
    let dx = rect[0] + (rect[2] - fw) * 0.5;
    let dy = rect[1] + (rect[3] - fh) * 0.5;
    r.push_ui_sprite([dx, dy], [fw, fh], uv, [1.0; 4]);
}

#[cfg(test)]
mod selection_menu_tests {
    use super::*;
    use crate::resource_pack::PackVersion;

    fn pack(name: &str, file: &str, enabled: bool, order: i32) -> ResourcePack {
        ResourcePack {
            file_name: file.into(),
            full_path: file.into(),
            name: name.into(),
            description: String::new(),
            author: String::new(),
            version: PackVersion { major: 1, minor: 0 },
            is_enabled: enabled,
            sorting_order: order,
            is_compressed: false,
        }
    }

    fn state() -> PackSelectionState {
        let mut s = PackSelectionState::new();
        s.packs.packs = vec![
            pack("Alpha", "a", true, 0),
            pack("Beta", "b", true, 1),
            pack("Gamma", "g", false, 0),
        ];
        s.populate();
        s
    }

    /// `BuildPage` (`:293-299`): the root is 80% wide, 800 max / 600 min,
    /// Top 240, centred.
    #[test]
    fn the_root_follows_the_buildpage_dimensions() {
        let l = layout(Vec2::new(1600.0, 900.0), 200.0);
        // 0.8*1600 = 1280 -> 800 max; x = (1600-800)/2 = 400.
        assert_eq!(l.root, [400.0, 240.0, 800.0, 660.0]);
        let l = layout(Vec2::new(600.0, 900.0), 200.0);
        assert_eq!(l.root[2], 600.0, "the 600 min");
    }

    /// `PopulatePackList` (`:60-121`): the views split by IsEnabled and the
    /// cleanup renumbers the enabled orders.
    #[test]
    fn populate_splits_the_views_and_cleans_the_priority() {
        let s = state();
        assert_eq!(s.available(), vec![2]);
        assert_eq!(s.enabled(), vec![0, 1]);
        // A gap in the orders closes (`CleanUpResourcePackPriority`).
        let mut s = state();
        s.packs.packs[1].sorting_order = 40;
        s.populate();
        assert_eq!(s.packs.packs[0].sorting_order, 0);
        assert_eq!(s.packs.packs[1].sorting_order, 1);
    }

    /// The toggle click flips IsEnabled then runs SetResourcePackAsTopPriority
    /// (`:200-207`): enabling lands above every other enabled pack.
    #[test]
    fn enabling_a_pack_lands_it_at_top_priority() {
        let mut s = state();
        // Click the available row's toggle (Gamma, store 2).
        s.packs.packs[2].is_enabled = !s.packs.packs[2].is_enabled;
        s.packs.set_top_priority(2);
        s.populate();
        assert_eq!(s.enabled(), vec![0, 1, 2], "Gamma lands last (top)");
        assert_eq!(s.packs.packs[2].sorting_order, 2);
    }

    /// The offset arrows swap with the clamped neighbour
    /// (`OffsetResourcePackPriority`, `:228-242`).
    #[test]
    fn the_offset_arrows_swap_the_clamped_neighbour() {
        let mut s = state();
        s.packs.offset_priority(0, 1); // Alpha <-> Beta
        s.populate();
        assert_eq!(s.enabled(), vec![1, 0]);
        s.packs.offset_priority(0, 1); // Beta at the bottom: clamped, no-op
        assert_eq!(s.packs.packs[0].sorting_order, 1);
    }

    /// `row_buttons`' fractions (`:94-115`): the enabled row's quarters, the
    /// available row's halves.
    #[test]
    fn the_button_strip_follows_the_styledimension_percents() {
        let list = [0.0, 0.0, 400.0, 500.0];
        let b = row_buttons(list, 0, true, 4.0);
        let c = kit::pack_card(list, 0, 4.0).content;
        assert_eq!(b.toggle, [c[0], c[1], c[2] * 0.5, c[3]]);
        assert_eq!(b.info, [c[0] + c[2] * 0.5, c[1], c[2] / 6.0, c[3]]);
        assert_eq!(b.order_up.unwrap()[0], c[0] + c[2] * (2.0 / 3.0));
        assert_eq!(b.order_down.unwrap()[0], c[0] + c[2] * 0.8333334);
        let a = row_buttons(list, 0, false, 4.0);
        assert!(a.order_up.is_none() && a.order_down.is_none());
        assert_eq!(a.toggle[0], c[0] + c[2] * 0.5);
        assert_eq!(a.info, [c[0], c[1], c[2] * 0.5, c[3]]);
    }

    /// The click table routes each button to its handler target.
    #[test]
    fn the_click_table_routes_the_buttons() {
        let l = layout(Vec2::new(1600.0, 900.0), 200.0);
        let s = state();
        let (avail, en) = (s.available(), s.enabled());
        let centre = |r: [f32; 4]| Vec2::new(r[0] + r[2] * 0.5, r[1] + r[3] * 0.5);
        // Back / Open Folder.
        assert_eq!(click_at(&l, &avail, &en, 0.0, 0.0, 4.0, centre(l.back)), Click::Back);
        assert_eq!(click_at(&l, &avail, &en, 0.0, 0.0, 4.0, centre(l.open_folder)), Click::OpenFolder);
        // The available row's toggle + info.
        let ab = row_buttons(l.available_list, 0, false, 4.0);
        assert_eq!(click_at(&l, &avail, &en, 0.0, 0.0, 4.0, centre(ab.toggle)), Click::Enable(2));
        assert_eq!(click_at(&l, &avail, &en, 0.0, 0.0, 4.0, centre(ab.info)), Click::Info(2));
        // The enabled row's four buttons.
        let eb = row_buttons(l.enabled_list, 0, true, 4.0);
        assert_eq!(click_at(&l, &avail, &en, 0.0, 0.0, 4.0, centre(eb.toggle)), Click::Disable(0));
        assert_eq!(click_at(&l, &avail, &en, 0.0, 0.0, 4.0, centre(eb.info)), Click::Info(0));
        assert_eq!(click_at(&l, &avail, &en, 0.0, 0.0, 4.0, centre(eb.order_up.unwrap())), Click::OrderUp(0));
        assert_eq!(click_at(&l, &avail, &en, 0.0, 0.0, 4.0, centre(eb.order_down.unwrap())), Click::OrderDown(0));
    }

    /// The hover keys (`:507-539`) — the offset arrows' swapped wording.
    #[test]
    fn the_hover_keys_match_the_onupdate_handlers() {
        let l = layout(Vec2::new(1600.0, 900.0), 200.0);
        let s = state();
        let (avail, en) = (s.available(), s.enabled());
        let centre = |r: [f32; 4]| Vec2::new(r[0] + r[2] * 0.5, r[1] + r[3] * 0.5);
        let eb = row_buttons(l.enabled_list, 0, true, 4.0);
        assert_eq!(
            hover_text_key(&l, &avail, &en, 0.0, 0.0, 4.0, centre(eb.order_up.unwrap())),
            Some("UI.OffsetTexturePackPriorityDown")
        );
        assert_eq!(
            hover_text_key(&l, &avail, &en, 0.0, 0.0, 4.0, centre(eb.order_down.unwrap())),
            Some("UI.OffsetTexturePackPriorityUp")
        );
    }

    /// `Utils.OpenFolder` (`Utils.cs:1187-1206`): the platform launcher gets
    /// the folder path as its single argument (Windows: `explorer.exe`).
    #[test]
    fn the_open_folder_command_is_the_os_shell() {
        let path = std::path::Path::new(r"C:\Users\test\Terrustaria\ResourcePacks");
        let (program, args) = folder_command(path);
        assert_eq!(args, vec![path.as_os_str().to_owned()]);
        #[cfg(target_os = "windows")]
        assert_eq!(program, std::ffi::OsString::from("explorer.exe"));
        #[cfg(target_os = "macos")]
        assert_eq!(program, std::ffi::OsString::from("open"));
        #[cfg(all(unix, not(target_os = "macos")))]
        assert_eq!(program, std::ffi::OsString::from("xdg-open"));
    }

    /// `UpdateTitles` (`:426-436`): the {Amount} substitution.
    #[test]
    fn the_titles_carry_the_amounts() {
        crate::lang::init(tr_core::localization::GameCulture::English);
        let (a, e) = titles(3, 2);
        assert_eq!(a, "Available Packs (3)");
        assert_eq!(e, "Enabled Packs (2)");
    }

    /// K9-2: the title `UIText` boxes (`:357-372`) are the half-column boxes
    /// `[P+25, 0.5W-25]` and `[P+0.5W, 0.5W-25]` (the enabled `HAlign 1 +
    /// Left -25` resolves to the centre, not the right edge), and
    /// `TextOriginX = 0.5` centres the text in them (`UIText.cs:84/93/154`).
    #[test]
    fn the_title_text_is_centred_in_its_element_box() {
        let l = layout(Vec2::new(1600.0, 900.0), 200.0);
        // panel_inner = [400, 252, 800, 526]: the two 375 px boxes.
        assert_eq!(l.available_title, [425.0, 262.0, 375.0, 16.0]);
        assert_eq!(l.enabled_title, [800.0, 262.0, 375.0, 16.0]);
        // A 130 px label lands at box.x + (375-130)/2 — a 122.5 px shift
        // from the old left/right-edge draw (K9-2's reported ~122 px).
        assert_eq!(centred_x(l.available_title, 130.0), 547.5);
        assert_eq!(centred_x(l.enabled_title, 130.0), 922.5);
    }

    /// K9-1r: after `PopulatePackList` reshapes the views, the stale scroll
    /// offsets clamp to `content - view` (the `UIScrollbar.ViewPosition`
    /// setter, `UIScrollbar.cs:43-46`).
    #[test]
    fn the_scroll_offsets_clamp_after_populate() {
        let l = layout(Vec2::new(1600.0, 900.0), 200.0);
        // Ten disabled packs: one 107 px pitch each, a 487 px viewport.
        let mut s = PackSelectionState::new();
        s.packs.packs = (0..10)
            .map(|i| pack(&format!("Pack {i}"), &format!("{i}.zip"), false, 0))
            .collect();
        s.populate();
        s.available_scroll = 9999.0;
        s.enabled_scroll = 9999.0;
        clamp_scrolls(&mut s, &l);
        assert!((l.available_list[3] - 487.0).abs() < 0.01, "the 487 px list");
        assert_eq!(s.available_scroll, 10.0 * 107.0 - l.available_list[3]);
        assert_eq!(s.enabled_scroll, 0.0, "an empty enabled list cannot scroll");
        // A shrinking view pulls an in-range offset back to the new tail.
        s.packs.packs.truncate(3);
        s.populate();
        clamp_scrolls(&mut s, &l);
        assert_eq!(s.available_scroll, 0.0, "3 cards fit the 487 px view");
    }

    /// c2564: the fat buttons are `new UITextPanel<LocalizedText>(label,
    /// 0.7f, large: true)` (`UIResourcePackSelectionMenu.cs:440, 453`), and
    /// `UITextPanel.SetText` (`UITextPanel.cs:132-134`) sets `MinWidth =
    /// 0.7 * DeathWidth(label) + 12 + 12` and `MinHeight = 32 * 0.7 + 12 +
    /// 12 = 46.4`. Real labels stay under the `(-8, 0.5)` box; an oversized
    /// label clamps it.
    #[test]
    fn the_fat_buttons_carry_the_uitextpanel_settext_minimums() {
        assert_eq!(fat_button_min(100.0), (94.0, 46.4));
        let l = layout(Vec2::new(1600.0, 900.0), 200.0);
        let same = layout_with_button_labels(Vec2::new(1600.0, 900.0), 200.0, 100.0, 100.0);
        assert_eq!(same, l, "94 x 46.4 minima do not bind the 392 x 50 box");
        let clamped = layout_with_button_labels(Vec2::new(1600.0, 900.0), 200.0, 600.0, 100.0);
        assert_eq!(clamped.back[2], 444.0, "MinWidth 0.7 * 600 + 24 clamps the box");
        assert_eq!(clamped.back[0], 400.0, "HAlign 0 keeps the left edge");
        assert_eq!(clamped.back[3], 50.0, "MinHeight 46.4 is under Height 50");
        assert_eq!(clamped.open_folder[2], 392.0, "the 100 px label does not bind");
    }

    /// c2565: `Utils.TryCreatingDirectory` (`Utils.cs:1169-1185`) gates
    /// `Utils.OpenFolder`'s `Process.Start` (`Utils.cs:1189-1205`): an
    /// existing directory passes, a path that cannot become a directory fails
    /// so the shell is never spawned.
    #[test]
    fn the_open_folder_gate_requires_a_real_directory() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        assert!(try_create_directory(dir).is_ok(), "an existing directory passes");
        let file = dir.join("Cargo.toml");
        assert!(file.is_file(), "the manifest is a regular file");
        assert!(
            try_create_directory(&file).is_err(),
            "a file path cannot be created as a directory"
        );
    }

    /// c23032: `FancyErrorPrinter.ShowDirectoryCreationFailError`
    /// (`FancyErrorPrinter.cs:80-112`): only the permission/not-found
    /// exceptions pop the box, naming the folder with `\` separators.
    #[test]
    fn the_directory_creation_failure_names_the_folder_like_fancy_error_printer() {
        let missing = std::path::Path::new(r"C:\Users\test\Terrustaria\ResourcePacks");
        let denied = std::io::Error::new(std::io::ErrorKind::PermissionDenied, "denied");
        assert_eq!(
            directory_creation_fail_message(&denied, missing).as_deref(),
            Some(r#"Failed to create the folder: "C:\Users\test\Terrustaria\ResourcePacks"!"#)
        );
        let other = std::io::Error::new(std::io::ErrorKind::AlreadyExists, "exists");
        assert_eq!(directory_creation_fail_message(&other, missing), None);
        // The manifest dir exists: a later shell-launch error is not a
        // folder-creation failure.
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        assert_eq!(directory_creation_fail_message(&denied, dir), None);
    }

    /// c2566: `UIScrollbar.DrawSelf` (`UIScrollbar.cs:114-123`) recomputes
    /// `_isHoveringOverHandle = handleRectangle.Contains((int)mouse)` every
    /// frame and tints the handle `White * ((_isDragging ||
    /// _isHoveringOverHandle) ? 1f : 0.85f)`.
    #[test]
    fn the_scrollbar_handle_alpha_is_live_on_hover_and_drag() {
        let bar = [100.0, 50.0, 20.0, 200.0];
        let (view, max_view, scroll) = (200.0, 400.0, 0.0);
        let handle = panel::scrollbar_handle_at(bar, view, max_view, scroll);
        let inside = Vec2::new(handle[0] + handle[2] * 0.5, handle[1] + handle[3] * 0.5);
        let outside = Vec2::new(bar[0] + 40.0, bar[1] + 10.0);
        assert_eq!(scrollbar_handle_alpha(bar, view, max_view, scroll, inside, false), 1.0);
        assert_eq!(scrollbar_handle_alpha(bar, view, max_view, scroll, outside, false), 0.85);
        assert_eq!(scrollbar_handle_alpha(bar, view, max_view, scroll, outside, true), 1.0);
    }

    /// c2567: `CalculatedStyle.ToRectangle()` (`CalculatedStyle.cs:15-18`)
    /// truncates X/Y/Width/Height toward zero — `UIImage` ScaleToFit
    /// (`UIImage.cs:86-89`), `UIVerticalSeparator.DrawSelf`
    /// (`UIVerticalSeparator.cs:26-27`) and `DrawIcon`'s `(int)` casts
    /// (`UIResourcePack.cs:111-113`).
    #[test]
    fn the_draw_rects_truncate_like_calculated_style_to_rectangle() {
        assert_eq!(trunc_rect([10.9, 20.8, 400.7, 3.9]), [10.0, 20.0, 400.0, 3.0]);
        assert_eq!(trunc_rect([-0.5, -1.2, 5.0, 5.0]), [0.0, -1.0, 5.0, 5.0]);
        let (icon, border) = ResourcePackCard::icon_rects([10.9, 20.8, 400.0, 92.0]);
        assert_eq!(icon, [14, 34, 64, 64]);
        assert_eq!(border, [10, 30, 72, 72]);
    }

    /// A08-0158: `UIElement.MouseOver` (`UIElement.cs:516-527`) bubbles from
    /// the deepest element up to `Parent`, so `UIResourcePack.MouseOver`
    /// (`UIResourcePack.cs:121-126`) lights the whole card — name/author
    /// `UIText`s, divider `UIImage` and `ContentPanel` included.
    #[test]
    fn a08_0158_card_hover_covers_the_child_rects() {
        let list = [100.0, 100.0, 400.0, 500.0];
        let card = kit::pack_card(list, 0, 4.0);
        // Bare panel strip left of the icon column.
        assert!(pack_card_hover(Vec2::new(120.0, 150.0), list, &card));
        // A card straddling the viewport edge is not hoverable from outside
        // the list (`UIElement.cs:330-358` ancestor chain).
        let short_list = [100.0, 100.0, 400.0, 30.0];
        assert!(!pack_card_hover(Vec2::new(120.0, 180.0), short_list, &card));
        // Name, author, divider and content panel all bubble MouseOver to the
        // card, so the hover colours stay on.
        let p = |x: f32, y: f32| Vec2::new(card.name_pos[0] + x, card.name_pos[1] + y);
        assert!(pack_card_hover(p(10.0, 8.0), list, &card), "name");
        assert!(
            pack_card_hover(
                Vec2::new(card.author_pos[0] + 10.0, card.author_pos[1] + 5.0),
                list,
                &card,
            ),
            "author"
        );
        assert!(
            pack_card_hover(
                Vec2::new(card.divider[0] + 20.0, card.divider[1] + 1.0),
                list,
                &card,
            ),
            "divider"
        );
        assert!(
            pack_card_hover(
                Vec2::new(card.content[0] + 20.0, card.content[1] + 5.0),
                list,
                &card,
            ),
            "content panel / buttons"
        );
        // Right of the name is still the card itself.
        assert!(pack_card_hover(p(120.0, 8.0), list, &card));
        // Outside the card / list is not hovered.
        assert!(!pack_card_hover(Vec2::new(50.0, 150.0), list, &card));
    }

    /// c23047: the pack toggle / order arrows are `GroupOptionButton`s whose
    /// `DrawSelf` plays 12 once when hover starts (`_soundedHover`,
    /// `GroupOptionButton.cs:212-223`); the info button (a `UITextPanel`)
    /// has no DrawSelf latch.
    #[test]
    fn the_group_button_hover_latch_ticks_once_per_enter() {
        let mut latch = None;
        assert_eq!(group_hover_tick(Click::Enable(2), &mut latch), 1, "enter toggle");
        assert_eq!(group_hover_tick(Click::Enable(2), &mut latch), 0, "stay inside");
        assert_eq!(group_hover_tick(Click::OrderUp(0), &mut latch), 1, "new button");
        assert_eq!(group_hover_tick(Click::OrderDown(0), &mut latch), 1);
        assert_eq!(
            group_hover_tick(Click::Info(0), &mut latch),
            0,
            "info has no DrawSelf latch"
        );
        assert_eq!(group_hover_tick(Click::Enable(2), &mut latch), 1, "re-enter");
        assert_eq!(group_hover_tick(Click::None, &mut latch), 0);
        assert_eq!(
            group_hover_tick(Click::Disable(0), &mut latch),
            1,
            "re-enter after the card body"
        );
    }

    /// C0992 — the pack card's name and author are `UIText`s
    /// (`UIResourcePack.cs:61-72`), so their chat markup is parsed
    /// (`ChatManager.ParseMessage`, `UIText.cs:170-179`) instead of drawn
    /// literally on the selection card.
    #[test]
    fn a5_c0992_card_name_and_author_parse_chat_markup() {
        let spans = card_text_spans("[c/FF0000:Red] Pack");
        let flat: String = spans.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(flat, "Red Pack");
        assert_eq!(spans[0].color, [255, 0, 0]);
        assert!(!spans.iter().any(|s| s.text.contains("[c/")));
        let author = card_text_spans("[c/00FF00:Alice] the Author");
        let flat: String = author.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(flat, "Alice the Author");
        assert_eq!(author[0].color, [0, 255, 0]);
        assert!(!author.iter().any(|s| s.text.contains("[c/")));
        // The card draw routes both fields through the parsed span list.
        let src = include_str!("resource_packs.rs").replace("\r\n", "\n");
        let start = src.find("fn draw_pack_card(").expect("draw_pack_card");
        let card = &src[start..];
        let card = &card[..card.find("\n#[cfg(test)]\nmod ").expect("selection tests")];
        assert!(card.contains("card_text_spans(&pack.name)"));
        assert!(card.contains("card_text_spans(&author)"));
        assert!(!card.contains("border_string(r, lookups, card.name_pos"));
    }
}
