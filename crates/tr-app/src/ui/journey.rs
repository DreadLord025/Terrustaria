//! The Journey powers menu — `CreativeUI` (`GameContent/Creative/CreativeUI.cs`)
//! + `UICreativePowersMenu` (`GameContent/UI/States/UICreativePowersMenu.cs`) +
//! `UICreativeInfiniteItemsDisplay` (`GameContent/UI/Elements/`), drawn as
//! static chrome over the open inventory (W4-c24).
//!
//! Phase 1: the toggle button, the main power strip's category buttons, the
//! research page (the 170x170 sacrifice panel, the cog trio, the piston strip,
//! the sacrifice slot, the progress text and the Research confirm button) and
//! the sacrifice animation. Phase 2 adds the duplication grid; Phase 3 the
//! time/weather/personal strips and the power toggles.
//!
//! Geometry: children are laid out against their parent's *inner* dimensions
//! (`UIElement.cs:287` `Recalculate`), the `ui::crafting` convention.

use glam::Vec2;
use tr_render::{SheetRect, SpriteRenderer};

use super::color;
use super::in_rect;
use super::panel;
use super::slot;
use super::text::{draw_border_string, draw_border_string_shadow, hud_text_width, BorderFont};
use super::uistate::draw_spliced_panel;
use crate::assets;
use crate::craft_filter::FilterBoard;
use crate::creative::{CreativePowers, PowerId};
use crate::item::{ItemSlot, EMPTY_SLOT};
use crate::research::ResearchTracker;

/// `UICreativePowersMenu.OpenMainSubCategory` (`UICreativePowersMenu.cs:29-38`).
/// The discriminants are the C#'s (`None 0, InfiniteItems 1, ResearchWindow 2,
/// Time 3, Weather 4, EnemyStrengthSlider 5, PersonalPowers 6`).
pub const CATEGORY_NONE: u8 = 0;
pub const CATEGORY_DUPLICATION: u8 = 1;
pub const CATEGORY_RESEARCH: u8 = 2;
pub const CATEGORY_TIME: u8 = 3;
pub const CATEGORY_WEATHER: u8 = 4;
pub const CATEGORY_DIFFICULTY: u8 = 5;
pub const CATEGORY_PERSONAL: u8 = 6;

/// `Main.inventoryScale` while the duplication grid draws
/// (`UIDynamicItemCollection.cs:40`: `3465f / 4095f`).
pub const GRID_SCALE: f32 = 3465.0 / 4095.0;
/// `Main.inventoryScale` with the inventory open (`Main.cs:41026` family) —
/// the sacrifice slot's draw scale (`UIItemSlot.cs:37`).
pub const INVENTORY_SCALE: f32 = 0.85;

/// One `CreativeSacrificeParticle` (`Graphics/Renderers/
/// CreativeSacrificeParticle.cs:29-50`): the piston spark. `_scale` starts at
/// 0.6 (`:38`) and shrinks by `ScaleOffsetPerFrame = -1/60`
/// (`UICreativeInfiniteItemsDisplay.cs:362`); the particle dies at scale <= 0
/// (`StopWhenBelowXScale = 0`, `:36`, `:46-49`).
#[derive(Clone, Copy, Debug)]
pub struct Spark {
    pub pos: [f32; 2],
    pub vel: [f32; 2],
    pub scale: f32,
}

/// The menu's live state — `CreativeUI`'s fields plus
/// `UICreativePowersMenu`'s `MenuTree.CurrentOption`s and
/// `UICreativeInfiniteItemsDisplay`'s animation state. Owned by `App`.
#[derive(Clone, Debug)]
pub struct JourneyMenu {
    /// `CreativeUI.Enabled` (`CreativeUI.cs:45`).
    pub enabled: bool,
    /// `_mainCategory.CurrentOption` (`UICreativePowersMenu.cs:75`).
    pub category: u8,
    /// `_timeCategory.CurrentOption` (`:79`): 0 none, 1 the rate slider.
    pub time_sub: u8,
    /// `_weatherCategory.CurrentOption` (`:77`): 0 none, 1 wind, 2 rain.
    pub weather_sub: u8,
    /// `_personalCategory.CurrentOption` (`:81`): 0 none, 1 spawn rate.
    pub personal_sub: u8,
    /// `CreativeUI._itemSlotsForUI[0]` (`CreativeUI.cs:37`) — the sacrifice
    /// slot's item (`ItemSlotIndexes_SacrificeItem = 0`, `:27`).
    pub sacrifice: ItemSlot,
    /// `_sacrificeAnimationTimeLeft` (`UICreativeInfiniteItemsDisplay.cs:61`):
    /// 60 at `BeginSacrificeAnimation` (`:482-485`), decremented per UI update
    /// (`:487-493`).
    pub anim_left: i32,
    /// `_researchComplete` (`:63`): the completion chime's latch (`:366-370`).
    pub research_complete: bool,
    /// The cog trio's rotations (`_sacrificeCogsSmall/Medium/Big`, `:49-53`):
    /// each pair's first cog carries +rot, the second -rot
    /// (`OffsetRotationsForCogs`, `:375-379`).
    pub cog_rot: [f32; 3],
    /// `_lastItemIdSacrificed/_lastItemAmountWeHad/_lastItemAmountWeNeededTotal`
    /// (`:67-71`, `RememberItemSacrifice` `:468-473`).
    pub remembered: (u16, i32, i32),
    /// `_pistonParticleSystem`'s particles (`:57`, `:351-364`).
    pub sparks: Vec<Spark>,
    /// The duplication page's `EntryFilterer` — the same eleven
    /// `ItemFilters` in the same order as `NewCraftingUI`
    /// (`UICreativeInfiniteItemsDisplay.cs:78-94`), so the crafting port's
    /// [`FilterBoard`] is the shared seam.
    pub filters: FilterBoard,
    /// The duplication list's `UIScrollbar._viewPosition`, in px.
    pub scroll: f32,
    /// `UIScrollbar._isDragging`'s `_dragYOffset` (`UIScrollbar.cs:131-135`).
    pub scroll_drag: Option<f32>,
    /// `Main.CreativeMenuMouseOver` (`CreativeUI.cs:171`'s
    /// `DoStatefulTickSound` latch).
    pub toggle_hovered: bool,
    /// `GroupOptionButton._soundedHover` (`GroupOptionButton.cs:40,212-223`)
    /// collapsed to one latch: the strip-global button id last hovered
    /// (-1 none). Only one button can be hovered at a time.
    pub hovered_button: i32,
    /// `ModifyTimeRate._sliderCurrentValueCache` (`CreativePowers.cs:873`):
    /// the raw [0,1] slider value; the derived 1..24 rate lives in
    /// `CreativePowers` (`PowerId::TimeRate`). The `-1.0` default marks "not
    /// dragged yet": the draw reads the exact persisted/network raw cache
    /// (`CreativePowers::slider_cache`) until the first drag (I10-5/A08-0131),
    /// then tracks the pointer value here.
    pub time_rate_cache: f32,
    /// `ModifyWindDirectionAndStrength._currentTargetValue`
    /// (`CreativePowers.cs:554,614-620`): the raw [0,1] slider cache the wind
    /// slider last committed via `SetValueKeyboard`/`SetValueKeyboardForced`
    /// (starts at 0 like the C# field; net broadcasts do not touch it). The
    /// drag guard compares the pointer cache against this, not the live
    /// `Wind.speed_target` that the natural target walk drifts. A08-0223.
    pub wind_cache: f32,
    /// `ModifyWindDirectionAndStrength._sliderCurrentValueCache` — the port
    /// keeps no draw cache: `GetSliderValueInner` reads the LIVE wind target
    /// (`CreativePowers.cs:1193-1196`), so the draw derives the position
    /// from `Wind.speed_target` per frame (the walk moves it under the
    /// slider, exactly like the C#).
    /// `ModifyRainPower._sliderCurrentValueCache` — same: the slider reads
    /// the live `Main.cloudAlpha` (`:1332-1335`), so the draw derives from
    /// `Rain.cloud_alpha()`.
    /// `DifficultySliderPower._sliderCurrentValueCache` (`:1014`): the raw
    /// [0,1] cache; the derived strength lives in `CreativePowers`
    /// (`PowerId::Difficulty`). The C# reads the cache back (`GetSliderValue
    /// Inner` is not overridden); the `-1.0` default marks "not dragged yet",
    /// so the draw reads the exact persisted/network raw cache
    /// (`CreativePowers::slider_cache`) until the first drag (A08-0131), then
    /// tracks the pointer value here.
    pub difficulty_cache: f32,
    /// `SpawnRateSliderPerPlayerPower._sliderCurrentValueCache` (`:1580`'s
    /// default 0.5): the raw [0,1] cache, mirrored in `CreativePowers`
    /// (`PowerId::SpawnRate`) for the sim.
    pub spawn_rate_cache: f32,
    /// `UISearchBar.actualContents` (`UISearchBar.cs:17`) — the duplication
    /// search box's text (`UIWrappedSearchBar._searchString`, `:32`).
    /// Empty = the "Name:" placeholder (`UI.PlayerNameSlot`).
    pub search: String,
    /// `UISearchBar.IsWritingText` (`:25`): the box takes keyboard input
    /// (`Main.GetInputText`, `Main.cs:20010-20121` — the port's chat-style
    /// `event.text` seam, `app/loop.rs`).
    pub search_writing: bool,
    /// `UITextBox._frameCount` (`UITextBox.cs:87-107`): the blink phase of the
    /// input caret, advanced while `ShowInputTicker` is on. `% 40 <= 20` draws.
    pub caret_frames: u32,
    /// The hovered filter tab's index for the `button_OnMouseOver` sound edge
    /// (`UICreativeItemsInfiniteFilteringOptions.cs:75-78`); -1 none.
    pub hovered_filter: i32,
    /// `UIImageButton.MouseOver`'s sound-12 edge (`UIImageButton.cs:58-62`) for
    /// the duplication search's magnifier / cancel buttons.
    pub search_button_hovered: bool,
    pub search_cancel_hovered: bool,
    /// The hovered slider label (0/1/2) for the `Button_OnMouseOver` sound edge
    /// (`CreativePowers.cs:953-957`); -1 none. Only one slider is open at a time.
    pub hovered_slider_label: i32,
    /// The Research page's confirm panel hover (`FadedMouseOver`,
    /// `UICreativeInfiniteItemsDisplay.cs:282,297-301`): sound 12 on the ENTER
    /// edge only (the out edge is silent). W6-UI-CRAFT.
    pub confirm_hovered: bool,
    /// The hovered difficulty-indication icon (0..3, -1 none)
    /// (`DifficultySliderPower.AddIndication`'s `Button_OnMouseOver` /
    /// `Button_OnMouseOut`, `CreativePowers.cs:1083-1104`): sound 12 on BOTH
    /// edges. W6-UI-CRAFT.
    pub hovered_difficulty_icon: i32,
    /// `UIScrollbar._isHoveringOverHandle` (`UIScrollbar.cs:25,113-120`) for the
    /// duplication scrollbar's handle tint + hover sound.
    pub scroll_hover: bool,
    /// `UISliderBase.CurrentLockedSlider` (`UISliderBase.cs:13`) — the
    /// frame-to-frame drag latch of `UIVerticalSlider` (`UIVerticalSlider.cs:
    /// 41-74`): `:42-45` clears it on `!Main.mouseLeft || IgnoreMouseInterface`,
    /// `:71-74` locks the aimed (hovered) slider at the END of the frame, and
    /// `:54-70` then writes `_slideKeyboardAction(sliderValueThatWasSet)` every
    /// held frame — while locked, `usageLevel == 1` forces `flag = true`
    /// (`:119-122`), so `sliderValueThatWasSet` is the clamped mouse-Y lerp
    /// (`:135-140`) even off the bar (above => 1.0, below => 0.0).
    /// Only one slider panel is open at a time (`time_sub` / `weather_sub` /
    /// `personal_sub` / `CATEGORY_DIFFICULTY`), so a single bool replaces the C#
    /// element-identity comparison; each held-drag arm keeps its own panel
    /// guard. `false` = no press captured the slider. a13-jour-01-2.
    #[allow(dead_code)] // the held-drag arms live in `crate::app::journey_clicks`
    pub slider_lock: bool,
    /// `UIVerticalSlider._alreadyHovered` (`UIVerticalSlider.cs:27,123-134`):
    /// the bar hover-enter sound-12 latch (only one slider is mounted at once).
    pub slider_hovered: bool,
    /// `UIVerticalSlider._soundedUsage` (`UIVerticalSlider.cs:25,60-69`): the
    /// once-per-held-drag sound-12 latch; cleared when the lock/button drops.
    pub slider_sounded_usage: bool,
}

impl Default for JourneyMenu {
    fn default() -> Self {
        Self {
            enabled: false,
            category: CATEGORY_NONE,
            time_sub: 0,
            weather_sub: 0,
            personal_sub: 0,
            sacrifice: EMPTY_SLOT,
            anim_left: 0,
            research_complete: false,
            cog_rot: [0.0; 3],
            remembered: (0, 0, 0),
            sparks: Vec::new(),
            filters: FilterBoard::default(),
            scroll: 0.0,
            scroll_drag: None,
            toggle_hovered: false,
            hovered_button: -1,
            time_rate_cache: -1.0,
            wind_cache: 0.0,
            difficulty_cache: -1.0,
            spawn_rate_cache: 0.5,
            search: String::new(),
            search_writing: false,
            caret_frames: 0,
            hovered_filter: -1,
            search_button_hovered: false,
            search_cancel_hovered: false,
            hovered_slider_label: -1,
            confirm_hovered: false,
            hovered_difficulty_icon: -1,
            scroll_hover: false,
            slider_lock: false,
            slider_hovered: false,
            slider_sounded_usage: false,
        }
    }
}

/// Every static rectangle of the menu, derived from `screen` exactly as the
/// `UIElement` layout pass does (`UIElement.cs:306-322`). Kept pure for tests.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    /// The toggle button (`CreativeUI.cs:104,146-151`): at (28, 267), the
    /// `Journey_Toggle` sheet's own size; +52*inventoryScale on X when
    /// `screenHeight < 650 && Enabled` (`:108-111`).
    pub toggle: [f32; 4],
    /// `UICreativePowersMenu._container` (`:106-113`): Top 270,
    /// Height (-270-20, 1), full width.
    pub container: [f32; 4],
    /// The main power strip (`PowerStripUIElement.cs:17-29`): 48 wide,
    /// 44*n+4 tall, Left 20, VAlign 0.5 (`UICreativePowersMenu.cs:115-120`).
    pub main_strip: [f32; 4],
    /// `_infiniteItemsWindow` (`UICreativePowersMenu.cs:151-158`): Left 80,
    /// Width 480, Height (-88, 1), VAlign 0.5.
    pub window: [f32; 4],
    /// The research page's 170x170 panel
    /// (`UICreativeInfiniteItemsDisplay.cs:209-214`), VAlign 0.5, HAlign 0.
    pub research_panel: [f32; 4],
    /// The cog container (`:310-317`): 280x170 at the window's left.
    pub cogs_box: [f32; 4],
    /// The `Research_Slots` plate (`:221-227`): centred, Top -20.
    pub plate: [f32; 4],
    /// The `Research_FramedPistons` frame (`:229-239`): its own sheet frame
    /// (124x114 as shipped), centred in the panel's inner rect, Top -20.
    pub piston: [f32; 4],
    /// The sacrifice slot's 48x48 element box (`UIItemSlot.cs:20-21`,
    /// `UICreativeInfiniteItemsDisplay.cs:248-254`): centred in the plate,
    /// Top -15.
    pub slot: [f32; 4],
    /// The `ItemSlot.Draw` origin (`UIItemSlot.cs:37`): the element's centre
    /// minus (52,52)*0.5*inventoryScale.
    pub slot_draw: [f32; 2],
    /// The Research confirm button (`:265-273`): 124x30, HAlign 0.5,
    /// VAlign 1 inside the panel's inner rect.
    pub confirm: [f32; 4],
    /// The duplication page's background panel (`:167`, `:158-163`):
    /// Width fill, Height (-38, 1), Top 38.
    pub dup_panel: [f32; 4],
    /// The panel's inner rect (padding 12, `UIPanel.cs:32`).
    pub dup_inner: [f32; 4],
    /// The duplication `UIList` (`:179-185`): W (-25,1), H (-28,1),
    /// VAlign 1, HAlign 0.
    pub list: [f32; 4],
    /// The duplication `UIScrollbar` (`:187-194`): W 20, H (-28-8,1),
    /// Top -4, VAlign 1, HAlign 1.
    pub scrollbar: [f32; 4],
    /// The duplication filter strip (`:198-201`,
    /// `UICreativeItemsInfiniteFilteringOptions.cs:40-44`): Left 20, Top 4,
    /// 440x40 on the window.
    pub filter_strip: [f32; 4],
}

/// The main strip's button count (`CreateMainPowerStrip`,
/// `UICreativePowersMenu.cs:163-209`): duplication, research, time, weather,
/// personal, StopBiomeSpread, the difficulty-slider subcategory button.
pub const MAIN_BUTTONS: usize = 7;

/// `PowerStripUIElement`'s own rect (`PowerStripUIElement.cs:17-29`):
/// width 40+4*2, height 40*n + 4*(1+n), at `left`, vertically centred in
/// `container`.
pub fn strip_rect(container: [f32; 4], left: f32, count: usize) -> [f32; 4] {
    let w = 40.0 + 4.0 * 2.0;
    let h = 40.0 * count as f32 + 4.0 * (1 + count) as f32;
    [
        container[0] + left,
        container[1] + (container[3] - h) * 0.5,
        w,
        h,
    ]
}

/// The `i`-th button of a strip (`PowerStripUIElement.cs:34-40`): HAlign 0.5
/// (the 4 px side margin), Top 4 + 44*i, 40x40.
pub fn strip_button(strip: [f32; 4], i: usize) -> [f32; 4] {
    [strip[0] + 4.0, strip[1] + 4.0 + 44.0 * i as f32, 40.0, 40.0]
}

/// The layout at `screen`. `toggle_size`/`plate_size` are the sheets' own
/// sizes (`UIImage` resizes to the texture, `UIImage.cs:52-56`); the
/// fallbacks are the retail sizes (the toggle 36x36, the plate 74x74).
pub fn layout(
    screen: Vec2,
    enabled: bool,
    toggle_size: [f32; 2],
    plate_size: [f32; 2],
    piston_size: [f32; 2],
) -> Layout {
    // `CreativeUI.Draw` (`:104-112`): location (28, 267), shifted right by
    // 52*inventoryScale on a short screen while the menu is open.
    let mut tx = 28.0;
    if screen.y < 650.0 && enabled {
        tx += 52.0 * INVENTORY_SCALE;
    }
    let toggle = [tx, 267.0, toggle_size[0], toggle_size[1]];

    // `_container` (`UICreativePowersMenu.cs:104-113`): num = 270, num2 = 20.
    let container = [0.0, 270.0, screen.x, screen.y - 270.0 - 20.0];
    let main_strip = strip_rect(container, 20.0, MAIN_BUTTONS);

    // `_infiniteItemsWindow` (`:151-158`): Left 80, W 480, H (-88,1),
    // VAlign 0.5 — the window's top lands at container.top + 44.
    let win_h = container[3] - 88.0;
    let window = [80.0, container[1] + 44.0, 480.0, win_h];

    // The research panel (`UICreativeInfiniteItemsDisplay.cs:209-214`):
    // 170x170, VAlign 0.5, HAlign 0 (the window's left), Top default.
    let research_panel = [
        window[0],
        window[1] + (win_h - 170.0) * 0.5,
        170.0,
        170.0,
    ];
    // The cog container (`:310-317`): 280x170, appended to the *panel* with no
    // HAlign, so its X is the panel's inner X (panel + 12); VAlign .5 with a
    // 170 px height in the 146 px inner rect cancels the 12 px inset on Y.
    let cogs_box = [research_panel[0] + 12.0, research_panel[1], 280.0, 170.0];
    // The plate (`:221-227`): HAlign/VAlign 0.5, Top -20 in the panel
    // (padding 0 — the plate is a UIImage child of the *panel*, whose inner
    // rect is inset 12: `UIPanel.cs:32`).
    let rp_inner = [
        research_panel[0] + 12.0,
        research_panel[1] + 12.0,
        146.0,
        146.0,
    ];
    let plate = [
        rp_inner[0] + (146.0 - plate_size[0]) * 0.5,
        rp_inner[1] + (146.0 - plate_size[1]) * 0.5 - 20.0,
        plate_size[0],
        plate_size[1],
    ];
    // The piston frame (`:229-239`): a UIImageFramed centred in the same inner
    // rect with Top -20, but sized by its OWN frame — the port used the plate's
    // top-left before, which skewed the arms/particles by the size delta.
    let piston = [
        rp_inner[0] + (146.0 - piston_size[0]) * 0.5,
        rp_inner[1] + (146.0 - piston_size[1]) * 0.5 - 20.0,
        piston_size[0],
        piston_size[1],
    ];
    // The slot element (`:248-254`): 48x48 (`UIItemSlot.cs:20-21`), centred
    // in the plate (a UIImage, padding 0), Top -15.
    let slot_box = [
        plate[0] + (plate[2] - 48.0) * 0.5,
        plate[1] + (plate[3] - 48.0) * 0.5 - 15.0,
        48.0,
        48.0,
    ];
    // `UIItemSlot.DrawSelf` (`:37`): centre + (52,52)*-0.5*inventoryScale.
    let slot_draw = [
        slot_box[0] + 24.0 - 26.0 * INVENTORY_SCALE,
        slot_box[1] + 24.0 - 26.0 * INVENTORY_SCALE,
    ];
    // The confirm button (`:265-273`): 124x30, HAlign 0.5, VAlign 1, Top 0.
    let confirm = [
        rp_inner[0] + (146.0 - 124.0) * 0.5,
        rp_inner[1] + 146.0 - 30.0,
        124.0,
        30.0,
    ];

    // The duplication panel (`:167`, `:158-163`): fill width, H (-38,1),
    // Top 38; padding 12.
    let dup_panel = [window[0], window[1] + 38.0, 480.0, win_h - 38.0];
    let dup_inner = [
        dup_panel[0] + 12.0,
        dup_panel[1] + 12.0,
        dup_panel[2] - 24.0,
        dup_panel[3] - 24.0,
    ];
    // The list (`:179-185`): W (-25,1), H (-28,1), VAlign 1, HAlign 0.
    let list = [
        dup_inner[0],
        dup_inner[1] + 28.0,
        dup_inner[2] - 25.0,
        dup_inner[3] - 28.0,
    ];
    // The scrollbar (`:187-194`): num = 4, H (-28-8,1), Top -4, VAlign 1,
    // HAlign 1.
    let scrollbar = [
        dup_inner[0] + dup_inner[2] - 20.0,
        dup_inner[1] + 36.0 - 4.0,
        20.0,
        dup_inner[3] - 36.0,
    ];
    // The filter strip (`:198-201`): Left 20 on the window, Top 4,
    // 40*11 wide, 40 tall.
    let filter_strip = [window[0] + 20.0, window[1] + 4.0, 440.0, 40.0];

    Layout {
        toggle,
        container,
        main_strip,
        window,
        research_panel,
        cogs_box,
        plate,
        piston,
        slot: slot_box,
        slot_draw,
        confirm,
        dup_panel,
        dup_inner,
        list,
        scrollbar,
        filter_strip,
    }
}

