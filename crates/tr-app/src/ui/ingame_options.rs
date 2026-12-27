//! The in-game options window — `IngameOptions` (`decompiled/Terraria/IngameOptions.cs`,
//! drawn from `Main.DrawInterface_11_IngameOptionsMenu`, `Main.cs:47393-47402`).
//!
//! The vanilla window is a 670x480 panel split in two columns
//! (`IngameOptions.Draw`, `IngameOptions.cs:113-1466`):
//!
//! * the **left** column is the navigation list — `General`, `Interface`, `Video`,
//!   `Controls`, plus the action rows `Keybinds`, `Achievements`, `Close Menu`,
//!   `Save & Exit` (`:224-318`; the `Invite Friends` row is gated by
//!   `flag5 = Main.netMode != 0` (`:188`, `num9 = 5 + (flag5 ? 1 : 0) + 2`
//!   `:190`) and stays out — AGENTS.md
//!   non-goals, so the port's eight rows are the vanilla's no-social count);
//! * the **right** column is the selected category's page, one row per setting
//!   (`:411-1466`, 17/14/14/15 slots by `num13` at `:326-354`).
//!
//! Both columns animate a per-row scale towards a hover plateau — the left
//! `0.7..0.8` at `0.01`/frame (`:160-221`), the right by the same rule against the
//! per-category `num5/num6/num7` (`:326-400`), with the locale shrink the vanilla
//! applies for the long translated labels (`:120-123`, `:355-369`).
//!
//! The port mounts every row whose setting exists in [`crate::settings::Settings`].
//! The Video page's two display rows are live too: they drive the winit window
//! through [`DisplayState`] (the C# `Main.PendingResolutionWidth/Height` +
//! `Main.ToggleFullScreen`/`Main.SetResolution`, `:899-934`). Rows the port does
//! not model are the vanilla's disabled-until-implemented rows and are listed in
//! `docs/ANALYSIS.md` "The in-game options window (M7-UI-4)".

use crate::assets::Lookups;
use crate::settings::{ColorSliderChannel, Settings};
use crate::ui::sliders;
use crate::ui::text;
use glam::Vec2;
use tr_core::localization::GameCulture;
use tr_render::SpriteRenderer;

/// The C# panel size (`IngameOptions.cs:140`'s `new Vector2(670f, 480f)`).
pub const PANEL_W: f32 = 670.0;
pub const PANEL_H: f32 = 480.0;
/// `num4 = 20` (`:142`) — the padding and the left/right layout unit.
const PAD: f32 = 20.0;

/// The left column's label anchor: `vector4 = new Vector2(vector3.X + vector2.X / 4f,
/// vector3.Y + (float)(num4 * 5 / 2))` (`:191`).
pub const LEFT_ANCHOR_X: f32 = PANEL_W / 4.0;
pub const COLUMN_ANCHOR_Y: f32 = PAD * 5.0 / 2.0;
/// The left column's row offset denominator is `num9 + 1` with
/// `num9 = 5 + 2 = 7` (`:190-192`: the five categories + `Close Menu` + `Save &
/// Exit` + the achievements row, without the social invite arm).
pub const LEFT_SLOTS: usize = 8;
/// The right column's label anchor: `vector6 = new Vector2(vector3.X + vector2.X * 3f / 4f,
/// vector3.Y + (float)(num4 * 5 / 2))` (`:371`).
pub const RIGHT_ANCHOR_X: f32 = PANEL_W * 3.0 / 4.0;

/// `num` — the 70 px the C# shoves the right column left when a value bar is
/// drawn on its row (`vector6.X -= num`, `:417`, returned by `:418`).
const BAR_SHIFT: f32 = 70.0;

/// The C# `num13` — the right column's slot count per category (`:326-354`).
/// The video page draws 15 rows into a 14-slot pitch and compensates with its own
/// `vector7.Y -= 2f` (`:373-376`); both quirks are kept verbatim.
pub fn right_slots(category: u8) -> usize {
    match category {
        0 => 17,
        1 => 14,
        2 => 14,
        _ => 15,
    }
}

/// `IngameOptions.DrawLeftSide`'s scale band (`:1484-1508`): `minscale` and
/// `maxscale` default to 0.7/0.8 at `scalespeed = 0.01`.
pub const LEFT_SCALE_MIN: f32 = 0.7;
pub const LEFT_SCALE_MAX: f32 = 0.8;
pub const LEFT_SCALE_SPEED: f32 = 0.01;

/// The left column's row labels, in the C# order (`:224-318`):
/// `Lang.menu[114]` General, `[210]` Interface, `[63]` Video, `[218]` Controls,
/// `[66]` Controls→keybinds, `[131]` Achievements, `[118]` Close Menu,
/// `Lang.inter[35]` Save & Exit.
pub const LEFT_ROWS: [LeftRow; 8] = [
    LeftRow {
        menu: Some(114),
        inter: None,
        action: LeftAction::Category(0),
    },
    LeftRow {
        menu: Some(210),
        inter: None,
        action: LeftAction::Category(1),
    },
    LeftRow {
        menu: Some(63),
        inter: None,
        action: LeftAction::Category(2),
    },
    LeftRow {
        menu: Some(218),
        inter: None,
        action: LeftAction::Category(3),
    },
    LeftRow {
        menu: Some(66),
        inter: None,
        action: LeftAction::Keybinds,
    },
    LeftRow {
        menu: Some(131),
        inter: None,
        action: LeftAction::Achievements,
    },
    LeftRow {
        menu: Some(118),
        inter: None,
        action: LeftAction::Close,
    },
    LeftRow {
        menu: None,
        inter: Some(35),
        action: LeftAction::SaveAndExit,
    },
];

/// One left-column navigation row (`IngameOptions.DrawLeftSide`'s caller args,
/// `:224-318`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LeftRow {
    /// The `Lang.menu[i]` key (`:225-307`).
    pub menu: Option<u16>,
    /// The `Lang.inter[i]` key (`:307`'s Save & Exit).
    pub inter: Option<u16>,
    pub action: LeftAction,
}

/// What a left row does on click (`:224-318`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeftAction {
    /// `IngameOptions.category = n` + `SoundEngine.PlaySound(10)` (`:230-231`).
    Category(u8),
    /// `Close()` + `IngameFancyUI.OpenKeybinds()` (`:270-271`) — M7-UI-5.
    Keybinds,
    /// `Close()` + `IngameFancyUI.OpenAchievements()` (`:293-294`).
    Achievements,
    /// `Close()` (`:303-304`).
    Close,
    /// `Close()` + `Main.menuMode = 10` + `WorldGen.SaveAndQuit()` (`:312-315`).
    SaveAndExit,
}

/// One right-column row. `act` decides how it draws and clicks; the label is
/// resolved through [`crate::lang`] so the port follows the active culture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    pub label: Label,
    pub act: RowAct,
}

/// The label of a right-column row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Label {
    /// `Lang.menu[i]` (`Lang.cs:481`'s `LegacyMenu.{i}`).
    Menu(u16),
    /// `Lang.inter[i]` (`:485`'s `LegacyInterface.{i}`).
    Inter(u16),
    /// A `Language.GetTextValue(key)` row.
    Text(&'static str),
    /// A bare `""` spacer (`:518`, `:613`, `:698`).
    Blank,
}

/// What a right row is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowAct {
    /// A section caption (`Lang.menu[65]` Volume, `GameUI.Gameplay`, …): drawn,
    /// `skipRightSlot = true`, never clickable (`:414-415`).
    Header,
    /// A `DrawValueBar` row.
    Bar(Bar),
    /// A cursor/border colour HSL bar (`:1099-1385`): the same `DrawValueBar`
    /// mechanics with a `DelegateMethods.ColorLerp_HSL_*` gradient.
    ColorBar(ColorBar),
    /// An on/off row whose label flips between two keys.
    Toggle(Toggle),
    /// A multi-state row (`Lang.menu[247 + mode]`, `Lang.menu[59 + qaStyle]`, …).
    Cycle(Cycle),
    /// A live display-mode row (`IngameOptions.cs:899-934`): the window-mode
    /// switch and the resolution cycle.
    Display(DisplayRow),
}

/// The Video page's live display rows (`IngameOptions.cs:899-934`; the
/// borderless row is the later Settings menu's, `Main.cs:51567-51590`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DisplayRow {
    /// `Main.graphics.IsFullScreen ? Lang.menu[49] : Lang.menu[50]` →
    /// `Main.ToggleFullScreen()` (`:902-910`, `Main.cs:68102-68105`).
    Fullscreen,
    /// `Lang.menu[51] + ": " + Main.PendingResolutionWidth + "x" +
    /// Main.PendingResolutionHeight` → the `Main.displayWidth/Height` cycle +
    /// `Main.SetResolution` (`:911-934`, `Main.cs:68112-68115`).
    Resolution,
    /// `Main.PendingBorderlessState` toggle + `Main.screenBorderless` apply
    /// (`Main.cs:51567-51590`). 1.4.5.8's in-game page has no such row; the
    /// shared backend carries it for [`crate::menu::Page::Resolution`].
    Borderless,
}

/// The value bars (`DrawValueBar`, `:1537-1603`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bar {
    /// `Lang.menu[99]` + `Main.musicVolume` (`:407-439`) → `music_volume`.
    Music,
    /// `Lang.menu[98]` + `Main.soundVolume` (`:440-472`) → `sound_volume`.
    Sound,
    /// `Lang.menu[119]` + `Main.ambientVolume` (`:473-506`) → `ambient_volume`.
    Ambient,
    /// `GameUI.GameZoom` + `Main.GameZoomTarget - 1f` (`:510-560`) → `zoom`.
    Zoom,
    /// `GameUI.UIScale` + `Main.UIScale` (`:563-598`) → `ui_scale` (the wanted
    /// scale; the bar's track spans the C# slider's 0.5..2.0 range).
    UiScale,
    /// `Lang.menu[52]` + `Main.bgScroll` (`:937-961`) → `parallax_scroll`.
    Parallax,
    /// `GameUI.MapScale` + `Main.MapScale` (`:761-796`) → `map_scale` (the
    /// bar's track spans the C# slider's 0.5..1.0 range, `(MapScale - 0.5f) /
    /// 0.5f` at `:789`).
    MapScale,
}

/// The cursor/border colour HSL bars of the Controls page (`:1099-1385`).
/// Each bar edits one channel of the colour's HSL vector
/// (`Main.mouseColorSlider` / `Main.mouseBorderColorSlider`,
/// `ColorSlidersSet.cs:7-13`); the gradient is the matching
/// `DelegateMethods.ColorLerp_HSL_*` (`DelegateMethods.cs:438-456`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorBar {
    /// `Main.mouseColorSlider.Hue` (`:1091-1099`) → `mouse_color`'s hue.
    MouseHue,
    /// `Main.mouseColorSlider.Saturation` (`:1127-1135`).
    MouseSat,
    /// `Main.mouseColorSlider.Luminance` (`:1163-1172`), floored at 0.15
    /// (`GetLerpValue(0.15f, 1f, ...)` on the read, `x * 0.85f + 0.15f` on
    /// the write).
    MouseLum,
    /// `Main.mouseBorderColorSlider.Hue` (`:1219-1227`) →
    /// `mouse_border_color`'s hue.
    BorderHue,
    /// `Main.mouseBorderColorSlider.Saturation` (`:1255-1263`).
    BorderSat,
    /// `Main.mouseBorderColorSlider.Luminance` (`:1291-1299`), full range.
    BorderLum,
    /// `Main.mouseBorderColorSlider.Alpha` (`:1327-1336`).
    BorderAlpha,
}

/// The on/off rows, mapped onto the port's [`Settings`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toggle {
    /// `Lang.menu[67]/[68]` + `Main.autoSave` (`:608-616`).
    AutoSave,
    /// `Lang.menu[69]/[70]` + `Main.autoPause` (`:617-625`).
    AutoPause,
    /// `UI.PlayWhenUnfocusedOn/Off` + `Main.SettingPlayWhenUnfocused` (`:626-634`).
    PlayWhenUnfocused,
    /// `Lang.menu[220]/[221]` + `Main.ReversedUpDownArmorSetBonuses` (`:635-643`).
    ReversedArmorBonuses,
    /// `Lang.menu[71]/[72]` + `Main.showItemText` (`:705`, `:710`) — the
    /// Interface page's first row.
    PickupText,
    /// `Lang.menu[128]/[129]` + `Main.placePreview` (`:715-723`).
    PlacementPreview,
    /// `Lang.inter[117]/[116]` + `Main.highlightNewItems` (`:724-732`).
    HighlightNewItems,
    /// `Lang.menu[229]/[230]` + `Main.MouseShowBuildingGrid` (`:745`, `:750`).
    TileGrid,
    /// `Lang.menu[241]/[242]` + `Main.GamepadDisableInstructionsDisplay`
    /// (`:754`, `:759`).
    GamepadInstructions,
    /// The big progress bar's text (`:823-831`) → `boss_bar_text`.
    BossBarText,
    /// `Main.FlashyEffectsInterface` (`:863-871`) → `flashy_effects_interface`.
    FlashyEffectsInterface,
    /// `UI.AutoReuseAll{On,Off}` + `Main.SettingsEnabled_AutoReuseAllItems`
    /// (`:677-684`) → `auto_reuse_all`.
    AutoReuseAll,
    /// `Lang.menu[100]/[101]` + `Main.BackgroundEnabled` (`:977-985`).
    Background,
    /// `Lang.menu[132]/[133]` + `ChildSafety.Disabled` (`:986-994`).
    Blood,
    /// `GameUI.ForegroundSunlightEffects` (`:995-1003`).
    ForegroundSunlight,
    /// `GameUI.HeatDistortion` (`:1004-1012`).
    HeatDistortion,
    /// `GameUI.StormEffects` (`:1013-1021`).
    StormEffects,
    /// `UI.TilesSwayInWind` (`:1037-1045`).
    TilesSway,
    /// `GameUI.ScreenShake` (`:1046-1054`).
    ScreenShake,
    /// `Main.FlashyEffectsWorld` (`:1055-1063`).
    FlashyEffectsWorld,
    /// `Main.SettingsEnabled_OpaqueBoxBehindTooltips` (`:832-840`) →
    /// `opaque_tooltip_box`.
    OpaqueTooltipBox,
}

/// The multi-state rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cycle {
    /// `Lang.menu[123] + " " + Lang.menu[124 + Main.invasionProgressMode]`
    /// (`:702-714`) → `event_progress`; `++` then `>= 3 => 0` (`:719-723`).
    EventProgress,
    /// `Lang.menu[247 + Main.FrameSkipMode]` (`:972-980`) → `frame_skip`.
    FrameSkip,
    /// `"UI.LightMode_" + Lighting.Mode` (`:981-989`) → `light_mode`.
    LightMode,
    /// `Lang.menu[59 + Main.qaStyle]` (`:990-1000`) → `quality`.
    Quality,
    /// `GameUI.WaveQuality` (`:1048-1062`) → `wave_quality`.
    WaveQuality,
    /// `Lang.menu[253/224/223]` — the quick-trash key (`:857-886`).
    QuickTrash,
    /// `Lang.menu[215/216]` — smart block placement (`:1408-1416`).
    SmartBlocks,
    /// `Lang.menu[121/122]` — smart cursor mode (`:1417-1425`).
    SmartCursorMode,
    /// `Lang.menu[214/213]` — the smart-cursor priority (`:1426-1434`).
    SmartCursorPriority,
    /// `UI.SmartDoors{Disabled,Gamepad,Enabled}` — `DoorOpeningHelper`'s
    /// `PreferenceSettings` (`IngameOptions.cs:656-668`,
    /// `DoorOpeningHelper.cs:262-276`) → `settings.smart_doors`, consumed
    /// every local player tick by `world_sim/door_helper.rs`
    /// (`DoorOpeningHelper.cs:239-260`, `Player.cs:24881`).
    SmartDoors,
    /// `UI.HoverControlSettingIs{Hold,Click}` — `Player.Settings.HoverControl`
    /// (`:659-675`, `Player.cs:379-383`).
    HoverControl,
    /// `UI.SelectMapBorder` + `UI.MinimapFrame_{key}` —
    /// `MinimapFrameManagerInstance.CycleSelection()` (`:763-773`) →
    /// `minimap_frame`.
    MinimapFrame,
    /// `UI.SelectHealthStyle` + `UI.HealthManaStyle_{key}` —
    /// `ResourceSetsManager.CycleResourceSet()` (`:799-806`) → `resource_sets`.
    ResourceSets,
    /// `Main.DialoguePortraitPreference` switch → `Main.CycleNPCPortraitMode()`
    /// (`:808-821`) → `portrait_preference`.
    PortraitPreference,
    /// `LockOnHelper.UseMode` switch (`Lang.menu[232/233/234]`) →
    /// `LockOnHelper.CycleUseModes()` (`:1359-1379`, `LockOnHelper.cs:103-117`)
    /// → `lock_on_priority`.
    LockOnPriority,
}

/// No row is inert: the Smart Doors preference now has its runtime consumer
/// (`world_sim/door_helper.rs`, `DoorOpeningHelper.cs:239-260`), so the row is
/// live like every other cycle. Kept as a seam for any future parked row.
fn row_inert(row: &Row) -> bool {
    let _ = row;
    false
}

/// The page table for a category (`:411-1466`). Rows are in the vanilla order and
/// every one carries its C# line range on its [`RowAct`] variant.
pub fn page(category: u8) -> &'static [Row] {
    match category {
        0 => GENERAL,
        1 => INTERFACE,
        2 => VIDEO,
        _ => CONTROLS,
    }
}

/// The `General` page (`:411-701`, `num13 = 17`).
static GENERAL: &[Row] = &[
    // 0 `Lang.menu[65]` "Volume" (`:403`).
    Row {
        label: Label::Menu(65),
        act: RowAct::Header,
    },
    // 1 `Lang.menu[99]` music bar (`:407`).
    Row {
        label: Label::Menu(99),
        act: RowAct::Bar(Bar::Music),
    },
    // 2 `Lang.menu[98]` sound bar (`:440`).
    Row {
        label: Label::Menu(98),
        act: RowAct::Bar(Bar::Sound),
    },
    // 3 `Lang.menu[119]` ambient bar (`:473`).
    Row {
        label: Label::Menu(119),
        act: RowAct::Bar(Bar::Ambient),
    },
    // 4 `""` spacer (`:507`).
    Row {
        label: Label::Blank,
        act: RowAct::Header,
    },
    // 5 `GameUI.ZoomCategory` (`:510`).
    Row {
        label: Label::Text("GameUI.ZoomCategory"),
        act: RowAct::Header,
    },
    // 6 `GameUI.GameZoom` bar (`:530`).
    Row {
        label: Label::Text("GameUI.GameZoom"),
        act: RowAct::Bar(Bar::Zoom),
    },
    // 7 `GameUI.UIScale` bar (`:572`).
    Row {
        label: Label::Text("GameUI.UIScale"),
        act: RowAct::Bar(Bar::UiScale),
    },
    // 8 `""` spacer (`:602`).
    Row {
        label: Label::Blank,
        act: RowAct::Header,
    },
    // 9 `GameUI.Gameplay` (`:605`).
    Row {
        label: Label::Text("GameUI.Gameplay"),
        act: RowAct::Header,
    },
    // 10 autosave (`:608`).
    Row {
        label: Label::Menu(67),
        act: RowAct::Toggle(Toggle::AutoSave),
    },
    // 11 autopause (`:617`).
    Row {
        label: Label::Menu(69),
        act: RowAct::Toggle(Toggle::AutoPause),
    },
    // 12 play-when-unfocused (`:626`).
    Row {
        label: Label::Text("UI.PlayWhenUnfocusedOn"),
        act: RowAct::Toggle(Toggle::PlayWhenUnfocused),
    },
    // 13 set-bonus direction (`:635`).
    Row {
        label: Label::Menu(220),
        act: RowAct::Toggle(Toggle::ReversedArmorBonuses),
    },
    // 14 the door-opening preference (`IngameOptions.cs:656-668`) — a cycle
    // over `DoorAutoOpeningMode`; consumed by `world_sim/door_helper.rs`.
    Row {
        label: Label::Blank,
        act: RowAct::Cycle(Cycle::SmartDoors),
    },
    // 15 hover control (`:659-675`).
    Row {
        label: Label::Blank,
        act: RowAct::Cycle(Cycle::HoverControl),
    },
    // 16 autofire-all (`:677-684`).
    Row {
        label: Label::Blank,
        act: RowAct::Toggle(Toggle::AutoReuseAll),
    },
    // 16 `""` spacer (`:686`).
    Row {
        label: Label::Blank,
        act: RowAct::Header,
    },
];

/// The `Interface` page (`:702-898`, `num13 = 14`).
static INTERFACE: &[Row] = &[
    // 0 pickup text (`:693`).
    Row {
        label: Label::Menu(71),
        act: RowAct::Toggle(Toggle::PickupText),
    },
    // 1 event progress bar (`:702`) — the three-state `invasionProgressMode`
    // cycle, `Lang.menu[123] + " " + Lang.menu[124 + mode]`.
    Row {
        label: Label::Menu(123),
        act: RowAct::Cycle(Cycle::EventProgress),
    },
    // 2 placement preview (`:715`).
    Row {
        label: Label::Menu(128),
        act: RowAct::Toggle(Toggle::PlacementPreview),
    },
    // 3 highlight new items (`:724`).
    Row {
        label: Label::Inter(117),
        act: RowAct::Toggle(Toggle::HighlightNewItems),
    },
    // 4 tile grid (`:733`).
    Row {
        label: Label::Menu(229),
        act: RowAct::Toggle(Toggle::TileGrid),
    },
    // 5 gamepad instructions (`:742`).
    Row {
        label: Label::Menu(241),
        act: RowAct::Toggle(Toggle::GamepadInstructions),
    },
    // 6 `UI.SelectMapBorder` — the map-frame cycle (`:763-772`).
    Row {
        label: Label::Text("UI.SelectMapBorder"),
        act: RowAct::Cycle(Cycle::MinimapFrame),
    },
    // 7 `GameUI.MapScale` — the map-scale bar (`:761-796`), drawn with the
    // `vector6.X -= num` shift like every other bar row.
    Row {
        label: Label::Text("GameUI.MapScale"),
        act: RowAct::Bar(Bar::MapScale),
    },
    // 8 `UI.SelectHealthStyle` (`:799-806`).
    Row {
        label: Label::Text("UI.SelectHealthStyle"),
        act: RowAct::Cycle(Cycle::ResourceSets),
    },
    // 9 the dialogue-portrait preference (`:808-821`).
    Row {
        label: Label::Text("UI.PortraitPreference"),
        act: RowAct::Cycle(Cycle::PortraitPreference),
    },
    // 10 the big progress-bar text (`:823-831`).
    Row {
        label: Label::Text("UI.ShowBossLifeTextOn"),
        act: RowAct::Toggle(Toggle::BossBarText),
    },
    // 11 the opaque tooltip box (`:832-840`).
    Row {
        label: Label::Text("GameUI.HoverTextBoxesOn"),
        act: RowAct::Toggle(Toggle::OpaqueTooltipBox),
    },
    // 12 the quick-trash key (`:857-886`).
    Row {
        label: Label::Menu(253),
        act: RowAct::Cycle(Cycle::QuickTrash),
    },
    // 13 flashy interface effects (`:863-871`).
    Row {
        label: Label::Text("UI.FlashyEffectsInterfaceOn"),
        act: RowAct::Toggle(Toggle::FlashyEffectsInterface),
    },
];

/// The `Video` page (`:899-1091`, `num13 = 14` and 15 drawn rows — the vanilla's
/// own `vector7.Y -= 2f` compensation at `:373-376`).
static VIDEO: &[Row] = &[
    // 0 windowed/fullscreen (`:902-910`): `Main.ToggleFullScreen()`, the label
    // flips between `Lang.menu[49]` and `[50]` on the live window state.
    Row {
        label: Label::Menu(50),
        act: RowAct::Display(DisplayRow::Fullscreen),
    },
    // 1 resolution (`:911-934`): `Lang.menu[51] + ": WxH"`, the click cycles
    // `Main.displayWidth/Height` and calls `Main.SetResolution`.
    Row {
        label: Label::Menu(51),
        act: RowAct::Display(DisplayRow::Resolution),
    },
    // 2 parallax (`:937-961`).
    Row {
        label: Label::Menu(52),
        act: RowAct::Bar(Bar::Parallax),
    },
    // 3 frame skip (`:972-980`).
    Row {
        label: Label::Menu(247),
        act: RowAct::Cycle(Cycle::FrameSkip),
    },
    // 4 lighting mode (`:981-989`) — `"UI.LightMode_" + Lighting.Mode`, the
    // enum *name* (Color/White/Retro/Trippy), not an ordinal.
    Row {
        label: Label::Text("UI.LightMode_Color"),
        act: RowAct::Cycle(Cycle::LightMode),
    },
    // 5 quality (`:990-1000`).
    Row {
        label: Label::Menu(59),
        act: RowAct::Cycle(Cycle::Quality),
    },
    // 6 background (`:977-985`).
    Row {
        label: Label::Menu(100),
        act: RowAct::Toggle(Toggle::Background),
    },
    // 7 blood and gore (`:986-994`).
    Row {
        label: Label::Menu(132),
        act: RowAct::Toggle(Toggle::Blood),
    },
    // 8 foreground sunlight (`:995-1003`).
    Row {
        label: Label::Text("GameUI.ForegroundSunlightEffects"),
        act: RowAct::Toggle(Toggle::ForegroundSunlight),
    },
    // 9 heat distortion (`:1004-1012`).
    Row {
        label: Label::Text("GameUI.HeatDistortion"),
        act: RowAct::Toggle(Toggle::HeatDistortion),
    },
    // 10 storm effects (`:1013-1021`).
    Row {
        label: Label::Text("GameUI.StormEffects"),
        act: RowAct::Toggle(Toggle::StormEffects),
    },
    // 11 wave quality (`:1022-1036`).
    Row {
        label: Label::Text("GameUI.WaveQuality"),
        act: RowAct::Cycle(Cycle::WaveQuality),
    },
    // 12 tiles sway in wind (`:1037-1045`).
    Row {
        label: Label::Text("UI.TilesSwayInWindOn"),
        act: RowAct::Toggle(Toggle::TilesSway),
    },
    // 13 screen shake (`:1046-1054`).
    Row {
        label: Label::Text("GameUI.ScreenShake"),
        act: RowAct::Toggle(Toggle::ScreenShake),
    },
    // 14 flashy world effects (`:1055-1063`).
    Row {
        label: Label::Text("UI.FlashyEffectsWorldOn"),
        act: RowAct::Toggle(Toggle::FlashyEffectsWorld),
    },
];

/// The `Controls` page (`:1092-1456`, `num13 = 15`): the cursor-colour block
/// (`:1075-1197`), the border-colour block (`:1198-1358`), the lock-on row
/// (`:1359-1380`) and the three smart-cursor rows (`:1381-1407`). The colour
/// rows draw **blank labels** in the C# (the bars carry the meaning); the
/// captions are `Lang.menu[64]`/`[217]`.
static CONTROLS: &[Row] = &[
    // 0 `Lang.menu[64]` "Cursor Color" (`:1075`).
    Row {
        label: Label::Menu(64),
        act: RowAct::Header,
    },
    // 1-3 the cursor-colour H/S/L bars (`:1099-1220`) — the C# has no alpha
    // bar for the cursor colour (vanilla persists R/G/B only).
    Row {
        label: Label::Blank,
        act: RowAct::ColorBar(ColorBar::MouseHue),
    },
    Row {
        label: Label::Blank,
        act: RowAct::ColorBar(ColorBar::MouseSat),
    },
    Row {
        label: Label::Blank,
        act: RowAct::ColorBar(ColorBar::MouseLum),
    },
    // 4 `""` spacer (`:1195`).
    Row {
        label: Label::Blank,
        act: RowAct::Header,
    },
    // 5 `Lang.menu[217]` "Border Color" (`:1203`).
    Row {
        label: Label::Menu(217),
        act: RowAct::Header,
    },
    // 6-9 the border-colour H/S/L/A bars (`:1207-1350`).
    Row {
        label: Label::Blank,
        act: RowAct::ColorBar(ColorBar::BorderHue),
    },
    Row {
        label: Label::Blank,
        act: RowAct::ColorBar(ColorBar::BorderSat),
    },
    Row {
        label: Label::Blank,
        act: RowAct::ColorBar(ColorBar::BorderLum),
    },
    Row {
        label: Label::Blank,
        act: RowAct::ColorBar(ColorBar::BorderAlpha),
    },
    // 10 `""` spacer (`:1356`).
    Row {
        label: Label::Blank,
        act: RowAct::Header,
    },
    // 11 the lock-on priority (`:1359-1379`).
    Row {
        label: Label::Menu(232),
        act: RowAct::Cycle(Cycle::LockOnPriority),
    },
    // 12-14 the smart-cursor block (`:1381-1407`).
    Row {
        label: Label::Menu(215),
        act: RowAct::Cycle(Cycle::SmartBlocks),
    },
    Row {
        label: Label::Menu(121),
        act: RowAct::Cycle(Cycle::SmartCursorMode),
    },
    Row {
        label: Label::Menu(214),
        act: RowAct::Cycle(Cycle::SmartCursorPriority),
    },
];

/// `SoundEngine.PlaySound` ids the window emits (`:73`, `:106`, `:173-184`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    /// `SoundEngine.PlaySound(12)` — the hover tick (`:173-180`).
    Tick,
    /// `SoundEngine.PlaySound(10)` — a category click (`:222`).
    Open,
}

/// The live window state, the port's `IngameOptions` statics (`:22-54`).
#[derive(Clone, Debug)]
pub struct IngameOptions {
    /// `Main.ingameOptionsWindow` (`Main.cs:2025`).
    pub open: bool,
    /// `IngameOptions.category` (`:48`) — 0 General, 1 Interface, 2 Video, 3 Controls.
    pub category: u8,
    /// `IngameOptions.leftHover` (`:30`), `-1` when none.
    pub left_hover: i32,
    /// `IngameOptions.rightHover` (`:32`), `-1` when none.
    pub right_hover: i32,
    /// `IngameOptions.rightLock` (`:38`) — the sticky bar grab.
    pub right_lock: i32,
    /// `rightLock` as it stood at the END of the previous frame's draw — the
    /// value `:430-437` reads when it writes a held bar. In C# `rightLock` is
    /// latched from `rightHover` every frame while the button is up
    /// (`:1436-1439`) and cleared only while it is up (`:403-406`), so a
    /// pointer hovering the track already holds the row index before the
    /// press and the press frame writes at once. `right_lock_prev` is needed
    /// only because [`tick_hover`] overwrites `right_lock` later in the same
    /// update; it carries the latched hover value into [`update`]'s write.
    right_lock_prev: i32,
    /// `IngameOptions.notBar` (`:42`) — a bar row's label (or the wide band)
    /// is hovered while no grab is held, so the bar must not follow the mouse.
    pub not_bar: bool,
    /// `Main.temporaryGUIScaleSlider` (`Main.cs:1937`): the provisional UI
    /// scale the held drag writes (`IngameOptions.cs:588-589`), `-1` while
    /// unset. It reaches `Settings::ui_scale` only through
    /// [`IngameOptions::ui_scale_update`] (`:594-598`), i.e. the frame after
    /// the drag ends — the vanilla never applies it during the drag.
    pub ui_scale_provisional: f32,
    /// `Main.temporaryGUIScaleSliderUpdate` (`Main.cs:1939`): armed by the
    /// drag, consumed on the first frame the button is no longer held.
    pub ui_scale_update: bool,
    /// `Main.UIScale` — the *applied* (screen-clamped) scale, sampled by
    /// [`update`] for the UI-scale row's second argument (`:567`).
    pub ui_scale_applied: Option<f32>,
    /// `Main.GameViewMatrix.Zoom.X` — the live view-matrix zoom, sampled by
    /// [`update`] for the zoom row's second argument (`:525`).
    pub live_zoom: Option<f32>,
    /// Whether this opening's colour sliders have been re-seeded from the
    /// persisted bytes (`Main.cs:4892-4894`). Cleared by
    /// [`IngameOptions::open`]/[`IngameOptions::close`] so a byte write made
    /// while the window was closed (`menu::mod`'s legacy colour screen,
    /// `Main.cs:51628`/`:51695`) cannot leave the bars stale.
    pub color_state_synced: bool,
    /// `IngameOptions.leftScale` (`:22`, `new float[10]`).
    /// c2487: ten slots like the C#; `Open` zeroes every one (`:76-79`).
    pub left_scale: [f32; 10],
    /// `IngameOptions.rightScale` (`:24-28`, the static initialiser's
    /// `new float[20]`) — 20 slots, so the General page's 18th row (the trailing
    /// spacer) has its own.
    pub right_scale: [f32; 20],
    /// `Main.exitScale` (`Main.cs:2125`): the Settings button's animated scale,
    /// `0.8` at rest and `0.96` hovered.
    pub button_scale: f32,
    /// `Main.mouseExit` (`Main.cs:2123`): whether the button was hovered last frame.
    pub button_mouse_over: bool,
    /// `Main._settingsButtonIsPushedToSide` (`Main.cs:2595`, set at `:46745`),
    /// refreshed every frame by
    /// [`refresh_button`] and read by the inventory's accessory column count.
    pub button_pushed_to_side: bool,
    /// The button geometry [`refresh_button`] measured this frame — the draw and
    /// the click hit test both read it, so neither can drift from the other.
    pub button_layout: ButtonLayout,
    /// The live window mode/resolution the Video page's display rows edit
    /// (`Main.PendingResolutionWidth/Height` + `PendingBorderlessState` +
    /// `graphics.IsFullScreen`, `Main.cs:1657`/`:1901-1905`).
    pub display: DisplayState,
    /// `Main.screenBorderlessPendingResizes` (`Main.cs:1760`): the armed
    /// countdown `SetDisplayModeAsBorderless` consumes while substituting the
    /// monitor bounds (`:53719-53725`). Armed to 6 by `apply_display`
    /// (`:51590`) and to 1 on a borderless boot (`:4581`); [`sync_display`]
    /// reads the bounds only while it is > 0 (c22502).
    pub borderless_pending_resizes: i32,
    /// `Main.inFancyUI` + `Main.InGameUI.ManageControlsMenu`
    /// (`IngameFancyUI.cs:56-60` → `UIManageControls`): the Keybinds row's real
    /// settings panel. The port has no retained `UIState` stack, so the panel
    /// is hosted by the options window (documented deviation).
    pub controls_open: bool,
    /// The keybinds panel's state (`UIManageControls`' instance fields).
    pub controls: crate::ui::manage_controls::ManageControlsState,
    old_left_hover: i32,
    old_right_hover: i32,
    /// `IngameOptions.noSound` (`:54`): armed for the frame that follows a
    /// Music/Parallax label hover (`:424`/`:943`) or a Sound/Ambient drag
    /// (`:468`/`:501`), cleared after the press-tick check (`:187`). c22580:
    /// the press tick (`flag4 && rightHover != -1 && !noSound`, `:181-184`)
    /// reads the previous frame's `rightHover` and this flag.
    no_sound: bool,
}

impl Default for IngameOptions {
    fn default() -> Self {
        Self {
            open: false,
            category: 0,
            left_hover: -1,
            right_hover: -1,
            right_lock: -1,
            right_lock_prev: -1,
            not_bar: false,
            // `Main.cs:1937`/`:1939` — the UI-scale drag statics start unset.
            ui_scale_provisional: -1.0,
            ui_scale_update: false,
            ui_scale_applied: None,
            live_zoom: None,
            color_state_synced: false,
            // `leftScale`/`rightScale` static initialisers start at `0.7f`
            // (`IngameOptions.cs:22`, `:24-28`); `Open` zeroes both arrays for
            // the slide-in (`:76-83`).
            left_scale: [LEFT_SCALE_MIN; 10],
            right_scale: [0.7; 20],
            button_scale: BUTTON_SCALE_MIN,
            button_mouse_over: false,
            button_pushed_to_side: false,
            button_layout: ButtonLayout {
                pos: [0.0; 2],
                w: 0.0,
                h: 0.0,
                word_scale: 1.0,
                pushed_to_side: false,
            },
            display: DisplayState::default(),
            borderless_pending_resizes: 0,
            controls_open: false,
            controls: crate::ui::manage_controls::ManageControlsState::new(),
            old_left_hover: -1,
            old_right_hover: -1,
            no_sound: false,
        }
    }
}

impl IngameOptions {
    pub fn new() -> Self {
        Self::default()
    }

