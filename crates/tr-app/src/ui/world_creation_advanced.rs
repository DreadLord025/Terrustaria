//! The Advanced world-creation tab (`UIWorldCreationAdvanced`,
//! `GameContent/UI/States/UIWorldCreationAdvanced.cs:16-532`) — W4-d85
//! row 11. The 500-wide root at Top 202 (MaxHeight 400), the -102 panel,
//! the randomize icon + seed plate row, the 6-per-row 60x60 seed-option
//! grid (the ten `WorldGenerationOptions` registrations), the 88 px
//! description panel with its title/separator/body, and the fat Apply
//! panel. The secret-seed button appears in the grid's next cell when a
//! micro seed is entered or parked (`RefreshSecretSeedButton`, `:164-204`).
//!
//! The option toggles run the draft's `toggle_seed_option` (the
//! `AWorldGenerationOption.Enabled` cascades — Normal clears the rest,
//! Everything carries its seven dependencies); the seed plate opens the
//! same `UI.EnterSeed` keyboard the base screen uses, and the icon
//! randomizes through `Main.rand` (`RandomizeSeed`, `UIWorldCreation.cs:
//! 532-539`).
//!
//! Deviations (docs/ANALYSIS.md "Advanced world creation (W4-d85)"): the
//! special-seed ring / particle systems (`DrawSeedSystems`,
//! `DrawSpecialSeedRingCallback`) are not drawn; the gamepad snap points
//! are out of scope (§J.3); the option list's scrollbar only exists under
//! `allowScrolling` (the ctor default false — the base screen's entry,
//! `:53`), so the port draws no scrollbar and the grid never scrolls
//! (10 options + the secret cell fit the 2-row region).

use glam::Vec2;
use tr_render::SpriteRenderer;

use super::text;
use super::uistate::{self, Style};
use super::world_creation::NewWorldDraft;
use super::{color, in_rect, panel};
use crate::assets::Lookups;
use crate::lang;
use tr_core::seeds::OPTION_TABLE;

/// The option grid's column count (`AddSpecialSeedOptions`'s `num = 6`,
/// `:215`).
pub const COLUMNS: usize = 6;
/// The option button size (`CreateButton`, `:266-268`).
pub const BUTTON: f32 = 60.0;
/// The row pitch (`:229` — `num3 * 67 + 3`).
pub const ROW_PITCH: f32 = 67.0;

/// The Everything icon's glitch walker — `WorldSeedOption_Everything.
/// ProvideUIElement`'s `UIImageFramed` closure (`WorldSeedOption_
/// Everything.cs:69-98`): a 7x16 frame sheet, the counter trips on
/// `Main.rand.Next(min, max + 1)` — frame 0 holds 15..120 ticks, every
/// other frame advances after 3 (`Next(3, 4)` is always 3) — and frames
/// 4/8/12 roll a 1-in-3 variation re-pick (`Next(7)`). The C# state lives
/// in the button's closure (one per `UIWorldCreationAdvanced` ctor); the
/// port keeps it on the App and resets it at the screen's entry.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EverythingGlitch {
    /// `glitchFrameCounter` — the ticks since the last frame advance.
    pub counter: i32,
    /// `glitchFrame` — the sheet row, 0..15.
    pub frame: i32,
    /// `glitchVariation` — the sheet column, 0..6.
    pub variation: i32,
}

impl EverythingGlitch {
    /// The closure's `OnUpdate` body (`:75-96`), one UI tick. `rng` is the
    /// bare `Main.rand` stand-in (the front end runs outside every swap).
    pub fn tick(&mut self, rng: &mut tr_core::UnifiedRandom) {
        let (min, max) = if self.frame == 0 { (15, 120) } else { (3, 3) };
        self.counter += 1;
        if self.counter >= rng.next_range(min, max + 1) {
            self.counter = 0;
            self.frame = (self.frame + 1) % 16;
            if matches!(self.frame, 4 | 8 | 12) && rng.next_range(0, 3) == 0 {
                self.variation = rng.next_range(0, 7);
            }
        }
    }
}

/// The Everything sheet's frame cell — `Utils.Frame(7, 16, variation,
/// frame)` (`Utils.cs:1344-1349`): integer cell size `width/7 × height/16`,
/// the cell at `(cellW * variation, cellH * frame)`. `UIImageFramed` draws
/// at the cell's own size (`UIImageFramed.cs:20-21`), not the sheet's.
pub fn everything_frame_src(sheet: &tr_render::SheetRect, glitch: EverythingGlitch) -> [f32; 4] {
    let cw = sheet.width / 7;
    let ch = sheet.height / 16;
    [
        (cw * glitch.variation as u32) as f32,
        (ch * glitch.frame as u32) as f32,
        cw as f32,
        ch as f32,
    ]
}

/// The `KeyName` per registration (`WorldSeedOption_*.cs:5-7`) — the
/// localization keys (`UI.{KeyName}` / `UI.{KeyName}_Title`) and the icon
/// sheet names (`Images/UI/WorldCreation/{KeyName}`,
/// `AWorldGenerationOption.cs:57-61`).
pub const KEY_NAMES: [&str; 10] = [
    "Seed_Normal",
    "Seed_NotTheBees",
    "Seed_Drunk",
    "Seed_Celebration",
    "Seed_TheConstant",
    "Seed_ForTheWorthy",
    "Seed_NoTraps",
    "Seed_Remix",
    "Seed_Everything",
    "Seed_Skyblock",
];

/// The description key of option `i` (`AWorldGenerationOption.Load`,
/// `:57`).
pub fn description_key(i: usize) -> String {
    format!("UI.{}", KEY_NAMES[i])
}

/// The title key of option `i` (`:58`).
pub fn title_key(i: usize) -> String {
    format!("UI.{}_Title", KEY_NAMES[i])
}

// --- Geometry (`BuildPage` → `MakeInfoMenu`, `:77-133`) -----------------------

/// The root: `Width 500`, `Height (-200, 1)` clamped to MaxHeight 400,
/// `Top 202`, `HAlign 0.5` (`:80-91`).
pub fn root_rect(screen: Vec2) -> [f32; 4] {
    uistate::resolve_with_max_h(
        [0.0, 0.0, screen.x, screen.y],
        Style::px(0.0),
        Style::px(202.0),
        Style::px(500.0),
        Style::new(-200.0, 1.0),
        0.5,
        0.0,
        0.0,
        0.0,
        500.0,
        400.0, // `MaxHeight = 400` when !allowScrolling (`:90`)
        [0.0; 4],
    )
}

/// The panel: `Width 100%`, `Height (-102, 1)`, padding 0 (`:94-100`).
pub fn panel_rect(root: &[f32; 4]) -> [f32; 4] {
    [root[0], root[1], root[2], root[3] - 102.0]
}

/// The info container's inner rect: the panel's `PaddingTop 8 /
/// PaddingBottom 12` column (`:103-113`) then the `SetPadding(10)` info
/// element with `PaddingTop/Bottom = 0` (`:119-128`).
pub fn info_rect(panel: &[f32; 4]) -> [f32; 4] {
    let column = uistate::inner(*panel, [0.0, 8.0, 0.0, 12.0]);
    uistate::inner(column, [10.0, 0.0, 10.0, 0.0])
}

/// The randomize button: 40x40 at HAlign 0, Top 0 (`AddSeedButtons`,
/// `:405-412`).
pub fn random_rect(info: &[f32; 4]) -> [f32; 4] {
    [info[0], info[1], 40.0, 40.0]
}

/// The seed plate: `Width (-44, 1)`, `Left 44`, Height 40 (the
/// `UICharacterNameButton` default, `UICharacterNameButton.cs:37`),
/// `DistanceFromTitleToOption = 29` (`:425-432`).
pub fn seed_plate_rect(info: &[f32; 4]) -> [f32; 4] {
    [info[0] + 44.0, info[1], info[2] - 44.0, 40.0]
}

/// The option list area: `Width (-48, 1)`, `Height (-138, 1)`, `Top 44`,
/// `Left 24` (`AddListArea`, `:138-146`).
pub fn list_rect(info: &[f32; 4]) -> [f32; 4] {
    [info[0] + 24.0, info[1] + 44.0, info[2] - 48.0, info[3] - 138.0]
}

/// The seed-button region's height (`:217-221`):
/// `ceil(count / 6) * 70 - 10` — 2 rows for the 10 options (130), the
/// secret cell rides the same region.
pub fn region_height(option_count: usize) -> f32 {
    (option_count as f32 / COLUMNS as f32).ceil() * 70.0 - 10.0
}