/// True when `mouse` is over any Journey powers chrome that the C# marks
/// `Main.LocalPlayer.mouseInterface` while hovered, so a click on plain panel
/// background is consumed instead of mining/using/placing behind the menu
/// (`UICreativeInfiniteItemsDisplay.Hover_OnUpdate` `:131-137`, the strips'
/// shared `_hovered` latch `UICreativePowersMenu.cs:247-263`, and each slider
/// panel's `CreativePowersHelper.UpdateUseMouseInterface`
/// `CreativePowersHelper.cs:186-192`). Mirrors the drawn blocking rects (B1).
pub(crate) fn mouse_over_chrome(l: &Layout, m: &JourneyMenu, mouse: Vec2) -> bool {
    // The toggle button's `DrawToggleButton` hover (`CreativeUI.cs:153-170`)
    // sets `mouseInterface` like the panels below.
    if in_rect(mouse, l.toggle) {
        return true;
    }
    // The main category strip is always drawn while the menu is open
    // (`CreateMainPowerStrip`, `UICreativePowersMenu.cs:163-209`).
    if in_rect(mouse, l.main_strip) {
        return true;
    }
    match m.category {
        // The research page blocks only on its 170x170 sacrifice panel: the
        // Hover handlers are attached to that UIPanel alone
        // (`UICreativeInfiniteItemsDisplay.cs:209-217`) and
        // `UICreativeInfiniteItemsDisplay_OnUpdate` appends no other rect on
        // this page (`:548-551`), so the rest of the 480-px window is inert.
        CATEGORY_RESEARCH => in_rect(mouse, l.research_panel),
        // The duplication page blocks on its background panel (`:167-171`)
        // and on the filter strip, which overhangs the panel's top
        // (`UICreativeItemsInfiniteFilteringOptions.cs:40-44`).
        CATEGORY_DUPLICATION => in_rect(mouse, l.dup_panel) || in_rect(mouse, l.filter_strip),
        CATEGORY_TIME => {
            in_rect(mouse, time_strip(l))
                || (m.time_sub == 1 && in_rect(mouse, time_slider_panel(l)))
        }
        CATEGORY_WEATHER => {
            in_rect(mouse, weather_strip(l))
                || (m.weather_sub != 0 && in_rect(mouse, weather_slider_panel(l)))
        }
        CATEGORY_PERSONAL => {
            in_rect(mouse, personal_strip(l))
                || (m.personal_sub == 1 && in_rect(mouse, spawn_slider_panel(l)))
        }
        // The difficulty slider is the main strip's depth-1 subcategory
        // (`EnemyStrengthSlider`, `UICreativePowersMenu.cs:205`).
        5 => in_rect(mouse, difficulty_slider_panel(l)),
        _ => false,
    }
}

/// The sheet sizes the layout needs, with the retail fallbacks.
pub fn sheet_sizes(lookups: &assets::Lookups) -> ([f32; 2], [f32; 2], [f32; 2]) {
    let size = |s: Option<SheetRect>, dw: f32, dh: f32| {
        s.map_or([dw, dh], |s| [s.width as f32, s.height as f32])
    };
    (
        size(lookups.ui_journey_toggle, 36.0, 36.0),
        size(lookups.ui_research_slots, 74.0, 74.0),
        // `Research_FramedPistons` is a 1x9 strip: the frame is one row.
        lookups.ui_research_pistons.map_or([124.0, 114.0], |s| {
            [s.width as f32, s.height as f32 / 9.0]
        }),
    )
}

/// `CreativeUI.Blocked` (`CreativeUI.cs:47-65`): talking blocks; the visible
/// crafting panel unblocks; an open chest blocks. The tile-entity anchor arm
/// (`:61`) is applied by `App::journey_available` from `net_te_anchors` (the
/// port has no separate in-use TE UI element).
pub fn blocked(talk_npc: bool, chest_open: bool, crafting_open: bool) -> bool {
    if talk_npc {
        return true;
    }
    if crafting_open {
        return false;
    }
    chest_open
}

/// The main strip's `i`-th button's category option
/// (`CreateMainPowerStrip`, `UICreativePowersMenu.cs:173-207`): the buttons
/// carry options 1, 2, 3, 4, 6, then StopBiomeSpread (a toggle, no category)
/// and the difficulty slider (option 5).
pub const MAIN_OPTIONS: [u8; MAIN_BUTTONS] = [1, 2, 3, 4, 6, 0, 5];

/// The main strip's icon frames (`CreativePowersHelper.CreativePowerIconLocations`,
/// `CreativePowersHelper.cs:64-86`): ItemDuplication 0, ItemResearch 1,
/// TimeCategory 2, WeatherCategory 3, PersonalCategory 20, StopBiomeSpread 8,
/// EnemyStrengthSlider 4.
pub const MAIN_ICONS: [usize; MAIN_BUTTONS] = [0, 1, 2, 3, 20, 8, 4];

/// `ToggleCategory` (`UICreativePowersMenu.cs:301-312`): clicking the open
/// category closes it, any other click opens it.
pub fn toggle_category(current: u8, option: u8) -> u8 {
    if current == option {
        CATEGORY_NONE
    } else {
        option
    }
}

/// `descriptionText_OnUpdate` (`UICreativeInfiniteItemsDisplay.cs:404-434`):
/// the progress label. The remembered-number arms read the state AFTER the
/// non-air-cursor forget (`:409-412`); the caller applies that forget first.
/// A08-0318: delegates to `creative_display::description_text` (the caller
/// already did the forget, so the carried-cursor flag is `true` and the
/// memory copy is only read).
pub fn progress_text(
    sacrifice: &ItemSlot,
    remembered: (u16, i32, i32),
    tracker: &ResearchTracker,
) -> String {
    let mut mem = super::creative_display::SacrificeMemory {
        item_id: remembered.0 as i32,
        had: remembered.1,
        needed: remembered.2,
    };
    let (checked_id, numbers_ok, have, needed) = if sacrifice.kind == 0 {
        (0, false, 0, 0)
    } else {
        match tracker.sacrifice_numbers_raw(sacrifice.kind) {
            Some((have, needed)) => (sacrifice.kind as i32, true, have, needed as i32),
            None => (sacrifice.kind as i32, false, 0, 0),
        }
    };
    super::creative_display::description_text(true, checked_id, numbers_ok, have, needed, &mut mem)
}

/// `GetSacrificeAnimationProgress` (`UICreativeInfiniteItemsDisplay.cs:495-498`):
/// `Utils.GetLerpValue(60, 0, timeLeft, clamped)` (`Utils.cs:315-343`).
pub fn anim_progress(time_left: i32) -> f32 {
    super::creative_display::sacrifice_progress(time_left)
}

/// `UpdateVisualFrame`'s piston frame pick (`UICreativeInfiniteItemsDisplay.cs:341-346`):
/// 0 at rest, else the 8-step ladder over the progress.
pub fn piston_frame(time_left: i32) -> usize {
    super::creative_display::piston_frame_y(anim_progress(time_left), time_left != 0) as usize
}

/// `UpdateVisualFrame`'s cog step (`UICreativeInfiniteItemsDisplay.cs:330-340`):
/// `num = 0.05 * (1 + lerp^2 * 2)` with `lerp = GetLerpValue(1, 0.7, progress,
/// clamped)`; small += 2*num, medium += 1.1428572*num, big -= num.
pub fn cog_step(time_left: i32) -> [f32; 3] {
    super::creative_display::cog_rotation_offsets(anim_progress(time_left))
}

/// One UI update of the research animation, the
/// `UICreativeInfiniteItemsDisplay_OnUpdate` tail (`:505-529`) +
/// `sacrificeWindow_OnUpdate`/`UpdateVisualFrame` (`:325-373`). The cog spin
/// and the piston/spark half run only while the research page shows (the
/// sacrifice container is only in the tree then, `:520-527`); the timer
/// decrements only while the display window is mounted (duplication/research
/// pages). `play` receives the cue name at its exact site
/// (the thunk at timeLeft 56 — its `Next(1, 4)` bank pick,
/// `LegacySoundPlayer.cs:482`, draws BEFORE the 15 spark draws,
/// `UICreativeInfiniteItemsDisplay.cs:349-364`; the completion chime at 40),
/// so the caller's RNG interleave matches the C#'s. `rng` is the
/// bare-`Main.rand` stand-in.
pub fn tick_animation(
    m: &mut JourneyMenu,
    research_page: bool,
    rng: &mut tr_core::UnifiedRandom,
    play: &mut dyn FnMut(&str),
) {
    // `UpdateSacrificeAnimation` (`:487-493`) decrements in the display's
    // `OnUpdate`; the panel child's `OnUpdate` (`:325-328`) then computes the
    // visual frame against the ALREADY-decremented timer (`UpdateVisualFrame`).
    // `RefreshElementsOrder` (`UICreativePowersMenu.cs:426-474`) only appends
    // the display (whose `OnUpdate` decrements the timer) for the duplication
    // (1) and research (2) categories; every other category removes it, so the
    // timer freezes off-page and resumes when you return (B10).
    let display_in_tree = m.category == CATEGORY_DUPLICATION || m.category == CATEGORY_RESEARCH;
    if display_in_tree {
        super::creative_display::tick_sacrifice_animation(&mut m.anim_left);
    }
    if research_page {
        // The cog rotations (`:332-340`).
        let step = cog_step(m.anim_left);
        for i in 0..3 {
            m.cog_rot[i] += step[i];
        }
        if m.anim_left != 0 {
            // A08-0318: the 63@56 / 64@40 schedule + the latch clear ride the
            // `creative_display` helper (`:375-398`).
            let (play_63, _, play_64) = super::creative_display::sacrifice_sound_events(
                m.anim_left,
                &mut m.research_complete,
            );
            if play_63 {
                // `SoundEngine.PlaySound(63)` (`:349`) — the bank pick first.
                let k = rng.next_range(1, 4);
                play(&format!("Research_{k}"));
                // 15 sparks (`:351-364`): NextVector2Circular(4,3) = unit
                // vector * (4,3) * NextFloat (`Utils.cs:1266-1269` — the
                // angle draws first, `NextVector2Unit` `:1261-1264`), the
                // positive Y flipped, then -2; accel (0, 0.1635), scale
                // offset -1/60.
                for _ in 0..super::creative_display::BURST_COUNT {
                    let angle = std::f32::consts::TAU * rng.next_float();
                    let radius = rng.next_float();
                    let (s, c) = angle.sin_cos();
                    let vx = c * 4.0 * radius;
                    let mut vy = s * 3.0 * radius;
                    if vy > 0.0 {
                        vy = -vy;
                    }
                    vy -= 2.0;
                    m.sparks.push(Spark {
                        pos: [0.0, 0.0],
                        vel: [vx, vy],
                        scale: 0.6,
                    });
                }
            }
            if play_64 {
                play("Research_0"); // `:366-370`, `SoundResearch[0]`
            }
        }
        // The spark integration (`CreativeSacrificeParticle.Update`,
        // `:41-50`): velocity += accel, position += velocity, scale -= 1/60,
        // removed at scale <= 0.
        for p in m.sparks.iter_mut() {
            p.vel[1] += super::creative_display::BURST_ACCELERATION[1];
            p.pos[0] += p.vel[0];
            p.pos[1] += p.vel[1];
            p.scale += super::creative_display::BURST_SCALE_OFFSET;
        }
        m.sparks.retain(|p| p.scale > 0.0);
    }
}

/// `StopPlayingAnimation` (`UICreativeInfiniteItemsDisplay.cs:460-466`).
pub fn stop_animation(m: &mut JourneyMenu) {
    m.remembered = (0, 0, 0);
    m.anim_left = 0;
    m.sparks.clear();
    // `UpdateVisualFrame()`'s tail (`:460-466`): at `timeLeft == 0` it still
    // advances the cog trio once (`:330-340`: `GetSacrificeAnimationProgress`
    // is 1, so `GetLerpValue(1, 0.7, 1)` is 0 and `num` is the base 0.05).
    let step = cog_step(0);
    for i in 0..3 {
        m.cog_rot[i] += step[i];
    }
}

/// `CreativeUI.SacrificeItem`'s amount maths (`CreativeUI.cs:288-329`), pure:
/// `(sacrificed, done)` or `None` for `CannotSacrifice`. `needed =
/// Clamp(cap - have, 0, cap)` (`:297`); 0 needed refuses; `take = Min(needed, stack)`;
/// done when take == needed.
pub fn sacrifice_amounts(
    kind: u16,
    stack: u32,
    tracker: &ResearchTracker,
) -> Option<(u32, bool)> {
    let (have, cap) = tracker.sacrifice_numbers_raw(kind)?;
    // `Utils.Clamp(amountNeededTotal - amountWeHave, 0, amountNeededTotal)`
    // (`CreativeUI.cs:297`): the raw `int` (a negative loaded row prints as-is).
    let needed = (cap as i64 - have as i64).clamp(0, cap as i64) as u32;
    if needed == 0 {
        return None;
    }
    let take = needed.min(stack);
    Some((take, take == needed))
}

/// `SacrificeWhatYouCan` (`UICreativeInfiniteItemsDisplay.cs:441-458`) +
/// `CreativeUI.SacrificeItem` (`CreativeUI.cs:288-329`): registers the
/// sacrifice, drains the slot, starts the animation and remembers the
/// numbers. The excess-return arm (`:320-323`, `Player.GetItem`) is the
/// caller's — it needs the inventory. Returns the legacy cue ids the C#
/// plays here (none — the thunk/chime ride the animation) and whether an
/// excess stack remains for the caller to return.
pub fn sacrifice_confirm(m: &mut JourneyMenu, tracker: &mut ResearchTracker) -> bool {
    sacrifice_confirm_report(m, tracker, true).0
}

/// A09-0151 — [`sacrifice_confirm`] with `CreativeUI.SacrificeItem`'s
/// `!Main.ServerSideCharacter` local-register gate (`CreativeUI.cs:310-313`)
/// and the `(itemId, num2)` pair the App reports to the server through
/// `NetCreativeUnlocksPlayerReportModule` (`:308-309`). Returns
/// `(excess_remains, Some((taken_item_id, amount)))` when the sacrifice was
/// accepted (`register_local = false` skips the local tracker write under
/// ServerSideCharacter; the report still goes out).
pub fn sacrifice_confirm_report(
    m: &mut JourneyMenu,
    tracker: &mut ResearchTracker,
    register_local: bool,
) -> (bool, Option<(u16, u32)>) {
    let kind = m.sacrifice.kind;
    if m.sacrifice.count == 0 {
        return (false, None);
    }
    let Some((take, done)) = sacrifice_amounts(kind, m.sacrifice.count, tracker) else {
        return (false, None);
    };
    let (have, cap) = tracker.sacrifice_numbers_raw(kind).unwrap_or((0, 0));
    // `:308-313`: the net report is the caller's (`:308-309`); the local
    // register runs only outside `Main.ServerSideCharacter`.
    if register_local {
        tracker.register_sacrifice(kind, take);
    }
    m.sacrifice.count -= take;
    if m.sacrifice.count == 0 {
        m.sacrifice = EMPTY_SLOT; // `TurnToAir` (`:315-318`)
    }
    // `:447-456`: both success arms animate + remember (A08-0318: via the
    // `creative_display::sacrifice_outcome` helper).
    let result = if done {
        super::creative_display::SacrificeResult::SacrificedAndDone
    } else {
        super::creative_display::SacrificeResult::SacrificedButNotDone
    };
    let (_, complete, remembered) = super::creative_display::sacrifice_outcome(
        result,
        kind as i32,
        have,
        take as i32,
        cap as i32,
    );
    m.research_complete = complete.unwrap_or(done);
    m.anim_left = super::creative_display::SACRIFICE_ANIMATION_FRAMES;
    if let Some((id, had, needed)) = remembered {
        m.remembered = (id as u16, had, needed);
    }
    (m.sacrifice.count > 0, Some((kind, take)))
}

// ---- the duplication grid (Phase 2) ------------------------------------------

// ---- `ContentSamples.CreativeHelper` (the sorting id) -------------------------

/// `ItemGroup` values (`ContentSamples.cs:32-93`).
const GROUP_COIN: i32 = 10;
const GROUP_CRAFTING_OBJECTS: i32 = 11;
const GROUP_TORCHES: i32 = 20;
const GROUP_GLOWSTICKS: i32 = 25;
const GROUP_WOOD: i32 = 30;
const GROUP_BOMBS: i32 = 40;
const GROUP_LIFE_POTIONS: i32 = 50;
const GROUP_MANA_POTIONS: i32 = 51;
const GROUP_BUFF_POTION: i32 = 52;
const GROUP_FLASK: i32 = 53;
const GROUP_FOOD: i32 = 54;
const GROUP_CRATES: i32 = 60;
const GROUP_BOSS_BAGS: i32 = 70;
const GROUP_GOODIE_BAGS: i32 = 80;
const GROUP_ALCHEMY_PLANTS: i32 = 83;
const GROUP_ALCHEMY_SEEDS: i32 = 84;
const GROUP_DYE_MATERIAL: i32 = 87;
const GROUP_BOSS_ITEM: i32 = 90;
const GROUP_EVENT_ITEM: i32 = 91;
const GROUP_CONSUMABLE_NON_DAMAGE: i32 = 94;
const GROUP_SOLUTIONS: i32 = 95;
const GROUP_AMMO: i32 = 96;
const GROUP_CONSUMABLE_DAMAGES: i32 = 97;
const GROUP_PLACEABLE_OBJECTS: i32 = 100;
const GROUP_BLOCKS: i32 = 120;
const GROUP_WANDS: i32 = 130;
const GROUP_ROPE: i32 = 140;
const GROUP_WALLS: i32 = 150;
const GROUP_WIRING: i32 = 200;
const GROUP_PICKAXE: i32 = 500;
const GROUP_AXE: i32 = 510;
const GROUP_HAMMER: i32 = 520;
const GROUP_MELEE_WEAPON: i32 = 530;
const GROUP_RANGED_WEAPON: i32 = 540;
const GROUP_MAGIC_WEAPON: i32 = 550;
const GROUP_SUMMON_WEAPON: i32 = 560;
const GROUP_HEADGEAR: i32 = 600;
const GROUP_TORSO: i32 = 610;
const GROUP_PANTS: i32 = 620;
const GROUP_ACCESSORIES: i32 = 630;
const GROUP_HOOK: i32 = 700;
const GROUP_MOUNT: i32 = 710;
const GROUP_MINECART: i32 = 720;
const GROUP_VANITY_PET: i32 = 800;
const GROUP_GOLF: i32 = 900;
const GROUP_DYE: i32 = 910;
const GROUP_HAIR_DYE: i32 = 920;
const GROUP_PAINT: i32 = 930;
const GROUP_FISHING_RODS: i32 = 1000;
const GROUP_FISHING_QUEST_FISH: i32 = 1010;
const GROUP_FISHING_BAIT: i32 = 1020;
const GROUP_CRITTERS: i32 = 1030;
const GROUP_KEYS: i32 = 2000;
const GROUP_REMAINING_USE_ITEMS: i32 = 5000;
const GROUP_MATERIAL: i32 = 10000;
const GROUP_EVERYTHING_ELSE: i32 = 11000;

/// `CreativeHelper._manualEventItemsOrder` (`ContentSamples.cs:104`).
const MANUAL_EVENT_ITEMS: [u16; 6] = [361, 1315, 2767, 602, 1844, 1958];
/// `_manualBossSpawnItemsOrder` (`ContentSamples.cs:106-110`).
const MANUAL_BOSS_SPAWN_ITEMS: [u16; 18] = [
    43, 560, 70, 1331, 1133, 5120, 1307, 267, 3828, 4988, 5334, 544, 557, 556, 1293, 2673, 4961,
    3601,
];
/// `_manualCraftingStations` (`ContentSamples.cs:112-118`).
const MANUAL_CRAFTING_STATIONS: [u16; 34] = [
    33, 35, 716, 221, 524, 1221, 525, 1220, 3549, 398, 1120, 1430, 1551, 345, 1791, 5008, 332,
    352, 487, 995, 363, 2172, 2196, 2194, 2198, 2204, 998, 2197, 996, 4142, 2193, 2192, 2203,
    2195,
];
/// `_manualGolfItemsOrder` (`ContentSamples.cs:120-126`).
const MANUAL_GOLF_ITEMS: [u16; 39] = [
    4095, 4596, 4597, 4595, 4598, 4592, 4593, 4591, 4594, 4092, 4093, 4039, 4094, 4588, 4589,
    4587, 4590, 3989, 4242, 4243, 4244, 4245, 4246, 4247, 4248, 4249, 4250, 4251, 4252, 4253,
    4254, 4255, 4040, 4086, 4085, 4088, 4084, 4083, 4087,
];
/// `ItemID.Sets.SortingPriorityPainting` (`ItemID.cs:1158`) lives in the shared
/// generated `sortdata` table (`SORTING_PRIORITY_PAINTING`); read it there
/// rather than keeping a second copy.
fn painting_priority(t: u16) -> i32 {
    crate::sortdata::SORTING_PRIORITY_PAINTING.get(t)
}

