//! The workshop publish-info FORM — data/state + presentational half of
//! `AWorkshopPublishInfoState<T>` (`GameContent/UI/States/
//! AWorkshopPublishInfoState.cs:21-829`) + its two 46-line subclasses
//! (`WorkshopPublishInfoStateForWorld.cs`, `WorkshopPublishInfoStateForResourcePack.cs`),
//! W4-d86's owner decision (research/18c, f22 conflicts 4/5).
//!
//! Ported: the `Social/Base` data types (`WorkshopItemPublicSettingId.cs`,
//! `WorkshopTagOption.cs`, `WorkshopItemPublishSettings.cs`,
//! `FoundWorkshopEntryInfo.cs`), the publicity radio + tag-grid selection
//! machines (`:359-437`, `:478-494`), the publish-settings assembly
//! (`GetPublishSettings` `:673-683`), the `FoundWorkshopEntryInfo` re-import
//! (`SetTagsFromFoundEntry` `:181-202`), the `PrettifyPath` 30-char
//! truncation (`:699-720`), the >512 px preview rejection (`:739-749`), the
//! description strip (`:496-528`, `:558-586`), the back/publish routing
//! (`:592-611` + both subclasses' `GoToPublishConfirmation` `:27-35`) and
//! the scrollbar attach/detach (`UpdateScrollbar` `:287-304`).
//!
//! Presentational half (K9-6): `form_layout`/`draw_form`/`click_at`/`wheel`
//! reproduce `OnInitialize`/`AddUIList`/`FillUIList`, the `GroupOptionButton`
//! radio/tag cells, the preview plate, the disclaimer, the description strip,
//! the separator and Back/Publish. `app/flow.rs` wires it as
//! `FrontScreen::WorkshopPublishInfo`: `Publish` / a publish-row click opens
//! it over the parked select screen.
//!
//! Excluded with `Social/**` (ANALYSIS:23673, the standing Workshop
//! exclusion): the Steam I/O — `FileBrowser.OpenFilePanel` (`:685-697`),
//! `Texture2D.FromStream` (`:731-732`), `Platform.OpenURL` (`:270-279`),
//! `SocialAPI.Workshop.Publish*`/`TryGetInfoFor*`/`SupportedTags`. The
//! seams take the dialog's RESULT / the decoded image's SIZE / the found
//! entry / the supported tags as INPUTS, so a future native picker or
//! Workshop module plugs in without touching the state machine. Because the
//! hub and select lists are ported, the form is reachable without Steam
//! (the vanilla `SocialAPI.Workshop == null` check drops only the publish
//! call, not the screen). `SetupGamepadPoints` (`:772-828`) is the Stage-1
//! gamepad exclusion.

#![allow(dead_code)] // a few data-half accessors/preview seams are test-only by design

use glam::Vec2;
use tr_render::SpriteRenderer;

use crate::assets;
use crate::ui::color;
use crate::ui::panel;
use crate::ui::text;
use crate::ui::uistate::{self, Style, FANCY_UI_FAT_BUTTON_MOUSE_OVER, INVENTORY_DEFAULT_COLOR};

/// `WorkshopItemPublicSettingId` (`Social/Base/WorkshopItemPublicSettingId.cs:3-8`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WorkshopItemPublicSettingId {
    #[default]
    Private,
    FriendsOnly,
    Public,
}

/// `WorkshopTagOption` (`Social/Base/WorkshopTagOption.cs:3-14`) — the
/// readonly pair the tag grid shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkshopTagOption {
    pub name_key: String,
    pub internal_name_for_apis: String,
}

impl WorkshopTagOption {
    /// The ctor (`:9-13`).
    pub fn new(name_key: &str, internal_name: &str) -> Self {
        Self {
            name_key: name_key.to_string(),
            internal_name_for_apis: internal_name.to_string(),
        }
    }
}

/// `WorkshopItemPublishSettings` (`Social/Base/WorkshopItemPublishSettings.cs:5-17`).
#[derive(Clone, Debug, Default)]
pub struct WorkshopItemPublishSettings {
    /// `UsedTags` (`:7`, default empty).
    pub used_tags: Vec<WorkshopTagOption>,
    /// `Publicity` (`:9`, default Private = 0).
    pub publicity: WorkshopItemPublicSettingId,
    /// `PreviewImagePath` (`:11`, default null).
    pub preview_image_path: Option<String>,
}

impl WorkshopItemPublishSettings {
    /// `GetUsedTagsInternalNames` (`:13-16`).
    pub fn used_tags_internal_names(&self) -> Vec<&str> {
        self.used_tags.iter().map(|t| t.internal_name_for_apis.as_str()).collect()
    }
}

/// `FoundWorkshopEntryInfo` (`Social/Base/FoundWorkshopEntryInfo.cs:3-14`) —
/// the already-published entry `TryGetInfoFor*` returns.
#[derive(Clone, Debug, Default)]
pub struct FoundWorkshopEntryInfo {
    pub workshop_entry_id: u64,
    pub publicity: WorkshopItemPublicSettingId,
    /// `tags` (`:9`) — null in C# when the entry carries no tags; the
    /// re-import only touches the selection when it is Some (`:187`).
    pub tags: Option<Vec<String>>,
    pub preview_image_path: Option<String>,
    pub published_version: i32,
}

/// Which subclass the form is (`WorkshopPublishInfoStateForWorld` vs
/// `ForResourcePack`) — the two differ ONLY in the text keys, the display
/// name source and the Steam calls (both `GoToPublishConfirmation`s are
/// byte-identical bar the `Publish*` method, `:27-35` in each).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PublishedObjectKind {
    World,
    ResourcePack,
}

impl PublishedObjectKind {
    /// `_instructionsTextKey` (both ctors `:14`).
    pub fn instructions_text_key(self) -> &'static str {
        match self {
            Self::World => "Workshop.WorldPublishDescription",
            Self::ResourcePack => "Workshop.ResourcePackPublishDescription",
        }
    }

    /// `_publishedObjectNameDescriptorTexKey` (both ctors `:15`).
    pub fn name_descriptor_text_key(self) -> &'static str {
        match self {
            Self::World => "Workshop.WorldName",
            Self::ResourcePack => "Workshop.ResourcePackName",
        }
    }
}

/// The publicity radio's three options in `CreatePublicSettingsRow`'s
/// array order (`:362-386`): Public, FriendsOnly, Private — NOT the enum
/// order. Each carries its label key, description key and icon path.
pub const PUBLICITY_OPTIONS: [(WorkshopItemPublicSettingId, &str, &str, &str); 3] = [
    (
        WorkshopItemPublicSettingId::Public,
        "Workshop.SettingsPublicityPublic",
        "Workshop.SettingsPublicityPublicDescription",
        "Images/UI/Workshop/PublicityPublic",
    ),
    (
        WorkshopItemPublicSettingId::FriendsOnly,
        "Workshop.SettingsPublicityFriendsOnly",
        "Workshop.SettingsPublicityFriendsOnlyDescription",
        "Images/UI/Workshop/PublicityFriendsOnly",
    ),
    (
        WorkshopItemPublicSettingId::Private,
        "Workshop.SettingsPublicityPrivate",
        "Workshop.SettingsPublicityPrivateDescription",
        "Images/UI/Workshop/PublicityPrivate",
    ),
];

/// The tag grid's column count (`CreateTagOptionsPanel`'s `num = 3`,
/// `:407`) and per-row height (`FillUIList` passes 44, `:127`).
pub const TAGS_PER_ROW: usize = 3;
pub const TAG_ROW_HEIGHT: f32 = 44.0;

/// The selected-tag highlight (`ClickTagOption` `:482`,
/// `SetTagsFromFoundEntry` `:193`): `new Color(152, 175, 235)`; the
/// unselected colour is `Colors.InventoryDefaultColor`.
pub const TAG_SELECTED_COLOR: [u8; 4] = [152, 175, 235, 255];

/// One tag button's grid placement (`:422-427`): row `i / 3`, column
/// `i - row * 3`; width `-4 * (3 - 1)` px + `(1/3) * 0.98` percent,
/// `HAlign = col / 2`, `Left = (1 - 0.98) * (1 - HAlign * 2)` percent,
/// `Top = row * 44` px. Returns `(left, top, width, h_align)`.
pub fn tag_button_layout(i: usize) -> (Style, Style, Style, f32) {
    let row = i / TAGS_PER_ROW;
    let col = i - row * TAGS_PER_ROW;
    let h_align = col as f32 / (TAGS_PER_ROW - 1) as f32;
    (
        Style::pct((1.0 - 0.98) * (1.0 - h_align * 2.0)),
        Style::px(row as f32 * TAG_ROW_HEIGHT),
        Style::new(-4.0 * (TAGS_PER_ROW as f32 - 1.0), 1.0 / TAGS_PER_ROW as f32 * 0.98),
        h_align,
    )
}

/// The publicity buttons' placement (`:392-395`) — the same formula with
/// `Top = accumulatedHeight` (0 from `FillUIList`, `:126`).
pub fn publicity_button_layout(i: usize) -> (Style, Style, f32) {
    let count = PUBLICITY_OPTIONS.len();
    let h_align = i as f32 / (count - 1) as f32;
    (
        Style::pct((1.0 - 0.98) * (1.0 - h_align * 2.0)),
        Style::new(-4.0 * (count as f32 - 1.0), 1.0 / count as f32 * 0.98),
        h_align,
    )
}

/// The tag panel's height (`:412`): `44 * ceil(count / 3)` — the inner
/// panel; the stylized category plate adds `44 + 4` (`:441`, `:448`).
pub fn tag_panel_height(tag_count: usize) -> f32 {
    TAG_ROW_HEIGHT * (tag_count as f32 / TAGS_PER_ROW as f32).ceil()
}

/// The form's state — `AWorkshopPublishInfoState`'s data fields
/// (`:23-67`) minus the UIElement tree. `_optionPublicity` defaults Public
/// (`:47`); the tag list is `GetTagsToShow()`'s result (the Steam seam's
/// input — empty on a no-Steam build, where the screen is unreachable).
#[derive(Clone, Debug, PartialEq)]
pub struct WorkshopPublishInfoState {
    pub kind: PublishedObjectKind,
    /// `_dataObject`'s presence + `GetPublishedObjectDisplayName`
    /// (both subclasses `:18-25`: null → "null", else the object's Name).
    pub data_object_name: Option<String>,
    /// `_previousUIState != null` (`:599`) — the back/publish routing gate.
    pub has_previous_state: bool,
    /// `SocialAPI.Workshop != null` — the publish gate (both subclasses
    /// `:29`). False on the port's no-Steam build.
    pub workshop_available: bool,
    /// `_optionPublicity` (`:47`).
    pub option_publicity: WorkshopItemPublicSettingId,
    /// `_tagOptions`' selection flags, parallel to `tags` (`:416` — every
    /// button starts unselected).
    pub tags: Vec<WorkshopTagOption>,
    pub tag_selected: Vec<bool>,
    /// Each tag button's `SetColor` latch (`ClickTagOption` `:482`): the
    /// ctor leaves `_opacity = 0.7`, the first click sets it to 1.0 for that
    /// button only. K9-6.
    pub tag_touched: Vec<bool>,
    /// `_previewImagePath` (`:59`).
    pub preview_image_path: Option<String>,
    /// Whether the preview plate shows the DEFAULT image
    /// (`UpdateImagePreview` `:739-749`, `:755-763`) vs a loaded transient texture.
    pub preview_is_default: bool,
    /// The description strip's current text key (`_descriptionText`,
    /// `:573` default; `ShowOptionDescription`/`ClearOptionDescription`
    /// `:496-528`).
    pub description_key: String,
    /// `_isScrollbarAttached` (`:37`) + the list rect's width style
    /// (`UpdateScrollbar` `:287-304`).
    pub scrollbar_attached: bool,
    /// The live `UIList.ViewPosition` (`UIScrollbar._viewPosition`, `:45`)
    /// for the presentational half. K9-6.
    pub scroll: f32,
    /// The Back/Publish `UITextPanel`s' persistent `FadedMouseOut` latch:
    /// the ctor starts at the UIPanel 0.7 and the first mouse-out settles at
    /// 0.8 (`:622-626`). K9-6.
    pub back_faded: bool,
    pub publish_faded: bool,
}

impl WorkshopPublishInfoState {
    /// The ctor pair (`:69-73` + the subclasses' `:11-16`) +
    /// `SetDefaultOptions` (`:103-113`): publicity Public, the found-entry
    /// re-import, the preview refresh. `found_entry` is the
    /// `TryFindingTags` seam's result (None = the C# `false` return).
    pub fn new(
        kind: PublishedObjectKind,
        data_object_name: Option<String>,
        has_previous_state: bool,
        tags: Vec<WorkshopTagOption>,
        found_entry: Option<FoundWorkshopEntryInfo>,
    ) -> Self {
        let tag_selected = vec![false; tags.len()];
        let tag_touched = vec![false; tags.len()];
        let mut s = Self {
            kind,
            data_object_name,
            has_previous_state,
            workshop_available: false,
            option_publicity: WorkshopItemPublicSettingId::Public,
            tags,
            tag_selected,
            tag_touched,
            preview_image_path: None,
            preview_is_default: true,
            description_key: "Workshop.InfoDescriptionDefault".to_string(),
            scrollbar_attached: false,
            scroll: 0.0,
            back_faded: false,
            publish_faded: false,
        };
        s.set_tags_from_found_entry(found_entry.as_ref());
        s
    }

    /// `GetPublishedObjectDisplayName` (both subclasses `:18-25`).
    pub fn display_name(&self) -> &str {
        self.data_object_name.as_deref().unwrap_or("null")
    }

    /// `SetTagsFromFoundEntry` (`:181-202`): no entry → nothing; a null
    /// `tags` array leaves the selection alone but STILL imports the
    /// publicity (`:196` runs outside the `:187` gate). The C# also re-runs
    /// `SetColor(..., 1f)` for every tag in the `info.tags != null` branch
    /// (`:193`), so every tag button's opacity rises from the ctor 0.7 to
    /// 1.0.
    pub fn set_tags_from_found_entry(&mut self, info: Option<&FoundWorkshopEntryInfo>) {
        let Some(info) = info else { return };
        if let Some(tags) = &info.tags {
            for (i, tag) in self.tags.iter().enumerate() {
                self.tag_selected[i] = tags.contains(&tag.internal_name_for_apis);
                // `SetColor(..., 1f)` (`:193`) → `_opacity = 1f`
                // (`GroupOptionButton.cs:271-275`).
                self.tag_touched[i] = true;
            }
        }
        self.option_publicity = info.publicity;
    }