/// Option button `i`'s rect (`:226-229`): `HAlign = (i % 6) / 5`,
/// `Top = (i / 6) * 67 + 3`, 60x60.
pub fn option_rect(list: &[f32; 4], i: usize) -> [f32; 4] {
    let col = i % COLUMNS;
    let row = i / COLUMNS;
    let x = list[0] + (list[2] - BUTTON) * (col as f32 / 5.0);
    [x, list[1] + row as f32 * ROW_PITCH + 3.0, BUTTON, BUTTON]
}

/// Whether the secret-seed button shows (`RefreshSecretSeedButton`'s flag,
/// `UIWorldCreationAdvanced.cs:167`):
/// `SecretSeedsTracker.SeedsForInterface.Count > 0 || HasEnteredSpecialSeed
/// || HasDisabledSecretSeed`. `tracked` is the persisted tracker snapshot
/// (`Settings::secret_seeds`, the same list `SecretSeedsState::tracked`
/// mirrors in `app/mod.rs`).
pub fn secret_button_shows_with_tracker(draft: &NewWorldDraft, tracked: &[String]) -> bool {
    !tracked.is_empty()
        || draft.has_entered_special_seed()
        || draft.has_disabled_secret_seed()
}

/// [`secret_button_shows_with_tracker`] without the persisted tracker
/// snapshot. The live `flow.rs` draw/click/hit paths pass
/// `app.settings.secret_seeds` through the `*_with_tracker` variants; this
/// draft-only shape remains for tests and draft-only callers.
pub fn secret_button_shows(draft: &NewWorldDraft) -> bool {
    secret_button_shows_with_tracker(draft, &[])
}

/// The secret-seed button's rect (`:169-178`): the cell after the last
/// option — `HAlign = (count % 6) / 5`, `Top = (count / 6) * 67 + 3`.
pub fn secret_rect(list: &[f32; 4], option_count: usize) -> [f32; 4] {
    option_rect(list, option_count)
}

/// The description panel: `HAlign 0.5, VAlign 1, Width (0, 1),
/// Height 88, Top 2` (`AddDescriptionPanel`, `:312-320`).
pub fn description_rect(info: &[f32; 4]) -> [f32; 4] {
    [info[0], info[1] + info[3] - 88.0 + 2.0, info[2], 88.0]
}

/// The Apply panel: `Width (-10, 0.5)`, `Height 50`, `VAlign 1`,
/// `HAlign 0.5`, `Top -43` (`MakeBackAndCreatebuttons`, `:454-461`).
pub fn apply_rect(root: &[f32; 4]) -> [f32; 4] {
    let w = root[2] * 0.5 - 10.0;
    [
        root[0] + root[2] * 0.5 - w * 0.5,
        root[1] + root[3] - 43.0 - 50.0,
        w,
        50.0,
    ]
}

// --- The description text -----------------------------------------------------

/// What the pointer is over this frame — the C# `_lastElementHover` element
/// identity (`UserInterface.Update`, `UserInterface.cs:209-216`): a change
/// fires the old element's `MouseOut` (`ClearOptionDescription`, `:397-400`)
/// before the new element's `MouseOver` (`ShowOptionDescription`, `:363-395`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HoverTarget {
    Option(usize),
    Secret,
    SeedPlate,
    Randomize,
}

/// The hovered element's (title, description) pair
/// (`ShowOptionDescription`/`ClearOptionDescription`, `:360-400`): an
/// option's own keys, the seed plate's `UI.WorldDescriptionSeed`, the
/// randomize icon's `UI.WorldCreationRandomizeSeedDescription`, the
/// secret button's joined-seed string under
/// `UI.WorldDescriptionSecretSeeds_Title`, else the default pair.
///
/// `ShowOptionDescription` writes the title only when the hovered element's
/// `Key + "_Title"` exists (`:374-376`, `:388-395`): the seed plate's
/// `UI.WorldDescriptionSeed` has no `_Title` key, so hovering it changes the
/// body only and the title stays as before (c2620). Moving off any element
/// fires its `MouseOut` -> `ClearOptionDescription` first
/// (`UserInterface.cs:209-216`).
pub fn hover_description(
    secret_shows: bool,
    root: &[f32; 4],
    mouse: Vec2,
    joined_seeds: &str,
    latch: &mut HoverLatch,
) -> (String, String) {
    let panel = panel_rect(root);
    let info = info_rect(&panel);
    let list = list_rect(&info);
    let target = if let Some(i) = (0..OPTION_TABLE.len())
        .find(|&i| in_rect(mouse, option_rect(&list, i)))
    {
        Some(HoverTarget::Option(i))
    } else if secret_shows && in_rect(mouse, secret_rect(&list, OPTION_TABLE.len())) {
        Some(HoverTarget::Secret)
    } else if in_rect(mouse, seed_plate_rect(&info)) {
        Some(HoverTarget::SeedPlate)
    } else if in_rect(mouse, random_rect(&info)) {
        Some(HoverTarget::Randomize)
    } else {
        None
    };
    // `UserInterface.Update` (`UserInterface.cs:209-216`): a hovered-element
    // change runs the previous element's MouseOut (`ClearOptionDescription`,
    // `:397-400`) before the new one's MouseOver.
    latch.advance_hover(target);
    match target {
        Some(HoverTarget::Option(i)) => {
            // OnMouseOver of the element: `ShowOptionDescription`
            // (`UIWorldCreationAdvanced.cs:201-204`) sets its title.
            let title = latch.show_option_title(&title_key(i));
            (title, lang::text(&description_key(i)))
        }
        Some(HoverTarget::Secret) => {
            // `ShowSecretSeedDescription` (`:380-386`) sets the title and
            // body unconditionally.
            let title = latch.set_current_title("UI.WorldDescriptionSecretSeeds_Title");
            (title, joined_seeds.to_string())
        }
        Some(HoverTarget::SeedPlate) => {
            // The plate's `Description` is `UI.WorldDescriptionSeed` (`:429`);
            // `ShowOptionDescription` (`:376`) looks for its `_Title` key, and
            // no `UI.WorldDescriptionSeed_Title` ships in the localization —
            // only the body changes.
            let title = latch.show_option_title("UI.WorldDescriptionSeed_Title");
            (title, lang::text("UI.WorldDescriptionSeed"))
        }
        Some(HoverTarget::Randomize) => {
            // `Language.GetText(Description.Key + "_Title")` (`:373`):
            // `UI.WorldCreationRandomizeSeedDescription_Title` = "Randomize"
            // (`en-US.json:322`).
            let title =
                latch.show_option_title("UI.WorldCreationRandomizeSeedDescription_Title");
            (title, lang::text("UI.WorldCreationRandomizeSeedDescription"))
        }
        None => {
            // No element hovered: the panel keeps its ctor title
            // `UI.WorldDescriptionDefault` until the first hover-out, when
            // `ClearOptionDescription` switches it to
            // `UI.WorldDescriptionDefault_Title` (`UIWorldCreationAdvanced.cs:
            // 397-400`, the `:326` ctor default).
            let title = latch.current_title();
            (title, lang::text("UI.WorldDescriptionDefault"))
        }
    }
}