/// `CreativeHelper.GetItemGroup` (`ContentSamples.cs:128-713`): the item's
/// creative `(Group, OrderInGroup)` pair. The duplication sorter's middle step
/// (`SortingSteps.cs:116-134`) compares Group then OrderInGroup; identical
/// pairs fall through to the alphabetical step.
fn creative_group_order(kind: u16) -> (i32, i32) {
    let d = &crate::itemdata::ITEMS[kind as usize];
    let t = kind;
    // `_manualBossSpawnItemsOrder` (`:131-136`).
    if let Some(pos) = MANUAL_BOSS_SPAWN_ITEMS.iter().position(|&x| x == t) {
        return (GROUP_BOSS_ITEM, pos as i32);
    }
    // `_manualGolfItemsOrder` (`:137-142`).
    if let Some(pos) = MANUAL_GOLF_ITEMS.iter().position(|&x| x == t) {
        return (GROUP_GOLF, pos as i32);
    }
    // `ItemID.Sets.SortingPriorityWiring` (`:143-148`).
    let wiring = crate::sortdata::SORTING_PRIORITY_WIRING.get(t);
    if wiring != -1 {
        return (GROUP_WIRING, -wiring);
    }
    if t == 3620 {
        return (GROUP_WIRING, 0);
    }
    if matches!(
        t,
        327 | 329 | 1141 | 1533 | 1537 | 1536 | 1534 | 1535 | 3092 | 3091 | 4714
    ) {
        return (GROUP_KEYS, -d.rare);
    }
    if matches!(t, 985 | 3079 | 3005 | 3080) {
        return (GROUP_ROPE, 0);
    }
    if matches!(t, 781 | 783 | 780 | 782 | 784) {
        return (GROUP_SOLUTIONS, 0);
    }
    // `ItemID.Sets.Glowsticks` (`ItemID.cs:1202`).
    if matches!(t, 282 | 286 | 3112 | 3002 | 4776 | 5643) {
        return (GROUP_GLOWSTICKS, if t == 282 { -1 } else { 0 });
    }
    if matches!(
        t,
        166 | 3115
            | 235
            | 167
            | 3547
            | 2896
            | 3196
            | 4908
            | 4909
            | 4827
            | 4826
            | 4825
            | 4423
            | 4824
    ) {
        return (GROUP_BOMBS, 0);
    }
    if d.tile == Some(376) {
        return (GROUP_CRATES, 0);
    }
    if matches!(t, 1774 | 1869 | 4345 | 3093 | 4410 | 6142) {
        return (GROUP_GOODIE_BAGS, 0);
    }
    // `ItemID.Sets.BossBag` (`ItemID.cs:1213`).
    if matches!(
        t,
        3318 | 3319
            | 3320
            | 3321
            | 3322
            | 3323
            | 3324
            | 3325
            | 3326
            | 3327
            | 3328
            | 3329
            | 3330
            | 3331
            | 3332
            | 3860
            | 3861
            | 3862
            | 4782
            | 4957
            | 5111
    ) {
        return (GROUP_BOSS_BAGS, 0);
    }
    if matches!(
        t,
        1115 | 1114 | 1110 | 1112 | 1108 | 1107 | 1116 | 1109 | 1111 | 1118 | 1117 | 1113 | 1119
    ) {
        return (GROUP_DYE_MATERIAL, 0);
    }
    if matches!(t, 3385 | 3386 | 3387 | 3388) {
        return (GROUP_DYE_MATERIAL, -1);
    }
    if d.dye != 0 {
        return (GROUP_DYE, 0);
    }
    if d.hair_dye != -1 {
        return (GROUP_HAIR_DYE, 0);
    }
    if (71..=74).contains(&t) {
        let order = match t {
            71 => 4,
            72 => 3,
            73 => 2,
            _ => 1,
        };
        return (GROUP_COIN, order);
    }
    if d.wall.is_some_and(|w| w > 0) {
        return (GROUP_WALLS, 0);
    }
    if d.tile == Some(82) {
        return (GROUP_ALCHEMY_SEEDS, 0);
    }
    if matches!(t, 315 | 313 | 316 | 318 | 314 | 2358 | 317) {
        return (GROUP_ALCHEMY_PLANTS, 0);
    }
    if let Some(ct) = d.tile {
        if matches!(ct, 30 | 321 | 322 | 157 | 158 | 208 | 159 | 253 | 311 | 635) {
            let order = if ct == 30 {
                0
            } else if ct == 311 {
                100
            } else {
                50
            };
            return (GROUP_WOOD, order);
        }
    }
    // `item.createTile >= 0` (`:255`).
    if let Some(ct) = d.tile {
        if t == 213 {
            return (GROUP_WANDS, 0);
        }
        if t == 5295 {
            return (GROUP_WANDS, 5);
        }
        if d.tile_wand >= 0 {
            return (GROUP_WANDS, 10);
        }
        if matches!(ct, 213 | 353 | 365 | 366 | 214) {
            return (GROUP_ROPE, 0);
        }
        if !tr_core::tiledata::TILE_SOLID.has(ct)
            || tr_core::tiledata::TILE_SOLID_TOP.has(ct)
            || ct == 10
        {
            if let Some(pos) = MANUAL_CRAFTING_STATIONS.iter().position(|&x| x == t) {
                return (GROUP_CRAFTING_OBJECTS, pos as i32);
            }
            if tr_core::tiledata::SET_TORCHES.has(ct) {
                return (GROUP_TORCHES, if ct == 4 && d.place_style == 0 { 5 } else { 10 });
            }
            let order = if ct == 178 {
                5
            } else if ct == 239 {
                7
            } else if matches!(
                t,
                27 | 4857 | 4852 | 4856 | 4854 | 4855 | 4853 | 4851
            ) {
                8
            } else if tr_core::tiledata::SET_PLATFORMS.has(ct) {
                if d.place_style == 0 {
                    19
                } else {
                    20
                }
            } else if ct == 18 {
                if d.place_style == 0 {
                    29
                } else {
                    30
                }
            } else if ct == 16 || ct == 134 {
                if d.place_style == 0 {
                    39
                } else {
                    40
                }
            } else if ct == 133 || ct == 17 {
                if d.place_style == 0 {
                    49
                } else {
                    50
                }
            } else if ct == 10 {
                if d.place_style == 0 {
                    59
                } else {
                    60
                }
            } else if ct == 15 {
                if d.place_style == 0 {
                    69
                } else {
                    70
                }
            } else if ct == 497 {
                72
            } else if ct == 79 {
                if d.place_style == 0 {
                    74
                } else {
                    75
                }
            } else if ct == 14 {
                if d.place_style == 0 {
                    79
                } else {
                    80
                }
            } else if ct == 469 {
                90
            } else if ct == 21 {
                if d.place_style == 0 {
                    99
                } else {
                    100
                }
            } else if ct == 467 {
                110
            } else if ct == 441 {
                120
            } else if ct == 468 {
                130
            } else {
                ct as i32 + 1000
            };
            return (GROUP_PLACEABLE_OBJECTS, order);
        }
        // The solid-block arm (`:432-476`): `TileID.Sets.Conversion.Grass`
        // (2, 23, 199, 109, 477, 492) plus the special dirt id 194.
        let mut order = if matches!(ct, 2 | 23 | 199 | 109 | 477 | 492) || t == 194 {
            5
        } else {
            10000
        };
        order = match t {
            2 => 10,
            3 => 20,
            133 => 30,
            424 => 40,
            1103 => 50,
            169 => 60,
            170 => 70,
            176 | 276 => 80,
            _ => order,
        };
        return (GROUP_BLOCKS, order);
    }
    if d.mount_type != -1 {
        let cart = crate::sortdata::MOUNT_CART.get(d.mount_type as u16);
        return (if cart { GROUP_MINECART } else { GROUP_MOUNT }, 0);
    }
    if d.bait > 0 {
        return (GROUP_FISHING_BAIT, -(d.bait as i32));
    }
    if d.make_npc > 0 {
        return (GROUP_CRITTERS, 0);
    }
    if d.fishing_pole > 1 {
        return (GROUP_FISHING_RODS, -d.fishing_pole);
    }
    if d.quest_item {
        return (GROUP_FISHING_QUEST_FISH, 0);
    }
    if (2297..=2321).contains(&t) || matches!(t, 4402 | 4401 | 2290) {
        return (GROUP_FISHING_QUEST_FISH, -d.rare);
    }
    let paint = painting_priority(t);
    if paint != -1 || d.paint > 0 || d.paint_coating > 0 {
        return (GROUP_PAINT, -paint);
    }
    if let Some(pos) = MANUAL_EVENT_ITEMS.iter().position(|&x| x == t) {
        return (GROUP_EVENT_ITEM, pos as i32);
    }
    if d.projectile.is_some_and(|p| crate::sortdata::PROJ_HOOK.get(p)) {
        return (GROUP_HOOK, 0);
    }
    if matches!(t, 2756 | 2351 | 4870 | 2350 | 2997 | 2352 | 2353) {
        return (GROUP_BUFF_POTION, 0);
    }
    if d.buff_type != 0 {
        if crate::buffs::is_well_fed(d.buff_type) {
            return (
                GROUP_FOOD,
                -d.buff_type * 10_000_000 - d.buff_time,
            );
        }
        // `BuffID.Sets.IsAFlaskBuff` (`BuffID.cs:49`).
        if (71..=79).contains(&d.buff_type) {
            return (GROUP_FLASK, 0);
        }
        if crate::buffs::is_vanity_pet(d.buff_type) || crate::buffs::is_light_pet(d.buff_type) {
            return (GROUP_VANITY_PET, 0);
        }
        if d.damage == -1 {
            return (GROUP_BUFF_POTION, 0);
        }
    }
    if d.head_slot >= 0 {
        let mut order = -(d.defense as i32) - d.rare * 1000;
        if d.vanity {
            order += 100_000;
        }
        return (GROUP_HEADGEAR, order);
    }
    if d.body_slot >= 0 {
        let mut order = -(d.defense as i32) - d.rare * 1000;
        if d.vanity {
            order += 100_000;
        }
        return (GROUP_TORSO, order);
    }
    if d.leg_slot >= 0 {
        let mut order = -(d.defense as i32) - d.rare * 1000;
        if d.vanity {
            order += 100_000;
        }
        return (GROUP_PANTS, order);
    }
    if d.accessory {
        let mut order = d.vanity as i32 - d.expert as i32;
        if (3293..=3308).contains(&t) {
            order -= 200_000;
        } else if (3309..=3314).contains(&t) {
            order -= 100_000;
        }
        order -= d.rare * 10_000;
        if d.vanity {
            order += 100_000;
        }
        return (GROUP_ACCESSORIES, order);
    }
    if d.pick > 0 {
        return (GROUP_PICKAXE, -(d.pick as i32));
    }
    if d.axe > 0 {
        return (GROUP_AXE, -(d.axe as i32));
    }
    if d.hammer > 0 {
        return (GROUP_HAMMER, -(d.hammer as i32));
    }
    if d.heal_life > 0 {
        let order = match t {
            3544 => 0,
            5496 => 1,
            499 => 2,
            188 => 3,
            28 => 4,
            _ => -d.heal_life + 1000,
        };
        return (GROUP_LIFE_POTIONS, order);
    }
    if d.heal_mana > 0 {
        return (GROUP_MANA_POTIONS, -d.heal_mana);
    }
    if d.ammo != 0 && !d.not_ammo && t != 23 && t != 75 {
        return (GROUP_AMMO, -d.ammo * 10_000 - d.damage);
    }
    if d.consumable {
        if d.damage > 0 {
            let order = if matches!(t, 422 | 423 | 3477) {
                -100_000
            } else {
                -d.damage
            };
            return (GROUP_CONSUMABLE_DAMAGES, order);
        }
        let order = if matches!(t, 4910 | 4829 | 4830) {
            10
        } else if matches!(t, 66 | 2886 | 67) {
            -10
        } else if (1874..=1905).contains(&t) {
            5
        } else {
            0
        };
        return (GROUP_CONSUMABLE_NON_DAMAGE, order);
    }
    if d.damage > 0 {
        if d.melee {
            return (GROUP_MELEE_WEAPON, -d.damage);
        }
        if d.ranged {
            return (GROUP_RANGED_WEAPON, -d.damage);
        }
        if d.magic {
            return (GROUP_MAGIC_WEAPON, -d.damage);
        }
        if d.summon {
            return (GROUP_SUMMON_WEAPON, -d.damage);
        }
    }
    let order = -d.rare;
    if d.use_style != 0 {
        return (GROUP_REMAINING_USE_ITEMS, order);
    }
    if d.material {
        return (GROUP_MATERIAL, order);
    }
    (GROUP_EVERYTHING_ELSE, order)
}

/// `UpdateContents` (`UICreativeInfiniteItemsDisplay.cs:536-549`) + the
/// sorter (`:96-102`): every kind with positive progress that passes the
/// filterer - the search filter FIRST (`EntryFilterer.FitsFilter`,
/// `EntryFilterer.cs:30-35`), then the active tab - sorted `ByUnlockStatus`
/// (newly-researched first, then fully researched - `SortingSteps.cs:91-113`),
/// then `ByCreativeSortingId`, then `Alphabetical` (`:143-146`).
pub fn grid_items(
    tracker: &ResearchTracker,
    filters: &FilterBoard,
    search: &str,
    player: Option<&crate::player::Player>,
    journey_difficulty: u8,
) -> Vec<u16> {
    grid_items_world(
        tracker,
        filters,
        search,
        player,
        journey_difficulty,
        &super::tooltip_lines2::TooltipWorld::STOCK,
    )
}

/// [`grid_items`] with the live world/session gates the duplication search's
/// tooltip scan reads (`ItemFilters.BySearch.FitsFilter` →
/// `Main.MouseText_DrawItemTooltip_GetLinesInfo`, `ItemFilters.cs:38`): the
/// caller threads the same [`TooltipWorld`] the hover tooltip uses instead of
/// `TooltipWorld::STOCK` (c22664).
pub fn grid_items_world(
    tracker: &ResearchTracker,
    filters: &FilterBoard,
    search: &str,
    player: Option<&crate::player::Player>,
    journey_difficulty: u8,
    world: &super::tooltip_lines2::TooltipWorld,
) -> Vec<u16> {
    // C# `UICreativeInfiniteItemsDisplay` keeps the sorted `_itemList`
    // (`:73`) and rebuilds it ONLY in `UpdateContents` (`:564-577`): on a
    // tracker `LastEditId` change (`:542-547`), a filter click (`:559-562`) or
    // a search edit (`:579-583`). The hover `ClearNewlyResearchedStatus`
    // (`ItemsSacrificedUnlocksTracker.cs:106-109`) removes the newly flag
    // WITHOUT bumping `LastEditId`, so the hovered cell loses its shimmer but
    // keeps its grid slot until the next rebuild (c22653). Cache the sorted
    // snapshot on the tracker under that exact rebuild key — the live player /
    // world gates are read at rebuild time only, like the C# `FitsFilter` call
    // in `UpdateContents`.
    tracker.grid_cache_get_or_build(
        (tracker.last_edit_id(), filters.active, search.to_string()),
        || {
            let mut items: Vec<u16> = tracker
                .items_with_progress()
                .filter(|&id| {
                    search_fits_world(id, search, player, journey_difficulty, tracker, world)
                        && filters.fits(id)
                })
                .collect();
            items.sort_by(|&a, &b| {
                let rank = |id: u16| {
                    (
                        !tracker.is_newly_researched(id),
                        !tracker.is_fully_researched(id),
                    )
                };
                rank(a)
                    .cmp(&rank(b))
                    .then_with(|| creative_group_order(a).cmp(&creative_group_order(b)))
                    // `Alphabetical.Compare` (`SortingSteps.cs:145-150`) is
                    // `x.Name.CompareTo(y.Name)` — culture-sensitive collation
                    // (`CompareOptions.None`). std carries no locale collation
                    // and the crate has no ICU dependency, so [`compare_culture`]
                    // approximates it; full NLS/ICU parity remains out of scope
                    // (see the note in `docs/ANALYSIS.md`).
                    .then_with(|| {
                        compare_culture(&crate::lang::item_name(a), &crate::lang::item_name(b))
                    })
            });
            items
        },
    )
}

/// `string.CompareTo`'s culture-sensitive collation (`CompareOptions.None`),
/// approximated without an ICU dependency: the primary key is the case-folded
/// name with the apostrophe/hyphen removed (a linguistic collation gives them
/// a near-zero primary weight), the secondary key is the raw names, so a
/// lower/upper-case pair of one word still orders by case. Accented letters
/// fall back to code-point order. Deliberate deviation, recorded on
/// [`grid_items`].
fn compare_culture(a: &str, b: &str) -> std::cmp::Ordering {
    let key = |s: &str| -> String {
        s.chars()
            .filter(|&c| c != '\'' && c != '-')
            .flat_map(|c| c.to_lowercase())
            .collect()
    };
    key(a).cmp(&key(b)).then_with(|| a.cmp(b))
}

/// `ItemFilters.BySearch.FitsFilter` (`ItemFilters.cs:28-48`) + the
/// `EntryFilterer.SetSearchFilter` whitespace gate (`EntryFilterer.cs:85-94`):
/// a null/whitespace search passes everything; else the item's tooltip lines
/// (`Main.MouseText_DrawItemTooltip_GetLinesInfo` at stack 1, `:34-39`) are
/// scanned case-insensitively for the substring. The port's tooltip seam is
/// `ui::tooltip::item_tooltip_lines` (the same rows, the player's layers
/// folded in); the 30-line cap is the C#'s `_toolTipLines` buffer.
pub fn search_fits(
    kind: u16,
    search: &str,
    player: Option<&crate::player::Player>,
    journey_difficulty: u8,
    tracker: &ResearchTracker,
) -> bool {
    search_fits_world(
        kind,
        search,
        player,
        journey_difficulty,
        tracker,
        &super::tooltip_lines2::TooltipWorld::STOCK,
    )
}

/// [`search_fits`] with the live world/session flags (c22664): the C#
/// `ItemFilters.BySearch.FitsFilter` (`ItemFilters.cs:38`) calls
/// `GetLinesInfo`, which reads the live `NPC.downedPlantBoss` /
/// `tenthAnniversaryWorld` / `getGoodWorld` / `SpecialSeedFeatures.Mechdusa` /
/// `player.downedDD2EventAnyDifficulty` / `expertMode` statics.
pub fn search_fits_world(
    kind: u16,
    search: &str,
    player: Option<&crate::player::Player>,
    journey_difficulty: u8,
    tracker: &ResearchTracker,
    world: &super::tooltip_lines2::TooltipWorld,
) -> bool {
    if search.trim().is_empty() {
        return true; // `SetSearchFilter`'s IsNullOrWhiteSpace arm
    }
    let Some(d) = crate::registry::get(kind) else {
        return false;
    };
    // `ItemFilters.BySearch.FitsFilter` calls
    // `Main.MouseText_DrawItemTooltip_GetLinesInfo` (`ItemFilters.cs:38`) with
    // the REAL `LocalPlayer`: the crit row subtracts
    // `LocalPlayer.inventory[LocalPlayer.selectedItem].crit`
    // (`Main.cs:21105`/`:21111`/`:21117`), the coin-gun gate reads
    // `player[myPlayer].HasItem(905)` (`:21072`, the 58-slot scan) and the
    // Psycho Knife arm reads `inventory[selectedItem].type` (`:20762`). The
    // port's `Player` carries the per-tick `held_item_kind` and
    // `carried_kinds` snapshots (`world_sim/player.rs:1444-1452`, `:2054`);
    // `has_coin_gun` scans the same 58 kind rows (`HasItem`, `Player.cs:56621-56631`).
    // The held crit is the selected slot's LIVE `Item.crit`
    // (`LocalPlayer.inventory[LocalPlayer.selectedItem].crit`), whose prefix
    // `crt` addend `Item.Prefix` already folded in (`Item.cs:581`): apply the
    // mirrored `held_item_prefix` snapshot with `prefixed_stats_of`, the same
    // seam as the hover context (`ui/mod.rs:1861-1863`).
    let held_kind = player.map_or(0, |p| p.held_item_kind);
    let held_prefix = player.map_or(0, |p| p.held_item_prefix);
    let held_crit = crate::registry::get(held_kind)
        .map_or(0, |d| crate::prefix::prefixed_stats_of(d, held_prefix).crit);
    let has_coin_gun = player.is_some_and(|p| p.carried_kinds.contains(&905));
    let lines = super::tooltip::item_tooltip_lines(
        kind,
        d,
        super::tooltip::TooltipContext {
            prefix: 0,
            stack: 1, // `entry.stack = 1` (`ItemFilters.cs:37`)
            player,
            held_crit,
            has_coin_gun,
            held_kind,
            // W4-c24c: the search entry is a fresh `new Item()` whose
            // `tooltipContext` stays -1 (`Item.cs:117`, `UICreativeItemGrid`
            // never sets it on the filter entries) — the Journey sacrifice
            // row (`Main.cs:21318`) is OUTSIDE the whitelist here, but the
            // difficulty + tracker ride for the row set's other gates.
            // (W4-f28 compose: the context rides `HoverFlags.context`, the
            // difficulty `TooltipContext.difficulty`.)
            flags: super::tooltip_lines2::HoverFlags { context: -1, ..Default::default() },
            difficulty: journey_difficulty,
            research: Some(tracker),
            // c22664: the live world/session gates (`TooltipWorld`) the
            // world-gated rows read — never the `STOCK` defaults.
            world: *world,
            // The search-entry probe draws no shop/inventory/world context
            // (a fresh `new Item()`, `ItemFilters.cs:37`).
            ..Default::default()
        },
    );
    lines
        .iter()
        .take(30) // `_tooltipMaxLines` (`:18`)
        .any(|(text, _)| contains_ordinal_ignore_case(text, search))
}

/// `string.IndexOf(needle, StringComparison.OrdinalIgnoreCase) != -1`
/// (`ItemFilters.cs:42`): ordinal, one-to-one invariant-uppercase folding.
/// This differs from `str::to_lowercase` (used by the previous port), whose
/// Unicode expansions are not the relation `OrdinalIgnoreCase` defines.
fn contains_ordinal_ignore_case(haystack: &str, needle: &str) -> bool {
    let needle: Vec<char> = needle.chars().map(fold_invariant).collect();
    if needle.is_empty() {
        return true;
    }
    let hay: Vec<char> = haystack.chars().map(fold_invariant).collect();
    hay.windows(needle.len()).any(|w| w == needle.as_slice())
}

/// `char.ToUpperInvariant` (`OrdinalIgnoreCase`'s per-char fold): a strict
/// one-to-one map, so a character whose uppercase form expands to several
/// scalars ('ß' -> "SS") is left unchanged instead of keeping the first.
fn fold_invariant(c: char) -> char {
    let mut upper = c.to_uppercase();
    match (upper.next(), upper.next()) {
        (Some(one), None) => one,
        _ => c,
    }
}

/// `UIDynamicItemCollection.UpdateSize` (`UIDynamicItemCollection.cs:160-165`):
/// `_itemsPerLine = Width / 44` (integer), the grid's MinHeight 44*rows.
pub fn grid_cols(list: [f32; 4]) -> usize {
    ((list[2] as i32 / 44) as usize).max(1)
}

/// The grid's total height (`UpdateSize`'s `44 * ceil(count / cols)`).
pub fn grid_height(count: usize, cols: usize) -> f32 {
    44.0 * (count as f32 / cols as f32).ceil()
}

/// `UIScrollbar.SetView`'s clamp (`UIScrollbar.cs:72-78`) as the list
/// reapplies it on **every** draw: `UIList.DrawSelf` (`UIList.cs:177-184`)
/// runs `Recalculate` (`:101-105`) → `UpdateScrollbar` (`:130-137`) →
/// `SetView(innerHeight, innerListHeight)`, which keeps `_viewPosition` in
/// `[0, max(0, maxViewSize - viewSize)]`. K7-2: a filter tab or a search edit
/// can shrink the list without a wheel/drag, so the effective scroll must be
/// derived, never read raw.
pub fn effective_scroll(count: usize, list: [f32; 4], scroll: f32) -> f32 {
    let cols = grid_cols(list);
    let view = list[3];
    let max_view = grid_height(count, cols).max(view);
    scroll.clamp(0.0, (max_view - view).max(0.0))
}

/// The `i`-th cell (`GetItemSlotHitbox`, `UIDynamicItemCollection.cs:75-79` +
/// `GetGridParameters` `:81-97`): 44x44, the row lattice centred on the list
/// (`startX = center.X - 44*cols/2`), scrolled by `scroll` px.
pub fn grid_cell(list: [f32; 4], scroll: f32, i: usize) -> [f32; 4] {
    let cols = grid_cols(list);
    let center_x = (list[0] + list[2] * 0.5) as i32 as f32;
    let start_x = center_x - (44 * cols) as f32 * 0.5;
    let col = (i % cols) as f32;
    let row = (i / cols) as f32;
    [start_x + col * 44.0, list[1] - scroll + row * 44.0, 44.0, 44.0]
}

/// The hovered grid index, clipped to the list's scissor
/// (`UIList.OverflowHidden`, `UIList.cs:59`).
pub fn grid_hit(list: [f32; 4], scroll: f32, count: usize, mouse: Vec2) -> Option<usize> {
    if !in_rect(mouse, list) {
        return None;
    }
    (0..count).find(|&i| in_rect(mouse, grid_cell(list, scroll, i)))
}

/// `UICreativeItemGrid.DrawSlot`'s context pick (`UICreativeItemGrid.cs:21`):
/// 29 fully researched, 34 partial — the `creative_items` helper.
pub fn grid_context(tracker: &ResearchTracker, kind: u16) -> i32 {
    super::creative_items::slot_context(tracker.is_fully_researched(kind))
}

/// `ItemSlot.Draw`'s context tints (`ItemSlot.cs:2253-2259`): 29
/// `(53,69,127,255)`, 34 `(25,44,65,180) * 0.9f` — both on
/// `Inventory_Back18`.
pub fn grid_tint(context: i32) -> [f32; 4] {
    if context == 29 {
        color::tint([53, 69, 127, 255])
    } else {
        color::tint(color::mul([25, 44, 65, 180], 0.9))
    }
}

// ---- drawing ------------------------------------------------------------------

/// Pushes one sprite cut out of `sheet` by `src` (the sheet's own pixels) at
/// `dst` — the `ui::crafting` helper shape.
fn push_sheet_rect(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    sheet: Option<&SheetRect>,
    dst: [f32; 4],
    src: [f32; 4],
    tint: [f32; 4],
) {
    let Some(sheet) = sheet else { return };
    if dst[2] <= 0.0 || dst[3] <= 0.0 {
        return;
    }
    let (aw, ah) = (lookups.atlas_size.0 as f32, lookups.atlas_size.1 as f32);
    let x0 = sheet.x as f32 + src[0];
    let y0 = sheet.y as f32 + src[1];
    let uv = [x0 / aw, y0 / ah, (x0 + src[2]) / aw, (y0 + src[3]) / ah];
    r.push_ui_sprite([dst[0], dst[1]], [dst[2], dst[3]], uv, tint);
}