    /// `ClickPublicityOption` (`:485-494`): the clicked option becomes the
    /// selection for the whole radio group.
    pub fn click_publicity(&mut self, option: WorkshopItemPublicSettingId) {
        self.option_publicity = option;
    }

    /// `ClickTagOption` (`:478-483`): the toggle. Returns the button's new
    /// colour (`SetColor` `:482`).
    pub fn click_tag(&mut self, i: usize) -> [u8; 4] {
        self.tag_selected[i] = !self.tag_selected[i];
        // `SetColor(..., 1f)` (`:482`) moves this button off the ctor 0.7.
        self.tag_touched[i] = true;
        self.tag_color(i)
    }

    /// The tag button's colour (`:482`, `:193`).
    pub fn tag_color(&self, i: usize) -> [u8; 4] {
        if self.tag_selected[i] { TAG_SELECTED_COLOR } else { INVENTORY_DEFAULT_COLOR }
    }

    /// `GetPublishSettings` (`:673-683`): the selected tags in grid order,
    /// the publicity, the preview path.
    pub fn publish_settings(&self) -> WorkshopItemPublishSettings {
        WorkshopItemPublishSettings {
            used_tags: self
                .tags
                .iter()
                .zip(&self.tag_selected)
                .filter(|(_, sel)| **sel)
                .map(|(t, _)| t.clone())
                .collect(),
            publicity: self.option_publicity,
            preview_image_path: self.preview_image_path.clone(),
        }
    }

    /// `HandleBackButtonUsage` (`:597-606`): no previous state → menuMode
    /// 0; else 888 + `SetState(_previousUIState)`. Returns the menu mode.
    pub fn handle_back_button(&self) -> i32 {
        if self.has_previous_state { 888 } else { 0 }
    }

    /// `GoToPublishConfirmation` (both subclasses `:27-35`): the Steam
    /// publish fires only when `Workshop != null && _dataObject != null`;
    /// the return to `_previousUIState` via menuMode 888 is UNCONDITIONAL.
    /// Returns `(settings-to-publish, menuMode)` — the settings are the
    /// `Publish*` call's argument, None when the gate blocks it.
    pub fn go_to_publish_confirmation(&self) -> (Option<WorkshopItemPublishSettings>, i32) {
        let settings = if self.workshop_available && self.data_object_name.is_some() {
            Some(self.publish_settings())
        } else {
            None
        };
        (settings, 888)
    }

    /// `Click_SetPreviewImage` (`:206-210`) + `OpenFileDialogueToSelectPreviewImage`
    /// (`:685-697`): sound 10 (the caller's side effect), then the dialog.
    /// A null result changes NOTHING (`:692`); a path lands and refreshes
    /// the preview. `decoded_size` is the `Texture2D.FromStream` seam's
    /// result — None = the load failed (`:729-737`, the error printer is
    /// the excluded fancy-error half) or no path.
    pub fn set_preview_image(&mut self, dialog_result: Option<String>, decoded_size: Option<(u32, u32)>) {
        let Some(path) = dialog_result else { return };
        self.preview_image_path = Some(path);
        self.update_image_preview(decoded_size);
    }

    /// `UpdateImagePreview` (`:722-764`) minus the file I/O: the plate
    /// shows [`prettify_path`]; a decoded image larger than 512 px on
    /// either axis is REJECTED — the path clears, the plate clears, the
    /// default image returns (`:739-749`; the `IssueReporter` call is the
    /// excluded Steam half). A failed load keeps the path but shows the
    /// default (`:755-763`).
    pub fn update_image_preview(&mut self, decoded_size: Option<(u32, u32)>) {
        if let Some((w, h)) = decoded_size {
            if w > 512 || h > 512 {
                self.preview_image_path = None;
                self.preview_is_default = true;
                return;
            }
        }
        self.preview_is_default = decoded_size.is_none();
    }

    /// The preview plate's contents (`:725-726`, `:739`): the prettified
    /// path, or None when no path is set.
    pub fn preview_plate_contents(&self) -> Option<String> {
        self.preview_image_path.as_deref().map(prettify_path)
    }

    /// `ShowOptionDescription` (`:496-523`): the hovered element's
    /// description key lands in the strip. Publicity buttons carry their
    /// `Description` key; tag buttons `NameKey + "Description"` (`:419`);
    /// The preview plate `Workshop.PreviewImagePathDescription` (`:167`).
    /// `AWorkshopPublishInfoState.cs:515-522`'s disclaimer branch is UNREACHABLE in the source:
    /// the hover target is the description-less `GroupOptionButton<bool>`
    /// (`AWorkshopPublishInfoState.cs:216`), so `localizedText` stays null
    /// and the strip keeps its text. The port writes the default key the
    /// preceding `ClearOptionDescription` always left in the strip.
    pub fn show_option_description(&mut self, hovered: HoveredOption) {
        self.description_key = match hovered {
            HoveredOption::Publicity(i) => PUBLICITY_OPTIONS[i].2.to_string(),
            HoveredOption::Tag(i) => format!("{}Description", self.tags[i].name_key),
            HoveredOption::PreviewPlate => "Workshop.PreviewImagePathDescription".to_string(),
            HoveredOption::SteamDisclaimer => "Workshop.InfoDescriptionDefault".to_string(),
        };
    }

    /// `ClearOptionDescription` (`:525-528`).
    pub fn clear_option_description(&mut self) {
        self.description_key = "Workshop.InfoDescriptionDefault".to_string();
    }

    /// `UpdateScrollbar` (`:287-304`): attach when scrollable, detach when
    /// not; the list rect widens to 100% with the bar gone, narrows to
    /// -25 px with it present. Returns the list rect's width style.
    pub fn update_scrollbar(&mut self, can_scroll: bool) -> Style {
        if self.scrollbar_attached && !can_scroll {
            self.scrollbar_attached = false;
        } else if !self.scrollbar_attached && can_scroll {
            self.scrollbar_attached = true;
        }
        if self.scrollbar_attached { Style::new(-25.0, 1.0) } else { Style::new(0.0, 1.0) }
    }
}

/// The hover sources `ShowOptionDescription` dispatches on (`:499-514`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoveredOption {
    Publicity(usize),
    Tag(usize),
    PreviewPlate,
    SteamDisclaimer,
}

/// `PrettifyPath` (`:699-720`): strip everything through the last host
/// separator, then truncate to 30 UTF-16 code units (`path.Length > 30`,
/// `Substring(0, 30)`; .NET counts UTF-16, not scalars). The separator set
/// is `Path.DirectorySeparatorChar` + `Path.AltDirectorySeparatorChar`
/// (`:705-709`): `\` + `/` on Windows, `/` alone on Unix — a literal
/// backslash is not a separator there. A lone surrogate left by splitting a
/// pair becomes U+FFFD — Rust cannot hold half a pair, and this is only the
/// cosmetic label.
pub fn prettify_path(path: &str) -> String {
    let cut = if cfg!(windows) {
        path.rfind(['/', '\\'])
    } else {
        path.rfind('/')
    };
    let name = match cut {
        Some(i) => &path[i + 1..],
        None => path,
    };
    let units: Vec<u16> = name.encode_utf16().collect();
    if units.len() > 30 {
        let head = String::from_utf16_lossy(&units[..30]);
        format!("{head}…")
    } else {
        name.to_string()
    }
}

/// The Steam disclaimer's text colour pair (`:240`, `:257-268`): Cyan at
/// rest, LightCyan on hover (sound 12 on over is the caller's side effect;
/// the click's `OpenURL` `:270-279` is the excluded Steam half).
pub fn disclaimer_text_color(hover: bool) -> [u8; 4] {
    if hover { [224, 255, 255, 255] } else { [0, 255, 255, 255] }
}

/// The Back/Publish buttons' faded pair (`FadedMouseOver`/`FadedMouseOut`,
/// `:615-626`): over → `(73, 94, 171)` + `Colors.FancyUIFatButtonMouseOver`;
/// out → `(63, 82, 151) * 0.8f` + black. NOTE the 0.8 — the manage-controls
/// screen's pair uses 0.7 (`UIManageControls.cs:933`).
pub fn faded_button_colors(hover: bool) -> ([u8; 4], [u8; 4]) {
    if hover {
        ([73, 94, 171, 255], FANCY_UI_FAT_BUTTON_MOUSE_OVER)
    } else {
        (color::mul([63, 82, 151, 255], 0.8), [0, 0, 0, 255])
    }
}

/// `OnInitialize`'s layout constants (`:78-101`): the outer container is
/// 600 px wide, top 200, height -200; the panel's anti-height is
/// `50 + 40 + 10 = 100`; the list's anti-height `6 + 70 = 76`; the
/// description strip `70 - 6 = 64` px; the back/publish buttons lift 40.
pub const OUTER_WIDTH: f32 = 600.0;
pub const OUTER_TOP: f32 = 200.0;
pub const PANEL_ANTI_HEIGHT: f32 = 100.0;
pub const LIST_ANTI_HEIGHT: f32 = 76.0;
pub const DESCRIPTION_HEIGHT: f32 = 64.0;
pub const BUTTON_Y_LIFT: f32 = 40.0;

// --- the presentational half (W4-d86 / K9-6) --------------------------------

/// `SupportedWorkshopTags` (`Social/Steam/SupportedWorkshopTags.cs:9-23`) —
/// the 15 world tags, in the C# insertion order.
pub const WORLD_TAGS: [(&str, &str); 15] = [
    ("WorkshopTags.AdventureWorlds", "Adventure Worlds"),
    ("WorkshopTags.GolfWorlds", "Golf Worlds"),
    ("WorkshopTags.AllItemsWorlds", "All Items Worlds"),
    ("WorkshopTags.StarterWorlds", "Starter Worlds"),
    ("WorkshopTags.JourneyWorlds", "Journey Worlds"),
    ("WorkshopTags.ClassicWorlds", "Classic Worlds"),
    ("WorkshopTags.ExpertWorlds", "Expert Worlds"),
    ("WorkshopTags.MasterWorlds", "Master Worlds"),
    ("WorkshopTags.ChallengeWorlds", "Challenge Worlds"),
    ("WorkshopTags.CorruptionWorlds", "Corruption Worlds"),
    ("WorkshopTags.CrimsonWorlds", "Crimson Worlds"),
    ("WorkshopTags.SmallWorlds", "Small Worlds"),
    ("WorkshopTags.MediumWorlds", "Medium Worlds"),
    ("WorkshopTags.LargeWorlds", "Large Worlds"),
    ("WorkshopTags.OtherWorlds", "Other Worlds"),
];

/// `SupportedWorkshopTags`' nine resource-pack tags (`:24-32`).
pub const RESOURCE_PACK_TAGS: [(&str, &str); 9] = [
    ("WorkshopTags.FromTerrariaMods", "From Terraria Mods"),
    ("WorkshopTags.PopularCulture", "Popular Culture"),
    ("WorkshopTags.FunSilly", "Fun/Silly"),
    ("WorkshopTags.Music", "Music"),
    ("WorkshopTags.LanguageTranslations", "Language/Translations"),
    ("WorkshopTags.HighResolution", "High Resolution"),
    ("WorkshopTags.Overhaul", "Overhaul"),
    ("WorkshopTags.Tweaks", "Tweaks"),
    ("WorkshopTags.OtherResourcePacks", "Other Packs"),
];

/// `GetTagsToShow()` (both subclasses `:37-40`): `SocialAPI.Workshop.
/// SupportedTags.WorldTags` / `.ResourcePackTags`. The port has no Steam
/// module, so the form consumes the same vanilla tables the Steam module
/// would supply — the source's list, not an invented one.
pub fn supported_tags(kind: PublishedObjectKind) -> Vec<WorkshopTagOption> {
    let rows: &[(&str, &str)] = match kind {
        PublishedObjectKind::World => &WORLD_TAGS,
        PublishedObjectKind::ResourcePack => &RESOURCE_PACK_TAGS,
    };
    rows.iter()
        .map(|(key, name)| WorkshopTagOption::new(key, name))
        .collect()
}

/// `OnInitialize`'s element rects (`AWorkshopPublishInfoState.cs:75-101`).
/// `list_items` are the five `UIList` children in UNSCROLLED list coordinates
/// (`FillUIList`, `:115-128`: the 0x0 spacer, the 60+4 disclaimer, the 80 px
/// preview, the 44+44+4 publicity plate and the 44*rows+44+4 tag plate).
#[derive(Clone, Debug, PartialEq)]
pub struct FormLayout {
    pub outer: [f32; 4],
    pub panel: [f32; 4],
    pub list_container: [f32; 4],
    pub list: [f32; 4],
    pub scrollbar: [f32; 4],
    pub separator: [f32; 4],
    pub description: [f32; 4],
    pub back: [f32; 4],
    pub publish: [f32; 4],
    pub list_items: Vec<[f32; 4]>,
    pub content_height: f32,
}

