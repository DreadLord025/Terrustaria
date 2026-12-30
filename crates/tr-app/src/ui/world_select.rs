//! The Select World screen (the other half of `Main.menuMode == 888`): a
//! faithful immediate port of `UIWorldSelect` + `UIWorldListItem` +
//! `AWorldListItem`.
//!
//! The screen ctor is element-for-element the twin of `UICharacterSelect`'s
//! (`UIWorldSelect.cs:40-87` — the same setters in the same order, only the
//! header text differs), so [`layout`] and the screen chrome delegate to
//! `char_select` instead of duplicating it. The card is its own geometry
//! ([`card_layout`]): a 60x58 world icon instead of the 59x58 player preview,
//! the played-status icon instead of life/mana, and the
//! difficulty/size/created panel row instead of life/mana + difficulty +
//! playtime.
//!
//! Plan deviations carried here: no cloud button (`SocialAPI.Cloud == null`,
//! plan §J.2 — `Rename` takes its `Left` 52). The seed slot rides
//! `card_layout_for`'s `has_seed` (`WorldEntry::has_seed` stands in for
//! `WorldGeneratorVersion != 0` — the value lives in the post-tile
//! `[71..79]` identity block, which the listing deliberately never reads;
//! `a11-wsel-01-1`): the button draws, hit-tests as its own element block
//! ([`seed_button_id`], `UIWorldListItem.cs:126-137`) and labels on hover.
//! Its click (`CardAction::Seed`, `SeedButtonClick` `:452-456`) is wired in
//! the App click arm (`app/flow.rs`): the clipboard takes
//! [`full_seed_text_from_entry`] over `WorldEntry::seed_text` and the
//! `UI.SeedCopied` label latches on the card's `_buttonLabel` until
//! `ButtonMouseOut` (`:321-324`; A08-0209, drawn by [`draw`] from
//! `seed_copied`). The
//! `IconCompletion` (Moon Lord defeated) and `IconMixedSeed`
//! (`GetIcons().Count >= 2 && !ZenithWorld`) overlays are implemented and
//! drawn in [`draw`] from the entry's v22 header flags; their geometry is
//! pinned by [`overlay_rects`]. A Zenith world draws the animated 7x16
//! `IconEverythingAnimated` cell through [`WorldIconState`]'s per-card
//! [`GlitchAnimation`] (the App-side carrier of `UpdateGlitchAnimation`).
//!
//! Same shape as `ui/char_select.rs`: a pure [`layout`], one [`card_layout`]
//! behind both the hit-tests and the draw (Review Focus 2), and a [`draw`]
//! that replays the source's child order. Nothing panics with
//! `Lookups::default()` — every sheet is an `Option` guard (Review Focus 7).
//!
//! Every pub item here is live since Task 5: the App-flow surface drives
//! `App.front = FrontScreen::WorldSelect` (`main.rs` — `resolved_layout` +
//! `hit` for the clicks, `draw` for the frame, `sort_worlds` for the re-list).

use glam::Vec2;
use tr_render::SpriteRenderer;

use super::select_hit;
use super::cards::{button_sheet, draw_card_button, draw_inner_panel, fat_button_style, header_style};
use super::char_select::{
    button_label, list_content_height, scrollbar_attaches, Layout,
    BUTTON_DELETE, BUTTON_FAVORITE, BUTTON_PLAY, BUTTON_RENAME, CARD_BG_REST, CARD_BORDER_HOVER,
    CARD_BORDER_REST, CARD_H, CARD_PADDING, CARD_PITCH, CONTAINER_PANEL_BG, GRAY,
};
// `resolved_layout` is re-exported because `App::front_hit` (app/flow.rs) builds
// the layout to resolve the element id under the pointer.
pub use super::char_select::resolved_layout;
use super::color;
use super::hover_pair;
use super::in_rect;
use super::panel;
use super::push_whole;
use super::save_list;
use super::text::{
    border_string, draw_border_string_faded, hud_text_width, large_text_width, BorderFont,
    BORDER_STRING_SHADOW,
};
use super::uistate::{self, Style};
use crate::assets;

// The T2-owned ordering, re-exported so Task 5 has one import site (the plan's
// "sort_worlds delegation" — the chain lives in save_list.rs, this module does
// not duplicate it). The App's re-list and the favourite toggle call it
// through this path.
pub use super::save_list::sort_worlds;

// --- Source strings (Localization `UI.*`, English) -----------------------------

/// `UI.SelectWorld` — the header text (`UIWorldSelect.cs:62`).
pub fn select_world() -> String {
    crate::lang::text("UI.SelectWorld")
}

/// `WorldFileData.WorldSizeName` (`WorldFileData.cs:332-351`):
/// `UI.WorldSizeSmall/Medium/Large`, or `UI.WorldSizeUnknown` for any width
/// outside the exact 4200/6400/8400 columns (K5-14). These are the card's
/// strings (`UIWorldListItem.cs:518`), distinct from the creation screen's
/// `Lang.menu[92..94]` buttons (de-DE "Klein" vs "Kleine").
pub fn size_name(size_id: u8) -> String {
    match size_id {
        0 => crate::lang::text("UI.WorldSizeSmall"),
        1 => crate::lang::text("UI.WorldSizeMedium"),
        2 => crate::lang::text("UI.WorldSizeLarge"),
        _ => crate::lang::text("UI.WorldSizeUnknown"),
    }
}

// --- Card metrics ---------------------------------------------------------------

// The card button sheet order (`UIWorldListItem.cs:95-159` maps onto
// `Lookups::card_buttons` = `[ButtonPlay, ButtonFavoriteActive,
// ButtonFavoriteInactive, ButtonRename, ButtonDelete]`, assets.rs:956-963):
// the ctor ordinals key [`button_label`]'s table, `ui::cards::button_sheet`
// maps them to sheets — the favourite owns two sheets, so every button after
// it sits one later (the Task 3b review fix 1 pattern).

// --- Colours -------------------------------------------------------------------

/// `SetColorsToHovered`'s not-joinable border, `new Color(150, 150, 150) * 1f`
/// (`UIWorldListItem.cs:239`).
pub const CARD_BORDER_HOVER_NOT_JOINABLE: [u8; 4] = [150, 150, 150, 255];
/// `SetColorsToHovered`'s not-joinable background,
/// `Color.Lerp(BackgroundColor, new Color(120, 120, 120), 0.5f) * 1f`
/// (`:240`) over the `:235` `(73, 94, 171)` — XNA byte truncation:
/// `(96.5, 107, 145.5)` -> `(96, 107, 145)`.
pub const CARD_BG_HOVER_NOT_JOINABLE: [u8; 4] = [96, 107, 145, 255];
/// `SetColorsToNotHovered`'s not-joinable border, `new Color(127, 127, 127) *
/// 0.7f` (`UIWorldListItem.cs:250`); XNA `(byte)(127*0.7) = 88`, alpha 178.
pub const CARD_BORDER_REST_NOT_JOINABLE: [u8; 4] = [88, 88, 88, 178];
/// `SetColorsToNotHovered`'s not-joinable background,
/// `Color.Lerp(new Color(63, 82, 151), new Color(80, 80, 80), 0.5f) * 0.7f`
/// (`:251`) — the lerp runs on the *unmultiplied* colour first: `(71, 81,
/// 115)`, then `*0.7` truncates to `(49, 56, 80, 178)`.
pub const CARD_BG_REST_NOT_JOINABLE: [u8; 4] = [49, 56, 80, 178];

/// `UIWorldListItem` hover colours (`MouseOver`->`SetColorsToHovered`
/// `:233-242`, `MouseOut`->`SetColorsToNotHovered` `:244-253`): the card
/// background/border pair as pre-tint bytes. A non-joinable world greys both
/// states — border `(150,150,150)`/`(127,127,127)`, the background lerped
/// toward `(120,120,120)`/`(80,80,80)` before the `*0.7`. Both colours pick
/// through `ui::hover_pair`, per joinability.
pub fn card_colors(hovered: bool, joinable: bool) -> ([u8; 4], [u8; 4]) {
    if joinable {
        (
            hover_pair(CARD_BG_REST, uistate::FADED_MOUSE_OVER_BG, hovered), // `:246-247` / `:235-236`
            hover_pair(CARD_BORDER_REST, CARD_BORDER_HOVER, hovered),
        )
    } else {
        (
            // `:251` / `:240` — the not-joinable grey pair.
            hover_pair(
                CARD_BG_REST_NOT_JOINABLE,
                CARD_BG_HOVER_NOT_JOINABLE,
                hovered,
            ),
            hover_pair(
                CARD_BORDER_REST_NOT_JOINABLE,
                CARD_BORDER_HOVER_NOT_JOINABLE,
                hovered,
            ),
        )
    }
}

/// `UIWorldSelect.CanWorldBeJoinedByActivePlayer` (`UIWorldSelect.cs:177-182`):
/// `Main.ActivePlayerFileData.Player.difficulty == 3 == (file.GameMode == 3)` —
/// C# parses it as `(active == 3) == (world == 3)`, an equality of the two
/// "is Journey" flags: both Journey or both not. (Only the Journey mismatch is
/// ever a rejection — `UIWorldListItem.TryMovingToRejectionMenuIfNeeded`
/// `:379-405` — so a Classic player "can join" an Expert world by this
/// predicate; it drives the sort order and the card grey-out, nothing else.)
pub fn joinable(active_difficulty: u8, world_difficulty: u8) -> bool {
    (active_difficulty == 3) == (world_difficulty == 3)
}

/// `Terraria.ID.GameModeID.IsValid` (`GameModeID.cs:15-22`): `0 <= gameMode < 4`
/// (Normal/Expert/Master/Creative). The port stores the mode as a `u8`, so only
/// the upper bound can fail.
pub fn game_mode_is_valid(game_mode: u8) -> bool {
    game_mode < 4
}

/// `UIWorldListItem.TryMovingToRejectionMenuIfNeeded` (`UIWorldListItem.cs:
/// 379-405`): the gate `PlayGame` runs *after* `IsValid`. Returns the `UI.*`
/// rejection key when the world must not be entered (the caller surfaces it like
/// `Main.statusText` — the port has no `menuMode == 1000000` page, ANALYSIS
/// "World select (S1-H-10)"), else `None`. `active_is_creative` is
/// `Main.ActivePlayerFileData.Player.difficulty == 3`; `world_game_mode` is the
/// card's `GameMode`. The three arms are, in source order: an invalid mode
/// (`:381-387`), a Journey player on a non-Journey world (`:390-396`) and a
/// non-Journey player on a Journey world (`:397-403`).
pub fn rejection_key(active_is_creative: bool, world_game_mode: u8) -> Option<&'static str> {
    if !game_mode_is_valid(world_game_mode) {
        return Some("UI.WorldCannotBeLoadedBecauseItHasAnInvalidGameMode"); // `:384`
    }
    let world_is_creative = world_game_mode == 3; // `flag2` (`:389`)
    if active_is_creative && !world_is_creative {
        return Some("UI.PlayerIsCreativeAndWorldIsNotCreative"); // `:393`
    }
    if !active_is_creative && world_is_creative {
        return Some("UI.PlayerIsNotCreativeAndWorldIsCreative"); // `:400`
    }
    None
}

/// `AWorldListItem.GetDifficulty` (`AWorldListItem.cs:43-85`): the GameMode
/// map with the `ForTheWorthy` bump (`:63-66`) — `ftw` drives the `num++`, so
/// `num` 4 (`UI.Legendary` + `Main.legendaryModeColor`, `:80-83`) is reachable
/// (Classic FTW -> Expert, Expert FTW -> Master, Master FTW -> Legendary).
/// Returns
/// the `UI.*` label and its colour: GameMode 3 -> `UI.Creative` +
/// `Main.creativeModeColor` (`:47-52`, checked **before** the FTW bump); else
/// `num` 2 -> `UI.Expert` + `Main.mcColor` (`:72-75`), `num` 3 -> `UI.Master` +
/// `Main.hcColor` (`:76-79`), the `default`/`num` 1 arm -> `UI.Normal`
/// "Classic" + `Color.White` (`:69-71`).
pub fn difficulty_text_with_ftw(game_mode: u8, ftw: bool) -> (String, [u8; 4]) {
    if game_mode == 3 {
        // `:47-52` — `UI.Creative`, checked before the switch.
        return (crate::lang::text("UI.Creative"), uistate::CREATIVE_MODE_COLOR);
    }
    let mut num = 1usize;
    match game_mode {
        1 => num = 2, // `:56-58`
        2 => num = 3, // `:59-61`
        _ => {}
    }
    if ftw {
        num += 1; // `if (this._data.ForTheWorthy) num++;` (`:63-66`)
    }
    match num {
        2 => (crate::lang::text("UI.Expert"), uistate::MC_COLOR), // `:72-75`
        3 => (crate::lang::text("UI.Master"), uistate::HC_COLOR), // `:76-79`
        4 => (crate::lang::text("UI.Legendary"), uistate::LEGENDARY_MODE_COLOR), // `:80-83`
        _ => (crate::lang::text("UI.Normal"), [255, 255, 255, 255]), // `UI.Normal` (`:69-71`)
    }
}

// --- AWorldListItem's icon helpers (K5-10) --------------------------------------

/// The `WorldFileData` flags `AWorldListItem`'s icon walk reads
/// (`AWorldListItem.cs:87-200`). Pure data so the name builders stay testable
/// without a save entry; [`WorldIconFlags::from_entry`] builds it from the
/// v22 save-list header (`save_list::WorldEntry`'s `hard_mode`, `crimson`
/// and `seeds`), so the card icon follows the real seed/evil/hardmode flags
/// (K5-10) rather than a fixed `IconCrimson`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WorldIconFlags {
    /// `IsHardMode` (`:192`).
    pub hardmode: bool,
    /// `HasCorruption` (`:196`) — false picks "Crimson".
    pub corruption: bool,
    /// `ZenithWorld` (`:89`, `:173`).
    pub zenith: bool,
    /// `DrunkWorld` (`:93`, `:131`).
    pub drunk: bool,
    /// `ForTheWorthy` (`:97`, `:135`).
    pub ftw: bool,
    /// `NotTheBees` (`:101`, `:139`).
    pub bees: bool,
    /// `Anniversary` (`:105`, `:143`).
    pub anniversary: bool,
    /// `DontStarve` (`:109`, `:147`).
    pub dont_starve: bool,
    /// `RemixWorld` (`:113`, `:151`).
    pub remix: bool,
    /// `NoTrapsWorld` (`:117`, `:155`).
    pub no_traps: bool,
    /// `SkyblockWorld` (`:121`, `:159`).
    pub skyblock: bool,
}

impl WorldIconFlags {
    /// K5-10 — the flags `AWorldListItem.GetIcon`/`GetIcons`/`GetSeedIcon`
    /// (`AWorldListItem.cs:87-200`) read, from the v22 world-entry header. A
    /// pre-v22 entry reports `seeds == 0` and `crimson == false`, i.e. the
    /// plain-corruption icon (the old fixed `IconCrimson` was the deviation).
    /// A08-0413: the saved bits are read as-is, like the C# listing's nine
    /// `ReadBoolean` fields (`WorldFile.cs:249-289`); `SeedFlags::from_sum`'s
    /// zenith cascade belongs to `EnableSeedOptions`/world creation only.
    pub fn from_entry(entry: &save_list::WorldEntry) -> Self {
        use tr_core::seeds::SeedFlags as F;
        let f = F::from(entry.seeds);
        Self {
            hardmode: entry.hard_mode,
            // `WorldFileData.HasCorruption` = `!crimson` (`:194-197`).
            corruption: !entry.crimson,
            zenith: f.contains(F::ZENITH),
            drunk: f.contains(F::DRUNK),
            ftw: f.contains(F::FOR_THE_WORTHY),
            bees: f.contains(F::NOT_THE_BEES),
            anniversary: f.contains(F::TENTH_ANNIVERSARY),
            dont_starve: f.contains(F::DONT_STARVE),
            remix: f.contains(F::REMIX),
            no_traps: f.contains(F::NO_TRAPS),
            skyblock: f.contains(F::SKYBLOCK),
        }
    }
}

/// `GetSeedIcon` produces the C# asset path (`Images/UI/Icon…`); the atlas
/// stores the same sheet without the `Images/` content root (K5-10).
fn atlas_icon_name(name: &str) -> &str {
    name.strip_prefix("Images/").unwrap_or(name)
}

/// `GetSeedIcon` (`AWorldListItem.cs:187-200`): `"Images/UI/Icon"` +
/// (`hardmode_variants` && `IsHardMode` ? "Hallow" : "") + (`evil_variants` ?
/// (`HasCorruption` ? "Corruption" : "Crimson") : "") + `seed`.
pub fn seed_icon_name(
    flags: &WorldIconFlags,
    seed: &str,
    hardmode_variants: bool,
    evil_variants: bool,
) -> String {
    let mut text = String::from("Images/UI/Icon");
    if hardmode_variants && flags.hardmode {
        text.push_str("Hallow"); // `:190-193`
    }
    if evil_variants {
        let evil = if flags.corruption {
            "Corruption"
        } else {
            "Crimson"
        };
        text.push_str(evil); // `:194-197`
    }
    text.push_str(seed); // `:198`
    text
}

/// `GetIcon` (`AWorldListItem.cs:87-126`): the FIRST matching seed flag wins,
/// in C# if-order — Zenith, Drunk (both no evil variants), FTW, Bees,
/// Anniversary, DontStarve, Remix, Traps, Skyblock (no hardmode/evil variants),
/// else the plain `""` seed (all variants).
pub fn first_icon_name(flags: &WorldIconFlags) -> String {
    if flags.zenith {
        return seed_icon_name(flags, "Everything", true, false); // `:89-92`
    }
    if flags.drunk {
        return seed_icon_name(flags, "CorruptionCrimson", true, false); // `:93-96`
    }
    if flags.ftw {
        return seed_icon_name(flags, "FTW", true, true); // `:97-100`
    }
    if flags.bees {
        return seed_icon_name(flags, "NotTheBees", true, true); // `:101-104`
    }
    if flags.anniversary {
        return seed_icon_name(flags, "Anniversary", true, true); // `:105-108`
    }
    if flags.dont_starve {
        return seed_icon_name(flags, "DontStarve", true, true); // `:109-112`
    }
    if flags.remix {
        return seed_icon_name(flags, "Remix", true, true); // `:113-116`
    }
    if flags.no_traps {
        return seed_icon_name(flags, "Traps", true, true); // `:117-120`
    }
    if flags.skyblock {
        return seed_icon_name(flags, "Skyblock", false, false); // `:121-124`
    }
    seed_icon_name(flags, "", true, true) // `:125`
}

/// `GetIcons` (`AWorldListItem.cs:128-169`): the `UICyclingImage` texture list
/// — every matching seed flag appends (Drunk first; **no Zenith arm**, the
/// zenith world takes the framed glitch icon instead, `:173-179`), in the
/// same if-order as [`first_icon_name`]; an empty list falls back to the one
/// plain-seed icon (`:163-168`).
pub fn icon_name_list(flags: &WorldIconFlags) -> Vec<String> {
    let mut list = Vec::new();
    if flags.drunk {
        list.push(seed_icon_name(flags, "CorruptionCrimson", true, false)); // `:131-134`
    }
    if flags.ftw {
        list.push(seed_icon_name(flags, "FTW", true, true)); // `:135-138`
    }
    if flags.bees {
        list.push(seed_icon_name(flags, "NotTheBees", true, true)); // `:139-142`
    }
    if flags.anniversary {
        list.push(seed_icon_name(flags, "Anniversary", true, true)); // `:143-146`
    }
    if flags.dont_starve {
        list.push(seed_icon_name(flags, "DontStarve", true, true)); // `:147-150`
    }
    if flags.remix {
        list.push(seed_icon_name(flags, "Remix", true, true)); // `:151-154`
    }
    if flags.no_traps {
        list.push(seed_icon_name(flags, "Traps", true, true)); // `:155-158`
    }
    if flags.skyblock {
        list.push(seed_icon_name(flags, "Skyblock", false, false)); // `:159-162`
    }
    if list.is_empty() {
        list.push(seed_icon_name(flags, "", true, true)); // `:167`
    }
    list
}

/// The animated Zenith sheet (`Images/UI/IconEverythingAnimated`,
/// `AWorldListItem.cs:175`): 7x16 `UIImageFramed` cells, packed as a whole
/// sheet in `assets::WORLD_ICON_SHEETS` and drawn cell-by-cell through
/// [`glitch_frame_src`].
pub const EVERYTHING_ANIMATED_SHEET: &str = "UI/IconEverythingAnimated";

/// `GetIconElement` (`AWorldListItem.cs:171-185`): the atlas sheet name the
/// `UICyclingImage(GetIcons())` icon shows at `anim_time` (45 updates' worth of
/// 60 Hz frames per step, the `UICyclingImage` clock, reset per activation via
/// [`WorldIconState`]). A Zenith world takes the animated sheet instead
/// (`draw_card` draws `EVERYTHING_ANIMATED_SHEET` from its [`GlitchAnimation`]);
/// the Zenith `[GetIcon] ++ GetIcons()` list here is only the static fallback
/// for a stripped content pack (and the workshop rows). K9-14.
pub fn world_icon_sheet_name(flags: &WorldIconFlags, anim_time: f32) -> String {
    let cycle = icon_name_list(flags);
    let icons: Vec<String> = if flags.zenith {
        let mut v = vec![first_icon_name(flags)];
        v.extend(cycle.iter().cloned());
        v
    } else {
        cycle
    };
    let frames = (anim_time.max(0.0) * 60.0) as usize;
    let idx = if icons.is_empty() { 0 } else { (frames / 45) % icons.len() };
    atlas_icon_name(&icons[idx]).to_string()
}

/// The active `_worldIcon` element size (A08-0174): `GetIconElement`
/// (`AWorldListItem.cs:171-185`) builds a `UIImageFramed`/`UICyclingImage`
/// whose dimensions are the texture's own (`UIImage.SetImage`,
/// `UIImage.cs:52-56`), and `UIWorldListItem.DrawSelf` reads
/// `_worldIcon.GetDimensions()` (`:490-491`) to place the name, divider and
/// info panels. `IconEverythingAnimated` is a 434x960 7x16 sheet -> a 62x60
/// cell; `IconHallowCrimson` / `IconHallowCorruption` are the only 59x58
/// icons; every other `Icon*.xnb` is 60x58 (the only cycled list with a
/// 59-wide icon is the plain single-icon `GetIcons()` fallback: special-seed
/// cycles are all 60x58).
pub fn world_icon_size(flags: &WorldIconFlags) -> [f32; 2] {
    if flags.zenith {
        return [62.0, 60.0];
    }
    // At `anim_time = 0` the cycling icon shows `icon_name_list(flags)[0]`;
    // the only 59-wide sheets (`IconHallowCrimson`/`IconHallowCorruption`) are
    // the plain hardmode icons, with no seed-flag variant prefix/suffix. Check
    // the flags directly instead of materializing the icon-name list per card
    // (C0541: the old path allocated a Vec<String> twice per `hit`/`draw` row).
    let special = flags.drunk
        || flags.ftw
        || flags.bees
        || flags.anniversary
        || flags.dont_starve
        || flags.remix
        || flags.no_traps
        || flags.skyblock;
    if flags.hardmode && !special {
        [59.0, 58.0]
    } else {
        [60.0, 58.0]
    }
}

/// `GetIcons().Count >= 2 && !ZenithWorld` (`UIWorldListItem.cs:83`): the
/// `IconMixedSeed` overlay exists. The hit-test uses this to add the 22x18
/// overlay as its own element, so its double-click does not reach `PlayGame`
/// (`:69` - the handler compares `listeningElement == evt.Target`).
pub fn mixed_seed_overlay(entry: &save_list::WorldEntry) -> bool {
    let flags = WorldIconFlags::from_entry(entry);
    mixed_seed_overlay_flags(&flags)
}

/// [`mixed_seed_overlay`] over already-parsed flags: `icon_name_list` pushes
/// one entry per set seed flag and one fallback when none is set, so the
/// count is `>= 2` exactly when at least two seed flags are set (no allocation).
fn mixed_seed_overlay_flags(flags: &WorldIconFlags) -> bool {
    if flags.zenith {
        return false;
    }
    [
        flags.drunk,
        flags.ftw,
        flags.bees,
        flags.anniversary,
        flags.dont_starve,
        flags.remix,
        flags.no_traps,
        flags.skyblock,
    ]
    .into_iter()
    .filter(|set| *set)
    .count()
        >= 2
}