/// `UIText.InternalSetText` (`UIText.cs:181-188`) — a non-wrapped `UIText`
/// forces `_textSize.Y = (large ? 32f : 16f) * _textScale` (the labels here
/// are all small), NOT the measured `MouseText` line spacing (29 px): the
/// element's `MinHeight` / VAlign box is that fixed height, so centring and
/// HAlign-1 anchors use it. A wrapped `UIText` adds
/// `WrappedTextBottomPadding * scale` (`:183`), unused by these labels.
fn ui_text_height(scale: f32) -> f32 {
    16.0 * scale
}

/// `UIText.DrawSelf`'s shadowed label (`UIText.cs:138,158`): the draw origin
/// shifts up 2*scale, the shadow spreads 1.5 in four directions.
fn ui_text(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    x: f32,
    y: f32,
    scale: f32,
    tint: [f32; 4],
    text: &str,
) {
    draw_border_string(
        r,
        lookups,
        BorderFont::Ui,
        x,
        y - 2.0 * scale,
        scale,
        &[[-1.5, 0.0], [1.5, 0.0], [0.0, -1.5], [0.0, 1.5]],
        tint,
        text,
    );
}

/// [`ui_text`] with `UIText.ShadowColor` swapped (`UIText.cs:138,158`) — the
/// creative sliders recolour it to `Main.OurFavoriteColor` on hover.
#[allow(clippy::too_many_arguments)]
fn ui_text_shadow(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    x: f32,
    y: f32,
    scale: f32,
    shadow: [f32; 4],
    tint: [f32; 4],
    text: &str,
) {
    draw_border_string_shadow(
        r,
        lookups,
        BorderFont::Ui,
        x,
        y - 2.0 * scale,
        scale,
        &[[-1.5, 0.0], [1.5, 0.0], [0.0, -1.5], [0.0, 1.5]],
        shadow,
        tint,
        text,
    );
}

/// The creative-power icon's tint. The C# appends the icon as a
/// `UIImageFramed` **child** (`CreativePowersHelper.GetIconImage`,
/// `CreativePowersHelper.cs:74-85`) whose `Color` stays `Color.White`
/// (`UIImageFramed.cs:14-22`) and whose `DrawSelf` draws exactly that colour
/// (`:45-48`). The button ctor is passed `iconTexturePath: null`
/// (`CreativePowersHelper.cs:89,101,112`), so `GroupOptionButton._iconTexture`
/// is null and the `Lerp(color, White, 0.7) * opacity` tint arm
/// (`GroupOptionButton.cs:242-250`) never runs. K7-1: the icon is always white,
/// independent of hover/selected.
pub fn power_icon_tint(_hovered: bool, _selected: bool) -> [f32; 4] {
    [1.0; 4]
}

/// `GroupOptionButton.DrawSelf` (`GroupOptionButton.cs:210-251`) for the
/// creative buttons: the spliced `PanelGrayscale` base
/// (`Lerp(Black, color, FadeFromBlack=1) * opacity`), no selected highlight
/// (`ShowHighlightWhenSelected = false`, `CreativePowersHelper.cs:92,104,115`),
/// the `CategoryPanelBorder` hover frame, then the icon child
/// (`GetIconImage`, `CreativePowersHelper.cs:74-85`: MarginLeft/Top 4,
/// HAlign 1, VAlign 0.5; always `Color.White` — [`power_icon_tint`], K7-1).
#[allow(clippy::too_many_arguments)]
fn draw_power_button(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    rect: [f32; 4],
    icon: usize,
    selected: bool,
    hovered: bool,
    picked: [u8; 4],
    unpicked: [u8; 4],
    opacity_picked: f32,
    opacity_unpicked: f32,
    available: bool,
) {
    // `UpdateUnlockStateByPowerInternal` (`CreativePowersHelper.cs:199-216`):
    // an unavailable power button is `(60,60,60)` at 0.7/0.7 regardless of the
    // selected state, with a `Color.DimGray` border.
    let (base, opacity) = if !available {
        ([60, 60, 60, 255], 0.7)
    } else if selected {
        (picked, opacity_picked)
    } else {
        (unpicked, opacity_unpicked)
    };
    // `Utils.DrawSplicedPanel(..., 10, 10, 10, 10, Lerp(Black, color, 1) * num)`
    // (`:233`) — FadeFromBlack is 1, so the lerp is the colour itself.
    draw_spliced_panel(
        r,
        lookups,
        lookups.cc_panel_gray,
        rect,
        10.0,
        10.0,
        10.0,
        10.0,
        color::tint(color::mul(base, opacity)),
    );
    if hovered {
        // `:238-241`: the border at `_borderColor` — White for the available
        // powers, `Color.DimGray` (105,105,105) when unavailable
        // (`UpdateUnlockStateByPowerInternal`, `CreativePowersHelper.cs:203`).
        draw_spliced_panel(
            r,
            lookups,
            lookups.cc_panel_border,
            rect,
            10.0,
            10.0,
            10.0,
            10.0,
            if available { [1.0; 4] } else { color::tint([105, 105, 105, 255]) },
        );
    }
    // The icon: `Infinite_Powers` Frame(21, 1, k) — the full cell.
    let Some(sheet) = lookups.ui_infinite_powers else {
        return;
    };
    let cw = sheet.width as f32 / 21.0;
    let ch = sheet.height as f32;
    // MarginLeft/Top 4, HAlign 1, VAlign 0.5 on the 40x40 button.
    let ix = rect[0] + 4.0 + (40.0 - 4.0 - cw);
    let iy = rect[1] + 4.0 + (40.0 - 4.0 - ch) * 0.5;
    let tint = power_icon_tint(hovered, selected);
    push_sheet_rect(
        r,
        lookups,
        Some(&sheet),
        [ix, iy, cw, ch],
        [cw * icon as f32, 0.0, cw, ch],
        tint,
    );
}

/// The category buttons' colours (`CreateCategoryButton`,
/// `CreativePowersHelper.cs:110-119`): picked (152,175,235) at 1.0, unpicked
/// `Colors.InventoryDefaultColor` (63,65,151) at 0.7 (`Colors.cs:158`).
const CATEGORY_PICKED: [u8; 4] = [152, 175, 235, 255];
const INVENTORY_DEFAULT: [u8; 4] = [63, 65, 151, 255];
/// `Main.OurFavoriteColor` (`Main.cs:66748`) — the toggle powers' picked
/// colour (`ASharedTogglePower.ProvidePowerButtons`, `CreativePowers.cs:503-511`).
const FAVORITE: [u8; 4] = [255, 231, 69, 255];

/// `PowerStripUIElement`'s panel (`PowerStripUIElement.cs:22-33`): border
/// `(89,116,213) * 0.9`, background `(73,94,171) * 0.9`, padding 0.
fn draw_strip_panel(r: &mut SpriteRenderer, lookups: &assets::Lookups, strip: [f32; 4]) {
    let bg = color::tint(color::mul([73, 94, 171, 255], 0.9));
    let border = color::tint(color::mul([89, 116, 213, 255], 0.9));
    panel::draw_panel(r, lookups, lookups.ui_panel_bg, strip, bg);
    panel::draw_panel(r, lookups, lookups.ui_panel_border, strip, border);
}

/// The toggle button (`DrawToggleButton`, `CreativeUI.cs:146-176`): the base
/// sheet, then the hover border over it. The notification-icon arm
/// (`:172-175`) is teammate-only — single-player inert.
fn draw_toggle(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    l: &Layout,
    hovered: bool,
) {
    if let Some(s) = lookups.ui_journey_toggle {
        super::push_whole(r, lookups, &s, l.toggle, [1.0; 4]);
    }
    if hovered {
        if let Some(s) = lookups.ui_journey_toggle_hover {
            super::push_whole(r, lookups, &s, l.toggle, [1.0; 4]);
        }
    }
}

/// One cog pair (`AddSymetricalCogsPair`, `UICreativeInfiniteItemsDisplay.cs:381-402`):
/// the offsets already carry `-size/2` (`:384`), and `UIImage` with
/// `NormalizedOrigin = 0.5` rotates about `position + size/2` (`UIImage.cs:93-98`)
/// — so the cog centres land at `box + baseOffset` and its mirror at
/// `box.x + 280 - baseOffset.x`.
fn draw_cog_pair(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    l: &Layout,
    sheet: Option<SheetRect>,
    base: [f32; 2],
    rot: f32,
) {
    let Some(sheet) = sheet else { return };
    let (w, h) = (sheet.width as f32, sheet.height as f32);
    let Some(uv) = lookups.hud_uv(Some(&sheet)) else {
        return;
    };
    for (cx, rot) in [
        (l.cogs_box[0] + base[0], rot),
        (l.cogs_box[0] + 280.0 - base[0], -rot),
    ] {
        let cy = l.cogs_box[1] + base[1];
        // Rotate about the centre: shift the top-left by origin - R*origin
        // (the `ui::bestiary` pattern, `bestiary.rs:723-734`).
        let origin = [w * 0.5, h * 0.5];
        let (s, c) = rot.sin_cos();
        let tl = [
            cx - origin[0] + origin[0] - (origin[0] * c - origin[1] * s),
            cy - origin[1] + origin[1] - (origin[0] * s + origin[1] * c),
        ];
        r.push_ui_sprite_rot(tl, [w, h], uv, [1.0; 4], rot);
    }
}

/// The sacrifice slot's hit box, clipped by its parent plate:
/// `UICreativeInfiniteItemsDisplay.cs:221-227` appends the 74x74
/// `Research_Slots` plate to the panel and `:249-255` appends the 48x48
/// `UIItemSlot` (Top -15) to the plate, so the slot's upper 2 px sit above
/// the plate. `UserInterface` resolves the child only through a parent whose
/// `ContainsPoint` passed (`UIElement.cs:330-338`, `:360-363`) — the strip
/// `[slot.y, plate.y)` is not hoverable/clickable.
pub(crate) fn sacrifice_slot_hit(l: &Layout, mouse: Vec2) -> bool {
    in_rect(mouse, l.slot) && in_rect(mouse, l.plate)
}

/// The research page (`BuildSacrificeMenuContents`,
/// `UICreativeInfiniteItemsDisplay.cs:207-287`): the panel, the cogs behind
/// it, the plate + piston + slot, the progress text and the confirm button.
fn draw_research_page(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    l: &Layout,
    m: &JourneyMenu,
    tracker: &ResearchTracker,
    mouse: Vec2,
    hover: &mut Hover,
    // a10-s04-2: the live HUD pulse, so the sacrifice slot's animated item icon
    // steps with `Main.Update`'s item-animation clock like C# `ItemSlot.Draw`.
    pulse: super::UiPulse,
) {
    // The panel (`CreateBasicPanel`, `:149-156`): the default blue at *0.8.
    let bg = color::tint(color::mul(color::mul([63, 82, 151, 255], 0.7), 0.8));
    let border = color::tint(color::mul([0, 0, 0, 255], 0.8));
    // The cogs are appended FIRST (`:218`) — behind the plate, over the
    // panel? No: `AddCogsForSacrificeMenu(uIPanel)` appends the cog container
    // to the panel, so the panel background draws first, then the cogs.
    panel::draw_panel(r, lookups, lookups.ui_panel_bg, l.research_panel, bg);
    panel::draw_panel(r, lookups, lookups.ui_panel_border, l.research_panel, border);
    // The cog trio (`:319-322`): base offsets (22,1)/(1,28)/(5,5) + (-10,-10).
    draw_cog_pair(r, lookups, l, lookups.ui_research_gears[2], [12.0, -9.0], m.cog_rot[0]);
    draw_cog_pair(r, lookups, l, lookups.ui_research_gears[1], [-9.0, 18.0], m.cog_rot[1]);
    draw_cog_pair(r, lookups, l, lookups.ui_research_gears[0], [-5.0, -5.0], m.cog_rot[2]);
    // The plate (`:221-228`).
    if let Some(s) = lookups.ui_research_slots {
        super::push_whole(r, lookups, &s, l.plate, [1.0; 4]);
    }
    // The sacrifice slot (`UIItemSlot.DrawSelf`, `:33-38`): a CHILD of the
    // plate (`:248-254`), so it draws before the piston sibling (`:238`).
    // Context 30 draws NO background (`ItemSlot.cs:2261-2263`, flag3 = !flag2
    // with no gamepad).
    slot::draw_slot(
        r,
        lookups,
        &m.sacrifice,
        l.slot_draw[0],
        l.slot_draw[1],
        30,
        0,
        false,
        INVENTORY_SCALE,
        [1.0; 4],
        pulse,
        // ctx 30 draws no background and takes no CoinSlot state; the cursor
        // is treated as air (no dim) and carries no dye.
        None,
        -1,
        true,
        false,
    );
    // `UIItemSlot.DrawSelf` → `HandleItemSlotLogic` → `ItemSlot.Handle`
    // (`UIItemSlot.cs:24-37`, `ItemSlot.cs:588-597`): a hovered non-air slot
    // becomes `Main.HoverItem` with its `tooltipContext` (30 —
    // `CreativeUI.ProvideItemSlotElement`'s argument, `CreativeUI.cs:120-126`),
    // so the HUD's tooltip layer draws the item tooltip. `GetElementAt` only
    // descends through the plate parent (`UIElement.cs:330-338`), so the slot
    // hit is clipped to `l.plate` (c2509).
    if m.sacrifice.kind != 0 && sacrifice_slot_hit(l, mouse) {
        hover.item = Some(m.sacrifice);
        hover.context = 30;
    }
    // The piston strip (`:229-239`): Frame(1, 9, 0, frameY) at its OWN frame
    // box (centred in the panel inner rect, Top -20).
    if let Some(s) = lookups.ui_research_pistons {
        let fh = s.height as f32 / 9.0;
        let fy = piston_frame(m.anim_left);
        push_sheet_rect(
            r,
            lookups,
            Some(&s),
            l.piston,
            [0.0, fh * fy as f32, s.width as f32, fh],
            [1.0; 4],
        );
        // The sparks (`UIParticleLayer` anchored at the piston frame's
        // centre, `:240-247`; `CreativeSacrificeParticle.Draw`, `:52-55`:
        // origin frame/2, `Lerp(White, transparent, GetLerpValue(0.1, 0.5,
        // scale))` — Color.Lerp clamps).
        if let Some(spark) = lookups.ui_research_spark {
            let anchor = [
                l.piston[0] + s.width as f32 * 0.5,
                l.piston[1] + fh * 0.5,
            ];
            let (sw, sh) = (spark.width as f32, spark.height as f32);
            if let Some(uv) = lookups.hud_uv(Some(&spark)) {
                for p in &m.sparks {
                    let t = ((p.scale - 0.1) / (0.5 - 0.1)).clamp(0.0, 1.0);
                    let alpha = 1.0 - t;
                    let (dw, dh) = (sw * p.scale, sh * p.scale);
                    r.push_ui_sprite(
                        [anchor[0] + p.pos[0] - dw * 0.5, anchor[1] + p.pos[1] - dh * 0.5],
                        [dw, dh],
                        uv,
                        [1.0, 1.0, 1.0, alpha],
                    );
                }
            }
        }
    }
    // The progress text (`:255-264`): scale 0.8, Top 10, centred in the
    // panel's inner rect.
    let label = progress_text(&m.sacrifice, m.remembered, tracker);
    let tw = hud_text_width(r, lookups, &label, 0.8);
    let th = ui_text_height(0.8);
    let inner = [l.research_panel[0] + 12.0, l.research_panel[1] + 12.0, 146.0, 146.0];
    ui_text(
        r,
        lookups,
        inner[0] + (146.0 - tw) * 0.5,
        inner[1] + (146.0 - th) * 0.5 + 10.0,
        0.8,
        [1.0; 4],
        &label,
    );
    // The confirm button (`:265-285`): a default UIPanel, border Black at
    // rest / `Colors.FancyUIFatButtonMouseOver` = OurFavoriteColor on hover
    // (`FadedMouseOver/Out`, `:297-306`, `Colors.cs:157`).
    let hovered = in_rect(mouse, l.confirm);
    let cbg = color::tint(color::mul([63, 82, 151, 255], 0.7));
    let cborder = if hovered {
        color::tint(FAVORITE)
    } else {
        [0.0, 0.0, 0.0, 1.0]
    };
    panel::draw_panel(r, lookups, lookups.ui_panel_bg, l.confirm, cbg);
    panel::draw_panel(r, lookups, lookups.ui_panel_border, l.confirm, cborder);
    let text = crate::lang::text("CreativePowers.ConfirmInfiniteItemSacrifice");
    let tw = hud_text_width(r, lookups, &text, 0.8);
    let th = ui_text_height(0.8);
    // The label centres in the button's inner rect (padding 12 → 100x6).
    ui_text(
        r,
        lookups,
        l.confirm[0] + 12.0 + (100.0 - tw) * 0.5,
        l.confirm[1] + 12.0 + (6.0 - th) * 0.5,
        0.8,
        [1.0; 4],
        &text,
    );
}

/// The duplication page's chrome (Phase 2 fills the grid): the panel, the
/// search bar, the scrollbar and the Blue filter strip. Returns the effective
/// (per-frame clamped) list scroll and the frame's sorted item snapshot (one
/// `grid_items_world` call shared with the caller's hover test; C# draws and
/// hit-tests one cached `_itemList`, `UICreativeInfiniteItemsDisplay.cs:536-577`).
fn draw_duplication_page(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    l: &Layout,
    m: &JourneyMenu,
    tracker: &ResearchTracker,
    mouse: Vec2,
    player: Option<&crate::player::Player>,
    world: &super::tooltip_lines2::TooltipWorld,
    pulse: super::UiPulse,
) -> (f32, Vec<u16>) {
    let bg = color::tint(color::mul(color::mul([63, 82, 151, 255], 0.7), 0.8));
    let border = color::tint(color::mul([0, 0, 0, 255], 0.8));
    panel::draw_panel(r, lookups, lookups.ui_panel_bg, l.dup_panel, bg);
    panel::draw_panel(r, lookups, lookups.ui_panel_border, l.dup_panel, border);

    // The search bar (`UIWrappedSearchBar`, Blue theme — `:97-151`): the
    // magnifier (Button_Search), the (35,40,83) box, the text (the "Name:"
    // placeholder when empty, `UISearchBar.SetContents:72-82`) and the
    // cancel button. While writing, the box border turns OurFavoriteColor
    // (`OnStartTakingInput`, `:199-202`).
    let search = search_bar_rect(l);
    let button = search_button_rect(l);
    if let Some(s) = lookups.ui_search_icon_blue {
        super::push_whole(r, lookups, &s, button, [1.0; 4]);
    }
    if in_rect(mouse, button) {
        if let Some(s) = lookups.ui_search_border {
            super::push_whole(r, lookups, &s, button, [1.0; 4]);
        }
    }
    let search_box = search_box_rect(l);
    let field = color::tint([35, 40, 83, 255]);
    let border_tint = if m.search_writing {
        color::tint(FAVORITE)
    } else {
        field
    };
    panel::draw_panel(r, lookups, lookups.ui_panel_bg, search_box, field);
    panel::draw_panel(r, lookups, lookups.ui_panel_border, search_box, border_tint);
    // `UISearchBar.SetContents` (`UISearchBar.cs:67-89`) always runs
    // `TrimDisplayIfOverElementDimensions(0)` (`:83`): the DISPLAYED string is
    // clipped to the field's `MinWidth` bound (`box.width - 24`, the panel's
    // 12 px padding on both sides), while the stored `m.search` (the filtering
    // string) stays untrimmed — `:86` passes the original `contents` to
    // `OnContentsChanged`, which is what `BySearch` reads.
    let shown = super::crafting::trim_search_display(
        &m.search,
        duplication_search_trim_width(search_box[2]),
        r,
        lookups,
        0.8,
    );
    let placeholder = crate::lang::text("UI.PlayerNameSlot");
    if shown.is_empty() {
        // The empty placeholder (`UI.PlayerNameSlot`, Gray at 0.8 scale).
        ui_text(
            r,
            lookups,
            search_box[0] + 12.0,
            search_box[1] + 5.6,
            0.8,
            color::tint([128, 128, 128, 255]),
            &placeholder,
        );
    } else {
        // The contents (`UISearchBar.SetContents`'s white arm, `:79-81`).
        ui_text(
            r,
            lookups,
            search_box[0] + 12.0,
            search_box[1] + 5.6,
            0.8,
            [1.0; 4],
            &shown,
        );
    }
    if m.search_writing {
        // `UITextBox.DrawSelf` (`UITextBox.cs:88-107`): the blinking caret at
        // `_frameCount % 40 <= 20`, offset by the measured prefix + 6 - 4*scale.
        // On an empty box the C# `base.Text` is the placeholder
        // (`UISearchBar.SetContents:72-75` replaces it with the Gray
        // `_textToShowWhenEmpty`), so the caret sits after "Name:" and takes
        // that text colour (`base.TextColor`), not at the field's left in white.
        if m.caret_frames % 40 <= 20 {
            let (displayed, caret_color): (&str, [f32; 4]) = if shown.is_empty() {
                (placeholder.as_str(), color::tint([128, 128, 128, 255]))
            } else {
                (shown.as_str(), [1.0; 4])
            };
            let w = hud_text_width(r, lookups, displayed, 0.8);
            let x = search_box[0] + 12.0 + w + 6.0 - 4.0 * 0.8;
            ui_text(r, lookups, x, search_box[1] + 5.6, 0.8, caret_color, "|");
        }
    }
    let cancel = search_cancel_rect(l);
    let cancel_tint = if in_rect(mouse, cancel) {
        [1.0; 4]
    } else {
        color::tint(color::mul([255, 255, 255, 255], 0.4))
    };
    if let Some(s) = lookups.ui_search_cancel {
        super::push_whole(r, lookups, &s, cancel, cancel_tint);
    }

    // The grid (`UIDynamicItemCollection.DrawSelf`, `:38-71`): the items at
    // GRID_SCALE on the 44 px lattice, clipped to the list. The draw gate is
    // difficulty 3 (`CreativeUI.cs:98-101`) — the search scan's tooltip rows
    // read the same session difficulty.
    let items = grid_items_world(tracker, &m.filters, &m.search, player, 3, world);
    let cols = grid_cols(l.list);
    let view = l.list[3];
    let max_view = grid_height(items.len(), cols).max(view);
    // `UIList.DrawSelf`'s per-frame SetView clamp (`UIList.cs:177-184` →
    // `:101-105` → `:130-137` → `UIScrollbar.cs:72-78`): a filter/search
    // shrink must not leave a stale scroll (K7-2). Draw, hover and the handle
    // all use it.
    let scroll = effective_scroll(items.len(), l.list, m.scroll);
    r.push_clip(l.list);
    for (i, &kind) in items.iter().enumerate() {
        let cell = grid_cell(l.list, scroll, i);
        if cell[1] + 44.0 < l.list[1] || cell[1] > l.list[1] + l.list[3] {
            continue; // the view culling (`GetGridParameters`, `:89-96`)
        }
        // `DrawSlot`'s context pick (`UICreativeItemGrid.cs:21`) via the
        // `creative_items` helper.
        let ctx = super::creative_items::slot_context(tracker.is_fully_researched(kind));
        let item = ItemSlot {
            kind,
            name: crate::registry::name(kind),
            count: 1,
            prefix: 0,
        };
        if super::creative_items::shiny_override(tracker.is_newly_researched(kind)) {
            // `UICreativeItemGrid.DrawSlot` (`:31-33`): the new-item shimmer
            // override (Inventory_Back15 + the mouseTextColor-scale tint).
            slot::draw_slot_new_shiny(
                r,
                lookups,
                &item,
                cell[0],
                cell[1],
                ctx,
                i as i32,
                false,
                GRID_SCALE,
                grid_tint(ctx),
                pulse,
                None,
                -1,
                true,
                false,
                // `Main.mouseTextColor` is a u8; `pulse.text` is that /255,
                // so round back instead of truncating (±1 LSB otherwise).
                (pulse.text * 255.0).round() as u8,
            );
        } else {
            slot::draw_slot(
                r,
                lookups,
                &item,
                cell[0],
                cell[1],
                ctx,
                i as i32,
                false,
                GRID_SCALE,
                grid_tint(ctx),
                pulse,
                None,
                -1,
                true,
                false,
            );
        }
    }
    r.pop_clip();
    // The scrollbar (`UIScrollbar.DrawSelf`): AutoHide is NOT set here
    // (unlike crafting) — the bar always draws. The bar is a default
    // `UIScrollbar` (`UICreativeInfiniteItemsDisplay.cs:187-194`), whose ctor
    // picks `ColorTheme.Blue` -> the `Images/UI/Scrollbar` track
    // (`UIScrollbar.cs:56-61`), not the Cyan `Scrollbar2`. The handle
    // brightens to `White` while dragging or hovered (`:122`).
    let alpha = if m.scroll_drag.is_some() || m.scroll_hover {
        1.0
    } else {
        0.85
    };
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

    // The Blue filter strip (`UICreativeItemsInfiniteFilteringOptions`,
    // `:46-49` — Infinite_Tabs_B, not the crafting Cyan _2). The frame/icon
    // geometry is the shared crafting seam.
    for i in 0..11 {
        let button = super::crafting::filter_button_rect(l.filter_strip, i);
        let flag = m.filters.is_active(i);
        // `UpdateVisuals` reads `button.IsMouseHovering` (`:105`), which
        // `UIElement.GetElementAt` only reaches while the 40 px strip's
        // `ContainsPoint` passes (`UIElement.cs:330`) — the 6 px frame overflow
        // is neither hoverable nor clickable. W6-UI-CRAFT-1.
        let hovered = super::crafting::filter_button_hovered(l.filter_strip, i, mouse);
        let (col, row) = super::crafting::filter_frame_col_row(flag, hovered);
        push_sheet_rect(
            r,
            lookups,
            lookups.ui_infinite_tabs_b.as_ref(),
            button,
            super::crafting::filter_button_src(col, row),
            [1.0; 4],
        );
        let tint = if flag {
            [1.0; 4]
        } else {
            color::tint(color::mul([255, 255, 255, 255], 0.5))
        };
        push_sheet_rect(
            r,
            lookups,
            lookups.ui_infinite_icons.as_ref(),
            super::crafting::filter_icon_rect(l.filter_strip, i),
            super::crafting::filter_icon_src(super::crafting::FILTER_ICON_K[i]),
            tint,
        );
    }
    (scroll, items)
}