    /// `IngameOptions.Open` (`IngameOptions.cs:66-92`): the reset half — the sound
    /// (`PlaySound(10)`) and the chat/inventory clears live at the caller
    /// (`app/clicks.rs`), this is the window state.
    pub fn open(&mut self) {
        self.open = true;
        // `:75-91`: General, every scale back to 0, no hover/lock, no drag.
        self.category = 0;
        self.left_scale = [0.0; 10];
        self.right_scale = [0.0; 20];
        self.left_hover = -1;
        self.right_hover = -1;
        self.old_left_hover = -1;
        self.old_right_hover = -1;
        self.right_lock = -1;
        self.right_lock_prev = -1;
        self.not_bar = false;
        self.no_sound = false;
        // The colour bars re-seed from the persisted colours on the first
        // [`update`] frame of this opening (`Main.cs:4892-4894`).
        self.color_state_synced = false;
    }

    /// `IngameOptions.Open` (`IngameOptions.cs:66-92`) / `Close` (`:94-111`).
    pub fn toggle(&mut self) {
        if self.open {
            self.close();
        } else {
            self.open();
        }
    }

    /// c2498 — `IngameOptions.Close(bool quiet = false)` (`IngameOptions.cs:99-111`)
    /// only clears `ingameOptionsWindow` (the sound, `playerInventory = true`
    /// and `SaveSettings()` live at the caller); it does NOT touch `rightLock`.
    /// The sticky grab is reset by `Open` (`IngameOptions.cs:88`), not here.
    pub fn close(&mut self) {
        self.open = false;
        self.controls_open = false;
        // `Main.SaveSettings` (`Main.cs:4475`) → `PlayerInput.Save`
        // (`PlayerInput.cs:769-778`): the manage-controls edits persist to
        // `input profiles.json` whenever the options window closes (every
        // close path also runs `Settings::save`, the `config.json` half).
        if let Some(path) = crate::input_profiles::path() {
            if let Err(e) = self.controls.registry.save_to(&path) {
                log::warn!("input profiles save failed: {e}");
            }
        }
        // Re-seed the colour sliders on the next opening (a byte write while
        // the window is closed must not leave the bars stale).
        self.color_state_synced = false;
    }
}

/// The `Main.PendingResolutionWidth/Height` (`Main.cs:1901-1903`),
/// `Main.PendingBorderlessState` (`:1905`) and `Main.graphics.IsFullScreen`
/// state the Video page's display rows read and write (`:899-934`).
///
/// `width`/`height` are the *pending windowed* resolution, exactly like the
/// C# statics: entering fullscreen does not overwrite them, so leaving it
/// restores the same window (`Main.ToggleFullScreen`, `Main.cs:68102-68105`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DisplayState {
    pub fullscreen: bool,
    pub borderless: bool,
    pub width: u32,
    pub height: u32,
}

impl Default for DisplayState {
    fn default() -> Self {
        // The persisted display block (`Main.cs:4383-4401`): a fresh config's
        // `startFullscreen` is false and the pending size is the boot
        // backbuffer (1600x900 in `app/loop.rs`).
        Self::from_settings(&Settings::default())
    }
}

impl DisplayState {
    /// `Main.LoadSettings`'s display block (`Main.cs:4292-4320`):
    /// `startFullscreen`, `PendingBorderlessState` (from `screenBorderless`)
    /// and `LastLoadedResolution` (from `DisplayWidth`/`DisplayHeight`).
    pub fn from_settings(settings: &Settings) -> Self {
        Self {
            fullscreen: settings.fullscreen,
            borderless: settings.window_borderless,
            // `Main.LoadSettings` seeds the locals from the live backbuffer
            // (`Main.cs:4572-4576`), then `SetDisplayMode` masks even and floors
            // at `minScreenW/H` = 800x600 (`:68219-68222`): a zero/negative
            // saved value ends up at 800x600, not 1x1 (c22501).
            width: (settings.display_width.max(0) as u32 & !1).max(MODE_MIN_W),
            height: (settings.display_height.max(0) as u32 & !1).max(MODE_MIN_H),
        }
    }

    /// `Main.SaveSettings`'s display block (`Main.cs:4383-4401`): `Fullscreen`,
    /// `WindowBorderless`, `DisplayWidth`, `DisplayHeight`. (`WindowMaximized`
    /// is not part of this snapshot — see [`sync_display`].)
    pub fn write_to(&self, settings: &mut Settings) {
        settings.fullscreen = self.fullscreen;
        settings.window_borderless = self.borderless;
        settings.display_width = self.width as i32;
        settings.display_height = self.height as i32;
    }
}

/// The persisted `graphics.IsFullScreen` readback: winit reports the borderless
/// form as a `Fullscreen` state too, so only a winit-fullscreen window whose
/// persisted `Fullscreen` flag is set is vanilla's exclusive mode
/// (`Main.cs:4383-4401`/`:68102-68105`, `SetDisplayModeAsBorderless` `:53717-53728`).
pub fn live_exclusive_fullscreen(winit_fullscreen: bool, persisted_fullscreen: bool) -> bool {
    winit_fullscreen && persisted_fullscreen
}

/// `Main.IsBorderlessDisplayAvailable()` (`Main.cs:52305-52312`): the vanilla
/// gate is `Platform.IsWindows`. The in-game page has no borderless row in
/// 1.4.5.8; `menu::Page::Resolution`'s three rows consume this pair (the
/// front-end settings page — see the report's hand-off note).
#[allow(dead_code)]
pub fn borderless_available() -> bool {
    cfg!(windows)
}

/// c2489 — whether [`sync_display`] reads the monitor bounds instead of the
/// saved pending pair: any non-exclusive winit fullscreen (the older borderless
/// model, `Fullscreen::Borderless` with persisted `Fullscreen=false`) and the
/// live decoration-free borderless form (`FormBorderStyle.None`,
/// `Main.cs:68139`'s `screenBorderless` arm / `:68256`).
fn reads_borderless_pending(winit_fullscreen: bool, exclusive: bool, decorated: bool) -> bool {
    if winit_fullscreen {
        !exclusive
    } else {
        !decorated
    }
}

/// c22502 — `SetDisplayModeAsBorderless` substitutes the monitor bounds only
/// while `screenBorderlessPendingResizes > 0` (`Main.cs:53719`) and consumes
/// one per apply (`:53721`: `screenBorderlessPendingResizes--`); after the
/// countdown is spent the chosen pending pair wins. Armed 6 by the Apply row
/// (`:51590`) and 1 on a borderless boot (`:4581`).
fn borderless_bounds_armed(
    counter: i32,
    winit_fullscreen: bool,
    exclusive: bool,
    decorated: bool,
) -> bool {
    counter > 0 && reads_borderless_pending(winit_fullscreen, exclusive, decorated)
}

/// c2489 — `SetDisplayModeAsBorderless`'s monitor bounds
/// (`Main.cs:53722-53724`) through `SetDisplayMode`'s borderless arm: the
/// proportional clamp (`Main.cs:68160-68171`), the even mask and the 800x600
/// floor (`:68219-68222`).
fn borderless_pending_size(monitor: (u32, u32), max_screen: (u32, u32)) -> (u32, u32) {
    let (w, h) = clamp_proportional(
        monitor.0.min(i32::MAX as u32) as i32,
        monitor.1.min(i32::MAX as u32) as i32,
        max_screen,
    );
    (
        (w & !1).max(MODE_MIN_W as i32) as u32,
        (h & !1).max(MODE_MIN_H as i32) as u32,
    )
}

/// Refresh the cached [`DisplayState`] from the live window and write it back
/// into [`Settings`] — `Main.SaveSettings` reads `graphics.IsFullScreen`,
/// `screenBorderless` and `PreferredBackBufferWidth/Height` (`Main.cs:4383-4401`),
/// so any later `settings.save()` persists the live mode.
///
/// Headless (tests, `TR_SHOT` without a window) the cached state mirrors the
/// persisted settings instead.
pub fn sync_display(app: &mut crate::app::App) {
    let Some(window) = app.window.as_ref() else {
        app.ingame_options.display = DisplayState::from_settings(&app.settings);
        return;
    };
    let size = window.inner_size();
    let winit_fullscreen = window.fullscreen();
    let maximized = window.is_maximized();
    let decorated = window.is_decorated();
    let persisted = (
        (app.settings.display_width.max(0) as u32 & !1).max(MODE_MIN_W),
        (app.settings.display_height.max(0) as u32 & !1).max(MODE_MIN_H),
    );
    let persisted_borderless = app.settings.window_borderless;
    // `Main.SaveSettings` persists `graphics.IsFullScreen` (`Main.cs:4383`),
    // NOT the winit state: XNA's exclusive fullscreen is `IsFullScreen`, while
    // the borderless form is a windowed decoration mode that winit reports as
    // `Fullscreen::Borderless`. Reading the raw winit flag would persist a
    // borderless boot as `Fullscreen=true` and the next launch would stretch
    // the saved internal grid (L3-4 regression). The exclusive bit therefore
    // comes from the persisted `settings.fullscreen` (updated by
    // [`toggle_fullscreen`]/[`apply_display`]).
    let exclusive = live_exclusive_fullscreen(winit_fullscreen.is_some(), app.settings.fullscreen);
    // c2489/c22502: the borderless form reads the monitor bounds only while
    // `Main.screenBorderlessPendingResizes` is armed (> 0), the same source
    // `SetDisplayModeAsBorderless` (`Main.cs:53717-53727`) passes into
    // `SetDisplayMode` (`:68248-68249`). Once the counter is spent the chosen
    // pending pair is kept — reading the bounds every frame clobbered the
    // resolution picked in borderless mode.
    let borderless_bounds = if borderless_bounds_armed(
        app.ingame_options.borderless_pending_resizes,
        winit_fullscreen.is_some(),
        exclusive,
        decorated,
    ) {
        // `Screen.FromPoint(form.Location).Bounds`: the current monitor (the
        // primary monitor as the boot fallback), or the client rect when no
        // monitor handle exists.
        let monitor = window
            .current_monitor()
            .or_else(|| window.primary_monitor())
            .map(|m| {
                let s = m.size();
                (s.width, s.height)
            })
            .unwrap_or((size.width, size.height));
        Some((monitor, max_screen_size(app, window)))
    } else {
        None
    };
    let d = &mut app.ingame_options.display;
    d.fullscreen = exclusive;
    if winit_fullscreen.is_some() {
        if exclusive {
            // `PendingResolutionWidth/Height` outlive a world load; the port's
            // `ingame_options` is rebuilt by `App::new`, so the persisted block
            // is the surviving source while exclusive fullscreen.
            d.width = persisted.0;
            d.height = persisted.1;
        }
        d.borderless = persisted_borderless;
    }
    // `Main.screenBorderless` is a separate persisted flag (`Main.cs:4113`),
    // not derivable from `IsFullScreen`: XNA's fullscreen is exclusive and the
    // borderless form is a windowed decoration mode. While fullscreen the live
    // pending bit is kept (entering/leaving fullscreen must not rewrite the
    // windowed borderless preference); windowed reads the real form style
    // (`FormBorderStyle.None`, `Main.cs:66281`/`:66404-66412`).
    if winit_fullscreen.is_none() {
        d.borderless = live_borderless(false, decorated, d.borderless);
    }
    let mut consumed_borderless = false;
    if let Some((monitor, max_screen)) = borderless_bounds {
        // c2489 — the C# borderless arm replaces `width`/`height` with the
        // monitor bounds (`SetDisplayModeAsBorderless`, `Main.cs:53722-53724`),
        // clamps them proportionally (`:68160-68171`), masks them even and
        // floors at 800x600 (`:68219-68222`), then stores
        // `PendingResolutionWidth/Height = screenWidth/Height` (`:68248-68249`)
        // and `SaveSettings` persists `PreferredBackBufferWidth/Height`
        // (`:4387-4401`). c22502 — consumes one of the armed pending resizes
        // (`screenBorderlessPendingResizes--`, `:53721`).
        if monitor.0 > 0 && monitor.1 > 0 {
            let (w, h) = borderless_pending_size(monitor, max_screen);
            d.width = w;
            d.height = h;
            consumed_borderless = true;
        }
    } else if winit_fullscreen.is_none()
        && decorated
        && size.width > 0
        && size.height > 0
    {
        // The plain decorated *windowed* size — `PendingResolutionWidth/Height`
        // only tracks it; exclusive fullscreen keeps the persisted pair above.
        d.width = size.width;
        d.height = size.height;
    }
    let snapshot = *d;
    snapshot.write_to(&mut app.settings);
    if consumed_borderless {
        app.ingame_options.borderless_pending_resizes =
            app.ingame_options.borderless_pending_resizes.saturating_sub(1);
    }
    // c2490 — `Main.SaveSettings` persists `screenMaximized` (`Main.cs:4384`),
    // which `SetDisplayMode` always assigns from the form state on Windows and
    // clears for a borderless windowed form (`:68124-68135`); c22577/c22578:
    // the readback is unconditional (fullscreen included).
    if let Some(screen_maximized) = screen_maximized_readback(
        cfg!(windows),
        exclusive,
        decorated,
        maximized,
    ) {
        app.settings.window_maximized = screen_maximized;
    }
}

/// c2490 — the `Main.screenMaximized` readback `SaveSettings` persists
/// (`Main.cs:4384`), refreshed only by `SetDisplayMode` (`:68124-68135`): on
/// Windows it reads `form.WindowState == Maximized` unconditionally (fullscreen
/// included), then a borderless windowed form
/// (`screenBorderless && screenMaximized && !IsFullScreen`) is forced back to
/// `Normal` (`:68125-68129`), and non-Windows clears it (`:68132-68135`).
/// A08-0330 — `IsFullScreen` is `graphics.IsFullScreen`, the exclusive flag
/// [`live_exclusive_fullscreen`], not the raw winit fullscreen state: a winit
/// borderless-fullscreen form (`exclusive == false`, `:53717-53728`) still
/// takes the reset. A decoration-free windowed form persists `false`, a
/// decorated window reads `is_maximized()`, and an exclusive-fullscreen window
/// skips the reset so the live maximized readback stands (c22577/c22578).
/// c22504/c22505: `on_windows` is `Platform.IsWindows` — off Windows the
/// result is always `false`.
fn screen_maximized_readback(
    on_windows: bool,
    exclusive_fullscreen: bool,
    decorated: bool,
    maximized: bool,
) -> Option<bool> {
    let borderless_reset = !decorated && maximized && !exclusive_fullscreen;
    Some(on_windows && maximized && !borderless_reset)
}

/// The live `Main.screenBorderless` readback: fullscreen (XNA exclusive in
/// the C#, winit `Fullscreen` here) keeps the pending windowed preference
/// untouched, while a windowed frame reads the form style
/// (`FormBorderStyle.None`, `Main.cs:66281`/`:66404-66412`). Used by
/// [`sync_display`] so re-entering the resolution page shows the retained
/// borderless toggle instead of snapping it off.
pub fn live_borderless(fullscreen: bool, decorated: bool, pending: bool) -> bool {
    if fullscreen { pending } else { !decorated }
}

/// `Main.minScreenW/H` (`Main.cs:768-770`): the floor the `SetDisplayMode`
/// clamp keeps (`:68219-68222`) and the lower bound
/// `CollectDisplayResolutionsFromAdapter` filters (`:10982`).
const MODE_MIN_W: u32 = 800;
const MODE_MIN_H: u32 = 600;

/// `Main.maxScreenW/H`'s static default (`Main.cs:764-766`, the Reach
/// profile) and the HiDef arm of `SetGraphicsProfileInternal`
/// (`:3915-3932`: `maxScreenW = 4096; maxScreenH = 4096`, `:3921-3923`).
const REACH_MAX_SCREEN_W: u32 = 1920;
const REACH_MAX_SCREEN_H: u32 = 1200;
const HIDEF_MAX_SCREEN_W: u32 = 4096;
const HIDEF_MAX_SCREEN_H: u32 = 4096;

/// `Main.LoadContent_TryEnteringHiDef`'s profile pick (`Main.cs:11112-11130`),
/// the same gate as `app/loop.rs`'s private `selected_graphics_profile`:
/// `Support4K` (persisted config flag, default true — [`Settings::support_4k`],
/// `Main.cs:11117`), the adapter supports HiDef (a wgpu adapter whose 2D
/// texture limit reaches 4096 stands in for `IsProfileSupported`) and the
/// monitor exceeds `MaxWorldViewSize` (1920x1200, `:758-762`). Without any of
/// the three the ceiling stays the static Reach default.
fn screen_cap(support_4k: bool, adapter_supports_hidef: bool, monitor: (u32, u32)) -> (u32, u32) {
    let mut flag = support_4k && adapter_supports_hidef;
    if monitor.0 <= REACH_MAX_SCREEN_W && monitor.1 <= REACH_MAX_SCREEN_H {
        flag = false;
    }
    if flag {
        (HIDEF_MAX_SCREEN_W, HIDEF_MAX_SCREEN_H)
    } else {
        (REACH_MAX_SCREEN_W, REACH_MAX_SCREEN_H)
    }
}

/// The live `Main.maxScreenW/H` for the window ([`screen_cap`] over the default
/// adapter's current display mode — the primary monitor as the DefaultAdapter
/// proxy (`Main.cs:11118`), falling back to the current monitor — and the
/// adapter; without a monitor the Reach default stands).
pub(crate) fn max_screen_size(app: &crate::app::App, window: &winit::window::Window) -> (u32, u32) {
    let monitor = window
        .primary_monitor()
        .or_else(|| window.current_monitor())
        .map(|m| {
            let s = m.size();
            (s.width, s.height)
        })
        .unwrap_or((0, 0));
    let adapter_supports_hidef = app
        .gpu
        .as_ref()
        .is_some_and(|g| g.adapter.limits().max_texture_dimension_2d >= 4096);
    screen_cap(app.settings.support_4k(), adapter_supports_hidef, monitor)
}

/// `Main.SetDisplayMode`'s proportional over-cap clamp (`Main.cs:68160-68171`,
/// the borderless/maximized/fullscreen arm): width first, then height (the
/// second arm re-reads the scaled width). The `(int)` casts truncate.
fn clamp_proportional(mut width: i32, mut height: i32, max_screen: (u32, u32)) -> (i32, i32) {
    let max_w = max_screen.0 as i32;
    let max_h = max_screen.1 as i32;
    if width > max_w {
        let num = height as f32 / width as f32;
        width = max_w;
        height = (num * width as f32) as i32;
    }
    if height > max_h {
        let num = width as f32 / height as f32;
        height = max_h;
        width = (num * height as f32) as i32;
    }
    (width, height)
}

/// c2491 — `CacheSupportedDisplaySizes`/`CollectDisplayResolutionsFromAdapter`
/// (`Main.cs:10961-10987`) + `IsModeOfSameResolutionRegistered`
/// (`:11001-11011`): walk each adapter (monitor) in turn — the primary first,
/// then the rest (`:10964-10971`) — keep the modes inside the
/// `minScreenW/H..maxScreenW/H` window (`:10982`), register a resolution only
/// the first time it is seen, and fall back to `minScreenW/H` (800x600) when
/// the whole walk found nothing (`:10972-10975`). Each monitor's modes are
/// sorted ascending by `(width, height)`: winit yields its `BTreeSet` of modes
/// in descending resolution order (`winit-0.30.13/src/monitor.rs:35-47`) while
/// the C# driver enumeration (`SupportedDisplayModes`) runs ascending.
fn collect_display_modes(
    monitors: impl IntoIterator<Item = impl IntoIterator<Item = (u32, u32)>>,
    max_screen: (u32, u32),
) -> Vec<(u32, u32)> {
    let mut modes: Vec<(u32, u32)> = Vec::new();
    for sizes in monitors {
        let mut sizes: Vec<(u32, u32)> = sizes
            .into_iter()
            .filter(|&(w, h)| {
                w >= MODE_MIN_W
                    && w <= max_screen.0
                    && h >= MODE_MIN_H
                    && h <= max_screen.1
            })
            .collect();
        sizes.sort_unstable();
        sizes.dedup();
        for size in sizes {
            if !modes.contains(&size) {
                modes.push(size);
            }
        }
    }
    if modes.is_empty() {
        modes.push((MODE_MIN_W, MODE_MIN_H));
    }
    modes
}

/// The window's supported modes across every monitor in the adapter order
/// `CacheSupportedDisplaySizes` uses (`Main.cs:10961-10987`): the primary
/// monitor first, then the remaining monitors (`window.available_monitors`),
/// each fed through [`collect_display_modes`]. The C# walks every graphics
/// adapter's `SupportedDisplayModes` (`DefaultAdapter`, then the rest); winit
/// exposes one monitor's modes per call, so the port's adapter list is the
/// monitor list.
pub(crate) fn display_modes(
    window: &winit::window::Window,
    max_screen: (u32, u32),
) -> Vec<(u32, u32)> {
    let mut monitors: Vec<winit::monitor::MonitorHandle> = Vec::new();
    if let Some(primary) = window.primary_monitor() {
        monitors.push(primary);
    }
    if let Some(current) = window.current_monitor() {
        if !monitors.contains(&current) {
            monitors.push(current);
        }
    }
    for monitor in window.available_monitors() {
        if !monitors.contains(&monitor) {
            monitors.push(monitor);
        }
    }
    let per_monitor: Vec<Vec<(u32, u32)>> = monitors
        .iter()
        .map(|monitor| {
            monitor
                .video_modes()
                .map(|mode| {
                    let size = mode.size();
                    (size.width, size.height)
                })
                .collect()
        })
        .collect();
    collect_display_modes(per_monitor, max_screen)
}

/// `Main.SetResolution(width, height)` (`Main.cs:68112-68115`):
/// `SetDisplayMode(width, height, graphics.IsFullScreen)` - the pending size is
/// recorded (and persisted - `Main.SaveSettings` writes
/// `PreferredBackBufferWidth/Height`, `:4387-4401`), the window follows it when
/// it is not fullscreen, and the renderer's logical screen is re-derived from
/// it in both states (the fullscreen `ApplyChanges`, `:68239-68241`).
pub fn set_resolution(app: &mut crate::app::App, width: u32, height: u32) {
    // A09-0379 — `SetResolution` calls `SetDisplayMode(..., graphics.IsFullScreen)`
    // (`Main.cs:68112-68115`), and a windowed borderless call still enters
    // `SetDisplayModeAsBorderless` while `screenBorderlessPendingResizes > 0`
    // (`:53717-53726`), e.g. after a fullscreen boot was left.
    let borderless_resize = app.ingame_options.borderless_pending_resizes > 0;
    set_display_mode(app, width, height, borderless_resize);
}

/// c2493 — `SetDisplayMode`'s `Platform.IsWindows` form read
/// (`Main.cs:68121-68135`): on Windows `screenMaximized = form.WindowState ==
/// Maximized` (`:68124`), a borderless windowed maximized form is forced back
/// to `FormWindowState.Normal` (`:68125-68129`), and `flag =
/// form.FormBorderStyle == FormBorderStyle.None` (`:68130`); on other platforms
/// `screenMaximized = false` (`:68132-68135`) and the borderless-style reset
/// (`:68191-68198`) never runs. Returns `(screenMaximized, flag)`.
fn display_form_flags(
    on_windows: bool,
    is_maximized: bool,
    is_decorated: bool,
    screen_borderless: bool,
    is_fullscreen: bool,
) -> (bool, bool) {
    if on_windows {
        // `:68125-68129`: borderless && maximized && !graphics.IsFullScreen
        // clears `screenMaximized`.
        let maximized = is_maximized && !(screen_borderless && !is_fullscreen);
        (maximized, !is_decorated)
    } else {
        (false, false)
    }
}

/// `PlayerInput.SteamDeckIsUsed` (`PlayerInput.cs:423`, `UseSteamDeckIfPossible`
/// from `SteamUtils.IsSteamRunningOnSteamDeck()`,
/// `PlatformSocialModule.cs:14`): the Steam client on SteamOS exports
/// `SteamDeck=1`; absent everywhere else. `pub(crate)` for the A08-0016
/// `AchievementAdvisor.CanDrawAboveCoins` gate (`AchievementAdvisor.cs:32`).
pub(crate) fn steam_deck_used() -> bool {
    std::env::var_os("SteamDeck").is_some_and(|v| v == "1")
}

/// `Main.SetDisplayMode(width, height, fullscreen)`'s clamp and window
/// application (`Main.cs:68117-68281`):
/// * the arm gate `(screenBorderless || screenMaximized || graphics.IsFullScreen)
///   | fullscreen` (`:68139`; `fullscreen` == `IsFullScreen` here, `:68114`):
///   the borderless/maximized/fullscreen arm takes the monitor bounds when the
///   borderless pending-resize counter is armed (`SetDisplayModeAsBorderless`,
///   `:53717-53727`), then clamps proportionally (`:68160-68171`); the plain
///   windowed arm resets a still-borderless form to `displayWidth[0]/[1]`
///   (`:68194-68198`) and clamps each axis independently (`:68200-68201`);
/// * the even mask and the 800x600 floor (`:68219-68222`);
/// * `PendingResolutionWidth/Height = screenWidth/Height` (`:68248-68249`) and,
///   windowed, the form style (`FormBorderStyle.None` for borderless +
///   `ApplyBorderlessResolution`'s monitor origin, `Sizable` otherwise,
///   `:68251-68264`).
///
/// `borderless_resize` is `screenBorderlessPendingResizes > 0`; `apply_display`
/// arms it (`Main.cs:51590`) and the in-game [`set_resolution`] passes the live
/// counter, so both enter the borderless arm while it is unspent.
fn set_display_mode(app: &mut crate::app::App, width: u32, height: u32, borderless_resize: bool) {
    let d = app.ingame_options.display;
    let window = app.window.clone();
    let max_screen = match window.as_ref() {
        Some(w) => max_screen_size(app, w),
        None => (REACH_MAX_SCREEN_W, REACH_MAX_SCREEN_H),
    };
    // `fullscreen` argument = `graphics.IsFullScreen` (`Main.cs:68114`).
    let exclusive = d.fullscreen;
    // `Platform.IsWindows` (`:68121`/`:68191`): only Windows reads the form
    // state; other platforms force `screenMaximized = false` (`:68132-68135`)
    // and never take the `flag` borderless-style reset (`:68191-68198`).
    let on_windows = cfg!(windows);
    let is_maximized = window.as_ref().is_some_and(|w| w.is_maximized());
    let (maximized, form_none) = display_form_flags(
        on_windows,
        is_maximized,
        window.as_ref().is_some_and(|w| w.is_decorated()),
        d.borderless,
        exclusive,
    );
    // `:68125-68129`: `if (screenBorderless && screenMaximized &&
    // !graphics.IsFullScreen) { screenMaximized = false;
    // form.WindowState = FormWindowState.Normal; }` — a borderless windowed
    // maximized form is restored to Normal.
    if on_windows && is_maximized && d.borderless && !exclusive {
        if let Some(win) = window.as_ref() {
            win.set_maximized(false);
        }
    }
    // `Screen.FromPoint(form.Location).Bounds` (`:53722`/`:53734`): the monitor
    // the form currently sits on; `primary_monitor` is the boot fallback.
    let monitor = window
        .as_ref()
        .and_then(|w| w.current_monitor().or_else(|| w.primary_monitor()));
    let mut w = width.min(i32::MAX as u32) as i32;
    let mut h = height.min(i32::MAX as u32) as i32;
    let mut borderless_bounds: Option<winit::dpi::PhysicalPosition<i32>> = None;
    if d.borderless || maximized || exclusive {
        // `:68141-68151`: `PlayerInput.SteamDeckIsUsed` (`flag3`) forces
        // 1280x800 + `TryPickingDefaultUIScale(800f)` while both the old
        // `IsFullScreen` and the target `fullscreen` are false, and skips
        // `SetDisplayModeAsBorderless` (`:68155`).
        let flag3 = steam_deck_used();
        if flag3 && !exclusive {
            w = 1280;
            h = 800;
            app.settings.try_picking_default_ui_scale(800.0);
        }
        // `SetDisplayModeAsBorderless` (`Main.cs:53717-53727`, called at
        // `:68155-68158` when `!fullscreen && !flag3`): the armed borderless
        // resize takes the current monitor's bounds and picks the default UI
        // scale from their height (`:53725`). c22503 — the call sits inside
        // `if (Platform.IsWindows)` (`:68152-68158`).
        if cfg!(windows) && !exclusive && !flag3 && borderless_resize && d.borderless {
            if let Some(m) = monitor.as_ref() {
                let size = m.size();
                w = size.width.min(i32::MAX as u32) as i32;
                h = size.height.min(i32::MAX as u32) as i32;
                app.settings.try_picking_default_ui_scale(h as f32);
                // `screenBorderlessPendingResizes--` (`Main.cs:53721`).
                app.ingame_options.borderless_pending_resizes =
                    app.ingame_options.borderless_pending_resizes.saturating_sub(1);
                borderless_bounds = Some(m.position());
            }
        }
        // `:68160-68171`: proportional over-cap clamp.
        let (cw, ch) = clamp_proportional(w, h, max_screen);
        w = cw;
        h = ch;
    } else {
        // `:68194-68198`: a form still in the borderless style resets to the
        // adapter's first registered mode (`displayWidth[0]`/`displayHeight[0]`).
        if form_none {
            if let Some(win) = window.as_ref() {
                if let Some(&(mw, mh)) = display_modes(win, max_screen).first() {
                    w = mw.min(i32::MAX as u32) as i32;
                    h = mh.min(i32::MAX as u32) as i32;
                }
            }
        }
        // `:68200-68201`: per-axis `Math.Min` for the plain windowed arm.
        w = w.min(max_screen.0 as i32);
        h = h.min(max_screen.1 as i32);
    }
    // `:68206-68218` (the Windows `form.ClientSize < PreferredBackBuffer`
    // guard, gated by `Platform.IsWindows && !fullscreen && !flag2` where
    // `flag2` is `:68204`'s `PreferredBackBuffer != Viewport`): a windowed port
    // backbuffer IS the client rect (`App::sync_surface_size`), so
    // `PreferredBackBuffer == Viewport` and `ClientSize < PreferredBackBuffer`
    // can never hold — the guard can never fire here. The windowed-borderless
    // `flag` reset (`:68194-68198`, the `:68130` `FormBorderStyle.None` arm) is
    // the `form_none` branch above.
    // `:68219-68222`: even mask, then the min-screen floor.
    let new_width = (w & !1).max(MODE_MIN_W as i32) as u32;
    let new_height = (h & !1).max(MODE_MIN_H as i32) as u32;
    // `:68248-68249`: `PendingResolutionWidth = screenWidth; PendingResolutionHeight =
    // screenHeight;` runs unconditionally, including the borderless apply
    // (where `SetDisplayModeAsBorderless` already replaced the pair with the
    // clamped monitor bounds, `:53722-53724`).
    let borderless_apply = borderless_bounds.is_some();
    {
        let d = &mut app.ingame_options.display;
        d.width = new_width;
        d.height = new_height;
    }
    let snapshot = app.ingame_options.display;
    snapshot.write_to(&mut app.settings);
    if let Some(win) = window.as_ref() {
        if !exclusive {
            // winit models the borderless form as `Fullscreen::Borderless`, but
            // the C# borderless window is windowed (`IsFullScreen == false`):
            // leave the winit fullscreen state so the requested size applies.
            if win.fullscreen().is_some() {
                win.set_fullscreen(None);
            }
            // `Main.cs:68251-68264`: `ApplyBorderlessResolution` moves the
            // borderless form to the monitor origin and sets `FormBorderStyle.None`;
            // the plain window is `FormBorderStyle.Sizable`. c22503 — that
            // form styling is inside `if (Platform.IsWindows && !fullscreen)`.
            if cfg!(windows) {
                if let Some(pos) = borderless_bounds {
                    win.set_outer_position(pos);
                }
                win.set_decorations(!app.ingame_options.display.borderless);
            }
            let size = if borderless_apply {
                monitor
                    .as_ref()
                    .map(|m| m.size())
                    .unwrap_or_else(|| winit::dpi::PhysicalSize::new(new_width, new_height))
            } else {
                winit::dpi::PhysicalSize::new(new_width, new_height)
            };
            let _ = win.request_inner_size(size);
        }
    }
    // `Main.SetDisplayMode` sets `PreferredBackBufferWidth/Height` and calls
    // `ApplyChanges` whether or not the display is fullscreen
    // (`Main.cs:68239-68241`). While fullscreen the port's backbuffer is the
    // chosen `DisplayWidth/Height`, which `App::sync_surface_size` publishes to
    // `Gpu.config`; without this call the row only changed the label until the
    // next window resize.
    app.sync_surface_size();
}

/// `Main.ToggleFullScreen()` (`Main.cs:68102-68105`) -> `SetFullScreen` ->
/// `SetDisplayMode(PendingResolutionWidth, PendingResolutionHeight, fullscreen)`
/// (`:68107-68110`, `:68117-68281`): flip `IsFullScreen`; the pending pair
/// goes through the fullscreen arm's proportional clamp (`:68160-68171`), the
/// even mask and the 800x600 floor (`:68219-68222`) and is written back into
/// `PendingResolutionWidth/Height` (`:68248-68249`). The fullscreen target is
/// `Fullscreen::Borderless(None)` (winit's desktop-fullscreen), the windowed
/// arm restores the clamped pending resolution. Both arms persist through
/// [`DisplayState::write_to`] (`"Fullscreen"`, `Main.cs:4383`).
pub fn toggle_fullscreen(app: &mut crate::app::App) {
    let window = app.window.clone();
    // `Main.ToggleFullScreen` flips `graphics.IsFullScreen`
    // (`Main.cs:68102-68105`), not the winit surface state: a borderless boot
    // is a winit fullscreen window with `IsFullScreen == false`, and Alt+Enter
    // there must enter EXCLUSIVE fullscreen (the internal-resolution stretch).
    let exclusive_now = match window.as_ref() {
        Some(w) => w.fullscreen().is_some() && app.settings.fullscreen,
        None => app.ingame_options.display.fullscreen,
    };
    let want_fullscreen = !exclusive_now;
    let max_screen = match window.as_ref() {
        Some(w) => max_screen_size(app, w),
        None => (REACH_MAX_SCREEN_W, REACH_MAX_SCREEN_H),
    };
    // `:68160-68171`: proportional over-cap clamp of the pending pair.
    let d = app.ingame_options.display;
    let (w, h) = clamp_proportional(
        d.width.min(i32::MAX as u32) as i32,
        d.height.min(i32::MAX as u32) as i32,
        max_screen,
    );
    // `:68219-68222`: even mask, then the min-screen floor.
    let new_width = (w & !1).max(MODE_MIN_W as i32) as u32;
    let new_height = (h & !1).max(MODE_MIN_H as i32) as u32;
    // `:68248-68249`: `PendingResolutionWidth/Height = screenWidth/Height`.
    let d = &mut app.ingame_options.display;
    d.fullscreen = want_fullscreen;
    d.width = new_width;
    d.height = new_height;
    let snapshot = *d;
    snapshot.write_to(&mut app.settings);
    if let Some(window) = window.as_ref() {
        if want_fullscreen {
            window.set_fullscreen(Some(winit::window::Fullscreen::Borderless(None)));
        } else {
            window.set_fullscreen(None);
            // Back to the pending windowed form (`SetDisplayMode`'s
            // `FormBorderStyle.Sizable` / `None` arms, `Main.cs:68251-68264`).
            let borderless = app.ingame_options.display.borderless;
            let mut restored = false;
            if borderless && app.ingame_options.borderless_pending_resizes > 0 {
                // `ApplyBorderlessResolution` (`Main.cs:53729-53740`): consumes
                // an armed borderless resize, moves the form to the monitor
                // origin and takes the monitor bounds.
                app.ingame_options.borderless_pending_resizes =
                    app.ingame_options.borderless_pending_resizes.saturating_sub(1);
                if let Some(m) = window
                    .current_monitor()
                    .or_else(|| window.primary_monitor())
                {
                    window.set_outer_position(m.position());
                    window.set_decorations(false);
                    let _ = window.request_inner_size(m.size());
                    restored = true;
                }
            }
            if !restored {
                window.set_decorations(!borderless);
                let _ = window
                    .request_inner_size(winit::dpi::PhysicalSize::new(new_width, new_height));
            }
        }
    }
    // `Main.SetDisplayMode` sets `PreferredBackBufferWidth/Height` and calls
    // `ApplyChanges` (`Main.cs:68239-68241`).
    app.sync_surface_size();
}