/// The zenith glitch animation's state (`AWorldListItem.cs:15-19`) - the
/// `IconEverythingAnimated` 7x16 sheet's frame walk (`GetIconElement`,
/// `:173-179`). The three `Main.rand` rolls are **injected** (`roll_next`):
/// the element runs on `Main.rand` inside the UI update pass, an RNG stream
/// the port does not model for the front-end (same documented-skip ruling as
/// d82's sacrifice particles) — the caller supplies the rolls in C# order and
/// the state machine stays 1:1.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GlitchAnimation {
    /// `_glitchFrameCounter` (`:15`).
    pub frame_counter: i32,
    /// `_glitchFrame` (`:17`).
    pub frame: i32,
    /// `_glitchVariation` (`:19`).
    pub variation: i32,
}

impl GlitchAnimation {
    /// `UpdateGlitchAnimation` (`AWorldListItem.cs:21-41`). `roll_next` is
    /// called in C# order: (1) the tick threshold `Next(min, num + 1)` —
    /// `(15, 121)` while frame 0, `(3, 4)` otherwise (`:24-31`); only on the
    /// advance tick (2) `Next(3)` when the new frame is 4/8/12 (`:35`), and
    /// only when that roll is 0 (3) `Next(7)` re-picks the variation (`:37`).
    /// Returns the `SetFrame(7, 16, variation, frame, 0, 0)` pick (`:40`).
    pub fn update(&mut self, mut roll_next: impl FnMut(i32, i32) -> i32) -> (i32, i32) {
        let (min_value, num) = if self.frame == 0 { (15, 120) } else { (3, 3) }; // `:24-30`
        self.frame_counter += 1; // `++this._glitchFrameCounter` (`:31`)
        if self.frame_counter >= roll_next(min_value, num + 1) {
            self.frame_counter = 0; // `:33`
            self.frame = (self.frame + 1) % 16; // `:34`
            if (self.frame == 4 || self.frame == 8 || self.frame == 12) && roll_next(0, 3) == 0 {
                self.variation = roll_next(0, 7); // `:35-38`
            }
        }
        (self.variation, self.frame) // `SetFrame` (`:40`)
    }

    /// The sheet cell for the current `(variation, frame)` (`:40`'s
    /// `SetFrame(7, 16, _glitchVariation, _glitchFrame, 0, 0)`).
    pub fn frame_src(&self, sheet: &tr_render::SheetRect) -> [f32; 4] {
        glitch_frame_src(sheet, self.variation, self.frame)
    }
}

/// The `IconEverythingAnimated` cell `SetFrame(7, 16, variation, frame, 0, 0)`
/// selects (`AWorldListItem.cs:40`) — `Texture2D.Frame`/`Utils.Frame(7, 16,
/// variation, frame)` (`Utils.cs:1381-1387`, the `val.Frame(7, 16)` ctor at
/// `:175-176`): the integer cell `width/7 x height/16` at `(cw*variation,
/// ch*frame)`, drawn at the cell's own size (`UIImageFramed.cs:16-23,45-49`).
///
/// Wired (`a02-105` closed): the animated sheet is packed by
/// `assets.rs::WORLD_ICON_SHEETS` (`EVERYTHING_ANIMATED_SHEET`), `App`'s
/// [`WorldIconState`] carries the per-card `GlitchAnimation` and ticks it with
/// the bare `Main.rand` rolls while the world select is live (`app/frame.rs`),
/// and `draw_card` draws the cell for a Zenith card.
pub fn glitch_frame_src(sheet: &tr_render::SheetRect, variation: i32, frame: i32) -> [f32; 4] {
    let cw = sheet.width / 7;
    let ch = sheet.height / 16;
    [
        (cw * variation as u32) as f32,
        (ch * frame as u32) as f32,
        cw as f32,
        ch as f32,
    ]
}

/// The live Select World list's per-card icon animation state (`App`'s
/// `world_icon_state`): one [`GlitchAnimation`] per Zenith card (C#
/// `UIWorldListItem`'s `_glitchFrame*` fields, ticked by the `UIImageFramed`
/// `OnUpdate` on every `MenuUI.Update`) and the `UICyclingImage` frame counter
/// the non-Zenith cards share. Both restart at 0 when `UIWorldSelect.
/// UpdateWorldsList` (`UIWorldSelect.cs:153-166`) rebuilds the cards —
/// `App::resort_worlds` calls [`WorldIconState::reset`] on every activation
/// and reorder.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WorldIconState {
    /// Per card: `Some` for a Zenith world (only that card subscribes
    /// `UpdateGlitchAnimation`, `AWorldListItem.cs:173-179`, so only it rolls
    /// `Main.rand`), `None` otherwise.
    pub glitch: Vec<Option<GlitchAnimation>>,
    /// Updates since the list was rebuilt (`UICyclingImage._framesCounted`,
    /// `UICyclingImage.cs:18-37`): one step per 45 updates, one advance per
    /// `MenuUI.Update` pass.
    pub frames: u32,
}

impl WorldIconState {
    /// `UpdateWorldsList`'s rebuild (`UIWorldSelect.cs:153-166`): fresh
    /// `UIWorldListItem`s → fresh `_glitchFrame = 0` walkers and the cycling
    /// index back at the first icon.
    pub fn reset(&mut self, worlds: &[save_list::WorldEntry]) {
        self.glitch = worlds
            .iter()
            .map(|e| WorldIconFlags::from_entry(e).zenith.then(GlitchAnimation::default))
            .collect();
        self.frames = 0;
    }

    /// One `MenuUI.Update` pass while the Select World screen is live:
    /// advance the `UICyclingImage` frame counter and tick each Zenith card's
    /// `UpdateGlitchAnimation`, in card order, against the bare `Main.rand`.
    pub fn tick(&mut self, worlds: &[save_list::WorldEntry], rng: &mut tr_core::UnifiedRandom) {
        if self.glitch.len() != worlds.len() {
            self.reset(worlds);
        }
        self.frames = self.frames.wrapping_add(1);
        for (slot, entry) in self.glitch.iter_mut().zip(worlds) {
            if !WorldIconFlags::from_entry(entry).zenith {
                continue;
            }
            let g = slot.get_or_insert_with(GlitchAnimation::default);
            g.update(|lo, hi| rng.next_range(lo, hi));
        }
    }

    /// The `anim_time` seconds `world_icon_sheet_name` expects for the
    /// per-activation frame counter (`frames / 60`).
    pub fn cycle_time(&self) -> f32 {
        self.frames as f32 / 60.0
    }
}

// --- Screen layout ---------------------------------------------------------------

/// The whole screen (`UIWorldSelect.OnInitialize` `:38-88`). The ctor is the
/// `UICharacterSelect` twin setter-for-setter (Width 0.8/MaxWidth 650 root
/// `:41-45`, `(-110, 1)` panel `:47-48` with the same `(33, 43, 79) * 0.8f`
/// background `:49`, list + ListPadding 5 `:53-55`, scrollbar `:57-60`,
/// `UI.SelectWorld` header `:62-66`, Back `:68-78`, New `:79-86`), so the
/// rect table *is* Task 3's — only `header_w` changes, because the caller now
/// measures "Select World" instead of "Select Player" (`UIWorldSelect.cs:62`).
/// `list_w` carries the `Recalculate` branch (`:90-108`): 626 detached /
/// 601 attached, [`attach_scrollbar`].
#[allow(dead_code)] // pins tested only; consumed by Task 8 (the App routes
// the world clicks through `char_select::resolved_layout`, the twin body).
pub fn layout(screen: Vec2, header_w: f32, list_w: f32) -> Layout {
    super::char_select::layout(screen, header_w, list_w)
}

/// One world card's geometry (Review Focus 2's single layout function).
/// `row_rect` is the card list's rect and `index` the row: card i sits at
/// `(list.x, list.y + i*101, list.w, 96)` — the 96 px card
/// `UIWorldListItem.cs:227` `Height.Set(96f, 0f)`) plus one 5 px
/// `ListPadding` per row (`UIWorldSelect.cs:55`). The plan's
/// `card_layout(card, has_been_played)` grew the `row_rect`/`index` front half
/// in the Task 3 review (one layout function feeds both the hit-tests and the
/// draw), keeping `has_been_played` last: it gates [`CardLayout::played_icon`],
/// the card's only status icon.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CardLayout {
    /// The card `UIPanel` itself — `Width (0, 1)`, `Height 96`, `SetPadding(6)`
    /// (`:225-231`).
    pub card: [f32; 4],
    /// The world icon cell — `GetIconElement` (`AWorldListItem.cs:171-185`):
    /// the Zenith animated `UIImageFramed` (`IconEverythingAnimated` 7x16
    /// cell) or the `UICyclingImage(GetIcons())` texture, both `Left (4, 0)`
    /// (`:177`/`:183`), texture-sized 60x58 (`UIImage.SetImage` resizes to
    /// the texture, `UIImage.cs` ctor). The sheet name follows the v22 header
    /// flags through [`WorldIconFlags::from_entry`] (K5-10), not a fixed
    /// `IconCrimson`.
    pub icon: [f32; 4],
    /// `ButtonPlay` 22x22, `Left 4`, `VAlign 1` (`:95-103`).
    pub play: [f32; 4],
    /// `ButtonFavorite*` 22x22, `Left 28` (`:105-112`).
    pub favorite: [f32; 4],
    /// `ButtonSeed` 22x22, `Left 52` (`:126-137`) — present only when
    /// `_data.WorldGeneratorVersion != 0L` (`WorldFileData.HasValidSeed`,
    /// `WorldEntry::has_seed`); the slot's `num += 24f` pushes rename/label.
    pub seed: Option<[f32; 4]>,
    /// `ButtonRename` 22x22, `Left num` (`:138-145`) — 52 without the seed
    /// slot, 76 with it (the cloud `:124` slot stays skipped).
    pub rename: [f32; 4],
    /// `ButtonDelete` 22x22, `HAlign 1` + `VAlign 1` (`:147-159`).
    pub delete: [f32; 4],
    /// The hover label, `Left num` (`:161-164`) — 80 without the seed slot,
    /// 104 with it (4 `:95` + 24 `:104` + 24 `:113` + [24 seed `:136`] + 24
    /// `:146` + 4 `:160`), `Top -3`, `VAlign 1`; the empty `UIText` is 0 wide
    /// and 16 tall (`UIText.cs:186-189`).
    pub label: [f32; 4],
    /// The delete hover label, `Left -30`, `HAlign 1`, `Top -3`, `VAlign 1`
    /// (`:166-170`) — its right edge is the anchor; the text grows leftward.
    pub delete_label: [f32; 4],
    /// The `IconPlayedBefore` status icon, drawn only when the active player
    /// has played the world (`:173-187`). The element is the texture-sized
    /// 25x28 at `HAlign 1, Left 0, Top -6` (`:177-179`); `ImageScale = 0.75f`
    /// (`:180`) shrinks the *draw* around the element box
    /// (`UIImage.DrawSelf`: position `+ size*(1-0.75)/2`, scale 0.75), so this
    /// stores the drawn 18.75x21 sprite rect.
    pub played_icon: Option<[f32; 4]>,
    /// `DrawBorderString` name position: `num + 6, dimensions.Y - 2` where
    /// `num` is the icon's right edge and `dimensions` the icon element
    /// (`:493-500`).
    pub name_pos: [f32; 2],
    /// The `Divider` strip at `(num, inner.Y + 21)`, stretched to the card's
    /// **outer** right edge (`:501` — `GetDimensions()`, not the inner one),
    /// the 8x4 texture scaled by `width / 8`.
    pub divider: [f32; 4],
    /// The difficulty panel: `num + 6, inner.Y + 29`, `num2 = 100` px
    /// (`:502-505`).
    pub difficulty_panel: [f32; 4],
    /// The size panel: `vector.X += num2 + 5f` (`:511`), `num3 = 150` px —
    /// 190 px for every non-English culture (`:512-516`, the translated
    /// "World Size: …" label is longer). [`card_layout`] is the English arm;
    /// [`card_layout_for`] takes the culture flag.
    pub size_panel: [f32; 4],
    /// The created panel: the rest of the inner width —
    /// `num4 = inner right - vector.X` (`:523`).
    pub created_panel: [f32; 4],
}

/// Row `index`'s card geometry at the C# default (English) culture widths.
/// The runtime draw calls [`card_layout_for`] with the active culture; the
/// hit-test does not use these three info rects, so it keeps this arm.
pub fn card_layout(row_rect: [f32; 4], index: usize, has_been_played: bool) -> CardLayout {
    card_layout_for(row_rect, index, has_been_played, false, false)
}

/// Row `index`'s card geometry. `non_english` is
/// `!GameCulture.FromCultureName(English).IsActive` (`UIWorldListItem.cs:513`):
/// it widens only the size panel (`num5 += 40`) and shifts the created panel's
/// left edge by the same 40 px. `has_seed` is
/// `_data.WorldGeneratorVersion != 0L` (`:126`): it adds the seed slot's
/// `num += 24f` (`:136`) ahead of rename/label. See [`CardLayout`] for the
/// field-by-field cites.
pub fn card_layout_for(
    row_rect: [f32; 4],
    index: usize,
    has_been_played: bool,
    non_english: bool,
    has_seed: bool,
) -> CardLayout {
    card_layout_for_icon(row_rect, index, has_been_played, non_english, has_seed, [60.0, 58.0])
}

/// [`card_layout_for`] with the active `_worldIcon` size ([`world_icon_size`],
/// A08-0174): the name, divider and info panels derive from the icon's right
/// edge (`UIWorldListItem.cs:490-502`) and the overlays clamp against its
/// width/height, so the live draw and the hit table pass the entry's icon
/// size through here instead of assuming 60x58.
pub fn card_layout_for_icon(
    row_rect: [f32; 4],
    index: usize,
    has_been_played: bool,
    non_english: bool,
    has_seed: bool,
    icon_size: [f32; 2],
) -> CardLayout {
    let shift = index as f32 * CARD_PITCH; // 96 px card + 5 px ListPadding
    let card = [row_rect[0], row_rect[1] + shift, row_rect[2], CARD_H]; // `:227` Height.Set(96f)
    let inner = uistate::inner(card, CARD_PADDING); // `SetPadding(6)` (`:229`)
    let (ix, iy, iw) = (inner[0], inner[1], inner[2]);
    let bottom = iy + inner[3]; // the `VAlign 1` anchor

    // `GetIconElement()`'s `Left = new StyleDimension(4f, 0f)`
    // (`AWorldListItem.cs:177`/`:183`); the icon texture's own size
    // (`UIImage.SetImage`, `UIImage.cs:52-56`; Zenith's 7x16 frame cell
    // 62x60, Hallow base icons 59x58, else 60x58), `Top` unset (0).
    let icon = [ix + 4.0, iy, icon_size[0], icon_size[1]];
    let icon_right = icon[0] + icon[2]; // DrawSelf's `num` (`:491`)

    // The ctor's `num` walk (`:95-160`): 4 (play), +24 (favorite at 28),
    // then the conditional slots — the cloud `:124` (skipped, no
    // `SocialAPI.Cloud`) and the seed `:136` (only for `has_seed`) — then
    // rename at the walked `num` (`:140`), +24 (`:146`) and +4 (`:160`) ->
    // the label. Rename 52 / label 80 without the seed, 76 / 104 with it.
    let (_, seed_left, rename_left, label_left) = conditional_button_lefts(false, has_seed);
    // `UIText` is 16 tall at scale 1 and 0 wide while empty (`UIText.cs:186-189`).
    let label_h = 16.0;
    let label_y = bottom - label_h - 3.0; // `Top.Set(-3f)` + `VAlign 1`

    // The played icon element (`:173-187`): the texture-sized 25x28
    // (`IconPlayedBefore`, decoded), `HAlign 1`, `Left (0, 0)`,
    // `Top (-6, 0)`: x = inner right - 25, y = inner top - 6. `ImageScale
    // 0.75f` (`:180`) shrinks the draw to 18.75x21 around the element centre
    // (`UIImage.DrawSelf`: `dimensions.Position() + size*(1-ImageScale)/2`,
    // origin zero), which is the rect stored here.
    let played_icon = if has_been_played {
        let (ex, ey) = (ix + iw - 25.0, iy - 6.0);
        Some([
            ex + 25.0 * 0.125,
            ey + 28.0 * 0.125,
            25.0 * 0.75,
            28.0 * 0.75,
        ])
    } else {
        None
    };

    CardLayout {
        card,
        icon,
        // The 22x22 image buttons, `VAlign 1` (`:97/:106/:139/:149`).
        play: [ix + 4.0, bottom - 22.0, 22.0, 22.0],
        favorite: [ix + 28.0, bottom - 22.0, 22.0, 22.0],
        // `:126-137` — the seed slot, conditional on `HasValidSeed`.
        seed: seed_left.map(|left| [ix + left, bottom - 22.0, 22.0, 22.0]),
        rename: [ix + rename_left, bottom - 22.0, 22.0, 22.0],
        // `HAlign = 1f` + `VAlign = 1f` (`:149-150`).
        delete: [ix + iw - 22.0, bottom - 22.0, 22.0, 22.0],
        label: [ix + label_left, label_y, 0.0, label_h],
        // `Left.Set(-30f)` + `HAlign 1` (`:166-170`) — the right edge anchors.
        delete_label: [ix + iw - 30.0, label_y, 0.0, label_h],
        played_icon,
        // `new Vector2(num + 6f, dimensions.Y - 2f)` (`:500`).
        name_pos: [icon_right + 6.0, icon[1] - 2.0],
        // `:501` — y = `innerDimensions.Y + 21f`, width to the card's OUTER
        // right (`GetDimensions()`), the 8x4 `Divider` scaled by `dx / 8f`.
        divider: [
            icon_right,
            iy + 21.0,
            card[0] + card[2] - icon_right,
            4.0,
        ],
        // `new Vector2(num + 6f, innerDimensions.Y + 29f)`, `num2 = 100f`
        // (`:502-505`).
        difficulty_panel: [icon_right + 6.0, iy + 29.0, 100.0, 27.0],
        // `vector.X += num2 + 5f` (`:511`), then `num5 = 150f` (+40 for every
        // non-English culture, `:512-516`).
        size_panel: [
            icon_right + 6.0 + 105.0,
            iy + 29.0,
            if non_english { 190.0 } else { 150.0 },
            27.0,
        ],
        // `vector.X += num5 + 5f` (`:522`), `num6 = inner right - vector.X` (`:523`).
        created_panel: [
            icon_right + 6.0 + 105.0 + if non_english { 195.0 } else { 155.0 },
            iy + 29.0,
            ix + iw - (icon_right + 6.0 + 105.0 + if non_english { 195.0 } else { 155.0 }),
            27.0,
        ],
    }
}

/// The status icon overlays' rects — `IconCompletion` when the world has
/// defeated the Moon Lord (`UIWorldListItem.cs:72-83`: `HAlign 0.5, VAlign
/// 0.5, Top (-10, 0), Left (-3, 0)`, the 64x70 texture), `IconMixedSeed` for
/// the multi-seed worlds (`:84-94`: `HAlign 0, VAlign 1, Top/Left (0, 0)`,
/// 22x18) — both children of the [`CardLayout::icon`] element — and
/// `IconNewlyGenerated` for a never-played new world (`:188-202`: `HAlign 1,
/// Left = num2 - 2`, `Top -6`, the 24x28 texture at `ImageScale 0.75`), a
/// sibling of the played icon with the played draw's `num2 -= 24` ahead of it
/// (`:188-202`; the played twin is `:173-187`).
///
/// Both status icons are appended to the CARD (`Append(uIImage)` `:185`,
/// `Append(uIImage2)` `:200`), so their `HAlign = 1` resolves against the
/// card's inner width — the anchor the old icon-anchored variant got wrong
/// (`a11-wsel-03-1`); `card` is required for the same reason
/// [`overlay_rects_for`] exists.
pub fn overlay_rects(
    card: [f32; 4],
    icon: [f32; 4],
    has_been_played: bool,
) -> [[f32; 4]; 3] {
    overlay_rects_for(card, icon, has_been_played)
}

/// The live draw's overlay rects: the same trio with the newly-generated badge
/// anchored on the **card's inner right** — the C# appends it to the card
/// panel, so `HAlign = 1` resolves against the card's inner width
/// (`UIWorldListItem.cs:188-202`), not the icon's.
pub fn overlay_rects_for(
    card: [f32; 4],
    icon: [f32; 4],
    has_been_played: bool,
) -> [[f32; 4]; 3] {
    let inner = uistate::inner(card, CARD_PADDING);
    overlay_rects_impl(icon, has_been_played, inner[0] + inner[2])
}

fn overlay_rects_impl(
    icon: [f32; 4],
    has_been_played: bool,
    newly_right: f32,
) -> [[f32; 4]; 3] {
    // The element box: 64x70 clamped to the icon inner by the Fill maxima
    // (`MaxWidth`/`MaxHeight` = Fill, `UIElement.cs:33-35`, against the icon's
    // own size: 60x58, 59x58 or Zenith's 62x60). Resolved with the pre-clamped
    // size so the alignment matches the C# (`x += parentW*HAlign - W*HAlign`
    // on the clamped W/H).
    let completion = uistate::resolve(
        icon,
        Style::px(-3.0),  // `:79`
        Style::px(-10.0), // `:78`
        Style::px(64.0),  // 64 clamped by `MaxWidth = Fill` (icon-wide parent)
        Style::px(70.0),  // 70 clamped by `MaxHeight = Fill` (icon-tall parent)
        0.5,              // `HAlign = 0.5f` (`:76`)
        0.5,              // `VAlign = 0.5f` (`:77`)
        0.0,
        0.0,
        icon[2],
        [0.0; 4],
    );
    let mixed = uistate::resolve(
        icon,
        Style::px(0.0), // `Left = FromPixels(0f)` (`:91`)
        Style::px(0.0), // `Top = FromPixels(0f)` (`:90`)
        Style::px(22.0),
        Style::px(18.0),
        0.0, // `HAlign = 0f` (`:88`)
        1.0, // `VAlign = 1f` (`:89`)
        0.0,
        0.0,
        icon[2],
        [0.0; 4],
    );
    // `UIImage.DrawSelf` draws the texture at its own size (`ImageScale` 1,
    // origin zero) from the element box's position. The newly-generated twin
    // (Task 8's pin) resolves the same `UIImage.DrawSelf` shrink: element
    // `HAlign 1, Left = num2 - 2` with the played icon's `num2 -= 24` ahead
    // (`:188-202` — both icons, the plan's correction), so x =
    // `icon right - 24 - 26`, and the 24x28 texture draws 18x21 from the
    // shrunk-around-centre origin, `Top -6`.
    [
        [completion[0], completion[1], 64.0, 70.0],
        [mixed[0], mixed[1], 22.0, 18.0],
        // `Left = num2 - 2` where the played icon's `num2 -= 24` only runs when
        // that icon exists (`:173-186` vs `:187-199`). The element `Width` is
        // the texture width 24 (`AllowResizingDimensions` -> `UIImage.cs:52-56`;
        // `ImageScale` only shrinks the draw, not the layout), so the HAlign-1
        // element box is `right - 24 + Left` (`UIElement.cs:319`); `DrawSelf`
        // then shrinks the 24x28 around its centre (`+24*0.125`, `+28*0.125`).
        [
            newly_right - 24.0 - 2.0
                - if has_been_played { 24.0 } else { 0.0 }
                + 24.0 * 0.125,
            icon[1] - 6.0 + 28.0 * 0.125,
            24.0 * 0.75,
            28.0 * 0.75,
        ],
    ]
}

/// `UIImage.DrawSelf`'s `ImageScale` shrink (`UIImage.cs:87-98`) is draw-only:
/// the element box — the hover `_dimensions` (`UIElement.cs:354-357`) — keeps
/// the texture size (24x28 or 25x28). Recover it from the stored draw rect.
fn unshrink_draw(r: [f32; 4]) -> [f32; 4] {
    const SCALE: f32 = 0.75;
    let w = r[2] / SCALE;
    let h = r[3] / SCALE;
    [
        r[0] - w * (1.0 - SCALE) * 0.5,
        r[1] - h * (1.0 - SCALE) * 0.5,
        w,
        h,
    ]
}

// --- The created date ------------------------------------------------------------

/// `WorldFileData.GetWorldName(allowCropping: true)`'s crop width
/// (`WorldFileData.cs:128`): `FontAssets.MouseText.Value.CreateCroppedText(
/// text, 494f)`.
pub const WORLD_NAME_CROP_WIDTH: f32 = 494.0;