/// What the draw pass hovered — the HUD's tooltip layer reads it (the C#
/// `Main.HoverItem` / `MouseTextNoOverride` interplay).
pub struct Hover {
    /// The hovered item — a duplication grid cell (`ItemSlot.Handle` on hover,
    /// `UICreativeItemGrid.cs:22-29`) or the research page's sacrifice slot
    /// (`UIItemSlot.cs:24-37`).
    pub item: Option<ItemSlot>,
    /// The slot's `ItemSlot.Draw`/`MouseHover` context: 29 fully researched /
    /// 34 partial from the grid (`UICreativeItemGrid.cs:21`), 30 from the
    /// research sacrifice slot (`CreativeUI.cs:120-126`). The tooltip's
    /// Journey sacrifice row reads it (`Main.cs:21318`'s whitelist).
    pub context: i32,
    /// A `MouseTextNoOverride` line was drawn — the HUD's own item tooltip
    /// stands down (`Main.mouseText` already set).
    pub text_drawn: bool,
}

/// The whole menu (`CreativeUI.Draw`, `:92-118` + `UICreativePowersMenu.Draw`).
/// The caller gates on difficulty 3 + !blocked; `inventory_open` gates the
/// powers UI half (`CreativeUI.Update`, `:84-90` — the port draws the window
/// only while the inventory is open, the C# close rule
/// `Main.cs:45664` keeps them in step). `wind_target`/`cloud_alpha` are the
/// live weather values the wind/rain sliders' `GetSliderValueInner` read
/// (`CreativePowers.cs:1212-1215`/`:1351-1354`); `player` feeds the search
/// filter's tooltip scan (`ItemFilters.BySearch`, the local player's
/// damage/crit layers).
#[allow(clippy::too_many_arguments)]
pub fn draw(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    screen: Vec2,
    mouse: Vec2,
    m: &JourneyMenu,
    tracker: &ResearchTracker,
    powers: &CreativePowers,
    inventory_open: bool,
    pulse: super::UiPulse,
    wind_current: f32,
    wind_target: f32,
    cloud_alpha: f32,
    max_raining: f32,
    player: Option<&crate::player::Player>,
    net_mode: u8,
    counts_as_host: bool,
    // c22664: the live world/session gates (`Main.expertMode`, the downed
    // latches, the seed flags) the duplication search's tooltip scan reads.
    tooltip_world: &super::tooltip_lines2::TooltipWorld,
    // A08-0057 — `PlayerInput.IgnoreMouseInterface` (`UserInterface.cs:200-206`):
    // while an item is in use the UI has no hovered element at all.
    ignore_mouse_interface: bool,
) -> Hover {
    let (toggle_size, plate_size, piston_size) = sheet_sizes(lookups);
    let l = layout(screen, m.enabled, toggle_size, plate_size, piston_size);
    let mut hover = Hover { item: None, context: 34, text_drawn: false };
    // A08-0057 — `GetElementAt` returns null under `IgnoreMouseInterface`
    // (`UserInterface.cs:200-206`), so no Journey hover frame, tooltip, slot
    // tooltip or toggle hint may read the pointer; a far-off sentinel keeps
    // every `in_rect` test below false.
    let mouse = if ignore_mouse_interface {
        Vec2::new(-1.0e6, -1.0e6)
    } else {
        mouse
    };
    let toggle_hover = in_rect(mouse, l.toggle);
    draw_toggle(r, lookups, &l, toggle_hover);
    if toggle_hover {
        // `:157-164`: the open/close hint.
        let key = if m.enabled {
            "CreativePowers.PowersMenuOpen"
        } else {
            "CreativePowers.PowersMenuClosed"
        };
        super::tooltip::draw_mouse_text(r, lookups, mouse, &crate::lang::text(key), screen, pulse);
        hover.text_drawn = true;
    }
    if !m.enabled || !inventory_open {
        return hover;
    }
    // The main strip.
    draw_strip_panel(r, lookups, l.main_strip);
    for i in 0..MAIN_BUTTONS {
        let rect = strip_button(l.main_strip, i);
        let hovered = in_rect(mouse, rect);
        let option = MAIN_OPTIONS[i];
        let selected = option != 0 && m.category == option;
        // StopBiomeSpread (i == 5) is a toggle: its selected state is the
        // power's (`ASharedTogglePower.button_OnUpdate`,
        // `CreativePowers.cs:513-527`), picked colour OurFavoriteColor.
        // i == 6 is the difficulty slider's subcategory button
        // (`CreateSubcategoryButton`, `UICreativePowersMenu.cs:376-387`).
        // Both go through `CreativePowersHelper.UpdateUnlockStateByPower`
        // (`CreativePowersHelper.cs:199-216`), so a server-restricted power
        // greys out and its hover text carries the no-permission line.
        let (selected, picked) = if i == 5 {
            (powers.stop_biome_spread(), FAVORITE)
        } else {
            (selected, CATEGORY_PICKED)
        };
        let power_id = match i {
            5 => Some(PowerId::StopBiomeSpread),
            6 => Some(PowerId::Difficulty),
            _ => None,
        };
        let available = power_id.map_or(true, |id| power_available(powers, id, net_mode, counts_as_host));
        draw_power_button(
            r, lookups, rect, MAIN_ICONS[i], selected, hovered,
            picked, INVENTORY_DEFAULT, 1.0, 0.7, available,
        );
        if hovered {
            if let Some(key) = main_button_tooltip(i, m, powers) {
                let key = if power_id.is_some() {
                    add_permission_text(key, available)
                } else {
                    key
                };
                super::tooltip::draw_mouse_text(r, lookups, mouse, &key, screen, pulse);
                hover.text_drawn = true;
            }
        }
    }
    // The open category's window / strips.
    match m.category {
        CATEGORY_RESEARCH => {
            draw_research_page(r, lookups, &l, m, tracker, mouse, &mut hover, pulse);
            if in_rect(mouse, l.confirm) {
                // `research_OnUpdate` (`:289-295`).
                super::tooltip::draw_mouse_text(
                    r, lookups, mouse,
                    &crate::lang::text("CreativePowers.ResearchButtonTooltip"),
                    screen, pulse,
                );
                hover.text_drawn = true;
            }
        }
        CATEGORY_DUPLICATION => {
            let (scroll, items) = draw_duplication_page(
                r, lookups, &l, m, tracker, mouse, player, tooltip_world, pulse,
            );
            if let Some(i) = grid_hit(l.list, scroll, items.len(), mouse) {
                let kind = items[i];
                hover.item = Some(ItemSlot {
                    kind,
                    name: crate::registry::name(kind),
                    count: 1,
                    prefix: 0,
                });
                // `DrawSlot`'s context pick (`UICreativeItemGrid.cs:21`).
                hover.context = grid_context(tracker, kind);
            } else if let Some(i) = filter_hit(&l, mouse) {
                // `ShowButtonName` (`UICreativeItemsInfiniteFilteringOptions.cs:125-132`).
                super::tooltip::draw_mouse_text(
                    r, lookups, mouse,
                    &crate::lang::text(crate::craft_filter::FILTERS[i].display_name_key()),
                    screen, pulse,
                );
                hover.text_drawn = true;
            }
        }
        CATEGORY_TIME => draw_time_strip(r, lookups, &l, m, powers, net_mode, counts_as_host, mouse, screen, pulse, &mut hover),
        CATEGORY_WEATHER => draw_weather_strip(
            r, lookups, &l, m, powers, wind_current, wind_target, cloud_alpha, max_raining,
            net_mode, counts_as_host, mouse, screen, pulse, &mut hover,
        ),
        CATEGORY_PERSONAL => draw_personal_strip(r, lookups, &l, m, powers, net_mode, counts_as_host, mouse, screen, pulse, &mut hover),
        _ => {
            // `RefreshElementsOrder` (`UICreativePowersMenu.cs:433-481`):
            // the difficulty slider (option 5) appends its slider element.
            if m.category == CATEGORY_DIFFICULTY {
                draw_difficulty_slider(
                    r,
                    lookups,
                    &l,
                    m.difficulty_cache,
                    powers,
                    tooltip_world.get_good_world,
                    mouse,
                );
                // The slider's hover text (`UpdateSliderColorAndShowMultiplier
                // MouseOver`, `CreativePowers.cs:1148-1174`): "x" + strength F2,
                // then `AddPermissionTextIfNeeded` (`:1153`).
                // `affectedElement.IsMouseHovering` is the 12 px slider
                // element's own rect, not the drag rect (`:107`).
                let bar = slider_bar(difficulty_slider_panel(&l));
                if in_rect(mouse, bar) {
                    let text = add_permission_text(
                        format!("x{}", format_f2(powers.difficulty_strength())),
                        power_available(powers, PowerId::Difficulty, net_mode, counts_as_host),
                    );
                    super::tooltip::draw_mouse_text(r, lookups, mouse, &text, screen, pulse);
                    hover.text_drawn = true;
                }
                // The indication icons' hover texts (`MouseOver_Master/Expert/
                // Normal/Journey`, `:1112-1146`): the difficulty names.
                let rects = difficulty_icon_rects(
                    difficulty_slider_panel(&l),
                    difficulty_icon_size(lookups),
                );
                for (i, key) in ["UI.Master", "UI.Expert", "UI.Normal", "UI.Creative"].iter().enumerate() {
                    if in_rect(mouse, rects[i]) {
                        super::tooltip::draw_mouse_text(
                            r, lookups, mouse, &crate::lang::text(key), screen, pulse,
                        );
                        hover.text_drawn = true;
                    }
                }
            }
        }
    }
    hover
}

/// The main strip's hover keys (`CategoryButton_OnUpdate_DisplayTooltips`,
/// `UICreativePowersMenu.cs:215-224`): `<key>Opened/Closed` by selection.
/// `AddDescriptionIfNeeded` is inert (`ShouldPowersBeElaborated` defaults
/// false and nothing sets it — `CreativePowerSettings.cs:5`).
fn main_button_tooltip(i: usize, m: &JourneyMenu, powers: &CreativePowers) -> Option<String> {
    let key = match i {
        0 => "CreativePowers.InfiniteItemsCategory",
        1 => "CreativePowers.ResearchItemsCategory",
        2 => "CreativePowers.TimeCategory",
        3 => "CreativePowers.WeatherCategory",
        4 => "CreativePowers.PersonalCategory",
        5 => {
            // `StopBiomeSpreadPower.GetButtonTextKey`
            // (`CreativePowers.cs:1569-1572`).
            return Some(crate::lang::text(if powers.stop_biome_spread() {
                "CreativePowers.StopBiomeSpread_Enabled"
            } else {
                "CreativePowers.StopBiomeSpread_Disabled"
            }));
        }
        6 => "CreativePowers.DifficultySlider",
        _ => return None,
    };
    let suffix = if i == 6 {
        if m.category == CATEGORY_DIFFICULTY { "_Opened" } else { "_Closed" }
    } else if m.category == MAIN_OPTIONS[i] {
        "Opened"
    } else {
        "Closed"
    };
    Some(crate::lang::text(&format!("{key}{suffix}")))
}

/// The duplication filter strip's tab hit — the shared crafting geometry,
/// including its 40 px `ContainsPoint` clip (`UIElement.cs:330`).
/// W6-UI-CRAFT-1.
pub fn filter_hit(l: &Layout, mouse: Vec2) -> Option<usize> {
    (0..11).find(|&i| super::crafting::filter_button_hovered(l.filter_strip, i, mouse))
}

/// The search bar's outer rect (`UIWrappedSearchBar`, `UIWrappedSearchBar.cs:
/// 81-83`): H 24, W fill, padding 0 — the duplication panel's inner top row.
pub fn search_bar_rect(l: &Layout) -> [f32; 4] {
    [l.dup_inner[0], l.dup_inner[1], l.dup_inner[2], 24.0]
}

/// The magnifier button (`AddSearchBar`, `:102-105`): the 22x22
/// `Button_Search`, VAlign 0.5.
pub fn search_button_rect(l: &Layout) -> [f32; 4] {
    let s = search_bar_rect(l);
    [s[0], s[1] + 1.0, 22.0, 22.0]
}

/// The text box panel (`:110-116`): W (-button-3, 1), H fill, HAlign 1.
pub fn search_box_rect(l: &Layout) -> [f32; 4] {
    let s = search_bar_rect(l);
    let w = s[2] - 22.0 - 3.0;
    [s[0] + 25.0, s[1], w, 24.0]
}

/// The cancel button (`:142-147`): the 24x24 `SearchCancel`, HAlign 1,
/// VAlign 0.5, Left -2 — a child of the box.
pub fn search_cancel_rect(l: &Layout) -> [f32; 4] {
    let b = search_box_rect(l);
    [b[0] + b[2] - 24.0 - 2.0, b[1], 24.0, 24.0]
}

/// The displayed-text width bound of `UISearchBar.TrimDisplayIfOverElementDimensions(0)`
/// (`UISearchBar.cs:91-114`): the loop trims while `rectangle2.Right >
/// rectangle.Right`, and `_text.MinWidth` carries the `UIPanel` 12 px padding
/// on both sides (`UITextPanel.cs:132-134`, `UIPanel.cs:32`), so the text must
/// fit `box.width - 24` (the same bound as the crafting search seam,
/// `crafting.rs:2046`). c2511.
pub(crate) fn duplication_search_trim_width(box_width: f32) -> f32 {
    (box_width - 24.0).max(0.0)
}

// ---- the sub-strips (Phase 3) ---------------------------------------------------

/// The time strip's button count (`CreateTimePowerStrip`,
/// `UICreativePowersMenu.cs:319-337`): FreezeTime, Dawn, Noon, Dusk, Midnight,
/// the rate-slider subcategory button.
pub const TIME_BUTTONS: usize = 6;
/// The time strip's icons (`CreativePowersHelper.cs:40-58`): FreezeTime 10,
/// TimeDawn 11, TimeNoon 12, TimeDusk 13, TimeMidnight 14, ModifyTime 19.
pub const TIME_ICONS: [usize; TIME_BUTTONS] = [10, 11, 12, 13, 14, 19];
/// The weather strip (`CreateWeatherPowerStrip`, `:356-374`): wind slider,
/// wind freeze, rain slider, rain freeze — icons 15, 16, 17, 18.
pub const WEATHER_BUTTONS: usize = 4;
pub const WEATHER_ICONS: [usize; WEATHER_BUTTONS] = [15, 16, 17, 18];
/// The personal strip (`CreatePersonalPowerStrip`, `:339-354`): Godmode,
/// FarPlacementRange, the spawn-rate slider — icons 6, 7, 9.
pub const PERSONAL_BUTTONS: usize = 3;
pub const PERSONAL_ICONS: [usize; PERSONAL_BUTTONS] = [6, 7, 9];

/// The time strip's rect: Left 80 (`UICreativePowersMenu.cs:125-131`).
pub fn time_strip(l: &Layout) -> [f32; 4] {
    strip_rect(l.container, 80.0, TIME_BUTTONS)
}
pub fn weather_strip(l: &Layout) -> [f32; 4] {
    strip_rect(l.container, 80.0, WEATHER_BUTTONS)
}
pub fn personal_strip(l: &Layout) -> [f32; 4] {
    strip_rect(l.container, 80.0, PERSONAL_BUTTONS)
}

/// `ModifyTimeRate.ProvideSlider` (`CreativePowers.cs:887-929`): the 87x180
/// panel at Left 20 + 2*60 = 140 (`CreateSubcategoryButton`,
/// `UICreativePowersMenu.cs:376-387`), VAlign 0.5.
pub fn time_slider_panel(l: &Layout) -> [f32; 4] {
    [
        l.container[0] + 140.0,
        l.container[1] + (l.container[3] - 180.0) * 0.5,
        87.0,
        180.0,
    ]
}

/// The vertical slider's bar (`CreativePowersHelper.CreateSlider`,
/// `CreativePowersHelper.cs:148-160`): W 12, H (-10,1), Left 6, VAlign 0.5
/// inside the panel's inner rect (padding 12).
pub fn time_slider_bar(panel: [f32; 4]) -> [f32; 4] {
    [panel[0] + 12.0 + 6.0, panel[1] + 12.0 + 5.0, 12.0, 156.0 - 10.0]
}

/// `UIVerticalSlider.DrawValueBarDynamicWidth`'s inner fill rect
/// (`UIVerticalSlider.cs:86-92`): the spliced ColorBar's (5,4,4,4) insets.
pub fn slider_fill_rect(bar: [f32; 4]) -> [f32; 4] {
    [bar[0] + 5.0, bar[1] + 4.0, bar[2] - 9.0, bar[3] - 8.0]
}

/// `UIVerticalSlider`'s hover/drag rect (`:107-109`): the fill rect inflated
/// 4 px horizontally.
pub fn slider_hit_rect(bar: [f32; 4]) -> [f32; 4] {
    let f = slider_fill_rect(bar);
    [f[0] - 4.0, f[1], f[2] + 8.0, f[3]]
}

/// The drag value (`UIVerticalSlider.cs:137`):
/// `GetLerpValue(bottom, top, mouseY, clamped)`.
pub fn slider_value_at(bar: [f32; 4], mouse_y: f32) -> f32 {
    let f = slider_fill_rect(bar);
    let bottom = f[1] + f[3];
    let top = f[1];
    ((mouse_y - bottom) / (top - bottom)).clamp(0.0, 1.0)
}

/// `ModifyTimeRate.UpdateInfoFromSliderValueCache` (`CreativePowers.cs:882-885`):
/// `TargetTimeRate = (int)Math.Round(Remap(v, 0, 1, 1, 24))` — banker's
/// rounding (`Math.Round`), so 0.5 → 12.5 → 12.
pub fn time_rate_from_cache(v: f32) -> f32 {
    (1.0 + v * 23.0).round_ties_even()
}

/// The inverse of [`time_rate_from_cache`] (`CreativePowers.cs:972-981`'s
/// `ModifyTimeRate.Save`/`Load`/`UpdateInfoFromSliderValueCache` pair): the wire
/// cache whose `UpdateInfoFromSliderValueCache` reads back as `rate`.
pub fn time_rate_cache_from_rate(rate: f32) -> f32 {
    ((rate - 1.0) / 23.0).clamp(0.0, 1.0)
}

/// The inverse of `difficulty_strength_from_cache` (`CreativePowers.cs:
/// 1186-1190`'s `DifficultySliderPower.Load`): the canonical cache whose
/// forward two-segment remap quantises to `strength`. Mirrors the private
/// `tr-core` helper (`wld/sections/creative_powers.rs`).
pub fn difficulty_cache_from_strength(strength: f32) -> f32 {
    let cache = if strength <= 1.0 {
        0.33 * ((strength - 0.5) / 0.5).clamp(0.0, 1.0)
    } else {
        0.33 + 0.67 * ((strength - 1.0) / 2.0).clamp(0.0, 1.0)
    };
    cache.clamp(0.0, 1.0)
}

/// `CreativePowers.GetSliderValue`/`GetSliderValueInner` (`CreativePowers.cs:
/// 600-612`) for the time slider: the tracked pointer value once dragged
/// (`tracked >= 0`), otherwise the exact raw `_sliderCurrentValueCache` the
/// load/net seams carry (`CreativePowers::slider_cache`), falling back to the
/// derived-rate inverse only when that sidecar is absent. A08-0131.
fn time_rate_fill_cache(tracked: f32, powers: &CreativePowers) -> f32 {
    if tracked >= 0.0 {
        return tracked;
    }
    powers
        .slider_cache(PowerId::TimeRate)
        .unwrap_or_else(|| time_rate_cache_from_rate(powers.slider(PowerId::TimeRate)))
}

/// The difficulty slider's twin of [`time_rate_fill_cache`]: the base
/// `GetSliderValueInner` reads `_sliderCurrentValueCache` verbatim
/// (`CreativePowers.cs:609-612`, `:1186-1190`; not overridden). A08-0131.
fn difficulty_fill_cache(tracked: f32, powers: &CreativePowers) -> f32 {
    if tracked >= 0.0 {
        return tracked;
    }
    powers
        .slider_cache(PowerId::Difficulty)
        .unwrap_or_else(|| difficulty_cache_from_strength(powers.difficulty_strength()))
}

/// `value.ToString("F2")` (`CreativePowers.cs:1152`, `:1725`) under the
/// thread culture Terraria sets (`LanguageManager.cs:95`): two decimals with
/// that culture's `NumberDecimalSeparator` (`,` on the shipped it/de/fr/es/
/// ru/pt/pl cultures, `.` elsewhere).
fn format_f2(value: f32) -> String {
    use tr_core::localization::GameCulture;
    let text = format!("{value:.2}");
    match crate::lang::active_culture() {
        GameCulture::German
        | GameCulture::Italian
        | GameCulture::French
        | GameCulture::Spanish
        | GameCulture::Russian
        | GameCulture::Portuguese
        | GameCulture::Polish => text.replace('.', ","),
        _ => text,
    }
}

/// The x24/x12/x1 labels' rects (`ProvideSlider`, `:898-927`): HAlign 1,
/// VAlign 0/0.5/1 in the panel's inner rect; the hit boxes are the measured
/// text (the draw pass measures; the click path uses the same fallback).
pub fn time_label_rects(panel: [f32; 4], sizes: [[f32; 2]; 3]) -> [[f32; 4]; 3] {
    let inner = [panel[0] + 12.0, panel[1] + 12.0, 63.0, 156.0];
    std::array::from_fn(|i| {
        let [w, h] = sizes[i];
        let y = inner[1] + (inner[3] - h) * (i as f32 * 0.5);
        [inner[0] + inner[2] - w, y, w, h]
    })
}