/// The Advanced screen's two persisted hover latches (the `NewWorldDraft::
/// back_hovered_ever` pattern, `world_creation.rs:92-98`):
///
/// * [`HoverLatch::apply_bg`] — the Apply panel's `FadedMouseOut` restore
///   (`UIWorldCreationAdvanced.cs:496`): the ctor's `new Color(63, 82, 151)
///   * 0.7f` (`UIPanel.cs:20`) until the panel is hovered once, then
///   `new Color(63, 82, 151) * 0.8f` (`TEXT_PANEL_BG_AFTER_HOVER_OUT`) and
///   the hover pair `new Color(73, 94, 171)` / `Colors.FancyUIFatButton-
///   MouseOver` (`:490-491`) only while the pointer is on it.
/// * [`HoverLatch::description_title`] — the description panel's title starts
///   as `Language.GetText("UI.WorldDescriptionDefault")` (`:326`) and only
///   `ClearOptionDescription`'s first hover-out swaps it to
///   `UI.WorldDescriptionDefault_Title` (`:397-400`).
///
/// C# `_titleText` is a persisted `UIText` (`:326`): `ShowOptionDescription`
/// (`:388-395`) rewrites it only when the hovered element's `Key + "_Title"`
/// exists (`:376`), so the latch also carries the current title text
/// (`title`) that a seed-plate hover (no `UI.WorldDescriptionSeed_Title` key)
/// must leave untouched (c2620).
///
/// The port keeps both latches on the shared [`NewWorldDraft`]
/// (`advanced_hover`, `world_creation.rs`): [`HoverLatch::apply_bg`] feeds
/// `draw_screen`'s Apply background and [`HoverLatch::description_title`]
/// the description fallback; the draft rides the tab hops, so the C#
/// state-object lifetime is preserved — `enter_front` clears the latch on a
/// fresh open (C# `ClickAdvancedSeedMenu` constructs a new
/// `UIWorldCreationAdvanced`, `UIWorldCreation.cs:509-515`) and keeps it on
/// the SecretSeeds/keyboard Back hops (c23532).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HoverLatch {
    /// The Apply panel has been hovered at least once (`apply_hovered_ever`).
    pub apply_hovered_ever: bool,
    /// An element is hovered this frame (the `OnMouseOver` half).
    element_hovered: bool,
    /// The first hover→idle transition has been seen
    /// (`ClearOptionDescription`'s effect is now sticky, `:397-400`).
    pub description_defaulted: bool,
    /// The element the pointer was over last frame (`_lastElementHover`,
    /// `UserInterface.cs:209-216`): a change runs the old element's MouseOut
    /// (`ClearOptionDescription`) before the new element's MouseOver.
    hovered: Option<HoverTarget>,
    /// The `_titleText` string currently shown. `None` until the first write
    /// — the ctor's `Language.GetText("UI.WorldDescriptionDefault")`
    /// (`:326`) still stands.
    title: Option<String>,
}

#[allow(dead_code)] // `apply_bg`/`description_title` are read by `draw_screen`
impl HoverLatch {
    /// The Apply panel's background for this frame (`:490-496`).
    pub fn apply_bg(&mut self, hovered: bool) -> [u8; 4] {
        if hovered {
            self.apply_hovered_ever = true;
        }
        if self.apply_hovered_ever {
            uistate::TEXT_PANEL_BG_AFTER_HOVER_OUT
        } else {
            uistate::TEXT_PANEL_BG
        }
    }

    /// Feeds one frame's "some element is hovered" state and returns the
    /// description panel's fallback title key: `UI.WorldDescriptionDefault`
    /// until the first hover-out, `UI.WorldDescriptionDefault_Title` after
    /// (`:326`, `:399`).
    pub fn description_title(&mut self, element_hovered: bool) -> &'static str {
        if element_hovered {
            self.element_hovered = true;
        } else if self.element_hovered {
            self.element_hovered = false;
            self.description_defaulted = true;
        }
        if self.description_defaulted {
            "UI.WorldDescriptionDefault_Title"
        } else {
            "UI.WorldDescriptionDefault"
        }
    }

    /// `UserInterface.Update`'s hovered-element transition (`UserInterface.cs:
    /// 209-216`): when the element under the pointer changes, the old
    /// element's `MouseOut` (`ClearOptionDescription`, `UIWorldCreationAdvanced.
    /// cs:397-400` -> `ShowOptionDescription(Default, Default_Title)`) runs
    /// BEFORE the new element's `MouseOver`. A change between two elements
    /// counts, not only element → idle.
    fn advance_hover(&mut self, hover: Option<HoverTarget>) {
        if self.hovered != hover {
            if self.hovered.is_some() {
                // `ClearOptionDescription` (`:397-400`): title =
                // `UI.WorldDescriptionDefault_Title`, body = default (the
                // new element's body replaces the body right after).
                self.set_current_title("UI.WorldDescriptionDefault_Title");
                self.description_defaulted = true;
            }
            self.hovered = hover;
        }
        // Keep the public `description_title` state machine in step.
        if hover.is_some() {
            self.element_hovered = true;
        } else if self.element_hovered {
            self.element_hovered = false;
            self.description_defaulted = true;
        }
    }

    /// `UserInterface.SetState`/`ResetState` (`UserInterface.cs:171-177`,
    /// `:292-299`): leaving the live Advanced state (the seed keyboard takes
    /// over through `Main.MenuUI.SetState`) fires the hovered element's
    /// `MouseOut` (`ClearOptionDescription`, `UIWorldCreationAdvanced.cs:397-
    /// 400`) and nulls `_lastElementHover`, so the return re-fires
    /// `MouseOver` on whatever is under the pointer. A08-0409: the ctor's
    /// long `UI.WorldDescriptionDefault` title must not stick after the
    /// seed keyboard round trip.
    pub fn on_keyboard_state_change(&mut self) {
        self.set_current_title("UI.WorldDescriptionDefault_Title");
        self.description_defaulted = true;
        self.hovered = None;
        self.element_hovered = false;
    }

    /// The `_titleText` string currently shown (`:326`): the ctor's
    /// `UI.WorldDescriptionDefault` text until some title is written.
    fn current_title(&self) -> String {
        match &self.title {
            Some(title) => title.clone(),
            None => lang::text("UI.WorldDescriptionDefault"),
        }
    }

    /// `_titleText.SetText(Language.GetText(key))` — an unconditional title
    /// write (`ShowSecretSeedDescription` `:385`, `ClearOptionDescription`
    /// `:399`). Stores the translated string as the current title.
    fn set_current_title(&mut self, title_key: &str) -> String {
        let title = lang::text(title_key);
        self.title = Some(title.clone());
        title
    }

    /// `ShowOptionDescription(description, Language.Exists(Key + "_Title") ?
    /// Language.GetText(Key + "_Title") : null)` (`:374-376`, `:388-395`):
    /// the title is written only when `title_key` exists, otherwise the
    /// current title carries over (the seed plate's
    /// `UI.WorldDescriptionSeed_Title` has no key).
    fn show_option_title(&mut self, title_key: &str) -> String {
        if lang::exists(title_key) {
            self.set_current_title(title_key)
        } else {
            self.current_title()
        }
    }
}

/// `GetJoinedSecretSeedString` (`UIWorldCreation.cs:790-819`): the
/// entered (or parked) texts joined with `|`, wrapped at `maxWidth` by
/// the font measure, lines dropped past `maxHeight`. Empty list → "-".
/// `measure` is the caller's font-width fn at scale 1 (the C# divides
/// the description's inner dimensions by 0.7 first, `:380`).
pub fn joined_secret_seed_string(
    texts: &[String],
    max_width: f32,
    max_height: f32,
    line_spacing: f32,
    measure: impl Fn(&str) -> f32,
) -> String {
    if texts.is_empty() {
        return "-".to_string();
    }
    let mut used_h = 0.0f32;
    let mut out = String::new();
    let mut current = texts[0].clone();
    for next in &texts[1..] {
        let candidate = format!("{current}|{next}");
        if measure(&candidate) >= max_width {
            if used_h <= max_height {
                out.push_str(&current);
                out.push('\n');
            }
            used_h += line_spacing;
            current = next.clone();
        } else {
            current = candidate;
        }
    }
    if used_h <= max_height {
        out.push_str(&current);
    }
    out
}

// --- Hits --------------------------------------------------------------------

/// What a press does — the `OnLeftMouseDown` subscriptions.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Click {
    /// `ClickRandomizeSeed` (`:441-445`).
    Randomize,
    /// `Click_SetSeed` → `OpenSeedInputMenu` (`:447-450`).
    Seed,
    /// `ClickSeedOption` (`:255-260`) — the option index.
    Option(usize),
    /// `SecretSeedButton_OnLeftClick` (`:206-211`) — the seeds list opens.
    SecretSeeds,
    /// `Click_GoBack` → `GoBack` (`:470-481`) — the base creation screen.
    Apply,
    None,
}

/// The click table over the live geometry.
pub fn click_at(draft: &NewWorldDraft, screen: Vec2, mouse: Vec2) -> Click {
    click_at_with_tracker(draft, &[], screen, mouse)
}

/// [`click_at`] with the persisted `SecretSeedsTracker` snapshot
/// (`Settings::secret_seeds`): the secret cell hits whenever the C#
/// `RefreshSecretSeedButton` flag is true (`UIWorldCreationAdvanced.cs:167`).
pub fn click_at_with_tracker(
    draft: &NewWorldDraft,
    tracked: &[String],
    screen: Vec2,
    mouse: Vec2,
) -> Click {
    let root = root_rect(screen);
    if in_rect(mouse, apply_rect(&root)) {
        return Click::Apply;
    }
    let panel = panel_rect(&root);
    let info = info_rect(&panel);
    if in_rect(mouse, random_rect(&info)) {
        return Click::Randomize;
    }
    if in_rect(mouse, seed_plate_rect(&info)) {
        return Click::Seed;
    }
    let list = list_rect(&info);
    for i in 0..OPTION_TABLE.len() {
        if in_rect(mouse, option_rect(&list, i)) {
            return Click::Option(i);
        }
    }
    if secret_button_shows_with_tracker(draft, tracked)
        && in_rect(mouse, secret_rect(&list, OPTION_TABLE.len()))
    {
        return Click::SecretSeeds;
    }
    Click::None
}