/// `Main.ToggleFullScreen` (`Main.cs:68102-68105`) -> `SetFullScreen`
/// (`:68107-68110`) -> `SetDisplayMode(PendingResolutionWidth,
/// PendingResolutionHeight, !graphics.IsFullScreen)`: menuMode 111's Fullscreen
/// row (`:51575-51579`) applies the menu's PENDING pair, not the live window
/// size. The fullscreen arm (`:68139-68186`, taken because the old
/// `graphics.IsFullScreen` is true or the target is fullscreen) clamps the
/// pair proportionally, masks even and floors at 800x600 (`:68219-68222`), then
/// writes the result back into `PendingResolutionWidth/Height = screenWidth/Height`
/// (`:68248-68249`). The pending borderless flag is NOT committed here (that
/// is the Apply row, `:51589`); the windowed form style follows the applied
/// `screenBorderless`, like [`set_display_mode`].
pub(crate) fn toggle_fullscreen_pending(app: &mut crate::app::App, width: u32, height: u32) {
    let exclusive_now = match app.window.as_ref() {
        Some(w) => w.fullscreen().is_some() && app.settings.fullscreen,
        None => app.ingame_options.display.fullscreen,
    };
    let want_fullscreen = !exclusive_now;
    let window = app.window.clone();
    let max_screen = match window.as_ref() {
        Some(w) => max_screen_size(app, w),
        None => (REACH_MAX_SCREEN_W, REACH_MAX_SCREEN_H),
    };
    // `:68160-68171`: proportional over-cap clamp (`SetDisplayModeAsBorderless`
    // at `:68155` needs the 6-deep Apply counter, never armed by this row).
    let (w, h) = clamp_proportional(
        width.min(i32::MAX as u32) as i32,
        height.min(i32::MAX as u32) as i32,
        max_screen,
    );
    // `:68219-68222`: even mask, then the min-screen floor.
    let new_width = (w & !1).max(MODE_MIN_W as i32) as u32;
    let new_height = (h & !1).max(MODE_MIN_H as i32) as u32;
    let d = &mut app.ingame_options.display;
    d.fullscreen = want_fullscreen;
    d.width = new_width;
    d.height = new_height;
    let snapshot = *d;
    snapshot.write_to(&mut app.settings);
    if let Some(win) = window.as_ref() {
        if want_fullscreen {
            if win.fullscreen().is_none() {
                win.set_fullscreen(Some(winit::window::Fullscreen::Borderless(None)));
            }
        } else {
            if win.fullscreen().is_some() {
                win.set_fullscreen(None);
            }
            // `:68251-68264`: `FormBorderStyle.Sizable` / `None` per applied
            // `screenBorderless`, then the clamped size (or the armed
            // `ApplyBorderlessResolution` monitor bounds, `:53729-53740`).
            let borderless = app.ingame_options.display.borderless;
            let mut restored = false;
            if borderless && app.ingame_options.borderless_pending_resizes > 0 {
                app.ingame_options.borderless_pending_resizes =
                    app.ingame_options.borderless_pending_resizes.saturating_sub(1);
                if let Some(m) = win.current_monitor().or_else(|| win.primary_monitor()) {
                    win.set_outer_position(m.position());
                    win.set_decorations(false);
                    let _ = win.request_inner_size(m.size());
                    restored = true;
                }
            }
            if !restored {
                win.set_decorations(!borderless);
                let _ = win
                    .request_inner_size(winit::dpi::PhysicalSize::new(new_width, new_height));
            }
        }
    }
    app.sync_surface_size();
}

/// The resolution row's click (`IngameOptions.cs:911-934`): find the current
/// pending mode in `Main.displayWidth/Height`, advance one and
/// `Main.SetResolution`.
pub fn cycle_resolution(app: &mut crate::app::App) {
    let Some(window) = app.window.as_ref() else {
        // Headless: walk the vanilla ladder so the label still changes.
        let ladder = [(1280u32, 720u32), (1600, 900), (1920, 1080), (2560, 1440)];
        let cur = (
            app.ingame_options.display.width,
            app.ingame_options.display.height,
        );
        let idx = ladder.iter().position(|m| *m == cur).unwrap_or(0);
        let next = ladder[(idx + 1) % ladder.len()];
        set_resolution(app, next.0, next.1);
        return;
    };
    let modes = display_modes(window, max_screen_size(app, window));
    if modes.is_empty() {
        return;
    }
    let cur = (
        app.ingame_options.display.width,
        app.ingame_options.display.height,
    );
    let idx = modes.iter().position(|m| *m == cur).unwrap_or(0);
    let next = modes[(idx + 1) % modes.len()];
    set_resolution(app, next.0, next.1);
}

/// `Main.PendingBorderlessState = !PendingBorderlessState`
/// (`Main.cs:50202`) - the later Settings menu's borderless row; the apply
/// persists it as `"WindowBorderless"` (`:4385`).
pub fn toggle_borderless(app: &mut crate::app::App) {
    // Pending-only (`Main.cs:51571`: `PendingBorderlessState =
    // !PendingBorderlessState`); `WindowBorderless` is written from
    // `screenBorderless` (`:4385`) only by the Apply lambda (`:51589`).
    app.ingame_options.display.borderless = !app.ingame_options.display.borderless;
}

/// `Main.SetResolution` applied with the pending borderless flag
/// (`Main.cs:51585-51592`): `screenBorderless = PendingBorderlessState`,
/// `screenBorderlessPendingResizes = (screenBorderless ? 6 : 0)`, then
/// `SetResolution(PendingResolutionWidth, PendingResolutionHeight)`
/// (`:68112-68115` → `SetDisplayMode(..., graphics.IsFullScreen)`):
/// * borderless windowed: `SetDisplayModeAsBorderless` (`:53717-53727`) takes
///   the monitor bounds, picks the default UI scale from their height
///   (`:53725`) and `ApplyBorderlessResolution` (`:53729-53740`) puts the
///   window at the monitor origin with `FormBorderStyle.None`; the clamped
///   monitor bounds are stored in `PendingResolutionWidth/Height` (`:68248-68249`);
/// * plain windowed: `FormBorderStyle.Sizable` (`:68260`) and the per-axis
///   clamp (`:68194-68222`), a still-borderless form resetting to
///   `displayWidth[0]/[1]`;
/// * fullscreen: the chosen internal backbuffer, clamped proportionally
///   (`:68160-68171`).
/// The in-game page has no borderless row in 1.4.5.8; this is the shared
/// backend the front-end `menu::Page::Resolution` applies.
#[allow(dead_code)]
pub fn apply_display(app: &mut crate::app::App) {
    let d = app.ingame_options.display;
    // `Main.screenBorderless = Main.PendingBorderlessState` (`Main.cs:51589`)
    // then `SetResolution` (`:51591`); persist the applied state.
    d.write_to(&mut app.settings);
    // `screenBorderlessPendingResizes = (screenBorderless ? 6 : 0)` (`:51590`):
    // the countdown the borderless apply consumes (c22502).
    app.ingame_options.borderless_pending_resizes = if d.borderless { 6 } else { 0 };
    if app.window.is_none() {
        return;
    }
    if d.fullscreen {
        // `SetResolution` -> `SetDisplayMode(pending, fullscreen: true)`
        // (`:68114`): the fullscreen arm (`:68139-68186`) skips the borderless
        // substitution (`:68155 !fullscreen`) and clamps the internal backbuffer
        // proportionally.
        if let Some(window) = app.window.as_ref() {
            if window.fullscreen().is_none() {
                window.set_fullscreen(Some(winit::window::Fullscreen::Borderless(None)));
            }
        }
        set_display_mode(app, d.width, d.height, false);
        return;
    }
    // `screenBorderlessPendingResizes = (screenBorderless ? 6 : 0)` (`:51590`):
    // the first `SetDisplayMode` after Apply consumes the pending resize
    // (`SetDisplayModeAsBorderless`, `:53721`) and picks the default UI scale
    // (`:53725`), which is what sizes the borderless window to the monitor; the
    // counter then keeps the next calls in that arm until spent.
    set_display_mode(app, d.width, d.height, d.borderless);
}

/// The `flag` of `:105-110` — the cultures whose long labels shrink the columns.
fn long_label_culture() -> bool {
    matches!(
        crate::lang::active_culture(),
        GameCulture::Russian | GameCulture::Portuguese | GameCulture::Polish | GameCulture::French
    )
}

fn german_culture() -> bool {
    matches!(crate::lang::active_culture(), GameCulture::German)
}

fn italian_or_spanish() -> bool {
    matches!(
        crate::lang::active_culture(),
        GameCulture::Italian | GameCulture::Spanish
    )
}

/// The left column's `(minscale, maxscale, scalespeed)` — `num4 = 0.7`,
/// `num5 = 0.8`, `num6 = 0.01` (`:157-166`) with the long-culture shrink
/// (`:167-180`: 0.4/0.44) and the German one (`:181-185`: 0.55/0.6).
pub fn left_scale_band() -> (f32, f32, f32) {
    let mut min = LEFT_SCALE_MIN;
    let mut max = LEFT_SCALE_MAX;
    if long_label_culture() {
        min = 0.4;
        max = 0.44;
    }
    if german_culture() {
        min = 0.55;
        max = 0.6;
    }
    (min, max, LEFT_SCALE_SPEED)
}

/// The right column's `(minscale, maxscale, scalespeed)` — the per-category
/// `num4/num5/num6` switch (`:296-343`, all categories 1.0/1.001/0.001) with the
/// same culture shrink (`:345-357`; the German/It-Sp deltas are category-bound).
pub fn right_scale_band(category: u8) -> (f32, f32, f32) {
    let mut min = 1.0f32;
    let mut max = 1.001f32;
    if long_label_culture() {
        min -= 0.1;
        max -= 0.1;
    }
    if german_culture() && category == 3 {
        min -= 0.15;
        max -= 0.15;
    }
    if italian_or_spanish() && (category == 0 || category == 3) {
        min -= 0.2;
        max -= 0.2;
    }
    (min, max, 0.001)
}

/// `vector3 = vector / 2f - vector2 / 2f` (`:125-126`).
pub fn panel_origin(screen: Vec2) -> [f32; 2] {
    [
        screen.x * 0.5 - PANEL_W * 0.5,
        screen.y * 0.5 - PANEL_H * 0.5,
    ]
}

/// `IngameOptions._GUIHover` (`:128-129`): the padded panel, each component
/// int-truncated like the C#'s `new Rectangle((int)…, …)` (`:133`/`:135`).
pub fn panel_rect(screen: Vec2) -> [f32; 4] {
    let o = panel_origin(screen);
    [
        (o[0] - PAD) as i32 as f32,
        (o[1] - PAD) as i32 as f32,
        (PANEL_W + PAD * 2.0) as i32 as f32,
        (PANEL_H + PAD * 2.0) as i32 as f32,
    ]
}

/// XNA `Rectangle.Contains(Point)` (`:1557`): inclusive left/top, exclusive
/// right/bottom.
pub fn contains(p: Vec2, rect: [f32; 4]) -> bool {
    p.x >= rect[0] && p.x < rect[0] + rect[2] && p.y >= rect[1] && p.y < rect[1] + rect[3]
}

/// `vector4` (`:207-208`): the left column's label anchor, shifted 55 px left for
/// the long cultures (`:210-212`).
pub fn left_anchor(screen: Vec2) -> [f32; 2] {
    let o = panel_origin(screen);
    let x = if long_label_culture() {
        o[0] + LEFT_ANCHOR_X - 55.0
    } else {
        o[0] + LEFT_ANCHOR_X
    };
    [x, o[1] + COLUMN_ANCHOR_Y]
}

/// `vector5 = (0, vector2.Y - num3 * 5) / (num7 + 1)` (`:181`): the left pitch.
/// `num7 = 7` without the social invite arm (`:178-179`), so the divisor is
/// `num7 + 1 = 8` — the port's [`LEFT_SLOTS`], **not** `LEFT_SLOTS + 1`: the
/// eight rows ride `offset * (1 + i)` for `i` in `0..=num7` (`:187`), the last
/// row landing at `anchor + offset * 8 = 50 + 380 = 430` inside the 480 panel.
pub fn left_pitch() -> f32 {
    (PANEL_H - PAD * 5.0) / LEFT_SLOTS as f32
}

/// Row `i`'s label anchor in the left column — `anchor + offset * (1 + i)`
/// (`DrawLeftSide`'s `anchor + offset * (1 + i)`, `:1496`).
pub fn left_row_anchor(screen: Vec2, i: usize) -> [f32; 2] {
    let a = left_anchor(screen);
    [a[0], a[1] + left_pitch() * (1 + i) as f32]
}

/// The left row's label (`Lang.menu[i]` / `Lang.inter[35]`, `:214-306`).
pub fn left_row_label(i: usize) -> String {
    // A08-0332 — bounds-checked: the public helper must not panic on an
    // out-of-range row index (C# loops stay inside the 8 left rows, `:198`).
    let Some(row) = LEFT_ROWS.get(i) else {
        return String::new();
    };
    match (row.menu, row.inter) {
        (Some(m), _) => crate::lang::menu(m as usize),
        (None, Some(k)) => crate::lang::inter(k as usize),
        _ => String::new(),
    }
}

/// The left row's hover rect — `DrawLeftSide`'s measured-string box
/// (`:1497`): `Rectangle(anchor.X - size.X/2, anchor.Y + offset.Y*(1+i) -
/// size.Y/2, size.X, size.Y)` with every component int-truncated, where
/// `size = DeathText.MeasureString(label) * scale` (`DrawBorderStringBig`,
/// `Utils.cs:2535`). The box is **centred** on the anchor — the old port rect
/// started at the anchor and extended right, so the left half of every label
/// was unclickable.
pub fn left_row_rect(screen: Vec2, lookups: &Lookups, i: usize, scale: f32) -> [f32; 4] {
    let a = left_anchor(screen);
    let label = left_row_label(i);
    let w = text::death_font_width(lookups, &label).unwrap_or(7.0 * label.chars().count() as f32)
        * scale;
    // `DrawBorderStringBig` returns `MeasureString(label) * scale` (`Utils.cs:2697`),
    // whose Y floors with the glyph `Padding.Height` (A08-0390).
    let h = text::death_font_text_height(lookups, &label)
        .unwrap_or_else(|| text::death_line_height(lookups))
        * scale;
    // `IngameOptions.cs:1497`: every component is truncated separately —
    // `(int)anchor.X - (int)vector.X / 2`, `(int)(offset.Y * (1 + i))`,
    // `(int)vector.Y / 2`. Truncating the whole expression (the old port)
    // shifted the hit box by a pixel on fractional anchors (low finding 6).
    let (x, y) = (a[0] as i32, a[1] as i32);
    let offset_y = (left_pitch() * (1 + i) as f32) as i32;
    let (wi, hi) = (w as i32, h as i32);
    [x as f32 - (wi / 2) as f32, (y + offset_y) as f32 - (hi / 2) as f32, wi as f32, hi as f32]
}

/// `vector6` (`:371`): the right column's label anchor.
pub fn right_anchor(screen: Vec2, category: u8) -> [f32; 2] {
    let o = panel_origin(screen);
    let x = if long_label_culture() {
        o[0] + PANEL_W * 2.0 / 3.0
    } else {
        o[0] + RIGHT_ANCHOR_X
    };
    let _ = category;
    [x, o[1] + COLUMN_ANCHOR_Y]
}

/// `vector7 = (0, vector2.Y - num4 * 3) / (num13 + 1)` (`:372`), with the video
/// page's own `Y -= 2f` (`:373-376`).
pub fn right_pitch(category: u8) -> f32 {
    let p = (PANEL_H - PAD * 3.0) / (right_slots(category) as f32 + 1.0);
    if category == 2 { p - 2.0 } else { p }
}

/// Row `i`'s label anchor in the right column — `anchor + offset * (1 + i)`
/// (`DrawRightSide`'s `anchor + offset * (1 + i)`, `:1517`).
///
/// A **bar** row's anchor is `BAR_SHIFT` (`num = 70`) further left: the C# moves
/// the shared `vector6.X` before a bar group and restores it before the next
/// non-bar row (`:406`/`:506`/`:513` on General, `:760`/`:798` on Interface,
/// `:910`/`:945` on Video, `:1078`/`:1194`/`:1206`/`:1355` on Controls). Every
/// row inside a shifted span turns out to be the bar itself, so "bars shift,
/// everything else does not" reproduces the vanilla layout without replaying
/// the anchor's state machine.
pub fn right_row_anchor(screen: Vec2, category: u8, i: usize) -> [f32; 2] {
    let a = right_anchor(screen, category);
    // A08-0332 — a missing row (`i >= page.len()`) takes the unchecked shift
    // instead of panicking on the table index.
    let shift = if page(category)
        .get(i)
        .is_some_and(|row| matches!(row.act, RowAct::Bar(_) | RowAct::ColorBar(_)))
    {
        BAR_SHIFT
    } else {
        0.0
    };
    [a[0] - shift, a[1] + right_pitch(category) * (1 + i) as f32]
}

/// `Color.Lerp(Color.Gray, Color.White, t)` (`:1465`, `:1485`).
fn gray_to_white(t: f32) -> [f32; 4] {
    let t = t.clamp(0.0, 1.0);
    let g = 128.0 / 255.0;
    [g + (1.0 - g) * t, g + (1.0 - g) * t, g + (1.0 - g) * t, 1.0]
}

/// `Color.Gold` — the selected category's tint (`:1494`).
const GOLD: [f32; 4] = [1.0, 215.0 / 255.0, 0.0, 1.0];

/// `Utils.DrawBorderStringMeasured`'s centred anchor (`origin 0.5, 0.5`,
/// `:1517`): the MouseText label with `ChatManager`'s four-way black shadow at
/// `spread = 1.5f` (`Utils.cs:2506`, `ChatManager.cs:333-344`).
///
/// The long cultures' three scale rows are wrapped to `maxWidth`
/// (`IngameOptions.cs:526-529`, `:568-571`, `:774-778`), so the label can carry
/// `'\n'` rows: the block is measured as a whole (max line width × row count,
/// `DynamicSpriteFont.MeasureString`, `DynamicSpriteFont.cs:272-318`) and every
/// row draws from the block's left edge — XNA's `origin.X = 0.5 * maxWidth`
/// shifts the block, it does not centre each row (`Utils.cs:2505-2506`).
fn centred_text(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    anchor: [f32; 2],
    scale: f32,
    colour: [f32; 4],
    label: &str,
) {
    let (w, h) = crate::ui::text_wrap::measure_string(lookups.ui_font.as_ref(), label);
    let (w, h) = (w * scale, h * scale);
    let step = text::line_height(lookups) * scale;
    let mut y = anchor[1] - h * 0.5;
    for line in label.split('\n') {
        text::draw_border_string(
            r,
            lookups,
            text::BorderFont::Ui,
            anchor[0] - w * 0.5,
            y,
            scale,
            &[[-1.5, 0.0], [1.5, 0.0], [0.0, -1.5], [0.0, 1.5]],
            colour,
            line,
        );
        y += step;
    }
}

/// `Utils.DrawBorderStringBig`'s centred anchor (`origin 0.5, 0.5`, `:1496`):
/// the **DeathText** label with the 3x3 black ring at ±1 px
/// (`Utils.cs:2527-2534`) — the left column's font, not the MouseText one.
fn centred_big_text(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    anchor: [f32; 2],
    scale: f32,
    colour: [f32; 4],
    label: &str,
) {
    let w = text::large_text_width(r, lookups, label) * scale;
    // `DrawBorderStringBig`'s returned `MeasureString(label) * scale` (`Utils.cs:2697`),
    // Y floored with the glyph `Padding.Height` (A08-0390).
    let h = text::death_font_text_height(lookups, label)
        .unwrap_or_else(|| text::death_line_height(lookups))
        * scale;
    let ring: Vec<[f32; 2]> = (-1..=1)
        .flat_map(|i| (-1..=1).map(move |j| [i as f32, j as f32]))
        .collect();
    text::draw_border_string(
        r,
        lookups,
        text::BorderFont::Death,
        anchor[0] - w * 0.5,
        anchor[1] - h * 0.5,
        scale,
        &ring,
        colour,
        label,
    );
}

/// The right row's hover rect — `DrawRightSide`'s measured-string box
/// (`:1519`): the same centred, int-truncated rectangle as [`left_row_rect`],
/// but over the **drawn** label (the bar rows' box follows them left) at the
/// row's draw scale ([`row_draw_scale`]). The MouseText font measures it
/// (`DrawBorderStringMeasured`, `Utils.cs:2504-2507`).
pub fn right_row_rect(
    screen: Vec2,
    lookups: &Lookups,
    settings: &Settings,
    display: DisplayState,
    category: u8,
    i: usize,
    scale: f32,
) -> [f32; 4] {
    right_row_rect_live(
        screen,
        lookups,
        settings,
        display,
        category,
        i,
        scale,
        RowLive::default(),
    )
}

/// [`right_row_rect`] measuring the label [`row_label_live`] draws (the live
/// scale readouts change the percentage digits, so the hover box must follow).
pub fn right_row_rect_live(
    screen: Vec2,
    lookups: &Lookups,
    settings: &Settings,
    display: DisplayState,
    category: u8,
    i: usize,
    scale: f32,
    live: RowLive,
) -> [f32; 4] {
    // The hover box must follow the **drawn** label: bar rows use
    // `right_row_anchor`'s 70 px `BAR_SHIFT` (K3-1) and every row uses its
    // own pitch. `DrawRightSide` measures the box at that same anchor
    // (`IngameOptions.cs:1519`).
    let a = right_row_anchor(screen, category, i);
    let base_y = right_anchor(screen, category)[1];
    // A08-0332 — an out-of-range row returns an empty rect instead of
    // panicking (the public helper; in-repo callers stay inside `page`).
    let Some(row) = page(category).get(i) else {
        return [0.0; 4];
    };
    let label = row_label_live(row, settings, display, lookups, live);
    let draw_scale = scale * row_draw_scale(category, i);
    // `Utils.DrawBorderStringMeasured` measures the whole block
    // (`DynamicSpriteFont.MeasureString`, `DynamicSpriteFont.cs:272-318`), so a
    // wrapped label's box is max-line-width x row-count.
    let (w, h) = crate::ui::text_wrap::measure_string(lookups.ui_font.as_ref(), &label);
    let (w, h) = (w * draw_scale, h * draw_scale);
    // `IngameOptions.cs:1519`: `(int)anchor.X - (int)vector.X / 2`,
    // `(int)anchor.Y + (int)(offset.Y * (1 + i)) - (int)vector.Y / 2` — the
    // base anchor and the per-row offset truncate separately.
    let x = a[0] as i32;
    let y = base_y as i32 + (right_pitch(category) * (1 + i) as f32) as i32;
    let (wi, hi) = (w as i32, h as i32);
    [x as f32 - (wi / 2) as f32, y as f32 - (hi / 2) as f32, wi as f32, hi as f32]
}

/// The per-row scale multiplier the C# passes to `DrawRightSide`: the zoom
/// label draws at `rightScale * 0.85f` (`:530`), the UI-scale label at
/// `* 0.75f` (`:572`), the map-scale label at `* 0.85f` (`:779`), and the
/// lock-on / smart-blocks / smart-priority rows at `* 0.9f` (`:1399`, `:1408`,
/// `:1426`); every other row at 1.
pub fn row_draw_scale(category: u8, i: usize) -> f32 {
    match (category, i) {
        (0, 6) | (1, 7) => 0.85,
        (0, 7) => 0.75,
        (3, 11) | (3, 12) | (3, 14) => 0.9,
        _ => 1.0,
    }
}

/// `IngameOptions.valuePosition.X = vector3.X + vector2.X - num4 / 2 - 20f`
/// (`:427`; `num4 = 20` is the padding, `num3` is the wrap width): the value
/// bar's track right edge.
pub fn bar_right_x(screen: Vec2) -> f32 {
    panel_origin(screen)[0] + PANEL_W - PAD * 0.5 - 20.0
}

/// The bar's vertical centre: `DrawRightSide` leaves
/// `valuePosition = anchor + offset * (1 + i) + size * (0.5, 0)` (`:1491`),
/// the caller then does `valuePosition.Y -= 3f` (`:428`) before
/// `DrawValueBar` centres the track on it. The X half is overwritten by
/// [`bar_right_x`] before every bar, so only the row's Y matters.
pub fn bar_center_y(screen: Vec2, category: u8, i: usize) -> f32 {
    right_row_anchor(screen, category, i)[1] - 3.0
}

/// The colour bars' extra left shift: `valuePosition.X -= num2` with
/// `num2 = 60f` (`:127`, `:1089` etc.) — 126 in the long cultures (`:1098`).
pub fn color_bar_right_x(screen: Vec2) -> f32 {
    let num2 = if long_label_culture() { 126.0 } else { 60.0 };
    bar_right_x(screen) - num2
}

/// The in-game window's bar draw scale — `float scale = 0.75f` (`:116`),
/// passed to every `DrawValueBar` call in `Draw`.
pub const BAR_SCALE: f32 = 0.75;

/// `Language.GetTextValue` through the port's table ([`crate::lang`]).
pub fn label_text(label: Label) -> String {
    match label {
        Label::Menu(i) => crate::lang::menu(i as usize),
        Label::Inter(i) => crate::lang::inter(i as usize),
        Label::Text(k) => crate::lang::text(k),
        Label::Blank => String::new(),
    }
}

/// The `GameUI.Enabled` / `GameUI.Disabled` words the `:995-1063` rows append.
fn enabled_word(on: bool) -> String {
    crate::lang::text(if on {
        "GameUI.Enabled"
    } else {
        "GameUI.Disabled"
    })
}

/// `Main.temporaryGUIScaleSlider = num16 * 1.5f + 0.5f` then truncated to two
/// decimals (`(float)(int)(x * 100f) / 100f`, `IngameOptions.cs:588-589`).
fn ui_scale_slider(v: f32) -> f32 {
    ((v * 1.5 + 0.5) * 100.0).trunc() / 100.0
}

/// A bar's current `0..1` value.
pub fn bar_value(settings: &Settings, bar: Bar) -> f32 {
    match bar {
        Bar::Music => settings.music_volume,
        Bar::Sound => settings.sound_volume,
        Bar::Ambient => settings.ambient_volume,
        // `Main.GameZoomTarget - 1f` (`:540`) passed raw to `DrawValueBar`
        // (no clamp, like `DrawValueBar`'s `perc`, `:1594`): the track spans
        // the 1.0..2.0 range.
        Bar::Zoom => settings.zoom - 1.0,
        // `Main.temporaryGUIScaleSlider` tracks 0.5..2.0
        // (`num16 * 1.5f + 0.5f`, `:588`) and the bar fraction is
        // `(slider - 0.5f) / 1.5f` clamped 0..1 (`:582`); the port's stored
        // `ui_scale` is that slider's value.
        Bar::UiScale => ((settings.ui_scale - 0.5) / 1.5).clamp(0.0, 1.0),
        // `Main.bgScroll` 0..100 (`:937-961`).
        Bar::Parallax => settings.parallax_scroll as f32 / 100.0,
        // `(Main.MapScale - 0.5f) / 0.5f` (`:789`): the 0.5..1.0 range.
        Bar::MapScale => ((settings.map_scale - 0.5) / 0.5).clamp(0.0, 1.0),
    }
}

/// Write a bar's value back (`:424`, `:456`, `:489`, `:535`).
pub fn set_bar_value(settings: &mut Settings, bar: Bar, v: f32) {
    match bar {
        Bar::Music => settings.music_volume = v,
        Bar::Sound => settings.sound_volume = v,
        Bar::Ambient => settings.ambient_volume = v,
        Bar::Zoom => settings.zoom = 1.0 + v,
        // `Main.bgScroll = (int)(num19 * 100f)` (`:928`) — truncation, not
        // rounding.
        Bar::Parallax => settings.parallax_scroll = (v * 100.0) as i32,
        // `Main.temporaryGUIScaleSlider = num16 * 1.5f + 0.5f` then truncated
        // to two decimals (`(float)(int)(x * 100f) / 100f`, `:588-589`); the
        // provisional slider becomes `Main.UIScale` on the drop (`:585`).
        Bar::UiScale => settings.ui_scale = ui_scale_slider(v),
        // `Main.MapScale = num18 * 0.5f + 0.5f` (`:795`).
        Bar::MapScale => settings.map_scale = v * 0.5 + 0.5,
    }
}

/// [`bar_value`] for the drawn track: while a UI-scale drag is live the track
/// follows the provisional slider (`DrawValueBar(sb, scale,
/// MathHelper.Clamp((Main.temporaryGUIScaleSlider - 0.5f) / 1.5f, 0f, 1f))`,
/// `IngameOptions.cs:582`), not the last applied `Main.UIScale`.
fn bar_value_live(settings: &Settings, options: &IngameOptions, bar: Bar) -> f32 {
    if bar == Bar::UiScale && options.ui_scale_provisional >= 0.0 {
        return ((options.ui_scale_provisional - 0.5) / 1.5).clamp(0.0, 1.0);
    }
    bar_value(settings, bar)
}

/// The `(border, channel)` pair a colour bar edits — the cursor set
/// (`Main.mouseColorSlider`, `:1091-1172`) or the border set
/// (`Main.mouseBorderColorSlider`, `:1219-1336`).
fn color_bar_channel(bar: ColorBar) -> (bool, ColorSliderChannel) {
    match bar {
        ColorBar::MouseHue => (false, ColorSliderChannel::Hue),
        ColorBar::MouseSat => (false, ColorSliderChannel::Saturation),
        ColorBar::MouseLum => (false, ColorSliderChannel::Luminance),
        ColorBar::BorderHue => (true, ColorSliderChannel::Hue),
        ColorBar::BorderSat => (true, ColorSliderChannel::Saturation),
        ColorBar::BorderLum => (true, ColorSliderChannel::Luminance),
        ColorBar::BorderAlpha => (true, ColorSliderChannel::Alpha),
    }
}

/// A colour bar's current `0..1` value — the float HSL/alpha channel of the
/// slider set ([`Settings::color_slider_value`], `ColorSlidersSet.GetHSLVector`
/// `ColorSlidersSet.cs:37-40` + `Alpha` `:13`), the same `hSLVector` the C#
/// reads at the top of the frame (`:1100`, `:1225`). Reading the raw float
/// keeps a gradual drag off the persisted bytes.
pub fn color_bar_value(settings: &Settings, bar: ColorBar) -> f32 {
    let (border, channel) = color_bar_channel(bar);
    let v = settings.color_slider_value(border, channel);
    match bar {
        // The cursor luminance bar reads `GetLerpValue(0.15f, 1f, l, clamped)`
        // (`:1190`, `clamped: true`); the border one reads the raw luminance
        // (`:1291`).
        ColorBar::MouseLum => ((v - 0.15) / 0.85).clamp(0.0, 1.0),
        _ => v,
    }
}

/// Write a colour bar's value back — the `hSLVector.X/Y/Z = x` arms
/// (`:1124`, `:1160`, `:1197`, `:1252`, `:1288`, `:1324`, alpha `:1361`)
/// followed by `SetHSL` + `GetColor` (`:1219-1220`, `:1379-1381`). The float
/// channel lands in the set ([`Settings::set_color_slider_value`]) and the
/// stored colour is re-derived from it, so only `GetColor` quantises
/// (`ColorSlidersSet.cs:30-35`): the cursor colour keeps alpha 255 (vanilla
/// persists R/G/B only, `Main.cs:4436-4441`), the border colour's alpha rides
/// its own bar (`:33`).
pub fn set_color_bar_value(settings: &mut Settings, bar: ColorBar, v: f32) {
    let (border, channel) = color_bar_channel(bar);
    let v = match bar {
        // `hSLVector.Z = x * 0.85f + 0.15f` (`:1197`) and the post-write floor
        // `if (hSLVector.Z < 0.15f) hSLVector.Z = 0.15f` (`:1215-1217`) — the
        // cursor's floored luminance; the border's is the raw `x` (`:1324`).
        ColorBar::MouseLum => (v * 0.85 + 0.15).max(0.15),
        _ => v,
    };
    settings.set_color_slider_value(border, channel, v);
    if !border {
        // `IngameOptions.cs:1215-1220`: the cursor slider's luminance is
        // floored at 0.15 and `mouseColor` re-derived through `SetHSL` +
        // `GetColor` every Controls frame, so a Hue/Sat write cannot leave a
        // loaded dark luminance below the floor.
        enforce_cursor_luminance_floor(settings);
    }
}

/// `IngameOptions.cs:1215-1220`: `if (hSLVector.Z < 0.15f) { hSLVector.Z =
/// 0.15f; } Main.mouseColorSlider.SetHSL(hSLVector); Main.mouseColor =
/// Main.mouseColorSlider.GetColor();` — applied every Controls frame.
fn enforce_cursor_luminance_floor(settings: &mut Settings) {
    let l = settings.color_slider_value(false, ColorSliderChannel::Luminance);
    let l = if l < 0.15 { 0.15 } else { l };
    settings.set_color_slider_value(false, ColorSliderChannel::Luminance, l);
}

/// A toggle's current state.
pub fn toggle_state(settings: &Settings, t: Toggle) -> bool {
    match t {
        Toggle::AutoSave => settings.auto_save,
        Toggle::AutoPause => settings.auto_pause,
        Toggle::PlayWhenUnfocused => settings.play_when_unfocused,
        Toggle::ReversedArmorBonuses => settings.reversed_armor_bonuses,
        Toggle::PickupText => settings.pickup_text,
        Toggle::PlacementPreview => settings.placement_preview,
        Toggle::HighlightNewItems => settings.highlight_new_items,
        Toggle::TileGrid => settings.tile_grid,
        Toggle::GamepadInstructions => settings.gamepad_instructions,
        Toggle::BossBarText => settings.boss_bar_text,
        Toggle::FlashyEffectsInterface => settings.flashy_effects_interface,
        Toggle::Background => settings.background,
        Toggle::Blood => settings.blood,
        Toggle::ForegroundSunlight => settings.foreground_sunlight,
        Toggle::HeatDistortion => settings.use_heat_distortion,
        Toggle::StormEffects => settings.use_storm_effects,
        Toggle::TilesSway => settings.tiles_sway,
        Toggle::ScreenShake => settings.use_screen_shake,
        Toggle::FlashyEffectsWorld => settings.flashy_effects_world,
        // `Main.SettingsEnabled_AutoReuseAllItems` (`:677-684`).
        Toggle::AutoReuseAll => settings.auto_reuse_all,
        // `Main.SettingsEnabled_OpaqueBoxBehindTooltips` (`:832-840`).
        Toggle::OpaqueTooltipBox => settings.opaque_tooltip_box,
    }
}

/// Flip a toggle (`Main.autoSave = !Main.autoSave`, `:613` and the twins).
pub fn flip_toggle(settings: &mut Settings, t: Toggle) {
    let on = !toggle_state(settings, t);
    match t {
        Toggle::AutoSave => settings.auto_save = on,
        Toggle::AutoPause => settings.auto_pause = on,
        Toggle::PlayWhenUnfocused => settings.play_when_unfocused = on,
        Toggle::ReversedArmorBonuses => settings.reversed_armor_bonuses = on,
        Toggle::PickupText => settings.pickup_text = on,
        Toggle::PlacementPreview => settings.placement_preview = on,
        Toggle::HighlightNewItems => settings.highlight_new_items = on,
        Toggle::TileGrid => settings.tile_grid = on,
        Toggle::GamepadInstructions => settings.gamepad_instructions = on,
        Toggle::BossBarText => settings.boss_bar_text = on,
        Toggle::FlashyEffectsInterface => settings.flashy_effects_interface = on,
        Toggle::Background => settings.background = on,
        Toggle::Blood => settings.blood = on,
        Toggle::ForegroundSunlight => settings.foreground_sunlight = on,
        Toggle::HeatDistortion => settings.use_heat_distortion = on,
        Toggle::StormEffects => settings.use_storm_effects = on,
        Toggle::TilesSway => settings.tiles_sway = on,
        Toggle::ScreenShake => settings.use_screen_shake = on,
        Toggle::FlashyEffectsWorld => settings.flashy_effects_world = on,
        Toggle::AutoReuseAll => settings.auto_reuse_all = on,
        Toggle::OpaqueTooltipBox => settings.opaque_tooltip_box = on,
    }
}