/// `DynamicSpriteFont.CreateCroppedText` (`DynamicSpriteFont.cs:343-373`):
/// measure the "…" suffix, subtract it from `max_width`, and — while the text
/// is too wide and longer than one **UTF-16 code unit** — drop the last code
/// unit and remeasure (at most 200 iterations); then append "…". A text that
/// already fits is returned untouched. K5-15: the world card crops the name at
/// 494 px before drawing it, so a long/foreign name cannot run into the panels.
pub fn create_cropped_text(
    text: &str,
    max_width: f32,
    measure: impl Fn(&str) -> f32,
) -> String {
    let suffix = '…';
    let suffix_w = measure(&suffix.to_string());
    let max_width = max_width - suffix_w;
    if max_width <= suffix_w {
        return suffix.to_string();
    }
    if measure(text) > max_width {
        let mut cropped = text.to_string();
        let mut num = 200; // the source's loop guard (`:354`)
        while measure(&cropped) > max_width && cropped.encode_utf16().count() > 1 {
            num -= 1;
            if num <= 0 {
                break;
            }
            // C# `Substring(0, Length - 1)` drops one UTF-16 code unit, not a
            // Unicode scalar: an astral char therefore loses one half first
            // (K5-15 review). Rust strings cannot hold a lone surrogate, so
            // the intermediate lossy replacement matches the C# length walk.
            let mut units: Vec<u16> = cropped.encode_utf16().collect();
            units.pop();
            cropped = String::from_utf16_lossy(&units);
            if cropped.encode_utf16().count() == 1 {
                cropped.clear();
                break;
            }
        }
        cropped.push(suffix);
        return cropped;
    }
    text.to_string()
}

/// The English month names of `DateTime.ToString("d MMMM yyyy")`
/// (`UIWorldListItem.cs:525`, the English-culture arm).
const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// The filesystem **creation** time in whole Unix seconds — the fallback for
/// `WorldFileData.CreationTime` when the v23 header has no stored date
/// (`WorldFileData.cs:20`; the metadata ctor sets `File.GetCreationTime` at
/// `:369`, `DateTime.Now` at `:373`, and `FromInvalidWorld` at `:353-375`). K5-8: the old read used
/// `modified()`, so the "Created:" panel changed on every save/rename; the
/// creation stamp does not. A v23+ `.trwld` uses its header value first
/// (`WorldFile.cs:1250`); this is the loader's own `:305-310` arm.
/// `None` without a file (a fake entry) or an unreadable clock. The stamp is
/// UTC; [`created_text`] shifts it to the host's local calendar day before
/// formatting (`a11-wsel-01-6`), matching vanilla's local `DateTime`.
/// A08-0414: signed seconds — `File.GetCreationTime` yields a valid DateTime
/// for pre-1970 stamps too (`WorldFile.cs:309`), so they must not map to None.
pub fn creation_time(path: Option<&std::path::Path>) -> Option<i64> {
    let metadata = std::fs::metadata(path?).ok()?;
    // Some filesystems do not expose a creation stamp; the C# falls back to
    // the epoch-ish default, the port keeps the modified stamp instead of
    // dropping the panel.
    let stamp = metadata.created().or_else(|_| metadata.modified()).ok()?;
    match stamp.duration_since(std::time::UNIX_EPOCH) {
        Ok(d) => Some(d.as_secs() as i64),
        Err(e) => {
            let d = e.duration();
            let mut secs = -(d.as_secs() as i64);
            // A sub-second pre-epoch remainder floors to the previous whole
            // second, as `DateTime`'s tick truncation does.
            if d.subsec_nanos() != 0 {
                secs -= 1;
            }
            Some(secs)
        }
    }
}

/// `UI.WorldCreatedFormat` "Created: {0}" filled with
/// `CreationTime.ToString("d MMMM yyyy")` (`:525`, English culture — the day
/// unpadded, the full month name). No time -> an empty panel text (the panel
/// itself still draws).
pub fn format_created(unix_secs: i64) -> String {
    format_created_for(unix_secs, tr_core::localization::GameCulture::English)
}

/// `UIWorldListItem.cs:525`'s two date arms: the English `"d MMMM yyyy"`
/// string or, for every other culture, `CreationTime.ToShortDateString()`.
pub fn format_created_for(
    unix_secs: i64,
    culture: tr_core::localization::GameCulture,
) -> String {
    // `86400` secs/day; the civil-from-days conversion (Hinnant) maps the day
    // number to `(year, month, day)` without a date library. `div_euclid`
    // keeps a pre-1970 instant on the right civil day (`-1` -> 31 Dec 1969,
    // A08-0414); `civil_from_days` already takes signed days.
    let days = unix_secs.div_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    if culture == tr_core::localization::GameCulture::English {
        return format!("{day} {} {year}", MONTHS[(month - 1) as usize]);
    }
    short_date(year, month, day, culture)
}

/// `DateTime.ToShortDateString()` under each shipped culture's
/// `ShortDatePattern` (the C# reads `CultureInfo.CurrentCulture`, which
/// `Language.ActiveCulture` sets). English is handled by [`format_created_for`]
/// before this is reached; it is listed for completeness.
fn short_date(
    year: i64,
    month: u32,
    day: u32,
    culture: tr_core::localization::GameCulture,
) -> String {
    use tr_core::localization::GameCulture as C;
    match culture {
        // en-US, the one arm the card never uses.
        C::English => format!("{month}/{day}/{year}"),
        // pl-PL `d.MM.yyyy` (the day is NOT padded, `a11-wsel-03-2`).
        C::Polish => format!("{day}.{month:02}.{year}"),
        // dd.MM.yyyy
        C::German | C::Russian => format!("{day:02}.{month:02}.{year}"),
        // zh-Hans `yyyy/M/d` (the CJK short pattern keeps the unpadded fields);
        // `zh-Hant` (ChineseTraditional, `GameCulture.cs:116-117`) is instead
        // `d/M/yyyy` in the .NET Framework 4.x NLS `CultureInfo` data the game
        // runs on (`LanguageManager.cs:97` sets `CurrentCulture` to it;
        // `UIWorldListItem.cs:525` calls `ToShortDateString()`).
        C::Chinese => format!("{year}/{month}/{day}"),
        C::ChineseTraditional => format!("{day}/{month}/{year}"),
        // yyyy/MM/dd
        C::Japanese => format!("{year}/{month:02}/{day:02}"),
        // yyyy-MM-dd
        C::Korean => format!("{year}-{month:02}-{day:02}"),
        // dd/MM/yyyy
        C::Italian | C::French | C::Spanish | C::Portuguese => {
            format!("{day:02}/{month:02}/{year}")
        }
    }
}

/// `(year, month, day)` -> days since 1970-01-01 (Hinnant's
/// `days_from_civil`, the inverse of [`civil_from_days`]).
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400; // [0, 399]
    let m = i64::from(month);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(day) - 1; // [0, 365]
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy; // [0, 146096]
    era * 146_097 + doe - 719_468
}

/// `a11-wsel-01-6`: Unix seconds -> the host's LOCAL calendar day, so the
/// card prints the same date vanilla's Local-kind `CreationTime` does. Windows
/// asks the OS for the date-specific DST rule (`SystemTimeToTzSpecificLocalTime`),
/// unix POSIX `localtime_r` (A08-0415); other targets keep the documented UTC
/// stand-in (no time zone database in `std`). The time-of-day rides along
/// unchanged in its local form; only the day matters to the card.
fn local_unix_secs(secs: i64) -> i64 {
    #[cfg(windows)]
    {
        /// `SYSTEMTIME` (`minwinbase.h`): eight consecutive `WORD`s.
        type SystemTime = [u16; 8];

        #[link(name = "kernel32")]
        unsafe extern "system" {
            /// `BOOL SystemTimeToTzSpecificLocalTime(const TIME_ZONE_INFORMATION *,
            /// const SYSTEMTIME *, LPSYSTEMTIME)` — `system` ABI; a null zone
            /// asks for the host's current zone (the `DateTime.Now` rule).
            fn SystemTimeToTzSpecificLocalTime(
                time_zone: *const core::ffi::c_void,
                universal: *const SystemTime,
                local: *mut SystemTime,
            ) -> i32;
        }

        // A08-0414: signed seconds; floor day/remainder so pre-1970 stamps
        // keep their civil date (a pre-epoch `File.GetCreationTime` stamp).
        let days = secs.div_euclid(86_400);
        let (year, month, day) = civil_from_days(days);
        if !(1601..=9999).contains(&year) {
            return secs; // out of SYSTEMTIME's year range: keep the UTC value
        }
        let rem = secs.rem_euclid(86_400);
        let utc: SystemTime = [
            year as u16,
            month as u16,
            0, // day of week: the API ignores it on input
            day as u16,
            (rem / 3600) as u16,
            ((rem / 60) % 60) as u16,
            (rem % 60) as u16,
            0,
        ];
        let mut local: SystemTime = [0; 8];
        // SAFETY: both pointers name live `SYSTEMTIME` buffers for the call; the
        // API keeps no reference afterwards, and a null zone-info pointer is the
        // documented "current time zone" request.
        let ok = unsafe { SystemTimeToTzSpecificLocalTime(core::ptr::null(), &utc, &mut local) };
        if ok == 0 || local[1] == 0 {
            return secs; // unreadable clock: the UTC fallback
        }
        let local_days = days_from_civil(
            i64::from(local[0]),
            u32::from(local[1]),
            u32::from(local[3]),
        );
        let tod = i64::from(local[4]) * 3600 + i64::from(local[5]) * 60 + i64::from(local[6]);
        local_days * 86_400 + tod
    }
    #[cfg(unix)]
    {
        // A08-0415: unix asks POSIX `localtime_r` for the date-specific local
        // wall-clock fields (the same seam as `tr_core::clock`), so a pre-v23 /
        // invalid world's `File.GetCreationTime` stamp lands on the host's
        // local calendar day like C#.
        #[repr(C)]
        struct Tm {
            tm_sec: i32,
            tm_min: i32,
            tm_hour: i32,
            tm_mday: i32,
            tm_mon: i32,
            tm_year: i32,
            tm_wday: i32,
            tm_yday: i32,
            tm_isdst: i32,
            // Slack for the platform-specific `tm_gmtoff`/`tm_zone` tail.
            _tail: [u8; 32],
        }

        #[cfg(target_pointer_width = "64")]
        type TimeT = i64;
        #[cfg(not(target_pointer_width = "64"))]
        type TimeT = i32;

        unsafe extern "C" {
            /// `struct tm *localtime_r(const time_t *timep, struct tm *result);`
            unsafe fn localtime_r(timep: *const TimeT, result: *mut Tm) -> *mut Tm;
        }

        // A 32-bit `time_t` cannot hold far pre/post-epoch stamps: keep UTC.
        #[cfg(target_pointer_width = "32")]
        if secs < i32::MIN as i64 || secs > i32::MAX as i64 {
            return secs;
        }
        let t = secs as TimeT;
        let mut tm = Tm {
            tm_sec: 0,
            tm_min: 0,
            tm_hour: 0,
            tm_mday: 0,
            tm_mon: 0,
            tm_year: 0,
            tm_wday: 0,
            tm_yday: 0,
            tm_isdst: 0,
            _tail: [0; 32],
        };
        // SAFETY: `t` is a live `time_t` and `tm` a correctly sized `struct tm`
        // buffer; `localtime_r` keeps no pointer past the call.
        let ret = unsafe { localtime_r(&t, &mut tm) };
        if ret.is_null() || (tm.tm_mon == 0 && tm.tm_mday == 0) {
            return secs; // unreadable clock: the UTC fallback
        }
        let local_days = days_from_civil(
            i64::from(tm.tm_year) + 1900,
            (tm.tm_mon + 1) as u32,
            tm.tm_mday as u32,
        );
        local_days * 86_400
            + i64::from(tm.tm_hour) * 3600
            + i64::from(tm.tm_min) * 60
            + i64::from(tm.tm_sec)
    }
    #[cfg(not(any(windows, unix)))]
    {
        secs
    }
}

/// Days since 1970-01-01 -> `(year, month, day)` (Howard Hinnant's
/// `civil_from_days`, valid over the whole `u64` seconds range).
/// W4-f43b: shared with the town-arrival `checkXMas` season read
/// (`world_sim/npcs.rs`, `Main.cs:13118-13139` — the C# reads the LOCAL
/// date; the port's UTC stand-in is the recorded deviation, the same one
/// `format_created` carries).
pub(crate) fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = doy - (153 * mp + 2) / 5 + 1; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 }; // [1, 12]
    (y + (m <= 2) as i64, m as u32, d as u32)
}

// --- Hit-testing -----------------------------------------------------------------

/// What a click does (`UIWorldSelect.cs:110-122`, `UIWorldListItem.cs:346-464`
/// + the card handlers). `Play` reaches the App only for a `valid` entry
/// (`PlayGame`'s `base._data.IsValid` guard, `:363` — the same App-side gate
/// as the character card); `Rename` opens the virtual keyboard with
/// `Lang.menu[48]` "Enter World Name:" (`:407-417`); `Delete` routes to the
/// Task 5 confirm (`menuMode = 9`, `:355`); `Back` is
/// `menuMode = multiplayer ? 12 : 1` (`:121`) — the multiplayer target stays
/// with a future multiplayer-flow task (plan phase close-out).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CardAction {
    Play(usize),
    ToggleFavorite(usize),
    /// `SeedButtonClick` (`UIWorldListItem.cs:452-456`): the clipboard takes
    /// `GetFullSeedText()` and the label shows `UI.SeedCopied` until the
    /// button's `ButtonMouseOut` (`:321-324`). The hit slot is this module's;
    /// the clipboard write and the label latch ride the App's click arm
    /// (`app/flow.rs`: `full_seed_text_from_entry` → `ui::clipboard::set_text`,
    /// `App.world_seed_copied` → the `seed_copied` draw argument, A08-0209).
    Seed(usize),
    Rename(usize),
    Delete(usize),
    /// The favourited card's delete click: `:152-155` never *subscribes* the
    /// handler, so the click is dead — the hit-test surfaces that as
    /// `DeleteBlocked` instead of skipping the button (Review Focus 4), and
    /// the `Cannot Delete (Favorited)` label already explains why.
    DeleteBlocked,
    New,
    Back,
    /// `OnLeftDoubleClick` -> `PlayGame` (`UIWorldListItem.cs:70`/`:100`): the
    /// second press of the same card inside 500 ms.
    DoubleClickPlay(usize),
}

/// The screen's click table. `favorites` carries one flag per card - the
/// delete gate needs it (Review Focus 4), so it replaces the plan's bare
/// `cards: usize` (the count is `favorites.len()`). Returns `(hovered card,
/// action)`: a card body without a button is `(Some(i), None)`; `Back`/`New`
/// come back without a card. The caller passes a [`resolved_layout`] so the
/// attached-scrollbar card widths agree with the draw. A `double_click` press
/// resolves to the card's `DoubleClickPlay` - `UIWorldListItem.cs:70`/`:100`'s
/// `OnLeftDoubleClick += PlayGame`, which fires on the second press of the same
/// element inside 500 ms and is the only double-click user in 1.4.5.8.
///
/// The order is `ui::framework::get_element_at` (`UIElement.cs:324-352`): the
/// elements are listed in the source's **append** order - the card bodies and
/// their buttons (`UIWorldListItem.cs:95-159`), then Back (`:76`), then New
/// (`:84`) - and the reverse walk makes the last-appended element take the
/// click, so wherever the rects overlap (the last card's rows run under the fat
/// buttons once the list scrolls, 6+ worlds) it is theirs, not the card's. New
/// and Back are disjoint, so their relative order is cosmetic; inside a card
/// the buttons are disjoint too, and they precede the body they sit on.
pub fn card_hit(
    l: &Layout,
    favorites: &[bool],
    mixed: &[bool],
    mouse: Vec2,
    double_click: bool,
) -> (Option<usize>, Option<CardAction>) {
    card_hit_impl(l, favorites, mixed, &[], &[], &[], &[], mouse, double_click)
}

/// [`card_hit`] fed from the live list instead of the pre-mixed flag slices:
/// `is_favorite` supplies the delete gate, `mixed_seed_overlay` the overlay
/// row, and `has_been_played`/`newly_generated` the two status icons that
/// must swallow the double click (`a11-wsel-02-5`/`03-3`). The App still
/// routes through the flag-slice form until its call site passes the
/// entries (`app/flow.rs`).
pub fn card_hit_worlds(
    l: &Layout,
    worlds: &[save_list::WorldEntry],
    mouse: Vec2,
    double_click: bool,
) -> (Option<usize>, Option<CardAction>) {
    let (favorites, mixed, played, newly, seed) = world_card_flags(worlds);
    let icons = world_card_icon_sizes(worlds);
    card_hit_impl(l, &favorites, &mixed, &played, &newly, &seed, &icons, mouse, double_click)
}

/// The per-card columns the entry-fed hit table reads: favourites, mixed-seed
/// overlays, played-before/newly-generated status icons and the seed slot.
/// Every `*_worlds` entry point feeds the same columns, so the click table and
/// the hover/press ids agree (`a13-134`, `a02-086`).
fn world_card_flags(
    worlds: &[save_list::WorldEntry],
) -> (Vec<bool>, Vec<bool>, Vec<bool>, Vec<bool>, Vec<bool>) {
    (
        worlds.iter().map(|e| e.is_favorite).collect(),
        worlds.iter().map(mixed_seed_overlay).collect(),
        worlds.iter().map(|e| e.has_been_played).collect(),
        worlds.iter().map(|e| e.newly_generated).collect(),
        worlds.iter().map(|e| e.has_seed).collect(),
    )
}

/// The active `_worldIcon` size per card ([`world_icon_size`], A08-0174):
/// the entry-fed hit table builds the icon rect, name/divider/panel edges
/// and mixed-seed overlay from the same draw size `draw_card` uses.
fn world_card_icon_sizes(worlds: &[save_list::WorldEntry]) -> Vec<[f32; 2]> {
    worlds
        .iter()
        .map(|e| world_icon_size(&WorldIconFlags::from_entry(e)))
        .collect()
}

fn card_hit_impl(
    l: &Layout,
    favorites: &[bool],
    mixed: &[bool],
    played: &[bool],
    newly: &[bool],
    seed: &[bool],
    icons: &[[f32; 2]],
    mouse: Vec2,
    double_click: bool,
) -> (Option<usize>, Option<CardAction>) {
    let table = elements_with(l, favorites, mixed, played, newly, seed, icons);
    let Some(id) = super::framework::get_element_at(&table, mouse) else {
        return (None, None);
    };
    card_action_at_impl(&table, favorites, id, double_click)
}

/// [`card_hit_impl`] for the element `id` that took the press: the C#
/// `ClickEvent(lastDown)` target (`UserInterface.cs:249-253`), never a re-hit
/// at the release pointer. A stale id not in the live table resolves to
/// `(None, None)`.
pub fn card_hit_id_worlds(
    l: &Layout,
    worlds: &[save_list::WorldEntry],
    id: u32,
    double_click: bool,
) -> (Option<usize>, Option<CardAction>) {
    let (favorites, mixed, played, newly, seed) = world_card_flags(worlds);
    let icons = world_card_icon_sizes(worlds);
    let table = elements_with(l, &favorites, &mixed, &played, &newly, &seed, &icons);
    if !table.iter().any(|e| e.id == id) {
        return (None, None);
    }
    card_action_at_impl(&table, &favorites, id, double_click)
}

/// The hit-table walk shared by [`card_hit_impl`] and [`card_hit_id_worlds`].
fn card_action_at_impl(
    table: &[super::framework::Element],
    favorites: &[bool],
    id: u32,
    double_click: bool,
) -> (Option<usize>, Option<CardAction>) {
    // The header has no subscribed handler (`:62-67`); its append position
    // makes it topmost over the list's top strip, so the click is dead.
    if id == select_hit::HEADER {
        return (None, None);
    }
    if id == select_hit::NEW {
        return (None, Some(CardAction::New)); // `NewWorldClick` (`:110-116`)
    }
    if id == select_hit::BACK {
        return (None, Some(CardAction::Back)); // `GoBackClick` (`:118-122`)
    }
    if id == select_hit::SCROLLBAR {
        return (None, None);
    }
    // The mixed-seed overlay is a child of the icon, and the two status icons
    // are the card's last children — none is the panel `PlayGame`'s listener
    // was registered on (`:69`), so `listeningElement == evt.Target` fails and
    // the double click never starts the world: `OnLeftDoubleClick`'s
    // `PlayGame` never fires on it (`:69`); the single click bubbles to the
    // card as a plain selection.
    let overlay_base = select_hit::mixed_overlay(0, favorites.len());
    let status_base = played_icon_id(0, favorites.len());
    let seed_base = seed_button_id(0, favorites.len());
    let world_icon_base = world_icon_id(0, favorites.len());
    if id >= world_icon_base {
        // The world icon (`UIWorldListItem.cs:69-71`): `OnLeftDoubleClick +=
        // PlayGame` is subscribed on the icon element itself, so a second
        // press on the icon doubles like the card body; the single click
        // bubbles to the panel as a plain selection (`UIElement.cs:444-447`).
        let card = (id - world_icon_base) as usize;
        if double_click {
            return (Some(card), Some(CardAction::DoubleClickPlay(card)));
        }
        return (Some(card), None);
    }
    if id >= seed_base {
        // The seed `UIImageButton` (`UIWorldListItem.cs:126-136`): its own
        // child element, so a click routes to `SeedButtonClick` (`:452-456`)
        // instead of the card body.
        let card = (id - seed_base) as usize;
        return (Some(card), Some(CardAction::Seed(card)));
    }
    if id >= status_base {
        return (Some(((id - status_base) / 2) as usize), None);
    }
    if id >= overlay_base {
        return (Some((id - overlay_base) as usize), None);
    }
    // The child→parent bubble (`UIElement.cs:444-447`): a click on one of the
    // card's buttons is raised on the button and then on its `UIWorldListItem`
    // panel, so the chain's last id is the card that owns the part.
    let chain = super::framework::bubble_chain(table, id);
    let panel = *chain.last().expect("the chain starts at the hit id");
    let card = ((panel - select_hit::CARD_BASE) / select_hit::PARTS) as usize;
    let part = (id - select_hit::CARD_BASE) % select_hit::PARTS;
    if part == select_hit::PART_BODY {
        if double_click {
            return (Some(card), Some(CardAction::DoubleClickPlay(card)));
        }
        return (Some(card), None);
    }
    let action = match part {
        select_hit::PART_PLAY => Some(CardAction::Play(card)),
        select_hit::PART_FAVORITE => Some(CardAction::ToggleFavorite(card)),
        select_hit::PART_RENAME => Some(CardAction::Rename(card)),
        // The favourite-gated delete returns `DeleteBlocked` rather than
        // nothing (Review Focus 4).
        _ if favorites.get(card).copied().unwrap_or(false) => Some(CardAction::DeleteBlocked),
        _ => Some(CardAction::Delete(card)),
    };
    (Some(card), action)
}

/// The played-before icon's element id for card `i` in a list of `cards` rows:
/// the block after the mixed-seed overlay's (`select_hit::mixed_overlay`),
/// two ids per card (`UIWorldListItem.cs:171-186`).
pub const fn played_icon_id(card: usize, cards: usize) -> u32 {
    select_hit::mixed_overlay(cards, cards) + card as u32 * 2
}

/// The newly-generated badge's element id for card `i` — the sibling slot
/// after [`played_icon_id`] (`UIWorldListItem.cs:187-200`).
pub const fn newly_generated_id(card: usize, cards: usize) -> u32 {
    played_icon_id(card, cards) + 1
}

/// The seed button's element id for card `i` in a list of `cards` rows — the
/// conditional `UIImageButton` (`UIWorldListItem.cs:126-136`) appended between
/// the favourite and rename buttons. Its block follows the played/newly pair
/// (two ids per card), so the shared `select_hit::PARTS` stride stays the
/// character card's.
pub const fn seed_button_id(card: usize, cards: usize) -> u32 {
    played_icon_id(cards, cards) + card as u32
}

/// The world icon's element id for card `i` in a list of `cards` rows
/// (`_worldIcon`, `UIWorldListItem.cs:69-71`): the 60x58 `UICyclingImage` /
/// `UIImageFramed` is its own hit-testable child of the card panel, appended
/// before the buttons (`:71`) and the parent of the mixed-seed overlay
/// (`:82`/`:93`), so the pointer double-click identity distinguishes it from
/// the card body. Its block follows the seed buttons ([`seed_button_id`]), so
/// the card-part / overlay / status / seed id ranges keep their values.
pub const fn world_icon_id(card: usize, cards: usize) -> u32 {
    seed_button_id(cards, cards) + card as u32
}