// --- Draw --------------------------------------------------------------------

/// The panel background — `new Color(33, 43, 79) * 0.8f` (`:98`).
const PANEL_BG: [u8; 4] = [26, 34, 63, 204];
/// The description highlight — `Color.LightGray * 0.7f` (`:322`).
const DESC_HIGHLIGHT: [u8; 4] = [147, 147, 147, 178];
/// The description separator — `new Color(131, 135, 183)` (`:342`).
const DESC_SEPARATOR: [u8; 4] = [131, 135, 183, 255];

/// `UIWorldCreationAdvanced.Draw` (`:496-501`, minus the gamepad points
/// and `DrawSeedSystems`). `glitch` is the Everything icon's live frame
/// state (`ProvideUIElement`'s closure — the App ticks it once per UI
/// update while the screen is live).
pub fn draw_screen(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    draft: &mut NewWorldDraft,
    screen: Vec2,
    mouse: Vec2,
    glitch: EverythingGlitch,
) {
    draw_screen_with_tracker(r, lookups, draft, &[], screen, mouse, glitch);
}

/// [`draw_screen`] with the persisted `SecretSeedsTracker` snapshot
/// (`Settings::secret_seeds`): the secret cell and its hover description
/// follow the C# `SeedsForInterface.Count > 0` term
/// (`UIWorldCreationAdvanced.cs:167`).
pub fn draw_screen_with_tracker(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    draft: &mut NewWorldDraft,
    tracked: &[String],
    screen: Vec2,
    mouse: Vec2,
    glitch: EverythingGlitch,
) {
    let root = root_rect(screen);
    let panel = panel_rect(&root);
    panel::draw_panel(r, lookups, lookups.ui_panel_bg, panel, color::tint(PANEL_BG));
    panel::draw_panel(
        r,
        lookups,
        lookups.ui_panel_border,
        panel,
        color::tint(uistate::TEXT_PANEL_BORDER),
    );
    let info = info_rect(&panel);

    // The randomize icon (`GroupOptionButton<bool>`, option: true,
    // ShowHighlightWhenSelected = false) with its `UIImage` child CENTRED:
    // `HAlign = 0.5f, VAlign = 0.5f` (`:416-421`). The sprite takes the
    // texture size (`UIImage.cs:93-102`), so the 32x32 `IconEvilRandom`
    // lands at +4 in the 40x40 button — not the base screen's fixed +1
    // (that offset is only right for the 38x38 `IconRandomName`/
    // `IconRandomSeed` sheets, `world_creation.rs::draw_icon_button`).
    let random = random_rect(&info);
    draw_icon_button_centred(
        r,
        lookups,
        random,
        lookups.wc_evil_icons[0],
        in_rect(mouse, random),
    );

    // The seed plate (`UICharacterNameButton`, DistanceFromTitleToOption
    // 29) — the base screen's plate draw. `UpdateContents` runs
    // `FillSeedContent` (`:69`), whose trim padding is 40 (`:746`).
    super::world_creation::draw_plate(
        r,
        lookups,
        seed_plate_rect(&info),
        &lang::text("UI.WorldCreationSeed"),
        &draft.seed,
        &lang::text("UI.WorldCreationSeedEmpty"),
        29.0,
        super::world_creation::MAX_USER_SEED_TEXT_LENGTH as f32,
        mouse,
    );

    // The option grid, clipped to the list's rect (`UIList`'s
    // `OverflowHidden`, `UIList.cs:59`).
    let list = list_rect(&info);
    r.push_clip(list);
    for i in 0..OPTION_TABLE.len() {
        let rect = option_rect(&list, i);
        let selected = draft.options_enabled[i];
        let hovered = in_rect(mouse, rect);
        draw_seed_button(r, lookups, rect, lookups.wc_seed_icons[i], selected, hovered, i, glitch);
    }
    // The secret-seed button (`RefreshSecretSeedButton`): the
    // `Seed_Secret` icon, selected = HasEnteredSpecialSeed.
    let secret_shows = secret_button_shows_with_tracker(draft, tracked);
    if secret_shows {
        let rect = secret_rect(&list, OPTION_TABLE.len());
        draw_seed_button(
            r,
            lookups,
            rect,
            lookups.wc_seed_secret,
            draft.has_entered_special_seed(),
            in_rect(mouse, rect),
            usize::MAX, // the secret cell is a plain UIImage (`:182-185`)
            glitch,
        );
    }
    r.pop_clip();

    // The description panel (`AddDescriptionPanel`, `:311-361`): the
    // highlight slice, the title at 0.82 (PaddingLeft/Right 20,
    // PaddingTop 6), the separator at Top 22, the wrapped body at 0.7
    // (Top 25 + PaddingTop 6). Both `UIText`s keep the default
    // `TextOriginX 0.5` and are non-large, so `DrawSelf` centres the laid-out
    // block in the padded width and rides it `2 * textScale` up
    // (`UIText.cs:131-155`).
    let desc = description_rect(&info);
    uistate::draw_spliced_panel(
        r,
        lookups,
        lookups.cc_panel_highlight,
        desc,
        10.0,
        10.0,
        10.0,
        10.0,
        color::tint(DESC_HIGHLIGHT),
    );
    let joined = {
        let texts = if draft.has_entered_special_seed() {
            &draft.secret_texts
        } else {
            &draft.disabled_secret_texts
        };
        let inner_w = (desc[2] - 40.0) / 0.7;
        let inner_h = (desc[3] - 30.0 - 6.0) / 0.7;
        joined_secret_seed_string(
            texts,
            inner_w,
            inner_h,
            text::line_height(lookups),
            |s| text::hud_text_width(r, lookups, s, 1.0),
        )
    };
    let (title, body) =
        hover_description(secret_shows, &root, mouse, &joined, &mut draft.advanced_hover);
    // `UIText.DrawSelf` (`UIText.cs:131-155`): the title is non-large, so it
    // rides `2 * 0.82` up and its measured block centres in the padded width.
    // `DrawSelf` (`:156-159`) paints
    // `ChatManager.DrawColorCodedStringShadow(..., shadowColor = _shadowColor *
    // (_color.A / 255), ..., spread: 1.5f)` first — `_color` is White and
    // `_shadowColor` Black (`:23-25`), so four opaque ±1.5 px black passes
    // (`ChatManager.cs:30-36`, `:202-208`) — then the colour pass. Same
    // `BORDER_STRING_SHADOW` ring as the base screen (`world_creation.rs`).
    let title_w = text::hud_text_width(r, lookups, &title, 0.82);
    text::draw_border_string(
        r,
        lookups,
        text::BorderFont::Ui,
        desc[0] + 20.0 + (desc[2] - 40.0 - title_w) * 0.5,
        desc[1] + 6.0 - 2.0 * 0.82,
        0.82,
        &text::BORDER_STRING_SHADOW,
        [1.0; 4],
        &title,
    );
    panel::draw_horizontal_separator(
        r,
        lookups,
        desc[0],
        desc[1] + 22.0,
        desc[2],
        color::tint(DESC_SEPARATOR),
    );
    // The wrapped body (`IsWrapped = true`, `:357`): `DrawSelf` centres the
    // whole laid-out block (its widest line, `ChatManager.GetStringSize`,
    // `:189-198`) and rides it `2 * 0.7` up (`UIText.cs:136-155`).
    let lines = wrap_lines(r, lookups, &body, 0.7, desc[2] - 40.0);
    let body_w = lines
        .iter()
        .map(|line| text::hud_text_width(r, lookups, line, 0.7))
        .fold(0.0_f32, f32::max);
    let body_x = desc[0] + 20.0 + (desc[2] - 40.0 - body_w) * 0.5;
    let mut y = desc[1] + 25.0 + 6.0 - 2.0 * 0.7;
    for line in &lines {
        // The body `UIText` draws the same 4x1.5 black shadow
        // (`UIText.cs:156-159`), line by line at the centred block origin.
        text::draw_border_string(
            r,
            lookups,
            text::BorderFont::Ui,
            body_x,
            y,
            0.7,
            &text::BORDER_STRING_SHADOW,
            [1.0; 4],
            line,
        );
        y += text::line_height(lookups) * 0.7;
    }

    // The Apply panel (`UI.Apply`, 0.65 large, the faded pair). `:490-496`:
    // the background is a persisted field — the ctor's `*0.7`
    // (`TEXT_PANEL_BG`) until the panel is hovered once, then the
    // `FadedMouseOut` restore `*0.8` (`TEXT_PANEL_BG_AFTER_HOVER_OUT`).
    let apply = apply_rect(&root);
    let label = lang::text("UI.Apply");
    let hovered = in_rect(mouse, apply);
    let bg = draft.advanced_hover.apply_bg(hovered);
    let style = uistate::TextPanelStyle {
        text_scale: 0.65,
        large: true,
        padding: 12.0,
        bg,
        border: uistate::TEXT_PANEL_BORDER,
    };
    // `UITextPanel`'s large `_textSize.X` is the Death-font measure at scale 1
    // (`UITextPanel.cs:126-131`); `draw_text_panel` applies the 0.65 itself.
    let w = text::large_text_width(r, lookups, &label);
    uistate::draw_text_panel(r, lookups, apply, &style, &label, w, hovered);
}