/// A toggle row's label for the current state — the `cond ? on : off` key pairs
/// of the C# (`:608`, `:617`, `:626`, `:635`, `:693-741`, `:977-994`).
pub fn toggle_label(settings: &Settings, t: Toggle) -> String {
    let on = toggle_state(settings, t);
    match t {
        Toggle::AutoSave => crate::lang::menu(if on { 67 } else { 68 }),
        Toggle::AutoPause => crate::lang::menu(if on { 69 } else { 70 }),
        Toggle::PlayWhenUnfocused => crate::lang::text(if on {
            "UI.PlayWhenUnfocusedOn"
        } else {
            "UI.PlayWhenUnfocusedOff"
        }),
        Toggle::ReversedArmorBonuses => crate::lang::menu(if on { 220 } else { 221 }),
        Toggle::PickupText => crate::lang::menu(if on { 71 } else { 72 }),
        Toggle::PlacementPreview => crate::lang::menu(if on { 128 } else { 129 }),
        Toggle::HighlightNewItems => crate::lang::inter(if on { 117 } else { 116 }),
        Toggle::TileGrid => crate::lang::menu(if on { 229 } else { 230 }),
        // `Lang.menu[242]` "Gamepad Instructions On" / `[241]` "… Off".
        Toggle::GamepadInstructions => crate::lang::menu(if on { 242 } else { 241 }),
        // `BigProgressBarSystem.ShowText ? "UI.ShowBossLifeTextOn" :
        // "UI.ShowBossLifeTextOff"` (`:823`).
        Toggle::BossBarText => crate::lang::text(if on {
            "UI.ShowBossLifeTextOn"
        } else {
            "UI.ShowBossLifeTextOff"
        }),
        // `UI.FlashyEffectsInterfaceOn/Off` (`:863`).
        Toggle::FlashyEffectsInterface => crate::lang::text(if on {
            "UI.FlashyEffectsInterfaceOn"
        } else {
            "UI.FlashyEffectsInterfaceOff"
        }),
        Toggle::Background => crate::lang::menu(if on { 100 } else { 101 }),
        Toggle::Blood => crate::lang::menu(if on { 132 } else { 133 }),
        Toggle::ForegroundSunlight => {
            crate::lang::text_args("GameUI.ForegroundSunlightEffects", &[enabled_word(on)])
        }
        Toggle::HeatDistortion => {
            crate::lang::text_args("GameUI.HeatDistortion", &[enabled_word(on)])
        }
        Toggle::StormEffects => crate::lang::text_args("GameUI.StormEffects", &[enabled_word(on)]),
        // `"UI.TilesSwayInWind" + (On ? "On" : "Off")` (`:1037`).
        Toggle::TilesSway => crate::lang::text(if on {
            "UI.TilesSwayInWindOn"
        } else {
            "UI.TilesSwayInWindOff"
        }),
        Toggle::ScreenShake => crate::lang::text_args("GameUI.ScreenShake", &[enabled_word(on)]),
        // `UI.FlashyEffectsWorldOn/Off` (`:1055`).
        Toggle::FlashyEffectsWorld => crate::lang::text(if on {
            "UI.FlashyEffectsWorldOn"
        } else {
            "UI.FlashyEffectsWorldOff"
        }),
        // `Main.SettingsEnabled_AutoReuseAllItems ? "UI.AutoReuseAllOn" :
        // "UI.AutoReuseAllOff"` (`:677`).
        Toggle::AutoReuseAll => crate::lang::text(if on {
            "UI.AutoReuseAllOn"
        } else {
            "UI.AutoReuseAllOff"
        }),
        // `GameUI.HoverTextBoxesOn/Off` (`:832`).
        Toggle::OpaqueTooltipBox => crate::lang::text(if on {
            "GameUI.HoverTextBoxesOn"
        } else {
            "GameUI.HoverTextBoxesOff"
        }),
    }
}

/// A cycle row's current index and its label.
pub fn cycle_label(settings: &Settings, c: Cycle) -> String {
    match c {
        // `Lang.menu[123] + " " + Lang.menu[124 + Main.invasionProgressMode]`
        // (`:702-714`): the C# index is unchecked, so a stored 3 reads
        // `menu[127]` and -1 reads `menu[123]` (no `.min(2)` clamp; a value
        // below the table, which the C# would throw on, falls back to 0).
        Cycle::EventProgress => {
            let idx = 124i32.wrapping_add(settings.event_progress);
            format!(
                "{} {}",
                crate::lang::menu(123),
                crate::lang::menu(if idx < 0 { 0 } else { idx as usize })
            )
        }
        // `Lang.menu[(int)(247 + Main.FrameSkipMode)]` (`:972`).
        Cycle::FrameSkip => crate::lang::menu(247 + settings.frame_skip as usize),
        // `"UI.LightMode_" + Lighting.Mode` (`:981`) — the enum's **name**
        // (`LightMode.cs:3-9`), through the port's internal order
        // (`lighting::params::LightMode::ALL`).
        Cycle::LightMode => crate::lang::text(&format!(
            "UI.LightMode_{}",
            tr_core::lighting::LightMode::ALL[(settings.light_mode as usize).min(3)].label()
        )),
        // `Lang.menu[59 + Main.qaStyle]` (`:990-1000`): the C# index is
        // unchecked (stored 4 reads `menu[63]`, -1 reads `menu[58]`); only a
        // value below the table, which the C# would throw on, falls back to 0.
        Cycle::Quality => {
            let idx = 59i32.wrapping_add(settings.quality);
            crate::lang::menu(if idx < 0 { 0 } else { idx as usize })
        }
        // `GameUI.WaveQuality` with the level's own word (`:1022-1028`):
        // 1 Low, 2 Medium, 3 High, anything else Off.
        Cycle::WaveQuality => crate::lang::text_args(
            "GameUI.WaveQuality",
            &[crate::lang::text(match settings.wave_quality {
                1 => "GameUI.QualityLow",
                2 => "GameUI.QualityMedium",
                3 => "GameUI.QualityHigh",
                _ => "GameUI.QualityOff",
            })],
        ),
        // `Lang.menu[253]` Disabled / `[224]` Left Control / `[223]` Left Shift
        // (`:857-886`): the C# `DisableQuickTrash` / `DisableLeftShiftTrashCan`
        // ternary reads the raw statics.
        Cycle::QuickTrash => {
            let idx = if settings.quick_trash {
                253
            } else if settings.disable_left_shift_trash {
                224
            } else {
                223
            };
            crate::lang::menu(idx)
        }
        // `Lang.menu[215]` To Cursor / `[216]` Disabled (`:1408-1416`).
        Cycle::SmartBlocks => crate::lang::menu(if settings.smart_blocks { 215 } else { 216 }),
        // `Lang.menu[121]` Toggle / `[122]` Hold (`:1390-1398`).
        Cycle::SmartCursorMode => crate::lang::menu(if settings.smart_cursor_toggle {
            121
        } else {
            122
        }),
        // `Lang.menu[214]` Axe to Pickaxe / `[213]` Pickaxe to Axe (`:1399-1440`).
        Cycle::SmartCursorPriority => {
            crate::lang::menu(if settings.smart_axe_first { 214 } else { 213 })
        }
        // `IngameOptions.cs:656-668`'s `PreferenceSettings` switch →
        // `UI.SmartDoorsDisabled` for `_`, `UI.SmartDoorsGamepad` for
        // `EnabledForGamepadOnly` and `UI.SmartDoorsEnabled` for
        // `EnabledForEverything`; `settings.smart_doors` is consumed by
        // `world_sim/door_helper.rs`.
        Cycle::SmartDoors => crate::lang::text(match settings.smart_doors {
            2 => "UI.SmartDoorsEnabled",
            1 => "UI.SmartDoorsGamepad",
            _ => "UI.SmartDoorsDisabled",
        }),
        // `:659-675`: `HoverControl != Hold` picks the Click wording.
        Cycle::HoverControl => crate::lang::text(if settings.hover_control == 0 {
            "UI.HoverControlSettingIsHold"
        } else {
            "UI.HoverControlSettingIsClick"
        }),
        // `UI.SelectMapBorder` with `UI.MinimapFrame_{ActiveSelectionKeyName}`
        // (`:763`); an unknown key normalizes to the first option
        // (`SelectionHolder.cs:67-78`).
        Cycle::MinimapFrame => {
            let key = if crate::menu::MINIMAP_FRAME_KEYS.contains(&settings.minimap_frame.as_str())
            {
                settings.minimap_frame.as_str()
            } else {
                crate::menu::MINIMAP_FRAME_KEYS[0]
            };
            crate::lang::text_args(
                "UI.SelectMapBorder",
                &[crate::lang::text(&format!("UI.MinimapFrame_{key}"))],
            )
        }
        // `UI.SelectHealthStyle` with `UI.HealthManaStyle_{ActiveSetKeyName}`
        // (`:799`); unknown keys normalize to the first set
        // (`PlayerResourceSetsManager.cs:74-83`).
        Cycle::ResourceSets => {
            let key = if crate::menu::RESOURCE_SET_KEYS.contains(&settings.resource_sets.as_str()) {
                settings.resource_sets.as_str()
            } else {
                crate::menu::RESOURCE_SET_KEYS[0]
            };
            crate::lang::text_args(
                "UI.SelectHealthStyle",
                &[crate::lang::text(&format!("UI.HealthManaStyle_{key}"))],
            )
        }
        // `Main.DialoguePortraitPreference` switch (`:808-814`).
        Cycle::PortraitPreference => crate::lang::text(match settings.portrait_preference {
            1 => "UI.PortraitsCloseUp",
            2 => "UI.PortraitsFullBody",
            3 => "UI.PortraitsDisabled",
            _ => "UI.PortraitsDetailed",
        }),
        // `LockOnHelper.UseMode` switch (`:1360-1371`): FocusTarget [232],
        // TargetClosest [233], ThreeDS [234].
        Cycle::LockOnPriority => crate::lang::menu(match settings.lock_on_priority {
            0 => 232,
            1 => 233,
            _ => 234,
        }),
    }
}

/// Advance a cycle row to its next state (the C#'s click arms).
pub fn advance_cycle(settings: &mut Settings, c: Cycle) {
    match c {
        // `Main.invasionProgressMode++; if (>= 3) invasionProgressMode = 0;`
        // (`:719-723`): stored 3 increments to 4 then wraps to 0.
        Cycle::EventProgress => {
            settings.event_progress = settings.event_progress.wrapping_add(1);
            if settings.event_progress >= 3 {
                settings.event_progress = 0;
            }
        }
        Cycle::FrameSkip => settings.frame_skip = (settings.frame_skip + 1) % 3,
        Cycle::LightMode => settings.light_mode = (settings.light_mode + 1) % 4,
        // `Main.qaStyle++; if (qaStyle > 3) qaStyle = 0;` (`:995-999`).
        Cycle::Quality => {
            settings.quality = settings.quality.wrapping_add(1);
            if settings.quality > 3 {
                settings.quality = 0;
            }
        }
        // `Main.WaveQuality = (Main.WaveQuality + 1) % 4` (`:1059`).
        Cycle::WaveQuality => settings.wave_quality = (settings.wave_quality + 1) % 4,
        Cycle::QuickTrash => {
            // Default (F,T) Left Control -> Left Shift -> Disabled -> Left
            // Control (`:857-886`; the `UI/ItemSlot.cs:28-30` defaults are
            // `DisableQuickTrash=false`, `DisableLeftShiftTrashCan=true`).
            if settings.quick_trash {
                settings.quick_trash = false;
                settings.disable_left_shift_trash = true;
            } else if settings.disable_left_shift_trash {
                settings.disable_left_shift_trash = false;
            } else {
                settings.quick_trash = true;
                settings.disable_left_shift_trash = false;
            }
        }
        Cycle::SmartBlocks => settings.smart_blocks = !settings.smart_blocks,
        Cycle::SmartCursorMode => {
            // `Main.SmartCursorMode`'s two states (`:1390-1398`).
            settings.smart_cursor_toggle = !settings.smart_cursor_toggle;
        }
        Cycle::SmartCursorPriority => settings.smart_axe_first = !settings.smart_axe_first,
        // `DoorOpeningHelper.CyclePreferences` (`DoorOpeningHelper.cs:262-276`):
        // Disabled -> EnabledForEverything -> EnabledForGamepadOnly -> Disabled.
        // The C# switch has no default arm, so a value outside the three enum
        // members is left unchanged (`world_sim/door_helper.rs` consumes it).
        Cycle::SmartDoors => {
            settings.smart_doors = match settings.smart_doors {
                0 => 2,
                2 => 1,
                1 => 0,
                other => other,
            }
        }
        // `Player.Settings.CycleHoverControl` (`Player.cs:379-383`) — the row
        // only distinguishes Hold from everything else (`IngameOptions.cs:660`).
        Cycle::HoverControl => {
            settings.hover_control = if settings.hover_control == 0 { 1 } else { 0 }
        }
        // `MinimapFrameManagerInstance.CycleSelection()` (`:756`) — the
        // backwards `SelectionHolder` walk (`SelectionHolder.cs:44-58`).
        Cycle::MinimapFrame => {
            settings.minimap_frame = crate::menu::cycle_previous(
                &crate::menu::MINIMAP_FRAME_KEYS,
                &settings.minimap_frame,
            )
        }
        // `ResourceSetsManager.CycleResourceSet()` (`:804`) — the same walk
        // (`PlayerResourceSetsManager.cs:84-101`).
        Cycle::ResourceSets => {
            settings.resource_sets = crate::menu::cycle_previous(
                &crate::menu::RESOURCE_SET_KEYS,
                &settings.resource_sets,
            )
        }
        // `Main.CycleNPCPortraitMode()` (`:823-834`, `Main.cs:41367-41386`):
        // Detailed -> CloseUp -> FullBodyRetro -> Disabled -> Detailed. The C#
        // switch has no default arm, so any other stored value stays as-is.
        Cycle::PortraitPreference => {
            settings.portrait_preference = match settings.portrait_preference {
                0 => 1,
                1 => 2,
                2 => 3,
                3 => 0,
                other => other,
            }
        }
        // `LockOnHelper.CycleUseModes()` (`:1377`, `LockOnHelper.cs:103-117`):
        // the vanilla quirk — ThreeDS cycles back to TargetClosest, not
        // FocusTarget.
        Cycle::LockOnPriority => {
            settings.lock_on_priority = match settings.lock_on_priority {
                0 => 1,
                1 => 2,
                _ => 1,
            }
        }
    }
}

/// The live readouts the scale rows print next to their stored targets
/// (`IngameOptions.cs:525` `GameUI.GameZoom`, `:567` `GameUI.UIScale`): the
/// provisional UI-scale slider, the applied (screen-clamped) `Main.UIScale` and
/// the live view-matrix zoom. Every `None` means "not sampled this frame" and
/// the label falls back to the stored setting — what the headless tests see.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RowLive {
    /// `Main.temporaryGUIScaleSlider` (`:563-566`), `-1`/unset when `None`.
    pub ui_scale_slider: Option<f32>,
    /// `Main.UIScale` — the *used* value, not `Main.UIScaleWanted` (`:567`).
    pub ui_scale_applied: Option<f32>,
    /// `Main.GameViewMatrix.Zoom.X` (`:525`).
    pub zoom_applied: Option<f32>,
}

impl RowLive {
    /// The readouts [`update`] sampled for this frame.
    pub fn sample(options: &IngameOptions) -> Self {
        Self {
            ui_scale_slider: if options.ui_scale_provisional >= 0.0 {
                Some(options.ui_scale_provisional)
            } else {
                None
            },
            ui_scale_applied: options.ui_scale_applied,
            zoom_applied: options.live_zoom,
        }
    }
}

/// A right row's drawn label, with the bar percentage the C# concatenates
/// (`Lang.menu[99].Value + " " + Math.Round(Main.musicVolume * 100f) + "%"`,
/// `:407`). `Math.Round` is banker's rounding (`round_ties_even`).
///
/// The three scale rows wrap under the long-label cultures —
/// `FontAssets.ItemStack.CreateWrappedText(text, maxWidth, culture)`
/// (`IngameOptions.cs:526-529` zoom, `:568-571` UI scale, `:774-778` map scale)
/// with `maxWidth = 300f` and `200f` for Polish (`:120-136`). Without the wrap
/// the Russian labels ("Масштаб пользовательского интерфейса") run out of the
/// 670 px panel.
pub fn row_label(
    row: &Row,
    settings: &Settings,
    display: DisplayState,
    lookups: &Lookups,
) -> String {
    row_label_live(row, settings, display, lookups, RowLive::default())
}

/// [`row_label`] with the per-frame live readouts the two scale rows print
/// beside the stored targets (`:525`, `:567`); [`draw_options`] and
/// [`right_row_rect`] pass what [`update`] sampled so the box measures the
/// drawn string.
pub fn row_label_live(
    row: &Row,
    settings: &Settings,
    display: DisplayState,
    lookups: &Lookups,
    live: RowLive,
) -> String {
    match row.act {
        RowAct::Toggle(t) => return toggle_label(settings, t),
        RowAct::Cycle(c) => return cycle_label(settings, c),
        RowAct::Bar(bar) => {
            let pct = (bar_value(settings, bar) * 100.0).round_ties_even();
            let text = match bar {
                // `GameUI.GameZoom` takes the **target zoom in percent** and the
                // live matrix zoom (`:525`:
                // `Language.GetTextValue("GameUI.GameZoom",
                // Math.Round(Main.GameZoomTarget * 100f),
                // Math.Round(Main.GameViewMatrix.Zoom.X * 100f))`) while the bar
                // itself is fed `GameZoomTarget - 1f` (`:540`).
                Bar::Zoom => {
                    let zoom_pct = (settings.zoom * 100.0).round_ties_even();
                    let live_pct =
                        (live.zoom_applied.unwrap_or(settings.zoom) * 100.0).round_ties_even();
                    crate::lang::text_args(
                        "GameUI.GameZoom",
                        &[format!("{zoom_pct}"), format!("{live_pct}")],
                    )
                }
                // `GameUI.UIScale` takes the provisional and the applied scale
                // (`Math.Round(temporaryGUIScaleSlider * 100f)`,
                // `Math.Round(Main.UIScale * 100f)`, `:567`); the provisional
                // slider is seeded from `Main.UIScaleWanted` while unset
                // (`:563-566`).
                Bar::UiScale => {
                    let wanted_pct = (live
                        .ui_scale_slider
                        .unwrap_or(settings.ui_scale)
                        * 100.0)
                        .round_ties_even();
                    let applied_pct = (live
                        .ui_scale_applied
                        .unwrap_or(settings.ui_scale)
                        * 100.0)
                        .round_ties_even();
                    crate::lang::text_args(
                        "GameUI.UIScale",
                        &[format!("{wanted_pct}"), format!("{applied_pct}")],
                    )
                }
                // `GameUI.MapScale` with `Math.Round(Main.MapScale * 100f)`
                // (`:761`) — the scale in percent, not the bar fraction.
                Bar::MapScale => {
                    let pct = (settings.map_scale * 100.0).round_ties_even();
                    crate::lang::text_args("GameUI.MapScale", &[format!("{pct}")])
                }
                // `Lang.menu[52].Value + ": " + Main.bgScroll + "%"` (`:937`)
                // — the parallax row's own colon (the volume labels carry
                // theirs in the lang value).
                Bar::Parallax => {
                    format!("{}: {}%", label_text(row.label), settings.parallax_scroll)
                }
                _ => format!("{} {pct}%", label_text(row.label)),
            };
            // `if (flag3) text = CreateWrappedText(text, maxWidth, culture)`
            // (`:526-529`, `:568-571`, `:774-778`).
            if long_label_culture() && matches!(bar, Bar::Zoom | Bar::UiScale | Bar::MapScale) {
                let max_width = if crate::lang::active_culture() == GameCulture::Polish {
                    200.0
                } else {
                    300.0
                };
                return crate::ui::text_wrap::create_wrapped_text(
                    lookups.item_font.as_ref(),
                    &text,
                    max_width,
                    crate::lang::active_culture(),
                );
            }
            return text;
        }
        // The colour bars draw blank labels — the bars carry the meaning
        // (`DrawRightSide(sb, "", ...)`, `:1106` etc.).
        RowAct::ColorBar(_) => return String::new(),
        // The live display rows (`:899-934`).
        RowAct::Display(DisplayRow::Fullscreen) => {
            return crate::lang::menu(if display.fullscreen { 49 } else { 50 });
        }
        RowAct::Display(DisplayRow::Resolution) => {
            return format!(
                "{}: {}x{}",
                crate::lang::menu(51),
                display.width,
                display.height
            );
        }
        RowAct::Display(DisplayRow::Borderless) => {
            return crate::lang::menu(if display.borderless { 245 } else { 246 });
        }
        RowAct::Header => label_text(row.label),
    }
}

/// `:173-180`'s two independent hover-change tests: `(left, right)`.
fn hover_ticks(state: &IngameOptions) -> (bool, bool) {
    (
        state.old_left_hover != state.left_hover && state.left_hover != -1,
        state.old_right_hover != state.right_hover && state.right_hover != -1,
    )
}

/// The per-frame hover/animation pass — the state half of `IngameOptions.Draw`
/// (`:150-210` left, `:371-395` right), split out so `frame()` can run it
/// before the HUD borrows the state. Returns the sound cue the frame should
/// play (`SoundEngine.PlaySound(12)`, `:173-180`).
///
/// The C# reads the *previous* frame's hover for the scale steps and the tick
/// cues, then recomputes the hover from the measured label boxes; the port
/// keeps that order — the hover rects are measured at the current scales, so
/// `lookups`/`settings` ride along.
pub fn tick_hover(
    state: &mut IngameOptions,
    lookups: &Lookups,
    settings: &Settings,
    screen: Vec2,
    mouse: Vec2,
    mouse_down: bool,
) -> Option<Cue> {
    if !state.open {
        return None;
    }
    let display = state.display;
    // `:187`: `noSound = false;` — this frame's Music/Parallax label hover
    // (`:424`/`:943`) and Sound/Ambient drag (`:468`/`:501`) arms re-arm it
    // below for the next frame's press tick (`:181-184`).
    state.no_sound = false;
    // `:173-180`: the tick cues fire off the previous frame's hover change,
    // and the left/right tests are independent — both can fire in one frame.
    // The single return value carries one `Tick`; `update` re-reads the same
    // pair to sound the second (`B5`).
    let (left_tick, right_tick) = hover_ticks(state);
    let cue = (left_tick || right_tick).then_some(Cue::Tick);
    state.old_left_hover = state.left_hover;
    state.old_right_hover = state.right_hover;
    // The left column's scale steps (`:187-210`): hovered **or selected**
    // (`(leftHover == j) | flag6`, `:205`) — the selected category's row stays
    // at the plateau even without the mouse.
    let (lmin, lmax, lspeed) = left_scale_band();
    for i in 0..LEFT_SLOTS {
        let selected =
            matches!(LEFT_ROWS[i].action, LeftAction::Category(c) if c == state.category);
        let target = state.left_hover == i as i32 || selected;
        let s = &mut state.left_scale[i];
        *s += if target { lspeed } else { -lspeed };
        *s = s.clamp(lmin, lmax);
    }
    // `leftHover = -1` then the per-row hit test (`:222-318`); the first row
    // under the mouse wins (`_canConsumeHover`, `:1484-1508`).
    state.left_hover = (0..LEFT_SLOTS)
        .find(|i| {
            contains(
                mouse,
                left_row_rect(screen, lookups, *i, state.left_scale[*i]),
            )
        })
        .map_or(-1, |i| i as i32);

    // The right column's scale steps (`:371-389`).
    let category = state.category;
    let (rmin, rmax, rspeed) = right_scale_band(category);
    for i in 0..20 {
        let locked = state.right_lock == i as i32;
        let target = locked || (state.right_hover == i as i32 && state.right_lock == -1);
        let s = &mut state.right_scale[i];
        *s += if target { rspeed } else { -rspeed };
        *s = s.clamp(rmin, rmax);
    }
    // `if (!Main.mouseLeft) rightLock = -1;` (`:403-406`).
    if !mouse_down {
        state.right_lock = -1;
    }
    // `if (rightLock == -1) notBar = false;` (`:407-410`).
    if state.right_lock == -1 {
        state.not_bar = false;
    }
    // `rightHover = -1` then the per-row hit test (`:402`, `:411-1435`): the
    // label box (first wins — `_canConsumeHover`, `:1520-1528`), then — for a
    // bar row — the bar's own hit rect (`inBar`, `:1573-1598`) and the wide
    // `mouseX > 2/3 panel + 20 && mouseX < barLeft + 3.75` band
    // (`:427-445`), both of which overwrite `rightHover` unconditionally.
    let page = page(category);
    let mut hover = -1i32;
    // C# shares one `_canConsumeHover` across both columns (`:115`):
    // `DrawLeftSide` (`:1484-1508`) runs first and consumes it when the mouse
    // is over a left row, so the right rows cannot latch.
    let mut consumed = state.left_hover != -1;
    let band_left = panel_origin(screen)[0] + PANEL_W * 2.0 / 3.0 + PAD;
    // The same live readouts [`draw_options`] prints, so the measured hover box
    // follows the drawn percentage (`:525`, `:567`).
    let live = RowLive::sample(state);
    for (i, row) in page.iter().enumerate() {
        let scale = state.right_scale[i];
        // `DrawRightSide` latches `_canConsumeHover = false` for **every** row
        // whose measured box holds the mouse, header captions included
        // (`:1517-1528`); their callers ignore the return so `rightHover` stays
        // unset, but later rows' label boxes can no longer latch (`B6`).
        if !consumed
            && contains(
                mouse,
                right_row_rect_live(screen, lookups, settings, display, category, i, scale, live),
            )
        {
            consumed = true;
            // `:424` (Music) / `:943` (Parallax): the bar LABEL arm arms
            // `noSound`, suppressing next frame's press tick.
            if matches!(row.act, RowAct::Bar(Bar::Music | Bar::Parallax)) {
                state.no_sound = true;
            }
            // `Header` rows consume the hover without becoming hoverable
            // (`:403-405`, `:510`, `:605` discard the return); c22495 adds the
            // inert (not-yet-consumed) rows to the same consumed-but-dead set.
            if !matches!(row.act, RowAct::Header) && !row_inert(row) {
                hover = i as i32;
                // A bar row's label hover arms `notBar` while no grab is held
                // (`:420-423`): the label must not drag the bar.
                if matches!(row.act, RowAct::Bar(_) | RowAct::ColorBar(_)) && state.right_lock == -1
                {
                    state.not_bar = true;
                }
            }
        }
        let (right_x, cy) = match row.act {
            RowAct::Bar(_) => (bar_right_x(screen), bar_center_y(screen, category, i)),
            RowAct::ColorBar(_) => (color_bar_right_x(screen), bar_center_y(screen, category, i)),
            _ => continue,
        };
        let (_rect, hit) = sliders::value_bar_rects_at(right_x, cy, BAR_SCALE);
        let in_bar = contains(mouse, hit);
        let locked = state.right_lock == i as i32;
        // `(inBar || rightLock == num12) && !notBar` (`:430-437`).
        if (in_bar || locked) && !state.not_bar {
            hover = i as i32;
            // `:468`/`:501`: dragging Sound/Ambient (`mouseLeft && rightLock
            // == num14`) arms `noSound` for the next frame's press tick.
            if mouse_down && locked && matches!(row.act, RowAct::Bar(Bar::Sound | Bar::Ambient)) {
                state.no_sound = true;
            }
        }
        // The wide band (`:438`): from the 2/3 mark to the bar's left edge
        // (`valuePosition.X` after `-= vector.X`), ±10 px around the centre.
        if mouse.x > band_left
            && mouse.x < right_x - (sliders::BAR_W * BAR_SCALE) as i32 as f32 + 3.75
            && mouse.y > cy - 10.0
            && mouse.y <= cy + 10.0
        {
            if state.right_lock == -1 {
                state.not_bar = true;
            }
            hover = i as i32;
        }
    }
    state.right_hover = hover;
    // `:1436-1439`: the lock follows the hover while no grab is held.
    if state.right_hover != -1 && state.right_lock == -1 {
        state.right_lock = state.right_hover;
    }
    cue
}

/// The per-frame tick the frame loop runs while the window is open: the hover
/// animation ([`tick_hover`]) plus the sticky bar drag (the C#'s
/// `Main.musicVolume = musicVolume` while `mouseLeft && rightLock == slot`,
/// `:422-425`, `:454-458`, `:487-491`). Returns the cue's name for the caller
/// to play.
pub fn update(app: &mut crate::app::App, mouse_down: bool) -> Option<&'static str> {
    if !app.ingame_options.open {
        return None;
    }
    // The colour rows draw from the float `ColorSlidersSet` state
    // (settings.rs; `Main.mouseColorSlider`, `Main.cs:2247`). Re-seed it from
    // the persisted colours once per opening — `LoadSettings`'s pair
    // (`Main.cs:4892-4894`) — so a byte write made while the window was closed
    // cannot leave the bars stale.
    if !app.ingame_options.color_state_synced {
        app.settings.reseed_color_sliders();
        app.ingame_options.color_state_synced = true;
    }
    // The keybinds panel is a full-screen fancy UI (`IngameFancyUI.cs:56-60`):
    // it owns the frame while up. Its `UIList` scrolls with the mouse wheel —
    // `app/loop.rs`'s wheel chain hands the notch here while `controls_open`
    // (`UIList.ScrollWheel`, `UIList.cs:107-114`) — plus the scrollbar click
    // (`:231-247`).
    if app.ingame_options.controls_open {
        // `IngameOptions.Close`'s click pass runs under `SetZoom_UI`, so the
        // per-frame hover/drag pass must measure in the LOGICAL (`UIScale`)
        // space the panel is drawn/clicked in, not the physical screen (B1).
        let (sw, sh) = app.hud_screen_size();
        let screen = Vec2::new(sw, sh);
        let l = crate::ui::manage_controls::layout(screen, &app.ingame_options.controls);
        // `UIKeybindingSliderItem.cs:48-51` + `UIScrollbar.LeftMouseUp`
        // (`:145-149`): the locks drop on release, every frame, not only on a
        // pointer move.
        if !mouse_down {
            app.ingame_options.controls.release_drag();
        }
        // `UIKeybindingSliderItem.cs:94-105` + `UIScrollbar.cs:109-112`: while
        // the left button is held the locked slider bar / scrollbar re-derives
        // its value EVERY frame (`DrawSelf`), not only on `CursorMoved`; a held
        // pointer dragged into a bar latches `rightLock` there (`:102-105`).
        if mouse_down {
            app.ingame_options.controls.drag(screen, app.hud_pointer(), true);
        }
        // `UIKeybindingSliderItem.cs:106-109`: a hovered slider row runs its
        // `_SlideGamepadAction` every frame while the profile allows editing
        // (the port's `step_deadzone_slider`/`step_radial_hold`/
        // `step_inventory_move`). No gamepad axis source exists yet, so the
        // left-stick X is `0.0` (no deflection → the step writes nothing).
        let pointer = app.hud_pointer();
        app.ingame_options
            .controls
            .slide_gamepad_hovered(screen, pointer, 0.0);
        // `FadedMouseOver` (`UIManageControls.cs:936-941`): the Back plate's
        // hover-enter tick.
        let back_hover = crate::ui::in_rect(app.hud_pointer(), l.back);
        let back_tick = app.ingame_options.controls.back_hover_tick(back_hover);
        // `UIScrollbar.cs:118` — the handle hover's false→true edge plays
        // sound 12; `draw_screen` latched it last frame.
        if app.ingame_options.controls.take_scroll_hover_cue() {
            app.audio.play_menu("Menu_Tick");
        }
        return back_tick.then_some("Menu_Tick");
    }
    // `Main.PendingResolutionWidth = Main.graphics.PreferredBackBufferWidth`
    // (`Main.cs:50234-50236` / `:66399-66400`): the display rows read the live
    // window each frame.
    sync_display(app);
    // The per-frame hover/drag pass shares the draw/click space:
    // `PlayerInput.SetZoom_UI` divides the screen and pointer by `UIScale`
    // (`Main.cs:46165` → `PlayerInput.cs:2502-2555`), so the physical values
    // misaligned every hover box and bar drag (B1).
    let (sw, sh) = app.hud_screen_size();
    let screen = Vec2::new(sw, sh);
    let mouse = app.hud_pointer();
    let category = app.ingame_options.category;
    // `(inBar || rightLock == i) && !notBar` gates the write (`:430-437`);
    // with the lock held the `inBar` half is redundant, so the port's
    // condition is `mouseLeft && rightLock == i && !notBar`. `rightLock` was
    // latched from the hover frame's `rightHover` while the button was up
    // (`:1436-1439`, carried in `right_lock_prev` because [`tick_hover`]
    // overwrites `right_lock` later this frame), so a pointer already over
    // the track writes on the press frame, exactly like vanilla; a cold press
    // with no prior hover has no lock and writes nothing.
    if mouse_down && !app.ingame_options.not_bar {
        let locked = app.ingame_options.right_lock_prev;
        if locked >= 0 && (locked as usize) < page(category).len() {
            let i = locked as usize;
            let cy = bar_center_y(screen, category, i);
            match page(category)[i].act {
                RowAct::Bar(bar) => {
                    let (rect, _hit) =
                        sliders::value_bar_rects_at(bar_right_x(screen), cy, BAR_SCALE);
                    let v = sliders::value_bar_value_at(rect, mouse.x, BAR_SCALE);
                    if bar == Bar::UiScale {
                        // `:586-592`: the held drag writes only the provisional
                        // slider and arms the deferred apply below — `Main.UIScale`
                        // keeps its old value while the button is down.
                        app.ingame_options.ui_scale_provisional = ui_scale_slider(v);
                        app.ingame_options.ui_scale_update = true;
                    } else {
                        set_bar_value(&mut app.settings, bar, v);
                        // The C# volume/parallax writes (`:435`, `:467`, `:500`,
                        // `:928`) have no render side effect; `apply_settings`
                        // clears `world_key`, which forces a full world redraw
                        // (`draw.rs:2380-2389`). Only the view-scale arms need
                        // it — zoom rides `App::zoom` there.
                        if !matches!(
                            bar,
                            Bar::Music | Bar::Sound | Bar::Ambient | Bar::Parallax
                        ) {
                            app.apply_settings();
                        }
                    }
                }
                RowAct::ColorBar(bar) => {
                    let (rect, _hit) =
                        sliders::value_bar_rects_at(color_bar_right_x(screen), cy, BAR_SCALE);
                    let v = sliders::value_bar_value_at(rect, mouse.x, BAR_SCALE);
                    set_color_bar_value(&mut app.settings, bar, v);
                }
                _ => {}
            }
        }
    }
    // `IngameOptions.cs:1215-1220`: the cursor colour's luminance floor and
    // `SetHSL` + `GetColor` commit run every frame the Controls page is up,
    // independent of the drag above (a dark loaded colour or a Hue/Sat edit
    // also lands on L >= 0.15).
    if category == 3 {
        enforce_cursor_luminance_floor(&mut app.settings);
    }
    // `:173-180` sounds the left and right hover ticks independently;
    // `tick_hover` returns at most one, so re-read the pair and play the
    // second here when both changed in the same frame (`B5`).
    let (left_tick, right_tick) = hover_ticks(&app.ingame_options);
    let cue = tick_hover(
        &mut app.ingame_options,
        &app.lookups,
        &app.settings,
        screen,
        mouse,
        mouse_down,
    );
    if left_tick && right_tick {
        app.audio.play_menu("Menu_Tick");
    }
    // The end-of-draw latch `:1436-1439`: the value next frame's write reads.
    app.ingame_options.right_lock_prev = app.ingame_options.right_lock;
    // `:594-598`: `if (!flag7 && Main.temporaryGUIScaleSliderUpdate &&
    // Main.temporaryGUIScaleSlider != -1f) Main.UIScale = ...` — `flag7` is the
    // drag-active flag, so the provisional slider only lands on the frame the
    // button is no longer held.
    if !mouse_down
        && app.ingame_options.ui_scale_update
        && app.ingame_options.ui_scale_provisional >= 0.0
    {
        app.settings.ui_scale = app.ingame_options.ui_scale_provisional;
        app.ingame_options.ui_scale_update = false;
        app.apply_settings();
    }
    // The live values the scale rows print (`:525`, `:567`): `Main.UIScale` is
    // the *applied* (screen-clamped) scale, sampled from the real screen like
    // `PlayerInput.RealScreenWidth/Height`.
    // A08-0125 — `IngameOptions.cs:525` prints
    // `Math.Round(Main.GameViewMatrix.Zoom.X * 100f)`: `SpriteViewMatrix.Zoom`
    // returns the UNSNAPPED `_zoom` (`SpriteViewMatrix.cs:34-38`), set to
    // `ForcedMinimumZoom * Clamp(GameZoomTarget, 1f, 2f)` (`Main.cs:63704`).
    // The 1/128 snap (`SpriteViewMatrix.cs:149`) applies only to `ZoomMatrix`
    // (`App::render_zoom`), so the readout must not use `render_zoom`.
    let (pw, ph) = app.screen_size();
    app.ingame_options.ui_scale_applied = Some(app.settings.applied_ui_scale(pw, ph));
    let live_zoom = crate::app::App::forced_minimum_zoom((pw, ph)) * app.zoom;
    app.ingame_options.live_zoom = Some(live_zoom);
    cue.map(|c| match c {
        Cue::Tick => "Menu_Tick",
        Cue::Open => "Menu_Open",
    })
}