/// The weather sliders' 132x180 panel (`ModifyWindDirectionAndStrength.
/// ProvideSlider`, `CreativePowers.cs:1222-1264`; `ModifyRainPower`'s is the
/// same, `:1361-1403`): Left 20 + 2*60 = 140 (`CreateSubcategoryButton`,
/// `UICreativePowersMenu.cs:376-387`), VAlign 0.5.
pub fn weather_slider_panel(l: &Layout) -> [f32; 4] {
    [
        l.container[0] + 140.0,
        l.container[1] + (l.container[3] - 180.0) * 0.5,
        132.0,
        180.0,
    ]
}

/// The spawn-rate slider's 77x180 panel (`SpawnRateSliderPerPlayerPower.
/// ProvideSlider`, `CreativePowers.cs:1633-1675`): same Left 140.
pub fn spawn_slider_panel(l: &Layout) -> [f32; 4] {
    [
        l.container[0] + 140.0,
        l.container[1] + (l.container[3] - 180.0) * 0.5,
        77.0,
        180.0,
    ]
}

/// The difficulty slider's 82x180 panel (`DifficultySliderPower.
/// ProvideSlider`, `CreativePowers.cs:1037-1053`): the MAIN strip's
/// subcategory at depth 1 (`UICreativePowersMenu.cs:209`), so Left
/// 20 + 1*60 = 80.
pub fn difficulty_slider_panel(l: &Layout) -> [f32; 4] {
    [
        l.container[0] + 80.0,
        l.container[1] + (l.container[3] - 180.0) * 0.5,
        82.0,
        180.0,
    ]
}

/// The vertical slider's bar inside an arbitrary-width panel — the same
/// `CreateSlider` geometry as [`time_slider_bar`] (`CreativePowersHelper.cs:
/// 148-160`): W 12, H (-10,1), Left 6, VAlign 0.5 in the inner rect.
pub fn slider_bar(panel: [f32; 4]) -> [f32; 4] {
    [panel[0] + 12.0 + 6.0, panel[1] + 12.0 + 5.0, 12.0, panel[3] - 24.0 - 10.0]
}

/// The three text labels' rects in an arbitrary-width panel — the same
/// HAlign 1 / VAlign 0,0.5,1 shape as [`time_label_rects`].
pub fn slider_label_rects(panel: [f32; 4], sizes: [[f32; 2]; 3]) -> [[f32; 4]; 3] {
    let inner = [panel[0] + 12.0, panel[1] + 12.0, panel[2] - 24.0, panel[3] - 24.0];
    std::array::from_fn(|i| {
        let [w, h] = sizes[i];
        let y = inner[1] + (inner[3] - h) * (i as f32 * 0.5);
        [inner[0] + inner[2] - w, y, w, h]
    })
}

/// The difficulty-indication icon size: the `IconDifficulty*` sheets' own
/// dimensions (`AddIndication`, `CreativePowers.cs:1079-1100`), 32x32 fallback.
/// W6-UI-CRAFT.
pub fn difficulty_icon_size(lookups: &assets::Lookups) -> [f32; 2] {
    lookups
        .wc_difficulty_icons
        .iter()
        .find_map(|s| s.map(|s| [s.width as f32, s.height as f32]))
        .unwrap_or([32.0, 32.0])
}

/// The difficulty slider's four indication icons (`AddIndication`,
/// `CreativePowers.cs:1041-1042,1079-1100`): the 32x32 difficulty icons at
/// HAlign 1, VAlign 0/1⁄3/2⁄3/1, Left +4, Top +2 — the y anchors are the
/// CLICK values' inverses (x3 at 0, x2 at 1/3, x1 at 2/3, x0.5 at 1).
pub fn difficulty_icon_rects(panel: [f32; 4], icon: [f32; 2]) -> [[f32; 4]; 4] {
    let inner = [panel[0] + 12.0, panel[1] + 12.0, panel[2] - 24.0, panel[3] - 24.0];
    std::array::from_fn(|i| {
        let anchor = i as f32 / 3.0;
        [
            inner[0] + inner[2] - icon[0] + 4.0,
            inner[1] + (inner[3] - icon[1]) * anchor + 2.0,
            icon[0],
            icon[1],
        ]
    })
}

/// The difficulty icons' click caches (`Click_Master/Expert/Normal/Journey`,
/// `CreativePowers.cs:1055-1077`): 1, 0.66, 0.33, 0 — top to bottom.
pub const DIFFICULTY_ICON_CACHES: [f32; 4] = [1.0, 0.66, 0.33, 0.0];

/// The slider panel + the rate labels (`ProvideSlider`'s draw half).
fn draw_time_slider(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    l: &Layout,
    cache: f32,
    mouse: Vec2,
) {
    let panel = time_slider_panel(l);
    draw_slider_chrome(r, lookups, panel, cache, [255, 69, 0, 255], [100, 149, 237, 255]);
    // The labels.
    let labels = ["x24", "x12", "x1"];
    let sizes: [[f32; 2]; 3] = std::array::from_fn(|i| {
        [
            hud_text_width(r, lookups, labels[i], 1.0),
            ui_text_height(1.0),
        ]
    });
    let rects = time_label_rects(panel, sizes);
    for i in 0..3 {
        // The hovered label's shadow turns OurFavoriteColor
        // (`Button_OnMouseOver/Out`, `CreativePowers.cs:949-965`).
        let shadow = if in_rect(mouse, rects[i]) {
            color::tint(FAVORITE)
        } else {
            [0.0, 0.0, 0.0, 1.0]
        };
        ui_text_shadow(
            r,
            lookups,
            rects[i][0],
            rects[i][1],
            1.0,
            shadow,
            [1.0; 4],
            labels[i],
        );
    }
}

/// The shared slider chrome — the panel, the ColorBar track, the fill and
/// the knob (`UIPanel`'s default colours + `UIVerticalSlider.
/// DrawValueBarDynamicWidth`, `UIVerticalSlider.cs:81-141`). The fill
/// percent is the RAW `GetSliderValue` (unclamped — the wind slider's
/// walked target can read past [0,1]; the C# draws the over-height fill
/// verbatim, `(int)(h * FillPercent)`).
fn draw_slider_chrome(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    panel: [f32; 4],
    fill_percent: f32,
    empty: [u8; 4],
    filled: [u8; 4],
) {
    let bg = color::tint(color::mul([63, 82, 151, 255], 0.7));
    panel::draw_panel(r, lookups, lookups.ui_panel_bg, panel, bg);
    panel::draw_panel(r, lookups, lookups.ui_panel_border, panel, [0.0, 0.0, 0.0, 1.0]);
    let bar = slider_bar(panel);
    // The ColorBar track (`UIVerticalSlider.cs:84-87`): spliced (5,4,4,4).
    draw_spliced_panel(r, lookups, lookups.ui_color_bar, bar, 5.0, 4.0, 4.0, 4.0, [1.0; 4]);
    let fill = slider_fill_rect(bar);
    r.push_ui_rect([fill[0], fill[1]], [fill[2], fill[3]], color::tint(empty));
    // c22672: C# `(int)` truncates toward zero and keeps a NEGATIVE height
    // (`UIVerticalSlider.cs:97`), while Rust `as i32` saturates a negative
    // float to 0; `.trunc()` keeps the sign (a negative `FillPercent` is
    // reachable via an out-of-range wind target).
    let fh = (fill[3] * fill_percent).trunc();
    let fy = fill[1] + fill[3] - fh;
    r.push_ui_rect([fill[0], fy], [fill[2], fh], color::tint(filled));
    // The knob (`:100-104`): a (w+16)x4 white bar centred on the fill top
    // (+1 x), with a 2 px black inflate behind it. `destinationRectangle.
    // Center.X` is the INTEGER `X + Width/2` (XNA `Rectangle`), and
    // `Utils.CenteredRectangle`'s `(int)` cast truncates its x — the whole
    // expression, not just the half-width. W6-UI-CRAFT.
    let kw = fill[2] + 16.0;
    let cx = fill[0] + (fill[2] * 0.5).trunc();
    let kx = (cx + 1.0 - kw * 0.5).trunc();
    r.push_ui_rect([kx - 2.0, fy - 4.0], [kw + 4.0, 8.0], [0.0, 0.0, 0.0, 1.0]);
    r.push_ui_rect([kx, fy - 2.0], [kw, 4.0], [1.0; 4]);
}

/// The three text labels shared by the wind/rain/spawn sliders
/// (`ProvideSlider`'s `UIText` children): HAlign 1, VAlign 0/0.5/1, the
/// black-shadow cosmetic gap as the time slider's.
fn draw_slider_labels(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    panel: [f32; 4],
    labels: [&str; 3],
    mouse: Vec2,
) {
    let sizes: [[f32; 2]; 3] = std::array::from_fn(|i| {
        [
            hud_text_width(r, lookups, labels[i], 1.0),
            ui_text_height(1.0),
        ]
    });
    let rects = slider_label_rects(panel, sizes);
    for i in 0..3 {
        // The hovered label's shadow turns OurFavoriteColor
        // (`Button_OnMouseOver/Out`, `CreativePowers.cs:949-965`).
        let shadow = if in_rect(mouse, rects[i]) {
            color::tint(FAVORITE)
        } else {
            [0.0, 0.0, 0.0, 1.0]
        };
        ui_text_shadow(
            r,
            lookups,
            rects[i][0],
            rects[i][1],
            1.0,
            shadow,
            [1.0; 4],
            labels[i],
        );
    }
}

/// The wind slider (`ModifyWindDirectionAndStrength.ProvideSlider`,
/// `CreativePowers.cs:1222-1264`): the West/No Wind/East labels and the
/// live-target fill (`GetSliderValueInner`, `:1212-1215`).
fn draw_wind_slider(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    l: &Layout,
    wind_target: f32,
    mouse: Vec2,
) {
    let panel = weather_slider_panel(l);
    let v = crate::creative::wind_cache_from_target(wind_target);
    draw_slider_chrome(r, lookups, panel, v, [255, 69, 0, 255], [100, 149, 237, 255]);
    draw_slider_labels(
        r,
        lookups,
        panel,
        [
            &crate::lang::text("CreativePowers.WindWest"),
            &crate::lang::text("CreativePowers.WindNone"),
            &crate::lang::text("CreativePowers.WindEast"),
        ],
        mouse,
    );
}

/// The rain slider (`ModifyRainPower.ProvideSlider`, `:1361-1403`): the
/// Monsoon/Drizzle/Clear Sky labels and the live-`cloudAlpha` fill
/// (`GetSliderValueInner`, `:1351-1354`).
fn draw_rain_slider(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    l: &Layout,
    cloud_alpha: f32,
    mouse: Vec2,
) {
    let panel = weather_slider_panel(l);
    draw_slider_chrome(r, lookups, panel, cloud_alpha, [255, 69, 0, 255], [100, 149, 237, 255]);
    draw_slider_labels(
        r,
        lookups,
        panel,
        [
            &crate::lang::text("CreativePowers.WeatherMonsoon"),
            &crate::lang::text("CreativePowers.WeatherDrizzle"),
            &crate::lang::text("CreativePowers.WeatherClearSky"),
        ],
        mouse,
    );
}

/// The spawn-rate slider (`SpawnRateSliderPerPlayerPower.ProvideSlider`,
/// `:1633-1675`): the x10/x1/x0 labels and the raw-cache fill.
fn draw_spawn_slider(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    l: &Layout,
    m: &JourneyMenu,
    mouse: Vec2,
) {
    let panel = spawn_slider_panel(l);
    draw_slider_chrome(r, lookups, panel, m.spawn_rate_cache, [255, 69, 0, 255], [100, 149, 237, 255]);
    draw_slider_labels(r, lookups, panel, ["x10", "x1", "x0"], mouse);
}

/// The difficulty slider's filled colour (`UpdateSliderColorAndShowMultiplierMouseOver`,
/// `CreativePowers.cs:1159-1172`): `Main.masterMode` → `Main.hcColor`, else
/// `Main.expertMode` → `Main.mcColor`, else strength < 1 →
/// `Main.creativeModeColor`, else `Color.White`. In Journey
/// `Main.UpdateCreativeGameModeOverride` (`Main.cs:17569-17580`) feeds
/// `_gameModeDifficultyOverride` from `StrengthMultiplierToGiveNPCs`, so
/// `Main.Difficulty` (`Main.cs:2901-2927`) is the slider's strength PLUS the
/// For-the-Worthy `getGoodWorld` `+1` (`:2920-2923`): masterMode =
/// `Difficulty >= 3` (`:2897`), expertMode = `>= 2` (`:2899`). The `< 1`
/// creative check reads the raw `StrengthMultiplierToGiveNPCs` (`:1170`).
fn difficulty_fill_color(strength: f32, get_good_world: bool) -> [u8; 4] {
    let difficulty = strength + if get_good_world { 1.0 } else { 0.0 };
    if difficulty >= 3.0 {
        super::uistate::HC_COLOR
    } else if difficulty >= 2.0 {
        super::uistate::MC_COLOR
    } else if strength < 1.0 {
        super::uistate::CREATIVE_MODE_COLOR
    } else {
        [255, 255, 255, 255]
    }
}

/// The difficulty slider (`DifficultySliderPower.ProvideSlider`,
/// `CreativePowers.cs:1037-1053`): the four indication icons (Master/Expert/
/// Normal/Journey, top to bottom) and the cache fill. The fill colour is the
/// difficulty colour (`UpdateSliderColorAndShowMultiplierMouseOver`,
/// `:1159-1172`, [`difficulty_fill_color`]); the EmptyColor is Black
/// (`:1158`). `cache` is the tracked raw `_sliderCurrentValueCache`: its -1
/// sentinel reads the exact saved cache via [`difficulty_fill_cache`]
/// (A08-0131 / I10-5).
fn draw_difficulty_slider(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    l: &Layout,
    cache: f32,
    powers: &CreativePowers,
    get_good_world: bool,
    mouse: Vec2,
) {
    let panel = difficulty_slider_panel(l);
    let strength = powers.difficulty_strength();
    let filled = difficulty_fill_color(strength, get_good_world);
    let fill_cache = difficulty_fill_cache(cache, powers);
    draw_slider_chrome(r, lookups, panel, fill_cache, [0, 0, 0, 255], filled);
    // The indication icons (`AddIndication`, `CreativePowers.cs:1079-1100`):
    // the world-creation difficulty sheets, top to bottom Master/Expert/
    // Normal/Journey — the `wc_difficulty_icons` table is Creative/Normal/
    // Expert/Master, so the indices reverse.
    let icon_size = difficulty_icon_size(lookups); // c22676: shared helper
    let rects = difficulty_icon_rects(panel, icon_size);
    for (i, sheet) in [3usize, 2, 1, 0].iter().enumerate() {
        if let Some(s) = lookups.wc_difficulty_icons[*sheet] {
            // `AddIndication` sets `RemoveFloatingPointsFromDrawPosition = true`
            // (`CreativePowers.cs:1087`), and `UIImage.DrawSelf` floors the DRAW
            // position (`UIImage.cs:98-101`) - the layout rect stays fractional
            // for the hover/click test (`:2195`). Only y is fractional here.
            let mut d = rects[i];
            d[0] = d[0].floor();
            d[1] = d[1].floor();
            super::push_whole(r, lookups, &s, d, [1.0; 4]);
        }
    }
}

/// `CreativePowersHelper.IsAvailableForPlayer` (`CreativePowersHelper.cs:182-197`)
/// for the local player: `CanBeChangedByHostAlone` is open in single-player
/// (`Main.netMode == 0`) or to a host-authorised slot
/// (`Main.countsAsHostForGameplay[Main.myPlayer]`).
fn power_available(
    powers: &CreativePowers,
    id: PowerId,
    net_mode: u8,
    counts_as_host: bool,
) -> bool {
    powers.is_available_for_player(id, net_mode == 0 || counts_as_host)
}

/// `CreativePowersHelper.AddPermissionTextIfNeeded` (`CreativePowersHelper.cs:121-128`):
/// appends the localized no-permission line when the power is unavailable.
fn add_permission_text(mut text: String, available: bool) -> String {
    if !available {
        text.push('\n');
        text.push_str(&crate::lang::text(
            "CreativePowers.CantUsePowerBecauseOfNoPermissionFromServer",
        ));
    }
    text
}

/// `.NET Framework` `Single.ToString("P0")` (`Main.maxRaining.ToString("P0")`,
/// `CreativePowers.cs:1453`): multiplies by 100 and rounds midpoint ties away
/// from zero (`0.125` -> `"13%"`; `round_ties_even` would answer 12).
fn rain_percent_p0(max_raining: f32) -> i32 {
    (((max_raining as f64) * 100.0) + 0.5).floor() as i32
}

/// The time strip (`CreateTimePowerStrip`): the freeze toggle, the four
/// momentary buttons, the rate subcategory button, then the open slider.
#[allow(clippy::too_many_arguments)]
fn draw_time_strip(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    l: &Layout,
    m: &JourneyMenu,
    powers: &CreativePowers,
    net_mode: u8,
    counts_as_host: bool,
    mouse: Vec2,
    screen: Vec2,
    pulse: super::UiPulse,
    hover: &mut Hover,
) {
    let strip = time_strip(l);
    draw_strip_panel(r, lookups, strip);
    for i in 0..TIME_BUTTONS {
        let rect = strip_button(strip, i);
        let hovered = in_rect(mouse, rect);
        let selected = match i {
            0 => powers.toggle(crate::creative::PowerId::FreezeTime),
            5 => m.time_sub == 1,
            _ => false, // the momentary buttons never latch
        };
        let power_id = match i {
            0 => PowerId::FreezeTime,
            1 => PowerId::SetDay,
            2 => PowerId::SetNoon,
            3 => PowerId::SetNight,
            4 => PowerId::SetMidnight,
            _ => PowerId::TimeRate,
        };
        let available = power_available(powers, power_id, net_mode, counts_as_host);
        let picked = if i == 0 { FAVORITE } else { CATEGORY_PICKED };
        draw_power_button(
            r, lookups, rect, TIME_ICONS[i], selected, hovered,
            picked, INVENTORY_DEFAULT, 1.0, 0.7, available,
        );
        if hovered {
            let key = match i {
                0 => if selected { "CreativePowers.FreezeTime_Enabled" } else { "CreativePowers.FreezeTime_Disabled" },
                1 => "CreativePowers.StartDayImmediately",
                2 => "CreativePowers.StartNoonImmediately",
                3 => "CreativePowers.StartNightImmediately",
                4 => "CreativePowers.StartMidnightImmediately",
                _ => if selected { "CreativePowers.ModifyTimeRate_Opened" } else { "CreativePowers.ModifyTimeRate_Closed" },
            };
            let text = add_permission_text(crate::lang::text(key), available);
            super::tooltip::draw_mouse_text(r, lookups, mouse, &text, screen, pulse);
            hover.text_drawn = true;
        }
    }
    if m.time_sub == 1 {
        // I10-5/A08-0131: before the first drag (`time_rate_cache` at the -1
        // sentinel) the fill reads the exact persisted/network raw cache
        // (`CreativePowers::slider_cache`) like `GetSliderValueInner`, and
        // only reconstructs from the derived rate if that sidecar is absent.
        // After a drag the tracked raw cache follows the pointer (F2).
        let cache = time_rate_fill_cache(m.time_rate_cache, powers);
        draw_time_slider(r, lookups, l, cache, mouse);
        // The rate bar's hover text (`UpdateSliderAndShowMultiplierMouseOver`,
        // `CreativePowers.cs:991-998`): "x" + TargetTimeRate. The tooltip's
        // `IsMouseHovering` is the 12 px slider element (`UIVerticalSlider
        // .cs:100-107`'s drag rect is only the `_isReallyMouseOvered` test).
        let bar = slider_bar(time_slider_panel(l));
        if in_rect(mouse, bar) {
            let available = power_available(powers, PowerId::TimeRate, net_mode, counts_as_host);
            let text = add_permission_text(
                format!("x{}", time_rate_from_cache(cache) as i32),
                available,
            );
            super::tooltip::draw_mouse_text(r, lookups, mouse, &text, screen, pulse);
            hover.text_drawn = true;
        }
    }
}

/// The weather strip (`CreateWeatherPowerStrip`, `UICreativePowersMenu.cs:
/// 351-369`): the wind slider + freeze, the rain slider + freeze, then the
/// open slider panel. The freeze toggles latch on the powers
/// (`ASharedTogglePower.button_OnUpdate`, `CreativePowers.cs:511-525`).
#[allow(clippy::too_many_arguments)]
fn draw_weather_strip(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    l: &Layout,
    m: &JourneyMenu,
    powers: &CreativePowers,
    wind_current: f32,
    wind_target: f32,
    cloud_alpha: f32,
    max_raining: f32,
    net_mode: u8,
    counts_as_host: bool,
    mouse: Vec2,
    screen: Vec2,
    pulse: super::UiPulse,
    hover: &mut Hover,
) {
    let strip = weather_strip(l);
    draw_strip_panel(r, lookups, strip);
    for i in 0..WEATHER_BUTTONS {
        let rect = strip_button(strip, i);
        let hovered = in_rect(mouse, rect);
        let selected = match i {
            0 => m.weather_sub == 1,
            1 => powers.freeze_wind(),
            2 => m.weather_sub == 2,
            _ => powers.freeze_rain(),
        };
        let power_id = match i {
            0 => PowerId::WindStrength,
            1 => PowerId::FreezeWind,
            2 => PowerId::RainStrength,
            _ => PowerId::FreezeRain,
        };
        let available = power_available(powers, power_id, net_mode, counts_as_host);
        let picked = if i == 1 || i == 3 { FAVORITE } else { CATEGORY_PICKED };
        draw_power_button(
            r, lookups, rect, WEATHER_ICONS[i], selected, hovered,
            picked, INVENTORY_DEFAULT, 1.0, 0.7, available,
        );
        if hovered {
            let key = match i {
                0 => if selected { "CreativePowers.ModifyWindDirectionAndStrength_Opened" } else { "CreativePowers.ModifyWindDirectionAndStrength_Closed" },
                1 => if selected { "CreativePowers.FreezeWindDirectionAndStrength_Enabled" } else { "CreativePowers.FreezeWindDirectionAndStrength_Disabled" },
                2 => if selected { "CreativePowers.ModifyRainPower_Opened" } else { "CreativePowers.ModifyRainPower_Closed" },
                _ => if selected { "CreativePowers.FreezeRainPower_Enabled" } else { "CreativePowers.FreezeRainPower_Disabled" },
            };
            let text = add_permission_text(crate::lang::text(key), available);
            super::tooltip::draw_mouse_text(r, lookups, mouse, &text, screen, pulse);
            hover.text_drawn = true;
        }
    }
    match m.weather_sub {
        1 => {
            draw_wind_slider(r, lookups, l, wind_target, mouse);
            // The slider's hover text (`UpdateSliderAndShowMultiplierMouseOver`,
            // `CreativePowers.cs:1310-1327`): `(int)(windSpeedCurrent * 50f)`
            // mph, East when negative / West when positive, nothing at 0.
            let bar = slider_bar(weather_slider_panel(l));
            // `affectedElement.IsMouseHovering` is the 12 px slider element.
            if in_rect(mouse, bar) {
                // The C# reads `Main.windSpeedCurrent` (the lagging value),
                // while the fill above reads the target (`:1295`/`:1196`).
                let num = (wind_current * 50.0) as i32;
                let text = if num < 0 {
                    crate::lang::text_args("GameUI.EastWind", &[num.abs().to_string()])
                } else if num > 0 {
                    crate::lang::text_args("GameUI.WestWind", &[num.to_string()])
                } else {
                    String::new()
                };
                let available =
                    power_available(powers, PowerId::WindStrength, net_mode, counts_as_host);
                let text = add_permission_text(text, available);
                super::tooltip::draw_mouse_text(r, lookups, mouse, &text, screen, pulse);
                hover.text_drawn = true;
            }
        }
        2 => {
            draw_rain_slider(r, lookups, l, cloud_alpha, mouse);
            // `Main.maxRaining.ToString("P0")` (`:1453`) — the percent
            // with no decimals; the C# reads `Main.maxRaining` (the ramp
            // target), NOT the cloudAlpha the fill reads.
            let bar = slider_bar(weather_slider_panel(l));
            // `affectedElement.IsMouseHovering` is the 12 px slider element.
            if in_rect(mouse, bar) {
                // .NET Framework `ToString("P0")` rounds midpoint ties away
                // from zero (0.125 -> "13%"), not banker's rounding.
                let pct = rain_percent_p0(max_raining);
                // `NumberFormatInfo.PercentPositivePattern` of the ACTIVE
                // culture (Terraria sets `Thread.CurrentCulture`,
                // `LanguageManager.cs:95`): 0 = "n %", 1 = "n%". On the
                // game's .NET 4.0 (NLS) data only de-DE/fr-FR/es-ES use the
                // space. W6-UI-CRAFT.
                let text = if crate::lang::active_culture().percent_positive_pattern() == 0 {
                    format!("{pct} %")
                } else {
                    format!("{pct}%")
                };
                let available =
                    power_available(powers, PowerId::RainStrength, net_mode, counts_as_host);
                let text = add_permission_text(text, available);
                super::tooltip::draw_mouse_text(r, lookups, mouse, &text, screen, pulse);
                hover.text_drawn = true;
            }
        }
        _ => {}
    }
}