/// `UIImage`'s centred placement in its parent (`HAlign = 0.5f, VAlign =
/// 0.5f`, `UIImage.cs:93-102` + `UIElement.cs`'s alignment pass):
/// `parent.origin + (parent.size - sprite.size) * 0.5`. Yields +1 for the
/// 38x38 `IconRandomName`/`IconRandomSeed` sheets and +4 for the 32x32
/// `IconEvilRandom` (`:416-421`).
pub fn centred_icon_offset(rect: [f32; 4], icon_size: [f32; 2]) -> [f32; 2] {
    [
        rect[0] + (rect[2] - icon_size[0]) * 0.5,
        rect[1] + (rect[3] - icon_size[1]) * 0.5,
    ]
}

/// The sprite's natural size (`GroupOptionButton.cs:249` draws at scale 1,
/// no source frame) — the 38x38 retail `IconRandom*` pair when the sheet is
/// missing.
fn icon_button_sprite_size(icon: Option<tr_render::SheetRect>) -> [f32; 2] {
    icon.map(|sheet| [sheet.width as f32, sheet.height as f32])
        .unwrap_or([38.0, 38.0])
}

/// The base screen's [`super::world_creation::draw_icon_button`] chrome
/// (`GroupOptionButton` fill + hover border, icon White in every state),
/// with the child `UIImage` centred (`:416-421`) instead of pinned at +1.
fn draw_icon_button_centred(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    rect: [f32; 4],
    icon: Option<tr_render::SheetRect>,
    hovered: bool,
) {
    let (fill, _) = super::world_creation::option_button_colors(
        false,
        false,
        super::world_creation::OPTION_BUTTON_COLOR,
    );
    uistate::draw_spliced_panel(
        r,
        lookups,
        lookups.cc_panel_gray,
        rect,
        10.0,
        10.0,
        10.0,
        10.0,
        color::tint(fill),
    );
    if hovered {
        uistate::draw_spliced_panel(
            r,
            lookups,
            lookups.cc_panel_border,
            rect,
            10.0,
            10.0,
            10.0,
            10.0,
            [1.0; 4], // `_borderColor` = White (`GroupOptionButton.cs:120`)
        );
    }
    let size = icon_button_sprite_size(icon);
    let pos = centred_icon_offset(rect, size);
    if let Some(sheet) = icon {
        super::push_whole(
            r,
            lookups,
            &sheet,
            [pos[0], pos[1], size[0], size[1]],
            [1.0; 4],
        );
    }
}

/// One 60x60 seed-option button (`CreateButton`, `:263-292` +
/// `GroupOptionButton.DrawSelf`): the `PanelGrayscale` fill, the selected
/// highlight rim inset 4 (`InnerHighlightRim = 4`, `:269`), the hovered
/// border, then the icon at `Left -1` (`ProvideUIElement`,
/// `AWorldGenerationOption.cs:66-72`) tinted White when
/// selected/hovered, `White * 0.5` otherwise (`UpdateIconOpacity`,
/// `:294-309`). Option 8 (Everything) is a `UIImageFramed` over the 7x16
/// glitch sheet — only the live frame cell draws, at the cell's own size
/// (`WorldSeedOption_Everything.cs:64-95`).
#[allow(clippy::too_many_arguments)]
fn draw_seed_button(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    rect: [f32; 4],
    icon: Option<tr_render::SheetRect>,
    selected: bool,
    hovered: bool,
    option_index: usize,
    glitch: EverythingGlitch,
) {
    // The selected inset always uses the `Lerp(color, White, 0.7) * 0.7` rim;
    // hover only adds the separate border pass (`GroupOptionButton.cs:233-240`).
    let (fill, rim_color) = super::world_creation::option_button_colors(
        selected,
        false,
        super::world_creation::OPTION_BUTTON_COLOR,
    );
    uistate::draw_spliced_panel(
        r,
        lookups,
        lookups.cc_panel_gray,
        rect,
        10.0,
        10.0,
        10.0,
        10.0,
        color::tint(fill),
    );
    if selected {
        let rim = 4.0; // `InnerHighlightRim = 4` (`:269`)
        uistate::draw_spliced_panel(
            r,
            lookups,
            lookups.cc_panel_highlight,
            [rect[0] + rim, rect[1] + rim, rect[2] - rim * 2.0, rect[3] - rim * 2.0],
            10.0,
            10.0,
            10.0,
            10.0,
            color::tint(rim_color),
        );
    }
    if hovered {
        uistate::draw_spliced_panel(
            r,
            lookups,
            lookups.cc_panel_border,
            rect,
            10.0,
            10.0,
            10.0,
            10.0,
            [1.0; 4],
        );
    }
    // The icon: texture-sized at `Left -1` (`:70`). `UpdateIconOpacity` only
    // matches `GroupOptionButton<AWorldGenerationOption>` (`:294-309`); the
    // secret cell is a plain `UIImage` whose colour is never touched, so it
    // stays White (`:182-187`).
    if let Some(sheet) = icon {
        let tint = if option_index == usize::MAX || selected || hovered {
            [1.0; 4]
        } else {
            [0.5; 4]
        };
        if option_index == 8 {
            // The Everything `UIImageFramed`: the live cell at its own
            // size (`UIImageFramed.cs:20-21/48`), `Left -1` (`:73`).
            let src = everything_frame_src(&sheet, glitch);
            let (aw, ah) = (lookups.atlas_size.0 as f32, lookups.atlas_size.1 as f32);
            let x0 = sheet.x as f32 + src[0];
            let y0 = sheet.y as f32 + src[1];
            let uv = [x0 / aw, y0 / ah, (x0 + src[2]) / aw, (y0 + src[3]) / ah];
            r.push_ui_sprite([rect[0] - 1.0, rect[1]], [src[2], src[3]], uv, tint);
        } else {
            super::push_whole(
                r,
                lookups,
                &sheet,
                [rect[0] - 1.0, rect[1], sheet.width as f32, sheet.height as f32],
                tint,
            );
        }
    }
}

/// The wrapped description body — `UIText.IsWrapped` (`UIText.cs:178-179`):
/// `ChatManager.LayoutSnippets` runs the description through
/// `DynamicSpriteFont.CreateWrappedText` (`ChatManager.cs:153`) → the shared
/// `WrappedTextBuilder` (`text_wrap::create_wrapped_text`), which owns the
/// `'\n'` hard breaks, the hyphenation of over-long words and the CJK break
/// rules (C0538/C0539). `max_w` is in screen px; the builder measures unscaled
/// glyph units, so the limit is divided by `scale` (`DynamicSpriteFont.cs:326`,
/// the same convention as `workshop_kit::wrap_text`).
fn wrap_lines(
    _r: &SpriteRenderer,
    lookups: &Lookups,
    text_in: &str,
    scale: f32,
    max_w: f32,
) -> Vec<String> {
    wrap_text_lookups(lookups, text_in, scale, max_w)
}

/// [`wrap_lines`]'s renderer-free core: the shared `UIText.cs:179`
/// `LayoutSnippets` row split (trailing empty rows dropped, an interior blank
/// hard line kept as `""` so the caller's line pitch still advances).
fn wrap_text_lookups(
    lookups: &Lookups,
    text_in: &str,
    scale: f32,
    max_w: f32,
) -> Vec<String> {
    wrap_with_font(
        lookups.ui_font.as_ref(),
        text_in,
        scale,
        max_w,
        lang::active_culture(),
    )
}