/// The click pass (`:128`'s `flag4`): a left row selects a category or runs an
/// The click pass (`:128`'s `flag4`): a left row selects a category or runs an
/// action, a right bar grabs, a toggle flips and a cycle advances. Returns
/// `true` when the click was consumed. A right-row `rightLock` is already
/// latched from the hover frame's `rightHover` (`:1436-1439`) when the track
/// was hovered, so [`update`] writes the grabbed bar on the press frame; a
/// cold press on the track only latches the grab for the next frame.
pub fn click(app: &mut crate::app::App, screen: Vec2, mouse: Vec2) -> bool {
    if !app.ingame_options.open {
        return false;
    }
    // `UIManageControls` is the live screen while the Keybinds row's panel is up
    // (`IngameFancyUI.cs:56-60`): it owns every click, and its Back
    // (`GoBackClick`, `:937-941`) runs `IngameFancyUI.Close()`.
    if app.ingame_options.controls_open {
        let back = crate::ui::manage_controls::click_screen(
            &mut app.ingame_options.controls,
            screen,
            mouse,
        ) == Some(crate::ui::manage_controls::ControlsAction::Back);
        // `CopyGameplaySettingsFrom`/`CopyMapSettingsFrom` reset rows
        // (`UIManageControls.cs:505-534`, sp9/sp11) edit the C# live profile
        // directly; push those rows into `settings.keybinds`/`map_binds`.
        app.sync_controls_binds();
        // `SnapButtonClick`/`RadialButtonClick`'s sound 12
        // (`UIManageControls.cs:755`/`:791`).
        if app.ingame_options.controls.take_click_cue() {
            app.audio.play_menu("Menu_Tick");
        }
        // The sp20 dash toggle / sp18 glyph button edit the C# statics
        // `Player.Settings.DashControl` (`Player.cs:366`) and
        // `GlyphTagHandler.GlyphStyle` (`Main.cs:4621`); mirror the screen's
        // copies back so `config.json` persists them and the per-tick
        // `DoCommonDashHandle` mask (`Player.cs:21722`) sees the toggle.
        app.settings.dash_control = app.ingame_options.controls.dash_control as i32;
        app.settings.glyph_style = app.ingame_options.controls.glyph_style;
        if back {
            app.ingame_options.close();
            // `IngameOptions.Close`'s `Main.SaveSettings()` (`:109`) — the
            // quiet close still persists the config.
            let _ = app.settings.save();
            // `IngameFancyUI`'s close cue (the legacy menu's Back `:50552`).
            app.audio.play_menu("Menu_Close");
        }
        return true;
    }
    // c22580 — `:181-184`: `flag4 && rightHover != -1 && !noSound` plays the
    // press tick (sound 12) from the PREVIOUS frame's `rightHover`/`noSound`
    // (the press frame is `flag4`), before the current frame's hover pass
    // resets `rightHover` (`:402`). A cold press with no prior hover frame
    // stays silent.
    if app.ingame_options.right_hover != -1 && !app.ingame_options.no_sound {
        app.audio.play_menu("Menu_Tick");
    }
    // The display rows measure/read the live window (`Main.cs:50234-50236`).
    sync_display(app);
    // The left column.
    let row_hit = (0..LEFT_SLOTS).find(|i| {
        contains(
            mouse,
            left_row_rect(screen, &app.lookups, *i, app.ingame_options.left_scale[*i]),
        )
    });
    if let Some(i) = row_hit {
        let action = LEFT_ROWS[i].action;
        match action {
            LeftAction::Category(c) => {
                if app.ingame_options.category != c {
                    // `:308-314`: a category change resets every right scale.
                    app.ingame_options.right_scale = [0.0; 20];
                }
                app.ingame_options.category = c;
                // `SoundEngine.PlaySound(10)` (`:220`).
                app.audio.play_menu("Menu_Open");
            }
            other => {
                match other {
                    LeftAction::Close => {
                        app.ingame_options.close();
                        // `Close()`'s `Main.SaveSettings()` (`:109`).
                        let _ = app.settings.save();
                        // `Close()`'s `SoundEngine.PlaySound(11)` (`:96`).
                        app.audio.play_menu("Menu_Close");
                    }
                    LeftAction::Achievements => {
                        app.ingame_options.close();
                        // `Close()`'s `Main.SaveSettings()` (`:109`) runs before
                        // `OpenAchievements` (`:293-295`).
                        let _ = app.settings.save();
                        app.audio.play_menu("Menu_Close");
                        // A08-0126 — `IngameFancyUI.OpenAchievements` ->
                        // `OpenUIState` (`IngameFancyUI.cs:69-76`):
                        // `IngameUIWindows.CloseAll(quiet: true)` closes the
                        // chest/shop/creative/crafting/inventory behind the
                        // achievements overlay (`IngameUIWindows.cs:50-69`).
                        app.close_all_ingame_windows();
                        // `UIAchievementsMenu.OnActivate` → `InitializePage`
                        // (`UIAchievementsMenu.cs:28-103`) rebuilds EVERY
                        // per-activation latch; the Back colour/hover pair
                        // must not survive from a previous open (F7/F4).
                        app.achievements_open = true;
                        // `OnActivate` -> `InitializePage` + `UpdateOrder`
                        // (`UIAchievementsMenu.cs:179,190`): snapshot the
                        // retained row order at the open.
                        app.achievements_order =
                            crate::ui::achievements::sorted_row_snapshot(&app.achievements);
                        app.achievements_categories = [true; 4];
                        app.achievements_scroll = 0.0;
                        app.achievements_scroll_drag = None;
                        app.achievements_back_sounded = false;
                        app.achievements_back_faded = false;
                        app.achievements_handle_hover = false;
                    }
                    // `:265-273`: `Close()` + `IngameFancyUI.OpenKeybinds()`
                    // (`IngameFancyUI.cs:56-60` → `ManageControlsMenu`, the
                    // `UIManageControls` panel of `ui/manage_controls.rs`).
                    // The port hosts that screen in this window (no retained
                    // `UIState` stack): `on_activate(false)` is the in-game
                    // container (`UIManageControls.cs:694-705`).
                    LeftAction::Keybinds => {
                        app.audio.play_menu("Menu_Close");
                        // C# `Close()` (`:99-110`) runs `Main.SaveSettings()`
                        // (`Main.cs:4475` → the `config.json` write plus
                        // `PlayerInput.Save` of the input profiles) before
                        // `OpenKeybinds()`. The window itself stays `open` to
                        // host the panel (documented deviation), so replay
                        // Close()'s persistence half here.
                        let _ = app.settings.save();
                        if let Some(path) = crate::input_profiles::path() {
                            if let Err(e) = app.ingame_options.controls.registry.save_to(&path) {
                                log::warn!("input profiles save failed: {e}");
                            }
                        }
                        app.ingame_options.controls.on_activate(false);
                        app.ingame_options.controls.scroll = 0.0;
                        // `UIManageControls` draws the C# statics
                        // `Player.Settings.DashControl` (`Player.cs:366`,
                        // persisted as `"DashControlMode"`, `Main.cs:4461`) and
                        // `GlyphTagHandler.GlyphStyle` (`Main.cs:4621`); seed
                        // the screen's copies from the persisted `config.json`
                        // values so a saved preference survives the reopen.
                        app.ingame_options.controls.dash_control =
                            if app.settings.dash_control == 0 {
                                crate::input_profiles::DashPreference::AllowDoubleTap
                            } else {
                                crate::input_profiles::DashPreference::OnlyThroughHotkeys
                            };
                        app.ingame_options.controls.glyph_style = app.settings.glyph_style;
                        app.ingame_options.controls_open = true;
                    }
                    // `IngameOptions.cs:296-305`: Close() + menuMode 10 +
                    // gameMenu = true + `WorldGen.SaveAndQuit()` — the save
                    // and the return to the main menu (`WorldGen.cs:6664-6719`).
                    LeftAction::SaveAndExit => {
                        // `IngameOptions.Close()` (`:89-100`) plays sound 11
                        // before `WorldGen.SaveAndQuit()` (`:296-305`).
                        app.audio.play_menu("Menu_Close");
                        app.ingame_options.close();
                        // `Close()`'s `Main.SaveSettings()` (`:109`) precedes
                        // `WorldGen.SaveAndQuit()`.
                        let _ = app.settings.save();
                        app.save_and_quit();
                    }
                    LeftAction::Category(_) => unreachable!(),
                }
            }
        }
        return true;
    }
    // The right column.
    let category = app.ingame_options.category;
    let display = app.ingame_options.display;
    let page = page(category);
    for (i, row) in page.iter().enumerate() {
        let scale = app.ingame_options.right_scale[i];
        match row.act {
            RowAct::Bar(_) | RowAct::ColorBar(_) => {
                let right_x = if matches!(row.act, RowAct::Bar(_)) {
                    bar_right_x(screen)
                } else {
                    color_bar_right_x(screen)
                };
                let cy = bar_center_y(screen, category, i);
                // `IngameOptions.cs:1510-1530` (label) and `:430-445` (the
                // wide band from the 2/3 mark to the track, ±10 px): both set
                // `rightHover`, so a press plays 12 and latches `rightLock`.
                // `notBar` (`:420-423` / `:438-445`) keeps the label/band from
                // dragging the value.
                let band_left = panel_origin(screen)[0] + PANEL_W * 2.0 / 3.0 + PAD;
                let live = RowLive::sample(&app.ingame_options);
                let label_hit = contains(
                    mouse,
                    right_row_rect_live(
                        screen,
                        &app.lookups,
                        &app.settings,
                        display,
                        category,
                        i,
                        scale,
                        live,
                    ),
                );
                let band_hit = mouse.x > band_left
                    && mouse.x < right_x - (sliders::BAR_W * BAR_SCALE) as i32 as f32 + 3.75
                    && mouse.y > cy - 10.0
                    && mouse.y <= cy + 10.0;
                if label_hit || band_hit {
                    // c22580: the press tick is played once at the top of
                    // `click` from the previous frame's `rightHover`/`noSound`
                    // (`:181-184`), not from the current-frame hit.
                    app.ingame_options.right_lock = i as i32;
                    app.ingame_options.not_bar = true;
                    return true;
                }
                let (_rect, hit) = sliders::value_bar_rects_at(
                    right_x,
                    cy,
                    BAR_SCALE,
                );
                if contains(mouse, hit) {
                    // `:181-184`'s press tick ran at the top of `click`; the
                    // press on the TRACK only latches the grab here.
                    // A08-0333 — `:407-410`: `notBar` is cleared only while
                    // `rightLock == -1`; a lock latched from the previous hover
                    // (a label/band hover armed `notBar`) keeps it set, so this
                    // press does not write the bar until the button is released.
                    if app.ingame_options.right_lock == -1 {
                        app.ingame_options.not_bar = false;
                        app.ingame_options.right_lock = i as i32;
                    }
                    // `:430-437` runs inside Draw against the latched
                    // `rightLock` (`:403-406` clears it only while the button
                    // is up; the hover frame latched it at `:1436-1439`): a
                    // hovered track writes on this press frame, a cold press
                    // only latches the grab and [`update`] writes on the next.
                    return true;
                }
            }
            RowAct::Toggle(t) => {
                if contains(
                    mouse,
                    right_row_rect(
                        screen,
                        &app.lookups,
                        &app.settings,
                        display,
                        category,
                        i,
                        scale,
                    ),
                ) {
                    flip_toggle(&mut app.settings, t);
                    app.apply_settings();
                    // The press tick (`:181-184`) ran at the top of `click`.
                    return true;
                }
            }
            RowAct::Cycle(c) => {
                // c22495: the Smart Doors row has no runtime consumer yet and
                // must not pretend to toggle; a press is swallowed silently.
                if row_inert(row) {
                    if contains(
                        mouse,
                        right_row_rect(
                            screen,
                            &app.lookups,
                            &app.settings,
                            display,
                            category,
                            i,
                            scale,
                        ),
                    ) {
                        return true;
                    }
                    continue;
                }
                if contains(
                    mouse,
                    right_row_rect(
                        screen,
                        &app.lookups,
                        &app.settings,
                        display,
                        category,
                        i,
                        scale,
                    ),
                ) {
                    advance_cycle(&mut app.settings, c);
                    app.apply_settings();
                    return true;
                }
            }
            RowAct::Display(d) => {
                if contains(
                    mouse,
                    right_row_rect(
                        screen,
                        &app.lookups,
                        &app.settings,
                        display,
                        category,
                        i,
                        scale,
                    ),
                ) {
                    // The press tick (`:181-184`) ran at the top of `click`
                    // for any hovered row, the display rows included.
                    match d {
                        DisplayRow::Fullscreen => toggle_fullscreen(app),
                        DisplayRow::Resolution => cycle_resolution(app),
                        DisplayRow::Borderless => toggle_borderless(app),
                    }
                    return true;
                }
            }
            RowAct::Header => {
                // `_canConsumeHover` (`:1520-1528`): a header caption is a
                // `DrawRightSide` call whose hit clears the shared latch, so
                // every later row returns false (no hover, no toggle, no
                // tick). A click inside the header's measured label box is
                // swallowed here instead of falling through to an overlapping
                // next row.
                if contains(
                    mouse,
                    right_row_rect_live(
                        screen,
                        &app.lookups,
                        &app.settings,
                        display,
                        category,
                        i,
                        scale,
                        RowLive::sample(&app.ingame_options),
                    ),
                ) {
                    return true;
                }
            }
        }
    }
    // Anywhere else on the padded panel is swallowed — this is the vanilla's
    // `mouseInterface` zone (`IngameOptions._GUIHover`, `:128-129`/`:135-138`).
    // Off the panel the window does **not** close on a bare click:
    // `IngameOptions.Close` has no click-outside caller (only the six rows
    // `:259-301`, the Settings button `Main.cs:46750-46765` and
    // `Player.cs:4994`/`:17284`), so the press is left un-consumed for the
    // world/UI router (K3-2).
    if contains(mouse, panel_rect(screen)) {
        return true;
    }
    // `IngameOptions.Draw` closes with `Main.DrawInterface_29_SettingsButton()`
    // (`IngameOptions.cs:1458`): while `ingameOptionsWindow` is set its
    // `clickAction` is `IngameOptions.Close` (`Main.cs:46759-46762`). The hit
    // test runs only outside the `_GUIHover` panel (`!LocalPlayer.mouseInterface`,
    // `Main.cs:46821` — the panel press was swallowed just above), and the
    // press arm resets `mouseOver = false; scale = 0.8f` before the action
    // (`:46831-46846`).
    // `Main.cs:46823-46836`: the hit box only fires while
    // `!PlayerInput.IgnoreMouseInterface` (A08-0127).
    if !app.ignore_mouse_interface() && app.ingame_options.button_layout.hit(mouse) {
        app.ingame_options.button_scale = BUTTON_SCALE_MIN;
        app.ingame_options.button_mouse_over = false;
        app.ingame_options.close();
        // `IngameOptions.Close`'s `Main.SaveSettings()` (`IngameOptions.cs:109`).
        let _ = app.settings.save();
        // `SoundEngine.PlaySound(11)` (`IngameOptions.cs:106`).
        app.audio.play_menu("Menu_Close");
        return true;
    }
    false
}

// ---------------------------------------------------------------------------
// The Settings button — `Main.DrawSettingButton` (`Main.cs:46767-46847`)
// ---------------------------------------------------------------------------
//
// The button is **not** a framed box: it is a bare word in the death font with
// a 4-way black outline (`:46790-46811`), its scale animating `0.8 -> 0.96`
// while hovered (`:46773-46783`), positioned by `RefreshSettingsButtonStatus`
// (`:46717-46748`) — bottom-right, pushed left/up when it would collide with the
// accessory column. The port used to draw a 30x30 `Inventory_Back` box at a
// hard-coded `(850, 580)`, which is what made its placement wrong at every
// resolution but 1600x900.

/// `Main.exitScale`'s resting guard (`Main.cs:46780`): `(double)scale > 0.8`,
/// so the f32 accumulation settles one step below it at ~0.78 (`0.8f` as a
/// double is `> 0.8`).
pub const BUTTON_SCALE_MIN: f32 = 0.8;
/// `DrawSettingButton`'s `(double)scale < 0.96` guard (`Main.cs:46775`); the
/// f32 accumulation overshoots one step past it to ~0.98.
pub const BUTTON_SCALE_MAX: f32 = 0.96;
/// The per-frame step between them (`Main.cs:46777`, `:46782`).
pub const BUTTON_SCALE_STEP: f32 = 0.02;

/// `Main.DrawSettingButton`'s `ref float scale` step (`Main.cs:46773-46783`):
/// up while hovered, down while not, comparing the f32 value against the
/// double literals `(double)scale < 0.96` / `> 0.8` with NO clamp, so the f32
/// accumulation reaches ~0.98 on hover and settles at ~0.78 at rest.
pub fn advance_button_scale(scale: &mut f32, over: bool) {
    if over {
        if (*scale as f64) < 0.96 {
            *scale += BUTTON_SCALE_STEP;
        }
    } else if (*scale as f64) > 0.8 {
        *scale -= BUTTON_SCALE_STEP;
    }
}

/// `Main.RefreshSettingsButtonStatus` (`Main.cs:46717-46748`): the label's centre
/// and whether the button had to be pushed beside the accessory column.
///
/// `extra_accessory` is `Player.GetAmountOfExtraAccessorySlotsToShow()` (LIVE
/// since W4-g87 — `ui::inventory::ExtraAccessoryShow::count`, 1 with the Demon
/// Heart used in expert) and `push_equipment_up` is
/// `PlayerInput.SettingsForUI.PushEquipmentAreaUp` (not modelled), both kept as
/// parameters so the branches stay faithful.
pub fn settings_button_pos(
    screen: Vec2,
    m_h: f32,
    dead: bool,
    options_open: bool,
    extra_accessory: i32,
    push_equipment_up: bool,
) -> ([f32; 2], bool) {
    let mut pos_x = screen.x - 110.0; // `:46721`
    let mut pos_y = screen.y - 20.0; // `:46722`
    if dead {
        pos_x += 40.0; // `:46724-46727`
        return ([pos_x, pos_y], false);
    }
    if push_equipment_up {
        pos_y -= 30.0; // `:46729`
    }
    if options_open {
        // `:46730`'s `if (!Main.ingameOptionsWindow)`: the column-avoidance
        // branch runs only while the window is closed.
        return ([pos_x, pos_y], false);
    }
    // `:46732-46738`: the accessory column's bottom row, in ints like the C#.
    let mut num = 174 + m_h as i32;
    if screen.y < 950.0 && extra_accessory == 2 {
        num -= (47.600_002f32 * (extra_accessory - 1) as f32) as i32;
    }
    let num2 = num + (47.600_002f32 * (8 + extra_accessory) as f32) as i32;
    if pos_y - 28.0 <= num2 as f32 {
        // `:46739-46745`: the button would sit on the last accessory row, so it
        // moves left of the column and up onto it.
        pos_x -= 140.0;
        pos_y = (num2 - 47 + 30) as f32;
        return ([pos_x, pos_y], true);
    }
    ([pos_x, pos_y], false)
}

/// Everything the button's draw and hit test need. The three sizes are the
/// *unscaled* `MeasureString` results the C# keeps in `vector3` (the death-font
/// label) and `vector` (the mouse-font "Settings" matcher, `:46769-46772`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ButtonLayout {
    /// The label's centre (`posX`, `posY`).
    pub pos: [f32; 2],
    /// `DeathText.MeasureString(Lang.inter[62])` — width.
    pub w: f32,
    /// ... and height.
    pub h: f32,
    /// `vector.X / vector2.X` (`:46772`): the `MouseText` width of
    /// "Settings" over the `MouseText` width of the localized label — the
    /// multiplier in `(scale - 0.2) * num` (`:46810`).
    pub word_scale: f32,
    /// `Main._settingsButtonIsPushedToSide` (`:46745`).
    pub pushed_to_side: bool,
}

impl ButtonLayout {
    /// `posX > x - w/2 < posX + w/2`, `posY - h/2 < y < posY + h/2 - 10`
    /// (`:46821`) — note the `- 10` on the bottom edge and the strict compares.
    pub fn hit(&self, mouse: Vec2) -> bool {
        mouse.x > self.pos[0] - self.w * 0.5
            && mouse.x < self.pos[0] + self.w * 0.5
            && mouse.y > self.pos[1] - self.h * 0.5
            && mouse.y < self.pos[1] + self.h * 0.5 - 10.0
    }
}

/// [`settings_button_pos`] plus the measurements of [`crate::lang::inter`]`(62)`.
pub fn button_layout(
    screen: Vec2,
    m_h: f32,
    dead: bool,
    options_open: bool,
    extra_accessory: i32,
    push_equipment_up: bool,
    measure: (f32, f32, f32),
) -> ButtonLayout {
    let (pos, pushed_to_side) = settings_button_pos(
        screen,
        m_h,
        dead,
        options_open,
        extra_accessory,
        push_equipment_up,
    );
    let (w, h, word_scale) = measure;
    let word_scale = if word_scale > 0.0 { word_scale } else { 1.0 };
    ButtonLayout {
        pos,
        w,
        h,
        word_scale,
        pushed_to_side,
    }
}

/// `vector3`/`vector`/`vector2` (`:46769-46772`) from the loaded fonts. The
/// bitmap fallbacks keep the button usable in the PNG-only runs; the estimate is
/// `Mouse_Text`'s 7 px advance at scale 1 (`text::font_width`'s average).
///
/// Returns `(death_w, death_h, num)` where `num` is the C# `vector.X /
/// vector2.X` (`:46772`) — **both** measured in `MouseText`, the
/// text-size matcher "Settings" over the localized label. The death-font
/// width is only the hit rect (`vector3`, `:46821`), never `num`.
pub fn measure_button(lookups: &Lookups) -> (f32, f32, f32) {
    let label = crate::lang::inter(62);
    let w = text::death_font_width(lookups, &label).unwrap_or(7.0 * label.chars().count() as f32);
    let h = lookups.death_font.as_ref().map_or(17.0, |f| f.line_spacing);
    // `:46769-46770` — `FontAssets.MouseText.MeasureString("Settings")` and
    // `…MeasureString(Lang.inter[62])`.
    let matcher = text::ui_font_width(lookups, "Settings", 1.0).unwrap_or(7.0 * 8.0);
    let label_mouse = text::ui_font_width(lookups, &label, 1.0)
        .unwrap_or(7.0 * label.chars().count() as f32);
    let num = if label_mouse > 0.0 { matcher / label_mouse } else { 1.0 };
    (w, h, num)
}

/// The per-frame half of `Main.DrawInterface_29_SettingsButton`
/// (`Main.cs:46750-46765`) and of `DrawSettingButton`'s `ref` state
/// (`:46767-46783`, `:46821-46836`): recompute the position, step `exitScale`
/// from the *previous* frame's hover and latch this frame's for the next, and
/// remember the geometry so the draw and the click agree.
///
/// The C# does all of this inside the draw; the port splits it out because the
/// click pass runs before the HUD is built (`App::frame`), and because the
/// inventory's accessory column count reads `_settingsButtonIsPushedToSide`.
/// `LocalPlayer.mouseInterface` claim for the hit test (`Main.cs:46821`): when
/// set the button is not hovered and `mouseOver` clears (`:46839-46842`).
pub fn refresh_button(
    state: &mut IngameOptions,
    lookups: &Lookups,
    screen: Vec2,
    m_h: f32,
    dead: bool,
    mouse: Vec2,
    extra_accessory: i32,
    push_equipment_up: bool,
    mouse_claimed: bool,
    ignore_mouse_interface: bool,
) -> ButtonLayout {
    let layout = button_layout(
        screen,
        m_h,
        dead,
        state.open,
        extra_accessory,
        push_equipment_up,
        measure_button(lookups),
    );
    state.button_layout = layout;
    state.button_pushed_to_side = layout.pushed_to_side;
    // `:46773-46783`: the scale steps from last frame's `mouseExit`, so the
    // value the draw reads is the one this frame's hover just produced.
    advance_button_scale(&mut state.button_scale, state.button_mouse_over);
    // `Main.cs:46821` `&& !LocalPlayer.mouseInterface`; the else arm (`:46839-46842`)
    // clears the latch when the pointer is claimed by another interface element.
    // A08-0127 — `Main.cs:46823-46837`: inside the hit box and unclaimed, the
    // `!PlayerInput.IgnoreMouseInterface` arm sets `mouseOver = true`; while
    // `IgnoreMouseInterface` is set (using/reusing an item) `mouseOver` is
    // left unchanged, not cleared.
    if !mouse_claimed && layout.hit(mouse) {
        if !ignore_mouse_interface {
            state.button_mouse_over = true;
        }
    } else {
        state.button_mouse_over = false;
    }
    layout
}

/// `Main.DrawSettingButton`'s text (`:46785-46811`): the death-font label drawn
/// five times — four black passes at `(+-2, +-2)` and the white pass on top —
/// at `(scale - 0.2) * num`, centred on `pos` (the XNA origin is
/// `MeasureString(label) / 2` in *texture* units, so the top-left moves by half
/// the **scaled** size).
pub fn draw_settings_button(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    layout: &ButtonLayout,
    scale: f32,
) {
    let label = crate::lang::inter(62);
    let s = (scale - 0.2) * layout.word_scale;
    let x = layout.pos[0] - layout.w * 0.5 * s;
    let y = layout.pos[1] - layout.h * 0.5 * s;
    text::draw_border_string(
        r,
        lookups,
        text::BorderFont::Death,
        x,
        y,
        s,
        &[[-2.0, 0.0], [2.0, 0.0], [0.0, -2.0], [0.0, 2.0]],
        [1.0; 4],
        &label,
    );
}

/// `IngameOptions.Draw` (`:103-1441`): the panel, the title, the two column
/// backdrops and the rows of the selected page.
pub fn draw_options(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    settings: &Settings,
    options: &IngameOptions,
    screen: Vec2,
    mouse: Vec2,
) {
    if !options.open {
        return;
    }
    // `Close()` + `IngameFancyUI.OpenKeybinds()` (`IngameOptions.cs:265-273` →
    // `IngameFancyUI.cs:56-60`): the port hosts the `UIManageControls` panel in
    // the options window (no retained `UIState` stack). The C# opens it as a
    // full-screen fancy UI, so it replaces the options panel here too.
    if options.controls_open {
        crate::ui::manage_controls::draw_screen(r, lookups, &options.controls, screen, mouse);
        return;
    }
    let origin = panel_origin(screen);
    // `Utils.DrawInvBG(sb, x - 20, y - 20, w + 40, h + 40,
    // new Color(33, 15, 91, 255) * 0.685f)` (`:130`) — a nine-slice of
    // `Inventory_Back13` (`Utils.cs:2548-2572`), not a stretched back sheet.
    crate::ui::tooltip::draw_inv_bg(
        r,
        lookups,
        [
            origin[0] - PAD,
            origin[1] - PAD,
            PANEL_W + PAD * 2.0,
            PANEL_H + PAD * 2.0,
        ],
        // XNA `new Color(33, 15, 91, 255) * 0.685f`: every channel scales and
        // truncates → (22, 10, 62, 174) (`ui/color.rs`'s `mul`).
        crate::ui::color::tint(crate::ui::color::mul([33, 15, 91, 255], 0.685)),
    );
    // `Utils.DrawBorderString(sb, Language.GetTextValue("GameUI.SettingsMenu"),
    // vector3 + vector2 * new Vector2(0.5f, 0f), Color.White, 1f, 0.5f)`
    // (`:134`): anchored `0.5` in X, so the title is **centred** on the panel's
    // top edge — the old code left-aligned it at the panel centre.
    let title = crate::lang::text("GameUI.SettingsMenu");
    let title_w = text::hud_text_width(r, lookups, &title, 1.0);
    text::border_string(
        r,
        lookups,
        origin[0] + PANEL_W * 0.5 - title_w * 0.5,
        origin[1],
        [1.0; 4],
        &title,
    );
    // The two column backdrops (`:136-146`): the long cultures split them 1/3+2/3.
    let (left_w, right_x) = if long_label_culture() {
        (PANEL_W / 3.0 - PAD, origin[0] + PANEL_W / 3.0 + PAD)
    } else {
        (PANEL_W / 2.0 - PAD, origin[0] + PANEL_W / 2.0 + PAD)
    };
    // `:136-146`: both column backdrops are plain `Utils.DrawInvBG(..)` calls,
    // i.e. the default `(63, 65, 151, 255) * 0.785` tint of the same nine-slice.
    let top = origin[1] + PAD * 5.0 / 2.0;
    let h = PANEL_H - PAD * 3.0;
    // `new Color(63, 65, 151, 255) * 0.785f` → (49, 51, 118, 200): XNA's
    // multiply truncates every channel, not just alpha.
    let column_tint = crate::ui::color::tint(crate::ui::color::mul([63, 65, 151, 255], 0.785));
    crate::ui::tooltip::draw_inv_bg(
        r,
        lookups,
        [origin[0] + PAD * 0.5, top, left_w, h],
        column_tint,
    );
    crate::ui::tooltip::draw_inv_bg(
        r,
        lookups,
        [right_x, top, origin[0] + PANEL_W - right_x - PAD * 0.5, h],
        column_tint,
    );
    // The left column (`:214-330`): `DrawLeftSide` draws each label through
    // `DrawBorderStringBig` (the **DeathText** font, `Utils.cs:2520-2536`),
    // centred on its anchor, lerps Gray->White by the scale fraction and
    // paints the selected category Gold (`:1464-1469`).
    for (i, row) in LEFT_ROWS.iter().enumerate() {
        let a = left_row_anchor(screen, i);
        let scale = options.left_scale[i];
        let label = match (row.menu, row.inter) {
            (Some(m), _) => crate::lang::menu(m as usize),
            (None, Some(k)) => crate::lang::inter(k as usize),
            _ => String::new(),
        };
        let selected = matches!(row.action, LeftAction::Category(c) if c == options.category);
        // `:1464` — `DrawLeftSide`'s tint divides the scale by its OWN hard
        // defaults (`minscale = 0.7`, `maxscale = 0.8`), not the culture
        // band the scale machine uses: in the shrunk cultures the raw ratio
        // is negative, so vanilla stays flat `Color.Gray` there.
        let colour = if selected {
            GOLD
        } else {
            gray_to_white((scale - LEFT_SCALE_MIN) / (LEFT_SCALE_MAX - LEFT_SCALE_MIN))
        };
        centred_big_text(r, lookups, a, scale, colour, &label);
    }
    // The right column (`:400-1441`): `DrawRightSide` uses the same centring and
    // the `colorScale` lerp (`:1512-1516`), with the per-row scale multipliers
    // (`row_draw_scale`) and the bars at the window's 0.75 scale (`:116`).
    let category = options.category;
    let (rmin, rmax, _) = right_scale_band(category);
    // The live scale readouts [`update`] sampled — the UI-scale slider/applied
    // pair and the view-matrix zoom (`:525`, `:567`).
    let live = RowLive::sample(options);
    for (i, row) in page(category).iter().enumerate() {
        let a = right_row_anchor(screen, category, i);
        let scale = options.right_scale[i];
        let label = row_label_live(row, settings, options.display, lookups, live);
        // Every header/spacer row passes `colorScale = 1f` (`:403`, `:507`,
        // `:510`, `:602`, `:605`, `:686`, `:1075`, `:1195`, `:1203`, `:1356`):
        // `Lerp(Gray, White, 1)` is plain White.
        let colour = if matches!(row.act, RowAct::Header) {
            [1.0; 4]
        } else {
            gray_to_white((scale - rmin) / (rmax - rmin))
        };
        // The bar rows carry their track on the panel's right edge
        // (`valuePosition.X = ...`, `:427`), the label centred as usual at
        // its own draw scale.
        centred_text(
            r,
            lookups,
            a,
            scale * row_draw_scale(category, i),
            colour,
            &label,
        );
        let cy = bar_center_y(screen, category, i);
        match row.act {
            RowAct::Bar(bar) => {
                sliders::draw_value_bar_at(
                    r,
                    lookups,
                    bar_right_x(screen),
                    cy,
                    bar_value_live(settings, options, bar),
                    mouse,
                    BAR_SCALE,
                    sliders::color_lerp_black_to_white,
                );
            }
            RowAct::ColorBar(bar) => {
                sliders::draw_value_bar_at(
                    r,
                    lookups,
                    color_bar_right_x(screen),
                    cy,
                    color_bar_value(settings, bar),
                    mouse,
                    BAR_SCALE,
                    color_bar_lerp(settings, bar),
                );
            }
            _ => {}
        }
    }
    // `IngameOptions.Draw`'s tail (`IngameOptions.cs:1458`):
    // `Main.DrawInterface_29_SettingsButton()` draws the Settings button while
    // the options window is up (layer 11 aborts `DrawInterface` before layer
    // 29, `Main.cs:46160-46173`), with `clickAction = IngameOptions.Close`
    // (`Main.cs:46759-46762`); [`click`] runs the matching hit test.
    draw_settings_button(r, lookups, &options.button_layout, options.button_scale);
}