/// The personal strip (`CreatePersonalPowerStrip`): Godmode +
/// FarPlacementRange toggles, the spawn-rate subcategory button + its
/// slider panel.
#[allow(clippy::too_many_arguments)]
fn draw_personal_strip(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    l: &Layout,
    m: &JourneyMenu,
    powers: &CreativePowers,
    net_mode: u8,
    counts_as_host: bool,
    mouse: Vec2,
    screen: Vec2,
    pulse: super::UiPulse,
    hover: &mut Hover,
) {
    let strip = personal_strip(l);
    draw_strip_panel(r, lookups, strip);
    for i in 0..PERSONAL_BUTTONS {
        let rect = strip_button(strip, i);
        let hovered = in_rect(mouse, rect);
        let selected = match i {
            0 => powers.god_mode(),
            1 => powers.far_placement_range(),
            _ => m.personal_sub == 1,
        };
        let power_id = match i {
            0 => PowerId::Godmode,
            1 => PowerId::FarPlacementRange,
            _ => PowerId::SpawnRate,
        };
        let available = power_available(powers, power_id, net_mode, counts_as_host);
        let picked = if i == 2 { CATEGORY_PICKED } else { FAVORITE };
        draw_power_button(
            r, lookups, rect, PERSONAL_ICONS[i], selected, hovered,
            picked, INVENTORY_DEFAULT, 1.0, 0.7, available,
        );
        if hovered {
            let key = match i {
                0 => if selected { "CreativePowers.Godmode_Enabled" } else { "CreativePowers.Godmode_Disabled" },
                1 => if selected { "CreativePowers.InfinitePlacementRange_Enabled" } else { "CreativePowers.InfinitePlacementRange_Disabled" },
                _ => if selected { "CreativePowers.NPCSpawnRateSlider_Opened" } else { "CreativePowers.NPCSpawnRateSlider_Closed" },
            };
            let text = add_permission_text(crate::lang::text(key), available);
            super::tooltip::draw_mouse_text(r, lookups, mouse, &text, screen, pulse);
            hover.text_drawn = true;
        }
    }
    if m.personal_sub == 1 {
        draw_spawn_slider(r, lookups, l, m, mouse);
        // The slider's hover text (`UpdateSliderAndShowMultiplierMouseOver`,
        // `CreativePowers.cs:1721-1733`): "x" + the remapped factor at F2,
        // or the Disabled key at the exact-zero cache.
        let bar = slider_bar(spawn_slider_panel(l));
        // `affectedElement.IsMouseHovering` is the 12 px slider element.
        if in_rect(mouse, bar) {
            let text = if powers.spawn_rate_disabled() {
                crate::lang::text("CreativePowers.NPCSpawnRateSliderEnemySpawnsDisabled")
            } else {
                format!(
                    "x{}",
                    format_f2(crate::creative::spawn_rate_multiplier(m.spawn_rate_cache))
                )
            };
            let available = power_available(powers, PowerId::SpawnRate, net_mode, counts_as_host);
            let text = add_permission_text(text, available);
            super::tooltip::draw_mouse_text(r, lookups, mouse, &text, screen, pulse);
            hover.text_drawn = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Vec2 = Vec2::new(1600.0, 900.0);

    fn lay() -> Layout {
        layout(SCREEN, false, [36.0, 36.0], [74.0, 74.0], [124.0, 114.0])
    }

    #[test]
    fn layout_matches_the_source_table() {
        let l = lay();
        // `CreativeUI.cs:104`: (28, 267), the sheet's size.
        assert_eq!(l.toggle, [28.0, 267.0, 36.0, 36.0]);
        // `UICreativePowersMenu.cs:104-113`: Top 270, H = 900-290.
        assert_eq!(l.container, [0.0, 270.0, 1600.0, 610.0]);
        // The main strip: 48 x (44*7+4) = 312, centred → y = 270+149.
        assert_eq!(l.main_strip, [20.0, 419.0, 48.0, 312.0]);
        // The window: Left 80, Top 270+44, 480 x (610-88).
        assert_eq!(l.window, [80.0, 314.0, 480.0, 522.0]);
        // The research panel: 170x170 centred → y = 314 + (522-170)/2.
        assert_eq!(l.research_panel, [80.0, 490.0, 170.0, 170.0]);
        assert_eq!(l.cogs_box, [92.0, 490.0, 280.0, 170.0]);
        // The plate: inner (92,502,146,146), centred 74x74, Top -20.
        assert_eq!(l.plate, [128.0, 518.0, 74.0, 74.0]);
        // The piston: its own 124x114 frame centred in the same inner rect.
        assert_eq!(l.piston, [103.0, 498.0, 124.0, 114.0]);
        // The slot box: centred 48x48 in the plate, Top -15.
        assert_eq!(l.slot, [141.0, 516.0, 48.0, 48.0]);
        // The draw origin: centre - 26*0.85.
        assert_eq!(l.slot_draw, [165.0 - 22.1, 540.0 - 22.1]);
        // The confirm: 124x30 at the inner bottom.
        assert_eq!(l.confirm, [103.0, 618.0, 124.0, 30.0]);
        // The duplication panel/list/scrollbar.
        assert_eq!(l.dup_panel, [80.0, 352.0, 480.0, 484.0]);
        assert_eq!(l.dup_inner, [92.0, 364.0, 456.0, 460.0]);
        assert_eq!(l.list, [92.0, 392.0, 431.0, 432.0]);
        assert_eq!(l.scrollbar, [528.0, 396.0, 20.0, 424.0]);
        assert_eq!(l.filter_strip, [100.0, 318.0, 440.0, 40.0]);
    }

    /// c2510 (`UIText.cs:185-188`) — the progress/confirm labels and the
    /// x24/x12/x1 slider labels are non-wrapped `UIText`s whose height is
    /// fixed at `(large ? 32 : 16) * _textScale` (12.8 at 0.8, 16 at 1.0),
    /// NOT the measured `MouseText` line spacing (29 px). With the DrawSelf
    /// `-2 * scale` origin (`:137-138`), the C# baselines land as
    /// `UICreativeInfiniteItemsDisplay.cs:256-263` / `:275-280` and
    /// `CreativePowers.cs:898-927` place them.
    #[test]
    fn c2510_ui_text_height_is_the_fixed_16px_scaled_box() {
        assert_eq!(ui_text_height(1.0), 16.0);
        assert!((ui_text_height(0.8) - 12.8).abs() < 1e-6);
        let l = lay();
        let th = ui_text_height(0.8);
        // Progress label: inner (92,502,146,146), Top 10, VAlign 0.5.
        let progress_draw_y =
            (l.research_panel[1] + 12.0) + (146.0 - th) * 0.5 + 10.0 - 2.0 * 0.8;
        assert!(
            (progress_draw_y - 577.0).abs() < 1e-4,
            "progress y {progress_draw_y}"
        );
        // Confirm label: confirm.y+12 inner (100x6), VAlign 0.5.
        let confirm_draw_y = l.confirm[1] + 12.0 + (6.0 - th) * 0.5 - 2.0 * 0.8;
        assert!(
            (confirm_draw_y - (l.confirm[1] + 7.0)).abs() < 1e-4,
            "confirm y {confirm_draw_y}"
        );
        // x24/x12/x1 (scale 1, no large): top/middle/bottom VAlign anchors in
        // the inner 63x156 strip, then DrawSelf's -2*scale origin.
        let rects = time_label_rects(l.research_panel, [[0.0, ui_text_height(1.0)]; 3]);
        let inner_y = l.research_panel[1] + 12.0;
        assert!((rects[0][1] - inner_y).abs() < 1e-6);
        assert!((rects[1][1] - (inner_y + (156.0 - 16.0) * 0.5)).abs() < 1e-6);
        assert!((rects[2][1] - (inner_y + 156.0 - 16.0)).abs() < 1e-6);
        // DrawSelf's `-2 * scale` origin: top baseline 500, bottom 640, the
        // C# `inner.y + 68` / `inner.y + 138` from the finding.
        assert!((rects[0][1] - 2.0 - 500.0).abs() < 1e-6);
        assert!((rects[2][1] - 2.0 - 640.0).abs() < 1e-6);
    }

    /// W6-UI-CRAFT-1: the duplication tabs are 40x46 frames hung off a 40 px
    /// strip, and `UIElement.GetElementAt` only descends while the strip's own
    /// `ContainsPoint` passes (`UIElement.cs:330`), so the 6 px overflow is
    /// neither hoverable nor clickable — same rule as the crafting strip.
    #[test]
    fn the_duplication_filter_strip_clips_to_forty_px() {
        let l = lay();
        let b = crate::ui::crafting::filter_button_rect(l.filter_strip, 3);
        assert_eq!(b, [220.0, 318.0, 40.0, 46.0]);
        // Inside both the strip and the frame.
        assert_eq!(filter_hit(&l, Vec2::new(b[0] + 20.0, b[1] + 20.0)), Some(3));
        // Inside the drawn 46 px frame, below the 358 strip bottom.
        let overflow = Vec2::new(b[0] + 20.0, l.filter_strip[1] + l.filter_strip[3] + 3.0);
        assert!(in_rect(overflow, b), "the frame is still drawn there");
        assert_eq!(filter_hit(&l, overflow), None);
        assert!(!crate::ui::crafting::filter_button_hovered(
            l.filter_strip,
            3,
            overflow
        ));
    }

    #[test]
    fn the_short_screen_shifts_the_open_toggle() {
        // `CreativeUI.cs:108-111`: +52*0.85 while Enabled on screenH < 650.
        let l = layout(Vec2::new(1280.0, 600.0), true, [36.0, 36.0], [74.0, 74.0], [124.0, 114.0]);
        assert_eq!(l.toggle[0], 28.0 + 52.0 * 0.85);
        let closed = layout(Vec2::new(1280.0, 600.0), false, [36.0, 36.0], [74.0, 74.0], [124.0, 114.0]);
        assert_eq!(closed.toggle[0], 28.0);
    }

    #[test]
    fn the_strip_buttons_ride_the_44_pitch() {
        let l = lay();
        assert_eq!(strip_button(l.main_strip, 0), [24.0, 423.0, 40.0, 40.0]);
        assert_eq!(strip_button(l.main_strip, 6), [24.0, 423.0 + 264.0, 40.0, 40.0]);
    }

    #[test]
    fn the_category_toggle_closes_the_open_one() {
        // `ToggleCategory` (`UICreativePowersMenu.cs:301-312`).
        assert_eq!(toggle_category(CATEGORY_NONE, 2), 2);
        assert_eq!(toggle_category(2, 2), CATEGORY_NONE);
        assert_eq!(toggle_category(2, 1), 1);
    }

    #[test]
    fn the_progress_text_arms_match_the_source() {
        let mut t = ResearchTracker::default();
        t.register_sacrifice(8, 40);
        let empty = EMPTY_SLOT;
        // Empty slot, no memory → "???" (`:421`).
        assert_eq!(progress_text(&empty, (0, 0, 0), &t), "???");
        // Empty slot, partial memory → "(had/needed)" (`:415-418`).
        assert_eq!(progress_text(&empty, (8, 60, 100), &t), "(60/100)");
        // Completed memory (had == needed) → "???" (`:415`'s inequality).
        assert_eq!(progress_text(&empty, (8, 100, 100), &t), "???");
        // A filled slot prints its own numbers (`:432`).
        let torch = ItemSlot { kind: 8, name: "Torch", count: 5, prefix: 0 };
        assert_eq!(progress_text(&torch, (0, 0, 0), &t), "(40/100)");
        // The capless kind prints "X" (`:426-429`).
        let capless = ItemSlot { kind: 6196, name: "?", count: 1, prefix: 0 };
        assert_eq!(progress_text(&capless, (0, 0, 0), &t), "X");
    }

    #[test]
    fn the_piston_ladder_and_cog_speeds_match() {
        // `:341-346`: at rest frame 0; the ladder over the progress.
        assert_eq!(piston_frame(0), 0);
        assert_eq!(piston_frame(60), 1); // progress 0
        assert_eq!(piston_frame(54), 2); // progress 0.1 >= 1/15
        assert_eq!(piston_frame(6), 8); // progress 0.9
        assert_eq!(piston_frame(1), 8);
        // The cog step at the animation's END (progress 1): lerp 0 -> base 0.05.
        let step = cog_step(0);
        assert!((step[0] - 0.1).abs() < 1e-6);
        assert!((step[1] - 0.05 * 1.1428572).abs() < 1e-6);
        assert!((step[2] + 0.05).abs() < 1e-6);
        // At REST (timeLeft 60 -> progress 0) `GetLerpValue(1, .7, 0)` is 1:
        // num = 0.05*3, so the small pair spins at 0.3.
        let fast = cog_step(60);
        assert!((fast[0] - 0.3).abs() < 1e-6);
    }

    #[test]
    fn the_sacrifice_maths_clamp_and_complete() {
        let mut t = ResearchTracker::default();
        t.register_sacrifice(8, 90);
        // needed 10, stack 25 → take 10, done, excess 15.
        assert_eq!(sacrifice_amounts(8, 25, &t), Some((10, true)));
        // needed 10, stack 4 → take 4, not done.
        assert_eq!(sacrifice_amounts(8, 4, &t), Some((4, false)));
        // The capless kind refuses.
        assert_eq!(sacrifice_amounts(6196, 5, &t), None);
        let mut m = JourneyMenu::default();
        m.sacrifice = ItemSlot { kind: 8, name: "Torch", count: 25, prefix: 0 };
        assert!(sacrifice_confirm(&mut m, &mut t), "the excess returns");
        assert_eq!(m.sacrifice.count, 15);
        assert_eq!(t.sacrificed(8), 100);
        assert!(m.research_complete);
        assert_eq!(m.anim_left, 60);
        assert_eq!(m.remembered, (8, 100, 100));
        // A full row refuses (`:298-301`).
        assert_eq!(sacrifice_amounts(8, 15, &t), None);
    }

    /// A09-0151 — `CreativeUI.SacrificeItem`'s `!Main.ServerSideCharacter`
    /// local-register gate (`CreativeUI.cs:308-313`): `sacrifice_confirm_report`
    /// yields the `(itemId, amount)` pair the App reports via module 7 and,
    /// with `register_local = false`, leaves the local tracker untouched.
    #[test]
    fn a09_0151_sacrifice_confirm_report_returns_taken_pair_and_honors_local_gate() {
        let mut t = ResearchTracker::default();
        let mut m = JourneyMenu::default();
        m.sacrifice = ItemSlot { kind: 8, name: "Torch", count: 25, prefix: 0 };
        let (excess, report) = sacrifice_confirm_report(&mut m, &mut t, false);
        assert!(!excess, "the whole stack drained (25 <= needed 100)");
        assert_eq!(report, Some((8, 25)));
        assert_eq!(m.sacrifice.count, 0);
        assert_eq!(t.sacrificed(8), 0, "SSC skips the local RegisterItemSacrifice");
        let mut m = JourneyMenu::default();
        m.sacrifice = ItemSlot { kind: 8, name: "Torch", count: 10, prefix: 0 };
        let (excess, report) = sacrifice_confirm_report(&mut m, &mut t, true);
        assert!(!excess);
        assert_eq!(report, Some((8, 10)));
        assert_eq!(t.sacrificed(8), 10);
        let mut empty = JourneyMenu::default();
        assert_eq!(
            sacrifice_confirm_report(&mut empty, &mut t, true),
            (false, None),
            "nothing offered → no report"
        );
    }

    #[test]
    fn a_fresh_menu_holds_no_slider_lock() {
        // a13-jour-01-2 — `UISliderBase.CurrentLockedSlider` (`UISliderBase.cs:13`)
        // is null until a press aims a slider (`UIVerticalSlider.cs:71-74`) and
        // is released on `!Main.mouseLeft` (`:42-45`).
        let m = JourneyMenu::default();
        assert!(!m.slider_lock);
        assert!(!m.slider_hovered, "UIVerticalSlider._alreadyHovered starts false");
        assert!(!m.slider_sounded_usage, "UIVerticalSlider._soundedUsage starts false");
    }

    #[test]
    fn the_animation_ticks_the_timer_and_fires_the_cues() {
        let mut m = JourneyMenu::default();
        m.anim_left = 58;
        m.research_complete = true;
        // `RefreshElementsOrder` appends the display (whose OnUpdate decrements
        // the timer) only for options 1/2 (`UICreativePowersMenu.cs:436-446`);
        // the timer freezes off-page (B10), so the test must sit on research.
        m.category = CATEGORY_RESEARCH;
        let mut rng = tr_core::UnifiedRandom::new(7);
        let cues = std::cell::RefCell::new(Vec::new());
        let mut play = |c: &str| cues.borrow_mut().push(c.to_string());
        // 58 -> 57: no cue yet (the visual pass sees the decremented timer,
        // `UpdateSacrificeAnimation` runs before the panel's `OnUpdate`).
        tick_animation(&mut m, true, &mut rng, &mut play);
        assert!(cues.borrow().is_empty());
        assert_eq!(m.anim_left, 57);
        // 57 -> 56: the thunk (one of Research_1..3) + 15 sparks.
        tick_animation(&mut m, true, &mut rng, &mut play);
        assert_eq!(cues.borrow().len(), 1);
        assert!(["Research_1", "Research_2", "Research_3"].contains(&cues.borrow()[0].as_str()));
        assert_eq!(m.sparks.len(), 15);
        // Every spark starts at scale 0.6 - 1/60 after the first integration
        // and carries the -2 y bias.
        for p in &m.sparks {
            assert!((p.scale - (0.6 - 1.0 / 60.0)).abs() < 1e-6);
            assert!(p.vel[1] <= -2.0 + 0.16350001 + 1e-5);
        }
        // Run down to 40: the completion chime.
        while m.anim_left > 39 {
            tick_animation(&mut m, true, &mut rng, &mut play);
        }
        assert!(cues.borrow().iter().any(|c| c == "Research_0"));
        assert!(!m.research_complete);
        // With `research_page=false` while the display stays mounted (the menu
        // still sits on CATEGORY_RESEARCH) the timer still decrements, no cues.
        m.anim_left = 56;
        let n = cues.borrow().len();
        tick_animation(&mut m, false, &mut rng, &mut play);
        assert_eq!(cues.borrow().len(), n);
        assert_eq!(m.anim_left, 55);
    }

    #[test]
    fn the_grid_sorts_unlocked_then_creative_id_then_alphabetical() {
        let mut t = ResearchTracker::default();
        t.register_sacrifice(8, 100); // Torch, fully + newly
        t.clear_newly_researched(8);
        t.register_sacrifice(97, 99); // Musket Ball, fully + newly
        t.register_sacrifice(2, 5); // Dirt Block, partial
        let items = grid_items(&t, &FilterBoard::default(), "", None, 3);
        // Newly first (Musket Ball), then fully (Torch), then partial.
        assert_eq!(items, vec![97, 8, 2]);
        // Same unlock rank: `ByCreativeSortingId` (Torches 20) beats the
        // alphabetical order (Mushroom is a LifePotion at 50), so Torch leads.
        let mut same = ResearchTracker::default();
        same.register_sacrifice(8, 5);
        same.register_sacrifice(5, 5);
        assert_eq!(grid_items(&same, &FilterBoard::default(), "", None, 3), vec![8, 5]);
        // The filter narrows (`UpdateContents`' FitsFilter, `:542`).
        let mut f = FilterBoard::default();
        f.click(0); // Weapon
        // `ItemFilters.Weapon.FitsFilter` is `damage > 0` (`ItemFilters.cs:
        // 193-196`); the Musket Ball (97) carries damage, so only it survives.
        assert_eq!(grid_items(&t, &f, "", None, 3), vec![97]);
    }

    /// `ItemFilters.BySearch` (`ItemFilters.cs:28-48`): the tooltip-line
    /// substring scan, case-insensitive; the whitespace gate passes all.
    #[test]
    fn the_search_filter_scans_the_tooltip_lines() {
        let mut t = ResearchTracker::default();
        t.register_sacrifice(8, 100); // Torch
        t.register_sacrifice(2, 5); // Dirt Block
        // The name row matches case-insensitively.
        let items = grid_items(&t, &FilterBoard::default(), "torch", None, 3);
        assert_eq!(items, vec![8]);
        let items = grid_items(&t, &FilterBoard::default(), "DIRT", None, 3);
        assert_eq!(items, vec![2]);
        // A whitespace search passes everything (`SetSearchFilter`,
        // `EntryFilterer.cs:87-91`).
        assert_eq!(grid_items(&t, &FilterBoard::default(), "   ", None, 3).len(), 2);
        // A miss narrows to nothing.
        assert!(grid_items(&t, &FilterBoard::default(), "zzz", None, 3).is_empty());
        // The tooltip rows scan too: the Torch's "Provides light when..." —
        // the ItemTooltip row (`Lang._itemTooltipCache`).
        let torch_tip = crate::lang::item_tooltip(8);
        if !torch_tip.is_empty() && torch_tip != "ItemTooltip.Torch" {
            let word = torch_tip.split_whitespace().next().unwrap();
            assert!(search_fits(8, word, None, 3, &t), "the tooltip row scans: {word}");
        }
        // W4-c24c: the search entry's context stays -1 (`Item.cs:114`) — the
        // Journey sacrifice row is outside the whitelist, so its text never
        // matches even for a partial kind in a Journey session.
        let mut partial = ResearchTracker::default();
        partial.register_sacrifice(2, 5);
        assert!(!search_fits(2, "more to unlock", None, 3, &partial));
    }

    /// The new sliders' panel geometry (`ProvideSlider` widths + the
    /// `CreateSubcategoryButton` Left offsets).
    #[test]
    fn the_new_slider_panels_match_the_source() {
        let l = lay();
        // The weather panels: 132x180 at Left 140, VAlign 0.5.
        assert_eq!(weather_slider_panel(&l), [140.0, 485.0, 132.0, 180.0]);
        // The spawn panel: 77x180, same Left.
        assert_eq!(spawn_slider_panel(&l), [140.0, 485.0, 77.0, 180.0]);
        // The difficulty panel: 82x180 at Left 80 (depth 1).
        assert_eq!(difficulty_slider_panel(&l), [80.0, 485.0, 82.0, 180.0]);
        // The bar geometry matches the time slider's shape.
        let panel = weather_slider_panel(&l);
        assert_eq!(slider_bar(panel), time_slider_bar([panel[0], panel[1], 87.0, 180.0]));
        // The difficulty icons' click caches, top to bottom.
        assert_eq!(DIFFICULTY_ICON_CACHES, [1.0, 0.66, 0.33, 0.0]);
        // The icon rects: HAlign 1 + Left 4, Top +2, the four y anchors.
        let rects = difficulty_icon_rects(difficulty_slider_panel(&l), [32.0, 32.0]);
        let inner_x = 80.0 + 12.0;
        let inner_w = 82.0 - 24.0;
        assert_eq!(rects[0][0], inner_x + inner_w - 32.0 + 4.0);
        assert_eq!(rects[0][1], 485.0 + 12.0 + 2.0);
        assert_eq!(rects[3][1], 485.0 + 12.0 + (156.0 - 32.0) + 2.0);
    }

    #[test]
    fn the_grid_geometry_matches_the_dynamic_collection() {
        let l = lay();
        // 431 / 44 = 9 columns (`UpdateSize`, integer division).
        assert_eq!(grid_cols(l.list), 9);
        // startX = center - 44*9/2 = (92+215) - 198 = 109.
        let cell = grid_cell(l.list, 0.0, 0);
        assert_eq!(cell, [109.0, 392.0, 44.0, 44.0]);
        let cell9 = grid_cell(l.list, 0.0, 9);
        assert_eq!(cell9, [109.0, 436.0, 44.0, 44.0]);
        // The scroll shifts the lattice up.
        assert_eq!(grid_cell(l.list, 44.0, 0)[1], 348.0);
        assert_eq!(grid_height(10, 9), 88.0);
        // The hit clips to the list.
        assert_eq!(grid_hit(l.list, 0.0, 20, Vec2::new(120.0, 400.0)), Some(0));
        assert_eq!(grid_hit(l.list, 0.0, 20, Vec2::new(600.0, 400.0)), None);
    }

    /// K7-2: `UIList.DrawSelf` runs `SetView` every frame
    /// (`UIList.cs:177-184` → `:101-105` → `:130-137` →
    /// `UIScrollbar.cs:72-78`), so shrinking the list under a stale
    /// wheel/drag scroll collapses the view to the clamped tail instead of
    /// culling every cell.
    #[test]
    fn the_effective_scroll_clamps_after_a_filter_shrink() {
        let list = lay().list; // 9 cols, view 432
        // 200 items → ceil(200/9)=23 rows = 1012 px; max = 1012 - 432 = 580.
        assert_eq!(effective_scroll(200, list, 500.0), 500.0);
        assert_eq!(effective_scroll(200, list, 9999.0), 580.0);
        // 8 items → one row (44 px) shorter than the view: clamp to 0.
        assert_eq!(effective_scroll(8, list, 580.0), 0.0);
        // The top clamp.
        assert_eq!(effective_scroll(200, list, -10.0), 0.0);
    }

    /// K7-1: the creative-power icon is a `UIImageFramed` child
    /// (`CreativePowersHelper.GetIconImage`, `:101-112`) with `Color.White`
    /// (`UIImageFramed.cs:22,45-48`); `GroupOptionButton._iconTexture` is null
    /// (ctor `iconTexturePath: null`), so the hover/selected
    /// `Lerp(color, White, 0.7) * opacity` tint (`GroupOptionButton.cs:242-250`)
    /// never applies.
    #[test]
    fn the_power_icon_is_always_white() {
        assert_eq!(power_icon_tint(false, false), [1.0; 4]);
        assert_eq!(power_icon_tint(true, false), [1.0; 4], "hover must not dim");
        assert_eq!(power_icon_tint(false, true), [1.0; 4], "selected must not dim");
    }

    #[test]
    fn the_time_rate_remap_rounds_bankers() {
        // `CreativePowers.cs:882-885`: Remap(v,0,1,1,24) then Math.Round.
        assert_eq!(time_rate_from_cache(0.0), 1.0);
        assert_eq!(time_rate_from_cache(1.0), 24.0);
        assert_eq!(time_rate_from_cache(0.5), 12.0); // 12.5 → ties-to-even
    }

    #[test]
    fn rain_percent_rounds_like_dotnet_p0_and_permission_gates_the_ui() {
        // .NET Framework `ToString("P0")` rounds midpoint ties away from zero.
        assert_eq!(rain_percent_p0(0.125), 13);
        assert_eq!(rain_percent_p0(0.625), 63);
        assert_eq!(rain_percent_p0(0.0), 0);
        assert_eq!(rain_percent_p0(1.0), 100);
        // `CreativePowersHelper.IsAvailableForPlayer` (`CreativePowersHelper.cs:182-197`).
        let mut p = CreativePowers::new();
        p.set_permission_level(
            PowerId::RainStrength,
            crate::creative::PowerPermissionLevel::CanBeChangedByHostAlone,
        );
        assert!(power_available(&p, PowerId::RainStrength, 0, false));
        assert!(power_available(&p, PowerId::RainStrength, 1, true));
        assert!(!power_available(&p, PowerId::RainStrength, 1, false));
        // `AddPermissionTextIfNeeded` (`CreativePowersHelper.cs:121-128`).
        let blocked = add_permission_text("x1".to_string(), false);
        assert_eq!(
            blocked,
            format!(
                "x1\n{}",
                crate::lang::text("CreativePowers.CantUsePowerBecauseOfNoPermissionFromServer")
            )
        );
        assert_eq!(add_permission_text("x1".to_string(), true), "x1");
    }

    #[test]
    fn the_slider_value_inverts_the_fill() {
        let panel = time_slider_panel(&lay());
        let bar = time_slider_bar(panel);
        let f = slider_fill_rect(bar);
        assert_eq!(slider_value_at(bar, f[1] + f[3]), 0.0);
        assert_eq!(slider_value_at(bar, f[1]), 1.0);
        assert!((slider_value_at(bar, f[1] + f[3] * 0.5) - 0.5).abs() < 1e-6);
    }

    /// I10-5 — the load-time inverses round-trip the C# slider payloads
    /// (`CreativePowers.cs:972-981`, `:1186-1190`).
    #[test]
    fn i10_5_the_slider_cache_inverses_round_trip() {
        for rate in [1.0, 2.0, 7.0, 12.0, 24.0] {
            let cache = time_rate_cache_from_rate(rate);
            assert_eq!(time_rate_from_cache(cache), rate, "rate {rate}");
        }
        for strength in [0.5, 0.75, 1.0, 1.5, 2.0, 3.0] {
            let cache = difficulty_cache_from_strength(strength);
            assert!(
                (crate::creative::difficulty_strength_from_cache(cache) - strength).abs()
                    < 1e-6,
                "strength {strength}"
            );
        }
    }

    /// A08-0131 — `CreativePowers.cs:600-612` (`GetSliderValue`/
    /// `GetSliderValueInner`): while the menu keeps its -1 "not dragged yet"
    /// sentinel after a world load / net sync, the slider fill reads the
    /// exact raw `_sliderCurrentValueCache` (`CreativePowers::slider_cache`,
    /// `:977-981`/`:1186-1190`), not the quantised inverse of the derived
    /// rate/strength.
    #[test]
    fn a08_0131_slider_fill_reads_the_exact_raw_cache() {
        let menu = JourneyMenu::default();
        assert_eq!(menu.time_rate_cache, -1.0);
        assert_eq!(menu.difficulty_cache, -1.0);
        let mut powers = CreativePowers::new();
        for (cache, rate) in [(0.5f32, 12.0f32), (0.37, 10.0)] {
            powers.set_slider_from_cache(PowerId::TimeRate, cache);
            assert_eq!(powers.slider(PowerId::TimeRate), rate);
            assert_eq!(time_rate_fill_cache(menu.time_rate_cache, &powers), cache);
            assert!(
                (time_rate_cache_from_rate(rate) - cache).abs() > 1e-4,
                "the quantised inverse would differ"
            );
        }
        assert_eq!(time_rate_fill_cache(0.75, &powers), 0.75, "a drag tracks the pointer");
        // 0.75 -> strength 2.25, whose canonical inverse is 0.74875.
        powers.set_slider_from_cache(PowerId::Difficulty, 0.75);
        assert!((powers.difficulty_strength() - 2.25).abs() < 1e-6);
        assert_eq!(difficulty_fill_cache(menu.difficulty_cache, &powers), 0.75);
        assert_eq!(difficulty_fill_cache(0.2, &powers), 0.2, "a drag tracks the pointer");
    }

    #[test]
    fn the_blocked_gate_matches_the_source() {
        // `CreativeUI.cs:47-65`.
        assert!(blocked(true, false, false));
        assert!(blocked(true, false, true), "talking blocks even with crafting");
        assert!(!blocked(false, true, true), "the visible crafting unblocks");
        assert!(blocked(false, true, false));
        assert!(!blocked(false, false, false));
    }

    /// c2508 (`ItemFilters.cs:38` → `Main.cs:21072`, `:21105`/`:21111`/`:21117`,
    /// `:21166-21169`, the `<=7` word `tip[19]` at `:21190-21192`): the BySearch tooltip scan reads the real `LocalPlayer` held
    /// context — the held slot's crit, `HasItem(905)` and `selectedItem.type`
    /// — instead of zeroes.
    #[test]
    fn c2508_search_filter_uses_the_held_crit_coin_gun_and_held_kind() {
        let world = tr_core::World::new("t".into(), 10, 10);
        let player = crate::player::Player::spawn(&world);
        let t = ResearchTracker::default();
        let crit_suffix = crate::lang::tip(5);

        // Held crit: Flintlock Pistol (95, crit 6) held, Sunfury (220, crit 7)
        // hovered, melee crit 30 → 30 - 6 + 7 = 31 (was 30 - 0 + 7 = 37).
        let mut held = player.clone();
        held.melee_crit = 30;
        held.held_item_kind = 95;
        assert!(
            search_fits(220, &format!("31{crit_suffix}"), Some(&held), 3, &t),
            "the held item's crit is subtracted (Main.cs:21105)"
        );
        assert!(
            !search_fits(220, &format!("37{crit_suffix}"), Some(&held), 3, &t),
            "the zero held_crit arm is gone"
        );

        // Coin Gun 905 in the 58-slot carry grid: Copper Coin (71) shows the
        // damage row (Main.cs:21072) only with the gun.
        let coin_damage = format!("25{}", crate::lang::tip(3));
        let mut no_gun = player.clone();
        no_gun.carried_kinds.clear();
        assert!(
            !search_fits(71, &coin_damage, Some(&no_gun), 3, &t),
            "coins 71-74 hide the damage row without the Coin Gun"
        );
        let mut gun = no_gun.clone();
        gun.carried_kinds = vec![905];
        assert!(
            search_fits(71, &coin_damage, Some(&gun), 3, &t),
            "HasItem(905) admits the coin damage row"
        );

        // Held kind: Psycho Knife (3106) held AND hovered doubles its shown
        // knockback at stealth 0 (3.5 → 7.0, the <=7 word tip[19]; the
        // unheld arm answers 3.5 → tip[17]).
        let mut knife = player.clone();
        knife.stealth = 0.0;
        knife.held_item_kind = 3106;
        assert!(
            search_fits(3106, &crate::lang::tip(19), Some(&knife), 3, &t),
            "the Psycho Knife self-hold arm (Main.cs:21166-21169)"
        );
        let mut unheld = knife.clone();
        unheld.held_item_kind = 0;
        assert!(
            !search_fits(3106, &crate::lang::tip(19), Some(&unheld), 3, &t),
            "a different held kind keeps the base knockback word"
        );
    }

    /// c2509 (`UICreativeInfiniteItemsDisplay.cs:221-227`, `:249-255` +
    /// `UIElement.cs:330-338`, `:360-363`): the 48x48 slot is a child of the
    /// 74x74 plate with Top -15, so its top 2 px sit above the plate and the
    /// parent `ContainsPoint` clip refuses them.
    #[test]
    fn c2509_sacrifice_slot_hit_is_clipped_to_the_plate() {
        let l = lay();
        assert_eq!(l.plate, [128.0, 518.0, 74.0, 74.0]);
        assert_eq!(l.slot, [141.0, 516.0, 48.0, 48.0]);
        // Inside the slot but above the plate: refused.
        assert!(in_rect(Vec2::new(l.slot[0] + 10.0, l.slot[1] + 1.0), l.slot));
        assert!(!sacrifice_slot_hit(&l, Vec2::new(l.slot[0] + 10.0, l.slot[1] + 1.0)));
        // Inside both: accepted.
        assert!(sacrifice_slot_hit(&l, Vec2::new(l.slot[0] + 10.0, l.plate[1] + 1.0)));
        assert!(sacrifice_slot_hit(&l, Vec2::new(l.slot[0] + 10.0, l.slot[1] + 24.0)));
    }

    /// c2511 (`UISearchBar.cs:91-114`): `_text.MinWidth` includes the 12 px
    /// panel padding on both sides (`UITextPanel.cs:132-134`, `UIPanel.cs:32`),
    /// so the duplication search trims to `box.width - 24` (431 → 407), not
    /// `-12` (419).
    #[test]
    fn c2511_search_trim_bound_is_box_width_minus_24() {
        let l = lay();
        assert_eq!(search_box_rect(&l)[2], 431.0);
        assert_eq!(duplication_search_trim_width(431.0), 407.0);
        assert_eq!(duplication_search_trim_width(20.0), 0.0);
    }

    /// c2512 (`CreativePowers.cs:1159-1172`): the fill picks `Main.hcColor`
    /// when `Main.masterMode` (Difficulty >= 3), `Main.mcColor` when
    /// `Main.expertMode` (>= 2), else white at strength >= 1, else
    /// `Main.creativeModeColor`. Journey's `Main.Difficulty` is the slider
    /// strength (`Main.cs:17569-17580`) plus the `getGoodWorld` +1
    /// (`Main.cs:2920-2923`, c22674).
    #[test]
    fn c2512_difficulty_fill_color_follows_the_expert_and_master_branches() {
        use crate::ui::uistate::{CREATIVE_MODE_COLOR, HC_COLOR, MC_COLOR};
        assert_eq!(difficulty_fill_color(0.5, false), CREATIVE_MODE_COLOR);
        assert_eq!(difficulty_fill_color(0.95, false), CREATIVE_MODE_COLOR);
        assert_eq!(difficulty_fill_color(1.0, false), [255, 255, 255, 255]);
        assert_eq!(difficulty_fill_color(1.95, false), [255, 255, 255, 255]);
        assert_eq!(difficulty_fill_color(2.0, false), MC_COLOR);
        assert_eq!(difficulty_fill_color(2.0, false), [255, 153, 0, 255]);
        assert_eq!(difficulty_fill_color(2.95, false), MC_COLOR);
        assert_eq!(difficulty_fill_color(3.0, false), HC_COLOR);
        assert_eq!(difficulty_fill_color(3.0, false), [255, 38, 25, 255]);
        // c22674: For-the-Worthy Journey world (`getGoodWorld`) adds +1 to
        // `Main.Difficulty` for the master/expert branches; the creative
        // check stays on the raw strength.
        assert_eq!(difficulty_fill_color(1.0, true), MC_COLOR);
        assert_eq!(difficulty_fill_color(2.0, true), HC_COLOR);
        assert_eq!(difficulty_fill_color(0.5, true), CREATIVE_MODE_COLOR);
    }

    /// c22653 (`UICreativeInfiniteItemsDisplay.cs:73,542-547,564-577`,
    /// `ItemsSacrificedUnlocksTracker.cs:106-109`): the sorted `_itemList`
    /// snapshot is rebuilt only by `UpdateContents` (a LastEditId change, a
    /// filter click or a search edit); the hover
    /// `ClearNewlyResearchedStatus` removes the newly flag without marking the
    /// tracker dirty, so the grid must NOT re-sort under the cursor.
    #[test]
    fn c22653_grid_keeps_its_sorted_snapshot_until_an_update_contents_trigger() {
        let mut t = ResearchTracker::default();
        t.register_sacrifice(8, 9999); // Torch: fully researched, not newly
        t.clear_newly_researched(8);
        t.register_sacrifice(2, 9999); // Dirt Block: fully + newly
        assert_eq!(
            grid_items(&t, &FilterBoard::default(), "", None, 3),
            vec![2, 8],
            "the newly-researched Dirt Block leads"
        );
        let edits = t.last_edit_id();
        t.clear_newly_researched(2); // the hover clear (UICreativeItemGrid.cs:28)
        assert_eq!(
            t.last_edit_id(),
            edits,
            "ClearNewlyResearchedStatus does not bump LastEditId"
        );
        assert_eq!(
            grid_items(&t, &FilterBoard::default(), "", None, 3),
            vec![2, 8],
            "hover keeps the sorted _itemList order"
        );
        // A search edit triggers UpdateContents: both are now fully
        // non-newly, so ByCreativeSortingId puts Torch (group 20) ahead of
        // the Dirt Block (group 120) — the rebuild picks the cleared flag up.
        assert_eq!(
            grid_items(&t, &FilterBoard::default(), "t", None, 3),
            vec![8, 2]
        );
    }

    /// c22654-c22658 (`SortingSteps.cs:145-150`): the Alphabetical step is
    /// `string.CompareTo` (`CurrentCulture`, `CompareOptions.None`); the
    /// port's [`compare_culture`] approximates it (no ICU dependency):
    /// primary key = case-folded name with apostrophe/hyphen stripped,
    /// secondary key = the raw string, accented letters by code point. Pins
    /// the accepted ASCII order and the documented deviation.
    #[test]
    fn c22654_compare_culture_pins_the_accepted_ascii_collation() {
        use std::cmp::Ordering;
        assert_eq!(compare_culture("Iron Broadsword", "Iron Pickaxe"), Ordering::Less);
        // The raw tie-break orders a case pair by code point.
        assert_eq!(compare_culture("Torch", "torch"), Ordering::Less);
        // Apostrophe/hyphen are dropped from the primary key: "of" vs "S".
        assert_eq!(compare_culture("Brain of Cthulhu", "Brain Scrambler"), Ordering::Less);
        // Documented deviation: accented letters fall back to code point.
        assert_eq!(compare_culture("Épée", "Zzz"), Ordering::Greater);
    }

    /// c22659-c22663 (`Main.cs:21105`/`:21111`/`:21117`, `Item.cs:581`): the
    /// BySearch crit row subtracts the selected slot's LIVE `Item.crit`,
    /// which includes the prefix's `crt` addend; the held prefix snapshot
    /// feeds `prefixed_stats_of`.
    #[test]
    fn c22659_search_uses_the_prefixed_held_crit() {
        let world = tr_core::World::new("t".into(), 10, 10);
        let player = crate::player::Player::spawn(&world);
        let t = ResearchTracker::default();
        let crit_suffix = crate::lang::tip(5);
        // Godly (59): crt +5 (`Item.Prefix`, `Item.cs:581`).
        let def = crate::registry::get(95).expect("Flintlock Pistol");
        let base = def.crit;
        let prefixed = crate::prefix::prefixed_stats_of(def, 59).crit;
        assert_eq!(prefixed, base + 5, "Godly adds +5 crit");
        // Sunfury (220, crit 7) hovered, melee crit 30:
        // 30 - (base + 5) + 7.
        let shown = 30 - prefixed + 7;
        let mut held = player.clone();
        held.melee_crit = 30;
        held.held_item_kind = 95;
        held.held_item_prefix = 59;
        assert!(
            search_fits(220, &format!("{shown}{crit_suffix}"), Some(&held), 3, &t),
            "the prefixed held crit is subtracted (Main.cs:21105)"
        );
        let base_shown = 30 - base + 7;
        assert!(
            !search_fits(220, &format!("{base_shown}{crit_suffix}"), Some(&held), 3, &t),
            "the unprefixed crit arm is gone"
        );
    }

    /// c22664: the duplication search's tooltip scan reads the LIVE world
    /// flags (`ItemFilters.BySearch.FitsFilter` → `GetLinesInfo`), not
    /// `TooltipWorld::STOCK`: the Jungle Key's Plantera-cursed line 0 and
    /// the FTW Hellstone-block row match only under the true world flags.
    #[test]
    fn c22664_duplication_search_reads_the_live_world_flags() {
        // The tooltip scan needs the language rows registered (otherwise
        // `item_tooltip_text` sees the bare key and emits no tooltip text);
        // hold the lang lock so a parallel culture-switch test cannot reset
        // the rows between `tip()` and `search_fits_world`.
        let _g = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::test_register_source(
            "Terraria.Localization.Content.en-US.Items.json",
            r#"{
                "ItemName": { "JungleKey": "Jungle Key" },
                "ItemTooltip": {
                    "JungleKey": "Unlocks a Jungle Chest in the dungeon"
                },
                "LegacyTooltip": { "59": "Cursed by Plantera" }
            }"#,
        );
        crate::lang::test_register_source(
            "Terraria.Localization.Content.en-US.Game.json",
            r#"{
                "CommonItemTooltip": {
                    "BurningBlock": "Burns you when touched without special protection"
                }
            }"#,
        );
        let t = ResearchTracker::default();
        let cursed = crate::lang::tip(59);
        let stock = super::super::tooltip_lines2::TooltipWorld::STOCK;
        assert!(search_fits(1533, &cursed, None, 3, &t));
        let plain = "Unlocks a Jungle Chest in the dungeon";
        assert!(!search_fits(1533, plain, None, 3, &t));
        let plantera_fallen = super::super::tooltip_lines2::TooltipWorld {
            downed_plant_boss: true,
            ..stock
        };
        assert!(!search_fits_world(1533, &cursed, None, 3, &t, &plantera_fallen));
        assert!(search_fits_world(1533, plain, None, 3, &t, &plantera_fallen));
        let burning = crate::lang::common_item_tooltip("BurningBlock");
        assert!(!search_fits(1127, &burning, None, 3, &t));
        let ftw = super::super::tooltip_lines2::TooltipWorld {
            get_good_world: true,
            ..stock
        };
        assert!(search_fits_world(1127, &burning, None, 3, &t, &ftw));
    }

    /// C0531 (`UICreativeInfiniteItemsDisplay.cs:537-547`): swapping in a new
    /// character's tracker (both characters' `LastEditId == 0` on load) must
    /// rebuild the duplication grid instead of serving the previous hero's
    /// cached snapshot for the same `(0, filter, search)` key.
    #[test]
    fn a5_c0531_loaded_character_does_not_inherit_previous_grid() {
        let mut t = ResearchTracker::default();
        t.load_pairs(&[("Torch".to_string(), 9999)]);
        assert_eq!(t.last_edit_id(), 0);
        assert_eq!(
            grid_items(&t, &FilterBoard::default(), "", None, 3),
            vec![8],
            "character A: Torch"
        );
        t.load_pairs(&[("DirtBlock".to_string(), 9999)]);
        assert_eq!(t.last_edit_id(), 0, "fresh tracker ctor resets LastEditId");
        assert_eq!(
            grid_items(&t, &FilterBoard::default(), "", None, 3),
            vec![2],
            "character B gets its own grid, not character A's cached snapshot"
        );
    }

    /// C0988/C0989 — `draw_duplication_page` builds the sorted item list once
    /// per frame and hands it to the caller's hover test (C# draws and
    /// hit-tests the single cached `_itemList`, `UICreativeInfiniteItemsDisplay.
    /// cs:536-577`): one `grid_items_world` call in the page, none repeated in
    /// the `CATEGORY_DUPLICATION` arm.
    #[test]
    fn a5_c0988_duplication_page_builds_grid_once_per_frame() {
        let src = include_str!("journey.rs");
        let page_start = src.find("fn draw_duplication_page(").expect("page fn");
        let page_rest = &src[page_start..];
        let page_end = page_rest[1..]
            .find("\n/// What the draw pass hovered")
            .map(|i| i + 1)
            .unwrap_or(page_rest.len());
        let page = &page_rest[..page_end];
        assert_eq!(
            page.matches("grid_items_world(").count(),
            1,
            "one grid build inside draw_duplication_page"
        );
        assert!(page.contains("(scroll, items)"), "page returns its items");

        let arm_start = src
            .find("CATEGORY_DUPLICATION => {")
            .expect("duplication arm");
        let arm_rest = &src[arm_start..];
        let arm_end = arm_rest.find("CATEGORY_TIME =>").expect("next arm");
        let arm = &arm_rest[..arm_end];
        assert!(
            !arm.contains("grid_items_world("),
            "the hover arm reuses the draw's items, no second cache clone"
        );
        assert!(arm.contains("let (scroll, items) = draw_duplication_page("));
    }
}