/// [`wrap_text_lookups`] over an explicit font and culture.
fn wrap_with_font(
    font: Option<&crate::assets::UiFont>,
    text_in: &str,
    scale: f32,
    max_w: f32,
    culture: tr_core::localization::GameCulture,
) -> Vec<String> {
    let max_w = if scale > 0.0 { max_w / scale } else { max_w };
    let wrapped = crate::ui::text_wrap::create_wrapped_text(font, text_in, max_w, culture);
    let mut lines: Vec<String> = wrapped.split('\n').map(str::to_string).collect();
    while lines.last().is_some_and(|line| line.is_empty()) {
        lines.pop();
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `BuildPage`'s geometry at 1600x900, hand-derived from the C#.
    #[test]
    fn the_layout_matches_the_source_geometry() {
        let screen = Vec2::new(1600.0, 900.0);
        let root = root_rect(screen);
        // Height -200 of 900 = 700 clamped to MaxHeight 400.
        assert_eq!(root, [550.0, 202.0, 500.0, 400.0]);
        let panel = panel_rect(&root);
        assert_eq!(panel, [550.0, 202.0, 500.0, 298.0]);
        // The column inner: 202+8 .. 500-12 → (550, 210, 500, 278);
        // the info inner drops 10 each side.
        assert_eq!(info_rect(&panel), [560.0, 210.0, 480.0, 278.0]);
        let info = info_rect(&panel);
        assert_eq!(random_rect(&info), [560.0, 210.0, 40.0, 40.0]);
        assert_eq!(seed_plate_rect(&info), [604.0, 210.0, 436.0, 40.0]);
        assert_eq!(list_rect(&info), [584.0, 254.0, 432.0, 140.0]);
        // Option 0: HAlign 0, Top 3. Option 5: HAlign 1 → x = 584+372.
        assert_eq!(option_rect(&list_rect(&info), 0), [584.0, 257.0, 60.0, 60.0]);
        assert_eq!(option_rect(&list_rect(&info), 5), [956.0, 257.0, 60.0, 60.0]);
        // Option 6: row 1, col 0 → y = 254 + 67 + 3 = 324.
        assert_eq!(option_rect(&list_rect(&info), 6), [584.0, 324.0, 60.0, 60.0]);
        // The secret cell: index 10 → row 1, col 4 → HAlign 4/5.
        assert_eq!(secret_rect(&list_rect(&info), 10), [881.6, 324.0, 60.0, 60.0]);
        assert_eq!(region_height(10), 130.0);
        // The description: VAlign 1 of 278, Height 88, Top 2 → y 402.
        assert_eq!(description_rect(&info), [560.0, 402.0, 480.0, 88.0]);
        // Apply: y = 202 + 400 - 43 - 50 = 509, W 240 centred.
        assert_eq!(apply_rect(&root), [680.0, 509.0, 240.0, 50.0]);
    }

    /// The MaxHeight clamp releases on a short screen.
    #[test]
    fn the_root_height_clamps_at_400() {
        assert_eq!(root_rect(Vec2::new(1600.0, 900.0))[3], 400.0);
        // 480 - 200 = 280 < 400 — the percent height wins.
        assert_eq!(root_rect(Vec2::new(1600.0, 480.0))[3], 280.0);
    }

    /// `GetJoinedSecretSeedString` (`UIWorldCreation.cs:790-819`): the
    /// `|` join wraps at the measure width, "-" for an empty list.
    #[test]
    fn the_joined_seed_string_wraps_and_defaults() {
        let measure = |s: &str| s.chars().count() as f32 * 8.0;
        assert_eq!(joined_secret_seed_string(&[], 100.0, 100.0, 20.0, measure), "-");
        let texts = vec!["aaaa".to_string(), "bbbb".to_string(), "cccc".to_string()];
        // "aaaa|bbbb" = 9 chars = 72 < 100; +"|cccc" = 14 = 112 >= 100 → wrap.
        assert_eq!(
            joined_secret_seed_string(&texts, 100.0, 100.0, 20.0, measure),
            "aaaa|bbbb\ncccc"
        );
        // A tight height drops the overflow lines.
        assert_eq!(
            joined_secret_seed_string(&texts, 100.0, 10.0, 20.0, measure),
            "aaaa|bbbb\n"
        );
    }

    /// The flat 8 px stand-in font (`workshop_kit` tests' helper shape).
    fn flat_font(w: f32) -> crate::assets::UiFont {
        let mut f = crate::assets::UiFont {
            line_spacing: 16.0,
            spacing: 0.0,
            fallback: '?',
            glyphs: Default::default(),
        };
        for c in ' '..='~' {
            f.glyphs.insert(
                c,
                crate::assets::FontGlyph {
                    uv: [0.0; 4],
                    w,
                    h: 12.0,
                    pad: [0.0; 4],
                    kerning: [0.0, w, 0.0],
                    layer: 1,
                },
            );
        }
        f
    }

    /// C0538/C0539 — `wrap_lines` uses the shared `WrappedTextBuilder`
    /// (`UIText.cs:179`, `ChatManager.cs:153`): explicit `'\n'` hard breaks and
    /// the interior blank line survive, an unspaced long token hard-breaks with
    /// `-`, and CJK text breaks between glyphs instead of overflowing.
    #[test]
    fn a5_c0538_wrap_lines_uses_the_shared_wrapped_text_builder() {
        let f = flat_font(8.0);
        let en = tr_core::localization::GameCulture::English;
        // Explicit '\n' is a hard break; a blank line stays blank, and the
        // fitted space token stays on the committed row like C#.
        assert_eq!(
            wrap_with_font(Some(&f), "aaaa\nbbbb", 1.0, 100.0, en),
            ["aaaa", "bbbb"]
        );
        assert_eq!(
            wrap_with_font(Some(&f), "a\n\nb c d", 1.0, 16.0, en),
            ["a", "", "b ", "c ", "d"]
        );
        // The old `split_whitespace` pass kept "aaaaaaaaaa" on one line; the
        // builder hard-breaks it at 40 px with hyphens (`AppendWithHardBreaks`).
        assert_eq!(
            wrap_with_font(Some(&f), "aaaaaaaaaa", 1.0, 40.0, en),
            ["aaaa-", "aaaa-", "aa"]
        );
        // A trailing newline drops the empty tail row (`LayoutSnippets` only
        // yields non-empty rows).
        assert_eq!(wrap_with_font(Some(&f), "one\n", 1.0, 1000.0, en), ["one"]);
        // CJK text has no spaces: the Chinese branch breaks between glyphs.
        let mut cjk = flat_font(8.0);
        for c in "你好世界啊".chars() {
            cjk.glyphs.insert(
                c,
                crate::assets::FontGlyph {
                    uv: [0.0; 4],
                    w: 8.0,
                    h: 12.0,
                    pad: [0.0; 4],
                    kerning: [0.0, 8.0, 0.0],
                    layer: 1,
                },
            );
        }
        assert_eq!(
            wrap_with_font(
                Some(&cjk),
                "你好世界啊",
                1.0,
                32.0,
                tr_core::localization::GameCulture::Chinese
            ),
            ["你好世界", "啊"]
        );
        // The screen-px limit is divided by the text scale (`:326`).
        assert_eq!(
            wrap_with_font(Some(&f), "aa bb cc", 0.5, 40.0, en),
            ["aa bb cc"]
        );
    }

    /// The secret button's show rule (`RefreshSecretSeedButton`, `:166`).
    #[test]
    fn the_secret_button_shows_on_entered_or_parked_texts() {
        let mut draft = NewWorldDraft::new(0, 0);
        assert!(!secret_button_shows(&draft));
        draft.add_seed_from_seedmenu("pumpkinseason");
        assert!(secret_button_shows(&draft));
        draft.enable_secret_seed_options(false);
        assert!(secret_button_shows(&draft), "the parked texts keep it");
        assert!(draft.has_disabled_secret_seed());
        draft.enable_secret_seed_options(true);
        assert!(draft.has_entered_special_seed());
        assert!(!draft.has_disabled_secret_seed());
    }

    /// The click table: the option grid, the secret cell, Apply.
    #[test]
    fn the_click_table_routes_the_grid() {
        let mut draft = NewWorldDraft::new(0, 0);
        let screen = Vec2::new(1600.0, 900.0);
        // Option 0's centre (614, 287).
        assert_eq!(click_at(&draft, screen, Vec2::new(614.0, 287.0)), Click::Option(0));
        // The randomize icon.
        assert_eq!(click_at(&draft, screen, Vec2::new(570.0, 220.0)), Click::Randomize);
        // The seed plate.
        assert_eq!(click_at(&draft, screen, Vec2::new(800.0, 220.0)), Click::Seed);
        // Apply.
        assert_eq!(click_at(&draft, screen, Vec2::new(800.0, 520.0)), Click::Apply);
        // The secret cell only when shown.
        assert_eq!(click_at(&draft, screen, Vec2::new(900.0, 340.0)), Click::None);
        draft.add_seed_from_seedmenu("pumpkinseason");
        assert_eq!(click_at(&draft, screen, Vec2::new(900.0, 340.0)), Click::SecretSeeds);
    }

    /// The Everything glitch walker (`WorldSeedOption_Everything.cs:75-96`):
    /// frame 0 holds `Next(15, 121)` ticks, every later frame advances
    /// after exactly 3 (`Next(3, 4)`), the frame wraps mod 16, and the
    /// 4/8/12 variation roll draws `Next(3)` then `Next(7)` on a hit.
    #[test]
    fn the_everything_glitch_walks_the_frame_sheet() {
        let mut g = EverythingGlitch::default();
        let mut rng = tr_core::UnifiedRandom::new(42);
        // Frame 0's threshold: one Next(15, 121) draw per tick until trip.
        let mut probe = tr_core::UnifiedRandom::new(42);
        let mut ticks = 0;
        loop {
            ticks += 1;
            if ticks >= probe.next_range(15, 121) {
                break;
            }
        }
        for _ in 0..ticks {
            g.tick(&mut rng);
        }
        assert_eq!(g.frame, 1, "frame 0 advanced after the rolled hold");
        assert_eq!(g.counter, 0);
        // Frames 1..3 advance after exactly 3 ticks each (Next(3,4) == 3).
        for want in [2, 3, 4] {
            for _ in 0..3 {
                g.tick(&mut rng);
            }
            assert_eq!(g.frame, want);
        }
        // The walker reaches frame 15 and wraps to 0.
        let mut g = EverythingGlitch { counter: 0, frame: 14, variation: 0 };
        for _ in 0..6 {
            g.tick(&mut rng);
        }
        assert_eq!(g.frame, 0, "mod-16 wrap");
        // The variation roll fires only on frames 4/8/12 with Next(3) == 0;
        // a forced stream proves the draw order (the Next(3,4) threshold
        // draw consumes a sample too, then Next(3), then Next(7) on a hit).
        let mut g = EverythingGlitch { counter: 2, frame: 3, variation: 0 };
        let mut rng = tr_core::UnifiedRandom::new(42);
        g.tick(&mut rng); // trips to frame 4, rolls Next(3)
        assert_eq!(g.frame, 4);
        let mut probe = tr_core::UnifiedRandom::new(42);
        let _ = probe.next_range(3, 4); // the threshold draw
        let roll = probe.next_range(0, 3);
        if roll == 0 {
            assert_eq!(g.variation, probe.next_range(0, 7));
        } else {
            assert_eq!(g.variation, 0, "the miss keeps the variation");
        }
    }

    /// `Utils.Frame(7, 16, variation, frame)` (`Utils.cs:1381-1386`): the
    /// integer cell size and the cell origin — a 420x960 sheet gives 60x60
    /// cells, variation 3 / frame 5 → (180, 300, 60, 60).
    #[test]
    fn the_everything_frame_cell_matches_utils_frame() {
        let sheet = tr_render::SheetRect { x: 100, y: 200, width: 420, height: 960, plain_frame: (0, 0) };
        let g = EverythingGlitch { counter: 0, frame: 5, variation: 3 };
        assert_eq!(everything_frame_src(&sheet, g), [180.0, 300.0, 60.0, 60.0]);
        // The default state draws cell (0, 0).
        assert_eq!(
            everything_frame_src(&sheet, EverythingGlitch::default()),
            [0.0, 0.0, 60.0, 60.0]
        );
    }

    /// `:416-421` — the randomize `UIImage` carries `HAlign = 0.5f,
    /// VAlign = 0.5f`, so it centres in its 40x40 parent: +1 for the 38x38
    /// base-screen sheets, +4 for the 32x32 `IconEvilRandom` (the advanced
    /// icon). The base screen's fixed +1 is only right for the 38x38 pair.
    #[test]
    fn the_randomize_icon_centres_in_its_forty_pixel_button() {
        let rect = random_rect(&info_rect(&panel_rect(&root_rect(Vec2::new(1600.0, 900.0)))));
        assert_eq!(rect, [560.0, 210.0, 40.0, 40.0]);
        assert_eq!(centred_icon_offset(rect, [32.0, 32.0]), [564.0, 214.0]);
        assert_eq!(centred_icon_offset(rect, [38.0, 38.0]), [561.0, 211.0]);
        // A missing sheet falls back to the 38x38 retail size.
        assert_eq!(icon_button_sprite_size(None), [38.0, 38.0]);
    }

    /// `:490-496` — the Apply panel keeps the ctor's `* 0.7` bg until the
    /// first hover, then the `FadedMouseOut` `* 0.8` restore, which is
    /// sticky (the panel is never rebuilt while the state lives).
    #[test]
    fn the_apply_latch_restores_the_eight_tenths_bg_after_the_first_hover() {
        let mut latch = HoverLatch::default();
        assert_eq!(latch.apply_bg(false), uistate::TEXT_PANEL_BG);
        assert_eq!(
            latch.apply_bg(true),
            uistate::TEXT_PANEL_BG_AFTER_HOVER_OUT,
            "the hover pass still carries the restore bg (draw_text_panel \
             paints the `:490` hover pair over it)"
        );
        assert_eq!(latch.apply_bg(false), [50, 65, 120, 204], "`*0.8` of (63,82,151)");
        assert_eq!(latch.apply_bg(false), uistate::TEXT_PANEL_BG_AFTER_HOVER_OUT);
    }

    /// `:326` + `:397-400` — the description title shows the default TEXT
    /// until the first hover-out; `_Title` from then on.
    #[test]
    fn the_description_title_flips_to_the_title_key_after_the_first_hover_out() {
        let mut latch = HoverLatch::default();
        assert_eq!(latch.description_title(false), "UI.WorldDescriptionDefault");
        assert_eq!(latch.description_title(true), "UI.WorldDescriptionDefault");
        assert_eq!(
            latch.description_title(false),
            "UI.WorldDescriptionDefault_Title",
            "ClearOptionDescription runs on the first mouse-out (`:397-400`)"
        );
        assert_eq!(latch.description_title(false), "UI.WorldDescriptionDefault_Title");
        assert_eq!(latch.description_title(true), "UI.WorldDescriptionDefault_Title");
    }

    /// c2621 — `hover_description` must feed the latch's "element hovered"
    /// half on every hovered branch, so the first hover→idle transition runs
    /// `ClearOptionDescription`'s title swap (`UIWorldCreationAdvanced.cs:
    /// 397-400`): `UI.WorldDescriptionDefault` at the ctor (`:326`), then
    /// `UI.WorldDescriptionDefault_Title` from the first mouse-out on.
    #[test]
    fn the_description_title_flips_after_hover_then_idle() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let screen = Vec2::new(1600.0, 900.0);
        let root = root_rect(screen);
        let info = info_rect(&panel_rect(&root));
        let list = list_rect(&info);
        let opt0 = option_rect(&list, 0);
        let over_opt0 = Vec2::new(opt0[0] + 30.0, opt0[1] + 30.0);
        let idle = Vec2::new(0.0, 0.0);
        let mut latch = HoverLatch::default();
        // Idle from the start: the ctor title stays.
        let (title, body) = hover_description(false, &root, idle, "-", &mut latch);
        assert_eq!(title, lang::text("UI.WorldDescriptionDefault"));
        assert_eq!(body, lang::text("UI.WorldDescriptionDefault"));
        // Hover an option: its title key (and the latch sees the hover).
        let (title, body) = hover_description(false, &root, over_opt0, "-", &mut latch);
        assert_eq!(title, lang::text(&title_key(0)));
        assert_eq!(body, lang::text(&description_key(0)));
        // First hover-out: ClearOptionDescription swaps the fallback title.
        let (title, body) = hover_description(false, &root, idle, "-", &mut latch);
        assert_eq!(title, lang::text("UI.WorldDescriptionDefault_Title"));
        assert_eq!(body, lang::text("UI.WorldDescriptionDefault"));
        assert!(latch.description_defaulted);
        // A later hover→idle keeps it (`:399` sets it every mouse-out).
        let _ = hover_description(false, &root, over_opt0, "-", &mut latch);
        let (title, _) = hover_description(false, &root, idle, "-", &mut latch);
        assert_eq!(title, lang::text("UI.WorldDescriptionDefault_Title"));
    }

    /// c2620 — `ShowOptionDescription` writes the title only when
    /// `Language.Exists(Key + "_Title")` (`UIWorldCreationAdvanced.cs:374-376`,
    /// `:388-395`: `ShowOptionDescription(description, title)` does
    /// `if (title != null) _titleText.SetText(title)`). The seed plate's
    /// `Description` is `UI.WorldDescriptionSeed` (`:429`), whose `_Title` key
    /// ships in no culture, so hovering it changes only the body and keeps the
    /// title already showing: the ctor's `UI.WorldDescriptionDefault` (`:326`)
    /// on the first hover, and `ClearOptionDescription`'s
    /// `UI.WorldDescriptionDefault_Title` after any element's `MouseOut`
    /// (`UserInterface.cs:209-216`, `:397-400`).
    #[test]
    fn c2620_seed_plate_hover_keeps_the_current_title() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        assert!(
            !lang::exists("UI.WorldDescriptionSeed_Title"),
            "the seed plate has no _Title key in the shipped localization"
        );
        let screen = Vec2::new(1600.0, 900.0);
        let root = root_rect(screen);
        let info = info_rect(&panel_rect(&root));
        let list = list_rect(&info);
        let opt0 = option_rect(&list, 0);
        let over_opt0 = Vec2::new(opt0[0] + 30.0, opt0[1] + 30.0);
        let plate = seed_plate_rect(&info);
        let over_plate = Vec2::new(plate[0] + 30.0, plate[1] + 20.0);
        let rand = random_rect(&info);
        let over_rand = Vec2::new(rand[0] + 20.0, rand[1] + 20.0);
        let secret = secret_rect(&list, OPTION_TABLE.len());
        let over_secret = Vec2::new(secret[0] + 30.0, secret[1] + 30.0);
        let idle = Vec2::new(0.0, 0.0);
        let mut latch = HoverLatch::default();
        // Idle: the ctor title/body pair (`:326`, `:347`).
        let (title, body) = hover_description(false, &root, idle, "-", &mut latch);
        assert_eq!(title, lang::text("UI.WorldDescriptionDefault"));
        assert_eq!(body, lang::text("UI.WorldDescriptionDefault"));
        // First hover ever is the seed plate: `_lastElementHover` was null,
        // so no `ClearOptionDescription` ran; the ctor title
        // (`UI.WorldDescriptionDefault` text) stays, only the body changes.
        let (title, body) = hover_description(false, &root, over_plate, "-", &mut latch);
        assert_eq!(title, lang::text("UI.WorldDescriptionDefault"));
        assert_eq!(body, lang::text("UI.WorldDescriptionSeed"));
        // Staying on the plate: still the same title.
        let (title, _) = hover_description(false, &root, over_plate, "-", &mut latch);
        assert_eq!(title, lang::text("UI.WorldDescriptionDefault"));
        // Option 0 has `UI.Seed_Normal_Title` -> the title becomes its text
        // (the plate's MouseOut runs ClearOptionDescription first, then the
        // option's ShowOptionDescription overwrites the title).
        let (title, body) = hover_description(false, &root, over_opt0, "-", &mut latch);
        assert_eq!(title, lang::text(&title_key(0)));
        assert_eq!(body, lang::text(&description_key(0)));
        // Seed plate straight after the option: the option's MouseOut runs
        // `ClearOptionDescription` -> title `UI.WorldDescriptionDefault_Title`
        // (`UserInterface.cs:209-216`), then the plate's ShowOptionDescription
        // finds no `_Title` key and keeps it; only the body changes.
        let (title, body) = hover_description(false, &root, over_plate, "-", &mut latch);
        assert_eq!(title, lang::text("UI.WorldDescriptionDefault_Title"));
        assert_eq!(body, lang::text("UI.WorldDescriptionSeed"));
        // The randomize icon's key has a `_Title` (`:322`) -> title swaps.
        let (title, body) = hover_description(false, &root, over_rand, "-", &mut latch);
        assert_eq!(
            title,
            lang::text("UI.WorldCreationRandomizeSeedDescription_Title")
        );
        assert_eq!(body, lang::text("UI.WorldCreationRandomizeSeedDescription"));
        // The secret cell's ShowSecretSeedDescription sets both texts.
        let (title, body) = hover_description(true, &root, over_secret, "a|b", &mut latch);
        assert_eq!(title, lang::text("UI.WorldDescriptionSecretSeeds_Title"));
        assert_eq!(body, "a|b");
        // Idle -> `ClearOptionDescription` writes the default pair.
        let (title, body) = hover_description(false, &root, idle, "-", &mut latch);
        assert_eq!(title, lang::text("UI.WorldDescriptionDefault_Title"));
        assert_eq!(body, lang::text("UI.WorldDescriptionDefault"));
        // Seed plate after the clear: keeps "Info" (`_Title` text).
        let (title, body) = hover_description(false, &root, over_plate, "-", &mut latch);
        assert_eq!(title, lang::text("UI.WorldDescriptionDefault_Title"));
        assert_eq!(body, lang::text("UI.WorldDescriptionSeed"));
    }

    /// c2619 — `RefreshSecretSeedButton`'s flag is
    /// `SecretSeedsTracker.SeedsForInterface.Count > 0 || HasEnteredSpecialSeed
    /// || HasDisabledSecretSeed` (`UIWorldCreationAdvanced.cs:167`): a saved
    /// tracker snapshot shows the secret cell even with an empty draft, and
    /// the click table gates on the same flag.
    #[test]
    fn the_secret_button_shows_for_a_saved_tracker_snapshot() {
        let draft = NewWorldDraft::new(0, 0);
        assert!(!secret_button_shows(&draft));
        let tracked = vec!["pumpkinseason".to_string()];
        assert!(secret_button_shows_with_tracker(&draft, &tracked));
        assert!(!secret_button_shows_with_tracker(&draft, &[]));
        // The secret cell resolves only with the tracker snapshot present.
        let screen = Vec2::new(1600.0, 900.0);
        let root = root_rect(screen);
        let info = info_rect(&panel_rect(&root));
        let list = list_rect(&info);
        let cell = secret_rect(&list, OPTION_TABLE.len());
        let mouse = Vec2::new(cell[0] + 30.0, cell[1] + 30.0);
        assert_eq!(click_at_with_tracker(&draft, &tracked, screen, mouse), Click::SecretSeeds);
        assert_eq!(click_at(&draft, screen, mouse), Click::None);
        // An entered seed keeps the old draft-only path alive.
        let mut entered = draft.clone();
        entered.add_seed_from_seedmenu("pumpkinseason");
        assert!(secret_button_shows(&entered));
        assert_eq!(click_at(&entered, screen, mouse), Click::SecretSeeds);
    }

    /// A08-0409 — the first-hovered seed plate leaves the title at the ctor's
    /// `UI.WorldDescriptionDefault` (`UIWorldCreationAdvanced.cs:326`,
    /// `:374-376`); opening the seed keyboard runs `Main.MenuUI.SetState`
    /// (`UserInterface.cs:290-299`), whose `MouseOut` ->
    /// `ClearOptionDescription` (`:397-400`) swaps it to
    /// `UI.WorldDescriptionDefault_Title` and resets `_lastElementHover`, so
    /// the return hovers the plate into the "Info" title.
    #[test]
    fn a08_0409_seed_keyboard_round_trip_clears_the_stuck_default_title() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let screen = Vec2::new(1600.0, 900.0);
        let root = root_rect(screen);
        let info = info_rect(&panel_rect(&root));
        let plate = seed_plate_rect(&info);
        let over_plate = Vec2::new(plate[0] + 30.0, plate[1] + 20.0);
        let mut latch = HoverLatch::default();
        let (title, body) = hover_description(false, &root, over_plate, "-", &mut latch);
        assert_eq!(title, lang::text("UI.WorldDescriptionDefault"));
        assert_eq!(body, lang::text("UI.WorldDescriptionSeed"));
        latch.on_keyboard_state_change();
        let (title, body) = hover_description(false, &root, over_plate, "-", &mut latch);
        assert_eq!(title, lang::text("UI.WorldDescriptionDefault_Title"));
        assert_eq!(body, lang::text("UI.WorldDescriptionSeed"));
    }
}