/// The colour bar's blip gradient — the `DelegateMethods.ColorLerp_HSL_*`
/// family (`DelegateMethods.cs:438-456`) with `v3_1` the colour's current HSL
/// vector. The hue bar sweeps the full hue circle at S=1/L=0.5; the
/// saturation/luminosity bars sweep their channel at the stored hue; the
/// alpha bar lerps White→the colour.
fn color_bar_lerp(settings: &Settings, bar: ColorBar) -> impl Fn(f32) -> [u8; 4] {
    // `Vector3 hSLVector = Main.mouseColorSlider.GetHSLVector()` (`:1100`) /
    // `Main.mouseBorderColorSlider.GetHSLVector()` (`:1225`): the gradient
    // base is the unquantised float slider set, not the persisted bytes.
    let (border, _) = color_bar_channel(bar);
    let h = f64::from(settings.color_slider_value(border, ColorSliderChannel::Hue));
    let s = f64::from(settings.color_slider_value(border, ColorSliderChannel::Saturation));
    let l = f64::from(settings.color_slider_value(border, ColorSliderChannel::Luminance));
    move |t| match bar {
        // `Main.hslToRgb(percent, 1f, 0.5f)` (`:440`).
        ColorBar::MouseHue | ColorBar::BorderHue => {
            crate::ui::color::hsl_to_rgb(t as f64, 1.0, 0.5, 255)
        }
        // `Main.hslToRgb(v3_1.X, percent, v3_1.Z)` (`:445`).
        ColorBar::MouseSat | ColorBar::BorderSat => {
            crate::ui::color::hsl_to_rgb(h, t as f64, l, 255)
        }
        // `Main.hslToRgb(v3_1.X, v3_1.Y, 0.15f + 0.85f * percent)` (`:450`) —
        // both luminance bars use `ColorLerp_HSL_L`, whose gradient rides the
        // delegate's own 0.15 floor (the border's *value* read is unfloored,
        // `:1291`, but its gradient is the same delegate).
        ColorBar::MouseLum | ColorBar::BorderLum => {
            crate::ui::color::hsl_to_rgb(h, s, (0.15 + 0.85 * t) as f64, 255)
        }
        // `Color.Lerp(Color.White, hslToRgb(v3_1), percent)` (`:455`) — XNA
        // byte lerp, truncating.
        ColorBar::BorderAlpha => {
            let c = crate::ui::color::hsl_to_rgb(h, s, l, 255);
            let lerp = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t) as u8;
            [lerp(255, c[0]), lerp(255, c[1]), lerp(255, c[2]), 255]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `Main.cs:46721-46722`: `posX = uIScreenWidth - 110`, `posY = uIScreenHeight - 20`,
    /// with no collision at 1600x900 (`posY - 28 = 852` clears `num2 = 554`).
    #[test]
    fn the_button_sits_at_the_vanillas_bottom_right() {
        let (pos, pushed) =
            settings_button_pos(Vec2::new(1600.0, 900.0), 0.0, false, false, 0, false);
        assert_eq!(pos, [1490.0, 880.0]);
        assert!(!pushed);
        // A taller screen moves it with the edge, not to a fixed spot.
        let (pos, _) = settings_button_pos(Vec2::new(1920.0, 1080.0), 0.0, false, false, 0, false);
        assert_eq!(pos, [1810.0, 1060.0]);
    }

    /// `Main.cs:46739-46745`: when `posY - 28 <= num2` the label is pushed left
    /// of the accessory column and up onto its last row.
    ///
    /// At 1600x1080 with the minimap up (`m_h = 424`) `num = 598` and
    /// `num2 = 978`, so `1060 - 28 = 1032 > 978` — still no push. At 1600x800
    /// with `m_h = 200`: `num = 374`, `num2 = 754`, `780 - 28 = 752 <= 754`,
    /// which pushes.
    #[test]
    fn the_button_is_pushed_beside_the_accessory_column_when_it_would_collide() {
        let (pos, pushed) =
            settings_button_pos(Vec2::new(1600.0, 1080.0), 424.0, false, false, 0, false);
        assert!(!pushed);
        assert_eq!(pos, [1490.0, 1060.0]);
        // At 1600x1024 the guard `1004 - 28 = 976 <= 978` fires: pushed to
        // `posX = 1350`, `posY = 978 - 47 + 30 = 961`.
        let (pos, pushed) =
            settings_button_pos(Vec2::new(1600.0, 1024.0), 424.0, false, false, 0, false);
        assert!(pushed);
        assert_eq!(pos, [1350.0, 961.0]);
        let (pos, pushed) =
            settings_button_pos(Vec2::new(1600.0, 800.0), 200.0, false, false, 0, false);
        assert!(pushed, "`_settingsButtonIsPushedToSide` (`:46745`)");
        assert_eq!(pos, [1490.0 - 140.0, 754.0 - 47.0 + 30.0]);
        // With the options window open the branch is skipped (`:46730`).
        let (pos, pushed) =
            settings_button_pos(Vec2::new(1600.0, 800.0), 200.0, false, true, 0, false);
        assert!(!pushed);
        assert_eq!(pos, [1490.0, 780.0]);
    }

    /// `Main.cs:46724-46727`: a dead player's label moves right and skips the
    /// column arithmetic entirely.
    #[test]
    fn a_dead_players_button_moves_right() {
        let (pos, pushed) =
            settings_button_pos(Vec2::new(1600.0, 900.0), 300.0, true, false, 0, false);
        assert_eq!(pos, [1530.0, 880.0]);
        assert!(!pushed);
    }

    /// `PushEquipmentAreaUp` shifts the label up by 30 (`:46729`).
    #[test]
    fn pushing_the_equipment_area_up_lifts_the_button() {
        let (pos, _) = settings_button_pos(Vec2::new(1600.0, 900.0), 0.0, false, false, 0, true);
        assert_eq!(pos, [1490.0, 850.0]);
    }

    /// `Main.cs:46773-46783`: `0.02` per frame toward `0.96`/`0.8` with the
    /// `(double)` guards — the f32 accumulation overshoots to ~0.98 on hover
    /// and settles at ~0.78 at rest (no clamp).
    #[test]
    fn the_hover_scale_ramps_and_overshoots() {
        let mut s = BUTTON_SCALE_MIN;
        advance_button_scale(&mut s, true);
        assert_eq!(s, 0.82);
        for _ in 0..20 {
            advance_button_scale(&mut s, true);
        }
        assert!(
            s > BUTTON_SCALE_MAX && (s - 0.98).abs() < 0.001,
            "f32 accumulation steps once past the 0.96 double guard: {s}"
        );
        for _ in 0..20 {
            advance_button_scale(&mut s, false);
        }
        assert!(
            (s - 0.78).abs() < 0.001,
            "leaving from 0.8f drops one step (0.8f > 0.8 as double): {s}"
        );
    }

    /// `Main.cs:46821`: strict `>`/`<` box, `- 10` on the bottom edge, and the
    /// measure is the *unscaled* death-font size.
    #[test]
    fn the_button_hit_box_is_strict_and_shaved_at_the_bottom() {
        let l = ButtonLayout {
            pos: [1490.0, 880.0],
            w: 60.0,
            h: 17.0,
            word_scale: 1.0,
            pushed_to_side: false,
        };
        assert!(l.hit(Vec2::new(1490.0, 875.0)), "inside");
        assert!(
            !l.hit(Vec2::new(1490.0, 880.0 - 8.5)),
            "the top edge is exclusive"
        );
        assert!(
            !l.hit(Vec2::new(1460.0, 875.0)),
            "the left edge is exclusive"
        );
        // The bottom edge is `posY + h/2 - 10 = 878.5`, so the lower third of
        // the drawn word is not clickable — exactly the C# rule.
        assert!(l.hit(Vec2::new(1490.0, 878.0)));
        assert!(!l.hit(Vec2::new(1490.0, 878.5)));
        assert!(
            !l.hit(Vec2::new(1490.0, 884.0)),
            "the drawn descender is dead"
        );
    }

    /// `vector.X / vector2.X` (`:46772`) normalises the mouse-font label to the
    /// "Settings" matcher width — `button_layout` copies the measured ratio.
    #[test]
    fn the_button_normalises_the_label_to_the_settings_matcher() {
        let l = button_layout(
            Vec2::new(1600.0, 900.0),
            0.0,
            false,
            false,
            0,
            false,
            (120.0, 34.0, 0.5),
        );
        assert_eq!(l.word_scale, 0.5);
        // A zero measure must not divide by zero.
        let l = button_layout(
            Vec2::new(1600.0, 900.0),
            0.0,
            false,
            false,
            0,
            false,
            (0.0, 0.0, 0.0),
        );
        assert_eq!(l.word_scale, 1.0);
    }

    /// [`refresh_button`] latches the hover for the *next* frame and records the
    /// geometry the draw and the click share.
    #[test]
    fn refresh_button_latches_the_hover_and_the_layout() {
        // `measure_button` reads `Lang.inter[62]` — hold the lang test lock
        // (once) and pin English so a sibling's culture flip cannot race it.
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(GameCulture::English);
        let lookups = Lookups::default();
        let mut st = IngameOptions::new();
        let screen = Vec2::new(1600.0, 900.0);
        // Frame 1: the cursor is on the label; the scale steps from the *old*
        // hover (false), so the `> 0.8` double guard fires on `0.8f`
        // (`0.80000001 > 0.8`) and drops it to ~0.78; the latch turns on.
        let l = refresh_button(
            &mut st,
            &lookups,
            screen,
            0.0,
            false,
            Vec2::new(1490.0, 875.0),
            0,
            false,
            false,
            false,
        );
        assert!(
            (st.button_scale - 0.78).abs() < 0.001,
            "`mouseExit` was false on entry: 0.8f > 0.8 as a double (got {})",
            st.button_scale
        );
        assert!(st.button_mouse_over);
        assert_eq!(st.button_layout, l, "the click reads the draw's geometry");
        // Frame 2 now steps up.
        refresh_button(
            &mut st,
            &lookups,
            screen,
            0.0,
            false,
            Vec2::new(1490.0, 875.0),
            0,
            false,
            false,
            false,
        );
        assert_eq!(st.button_scale, 0.8);
        // Off the label the scale steps *up* one more frame (the latch still
        // read `true` on entry — the C# has the same one-frame lag) and then
        // ramps back down.
        refresh_button(
            &mut st,
            &lookups,
            screen,
            0.0,
            false,
            Vec2::new(400.0, 400.0),
            0,
            false,
            false,
            false,
        );
        assert_eq!(
            st.button_scale, 0.82,
            "one frame of lag, like `Main.exitScale`"
        );
        for _ in 0..10 {
            refresh_button(
                &mut st,
                &lookups,
                screen,
                0.0,
                false,
                Vec2::new(400.0, 400.0),
                0,
                false,
                false,
                false,
            );
        }
        assert!(
            (st.button_scale - 0.78).abs() < 0.001,
            "the f32 descent settles one step below 0.8f (got {})",
            st.button_scale
        );
        assert!(!st.button_mouse_over);
        assert!(!st.button_pushed_to_side);
        // `Main.cs:46821` `&& !LocalPlayer.mouseInterface`: a claimed pointer
        // clears the hover latch even inside the box (`:46839-46842`).
        refresh_button(
            &mut st,
            &lookups,
            screen,
            0.0,
            false,
            Vec2::new(1490.0, 875.0),
            0,
            false,
            true,
            false,
        );
        assert!(!st.button_mouse_over, "mouseInterface clears mouseOver");
        refresh_button(
            &mut st,
            &lookups,
            screen,
            0.0,
            false,
            Vec2::new(1490.0, 875.0),
            0,
            false,
            false,
            false,
        );
        assert!(st.button_mouse_over, "the unclaimed pointer re-latches");
    }

    /// `vector3 = vector / 2f - vector2 / 2f` (`:141`) and the 20 px `num4`
    /// padding (`:142-143`).
    #[test]
    fn the_panel_sits_centred_with_the_padding() {
        let screen = Vec2::new(1920.0, 1080.0);
        assert_eq!(panel_origin(screen), [625.0, 300.0]);
        assert_eq!(panel_rect(screen), [605.0, 280.0, 710.0, 520.0]);
    }

    /// The two columns' anchors are the C#'s quarters of the panel (`:191`
    /// and `:371`), both 50 px below the panel's top (`num4 * 5 / 2`).
    #[test]
    fn the_columns_are_quarter_split_and_start_fifty_below_the_top() {
        // The active culture is global state the sibling tests flip mid-run;
        // hold the guard the lang module's tests use and pin English, so the
        // culture branches inside these helpers stay deterministic.
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(GameCulture::English);
        let screen = Vec2::new(1920.0, 1080.0);
        let l = left_anchor(screen);
        assert_eq!(l[1] - 300.0, 50.0, "the left column's y is num4 * 5 / 2");
        let r = right_anchor(screen, 0);
        assert_eq!(r[1], l[1], "both columns share the anchor y");
        // The right anchor is the 3/4 mark; a bar row hangs 70 px left of it
        // (`vector6.X -= num`, `:417`).
        assert_eq!(right_anchor(screen, 0)[0], 625.0 + PANEL_W * 0.75);
    }

    /// K3-2: a left press outside the padded panel does not close the window
    /// and is not consumed as a close. `IngameOptions._GUIHover`
    /// (`:143-148`) only sets `Main.playerInventory.mouseInterface`; no
    /// `Close()` caller fires on an off-panel click (`:259-301`,
    /// `Main.cs:46750-46765`, `Player.cs:4994/17284`).
    #[test]
    fn k3_a_click_outside_the_panel_keeps_the_window_open() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(GameCulture::English);
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.menu = None;
        app.ingame_options.open = true;
        let screen = Vec2::new(1600.0, 900.0);
        assert!(
            !click(&mut app, screen, Vec2::new(10.0, 10.0)),
            "the off-panel press is left un-consumed for the world/UI router"
        );
        assert!(app.ingame_options.open, "vanilla keeps the window open");
        // A press on the padded border is still inside `_GUIHover` and is
        // swallowed (the `mouseInterface` zone).
        let r = panel_rect(screen);
        assert!(click(&mut app, screen, Vec2::new(r[0] + 2.0, r[1] + 2.0)));
        assert!(app.ingame_options.open);
    }

    /// c2497 (a04-133) — while the options window is open the Settings button
    /// is drawn by `IngameOptions.Draw`'s tail (`IngameOptions.cs:1458`) and a
    /// click on it runs `IngameOptions.Close` (`Main.cs:46759-46762`,
    /// `:46821-46846`), resetting `mouseOver = false; scale = 0.8f` before the
    /// close; the panel's own `_GUIHover` zone still swallows presses first.
    #[test]
    fn c2497_settings_button_closes_the_open_options_window() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(GameCulture::English);
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.ingame_options.open = true;
        let screen = Vec2::new(1600.0, 900.0);
        let layout = button_layout(
            screen,
            0.0,
            false,
            true,
            0,
            false,
            measure_button(&app.lookups),
        );
        app.ingame_options.button_layout = layout;
        app.ingame_options.button_scale = BUTTON_SCALE_MAX;
        app.ingame_options.button_mouse_over = true;
        // A point in the live part of the box (`posY - h/2 < y < posY + h/2 - 10`,
        // `Main.cs:46821`).
        let mouse = Vec2::new(layout.pos[0], layout.pos[1] - 2.0);
        assert!(app.ingame_options.button_layout.hit(mouse));
        assert!(click(&mut app, screen, mouse), "the button takes the press");
        assert!(
            !app.ingame_options.open,
            "`clickAction = IngameOptions.Close` (`Main.cs:46761`)"
        );
        assert_eq!(
            app.ingame_options.button_scale, BUTTON_SCALE_MIN,
            "`scale = 0.8f` (`Main.cs:46834`)"
        );
        assert!(!app.ingame_options.button_mouse_over, "`mouseOver = false`");
        // A press inside the padded panel is swallowed by the `_GUIHover`
        // zone and never reaches the button (`!LocalPlayer.mouseInterface`,
        // `Main.cs:46821`).
        app.ingame_options.open = true;
        let r = panel_rect(screen);
        assert!(click(&mut app, screen, Vec2::new(r[0] + 2.0, r[1] + 2.0)));
        assert!(app.ingame_options.open, "the panel press does not close");
    }

    /// The left pitch is `(480 - 100) / (num9 + 1) = 380 / 8 = 47.5` —
    /// `vector5` at `:192` with `num9 = 7` (`:190`, no social invite row; the
    /// step `num7 = 0.01f` is `:162`). The eight rows ride `offset * (1 + i)`,
    /// the last landing at `50 + 8 * 47.5 = 430` inside the 480 panel (`:198`'s
    /// `for j = 0; j <= num9`).
    #[test]
    fn the_left_pitch_is_the_c_sharp_slot_rule() {
        assert_eq!(LEFT_SLOTS, 8);
        assert!((left_pitch() - (PANEL_H - PAD * 5.0) / 8.0).abs() < 1e-6);
        assert!((left_pitch() - 47.5).abs() < 1e-6);
    }

    /// `num13` per category (`:326-354`) and the video page's own -2 px tweak
    /// (`:373-376`).
    #[test]
    fn the_right_slots_are_the_c_sharp_num13_and_video_is_two_px_tighter() {
        assert_eq!(right_slots(0), 17);
        assert_eq!(right_slots(1), 14);
        assert_eq!(right_slots(2), 14);
        assert_eq!(right_slots(3), 15);
        let general_pitch = (PANEL_H - PAD * 3.0) / (right_slots(0) as f32 + 1.0);
        let vid = (PANEL_H - PAD * 3.0) / (right_slots(2) as f32 + 1.0);
        assert!((right_pitch(0) - general_pitch).abs() < 1e-6);
        assert!((right_pitch(2) - (vid - 2.0)).abs() < 1e-6, "the video -2f");
    }

    /// Every page's row count is the C#'s — the tables are the port of the
    /// `:411-1435` sequential `DrawRightSide` calls.
    #[test]
    fn every_page_draws_the_vanillas_row_count() {
        // `General` ends with the `""` separator at index 17 (`:698-700`), so it
        // draws 18 rows over `num13 = 17` — the same "last index" shape as the
        // video page.
        assert_eq!(page(0).len(), 18, "General (`:411-701`)");
        assert_eq!(page(1).len(), 14, "Interface (`:702-898`)");
        assert_eq!(page(2).len(), 15, "Video draws 15 rows (`:899-1091`)");
        assert_eq!(page(3).len(), 15, "Controls (`:1092-1435`)");
        // The drawn count is what the pitch divides by, except the pages whose
        // `num13` is the *last index* (the video page's documented quirk and
        // General's trailing separator).
        for cat in [1u8, 3] {
            assert_eq!(page(cat).len(), right_slots(cat), "category {cat}");
        }
        assert_eq!(page(2).len(), right_slots(2) + 1, "the video quirk");
        assert_eq!(
            page(0).len(),
            right_slots(0) + 1,
            "General's trailing spacer"
        );
    }

    /// The left column's labels and actions are the C#'s (`:223-318`): the four
    /// categories then Keybinds/Achievements/Close/Save & Exit, and the social
    /// invite row stays out (AGENTS.md non-goals).
    #[test]
    fn the_left_column_is_the_vanilla_navigation() {
        let cats: Vec<u8> = LEFT_ROWS
            .iter()
            .filter_map(|r| match r.action {
                LeftAction::Category(c) => Some(c),
                _ => None,
            })
            .collect();
        assert_eq!(cats, vec![0, 1, 2, 3]);
        assert_eq!(LEFT_ROWS[4].action, LeftAction::Keybinds);
        assert_eq!(LEFT_ROWS[5].action, LeftAction::Achievements);
        assert_eq!(LEFT_ROWS[6].action, LeftAction::Close);
        assert_eq!(LEFT_ROWS[7].action, LeftAction::SaveAndExit);
        // Save & Exit is the one `Lang.inter` row (`:307`).
        assert_eq!(LEFT_ROWS[7].inter, Some(35));
        assert!(LEFT_ROWS[..7].iter().all(|r| r.menu.is_some()));
    }

    /// The Save & Exit row's click runs `WorldGen.SaveAndQuit`
    /// (`IngameOptions.cs:307-317` → `WorldGen.cs:6647-6665`): the window
    /// closes, the world file is written and the main menu comes back
    /// (`SaveAndQuitCallBack`'s `Main.menuMode = 0`, `WorldGen.cs:6628`).
    /// The old arm only closed the window — the button did nothing.
    #[test]
    fn save_and_exit_click_saves_the_world_and_returns_to_the_menu() {
        // `left_row_rect` measures the localized label and rides the culture's
        // anchor shift — hold the lang test lock (once) and pin English.
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(GameCulture::English);
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        let dir = std::env::temp_dir().join(format!("tr-save-and-exit-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("scratch dir");
        let path = dir.join("exit.trwld");
        let _ = std::fs::remove_file(&path);
        app.world_path = path.clone();
        app.player = None;
        app.settings.map_enabled = false;
        app.menu = None;
        app.ingame_options.open = true;
        let screen = Vec2::new(1600.0, 900.0);
        // The centre of the Save & Exit row (LEFT_ROWS[7], `Lang.inter[35]`).
        let r = left_row_rect(screen, &app.lookups, 7, LEFT_SCALE_MIN);
        let mouse = Vec2::new(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        assert!(click(&mut app, screen, mouse), "the row consumes the click");
        assert!(!app.ingame_options.open, "`IngameOptions.Close()` (`:312`)");
        assert!(path.exists(), "`WorldFile.SaveWorld` (`WorldGen.cs:6621`)");
        assert!(
            app.menu.is_some(),
            "`Main.menuMode = 0` (`WorldGen.cs:6628`)"
        );
        assert_eq!(app.invasion_progress, -1, "`WorldGen.cs:6651`");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The left column's slot count is the C#'s `num9` (`:188-190`):
    /// `flag5 = Main.netMode != 0` and `num9 = 5 + (flag5 ? 1 : 0) + 2`.
    /// Without a multiplayer session (the port's no-social/no-net count)
    /// `flag5` is false, so the `Invite Friends` row (`:275`) and its `num9++`
    /// (`:284-287`) never run and `num9 = 7` → eight slots
    /// (`for j = 0; j <= num9` `:198`).
    #[test]
    fn the_left_column_matches_the_c_sharp_slot_count_without_the_invite_row() {
        // `Main.netMode == 0` in the port → `flag5 == false`.
        let flag5 = false;
        let num9 = 5 + if flag5 { 1 } else { 0 } + 2;
        assert_eq!(num9, 7, "`num9 = 5 + 0 + 2`");
        // The loop `for (int j = 0; j <= num9; j++)` (`:198`) → `num9 + 1`.
        assert_eq!(LEFT_SLOTS, num9 + 1);
        assert_eq!(LEFT_ROWS.len(), LEFT_SLOTS);
        // The invite row's label is `Lang.menu[147]` (`:275`) — no port row
        // may carry it while the social-API arm is absent.
        assert!(LEFT_ROWS.iter().all(|r| r.menu != Some(147)));
    }

    /// The scale bands: the left `0.7..0.8` at `0.01` and the right
    /// `1.0..1.001` at `0.001` (`:160-162`, `:332-352`).
    #[test]
    fn the_scale_bands_are_the_c_sharp_defaults() {
        // The active culture is global state the sibling tests flip mid-run;
        // hold the guard the lang module's tests use and pin English, so the
        // culture branches inside these helpers stay deterministic.
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(GameCulture::English);
        let (lmin, lmax, lspeed) = left_scale_band();
        assert!((lmin - 0.7).abs() < 1e-6);
        assert!((lmax - 0.8).abs() < 1e-6);
        assert!((lspeed - 0.01).abs() < 1e-6);
        let (rmin, rmax, rspeed) = right_scale_band(0);
        assert!((rmin - 1.0).abs() < 1e-6);
        assert!((rmax - 1.001).abs() < 1e-6);
        assert!((rspeed - 0.001).abs() < 1e-6);
    }

    /// c2487 (a04-127) — `IngameOptions.rightScale`'s static initialiser is
    /// twenty `0.7f`s (`IngameOptions.cs:24-28`), like `leftScale` (`:22`);
    /// `Open` zeroes both (`:76-83`).
    #[test]
    fn c2487_right_scale_starts_at_the_static_initialiser() {
        let st = IngameOptions::default();
        // c2487: `leftScale` is `new float[10]` (`IngameOptions.cs:22`).
        assert_eq!(st.left_scale, [LEFT_SCALE_MIN; 10]);
        assert_eq!(st.right_scale, [0.7; 20]);
        let mut opened = st;
        opened.open();
        assert_eq!(opened.left_scale, [0.0; 10]);
        assert_eq!(
            opened.right_scale, [0.0; 20],
            "`Open` zeroes every `rightScale` slot (`:80-83`)"
        );
    }

    /// c2490 (a04-130) — `Main.screenMaximized` is persisted by `SaveSettings`
    /// (`Main.cs:4384`) and refreshed by `SetDisplayMode` (`:68124-68135`):
    /// `screenMaximized = form.WindowState == Maximized` runs on every Windows
    /// call (fullscreen included); only a borderless windowed form is forced
    /// back to `Normal` (`:68125-68129`), and non-Windows clears it
    /// (`:68134`). c22577/c22578: fullscreen returns the live readback, not
    /// `None`.
    #[test]
    fn c2490_screen_maximized_readback_matches_set_display_mode() {
        assert_eq!(screen_maximized_readback(true, false, true, true), Some(true));
        assert_eq!(
            screen_maximized_readback(true, false, true, false),
            Some(false)
        );
        assert_eq!(
            screen_maximized_readback(true, false, false, true),
            Some(false),
            "`screenBorderless && screenMaximized && !IsFullScreen` forces Normal (`:68125-68129`)"
        );
        assert_eq!(
            screen_maximized_readback(true, true, true, true),
            Some(true),
            "fullscreen still reads the form state (`:68124`)"
        );
        assert_eq!(
            screen_maximized_readback(true, true, false, true),
            Some(true),
            "the borderless reset is gated on `!IsFullScreen` (`:68125`)"
        );
        // c22504/c22505 — off Windows `SetDisplayMode` forces
        // `screenMaximized = false` (`Main.cs:68132-68135`).
        assert_eq!(
            screen_maximized_readback(false, false, true, true),
            Some(false),
            "non-Windows clears screenMaximized"
        );
        assert_eq!(
            screen_maximized_readback(false, true, true, true),
            Some(false)
        );
    }

    /// A08-0330 — `SetDisplayMode` (`Main.cs:68125`) gates the borderless reset
    /// on `!graphics.IsFullScreen` (the exclusive flag), not on the raw winit
    /// fullscreen state; `sync_display` must pass `exclusive`.
    #[test]
    fn a08_0330_screen_maximized_reset_uses_exclusive_fullscreen_flag() {
        // A borderless winit-fullscreen form has persisted `Fullscreen=false`,
        // so `graphics.IsFullScreen` is false and the reset applies.
        assert_eq!(
            screen_maximized_readback(true, false, false, true),
            Some(false),
            "borderless-fullscreen form still resets (`:68125-68129`)"
        );
        let src = include_str!("ingame_options.rs");
        let start = src.find("pub fn sync_display").expect("sync_display");
        let call = src[start..]
            .find("screen_maximized_readback(")
            .map(|at| &src[start + at..])
            .expect("readback call");
        let args = &call[..call.len().min(200)];
        assert!(
            args.contains("exclusive,"),
            "A08-0330: sync_display passes the exclusive IsFullScreen flag, got: {args}"
        );
    }

    /// c2491 (a04-216) — `display_modes` collects every monitor's modes like
    /// `CacheSupportedDisplaySizes` (`Main.cs:10961-10987`): the primary monitor
    /// first then the rest, each ascending by width/height like the driver
    /// enumeration, filtered to `minScreenW/H..maxScreenW/H` (`:10982`),
    /// deduplicated by resolution (`IsModeOfSameResolutionRegistered`,
    /// `:11001-11011`), with the 800x600 fallback only when empty.
    #[test]
    fn c2491_collect_display_modes_walks_primary_then_others_in_order() {
        // winit hands each monitor its modes largest-first (its BTreeSet runs
        // descending); the helper restores the C# driver order (ascending).
        let primary: Vec<(u32, u32)> = vec![(1920, 1080), (1600, 900), (1920, 1080), (1280, 720)];
        let secondary: Vec<(u32, u32)> = vec![(2560, 1440), (1680, 1050), (1280, 720)];
        assert_eq!(
            collect_display_modes(vec![primary, secondary], (1920, 1200)),
            vec![(1280, 720), (1600, 900), (1920, 1080), (1680, 1050)],
            "primary first, secondary modes appended after it, duplicates dropped"
        );
        // `:10982`: modes outside the min..max window are skipped.
        let bounded: Vec<Vec<(u32, u32)>> = vec![vec![(640, 480), (1920, 1080), (2560, 1440)]];
        assert_eq!(
            collect_display_modes(bounded, (1920, 1200)),
            vec![(1920, 1080)]
        );
        // `:10972-10975`: the 800x600 fallback only when the walk is empty.
        assert_eq!(
            collect_display_modes(Vec::<Vec<(u32, u32)>>::new(), (1920, 1200)),
            vec![(800, 600)]
        );
        let tiny: Vec<Vec<(u32, u32)>> = vec![vec![(640, 480)]];
        assert_eq!(
            collect_display_modes(tiny, (1920, 1200)),
            vec![(800, 600)]
        );
    }

    /// `Open`/`Close` (`IngameOptions.cs:66-111`): c2498 — `Close` only flips
    /// the window flag (`:103`), so the sticky grab survives the close; the
    /// reset happens on the next `Open` (`:88`).
    #[test]
    fn the_window_toggles_and_resets_on_reopen() {
        let mut st = IngameOptions::new();
        assert!(!st.open, "the window starts shut");
        st.toggle();
        assert!(st.open);
        st.right_lock = 3;
        st.toggle();
        assert!(!st.open, "the second toggle closes");
        assert_eq!(
            st.right_lock, 3,
            "Close (`IngameOptions.cs:99-111`) does not touch rightLock"
        );
        st.toggle();
        assert!(st.open, "re-open");
        assert_eq!(
            st.right_lock, -1,
            "Open resets rightLock = -1 (`IngameOptions.cs:88`)"
        );
    }

    /// The hover pass advances the scales towards their plateaus and emits the
    /// vanilla's `PlaySound(12)` on a hover change (`:173-184`, `:198-221`).
    #[test]
    fn hovering_a_left_row_tickles_its_scale_and_cues_the_sound() {
        // The active culture is global state the sibling tests flip mid-run;
        // hold the guard the lang module's tests use and pin English, so the
        // culture branches inside these helpers stay deterministic.
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(GameCulture::English);
        let screen = Vec2::new(1920.0, 1080.0);
        let lookups = Lookups::default();
        let settings = Settings::default();
        let mut st = IngameOptions::new();
        st.open = true;
        assert_eq!(
            tick_hover(
                &mut st,
                &lookups,
                &settings,
                screen,
                Vec2::new(0.0, 0.0),
                false
            ),
            None
        );
        let a = left_row_anchor(screen, 1);
        // The C# reads the previous frame's hover for the cue: the first
        // frame over the row only latches it, the second emits the tick.
        let mouse = Vec2::new(a[0] + 4.0, a[1] + 2.0);
        tick_hover(&mut st, &lookups, &settings, screen, mouse, true);
        let cue = tick_hover(&mut st, &lookups, &settings, screen, mouse, true);
        assert_eq!(cue, Some(Cue::Tick), "the C#'s PlaySound(12) on enter");
        assert_eq!(st.left_hover, 1);
        assert!(st.left_scale[1] > LEFT_SCALE_MIN, "the hovered row grows");
        // Row 0 is the selected category — it grows too (`(leftHover == j) |
        // flag6`, `:205`); the unselected, unhovered rows stay at the floor.
        assert!(st.left_scale[0] > LEFT_SCALE_MIN, "the selected row grows");
        assert!(
            (st.left_scale[2] - LEFT_SCALE_MIN).abs() < 1e-6,
            "and the others stay"
        );
    }

    /// The right scale band clamps at its plateau and never overshoots
    /// (`:382-400`).
    #[test]
    fn the_right_scale_clamps_at_its_band() {
        // The active culture is global state the sibling tests flip mid-run;
        // hold the guard the lang module's tests use and pin English, so the
        // culture branches inside these helpers stay deterministic.
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(GameCulture::English);
        let screen = Vec2::new(1920.0, 1080.0);
        let lookups = Lookups::default();
        let settings = Settings::default();
        let mut st = IngameOptions::new();
        st.open = true;
        let a = right_row_anchor(screen, 0, 10);
        for _ in 0..50 {
            tick_hover(
                &mut st,
                &lookups,
                &settings,
                screen,
                Vec2::new(a[0] + 5.0, a[1]),
                true,
            );
        }
        let (_, rmax, _) = right_scale_band(0);
        assert!(st.right_scale[10] <= rmax + 1e-6);
        assert!(
            st.right_scale[10] > 1.0,
            "the hovered row rose above the floor"
        );
        for _ in 0..50 {
            tick_hover(
                &mut st,
                &lookups,
                &settings,
                screen,
                Vec2::new(0.0, 0.0),
                false,
            );
        }
        let (rmin, _, _) = right_scale_band(0);
        assert!((st.right_scale[10] - rmin).abs() < 1e-6, "and decays back");
    }

    /// The bars map onto the settings in both directions, the zoom track over
    /// its 1.0..2.0 range (`Main.GameZoomTarget - 1f`, `:540`).
    #[test]
    fn the_bars_round_trip_through_the_settings() {
        let mut s = Settings::default();
        for (bar, v) in [
            (Bar::Music, 0.25),
            (Bar::Sound, 0.5),
            (Bar::Ambient, 0.75),
            (Bar::Parallax, 0.4),
        ] {
            set_bar_value(&mut s, bar, v);
            assert!((bar_value(&s, bar) - v).abs() < 0.01, "{bar:?}");
        }
        set_bar_value(&mut s, Bar::Zoom, 0.5);
        assert!(
            (s.zoom - 1.5).abs() < 1e-6,
            "the zoom bar is the 1.0..2.0 range"
        );
        assert!((bar_value(&s, Bar::Zoom) - 0.5).abs() < 1e-6);
        // Hand-edited raw zoom outside 1..2 stays unclamped (`:540`): C# feeds
        // `GameZoomTarget - 1f` straight into `DrawValueBar`.
        s.zoom = 9.0;
        assert_eq!(bar_value(&s, Bar::Zoom), 8.0, "raw like `DrawValueBar`");
        s.zoom = 1.5;
        // S1-H-3: the UI-scale row rides the C# slider's 0.5..2.0 range
        // (`Main.temporaryGUIScaleSlider = num16 * 1.5f + 0.5f`, `:588`; the
        // track is `(slider - 0.5f) / 1.5f`, `:582`). The verify row probes
        // 0.8 / 1.0 / 1.2.
        for want in [0.8f32, 1.0, 1.2] {
            let frac = (want - 0.5) / 1.5;
            set_bar_value(&mut s, Bar::UiScale, frac);
            assert!((s.ui_scale - want).abs() < 1e-6, "the bar sets {want}");
            assert!(
                (bar_value(&s, Bar::UiScale) - frac).abs() < 1e-6,
                "and reads it back"
            );
        }
    }

    /// `IngameOptions.cs:181-184`: the press tick (`flag4 && rightHover != -1
    /// && !noSound`) reads the PREVIOUS frame's `rightHover`/`noSound`
    /// (`noSound` comes from the Music/Parallax label arms `:424`/`:943` and
    /// the Sound/Ambient value drags `:468`/`:501`).
    #[test]
    fn a_bar_track_click_plays_the_menu_tick() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.ingame_options.open();
        let screen = Vec2::new(1600.0, 900.0);
        // General row 1 is the Music bar (`:418`).
        let (_rect, hit) = sliders::value_bar_rects_at(
            bar_right_x(screen),
            bar_center_y(screen, 0, 1),
            BAR_SCALE,
        );
        let mouse = Vec2::new(hit[0] + hit[2] * 0.5, hit[1] + hit[3] * 0.5);
        // c22580 — a cold press (no previous hover frame) has `rightHover = -1`
        // and does not tick (`:181-184`).
        let before = app.audio.played_count();
        assert!(click(&mut app, screen, mouse), "the track takes the press");
        assert_eq!(
            app.audio.played_count(),
            before,
            "a cold press has no previous-frame rightHover to tick on"
        );
        assert_eq!(app.ingame_options.right_lock, 1, "the press grabs the bar");
        // A hover frame latches `rightHover = 1` (`:419-434`); the next press
        // ticks (`flag4 && rightHover != -1 && !noSound`).
        app.ingame_options.open();
        let _ = tick_hover(
            &mut app.ingame_options,
            &app.lookups,
            &app.settings,
            screen,
            mouse,
            false,
        );
        assert_eq!(app.ingame_options.right_hover, 1);
        let before = app.audio.played_count();
        assert!(click(&mut app, screen, mouse), "the track takes the press");
        assert!(
            app.audio.played_count() > before,
            "`flag4 && rightHover != -1 && !noSound` → PlaySound(12)"
        );
        assert_eq!(app.ingame_options.right_lock, 1, "the press grabs the bar");
        // The Music LABEL hover arms `noSound` (`:424`), suppressing the tick.
        app.ingame_options.open();
        let live = RowLive::sample(&app.ingame_options);
        let label = right_row_rect_live(
            screen,
            &app.lookups,
            &app.settings,
            app.ingame_options.display,
            0,
            1,
            1.0,
            live,
        );
        let label_mouse = Vec2::new(label[0] + label[2] * 0.5, label[1] + label[3] * 0.5);
        let _ = tick_hover(
            &mut app.ingame_options,
            &app.lookups,
            &app.settings,
            screen,
            label_mouse,
            false,
        );
        let before = app.audio.played_count();
        assert!(
            click(&mut app, screen, label_mouse),
            "the label takes the press"
        );
        assert_eq!(
            app.audio.played_count(),
            before,
            "Music label hover arms noSound (:424)"
        );
    }

    /// A08-0332 — the public row helpers must not panic on out-of-range row
    /// indices; the C# loops stay inside the 8 left rows / `num13` right slots
    /// (`IngameOptions.cs:198-318`, `:224`).
    #[test]
    fn a08_0332_public_row_helpers_bounds_check_the_tables() {
        assert_eq!(left_row_label(LEFT_ROWS.len()), "");
        assert_eq!(left_row_label(999), "");
        let app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        let screen = Vec2::new(1600.0, 900.0);
        let rect = left_row_rect(screen, &app.lookups, 99, 1.0);
        assert_eq!(rect.len(), 4, "left_row_rect tolerates an out-of-range row");
        assert_eq!(
            right_row_anchor(screen, 0, 999)[0],
            right_anchor(screen, 0)[0],
            "a missing row takes the unchecked (non-bar) shift"
        );
        let empty = right_row_rect_live(
            screen,
            &app.lookups,
            &app.settings,
            app.ingame_options.display,
            0,
            999,
            1.0,
            RowLive::default(),
        );
        assert_eq!(empty, [0.0; 4]);
    }

    /// A08-0333 — `IngameOptions.cs:407-410`: `notBar` is cleared only while
    /// `rightLock == -1`, so a track press right after a label/band hover
    /// latched the lock must not clear it (no bar write until release).
    #[test]
    fn a08_0333_track_press_keeps_not_bar_while_the_bar_is_locked() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.ingame_options.open();
        let screen = Vec2::new(1600.0, 900.0);
        // Hover the Music label (`:420-423`): arms `notBar` and latches the lock.
        let live = RowLive::sample(&app.ingame_options);
        let label = right_row_rect_live(
            screen,
            &app.lookups,
            &app.settings,
            app.ingame_options.display,
            0,
            1,
            1.0,
            live,
        );
        let label_mouse = Vec2::new(label[0] + label[2] * 0.5, label[1] + label[3] * 0.5);
        let _ = tick_hover(
            &mut app.ingame_options,
            &app.lookups,
            &app.settings,
            screen,
            label_mouse,
            false,
        );
        assert_eq!(app.ingame_options.right_lock, 1);
        assert!(app.ingame_options.not_bar, "label hover arms notBar");
        // Press on the track while the lock is held: `notBar` stays set.
        let (_rect, hit) = sliders::value_bar_rects_at(
            bar_right_x(screen),
            bar_center_y(screen, 0, 1),
            BAR_SCALE,
        );
        let track_mouse = Vec2::new(hit[0] + hit[2] * 0.5, hit[1] + hit[3] * 0.5);
        assert!(
            click(&mut app, screen, track_mouse),
            "the track takes the press"
        );
        assert!(
            app.ingame_options.not_bar,
            "A08-0333: a locked bar keeps notBar (`:407-410`)"
        );
        // Releasing the button clears the lock and notBar (`:403-410`).
        let _ = tick_hover(
            &mut app.ingame_options,
            &app.lookups,
            &app.settings,
            screen,
            track_mouse,
            false,
        );
        assert_eq!(app.ingame_options.right_lock, 1, "track hover re-latches");
        assert!(!app.ingame_options.not_bar, "released lock clears notBar");
        // A cold press with no lock clears notBar (`:407-410`).
        app.ingame_options.right_lock = -1;
        app.ingame_options.not_bar = true;
        assert!(click(&mut app, screen, track_mouse));
        assert!(!app.ingame_options.not_bar);
        assert_eq!(app.ingame_options.right_lock, 1);
    }

    /// Every toggle flips and flips back — the C#'s `Main.x = !Main.x` arms
    /// (`:619-696`, `:705-1090`, `:1408-1434`).
    #[test]
    fn every_toggle_flips_and_names_itself() {
        let all = [
            Toggle::AutoSave,
            Toggle::AutoPause,
            Toggle::PlayWhenUnfocused,
            Toggle::ReversedArmorBonuses,
            Toggle::PickupText,
            Toggle::PlacementPreview,
            Toggle::HighlightNewItems,
            Toggle::TileGrid,
            Toggle::GamepadInstructions,
            Toggle::BossBarText,
            Toggle::FlashyEffectsInterface,
            Toggle::Background,
            Toggle::Blood,
            Toggle::ForegroundSunlight,
            Toggle::HeatDistortion,
            Toggle::StormEffects,
            Toggle::TilesSway,
            Toggle::ScreenShake,
            Toggle::FlashyEffectsWorld,
        ];
        let mut s = Settings::default();
        for t in all {
            let before = toggle_state(&s, t);
            flip_toggle(&mut s, t);
            assert_eq!(toggle_state(&s, t), !before, "{t:?} flips");
            flip_toggle(&mut s, t);
            assert_eq!(toggle_state(&s, t), before, "{t:?} flips back");
        }
    }

    /// The cycles advance through their state ladders, the quick-trash one
    /// through the C#'s three-branch `DisableQuickTrash` /
    /// `DisableLeftShiftTrashCan` ladder (`IngameOptions.cs:857-886`).
    #[test]
    fn the_cycles_advance_through_their_ladders() {
        let mut s = Settings::default();
        s.quick_trash = false;
        s.disable_left_shift_trash = false;
        // `IngameOptions.cs:857-886`'s three-branch ladder on
        // `(DisableQuickTrash, DisableLeftShiftTrashCan)`; the label picks
        // `menu[253]` when quick-trash is disabled, `menu[224]` ("Quick Trash:
        // Left Control") when `DisableLeftShiftTrashCan` is set and `menu[223]`
        // ("Quick Trash: Left Shift") otherwise (`:864`;
        // `Terraria.Localization.Content.en-US.Legacy.json:630-631`):
        // (F,F) Left Shift -> (T,F) Disabled -> (F,T) Left Control -> (F,F).
        advance_cycle(&mut s, Cycle::QuickTrash);
        assert!(
            s.quick_trash && !s.disable_left_shift_trash,
            "Left Shift -> Disabled"
        );
        advance_cycle(&mut s, Cycle::QuickTrash);
        assert!(
            !s.quick_trash && s.disable_left_shift_trash,
            "-> Left Control"
        );
        advance_cycle(&mut s, Cycle::QuickTrash);
        assert!(
            !s.quick_trash && !s.disable_left_shift_trash,
            "-> Left Shift"
        );

        s.frame_skip = 0;
        advance_cycle(&mut s, Cycle::FrameSkip);
        assert_eq!(s.frame_skip, 1);
        s.frame_skip = 2;
        advance_cycle(&mut s, Cycle::FrameSkip);
        assert_eq!(s.frame_skip, 0, "the ladder wraps");

        s.light_mode = 3;
        advance_cycle(&mut s, Cycle::LightMode);
        assert_eq!(s.light_mode, 0);
        // `Main.WaveQuality = (WaveQuality + 1) % 4` (`:1059`).
        s.wave_quality = 3;
        advance_cycle(&mut s, Cycle::WaveQuality);
        assert_eq!(s.wave_quality, 0);
        s.wave_quality = 0;
        advance_cycle(&mut s, Cycle::WaveQuality);
        assert_eq!(s.wave_quality, 1, "Off -> Low, not Off -> Off");
        // `Main.invasionProgressMode++` wraps at 3 (`:719-723`).
        s.event_progress = 2;
        advance_cycle(&mut s, Cycle::EventProgress);
        assert_eq!(s.event_progress, 0);
        // c2495: stored 3 increments to 4, `>= 3` wraps to 0 (the old
        // `% 3` left 1); -1 increments to 0 (`0 >= 3` is false).
        s.event_progress = 3;
        advance_cycle(&mut s, Cycle::EventProgress);
        assert_eq!(s.event_progress, 0, "stored 3 -> ++ -> 4 >= 3 -> 0");
        s.event_progress = -1;
        advance_cycle(&mut s, Cycle::EventProgress);
        assert_eq!(s.event_progress, 0, "-1 -> ++ -> 0");
        // `Main.qaStyle++; if (qaStyle > 3) qaStyle = 0;` (`:995-999`):
        // stored 3 and 4 both wrap to 0 (the old `% 4` left 4 -> 1).
        s.quality = 3;
        advance_cycle(&mut s, Cycle::Quality);
        assert_eq!(s.quality, 0);
        s.quality = 4;
        advance_cycle(&mut s, Cycle::Quality);
        assert_eq!(s.quality, 0, "stored 4 -> ++ -> 5 > 3 -> 0");

        // The three boolean cycles are two-state rows.
        s.smart_blocks = true;
        advance_cycle(&mut s, Cycle::SmartBlocks);
        assert!(!s.smart_blocks);
        s.smart_cursor_toggle = true;
        advance_cycle(&mut s, Cycle::SmartCursorMode);
        assert!(!s.smart_cursor_toggle);
        s.smart_axe_first = false;
        advance_cycle(&mut s, Cycle::SmartCursorPriority);
        assert!(s.smart_axe_first);
    }

    /// The cycle labels follow their state — `Lang.menu[247 + FrameSkipMode]`
    /// (`:972`), `[59 + qaStyle]` (`:990`) and the two-state pairs.
    #[test]
    fn the_cycle_labels_follow_their_state() {
        // The active culture is global state the sibling tests flip mid-run;
        // hold the guard the lang module's tests use and pin English, so the
        // culture branches inside these helpers stay deterministic.
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(GameCulture::English);
        let mut s = Settings::default();
        for mode in 0..3u8 {
            s.frame_skip = mode;
            assert_eq!(
                cycle_label(&s, Cycle::FrameSkip),
                crate::lang::menu(247 + mode as usize)
            );
        }
        for qa in 0..4i32 {
            s.quality = qa;
            assert_eq!(
                cycle_label(&s, Cycle::Quality),
                crate::lang::menu(59 + qa as usize)
            );
        }
        // c2495 — the C# indexes are unchecked (`:714`, `:990`): stored 3
        // reads `menu[127]`, 4 reads `menu[63]`, and -1 reads `menu[123]` /
        // `menu[58]` instead of clamping or casting to usize.
        s.event_progress = 3;
        assert_eq!(
            cycle_label(&s, Cycle::EventProgress),
            format!("{} {}", crate::lang::menu(123), crate::lang::menu(127))
        );
        s.event_progress = -1;
        assert_eq!(
            cycle_label(&s, Cycle::EventProgress),
            format!("{} {}", crate::lang::menu(123), crate::lang::menu(123))
        );
        s.quality = 4;
        assert_eq!(cycle_label(&s, Cycle::Quality), crate::lang::menu(63));
        s.quality = -1;
        assert_eq!(cycle_label(&s, Cycle::Quality), crate::lang::menu(58));
        for mode in 0..4u8 {
            s.light_mode = mode;
            // `"UI.LightMode_" + Lighting.Mode` — the enum name, not the
            // ordinal (`:981`, `LightMode.cs:3-9`).
            assert_eq!(
                cycle_label(&s, Cycle::LightMode),
                crate::lang::text(&format!(
                    "UI.LightMode_{}",
                    tr_core::lighting::LightMode::ALL[mode as usize].label()
                ))
            );
        }
        s.smart_axes_labels();
    }

    impl Settings {
        /// The three smart-cursor label states, asserted through the public
        /// accessor so the test stays a black box.
        fn smart_axes_labels(&mut self) {
            self.smart_blocks = true;
            assert_eq!(
                cycle_label(self, Cycle::SmartBlocks),
                crate::lang::menu(215)
            );
            self.smart_blocks = false;
            assert_eq!(
                cycle_label(self, Cycle::SmartBlocks),
                crate::lang::menu(216)
            );
            self.smart_cursor_toggle = true;
            assert_eq!(
                cycle_label(self, Cycle::SmartCursorMode),
                crate::lang::menu(121)
            );
            self.smart_cursor_toggle = false;
            assert_eq!(
                cycle_label(self, Cycle::SmartCursorMode),
                crate::lang::menu(122)
            );
            self.smart_axe_first = false;
            assert_eq!(
                cycle_label(self, Cycle::SmartCursorPriority),
                crate::lang::menu(213)
            );
            self.smart_axe_first = true;
            assert_eq!(
                cycle_label(self, Cycle::SmartCursorPriority),
                crate::lang::menu(214)
            );
        }
    }

    /// A bar row's label carries the percentage the C# concatenates (`:418`).
    #[test]
    fn the_bar_labels_carry_the_percentage() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(GameCulture::English);
        let mut s = Settings::default();
        s.music_volume = 0.42;
        let row = &page(0)[1];
        assert_eq!(row.act, RowAct::Bar(Bar::Music));
        let label = row_label(row, &s, DisplayState::default(), &Lookups::default());
        assert!(label.ends_with(" 42%"), "{label}");
        assert!(label.starts_with(&crate::lang::menu(99)));
        // The zoom row is the `GameUI.GameZoom` template with its two args —
        // the **target percent** (`:525`), not the bar's `- 1f` fraction.
        s.zoom = 1.5;
        let zoom = &page(0)[6];
        assert_eq!(zoom.act, RowAct::Bar(Bar::Zoom));
        let label = row_label(zoom, &s, DisplayState::default(), &Lookups::default());
        assert!(
            label.contains("150") && !label.contains(" 50%"),
            "the zoom label is `round(zoom * 100)`, not `round((zoom - 1) * 100)`: {label}"
        );
        // ... while the bar's own fraction is still `zoom - 1` (`:540`).
        assert_eq!(bar_value(&s, Bar::Zoom), 0.5);
    }

    /// c2496 (a04-131) — the zoom row's live readout is
    /// `Main.GameViewMatrix.Zoom.X` (`IngameOptions.cs:525`), which
    /// `Main.cs:63694-63704` sets to `ForcedMinimumZoom * Clamp(GameZoomTarget,
    /// 1f, 2f)` — [`App::render_zoom`] — not the bare target `App.zoom`.
    #[test]
    fn c2496_live_zoom_readout_is_the_view_matrix_zoom() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(GameCulture::English);
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.zoom = 1.5;
        // 2560x1440: `ForcedMinimumZoom = 2560 / 1920 = 4/3`
        // (`Main.cs:63694-63696`), so the matrix zoom is `4/3 * 1.5 = 2.0`.
        let live = app.render_zoom(Vec2::new(2560.0, 1440.0));
        assert!(
            (live - 2.0).abs() < 1e-5,
            "ForcedMinimumZoom 4/3 * 1.5 = 2.0, not the bare 1.5: {live}"
        );
        assert!(
            live > app.zoom + 0.1,
            "above 1920x1200 the matrix zoom differs from the target"
        );
        // At or under the 1920x1200 design size the floor is 1 and the
        // readout equals the target zoom.
        let at_design = app.render_zoom(Vec2::new(1920.0, 1200.0));
        assert!((at_design - 1.5).abs() < 1e-6);
        // The label prints the target and the sampled live matrix zoom
        // (`Math.Round(GameZoomTarget * 100f), Math.Round(Zoom.X * 100f)`).
        let mut s = Settings::default();
        s.zoom = app.zoom;
        let live_row = RowLive {
            zoom_applied: Some(live),
            ..RowLive::default()
        };
        let label = row_label_live(
            &page(0)[6],
            &s,
            DisplayState::default(),
            &Lookups::default(),
            live_row,
        );
        assert!(
            label.contains("150") && label.contains("200"),
            "the target percent is 150 and the live one is 200: {label}"
        );
    }

    /// A category click resets the right scales, the C#'s `:319-325`.
    #[test]
    fn a_category_change_resets_the_right_scales() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(GameCulture::English);
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.ingame_options.open = true;
        app.ingame_options.category = 0;
        app.ingame_options.right_scale[3] = 1.0;
        let screen = Vec2::new(1600.0, 900.0);
        // The Interface row (`LEFT_ROWS[1]`, `Lang.menu[210]`).
        let r = left_row_rect(screen, &app.lookups, 1, LEFT_SCALE_MIN);
        let mouse = Vec2::new(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        assert!(click(&mut app, screen, mouse), "the category row consumes");
        assert_eq!(app.ingame_options.category, 1);
        assert_eq!(
            app.ingame_options.right_scale[3], 0.0,
            "the click arm reset every right scale (`:319-325`)"
        );
    }

    /// Every row of every page sits inside the panel's padded rect — the
    /// columns must not spill out of the 670x480 box (`:140-143`).
    #[test]
    fn every_row_sits_inside_the_panel() {
        // The active culture is global state the sibling tests flip mid-run;
        // hold the guard the lang module's tests use and pin English, so the
        // culture branches inside these helpers stay deterministic.
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(GameCulture::English);
        let screen = Vec2::new(1920.0, 1080.0);
        let o = panel_origin(screen);
        let (top, bottom) = (o[1], o[1] + PANEL_H);
        for i in 0..LEFT_SLOTS {
            let a = left_row_anchor(screen, i);
            assert!(a[1] > top && a[1] < bottom, "left row {i} at y {}", a[1]);
        }
        for cat in 0..4u8 {
            for i in 0..page(cat).len() {
                let a = right_row_anchor(screen, cat, i);
                assert!(
                    a[1] > top && a[1] < bottom,
                    "category {cat} row {i} at y {} leaves the panel",
                    a[1]
                );
            }
        }
    }

    /// Every row of every page resolves a non-empty label except the explicit
    /// `""` spacers (a `Header` row with a `Blank` label) and the colour bars
    /// (the C# draws them with blank labels — the bars carry the meaning,
    /// `:1106-1383` etc.), so no page draws a blank *setting* line.
    #[test]
    fn every_row_resolves_a_label() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(GameCulture::English);
        let s = Settings::default();
        for cat in 0..4u8 {
            for (i, row) in page(cat).iter().enumerate() {
                let label = row_label(row, &s, DisplayState::default(), &Lookups::default());
                let spacer = row.label == Label::Blank && matches!(row.act, RowAct::Header);
                let color_bar = matches!(row.act, RowAct::ColorBar(_));
                if spacer || color_bar {
                    assert!(label.is_empty(), "cat {cat} row {i} is a spacer/colour bar");
                } else {
                    assert!(!label.is_empty(), "cat {cat} row {i} must have a label");
                }
            }
        }
    }

    /// The `General` page's three formerly parked rows: the doors, hover and
    /// autofire preferences carry the vanilla keys (`IngameOptions.cs:656-696`)
    /// instead of a raw `UI.DoorOpeningPreference`, which the language files
    /// do not have and which therefore drew as the key itself. Smart Doors is
    /// live again: the runtime consumer (`world_sim/door_helper.rs`) is
    /// ported, so the press cycles `settings.smart_doors` as vanilla does.
    #[test]
    fn the_general_preferences_are_localised_and_clickable() {
        // The active culture is global state the sibling tests flip mid-run;
        // hold the guard the lang module's tests use and pin English, so the
        // culture branches inside these helpers stay deterministic.
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(GameCulture::English);
        let mut s = Settings::default();
        let rows = page(0);
        // `DoorOpeningHelper.cs:216`: the preference's default is
        // `EnabledForEverything` (`Main.cs:4802` keeps it when the key is
        // absent); `IngameOptions.cs:656-668`. The row cycles as vanilla and
        // `world_sim/door_helper.rs` consumes `settings.smart_doors`.
        assert_eq!(
            row_label(&rows[14], &s, DisplayState::default(), &Lookups::default()),
            crate::lang::text("UI.SmartDoorsEnabled")
        );
        assert_eq!(s.smart_doors, 2, "a fresh config is EnabledForEverything");
        assert!(!row_inert(&rows[14]), "Smart Doors row is live");
        {
            let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
            app.ingame_options.open = true;
            app.ingame_options.category = 0;
            app.ingame_options.right_scale = [1.0; 20];
            let screen = Vec2::new(1600.0, 900.0);
            let r = right_row_rect(
                screen,
                &app.lookups,
                &app.settings,
                app.ingame_options.display,
                0,
                14,
                1.0,
            );
            let mouse = Vec2::new(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
            assert!(click(&mut app, screen, mouse), "the row consumes the press");
            assert_eq!(
                app.settings.smart_doors, 1,
                "EnabledForEverything -> EnabledForGamepadOnly (DoorOpeningHelper.cs:269-271)"
            );
        }
        // `IngameOptions.cs:670-687`: Hold <-> Click.
        assert_eq!(
            row_label(&rows[15], &s, DisplayState::default(), &Lookups::default()),
            crate::lang::text("UI.HoverControlSettingIsHold")
        );
        advance_cycle(&mut s, Cycle::HoverControl);
        assert_eq!(
            row_label(&rows[15], &s, DisplayState::default(), &Lookups::default()),
            crate::lang::text("UI.HoverControlSettingIsClick")
        );
        // `IngameOptions.cs:688-696`: the autofire toggle.
        assert_eq!(
            row_label(&rows[16], &s, DisplayState::default(), &Lookups::default()),
            crate::lang::text("UI.AutoReuseAllOff")
        );
        flip_toggle(&mut s, Toggle::AutoReuseAll);
        assert_eq!(
            row_label(&rows[16], &s, DisplayState::default(), &Lookups::default()),
            crate::lang::text("UI.AutoReuseAllOn")
        );
        // None of the three is a raw, unresolvable key.
        for i in [14usize, 15, 16] {
            let l = row_label(&rows[i], &s, DisplayState::default(), &Lookups::default());
            assert!(!l.starts_with("UI."), "row {i} still draws a bare key: {l}");
        }
    }

    // -----------------------------------------------------------------------
    // The layout pass against the C# constants (fix/settings-menu-layout).
    // -----------------------------------------------------------------------

    /// The left column's eight row anchors: `vector4 + vector5 * (1 + i)`
    /// (`IngameOptions.cs:191-192`, `:1496`) with `vector5.Y = 380/8 = 47.5`.
    /// At 1600x900 the panel origin is `(465, 210)`, the anchor
    /// `(465 + 167.5, 210 + 50) = (632.5, 260)`; row 0 sits at 307.5 and the
    /// last row (Save & Exit) at `260 + 8 * 47.5 = 640`, inside the panel's
    /// `210..690` span.
    #[test]
    fn the_left_row_anchors_are_the_c_sharp_pitch_times_one_plus_i() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(GameCulture::English);
        let screen = Vec2::new(1600.0, 900.0);
        assert_eq!(left_anchor(screen), [632.5, 260.0]);
        for i in 0..LEFT_SLOTS {
            let a = left_row_anchor(screen, i);
            assert_eq!(a[0], 632.5, "row {i} shares the column x");
            assert!(
                (a[1] - (260.0 + 47.5 * (1 + i) as f32)).abs() < 1e-4,
                "row {i} at y {}",
                a[1]
            );
        }
        // The last row stays inside the panel (`:125-129`).
        assert!(left_row_anchor(screen, 7)[1] < 210.0 + PANEL_H);
    }

    /// The left hit box is the measured DeathText string centred on the anchor
    /// (`DrawLeftSide`, `:1497`), not a box starting at the anchor: with the
    /// bitmap fallback's 7 px advance, "General" at scale 0.7 measures
    /// `7 * 7 * 0.7 = 34.3` wide, so the box spans `632.5 ± 17` — the mouse
    /// **left** of the anchor hits the row too.
    #[test]
    fn the_left_hit_box_is_centred_on_the_anchor() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(GameCulture::English);
        let lookups = Lookups::default();
        let screen = Vec2::new(1600.0, 900.0);
        let r = left_row_rect(screen, &lookups, 0, LEFT_SCALE_MIN);
        let a = left_row_anchor(screen, 0);
        // The box straddles the anchor x.
        assert!(r[0] < a[0], "the box starts left of the anchor");
        assert!(r[0] + r[2] > a[0], "and ends right of it");
        // A click on the left half of the label reaches the row.
        assert!(contains(Vec2::new(a[0] - 5.0, a[1]), r));
        assert!(contains(Vec2::new(a[0] + 5.0, a[1]), r));
    }

    /// Every right row's anchor: `vector6 + vector7 * (1 + i)` (`:371-372`,
    /// `:1517`) with the per-category pitch (`num13 + 1` divisor, the video
    /// `-2f`) and the bar rows' 70 px left shift (`vector6.X -= num`).
    #[test]
    fn the_right_row_anchors_follow_the_per_category_pitch() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(GameCulture::English);
        let screen = Vec2::new(1600.0, 900.0);
        let o = panel_origin(screen);
        let anchor_x = o[0] + PANEL_W * 0.75;
        let anchor_y = o[1] + 50.0;
        for cat in 0..4u8 {
            let pitch = right_pitch(cat);
            for i in 0..page(cat).len() {
                let a = right_row_anchor(screen, cat, i);
                let bar = matches!(page(cat)[i].act, RowAct::Bar(_) | RowAct::ColorBar(_));
                let want_x = anchor_x - if bar { BAR_SHIFT } else { 0.0 };
                assert!(
                    (a[0] - want_x).abs() < 1e-4,
                    "cat {cat} row {i} x {} (want {want_x})",
                    a[0]
                );
                assert!(
                    (a[1] - (anchor_y + pitch * (1 + i) as f32)).abs() < 1e-4,
                    "cat {cat} row {i} y {}",
                    a[1]
                );
            }
        }
        // The C# divisors: General 17+1, Interface 14+1, Video 14+1 (minus the
        // 2f nudge), Controls 15+1 (`num13` at `:326-354`, `:372-376`).
        assert!((right_pitch(0) - 420.0 / 18.0).abs() < 1e-4);
        assert!((right_pitch(1) - 420.0 / 15.0).abs() < 1e-4);
        assert!((right_pitch(2) - 26.0).abs() < 1e-4);
        assert!((right_pitch(3) - 420.0 / 16.0).abs() < 1e-4);
    }

    /// K3-1: a bar row's label is **drawn** at `right_row_anchor`'s 70 px
    /// shifted X, so its hover/click box must be measured at that same
    /// anchor (`IngameOptions.cs:1519`). Measuring at the un-shifted
    /// `right_anchor` left every bar label un-hoverable where it is drawn and
    /// lit/locked the row 70 px to its right.
    #[test]
    fn the_bar_rows_hover_box_follows_the_drawn_label() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(GameCulture::English);
        let screen = Vec2::new(1600.0, 900.0);
        let lookups = Lookups::default();
        let settings = Settings::default();
        let display = DisplayState::default();
        // General row 1 is the Music value bar.
        assert_eq!(page(0)[1].act, RowAct::Bar(Bar::Music));
        let a = right_row_anchor(screen, 0, 1);
        let r = right_row_rect(screen, &lookups, &settings, display, 0, 1, 1.0);
        // Centred on the drawn anchor (the C# truncates the rect to ints).
        assert!(
            (r[0] + r[2] * 0.5 - a[0]).abs() <= 1.0,
            "hover box x {:?} is not on the drawn anchor {}",
            r,
            a[0]
        );
        assert!(
            (r[1] + r[3] * 0.5 - a[1]).abs() <= 1.0,
            "hover box y {:?} is not on the drawn anchor {}",
            r,
            a[1]
        );
        // That anchor is the bar-shifted one; the old box was 70 px right.
        let unshifted = right_anchor(screen, 0)[0];
        assert!((unshifted - a[0] - BAR_SHIFT).abs() < 1e-4);
        assert!(
            (r[0] + r[2] * 0.5 - unshifted).abs() > 60.0,
            "the box must not sit at the un-shifted anchor"
        );
    }

    /// The bar geometry: the track's right edge is
    /// `vector3.X + vector2.X - num4/2 - 20` (`:427`), the centre is the row
    /// anchor's Y minus the `valuePosition.Y -= 3f` (`:428`), and the drawn
    /// rect is the 0.75-scaled ColorBar (`:126`, `:1571-1574`): 133x12 with
    /// the int truncations.
    #[test]
    fn the_value_bar_geometry_is_the_c_sharp_scaled_track() {
        // `color_bar_right_x` shifts 60 px in English but 126 in the long
        // cultures (`:127`/`:1098`) — the 1045-vs-979 flake. Hold the lang test lock
        // (once) and pin English so a sibling's culture flip cannot race it.
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(GameCulture::English);
        let screen = Vec2::new(1600.0, 900.0);
        // 465 + 670 - 10 - 20 = 1105.
        assert_eq!(bar_right_x(screen), 1105.0);
        // General row 1 (music): anchor y = 260 + 23.333.. * 2 = 306.666..,
        // centre = 303.666...
        let cy = bar_center_y(screen, 0, 1);
        assert!((cy - (right_row_anchor(screen, 0, 1)[1] - 3.0)).abs() < 1e-6);
        let (rect, hit) = sliders::value_bar_rects_at(bar_right_x(screen), cy, BAR_SCALE);
        // 178 * 0.75 = 133.5 -> 133; 16 * 0.75 = 12.
        assert_eq!(rect[2], 133.0);
        assert_eq!(rect[3], 12.0);
        assert_eq!(rect[0], 1105.0 - 133.0);
        // Inflate((int)(-5 * 0.75), 0) = Inflate(-3, 0).
        assert_eq!(hit[0], rect[0] + 3.0);
        assert_eq!(hit[2], rect[2] - 6.0);
        // The colour bars sit a further 60 px left (`num2 = 60f`, `:1089`).
        assert_eq!(color_bar_right_x(screen), 1105.0 - 60.0);
    }

    /// The per-row draw scales: zoom 0.85 (`:530`), UI scale 0.75 (`:572`),
    /// map scale 0.85 (`:779`), the lock-on/smart rows 0.9 (`:1386-1399`).
    #[test]
    fn the_row_draw_scales_are_the_c_sharp_multipliers() {
        assert_eq!(row_draw_scale(0, 6), 0.85);
        assert_eq!(row_draw_scale(0, 7), 0.75);
        assert_eq!(row_draw_scale(1, 7), 0.85);
        assert_eq!(row_draw_scale(3, 11), 0.9);
        assert_eq!(row_draw_scale(3, 12), 0.9);
        assert_eq!(row_draw_scale(3, 14), 0.9);
        assert_eq!(row_draw_scale(0, 1), 1.0);
        assert_eq!(row_draw_scale(2, 4), 1.0);
    }

    /// The Interface page's formerly-parked rows are live: the map-frame
    /// cycle, the map-scale bar, the health-style cycle, the portrait cycle
    /// and the hover-text-boxes toggle (`:763-855`).
    #[test]
    fn the_interface_page_rows_are_wired() {
        let rows = page(1);
        assert_eq!(rows[6].act, RowAct::Cycle(Cycle::MinimapFrame));
        assert_eq!(rows[7].act, RowAct::Bar(Bar::MapScale));
        assert_eq!(rows[8].act, RowAct::Cycle(Cycle::ResourceSets));
        assert_eq!(rows[9].act, RowAct::Cycle(Cycle::PortraitPreference));
        assert_eq!(rows[10].act, RowAct::Toggle(Toggle::BossBarText));
        assert_eq!(rows[11].act, RowAct::Toggle(Toggle::OpaqueTooltipBox));
        // The Controls page: three cursor HSL bars, four border HSLA bars,
        // the lock-on row and the three smart rows (`:1075-1407`).
        let rows = page(3);
        assert_eq!(rows[1].act, RowAct::ColorBar(ColorBar::MouseHue));
        assert_eq!(rows[2].act, RowAct::ColorBar(ColorBar::MouseSat));
        assert_eq!(rows[3].act, RowAct::ColorBar(ColorBar::MouseLum));
        assert_eq!(rows[6].act, RowAct::ColorBar(ColorBar::BorderHue));
        assert_eq!(rows[9].act, RowAct::ColorBar(ColorBar::BorderAlpha));
        assert_eq!(rows[11].act, RowAct::Cycle(Cycle::LockOnPriority));
        assert_eq!(rows[12].act, RowAct::Cycle(Cycle::SmartBlocks));
        // The video page's window-mode/resolution pair is live now (`:899-934`).
        assert_eq!(page(2)[0].act, RowAct::Display(DisplayRow::Fullscreen));
        assert_eq!(page(2)[1].act, RowAct::Display(DisplayRow::Resolution));
    }

    /// The map-scale bar rides the C# slider's 0.5..1.0 range
    /// (`(MapScale - 0.5f) / 0.5f`, `:789`; `MapScale = x * 0.5f + 0.5f`,
    /// `:795`).
    #[test]
    fn the_map_scale_bar_round_trips() {
        let mut s = Settings::default();
        set_bar_value(&mut s, Bar::MapScale, 0.5);
        assert!((s.map_scale - 0.75).abs() < 1e-6);
        assert!((bar_value(&s, Bar::MapScale) - 0.5).abs() < 1e-6);
        set_bar_value(&mut s, Bar::MapScale, 0.0);
        assert!((s.map_scale - 0.5).abs() < 1e-6);
        set_bar_value(&mut s, Bar::MapScale, 1.0);
        assert!((s.map_scale - 1.0).abs() < 1e-6);
    }

    /// The colour bars edit the stored colour's HSL channels and recompose
    /// through `SetHSL`/`GetColor` (`:1219-1220`, `:1379-1381`); the cursor's
    /// luminance is floored at 0.15 (`:1189-1190`, `:1215-1217`) and its alpha
    /// stays 255, the border's alpha rides its own bar (`:1350-1355`).
    #[test]
    fn the_colour_bars_edit_the_hsl_channels() {
        let mut s = Settings::default();
        // Writing a channel and reading it back returns the same float
        // fraction: the bars now ride the `ColorSlidersSet` state, so only the
        // stored bytes (`GetColor`) quantise, not the bar read.
        for bar in [
            ColorBar::MouseHue,
            ColorBar::MouseSat,
            ColorBar::MouseLum,
            ColorBar::BorderHue,
            ColorBar::BorderSat,
            ColorBar::BorderLum,
            ColorBar::BorderAlpha,
        ] {
            let before = color_bar_value(&s, bar);
            set_color_bar_value(&mut s, bar, before);
            let after = color_bar_value(&s, bar);
            assert!(
                (after - before).abs() < 0.02,
                "{bar:?}: {before} -> {after} (the byte quantisation)"
            );
        }
        // The cursor alpha never moves off 255.
        set_color_bar_value(&mut s, ColorBar::MouseHue, 0.6);
        assert_eq!(s.mouse_color[3], 255);
        // The cursor luminance floor: a 0 write lands at L = 0.15, which the
        // bar reads back as 0 (the float stays 0.15 — no byte round trip);
        // the stored colour quantises to grey 38 (`(byte)(0.15 * 255f)`).
        // A direct byte assignment is re-seeded first, like `LoadSettings`
        // (`Main.cs:4892-4894`) — the float state is the bars' source.
        s.mouse_color = [128, 128, 128, 255];
        s.reseed_color_sliders();
        set_color_bar_value(&mut s, ColorBar::MouseLum, 0.0);
        assert!(color_bar_value(&s, ColorBar::MouseLum) < 0.01);
        assert!(
            s.mouse_color.iter().take(3).all(|&c| c == 38),
            "L = 0.15 -> grey 38"
        );
        // The border alpha truncates `(byte)(x * 255f)`.
        set_color_bar_value(&mut s, ColorBar::BorderAlpha, 0.5);
        assert_eq!(s.mouse_border_color[3], 127);
        // A Hue write over a dark loaded colour still lands on the 0.15 floor,
        // like the per-frame `SetHSL` + `GetColor` (`:1215-1220`).
        s.mouse_color = [1, 0, 0, 255];
        s.reseed_color_sliders();
        set_color_bar_value(&mut s, ColorBar::MouseHue, 0.3);
        assert!(
            s.color_slider_value(false, ColorSliderChannel::Luminance) >= 0.15,
            "Hue write keeps the luminance floor"
        );
        // The unconditional per-frame floor (Controls page, `update`) lifts a
        // loaded dark colour even without any bar write.
        s.mouse_color = [1, 0, 0, 255];
        s.reseed_color_sliders();
        enforce_cursor_luminance_floor(&mut s);
        assert!(s.color_slider_value(false, ColorSliderChannel::Luminance) >= 0.15);
        assert_eq!(s.mouse_color[3], 255, "cursor alpha stays 255");
    }

    /// A gradual drag keeps its float channel: the bars read the
    /// `ColorSlidersSet` state (`IngameOptions.cs:1100`, `SetHSL` `:1219`), so
    /// editing one channel never re-derives the others from the quantised
    /// bytes. The bytes still follow for `SaveSettings`.
    #[test]
    fn the_colour_bars_keep_the_float_channel_across_drags() {
        let mut s = Settings::default();
        let hue = 0.123_456_79;
        set_color_bar_value(&mut s, ColorBar::MouseHue, hue);
        assert_eq!(color_bar_value(&s, ColorBar::MouseHue), hue);
        // A second drag of another channel keeps the first one's float value.
        set_color_bar_value(&mut s, ColorBar::MouseSat, 0.4);
        assert_eq!(color_bar_value(&s, ColorBar::MouseHue), hue);
        assert_eq!(color_bar_value(&s, ColorBar::MouseSat), 0.4);
        // The persisted bytes still move (`GetColor` truncation):
        // `Main.cs:4436-4441` saves R/G/B only, alpha stays 255.
        assert_eq!(s.mouse_color[3], 255);
        let (h, sat, _l) = crate::ui::color::rgb_to_hsl(s.mouse_color);
        assert!((h - f64::from(hue)).abs() < 0.02, "bytes track the drag: {h}");
        assert!((sat - 0.4).abs() < 0.02, "{sat} is the dragged saturation");
        // Border alpha: float read, truncated byte.
        set_color_bar_value(&mut s, ColorBar::BorderAlpha, 0.5);
        assert_eq!(color_bar_value(&s, ColorBar::BorderAlpha), 0.5);
        assert_eq!(s.mouse_border_color[3], 127);
        // Re-seeding (a load / an external byte write) picks the bytes back up.
        s.mouse_border_color = [64, 64, 64, 64];
        s.reseed_color_sliders();
        assert!(color_bar_value(&s, ColorBar::BorderAlpha) < 0.26);
        assert!(color_bar_value(&s, ColorBar::BorderAlpha) > 0.24);
    }

    /// The bar gradients draw from the float `ColorSlidersSet` HSL vector
    /// (`IngameOptions.cs:1100`, `:1225` → `DelegateMethods.v3_1`), not from
    /// `rgb_to_hsl` on the persisted bytes.
    #[test]
    fn the_colour_bar_gradients_use_the_float_slider_hsl() {
        let mut s = Settings::default();
        set_color_bar_value(&mut s, ColorBar::MouseHue, 0.3);
        // Saturation zero quantises the bytes to grey, so `rgb_to_hsl` would
        // lose the hue; the float set keeps it for the S/L gradients.
        set_color_bar_value(&mut s, ColorBar::MouseSat, 0.0);
        let h = f64::from(s.color_slider_value(false, ColorSliderChannel::Hue));
        let sat = f64::from(s.color_slider_value(false, ColorSliderChannel::Saturation));
        let l = f64::from(s.color_slider_value(false, ColorSliderChannel::Luminance));
        assert_eq!(
            color_bar_lerp(&s, ColorBar::MouseSat)(0.5),
            crate::ui::color::hsl_to_rgb(h, 0.5, l, 255)
        );
        assert_eq!(
            color_bar_lerp(&s, ColorBar::MouseLum)(0.25),
            crate::ui::color::hsl_to_rgb(
                h,
                sat,
                f64::from(0.15f32 + 0.85f32 * 0.25),
                255
            )
        );
        // Border bars read the border set (`:1225`), not the cursor one.
        set_color_bar_value(&mut s, ColorBar::BorderHue, 0.7);
        set_color_bar_value(&mut s, ColorBar::BorderSat, 0.4);
        set_color_bar_value(&mut s, ColorBar::BorderLum, 0.35);
        let bh = f64::from(s.color_slider_value(true, ColorSliderChannel::Hue));
        let bs = f64::from(s.color_slider_value(true, ColorSliderChannel::Saturation));
        let bl = f64::from(s.color_slider_value(true, ColorSliderChannel::Luminance));
        assert_eq!(
            color_bar_lerp(&s, ColorBar::BorderSat)(0.75),
            crate::ui::color::hsl_to_rgb(bh, 0.75, bl, 255)
        );
        assert_eq!(
            color_bar_lerp(&s, ColorBar::BorderAlpha)(1.0),
            crate::ui::color::hsl_to_rgb(bh, bs, bl, 255)
        );
    }

    /// The newly-wired cycles walk their C# ladders: the minimap frame and
    /// the resource set run **backwards** through the registration order
    /// (`DataStructures/SelectionHolder.cs:49-66`), the portrait walks forwards
    /// (`Main.cs:41367-41386`) and the lock-on mode skips FocusTarget on the
    /// wrap (`LockOnHelper.cs:103-117`).
    #[test]
    fn the_new_cycles_walk_their_c_sharp_ladders() {
        let mut s = Settings::default();
        s.minimap_frame = "Default".into();
        advance_cycle(&mut s, Cycle::MinimapFrame);
        assert_eq!(
            s.minimap_frame, "Valkyrie",
            "the first option wraps to the last"
        );
        advance_cycle(&mut s, Cycle::MinimapFrame);
        assert_eq!(s.minimap_frame, "Retro");
        s.resource_sets = "Default".into();
        advance_cycle(&mut s, Cycle::ResourceSets);
        assert_eq!(s.resource_sets, "New", "the backwards walk");
        s.portrait_preference = 3;
        advance_cycle(&mut s, Cycle::PortraitPreference);
        assert_eq!(s.portrait_preference, 0, "Disabled -> Detailed");
        s.portrait_preference = 9;
        advance_cycle(&mut s, Cycle::PortraitPreference);
        assert_eq!(
            s.portrait_preference, 9,
            "out-of-range stays unchanged (C# switch has no default)"
        );
        s.smart_doors = 2;
        advance_cycle(&mut s, Cycle::SmartDoors);
        assert_eq!(s.smart_doors, 1, "EnabledForEverything -> GamepadOnly");
        advance_cycle(&mut s, Cycle::SmartDoors);
        assert_eq!(s.smart_doors, 0, "GamepadOnly -> Disabled");
        advance_cycle(&mut s, Cycle::SmartDoors);
        assert_eq!(s.smart_doors, 2, "Disabled -> EnabledForEverything");
        s.smart_doors = 9;
        advance_cycle(&mut s, Cycle::SmartDoors);
        assert_eq!(
            s.smart_doors, 9,
            "unknown preference stays unchanged (C# switch has no default)"
        );
        s.lock_on_priority = 2;
        advance_cycle(&mut s, Cycle::LockOnPriority);
        assert_eq!(
            s.lock_on_priority, 1,
            "ThreeDS -> TargetClosest, not FocusTarget"
        );
        s.lock_on_priority = 0;
        advance_cycle(&mut s, Cycle::LockOnPriority);
        assert_eq!(s.lock_on_priority, 1);
    }

    /// The Keybinds row opens the real `UIManageControls` panel
    /// (`IngameOptions.cs:265-273` → `IngameFancyUI.OpenKeybinds` →
    /// `ManageControlsMenu`). Deliberate deviation (docs/ANALYSIS.md, "The
    /// in-game options window" item 4): the C# closes the options window
    /// first, but the port has no retained `UIState` stack so the options
    /// window keeps hosting the panel; the in-game container style is
    /// selected (`:694-705`) and the panel's Back (`GoBackClick`, `:937-941`)
    /// returns to gameplay.
    #[test]
    fn the_keybinds_row_opens_the_manage_controls_panel() {
        // `left_row_rect` measures the localized label — hold the lang test
        // lock (once) and pin English.
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(GameCulture::English);
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.ingame_options.open = true;
        let screen = Vec2::new(1600.0, 900.0);
        let r = left_row_rect(screen, &app.lookups, 4, LEFT_SCALE_MIN);
        let mouse = Vec2::new(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        assert!(click(&mut app, screen, mouse));
        assert!(app.ingame_options.open, "the panel stays hosted");
        assert!(
            app.ingame_options.controls_open,
            "`IngameFancyUI.OpenKeybinds()`"
        );
        assert!(
            app.menu.is_none(),
            "the legacy menuMode 27 page is not used"
        );
        // `OnActivate(false)` = the in-game container (`:694-705`).
        assert_eq!(
            app.ingame_options.controls.outer_top,
            crate::ui::uistate::Style::px(120.0)
        );
        // The panel's Back closes the fancy UI (`GoBackClick`, `:937-941`).
        let l = crate::ui::manage_controls::layout(screen, &app.ingame_options.controls);
        let mouse = Vec2::new(l.back[0] + l.back[2] / 2.0, l.back[1] + l.back[3] / 2.0);
        assert!(click(&mut app, screen, mouse));
        assert!(!app.ingame_options.open);
        assert!(!app.ingame_options.controls_open);
    }

    /// A toggle click flips the setting **and** applies it — the renderer
    /// reads `App.light_mode`/`App.zoom`, not the settings clone, so the
    /// options window must run `apply_settings` like the menu's close does.
    #[test]
    fn a_toggle_click_applies_the_setting_to_the_app() {
        // `right_row_rect` measures the localized label — hold the lang test
        // lock (once) and pin English.
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(GameCulture::English);
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.ingame_options.open = true;
        app.ingame_options.category = 2; // Video
        let screen = Vec2::new(1600.0, 900.0);
        // Row 4 is the lighting-mode cycle; seed a known scale so the
        // measured box is deterministic.
        app.ingame_options.right_scale = [1.0; 20];
        let before = app.settings.light_mode;
        let r = right_row_rect(
            screen,
            &app.lookups,
            &app.settings,
            app.ingame_options.display,
            2,
            4,
            1.0,
        );
        let mouse = Vec2::new(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        assert!(
            click(&mut app, screen, mouse),
            "the lighting row takes the click"
        );
        assert_eq!(app.settings.light_mode, (before + 1) % 4);
        assert_eq!(
            app.light_mode,
            tr_core::lighting::LightMode::ALL[app.settings.light_mode as usize],
            "apply_settings ran — the live light mode follows"
        );
    }

    // -----------------------------------------------------------------------
    // The Video page's live display rows (F16) + the long-culture wrap (F19)
    // -----------------------------------------------------------------------

    /// `IngameOptions.cs:902-910`: the fullscreen row is
    /// `Main.graphics.IsFullScreen ? Lang.menu[49] : Lang.menu[50]`, and the
    /// resolution row is `Lang.menu[51] + ": " + PendingResolutionWidth + "x" +
    /// PendingResolutionHeight` (`:911`).
    #[test]
    fn the_video_display_rows_name_the_live_window() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(GameCulture::English);
        let lookups = Lookups::default();
        let s = Settings::default();
        let mut d = DisplayState::default();
        assert!(!d.fullscreen);
        assert_eq!(
            row_label(&page(2)[0], &s, d, &lookups),
            crate::lang::menu(50),
            "windowed reads `Go Fullscreen`"
        );
        d.fullscreen = true;
        assert_eq!(
            row_label(&page(2)[0], &s, d, &lookups),
            crate::lang::menu(49),
            "fullscreen reads `Go Windowed`"
        );
        d.width = 1920;
        d.height = 1080;
        assert_eq!(
            row_label(&page(2)[1], &s, d, &lookups),
            format!("{}: 1920x1080", crate::lang::menu(51))
        );
        // The borderless backend reads the later Settings menu's keys
        // (`Main.cs:51567`): `Lang.menu[245]` on, `[246]` off.
        d.borderless = false;
        assert_eq!(
            row_label(
                &Row {
                    label: Label::Blank,
                    act: RowAct::Display(DisplayRow::Borderless)
                },
                &s,
                d,
                &lookups
            ),
            crate::lang::menu(246)
        );
        d.borderless = true;
        assert_eq!(
            row_label(
                &Row {
                    label: Label::Blank,
                    act: RowAct::Display(DisplayRow::Borderless)
                },
                &s,
                d,
                &lookups
            ),
            crate::lang::menu(245)
        );
    }

    /// The display rows' clicks run the window backend: `Main.ToggleFullScreen`
    /// (`:881` → `Main.cs:68102-68105`) and the
    /// `Main.displayWidth/Height` cycle + `Main.SetResolution` (`:890-906`).
    /// Headless (`window == None`) the cached state still changes, so the rows
    /// stay testable.
    #[test]
    fn the_display_clicks_run_the_window_backend() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(GameCulture::English);
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.ingame_options.open = true;
        app.ingame_options.category = 2; // Video
        app.ingame_options.right_scale = [1.0; 20];
        let screen = Vec2::new(1600.0, 900.0);
        assert!(!app.ingame_options.display.fullscreen);
        let r = right_row_rect(
            screen,
            &app.lookups,
            &app.settings,
            app.ingame_options.display,
            2,
            0,
            1.0,
        );
        let mouse = Vec2::new(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        assert!(
            click(&mut app, screen, mouse),
            "the fullscreen row takes the click"
        );
        assert!(
            app.ingame_options.display.fullscreen,
            "`Main.ToggleFullScreen()`"
        );
        // The label follows the flip.
        assert_eq!(
            row_label(
                &page(2)[0],
                &app.settings,
                app.ingame_options.display,
                &app.lookups
            ),
            crate::lang::menu(49)
        );
        // The resolution row advances the pending mode (`:890-906`).
        let (w0, h0) = (
            app.ingame_options.display.width,
            app.ingame_options.display.height,
        );
        let r = right_row_rect(
            screen,
            &app.lookups,
            &app.settings,
            app.ingame_options.display,
            2,
            1,
            1.0,
        );
        let mouse = Vec2::new(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        assert!(
            click(&mut app, screen, mouse),
            "the resolution row takes the click"
        );
        assert_ne!(
            (
                app.ingame_options.display.width,
                app.ingame_options.display.height
            ),
            (w0, h0),
            "the pending resolution advanced"
        );
        // Toggling back returns to the windowed label.
        let r = right_row_rect(
            screen,
            &app.lookups,
            &app.settings,
            app.ingame_options.display,
            2,
            0,
            1.0,
        );
        let mouse = Vec2::new(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        assert!(click(&mut app, screen, mouse));
        assert!(!app.ingame_options.display.fullscreen);
    }

    /// The long-label cultures wrap the three scale rows with
    /// `FontAssets.ItemStack.CreateWrappedText(text, maxWidth, culture)`
    /// (`IngameOptions.cs:526-529` zoom, `:568-571` UI scale, `:774-778` map
    /// scale; `maxWidth = 300`, 200 Polish — `:120-136`). English is unwrapped
    /// because `flag3` is false.
    #[test]
    fn the_scale_rows_wrap_in_the_long_cultures() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let lookups = Lookups::default();
        let s = Settings::default();
        let display = DisplayState::default();
        crate::lang::init(GameCulture::English);
        for (cat, i) in [(0u8, 6usize), (0, 7), (1, 7)] {
            let l = row_label(&page(cat)[i], &s, display, &lookups);
            assert!(
                !l.contains('\n'),
                "cat {cat} row {i} stays one line in English: {l}"
            );
        }
        crate::lang::init(GameCulture::Russian);
        let ui = row_label(&page(0)[7], &s, display, &lookups);
        assert!(
            ui.contains('\n'),
            "the Russian UI-scale label wraps to `maxWidth` (300 px): {ui}"
        );
        // No line of any scale row may run past the C# wrap width: a row wider
        // than 300 px must be broken, a shorter one may stay one line
        // ("Масштаб карты: 100%" is only 22 characters).
        for (cat, i) in [(0u8, 6usize), (0, 7), (1, 7)] {
            let l = row_label(&page(cat)[i], &s, display, &lookups);
            for line in l.split('\n') {
                let w = crate::ui::text_wrap::measure_string(None, line).0;
                assert!(w <= 300.0, "cat {cat} row {i} line {line:?} is {w} px wide");
            }
            let unwrapped = crate::ui::text_wrap::measure_string(None, &l.replace('\n', " ")).0;
            if unwrapped > 300.0 {
                assert!(
                    l.contains('\n'),
                    "cat {cat} row {i} is {unwrapped} px and must wrap"
                );
            }
        }
        crate::lang::init(GameCulture::English);
    }

    /// `IngameOptions.cs:937`: the parallax label is `Lang.menu[52].Value`, i.e.
    /// the active culture's `LegacyMenu.52` — never a hardcoded English word.
    #[test]
    fn the_parallax_label_follows_the_culture() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let lookups = Lookups::default();
        let mut s = Settings::default();
        s.parallax_scroll = 37;
        let display = DisplayState::default();
        crate::lang::init(GameCulture::Russian);
        let ru = row_label(&page(2)[2], &s, display, &lookups);
        assert_eq!(ru, format!("{}: 37%", crate::lang::menu(52)));
        assert!(!ru.starts_with("Parallax"), "the label is localized: {ru}");
        // The shipped ru-RU `Legacy.json:694` value (`Terraria.Localization.
        // Content.ru-RU.Legacy.json`) — the audit's older `Смещение` literal is
        // not in the reference data.
        assert_eq!(crate::lang::menu(52), "Параллакс");
        crate::lang::init(GameCulture::English);
        let en = row_label(&page(2)[2], &s, display, &lookups);
        assert_eq!(en, format!("{}: 37%", crate::lang::menu(52)));
        assert!(en.starts_with("Parallax"), "English still reads `Parallax`");
    }

    /// The display helpers persist the vanilla block (`Main.cs:4383-4401`):
    /// every toggle/write updates `Settings`, `DisplayState::from_settings`
    /// reads it back, and the config JSON round-trips it.
    #[test]
    fn the_display_helpers_persist_the_vanilla_block() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        // A fresh config: `startFullscreen` false (`Main.cs:2331`), borderless
        // true (`Main.cs:1758`). 1600x900 is the port's headless boot-window
        // placeholder (`settings.rs`; C#'s static `PendingResolutionWidth/Height`
        // default to 800x600, `Main.cs:2009-2011`, and the borderless boot
        // replaces it with the monitor bounds, `:53722-53724`).
        assert!(!app.settings.fullscreen);
        assert!(app.settings.window_borderless);
        assert_eq!(
            (app.settings.display_width, app.settings.display_height),
            (1600, 900)
        );
        // The headless toggle flips the cached state AND the settings.
        toggle_fullscreen(&mut app);
        assert!(app.ingame_options.display.fullscreen);
        assert!(app.settings.fullscreen, "`Fullscreen` (`Main.cs:4383`)");
        // The resolution cycle writes `DisplayWidth/Height` (`:4400-4401`).
        let before = (app.settings.display_width, app.settings.display_height);
        cycle_resolution(&mut app);
        let after = (app.settings.display_width, app.settings.display_height);
        assert_ne!(after, before, "the pending mode advanced");
        assert_eq!(
            after,
            (
                app.ingame_options.display.width as i32,
                app.ingame_options.display.height as i32
            )
        );
        // `DisplayState::from_settings` is the inverse of `write_to`.
        assert_eq!(
            DisplayState::from_settings(&app.settings),
            app.ingame_options.display
        );
        // The borderless toggle flips only the pending state (`:51571`):
        // `WindowBorderless` (from `screenBorderless`, `:4385`) changes only in
        // the Apply lambda (`:51589`).
        toggle_borderless(&mut app);
        assert!(!app.ingame_options.display.borderless, "pending flip");
        assert!(
            app.settings.window_borderless,
            "`WindowBorderless` unchanged until Apply"
        );
        // `apply_display` (`Main.cs:51585-51592`) persists the applied pair.
        apply_display(&mut app);
        assert!(!app.settings.window_borderless);
        app.ingame_options.display.borderless = true;
        apply_display(&mut app);
        assert!(app.settings.window_borderless);
        // The config JSON carries the block through a full parse.
        let back = Settings::parse(&app.settings.to_json());
        assert_eq!(back.fullscreen, app.settings.fullscreen);
        assert_eq!(back.window_borderless, app.settings.window_borderless);
        assert_eq!(back.display_width, app.settings.display_width);
        assert_eq!(back.display_height, app.settings.display_height);
    }

    /// c2492 (a04-214) — `Main.maxScreenW/H` follows the selected graphics
    /// profile (`Main.cs:3915-3932`: Reach 1920x1200 / HiDef 4096x4096) and the
    /// `SetDisplayMode` over-cap clamp is proportional in the
    /// borderless/maximized/fullscreen arm (`Main.cs:68160-68171`), independent
    /// only in the plain windowed arm (`:68200-68201`).
    #[test]
    fn c2492_the_screen_cap_follows_the_profile_and_clamps_proportionally() {
        // `LoadContent_TryEnteringHiDef` (`Main.cs:11112-11130`): HiDef needs
        // the adapter, Support4K and a monitor exceeding 1920x1200.
        assert_eq!(screen_cap(true, true, (2560, 1440)), (4096, 4096));
        assert_eq!(screen_cap(true, true, (3840, 2160)), (4096, 4096));
        assert_eq!(screen_cap(true, true, (1920, 1080)), (1920, 1200));
        assert_eq!(screen_cap(true, true, (1920, 1200)), (1920, 1200));
        assert_eq!(screen_cap(true, false, (3840, 2160)), (1920, 1200));
        assert_eq!(screen_cap(true, true, (0, 0)), (1920, 1200));
        // A08-0331 — `Support4K && IsProfileSupported(HiDef)` (`:11117`): a
        // persisted `Support4K=false` keeps the Reach ceiling.
        assert_eq!(
            screen_cap(false, true, (3840, 2160)),
            (1920, 1200),
            "Support4K=false keeps Reach even on HiDef adapter and 4K monitor"
        );
        // `Main.cs:68160-68166`: width over the cap scales height by the same
        // ratio (`(int)` truncates); `:68166-68171` then does height.
        assert_eq!(clamp_proportional(5120, 2880, (4096, 4096)), (4096, 2304));
        assert_eq!(clamp_proportional(3840, 2160, (1920, 1200)), (1920, 1080));
        assert_eq!(clamp_proportional(2560, 1441, (1920, 1200)), (1920, 1080));
        // Height-only over-cap re-reads the width (`num2 = width / height`).
        assert_eq!(clamp_proportional(1600, 2000, (1920, 1200)), (960, 1200));
        assert_eq!(clamp_proportional(1600, 900, (1920, 1200)), (1600, 900));
    }

    /// c2492 — headless `set_resolution` (a fresh port has no window/adapter,
    /// so the static Reach ceiling `Main.cs:764-766` stands): the proportional
    /// arm applies with the default borderless pending state, the even mask and
    /// the 800x600 floor always (`Main.cs:68219-68222`).
    #[test]
    fn c2492_headless_set_resolution_clamps_proportionally_with_the_even_floor() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        assert!(app.ingame_options.display.borderless, "default config");
        // Reach 1920x1200: 2560x1440 → 1920x1080 (not 1920x1200).
        set_resolution(&mut app, 2560, 1440);
        assert_eq!(
            (
                app.ingame_options.display.width,
                app.ingame_options.display.height
            ),
            (1920, 1080)
        );
        assert_eq!(
            (app.settings.display_width, app.settings.display_height),
            (1920, 1080),
            "`DisplayWidth/Height` persisted"
        );
        // Height-only over-cap: 1600x2000 → 960x1200.
        set_resolution(&mut app, 1600, 2000);
        assert_eq!(
            (
                app.ingame_options.display.width,
                app.ingame_options.display.height
            ),
            (960, 1200)
        );
        // 3840x2160: under the HiDef cap, but this headless call has no adapter.
        set_resolution(&mut app, 3840, 2160);
        assert_eq!(
            (
                app.ingame_options.display.width,
                app.ingame_options.display.height
            ),
            (1920, 1080)
        );
        // Odd sizes are even-masked (`Main.cs:68219-68220`).
        set_resolution(&mut app, 1001, 701);
        assert_eq!(
            (
                app.ingame_options.display.width,
                app.ingame_options.display.height
            ),
            (1000, 700)
        );
        // Floored at minScreenW/H 800x600 (`Main.cs:68221-68222`).
        set_resolution(&mut app, 400, 300);
        assert_eq!(
            (
                app.ingame_options.display.width,
                app.ingame_options.display.height
            ),
            (800, 600)
        );
    }

    /// c2493 (a04-129) — `SetDisplayMode`'s plain windowed arm
    /// (`Main.cs:68188-68222`) clamps each axis independently with `Math.Min`
    /// (`:68200-68201`), not the borderless/fullscreen proportional clamp
    /// (`:68160-68171`), and still applies the even mask and the 800x600 floor
    /// (`:68219-68222`). The windowed-borderless `flag` reset (`:68194-68198`)
    /// is the `form_none` branch (needs a real window); the `ClientSize` guard
    /// (`:68206-68218`) cannot fire in the port (see [`set_display_mode`]).
    #[test]
    fn c2493_plain_windowed_arm_clamps_each_axis_independently() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.ingame_options.display.borderless = false;
        app.ingame_options.display.fullscreen = false;
        set_resolution(&mut app, 2560, 1440);
        assert_eq!(
            (
                app.ingame_options.display.width,
                app.ingame_options.display.height
            ),
            (1920, 1200),
            "plain windowed arm caps each axis with Math.Min (`:68200-68201`)"
        );
        set_resolution(&mut app, 1600, 2000);
        assert_eq!(
            (
                app.ingame_options.display.width,
                app.ingame_options.display.height
            ),
            (1600, 1200)
        );
        set_resolution(&mut app, 1001, 701);
        assert_eq!(
            (
                app.ingame_options.display.width,
                app.ingame_options.display.height
            ),
            (1000, 700),
            "even mask (`:68219-68220`)"
        );
        set_resolution(&mut app, 400, 300);
        assert_eq!(
            (
                app.ingame_options.display.width,
                app.ingame_options.display.height
            ),
            (800, 600),
            "minScreenW/H floor (`:68221-68222`)"
        );
    }

    /// c2493 — the `Platform.IsWindows` form read (`Main.cs:68121-68135`,
    /// `:68191-68198`): Windows reads the maximized state (clearing it for a
    /// borderless windowed maximized form, `:68125-68129`) and the
    /// `FormBorderStyle.None` flag; other platforms force `screenMaximized =
    /// false` and never reset through `displayWidth[0]`.
    #[test]
    fn c2493_display_form_flags_follow_platform_is_windows() {
        // `(screenMaximized, flag)`; args are `on_windows, is_maximized,
        // is_decorated, screenBorderless, graphics.IsFullScreen`.
        assert_eq!(
            display_form_flags(true, true, false, true, false),
            (false, true),
            "borderless + windowed + maximized -> Normal (`:68125-68129`)"
        );
        assert_eq!(display_form_flags(true, true, true, false, false), (true, false));
        assert_eq!(
            display_form_flags(true, true, false, true, true),
            (true, true),
            "exclusive fullscreen keeps the maximized state"
        );
        assert_eq!(display_form_flags(true, false, true, false, false), (false, false));
        assert_eq!(display_form_flags(true, false, false, false, false), (false, true));
        assert_eq!(display_form_flags(false, true, false, true, false), (false, false));
    }

    /// c2489 (a04-128) — `sync_display` reads the borderless pending pair from
    /// the monitor bounds (`SetDisplayModeAsBorderless` + `SetDisplayMode`,
    /// `Main.cs:53717-53727`, `:68160-68171`, `:68219-68222`, `:68248-68249`,
    /// persisted by `SaveSettings` `:4387-4401`), not the stale saved pair,
    /// while exclusive fullscreen keeps the persisted pair.
    #[test]
    fn c2489_borderless_pending_pair_follows_the_monitor_bounds() {
        // Detection: a non-exclusive winit fullscreen (the older borderless
        // model) and the decoration-free windowed borderless form read the
        // monitor; exclusive fullscreen and a decorated window do not.
        assert!(reads_borderless_pending(true, false, true));
        assert!(reads_borderless_pending(true, false, false));
        assert!(!reads_borderless_pending(true, true, false));
        assert!(reads_borderless_pending(false, false, false));
        assert!(!reads_borderless_pending(false, false, true));
        // c22502 — the bounds substitution is gated by
        // `screenBorderlessPendingResizes > 0` (`Main.cs:53719`); a spent
        // counter keeps the chosen pending pair.
        assert!(borderless_bounds_armed(6, false, false, false));
        assert!(borderless_bounds_armed(1, false, false, false));
        assert!(!borderless_bounds_armed(0, false, false, false));
        assert!(!borderless_bounds_armed(6, false, false, true));
        assert!(!borderless_bounds_armed(6, true, true, false));
        // Monitor bounds through the `SetDisplayMode` clamp: proportional cap
        // (`:68160-68171`), even mask and 800x600 floor (`:68219-68222`).
        assert_eq!(
            borderless_pending_size((1920, 1080), (1920, 1200)),
            (1920, 1080)
        );
        assert_eq!(
            borderless_pending_size((2560, 1600), (1920, 1200)),
            (1920, 1200)
        );
        assert_eq!(
            borderless_pending_size((3840, 2160), (1920, 1200)),
            (1920, 1080)
        );
        assert_eq!(
            borderless_pending_size((3840, 2160), (4096, 4096)),
            (3840, 2160)
        );
        assert_eq!(
            borderless_pending_size((5120, 2880), (4096, 4096)),
            (4096, 2304)
        );
        assert_eq!(
            borderless_pending_size((1001, 701), (4096, 4096)),
            (1000, 700)
        );
        assert_eq!(
            borderless_pending_size((400, 300), (4096, 4096)),
            (800, 600)
        );
    }

    /// c22502 — a borderless resolution choice survives the per-frame
    /// `sync_display` readback: `SetDisplayModeAsBorderless` only substitutes
    /// the monitor bounds while `screenBorderlessPendingResizes > 0`
    /// (`Main.cs:53719-53725`), then `PendingResolutionWidth/Height` keeps the
    /// chosen pair (`:68248-68249`).
    #[test]
    fn c22502_borderless_resolution_choice_survives_sync_display() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        assert!(app.ingame_options.display.borderless, "default config");
        set_resolution(&mut app, 1280, 720);
        assert_eq!(
            (
                app.ingame_options.display.width,
                app.ingame_options.display.height
            ),
            (1280, 720)
        );
        for _ in 0..3 {
            sync_display(&mut app);
            assert_eq!(
                (
                    app.ingame_options.display.width,
                    app.ingame_options.display.height
                ),
                (1280, 720),
                "sync_display must not clobber the borderless resolution"
            );
        }
        assert_eq!(
            (app.settings.display_width, app.settings.display_height),
            (1280, 720),
            "the chosen borderless pair stays persisted"
        );
    }

    /// `Main.screenBorderless` is a separate persisted flag
    /// (`Main.cs:4385`), not `IsFullScreen`: fullscreen keeps the pending
    /// windowed preference, and a windowed frame reads the live form style.
    #[test]
    fn borderless_readback_keeps_the_live_windowed_preference() {
        // Fullscreen: the pending bit survives (the bug: the page used to
        // show it off after returning from fullscreen).
        assert!(live_borderless(true, true, true));
        assert!(!live_borderless(true, false, false));
        // Windowed: the form style is the truth.
        assert!(live_borderless(false, false, false));
        assert!(!live_borderless(false, true, true));
    }

    /// f2 review P1 — `sync_display` must not persist a borderless boot as
    /// `Fullscreen=true` (`Main.SaveSettings` reads `graphics.IsFullScreen`,
    /// `Main.cs:4383`; the borderless form is winit-fullscreen but not
    /// exclusive). A saved `true` would make the next launch stretch the
    /// internal 1600×900 grid (L3-4 regression).
    #[test]
    fn f2_review_a_borderless_boot_is_not_persisted_as_fullscreen() {
        assert!(
            !live_exclusive_fullscreen(true, false),
            "winit borderless-fullscreen is not the exclusive bit"
        );
        assert!(
            live_exclusive_fullscreen(true, true),
            "a persisted exclusive fullscreen stays exclusive"
        );
        assert!(!live_exclusive_fullscreen(false, true), "windowed");
        // The default first-run block: borderless/maximized, fullscreen=false.
        let d = DisplayState::from_settings(&Settings::default());
        assert!(!d.fullscreen && d.borderless);
        // c22501 — a zero/negative saved pair floors at minScreenW/H 800x600
        // after the even mask (`Main.cs:68219-68222`), not 1x1.
        let mut z = Settings::default();
        z.display_width = 0;
        z.display_height = -5;
        let z = DisplayState::from_settings(&z);
        assert_eq!((z.width, z.height), (800, 600));
        let mut odd = Settings::default();
        odd.display_width = 1001;
        odd.display_height = 701;
        let o = DisplayState::from_settings(&odd);
        assert_eq!((o.width, o.height), (1000, 700));
    }

    /// c22513 - `Main.ToggleFullScreen` -> `SetDisplayMode(pending, fullscreen)`
    /// (`Main.cs:68102-68115`): the pending pair is clamped proportionally
    /// (`:68160-68171`), masked even / floored at 800x600 (`:68219-68222`) and
    /// written back (`:68248-68249`), not restored raw.
    #[test]
    fn c22513_toggle_fullscreen_clamps_and_persists_the_pending_pair() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.ingame_options.display.width = 2560;
        app.ingame_options.display.height = 1440;
        toggle_fullscreen(&mut app);
        assert!(app.ingame_options.display.fullscreen);
        assert_eq!(
            (
                app.ingame_options.display.width,
                app.ingame_options.display.height
            ),
            (1920, 1080),
            "proportional Reach cap (`Main.cs:68160-68171`)"
        );
        assert_eq!(
            (app.settings.display_width, app.settings.display_height),
            (1920, 1080),
            "PendingResolutionWidth/Height written back (`:68248-68249`)"
        );
        toggle_fullscreen(&mut app);
        assert!(!app.ingame_options.display.fullscreen);
        assert_eq!(
            (
                app.ingame_options.display.width,
                app.ingame_options.display.height
            ),
            (1920, 1080)
        );
    }

    /// A08-0125 — `IngameOptions.cs:525` prints the live
    /// `Main.GameViewMatrix.Zoom.X` = `ForcedMinimumZoom * GameZoomTarget`
    /// (`Main.cs:63704`); `SpriteViewMatrix.Zoom` returns `_zoom` UNSNAPPED
    /// (`SpriteViewMatrix.cs:34-38`) — the 1/128 snap applies only to the
    /// render matrix, so the readout must not sample `App::render_zoom`.
    #[test]
    fn a08_0125_zoom_readout_uses_the_unsnapped_view_zoom() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(GameCulture::English);
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        // Headless 1280x720: `ForcedMinimumZoom = 1`; the slider step value
        // from the finding: round(1.055118 * 100) = 106 in C#, while the
        // snapped 135/128 = 1.0546875 rounds to 105.
        app.zoom = 1.055_118;
        app.ingame_options.open = true;
        assert!(update(&mut app, false).is_none(), "no hover edge, no cue");
        let live = app.ingame_options.live_zoom.expect("sampled every open frame");
        assert!(
            (live - 1.055_118).abs() < 1e-5,
            "live zoom must stay unsnapped (ForcedMinimumZoom 1 * zoom): {live}"
        );
        let snapped = app.render_zoom(Vec2::new(1280.0, 720.0));
        assert!(
            (snapped - 1.054_687_5).abs() < 1e-5,
            "the render matrix keeps the 1/128 snap: {snapped}"
        );
        let mut s = Settings::default();
        s.zoom = app.zoom;
        let label = row_label_live(
            &page(0)[6],
            &s,
            DisplayState::default(),
            &app.lookups,
            RowLive::sample(&app.ingame_options),
        );
        assert!(
            label.contains("106"),
            "Math.Round(105.5118) = 106, not the snapped 105: {label}"
        );
    }

    /// A08-0126 — the Achievements row runs `Close()` then
    /// `IngameFancyUI.OpenAchievements()` (`IngameOptions.cs:293-294`) →
    /// `OpenUIState` → `IngameUIWindows.CloseAll(quiet: true)`
    /// (`IngameFancyUI.cs:73-76`, `IngameUIWindows.cs:50-69`): chest, shop,
    /// creative, crafting and the inventory close.
    #[test]
    fn a08_0126_achievements_row_closes_ingame_windows() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(GameCulture::English);
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.player = Some(crate::player::Player::spawn(&app.world));
        app.menu = None;
        app.inventory_open = true;
        app.shop_npc = Some(0);
        app.shop_index = 2;
        app.crafting_open = true;
        app.chat.open = true;
        app.ingame_options.open = true;
        app.player.as_mut().unwrap().chest = 4;
        let screen = Vec2::new(1600.0, 900.0);
        let r = left_row_rect(screen, &app.lookups, 5, LEFT_SCALE_MIN);
        let mouse = Vec2::new(r[0] + r[2] * 0.5, r[1] + r[3] * 0.5);
        assert!(click(&mut app, screen, mouse), "the Achievements row consumes");
        assert!(!app.ingame_options.open, "IngameOptions.Close");
        assert!(app.achievements_open, "OpenAchievements");
        assert_eq!(
            app.player.as_ref().unwrap().chest,
            crate::bank::CHEST_CLOSED,
            "CloseAll sets LocalPlayer.chest = -1 (IngameUIWindows.cs:50-57)"
        );
        assert!(app.shop_npc.is_none(), "SetNPCShopIndex(0)");
        assert_eq!(app.shop_index, 0);
        assert!(!app.crafting_open, "NewCraftingUI.Close(quiet: true)");
        assert!(!app.inventory_open, "playerInventory = false");
        assert!(!app.chat.open, "ClearChat");
    }

    /// A08-0127 — `Main.cs:46821-46837`: under `IgnoreMouseInterface` the
    /// Settings button keeps `mouseOver` unchanged inside the hit box and
    /// clears it outside; the click arm refuses to fire (`:46823`).
    #[test]
    fn a08_0127_settings_button_ignores_while_mouse_interface_is_ignored() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(GameCulture::English);
        let lookups = Lookups::default();
        let mut st = IngameOptions::new();
        let screen = Vec2::new(1600.0, 900.0);
        let layout = button_layout(
            screen,
            0.0,
            false,
            false,
            0,
            false,
            measure_button(&lookups),
        );
        let mouse = Vec2::new(layout.pos[0], layout.pos[1] - 2.0);
        assert!(layout.hit(mouse));
        // Normal hover latches.
        refresh_button(
            &mut st, &lookups, screen, 0.0, false, mouse, 0, false, false, false,
        );
        assert!(st.button_mouse_over);
        // IgnoreMouseInterface inside the box: unchanged (true stays true).
        refresh_button(
            &mut st, &lookups, screen, 0.0, false, mouse, 0, false, false, true,
        );
        assert!(
            st.button_mouse_over,
            "IgnoreMouseInterface leaves mouseOver unchanged (`Main.cs:46823-46837`)"
        );
        // IgnoreMouseInterface inside the box: a cleared latch stays cleared.
        st.button_mouse_over = false;
        refresh_button(
            &mut st, &lookups, screen, 0.0, false, mouse, 0, false, false, true,
        );
        assert!(
            !st.button_mouse_over,
            "IgnoreMouseInterface must not latch the hover"
        );
        // Outside the box the else arm still clears under ignore (`:46839-46842`).
        st.button_mouse_over = true;
        refresh_button(
            &mut st,
            &lookups,
            screen,
            0.0,
            false,
            Vec2::new(10.0, 10.0),
            0,
            false,
            false,
            true,
        );
        assert!(
            !st.button_mouse_over,
            "off the hit box the hover clears even under ignore"
        );
        // The settings-button click arm refuses while ignoring.
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.menu = None;
        app.ingame_options.open = true;
        let open_layout = button_layout(
            screen,
            0.0,
            false,
            true,
            0,
            false,
            measure_button(&app.lookups),
        );
        app.ingame_options.button_layout = open_layout;
        let mouse = Vec2::new(open_layout.pos[0], open_layout.pos[1] - 2.0);
        app.swing = 1.0;
        assert!(app.ignore_mouse_interface());
        assert!(
            !click(&mut app, screen, mouse),
            "IgnoreMouseInterface keeps the Settings button inert (`Main.cs:46823`)"
        );
        assert!(app.ingame_options.open);
        app.swing = 0.0;
        assert!(click(&mut app, screen, mouse), "without ignore it closes");
        assert!(!app.ingame_options.open);
    }
}