/// The screen's flat element list in the C# append order. The rows carry the
/// `UIList`'s viewport: `GetElementAt` cannot descend into a row whose ancestors
/// do not contain the point (`UIElement.cs:327-341`) and the draw clips at the
/// same rect (`OverflowHidden`, `:222-237`), so a row scrolled fully past the
/// list's bottom edge is neither painted nor clickable, while a row straddling
/// the edge is half-painted and still hit above it.
fn elements(l: &Layout, favorites: &[bool], mixed: &[bool]) -> Vec<super::framework::Element> {
    elements_with(l, favorites, mixed, &[], &[], &[], &[])
}

/// [`elements`] plus the two status-icon children (`a11-wsel-02-5`/`03-3`):
/// the played-before icon and the newly-generated badge are plain `UIImage`s
/// appended to the card (`UIWorldListItem.cs:171-200`) with only hover
/// handlers. They are hit-testable (`IgnoresMouseInteraction` defaults to
/// false, `UIElement.cs:43`) but are not the panel `PlayGame`'s listener was
/// registered on, so a double click there bubbles to the card WITHOUT
/// matching `PART_BODY`'s `DoubleClickPlay` arm (`:363`
/// `listeningElement == evt.Target`). `played`/`newly` carry the per-card
/// status flags; an empty slice means "no icon" for every row.
/// The half-open card range that overlaps the `UIList` viewport at `scroll`:
/// row `i` spans `[list.y - scroll + i*CARD_PITCH, + CARD_H]` and is painted
/// and hit-testable only when its AABB intersects `l.list` (`UIList.cs:21-33`'s
/// `CheckAABBvAABBCollision` in `DrawChildren`; the same ancestor gate in
/// `GetElementAt` via `framework::has_ignored_ancestor`). Used by the draw
/// cull (C0542) and the visible-only hit table (C0541).
fn visible_card_range(l: &Layout, cards: usize, scroll: f32) -> std::ops::Range<usize> {
    if cards == 0 || l.list[3] <= 0.0 {
        return 0..0;
    }
    let scroll = scroll.max(0.0);
    // First i with `i*CARD_PITCH + CARD_H > scroll` (strict overlap: a card
    // touching the viewport edge is outside, like the C# AABB test).
    let first = if scroll < CARD_H {
        0
    } else {
        (((scroll - CARD_H) / CARD_PITCH).floor() as usize) + 1
    };
    // Exclusive end: first i with `i*CARD_PITCH >= scroll + view_h`.
    let last = (((scroll + l.list[3]) / CARD_PITCH).ceil() as usize).min(cards);
    first.min(last)..last
}

/// One card's hit elements in `UIWorldListItem`'s append order
/// (`UIWorldListItem.cs:69-200`): body, world icon, optional mixed-seed
/// overlay, play/favorite, optional seed button, rename/delete, and the
/// played/newly status icons.
#[allow(clippy::too_many_arguments)]
fn push_card_elements(
    out: &mut Vec<super::framework::Element>,
    l: &Layout,
    rows: [f32; 4],
    i: usize,
    cards: usize,
    mixed_i: bool,
    played_i: bool,
    newly_i: bool,
    has_seed: bool,
    icon: [f32; 2],
) {
    let c = card_layout_for_icon(rows, i, played_i, false, has_seed, icon);
    // The body first: the buttons are the card's appended children
    // (`UIWorldListItem.cs:94-158`), so the reverse walk tests them before
    // the panel they sit on. Each button carries the panel as its `Parent`
    // so a click on one bubbles to the card (`UIElement.cs:444-447`).
    let body = select_hit::card_part(i, select_hit::PART_BODY);
    out.push(super::framework::Element::row(c.card, body, l.list));
    // The 60x58 world icon (`_worldIcon`, `UIWorldListItem.cs:69-71`):
    // appended before the buttons and hit-testable on its own, so the
    // icon and the card panel carry separate ids (`PlayGame`'s
    // `listeningElement == evt.Target` double-click identity).
    let icon_id = world_icon_id(i, cards);
    out.push(super::framework::Element::row_child(
        c.icon,
        icon_id,
        body,
        l.list,
    ));
    // `IconMixedSeed` is a child of the world icon, appended before the
    // buttons (`UIWorldListItem.cs:83-93`). It captures its 22x18 rect and
    // bubbles through the icon to the card without being the panel the
    // double-click handler listens on (row 13 of `reviews/deep_ui_world.md`).
    if mixed_i {
        out.push(super::framework::Element::row_child(
            overlay_rects(c.card, c.icon, false)[1],
            select_hit::mixed_overlay(i, cards),
            icon_id,
            l.list,
        ));
    }
    out.push(super::framework::Element::row_child(
        c.play,
        select_hit::card_part(i, select_hit::PART_PLAY),
        body,
        l.list,
    ));
    out.push(super::framework::Element::row_child(
        c.favorite,
        select_hit::card_part(i, select_hit::PART_FAVORITE),
        body,
        l.list,
    ));
    // The conditional seed button (`UIWorldListItem.cs:126-136`): its own
    // `UIImageButton` child after the favourite (the cloud slot stays
    // skipped), with its id in the block after the status icons' so the
    // shared `PARTS` stride is untouched.
    if let Some(seed_rect) = c.seed {
        out.push(super::framework::Element::row_child(
            seed_rect,
            seed_button_id(i, cards),
            body,
            l.list,
        ));
    }
    out.push(super::framework::Element::row_child(
        c.rename,
        select_hit::card_part(i, select_hit::PART_RENAME),
        body,
        l.list,
    ));
    out.push(super::framework::Element::row_child(
        c.delete,
        select_hit::card_part(i, select_hit::PART_DELETE),
        body,
        l.list,
    ));
    // The status icons are the card's last appended children
    // (`UIWorldListItem.cs:171-200`), so the reverse walk meets them
    // before the body; their ids sit in the block after the mixed-seed
    // overlay's. Element box (not the `ImageScale` draw) for the hit
    // rect: `ContainsPoint` reads `_dimensions` (`UIElement.cs:354-357`).
    if let Some(rect) = c.played_icon {
        out.push(super::framework::Element::row_child(
            unshrink_draw(rect),
            played_icon_id(i, cards),
            body,
            l.list,
        ));
    }
    if newly_i {
        out.push(super::framework::Element::row_child(
            unshrink_draw(overlay_rects_for(c.card, c.icon, played_i)[2]),
            newly_generated_id(i, cards),
            body,
            l.list,
        ));
    }
}

fn elements_with(
    l: &Layout,
    favorites: &[bool],
    mixed: &[bool],
    played: &[bool],
    newly: &[bool],
    seed: &[bool],
    icons: &[[f32; 2]],
) -> Vec<super::framework::Element> {
    let cards = favorites.len();
    let mut out =
        Vec::with_capacity(cards * (select_hit::PARTS as usize + 3) + 3);
    // The rows ride the list's translated inner rect at the LAST DRAWN offset:
    // `UIList.DrawSelf` (`UIList.cs:179-186`) is what applies `_innerList.Top`
    // from the scrollbar value, while `UserInterface.Update`'s `GetElementAt`
    // (`:206`) runs before it, so the input pass tests the previous draw's
    // `ViewPosition` (`Layout::input_list`, `a02-085`); the viewport stays the
    // `UIList`'s own rect (`UIList.cs:59`).
    let rows = l.input_list();
    for i in 0..cards {
        push_card_elements(
            &mut out,
            l,
            rows,
            i,
            cards,
            mixed.get(i).copied().unwrap_or(false),
            played.get(i).copied().unwrap_or(false),
            newly.get(i).copied().unwrap_or(false),
            seed.get(i).copied().unwrap_or(false),
            icons.get(i).copied().unwrap_or([60.0, 58.0]),
        );
    }
    // The header is appended after the container (the list/cards) and before
    // Back/New (`UIWorldSelect.cs:62-67`), so it wins the ~3.6 px overlap over
    // the first card's top; the reverse walk below reproduces that order.
    out.push(super::framework::Element::hit(l.header, select_hit::HEADER));
    out.push(super::framework::Element::hit(l.back, select_hit::BACK));
    out.push(super::framework::Element::hit(l.new, select_hit::NEW));
    out
}

/// [`elements_with`] for the live world list over only the visible card rows
/// (C0541): `hit_element_worlds` is called every frame by the hover pass, and
/// rows outside the `UIList` viewport can never be hit (`GetElementAt`
/// descends only through ancestors whose AABB contains the pointer, so
/// `framework::has_ignored_ancestor` drops them), so building their ~8N
/// elements and N flag/icon Vec entries was pure per-frame waste. The ids
/// keep the full `worlds.len()` stride.
fn elements_for_worlds_range(
    l: &Layout,
    worlds: &[save_list::WorldEntry],
    range: std::ops::Range<usize>,
) -> Vec<super::framework::Element> {
    let cards = worlds.len();
    let mut out = Vec::with_capacity(
        range.end.saturating_sub(range.start) * (select_hit::PARTS as usize + 3) + 3,
    );
    let rows = l.input_list();
    for i in range {
        let entry = &worlds[i];
        let flags = WorldIconFlags::from_entry(entry);
        push_card_elements(
            &mut out,
            l,
            rows,
            i,
            cards,
            mixed_seed_overlay_flags(&flags),
            entry.has_been_played,
            entry.newly_generated,
            entry.has_seed,
            world_icon_size(&flags),
        );
    }
    out.push(super::framework::Element::hit(l.header, select_hit::HEADER));
    out.push(super::framework::Element::hit(l.back, select_hit::BACK));
    out.push(super::framework::Element::hit(l.new, select_hit::NEW));
    out
}

/// The element under the pointer - `UIElement.GetElementAt` (`:324-352`).
pub fn hit_element(
    l: &Layout,
    favorites: &[bool],
    mixed: &[bool],
    mouse: Vec2,
) -> Option<u32> {
    if let Some(handle) = super::char_select::scrollbar_hit(l, favorites.len(), mouse) {
        return Some(handle);
    }
    super::framework::get_element_at(&elements(l, favorites, mixed), mouse)
}

/// [`hit_element`] fed from the live list so the seeded rename/seed slots
/// match the drawn ones (`WorldEntry::has_seed`) and the played/newly status
/// icons are hit-testable like the C# `UIImage` children (`a02-086`; the
/// flow's `front_hit` routes here). The flag-slice form keeps the seed-less,
/// status-less walk for callers that only carry favourites/overlays.
pub fn hit_element_worlds(
    l: &Layout,
    worlds: &[save_list::WorldEntry],
    mouse: Vec2,
) -> Option<u32> {
    let cards = worlds.len();
    if let Some(handle) = super::char_select::scrollbar_hit(l, cards, mouse) {
        return Some(handle);
    }
    // C0541 — only the card rows inside the `UIList` viewport can be hit
    // (`UIList.cs:21-33`'s AABB gate; the rows outside are unreachable in
    // `UIElement.GetElementAt` too); build the element table for those rows
    // only instead of ~8N elements + 6N flag/icon Vec entries every frame.
    let range = visible_card_range(l, cards, l.input_scroll());
    super::framework::get_element_at(&elements_for_worlds_range(l, worlds, range), mouse)
}

/// The rect of the element `id` in the live hit table (`UserInterface.cs:246`).
pub fn element_rect(l: &Layout, favorites: &[bool], mixed: &[bool], id: u32) -> Option<[f32; 4]> {
    elements(l, favorites, mixed)
        .into_iter()
        .find(|e| e.id == id)
        .map(|e| e.rect)
}

/// [`element_rect`] fed from the live list, so the seeded slots and the
/// status icons resolve to their own rects (the `hit_element_worlds` twin).
pub fn element_rect_worlds(
    l: &Layout,
    worlds: &[save_list::WorldEntry],
    id: u32,
) -> Option<[f32; 4]> {
    let (favorites, mixed, played, newly, seed) = world_card_flags(worlds);
    let icons = world_card_icon_sizes(worlds);
    elements_with(l, &favorites, &mixed, &played, &newly, &seed, &icons)
        .into_iter()
        .find(|e| e.id == id)
        .map(|e| e.rect)
}

/// The flat form of [`card_hit`]: just the action, if any.
pub fn hit(l: &Layout, favorites: &[bool], mixed: &[bool], mouse: Vec2) -> Option<CardAction> {
    card_hit(l, favorites, mixed, mouse, false).1
}

// --- Draw ------------------------------------------------------------------------

// The `UITextPanel` styles (`UIWorldSelect.cs:62-66`, `:68-86`), the 3-piece
// `DrawPanel` info panel (`UIWorldListItem.cs:487-492`) and the image button
// are the `ui::cards` shared copies — the `UICharacterListItem` twins.

/// A08-0416: the card geometry `UserInterface.Update`'s hover pass reads — at
/// the LAST DRAWN scroll (`Layout::input_list`), matching the hit table
/// (`elements_with`), while the card paints at the live `inner_list()` offset
/// (`UIList.DrawSelf`, `UIList.cs:179-186`).
fn hover_card_layout(
    l: &Layout,
    index: usize,
    entry: &save_list::WorldEntry,
    non_english: bool,
) -> CardLayout {
    let flags = WorldIconFlags::from_entry(entry);
    card_layout_for_icon(
        l.input_list(),
        index,
        entry.has_been_played,
        non_english,
        entry.has_seed,
        world_icon_size(&flags),
    )
}

/// One card, in the source's z-order (`UIElement.cs:199-230`): the card's own
/// `DrawSelf` first (the `UIPanel` slice, then the name/divider/info-panel
/// extras of `:486-531`), then the appended children — the icon (`:71`), the
/// buttons (`:103/:112/:145/:159`), the labels (`:165-171`), the played icon
/// (`:185`). `world_glitch` is the App-ticked per-card [`GlitchAnimation`]
/// (`WorldIconState::glitch`): a Zenith card draws its current 7x16 cell,
/// every other card cycles `GetIcons()` on the per-activation `anim_time`.
fn draw_card(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    l: &Layout,
    index: usize,
    entry: &save_list::WorldEntry,
    active_difficulty: u8,
    non_english: bool,
    mouse: Vec2,
    anim_time: f32,
    world_glitch: &[Option<GlitchAnimation>],
    // A08-0209 — the card index whose seed button shows `UI.SeedCopied`
    // until `ButtonMouseOut` (`UIWorldListItem.cs:321-324,452-456`).
    seed_copied: Option<usize>,
) {
    // K5-9/K5-10 — the v22 header flags the card's difficulty/icon read.
    let flags = WorldIconFlags::from_entry(entry);
    // `_data.WorldGeneratorVersion != 0L` (`:126`) — the port's `has_seed`
    // (see `WorldEntry::has_seed`: the `.trwld` fixed prefix carries no
    // generator version, so a valid header stands in for the non-zero case).
    // A08-0174: the icon's own size (Zenith cell 62x60, Hallow base 59x58,
    // else 60x58) drives the name/divider/panel edges (`:490-502`).
    let c = card_layout_for_icon(
        l.inner_list(),
        index,
        entry.has_been_played,
        non_english,
        entry.has_seed,
        world_icon_size(&flags),
    );
    // A08-0416: `UserInterface.Update` resolves `MouseOver` BEFORE
    // `UIList.DrawSelf` lifts the rows to the live scroll (`UIList.cs:179-186`),
    // so the hovered card/buttons/status icons are the ones at the LAST DRAWN
    // offset (`Layout::input_list`, the snapshot the hit table reads) while the
    // card itself paints at the live `inner_list()` offset.
    let hover_c = hover_card_layout(l, index, entry, non_english);
    // `MouseOver` only reaches an element that `GetElementAt` returns
    // (`UserInterface.cs:202,211`) after descending through every ancestor
    // (`UIElement.cs:324-352`): the header appended after the container
    // swallows the first card's top strip (`UIWorldSelect.cs:62-67`), and a
    // card below the `UIList` viewport is not reached because the list itself
    // fails `ContainsPoint` (`UIElement.cs:347-349`). Rest/`MouseOut` colours
    // (`UIWorldListItem.cs:467-477`) follow the same gate.
    let hovered =
        in_rect(mouse, hover_c.card) && in_rect(mouse, l.list) && !in_rect(mouse, l.header);
    let joinable = joinable(active_difficulty, entry.difficulty);
    let (bg, border) = card_colors(hovered, joinable);
    // `UIPanel.DrawSelf` (`UIPanel.cs:68-76`): background, then border.
    panel::draw_panel(r, lookups, lookups.ui_panel_bg, c.card, color::tint(bg));
    panel::draw_panel(r, lookups, lookups.ui_panel_border, c.card, color::tint(border));

    // DrawSelf extras (`:486-531`).
    // The name: `GetWorldName(allowCropping: true)` runs the 494 px
    // `DynamicSpriteFont.CreateCroppedText` (`WorldFileData.cs:119-132`) before
    // `Utils.DrawBorderString` at `(num + 6, dimensions.Y - 2)` (K5-15). An
    // invalid world prefixes `"(" + StatusID.Search.GetName(LoadStatus) + ") "`
    // AFTER the crop and draws Gray (`UIWorldListItem.cs:493-500`,
    // `a11-wsel-01-5`); the status is the entry's own `LoadStatus` (`:494`),
    // which the header reader records (1 = LaterVersion, 2 = UnknownError).
    let cropped = create_cropped_text(&entry.name, WORLD_NAME_CROP_WIDTH, |s| {
        hud_text_width(r, lookups, s, 1.0)
    });
    let (name, is_gray) = super::char_select::card_name_text(&cropped, entry.load_status);
    let name_tint = if is_gray { color::tint(GRAY) } else { [1.0; 4] };
    border_string(r, lookups, c.name_pos[0], c.name_pos[1], name_tint, &name);
    // The `Divider` 8x4 stretched to the card's outer right (`:501`).
    if let Some(sheet) = lookups.ui_divider {
        push_whole(r, lookups, &sheet, c.divider, [1.0; 4]);
    }
    // Difficulty panel (`:502-510`), text centred at `+ (num2/2 - w/2, 3)`.
    draw_inner_panel(
        r,
        lookups,
        c.difficulty_panel[0],
        c.difficulty_panel[1],
        c.difficulty_panel[2],
    );
    // K5-9: the `ForTheWorthy` bump (`AWorldListItem.cs:63-66`), live now that
    // the v22 header carries the seed bitmask.
    let (diff_text, diff_color) = difficulty_text_with_ftw(entry.difficulty, flags.ftw);
    let diff_w = hud_text_width(r, lookups, &diff_text, 1.0);
    // `UIWorldListItem.cs:502-510`: `num2 = 100f`, `num3 = num2 - 6f`, scale
    // `num4 = num3 / x` when the text overflows, centred with the scaled width
    // (`num2 * 0.5 - x * num4 * 0.5`) and drawn at `num4` (`a11-wsel-01-2`).
    let diff_max_w = c.difficulty_panel[2] - 6.0;
    let diff_scale = if diff_w > diff_max_w {
        diff_max_w / diff_w
    } else {
        1.0
    };
    draw_border_string_faded(
        r,
        lookups,
        BorderFont::Ui,
        c.difficulty_panel[0] + c.difficulty_panel[2] * 0.5 - diff_w * diff_scale * 0.5,
        c.difficulty_panel[1] + 3.0,
        diff_scale,
        &BORDER_STRING_SHADOW,
        color::tint(diff_color),
        &diff_text,
    );
    // Size panel (`:511-521`): `"{0} World"` with the `WorldSizeName`, White,
    // centred the same way.
    draw_inner_panel(r, lookups, c.size_panel[0], c.size_panel[1], c.size_panel[2]);
    let size_text =
        crate::lang::text_args("UI.WorldSizeFormat", &[size_name(entry.size_id)]);
    let size_w = hud_text_width(r, lookups, &size_text, 1.0);
    border_string(
        r,
        lookups,
        c.size_panel[0] + c.size_panel[2] * 0.5 - size_w * 0.5,
        c.size_panel[1] + 3.0,
        [1.0; 4],
        &size_text,
    );
    // Created panel (`:522-530`): `"Created: {CreationTime, …}"`, White — the
    // v23 header's stored CreationTime, or the fs fallback for a pre-v23 file
    // (K5-8); the date is the host's local calendar day (`a11-wsel-01-6`); a
    // disk-less entry draws an empty panel.
    draw_inner_panel(
        r,
        lookups,
        c.created_panel[0],
        c.created_panel[1],
        c.created_panel[2],
    );
    let created = crate::lang::text_args(
        "UI.WorldCreatedFormat",
        &[created_text(entry, non_english)],
    );
    let created_w = hud_text_width(r, lookups, &created, 1.0);
    border_string(
        r,
        lookups,
        c.created_panel[0] + c.created_panel[2] * 0.5 - created_w * 0.5,
        c.created_panel[1] + 3.0,
        [1.0; 4],
        &created,
    );

    // Children, in append order (`:71/:103/:112/:145/:159/:165/:171/:175`).
    // The 60x58 world icon (`AWorldListItem.cs:171-185`): a Zenith world
    // draws the animated 7x16 `IconEverythingAnimated` cell of its
    // `UpdateGlitchAnimation` state (`:173-179`), every other world cycles
    // `GetIcons()` on the `UICyclingImage` clock. K5-10/K9-14.
    if flags.zenith {
        if let Some(sheet) = lookups.world_icons.get(EVERYTHING_ANIMATED_SHEET) {
            let glitch = world_glitch
                .get(index)
                .copied()
                .flatten()
                .unwrap_or_default();
            let src = glitch.frame_src(sheet);
            let (aw, ah) = (lookups.atlas_size.0 as f32, lookups.atlas_size.1 as f32);
            let x0 = sheet.x as f32 + src[0];
            let y0 = sheet.y as f32 + src[1];
            let uv = [x0 / aw, y0 / ah, (x0 + src[2]) / aw, (y0 + src[3]) / ah];
            r.push_ui_sprite([c.icon[0], c.icon[1]], [src[2], src[3]], uv, [1.0; 4]);
        } else if let Some(sheet) = lookups.ui_world_icon {
            // A stripped content pack without the animated sheet keeps the
            // plain icon.
            push_whole(r, lookups, &sheet, c.icon, [1.0; 4]);
        }
    } else {
        let icon_name = world_icon_sheet_name(&flags, anim_time);
        if let Some(sheet) = lookups.world_icons.get(&icon_name) {
            push_whole(r, lookups, sheet, c.icon, [1.0; 4]);
        } else if let Some(sheet) = lookups.ui_world_icon {
            // A missing variant (a stripped content pack) keeps the old plain icon.
            push_whole(r, lookups, &sheet, c.icon, [1.0; 4]);
        }
    }
    // The status overlays, children of the icon (`UIWorldListItem.cs:72-94`):
    // `IconCompletion` when the Moon Lord is down, `IconMixedSeed` when
    // `GetIcons().Count >= 2 && !ZenithWorld`.
    let overlays = overlay_rects_for(c.card, c.icon, entry.has_been_played);
    if entry.defeated_moon_lord {
        if let Some(sheet) = lookups.ui_icon_completion {
            push_whole(r, lookups, &sheet, overlays[0], [1.0; 4]);
        }
    }
    if icon_name_list(&flags).len() >= 2 && !flags.zenith {
        if let Some(sheet) = lookups.ui_icon_mixed_seed {
            push_whole(r, lookups, &sheet, overlays[1], [1.0; 4]);
        }
    }
    // The buttons (`:95-159`), each `VAlign 1` except delete's `HAlign 1` —
    // sheets resolve through [`button_sheet`], never a raw ordinal.
    let play_hover = hovered && in_rect(mouse, hover_c.play);
    let fav_hover = hovered && in_rect(mouse, hover_c.favorite);
    let seed_hover = hover_c.seed.is_some_and(|r| hovered && in_rect(mouse, r));
    let rename_hover = hovered && in_rect(mouse, hover_c.rename);
    let delete_hover = hovered && in_rect(mouse, hover_c.delete);
    draw_card_button(
        r,
        lookups,
        lookups.card_buttons[button_sheet(BUTTON_PLAY, entry.is_favorite)],
        c.play,
        play_hover,
        0.4,
    );
    // The favourite sheet flips with the flag, idle 0.8 when favourited
    // (`:104`, `:110`'s `SetVisibility(1f, IsFavorite ? 0.8f : 0.4f)`).
    draw_card_button(
        r,
        lookups,
        lookups.card_buttons[button_sheet(BUTTON_FAVORITE, entry.is_favorite)],
        c.favorite,
        fav_hover,
        if entry.is_favorite { 0.8 } else { 0.4 },
    );
    // `:126-137` — the seed button (sheet 5, `UI/ButtonSeed`). The hit table
    // carries its own element block ([`seed_button_id`]) and the hover label
    // formats `UI.CopySeed` from the entry's header fields; the click is wired
    // in `app/flow.rs` (`CardAction::Seed`: clipboard + `UI.SeedCopied`).
    if let Some(seed_rect) = c.seed {
        draw_card_button(
            r,
            lookups,
            lookups.card_buttons[5],
            seed_rect,
            seed_hover,
            0.4,
        );
    }
    // Rename is ctor ordinal 2 but sheet 3 — the favourite's second sheet
    // shifts everything after it ([`button_sheet`], the Task 3b review fix 1).
    draw_card_button(
        r,
        lookups,
        lookups.card_buttons[button_sheet(BUTTON_RENAME, entry.is_favorite)],
        c.rename,
        rename_hover,
        0.4,
    );
    // The delete button draws (and labels) even while favourited — only its
    // click is dead (`:151-156`, Review Focus 4).
    draw_card_button(
        r,
        lookups,
        lookups.card_buttons[button_sheet(BUTTON_DELETE, entry.is_favorite)],
        c.delete,
        delete_hover,
        0.4,
    );

    // The hover labels (`:254-303`): the left label for play/favorite/seed/
    // rename, the right-aligned one for delete. `UIText.DrawSelf`
    // (`UIText.cs:136-166`) shifts the text up `2*scale` from the element
    // rect. The played/newly icon labels draw on the right-hand one below.
    let hovered_button = if play_hover {
        Some(BUTTON_PLAY)
    } else if fav_hover {
        Some(BUTTON_FAVORITE)
    } else if rename_hover {
        Some(BUTTON_RENAME)
    } else if delete_hover {
        Some(BUTTON_DELETE)
    } else {
        None
    };
    if let Some(button) = hovered_button {
        let text = button_label(button, entry.is_favorite);
        if button == BUTTON_DELETE {
            // `Left -30, HAlign 1` (`:166-170`): the right edge anchors, the
            // text grows leftward.
            let w = hud_text_width(r, lookups, &text, 1.0);
            border_string(
                r,
                lookups,
                c.delete_label[0] - w,
                c.delete_label[1] - 2.0,
                [1.0; 4],
                &text,
            );
        } else {
            border_string(r, lookups, c.label[0], c.label[1] - 2.0, [1.0; 4], &text);
        }
    } else if seed_hover {
        // `SeedMouseOver` (`UIWorldListItem.cs:289-292`): `_buttonLabel` takes
        // `UI.CopySeed` formatted with `GetFullSeedText(allowCropping: true)`
        // on the left label (`:161-165`). After `SeedButtonClick`
        // (`:452-456`) the same label latches `UI.SeedCopied` until the
        // button's `ButtonMouseOut` (`:321-324`, A08-0209).
        let text = if seed_copied == Some(index) {
            crate::lang::text(seed_copied_key())
        } else {
            seed_hover_label(entry, |s| hud_text_width(r, lookups, s, 1.0))
        };
        border_string(r, lookups, c.label[0], c.label[1] - 2.0, [1.0; 4], &text);
    }

    // The played-status icon, the card's last child (`:171-186`); it carries
    // hover handlers in the source but no click. K5-10: the newly-generated
    // badge shares the same right-hand label (`NewlyGeneratedMouseOver`/
    // `HasPlayedMouseOver`, `:308-318`). The C# hovers the UIImage *element*
    // box (`ContainsPoint` over `_dimensions`, `UIElement.cs:354-357`);
    // `ImageScale 0.75` only shrinks the sprite draw, so the test uses the
    // un-shrunk element rect.
    if let Some(rect) = c.played_icon {
        if let Some(sheet) = lookups.ui_icon_played_before {
            push_whole(r, lookups, &sheet, rect, [1.0; 4]);
        }
    }
    // The status icons' hover labels (`HasPlayedMouseOver`/
    // `NewlyGeneratedMouseOver`, `:311-319`) fire only when `GetElementAt`
    // reaches the `UIImage` (`UserInterface.cs:202,211`): the same ancestor
    // viewport / header gate as the card's other hover surfaces (`hovered`,
    // `UIElement.cs:324-352`).
    let status_label = if hovered
        && entry.newly_generated
        && in_rect(
            mouse,
            unshrink_draw(overlay_rects_for(hover_c.card, hover_c.icon, entry.has_been_played)[2]),
        )
    {
        Some(status_icon_label_key(true))
    } else if hovered
        && hover_c
            .played_icon
            .is_some_and(|r| in_rect(mouse, unshrink_draw(r)))
    {
        Some(status_icon_label_key(false))
    } else {
        None
    };
    if let Some(key) = status_label {
        let text = crate::lang::text(key);
        let w = hud_text_width(r, lookups, &text, 1.0);
        border_string(r, lookups, c.delete_label[0] - w, c.delete_label[1] - 2.0, [1.0; 4], &text);
    }
    // `IconNewlyGenerated` (`UIWorldListItem.cs:187-199`): the sibling just
    // left of the played icon (`:186`'s `num2 -= 24`), 24x28 at 0.75 (K5-10).
    if entry.newly_generated {
        if let Some(sheet) = lookups.ui_icon_newly_generated {
            push_whole(r, lookups, &sheet, overlays[2], [1.0; 4]);
        }
    }
}