/// `OnInitialize` (`:75-101`) + `AddUIList` (`:306-353`) +
/// `FillUIList` (`:115-128`). `screen` is the logical front grid
/// (`uistate::front_grid`), `tag_count` = `GetTagsToShow().Count`.
pub fn form_layout(screen: Vec2, tag_count: usize) -> FormLayout {
    let screen_rect = [0.0, 0.0, screen.x, screen.y];
    // `uIElement`: Width 600, Top 200, Height -200, HAlign 0.5 (`:82-86`).
    let outer = uistate::resolve(
        screen_rect,
        Style::px(0.0),
        Style::px(OUTER_TOP),
        Style::px(OUTER_WIDTH),
        Style::new(-OUTER_TOP, 1.0),
        0.5,
        0.0,
        0.0,
        0.0,
        screen.x,
        [0.0; 4],
    );
    // `uIPanel`: Width 100%, Height -100 (`:87-89`).
    let panel = uistate::resolve(
        outer,
        Style::px(0.0),
        Style::px(0.0),
        Style::new(0.0, 1.0),
        Style::new(-PANEL_ANTI_HEIGHT, 1.0),
        0.0,
        0.0,
        0.0,
        0.0,
        outer[2],
        [0.0; 4],
    );
    // `UIPanel()`'s ctor `SetPadding(_cornerSize)` with `_cornerSize = 12`
    // (`UIPanel.cs:10,22-33`): every child resolves against the panel's
    // INNER rect (`UIElement.cs:287` — `Parent.GetInnerDimensions()`).
    let panel_inner = uistate::inner(panel, [12.0; 4]);
    // `_uiListRect`: Width 100%, Height -2-76 (`:310-318`).
    let list_container = uistate::resolve(
        panel_inner,
        Style::px(0.0),
        Style::px(0.0),
        Style::new(0.0, 1.0),
        Style::new(-2.0 - LIST_ANTI_HEIGHT, 1.0),
        0.0,
        0.0,
        0.0,
        0.0,
        panel_inner[2],
        [0.0; 4],
    );
    // `UIList`: Width -10, Height -4, HAlign/VAlign .5 (`:330-335`).
    let list = uistate::resolve(
        list_container,
        Style::px(0.0),
        Style::px(0.0),
        Style::new(-10.0, 1.0),
        Style::new(-4.0, 1.0),
        0.5,
        0.5,
        0.0,
        0.0,
        list_container[2],
        [0.0; 4],
    );
    // `UIScrollbar`: HAlign 1, Width 0/1 (capped by MaxWidth 20), Height
    // -14-76, Top 6 (`:339-347`).
    let scrollbar = uistate::resolve_with_max_h(
        panel_inner,
        Style::px(0.0),
        Style::px(6.0),
        Style::new(0.0, 1.0),
        Style::new(-14.0 - LIST_ANTI_HEIGHT, 1.0),
        1.0,
        0.0,
        0.0,
        0.0,
        20.0,
        panel_inner[3],
        [0.0; 4],
    );
    // `AddHorizontalSeparator(uIPanel, 0)` then `Top = -70+3` (`:94`) — a
    // full-width line `inner.bottom - 67`.
    let sep_h = 4.0;
    let separator = [
        panel_inner[0],
        panel_inner[1] + panel_inner[3] - 67.0,
        panel_inner[2],
        sep_h,
    ];
    // `AddDescriptionPanel(uIPanel, 64)` VAlign 1, Top 2 (`:558-586`).
    let description = [
        panel_inner[0],
        panel_inner[1] + panel_inner[3] - DESCRIPTION_HEIGHT + 2.0,
        panel_inner[2],
        DESCRIPTION_HEIGHT,
    ];
    // `AddBackButton`/`AddPublishButton`: Width -10/0.5, Height 50, VAlign 1,
    // Top -40, HAlign 0/1 (`:628-658`).
    let back = uistate::resolve(
        outer,
        Style::px(0.0),
        Style::px(-BUTTON_Y_LIFT),
        Style::new(-10.0, 0.5),
        Style::px(50.0),
        0.0,
        1.0,
        0.0,
        0.0,
        outer[2],
        [0.0; 4],
    );
    let publish = uistate::resolve(
        outer,
        Style::px(0.0),
        Style::px(-BUTTON_Y_LIFT),
        Style::new(-10.0, 0.5),
        Style::px(50.0),
        1.0,
        1.0,
        0.0,
        0.0,
        outer[2],
        [0.0; 4],
    );
    // `FillUIList`'s five children (`:115-128`) at the UIList's 5 px pitch
    // (`ListPadding = 5`, `:337`). The heights: the 0x0 spacer, the
    // disclaimer `60+4` (`:214-221`), the preview 80 (`:132-135`), the
    // publicity plate `44+44+4` (`:359-361` + `:441-448`), the tag plate
    // `44*rows+44+4` (`:409-413`).
    let heights = [
        0.0,
        64.0,
        80.0,
        44.0 + 44.0 + 4.0,
        tag_panel_height(tag_count) + 44.0 + 4.0,
    ];
    let mut list_items = Vec::with_capacity(heights.len());
    let mut y = list[1];
    for h in heights {
        list_items.push([list[0], y, list[2], h]);
        y += h + 5.0;
    }
    let content_height = uistate::list_total_height(&heights, 5.0);
    FormLayout {
        outer,
        panel,
        list_container,
        list,
        scrollbar,
        separator,
        description,
        back,
        publish,
        list_items,
        content_height,
    }
}

/// `UIList.ViewPosition`'s clamp (`UIScrollbar.SetView` `:72-78`): the list
/// can never scroll past `content - viewport`.
pub fn clamp_scroll(scroll: f32, view_h: f32, content_h: f32) -> f32 {
    scroll.clamp(0.0, (content_h - view_h).max(0.0))
}

/// The inner box of a stylized category panel (`CreateStylizedCategoryPanel`,
/// `:439-476`): the bottom `height` px of the plate.
fn category_inner(panel: [f32; 4], height: f32) -> [f32; 4] {
    [panel[0], panel[1] + panel[3] - height, panel[2], height]
}

/// One publicity radio button (`:389-403`): width -8 + 98%/3, HAlign i/2,
/// Left `(1-0.98)*(1-HAlign*2)` percent, Top 0, the ctor 34 px height.
pub fn publicity_rect(panel: [f32; 4], i: usize) -> [f32; 4] {
    let inner = category_inner(panel, 44.0);
    let count = PUBLICITY_OPTIONS.len();
    let h_align = i as f32 / (count - 1) as f32;
    uistate::resolve(
        inner,
        Style::pct((1.0 - 0.98) * (1.0 - h_align * 2.0)),
        Style::px(0.0),
        Style::new(-4.0 * (count as f32 - 1.0), 1.0 / count as f32 * 0.98),
        Style::px(34.0),
        h_align,
        0.0,
        0.0,
        0.0,
        inner[2],
        [0.0; 4],
    )
}

/// One tag button (`:422-429`): width -8 + 98%/3, HAlign col/2,
/// Top row*44, the ctor 34 px height.
pub fn tag_rect(panel: [f32; 4], tag_count: usize, i: usize) -> [f32; 4] {
    let inner = category_inner(panel, tag_panel_height(tag_count));
    let row = i / TAGS_PER_ROW;
    let col = i - row * TAGS_PER_ROW;
    let h_align = col as f32 / (TAGS_PER_ROW - 1) as f32;
    uistate::resolve(
        inner,
        Style::pct((1.0 - 0.98) * (1.0 - h_align * 2.0)),
        Style::px(row as f32 * TAG_ROW_HEIGHT),
        Style::new(
            -4.0 * (TAGS_PER_ROW as f32 - 1.0),
            1.0 / TAGS_PER_ROW as f32 * 0.98,
        ),
        Style::px(34.0),
        h_align,
        0.0,
        0.0,
        0.0,
        inner[2],
        [0.0; 4],
    )
}

/// `CreatePreviewImageSelectionPanel` (`:130-179`): the 72x72 frame at
/// HAlign 1/VAlign .5/Left -6 and the `UICharacterNameButton` plate
/// `Width -86 / Height 100%`.
pub fn preview_parts(item: [f32; 4]) -> ([f32; 4], [f32; 4]) {
    let frame = uistate::resolve(
        item,
        Style::px(-6.0),
        Style::px(0.0),
        Style::px(72.0),
        Style::px(72.0),
        1.0,
        0.5,
        0.0,
        0.0,
        item[2],
        [0.0; 4],
    );
    let plate = uistate::resolve(
        item,
        Style::px(0.0),
        Style::px(0.0),
        Style::new(-86.0, 1.0),
        Style::new(0.0, 1.0),
        0.0,
        0.0,
        0.0,
        0.0,
        item[2],
        [0.0; 4],
    );
    (frame, plate)
}

/// A rect shifted up by the list's scroll.
fn scrolled(rect: [f32; 4], scroll: f32) -> [f32; 4] {
    [rect[0], rect[1] - scroll, rect[2], rect[3]]
}

/// The list's children after `UpdateScrollbar` (`:287-304`). The C# narrows
/// **`_uiListRect`** (the list's parent, `:310-318`) by 25 px; the `UIList`
/// keeps `HAlign 0.5` inside it (`:330-335`); inside the UIPanel's 12-px
/// `_cornerSize` padding the list runs 512+(576−566)/2 = 517 detached and
/// 512+(551−541)/2 = 517 attached — the **same** x, only the width shrinks
/// 576 → 551 (`UIElement.cs:319`).
/// The rows therefore lose 25 px on the right and do not shift. K9-6 review.
fn effective_items(l: &FormLayout, can_scroll: bool) -> Vec<[f32; 4]> {
    if !can_scroll {
        return l.list_items.clone();
    }
    l.list_items
        .iter()
        .map(|r| [r[0], r[1], r[2] - 25.0, r[3]])
        .collect()
}

/// The effective list box after `UpdateScrollbar` (`:287-304`): the same
/// x/height, width `−25` while the bar is attached. Used for the clip, the
/// `ListBackground` and the click gate so the bar's 20 px column is not
/// claimed by the rows. K9-6 review.
fn effective_list(l: &FormLayout, can_scroll: bool) -> [f32; 4] {
    [l.list[0], l.list[1], l.list[2] - if can_scroll { 25.0 } else { 0.0 }, l.list[3]]
}

/// The effective list-container box (`_uiListRect`, `:310-318`): the
/// `ListBackground` and the scissor parent both shrink 25 px while attached.
fn effective_container(l: &FormLayout, can_scroll: bool) -> [f32; 4] {
    [
        l.list_container[0],
        l.list_container[1],
        l.list_container[2] - if can_scroll { 25.0 } else { 0.0 },
        l.list_container[3],
    ]
}

/// One click. `Publicity`/`Tag`/`Disclaimer` are the
/// `GroupOptionButton<bool>` handlers (`ClickPublicityOption`/`ClickTagOption`
/// `:478-494`; the disclaimer is the same control, `:216`), and the caller
/// plays their `LeftMouseDown` 12 (`GroupOptionButton.cs:253-256`).
/// `Preview` is `Click_SetPreviewImage`'s sound 10 (`:206-210`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormClick {
    Back,
    Publish,
    Disclaimer,
    Preview,
    Publicity(usize),
    Tag(usize),
}

/// The form's stable hover identities for `App::front_hit` (the
/// `UserInterface.InputPointerCache` element references the C# latches per
/// `GroupOptionButton._soundedHover`, `GroupOptionButton.cs:212-221`). A
/// constant id would make a tag→tag / publicity→tag move look like the same
/// element and swallow the 12. K9-6 review.
pub const HIT_BACK: u32 = 0x7700;
pub const HIT_PUBLISH: u32 = 0x7701;
pub const HIT_DISCLAIMER: u32 = 0x7702;
pub const HIT_PREVIEW: u32 = 0x7703;
/// The nested 60-px `UIElement` inside the disclaimer `GroupOptionButton`
/// (`AWorkshopPublishInfoState.cs:226-233`): `GetElementAt` returns it for
/// the bottom 60 px while the button's own top 4 px return the
/// `GroupOptionButton` (A08-0398).
pub const HIT_DISCLAIMER_BODY: u32 = 0x7704;
pub const HIT_PUBLICITY_BASE: u32 = 0x7710;
pub const HIT_TAG_BASE: u32 = 0x7720;
pub const HIT_SCROLLBAR: u32 = 0x7730;

/// The unique id of the hovered form element, or `None`. The scrollbar's
/// HANDLE is the hover target (`UIScrollbar.cs:114-121` sets
/// `_isHoveringOverHandle` from `handleRectangle.Contains`), so the empty
/// track plays no enter tick; a track click is no `click_at` branch — it
/// jumps through `App::front_workshop_scrollbar_press` (`app/flow.rs`, the
/// `UIScrollbar.LeftMouseDown` `:127-145` port).
pub fn hit_id(
    l: &FormLayout,
    tag_count: usize,
    scroll: f32,
    mouse: Vec2,
) -> Option<u32> {
    let can_scroll = l.content_height > l.list[3];
    if can_scroll
        && crate::ui::in_rect(
            mouse,
            panel::scrollbar_handle_at(l.scrollbar, l.list[3], l.content_height, scroll),
        )
    {
        return Some(HIT_SCROLLBAR);
    }
    match click_at(l, tag_count, scroll, mouse)? {
        FormClick::Back => Some(HIT_BACK),
        FormClick::Publish => Some(HIT_PUBLISH),
        FormClick::Disclaimer => {
            // `CreateSteamDisclaimer` (`:212-255`): the nested 60-px
            // `UIElement` is bottom-aligned (button.y+4..+64) and is the
            // `GetElementAt` target there; only the top 4 px are the group
            // button itself. `UserInterface.Update` re-fires MouseOver when
            // the target flips across `button.y+4` (A08-0398).
            let rect = scrolled(l.list_items[1], scroll);
            let body = [rect[0], rect[1] + rect[3] - 60.0, rect[2], 60.0];
            if crate::ui::in_rect(mouse, body) {
                Some(HIT_DISCLAIMER_BODY)
            } else {
                Some(HIT_DISCLAIMER)
            }
        }
        FormClick::Preview => Some(HIT_PREVIEW),
        FormClick::Publicity(i) => Some(HIT_PUBLICITY_BASE + i as u32),
        FormClick::Tag(i) => Some(HIT_TAG_BASE + i as u32),
    }
}