/// `WorldFileData.CreationTime`'s `DateTime.ToBinary` ticks -> whole Unix
/// seconds. `0` is the header's "absent" sentinel (a pre-v23 file); the card
/// then falls back to [`creation_time`], exactly the C# loader's
/// `File.GetCreationTime` arm (`WorldFile.cs:301-310`).
/// A08-0417: signed — `DateTime.FromBinary` keeps any pre-1970 `CreationTime`
/// (`WorldFile.cs:305`) and `UIWorldListItem.cs:525` prints it as-is, so the
/// pre-epoch seconds are floor-divided (`div_euclid`), not truncated to 0.
fn header_created_secs(binary: i64) -> Option<i64> {
    if binary == 0 {
        return None;
    }
    let ticks = tr_core::clock::from_binary_ticks(binary);
    let secs = ticks
        .checked_sub(tr_core::clock::TICKS_AT_UNIX_EPOCH)?
        .div_euclid(10_000_000);
    Some(secs)
}

/// `UIWorldListItem.cs:528`: the created panel's text. The v23 header's
/// `CreationTime` wins (the authoritative stored value, `WorldFile.cs:1250`);
/// a pre-v23 or invalid entry falls back to the filesystem stamp (the C#
/// loader's own pre-141 arm, `:305-310`). `non_english` selects
/// `ToShortDateString()` over `"d MMMM yyyy"` (`:528`).
///
/// `pub(crate)`: the workshop import list's `Created` plate is the same
/// recipe (`UIWorkshopImportWorldListItem.cs:200`, a11-wpub-01-5).
pub(crate) fn created_text(entry: &save_list::WorldEntry, non_english: bool) -> String {
    // `WorldFile.cs:305`'s `DateTime.FromBinary` keeps the stored Kind
    // (`WorldFileData.CreationTime`): its Local arm (bit 63, stored as UTC
    // ticks) adds the host's local offset back inside `clock::from_binary_ticks`,
    // so the header stamp is already the local wall-clock ticks
    // `UIWorldListItem.cs:525` formats; a Utc (bit 62) or Unspecified stamp
    // prints its stored ticks as-is. Only the filesystem fallback
    // (`File.GetCreationTime`, a UTC instant) still needs the local shift.
    let secs = header_created_secs(entry.creation_time)
        .or_else(|| creation_time(entry.path.as_deref()).map(local_unix_secs));
    match secs {
        Some(secs) if non_english => {
            format_created_for(secs, crate::lang::active_culture())
        }
        Some(secs) => format_created(secs),
        None => String::new(),
    }
}

/// The whole screen in the source's z-order: the container panel's `UIPanel`
/// slice (`:46-50`), the cards (the list's children), the attached scrollbar,
/// then the root's header / Back / New. `header_w` is the measured
/// `Select World` width (Death font, unscaled) — the same input [`layout`]
/// took, so the header text centres on the rect the layout produced.
/// `active_difficulty` is `Main.ActivePlayerFileData.Player.difficulty`
/// (`UIWorldSelect.cs:179`): it greys every card the active player cannot
/// join. `anim_time` is the per-activation `UICyclingImage` clock
/// (`WorldIconState::cycle_time()`), `world_glitch` the per-card Zenith
/// glitch state (`WorldIconState::glitch`) ticked by the App each UI update.
pub fn draw(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    screen: Vec2,
    header_w: f32,
    worlds: &[save_list::WorldEntry],
    active_difficulty: u8,
    scroll: f32,
    // `App.front_scroll_drawn` BEFORE this draw's snapshot: the offset the
    // previous draw used, which `UserInterface.Update`'s hover pass read
    // (`UserInterface.cs:206-215`; A08-0416, the `char_select` A08-0300 twin).
    drawn_scroll: f32,
    mouse: Vec2,
    anim_time: f32,
    // `UIScrollbar._isDragging` (`App.front_scroll_drag.is_some()`,
    // `UIScrollbar.cs:122`): the handle is full white while dragging too.
    scroll_drag: bool,
    world_glitch: &[Option<GlitchAnimation>],
    // A08-0209 — `App.world_seed_copied`: the card whose seed button latched
    // `UI.SeedCopied` into `_buttonLabel` (`SeedButtonClick`, `UIWorldListItem
    // .cs:452-456`) until `ButtonMouseOut` (`:321-324`); `None` shows the
    // regular `SeedMouseOver` label.
    seed_copied: Option<usize>,
) {
    let l = resolved_layout(screen, header_w, worlds.len())
        .with_scroll(scroll, worlds.len())
        .with_drawn_scroll(drawn_scroll, worlds.len());
    // `!GameCulture.FromCultureName(GameCulture.CultureName.English).IsActive`
    // (`UIWorldListItem.cs:513`/`:525`): the +40 px size panel and the
    // `ToShortDateString()` created date.
    let non_english =
        crate::lang::active_culture() != tr_core::localization::GameCulture::English;
    // `_containerPanel`: bg `(33, 43, 79) * 0.8` (`:49`), border the `UIPanel`
    // default black (`UIPanel.cs:18`).
    panel::draw_panel(r, lookups, lookups.ui_panel_bg, l.panel, color::tint(CONTAINER_PANEL_BG));
    panel::draw_panel(r, lookups, lookups.ui_panel_border, l.panel, color::tint(uistate::TEXT_PANEL_BORDER));

    // The cards, in list order, inside the `UIList`'s `OverflowHidden` scissor
    // (`UIElement.cs:222-237`, `UIList.cs:59`): a row straddling the list's
    // bottom edge is painted only down to that edge, exactly as the C# device
    // scissor clips it.
    r.push_clip(l.list);
    // C0542 — `UIList.DrawChildren` (`UIList.cs:21-33`) culls every child
    // whose AABB misses the list viewport; only the visible card rows are
    // built/painted, never the whole (up to 1000-world) list.
    for i in visible_card_range(&l, worlds.len(), l.scroll) {
        let entry = &worlds[i];
        draw_card(
            r,
            lookups,
            &l,
            i,
            entry,
            active_difficulty,
            non_english,
            mouse,
            anim_time,
            world_glitch,
            seed_copied,
        );
    }
    r.pop_clip();
    // The scrollbar draws only while attached (a `Recalculate`-appended panel
    // child, `:100-104`), the view over the content height
    // `UIList.UpdateScrollbar` fed it (`UIList.cs:130-136`).
    let content_h = list_content_height(worlds.len());
    if scrollbar_attaches(l.list[3], content_h) {
        // `UIWorldSelect.cs:57`'s `new UIScrollbar()` is the default Blue
        // `ColorTheme` (`Images/UI/Scrollbar`, `UIScrollbar.cs:56-66`), not
        // Scrollbar2. The handle tint is `Color.White * ((_isDragging ||
        // _isHoveringOverHandle) ? 1f : 0.85f)` (`:122`); the hover half rides
        // the attached handle's own hit test and the drag half rides the
        // App's `front_scroll_drag` latch passed in as `scroll_drag`.
        let handle_hover = super::char_select::scrollbar_hit(&l, worlds.len(), mouse).is_some();
        let handle_alpha = if scroll_drag || handle_hover { 1.0 } else { 0.85 };
        panel::draw_scrollbar_themed(
            r,
            lookups,
            l.scrollbar,
            l.list[3],
            content_h,
            l.scroll,
            false,
            lookups.ui_scrollbar_blue,
            handle_alpha,
        );
    }

    // The header never hovers — no `OnMouseOver` is subscribed (`:62-66`).
    uistate::draw_text_panel(
        r,
        lookups,
        l.header,
        &header_style(),
        &select_world(),
        header_w,
        false,
    );
    // Back/New: `FadedMouseOver`/`FadedMouseOut` (`:74-75`, `:82-83`) — the
    // hover pair `uistate::draw_text_panel` swaps, the idle pair the style
    // carries.
    uistate::draw_text_panel(
        r,
        lookups,
        l.back,
        &fat_button_style(),
        &super::char_select::back(),
        large_text_width(r, lookups, &super::char_select::back()),
        in_rect(mouse, l.back),
    );
    uistate::draw_text_panel(
        r,
        lookups,
        l.new,
        &fat_button_style(),
        &super::char_select::new_button(),
        large_text_width(r, lookups, &super::char_select::new_button()),
        in_rect(mouse, l.new),
    );
}

// --- W4-d83 (research/18b row 62): the conditional cloud/seed button slots,
// their hover labels, the status icons' hover labels and the seed-copy text.
// The seed slot is live: `WorldEntry::has_seed` (a valid header stands in for
// `WorldGeneratorVersion != 0`, `save_list.rs`) feeds `card_layout_for`, the
// button draws and hit-tests in its own element block, `SeedMouseOver` formats
// `UI.CopySeed` over `WorldEntry::seed_text` (340 px hover crop) and
// `SeedButtonClick` copies the uncropped text (`app/flow.rs`). The cloud slot
// stays absent (`SocialAPI.Cloud == null`, module doc).

/// The ctor's conditional button slots (`UIWorldListItem.cs:113-136`): the
/// cloud button exists only when `SocialAPI.Cloud != null`, the seed button
/// only when `WorldGeneratorVersion != 0`. Each present slot takes the
/// running `num` and advances it 24; rename follows at the walked `num`,
/// and the label sits 24 + 4 past rename (`:146`, `:160`). Returns
/// `(cloud_left, seed_left, rename_left, label_left)` relative to the inner
/// left — the base walk is play 4, favorite 28 (`:94-112`).
pub fn conditional_button_lefts(has_cloud: bool, has_seed: bool) -> (Option<f32>, Option<f32>, f32, f32) {
    // `:94-112`: play at 4, favorite at 28; the conditional slots start at 52.
    let mut num = 4.0 + 24.0 + 24.0;
    let cloud = has_cloud.then(|| {
        let left = num;
        num += 24.0; // `:123`
        left
    });
    let seed = has_seed.then(|| {
        let left = num;
        num += 24.0; // `:135`
        left
    });
    let rename = num; // `:139`
    num += 24.0; // `:145`
    (cloud, seed, rename, num + 4.0) // `:159-162`
}

/// The cloud/seed hover labels (`UIWorldListItem.cs:271-291`): the cloud
/// label flips on `IsCloudSave`, the seed label formats `UI.CopySeed` with
/// the cropped full seed text. Returns the `UI.*` key (the seed one carries
/// its argument separately — the caller formats).
#[allow(dead_code)] // parked with the slots
pub fn cloud_label_key(is_cloud_save: bool) -> &'static str {
    if is_cloud_save {
        "UI.MoveOffCloud" // `:275`
    } else {
        "UI.MoveToCloud" // `:279`
    }
}

/// The status icons' hover labels (`UIWorldListItem.cs:310-318`) — they
/// draw on the **right-hand** delete label (`DeleteMouseOut` clears it,
/// `:183`, `:198`), not the left one.
#[allow(dead_code)] // parked: the icons' hit-test has no action yet
pub fn status_icon_label_key(newly_generated: bool) -> &'static str {
    if newly_generated {
        "UI.WorldNewlyGenerated" // `:312`
    } else {
        "UI.WorldHasBeenPlayed" // `:317`
    }
}

/// `SeedButtonClick` (`UIWorldListItem.cs:452-456`): the clipboard takes
/// `GetFullSeedText()` (**uncropped**) and the label shows `UI.SeedCopied`.
/// The full seed text is [`full_seed_text`].
#[allow(dead_code)] // no unit test calls the key outside element_tests; live via app/flow.rs
pub fn seed_copied_key() -> &'static str {
    "UI.SeedCopied" // `:455`
}

/// `WorldFileData.GetFullSeedText` (`WorldFileData.cs:134-167`): the
/// `"{size}.{gameMode+1}.{evil}.{seedsSum}.{seedText}"` share string. The
/// size id is the exact-dimension match (1 small / 2 medium / 3 large, 0
/// for a custom size, `:136-148`); evil is 1 corruption / 2 crimson / 0
/// neither (`:150-157`); `seeds_sum` is
/// [`serialized_seeds_sum`]. `seed_text` arrives pre-cropped when the
/// caller passes the `allowCropping` form (`:159-164`, the 340 px
/// `CreateCroppedText` — the caller's font seam).
#[allow(dead_code)] // unit-pinned; live via full_seed_text_from_entry
pub fn full_seed_text(
    world_size: (i32, i32),
    game_mode: u8,
    has_corruption: bool,
    has_crimson: bool,
    seeds_sum: i32,
    seed_text: &str,
) -> String {
    // A10-11: one canonical `GetFullSeedText` lives in `tr_core::seeds`; this
    // wrapper feeds the pre-split sum back through the bitmask (A08-0413:
    // pure bits, no zenith cascade — `GetSerializedSeedsSum` sums the saved
    // booleans as-is, `WorldFileData.cs:169-209`).
    tr_core::seeds::full_seed_text(
        world_size,
        game_mode as i32,
        has_corruption,
        has_crimson,
        tr_core::seeds::SeedFlags::from(seeds_sum as u16),
        seed_text,
    )
}

/// `GetFullSeedText` (`WorldFileData.cs:134-167`) over the listing entry's
/// header fields: the exact `WorldSizeX/Y` pair (`entry.width`/`entry.height`,
/// matched exactly as `:137-148` does), `GameMode`, evil
/// (`HasCorruption`/`HasCrimson` — the port's `crimson` flag), the serialized
/// seed sum and the seed-text tail. `seed_text` is the caller's tail:
/// `WorldEntry::seed_text` already carries the header's seed text (the decimal
/// seed fallback, `save_list.rs`); the hover path passes it cropped to 340 px
/// ([`seed_hover_label`]), the clipboard path passes it uncropped.
pub fn full_seed_text_from_entry(entry: &save_list::WorldEntry, seed_text: &str) -> String {
    full_seed_text(
        (entry.width, entry.height),
        entry.difficulty,
        !entry.crimson,
        entry.crimson,
        serialized_seeds_sum(tr_core::seeds::SeedFlags::from(entry.seeds)),
        seed_text,
    )
}

/// `CreateCroppedText` width of the hover seed label
/// (`WorldFileData.cs:160-164`: `int num4 = 340`).
pub const SEED_TEXT_CROP_WIDTH: f32 = 340.0;

/// `SeedMouseOver` (`UIWorldListItem.cs:289-292`): `UI.CopySeed` formatted
/// with `GetFullSeedText(allowCropping: true)`. The 340 px crop
/// (`WorldFileData.cs:160-164`) applies to the entry's `seed_text` tail only
/// on this hover path; the clipboard path uses the uncropped tail.
pub fn seed_hover_label(
    entry: &save_list::WorldEntry,
    measure: impl Fn(&str) -> f32,
) -> String {
    let tail = create_cropped_text(&entry.seed_text, SEED_TEXT_CROP_WIDTH, measure);
    crate::lang::text_args("UI.CopySeed", &[full_seed_text_from_entry(entry, &tail)])
}

/// `WorldFileData.GetSerializedSeedsSum` (`WorldFileData.cs:169-209`): the
/// secret-seed bit sum — drunk 1, bees 2, worthy 4, anniversary 8, starve
/// 16, remix 32, traps 64, zenith 128, skyblock 256. The port's
/// `SeedFlags` bits are the same values (`tr_core::seeds`), so the sum is
/// the masked bits.
#[allow(dead_code)] // unit-pinned; live via full_seed_text_from_entry
pub fn serialized_seeds_sum(flags: tr_core::seeds::SeedFlags) -> i32 {
    // A10-11: the canonical sum lives beside the full-seed-text builder.
    tr_core::seeds::serialized_seeds_sum(flags)
}

#[cfg(test)]
mod element_tests {
    use super::*;

    /// The conditional slot walk (`UIWorldListItem.cs:114-163`): neither
    /// slot → rename 52 / label 80 (the landed layout); both → cloud 52,
    /// seed 76, rename 100, label 128; each alone shifts by 24.
    #[test]
    fn the_cloud_and_seed_slots_walk_the_ctor_num() {
        assert_eq!(conditional_button_lefts(false, false), (None, None, 52.0, 80.0));
        assert_eq!(
            conditional_button_lefts(true, true),
            (Some(52.0), Some(76.0), 100.0, 128.0)
        );
        assert_eq!(conditional_button_lefts(true, false), (Some(52.0), None, 76.0, 104.0));
        assert_eq!(conditional_button_lefts(false, true), (None, Some(52.0), 76.0, 104.0));
        assert_eq!(cloud_label_key(true), "UI.MoveOffCloud");
        assert_eq!(cloud_label_key(false), "UI.MoveToCloud");
        assert_eq!(status_icon_label_key(true), "UI.WorldNewlyGenerated");
        assert_eq!(status_icon_label_key(false), "UI.WorldHasBeenPlayed");
        assert_eq!(seed_copied_key(), "UI.SeedCopied");
    }

    /// The share string (`WorldFileData.cs:134-209`): the exact-dimension
    /// size ids (custom → 0), gameMode+1, crimson-over-corruption, the bit
    /// sum, and the raw seed text tail.
    #[test]
    fn the_full_seed_text_formats_the_five_parts() {
        use tr_core::seeds::SeedFlags as F;
        assert_eq!(serialized_seeds_sum(F::none()), 0);
        assert_eq!(
            serialized_seeds_sum(F::from(F::DRUNK | F::REMIX | F::ZENITH)),
            1 + 32 + 128
        );
        assert_eq!(
            full_seed_text((4200, 1200), 0, true, false, 0, "abc"),
            "1.1.1.0.abc"
        );
        assert_eq!(
            full_seed_text((8400, 2400), 2, true, true, 33, "x|y"),
            "3.3.2.33.x|y",
            "crimson overwrites corruption (`:150-157`)"
        );
        assert_eq!(
            full_seed_text((5000, 1500), 3, false, false, 256, ""),
            "0.4.0.256.",
            "a custom size reads 0"
        );
    }

    /// A08-0413 — the listing reads the saved classic-seed bits as-is (the C#
    /// nine `ReadBoolean` header fields, `WorldFile.cs:249-289`) instead of
    /// running `SeedFlags::from_sum`'s zenith cascade: a non-closed mask keeps
    /// its exact bits for icons, the ForTheWorthy bump and GetFullSeedText.
    #[test]
    fn a08_0413_listing_reads_saved_seed_bits_without_cascade() {
        let entry = |seeds: u16| save_list::WorldEntry {
            seeds,
            valid: true,
            ..save_list::WorldEntry::default()
        };
        // Zenith bit alone: no dependency icons/FTW bump synthesised.
        let z = WorldIconFlags::from_entry(&entry(tr_core::seeds::SeedFlags::ZENITH));
        assert!(z.zenith);
        assert!(!z.drunk && !z.ftw && !z.remix && !z.bees && !z.anniversary && !z.dont_starve && !z.no_traps);
        assert_eq!(
            full_seed_text_from_entry(&entry(tr_core::seeds::SeedFlags::ZENITH), "x"),
            "0.1.1.128.x"
        );
        // All seven dependencies without zenith: not a Zenith world.
        let deps = tr_core::seeds::SeedFlags::EVERYTHING_DEPS;
        let d = WorldIconFlags::from_entry(&entry(deps));
        assert!(!d.zenith);
        assert!(d.drunk && d.ftw);
        assert_eq!(
            full_seed_text_from_entry(&entry(deps), "x"),
            format!("0.1.1.{deps}.x")
        );
        // The canonical share string of a raw sum stays the raw sum.
        assert_eq!(full_seed_text((4200, 1200), 0, true, false, 128, "x"), "1.1.1.128.x");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // Test-only pins: the attach branch's two knobs (the draw routes through
    // `resolved_layout`, which folds them in).
    use super::super::char_select::{attach_scrollbar, detached_list_width};
    use super::select_hit;

    // Expected values hand-derived from the C# (`UIWorldSelect.cs:38-186`,
    // `UIWorldListItem.cs:60-531`, `AWorldListItem.cs:43-200`,
    // `UIImage.cs` DrawSelf, `UIText.cs:175-189`) — never from this code.
    const SCREEN: Vec2 = Vec2::new(1600.0, 900.0);
    const LIST: [f32; 4] = [487.0, 232.0, 626.0, 546.0];

    fn center(r: [f32; 4]) -> Vec2 {
        Vec2::new(r[0] + r[2] * 0.5, r[1] + r[3] * 0.5)
    }

    fn world(name: &str, difficulty: u8, favorite: bool, played: bool) -> save_list::WorldEntry {
        save_list::WorldEntry {
            name: name.into(),
            difficulty,
            size_id: 0,
            is_favorite: favorite,
            valid: true,
            has_been_played: played,
            ..save_list::WorldEntry::default()
        }
    }

    #[test]
    fn layout_matches_the_twin_ctor_table_at_1600x900() {
        // The `UIWorldSelect.OnInitialize` setters are the `UICharacterSelect`
        // ones verbatim (`:40-87`), so the rect table is Task 3's:
        let l = layout(SCREEN, 100.0, 626.0);
        // Root: Width 0.8*1600 = 1280 -> MaxWidth 650, HAlign .5 -> x 475;
        // Height -220 + 900 = 680, Top 220 (`:41-45`).
        assert_eq!(l.root, [475.0, 220.0, 650.0, 680.0]);
        // Panel: Height -110 + 680 = 570 (`:47-48`).
        assert_eq!(l.panel, [475.0, 220.0, 650.0, 570.0]);
        // List: the panel inner (padding 12), 626 wide detached (`:53-54`).
        assert_eq!(l.list, [487.0, 232.0, 626.0, 546.0]);
        // Scrollbar attach rect: HAlign 1 of the panel inner, 20 wide (`:57-60`).
        assert_eq!(l.scrollbar, [1093.0, 232.0, 20.0, 546.0]);
        // Header: MinWidth-sized — 100*0.8 + 30 = 110, centred on 800; height
        // 32*0.8 + 30 = 55.6 (`:62-65`, `UITextPanel.cs:132-134`).
        assert_eq!(l.header, [745.0, 180.0, 110.0, 55.6]);
        // Back/New: Width 0.5*650 - 10 = 315, H 50, bottom of root - 45
        // (`:68-78` / `:79-86`).
        assert_eq!(l.back, [475.0, 805.0, 315.0, 50.0]);
        assert_eq!(l.new, [810.0, 805.0, 315.0, 50.0]);
        // The detached width is screen-derived: 650 - 24.
        assert_eq!(detached_list_width(SCREEN), 626.0);
        // The header width is the caller's measurement of "Select World"
        // (`:62`): a wider measurement moves the MinWidth size and the centre.
        let l = layout(SCREEN, 200.0, 626.0);
        assert_eq!(
            l.header,
            [475.0 + (650.0 - 190.0) * 0.5, 180.0, 190.0, 55.6]
        );
    }

    #[test]
    fn scrollbar_branch_attaches_at_six_worlds() {
        // The `Recalculate` branch (`:90-108`) is the `UICharacterSelect` twin
        // (Review Focus 3): ported and unit-tested on a synthetic tall list.
        let l = layout(SCREEN, 100.0, detached_list_width(SCREEN));
        assert_eq!(l.list[2], 626.0);
        assert_eq!(list_content_height(0), 0.0);
        assert_eq!(list_content_height(1), 96.0);
        assert_eq!(list_content_height(5), 505.0);
        assert_eq!(list_content_height(6), 606.0);
        // 5 cards: 505 < 546 — never attaches below 6 worlds.
        assert!(!scrollbar_attaches(546.0, list_content_height(5)));
        // 6 cards: 606 > 546 — attached.
        assert!(scrollbar_attaches(546.0, list_content_height(6)));
        // The plan's synthetic 700-tall list.
        assert!(scrollbar_attaches(546.0, 700.0));
        // Attached: `Width.Set(-25f, 1f)` -> 601 (`:104`), and the scrollbar
        // rect stands ready at the panel's right edge.
        let attached = attach_scrollbar(l, true);
        assert_eq!(attached.list, [487.0, 232.0, 601.0, 546.0]);
        assert_eq!(attached.scrollbar, [1093.0, 232.0, 20.0, 546.0]);
        // Detached: `Width.Set(0f, 1f)` -> 626 (`:98`).
        assert_eq!(attach_scrollbar(l, false).list[2], 626.0);
        assert_eq!(resolved_layout(SCREEN, 100.0, 5).list[2], 626.0);
        assert_eq!(resolved_layout(SCREEN, 100.0, 6).list[2], 601.0);
    }

    #[test]
    fn dw_2_3_a_double_click_on_a_card_body_yields_double_click_play() {
        // `UIWorldListItem.cs:70`/`:100`: `OnLeftDoubleClick += PlayGame`. The
        // single-click press of the same body stays a bare selection.
        let l = resolved_layout(Vec2::new(1600.0, 900.0), 100.0, 7);
        let favorites = [false; 7];
        let c0 = card_layout(l.list, 0, false);
        assert_eq!(card_hit(&l, &favorites, &[], center(c0.card), false), (Some(0), None));
        assert_eq!(
            card_hit(&l, &favorites, &[], center(c0.card), true),
            (Some(0), Some(CardAction::DoubleClickPlay(0)))
        );
    }

    #[test]
    fn dw_2_3_the_fat_buttons_do_not_double_click_into_play() {
        // The double-click arm is a card-body handler; a second press on `New`
        // or `Back` stays that button's own action.
        let l = resolved_layout(Vec2::new(1600.0, 900.0), 100.0, 7);
        let favorites = [false; 7];
        assert_eq!(
            card_hit(&l, &favorites, &[], center(l.new), true),
            (None, Some(CardAction::New))
        );
        assert_eq!(
            card_hit(&l, &favorites, &[], center(l.back), true),
            (None, Some(CardAction::Back))
        );
    }

    #[test]
    fn card_layout_matches_the_source_rows() {
        // `card_layout([487, 232, 626, 96], 0, true)` — the plan's oracle as
        // the index-0 call, played icon on.
        let c = card_layout([487.0, 232.0, 626.0, 96.0], 0, true);
        // The card + its 6 px inner (`:227-229`).
        assert_eq!(c.card, [487.0, 232.0, 626.0, 96.0]);
        assert_eq!(uistate::inner(c.card, CARD_PADDING), [493.0, 238.0, 614.0, 84.0]);
        // The 60x58 icon at Left 4 (`AWorldListItem.cs:183` + the texture size).
        assert_eq!(c.icon, [497.0, 238.0, 60.0, 58.0]);
        // The buttons: VAlign 1 -> bottom of the inner 322 - 22; pitch 24 with
        // the cloud (`:114-125`) and seed (`:126-137`) slots skipped so rename
        // takes 52 (`:95-145`); delete HAlign 1 (`:147-159`).
        assert_eq!(c.play, [497.0, 300.0, 22.0, 22.0]);
        assert_eq!(c.favorite, [521.0, 300.0, 22.0, 22.0]);
        assert_eq!(c.rename, [545.0, 300.0, 22.0, 22.0]);
        assert_eq!(c.delete, [1085.0, 300.0, 22.0, 22.0]);
        // The labels: Left 80 (4+24+24+24+4, `:95-160`), Top -3 + VAlign 1 with
        // the 16-tall empty `UIText` (`:161-165`, `UIText.cs:186-189`); the
        // delete label's right edge anchors 30 px in (`:166-171`).
        assert_eq!(c.label, [573.0, 303.0, 0.0, 16.0]);
        assert_eq!(c.delete_label, [1077.0, 303.0, 0.0, 16.0]);
        // The played icon: element `HAlign 1, Left 0, Top -6` at the texture
        // size 25x28 -> (1082, 232, 25, 28); `ImageScale 0.75` (`:177-180`)
        // shrinks the draw around the element centre (`UIImage.DrawSelf`'s
        // `+ size*(1-0.75)/2`, scale 0.75) -> the stored sprite rect.
        assert_eq!(c.played_icon, Some([1085.125, 235.5, 18.75, 21.0]));
        // DrawSelf extras (`:486-531`).
        assert_eq!(c.name_pos, [563.0, 236.0]); // icon right 557 + 6 / 238 - 2
        // The divider stretches to the CARD's outer right (`:501`'s
        // `base.GetDimensions()` — the card is `base`, 487 + 626 = 1113):
        // 1113 - 557 = 556, the Task 3 reading (`base` is the card, not the
        // container panel).
        assert_eq!(c.divider, [557.0, 259.0, 556.0, 4.0]);
        assert_eq!(c.difficulty_panel, [563.0, 267.0, 100.0, 27.0]); // `num2 = 100`
        assert_eq!(c.size_panel, [668.0, 267.0, 150.0, 27.0]); // + 105 (`:511`)
        assert_eq!(c.created_panel, [823.0, 267.0, 284.0, 27.0]); // inner right 1107 - 823
        // Without the played flag the icon is absent (`:173-187`).
        let c = card_layout([487.0, 232.0, 626.0, 96.0], 0, false);
        assert_eq!(c.played_icon, None);
        // ...and every other rect is unchanged by the flag.
        assert_eq!(c.icon, [497.0, 238.0, 60.0, 58.0]);
        assert_eq!(c.created_panel, [823.0, 267.0, 284.0, 27.0]);
    }

    #[test]
    fn card_layout_row_3_shifts_every_rect() {
        let a = card_layout(LIST, 0, true);
        let b = card_layout(LIST, 3, true);
        let dy = 3.0 * CARD_PITCH; // 3*101 = 303
        assert_eq!(b.card, [a.card[0], a.card[1] + dy, a.card[2], a.card[3]]);
        assert_eq!(b.icon, [a.icon[0], a.icon[1] + dy, 60.0, 58.0]);
        assert_eq!(b.play, [a.play[0], a.play[1] + dy, 22.0, 22.0]);
        assert_eq!(b.favorite, [a.favorite[0], a.favorite[1] + dy, 22.0, 22.0]);
        assert_eq!(b.rename, [a.rename[0], a.rename[1] + dy, 22.0, 22.0]);
        assert_eq!(b.delete, [a.delete[0], a.delete[1] + dy, 22.0, 22.0]);
        assert_eq!(b.label, [a.label[0], a.label[1] + dy, 0.0, 16.0]);
        assert_eq!(b.delete_label, [a.delete_label[0], a.delete_label[1] + dy, 0.0, 16.0]);
        assert_eq!(
            b.played_icon,
            Some([
                a.played_icon.unwrap()[0],
                a.played_icon.unwrap()[1] + dy,
                18.75,
                21.0
            ])
        );
        assert_eq!(b.name_pos, [a.name_pos[0], a.name_pos[1] + dy]);
        assert_eq!(b.divider, [a.divider[0], a.divider[1] + dy, a.divider[2], 4.0]);
        assert_eq!(
            b.difficulty_panel,
            [a.difficulty_panel[0], a.difficulty_panel[1] + dy, 100.0, 27.0]
        );
        assert_eq!(b.size_panel, [a.size_panel[0], a.size_panel[1] + dy, 150.0, 27.0]);
        assert_eq!(
            b.created_panel,
            [a.created_panel[0], a.created_panel[1] + dy, a.created_panel[2], 27.0]
        );
        // Absolute anchor: row 3's card top is 232 + 303.
        assert_eq!(b.card, [487.0, 535.0, 626.0, 96.0]);
    }

    #[test]
    fn card_layout_follows_the_attached_list_width() {
        // Review Focus 3: the scrollbar changes the LIST width, and the card
        // widths (so the HAlign-1 delete, the played icon and the divider)
        // follow it.
        let l = resolved_layout(SCREEN, 100.0, 6); // attached
        assert_eq!(l.list[2], 601.0);
        let c = card_layout(l.list, 0, true);
        assert_eq!(c.card, [487.0, 232.0, 601.0, 96.0]);
        assert_eq!(c.delete, [487.0 + 601.0 - 6.0 - 22.0, 300.0, 22.0, 22.0]);
        assert_eq!(c.divider[2], 487.0 + 601.0 - 557.0);
        // The played icon's element rides the inner right too:
        // 493 + 589 - 25 = 1057, +3.125 -> the sprite x.
        assert_eq!(c.played_icon, Some([1060.125, 235.5, 18.75, 21.0]));
    }

    #[test]
    fn card_layout_seed_slot_takes_the_renames_left() {
        // `:126-145` — `WorldGeneratorVersion != 0` adds the seed button's
        // `num += 24f` ahead of rename, and the label sits 4 past the delete
        // (`:161`): rename 76 / label 104 inside a 6 px-padded card, i.e.
        // 493 + 76 = 569 and 493 + 104 = 597, both `VAlign 1` (y 300/303).
        // The seeded walk is already `card_layout_for`'s `has_seed`; only the
        // `save_list::WorldEntry.generator_version` data field is missing
        // (`a11-wsel-03-4`).
        let c = card_layout_for([487.0, 232.0, 626.0, 96.0], 0, false, false, true);
        assert_eq!(c.rename, [569.0, 300.0, 22.0, 22.0]);
        assert_eq!(c.label, [597.0, 303.0, 0.0, 16.0]);
        // The unseeded arm keeps the landed 545 / 573.
        let plain = card_layout([487.0, 232.0, 626.0, 96.0], 0, false);
        assert_eq!(plain.rename, [545.0, 300.0, 22.0, 22.0]);
        assert_eq!(plain.label, [573.0, 303.0, 0.0, 16.0]);
    }

    /// A08-0174 — the world icon's own texture size drives the card geometry
    /// (`UIWorldListItem.cs:490-502`): `IconEverythingAnimated` 434x960 -> a
    /// 62x60 cell, `IconHallowCrimson`/`IconHallowCorruption` 59x58, every
    /// other `Icon*.xnb` 60x58; the same size feeds the hit table.
    #[test]
    fn a08_0174_world_icon_size_follows_the_active_sheet() {
        use tr_core::seeds::SeedFlags as F;
        let entry = |seeds: u16, hard_mode: bool, crimson: bool| save_list::WorldEntry {
            seeds,
            hard_mode,
            crimson,
            valid: true,
            ..save_list::WorldEntry::default()
        };
        let zenith = entry(F::ZENITH, true, false);
        assert_eq!(world_icon_size(&WorldIconFlags::from_entry(&zenith)), [62.0, 60.0]);
        assert_eq!(
            world_icon_size(&WorldIconFlags::from_entry(&entry(0, true, false))),
            [59.0, 58.0],
            "IconHallowCorruption 59x58"
        );
        assert_eq!(
            world_icon_size(&WorldIconFlags::from_entry(&entry(0, true, true))),
            [59.0, 58.0],
            "IconHallowCrimson 59x58"
        );
        assert_eq!(
            world_icon_size(&WorldIconFlags::from_entry(&entry(0, false, false))),
            [60.0, 58.0]
        );
        assert_eq!(
            world_icon_size(&WorldIconFlags::from_entry(&entry(F::FOR_THE_WORTHY, true, false))),
            [60.0, 58.0],
            "the Hallow<seed> sheets are 60x58"
        );

        // Zenith: icon right 559 -> name/divider/panels shift +2 vs 60x58.
        let z = card_layout_for_icon([487.0, 232.0, 626.0, 96.0], 0, false, false, false, [62.0, 60.0]);
        assert_eq!(z.icon, [497.0, 238.0, 62.0, 60.0]);
        assert_eq!(z.name_pos, [565.0, 236.0]);
        assert_eq!(z.divider, [559.0, 259.0, 554.0, 4.0]);
        assert_eq!(z.difficulty_panel, [565.0, 267.0, 100.0, 27.0]);
        assert_eq!(z.size_panel, [670.0, 267.0, 150.0, 27.0]);
        assert_eq!(z.created_panel, [825.0, 267.0, 282.0, 27.0]);
        // The mixed-seed overlay is a child of the icon (VAlign 1): 238+60-18.
        assert_eq!(overlay_rects_for(z.card, z.icon, false)[1], [497.0, 280.0, 22.0, 18.0]);

        // Hallow base: icon right 556 -> 1 px left of the 60x58 layout.
        let h = card_layout_for_icon([487.0, 232.0, 626.0, 96.0], 0, false, false, false, [59.0, 58.0]);
        assert_eq!(h.icon, [497.0, 238.0, 59.0, 58.0]);
        assert_eq!(h.name_pos, [562.0, 236.0]);
        assert_eq!(h.divider, [556.0, 259.0, 557.0, 4.0]);
        assert_eq!(h.created_panel, [822.0, 267.0, 285.0, 27.0]);

        // The entry-fed hit table uses the same size (Zenith icon id + rect).
        let l = resolved_layout(SCREEN, 100.0, 1);
        let icon_id = world_icon_id(0, 1);
        let rect = element_rect_worlds(&l, &[zenith.clone()], icon_id).expect("world icon rect");
        assert_eq!(rect[2..], [62.0, 60.0]);
        let edge = Vec2::new(rect[0] + rect[2] - 0.5, rect[1] + rect[3] * 0.5);
        assert_eq!(hit_element_worlds(&l, &[zenith], edge), Some(icon_id));
    }

    /// `UIWorldListItem.cs:126-137` (the seed `UIImageButton` child),
    /// `:452-456` (`SeedButtonClick`) and `:289-292` (`SeedMouseOver`): the
    /// seed slot is its own hit element (not the card body), the hover label
    /// formats `UI.CopySeed` with the `GetFullSeedText` five-part string
    /// (`a02-006`).
    #[test]
    fn the_seed_slot_is_a_hit_surface_and_hover_label() {
        use tr_core::seeds::SeedFlags as F;
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut e = world("W", 0, false, false);
        e.has_seed = true;
        e.width = 4200;
        e.height = 1200;
        e.seed_text = "0".to_string();
        let l = resolved_layout(SCREEN, 100.0, 1);
        let c = card_layout_for(l.input_list(), 0, false, false, true);
        let seed = c.seed.expect("has_seed adds the slot (`:126-137`)");
        assert_eq!(seed, [545.0, 300.0, 22.0, 22.0]);
        // The click resolves to the seed button's own id, not the card body
        // (`:131` subscribes `SeedButtonClick`, `:452-456`).
        assert_eq!(
            card_hit_worlds(&l, &[e.clone()], center(seed), false),
            (Some(0), Some(CardAction::Seed(0)))
        );
        assert_eq!(seed_button_id(0, 1), 11);
        assert_eq!(
            hit_element_worlds(&l, &[e.clone()], center(seed)),
            Some(seed_button_id(0, 1))
        );
        assert_eq!(
            element_rect_worlds(&l, &[e.clone()], seed_button_id(0, 1)),
            Some(seed)
        );
        // Without `HasValidSeed` the slot is absent and the same point is the
        // rename button (`:138-145`, `num` never advanced by 24).
        let plain = world("W", 0, false, false);
        assert_eq!(
            card_hit_worlds(&l, &[plain], center(seed), false),
            (Some(0), Some(CardAction::Rename(0)))
        );
        let measure = |s: &str| s.encode_utf16().count() as f32;
        // `SeedMouseOver` (`:289-292`): UI.CopySeed with GetFullSeedText(
        // allowCropping: true) — exact 4200x1200 small / gameMode 0 + 1 /
        // evil 1 / seeds 0 / the header's seed text tail.
        assert_eq!(seed_hover_label(&e, measure), "Copy Seed: 1.1.1.0.0");
        // Large crimson Master world with drunk|remix|zenith: A08-0413 — the
        // listing reads the saved seed bits as-is (no zenith cascade,
        // `WorldFileData.cs:169-209`), so the sum is 1+32+128 = 161.
        // Size 3, gameMode 2 + 1 = 3, crimson overwrites corruption = 2.
        let mut big = world("B", 2, false, false);
        big.size_id = 2;
        big.width = 8400;
        big.height = 2400;
        big.crimson = true;
        big.seeds = F::DRUNK | F::REMIX | F::ZENITH;
        assert_eq!(full_seed_text_from_entry(&big, ""), "3.3.2.161.");
        assert_eq!(seed_hover_label(&big, measure), "Copy Seed: 3.3.2.161.");
        // Width bucket 0 (4200) with a non-standard height: the exact pair
        // `WorldFileData.cs:137-148` matches, so the size code is 0, not 1.
        let mut odd = world("D", 0, false, false);
        odd.width = 4200;
        odd.height = 1300;
        assert_eq!(full_seed_text_from_entry(&odd, "abc"), "0.1.1.0.abc");
        // An unknown/custom size reads 0 (`WorldFileData.cs:136`).
        let mut custom = world("C", 0, false, false);
        custom.size_id = 3;
        custom.width = 5000;
        custom.height = 1500;
        assert_eq!(full_seed_text_from_entry(&custom, "abc"), "0.1.1.0.abc");
        // The 340 px crop (`WorldFileData.cs:160-164`) applies to the hover
        // label's tail only; the clipboard string keeps the full tail.
        let mut wide = world("E", 0, false, false);
        wide.width = 4200;
        wide.height = 1200;
        wide.seed_text = "a".repeat(400);
        assert_eq!(
            seed_hover_label(&wide, measure),
            format!("Copy Seed: 1.1.1.0.{}…", "a".repeat(339))
        );
        assert_eq!(
            full_seed_text_from_entry(&wide, &wide.seed_text),
            format!("1.1.1.0.{}", "a".repeat(400))
        );
    }

    #[test]
    fn overlay_rects_pin_the_icon_overlays() {
        // `UIWorldListItem.cs:72-94` + `:188-202`, children/siblings of the
        // icon element (497, 238, 60, 58) inside the test's card
        // (487, 232, 626, 96). `draw_card` paints the completion, mixed-seed,
        // played and newly-generated overlays from these rects and the
        // hit-test carries the mixed/status elements — this pins the
        // geometry for the record.
        let o = overlay_rects([487.0, 232.0, 626.0, 96.0], [497.0, 238.0, 60.0, 58.0], true);
        // IconCompletion: `HAlign/VAlign 0.5, Top -10, Left -3` (`:76-79`) —
        // the element box clamps to the 60x58 parent (`MaxWidth`/`MaxHeight =
        // Fill`, `UIElement.cs:33-34`), so x = 497 - 3 + 0.5*(60-60) = 494 and
        // y = 238 - 10 + 0.5*(58-58) = 228; `UIImage.DrawSelf` still draws the
        // 64x70 texture from there.
        assert_eq!(o[0], [494.0, 228.0, 64.0, 70.0]);
        // IconMixedSeed: `HAlign 0, VAlign 1, Top/Left 0` (`:88-91`) —
        // (497, 238 + 58 - 18), no clamp (22x18 fits).
        assert_eq!(o[1], [497.0, 278.0, 22.0, 18.0]);
        // IconNewlyGenerated (`:188-202`): `HAlign 1, Left = num2 - 2` with
        // the played icon's `num2 -= 24` ahead (`:186` — both icons, the
        // plan's correction), `Top -6`, `ImageScale 0.75`. It is appended to
        // the CARD, so `HAlign 1` resolves against the card's inner right
        // (493 + 614 = 1107): element x = 1107 - 24 - 24 - 2 = 1057, y = 232;
        // the 24x28 texture draws 18x21 from the shrunk-around-centre origin
        // (24*0.125 / 28*0.125 in) -> 1060 / 235.5.
        assert_eq!(o[2], [1060.0, 235.5, 18.0, 21.0]);
        // Without the played icon (`_hasBeenPlayedByActivePlayer == false`) the
        // `num2 -= 24` never runs, so the badge sits 24 px further right
        // (1060 -> 1084: `1107 - 24 - 2 + 3`).
        let o = overlay_rects([487.0, 232.0, 626.0, 96.0], [497.0, 238.0, 60.0, 58.0], false);
        assert_eq!(o[2], [1084.0, 235.5, 18.0, 21.0]);
    }

    #[test]
    fn difficulty_texts_follow_the_getdifficulty_map() {
        // `AWorldListItem.cs:43-85` + the `UI.*` strings ("Normal" is
        // `"Classic"`, `Main.cs:984, 986, 988, 990` for the colours).
        assert_eq!(
            difficulty_text_with_ftw(0, false),
            (crate::lang::text("UI.Normal"), [255, 255, 255, 255])
        );
        assert_eq!(
            difficulty_text_with_ftw(1, false),
            (crate::lang::text("UI.Expert"), uistate::MC_COLOR)
        );
        assert_eq!(
            difficulty_text_with_ftw(2, false),
            (crate::lang::text("UI.Master"), uistate::HC_COLOR)
        );
        assert_eq!(
            difficulty_text_with_ftw(3, false),
            (crate::lang::text("UI.Creative"), uistate::CREATIVE_MODE_COLOR)
        );
        // GameMode 3 returns before the switch (`:47-52`).
        // The `default` arm catches every other GameMode (`:69-71`).
        assert_eq!(difficulty_text_with_ftw(9, false).0, crate::lang::text("UI.Normal"));
    }

    #[test]
    fn the_ftw_bump_walks_the_full_getdifficulty_chain() {
        // `AWorldListItem.cs:53-84`: num 1/2/3 by GameMode, then `num++`.
        assert_eq!(
            difficulty_text_with_ftw(0, true),
            (crate::lang::text("UI.Expert"), uistate::MC_COLOR)
        ); // 1+1 = 2
        assert_eq!(
            difficulty_text_with_ftw(1, true),
            (crate::lang::text("UI.Master"), uistate::HC_COLOR)
        ); // 2+1 = 3
        assert_eq!(
            difficulty_text_with_ftw(2, true),
            (
                crate::lang::text("UI.Legendary"),
                uistate::LEGENDARY_MODE_COLOR
            )
        ); // 3+1 = 4 (`:80-83`)
        // GameMode 3 returns BEFORE the bump (`:47-52`) — FTW creative stays
        // creative.
        assert_eq!(
            difficulty_text_with_ftw(3, true),
            (crate::lang::text("UI.Creative"), uistate::CREATIVE_MODE_COLOR)
        );
        // A non-FTW Master world stays Master (`num == 3`, no bump).
        assert_eq!(difficulty_text_with_ftw(2, false).0, crate::lang::text("UI.Master"));
    }

    /// K5-10 — the v22 `WorldEntry` header bits build the same icon flags the
    /// C# reads from `WorldFileData`.
    #[test]
    fn k5_10_the_entry_seed_bits_drive_the_icon_flags() {
        use tr_core::seeds::SeedFlags as F;
        let mut e = save_list::WorldEntry::default();
        assert!(
            WorldIconFlags::from_entry(&e).corruption,
            "the default (crimson=false) is the corruption evil"
        );
        e.crimson = true; // HasCorruption = false
        e.hard_mode = true;
        let mut f = F::none();
        f.insert(F::DRUNK);
        f.insert(F::FOR_THE_WORTHY);
        e.seeds = f.sum();
        let flags = WorldIconFlags::from_entry(&e);
        assert!(flags.drunk && flags.ftw && flags.hardmode && !flags.corruption);
        // `GetIcon` order: Drunk outranks FTW; `GetIcons` lists both.
        assert_eq!(first_icon_name(&flags), "Images/UI/IconHallowCorruptionCrimson");
        assert_eq!(
            icon_name_list(&flags),
            vec![
                "Images/UI/IconHallowCorruptionCrimson".to_string(),
                "Images/UI/IconHallowCrimsonFTW".to_string(),
            ]
        );
    }

    #[test]
    fn seed_icon_names_follow_the_variant_concatenation() {
        // `GetSeedIcon` (`AWorldListItem.cs:187-200`).
        let mut f = WorldIconFlags::default();
        assert_eq!(seed_icon_name(&f, "", true, true), "Images/UI/IconCrimson");
        f.hardmode = true;
        assert_eq!(
            seed_icon_name(&f, "", true, true),
            "Images/UI/IconHallowCrimson"
        );
        f.corruption = true;
        assert_eq!(
            seed_icon_name(&f, "FTW", true, true),
            "Images/UI/IconHallowCorruptionFTW"
        );
        // The variant switches (`:190`/`:194`).
        assert_eq!(
            seed_icon_name(&f, "Everything", true, false),
            "Images/UI/IconHallowEverything"
        );
        assert_eq!(
            seed_icon_name(&f, "Skyblock", false, false),
            "Images/UI/IconSkyblock"
        );
    }

    #[test]
    fn the_first_icon_walks_the_flags_in_csharp_order() {
        // `GetIcon` (`:87-126`): first match wins; Zenith outranks Drunk.
        let f = WorldIconFlags {
            zenith: true,
            drunk: true,
            ..Default::default()
        };
        assert_eq!(first_icon_name(&f), "Images/UI/IconEverything");
        // `GetIcons` (`:128-169`): no Zenith arm; Drunk leads the list, the
        // plain icon never joins a non-empty list.
        assert_eq!(
            icon_name_list(&f),
            vec!["Images/UI/IconCorruptionCrimson".to_string()]
        );
        // The multi-flag order (`:131-162`): FTW before Bees before Skyblock.
        let f = WorldIconFlags {
            skyblock: true,
            bees: true,
            ftw: true,
            hardmode: true,
            ..Default::default()
        };
        assert_eq!(
            icon_name_list(&f),
            vec![
                "Images/UI/IconHallowCrimsonFTW".to_string(),
                "Images/UI/IconHallowCrimsonNotTheBees".to_string(),
                "Images/UI/IconSkyblock".to_string(),
            ]
        );
        // Default WorldFileData flags (`HasCorruption = true`,
        // `WorldFileData.cs:64`): the single plain-seed fallback (`:163-168`,
        // `:125`) is IconCorruption.
        let plain = WorldIconFlags::from_entry(&save_list::WorldEntry::default());
        assert_eq!(
            icon_name_list(&plain),
            vec!["Images/UI/IconCorruption".to_string()]
        );
        assert_eq!(first_icon_name(&plain), "Images/UI/IconCorruption");
        // Explicit crimson evil (`HasCorruption = false`) -> IconCrimson.
        let crimson = WorldIconFlags {
            corruption: false,
            ..Default::default()
        };
        assert_eq!(
            icon_name_list(&crimson),
            vec!["Images/UI/IconCrimson".to_string()]
        );
        assert_eq!(first_icon_name(&crimson), "Images/UI/IconCrimson");
    }

    #[test]
    fn the_glitch_walk_uses_the_frame_zero_threshold_split() {
        // `UpdateGlitchAnimation` (`AWorldListItem.cs:21-41`). Frame 0 asks
        // `Next(15, 121)` (15..120): the counter holds below the roll and
        // advances at counter == roll (`>=`, `:31`).
        let mut g = GlitchAnimation::default();
        let mut asked = Vec::new();
        let pick = g.update(|lo, hi| {
            asked.push((lo, hi));
            120 // the max of the frame-0 range: no advance at tick 1
        });
        assert_eq!(asked, vec![(15, 121)]);
        assert_eq!(pick, (0, 0));
        assert_eq!(g.frame_counter, 1);
        // Ticks 2..119 stay on frame 0 with no advance.
        for _ in 2..120 {
            let pick = g.update(|lo, hi| {
                assert_eq!((lo, hi), (15, 121));
                120
            });
            assert_eq!(pick, (0, 0));
        }
        assert_eq!(g.frame_counter, 119);
        // Counter == roll (120) advances: frame 0 -> 1, the 4/8/12 gate does
        // not fire, no extra rolls.
        let mut asked = Vec::new();
        let pick = g.update(|lo, hi| {
            asked.push((lo, hi));
            120
        });
        assert_eq!(asked, vec![(15, 121)]);
        assert_eq!(pick, (0, 1));
        assert_eq!(g.frame_counter, 0);
        // Non-zero frames ask `Next(3, 4)`, which only ever returns 3
        // (upper bound exclusive): hold at counters 1 and 2, advance at 3.
        for _ in 0..2 {
            let mut asked = Vec::new();
            let pick = g.update(|lo, hi| {
                asked.push((lo, hi));
                3
            });
            assert_eq!(asked, vec![(3, 4)]);
            assert_eq!(pick, (0, 1));
        }
        assert_eq!(g.frame_counter, 2);
        let mut asked = Vec::new();
        let pick = g.update(|lo, hi| {
            asked.push((lo, hi));
            3
        });
        assert_eq!(asked, vec![(3, 4)]);
        assert_eq!(pick, (0, 2));
        assert_eq!(g.frame_counter, 0);
    }

    #[test]
    fn the_glitch_variation_rerolls_only_on_the_gated_frames() {
        // `:35-38`: frames 4/8/12 roll Next(3); a 0 re-picks via Next(7).
        // `Next(3, 4)` always returns 3, so the advance lands on tick 3.
        let mut g = GlitchAnimation {
            frame: 3,
            ..Default::default()
        };
        for _ in 0..2 {
            let mut rolls = Vec::new();
            let pick = g.update(|lo, hi| {
                rolls.push((lo, hi));
                3
            });
            assert_eq!(rolls, vec![(3, 4)]);
            assert_eq!(pick, (0, 3));
        }
        assert_eq!(g.frame_counter, 2);
        let mut rolls = Vec::new();
        let pick = g.update(|lo, hi| {
            rolls.push((lo, hi));
            match (lo, hi) {
                (3, 4) => 3, // advance at the threshold
                (0, 3) => 0, // the gate fires
                (0, 7) => 5, // the new variation
                _ => unreachable!(),
            }
        });
        assert_eq!(rolls, vec![(3, 4), (0, 3), (0, 7)]);
        assert_eq!(pick, (5, 4));
        // Frame 4 -> 5: not a gated frame, only the threshold roll on tick 3.
        for _ in 0..2 {
            let mut rolls = Vec::new();
            let pick = g.update(|lo, hi| {
                rolls.push((lo, hi));
                3
            });
            assert_eq!(rolls, vec![(3, 4)]);
            assert_eq!(pick, (5, 4));
        }
        let mut rolls = Vec::new();
        let pick = g.update(|lo, hi| {
            rolls.push((lo, hi));
            3
        });
        assert_eq!(rolls, vec![(3, 4)]);
        assert_eq!(pick, (5, 5));
        // The wrap (`:34`): frame 15 -> 0 on tick 3.
        let mut g = GlitchAnimation {
            frame: 15,
            ..Default::default()
        };
        for _ in 0..2 {
            assert_eq!(g.update(|lo, hi| {
                assert_eq!((lo, hi), (3, 4));
                3
            }), (0, 15));
        }
        assert_eq!(g.update(|lo, hi| {
            assert_eq!((lo, hi), (3, 4));
            3
        }), (0, 0));
        // A non-zero Next(3) keeps the variation (`:35`'s && short-circuit:
        // Next(7) is NOT rolled).
        let mut g = GlitchAnimation {
            frame: 7,
            variation: 2,
            ..Default::default()
        };
        for _ in 0..2 {
            assert_eq!(g.update(|lo, hi| {
                assert_eq!((lo, hi), (3, 4));
                3
            }), (2, 7));
        }
        let mut rolls = Vec::new();
        let pick = g.update(|lo, hi| {
            rolls.push((lo, hi));
            match (lo, hi) {
                (3, 4) => 3, // threshold 3 advances
                (0, 3) => 1, // the Next(3) roll of 1 keeps the variation
                _ => unreachable!(),
            }
        });
        assert_eq!(rolls, vec![(3, 4), (0, 3)]);
        assert_eq!(pick, (2, 8));
    }

    /// `SetFrame(7, 16, variation, frame, 0, 0)` (`AWorldListItem.cs:40`):
    /// `Texture2D.Frame`/`Utils.Frame(7, 16, ...)` picks the integer cell
    /// `width/7 x height/16` at `(cw*variation, ch*frame)` — the
    /// `IconEverythingAnimated` glitch sheet's frame (`a02-105`).
    #[test]
    fn the_glitch_frame_picks_the_7x16_cell() {
        let sheet = tr_render::SheetRect {
            x: 10,
            y: 20,
            width: 420,
            height: 928,
            plain_frame: (0, 0),
        };
        assert_eq!(glitch_frame_src(&sheet, 0, 0), [0.0, 0.0, 60.0, 58.0]);
        assert_eq!(glitch_frame_src(&sheet, 2, 9), [120.0, 522.0, 60.0, 58.0]);
        // `UpdateGlitchAnimation` returns this `(variation, frame)` pick.
        let g = GlitchAnimation {
            frame: 9,
            variation: 2,
            ..Default::default()
        };
        assert_eq!(g.frame_src(&sheet), [120.0, 522.0, 60.0, 58.0]);
    }

    #[test]
    fn joinable_is_the_equality_of_the_two_journey_flags() {
        // `UIWorldSelect.cs:179`: `(active == 3) == (world == 3)`.
        assert!(joinable(0, 0));
        assert!(joinable(3, 3));
        assert!(!joinable(0, 3));
        assert!(!joinable(3, 0));
        // The surprising consequence of the equality: only the Journey
        // mismatch rejects (`UIWorldListItem.cs:379-405`), so a Classic
        // player "can join" an Expert/Master world by this predicate.
        assert!(joinable(0, 1));
        assert!(joinable(0, 2));
        assert!(joinable(1, 3) == false);
    }

    #[test]
    fn rejection_key_ports_try_moving_to_rejection_menu_if_needed() {
        use super::{game_mode_is_valid, rejection_key};
        // `GameModeID.IsValid` (`GameModeID.cs:15-22`): 0..=3 valid, 4+ not.
        for m in 0u8..4 {
            assert!(game_mode_is_valid(m), "mode {m} is valid");
        }
        assert!(!game_mode_is_valid(4));
        assert!(!game_mode_is_valid(255));
        // `:381-387`: an invalid mode rejects before any Journey test.
        assert_eq!(
            rejection_key(false, 4),
            Some("UI.WorldCannotBeLoadedBecauseItHasAnInvalidGameMode")
        );
        assert_eq!(
            rejection_key(true, 255),
            Some("UI.WorldCannotBeLoadedBecauseItHasAnInvalidGameMode")
        );
        // `:390-396`: a Journey player cannot enter a non-Journey world.
        assert_eq!(
            rejection_key(true, 0),
            Some("UI.PlayerIsCreativeAndWorldIsNotCreative")
        );
        assert_eq!(
            rejection_key(true, 2),
            Some("UI.PlayerIsCreativeAndWorldIsNotCreative")
        );
        // `:397-403`: a non-Journey player cannot enter a Journey world.
        assert_eq!(
            rejection_key(false, 3),
            Some("UI.PlayerIsNotCreativeAndWorldIsCreative")
        );
        // The agreeing pairs pass (`:404`): both Journey or both non-Journey.
        assert_eq!(rejection_key(true, 3), None);
        assert_eq!(rejection_key(false, 0), None);
        // The surprising consequence (mirrors `joinable`): a Classic player
        // enters Expert/Master, because only the Journey flag is compared.
        assert_eq!(rejection_key(false, 1), None);
        assert_eq!(rejection_key(false, 2), None);
    }

    #[test]
    fn card_colors_match_the_xna_lerps() {
        // Rest, joinable (`:246-247`): the `(63,82,151)*0.7` /
        // `(89,116,213)*0.7` pair, XNA byte truncation.
        assert_eq!(card_colors(false, true), ([44, 57, 105, 178], [62, 81, 149, 178]));
        assert_eq!(card_colors(false, true).0, color::mul([63, 82, 151, 255], 0.7));
        assert_eq!(card_colors(false, true).1, color::mul([89, 116, 213, 255], 0.7));
        // Rest, NOT joinable (`:248-251`): `Lerp((63,82,151), (80,80,80), 0.5)`
        // on the *unmultiplied* colour -> (71, 81, 115), then `*0.7`.
        let lerp_half = |a: f32, b: f32| (a + (b - a) * 0.5f32) as u8;
        let lerped = [
            lerp_half(63.0, 80.0),
            lerp_half(82.0, 80.0),
            lerp_half(151.0, 80.0),
            255u8,
        ];
        assert_eq!(lerped, [71, 81, 115, 255]);
        assert_eq!(card_colors(false, false).0, color::mul(lerped, 0.7));
        assert_eq!(card_colors(false, false).0, [49, 56, 80, 178]);
        assert_eq!(card_colors(false, false).1, color::mul([127, 127, 127, 255], 0.7));
        assert_eq!(card_colors(false, false).1, [88, 88, 88, 178]);
        // Hover, joinable (`:235-236`).
        assert_eq!(card_colors(true, true), ([73, 94, 171, 255], [89, 116, 213, 255]));
        // Hover, NOT joinable (`:237-240`): border `(150,150,150)`, background
        // `Lerp((73,94,171), (120,120,120), 0.5)` = (96.5, 107, 145.5) ->
        // (96, 107, 145) truncated.
        assert_eq!(card_colors(true, false).1, [150, 150, 150, 255]);
        let hovered_grey = [
            lerp_half(73.0, 120.0),
            lerp_half(94.0, 120.0),
            lerp_half(171.0, 120.0),
            255u8,
        ];
        assert_eq!(hovered_grey, [96, 107, 145, 255]);
        assert_eq!(card_colors(true, false).0, hovered_grey);
    }

    #[test]
    fn sort_worlds_is_the_save_list_implementation() {
        // T2 owns the `UpdateWorldsList` ordering (`UIWorldSelect.cs:153-166`);
        // the re-export keeps one copy instead of duplicating the chain.
        let mut worlds = vec![
            world("a", 0, false, false),
            world("b", 3, false, false),
            world("c", 3, true, false),
            world("d", 0, false, true),
        ];
        // A Journey active player joins Journey worlds first (`:156-160`).
        sort_worlds(&mut worlds, true);
        let names: Vec<&str> = worlds.iter().map(|w| w.name.as_str()).collect();
        assert_eq!(names, vec!["c", "b", "d", "a"]);
        // A Classic active player joins non-Journey worlds first.
        sort_worlds(&mut worlds, false);
        let names: Vec<&str> = worlds.iter().map(|w| w.name.as_str()).collect();
        assert_eq!(names, vec!["d", "a", "c", "b"]);
    }

    #[test]
    fn button_labels_and_sheets_match_the_card() {
        // The labels resolve through the global `lang` manager, and the
        // sibling language tests flip it mid-run (`set_language(Russian)`);
        // take the same guard they do and pin English, or a parallel flip
        // lands between two reads.
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        // Labels (`:255-320` — the same `UI.*` table as the character card):
        assert_eq!(button_label(BUTTON_PLAY, false), "Play");
        assert_eq!(button_label(BUTTON_FAVORITE, false), "Favorite");
        assert_eq!(button_label(BUTTON_FAVORITE, true), "Unfavorite");
        assert_eq!(button_label(BUTTON_RENAME, false), "Rename");
        assert_eq!(button_label(BUTTON_DELETE, false), "Delete");
        assert_eq!(button_label(BUTTON_DELETE, true), "Cannot Delete (Favorited)");
        // Sheets: the ctor ordinals map onto the
        // `[Play, FavoriteActive, FavoriteInactive, Rename, Delete]` array —
        // the favourite's second sheet shifts Rename and Delete one later
        // (`BUTTON_RENAME` = 2, sheet 3).
        assert_eq!(button_sheet(BUTTON_PLAY, false), 0); // ButtonPlay
        assert_eq!(button_sheet(BUTTON_FAVORITE, true), 1); // ButtonFavoriteActive
        assert_eq!(button_sheet(BUTTON_FAVORITE, false), 2); // ButtonFavoriteInactive
        assert_eq!(button_sheet(BUTTON_RENAME, false), 3); // ButtonRename — not 2!
        assert_eq!(button_sheet(BUTTON_DELETE, false), 4); // ButtonDelete
    }

    #[test]
    fn card_hit_routes_the_button_centres() {
        let l = resolved_layout(SCREEN, 100.0, 2); // 2 cards -> detached, 626 wide
        let center = |rect: [f32; 4]| Vec2::new(rect[0] + rect[2] * 0.5, rect[1] + rect[3] * 0.5);
        let c0 = card_layout(l.list, 0, false);
        let c1 = card_layout(l.list, 1, false);
        let favorites = [false, true];
        assert_eq!(
            card_hit(&l, &favorites, &[], center(c0.play), false),
            (Some(0), Some(CardAction::Play(0)))
        );
        assert_eq!(
            card_hit(&l, &favorites, &[], center(c0.favorite), false),
            (Some(0), Some(CardAction::ToggleFavorite(0)))
        );
        assert_eq!(
            card_hit(&l, &favorites, &[], center(c0.rename), false),
            (Some(0), Some(CardAction::Rename(0)))
        );
        // Card 0 is not favourited -> the delete click routes to the confirm.
        assert_eq!(
            card_hit(&l, &favorites, &[], center(c0.delete), false),
            (Some(0), Some(CardAction::Delete(0)))
        );
        // Card 1 IS favourited -> `DeleteBlocked`, not `Delete` (Review Focus
        // 4: `:152-155` never subscribes the handler).
        assert_eq!(
            card_hit(&l, &favorites, &[], center(c1.delete), false),
            (Some(1), Some(CardAction::DeleteBlocked))
        );
        // A card body away from every button: hovered, but no action.
        let body = Vec2::new(c0.name_pos[0] + 30.0, c0.card[1] + 8.0);
        assert_eq!(card_hit(&l, &favorites, &[], body, false), (Some(0), None));
        // The fat buttons.
        assert_eq!(card_hit(&l, &favorites, &[], center(l.back), false), (None, Some(CardAction::Back)));
        assert_eq!(card_hit(&l, &favorites, &[], center(l.new), false), (None, Some(CardAction::New)));
        // Off-screen: nothing.
        assert_eq!(card_hit(&l, &favorites, &[], Vec2::new(10.0, 10.0), false), (None, None));
        // The flat form.
        assert_eq!(hit(&l, &favorites, &[], center(c0.play)), Some(CardAction::Play(0)));
        assert_eq!(hit(&l, &favorites, &[], Vec2::new(10.0, 10.0)), None);
    }

    #[test]
    fn back_and_new_beat_the_cards_in_the_overlap_zone() {
        // `GetElementAt`'s reverse-append priority (`UIElement.cs:330-341`)
        // is observable: with 6 worlds the scrollbar attaches and the last
        // card's rows run under the fat buttons — card 5 spans y 737-833
        // while Back/New sit at y 805-855 — and a click at y >= 805 in the
        // overlap is Back's/New's, never the card's.
        let l = resolved_layout(SCREEN, 100.0, 6); // attached
        let c5 = card_layout(l.list, 5, false);
        assert_eq!(c5.card, [487.0, 737.0, 601.0, 96.0]); // y 737-833
        assert_eq!(l.back, [475.0, 805.0, 315.0, 50.0]); // y 805-855
        assert_eq!(l.new, [810.0, 805.0, 315.0, 50.0]);
        let favorites = [false; 6];
        // Card 5's rename button and Back share (550, 815) — Back wins.
        let p = Vec2::new(550.0, 815.0);
        assert!(in_rect(p, c5.rename));
        assert!(in_rect(p, l.back));
        assert_eq!(card_hit(&l, &favorites, &[], p, false), (None, Some(CardAction::Back)));
        // Card 5's delete button and New share (1070, 815) — New wins.
        let p = Vec2::new(1070.0, 815.0);
        assert!(in_rect(p, c5.delete));
        assert!(in_rect(p, l.new));
        assert_eq!(card_hit(&l, &favorites, &[], p, false), (None, Some(CardAction::New)));
        // Just above the fat buttons but past the list's bottom edge (778):
        // card 5's rect still covers y 800, yet the C# cannot reach it —
        // `GetElementAt` filters every child by `ContainsPoint` on the way down
        // (`UIElement.cs:336`), and the click lands outside the `UIList`'s
        // own rect, so the list is skipped and the point falls through to
        // nothing. The draw agrees: `OverflowHidden` clips card 5 at 778
        // (`:222-237`).
        assert_eq!(card_hit(&l, &favorites, &[], Vec2::new(550.0, 800.0), false), (None, None));
        // One pixel above the edge the same card is hit.
        assert_eq!(card_hit(&l, &favorites, &[], Vec2::new(550.0, 777.0), false), (Some(5), None));
    }

    #[test]
    fn clicks_below_the_list_bottom_never_reach_a_card() {
        // The `OverflowHidden` break gate (Task 3/4 review fix): with 6
        // worlds the list scrolls, card 6 would start at y 838 — past the
        // list bottom 778 — and the draw never paints it, so the hit-test
        // must not answer for it either. (550, 860) is inside that phantom
        // row and below Back's hit box (y 805-855).
        let l = resolved_layout(SCREEN, 100.0, 6); // attached
        assert_eq!(l.list[1] + l.list[3], 778.0);
        assert_eq!(card_layout(l.list, 6, false).card[1], 838.0, "the phantom row's top");
        assert!(!in_rect(Vec2::new(550.0, 860.0), l.back), "below Back too");
        assert_eq!(card_hit(&l, &[false; 7], &[], Vec2::new(550.0, 860.0), false), (None, None));
        // Card 5 straddles the bottom (top 737 < 778) and stays hit — the
        // same rows the draw still paints.
        let favorites = [false; 6];
        assert_eq!(card_hit(&l, &favorites, &[], Vec2::new(550.0, 777.0), false), (Some(5), None));
    }

    #[test]
    fn created_text_formats_the_d_mmmm_yyyy_date() {
        // `UIWorldListItem.cs:525`'s English arm: `CreationTime.ToString(
        // "d MMMM yyyy")` — the day unpadded, the full month name.
        assert_eq!(format_created(0), "1 January 1970");
        // A leap day (2000-02-29) and a modern date (2026-10-31) pin the
        // calendar maths.
        assert_eq!(format_created(951_782_400), "29 February 2000");
        assert_eq!(format_created(1_793_404_800), "31 October 2026");
        // No time -> an empty panel text (the panel itself still draws).
        assert_eq!(created_text(&save_list::WorldEntry::default(), false), "");
        // The draw-facing form reads the file's creation stamp (K5-8) — a
        // fresh file's date today, so pin the `d MMMM yyyy` shape (3 tokens).
        let dir = crate::test_world_helpers::test_scratch("worldsel-created");
        let file = dir.join("any.trwld");
        std::fs::write(&file, b"x").unwrap();
        assert!(creation_time(Some(&file)).is_some(), "the creation stamp reads");
        let entry = save_list::WorldEntry {
            path: Some(file.clone()),
            ..save_list::WorldEntry::default()
        };
        let text = created_text(&entry, false);
        assert_eq!(text.split_whitespace().count(), 3, "{text}");
        // The v23 header's CreationTime wins over the filesystem stamp
        // (`WorldFile.cs:1250`): 2026-11-18T00:00:00Z.
        let header_entry = save_list::WorldEntry {
            creation_time: 0x48DF_4506_E391_C000u64 as i64,
            path: Some(file),
            ..save_list::WorldEntry::default()
        };
        // `DateTime.FromBinary` keeps the kind: this Utc-kind stamp (bit 62,
        // `WorldFile.cs:305`) prints its stored ticks on every host
        // (`UIWorldListItem.cs:525`), never shifted to the local day.
        let header_text = created_text(&header_entry, false);
        assert_eq!(
            header_text, "18 November 2026",
            "a Utc-kind stamp prints its stored date: {header_text}"
        );
        // Unspecified (00) prints as stored too.
        let unspecified = save_list::WorldEntry {
            creation_time: 0x08DF_4506_E391_C000u64 as i64,
            ..header_entry.clone()
        };
        assert_eq!(created_text(&unspecified, false), "18 November 2026");
        // A Local-kind stamp (bit 63 — what `WorldFile.CreateMetadata` writes)
        // is shifted to the host's local calendar day.
        let local = save_list::WorldEntry {
            creation_time: 0x88DF_4506_E391_C000u64 as i64,
            ..header_entry.clone()
        };
        let local_text = created_text(&local, false);
        assert!(
            local_text.ends_with("November 2026"),
            "the local day rides the UTC instant within a day: {local_text}"
        );
        assert!(
            local_text.starts_with("17 ") || local_text.starts_with("18 "),
            "the Local-kind day is the host's calendar day: {local_text}"
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// A08-0414 — a pre-1970 timestamp is a valid DateTime in C#
    /// (`File.GetCreationTime`, `WorldFile.cs:309`; `UIWorldListItem.cs:525`
    /// prints any 1601+ date), so the formatting path takes signed seconds
    /// with floor day division instead of mapping the stamp to empty text.
    #[test]
    fn a08_0414_pre_epoch_created_stamps_format_their_civil_day() {
        use tr_core::localization::GameCulture as C;
        assert_eq!(format_created(-1), "31 December 1969");
        assert_eq!(format_created(-86_400), "31 December 1969");
        assert_eq!(format_created(-86_401), "30 December 1969");
        assert_eq!(format_created(-2_208_988_800), "1 January 1900");
        assert_eq!(format_created_for(-1, C::German), "31.12.1969");
        assert_eq!(format_created_for(-1, C::Russian), "31.12.1969");
        assert_eq!(format_created_for(-86_401, C::Polish), "30.12.1969");
        // The filesystem stamp keeps its sign (a pre-epoch created() stamp is
        // Some(negative), never None); a fake entry still has no stamp.
        assert_eq!(creation_time(None), None);
    }

    #[test]
    fn w5_non_english_created_text_uses_the_short_date() {
        // `UIWorldListItem.cs:525`'s non-English arm: `ToShortDateString()`
        // instead of `"d MMMM yyyy"`. 2026-12-06 under each shipped culture.
        use tr_core::localization::GameCulture as C;
        let secs = 1_796_515_200; // 2026-12-06T00:00:00Z
        assert_eq!(format_created(secs), "6 December 2026");
        assert_eq!(format_created_for(secs, C::German), "06.12.2026");
        assert_eq!(format_created_for(secs, C::Russian), "06.12.2026");
        assert_eq!(format_created_for(secs, C::French), "06/12/2026");
        assert_eq!(format_created_for(secs, C::Spanish), "06/12/2026");
        assert_eq!(format_created_for(secs, C::Portuguese), "06/12/2026");
        assert_eq!(format_created_for(secs, C::Italian), "06/12/2026");
        assert_eq!(format_created_for(secs, C::Polish), "6.12.2026");
        assert_eq!(format_created_for(secs, C::Chinese), "2026/12/6");
        // zh-Hant: `CultureInfo("zh-Hant").DateTimeFormat.ShortDatePattern` is
        // `d/M/yyyy` on .NET Framework 4.x (`GameCulture.cs:117`), the
        // `ToShortDateString()` arm of `UIWorldListItem.cs:525`.
        assert_eq!(format_created_for(secs, C::ChineseTraditional), "6/12/2026");
        assert_eq!(format_created_for(secs, C::Japanese), "2026/12/06");
        assert_eq!(format_created_for(secs, C::Korean), "2026-12-06");
    }

    #[test]
    fn w5_the_non_english_size_panel_is_40_px_wider() {
        // `UIWorldListItem.cs:512-516`: `num3 = 150f; if (!English) num3 += 40f;`
        // and the created panel starts `num3 + 5` later.
        let en = card_layout([487.0, 232.0, 626.0, 96.0], 0, true);
        let de = card_layout_for([487.0, 232.0, 626.0, 96.0], 0, true, true, false);
        assert_eq!(en.size_panel, [668.0, 267.0, 150.0, 27.0]);
        assert_eq!(en.created_panel, [823.0, 267.0, 284.0, 27.0]);
        assert_eq!(de.size_panel, [668.0, 267.0, 190.0, 27.0]);
        assert_eq!(de.created_panel, [863.0, 267.0, 244.0, 27.0]);
        // The first three panels are unaffected.
        assert_eq!(de.difficulty_panel, en.difficulty_panel);
        assert_eq!(de.card, en.card);
        assert_eq!(de.delete, en.delete);
    }

    #[test]
    fn w5_the_header_swallows_the_strip_over_the_first_card() {
        // `UIWorldSelect.cs:62-67` appends the header after the container;
        // its 55.6 px box ends at y 235.6 and the list starts at 232, so the
        // ~3.6 px overlap is dead in vanilla (no handler is subscribed).
        let l = resolved_layout(SCREEN, 100.0, 3);
        let p = Vec2::new(800.0, 234.0);
        assert!(in_rect(p, l.header));
        assert!(in_rect(p, card_layout(l.list, 0, false).card));
        assert_eq!(card_hit(&l, &[false; 3], &[], p, true), (None, None));
        assert_eq!(hit_element(&l, &[false; 3], &[], p), Some(select_hit::HEADER));
        // One pixel below the header the card answers again.
        let p = Vec2::new(800.0, 236.0);
        assert_eq!(card_hit(&l, &[false; 3], &[], p, false), (Some(0), None));
    }

    #[test]
    fn w5_the_mixed_seed_overlay_is_not_a_double_click_surface() {
        // `UIWorldListItem.cs:84-94`: the 22x18 overlay is a child of the
        // icon, so its double-click bubbles to the card but `PlayGame`'s
        // `listeningElement == evt.Target` guard fails.
        let l = resolved_layout(SCREEN, 100.0, 1);
        let c = card_layout(l.list, 0, false);
        let p = {
            let r = overlay_rects(c.card, c.icon, false)[1];
            Vec2::new(r[0] + r[2] * 0.5, r[1] + r[3] * 0.5)
        };
        assert_eq!(
            card_hit(&l, &[false], &[true], p, true),
            (Some(0), None),
            "the overlay swallows the double-click"
        );
        // Without the overlay the same point is the card body.
        assert_eq!(
            card_hit(&l, &[false], &[false], p, true),
            (Some(0), Some(CardAction::DoubleClickPlay(0)))
        );
    }

    #[test]
    fn k5_14_unknown_size_uses_the_unknown_label() {
        // `WorldFileData.SetWorldSize` (`:332-351`) reads the `UI.WorldSize*`
        // card strings (`UIWorldListItem.cs:518`), not the creation screen's
        // `Lang.menu[92..94]`. Load the English fixture so the literals below
        // are the real values, not key fallbacks (the culture lock is the
        // house rule for every test that asserts localized strings).
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        assert_eq!(size_name(0), "Small");
        assert_eq!(size_name(1), "Medium");
        assert_eq!(size_name(2), "Large");
        assert_eq!(size_name(3), "Unknown");
        // Past the table still resolves Unknown, never a bogus menu index.
        assert_eq!(size_name(99), "Unknown");
    }

    #[test]
    fn k5_15_create_cropped_text_matches_the_csharp_loop() {
        // `DynamicSpriteFont.CreateCroppedText` (`:343-373`): a fitting text
        // is untouched, an over-wide one drops chars then appends "…".
        let measure = |s: &str| s.chars().count() as f32 * 10.0;
        assert_eq!(create_cropped_text("abc", 100.0, measure), "abc");
        // maxWidth 100 - "…" 10 = 90; 12 chars (120) overflow → drop to 9
        // chars (90), then "…" -> 10 chars.
        assert_eq!(create_cropped_text("abcdefghijkl", 100.0, measure), "abcdefghi…");
        // A one-char text that still overflows becomes just the suffix.
        assert_eq!(create_cropped_text("abc", 15.0, measure), "…");
    }

    #[test]
    fn k5_15_crop_truncates_utf16_units_not_scalars() {
        // C# `Substring` counts UTF-16 units, so an astral char loses one
        // unit at a time (the review's K5-15 note). With a unit-derived
        // measure the third emoji is dropped before the second.
        let unit_measure = |s: &str| s.encode_utf16().count() as f32 * 10.0;
        assert_eq!(create_cropped_text("😀😀😀", 30.0, unit_measure), "😀…");
    }

    #[test]
    fn f1_the_world_list_scrolls_the_same_way() {
        // The world screen's ctor is the char select twin
        // (`UIWorldSelect.cs:40-87`), so the same `UIList`/`UIScrollbar` pair
        // drives it: 8 worlds at 1920x1080 put card 7's delete at y 1007-1029,
        // below the 958 px view (A6), and at the maximum scroll 82 it sits at
        // 925-947 and clicks as `Delete` — never as the fat `New` (y 985-1035)
        // that took the unscrolled click.
        let l = resolved_layout(Vec2::new(1920.0, 1080.0), 100.0, 8);
        let favorites = [false; 8];
        assert_eq!(
            card_layout(l.list, 7, false).delete,
            [1220.0, 1007.0, 22.0, 22.0]
        );
        assert_eq!(
            card_hit(&l, &favorites, &[], Vec2::new(1231.0, 1018.0), false),
            (None, Some(CardAction::New))
        );
        let l = l.with_scroll(82.0, 8);
        assert_eq!(
            card_layout(l.inner_list(), 7, false).delete,
            [1220.0, 925.0, 22.0, 22.0]
        );
        assert_eq!(
            card_hit(&l, &favorites, &[], Vec2::new(1231.0, 936.0), false),
            (Some(7), Some(CardAction::Delete(7)))
        );
    }

    /// `UIList.DrawSelf` (`UIList.cs:179-186`) lifts the rows only in the
    /// draw, while `UserInterface.Update`'s `GetElementAt` (`:206`) runs
    /// before it: the world hit table reads the last drawn scroll
    /// (`a02-085`, the `char_select` `a11-cs-02-5` twin), and the entry-fed
    /// forms carry the played/newly status icons (`a02-086`, `a13-134`).
    #[test]
    fn hit_and_rect_read_the_drawn_scroll_and_the_status_icons() {
        let l = resolved_layout(SCREEN, 100.0, 8);
        let live = l.with_scroll(120.0, 8);
        let drawn = live.with_drawn_scroll(40.0, 8);
        let worlds: Vec<_> = (0..8)
            .map(|i| world(&format!("W{i}"), 0, false, false))
            .collect();
        // The point sits in card 0's DRAWN box (y 232 - 40 = 192..288) and in
        // card 1's live box (y 232 - 120 + 101 = 213..309): the input pass
        // must see card 0 at the drawn offset.
        let p = Vec2::new(787.0, 272.0);
        assert_eq!(
            card_hit_worlds(&drawn, &worlds, p, false),
            (Some(0), None)
        );
        assert_eq!(
            card_hit_worlds(&live, &worlds, p, false),
            (Some(1), None)
        );
        assert_eq!(
            hit_element_worlds(&drawn, &worlds, p),
            Some(select_hit::card_part(0, select_hit::PART_BODY))
        );

        // The played/newly icons are plain `UIImage` children
        // (`UIWorldListItem.cs:173-202`): their hover/press id and rect are
        // the icon element, not the card.
        let mut s = world("S", 0, false, true);
        s.newly_generated = true;
        let l1 = resolved_layout(SCREEN, 100.0, 1);
        let c = card_layout_for(l1.input_list(), 0, true, false, false);
        let played = unshrink_draw(c.played_icon.expect("the played icon"));
        let newly = unshrink_draw(overlay_rects_for(c.card, c.icon, true)[2]);
        for (id, rect) in [
            (played_icon_id(0, 1), played),
            (newly_generated_id(0, 1), newly),
        ] {
            assert_eq!(hit_element_worlds(&l1, &[s.clone()], center(rect)), Some(id));
            assert_eq!(element_rect_worlds(&l1, &[s.clone()], id), Some(rect));
            // Each icon swallows the double click on its own box
            // (`listeningElement == evt.Target`, `PlayGame :363`).
            assert_eq!(
                card_hit_worlds(&l1, &[s.clone()], center(rect), true),
                (Some(0), None)
            );
        }
        // A world with neither flag resolves the same points to the card body.
        let plain = world("P", 0, false, false);
        assert_eq!(
            hit_element_worlds(&l1, &[plain.clone()], center(played)),
            Some(select_hit::card_part(0, select_hit::PART_BODY))
        );
        assert_eq!(element_rect_worlds(&l1, &[plain], played_icon_id(0, 1)), None);
    }

    /// C0541 — the per-frame hover table (`hit_element_worlds`) only builds
    /// the visible card rows (`UIList.cs:21-33`) while keeping the full-list
    /// ids, so a scrolled mid-list card still resolves and off-range rows are
    /// never materialized.
    #[test]
    fn a5_c0541_hit_element_worlds_builds_only_visible_rows() {
        let worlds: Vec<_> = (0..200)
            .map(|i| world(&format!("W{i}"), 0, false, false))
            .collect();
        let l = resolved_layout(SCREEN, 100.0, worlds.len()).with_scroll(5000.0, 200);
        let range = visible_card_range(&l, 200, l.input_scroll());
        assert!(range.start > 0 && range.end < 200, "scrolled mid-list: {range:?}");
        assert_eq!(range.end - range.start, 6, "546 px viewport / 101 px pitch");
        let i = range.start + 1;
        let c = card_layout(l.input_list(), i, false);
        assert_eq!(
            hit_element_worlds(&l, &worlds, center(c.card)),
            Some(select_hit::card_part(i, select_hit::PART_BODY)),
            "the full-list id stride survives the visible-only table"
        );
        // The root chrome (`header`/`back`/`new`) and the scrollbar handle stay
        // live in the visible-only table.
        assert_eq!(
            hit_element_worlds(&l, &worlds, center(l.new)),
            Some(select_hit::NEW)
        );
        let handle = panel::scrollbar_handle_at(
            l.scrollbar,
            l.list[3],
            list_content_height(worlds.len()),
            l.input_scroll(),
        );
        assert_eq!(
            hit_element_worlds(&l, &worlds, center(handle)),
            Some(select_hit::SCROLLBAR)
        );

        // Source pin: the entry point uses the visible range and no longer
        // allocates the full flag/icon columns.
        let src = include_str!("world_select.rs").replace("\r\n", "\n");
        let at = src.find("pub fn hit_element_worlds(").expect("hit_element_worlds");
        let end = src[at..].find("\n}\n").expect("end") + at;
        let body = &src[at..end];
        assert!(body.contains("visible_card_range(l, cards, l.input_scroll())"));
        assert!(body.contains("elements_for_worlds_range(l, worlds, range)"));
        assert!(!body.contains("world_card_flags"));
        assert!(!body.contains("world_card_icon_sizes"));
        assert!(!body.contains("elements_with("));
    }

    /// C0542 — the draw loop culls cards to the visible range like
    /// `UIList.DrawChildren` (`UIList.cs:21-33`) instead of painting all
    /// (up to 1000) rows behind the scissor.
    #[test]
    fn a5_c0542_draw_culls_to_visible_card_range() {
        let l = resolved_layout(SCREEN, 100.0, 200);
        assert_eq!(
            visible_card_range(&l, 200, 0.0),
            0..6,
            "546 / 101 rounded up = 6 cards at the top"
        );
        let l = l.with_scroll(5000.0, 200);
        let r = visible_card_range(&l, 200, l.scroll);
        assert!(r.start > 0 && r.end < 200, "mid-list window: {r:?}");
        assert_eq!(r.end - r.start, 6);
        // Edge-touching cards do not overlap (`CheckAABBvAABBCollision`).
        assert_eq!(visible_card_range(&l, 200, CARD_H), 1..7);
        assert_eq!(visible_card_range(&l, 200, 0.0).start, 0);
        assert!(visible_card_range(&l, 0, 0.0).is_empty());

        let src = include_str!("world_select.rs").replace("\r\n", "\n");
        let at = src.find("pub fn draw(").expect("draw");
        let end = src[at..].find("\n}\n").expect("end") + at;
        let body = &src[at..end];
        assert!(
            body.contains("for i in visible_card_range(&l, worlds.len(), l.scroll)"),
            "draw iterates only the visible card range"
        );
        assert!(
            !body.contains("worlds.iter().enumerate()"),
            "no full-list draw loop remains"
        );
    }

    /// c23612 — `UIWorldListItem.cs:69-71`: `_worldIcon` is its own
    /// hit-testable child of the card panel (`OnLeftDoubleClick += PlayGame`,
    /// appended before the buttons), so the icon and the card body carry
    /// distinct ids: a press on one then the other never doubles.
    #[test]
    fn the_world_icon_is_its_own_hit_element() {
        let l = resolved_layout(SCREEN, 100.0, 1);
        let c = card_layout(l.list, 0, false);
        let w = world("W", 0, false, false);
        let icon_p = center(c.icon);
        assert_eq!(world_icon_id(0, 1), 12);
        assert_eq!(
            hit_element_worlds(&l, &[w.clone()], icon_p),
            Some(world_icon_id(0, 1))
        );
        assert_eq!(
            element_rect_worlds(&l, &[w.clone()], world_icon_id(0, 1)),
            Some(c.icon)
        );
        // Single click on the icon bubbles to the card as a plain selection.
        assert_eq!(card_hit_worlds(&l, &[w.clone()], icon_p, false), (Some(0), None));
        // Double click on the icon: `OnLeftDoubleClick += PlayGame`.
        assert_eq!(
            card_hit_worlds(&l, &[w.clone()], icon_p, true),
            (Some(0), Some(CardAction::DoubleClickPlay(0)))
        );
        // The card body outside the icon keeps its own id.
        let body_p = Vec2::new(c.name_pos[0] + 30.0, c.card[1] + 8.0);
        assert_eq!(
            hit_element_worlds(&l, &[w], body_p),
            Some(select_hit::card_part(0, select_hit::PART_BODY))
        );
    }

    /// A08-0415 — the filesystem fallback stamp (`File.GetCreationTime`,
    /// `WorldFile.cs:309`) is a UTC instant that the card prints in the host's
    /// LOCAL calendar day (`UIWorldListItem.cs:525`). On every target the shift
    /// agrees with the `tr_core::clock` local seam (`DateTime.FromBinary`'s
    /// Local arm): Win32 `SystemTimeToTzSpecificLocalTime` / unix `localtime_r`,
    /// UTC on targets with neither.
    #[test]
    fn a08_0415_local_unix_secs_matches_the_local_clock_seam() {
        for secs in [1_794_960_000i64, 1_793_404_800, 0, -1, -1_000_000, -86_401] {
            let ticks = tr_core::clock::TICKS_AT_UNIX_EPOCH + secs * 10_000_000;
            let local_ticks = tr_core::clock::from_binary_ticks(
                tr_core::clock::to_binary_local(ticks),
            );
            let expected = (local_ticks - tr_core::clock::TICKS_AT_UNIX_EPOCH)
                .div_euclid(10_000_000);
            assert_eq!(local_unix_secs(secs), expected, "secs {secs}");
        }
    }

    /// A08-0416 — `UserInterface.Update`'s hover pass runs before
    /// `UIList.DrawSelf` lifts the rows (`UIList.cs:179-186`), so on a scroll
    /// change the hovered card and its buttons are the ones at the LAST DRAWN
    /// offset while the card paints at the live scroll (`A08-0300` twin).
    #[test]
    fn a08_0416_card_hover_reads_the_last_drawn_scroll() {
        let l = resolved_layout(SCREEN, 100.0, 8);
        let live = l.with_scroll(120.0, 8);
        let drawn = live.with_drawn_scroll(40.0, 8);
        let w = world("W", 0, false, false);
        // Card 0's drawn box is y 192..288; card 1's live box is y 213..309.
        // y 272 is inside card 0's drawn body and card 1's live body, so it
        // isolates the drawn offset: hover picks card 0, not card 1.
        let p = Vec2::new(787.0, 272.0);
        let h0 = hover_card_layout(&drawn, 0, &w, false);
        let h1 = hover_card_layout(&drawn, 1, &w, false);
        assert!(in_rect(p, h0.card));
        assert!(!in_rect(p, h1.card));
        // The painted layout follows the live scroll: p is not card 0's live box.
        let flags = WorldIconFlags::from_entry(&w);
        let c0 = card_layout_for_icon(
            drawn.inner_list(),
            0,
            false,
            false,
            false,
            world_icon_size(&flags),
        );
        assert!(!in_rect(p, c0.card));
        // Without a snapshot the live offset stands and p is card 1's live box.
        assert!(!in_rect(p, hover_card_layout(&live, 0, &w, false).card));
        assert!(in_rect(p, hover_card_layout(&live, 1, &w, false).card));
        // The drawn card 0's play button (y 300 - 40 = 260..282) follows the
        // drawn geometry too, while its live rect (180..202) does not.
        let play_p = Vec2::new(h0.play[0] + 5.0, h0.play[1] + 5.0);
        assert!(in_rect(play_p, h0.play));
        assert!(!in_rect(play_p, c0.play));
    }

    /// A08-0417 — `WorldFile.cs:305`'s `DateTime.FromBinary` keeps a pre-1970
    /// `CreationTime` and `UIWorldListItem.cs:525` prints it; the header stamp
    /// must not be dropped in favour of the filesystem fallback, and a
    /// sub-second pre-epoch tick floors to the previous civil day.
    #[test]
    fn a08_0417_pre_epoch_header_creation_time_is_kept() {
        let one_sec_before = tr_core::clock::TICKS_AT_UNIX_EPOCH - 10_000_000;
        let binary = tr_core::clock::to_binary_utc(one_sec_before);
        assert_eq!(header_created_secs(binary), Some(-1));
        let entry = save_list::WorldEntry {
            creation_time: binary,
            ..save_list::WorldEntry::default()
        };
        assert_eq!(created_text(&entry, false), "31 December 1969");
        // 999_999_900 ns before the epoch: `div_euclid` keeps it at -1 s
        // instead of truncating to 0 (1 January 1970).
        let sub_second = tr_core::clock::TICKS_AT_UNIX_EPOCH - 9_999_999;
        assert_eq!(
            header_created_secs(tr_core::clock::to_binary_utc(sub_second)),
            Some(-1)
        );
        // 1969-12-30T00:00:00Z and the absent zero sentinel (fs fallback).
        let two_days = tr_core::clock::TICKS_AT_UNIX_EPOCH - 2 * 86_400 * 10_000_000;
        assert_eq!(
            header_created_secs(tr_core::clock::to_binary_utc(two_days)),
            Some(-172_800)
        );
        assert_eq!(header_created_secs(0), None);
    }
}