/// The `UIElement.GetElementAt` hit order for the form: the outer buttons,
/// then the list's children (publicity, tags, preview plate, disclaimer).
pub fn click_at(
    l: &FormLayout,
    tag_count: usize,
    scroll: f32,
    mouse: Vec2,
) -> Option<FormClick> {
    if crate::ui::in_rect(mouse, l.publish) {
        return Some(FormClick::Publish);
    }
    if crate::ui::in_rect(mouse, l.back) {
        return Some(FormClick::Back);
    }
    let can_scroll = l.content_height > l.list[3];
    // The attached bar is its own `evt.Target` (`UIScrollbar.cs:127-145`), so
    // its presses skip the rows: `App::front_workshop_scrollbar_press`
    // (`app/flow.rs`) owns the handle grab and the track jump. The rows'
    // effective box stops 25 px short so its column cannot hit a tag/plate.
    // K9-6 review.
    if !crate::ui::in_rect(mouse, effective_list(l, can_scroll)) {
        return None;
    }
    let items = effective_items(l, can_scroll);
    let item = |i: usize| scrolled(items[i], scroll);
    // Publicity radio (`:389-403`). `CreateStylizedCategoryPanel`'s header
    // `UIText` (`:462-474`) is appended last, so `GetElementAt`'s reverse
    // walk (`UIElement.cs:333-344`) checks it before `innerPanel` and it
    // owns the 1-px row its box shares with the first button row
    // (`plate.y+48`; A08-0397).
    if crate::ui::in_rect(mouse, item(3)) {
        if !category_title_hit(item(3), mouse) {
            for i in 0..PUBLICITY_OPTIONS.len() {
                if crate::ui::in_rect(mouse, publicity_rect(item(3), i)) {
                    return Some(FormClick::Publicity(i));
                }
            }
        }
        return None;
    }
    // Tag grid (`:416-434`), same title-owned top row as the publicity panel.
    if crate::ui::in_rect(mouse, item(4)) {
        if !category_title_hit(item(4), mouse) {
            for i in 0..tag_count {
                if crate::ui::in_rect(mouse, tag_rect(item(4), tag_count, i)) {
                    return Some(FormClick::Tag(i));
                }
            }
        }
        return None;
    }
    // Preview plate (`:167-177`): only the button, not the 72x72 frame.
    let (_, plate) = preview_parts(item(2));
    if crate::ui::in_rect(mouse, plate) {
        return Some(FormClick::Preview);
    }
    // Disclaimer (`:216-254`): the whole 64 px group button.
    if crate::ui::in_rect(mouse, item(1)) {
        return Some(FormClick::Disclaimer);
    }
    None
}

/// `UIList.ScrollWheel` (`UIList.cs:109-116`) over the form's list. Returns
/// whether the wheel was consumed (the screen owns the wheel whether or not
/// the list moved, like the other workshop screens). The attached
/// `UIScrollbar` is a SIBLING of the `UIList` (`:299`) with no wheel handler,
/// so the wheel over the bar only bubbles to `_uiListRect` and never scrolls.
pub fn wheel(l: &FormLayout, state: &mut WorkshopPublishInfoState, mouse: Vec2, delta: i32) -> bool {
    let can_scroll = l.content_height > l.list[3];
    if crate::ui::in_rect(mouse, effective_list(l, can_scroll)) {
        state.scroll = crate::ui::char_select::scroll_wheel(
            state.scroll,
            delta,
            l.list[3],
            l.content_height,
        );
    }
    true
}

// --- draw -------------------------------------------------------------------

/// Splice a sheet with equal edge depths (`Utils.DrawSplicedPanel`).
fn spliced(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    sheet: Option<tr_render::SheetRect>,
    rect: [f32; 4],
    edge: f32,
    color: [u8; 4],
) {
    uistate::draw_spliced_panel(
        r,
        lookups,
        sheet,
        rect,
        edge,
        edge,
        edge,
        edge,
        color::tint(color),
    );
}

/// `Color.Lerp(color, White, amount)`.
fn lerp_to_white(c: [u8; 4], amount: f32) -> [u8; 4] {
    let f = |v: u8| (v as f32 + (255.0 - v as f32) * amount) as u8;
    [f(c[0]), f(c[1]), f(c[2]), c[3]]
}

/// The `GroupOptionButton` title's x (`GroupOptionButton.cs:136-144` +
/// `UIText.cs:84/154/189`): the `UIText` is `Width (-16,1)` with
/// `HAlign = titleAlignmentX`, so its 16 px reduction shifts the box by
/// `16*HAlign`; the non-wrapped text's `MinWidth = _textSize.X`
/// (`UIText.cs:189`) clamps the box UP to the label width
/// (`UIElement.cs:317-325`), so a label wider than the reduced box widens
/// it; `TextOriginX = 0.5` centres the glyphs on that box (c23483).
pub fn group_option_title_x(rect: [f32; 4], h_align: f32, text_w: f32) -> f32 {
    let reduction = 16.0;
    let box_w = (rect[2] - reduction).max(text_w);
    let title_x = rect[0] + (rect[2] - box_w) * h_align;
    title_x + (box_w - text_w) * 0.5
}

/// `GroupOptionButton`'s icon colour (`GroupOptionButton.cs:242-248`):
/// `White` while hovered or selected, else
/// `Lerp(_color, White, 0.7) * _opacity`.
pub fn group_option_icon_tint(
    color: [u8; 4],
    opacity: f32,
    hovered: bool,
    selected: bool,
) -> [u8; 4] {
    if hovered || selected {
        [255; 4]
    } else {
        dim(lerp_to_white(color, 0.7), opacity)
    }
}

/// `Color * opacity` (all four channels).
fn dim(c: [u8; 4], opacity: f32) -> [u8; 4] {
    let f = |v: u8| (v as f32 * opacity) as u8;
    [f(c[0]), f(c[1]), f(c[2]), f(c[3])]
}

/// `UIText._textSize.Y = (large ? 32f : 16f) * _textScale` (`UIText.cs:187`):
/// a non-wrapped `UIText`'s layout box is the fixed 16 px (small) / 32 px
/// (large) text height — also its `MinHeight` (`:190`) — not the 29 px
/// `Mouse_Text` line spacing the wrapped `ChatManager.GetStringSize` returns.
fn non_wrapped_text_height(scale: f32, large: bool) -> f32 {
    if large { 32.0 * scale } else { 16.0 * scale }
}

/// `UIText.DrawSelf` (`UIText.cs:156-159`): the default `_shadowColor =
/// Color.Black` (`:25`) scaled by the text alpha (`:156`) rides
/// `ChatManager.DrawColorCodedStringShadow(..., spread: 1.5f)` — the four
/// `ShadowDirections` passes (`ChatManager.cs:204-207, 376-382`) — then the
/// colour pass. `BORDER_STRING_SHADOW` is the same four-way ±1.5 ring with
/// the alpha-faded shadow colour (`draw_border_string_faded`).
fn draw_ui_text(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    x: f32,
    y: f32,
    scale: f32,
    color_bytes: [u8; 4],
    label: &str,
) {
    text::draw_border_string_faded(
        r,
        lookups,
        text::BorderFont::Ui,
        x,
        y,
        scale,
        &text::BORDER_STRING_SHADOW,
        color::tint(color_bytes),
        label,
    );
}

/// Draw one `GroupOptionButton` (`GroupOptionButton.cs:210-251`): the
/// `PanelGrayscale` base, the optional `CategoryPanelHighlight` selection
/// border (inset `InnerHighlightRim = 7`), the hovered `CategoryPanelBorder`,
/// the icon at +1, and the centred title.
#[allow(clippy::too_many_arguments)]
fn draw_group_option(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    rect: [f32; 4],
    color: [u8; 4],
    opacity: f32,
    selected: bool,
    show_highlight: bool,
    hovered: bool,
    icon: Option<tr_render::SheetRect>,
    label: Option<(&str, f32, [u8; 4])>,
) {
    // `Color.Lerp(Black, color, FadeFromBlack) * num` (`:233`).
    spliced(
        r,
        lookups,
        lookups.cc_panel_gray,
        rect,
        10.0,
        dim(color, opacity),
    );
    if selected && show_highlight {
        // `:234-237`: the `CategoryPanelHighlight`, inset 7, lerped to White.
        let inner = [
            rect[0] + 7.0,
            rect[1] + 7.0,
            rect[2] - 14.0,
            rect[3] - 14.0,
        ];
        spliced(
            r,
            lookups,
            lookups.cc_panel_highlight,
            inner,
            10.0,
            dim(lerp_to_white(color, 0.7), opacity),
        );
    }
    if hovered {
        // `:238-241`: the hovered `CategoryPanelBorder` at `_borderColor`
        // (White for these buttons).
        spliced(r, lookups, lookups.cc_panel_border, rect, 10.0, [255; 4]);
    }
    if let Some(sheet) = icon {
        // `:242-250`: `(X+1, Y+1) + IconOffset`, `IconScale = 1`. The icon is
        // `IconColor = White` only while hovered/selected; otherwise
        // `Lerp(_color, White, _whiteLerp=0.7) * _opacity` (`:244-248`).
        let icon_tint = group_option_icon_tint(color, opacity, hovered, selected);
        let dst = [
            rect[0] + 1.0,
            rect[1] + 1.0,
            sheet.width as f32,
            sheet.height as f32,
        ];
        super::push_whole(r, lookups, &sheet, dst, color::tint(icon_tint));
    }
    if let Some((label, h_align, text_color)) = label {
        let scale = 1.0;
        let w = text::hud_text_width(r, lookups, label, scale);
        // The `GroupOptionButton` title is a child non-wrapped `UIText`
        // (`GroupOptionButton.cs:136-144`), so its VAlign 0.5 box is the
        // fixed 16 * scale height (`UIText.cs:187,190`), not the 29 px line
        // spacing: y = rect.y + (h - 16) * 0.5 - 2.
        let lh = non_wrapped_text_height(scale, false);
        // `UIText.cs:84/154`: HAlign 1 (publicity) puts the 16 px-reduced box
        // at the right edge, so the glyph centre is the button centre + 8;
        // the tag grid's 0.5 equals the button centre.
        let x = group_option_title_x(rect, h_align, w);
        // `UIText.DrawSelf` (`UIText.cs:130-139,156-159`).
        let y = rect[1] + (rect[3] - lh) * 0.5 - 2.0 * scale;
        draw_ui_text(r, lookups, x, y, scale, text_color, label);
    }
}

/// The `UITextPanel` Back/Publish label rect (`AddBackButton`/
/// `AddPublishButton`, `:628-658`): 0.7 large, 12 px padding.
fn draw_form_button(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    rect: [f32; 4],
    key: &str,
    faded: &mut bool,
    mouse: Vec2,
) {
    let label = crate::lang::text(key);
    let w = match &lookups.death_font {
        Some(f) => text::font_width(f, &label, 1.0),
        None => r.text_width(&label, 1.0),
    };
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

/// `ChatManager.GetStringSize` (`ChatManager.cs:191-200`) over the wrapped
/// rows at `scale`: each non-empty row `i` contributes
/// `i * lh + MeasureString(row).Y * scale` (the per-line glyph
/// `Padding.Height` floor, `DynamicSpriteFont.cs:311`), and the block height
/// is the max over rows (`UIText.cs:179-183`). C1000.
fn wrapped_text_height(
    lookups: &assets::Lookups,
    rows: &[&str],
    scale: f32,
    lh: f32,
) -> f32 {
    rows.iter().enumerate().fold(0.0f32, |acc, (i, line)| {
        let row_h = if line.is_empty() {
            0.0
        } else {
            crate::ui::text_wrap::measure_string(lookups.ui_font.as_ref(), line).1 * scale
        };
        acc.max(i as f32 * lh + row_h)
    })
}

/// The VAlign-1 wrapped `UIText`'s inner top (`UIText.cs:179-190` +
/// `UIElement.cs:321-326`): `InternalSetText` adds `WrappedTextBottomPadding`
/// (ctor default 20, `UIText.cs:87`) * scale to the measured `_textSize.Y`
/// ([`wrapped_text_height`]) and sets `MinHeight = _textSize.Y + PaddingTop +
/// PaddingBottom` (`:190`); a `Height (0, 1)` box clamps up to that minimum
/// (`UIElement.cs:321-322`) and the VAlign-1 alignment (`:326`) puts its
/// bottom at the parent's bottom, so a taller-than-parent block grows UP.
/// Returns the box top plus PaddingTop (the `DrawSelf` pen origin before the
/// small-font lift).
fn wrapped_bottom_y0(
    rect: [f32; 4],
    padding: [f32; 4],
    scale: f32,
    text_h: f32,
) -> f32 {
    let box_h = (text_h + 20.0 * scale + padding[1] + padding[3]).max(rect[3]);
    rect[1] + rect[3] - box_h + padding[1]
}

/// Draw a wrapped text block at `scale` inside `rect`'s padding (`UIText.
/// IsWrapped`, `UIText.cs:126-194`): the text is wrapped by the shared
/// `WrappedTextBuilder`, one `line_height * scale` per row, each row with the
/// `UIText` four-way shadow, lifted by `2*scale`. `bottom_anchor` models the
/// VAlign-1 `UIText` (the description strip, `AWorkshopPublishInfoState.cs:
/// 573-579`): when the block + `WrappedTextBottomPadding` exceeds the box it
/// grows UP instead of overflowing down. The disclaimer's `UIText` is
/// VAlign 0 (`:237`) and keeps the top start.
fn draw_wrapped(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    rect: [f32; 4],
    padding: [f32; 4],
    text_in: &str,
    scale: f32,
    color_bytes: [u8; 4],
    bottom_anchor: bool,
) {
    let inner = uistate::inner(rect, padding);
    // `ChatManager.LayoutSnippets(font, snippets, scale, width)`
    // (`ChatManager.cs:153`) passes the inner width in screen px and
    // `CreateWrappedText` divides it by the text scale for the unscaled
    // builder (`UIText.cs:179`, `DynamicSpriteFont.cs:326`).
    let wrapped = crate::ui::text_wrap::create_wrapped_text(
        lookups.ui_font.as_ref(),
        text_in,
        if scale > 0.0 { inner[2] / scale } else { inner[2] },
        crate::lang::active_culture(),
    );
    // `ChatManager.LayoutSnippets` (`ChatManager.cs:154-174`): a zero-length
    // '\n' run emits no snippet (`if (num2 > 0)`), so trailing empty
    // paragraphs add neither a row nor height, while an interior empty row
    // still advances `pos.Y` (kept).
    let mut rows: Vec<&str> = wrapped.split('\n').collect();
    while rows.last().is_some_and(|line| line.is_empty()) {
        rows.pop();
    }
    // `UIText.DrawSelf` (`UIText.cs:154`): `position.X += (innerW -
    // textSize.X) * TextOriginX` with the ctor default 0.5 — the wrapped
    // block's max line width is centred, its lines stay left-aligned
    // relative to each other.
    let max_w = rows
        .iter()
        .map(|line| text::hud_text_width(r, lookups, line, scale))
        .fold(0.0f32, f32::max);
    let x = inner[0] + (inner[2] - max_w) * 0.5;
    let lh = text::line_height(lookups) * scale;
    let y0 = if bottom_anchor {
        let text_h = wrapped_text_height(lookups, &rows, scale, lh);
        wrapped_bottom_y0(rect, padding, scale, text_h)
    } else {
        inner[1]
    };
    for (i, line) in rows.iter().enumerate() {
        draw_ui_text(
            r,
            lookups,
            x,
            y0 + i as f32 * lh - 2.0 * scale,
            scale,
            color_bytes,
            line,
        );
    }
}

/// `UIElement.GetElementAt` (`UIElement.cs:330-358`) descends into a child
/// only when every ancestor's `ContainsPoint` holds; the `UIList` is its own
/// rect (`UIList.cs:56-63`), so a list item's `OnMouseOver` (its drawn hover
/// highlight and description, `AWorkshopPublishInfoState.cs:397-398,429-430`)
/// can fire only while the pointer is inside the list viewport as well as
/// inside the item rect.
fn list_item_hover(mouse: Vec2, list: [f32; 4], item: [f32; 4]) -> bool {
    crate::ui::in_rect(mouse, list) && crate::ui::in_rect(mouse, item)
}

/// `CreateStylizedCategoryPanel`'s header `UIText` (`:462-474`): HAlign 0,
/// VAlign 0, Width 100 %, Height 44, Top 5, appended after `innerPanel`.
/// `GetElementAt` (`UIElement.cs:330-358`) walks children in reverse, so the
/// title is checked before the publicity/tag buttons and claims its whole
/// box `plate.y+5..plate.y+49` — including the 1-px row at `plate.y+48`
/// where the first button row starts (A08-0397).
fn category_title_hit(panel: [f32; 4], mouse: Vec2) -> bool {
    crate::ui::in_rect(mouse, [panel[0], panel[1] + 5.0, panel[2], 44.0])
}

/// The hover target of a publicity/tag `GroupOptionButton`: inside the list
/// viewport and the button, but not under the category title that
/// `GetElementAt` returns first (A08-0397).
fn option_button_hover(mouse: Vec2, list: [f32; 4], panel: [f32; 4], button: [f32; 4]) -> bool {
    list_item_hover(mouse, list, button) && !category_title_hit(panel, mouse)
}

/// The sheet the preview frame (list item 2) draws: `_defaultPreviewImageTexture`
/// only while `state.preview_is_default` holds. `UpdateImagePreview`
/// (`AWorkshopPublishInfoState.cs:739-763`) swaps the `UIImage` to the decoded
/// user texture whenever one loaded and falls back to the default only
/// otherwise, so a loaded preview (`preview_is_default == false`) must NOT
/// draw the default image. The decoded custom texture itself has no
/// dynamic-texture seam in the port yet (audit 4 c23485/c23486/c23487).
pub fn preview_frame_sheet(
    preview_is_default: bool,
    default_sheet: Option<tr_render::SheetRect>,
) -> Option<tr_render::SheetRect> {
    if preview_is_default { default_sheet } else { None }
}

/// `UIImage.DrawSelf` with `ScaleToFit` (`UIImage.cs:86-89`): the image is
/// drawn into `dimensions.ToRectangle()`, whose `CalculatedStyle.ToRectangle`
/// (`CalculatedStyle.cs:15-18`) `(int)`-casts X/Y/Width/Height (truncation) —
/// unlike the float overload used when `!ScaleToFit`. A08-0400.
fn preview_image_rect(frame: [f32; 4]) -> [f32; 4] {
    [
        (frame[0] + 2.0).trunc(),
        (frame[1] + 2.0).trunc(),
        (frame[2] - 4.0).trunc(),
        (frame[3] - 4.0).trunc(),
    ]
}

/// `AWorkshopPublishInfoState.DrawSelf`'s element tree: the panel, the list
/// (with its scroll + clip), the scrollbar, the description strip, the
/// Back/Publish panels and the four list items. K9-6.
pub fn draw_form(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    state: &mut WorkshopPublishInfoState,
    screen: Vec2,
    mouse: Vec2,
    // `UIScrollbar._isDragging` (`App.front_scroll_drag.is_some()`): the
    // handle paints full white while dragging (`UIScrollbar.cs:122`).
    dragging: bool,
) {
    let l = form_layout(screen, state.tags.len());
    // `UpdateScrollbar` (`:287-304`): attach only while the content
    // overflows; the list rect narrows by 25 px with the bar present.
    let can_scroll = l.content_height > l.list[3];
    state.scroll = clamp_scroll(state.scroll, l.list[3], l.content_height);
    let list = effective_list(&l, can_scroll);
    let list_container = effective_container(&l, can_scroll);
    let items = effective_items(&l, can_scroll);

    // `ShowOptionDescription`/`ClearOptionDescription` (`:496-528`): the
    // hovered option's description lands in the strip; leaving every option
    // restores the default key.
    let mut hovered: Option<HoveredOption> = None;
    // `UIElement.GetElementAt` descends through the `_uiListRect` container and
    // stops at the `UIList`, so a pointer outside the list (e.g. the overlap
    // band above it while scrolled) can select no row
    // (`UIElement.cs:330-358`, `AWorkshopPublishInfoState.cs:306-353`). The
    // same gate bounds every drawn hover highlight below (c2612).
    let list_hover = crate::ui::in_rect(mouse, list);
    if list_hover {
        if crate::ui::in_rect(mouse, scrolled(items[3], state.scroll)) {
            let panel = scrolled(items[3], state.scroll);
            if !category_title_hit(panel, mouse) {
                for i in 0..PUBLICITY_OPTIONS.len() {
                    if crate::ui::in_rect(mouse, publicity_rect(panel, i)) {
                        hovered = Some(HoveredOption::Publicity(i));
                    }
                }
            }
        } else if crate::ui::in_rect(mouse, scrolled(items[4], state.scroll)) {
            let panel = scrolled(items[4], state.scroll);
            if !category_title_hit(panel, mouse) {
                for i in 0..state.tags.len() {
                    if crate::ui::in_rect(mouse, tag_rect(panel, state.tags.len(), i)) {
                        hovered = Some(HoveredOption::Tag(i));
                    }
                }
            }
        } else {
            let (_, plate) = preview_parts(scrolled(items[2], state.scroll));
            if crate::ui::in_rect(mouse, plate) {
                hovered = Some(HoveredOption::PreviewPlate);
            } else if crate::ui::in_rect(mouse, scrolled(items[1], state.scroll)) {
                hovered = Some(HoveredOption::SteamDisclaimer);
            }
        }
    }
    match hovered {
        Some(h) => state.show_option_description(h),
        None => state.clear_option_description(),
    }

    // `UIPanel` (`:87-90`): `(33,43,79)*0.8` + black border.
    panel_bg(r, lookups, l.panel);
    // `UISlicedImage(ListBackground)` slice 4, White*0.7 (`:319-324`).
    spliced(
        r,
        lookups,
        lookups.workshop_list_background,
        list_container,
        4.0,
        dim([255; 4], 0.7),
    );
    // `UIList` sets `OverflowHidden = true` (`UIList.cs:59`); its `Draw`
    // clips children to the LIST's own inner rect (`UIElement.cs:222-229`),
    // which is the narrowed `effective_list`, not the outer `_uiListRect`.
    r.push_clip(list);
    for (i, item) in items.iter().enumerate() {
        let rect = scrolled(*item, state.scroll);
        if rect[3] <= 0.0 {
            continue;
        }
        match i {
            // The 0x0 spacer (`:117-123`).
            0 => {}
            // `CreateSteamDisclaimer` (`:212-255`): 64 px group button, the
            // cyan wrapped text in the bottom 60 px.
            1 => {
                // `GroupOptionButton<bool>` (`CreateSteamDisclaimer`,
                // `:212-255`) is a UIList child: hover needs the list gate.
                let hover = list_item_hover(mouse, list, rect);
                draw_group_option(
                    r, lookups, rect, INVENTORY_DEFAULT_COLOR, 0.7, false, true,
                    hover, None, None,
                );
                let body = [
                    rect[0],
                    rect[1] + rect[3] - 60.0,
                    rect[2],
                    60.0,
                ];
                let disclaimer = crate::lang::text("Workshop.SteamDisclaimer");
                draw_wrapped(
                    r,
                    lookups,
                    body,
                    [20.0, 4.0, 20.0, 0.0],
                    &disclaimer,
                    1.0,
                    disclaimer_color(hover),
                    false,
                );
            }
            // `CreatePreviewImageSelectionPanel` (`:130-179`).
            2 => {
                let (frame, plate) = preview_parts(rect);
                // The default image / transient texture `ScaleToFit` inside
                // `Width/Height -4` (`:150-158`). `UpdateImagePreview` swaps
                // the `UIImage` to the decoded user texture when one loaded
                // and falls back to `_defaultPreviewImageTexture` only
                // otherwise (`:755-763`), so the default shows only while
                // `state.preview_is_default` holds (audit 4 c23485).
                let inner = preview_image_rect(frame);
                if let Some(sheet) = preview_frame_sheet(
                    state.preview_is_default,
                    lookups.workshop_default_preview,
                ) {
                    // `UIImage.ScaleToFit` (`UIImage.cs:82-86`) is a
                    // `SpriteBatch.Draw(tex, Rectangle, src, colour)` STRETCH:
                    // no aspect ratio is preserved, so the source fills the
                    // whole 68x68 box.
                    super::push_whole(r, lookups, &sheet, inner, [1.0; 4]);
                }
                // `Achievement_Borders` centred (`:157-161`).
                if let Some(border) = lookups.ach_borders {
                    let sz = Vec2::new(border.width as f32, border.height as f32);
                    let dst = [
                        frame[0] + (frame[2] - sz.x) * 0.5,
                        frame[1] + (frame[3] - sz.y) * 0.5,
                        sz.x,
                        sz.y,
                    ];
                    super::push_whole(r, lookups, &border, dst, [1.0; 4]);
                }
                // `UICharacterNameButton.DrawSelf` (`:77-83`): the
                // CategoryPanel spliced White*0.5 (+ hover border), then the
                // title at Left 10 and the value at titleWidth+20 (`:44-59`,
                // `:98`).
                spliced(r, lookups, lookups.cc_panel, plate, 10.0, dim([255; 4], 0.5));
                if list_item_hover(mouse, list, plate) {
                    spliced(r, lookups, lookups.cc_panel_border, plate, 10.0, [255; 4]);
                }
                let title = crate::lang::text("Workshop.PreviewImagePathTitle");
                let title_w = text::hud_text_width(r, lookups, &title, 1.0);
                // The title and value are child non-wrapped `UIText`s
                // (`UICharacterNameButton.cs:50-70`), VAlign 0.5 with the
                // fixed 16 px box (`UIText.cs:187`), not the 29 px spacing.
                let lh = non_wrapped_text_height(1.0, false);
                let ty = plate[1] + (plate[3] - lh) * 0.5 - 2.0;
                draw_ui_text(r, lookups, plate[0] + 10.0, ty, 1.0, [255; 4], &title);
                let empty = crate::lang::text("Workshop.PreviewImagePathEmpty");
                // `SetContents` treats `IsNullOrEmpty` as empty
                // (`UICharacterNameButton.cs:85-98`): a prettified path of ""
                // (a trailing separator) shows the gray placeholder, not a
                // blank white value.
                let contents = state.preview_plate_contents().filter(|s| !s.is_empty());
                let value_color = if contents.is_some() {
                    [255, 255, 255, 255]
                } else {
                    [128, 128, 128, 255]
                };
                let contents = contents.unwrap_or(empty);
                draw_ui_text(
                    r,
                    lookups,
                    plate[0] + title_w + 20.0,
                    ty,
                    1.0,
                    value_color,
                    &contents,
                );
            }
            // `CreatePublicSettingsRow` (`:356-402`).
            3 => {
                draw_category_plate(r, lookups, rect, "Workshop.CategoryTitlePublicity");
                for (i, (option, _, _, _)) in PUBLICITY_OPTIONS.iter().enumerate() {
                    let br = publicity_rect(rect, i);
                    let selected = state.option_publicity == *option;
                    let label = crate::lang::text(PUBLICITY_OPTIONS[i].1);
                    draw_group_option(
                        r,
                        lookups,
                        br,
                        INVENTORY_DEFAULT_COLOR,
                        0.7,
                        selected,
                        true,
                        option_button_hover(mouse, list, rect, br),
                        lookups.workshop_publicity_icons[i],
                        Some((&label, 1.0, [255; 4])),
                    );
                }
            }
            // `CreateTagOptionsPanel` (`:404-432`).
            4 => {
                draw_category_plate(r, lookups, rect, "Workshop.CategoryTitleTags");
                for i in 0..state.tags.len() {
                    let br = tag_rect(rect, state.tags.len(), i);
                    let label = crate::lang::text(&state.tags[i].name_key);
                    draw_group_option(
                        r,
                        lookups,
                        br,
                        state.tag_color(i),
                        if state.tag_touched[i] { 1.0 } else { 0.7 },
                        state.tag_selected[i],
                        false,
                        option_button_hover(mouse, list, rect, br),
                        None,
                        Some((&label, 0.5, [255; 4])),
                    );
                }
            }
            _ => {}
        }
    }
    r.pop_clip();

    // `UIScrollbar` (`:336-348`, drawn only while attached): `new UIScrollbar`
    // is the ctor's default **Blue** theme (`UIScrollbar.cs:56-66` ->
    // `Images/UI/Scrollbar` = `ui_scrollbar_blue`), and the handle lightens on
    // hover OR drag (`Color.White * ((_isDragging || _isHoveringOverHandle) ? 1f
    // : 0.85f)`, `UIScrollbar.cs:117-123`).
    if can_scroll {
        let hovering_handle = crate::ui::in_rect(
            mouse,
            panel::scrollbar_handle_at(l.scrollbar, list[3], l.content_height, state.scroll),
        );
        panel::draw_scrollbar_themed(
            r,
            lookups,
            l.scrollbar,
            list[3],
            l.content_height,
            state.scroll,
            true,
            lookups.ui_scrollbar_blue,
            if hovering_handle || dragging { 1.0 } else { 0.85 },
        );
    }
    // `AddHorizontalSeparator` (`:94`, `:655-666`).
    panel::draw_horizontal_separator(
        r,
        lookups,
        l.separator[0],
        l.separator[1],
        l.separator[2],
        color::tint(uistate::CREATION_SEPARATOR_COLOR),
    );
    // `AddDescriptionPanel` (`:553-581`): the highlight plate + the 0.85
    // wrapped description.
    spliced(
        r,
        lookups,
        lookups.cc_panel_highlight,
        l.description,
        10.0,
        [147, 147, 147, 178],
    );
    let desc = crate::lang::text(&state.description_key);
    // `AddDescriptionPanel` (`AWorkshopPublishInfoState.cs:573-580`): only
    // PaddingLeft/Right/Top = 4 are set; `PaddingBottom` stays the
    // `UIElement` default 0 (`UIElement.cs:57`).
    draw_wrapped(
        r,
        lookups,
        l.description,
        [4.0, 4.0, 4.0, 0.0],
        &desc,
        0.85,
        [255; 4],
        true,
    );
    // `AddBackButton`/`AddPublishButton` (`:623-653`).
    draw_form_button(
        r,
        lookups,
        l.back,
        "UI.Back",
        &mut state.back_faded,
        mouse,
    );
    draw_form_button(
        r,
        lookups,
        l.publish,
        "Workshop.Publish",
        &mut state.publish_faded,
        mouse,
    );
}

/// `UIPanel.DrawSelf`'s background+border for the form's main plate
/// (`new Color(33,43,79) * 0.8f` + the ctor Black border, `:87-90`).
fn panel_bg(r: &mut SpriteRenderer, lookups: &assets::Lookups, rect: [f32; 4]) {
    panel::draw_panel(r, lookups, lookups.ui_panel_bg, rect, color::tint([26, 34, 63, 204]));
    panel::draw_panel(
        r,
        lookups,
        lookups.ui_panel_border,
        rect,
        color::tint(uistate::TEXT_PANEL_BORDER),
    );
}

/// `CreateStylizedCategoryPanel` (`:434-471`): the `CategoryPanel` spliced
/// slice 8, White*0.7, the separator at `height-8`, the title at
/// `(Left 20, Top 5+6-2)` inside the `height` px header.
fn draw_category_plate(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    rect: [f32; 4],
    title_key: &str,
) {
    spliced(r, lookups, lookups.cc_panel, rect, 8.0, dim([255; 4], 0.7));
    // `AddHorizontalSeparator(uISlicedImage, 44)` (`:456`): Top 36,
    // full width minus 4.
    let sep_y = rect[1] + 44.0 - 8.0;
    panel::draw_horizontal_separator(
        r,
        lookups,
        rect[0] + 2.0,
        sep_y,
        rect[2] - 4.0,
        color::tint(uistate::CREATION_SEPARATOR_COLOR),
    );
    // `UIText` (`:457-469`): 1.0, padding 20/20/6, Top 5, HAlign 0.
    let title = crate::lang::text(title_key);
    let w = text::hud_text_width(r, lookups, &title, 1.0);
    // `UIText.DrawSelf` (`UIText.cs:154`, `TextOriginX = 0.5`): the title is
    // centred in the plate's padded 100 % width (`:457-469`), with the
    // `UIText` shadow (`UIText.cs:156-159`).
    draw_ui_text(
        r,
        lookups,
        rect[0] + (rect[2] - w) * 0.5,
        rect[1] + 5.0 + 6.0 - 2.0,
        1.0,
        [255; 4],
        &title,
    );
}

/// `AWorkshopPublishInfoState.steamDisclaimerText_OnMouseOut/Over`
/// (`:254-265`): Cyan at rest, LightCyan on hover.
fn disclaimer_color(hover: bool) -> [u8; 4] {
    disclaimer_text_color(hover)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_tags() -> Vec<WorkshopTagOption> {
        vec![
            WorkshopTagOption::new("Workshop.TagLanguage", "Language"),
            WorkshopTagOption::new("Workshop.TagOverhaul", "Overhaul"),
            WorkshopTagOption::new("Workshop.TagTweaks", "Tweaks"),
            WorkshopTagOption::new("Workshop.TagUtility", "Utility"),
        ]
    }

    /// `SetDefaultOptions` (`:101-111`): publicity starts Public, every
    /// tag unselected, the preview default; the description strip reads
    /// the default key.
    #[test]
    fn the_form_boots_with_public_and_no_tags() {
        let s = WorkshopPublishInfoState::new(
            PublishedObjectKind::World,
            Some("My World".into()),
            true,
            sample_tags(),
            None,
        );
        assert_eq!(s.option_publicity, WorkshopItemPublicSettingId::Public);
        assert!(s.tag_selected.iter().all(|x| !x));
        assert!(s.preview_is_default);
        assert_eq!(s.description_key, "Workshop.InfoDescriptionDefault");
        assert_eq!(s.display_name(), "My World");
        assert_eq!(s.publish_settings().used_tags_internal_names(), Vec::<&str>::new());
    }

    /// `SetTagsFromFoundEntry` (`:179-199`): the found entry's tags select
    /// by InternalNameForAPIs; a NULL tags array leaves the selection but
    /// still imports the publicity (`:193` is outside the `:185` gate).
    #[test]
    fn the_found_entry_reimports_tags_and_publicity() {
        let info = FoundWorkshopEntryInfo {
            workshop_entry_id: 42,
            publicity: WorkshopItemPublicSettingId::FriendsOnly,
            tags: Some(vec!["Overhaul".into(), "Utility".into()]),
            preview_image_path: None,
            published_version: 3,
        };
        let mut s = WorkshopPublishInfoState::new(
            PublishedObjectKind::ResourcePack, None, true, sample_tags(), Some(info),
        );
        assert_eq!(s.option_publicity, WorkshopItemPublicSettingId::FriendsOnly);
        assert_eq!(s.tag_selected, vec![false, true, false, true]);
        assert_eq!(s.tag_color(1), TAG_SELECTED_COLOR);
        assert_eq!(s.tag_color(0), INVENTORY_DEFAULT_COLOR);
        // A null-tags entry: selection untouched, publicity still imported.
        let info2 = FoundWorkshopEntryInfo {
            publicity: WorkshopItemPublicSettingId::Private,
            tags: None,
            ..Default::default()
        };
        s.set_tags_from_found_entry(Some(&info2));
        assert_eq!(s.tag_selected, vec![false, true, false, true]);
        assert_eq!(s.option_publicity, WorkshopItemPublicSettingId::Private);
        // No entry at all: nothing moves.
        s.set_tags_from_found_entry(None);
        assert_eq!(s.option_publicity, WorkshopItemPublicSettingId::Private);
    }

    /// `ClickTagOption`/`ClickPublicityOption` (`:473-489`) +
    /// `GetPublishSettings` (`:668-678`): the toggles flip, the settings
    /// carry the selected tags in GRID order (not click order).
    #[test]
    fn the_click_machines_assemble_the_publish_settings() {
        let mut s = WorkshopPublishInfoState::new(
            PublishedObjectKind::World, Some("W".into()), true, sample_tags(), None,
        );
        assert_eq!(s.click_tag(3), TAG_SELECTED_COLOR);
        assert_eq!(s.click_tag(1), TAG_SELECTED_COLOR);
        assert_eq!(s.click_tag(3), INVENTORY_DEFAULT_COLOR); // toggle off
        s.click_publicity(WorkshopItemPublicSettingId::Private);
        s.preview_image_path = Some("C:/pics/icon.png".into());
        let settings = s.publish_settings();
        assert_eq!(settings.used_tags_internal_names(), vec!["Overhaul"]);
        assert_eq!(settings.publicity, WorkshopItemPublicSettingId::Private);
        assert_eq!(settings.preview_image_path.as_deref(), Some("C:/pics/icon.png"));
        // The radio is exclusive.
        s.click_publicity(WorkshopItemPublicSettingId::Public);
        assert_eq!(s.publish_settings().publicity, WorkshopItemPublicSettingId::Public);
    }

    /// The back/publish routing (`:592-601` + both subclasses `:27-35`):
    /// back → 0 without a previous state, 888 with; publish ALWAYS returns
    /// 888 but the Steam call only fires when Workshop + dataObject exist.
    #[test]
    fn the_routing_gates_match_the_source() {
        let mut s = WorkshopPublishInfoState::new(
            PublishedObjectKind::World, Some("W".into()), true, sample_tags(), None,
        );
        assert_eq!(s.handle_back_button(), 888);
        let (settings, mode) = s.go_to_publish_confirmation();
        assert_eq!(mode, 888);
        assert!(settings.is_none(), "no Workshop module — the publish gate blocks");
        s.workshop_available = true;
        let (settings, mode) = s.go_to_publish_confirmation();
        assert_eq!(mode, 888);
        assert!(settings.is_some());
        s.data_object_name = None;
        let (settings, _) = s.go_to_publish_confirmation();
        assert!(settings.is_none(), "null dataObject blocks the publish too");
        assert_eq!(s.display_name(), "null");
        s.has_previous_state = false;
        assert_eq!(s.handle_back_button(), 0);
        // The publish return is unconditional even without a previous state.
        assert_eq!(s.go_to_publish_confirmation().1, 888);
    }

    /// `PrettifyPath` (`:693-713`): both separators strip, the 30-char
    /// truncation appends the ellipsis, short names pass through.
    #[test]
    fn the_path_prettifier_strips_and_truncates() {
        assert_eq!(prettify_path("C:/Users/me/pics/icon.png"), "icon.png");
        // `Path.DirectorySeparatorChar` + `AltDirectorySeparatorChar`: the
        // backslash is a separator only on Windows (on Unix both are '/').
        if cfg!(windows) {
            assert_eq!(prettify_path("C:\\Users\\me\\icon.png"), "icon.png");
        } else {
            assert_eq!(
                prettify_path("C:\\Users\\me\\icon.png"),
                "C:\\Users\\me\\icon.png"
            );
        }
        assert_eq!(prettify_path("icon.png"), "icon.png");
        let long = "a".repeat(31);
        assert_eq!(prettify_path(&long), format!("{}…", "a".repeat(30)));
        let exact = "b".repeat(30);
        assert_eq!(prettify_path(&exact), exact);
        // .NET counts UTF-16 code units: 15 emoji = 30 units pass through,
        // 16 emoji = 32 units truncate at 15 emoji (a scalar count would
        // keep all 16 — K9-16).
        let thirty_units = "😀".repeat(15);
        assert_eq!(prettify_path(&thirty_units), thirty_units);
        let thirty_two_units = "😀".repeat(16);
        assert_eq!(
            prettify_path(&thirty_two_units),
            format!("{}…", "😀".repeat(15))
        );
        // A trailing separator yields the empty tail.
        assert_eq!(prettify_path("C:/pics/"), "");
    }

    /// `UpdateImagePreview` (`:715-757`): >512 on EITHER axis rejects and
    /// clears the path; a failed load keeps the path but shows the
    /// default; a null dialog result changes nothing (`:686`).
    #[test]
    fn the_preview_rejects_oversized_images() {
        let mut s = WorkshopPublishInfoState::new(
            PublishedObjectKind::World, Some("W".into()), true, sample_tags(), None,
        );
        s.set_preview_image(Some("C:/pics/big.png".into()), Some((513, 100)));
        assert!(s.preview_image_path.is_none());
        assert!(s.preview_is_default);
        assert_eq!(s.preview_plate_contents(), None);
        // Exactly 512 passes.
        s.set_preview_image(Some("C:/pics/ok.png".into()), Some((512, 512)));
        assert_eq!(s.preview_plate_contents().as_deref(), Some("ok.png"));
        assert!(!s.preview_is_default);
        // Height alone rejects.
        s.set_preview_image(Some("C:/pics/tall.png".into()), Some((100, 513)));
        assert!(s.preview_image_path.is_none());
        // A failed decode keeps the path, shows the default.
        s.set_preview_image(Some("C:/pics/broken.png".into()), None);
        assert_eq!(s.preview_plate_contents().as_deref(), Some("broken.png"));
        assert!(s.preview_is_default);
        // A cancelled dialog changes nothing.
        s.set_preview_image(None, None);
        assert_eq!(s.preview_plate_contents().as_deref(), Some("broken.png"));
    }

    /// The description strip (`:491-523`): each hover source's key, the
    /// tag key's `NameKey + "Description"` concat, the disclaimer's
    /// unreachable branch (the strip keeps the default key), the clear
    /// back to the default.
    #[test]
    fn the_description_strip_follows_the_hover() {
        let mut s = WorkshopPublishInfoState::new(
            PublishedObjectKind::World, Some("W".into()), true, sample_tags(), None,
        );
        s.show_option_description(HoveredOption::Publicity(1));
        assert_eq!(s.description_key, "Workshop.SettingsPublicityFriendsOnlyDescription");
        s.show_option_description(HoveredOption::Tag(0));
        assert_eq!(s.description_key, "Workshop.TagLanguageDescription");
        s.show_option_description(HoveredOption::PreviewPlate);
        assert_eq!(s.description_key, "Workshop.PreviewImagePathDescription");
        s.show_option_description(HoveredOption::SteamDisclaimer);
        assert_eq!(s.description_key, "Workshop.InfoDescriptionDefault");
        s.clear_option_description();
        assert_eq!(s.description_key, "Workshop.InfoDescriptionDefault");
    }

    /// The grid layout (`:407-422`): 3 per row, row = i/3, col = i%3,
    /// HAlign col/2; the panel height is 44 * ceil(n/3). The publicity
    /// radio's order is Public/FriendsOnly/Private (`:359-364`).
    #[test]
    fn the_grid_and_radio_layouts_walk_the_source_formulas() {
        let (left, top, width, h) = tag_button_layout(4); // row 1, col 1
        assert_eq!(top, Style::px(44.0));
        assert_eq!(h, 0.5);
        assert_eq!(left, Style::pct(0.0));
        assert_eq!(width, Style::new(-8.0, (1.0 / 3.0) * 0.98));
        let (_, top0, _, h0) = tag_button_layout(0);
        assert_eq!(top0, Style::px(0.0));
        assert_eq!(h0, 0.0);
        assert_eq!(tag_panel_height(4), 88.0);
        assert_eq!(tag_panel_height(3), 44.0);
        assert_eq!(tag_panel_height(0), 0.0);
        assert_eq!(PUBLICITY_OPTIONS[0].0, WorkshopItemPublicSettingId::Public);
        assert_eq!(PUBLICITY_OPTIONS[2].0, WorkshopItemPublicSettingId::Private);
        let (_, _, h2) = publicity_button_layout(2);
        assert_eq!(h2, 1.0);
    }

    /// `UpdateScrollbar` (`:287-304`): the attach/detach flips the list
    /// width between -25 px and full; the disclaimer/faded colours match
    /// the source pairs (0.8 here, not the manage-controls 0.7).
    #[test]
    fn the_scrollbar_attaches_and_the_colours_match() {
        let mut s = WorkshopPublishInfoState::new(
            PublishedObjectKind::World, Some("W".into()), true, sample_tags(), None,
        );
        assert_eq!(s.update_scrollbar(false), Style::new(0.0, 1.0));
        assert!(!s.scrollbar_attached);
        assert_eq!(s.update_scrollbar(true), Style::new(-25.0, 1.0));
        assert!(s.scrollbar_attached);
        assert_eq!(s.update_scrollbar(true), Style::new(-25.0, 1.0));
        assert_eq!(s.update_scrollbar(false), Style::new(0.0, 1.0));
        assert!(!s.scrollbar_attached);
        assert_eq!(disclaimer_text_color(false), [0, 255, 255, 255]);
        assert_eq!(disclaimer_text_color(true), [224, 255, 255, 255]);
        let (bg, border) = faded_button_colors(false);
        assert_eq!(bg, color::mul([63, 82, 151, 255], 0.8));
        assert_eq!(bg, [50, 65, 120, 204]);
        assert_eq!(border, [0, 0, 0, 255]);
        let (bg, border) = faded_button_colors(true);
        assert_eq!(bg, [73, 94, 171, 255]);
        assert_eq!(border, FANCY_UI_FAT_BUTTON_MOUSE_OVER);
        // The subclass text keys.
        assert_eq!(PublishedObjectKind::World.instructions_text_key(), "Workshop.WorldPublishDescription");
        assert_eq!(PublishedObjectKind::ResourcePack.name_descriptor_text_key(), "Workshop.ResourcePackName");
    }

    /// `SupportedWorkshopTags` (`Social/Steam/SupportedWorkshopTags.cs:9-32`):
    /// the 15 world tags and the 9 pack tags in the source order.
    #[test]
    fn the_supported_tag_tables_match_the_steam_module() {
        let world = supported_tags(PublishedObjectKind::World);
        assert_eq!(world.len(), 15);
        assert_eq!(world[0].internal_name_for_apis, "Adventure Worlds");
        assert_eq!(world[14].name_key, "WorkshopTags.OtherWorlds");
        let packs = supported_tags(PublishedObjectKind::ResourcePack);
        assert_eq!(packs.len(), 9);
        assert_eq!(packs[0].name_key, "WorkshopTags.FromTerrariaMods");
        assert_eq!(packs[8].internal_name_for_apis, "Other Packs");
    }

    /// `OnInitialize`/`AddUIList`/`FillUIList` (`:75-126`) at 1600x900: the
    /// 600-wide outer at Top 200, the -100 panel, the -78 list container,
    /// the -10/-4 list, the 5 px row pitch and the five list children.
    #[test]
    fn the_form_layout_walks_the_source_element_tree() {
        let l = form_layout(Vec2::new(1600.0, 900.0), 4);
        assert_eq!(l.outer, [500.0, 200.0, 600.0, 700.0]);
        assert_eq!(l.panel, [500.0, 200.0, 600.0, 600.0]);
        // The UIPanel's default 12 px padding (`UIPanel.cs:32`) shrinks every
        // child: `Recalculate` lays children out in `Parent.GetInnerDimensions()`
        // (`UIElement.cs:287`). `_uiListRect` is then `Height -78` of that.
        assert_eq!(l.list_container, [512.0, 212.0, 576.0, 498.0]);
        assert_eq!(l.list, [517.0, 214.0, 566.0, 494.0]);
        assert_eq!(l.scrollbar, [1068.0, 218.0, 20.0, 486.0]);
        assert_eq!(l.separator, [512.0, 721.0, 576.0, 4.0]);
        assert_eq!(l.description, [512.0, 726.0, 576.0, 64.0]);
        assert_eq!(l.back, [500.0, 810.0, 290.0, 50.0]);
        assert_eq!(l.publish, [810.0, 810.0, 290.0, 50.0]);
        // The spacer at 214, then 5 px before each child.
        let tops: Vec<f32> = l.list_items.iter().map(|r| r[1]).collect();
        assert_eq!(tops, vec![214.0, 219.0, 288.0, 373.0, 470.0]);
        // `tag_panel_height(4) = 44*ceil(4/3) = 88`, plus 44 + 4.
        assert_eq!(l.list_items[4][3], 136.0, "88 + 44 + 4 with 4 tags");
        // No overflow with 4 tags: 64 + 80 + 92 + 136 + 5*5.
        assert_eq!(l.content_height, 397.0);
        assert!(l.content_height < l.list[3]);
        // 15 world tags overflow: 44*5 + 48.
        let tall = form_layout(Vec2::new(1600.0, 900.0), 15);
        assert_eq!(tall.list_items[4][3], 268.0);
        assert_eq!(tall.content_height, 529.0);
        assert!(tall.content_height > tall.list[3]);
    }

    /// The publicity/tag button formulas (`:385-424`): three per row, the
    /// 98 % width, the 2 % edge inset and the 34 px height.
    #[test]
    fn the_option_buttons_use_the_source_formulas() {
        let l = form_layout(Vec2::new(1600.0, 900.0), 4);
        let p0 = publicity_rect(l.list_items[3], 0);
        let p1 = publicity_rect(l.list_items[3], 1);
        let p2 = publicity_rect(l.list_items[3], 2);
        assert_eq!(p0[1], 421.0, "the inner panel starts at the plate bottom - 44");
        assert_eq!(p0[3], 34.0);
        assert!((p0[2] - 176.893_3).abs() < 0.01, "98%/3 of 566 - 8: {}", p0[2]);
        assert!((p0[0] - 528.32).abs() < 0.01, "2% left inset: {}", p0[0]);
        assert!((p1[0] - 711.553_3).abs() < 0.01, "centred: {}", p1[0]);
        assert!((p2[0] - 894.786_7).abs() < 0.01, "right edge inset: {}", p2[0]);
        let t1 = tag_rect(l.list_items[4], 4, 1);
        assert_eq!(t1[1], 518.0, "row 0 of the 44 px tag inner");
        assert!((t1[0] - 711.553_3).abs() < 0.01);
        let t3 = tag_rect(l.list_items[4], 4, 3);
        assert_eq!(t3[1], 562.0, "row 1 at +44");
    }

    /// `GroupOptionButton` title/icon colours (`GroupOptionButton.cs:
    /// 136-144,242-248`): publicity's HAlign 1 title sits at centre+8;
    /// the tag grid's HAlign .5 at the centre; the unselected icon is
    /// `Lerp(InventoryDefaultColor, White, .7) * .7`, not White.
    #[test]
    fn the_option_title_and_icon_tints_match_the_source() {
        let rect = [100.0, 0.0, 184.733_3, 34.0];
        // Publicity (HAlign 1): centre + 8.
        let tw = 38.0;
        let publicity_x = group_option_title_x(rect, 1.0, tw);
        assert!((publicity_x - (100.0 + 184.733_3 * 0.5 + 8.0 - tw * 0.5)).abs() < 0.01);
        // Tag grid (HAlign .5): the plain centre (the 16 px reduction and
        // the +16*0.5 both cancel).
        let tag_x = group_option_title_x(rect, 0.5, tw);
        assert!((tag_x - (100.0 + (184.733_3 - tw) * 0.5)).abs() < 0.01);
        // Unselected, non-hovered: Lerp(color, White, .7) * .7.
        assert_eq!(
            group_option_icon_tint(INVENTORY_DEFAULT_COLOR, 0.7, false, false),
            [137, 138, 156, 178]
        );
        // Hovered or selected: White.
        assert_eq!(
            group_option_icon_tint(INVENTORY_DEFAULT_COLOR, 0.7, true, false),
            [255; 4]
        );
        assert_eq!(
            group_option_icon_tint(INVENTORY_DEFAULT_COLOR, 0.7, false, true),
            [255; 4]
        );
    }

    /// The hit order (`UIElement.GetElementAt`): Back/Publish first, then the
    /// list children; `UIList.ViewPosition` shifts every row. K9-6.
    #[test]
    fn the_form_click_table_routes_each_element() {
        let l = form_layout(Vec2::new(1600.0, 900.0), 4);
        let at = |x: f32, y: f32| click_at(&l, 4, 0.0, Vec2::new(x, y));
        assert_eq!(at(600.0, 835.0), Some(FormClick::Back));
        assert_eq!(at(900.0, 835.0), Some(FormClick::Publish));
        // Publicity radio 0/1/2.
        let p1 = publicity_rect(l.list_items[3], 1);
        assert_eq!(
            at(p1[0] + 10.0, p1[1] + 10.0),
            Some(FormClick::Publicity(1))
        );
        // Tag 3.
        let t3 = tag_rect(l.list_items[4], 4, 3);
        assert_eq!(at(t3[0] + 10.0, t3[1] + 10.0), Some(FormClick::Tag(3)));
        // The preview plate (not the frame).
        let (_, plate) = preview_parts(l.list_items[2]);
        assert_eq!(
            at(plate[0] + 10.0, plate[1] + 10.0),
            Some(FormClick::Preview)
        );
        // The disclaimer group button.
        assert_eq!(
            at(l.list_items[1][0] + 10.0, l.list_items[1][1] + 10.0),
            Some(FormClick::Disclaimer)
        );
        // A scroll of 100 lifts the rows: the old top now hits nothing.
        assert_eq!(click_at(&l, 4, 100.0, Vec2::new(600.0, 835.0)), Some(FormClick::Back));
        assert_eq!(click_at(&l, 4, 100.0, Vec2::new(600.0, 600.0)), None);
        // The attached bar narrows `_uiListRect` and the list by 25 px; the
        // HAlign 0.5 re-centring leaves x at 517 in BOTH states
        // (`UIElement.cs:325-326`: detached 512+(576-566)/2, attached
        // 512+(551-541)/2).
        let tall = form_layout(Vec2::new(1600.0, 900.0), 15);
        let items = effective_items(&tall, true);
        assert_eq!(items[1][0], tall.list_items[1][0], "x stays 517");
        assert_eq!(items[1][0], 517.0);
        assert_eq!(items[1][2], tall.list_items[1][2] - 25.0);
        let container = effective_container(&tall, true);
        assert_eq!(container[2], 551.0, "ListBackground ends before the bar");
        // The bar's 20 px column (1068..1088) is its own target, not a tag.
        assert_eq!(click_at(&tall, 15, 0.0, Vec2::new(1085.0, 600.0)), None);
        // Unique hover ids: adjacent tags and the other elements all differ.
        let t0 = hit_id(&l, 4, 0.0, Vec2::new(tag_rect(l.list_items[4], 4, 0)[0] + 10.0,
            tag_rect(l.list_items[4], 4, 0)[1] + 10.0));
        let t1 = hit_id(&l, 4, 0.0, Vec2::new(tag_rect(l.list_items[4], 4, 1)[0] + 10.0,
            tag_rect(l.list_items[4], 4, 1)[1] + 10.0));
        assert_eq!(t0, Some(HIT_TAG_BASE));
        assert_eq!(t1, Some(HIT_TAG_BASE + 1));
        let p1 = publicity_rect(l.list_items[3], 1);
        let pi = hit_id(&l, 4, 0.0, Vec2::new(p1[0] + 10.0, p1[1] + 10.0));
        assert_eq!(pi, Some(HIT_PUBLICITY_BASE + 1));
        assert_ne!(pi, t0);
        let (_, plate) = preview_parts(l.list_items[2]);
        assert_eq!(
            hit_id(&l, 4, 0.0, Vec2::new(plate[0] + 10.0, plate[1] + 10.0)),
            Some(HIT_PREVIEW)
        );
    }

    /// `UIList.ScrollWheel` + the SetView clamp (`:72-78`): the wheel only
    /// moves a scrollable list, and the scroll never leaves `0..content-view`.
    #[test]
    fn the_form_wheel_clamps_to_the_content() {
        let mut s = WorkshopPublishInfoState::new(
            PublishedObjectKind::World,
            Some("W".into()),
            true,
            supported_tags(PublishedObjectKind::World),
            None,
        );
        let l = form_layout(Vec2::new(1600.0, 900.0), s.tags.len());
        // The 15-tag content overflows by 35 px, so the first notch clamps
        // at content - viewport.
        assert_eq!(l.content_height - l.list[3], 35.0);
        assert!(wheel(&l, &mut s, Vec2::new(600.0, 400.0), -1));
        assert_eq!(s.scroll, 35.0);
        // A huge up-scroll clamps at 0.
        wheel(&l, &mut s, Vec2::new(600.0, 400.0), 100);
        assert_eq!(s.scroll, 0.0);
        // A huge down-scroll clamps at content - viewport.
        wheel(&l, &mut s, Vec2::new(600.0, 400.0), -100);
        assert_eq!(s.scroll, (l.content_height - l.list[3]).max(0.0));
        // With 4 tags nothing overflows, so the wheel does not move it.
        let mut short = WorkshopPublishInfoState::new(
            PublishedObjectKind::World,
            Some("W".into()),
            true,
            supported_tags(PublishedObjectKind::ResourcePack)[..4].to_vec(),
            None,
        );
        let l = form_layout(Vec2::new(1600.0, 900.0), 4);
        wheel(&l, &mut short, Vec2::new(600.0, 400.0), -1);
        assert_eq!(short.scroll, 0.0);
    }

    /// c2610 — a non-wrapped `UIText`'s box is `(large ? 32 : 16) * scale`
    /// (`UIText.cs:187`), not the 29 px `Mouse_Text` line spacing: the
    /// GroupOptionButton title centres against 16 px (34 px button → y = 7)
    /// and the 80 px preview plate's captions against 16 px (y = 30).
    #[test]
    fn non_wrapped_text_box_is_sixteen_pixels_not_the_line_spacing() {
        assert_eq!(non_wrapped_text_height(1.0, false), 16.0);
        assert!((non_wrapped_text_height(0.85, false) - 13.6).abs() < 1e-6);
        assert_eq!(non_wrapped_text_height(1.0, true), 32.0);
        let button = [0.0, 0.0, 184.733_3, 34.0];
        let lh = non_wrapped_text_height(1.0, false);
        let y = button[1] + (button[3] - lh) * 0.5 - 2.0;
        assert_eq!(y, 7.0, "the 16 px box: (34-16)/2 - 2 (`UIText.cs:187,138`)");
        let plate = [0.0, 0.0, 400.0, 80.0];
        let ty = plate[1] + (plate[3] - lh) * 0.5 - 2.0;
        assert_eq!(ty, 30.0, "the 16 px box in the 80 px preview plate");
    }

    /// c2611 — the description strip (`AWorkshopPublishInfoState.cs:558-581`)
    /// sets Padding 4/4/4 and leaves PaddingBottom at the `UIElement` default
    /// 0; the wrapped `UIText` adds `WrappedTextBottomPadding` 20 * 0.85 =
    /// 17 (`UIText.cs:87,183`) and `MinHeight` also carries PaddingTop 4.
    /// The 2-line en-US block (2 * 29 * 0.85 = 49.3) is 49.3 + 17 + 4 =
    /// 70.3 > 64, so the VAlign-1 box grows UP: y0 = 726 + 64 - 70.3 + 4 =
    /// 723.7, first line pen 722.0 (vs the old 726 + 4 = 730 top).
    #[test]
    fn description_strip_grows_up_with_the_wrapped_bottom_padding() {
        let plate = [512.0, 726.0, 576.0, 64.0];
        let padding = [4.0, 4.0, 4.0, 0.0];
        let lh = 29.0 * 0.85;
        // Two standard 29 px rows measure 2 * lh (no Padding.Height floor above
        // LineSpacing on the stock Mouse_Text font).
        let y0 = wrapped_bottom_y0(plate, padding, 0.85, 2.0 * lh);
        assert!((y0 - 723.7).abs() < 1e-3, "y0 = {y0}");
        let pen = y0 - 2.0 * 0.85;
        assert!((pen - 722.0).abs() < 1e-3, "first-line pen = {pen}");
        // One line (24.65 + 21 = 45.65 < 64) keeps the parent height: the
        // box stays 64 tall, y0 = 726 + 4.
        assert_eq!(wrapped_bottom_y0(plate, padding, 0.85, lh), 730.0);
    }

    /// C1000 — `ChatManager.GetStringSize` (`ChatManager.cs:191-200`) uses
    /// each row's `MeasureString(row).Y` (including the glyph `Padding.Height`
    /// floor, `DynamicSpriteFont.cs:311`) as `max(i*LineSpacing*scale +
    /// MeasureString(row).Y*scale)`, not `lines * LineSpacing`. When the last
    /// (or any) row measures taller than LineSpacing, the VAlign-1 block grows
    /// up further than the old `lines * lh` formula.
    #[test]
    fn a5_c1000_wrapped_bottom_uses_measured_row_heights() {
        use crate::assets::{FontGlyph, UiFont};
        let mut font = UiFont {
            line_spacing: 16.0,
            spacing: 0.0,
            fallback: '?',
            glyphs: Default::default(),
        };
        // 'a' has Padding.Height 60 > LineSpacing 16; 'b' is a normal 12 px
        // glyph (still floored to LineSpacing 16).
        for (c, pad_h) in [('a', 60.0f32), ('b', 0.0f32)] {
            font.glyphs.insert(
                c,
                FontGlyph {
                    uv: [0.0; 4],
                    w: 8.0,
                    h: 12.0,
                    pad: [0.0, 0.0, 0.0, pad_h],
                    kerning: [0.0, 8.0, 0.0],
                    layer: 1,
                },
            );
        }
        let mut lookups = assets::Lookups::default();
        lookups.ui_font = Some(font);
        let scale = 0.85;
        let lh = text::line_height(&lookups) * scale;
        // Row 0 "a": 0*16 + 60 = 60 (scaled 51). Row 1 "b": 16 + 16 = 32
        // (scaled 27.2). GetStringSize max = 60 * 0.85 = 51, NOT 2*lh = 27.2
        // and NOT lh + MeasureString(last).Y = 27.2.
        let rows = ["a", "b"];
        let text_h = wrapped_text_height(&lookups, &rows, scale, lh);
        assert!((text_h - 60.0 * scale).abs() < 1e-3, "text_h = {text_h}");
        let plate = [512.0, 726.0, 576.0, 64.0];
        let padding = [4.0, 4.0, 4.0, 0.0];
        let y0 = wrapped_bottom_y0(plate, padding, scale, text_h);
        let expected = 726.0 + 64.0 - (text_h + 20.0 * scale + 4.0) + 4.0;
        assert!((y0 - expected).abs() < 1e-3, "y0 = {y0}, expected = {expected}");
        let old_y0 = wrapped_bottom_y0(plate, padding, scale, rows.len() as f32 * lh);
        assert!(old_y0 - y0 > 6.0, "old formula is short by {} px", old_y0 - y0);
    }

    /// c2612 — `UIElement.GetElementAt` (`UIElement.cs:330-358`) only descends
    /// into a child when every ancestor `ContainsPoint`s the pointer; `UIList`
    /// is its own rect (`UIList.cs:56-63`), so a list item's hover highlight
    /// and description cannot fire from the overlap band above the list.
    #[test]
    fn list_item_hover_requires_the_pointer_inside_the_list_viewport() {
        let list = [517.0, 260.0, 566.0, 400.0];
        let item = [517.0, 250.0, 566.0, 80.0];
        // Inside both: hovered.
        assert!(list_item_hover(Vec2::new(600.0, 300.0), list, item));
        // Inside the item rect's top 10 px band above the list: not hovered
        // (the list clips it and the UIList ContainsPoint fails).
        assert!(!list_item_hover(Vec2::new(600.0, 255.0), list, item));
        // Inside the list but outside the item: not hovered.
        assert!(!list_item_hover(Vec2::new(600.0, 400.0), list, item));
        // Left of the list inside the item rect: not hovered.
        assert!(!list_item_hover(Vec2::new(400.0, 300.0), list, item));
    }

    /// c23483 — a `GroupOptionButton` title wider than the 16 px-reduced box:
    /// the non-wrapped `UIText`'s `MinWidth = _textSize.X` (`UIText.cs:189`)
    /// clamps the box UP to the label (`UIElement.cs:317-325`), so the
    /// publicity button (HAlign 1) puts the widened box's left edge at
    /// `rect.right - text_w` and the tag grid (HAlign 0.5) stays centred.
    #[test]
    fn option_title_widens_the_reduced_box_to_the_label_width() {
        let rect = [100.0, 0.0, 100.0, 34.0]; // reduced box = 84 px
        // Fits the reduced box: the 16 px reduction shifts by 16*HAlign.
        assert_eq!(group_option_title_x(rect, 1.0, 38.0), 139.0);
        assert_eq!(group_option_title_x(rect, 0.5, 38.0), 131.0);
        // Wider than the reduced box (84): the box widens to the label.
        let wide = 120.0;
        assert_eq!(group_option_title_x(rect, 1.0, wide), 80.0);
        assert_eq!(group_option_title_x(rect, 0.5, wide), 90.0);
    }

    /// c23485 — the preview frame draws `workshop_default_preview` only while
    /// `state.preview_is_default` holds; a decoded preview (`:755-763`) must
    /// not fall back to `DefaultPreviewImage` (`:739-749`, `:760-763`).
    #[test]
    fn preview_frame_draws_the_default_sheet_only_while_preview_is_default() {
        let default = tr_render::SheetRect {
            x: 0,
            y: 0,
            width: 72,
            height: 72,
            plain_frame: (0, 0),
        };
        assert_eq!(
            preview_frame_sheet(true, Some(default)).map(|s| s.width),
            Some(72)
        );
        assert!(preview_frame_sheet(false, Some(default)).is_none());
        assert!(preview_frame_sheet(true, None).is_none());
    }

    /// A08-0397 — `CreateStylizedCategoryPanel` (`:439-476`): the header
    /// `UIText` (`:462-474`, Top 5, Height 44, appended last) is checked by
    /// `GetElementAt` before `innerPanel`, so its bottom row (`plate.y+48`)
    /// belongs to the title, not the top button row that starts there.
    #[test]
    fn a08_0397_category_title_owns_the_top_button_row() {
        let l = form_layout(Vec2::new(1600.0, 900.0), 4);
        // Publicity panel at y=373: title box 378..422, buttons start 421.
        let p0 = publicity_rect(l.list_items[3], 0);
        assert_eq!(p0[1], 421.0);
        let px = p0[0] + 10.0;
        assert!(category_title_hit(l.list_items[3], Vec2::new(px, 421.0)));
        assert_eq!(click_at(&l, 4, 0.0, Vec2::new(px, 421.0)), None);
        assert_eq!(hit_id(&l, 4, 0.0, Vec2::new(px, 421.0)), None);
        assert_eq!(
            click_at(&l, 4, 0.0, Vec2::new(px, 422.0)),
            Some(FormClick::Publicity(0))
        );
        assert_eq!(
            hit_id(&l, 4, 0.0, Vec2::new(px, 422.0)),
            Some(HIT_PUBLICITY_BASE)
        );
        // Tag row 0 starts at 470+48 = 518; the title box ends at 519.
        let t0 = tag_rect(l.list_items[4], 4, 0);
        assert_eq!(t0[1], 518.0);
        let tx = t0[0] + 10.0;
        assert_eq!(click_at(&l, 4, 0.0, Vec2::new(tx, 518.0)), None);
        assert_eq!(
            click_at(&l, 4, 0.0, Vec2::new(tx, 519.0)),
            Some(FormClick::Tag(0))
        );
        // Row 1 (y=562) is below the title box and still hits.
        let t3 = tag_rect(l.list_items[4], 4, 3);
        assert_eq!(t3[1], 562.0);
        assert_eq!(
            click_at(&l, 4, 0.0, Vec2::new(t3[0] + 10.0, 562.0)),
            Some(FormClick::Tag(3))
        );
        // Hover highlight uses the same gate, with the list-viewport gate.
        assert!(!option_button_hover(
            Vec2::new(px, 421.0),
            l.list,
            l.list_items[3],
            p0
        ));
        assert!(option_button_hover(
            Vec2::new(px, 422.0),
            l.list,
            l.list_items[3],
            p0
        ));
        assert!(!option_button_hover(
            Vec2::new(tx, 518.0),
            l.list,
            l.list_items[4],
            t0
        ));
        assert!(option_button_hover(
            Vec2::new(tx, 519.0),
            l.list,
            l.list_items[4],
            t0
        ));
        assert!(option_button_hover(
            Vec2::new(t3[0] + 10.0, 562.0),
            l.list,
            l.list_items[4],
            t3
        ));
        // Outside the list viewport the button never hovers.
        assert!(!option_button_hover(
            Vec2::new(px, 422.0),
            [517.0, 500.0, 566.0, 100.0],
            l.list_items[3],
            p0
        ));
    }

    /// A08-0398 — `CreateSteamDisclaimer` (`:212-255`): the nested 60-px
    /// `UIElement` (`:226-233`, VAlign 1) is the `GetElementAt` target for
    /// the disclaimer's bottom 60 px; only the top 4 px return the
    /// `GroupOptionButton` itself, so `UserInterface.Update` re-fires
    /// `MouseOver` when the pointer crosses `button.y+4`.
    #[test]
    fn a08_0398_disclaimer_hover_id_splits_at_the_nested_child() {
        let l = form_layout(Vec2::new(1600.0, 900.0), 4);
        let item = l.list_items[1];
        assert_eq!(item[3], 64.0);
        let x = item[0] + 10.0;
        assert_eq!(
            hit_id(&l, 4, 0.0, Vec2::new(x, item[1])),
            Some(HIT_DISCLAIMER)
        );
        assert_eq!(
            hit_id(&l, 4, 0.0, Vec2::new(x, item[1] + 3.0)),
            Some(HIT_DISCLAIMER)
        );
        assert_eq!(
            hit_id(&l, 4, 0.0, Vec2::new(x, item[1] + 4.0)),
            Some(HIT_DISCLAIMER_BODY)
        );
        assert_eq!(
            hit_id(&l, 4, 0.0, Vec2::new(x, item[1] + 63.0)),
            Some(HIT_DISCLAIMER_BODY)
        );
        // The click table still covers the whole 64 px group button.
        assert_eq!(
            click_at(&l, 4, 0.0, Vec2::new(x, item[1] + 3.0)),
            Some(FormClick::Disclaimer)
        );
        assert_eq!(
            click_at(&l, 4, 0.0, Vec2::new(x, item[1] + 4.0)),
            Some(FormClick::Disclaimer)
        );
    }

    /// A08-0400 — `UIImage.ScaleToFit` (`UIImage.cs:86-89`) draws into the
    /// int-truncated `CalculatedStyle.ToRectangle()` (`CalculatedStyle.cs:15-18`).
    /// At an odd logical screen width the frame's x carries .5; the preview
    /// rect must truncate it rather than keep the half pixel.
    #[test]
    fn a08_0400_preview_image_rect_truncates_like_to_rectangle() {
        let l = form_layout(Vec2::new(1601.0, 900.0), 4);
        let (frame, _) = preview_parts(l.list_items[2]);
        assert_eq!(frame[0].fract(), 0.5, "frame = {frame:?}");
        let inner = preview_image_rect(frame);
        assert_eq!(
            inner,
            [
                (frame[0] + 2.0).trunc(),
                (frame[1] + 2.0).trunc(),
                68.0,
                68.0
            ]
        );
        assert_eq!(inner[0], frame[0].trunc() + 2.0);
        assert!(inner.iter().all(|v| v.fract() == 0.0));
        // Even screen width: no fractional part either way.
        let even = form_layout(Vec2::new(1600.0, 900.0), 4);
        let (f2, _) = preview_parts(even.list_items[2]);
        assert_eq!(f2[0].fract(), 0.0);
        assert_eq!(preview_image_rect(f2), [f2[0] + 2.0, f2[1] + 2.0, 68.0, 68.0]);
    }
}
