//! `Main.DrawMenu`: the original immediate-mode menu.
//!
//! Geometry, font and colours follow `Main.DrawMenu` (`Main.cs`):
//!
//! * every item is a `FontAssets.DeathText` string centred on `Main.screenWidth / 2`;
//! * the first row sits at `num2` and rows are `num4` px apart, with a per-item
//!   `array4` y offset — those constants are per screen and live in [`Page::layout`];
//! * `array7` is the per-screen text scale (1.0 main menu, 0.75 settings, 0.78 general,
//!   0.6 interface/video) and multiplies the per-item `menuItemScale`;
//! * `menuItemScale` eases from 0.8 to 1.0 by 0.02 per frame for the focused item and
//!   back for the rest; the text alpha is `255 * (scale * 2 - 1)`, so unfocused items are
//!   dimmer, and the focused item is tinted `(255, 215, 0)`;
//! * each item is drawn five times — four black copies offset by ±2 px and the coloured
//!   pass — which is the original's drop shadow;
//! * the logo sits at `(screenWidth / 2, 100)` with its centre as origin, the
//!   `logoScale`/`logoRotation` easing and the `LogoA`/`LogoB` day-night
//!   crossfade tint (`Main.cs:49717-49764`), and the version string is the
//!   bottom-left `Mouse_Text` line (`Main.DrawVersionNumber`).
//!
//! The world backdrop behind the menu is ours (the original renders the world at the
//! surface); everything above it is the original layout.

mod actions;
mod pages;

pub use actions::Action;
// The in-game options window cycles the same selection holders the legacy
// screens do (`IngameOptions.cs:751-806` → `MinimapFrameManager.CycleSelection`
// / `PlayerResourceSetsManager.CycleResourceSet`), so the key tables and the
// backwards walk are shared, not copied.
pub(crate) use pages::{cycle_previous, MINIMAP_FRAME_KEYS, RESOURCE_SET_KEYS};

use actions::Act;
use pages::{default_keybinds, default_map_binds};

use glam::Vec2;
use tr_core::rng::Xorshift64;
use tr_render::SpriteRenderer;

use crate::assets;
use crate::settings::Settings;
use crate::ui::text::{font_width, hud_text, hud_text_width, push_font_text};
use crate::ui::{color, sliders};

/// `Main.maxMenuItems` is 16 (`Main.cs:2435`); this array is only a capacity
/// bound. The largest screen here is the 16-row keybinding list (14 binds +
/// Reset + Back).
pub const MAX_ITEMS: usize = 20;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Main,
    Settings,
    General,
    Interface,
    Video,
    /// The `UIMultiplayerLobby` Join-page stand-in (DEVIATION AUDIT 3 c0753).
    ///
    /// C# 1.4.6.2 has no `DrawMenu` arm for mode 12: the main-menu row
    /// (`Lang.menu[13]`, `Main.cs:50268-50273`) sets `menuMode = 12`, whose
    /// arm `LoadPlayers(); menuMultiplayer = true;
    /// ClearPendingPlayerSelectCallbacks(); _pendingCharacterSelect =
    /// OpenMPLobbyUI_SetJoinPage; menuMode = 1;` (`Main.cs:52047-52054`)
    /// redirects into the character select; picking a player runs the pending
    /// callback (`SelectPlayer`, `Main.cs:68058-68063`), i.e.
    /// `OpenMPLobbyUI_SetJoinPage` (`Main.cs:53754-53759` →
    /// `UIMultiplayerLobby` Join category). The port routes the row through
    /// that transition (`Action::Multiplayer` → `begin_multiplayer` →
    /// `FrontScreen::CharSelect` with `App.pending_mp_join`); this page is the
    /// stand-in for the lobby's Join page, reached only from that callback,
    /// and draws the 1.4.6.2 lobby controls (`pages.rs::multiplayer_items`:
    /// `Lang.menu[13]`, `Crossplay.NoGameToJoin`, `UI.Connect`, `UI.New`,
    /// `UI.Back` — `UIMultiplayerLobby.cs:1434-1551`).
    Multiplayer,
    // The P5 settings sub-screens, keyed by their vanilla `menuMode` (the tasks
    // fill their rows in; Task 1 registers the pages so `TR_PAGE=<menuMode>`
    // can screenshot each one as it lands):
    /// menuMode 26 (`Main.cs:51732`).
    Volume,
    /// menuMode 28 (`Main.cs:51751`).
    Parallax,
    /// menuMode 1125 (`Main.cs:51612`).
    Cursor,
    /// menuMode 25 (`Main.cs:51688`).
    CursorColor,
    /// menuMode 252 (`Main.cs:51710`).
    BorderColor,
    /// menuMode 111 (`Main.cs:51538`).
    Resolution,
    /// menuMode 2008 (`Main.cs:51466`).
    Effects,
    /// menuMode 1213 (`Main.cs:49839`).
    Language,
    /// menuMode 1212 (`Main.cs:49804`).
    LanguageInitial,
    /// menuMode 1127 (`Main.cs:51986`).
    Controls,
    /// menuMode 27 (`Main.cs:51861`) — unreachable upstream, `TR_PAGE=27` only.
    Keybindings,
    /// menuMode 272727 (`Main.cs:51771`) — unreachable upstream, `TR_PAGE=272727` only.
    MapKeys,
    /// menuMode 13 (`Main.cs:52055`).
    JoinIp,
    /// menuMode 131 (`Main.cs:52263`).
    JoinPort,
    /// menuMode 30 (`Main.cs:50005-50070`). Its Back/Escape runs
    /// `ExitServerPasswordMenu` (`Main.cs:50061-50065` -> `:53419-53430`):
    /// silent, clears the password, `menuMode = 889` when
    /// `SocialAPI.Network != null`, else `menuMode = 6` (world select) —
    /// `Action::ExitServerPassword` (the port has no Steam network).
    HostPassword,
    /// menuMode 31 (`Main.cs:49882-49947`). Reached only on the server's 37
    /// password request (`MessageBuffer.cs:2278-2289`); its Back/Escape runs
    /// `CanceledGivingServerPassword` (`Main.cs:49938-49942` ->
    /// `:53337-53343`): 11 + `menuMode = 0` + disconnect + clear the password
    /// — `Action::CancelGivingPassword`.
    JoinPassword,
    /// menuMode 889 (`Main.cs:50071-50154`).
    ServerSettings,
    // The P6 legacy modes — the confirms and the credits Back row that
    // `Main.DrawMenu` still renders as rows when the modern 888 front-end is
    // not the live state (Task 5). Their nav runs through the actions, not
    // `parent()` (the confirms have no Back row; see [`Menu::parent`]).
    /// menuMode 5 (`Main.cs:50766`): the `Delete {player}?` confirm.
    ConfirmDeletePlayer,
    /// menuMode 9 (`Main.cs:51039`): the `Delete {world}?` confirm.
    ConfirmDeleteWorld,
    /// menuMode 40 (`Main.cs:50806`): the `Discard your new player?` confirm.
    ConfirmDiscard,
    /// menuMode 3000 (`Main.cs:51058`): the credits' single Back row.
    Credits,
    /// W4-g22 DOC-SWEEP — menuMode 200 (`Main.cs:50172-50206`): the
    /// world-load failure WITH a `.bak` (`WorldGen.playWorldCallBack`,
    /// `WorldGen.cs:6718-6737`) — "Load failed!" header, "Load Backup"
    /// and "Cancel" rows.
    LoadFailedBackup,
    /// W4-g22 DOC-SWEEP — menuMode 201 (`Main.cs:50207-50225`): the
    /// world-load failure WITHOUT a `.bak` (`WorldGen.cs:6728-6735`) —
    /// "Load failed!" header, the non-clickable "No backup found" row
    /// (`array[1] = true`, `:50212`) and "Back".
    LoadFailedNoBackup,
}

/// `num2` / `num4` / `array7` of one screen.
#[derive(Clone, Copy)]
pub struct Layout {
    pub y0: f32,
    pub row: f32,
    pub scale: f32,
}

impl Page {
    /// The per-screen constants from `Main.DrawMenu`.
    pub fn layout(self) -> Layout {
        match self {
            Page::Main => Layout { y0: 220.0, row: 52.0, scale: 1.0 },
            Page::Settings => Layout { y0: 210.0, row: 37.0, scale: 0.75 },
            Page::General => Layout { y0: 250.0, row: 52.0, scale: 0.78 },
            Page::Interface => Layout { y0: 210.0, row: 28.0, scale: 0.6 },
            Page::Video => Layout { y0: 186.0, row: 30.0, scale: 0.6 },
            // DEVIATION (AUDIT 3 c0753): the `UIMultiplayerLobby` Join-page
            // stand-in, not a menuMode 12 DrawMenu arm (mode 12 redirects to
            // the character select, `Main.cs:52047-52054`). Keeps the vanilla
            // `num2`/`num4` defaults of 250/80 (`Main.cs:49765-49767`).
            Page::Multiplayer => Layout { y0: 250.0, row: 80.0, scale: 1.0 },
            // menuMode 26 (`Main.cs:51732-51737`).
            Page::Volume => Layout { y0: 200.0, row: 10.0, scale: 1.0 },
            // menuMode 28 (`Main.cs:51751-51757`).
            Page::Parallax => Layout { y0: 240.0, row: 60.0, scale: 1.0 },
            // menuMode 1125 (`Main.cs:51612-51621`).
            Page::Cursor => Layout { y0: 232.0, row: 38.0, scale: 0.73 },
            // menuMode 25 / 252 (`Main.cs:51688-51718`).
            Page::CursorColor | Page::BorderColor => {
                Layout { y0: 200.0, row: 10.0, scale: 1.0 }
            }
            // menuMode 111 (`Main.cs:51538-51545`).
            Page::Resolution => Layout { y0: 210.0, row: 55.0, scale: 0.85 },
            // menuMode 2008 (`Main.cs:51466-51479`): every `array7` is 0.6, the
            // header row overrides to 0.7.
            Page::Effects => Layout { y0: 210.0, row: 28.0, scale: 0.6 },
            // menuMode 1213 (`Main.cs:49839-49880`): `array7` 0.65, header 0.85,
            // Back 0.8.
            Page::Language => Layout { y0: 200.0, row: 26.0, scale: 0.65 },
            // menuMode 1212 (`Main.cs:49804-49837`): `array7` 0.65, header 1.0.
            Page::LanguageInitial => Layout { y0: 200.0, row: 30.0, scale: 0.65 },
            // menuMode 1127 (`Main.cs:51986-51994`).
            Page::Controls => Layout { y0: 250.0, row: 52.0, scale: 0.78 },
            // menuMode 27 (`Main.cs:51861-51865`).
            Page::Keybindings => Layout { y0: 176.0, row: 22.0, scale: 0.45 },
            // menuMode 272727 (`Main.cs:51771-51775`).
            Page::MapKeys => Layout { y0: 200.0, row: 30.0, scale: 0.55 },
            // menuMode 13 (`Main.cs:52055-52121`).
            Page::JoinIp => Layout { y0: 180.0, row: 30.0, scale: 1.0 },
            // menuMode 131 / 30 / 31 keep the vanilla `num2`/`num4` defaults of
            // 250/80 (`Main.cs:49765-49767`).
            Page::JoinPort | Page::HostPassword | Page::JoinPassword => {
                Layout { y0: 250.0, row: 80.0, scale: 1.0 }
            }
            // menuMode 889 (`Main.cs:50071-50154`).
            Page::ServerSettings => Layout { y0: 200.0, row: 60.0, scale: 1.0 },
            // menuModes 5 / 9 / 40 (`Main.cs:50766-50785`, `:51039-51057`,
            // `:50806-50833`) do not override `num2`/`num4`, so the vanilla
            // defaults of 250/80 hold (`:49765 = int num2 = 250`, `:49767 =
            // int num4 = 80`) — rows at y 250/330/410. (220/52 is mode 0's
            // override, `:50257-50259`.)
            Page::ConfirmDeletePlayer
            | Page::ConfirmDeleteWorld
            | Page::ConfirmDiscard => Layout { y0: 250.0, row: 80.0, scale: 1.0 },
            // menuMode 3000 (`Main.cs:51058-51063`): `num5 = 1`, `num2 = 500`,
            // `array7[0] = 0.9f`; `num4` stays at the 80 default (`:49767`).
            Page::Credits => Layout { y0: 500.0, row: 80.0, scale: 0.9 },
            // menuModes 200/201 (`Main.cs:50172-50206`, `:50207-50225`):
            // `num2 -= 30` over the 250 default -> 220, `num4 = 80` keeps;
            // the second row sits at `array4[1]` 70 (200) / -30 (201), the
            // third at `array4[2] = 50`.
            Page::LoadFailedBackup | Page::LoadFailedNoBackup => {
                Layout { y0: 220.0, row: 80.0, scale: 1.0 }
            }
        }
    }
}

struct Item {
    label: String,
    /// `array7`: text scale for this row.
    scale: f32,
    /// `array4`: vertical offset in pixels.
    y: f32,
    /// `array5`: horizontal offset in pixels.
    x: f32,
    /// `array[]`: drawn but not clickable (screen titles).
    header: bool,
    /// `array8[]` (`Main.cs:51793` / `:51891`): drawn left-aligned from
    /// `num3 + array5` with origin `(0, h/2)` instead of centred — the
    /// menuMode 27/272727 bind rows (`Main.cs:51891-51893`, `:51793-51795`).
    left_aligned: bool,
    act: Act,
}

impl Item {
    fn new(label: impl Into<String>, act: Act) -> Self {
        Self {
            label: label.into(),
            scale: 1.0,
            y: 0.0,
            x: 0.0,
            header: false,
            left_aligned: false,
            act,
        }
    }

    fn at(mut self, y: f32) -> Self {
        self.y = y;
        self
    }

    fn scaled(mut self, scale: f32) -> Self {
        self.scale = scale;
        self
    }

    /// `array5[i] = n`: the horizontal offset (the bind rows' -80/-140 nudge,
    /// `Main.cs:51893` / `:51795`).
    fn offset_x(mut self, x: f32) -> Self {
        self.x = x;
        self
    }

    /// `array8[i] = true` (`Main.cs:51891` / `:51793`): draw and hit-test from
    /// the left edge `num3 + array5` instead of centred (`Main.cs:53153`,
    /// `:53166`, `:53195-53218`).
    fn left(mut self) -> Self {
        self.left_aligned = true;
        self
    }

    /// `array[i] = true`: drawn but not clickable (screen titles,
    /// `Main.cs:53176-53180`).
    fn heading(mut self) -> Self {
        self.header = true;
        self
    }
}

/// `Math.Round(volume * 100f) + "%"` (`Main.cs:52887-52896`): the product is
/// computed in `f32` like the C#, then widened to double for `Math.Round`,
/// which rounds ties to even — 0.125 prints "12%", not "13%" (Review Focus 2).
pub fn volume_percent(v: f32) -> String {
    let product = (v * 100.0f32) as f64;
    format!("{:.0}%", product.round_ties_even())
}

/// `Lang.menu[52].Value + ": " + Main.bgScroll` (`Main.cs:52974`): the
/// menuMode 28 parallax label through the active culture (menu[52] is
/// "Parallax" / "Параллакс" — `LegacyMenu` in
/// `Terraria.Localization.Content.ru-RU.Legacy.json:694`; the old literal was
/// English-only).
fn parallax_label(scroll: i32) -> String {
    // The port stores `Main.bgScroll` as `Settings::parallax_scroll: i32`
    // (the C# `int`; the slider writes 0..=100 here).
    format!("{}: {}", crate::lang::menu(52), scroll)
}

/// `byte b = (byte)((255 + Main.tileColor.R * 2) / 3)` — the backdrop grey
/// from `Main.cs:49599-49600`.
fn backdrop_grey(backdrop_r: u8) -> u8 {
    ((255u32 + 2 * backdrop_r as u32) / 3) as u8
}

/// The volume/parallax label colour (`Main.cs:52901-52911`):
/// `b = (255 + 2 * tileColor.R) / 3` of the backdrop grey, then the draw-site
/// `R = (255 + b) / 2`; the final
/// `new Color((byte)num88, (byte)num88, (byte)num88, (byte)num87)` repeats
/// `color10.R` for all three channels, so the G/B assignments at
/// `:52903-52904` are dead stores (the parallax twin: `:52978-52992`).
pub fn slider_label_color(backdrop_r: u8) -> [u8; 4] {
    // `byte b = (byte)((255 + Main.tileColor.R * 2) / 3)` (`Main.cs:49599-49600`).
    let b = backdrop_grey(backdrop_r);
    // `color10.R = (byte)((255 + color10.R) / 2)` (`Main.cs:52902`); the
    // G/B twins at `:52903-52904` are overwritten before anything is drawn.
    let r = ((255u32 + b as u32) / 2) as u8;
    [r, r, r, 255]
}

/// One logo layer's tint (`Main.cs:49717-49718`): `color2`/`color3` are the
/// backdrop grey `color = (b, b, b, 255)` (`Main.cs:49599-49600`) multiplied
/// by `LogoA`/`LogoB` as `(byte)((float)(int)color.X * ((float)Logo / 255f))`
/// — the `f32` product is truncated to a byte like the C# cast.
pub fn logo_layer_color(backdrop_r: u8, logo_alpha: u8) -> [f32; 4] {
    let b = backdrop_grey(backdrop_r) as f32;
    let k = logo_alpha as f32 / 255.0;
    let c = (b * k) as u8;
    let a = (255.0f32 * k) as u8;
    color::tint([c, c, c, a])
}

/// `Main.boulderLogo` (`Main.cs:2369`), set by `SetTitle`'s
/// `if (rand.Next(200) == 0) boulderLogo = true` (`Main.cs:6678-6681`, rolled
/// once at boot by `app/loop.rs::window_title`) and by `noTrapsWorld`
/// (`Main.cs:49719-49722`). The C# field is instance state; the port has one
/// window per process, so a process-wide flag mirrors it.
static BOULDER_LOGO: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Record the boot title roll's 1/200 boulder-logo flag (`Main.cs:6678-6681`).
pub fn set_boulder_logo(on: bool) {
    BOULDER_LOGO.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Is the boulder-logo art swap active (`Main.cs:49728-49731`: `Logo5`/`Logo6`
/// instead of `Logo`/`Logo2`)?
pub fn boulder_logo() -> bool {
    BOULDER_LOGO.load(std::sync::atomic::Ordering::Relaxed)
}

/// One menu row's quantised coloured-pass tint and black-shadow alpha
/// (`Main.cs:53075-53106`): the backdrop grey `color = (b, b, b, 255)`
/// (`Main.cs:49599-49600`) is lifted halfway to white per byte
/// (`(255 + b) / 2`), dimmed by the missing alpha from
/// `num104 = (int)(255f * (menuItemScale * 2f - 1f))` and clamped at zero
/// (`:53084-53098`), then the focused row lerps each channel toward
/// `(255, 215, 0)` with the `int` truncation of `:53101-53104`. The alpha byte
/// is `num104` itself (`:53106`), and the four shadow passes carry the same
/// alpha with zero RGB. `heading` is the C# `array[]` forced-255 case
/// (`:53080-53083`).
fn menu_row_tint(
    backdrop_r: u8,
    item_scale: f32,
    heading: bool,
    focused: bool,
) -> ([f32; 4], [f32; 4]) {
    // `int num104 = (int)(255f * (menuItemScale[num102] * 2f - 1f));` (`:53079`);
    // `if (array[num102]) num104 = 255;` (`:53080-53083`).
    let mut num104 = (255.0f32 * (item_scale * 2.0 - 1.0)) as i32;
    if heading {
        num104 = 255;
    }
    // `color12.R = (byte)((255 + color12.R) / 2)` (`:53075-53077`) on the grey
    // backdrop `color`; the three channels start equal.
    let lifted = ((255u32 + backdrop_grey(backdrop_r) as u32) / 2) as i32;
    // `num105 = color12.R - (255 - num104)` clamped below at 0 (`:53084-53098`).
    let dim = (lifted - (255 - num104)).max(0);
    let (mut r, mut g, mut b) = (dim, dim, dim);
    if focused {
        // `float num108 = (float)num104 / 255f;` and the `(int)` casts of
        // `:53101-53104`.
        let num108 = num104 as f32 / 255.0;
        r = (r as f32 * (1.0 - num108) + 255.0 * num108) as i32;
        g = (g as f32 * (1.0 - num108) + 215.0 * num108) as i32;
        b = (b as f32 * (1.0 - num108)) as i32;
    }
    // `new Color((byte)num105, (byte)num106, (byte)num107, (byte)num104)` (`:53106`).
    let alpha = (num104 as u8) as f32 / 255.0;
    (
        [
            (r as u8) as f32 / 255.0,
            (g as u8) as f32 / 255.0,
            (b as u8) as f32 / 255.0,
            alpha,
        ],
        [0.0, 0.0, 0.0, alpha],
    )
}

/// `Main.versionNumber` (`Main.cs:322`): the bottom-left version label drawn by
/// `Main.DrawVersionNumber` (`Main.cs:53476-53513`).
const VERSION_NUMBER: &str = "v1.4.6.2";

/// `Main.DrawMenu`'s `num114` (`Main.cs:53258-53268`): `0` off the title
/// screen or under a `MenuUI` overlay (`menuMode != 0`), `32` on menuMode 0
/// after `DrawSocialMediaButtons` (`num114 += 32f`), and `0` in a drunk world
/// (`!WorldGen.drunkWorldGen && menuMode == 0` gates the strip and the bump).
/// The strip itself is drawn by [`draw_social_media_buttons`]; the vanilla
/// line position is kept (`Main.cs:53511` subtracts `upBump`).
/// `WorldGen.drunkWorldGen`, which suppresses both, is the `Menu::drunk_world`
/// gate in `draw`. `legacy_rows` is false for a non-`menuMode == 0` `MenuUI`
/// state (the achievements overlay, menuMode 888), where C# suppresses both.
fn version_up_bump(page: Page, drunk_world: bool, legacy_rows: bool) -> f32 {
    if legacy_rows && page == Page::Main && !drunk_world {
        32.0
    } else {
        0.0
    }
}

/// `LinkButtonsInitializer.Load` (`LinkButtonsInitializer.cs:13-21`): the title
/// screen's eight social-media buttons — `(tooltip key, URL)` in sheet-column
/// order of `Images/UI/TitleLinkButtons` (8x2 frames).
const TITLE_LINKS: [(&str, &str); 8] = [
    ("TitleLinks.Discord", "https://discord.gg/terraria"),
    ("TitleLinks.Instagram", "https://www.instagram.com/terraria_logic/"),
    ("TitleLinks.Reddit", "https://www.reddit.com/r/Terraria/"),
    ("TitleLinks.Twitter", "https://twitter.com/Terraria_Logic"),
    ("TitleLinks.Bluesky", "https://bsky.app/profile/terraria.org"),
    ("TitleLinks.Forums", "https://forums.terraria.org/index.php"),
    ("TitleLinks.Merch", "https://terraria.org/store"),
    ("TitleLinks.Wiki", "https://terraria.wiki.gg/"),
];

/// `Main.DrawSocialMediaButtons` (`Main.cs:53465-53474`) with
/// `TitleLinkButton.Draw` (`TitleLinkButton.cs:26-51`): the eight link icons
/// centred on `(18 + 30*i, screenHeight - 26 - upBump)` (called with
/// `upBump = 0`, `Main.cs:53261`). `LinkButtonsInitializer.cs:26-40` cuts each
/// frame as `Frame(8, 2, i, row)` with `Width--`/`Height--`: row 0 is the idle
/// frame, row 1 the hovered frame. The hover box is the idle frame's rect
/// `anchor - size/2 .. anchor + size/2` with inclusive edges (`Utils.Between`,
/// `Utils.cs:1798-1805`). The tooltip and click-to-open URL of
/// `TitleLinkButton` are not wired in the legacy menu.
fn draw_social_media_buttons(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    screen_y: f32,
    mouse: Vec2,
) {
    let Some(sheet) = lookups.ui_title_link_buttons.as_ref() else {
        return;
    };
    let fw = sheet.width / 8;
    let fh = sheet.height / 2;
    if fw <= 1 || fh <= 1 {
        return;
    }
    let (w, h) = ((fw - 1) as f32, (fh - 1) as f32);
    for (i, _) in TITLE_LINKS.iter().enumerate() {
        let anchor = [18.0 + 30.0 * i as f32, screen_y - 26.0];
        let (left, top) = (anchor[0] - w * 0.5, anchor[1] - h * 0.5);
        let hovered = mouse.x >= left
            && mouse.x <= left + w
            && mouse.y >= top
            && mouse.y <= top + h;
        let row = if hovered { 1u32 } else { 0u32 };
        let uv = assets::uv_rect(
            sheet,
            lookups.atlas_size,
            (i as u32 * fw) as i32,
            (row * fh) as i32,
            fw - 1,
            fh - 1,
        );
        r.push_ui_sprite([left, top], [w, h], uv, [1.0, 1.0, 1.0, 1.0]);
    }
}

/// `CreditsRollSky.cs:73-77` (`300 * UIScale/Zoom` on the main menu, 300 at
/// 1x) + `CreditsRollComposer.cs:70-73` (`Vector2.UnitY * 80f` when `!inGame`)
/// + `:330` (`anchorOffset.Y -= 40f`): a text line peaks with its CENTRE at
/// y = 300 * UIScale / Zoom + 80 - 40 (340 at the 1x / 1x default).
fn credits_anchor_y(ui_scale: f32, zoom_y: f32) -> f32 {
    300.0 * ui_scale / zoom_y + 80.0 - 40.0
}

/// Top-left y for `push_font_text` of one credits line: `Segments.cs:48-63`
/// puts `position` at `anchor + (0, d * 0.75) + anchorOffset` and draws with
/// `origin = MeasureString * 0.5` at `baseScale = 0.7`, so the line is centred
/// vertically around `position.Y` (`d = peak - t`).
fn credits_line_top(anchor_y: f32, d: f32, line_spacing: f32, scale: f32) -> f32 {
    anchor_y + d * 0.75 - line_spacing * scale * 0.5
}

/// `Segments.cs:62-63` tints for one credits line: every chained `Color * float`
/// truncates all channels to bytes in turn (XNA `Color * float`), so quantise
/// after each multiply. Returns the `(shadow, text)` RGBAs
/// (`color * num6 * num6 * 0.25f * opacity`, `Color.White * num6 * opacity`).
fn credits_tints(rgb: [u8; 4], num6: f32, opacity: f32) -> ([u8; 4], [u8; 4]) {
    // A08-0262 / Segments.cs:62-63.
    let shadow = color::mul(
        color::mul(color::mul(color::mul(rgb, num6), num6), 0.25),
        opacity,
    );
    let text = color::mul(color::mul([255, 255, 255, 255], num6), opacity);
    (shadow, text)
}

/// `CreditsRollComposer.FillSegments` (`CreditsRollComposer.cs:61-165`) for the
/// main menu (`inGame: false`): returns the peak frame of every text line and
/// the roll's `_endTime`. Vanilla opens with `num5 = 180` menu pre-roll frames
/// (`:77-82`), then for every text block adds `PlaySegment_TextRoll`'s
/// `totalTime = lines * 55 - 55` (`:328-340`), a 210-frame gap (`num3`, `:67`),
/// the interleaved scene segment's `totalTime` (`:85` … `:159`) and a second
/// 210-frame gap; Localization -> SpecialThanks has no scene (one 210 gap,
/// `:153-155`), SpecialThanks -> Dedication is `num3 * 2` (`:156`),
/// Dedication -> EndingNotes wraps the Princess scene (`:157-161`), and after
/// EndingNotes come `num6 = 450` plus 10 frames (`:162-163`).
/// The scene sprites/NPCs themselves are not drawn — their
/// `totalTime` stays in the timeline as a placeholder so the text cadence
/// matches C# (documented deviation).
fn credits_timeline(lines: &[pages::CreditsLine]) -> (Vec<f32>, f32) {
    const FRAMES_PER_LINE: f32 = 55.0;
    const GAP: f32 = 210.0; // `num3` (`:67`)
    // `totalTime` (`num - startTime`) of the PlaySegment_* scenes in
    // FillSegments order (`CreditsRollComposer.cs:83-161`).
    const SCENE_TIME: [f32; 14] = [
        597.0,  // Grox_GuideRunningFromZombie (`:1102-1159`)
        1207.0, // Grox_MerchantAndTravelingMerchantTryingToSellJunk (`:990-1100`)
        1032.0, // Grox_DemolitionistAndArmsDealerArguingThenNurseComes (`:1438-1530`)
        487.0,  // TinkererAndMechanic (`:1532-1570`)
        957.0,  // Grox_DryadSayingByeToTavernKeep (`:356-461`)
        787.0,  // Grox_WizardPartyGirlDyeTraderAndPainterPartyWithBunnies (`:1308-1436`)
        380.0,  // ClothierChasingTruffle (`:1572-1620`)
        967.0,  // Grox_AnglerAndPirateTalkAboutFish (`:1239-1306`)
        622.0,  // Grox_ZoologistAndPetsAnnoyGolfer (`:1161-1237`)
        777.0,  // Grox_SkeletonMerchantSearchesThroughBones (`:870-988`)
        792.0,  // DryadTurningToTree (`:774-842`)
        541.0,  // Grox_SteampunkerRepairingCyborg (`:463-563`)
        907.0,  // Grox_SantaAndTaxCollectorThrowingPresents (`:565-642`)
        1147.0, // Grox_WitchDoctorGoingToHisPeople (`:644-767`)
    ];
    // `PrincessAndEveryoneThanksPlayer` (`:167-230`): `totalTime = num5 + 85 + 60`
    // with `num5 = 400 + 240 = 640`.
    const PRINCESS_TIME: f32 = 785.0;
    let mut starts = vec![0.0f32; lines.len()];
    let mut num = 180.0f32; // `num5 = 180` when `!inGame` (`:77-82`)
    let mut i = 0usize;
    let mut end_time = num;
    // A08-0255: `FillSegments` runs one `PlaySegment_TextRoll` per category
    // unconditionally (`:83-161`), so the blocks follow the category order,
    // not a `title` row in the data; an empty category (`array.Length == 0`)
    // still advances `num` by `totalTime = 0 * 55 - 55 = -55` (`:339`).
    for (block, _) in pages::CREDITS_CATEGORY_KEYS.iter().enumerate() {
        let first = i;
        while i < lines.len() && lines[i].category == block {
            i += 1;
        }
        let count = i - first;
        for (k, slot) in starts[first..i].iter_mut().enumerate() {
            *slot = num + k as f32 * FRAMES_PER_LINE;
        }
        // `PlaySegment_TextRoll`: `totalTime = array.Length * 55 - 55` (`:339`).
        num += count as f32 * FRAMES_PER_LINE - FRAMES_PER_LINE;
        match block {
            0..=13 => num += GAP + SCENE_TIME[block] + GAP,
            14 => num += GAP,                       // Localization -> SpecialThanks (`:153-155`)
            15 => num += GAP * 2.0,                 // SpecialThanks -> Dedication (`:156`)
            16 => num += GAP + PRINCESS_TIME + GAP, // Dedication -> EndingNotes (`:157-161`)
            _ => {
                // EndingNotes: `num += num6` (450 when `!inGame`) and
                // `_endTime = num + 10` (`:162-163`).
                num += 450.0;
                end_time = num + 10.0;
            }
        }
    }
    (starts, end_time)
}

pub struct Menu {
    pub page: Page,
    /// The menu was opened **in-world** by the options window's Keybinds row
    /// (`IngameOptions.cs:252-256` → `IngameFancyUI.OpenKeybinds` →
    /// `ManageControlsMenu`): Back/Escape returns to gameplay
    /// (`IngameFancyUI.Close`, `IngameFancyUI.cs:162-188`) instead of walking
    /// the front-end page chain.
    pub in_game_keybinds: bool,
    /// Keyboard cursor (`focusMenu` while the mouse is elsewhere).
    pub selected: usize,
    /// Item under the mouse, if any.
    pub hover: Option<usize>,
    /// `Main.tileColor.R` — the tile light's red byte the frame computed
    /// (`ApplyColorOfTheSkiesToTiles`, `Main.cs:61982`), which `DrawMenu`
    /// folds into the backdrop grey `b = (255 + 2 * R) / 3`
    /// (`Main.cs:49599-49600`). 255 (white) while no world is loaded — the
    /// front end's `Main.tileColor` stock. Set once per drawn frame from
    /// `app/frame/draw.rs` before [`Menu::draw`].
    pub backdrop_r: u8,
    /// `Main.dayTime` (`Main.cs:1276`; boot seed `true`):
    /// the day arm of the logo crossfade (`Main.cs:49738`). C# flips it on the
    /// fast menu clock (`Main.cs:20243-20273`); `app/frame/draw.rs` mirrors the
    /// backdrop world's `world.day_time` here before [`Menu::draw`]. `true` is
    /// the static default.
    pub day_time: bool,
    /// `WorldGen.remixWorldGen` (`Main.cs:49601`, `:49738`): the remix logo
    /// spin and the disabled day arm of the crossfade. Generation-only in C#
    /// (`WorldGen.cs:11129` clears it), so `app/frame/draw.rs` feeds `false`
    /// at draw time (A07-0148).
    pub remix_world: bool,
    /// `WorldGen.drunkWorldGen` (`Main.cs:49646`, `:53264`): the drunk logo
    /// shrink and the suppressed version label. Generation-only in C#
    /// (`WorldGen.cs:11123`), so `app/frame/draw.rs` feeds `false` at draw
    /// time (A07-0148).
    pub drunk_world: bool,
    /// `WorldGen.notTheBees` (`Main.cs:49646`): suppresses the drunk logo
    /// branch. Generation-only in C# (`WorldGen.cs:11124`), so
    /// `app/frame/draw.rs` feeds `false` at draw time (A07-0148).
    pub not_the_bees: bool,
    /// True once the player used the mouse or the arrow keys: until then no row is
    /// focused, which is how `Main.DrawMenu` starts (every item at 0.8).
    focus_keyboard: bool,
    /// A08-0077: the current row was chosen with the arrow keys (keyboard
    /// play), not by the mouse hover. Only then may `Enter` activate a
    /// non-input row — C# `selectedMenu` is click-only (`Main.cs:53185-53188`)
    /// and `inputTextEnter` is read only in the input modes.
    keyboard_selected: bool,
    /// `Main.changeTheTitle` (`Main.cs:49866`/`:49832`): a language pick asks
    /// the App to re-roll `SetTitle()` (`:17171-17175` -> `:6675-6681`) in the
    /// new language; `apply_menu_action` drains it (A08-0247).
    pub change_title: bool,
    item_scale: [f32; MAX_ITEMS],
    /// Screen-space boxes of the last frame, for hit-testing.
    boxes: Vec<[f32; 4]>,
    /// `Main.getIP` (`Main.cs:2133`): the menuMode 13 input string. The static
    /// initializer seeds it from `Main.defaultIP`, which is `""`
    /// (`Main.cs:752`).
    pub get_ip: String,
    /// `Main.getPort` (`Main.cs:2135`): the menuMode 131 input string, seeded
    /// from `Netplay.ListenPort` — `7777` in the static ctor
    /// (`Netplay.cs:863`).
    pub get_port: String,
    /// `Netplay.ServerPassword` (`Netplay.cs:858`): the menuMode 30 input
    /// string. Vanilla shares one string with 31; the port splits them so a
    /// host password never leaks into a join.
    pub server_password: String,
    /// The menuMode 31 input string — vanilla reuses `Netplay.ServerPassword`
    /// (cleared on entry by the password demand, `MessageBuffer.cs:2212`); the
    /// port keeps a separate string (plan Task 6).
    pub join_password: String,
    /// `Main.textBlinkerCount` (`Main.cs:2469`): frames since the input cursor
    /// last toggled. Advanced once per drawn frame on the input screens.
    pub blink_timer: u32,
    /// `Main.textBlinkerState` (`Main.cs:2471`): `1` draws the `|` cursor and
    /// nudges the row one pixel right (`array5[1] = 1`).
    pub blink_on: bool,
    /// `Main.MenuServerMode & ServerMode.Lobby` (`Main.cs:50071-50153`; the
    /// static itself is `:1462`, `ServerMode.Lobby | ServerMode.FriendsCanJoin`)
    /// — menu state of the menuMode 889 screen, not a `config.json` setting.
    /// Seeded `true` like the C# static's Lobby bit (AUDIT 3 c0754).
    pub server_lobby: bool,
    /// `Main.MenuServerMode & ServerMode.FriendsCanJoin` (`Main.cs:50097`,
    /// `:50133-50136`): toggled by row 2 of menuMode 889. Seeded `true` from
    /// the `:1462` default `Lobby | FriendsCanJoin`.
    pub server_friends_can_join: bool,
    /// `Main.MenuServerMode & ServerMode.FriendsOfFriends` (`Main.cs:50100`,
    /// `:50137-50140`): toggled by row 3 of menuMode 889. Seeded `false`
    /// (`Main.cs:1462` does not set it).
    pub server_friends_of_friends: bool,
    pub error: Option<String>,
    pub connecting: bool,
    /// W4-g22 DOC-SWEEP — the failed world's path, parked by the load
    /// failure (`Main.worldPathName` at `WorldGen.playWorldCallBack`'s
    /// 200/201 hop, `WorldGen.cs:6728-6737`); the Load Backup row's
    /// `.bad`/`.bak` moves read it (`Main.cs:48841-48842`).
    pub load_failed_path: Option<std::path::PathBuf>,
    pub name: String,
    /// The confirm pages' target: the parked player/world name on 5/9
    /// (`Main.PlayerList[Main.selectedPlayer].Player.name` /
    /// `Main.WorldList[Main.selectedWorld].Name`, `Main.cs:49421`/`:49675`),
    /// and the discard draft's `Some(name)` / `None` pair on 40
    /// (`Main.PendingPlayer.name`'s `IsNullOrEmpty` branch, `:49441-49448`).
    pub confirm_name: Option<String>,
    /// `Main.selectedPlayer`/`Main.selectedWorld` (`Main.cs:2263`/`:2265`):
    /// the list index the confirm's Yes erases, parked by the card's
    /// `DeleteButtonClick` (`UICharacterListItem.cs:246-249` /
    /// `UIWorldListItem.cs:350-353`) before the mode opens.
    pub confirm_index: usize,
    /// `Main.statusText` (`Main.cs:1254`): the connecting overlay's status row
    /// (`Net.ConnectingTo(getIP)` / `Lang.menu[8]`, filled by the menu actions).
    pub status: Option<String>,
    /// The settings screens edit this; `App` copies it when the menu closes.
    pub settings: Settings,
    /// `Main.mouseX/mouseY` at draw time: the pointer (the `TR_MOUSE` pin when
    /// one is set), kept current by [`Menu::update_hover`] and refreshed from
    /// the live pointer at every [`Menu::draw`] (`set_frame_pointer`) so the
    /// value bars draw and drag in the same pass as the original.
    pub mouse: Vec2,
    /// `Main.mouseLeft` (`Main.cs:51101`): the real left button, set by `App`
    /// on the mouse-input events while the menu is open.
    pub mouse_down: bool,
    /// `IngameOptions.rightLock` (`Main.cs:51527-51572`): the sticky value-bar
    /// grab — 0 music, 1 sound, 2 ambient, 3 parallax (`rightLock` 3/2/4 and
    /// the parallax block's 2). Cleared on release and on page changes.
    pub bar_grab: Option<u8>,
    /// Whether the current value-bar grab is a real press-drag (`mouse_down`
    /// holds a bar): set only while the button is down, cleared on release.
    /// Hover re-latches `bar_grab` every frame (`Main.cs:52955-52958`), so
    /// this gate keeps `config.json` writes to once per drag on release.
    bar_dragging: bool,
    /// `IngameOptions.rightHover` (`Main.cs:51527-51528`): the persistent
    /// static the volume block captures at its head, resets to -1 and lets
    /// the bars re-fill (port ids 0/1/2, parallax 3). W4-g23: the `:51573`
    /// hover-change tick reads the before/after edge. Like the C# static it
    /// survives page changes (the parallax block fills it but never ticks).
    bar_right_hover: i32,
    /// `Main.grabColorSlider` (`Main.cs:51104-51115`): the sticky HSL grab —
    /// 1 hue, 2 sat, 3 lum, 4 alpha; 0 when idle. Reset whenever the menu is
    /// not on a colour screen.
    pub color_grab: u8,
    /// `Main.blockMouse` for the colour screens (`Main.cs:52454-52460`,
    /// `:52491-52495`): armed on every `menuMode` change ([`Menu::nav_to`]) and
    /// cleared when `!mouse_left` inside the colour block, so the press that
    /// opens a colour screen cannot also grab a slider until it is released.
    pub color_block_mouse: bool,
    /// `Main.hBar`/`sBar`/`lBar`/`aBar` (`Main.cs:51104-51137`): the HSL bar
    /// values, `-1.0` meaning "unseeded" until the first slider frame seeds
    /// them from `rgbToHsl(selColor)`.
    pub hsl_bars: sliders::HslBars,
    /// `Main.selColor` (`Main.cs:2617` / `:50255` / `:50266` / `:51279-51284`):
    /// the live edit colour of the 25/252 screens. Seeded `Color.White`
    /// (`Main.cs:2617`), i.e. `[255, 255, 255, 255]`.
    pub sel_color: [u8; 4],
    /// `Main.focusColor` (`Main.cs:2619`): the HSL block's focus id — 1 hue,
    /// 2 sat, 3 lum, 4 alpha, 0 none. The W4-g23 wiring reads the change edge
    /// for the `:51274-51277` tick (`main_sounds_batch3::color_focus_tick`).
    /// The vanilla static is never reset off-screen; the port mirrors that.
    pub focus_color: i32,
    /// The chrome-pass cue queue (W4-g23): legacy ids the draw-time passes
    /// recorded (`:51276` colour-focus tick, `:51575` volume-bar hover tick),
    /// drained by the frame loop after `Menu::draw` — the C# plays them
    /// inline inside `DrawMenu`, the port's draw half cannot borrow `Audio`.
    /// **Union contract (W4-g22 ∪ W4-g23)**: this queue carries DRAW-TIME
    /// chrome cues only (the C# plays them inside the per-frame `DrawMenu`
    /// slider blocks, once per frame); every ACTIVATION cue (row clicks,
    /// keys, text edits — the C# `selectedMenu` arms) rides
    /// [`Self::pending_cue`], the single-slot take-once queue g22 landed.
    /// The two never overlap: an activation frame drains `pending_cue` in
    /// the event loop BEFORE the draw, the chrome queue drains after the
    /// draw — the same statement order the C# plays them in.
    pending_ticks: Vec<u32>,
    /// `Main.setKey` (`Main.cs:50408-50410` / `:50523-50526`): the bind row
    /// being rebound on the menuMode 27/272727 lists — the row shows `"_"`
    /// and the next key press fills it ([`Menu::key`]); `None` when idle.
    pub set_key: Option<usize>,
    /// `Main.cUp..cMount` (`Main.cs:1979-2005`): the 14 gameplay binds of the
    /// menuMode 27 list, defaulted from the static seed (`:67163-67176`).
    /// Vanilla saves them in the player file, not `config.json`, so the port
    /// keeps them session-only.
    pub keybinds: [String; 14],
    /// `Main.cMapStyle..cMapAlphaDown` (`Main.cs:2051-2061`): the 6 map binds
    /// of the menuMode 272727 list, seeded at `:67190-67195`. Session-only.
    pub map_binds: [String; 6],
    /// `Main.screenWidth`/`screenHeight`, refreshed every [`Menu::draw`] — the
    /// menuMode 111 row prints the pending resolution, which vanilla keeps at
    /// the current window size (`Main.cs:66399-66400`). The default is the
    /// port's 1600×900 reference frame (`Main.cs:67078-67079` seeds vanilla's
    /// own 800×600 static before `Initialize` overwrites it).
    pub screen_size: Vec2,
    /// `Main.PendingResolutionWidth/Height`, `Main.PendingBorderlessState` and
    /// `graphics.IsFullScreen` (`Main.cs:1901-1905`) — the shared
    /// `ui::ingame_options::DisplayState` the front-end menuMode 111 rows
    /// read. The App seeds it from the live window on entering
    /// [`Page::Resolution`] (`ui::ingame_options::sync_display`) and mirrors
    /// each row's edit back into it, so the legacy menu and the in-game Video
    /// page drive one implementation.
    pub display: crate::ui::ingame_options::DisplayState,
    /// Whether [`Self::display`] was seeded from the live window on this visit
    /// to [`Page::Resolution`] (the App's `sync_menu_display` latch: one
    /// `sync_display` on entry, none between the rows so the pending edit
    /// survives until Apply/Back).
    pub display_synced: bool,
    /// "Not ported yet" notice for the vanilla screens we do not have.
    pub hint: Option<String>,
    /// W4-g22 — the per-site cue the last activation/text edit asked for
    /// (`Main.DrawMenu`'s inline `SoundEngine.PlaySound` calls, the g22
    /// window `Main.cs:48489-49727`). The menu is pure state; the App drains
    /// this after `click`/`key`/`character` and plays it through `Audio`,
    /// REPLACING the old blanket `Menu_Tick` on every non-`None` action
    /// (the C# plays 10 on nav-forward, 11 on back, 12 on toggles — never a
    /// uniform tick). `None` means the activation drew no cue (the C# arm
    /// has no `PlaySound`, e.g. the Quit row `:48975-48978`).
    /// W4-g23 union: the g23 window's activation sites (`:49734-51052`, the
    /// 75-row census replay + the `:52059`/`:51952` submit/cancel arms) ride
    /// THIS queue too — one activation drain; the draw-time chrome ticks
    /// stay on [`Self::pending_ticks`] (see its union-contract note).
    pub pending_cue: Option<&'static str>,
    /// The credits page's rolling author list (`CreditsRollComposer`'s
    /// `LocalizedTextSegment`s) — `None` until the first drawn frame on
    /// [`Page::Credits`]. menuMode 3000's `DrawMenu` arm itself carries only
    /// the Back row (`Main.cs:51058-51070`); the names are the separate
    /// `SkyManager.Activate("CreditsRoll")` cinematic, which the port renders
    /// as this page body.
    credits: Option<Vec<pages::CreditsLine>>,
    /// C0768 — `header` flags of the rows the last drawn frame built, keyed by
    /// the `(page, connecting)` they came from, so [`Menu::update_hover`] does
    /// not rebuild the localized row list on every pointer move.
    row_headers: Vec<bool>,
    row_headers_key: Option<(Page, bool)>,
    /// C0772 — `CreditsRollComposer.FillSegments`' cached per-line peaks and
    /// `_endTime` computed once when [`Menu::credits`] is built (vanilla keeps
    /// them in the segment list and `_endTime` instead of recomputing).
    credits_starts: Vec<f32>,
    credits_end_time: f32,
    /// The credits roll's upward scroll in pixels (vanilla `_currentTime *
    /// 0.75`: `Segments.cs:48-49`). Restarts only from a fully faded-out state
    /// (`CreditsRollSky.Activate`'s `if (_opacity == 0f)`).
    credits_scroll: f32,
    /// `CreditsRollSky._opacity` (`CreditsRollSky.cs:41-47`): on the main menu
    /// it ramps `1/15` per frame toward 1 while `_wantsToBeSeen` and toward 0
    /// after deactivation, multiplying every segment's alpha through
    /// `GameAnimationSegment.DisplayOpacity` (`Segments.cs:62-63`).
    credits_opacity: f32,
    /// A08-0083 — `CreditsRollSky._isActive` (`CreditsRollSky.cs:22`): the sky
    /// updates and draws every frame while active, including the off-page
    /// fade-out after leaving `menuMode 3000` (`:48-65`).
    credits_active: bool,
    /// A08-0083 — `CreditsRollSky._wantsToBeSeen` (`CreditsRollSky.cs:24`):
    /// set by `Activate` (`:110-119`), cleared by `Deactivate` (`:53-65`,
    /// `:132-135`).
    credits_wants: bool,
    /// Write `config.json` on every toggle (off in unit tests).
    persist: bool,
    time: f32,
    logo_scale: f32,
    logo_dir: f32,
    logo_speed: f32,
    logo_rot: f32,
    rot_dir: f32,
    rot_speed: f32,
    /// `Main.LogoA` / `Main.LogoB` (`Main.cs:1248-1250`): the day/night logo
    /// crossfade alphas, seeded 255/0 and stepped ±2 per drawn frame
    /// (`Main.cs:49738-49764`).
    logo_a: u8,
    logo_b: u8,
    /// `Main.LogoT` (`Main.cs:1252`, `:49762`): latched once `LogoA` hits the
    /// night floor.
    pub logo_t: bool,
}

impl Menu {
    /// `settings` is the app's working clone of the master `App.settings` (the
    /// app reads `config.json` once at startup and hands the clone in), so the
    /// menu edits the same values `close_menu`/`park_menu` copy back.
    pub fn new(settings: Settings, name: String) -> Self {
        // The persisted bind table, taken before `settings` moves into the
        // struct (see the field initialisers).
        let seed_binds = settings.keybinds.clone();
        let seed_map_binds = settings.map_binds.clone();
        // `Main.LoadSettings`'s display block (`Main.cs:4292-4320`) seeds the
        // pending resolution/borderless state; the App refreshes it from the
        // live window when `Page::Resolution` opens (`sync_display`).
        let display = crate::ui::ingame_options::DisplayState::from_settings(&settings);
        let mut me = Self {
            page: Page::Main,
            in_game_keybinds: false,
            selected: 0,
            hover: None,
            backdrop_r: 255,
            day_time: true,
            remix_world: false,
            drunk_world: false,
            not_the_bees: false,
            focus_keyboard: false,
            keyboard_selected: false,
            change_title: false,
            item_scale: [0.8; MAX_ITEMS],
            boxes: Vec::new(),
            get_ip: String::new(), // `Main.getIP = Main.defaultIP` (`Main.cs:2133`; `defaultIP = ""` at `:752`)
            get_port: "7777".into(), // `Main.getPort = Convert.ToString(Netplay.ListenPort)` (`:2135`; `Netplay.cs:863`)
            server_password: String::new(), // `Netplay.ServerPassword = ""` (`Netplay.cs:858`)
            join_password: String::new(),
            blink_timer: 0,
            blink_on: false,
            server_lobby: true, // `Main.cs:1462`: Lobby | FriendsCanJoin
            server_friends_can_join: true,
            server_friends_of_friends: false,
            error: None,
            connecting: false,
            load_failed_path: None,
            name,
            confirm_name: None,
            confirm_index: 0,
            status: None,
            settings,
            mouse: Vec2::ZERO,
            mouse_down: false,
            bar_grab: None,
            bar_dragging: false,
            bar_right_hover: -1, // `IngameOptions.rightHover` (`IngameOptions.cs:32`, -1)
            color_grab: 0,
            color_block_mouse: false,
            hsl_bars: sliders::HslBars { h: -1.0, s: -1.0, l: -1.0, a: -1.0 },
            sel_color: [255, 255, 255, 255], // `Main.cs:2617`: `selColor = Color.White`
            focus_color: 0, // `Main.focusColor` (`Main.cs:2619`, static default 0)
            pending_ticks: Vec::new(),
            set_key: None,
            // Seeded from the persisted table (`Main.LoadSettings`'s `Key*`
            // reads, `Main.cs:4616+`, `:4860-4879`) so the settings screen shows what the
            // input pass actually uses; `close_menu`/`park_menu` copy the edits
            // back.
            keybinds: seed_binds,
            map_binds: seed_map_binds,
            screen_size: Vec2::new(1600.0, 900.0),
            display,
            display_synced: false,
            hint: None,
            pending_cue: None,
            credits: None,
            row_headers: Vec::new(),
            row_headers_key: None,
            credits_starts: Vec::new(),
            credits_end_time: 0.0,
            credits_scroll: 0.0,
            credits_opacity: 0.0,
            credits_active: false,
            credits_wants: false,
            persist: true,
            time: 0.0,
            // `Main.cs:2425-2433`: the instance defaults are scale 1.0,
            // rotation direction -1, both speeds 1 (no grow-in).
            logo_scale: 1.0,
            logo_dir: 1.0,
            logo_speed: 1.0,
            logo_rot: 0.0,
            rot_dir: -1.0,
            rot_speed: 1.0,
            logo_a: 255,
            logo_b: 0,
            logo_t: false,
        };
        // `TR_PAGE=settings|general|interface|video|multiplayer` or the numeric
        // `menuMode` names: open a screen directly so the layout can be
        // screenshotted deterministically.
        if let Some(index) = crate::env::menu_focus() {
            me.selected = index;
            me.focus_keyboard = true;
        }
        if let Some(page) = crate::env::menu_page() {
            if let Some(p) = Self::page_from_name(&page) {
                me.page = p;
            }
        }
        me
    }

    /// The `TR_PAGE` name → page table: the word aliases plus the numeric
    /// `menuMode` names of every P5 screen, so each one can be screenshotted as
    /// `TR_PAGE=<menuMode>` while its rows land (plan Task 1). Unknown names
    /// leave the page untouched (the main menu).
    fn page_from_name(name: &str) -> Option<Page> {
        Some(match name.to_ascii_lowercase().as_str() {
            "settings" => Page::Settings,
            "general" => Page::General,
            "interface" => Page::Interface,
            "video" => Page::Video,
            "multiplayer" => Page::Multiplayer,
            "26" => Page::Volume,
            "28" => Page::Parallax,
            "1125" => Page::Cursor,
            "25" => Page::CursorColor,
            "252" => Page::BorderColor,
            "111" => Page::Resolution,
            "2008" => Page::Effects,
            "1213" => Page::Language,
            "1212" => Page::LanguageInitial,
            "1127" => Page::Controls,
            "27" => Page::Keybindings,
            "272727" => Page::MapKeys,
            // DEVIATION (AUDIT 3 c0753): the alias names the lobby stand-in so
            // the substituted Join page remains screenshot-able; the main-menu
            // mode-12 click redirects to the character select
            // (`Main.cs:52047-52054`, `actions.rs` `Act::Nav` intercept).
            "12" => Page::Multiplayer,
            "13" => Page::JoinIp,
            "131" => Page::JoinPort,
            "30" => Page::HostPassword,
            "31" => Page::JoinPassword,
            "889" => Page::ServerSettings,
            // W4-g22 DOC-SWEEP — the load-failure pages, screenshotable.
            "200" => Page::LoadFailedBackup,
            "201" => Page::LoadFailedNoBackup,
            // A08-0257 — the P6 legacy modes' numeric names (`Main.cs:50766`
            // mode 5, `:50806` mode 40, `:51039` mode 9, `:51058` mode 3000).
            "5" => Page::ConfirmDeletePlayer,
            "9" => Page::ConfirmDeleteWorld,
            "40" => Page::ConfirmDiscard,
            "3000" => Page::Credits,
            _ => return None,
        })
    }

    // The P6 legacy-mode entries (plan Task 5). Each builds a fresh `Menu`
    // parked on its page; the App supplies the confirm target's name/index the
    // way `Main.selectedPlayer`/`selectedWorld` are parked before the mode
    // opens (`UICharacterListItem.cs:246-249` / `UIWorldListItem.cs:350-353`).
    // The working settings ride along so the hop's `park_menu` sync keeps the
    // app's copy (`close_menu`/`park_menu` copy them back and re-apply).

    /// menuMode 5 (`Main.cs:50766-50785`): the `Delete {name}?` confirm.
    pub fn open_confirm_delete_player(settings: Settings, name: String) -> Self {
        let mut me = Self::new(settings, String::new());
        me.page = Page::ConfirmDeletePlayer;
        me.confirm_name = Some(name);
        me
    }

    /// menuMode 9 (`Main.cs:51039-51057`): the `Delete {world}?` confirm.
    pub fn open_confirm_delete_world(settings: Settings, name: String) -> Self {
        let mut me = Self::new(settings, String::new());
        me.page = Page::ConfirmDeleteWorld;
        me.confirm_name = Some(name);
        me
    }

    /// menuMode 40 (`Main.cs:50806-50833`): `Discard your new player?` while
    /// the draft has no name, `Discard {name}?` otherwise
    /// (`Main.PendingPlayer.name`'s `IsNullOrEmpty` branch, `:50808-50815`).
    pub fn open_confirm_discard(settings: Settings, name: Option<String>) -> Self {
        let mut me = Self::new(settings, String::new());
        me.page = Page::ConfirmDiscard;
        me.confirm_name = name;
        me
    }

    /// menuMode 3000 (`Main.cs:51058-51070`): the credits' single Back row at
    /// `num2 = 500`. The `SkyManager.Activate("CreditsRoll")` cinematic that
    /// vanilla runs alongside (`Main.cs:48967-48969`'s entry) is drawn by
    /// [`Menu::draw_credits`] as the unclipped text roll over the world
    /// backdrop; the composer's scene sprites/NPCs remain unported.
    pub fn open_credits(settings: Settings) -> Self {
        let mut me = Self::new(settings, String::new());
        me.page = Page::Credits;
        me.activate_credits();
        me
    }

    /// W4-g22 DOC-SWEEP — menuModes 200/201 (`Main.cs:50172-50225`): the
    /// world-load failure page, opened by the swap's Err arm the way
    /// `WorldGen.playWorldCallBack` sets `menuMode` after the double
    /// `LoadWorld` retry fails (`WorldGen.cs:6711-6737`). `has_backup` is
    /// the `.bak` probe (`WorldGen.worldBackup`, `:6718-6725`); the path
    /// parks for the Load Backup row's file moves.
    pub fn open_load_failed(settings: Settings, path: std::path::PathBuf, has_backup: bool) -> Self {
        let mut me = Self::new(settings, String::new());
        me.page = if has_backup { Page::LoadFailedBackup } else { Page::LoadFailedNoBackup };
        me.load_failed_path = Some(path);
        me
    }


    /// Text typed into the input screens' single row — `Main.GetInputText`
    /// runs once per frame on 13/131/30/31 (`Main.cs:52114`, `:52277`,
    /// `:50017`, `:49894`); backspace and the Ctrl/Shift clipboard chords land
    /// in [`Menu::key`]/[`Menu::key_with_modifiers`]. Like `GetInputText`
    /// (`Main.cs:20359-20362`) only codes `>= 32 && != 127` append; control
    /// characters are dropped here (AUDIT 4 c6568).
    pub fn character(&mut self, c: char) {
        if self.connecting || (c as u32) < 32 || c == '\u{7f}' {
            return;
        }
        let target = match self.page {
            Page::JoinIp => &mut self.get_ip,
            Page::JoinPort => &mut self.get_port,
            Page::HostPassword => &mut self.server_password,
            Page::JoinPassword => &mut self.join_password,
            _ => return,
        };
        target.push(c);
        // W4-g22 — `Main.GetInputText` runs once per frame and the screen
        // plays 12 iff the string CHANGED (`Main.cs:52115-52118` for 13,
        // `:52278-52281` for 131, `:49895-49898` for 31, `:50018-50021`
        // for 30). An appended char always changes it.
        self.pending_cue = Some("Menu_Tick");
    }

    /// True while the legacy menu is on one of the four `Main.GetInputText`
    /// pages (`Main.cs:52114`, `:52277`, `:50017`, `:49894`): the search-bar /
    /// menu per-frame Backspace poll (`text_field_tick`) owns the field then.
    pub fn editing_text(&self) -> bool {
        !self.connecting
            && matches!(
                self.page,
                Page::JoinIp | Page::JoinPort | Page::HostPassword | Page::JoinPassword
            )
    }

    /// The first focusable row — headers are drawn only (`array[i] = true`,
    /// `Main.cs:53176-53180`) and the C# navigator never lands on them
    /// (`GamepadMainMenuHandler.MenuItemPositions` skips `array`/`array2`,
    /// `:53162-53164`). A page whose row 0 is a title (`Page::Effects`) opens
    /// on its first toggle instead of highlighting the header.
    ///
    /// A08-0079 (documented deviation): the C# navigator's chain also contains
    /// the value-bar and HSL-slider positions (`Main.cs:52920-52944`,
    /// `:53020`, `:52546`-`:52658`) and `GamepadMainMenuHandler.Update` drops
    /// the empty row 0 on menuMode 26/28 (`GamepadMainMenuHandler.cs:46-62`).
    /// The legacy port walks the text rows only; the bars are pointer-only.
    pub(super) fn first_selectable(&self) -> usize {
        self.items()
            .iter()
            .position(|item| !item.header)
            .unwrap_or(0)
    }

    /// The next focusable row in `delta` direction, skipping headers like
    /// the C# navigator. The main-menu link chain does not wrap: the first
    /// row has `Up = -1`, the last row `Down = -2`
    /// (`GamepadMainMenuHandler.cs:80-93`), and page 1000 registers no
    /// `ReachEndEvent`, so focus stays on `from` at either end
    /// (`UILinkPage.cs:131-149`; AUDIT 4 c6702). See [`Self::first_selectable`]
    /// for the A08-0079 slider-position deviation.
    pub(super) fn next_selectable(&self, from: usize, delta: i32) -> usize {
        let items = self.items();
        let count = items.len();
        if count == 0 || delta == 0 {
            return from;
        }
        let mut i = from as i32;
        for _ in 0..count {
            i += delta;
            if i < 0 || i >= count as i32 {
                return from;
            }
            if !items[i as usize].header {
                return i as usize;
            }
        }
        from
    }

    /// Hit-tests the boxes recorded by the last [`Menu::draw`]. The position is
    /// also what the value bars read at draw time (`Main.mouseX/mouseY`).
    pub fn update_hover(&mut self, pos: Vec2) {
        self.mouse = pos;
        // `Main.cs:53175`/`:53200` assign `focusMenu = num102` inside the
        // ascending row loop without breaking, so when hit boxes overlap the
        // highest index wins — take the last match, not the first (the
        // 32.5 px rows on a 26 px pitch have a ~6.5 px overlap band).
        self.hover = self.boxes.iter().rposition(|b| {
            // `Main.cs:53171`/`:53196` test the edges by hand and strictly:
            // `mouseX > ...` / `mouseY > ...` (the left/top pixel is NOT a
            // hit, unlike `Rectangle.Contains`).
            pos.x > b[0] && pos.x < b[0] + b[2] && pos.y > b[1] && pos.y < b[1] + b[3]
        });
        // Heading rows are drawn but not clickable: the C# hit-test answers
        // `focusMenu = -1` for them (`Main.cs:53176-53180`), so a pointer over
        // a title neither highlights it nor moves the cursor. A08-0080 — an
        // index past this page's row list (the boxes still belong to the
        // PREVIOUS page until the next draw rebuilds them) is a miss too: the
        // C# hit test only ever sees the current frame's rows.
        if let Some(i) = self.hover {
            // C0768 — the last drawn frame's row headers answer the hit test;
            // only a stale/missing cache (e.g. before the first draw) falls
            // back to building the rows.
            let cached = if self.row_headers_key == Some((self.page, self.connecting)) {
                self.row_headers.get(i).copied()
            } else {
                None
            };
            let is_header = match cached {
                Some(header) => header,
                None => self
                    .items()
                    .get(i)
                    .map_or(true, |item| item.header),
            };
            if is_header {
                self.hover = None;
            } else {
                self.selected = i;
                self.focus_keyboard = true;
                self.keyboard_selected = false; // pointer pick, not arrow keys (A08-0077)
                // A08-0081 — `Main.setKey = selectedMenu`
                // (`Main.cs:51913-51916`/`:51820-51823`) reads the
                // CLICKED row (`selectedMenu`, `:53185-53188`), not the
                // hovered one; the capture retarget lives in `activate`'s
                // `Act::BindKey` arm, never on pointer motion.
            }
        }
        // `focusMenu = -1` is re-derived from the pointer every `DrawMenu`
        // (`Main.cs:52479`): with no selectable row under the mouse the latch
        // must not keep the last row focused (arrow keys re-arm it).
        if self.hover.is_none() {
            self.focus_keyboard = false;
            self.keyboard_selected = false; // pointer moved off the rows (A08-0077)
        }
    }

    /// `Main.mouseX/mouseY` for the current drawn frame: `PlayerInput.SetZoom_UI`
    /// re-reads the live pointer every frame (`PlayerInput.cs:2557`/`:2583`), so
    /// `DrawMenu`'s hit test (`Main.cs:53171`) sees the current pointer even
    /// when no `CursorMoved` arrived since the menu opened or the layout
    /// changed (A08-0082). [`Menu::draw`] calls this at its head.
    fn set_frame_pointer(&mut self, pos: Vec2) {
        self.mouse = pos;
    }

    /// Re-derives [`Menu::hover`] from the stored pointer against the boxes
    /// the last draw pass built (`Main.cs:52479` re-runs the row hit test from
    /// `mouseX`/`mouseY` every `DrawMenu`). Unlike [`Menu::update_hover`] it
    /// does not clear `focus_keyboard` when the pointer is over empty space,
    /// so arrow-key focus survives a resting pointer (AUDIT 4 c6536).
    /// C0768 — takes the frame's already-built rows so the draw path does not
    /// rebuild the localized `items()` list a second time.
    fn refresh_hover_from_mouse(&mut self, items: &[Item]) {
        // A08-0259 / A08-0260 — `Main.cs:52453` (`num50 = focusMenu`) before
        // the hit test overwrites it: the focus the previous DrawMenu left.
        let focus_before = self
            .hover
            .or(if self.focus_keyboard { Some(self.selected) } else { None });
        let had_hover = self.hover.is_some();
        self.hover = self.boxes.iter().rposition(|b| {
            self.mouse.x > b[0]
                && self.mouse.x < b[0] + b[2]
                && self.mouse.y > b[1]
                && self.mouse.y < b[1] + b[3]
        });
        if let Some(i) = self.hover {
            if items.get(i).map_or(true, |item| item.header) {
                self.hover = None;
            } else {
                self.selected = i;
                self.keyboard_selected = false; // pointer pick (A08-0077)
            }
        }
        if self.hover.is_none() {
            // A08-0258 — a mouse-hovered row whose layout moved away under a
            // resting pointer loses its focus like C#'s `focusMenu = -1`
            // re-derivation (`Main.cs:52477-52479`); keep arrow-key focus
            // alive (AUDIT 4 c6536).
            if had_hover && !self.keyboard_selected {
                self.focus_keyboard = false;
            }
        } else if self.hover != focus_before {
            // A08-0259 / A08-0260 — DrawMenu's `flag10` tick 12 when the hit
            // test changes `focusMenu` (`Main.cs:53219-53222`).
            self.pending_ticks.push(12);
        }
    }

    /// The C# `array2[]` rows that keep the dim `menuItemScale` alpha (they are
    /// not the forced-255 `array[]` titles): the disabled Accept rows of the
    /// IP/port screens (`Main.cs:50815-50817`, `:50904-50923`). Every other
    /// `Item::heading` row is a C# `array[]` row.
    fn is_array2_row(page: Page, index: usize) -> bool {
        matches!((page, index), (Page::JoinIp, 9) | (Page::JoinPort, 2))
    }

    /// W4-g23 — drains the chrome-pass cue queue ([`Self::pending_ticks`]):
    /// the legacy ids the draw-time colour/volume passes recorded this frame,
    /// in C# statement order (the colour block runs before the volume block).
    /// The frame loop plays each through `Audio` after `Menu::draw` returns.
    pub fn take_pending_ticks(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.pending_ticks)
    }

    /// Left click on the hovered row.
    pub fn click(&mut self) -> Action {
        match self.hover {
            Some(i) => self.activate(i),
            None => Action::None,
        }
    }

    /// W4-g22 — drains the per-site cue the last activation/text edit queued
    /// (`Main.DrawMenu`'s inline `PlaySound` arms). The App calls this after
    /// `click`/`key`/`character` and plays the result; the old blanket
    /// `Menu_Tick` on every non-`None` action is gone (the C# plays 10/11/12
    /// per site, never a uniform tick).
    pub fn take_cue(&mut self) -> Option<&'static str> {
        self.pending_cue.take()
    }

    fn step_animation(&mut self, dt: f32) {
        // C0769 — the logo scale/rotation easing is literal per-frame in C#
        // (`Main.cs:49601-49706`: `logoScaleSpeed++`, `logoRotationSpeed++`,
        // no dt); only `self.time` below is a wall-clock timer.
        self.time += dt;

        if self.remix_world {
            // `Main.cs:49601-49645`: the Remix world spins the logo around
            // (rotation anchored near pi) and eases the scale 0.9..1.0.
            self.logo_rot += self.rot_speed * 4.0e-5;
            if self.logo_rot < 3.04 {
                self.logo_rot += self.rot_speed * 0.0016;
                if self.rot_speed < 0.0 {
                    self.rot_speed = 0.0;
                }
            }
            if self.logo_rot > 3.22 {
                self.rot_dir = -1.0;
            } else if self.logo_rot < 3.06 {
                self.rot_dir = 1.0;
            }
            if self.rot_speed < 20.0 && self.rot_dir == 1.0 {
                self.rot_speed += 1.0;
            } else if self.rot_speed > -20.0 && self.rot_dir == -1.0 {
                self.rot_speed -= 1.0;
            }
            self.logo_scale += self.logo_speed * 9.0e-5;
            if self.logo_scale > 1.0 {
                self.logo_dir = -1.0;
            } else if self.logo_scale < 0.9 {
                self.logo_dir = 1.0;
            }
            if self.logo_speed < 50.0 && self.logo_dir == 1.0 {
                self.logo_speed += 1.0;
            } else if self.logo_speed > -50.0 && self.logo_dir == -1.0 {
                self.logo_speed -= 1.0;
            }
        } else if self.drunk_world && !self.not_the_bees {
            // `Main.cs:49646-49662`: the drunk world spins the logo up to a
            // stop and shrinks it to zero.
            self.logo_rot += self.rot_speed * 4.0e-6;
            if self.rot_speed > 0.0 {
                self.rot_speed += 1500.0;
            } else {
                self.rot_speed -= 1500.0;
            }
            self.logo_scale -= 0.05;
            if self.logo_scale < 0.0 {
                self.logo_scale = 0.0;
            }
        } else {
            // `Main.cs:49665-49669`: a logo (re)appearing from under 0.1 starts
            // unrotated — the snap runs before the easing below.
            if self.logo_scale < 0.1 {
                self.logo_rot = 0.0;
                self.rot_speed = 0.0;
            }
            // `Main.DrawMenu`: the logo scale eases between 1.0 and 1.35 and the rotation
            // between ±0.08 rad; both speeds ramp by ±1 per frame up to ±50 / ±20.
            if self.logo_scale < 0.98 {
                self.logo_scale *= 1.05;
            }
            self.logo_scale += self.logo_speed * 9.0e-6;
            if self.logo_scale > 1.35 {
                self.logo_dir = -1.0;
            } else if self.logo_scale < 1.0 {
                self.logo_dir = 1.0;
            }
            if self.logo_speed < 50.0 && self.logo_dir == 1.0 {
                self.logo_speed += 1.0;
            } else if self.logo_speed > -50.0 && self.logo_dir == -1.0 {
                self.logo_speed -= 1.0;
            }
            // `Main.cs:49674-49681`: past 0.09 rad the rotation is pushed back by
            // its own speed and a positive speed is cancelled, so the logo settles
            // instead of winding past the limit.
            if self.logo_rot > 0.09 {
                self.logo_rot += self.rot_speed * 0.0016;
                if self.rot_speed > 0.0 {
                    self.rot_speed = 0.0;
                }
            }
            self.logo_rot += self.rot_speed * 4.0e-6;
            if self.logo_rot > 0.08 {
                self.rot_dir = -1.0;
            } else if self.logo_rot < -0.08 {
                self.rot_dir = 1.0;
            }
            if self.rot_speed < 20.0 && self.rot_dir == 1.0 {
                self.rot_speed += 1.0;
            } else if self.rot_speed > -20.0 && self.rot_dir == -1.0 {
                self.rot_speed -= 1.0;
            }
        }
    }

    /// `Main.cs:49738-49764`: the logo day/night crossfade, stepped AFTER the
    /// logo draws and once per drawn frame (not dt-scaled): the day arm adds
    /// 2 to `LogoA` and subtracts 1 from `LogoB`; the else arm adds 2 to
    /// `LogoB`, subtracts 1 from `LogoA` and latches `LogoT` when `LogoA` hits
    /// its floor. The C# clamps at 255/0 are `saturating_*` on the u8 pair
    /// (which starts 255/0, `Main.cs:1248-1250`). C# gates the day arm on
    /// `dayTime && !WorldGen.remixWorldGen`.
    fn step_logo_crossfade(&mut self) {
        if self.day_time && !self.remix_world {
            self.logo_a = self.logo_a.saturating_add(2);
            self.logo_b = self.logo_b.saturating_sub(1);
        } else {
            self.logo_b = self.logo_b.saturating_add(2);
            if self.logo_a == 0 {
                self.logo_t = true;
            }
            self.logo_a = self.logo_a.saturating_sub(1);
        }
    }

    /// Draws the menu over the paused world. `ui_scale` and `bg_zoom` are the
    /// live `Main.UIScaleMatrix.M22` and `Main.BackgroundViewMatrix.Zoom.Y`
    /// (`CreditsRollSky.cs:76`). `pointer` is the live logical `mouseX`/`mouseY`
    /// (`App::menu_pointer`) used by this frame's hit tests (A08-0082).
    /// `legacy_rows` is false for a `menuMode == 888` `MenuUI` state (the
    /// achievements screen in the menu, A07-0035): `DrawMenu` then draws the
    /// logo / social strip / version number (`Main.cs:49723-49764`,
    /// `:53258-53268`) but none of the `menuMode == 0` legacy rows
    /// (`:50242`).
    pub fn draw(
        &mut self,
        r: &mut SpriteRenderer,
        lookups: &assets::Lookups,
        screen: Vec2,
        pointer: Vec2,
        dt: f32,
        ui_scale: f32,
        bg_zoom: f32,
        legacy_rows: bool,
    ) {
        self.set_frame_pointer(pointer);
        self.step_animation(dt);
        // `Main.PendingResolutionWidth = Main.screenWidth; ...` (`Main.cs
        // :66399-66400`): the menuMode 111 row reads the live window size.
        self.screen_size = screen;

        // `if (!flag) { this.grabColorSlider = 0; Main.hBar = -1f; Main.sBar
        // = -1f; Main.lBar = -1f; Main.aBar = -1f; }` (`Main.cs:51104-51109`):
        // the colour screens reset their slider state whenever DrawMenu runs
        // anywhere else, so re-entering 25/252 reseeds from `selColor`. (The
        // character-creation pickers 17-24 share the block and set the same
        // `flag`; they land with P6.)
        if !matches!(self.page, Page::CursorColor | Page::BorderColor) {
            self.color_grab = 0;
            self.hsl_bars = sliders::HslBars { h: -1.0, s: -1.0, l: -1.0, a: -1.0 };
        }

        // The input screens advance the blinker once per drawn frame
        // (`this.textBlinkerCount++` … `>= 20` — `Main.cs:52192-52204` for 13,
        // `:52303-52315` for 131, `:50023-50035` for 30, `:49900-49912` for
        // 31) and 13 wipes a leading space off the IP text
        // (`:52139-52144`, inside `input_frame`). Modes 131/30/31 tick BEFORE
        // the input row label is built (`:52316-52325`, `:50036-50053`,
        // `:49913-49930`); only mode 13 builds the label first
        // (`:52124-52135`) and ticks afterwards, so `JoinIp` ticks after
        // `items()` below.

        // menuMode 3000 (`Main.cs:51058-51070`): `DrawMenu` only draws the
        // Back row here; the credits themselves are the `CreditsRoll`
        // `SkyManager` layer, which `DrawBG` draws (`Main.cs:63812`) BEFORE
        // `DrawMenu` (`:63827`). The port draws the composer's text roll here,
        // before the logo and unclipped, like the sky-layer background (AUDIT 4
        // c6582; scene sprites/NPCs still unported — documented deviation).
        // A08-0083: like the C# sky it steps and draws every frame while
        // `_isActive`, independent of the current page, so leaving credits
        // fades the roll out on the main menu (`CreditsRollSky.cs:35-95`).
        if self.credits_active {
            self.step_credits(dt);
            self.draw_credits(r, lookups, screen, ui_scale, bg_zoom);
        }

        // `TextureAssets.Logo` at (screenWidth / 2, 100), centre origin. The
        // reference draws it for EVERY menuMode — the logo pass sits before the
        // per-mode row setup (`Main.cs:49723-49737`) and menuMode 3000 only adds
        // the Back row; the credits roll itself is a `SkyManager` background
        // drawn behind the UI. So `Page::Credits` keeps the logo too
        // (AUDIT a11-menu-02-1).
        //
        // `Main.cs:49717-49718`: `color2 = color * LogoA/255` and
        // `color3 = color * LogoB/255`, where `color` is the backdrop grey
        // `(b, b, b, 255)` (`Main.cs:49599-49600`); `:49735-49736` draws
        // `TextureAssets.Logo` with `color2` and `TextureAssets.Logo2` with
        // `color3`.
        let scale = self.logo_scale;
        let (sn, cs) = self.logo_rot.sin_cos();
        // `Main.cs:48389` passes the texture centre as the origin, so the
        // rotation is in place. The shader rotates about the pushed top-left,
        // so pull `pos` back by the rotated half-size.
        let logo_place = |w: f32, h: f32| {
            let (dw, dh) = (w * scale, h * scale);
            let (ox, oy) = (dw * 0.5, dh * 0.5);
            (
                [
                    screen.x * 0.5 - (ox * cs - oy * sn),
                    100.0 - (ox * sn + oy * cs),
                ],
                [dw, dh],
            )
        };
        // `Main.cs:49728-49737`: `boulderLogo` swaps in `Logo5`/`Logo6`;
        // otherwise `Logo` (color2) and `Logo2` (color3).
        let (front_logo, back_logo) = if boulder_logo() {
            (lookups.logo5, lookups.logo6)
        } else {
            (lookups.logo, lookups.logo2)
        };
        if let Some((uv, w, h)) = front_logo {
            let (pos, size) = logo_place(w, h);
            // `color2` (`Main.cs:49717`, `:49730`/`:49735`): tinted by `LogoA`.
            let color2 = logo_layer_color(self.backdrop_r, self.logo_a);
            r.push_ui_sprite_rot(pos, size, uv, color2, self.logo_rot);
        }
        if let Some((uv, w, h)) = back_logo {
            let (pos, size) = logo_place(w, h);
            // `color3` (`Main.cs:49718`, `:49731`/`:49736`): tinted by `LogoB`,
            // same anchor, origin, rotation and scale as the front layer.
            let color3 = logo_layer_color(self.backdrop_r, self.logo_b);
            r.push_ui_sprite_rot(pos, size, uv, color3, self.logo_rot);
        }
        // `Main.cs:49738-49764`: the crossfade ramps after the draws, once per
        // drawn frame, gated on `dayTime && !WorldGen.remixWorldGen`.
        self.step_logo_crossfade();

        // Modes 131/30/31 tick the blinker BEFORE the row label is built
        // (`Main.cs:52303-52325`, `:50023-50053`, `:49900-49930`); mode 13
        // builds the label first (`:52124-52135`) and advances afterwards
        // (`:52192-52204`), so only `JoinIp` ticks after `items()`.
        if matches!(self.page, Page::JoinPort | Page::HostPassword | Page::JoinPassword) {
            self.input_frame();
        }
        let items = self.items();
        // C0768 — cache the row header flags for `update_hover` between frames.
        self.row_headers.clear();
        self.row_headers.extend(items.iter().map(|item| item.header));
        self.row_headers_key = Some((self.page, self.connecting));
        if self.page == Page::JoinIp {
            self.input_frame();
        }
        // The connecting overlay (`Main.cs:49948-49958`) overrides `num2 = 300`
        // over the default `num4 = 80` (`:49767`) and never inherits the
        // current page's layout.
        let layout = if self.connecting {
            pages::CONNECTING_LAYOUT
        } else {
            self.page.layout()
        };
        let Some(font) = lookups.death_font.as_ref() else {
            return;
        };
        // `Main.cs:52453`: `int num50 = focusMenu;` — this frame's rows are drawn
        // with the PREVIOUS frame's focus for the gold tint (`:53099`) and the
        // stored `menuItemScale` (`:53079`); `menuItemScale` is stepped only
        // after the row loop's hit test (`:53228-53245`).
        let focus_prev = self
            .hover
            .or(if self.focus_keyboard { Some(self.selected) } else { None })
            .filter(|i| items.get(*i).is_some_and(|item| !item.header));

        // menuMode 26 (`Main.cs:52864-52963`) / 28 (`Main.cs:52964-53035`): the
        // value bars draw before the rows, like `DrawMenu`'s `flag2`/`flag3`
        // blocks, and drag in the same pass (Review Focus 1). The colour
        // screens' HSL block (`Main.cs:51102-51284`) sits even earlier in
        // `DrawMenu` and does the same.
        if self.page == Page::Volume {
            self.draw_volume_chrome(r, lookups, font, screen);
        } else if self.page == Page::Parallax {
            self.draw_parallax_chrome(r, lookups, font, screen);
        } else if matches!(self.page, Page::CursorColor | Page::BorderColor) {
            self.draw_color_screen_chrome(r, lookups, screen);
        }

        self.boxes.clear();
        let cx = screen.x * 0.5;
        for (i, item) in items.iter().enumerate() {
            // A07-0035: a `menuMode == 888` `MenuUI` state draws no legacy
            // rows (`Main.cs:50242` is the `menuMode == 0` arm only); the
            // boxes stay empty so hover/click cannot reach hidden rows.
            if !legacy_rows {
                break;
            }
            let measured = font_width(font, &item.label, 1.0);
            let origin = [measured * 0.5, font.line_spacing * 0.5];
            let scale_now = self.item_scale[i] * item.scale;
            let row_y = layout.y0 + layout.row * i as f32 + item.y;
            // `origin.Y * array7` keeps the row centred while `menuItemScale` eases.
            // The `array8` rows draw from the left edge `num3 + array5` with origin
            // `(0, h/2)` instead (`Main.cs:53159`).
            let top = if item.left_aligned {
                [cx + item.x, row_y + origin[1] * item.scale * (1.0 - self.item_scale[i])]
            } else {
                [
                    cx + item.x - origin[0] * scale_now,
                    row_y + origin[1] * item.scale * (1.0 - self.item_scale[i]),
                ]
            };
            // The `array8` hit test runs `num3 + array5` ..
            // `num3 + array5 + measured * array7` (`Main.cs:53195-53218`).
            self.boxes.push(if item.left_aligned {
                [cx + item.x, row_y, measured * item.scale, 50.0 * item.scale]
            } else {
                // `Main.cs:53171`: the centred row's right edge is
                // `num3 + vector3.X * 0.5f * array7` with
                // `vector3 = MeasureString * array7`, i.e. the width is
                // `0.5*M*s*(1+s)` — the odd `s²` quirk. The left edge is
                // `0.5*M*s`, hence the asymmetric box.
                let s = item.scale;
                [
                    cx - origin[0] * s + item.x,
                    row_y,
                    measured * 0.5 * (s + s * s),
                    50.0 * s,
                ]
            });

            // `array[num102]` forces `num104 = 255` (`Main.cs:53080-53083`); the
            // port's `array2[]` rows are `Item::heading` rows that keep the dim
            // `menuItemScale` alpha (see `is_array2_row`). `menu_row_tint`
            // reproduces the C# byte/int quantisation of `Main.cs:53075-53106`.
            let heading = item.header && !Self::is_array2_row(self.page, i);
            let (tint, shadow) =
                menu_row_tint(self.backdrop_r, self.item_scale[i], heading, Some(i) == focus_prev);
            // Four black passes at ±2 px, then the coloured pass.
            for (dx, dy) in [(-2.0, 0.0), (2.0, 0.0), (0.0, -2.0), (0.0, 2.0)] {
                push_font_text(
                    r,
                    font,
                    top[0] + dx,
                    top[1] + dy,
                    scale_now,
                    shadow,
                    &item.label,
                );
            }
            push_font_text(r, font, top[0], top[1], scale_now, tint, &item.label);
        }

        // `Main.cs:52479` re-derives `focusMenu` from `mouseX`/`mouseY` on
        // every `DrawMenu`: refresh `hover` from the stored pointer against
        // the boxes just built so the row under a stationary pointer is
        // focused immediately after a page change too (AUDIT 4 c6536).
        self.refresh_hover_from_mouse(&items);

        // `Main.cs:53228-53245`: the `menuItemScale` easing runs AFTER the row
        // loop on the fresh hit-tested `focusMenu`. Focused rows gain a fixed
        // 0.02f per drawn frame up to 1.0; unfocused rows lose 0.02f while
        // `(double)menuItemScale > 0.8` — `(double)0.8f` is 0.8000000119, so
        // the first unfocused frame lands at ~0.78f (no 0.80 floor clamp).
        let focus = self
            .hover
            .or(if self.focus_keyboard { Some(self.selected) } else { None })
            .filter(|i| items.get(*i).is_some_and(|item| !item.header));
        for (i, scale) in self.item_scale.iter_mut().enumerate() {
            // A07-0035: no rows, no `menuItemScale` easing.
            if !legacy_rows {
                break;
            }
            if Some(i) == focus {
                if *scale < 1.0 {
                    *scale += 0.02;
                }
                if *scale > 1.0 {
                    *scale = 1.0;
                }
            } else if f64::from(*scale) > 0.8 {
                *scale -= 0.02;
            }
        }

        // `Main.cs:53258-53262`: `if (!WorldGen.drunkWorldGen && menuMode == 0)
        // { DrawSocialMediaButtons(color, num114); num114 += 32f; }` — the
        // strip sits at `screenHeight - 26` (`upBump = 0`), the 32 px bump
        // goes to the version line below (`version_up_bump`). `menuMode == 0`
        // is `legacy_rows`: a `MenuUI` overlay (menuMode 888, C0770)
        // suppresses both like C#.
        if legacy_rows && self.page == Page::Main && !self.drunk_world {
            draw_social_media_buttons(r, lookups, screen.y, self.mouse);
        }

        // `Main.DrawVersionNumber` (`Main.cs:53476-53513`): five passes at
        // `color.A * 0.3f` (255 → truncated 76, `:53492`) — the four ±2 px
        // black shadow passes (`:53495-53510`) and the colour pass that starts
        // from the backdrop grey `menuColor = (b,b,b,255)` and assigns
        // `R = (255 + R) / 2`, then reads the MUTATED R for G and B too
        // (`:53487-53491`). `Main.cs:53258-53268` lifts the line by
        // `upBump = num114` (`:53511`), which is 32 on the title screen after
        // `DrawSocialMediaButtons` (`num114 += 32f`).
        // `if (!WorldGen.drunkWorldGen) { DrawVersionNumber(color, num114);
        // num114 += 20f; }` (`Main.cs:53264-53268`): drunk worlds suppress the
        // version label (and the social strip above it).
        if let Some(ui) = lookups.ui_font.as_ref().filter(|_| !self.drunk_world) {
            let text = VERSION_NUMBER;
            let h = ui.line_spacing;
            // `num114` is 32 on `Page::Main` after the social strip above
            // (`version_up_bump`), so the line sits above it.
            let (x, y) = (
                10.0,
                screen.y - h - 2.0
                    - version_up_bump(self.page, self.drunk_world, legacy_rows),
            );
            let alpha = 76.0 / 255.0;
            // `color.R = (255 + b) / 2`, then `color.G = color.B =
            // (255 + color.R) / 2` off the mutated R (`:53488-53490`).
            let vr = slider_label_color(self.backdrop_r)[0];
            let vg = ((255u32 + vr as u32) / 2) as u8;
            let vc = [vr as f32 / 255.0, vg as f32 / 255.0, vg as f32 / 255.0, alpha];
            for (dx, dy) in [(-2.0, 0.0), (2.0, 0.0), (0.0, -2.0), (0.0, 2.0)] {
                hud_text(
                    r,
                    lookups,
                    x + dx,
                    y + dy,
                    1.0,
                    [0.0, 0.0, 0.0, alpha],
                    text,
                );
            }
            hud_text(r, lookups, x, y, 1.0, vc, text);
        }

        // Not-ported notices and connection state (ours, not in the original).
        let mut note_y = screen.y - 64.0;
        if let Some(hint) = &self.hint {
            let w = hud_text_width(r, lookups, hint, 0.8);
            hud_text(
                r,
                lookups,
                (screen.x - w) * 0.5,
                note_y,
                0.8,
                [1.0, 0.8, 0.45, 1.0],
                hint,
            );
            note_y -= 24.0;
        }
        if let Some(err) = &self.error {
            let w = hud_text_width(r, lookups, err, 0.9);
            hud_text(
                r,
                lookups,
                (screen.x - w) * 0.5,
                note_y,
                0.9,
                [1.0, 0.45, 0.4, 1.0],
                err,
            );
            note_y -= 24.0;
        }
        // C0771 — the connecting overlay's row 0 already renders `statusText`
        // (`Main.cs:49948-49985`: `array9[0] = statusText`); the C# has no
        // second HUD echo of `self.status` at the bottom of the screen.
    }

    /// `CreditsRollSky.Activate` (`CreditsRollSky.cs:110-119`): sets
    /// `_isActive`/`_wantsToBeSeen`; only a fully faded-out sky
    /// (`_opacity == 0f`) restarts `_currentTime` (here the 0.75 px/frame
    /// scroll) and the segments. A re-entry during the fade-out resumes the
    /// roll where it was (A08-0083).
    fn activate_credits(&mut self) {
        self.credits_active = true;
        self.credits_wants = true;
        if self.credits_opacity == 0.0 {
            self.credits_scroll = 0.0;
        }
    }

    /// `CreditsRollSky.Update` (`CreditsRollSky.cs:35-66`) on the main menu:
    /// `_currentTime++` and `_opacity = Clamp(_opacity + (1/15) * dir, 0, 1)`;
    /// at opacity 0 with `!_wantsToBeSeen` the sky deactivates; otherwise
    /// `CanPlayCreditsRoll()` (`Main.cs:3338-3349`: in the menu only
    /// `menuMode == 3000`) and `_currentTime < _endTime` gate `Deactivate`,
    /// which only clears `_wantsToBeSeen` so the fade-out runs to completion
    /// (A08-0083).
    fn step_credits(&mut self, dt: f32) {
        if !self.credits_active {
            return;
        }
        if self.credits.is_none() {
            let lines = pages::credits_lines();
            // C0772 — compute the FillSegments timeline once with the roll,
            // like vanilla's segment list / `_endTime`, instead of rebuilding
            // it in `step_credits` and `draw_credits` every frame.
            let (starts, end_time) = credits_timeline(&lines);
            self.credits = Some(lines);
            self.credits_starts = starts;
            self.credits_end_time = end_time;
        }
        let frames = (dt * 60.0).max(0.0);
        // `_currentTime++` (`:41`) at 0.75 px/frame (`Segments.cs:48-49`).
        self.credits_scroll += 0.75 * frames;
        let dir = if self.credits_wants { 1.0 } else { -1.0 };
        self.credits_opacity =
            (self.credits_opacity + dir * frames / 15.0).clamp(0.0, 1.0);
        if self.credits_opacity == 0.0 && !self.credits_wants {
            // `:48-52`: `_isActive = false; return;`
            self.credits_active = false;
            return;
        }
        let end_frames = self.credits_end_time;
        let playing =
            self.page == Page::Credits && self.credits_scroll / 0.75 < end_frames;
        if !playing {
            // `:53-65`: `SkyManager.Instance.Deactivate("CreditsRoll")`.
            self.credits_wants = false;
        }
    }

    /// The credits roll: the `CreditsRoll` sky's text segments
    /// (`Segments.LocalizedTextSegment`, `Segments.cs:40-65`) on the composer's
    /// `FillSegments` timeline (`CreditsRollComposer.cs:61-165`). Drawn before
    /// the logo like the sky-layer roll, without a scissor rectangle — each
    /// line fades in from alpha 0 at centre y = anchor + 250 * 0.75 at the Death
    /// font, scale 0.7, white over the hue-cycling shadow, with the sky's
    /// `DisplayOpacity` fade (`CreditsRollSky.cs:42-47`). The interleaved scene
    /// segments contribute their `totalTime` to the timeline but their
    /// sprites/NPCs are not drawn — documented deviation.
    fn draw_credits(
        &mut self,
        r: &mut SpriteRenderer,
        lookups: &assets::Lookups,
        screen: Vec2,
        ui_scale: f32,
        bg_zoom: f32,
    ) {
        let Some(font) = lookups.death_font.as_ref() else {
            return;
        };
        let Some(lines) = self.credits.as_ref() else {
            return;
        };
        // C0772 — the peaks cached with the roll when `credits` was built.
        let starts = &self.credits_starts;
        // `Segments.cs:48-49`: `position.Y = peak - time`, i.e. 0.75 px/frame.
        let scroll = self.credits_scroll;
        // Frames since the roll started; line `i` peaks at `starts[i]`.
        let t = scroll / 0.75;
        // `Main.hslToRgb(Main.GlobalTimeWrappedHourly * 0.02f % 1f, 1f, 0.5f)`
        // (`Segments.cs:52-57`); the menu has no wrapped-hourly clock, so the
        // menu clock drives the hue at the same 0.02/s rate.
        let mut hue = (self.time * 0.02) % 1.0;
        if hue < 0.0 {
            hue += 1.0;
        }
        let shadow_rgb = color::hsl_to_rgb(hue as f64, 1.0, 0.5, 255);
        // `CreditsRollSky.cs:73-77`: the main-menu anchor X is the screen
        // centre (`anchorOffset.X = 0` for `!inGame`, `:72` + `:330`).
        let cx = screen.x * 0.5;
        let anchor_y = credits_anchor_y(ui_scale, bg_zoom);
        let scale = 0.7;
        let opacity = self.credits_opacity;
        for (i, line) in lines.iter().enumerate() {
            // `float num3 = GetLerpValue(peak - 250, peak, t, clamped) *
            // GetLerpValue(peak + 250, peak, t, clamped)` (`Segments.cs:42-45`):
            // a triangular 250-frame window around the line's peak.
            let d = starts[i] - t;
            let ramp = ((d + 250.0) / 250.0).clamp(0.0, 1.0)
                * ((250.0 - d) / 250.0).clamp(0.0, 1.0);
            if ramp <= 0.0 {
                continue;
            }
            // `Segments.cs:48-63`: origin = `MeasureString * 0.5` at
            // `baseScale = 0.7`, so the line is drawn about its vertical centre.
            let y = credits_line_top(anchor_y, d, font.line_spacing, scale);
            // `float num6 = 1f - (1f - num3) * (1f - num3)` (`Segments.cs:61`);
            // the shadow and the text both scale by `info.DisplayOpacity`.
            let num6 = 1.0 - (1.0 - ramp) * (1.0 - ramp);
            let w = font_width(font, &line.text, scale);
            let x = cx - w * 0.5;
            // `DrawColorCodedStringShadow`'s ±2 px ring, in
            // `color * num6 * num6 * 0.25f * info.DisplayOpacity`
            // (`Segments.cs:52-57`, `:62`); each `Color * float` truncates bytes
            // (A08-0262). `Color.White * num6 * info.DisplayOpacity` (`:63`) for
            // EVERY `LocalizedTextSegment`, captions included — the reference
            // makes no title/name distinction (AUDIT a11-menu-05-4).
            let (shadow, text_rgb) = credits_tints(shadow_rgb, num6, opacity);
            let shadow = color::tint(shadow);
            for (dx, dy) in [(-2.0, 0.0), (2.0, 0.0), (0.0, -2.0), (0.0, 2.0)] {
                push_font_text(r, font, x + dx, y + dy, scale, shadow, &line.text);
            }
            push_font_text(r, font, x, y, scale, color::tint(text_rgb), &line.text);
        }
    }

    /// One drawn frame of the input screens (`Main.cs:52192-52204` for 13,
    /// `:52303-52315` for 131, `:50023-50035` for 30, `:49900-49912` for 31):
    /// the blinker counts up and toggles `textBlinkerState` every 20th frame,
    /// and the mode-13 branch wipes an IP that starts with a space
    /// (`:52139-52144` — `Substring(0, 1) == " "` resets `getIP`).
    fn input_frame(&mut self) {
        self.blink_timer += 1;
        if self.blink_timer >= 20 {
            self.blink_on = !self.blink_on;
            self.blink_timer = 0;
        }
        if self.page == Page::JoinIp && self.get_ip.starts_with(' ') {
            self.get_ip.clear();
        }
    }

    /// The menuMode 26 volume block (`Main.cs:52864-52963`): the six DeathText
    /// labels and the three value bars, drawn before the rows like `DrawMenu`'s
    /// `flag2` block. The drag pass runs after the bar draws, mirroring the C#
    /// order — `DrawValueBar` renders the stored value, then
    /// `Main.musicVolume = num89` stores (`:52921-52929` and the twins) — so
    /// the knob follows the pointer exactly one frame behind, like the
    /// original.
    fn draw_volume_chrome(
        &mut self,
        r: &mut SpriteRenderer,
        lookups: &assets::Lookups,
        font: &assets::UiFont,
        screen: Vec2,
    ) {
        // `float x = Main.screenWidth / 2 - 40 + 37` (`Main.cs:52866`).
        let bar_x = screen.x / 2.0 - 40.0 + 37.0;
        // `int num86 = 370 + Main.screenWidth / 2 - 400 + 37` (`Main.cs:52872`).
        let label_x = 370.0 + screen.x / 2.0 - 400.0 + 37.0;
        // The label colour starts from the backdrop grey
        // `b = (255 + 2*tileColor.R)/3` (`Main.cs:49599-49600`), then the
        // shared `color10` arm halves toward white (`:52901-52911`).
        let label = color::tint(slider_label_color(self.backdrop_r));
        // The six labels at scale 0.5 (`Main.cs:52869-52912`): the three names
        // and their percentages, 90 px right of the names (`:52888`, `:52892`,
        // `:52897`).
        border_string_four_way(r, font, label_x, 350.0, label, &crate::lang::menu(98)); // [98] (`:52876`)
        border_string_four_way(r, font, label_x, 320.0, label, &crate::lang::menu(99)); // [99] (`:52880`)
        border_string_four_way(r, font, label_x, 380.0, label, &crate::lang::menu(119)); // [119] (`:52883`)
        border_string_four_way(
            r,
            font,
            label_x + 90.0,
            320.0,
            label,
            &volume_percent(self.settings.music_volume),
        );
        border_string_four_way(
            r,
            font,
            label_x + 90.0,
            350.0,
            label,
            &volume_percent(self.settings.sound_volume),
        );
        border_string_four_way(
            r,
            font,
            label_x + 90.0,
            380.0,
            label,
            &volume_percent(self.settings.ambient_volume),
        );
        // The bars ride `num83 - 18 + {30, 60, 90}` (`Main.cs:52867`, `:52919`,
        // `:52931`, `:52943`): music, sound, ambient.
        sliders::draw_value_bar(r, lookups, bar_x, 332.0, self.settings.music_volume, self.mouse);
        sliders::draw_value_bar(r, lookups, bar_x, 362.0, self.settings.sound_volume, self.mouse);
        sliders::draw_value_bar(
            r,
            lookups,
            bar_x,
            392.0,
            self.settings.ambient_volume,
            self.mouse,
        );
        self.drag_volume_screen(screen.x);
    }

    /// The menuMode 28 parallax block (`Main.cs:52964-53035`): the five-pass
    /// label and the value bar, drawn before the rows like `DrawMenu`'s
    /// `flag3` block.
    fn draw_parallax_chrome(
        &mut self,
        r: &mut SpriteRenderer,
        lookups: &assets::Lookups,
        font: &assets::UiFont,
        screen: Vec2,
    ) {
        // `int num92 = 370 + Main.screenWidth / 2 - 400` (`Main.cs:52971`).
        let label_x = 370.0 + screen.x / 2.0 - 400.0;
        // `Lang.menu[52].Value + ": " + Main.bgScroll` (`Main.cs:52974`).
        let text = parallax_label(self.settings.parallax_scroll);
        let label = color::tint(slider_label_color(self.backdrop_r));
        // The manual five-pass shadow (`Main.cs:52968-53012`) is the same
        // four-black-plus-colour pattern as `DrawBorderStringFourWay`.
        border_string_four_way(r, font, label_x, 400.0, label, &text);
        // `IngameOptions.valuePosition = new Vector2(Main.screenWidth / 2 - 40,
        // num92 + 12)` (`Main.cs:53019`); the bar value is
        // `(float)Main.bgScroll / 100f` (`:53021`).
        sliders::draw_value_bar(
            r,
            lookups,
            screen.x / 2.0 - 40.0,
            412.0,
            self.settings.parallax_scroll as f32 / 100.0,
            self.mouse,
        );
        self.drag_parallax_screen(screen.x);
    }

    /// The volume drag (`Main.cs:52913-52958`): `rightLock` sticks while the
    /// button is held and the value follows the mouse (Review Focus 1). Writes
    /// `config.json` once per press-drag, on release — the port's write-per-edit
    /// rule (`Menu::toggle`), not per frame. Hover alone re-latches `bar_grab`
    /// (`:52955-52958`) without being a drag, so the save is gated on
    /// `bar_dragging` (set only while `mouse_down` holds a bar).
    fn drag_volume_screen(&mut self, screen_w: f32) {
        if self.page != Page::Volume {
            self.bar_dragging = false;
            return; // `flag2` (`Main.cs:52864`).
        }
        let mut volumes = [
            self.settings.music_volume,
            self.settings.sound_volume,
            self.settings.ambient_volume,
        ];
        let was_dragging = self.bar_dragging;
        let tick = volume_drag_pass(
            screen_w,
            self.mouse,
            self.mouse_down,
            &mut self.bar_grab,
            &mut volumes,
            &mut self.bar_right_hover,
        );
        // W4-g23 — the `:52961` tick, queued for the frame loop's drain.
        if tick {
            self.pending_ticks.push(12); // `Main.cs:52961`
        }
        self.settings.music_volume = volumes[0];
        self.settings.sound_volume = volumes[1];
        self.settings.ambient_volume = volumes[2];
        self.bar_dragging = self.mouse_down && self.bar_grab.is_some();
        if was_dragging && !self.mouse_down && self.persist {
            let _ = self.settings.save();
        }
    }

    /// The parallax drag (`Main.cs:53014-53035`): the same sticky `rightLock`
    /// pattern, storing `bgScroll = (int)(value * 100f)` (`:53028`).
    fn drag_parallax_screen(&mut self, screen_w: f32) {
        if self.page != Page::Parallax {
            self.bar_dragging = false;
            return; // `flag3` (`Main.cs:52964`).
        }
        // `Main.caveParallax = 1f - (float)Main.bgScroll / 500f` (`:51753`,
        // `:53029`) is recomputed where the backdrop reads the scroll.
        let was_dragging = self.bar_dragging;
        parallax_drag_pass(
            screen_w,
            self.mouse,
            self.mouse_down,
            &mut self.bar_grab,
            &mut self.settings.parallax_scroll,
            &mut self.bar_right_hover,
        );
        self.bar_dragging = self.mouse_down && self.bar_grab.is_some();
        if was_dragging && !self.mouse_down && self.persist {
            let _ = self.settings.save();
        }
    }

    /// The menuMode 25/252 HSL block (`Main.cs:52489-52668`), drawn before the
    /// rows like the volume chrome. One frame runs in the original order: the
    /// menuMode branch stores `selColor` into the page's colour
    /// (`Main.cs:51694` / `:51716`), the `-1f` bars seed from
    /// `rgbToHsl(selColor)` (`:52501-52512`), [`sliders::draw_color_sliders`]
    /// draws each row before applying that row's drag (Review Focus 1), and
    /// `selColor` recomposes from the bars (`:52664-52668`) — so the stored
    /// colour trails the knobs by one frame, like the original.
    fn draw_color_screen_chrome(
        &mut self,
        r: &mut SpriteRenderer,
        lookups: &assets::Lookups,
        screen: Vec2,
    ) {
        let alpha_bar = self.page == Page::BorderColor;
        // The branch copy (`Main.cs:51694` / `:51716`).
        if alpha_bar {
            self.settings.mouse_border_color = self.sel_color;
        } else {
            self.settings.mouse_color = self.sel_color;
        }
        // The seeding (`Main.cs:52501-52512`).
        seed_hsl_bars(self.sel_color, &mut self.hsl_bars);
        // `num60 = 0.15f` (`Main.cs:52583-52587`), `0f` for 252.
        let lum_floor = if alpha_bar { 0.0 } else { 0.15 };
        let had_grab = self.color_grab != 0;
        // `if (!Main.mouseLeft) { grabColorSlider = 0; blockMouse = false; }`
        // (`Main.cs:52491-52495`): the release inside the colour block clears
        // the `menuMode`-change latch (`Main.cs:52460`).
        if !self.mouse_down {
            self.color_block_mouse = false;
        }
        // `int num52 = focusColor; focusColor = 0;`
        // (`Main.cs:52496-52497`): the block-head capture, then the reset.
        let focus_before = self.color_focus_begin();
        let highlight = sliders::draw_color_sliders(
            r,
            lookups,
            screen.x,
            320.0, // `num9` (`Main.cs:51691` / `:51713`)
            &mut self.hsl_bars,
            lum_floor,
            alpha_bar,
            self.mouse,
            self.mouse_down,
            // The legacy front-end menu has no gamepad cursor profile, so
            // `PlayerInput.UsingGamepad` is false here (`Main.cs:52480`).
            false,
            self.color_block_mouse,
            &mut self.color_grab,
        );
        self.color_focus_finish(focus_before, &highlight);
        // `Main.selColor = Main.hslToRgb(Main.hBar, Main.sBar, Main.lBar)`
        // (`Main.cs:52664-52668`).
        self.sel_color = recompose_sel_color(alpha_bar, &self.hsl_bars);
        // One config write per drag, on release — the Task 2 write-per-edit
        // rule, not per frame.
        if had_grab && !self.mouse_down && self.persist {
            let _ = self.settings.save();
        }
    }

    /// The block-head half of the HSL focus wiring (`Main.cs:52496-52497`):
    /// `int num52 = focusColor; focusColor = 0;` — capture the previous focus
    /// and reset it before the four rows run.
    fn color_focus_begin(&mut self) -> i32 {
        let focus_before = self.focus_color;
        self.focus_color = 0;
        focus_before
    }

    /// The tail half of the HSL focus wiring: `focusColor = 1/2/3/4`
    /// (`Main.cs:52528`/`:52562`/`:52601`/`:52640`, the active row's id — the
    /// highlight flags ARE the focus conditions), then
    /// `if (num52 != focusColor) SoundEngine.PlaySound(12)` (`:52660-52663`).
    /// The frame loop drains `pending_ticks` after the draw (no `Audio` borrow
    /// inside the draw half).
    fn color_focus_finish(&mut self, focus_before: i32, highlight: &[bool; 4]) {
        for (i, hl) in highlight.iter().enumerate() {
            if *hl {
                self.focus_color = (i + 1) as i32;
            }
        }
        if crate::main_sounds_batch3::color_focus_tick(focus_before, self.focus_color) {
            self.pending_ticks.push(12); // `:52662`
        }
    }
}

/// The `-1f` seeding of the HSL bars (`Main.cs:52501-52512`): on the first
/// slider frame the four bars take `rgbToHsl(selColor)` — the `Vector3` fields
/// stored into the `float` bars — and `selColor.A / 255f`. Any bar still at

fn seed_hsl_bars(sel_color: [u8; 4], bars: &mut sliders::HslBars) {
    if bars.h == -1.0 || bars.s == -1.0 || bars.l == -1.0 || bars.a == -1.0 {
        let (h, s, l) = color::rgb_to_hsl(sel_color);
        *bars = sliders::HslBars {
            h: h as f32,
            s: s as f32,
            l: l as f32,
            // `float num58 = (float)(int)selColor.A / 255f` (`Main.cs:52505`).
            a: sel_color[3] as f32 / 255.0,
        };
    }
}

/// `Main.selColor = Main.hslToRgb(Main.hBar, Main.sBar, Main.lBar)`
/// (`Main.cs:52664-52665`); the menuMode 252 twin also stores the alpha bar,
/// `selColor.A = (byte)(Main.aBar * 255f)` (`:52665-52668` — truncation).
fn recompose_sel_color(alpha_bar: bool, bars: &sliders::HslBars) -> [u8; 4] {
    let mut c = color::hsl_to_rgb(bars.h as f64, bars.s as f64, bars.l as f64, 255);
    if alpha_bar {
        c[3] = (bars.a * 255.0f32) as u8;
    }
    c
}

/// XNA `Rectangle.Contains(Point)` (`IngameOptions.cs:1557`): inclusive
/// left/top, exclusive right/bottom.
fn rect_contains(rect: [f32; 4], p: Vec2) -> bool {
    p.x >= rect[0] && p.x < rect[0] + rect[2] && p.y >= rect[1] && p.y < rect[1] + rect[3]
}

/// One `IngameOptions.DrawValueBar` row (`Main.cs:52921-52929` and the
/// sound/ambient twins, `:53019-53031` for parallax) as a pure pass: hover is
/// `inBar || rightLock == id` (`:52922`) and the value follows the mouse while
/// `flag7 && rightLock == id` (`:52926`), the sticky lock keeping the drag
/// alive outside the bar while the button is held (Review Focus 1). `grab`
/// mirrors `rightLock`; the caller clears it when the button is up
/// (`:52915-52918`) and re-sets it from the last hover (`:52955-52958`).
/// Returns `(hovered, Some(stored))` — `stored` only when the value moved.
fn value_bar_drag(
    right_x: f32,
    center_y: f32,
    mouse: Vec2,
    mouse_down: bool,
    grab: Option<u8>,
    id: u8,
) -> (bool, Option<f32>) {
    let (rect, hit) = sliders::value_bar_rects(right_x, center_y);
    // `rectangle.Contains(new Point(Main.mouseX, Main.mouseY))` over the
    // post-`Inflate(-5, 0)` rect (`IngameOptions.cs:1556-1559`).
    let in_bar = rect_contains(hit, mouse);
    let hovered = in_bar || grab == Some(id);
    // `Main.musicVolume = num89` (`Main.cs:52926-52928` and the twins): the
    // ratio over the inflated hit geometry.
    let stored = if hovered && mouse_down && grab == Some(id) {
        Some(sliders::value_bar_value(rect, mouse.x))
    } else {
        None
    };
    (hovered, stored)
}

/// The menuMode 26 drag pass (`Main.cs:52913-52958`): clears the sticky lock on
/// release, lets the last hovered-or-grabbed bar win `rightHover` (music →
/// sound → ambient, `:52955-52958`) and stores the dragged volumes.
/// `right_hover` mirrors the persistent `IngameOptions.rightHover` static
/// (`:52913-52914` head capture + reset). Returns the hover-change tick
/// decision (W4-g23): `if (IngameOptions.rightHover != rightHover)
/// SoundEngine.PlaySound(12)` (`:52959-52962`), via the pure half.
fn volume_drag_pass(
    screen_w: f32,
    mouse: Vec2,
    mouse_down: bool,
    grab: &mut Option<u8>,
    volumes: &mut [f32; 3],
    right_hover: &mut i32,
) -> bool {
    // `int rightHover = IngameOptions.rightHover; IngameOptions.rightHover =
    // -1;` (`Main.cs:52913-52914`).
    let hover_before = *right_hover;
    *right_hover = -1;
    // `if (!Main.mouseLeft) { IngameOptions.rightLock = -1; }` (`Main.cs:52915-52918`).
    if !mouse_down {
        *grab = None;
    }
    // `float x = Main.screenWidth / 2 - 40 + 37` (`Main.cs:52866`).
    let right_x = screen_w / 2.0 - 40.0 + 37.0;
    let mut hover: Option<u8> = None;
    // `num83 - 18 + {30, 60, 90}` (`Main.cs:52867`, `:52919`, `:52931`,
    // `:52943`); `rightLock` 3/2/4 are the port's 0/1/2. Later matches
    // overwrite `rightHover`, like the C# sequence.
    for (i, dy, id) in [(0usize, 30.0f32, 0u8), (1, 60.0, 1), (2, 90.0, 2)] {
        let (hovered, stored) =
            value_bar_drag(right_x, 320.0 - 18.0 + dy, mouse, mouse_down, *grab, id);
        if let Some(v) = stored {
            volumes[i] = v;
        }
        if hovered {
            hover = Some(id);
        }
    }
    // `IngameOptions.rightHover = 3/2/4` (`:52925`/`:52937`/`:52949`) — the
    // port ids ride the same persistent static.
    *right_hover = hover.map_or(-1, |h| h as i32);
    // `if (IngameOptions.rightHover != -1) IngameOptions.rightLock =
    // IngameOptions.rightHover` (`Main.cs:52955-52958`).
    if let Some(h) = hover {
        *grab = Some(h);
    }
    // W4-g23 — `:52959`'s change-edge decision (fires on ENTER and LEAVE,
    // including bar-to-bar moves; the pure half keeps the exact comparison).
    crate::main_sounds_batch3::value_bar_hover_tick(hover_before, *right_hover)
}

/// The menuMode 28 drag pass (`Main.cs:53014-53035`): the parallax bar reuses
/// the value-bar mechanics, storing `bgScroll = (int)(value * 100f)`
/// (`Main.cs:53028`) into the 0..=100 slider. `right_hover` rides the same
/// persistent static — the block resets it (`:53014`) and refills it while
/// hovered (`:53025`) but has NO `PlaySound` of its own (the whole
/// `:52964-53035` block is cue-less; the W4-g23 census correction).
fn parallax_drag_pass(
    screen_w: f32,
    mouse: Vec2,
    mouse_down: bool,
    grab: &mut Option<u8>,
    parallax_scroll: &mut i32,
    right_hover: &mut i32,
) {
    // `IngameOptions.rightHover = -1;` (`Main.cs:53014`): the block clears the
    // shared static every frame before re-deriving it from the pointer, like
    // the Volume pass (`:52914`); otherwise the parallax id 3 leaks into the
    // next Volume frame and fires a spurious hover tick.
    *right_hover = -1;
    // `if (!Main.mouseLeft) { IngameOptions.rightLock = -1; }` (`Main.cs:53015-53018`).
    if !mouse_down {
        *grab = None;
    }
    // `IngameOptions.valuePosition = new Vector2(Main.screenWidth / 2 - 40,
    // num92 + 12)` (`Main.cs:53019`); the bar value is `bgScroll / 100`
    // (`:53021`).
    let (hovered, stored) = value_bar_drag(screen_w / 2.0 - 40.0, 412.0, mouse, mouse_down, *grab, 3);
    if let Some(v) = stored {
        // `Main.bgScroll = (int)(num101 * 100f)` (`Main.cs:53028`).
        *parallax_scroll = (v * 100.0) as i32;
    }
    // `IngameOptions.rightHover = 2` (`:53025`) — the port's parallax id 3.
    if hovered {
        *right_hover = 3;
    }
    // `if (IngameOptions.rightHover != -1) IngameOptions.rightLock =
    // IngameOptions.rightHover` (`Main.cs:53032-53035`).
    if hovered {
        *grab = Some(3);
    }
}

/// `Utils.DrawBorderStringFourWay` (`Utils.cs:2464-2494`) at the volume block's
/// `scale: 0.5f` (`Main.cs:52911`, `:53011`): four black passes at ±2 px and
/// the coloured centre pass, origin zero. The parallax label inlines the same
/// five passes (`Main.cs:52968-53012`).
fn border_string_four_way(
    r: &mut SpriteRenderer,
    font: &assets::UiFont,
    x: f32,
    y: f32,
    tint: [f32; 4],
    text: &str,
) {
    for (dx, dy) in [(-2.0, 0.0), (2.0, 0.0), (0.0, -2.0), (0.0, 2.0)] {
        push_font_text(r, font, x + dx, y + dy, 0.5, [0.0, 0.0, 0.0, 1.0], text);
    }
    push_font_text(r, font, x, y, 0.5, tint, text);
}

/// Port-only debug helper: a two-syllable random character name from invented
/// syllable tables (time^pid seeded `Xorshift64`), with NO C# 1.4.6.2
/// counterpart (`Player.name = ""` at `Player.cs:812`, `PendingPlayer.name = ""`
/// at `Main.cs:50466`; the name comes from the file or the naming keyboard).
/// The session fallback in `app/mod.rs` uses the empty string instead; this
/// stays for tests/debug only.
#[allow(dead_code)]
pub fn random_name() -> String {
    const A: &[&str] = &[
        "Al", "Ai", "Ar", "Bel", "Bra", "Ca", "Cle", "Da", "Dra", "E", "El", "Fa", "Fi", "Ga",
        "Gra", "Ha", "Ig", "Ja", "Ka", "Kri", "Lu", "Ly", "Ma", "Mi", "Na", "Ne", "Ni", "No",
        "O", "Or", "Pa", "Qu", "Ra", "Re", "Ri", "Sa", "Se", "Si", "Sky", "Ta", "Te", "Tha",
        "Ti", "To", "Tri", "Ul", "Va", "Ve", "Vi", "Wa", "Xa", "Za", "Ze",
    ];
    const B: &[&str] = &[
        "bert", "dan", "dor", "dric", "fen", "fred", "gar", "gus", "ius", "lan", "las", "lios",
        "lon", "mar", "mon", "nar", "nath", "ndra", "nel", "nia", "nor", "phin", "ran", "rax",
        "ric", "ril", "ron", "rus", "san", "sin", "ster", "sus", "tia", "tor", "tra", "tus",
        "vin", "vor", "wick", "wyn", "zar",
    ];
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0)
        ^ ((std::process::id() as u64) << 32);
    let mut rng = Xorshift64(seed | 1);
    let a = A[(rng.next_u64() % A.len() as u64) as usize];
    let b = B[(rng.next_u64() % B.len() as u64) as usize];
    format!("{a}{b}")
}


#[cfg(test)]
mod tests {
    use super::actions::Toggle;
    use super::pages::port_is_valid;
    use super::*;

    pub(super) fn menu(page: Page) -> Menu {
        let mut m = Menu::new(Settings::default(), "Test".into());
        m.page = page;
        m.persist = false;
        m
    }

    #[test]
    fn screens_use_the_original_row_metrics() {
        // `num2`, `num4` and `array7` from `Main.DrawMenu`.
        let main = Page::Main.layout();
        assert_eq!((main.y0, main.row), (220.0, 52.0));
        let settings = Page::Settings.layout();
        assert_eq!((settings.y0, settings.row), (210.0, 37.0));
        let general = Page::General.layout();
        assert_eq!((general.y0, general.row), (250.0, 52.0));
        let interface = Page::Interface.layout();
        assert_eq!((interface.y0, interface.row), (210.0, 28.0));
        let video = Page::Video.layout();
        assert_eq!((video.y0, video.row), (186.0, 30.0));
    }

    #[test]
    fn main_menu_has_the_seven_vanilla_rows() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        let items = menu(Page::Main).items();
        // The rows resolve `Lang.menu[12]`/`[13]`/`[131]`, `UI.ResourcePacks`,
        // `Lang.menu[14]`, `UI.Credits`, `Lang.menu[15]` (`Main.cs:50260-50324`)
        // — compared against the same `lang::` reads, so the pin holds with or
        // without the shipped resources.
        let expected = [
            crate::lang::menu(12),
            crate::lang::menu(13),
            crate::lang::menu(131),
            crate::lang::text("UI.ResourcePacks"),
            crate::lang::menu(14),
            crate::lang::text("UI.Credits"),
            crate::lang::menu(15),
        ];
        let labels: Vec<String> = items.iter().map(|i| i.label.clone()).collect();
        assert_eq!(labels, expected);
        assert!(items.iter().all(|i| i.scale == 1.0));
    }

    #[test]
    fn settings_screen_matches_the_vanilla_rows() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        let items = menu(Page::Settings).items();
        let expected = [
            crate::lang::menu(114),
            crate::lang::menu(210),
            crate::lang::menu(63),
            crate::lang::menu(65),
            crate::lang::menu(218),
            crate::lang::menu(219),
            crate::lang::menu(103),
            crate::lang::menu(5),
        ];
        let labels: Vec<String> = items.iter().map(|i| i.label.clone()).collect();
        assert_eq!(labels, expected);
        assert!(items.iter().all(|i| i.scale == 0.75));
        assert_eq!(items[7].y, 8.0, "array4[num5 - 1] = 8");
    }

    #[test]
    fn general_rows_are_toggles_with_state_labels() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        let mut m = menu(Page::General);
        assert_eq!(m.items().len(), 6);
        assert_eq!(m.items()[0].label, crate::lang::menu(67));
        m.settings.auto_save = false;
        assert_eq!(m.items()[0].label, crate::lang::menu(68));
        assert_eq!(m.items()[5].y, 18.0, "array4[num5 - 1] = 18");
    }

    #[test]
    fn interface_screen_has_twelve_rows() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        let m = menu(Page::Interface);
        let items = m.items();
        assert_eq!(items.len(), 12);
        assert!(items[..11].iter().all(|i| i.scale == 0.6));
        assert_eq!(items[11].label, crate::lang::menu(5));
        assert_eq!(items[11].y, 16.0);
    }

    #[test]
    fn video_screen_leaves_back_at_scale_one() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        let m = menu(Page::Video);
        let items = m.items();
        assert_eq!(items.len(), 11);
        assert!(items[..10].iter().all(|i| i.scale == 0.6));
        // The original only sets `array7` for the first ten rows; Back keeps 1.0.
        assert_eq!(items[10].label, crate::lang::menu(5));
        assert_eq!(items[10].scale, 1.0);
        assert_eq!(items[10].y, 8.0);
    }

    #[test]
    fn toggles_cycle_the_vanilla_modes() {
        let mut m = menu(Page::Video);
        m.toggle(Toggle::LightMode);
        assert_eq!(m.settings.light_mode, 1);
        m.toggle(Toggle::LightMode);
        m.toggle(Toggle::LightMode);
        m.toggle(Toggle::LightMode);
        assert_eq!(m.settings.light_mode, 0, "four modes");
        m.toggle(Toggle::FrameSkip);
        assert_eq!(m.settings.frame_skip, 0, "the vanilla Subtle default wraps to Off");
        m.toggle(Toggle::FrameSkip);
        m.toggle(Toggle::FrameSkip);
        assert_eq!(m.settings.frame_skip, 2, "three modes, back to Subtle");
    }

    #[test]
    fn menu_edits_reach_the_app_settings_on_close() {
        // DW-3.2 — the read-once seam keeps the menu-close sync: the menu works
        // on a clone of the app's master copy and `App::close_menu`
        // (`app/clicks.rs:1031-1035`) copies it back before `apply_settings`
        // re-reads it. P5 DEVIATION PIN (documented in `docs/ANALYSIS.md`,
        // "Config write timing"): vanilla calls `Main.SaveSettings`
        // (`Main.cs:4360`) only on leaving the screen (`:51137`, `:51455`); the
        // port persists on every edit (`actions.rs` toggles, drag release in
        // `drag_volume_screen`/`drag_parallax_screen`). This test pins the
        // close sync; the per-edit write is the accepted deviation.
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, Vec::new(), Vec::new());
        let mut m = menu(Page::Video);
        // Row 2 is the frame-skip cycle and row 3 the light-mode cycle
        // (`menu/pages.rs`'s video rows) — both re-read by `apply_settings`.
        m.activate(2);
        assert_eq!(m.settings.frame_skip, 0, "the working copy cycled frame-skip");
        m.activate(3);
        assert_eq!(m.settings.light_mode, 1, "the working copy flipped to White");
        app.menu = Some(m);
        app.close_menu();
        assert_eq!(app.settings.frame_skip, 0, "the master copy took the frame-skip edit");
        assert_eq!(app.settings.light_mode, 1, "the master copy took the light-mode edit");
        assert_eq!(
            app.light_mode,
            tr_core::lighting::LightMode::ALL[1],
            "apply_settings applied the light mode"
        );
    }

    /// M7-UI-5: a rebind made on the settings screen reaches the input pass.
    /// `Main.setKey`'s capture (`Main.cs:51820-51858`) writes the row, `Back`
    /// syncs through `close_menu`, and `PlayerInput.CurrentProfile`'s re-seed
    /// (`:4860`) makes `App.keybinds` the live table — so the new key toggles
    /// the map and the old one does nothing.
    #[test]
    fn m7_ui_5_a_menu_rebind_reaches_the_input_pass() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, Vec::new(), Vec::new());
        app.map = Some(crate::map::WorldMap::new(&app.world));
        let mut m = menu(Page::MapKeys);
        // Row 1 is `Main.cMapFull` (`Main.cs:51786` / `:51820-51823`).
        m.activate(1);
        assert_eq!(m.set_key, Some(1), "the row is capturing");
        m.key(winit::keyboard::KeyCode::KeyF);
        assert_eq!(m.map_binds[1], "F", "the capture took F");
        app.menu = Some(m);
        app.close_menu();
        assert_eq!(
            app.settings.map_binds[crate::input_map::MapAction::Full.index()],
            "F",
            "the master settings took the rebind"
        );
        app.world_key(winit::keyboard::KeyCode::KeyM);
        assert!(!app.map.as_ref().is_some_and(|m| m.open), "M is free now");
        app.world_key(winit::keyboard::KeyCode::KeyF);
        assert!(app.map.as_ref().is_some_and(|m| m.open), "F opens the map");
        // The table survives the `config.json` round trip the close writes.
        let back = crate::settings::Settings::parse(&app.settings.to_json());
        assert_eq!(
            back.map_binds[crate::input_map::MapAction::Full.index()],
            "F",
            "the rebind is persisted"
        );
    }

    #[test]
    fn parked_confirm_pages_keep_the_app_settings() {
        // DW-3.2 — the flow hops sync through `App::park_menu`
        // (`app/clicks.rs:1041-1046`), so the menu a hop opens must carry the
        // app's working settings: a default copy here would reset the master
        // (and `apply_settings` would snap zoom/light mode back) on the next
        // close.
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, Vec::new(), Vec::new());
        app.settings.zoom = 1.5;
        app.settings.light_mode = 2;
        let m = Menu::open_confirm_discard(app.settings.clone(), None);
        assert_eq!(m.settings.zoom, 1.5, "the hop's menu carries the working settings");
        assert_eq!(m.settings.light_mode, 2);
        app.menu = Some(m);
        app.park_menu();
        assert_eq!(app.settings.zoom, 1.5, "the hop kept the master copy");
        assert_eq!(app.settings.light_mode, 2);
        assert_eq!(app.zoom, 1.5, "apply_settings kept the configured zoom");
        assert_eq!(app.light_mode, tr_core::lighting::LightMode::ALL[2]);
    }

    #[test]
    fn back_navigates_to_the_parent_screen() {
        let mut m = menu(Page::General);
        m.activate(5);
        assert_eq!(m.page, Page::Settings);
        let mut m = menu(Page::Settings);
        m.activate(7);
        assert_eq!(m.page, Page::Main);
        let mut m = menu(Page::Video);
        m.activate(10);
        assert_eq!(m.page, Page::Settings);
    }

    /// AUDIT 4 c6732 — C# 1.4.6.2 menuMode 1127 row 2 (`Lang.menu[222]`) plays
    /// sound 10 (`Main.cs:52034`) and opens the menuMode 888
    /// `ManageControlsMenu` UIState (`:52035-52036`). The row routes to
    /// `Action::ManageControls`, which mounts the ported `UIManageControls`
    /// panel (`ui/manage_controls.rs`) over the Controls page; Back returns to
    /// 1127 (`UIManageControls.cs:951`).
    #[test]
    fn controls_keybindings_row_opens_manage_controls() {
        let mut m = menu(Page::Controls);
        assert!(matches!(m.activate(2), Action::ManageControls));
        assert_eq!(m.page, Page::Controls, "menuMode 1127 stays under 888");
        assert!(m.hint.is_none(), "the real ManageControls panel, not a hint");
        assert_eq!(m.take_cue(), Some("Menu_Open"), "vanilla `:52034` sound 10");
    }

    #[test]
    fn tr_page_numeric_names_resolve_the_p5_screens() {
        // Every new screen is screenshot-able as `TR_PAGE=<menuMode>` (plan
        // Task 1); the word aliases keep working and unknown names resolve to
        // nothing (the page stays on the main menu).
        assert_eq!(Menu::page_from_name("26"), Some(Page::Volume));
        assert_eq!(Menu::page_from_name("28"), Some(Page::Parallax));
        assert_eq!(Menu::page_from_name("1125"), Some(Page::Cursor));
        assert_eq!(Menu::page_from_name("25"), Some(Page::CursorColor));
        assert_eq!(Menu::page_from_name("252"), Some(Page::BorderColor));
        assert_eq!(Menu::page_from_name("111"), Some(Page::Resolution));
        assert_eq!(Menu::page_from_name("2008"), Some(Page::Effects));
        assert_eq!(Menu::page_from_name("1213"), Some(Page::Language));
        assert_eq!(Menu::page_from_name("1212"), Some(Page::LanguageInitial));
        assert_eq!(Menu::page_from_name("1127"), Some(Page::Controls));
        assert_eq!(Menu::page_from_name("27"), Some(Page::Keybindings));
        assert_eq!(Menu::page_from_name("272727"), Some(Page::MapKeys));
        assert_eq!(Menu::page_from_name("12"), Some(Page::Multiplayer));
        assert_eq!(Menu::page_from_name("13"), Some(Page::JoinIp));
        assert_eq!(Menu::page_from_name("131"), Some(Page::JoinPort));
        assert_eq!(Menu::page_from_name("30"), Some(Page::HostPassword));
        assert_eq!(Menu::page_from_name("31"), Some(Page::JoinPassword));
        assert_eq!(Menu::page_from_name("889"), Some(Page::ServerSettings));
        assert_eq!(Menu::page_from_name("Settings"), Some(Page::Settings));
        assert_eq!(Menu::page_from_name("VIDEO"), Some(Page::Video));
        assert_eq!(Menu::page_from_name("nonsense"), None);
    }

    #[test]
    fn p5_pages_register_layouts_and_parents() {
        // The layout constants come from the Task 2-6 tables.
        let volume = Page::Volume.layout();
        assert_eq!((volume.y0, volume.row, volume.scale), (200.0, 10.0, 1.0));
        let parallax = Page::Parallax.layout();
        assert_eq!((parallax.y0, parallax.row, parallax.scale), (240.0, 60.0, 1.0));
        let cursor = Page::Cursor.layout();
        assert_eq!((cursor.y0, cursor.row, cursor.scale), (232.0, 38.0, 0.73));
        let color = Page::CursorColor.layout();
        assert_eq!((color.y0, color.row, color.scale), (200.0, 10.0, 1.0));
        let resolution = Page::Resolution.layout();
        assert_eq!((resolution.y0, resolution.row, resolution.scale), (210.0, 55.0, 0.85));
        let effects = Page::Effects.layout();
        assert_eq!((effects.y0, effects.row, effects.scale), (210.0, 28.0, 0.6));
        let language = Page::Language.layout();
        assert_eq!((language.y0, language.row, language.scale), (200.0, 26.0, 0.65));
        let initial = Page::LanguageInitial.layout();
        assert_eq!((initial.y0, initial.row, initial.scale), (200.0, 30.0, 0.65));
        let controls = Page::Controls.layout();
        assert_eq!((controls.y0, controls.row, controls.scale), (250.0, 52.0, 0.78));
        let keybindings = Page::Keybindings.layout();
        assert_eq!((keybindings.y0, keybindings.row, keybindings.scale), (176.0, 22.0, 0.45));
        let map_keys = Page::MapKeys.layout();
        assert_eq!((map_keys.y0, map_keys.row, map_keys.scale), (200.0, 30.0, 0.55));
        let join_ip = Page::JoinIp.layout();
        assert_eq!((join_ip.y0, join_ip.row, join_ip.scale), (180.0, 30.0, 1.0));
        let join_port = Page::JoinPort.layout();
        assert_eq!((join_port.y0, join_port.row, join_port.scale), (250.0, 80.0, 1.0));
        let server = Page::ServerSettings.layout();
        assert_eq!((server.y0, server.row, server.scale), (200.0, 60.0, 1.0));
        // The Back rows of the Task 2-6 tables.
        assert_eq!(Menu::parent(Page::Volume), Some(Page::Settings));
        assert_eq!(Menu::parent(Page::Parallax), Some(Page::Video));
        assert_eq!(Menu::parent(Page::Cursor), Some(Page::Settings));
        assert_eq!(Menu::parent(Page::CursorColor), Some(Page::Cursor));
        assert_eq!(Menu::parent(Page::BorderColor), Some(Page::Cursor));
        assert_eq!(Menu::parent(Page::Resolution), Some(Page::Video));
        assert_eq!(Menu::parent(Page::Effects), Some(Page::Video));
        assert_eq!(Menu::parent(Page::Language), Some(Page::Settings));
        assert_eq!(Menu::parent(Page::LanguageInitial), None);
        assert_eq!(Menu::parent(Page::Controls), Some(Page::Settings));
        assert_eq!(Menu::parent(Page::Keybindings), Some(Page::Settings));
        assert_eq!(Menu::parent(Page::MapKeys), Some(Page::Settings));
        assert_eq!(Menu::parent(Page::JoinIp), Some(Page::Multiplayer));
        // 1.4.6.2's other Back targets are explicit actions in `Menu::key`
        // (not page parents): 131 Back -> menuMode 1 (`Main.cs:52333-52338`,
        // `Action::CharSelect`); 30 Back -> `ExitServerPasswordMenu`
        // (`:50061-50065` -> `:53419-53430`, `Action::ExitServerPassword`);
        // 31 Back -> `CanceledGivingServerPassword` (`:49938-49942` ->
        // `:53337-53343`, `Action::CancelGivingPassword`); 889 Back ->
        // menuMode 6 (`:50149-50152`, `Action::OpenWorldSelect`).
        assert_eq!(Menu::parent(Page::JoinPort), None);
        assert_eq!(Menu::parent(Page::HostPassword), None);
        assert_eq!(Menu::parent(Page::JoinPassword), None);
        assert_eq!(Menu::parent(Page::ServerSettings), None);
    }

    #[test]
    fn volume_screen_matches_the_vanilla_rows() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        // `Main.cs:51732-51750`: `array9 = ["", Lang.menu[65], Lang.menu[5]]`,
        // `array4 = [0, 10, 250]`, `array[1] = true`.
        let items = menu(Page::Volume).items();
        let labels: Vec<&str> = items.iter().map(|i| i.label.as_str()).collect();
        let expected = ["".to_string(), crate::lang::menu(65), crate::lang::menu(5)];
        assert_eq!(labels, expected);
        let ys: Vec<f32> = items.iter().map(|i| i.y).collect();
        assert_eq!(ys, [0.0, 10.0, 250.0]);
        assert!(items[1].header, "array[1] = true");
        assert!(!items[0].header && !items[2].header);
        // Back opens 11 (`Main.cs:51744-51749`).
        let mut m = menu(Page::Volume);
        m.activate(2);
        assert_eq!(m.page, Page::Settings);
    }

    #[test]
    fn parallax_screen_matches_the_vanilla_rows() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        // `Main.cs:51751-51770`: `array9 = ["", Lang.menu[52], Lang.menu[5]]`,
        // `array4 = [0, 10, 170]`, `array[1] = true`.
        let items = menu(Page::Parallax).items();
        let labels: Vec<&str> = items.iter().map(|i| i.label.as_str()).collect();
        let expected = ["".to_string(), crate::lang::menu(52), crate::lang::menu(5)];
        assert_eq!(labels, expected);
        let ys: Vec<f32> = items.iter().map(|i| i.y).collect();
        assert_eq!(ys, [0.0, 10.0, 170.0]);
        assert!(items[1].header, "array[1] = true");
        // Back opens 1111 (`Main.cs:51764-51769`).
        let mut m = menu(Page::Parallax);
        m.activate(2);
        assert_eq!(m.page, Page::Video);
    }

    /// F17 — `Main.cs:52974`: the menuMode 28 slider title is
    /// `Lang.menu[52].Value + ": " + Main.bgScroll`. The old literal
    /// `"Parallax: N"` stayed English under every culture.
    #[test]
    fn the_parallax_label_follows_the_culture() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::Russian);
        crate::lang::set_language(tr_core::localization::GameCulture::Russian);
        // `LegacyMenu["52"]` = "Параллакс" in the ru-RU legacy lang file
        // (`Terraria.Localization.Content.ru-RU.Legacy.json:694`; the en-US
        // twin is "Parallax") — the label follows the culture.
        assert_eq!(crate::lang::menu(52), "Параллакс");
        assert_eq!(parallax_label(40), "Параллакс: 40");
        // The manager is process-global: restore English for the suite.
        crate::lang::set_language(tr_core::localization::GameCulture::English);
    }

    #[test]
    fn volume_and_parallax_rows_navigate_from_their_parents() {
        // The Settings "Volume" row and the Video "Parallax" row open 26 and 28
        // (`Main.cs:51104-51108`, `:51368-51372`).
        let mut m = menu(Page::Settings);
        m.activate(3);
        assert_eq!(m.page, Page::Volume);
        assert!(m.hint.is_none());
        let mut m = menu(Page::Video);
        m.activate(1);
        assert_eq!(m.page, Page::Parallax);
        assert!(m.hint.is_none());
    }

    #[test]
    fn volume_percent_rounds_ties_to_even() {
        // `Math.Round(0.125f * 100f)` = `Math.Round(12.5)` = 12 — ties to even,
        // so half-up would wrongly print "13%" (Review Focus 2).
        assert_eq!(volume_percent(0.125), "12%");
        assert_eq!(volume_percent(0.75), "75%");
        assert_eq!(volume_percent(1.0), "100%");
        assert_eq!(volume_percent(0.0), "0%");
        // 0.135 is not a tie in f32 (0.135 * 100 = 13.5000005): it rounds up.
        assert_eq!(volume_percent(0.135), "14%");
    }

    #[test]
    fn slider_label_color_repeats_the_red_channel() {
        assert_eq!(slider_label_color(255), [255, 255, 255, 255]);
        // b = (255 + 2*85)/3 = 141, r = (255 + 141)/2 = 198; the final
        // `new Color((byte)num85, (byte)num85, (byte)num85, (byte)num84)`
        // repeats `color10.R` for G and B (`Main.cs:52905-52911`) — the G/B
        // twins at `:52903-52904` are dead stores.
        assert_eq!(slider_label_color(85), [198, 198, 198, 255]);
    }

    #[test]
    fn menu_row_tint_quantises_like_main_cs_53079() {
        // White backdrop (b = 255, lifted = 255), menuItemScale = 0.8:
        // `num104 = (int)(255f * (0.8f * 2f - 1f)) = 153` (`Main.cs:53079`).
        let (tint, shadow) = menu_row_tint(255, 0.8, false, false);
        assert_eq!(tint, [153.0 / 255.0, 153.0 / 255.0, 153.0 / 255.0, 153.0 / 255.0]);
        assert_eq!(shadow, [0.0, 0.0, 0.0, 153.0 / 255.0]);
        // Focused (`:53101-53104`): integer lerps 153 -> 214 / 190 / 61.
        let (tint, _) = menu_row_tint(255, 0.8, false, true);
        assert_eq!(
            tint,
            [214.0 / 255.0, 190.0 / 255.0, 61.0 / 255.0, 153.0 / 255.0]
        );
        // `array[]` heading forces `num104 = 255` (`:53080-53083`).
        let (tint, shadow) = menu_row_tint(255, 0.8, true, false);
        assert_eq!(tint, [1.0, 1.0, 1.0, 1.0]);
        assert_eq!(shadow, [0.0, 0.0, 0.0, 1.0]);
        // Odd backdrop: `backdrop_r = 2` -> b = (255 + 4)/3 = 86; the lifted
        // channel is integer `(255 + 86) / 2 = 170` (`:53075-53077`), so the dim
        // is `170 - (255 - 153) = 68`, not the old f32 68.5.
        let (tint, _) = menu_row_tint(2, 0.8, false, false);
        assert_eq!(tint[0], 68.0 / 255.0);
    }

    #[test]
    fn headings_never_take_the_hover_focus() {
        // The C# hit-test answers `focusMenu = -1` for the non-clickable rows
        // (`if (array[num99] || array2[num99])`, `Main.cs:53176-53180`), so a
        // pointer over a title neither highlights it nor moves the cursor.
        let mut m = menu(Page::Parallax);
        m.selected = 0;
        // Boxes in `items()` order: row 0 is the empty label, row 1 the
        // "Parallax" title (`heading()`), row 2 "Back".
        m.boxes.push([0.0, 240.0, 1600.0, 30.0]);
        m.boxes.push([0.0, 300.0, 1600.0, 30.0]);
        m.boxes.push([0.0, 360.0, 1600.0, 30.0]);
        m.update_hover(Vec2::new(500.0, 310.0));
        assert!(m.hover.is_none());
        assert_eq!(m.selected, 0);
        m.update_hover(Vec2::new(500.0, 370.0));
        assert_eq!(m.hover, Some(2));
        assert_eq!(m.selected, 2);
    }

    #[test]
    fn volume_drag_sticks_and_releases() {
        let mut m = menu(Page::Volume);
        // The music bar: right_x = 800 - 40 + 37 = 797 (`Main.cs:52866`), centre
        // y 320 - 18 + 30 = 332 (`:52867`, `:52919`) — rect [619, 324, 178, 16],
        // hit [624, 324, 168, 16]. Press while hovering: the first frame takes
        // the lock from the hover (`Main.cs:52922-52925`, `:52955-52958`); the
        // store waits for the lock it checks (`:52926-52928`).
        m.mouse_down = true;
        m.mouse = Vec2::new(708.0, 332.0); // 84 px into the hit box: value 0.5
        m.drag_volume_screen(1600.0);
        assert_eq!(m.bar_grab, Some(0));
        assert!(m.bar_dragging, "a press on a bar is a drag");
        // The store waits for the lock it checks (`Main.cs:52926-52928`), so the
        // first frame leaves the bar at the default — vanilla's 1f
        // (`Main.cs:1456`), not the port's old 0.75.
        assert!((m.settings.music_volume - 1.0).abs() < 1e-6);
        m.drag_volume_screen(1600.0);
        assert!((m.settings.music_volume - 0.5).abs() < 1e-6);
        // Sticky: dragging out past the bar's right edge keeps following — 797
        // reads 1.0 through the positional clamp (`IngameOptions.cs:1595-1605`).
        m.mouse = Vec2::new(797.0, 332.0);
        m.drag_volume_screen(1600.0);
        assert_eq!(m.settings.music_volume, 1.0);
        // Releasing clears the lock (`Main.cs:52915-52918`) — the pointer sits
        // outside the hit box here (797 > 624 + 168), so no hover re-takes it.
        m.mouse_down = false;
        m.drag_volume_screen(1600.0);
        assert_eq!(m.bar_grab, None);
        assert!(!m.bar_dragging, "release ends the drag");
        // The next press in the sound bar grabs the second id.
        m.mouse = Vec2::new(708.0, 362.0);
        m.mouse_down = true;
        m.drag_volume_screen(1600.0);
        assert_eq!(m.bar_grab, Some(1));
        m.drag_volume_screen(1600.0);
        assert!((m.settings.sound_volume - 0.5).abs() < 1e-6);
        // The ambient bar stayed put throughout — at vanilla's 1f default
        // (`Main.cs:1458`).
        assert!((m.settings.ambient_volume - 1.0).abs() < 1e-6);
        // Hover alone re-latches `rightLock` (`Main.cs:52955-52958`) but is NOT
        // a press-drag: `bar_dragging` stays false, so no per-frame
        // `Settings::save()` fires while the cursor rests on a bar.
        m.mouse_down = false;
        m.mouse = Vec2::new(708.0, 332.0);
        m.drag_volume_screen(1600.0);
        assert_eq!(m.bar_grab, Some(0), "hover re-takes the lock");
        assert!(!m.bar_dragging, "hover is not a drag");
        m.drag_volume_screen(1600.0);
        assert_eq!(m.bar_grab, Some(0));
        assert!(!m.bar_dragging, "hover frames never arm the save gate");
    }

    #[test]
    fn parallax_drag_maps_value_to_the_scroll() {
        // `(int)(num101 * 100f)` (`Main.cs:53028`): a 0.37 bar value stores
        // bgScroll 37; the backdrop then scrolls by `cave_parallax(37) = 0.926`
        // (the mapping is pinned against `main.rs`'s own test).
        assert_eq!((0.37f32 * 100.0) as u8, 37);
        let mut m = menu(Page::Parallax);
        // Mid-bar press: right_x = 800 - 40 = 760 (`Main.cs:53019`), centre y
        // 412 — the hit box starts 5 px in, so x = 587 + 84 reads 0.5.
        m.mouse_down = true;
        m.mouse = Vec2::new(671.0, 412.0);
        m.drag_parallax_screen(1600.0);
        assert_eq!(m.bar_grab, Some(3));
        m.drag_parallax_screen(1600.0);
        assert_eq!(m.settings.parallax_scroll, 50);
        // The bar shows `bgScroll / 100` back (`Main.cs:53021`).
        assert!((m.settings.parallax_scroll as f32 / 100.0 - 0.5).abs() < 1e-6);
        // Releasing the button does not drop the lock while the pointer still
        // rides the bar — the hover re-takes `rightLock` every frame
        // (`Main.cs:53032-53034`); it clears once the pointer leaves
        // (`:53015-53018`).
        m.mouse_down = false;
        m.drag_parallax_screen(1600.0);
        assert_eq!(m.bar_grab, Some(3), "hover keeps the lock");
        m.mouse = Vec2::new(100.0, 100.0);
        m.drag_parallax_screen(1600.0);
        assert_eq!(m.bar_grab, None);
    }

    #[test]
    fn cursor_screen_matches_the_vanilla_rows() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        // `Main.cs:51612-51687`: `num5 = 7`, `array4[6] = 18`, every `array7`
        // 0.73. The defaults column: a fresh `Menu` shows Toggle [121] (the
        // `:2191` default) and Disabled [216] (the `Player.cs:327` default).
        // The lock-on row reads "Clearest Line" [234], not the plan's Focus
        // Target: `LoadSettings` clamps the keyless -1 to 0 and remaps
        // FocusTarget to ThreeDS (`Main.cs:4762-4766`), so a fresh boot never
        // sits on FocusTarget.
        let items = menu(Page::Cursor).items();
        let expected = [
            crate::lang::menu(64),
            crate::lang::menu(217),
            crate::lang::menu(121),
            crate::lang::menu(213),
            crate::lang::menu(216),
            crate::lang::menu(234),
            crate::lang::menu(5),
        ];
        let labels: Vec<String> = items.iter().map(|i| i.label.clone()).collect();
        assert_eq!(labels, expected);
        let ys: Vec<f32> = items.iter().map(|i| i.y).collect();
        assert_eq!(ys, [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 18.0]);
        assert!(items.iter().all(|i| i.scale == 0.73));
        assert!(!items[0].header && !items[6].header);
        // The toggled twins (`Main.cs:51641-51660`): `? 122 : 121` /
        // `? 214 : 213` / `? 215 : 216`.
        let mut m = menu(Page::Cursor);
        m.settings.smart_cursor_toggle = false;
        m.settings.smart_axe_first = true;
        m.settings.smart_blocks = true;
        m.settings.lock_on_priority = 1;
        let labels: Vec<String> = m.items().iter().map(|i| i.label.clone()).collect();
        assert_eq!(labels[2], crate::lang::menu(122));
        assert_eq!(labels[3], crate::lang::menu(214));
        assert_eq!(labels[4], crate::lang::menu(215));
        assert_eq!(labels[5], crate::lang::menu(233));
    }

    #[test]
    fn colour_screens_match_the_vanilla_rows() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        // `Main.cs:51688-51709` / `:51710-51731`: `num5 = 3`,
        // `array9 = ["", Lang.menu[64]/[217], Lang.menu[5]]`,
        // `array4 = [0, 10, 250]`, `array[1] = true`; Back opens 1125.
        for (page, header) in [
            (Page::CursorColor, crate::lang::menu(64)),
            (Page::BorderColor, crate::lang::menu(217)),
        ] {
            let items = menu(page).items();
            let expected: Vec<String> =
                vec!["".to_string(), header, crate::lang::menu(5)];
            let labels: Vec<String> = items.iter().map(|i| i.label.clone()).collect();
            assert_eq!(labels, expected);
            let ys: Vec<f32> = items.iter().map(|i| i.y).collect();
            assert_eq!(ys, [0.0, 10.0, 250.0]);
            assert!(items[1].header, "array[1] = true");
            assert!(!items[0].header && !items[2].header);
        }
        let mut m = menu(Page::CursorColor);
        m.activate(2);
        assert_eq!(m.page, Page::Cursor);
        let mut m = menu(Page::BorderColor);
        m.activate(2);
        assert_eq!(m.page, Page::Cursor);
    }

    #[test]
    fn colour_rows_seed_sel_color_and_navigate() {
        // Rows 0-1 (`Main.cs:51622-51639`): `selColor = mouseColor` → 25,
        // `selColor = MouseBorderColor` → 252; the Settings "Cursor" row opens
        // 1125.
        let mut m = menu(Page::Cursor);
        m.settings.mouse_color = [10, 20, 30, 255];
        m.settings.mouse_border_color = [1, 2, 3, 4];
        m.activate(0);
        assert_eq!(m.page, Page::CursorColor);
        assert_eq!(m.sel_color, [10, 20, 30, 255]);
        let mut m = menu(Page::Cursor);
        m.settings.mouse_color = [10, 20, 30, 255];
        m.settings.mouse_border_color = [1, 2, 3, 4];
        m.activate(1);
        assert_eq!(m.page, Page::BorderColor);
        assert_eq!(m.sel_color, [1, 2, 3, 4]);
        let mut m = menu(Page::Settings);
        m.activate(4);
        assert_eq!(m.page, Page::Cursor);
        assert!(m.hint.is_none());
    }

    #[test]
    fn sel_color_seeds_white_like_main_cs_2617() {
        // `Main.cs:2617`: `public static Color selColor = Color.White;`
        // (255, 255, 255, 255) — entering 25/252 directly must not start black.
        let m = Menu::new(Settings::default(), "Test".into());
        assert_eq!(m.sel_color, [255, 255, 255, 255]);
    }

    #[test]
    fn lock_on_cycles_to_target_closest_not_focus_target() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        // `LockOnHelper.CycleUseModes` (`GameInput/LockOnHelper.cs:104-118`): FocusTarget
        // → TargetClosest → ThreeDS → TargetClosest — the vanilla quirk pins
        // the third hop to 1, not 0.
        let mut m = menu(Page::Cursor);
        m.settings.lock_on_priority = 0;
        m.activate(5);
        assert_eq!(m.settings.lock_on_priority, 1);
        m.activate(5);
        assert_eq!(m.settings.lock_on_priority, 2);
        m.activate(5);
        assert_eq!(
            m.settings.lock_on_priority, 1,
            "ThreeDS cycles to TargetClosest, not FocusTarget"
        );
        assert_eq!(m.items()[5].label, crate::lang::menu(233));
    }

    #[test]
    fn smart_cursor_rows_flip_their_settings() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        // `Main.cs:51642-51646` / `:51649-51653` / `:51656-51660`.
        let mut m = menu(Page::Cursor);
        m.activate(2);
        assert!(!m.settings.smart_cursor_toggle);
        assert_eq!(m.items()[2].label, crate::lang::menu(122));
        m.activate(3);
        assert!(m.settings.smart_axe_first);
        m.activate(4);
        assert!(m.settings.smart_blocks);
    }

    #[test]
    fn hsl_bars_seed_from_sel_color() {
        // `Main.cs:52501-52512`: the `-1f` bars take `rgbToHsl(selColor)` and
        // `selColor.A / 255f` on the first slider frame — asserted through
        // `color.rs`'s own tested `rgb_to_hsl`, not literals.
        let mut bars = sliders::HslBars { h: -1.0, s: -1.0, l: -1.0, a: -1.0 };
        seed_hsl_bars([255, 50, 95, 255], &mut bars);
        let (h, s, l) = color::rgb_to_hsl([255, 50, 95, 255]);
        assert_eq!(bars.h, h as f32);
        assert_eq!(bars.s, s as f32);
        assert_eq!(bars.l, l as f32);
        // Hand-computed anchors for (255, 50, 95): h = 1185/1230 (not the
        // plan's 0.9556), s = 1, l = 305/510.
        assert!((bars.h - 1185.0 / 1230.0).abs() < 1e-6);
        assert!((bars.s - 1.0).abs() < 1e-6);
        assert!((bars.l - 305.0 / 510.0).abs() < 1e-6);
        assert_eq!(bars.a, 1.0);
        // The HSL round trip is byte-exact for the default cursor colour, so
        // the entry-frame recompose leaves it alone.
        assert_eq!(color::hsl_to_rgb(h, s, l, 255), [255, 50, 95, 255]);
        // A border colour seeds the alpha bar from its stored byte
        // (`(float)(int)selColor.A / 255f`).
        let mut bars = sliders::HslBars { h: -1.0, s: -1.0, l: -1.0, a: -1.0 };
        seed_hsl_bars([64, 64, 64, 64], &mut bars);
        assert!((bars.a - 64.0 / 255.0).abs() < 1e-6);
        assert_eq!(bars.h, 0.0, "grey has no hue");
        // Already-seeded bars stay put (`Main.cs:52513-52519` else branch).
        let mut bars = sliders::HslBars { h: 0.25, s: 0.5, l: 0.75, a: 0.5 };
        seed_hsl_bars([255, 50, 95, 255], &mut bars);
        assert_eq!(bars, sliders::HslBars { h: 0.25, s: 0.5, l: 0.75, a: 0.5 });
    }

    #[test]
    fn menu_25_floors_luminosity_and_252_does_not() {
        // `Main.cs:52583-52587` (`num60 = 0.15`, `0f` for 252) with the
        // `:52603-52616` store: a grab from inside the row clamps to 0 left of
        // the bar, then re-floors — 0.15 on 25, 0.0 on 252.
        for (alpha_bar, floor) in [(false, 0.15f32), (true, 0.0f32)] {
            let mut bars = sliders::HslBars { h: -1.0, s: -1.0, l: -1.0, a: -1.0 };
            seed_hsl_bars([64, 64, 64, 64], &mut bars);
            let mut grab = 0u8;
            let left = sliders::color_slider_left(1600.0);
            let tops = sliders::color_slider_tops(320.0);
            // Press mid-row to take the sticky grab (`Main.cs:52603-52606`).
            let mouse = Vec2::new(left + 89.0, tops[2] + 8.0);
            sliders::color_sliders_update(
                1600.0, 320.0, &mut bars, floor, alpha_bar, mouse, true, false, false, &mut grab,
            );
            assert_eq!(grab, 3);
            // Drag far left while held: the sticky grab clamps to 0 and the
            // floor applies.
            let mouse = Vec2::new(left - 20.0, tops[2] + 8.0);
            sliders::color_sliders_update(
                1600.0, 320.0, &mut bars, floor, alpha_bar, mouse, true, false, false, &mut grab,
            );
            assert_eq!(bars.l, floor, "lum floor {floor}");
        }
    }

    #[test]
    fn menu_252_stores_alpha_and_25_leaves_it_255() {
        // `Main.cs:52664-52668`: `selColor = hslToRgb(h, s, l)`, then — only
        // when the alpha bar shows (252) — `selColor.A = (byte)(aBar * 255f)`.
        let mut bars = sliders::HslBars { h: -1.0, s: -1.0, l: -1.0, a: -1.0 };
        seed_hsl_bars([64, 64, 64, 64], &mut bars);
        let mut grab = 0u8;
        let left = sliders::color_slider_left(1600.0);
        let tops = sliders::color_slider_tops(320.0);
        // Drag the alpha row to t = 0.5 (`Main.cs:52642-52655`).
        let mouse = Vec2::new(left + 89.0, tops[3] + 8.0);
        sliders::color_sliders_update(
            1600.0, 320.0, &mut bars, 0.0, true, mouse, true, false, false, &mut grab,
        );
        assert_eq!(grab, 4);
        assert!((bars.a - 0.5).abs() < 1e-6);
        // 252 recomposes with the dragged alpha: (byte)(0.5f * 255f) = 127.
        assert_eq!(recompose_sel_color(true, &bars)[3], 127);
        // 25 always recomposes opaque (the 3-arg `hslToRgb` defaults `a` to 255).
        assert_eq!(recompose_sel_color(false, &bars)[3], 255);
    }

    #[test]
    fn one_frame_of_the_colour_screens_recomposes_byte_exact() {
        // The full state sequence of a no-input frame: seed, update with the
        // pointer outside every hit box, recompose — the stored colours survive
        // the HSL round trip byte-exactly, so opening a colour screen and
        // leaving it never drifts the settings.
        for (sel, alpha_bar) in [([255u8, 50, 95, 255], false), ([64, 64, 64, 64], true)] {
            let mut bars = sliders::HslBars { h: -1.0, s: -1.0, l: -1.0, a: -1.0 };
            seed_hsl_bars(sel, &mut bars);
            let mut grab = 0u8;
            sliders::color_sliders_update(
                1600.0,
                320.0,
                &mut bars,
                if alpha_bar { 0.0 } else { 0.15 },
                alpha_bar,
                Vec2::new(10.0, 10.0),
                true,
                false,
                false,
                &mut grab,
            );
            assert_eq!(grab, 0, "no hit box at (10, 10)");
            assert_eq!(recompose_sel_color(alpha_bar, &bars), sel);
        }
    }

    #[test]
    fn resolution_screen_matches_the_vanilla_rows() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        // `Main.cs:51538-51611`: `num2 = 210`, `num4 = 55` (`:51544-51545`),
        // every `array7` 0.85 (`:51540-51543`); `array4 = 100` on Apply
        // (`:51581`) and Back (`:51599`). A fresh `Menu` seeds the pending
        // display from `Settings` (`Main.LoadSettings`, `:4292-4320`); the
        // App re-seeds it from the live window on entry.
        let m = menu(Page::Resolution);
        let d = m.display;
        let expected = [
            format!("{}: {}x{}", crate::lang::menu(73), d.width, d.height),
            crate::lang::menu(if d.borderless { 245 } else { 246 }),
            crate::lang::menu(if d.fullscreen { 49 } else { 50 }),
            crate::lang::menu(134),
            crate::lang::menu(5),
        ];
        let items = m.items();
        let labels: Vec<String> = items.iter().map(|i| i.label.clone()).collect();
        assert_eq!(labels, expected);
        let ys: Vec<f32> = items.iter().map(|i| i.y).collect();
        assert_eq!(ys, [0.0, 0.0, 0.0, 100.0, 100.0]);
        assert!(items.iter().all(|i| i.scale == 0.85));
        assert!(!items.iter().any(|i| i.header));
        // Draw y = `num2 + num4 * i + array4[i]` (`Main.cs:53155`): Apply at
        // 210 + 55*3 + 100 = 475, Back at 210 + 55*4 + 100 = 530.
        let layout = Page::Resolution.layout();
        let draw_y = |i: usize, items: &[Item]| layout.y0 + layout.row * i as f32 + items[i].y;
        assert_eq!(draw_y(3, &items), 475.0);
        assert_eq!(draw_y(4, &items), 530.0);
        // Rows 0-3 drive the shared display helpers (`ui/ingame_options.rs`):
        // cycle resolution (12, `:51550`), toggle borderless (12, `:51570`),
        // toggle fullscreen (silent, `ToggleFullScreen`), Apply (11, `:51594`).
        // Apply/Back open 1111 (the Video page); the App applies the pending
        // mode before the hop.
        let mut m = menu(Page::Resolution);
        assert!(matches!(m.activate(0), Action::CycleResolution));
        assert_eq!(m.take_cue(), Some("Menu_Tick"));
        assert!(matches!(m.activate(1), Action::ToggleBorderless));
        assert_eq!(m.take_cue(), Some("Menu_Tick"));
        assert!(matches!(m.activate(2), Action::ToggleFullscreen));
        assert_eq!(m.take_cue(), None, "SetDisplayMode is silent");
        assert!(matches!(m.activate(3), Action::ApplyDisplay));
        assert_eq!(m.take_cue(), Some("Menu_Close"));
        assert_eq!(m.page, Page::Resolution, "the App applies and opens 1111");
        m.activate(4);
        assert_eq!(m.page, Page::Video);
        assert!(m.hint.is_none());
        // The labels flip with the shared `DisplayState` (`Main.cs:51567`, `:51575`).
        let mut m = menu(Page::Resolution);
        m.display.borderless = true;
        m.display.fullscreen = true;
        let items = m.items();
        assert_eq!(items[1].label, crate::lang::menu(245), "`PendingBorderlessState`");
        assert_eq!(items[2].label, crate::lang::menu(49), "`IsFullScreen`");
    }

    #[test]
    fn resolution_row_tracks_the_pending_display_state() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        // `Main.cs:51547` concatenates the pending resolution; the App seeds
        // `Menu.display` from the live window (`sync_display`).
        let mut m = menu(Page::Resolution);
        m.display.width = 1280;
        m.display.height = 720;
        assert_eq!(m.items()[0].label, format!("{}: 1280x720", crate::lang::menu(73)));
    }

    #[test]
    fn effects_screen_matches_the_vanilla_rows() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        // `Main.cs:51466-51537`: `num2 = 210`, `num4 = 28`, `num5 = 9` with
        // `array4[num5 - 1] = 24` (`:51468-51471`) — but `array9[8]` stays
        // null and the item loop skips it (`Main.cs:53040`), so there are
        // eight visible rows and Back draws at `210 + 28*7` = 406, not 458
        // (Review Focus 3: porting "9 rows" draws a phantom duplicate).
        let m = menu(Page::Effects);
        let items = m.items();
        assert_eq!(items.len(), 8, "the phantom ninth row is skipped");
        let expected = [
            crate::lang::text("UI.Effects"),
            crate::lang::text_args("GameUI.StormEffects", &[crate::lang::text("GameUI.Enabled")]),
            crate::lang::text_args("GameUI.ForegroundSunlightEffects", &[crate::lang::text("GameUI.Enabled")]),
            crate::lang::text_args("GameUI.HeatDistortion", &[crate::lang::text("GameUI.Enabled")]),
            crate::lang::text_args("GameUI.WaveQuality", &[crate::lang::text("GameUI.QualityHigh")]),
            crate::lang::text_args("GameUI.ScreenShake", &[crate::lang::text("GameUI.Enabled")]),
            crate::lang::text("UI.FlashyEffectsWorldOn"),
            crate::lang::menu(5),
        ];
        let labels: Vec<String> = items.iter().map(|i| i.label.clone()).collect();
        assert_eq!(labels, expected);
        let ys: Vec<f32> = items.iter().map(|i| i.y).collect();
        assert_eq!(ys, [-8.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
        // `array7` 0.6 with the header at 0.7 (`Main.cs:51472-51479`).
        assert!(items[1..].iter().all(|i| i.scale == 0.6));
        assert_eq!(items[0].scale, 0.7);
        assert!(items[0].header, "array[0] = true");
        assert!(!items[7].header);
        // Draw y = `num2 + num4 * i + array4[i]` (`Main.cs:53155`).
        let layout = Page::Effects.layout();
        let draw_y = |i: usize| layout.y0 + layout.row * i as f32 + items[i].y;
        assert_eq!(draw_y(0), 202.0, "array4[0] -= 8");
        assert_eq!(draw_y(1), 238.0);
        assert_eq!(draw_y(7), 406.0, "Back sits at 406, not 458");
    }

    #[test]
    fn effects_rows_toggle_the_six_settings() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        // `Main.cs:51483-51500`, `:51510-51513`, `:51517-51520`, `:51524-51527`
        // flip the flags; `:51513` cycles `WaveQuality = (q + 1) % 4`.
        let mut m = menu(Page::Effects);
        m.activate(1);
        assert!(!m.settings.use_storm_effects);
        assert_eq!(m.items()[1].label, crate::lang::text_args("GameUI.StormEffects", &[crate::lang::text("GameUI.Disabled")]));
        m.activate(2);
        assert!(!m.settings.foreground_sunlight);
        assert_eq!(m.items()[2].label, crate::lang::text_args("GameUI.ForegroundSunlightEffects", &[crate::lang::text("GameUI.Disabled")]));
        m.activate(3);
        assert!(!m.settings.use_heat_distortion);
        assert_eq!(m.items()[3].label, crate::lang::text_args("GameUI.HeatDistortion", &[crate::lang::text("GameUI.Disabled")]));
        m.activate(5);
        assert!(!m.settings.use_screen_shake);
        assert_eq!(m.items()[5].label, crate::lang::text_args("GameUI.ScreenShake", &[crate::lang::text("GameUI.Disabled")]));
        m.activate(6);
        assert!(!m.settings.flashy_effects_world);
        assert_eq!(m.items()[6].label, crate::lang::text("UI.FlashyEffectsWorldOff"));
        // The wave cycle: 3 High -> 0 Off -> 1 Low -> 2 Medium -> 3 High.
        assert_eq!(m.settings.wave_quality, 3);
        m.activate(4);
        assert_eq!(m.settings.wave_quality, 0);
        assert_eq!(m.items()[4].label, crate::lang::text_args("GameUI.WaveQuality", &[crate::lang::text("GameUI.QualityOff")]));
        m.activate(4);
        assert_eq!(m.settings.wave_quality, 1);
        assert_eq!(m.items()[4].label, crate::lang::text_args("GameUI.WaveQuality", &[crate::lang::text("GameUI.QualityLow")]));
        m.activate(4);
        assert_eq!(m.settings.wave_quality, 2);
        assert_eq!(m.items()[4].label, crate::lang::text_args("GameUI.WaveQuality", &[crate::lang::text("GameUI.QualityMedium")]));
        m.activate(4);
        assert_eq!(m.settings.wave_quality, 3);
        assert_eq!(m.items()[4].label, crate::lang::text_args("GameUI.WaveQuality", &[crate::lang::text("GameUI.QualityHigh")]));
        // Back opens 1111 (`Main.cs:51530-51535`).
        m.activate(7);
        assert_eq!(m.page, Page::Video);
    }

    #[test]
    fn language_screen_lists_the_twelve_vanilla_rows() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        // `Main.cs:49839-49881`: the `Lang.menu[102]` header (`array4[0] =
        // -20`, `array7` 0.85), the twelve `Language.GetTextValue` rows at
        // 0.65, then Back (`array4[13] = 9`, `array7` 0.8) — draw y
        // `200 + 26*13 + 9` = 547 (`:49858-49863`, `:49871-49880`).
        let m = menu(Page::Language);
        let items = m.items();
        assert_eq!(items.len(), 14);
        // The C# row order is a literal here (`Main.cs:49843-49854`), so a
        // re-sort of the shared `CULTURES` list fails instead of sliding
        // through: the labels themselves were built from that same list.
        let vanilla_order = [
            tr_core::localization::GameCulture::English,
            tr_core::localization::GameCulture::German,
            tr_core::localization::GameCulture::Italian,
            tr_core::localization::GameCulture::French,
            tr_core::localization::GameCulture::Spanish,
            tr_core::localization::GameCulture::Russian,
            tr_core::localization::GameCulture::Chinese,
            tr_core::localization::GameCulture::Portuguese,
            tr_core::localization::GameCulture::Polish,
            tr_core::localization::GameCulture::Japanese,
            tr_core::localization::GameCulture::Korean,
            tr_core::localization::GameCulture::ChineseTraditional,
        ];
        assert_eq!(crate::lang::cultures(), vanilla_order);
        let mut expected = vec![crate::lang::menu(102)];
        expected.extend(vanilla_order.iter().map(|c| crate::lang::text(c.language_key())));
        let labels: Vec<String> = items.iter().take(13).map(|i| i.label.clone()).collect();
        assert_eq!(labels, expected);
        assert_eq!(items[13].label, crate::lang::menu(5));
        assert!(items[0].header);
        assert_eq!(items[0].scale, 0.85);
        assert_eq!(items[0].y, -20.0);
        assert!(items[1..13].iter().all(|i| i.scale == 0.65));
        assert_eq!(items[13].scale, 0.8);
        assert_eq!(items[13].y, 9.0);
        // Draw y (`Main.cs:53155`): header 180, English 226, Back 547.
        let layout = Page::Language.layout();
        assert_eq!((layout.y0, layout.row), (200.0, 26.0));
        let draw_y = |i: usize| layout.y0 + layout.row * i as f32 + items[i].y;
        assert_eq!(draw_y(0), 180.0);
        assert_eq!(draw_y(1), 226.0);
        assert_eq!(draw_y(13), 547.0);
        // A language row calls `LanguageManager.Instance.SetLanguage(selectedMenu)`
        // (`Main.cs:49864-49870`) and the page stays up — the rows redraw in
        // the chosen culture; Back opens 11 (`:49858-49863`).
        let before = crate::lang::active_culture();
        let mut m = menu(Page::Language);
        m.activate(1);
        assert_eq!(crate::lang::active_culture(), tr_core::localization::GameCulture::from_legacy_id(1));
        assert!(m.hint.is_none());
        assert_eq!(m.page, Page::Language);
        crate::lang::set_language(before);
        m.activate(13);
        assert_eq!(m.page, Page::Settings);
        assert!(m.hint.is_none());
    }

    #[test]
    fn language_initial_picker_differs_from_the_language_screen() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        // `Main.cs:49804-49838`: the same header and twelve rows but
        // `num4 = 30` (`:49808`), no Back row, `array7[0] = 1f` (`:49829`) —
        // versus 1213's `num4 = 26`, header 0.85, Back 0.8 (`:49871-49880`).
        let items = menu(Page::LanguageInitial).items();
        assert_eq!(items.len(), 13, "the first-launch picker has no Back");
        assert!(items[0].header);
        assert_eq!(items[0].scale, 1.0);
        assert_eq!(items[0].y, -20.0);
        assert!(items[1..].iter().all(|i| i.scale == 0.65));
        assert_eq!(
            items[1].label,
            crate::lang::text(tr_core::localization::GameCulture::English.language_key())
        );
        let initial = Page::LanguageInitial.layout();
        assert_eq!((initial.y0, initial.row), (200.0, 30.0));
        // Draw y (`Main.cs:53155`): header 180, English 230, last row 560 —
        // 1213 puts English at 226 and adds Back at 547.
        let draw_y = |i: usize| initial.y0 + initial.row * i as f32 + items[i].y;
        assert_eq!(draw_y(1), 230.0);
        assert_eq!(draw_y(12), 560.0);
        // A language row `SetLanguage`s and jumps to the title
        // (`Main.cs:49830-49837`).
        let mut m = menu(Page::LanguageInitial);
        m.activate(1);
        assert!(m.hint.is_none());
        assert_eq!(m.page, Page::Main);
    }

    #[test]
    fn language_pick_mirrors_the_live_display_into_the_settings_clone() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        // C# `SaveSettings` reads the live graphics state (`Main.cs:4383-
        // 4401`), and the language arms call it at `:49836`/`:49869`: a
        // language pick after `Action::ApplyDisplay` must persist the
        // pending display mode, not the settings clone's stale
        // Fullscreen/Borderless/DisplayWidth/DisplayHeight block (AUDIT 3
        // c0751). `menu()` sets `persist = false`, so the mirror is observed
        // on the clone without touching `config.json`.
        let before = crate::lang::active_culture();
        let mut m = menu(Page::Language);
        let want_fullscreen = !m.settings.fullscreen;
        let want_borderless = !m.settings.window_borderless;
        m.display.fullscreen = want_fullscreen;
        m.display.borderless = want_borderless;
        m.display.width = 1280;
        m.display.height = 720;
        m.activate(1);
        assert_eq!(m.settings.fullscreen, want_fullscreen);
        assert_eq!(m.settings.window_borderless, want_borderless);
        assert_eq!(m.settings.display_width, 1280);
        assert_eq!(m.settings.display_height, 720);
        crate::lang::set_language(before);
    }

    #[test]
    fn video_and_settings_rows_navigate_to_the_task_4_screens() {
        // Video row 0 opens 111 (`Main.cs:51360-51365`), row 9 opens 2008
        // (`:51440-51445`); the Settings "Language" row opens 1213
        // (`:51124-51129`).
        let mut m = menu(Page::Video);
        m.activate(0);
        assert_eq!(m.page, Page::Resolution);
        assert!(m.hint.is_none());
        let mut m = menu(Page::Video);
        m.activate(9);
        assert_eq!(m.page, Page::Effects);
        assert!(m.hint.is_none());
        let mut m = menu(Page::Settings);
        m.activate(6);
        assert_eq!(m.page, Page::Language);
        assert!(m.hint.is_none());
    }

    #[test]
    fn controls_screen_matches_the_vanilla_rows() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        // `Main.cs:51986-52046`: `num2 = 250`, `num4 = 52`, `num5 = 4`,
        // `array4[3] = 18`, every `array7` 0.78 (`:51988-51995`). The defaults
        // column: `ReversedUpDownArmorSetBonuses` is a plain static
        // (`Main.cs:276`) and the `ItemSlot.Options` ctor sets
        // DisableLeftShiftTrashCan = true / DisableQuickTrash = false
        // (`ItemSlot.cs:36-37`), so row 0 reads Down [221] and row 1 Left
        // Control [224]. Draw y (`Main.cs:53155`): 250, 302, 354, 424 — the
        // plan table's 464 for Back drops the `52 * 3` term.
        let items = menu(Page::Controls).items();
        let expected = [
            crate::lang::menu(221),
            crate::lang::menu(224),
            crate::lang::menu(222),
            crate::lang::menu(5),
        ];
        let labels: Vec<String> = items.iter().map(|i| i.label.clone()).collect();
        assert_eq!(labels, expected);
        let ys: Vec<f32> = items.iter().map(|i| i.y).collect();
        assert_eq!(ys, [0.0, 0.0, 0.0, 18.0]);
        assert!(items.iter().all(|i| i.scale == 0.78));
        let layout = Page::Controls.layout();
        let draw_y = |i: usize| layout.y0 + layout.row * i as f32 + items[i].y;
        assert_eq!(draw_y(0), 250.0);
        assert_eq!(draw_y(1), 302.0);
        assert_eq!(draw_y(2), 354.0);
        assert_eq!(draw_y(3), 424.0, "250 + 52*3 + 18");
        // Back opens 11 (`Main.cs:52039-52045`).
        let mut m = menu(Page::Controls);
        m.activate(3);
        assert_eq!(m.page, Page::Settings);
        // The toggled twins (`Main.cs:51997-52002` / `:52004-52029`).
        let mut m = menu(Page::Controls);
        m.settings.reversed_armor_bonuses = true;
        m.settings.disable_left_shift_trash = false;
        assert_eq!(m.items()[0].label, crate::lang::menu(220));
        assert_eq!(m.items()[1].label, crate::lang::menu(223));
        let mut m = menu(Page::Controls);
        m.settings.quick_trash = true;
        assert_eq!(m.items()[1].label, crate::lang::menu(253));
    }

    #[test]
    fn settings_controls_row_opens_1127() {
        // `Main.cs:51117-51122`: `Lang.menu[219]` sets `menuMode = 1127`.
        let mut m = menu(Page::Settings);
        m.activate(5);
        assert_eq!(m.page, Page::Controls);
        assert!(m.hint.is_none());
    }

    #[test]
    fn quick_trash_cycles_left_control_left_shift_disabled() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        // `Main.cs:52012-52029`: Left Control -> Left Shift -> Disabled ->
        // Left Control, starting from the ctor defaults (`ItemSlot.cs:36-37`).
        let mut m = menu(Page::Controls);
        assert_eq!(m.items()[1].label, crate::lang::menu(224));
        m.activate(1);
        assert_eq!(m.items()[1].label, crate::lang::menu(223));
        assert!(!m.settings.disable_left_shift_trash);
        assert!(!m.settings.quick_trash);
        m.activate(1);
        assert_eq!(m.items()[1].label, crate::lang::menu(253));
        assert!(m.settings.quick_trash);
        m.activate(1);
        assert_eq!(m.items()[1].label, crate::lang::menu(224));
        assert!(!m.settings.quick_trash);
        assert!(m.settings.disable_left_shift_trash);
    }

    #[test]
    fn keybindings_screen_lists_the_fourteen_binds() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        // `Main.cs:51861-51985`: `num2 = 176`, `num4 = 22`, `num5 = 16`; the
        // bind rows are left-aligned at `array5 = -80` with scale 0.45
        // (`:51891-51893`), the raw `Lang.menu` values ([74]..[85], [120],
        // [130], trailing spaces kept) + the bind (`:51875-51888`); Reset
        // (`array7` 0.8, `array4 = 6`, `:51895-51896`) and Back (0.8,
        // `array4 = 16`, `:51898-51899`) stay centred. Draw y
        // (`Main.cs:53155`): Reset 176 + 22*14 + 6 = 490, Back 522.
        let m = menu(Page::Keybindings);
        let items = m.items();
        assert_eq!(items.len(), 16);
        let expected: Vec<String> = vec![
            "Up                W".to_string(),
            "Down             S".to_string(),
            "Left               A".to_string(),
            "Right             D".to_string(),
            "Jump             Space".to_string(),
            // Vanilla's static seed sets `cThrowItem = "T"` (`Main.cs:2171`),
            // restored by `ResetKeyBindings` (`Main.cs:53916`); the menuMode 27
            // row 5 renders `Lang.menu[79] + array11[5]` (`Main.cs:51868`,
            // `:51880`) — "Throw            T". On a fresh config
            // `LastLaunchedVersion` is 0 (<= 162), so `LoadSettings` runs the
            // legacy block and binds `KeyStatus["Throw"] = { cThrowItem }`
            // (`Main.cs:4838`, `:4865`).
            "Throw            T".to_string(),
            "Inventory         Escape".to_string(),
            "Quick Heal       H".to_string(),
            "Quick Mana      J".to_string(),
            "Quick Buff       B".to_string(),
            "Grapple           E".to_string(),
            "Auto Select       LeftShift".to_string(),
            "Smart Cursor    LeftControl".to_string(),
            "Mount             R".to_string(),
            crate::lang::menu(86),
            crate::lang::menu(5),
        ];
        let labels: Vec<String> = items.iter().map(|i| i.label.clone()).collect();
        assert_eq!(labels, expected);
        for (i, item) in items.iter().enumerate() {
            if i < 14 {
                assert_eq!(item.x, -80.0, "array5[{i}] = -80");
                assert!(item.left_aligned, "array8[{i}] = true");
                assert_eq!(item.scale, 0.45);
                assert_eq!(item.y, 0.0);
            } else {
                assert_eq!(item.x, 0.0, "Reset/Back stay centred");
                assert!(!item.left_aligned);
                assert_eq!(item.scale, 0.8);
            }
        }
        assert_eq!(items[14].y, 6.0);
        assert_eq!(items[15].y, 16.0);
        let layout = Page::Keybindings.layout();
        let draw_y = |i: usize| layout.y0 + layout.row * i as f32 + items[i].y;
        assert_eq!(draw_y(0), 176.0);
        assert_eq!(draw_y(14), 490.0);
        assert_eq!(draw_y(15), 522.0);
        // Reset restores the default key seeds and closes the capture
        // (`Main.cs:51907-51912`); Back opens 11 (`:51901-51906`).
        let mut m = menu(Page::Keybindings);
        m.keybinds[0] = "F3".into();
        m.keybinds[5] = "X".into();
        m.set_key = Some(3);
        m.activate(14);
        assert_eq!(m.keybinds[0], "W");
        // `ResetKeyBindings` restores `cThrowItem = "T"` (`Main.cs:53916`).
        assert_eq!(m.keybinds[5], "T");
        assert_eq!(m.set_key, None);
        m.activate(15);
        assert_eq!(m.page, Page::Settings);
    }

    /// A08-0081 — `setKey = selectedMenu` (`Main.cs:51913-51916`,
    /// `:51820-51823`) reads the CLICKED row (`selectedMenu`, `:53185-53188`),
    /// not the hovered one: moving the pointer to another bind row while `_`
    /// is waiting leaves the capture on its row, and only a click retargets
    /// it (`Menu::click` → `activate` → `Act::BindKey`). Reset and Back
    /// handle their own click. (Supersedes AUDIT 4 c6534's hover reading.)
    #[test]
    fn a08_0081_bind_capture_retargets_on_click_not_hover() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut m = menu(Page::Keybindings);
        m.activate(0);
        assert_eq!(m.set_key, Some(0));
        m.boxes = (0..16)
            .map(|i| [0.0, 176.0 + 22.0 * i as f32, 200.0, 20.0])
            .collect();
        m.update_hover(Vec2::new(10.0, 176.0 + 22.0 * 3.0 + 5.0));
        assert_eq!(m.set_key, Some(0), "hover must not retarget the capture");
        assert!(m.items()[0].label.ends_with('_'), "row 0 is still the capturing row");
        assert!(m.items()[3].label.ends_with('D'), "row 3 keeps its bind");
        // A press runs update_hover then click: the clicked bind row
        // retargets the capture (`selectedMenu` -> `setKey`).
        let _ = m.click();
        assert_eq!(m.set_key, Some(3), "click retargets the capture");
        assert!(m.items()[0].label.ends_with('W'), "row 0 shows its bind again");
        assert!(m.items()[3].label.ends_with('_'), "row 3 is the capturing row");
        m.key(winit::keyboard::KeyCode::KeyK);
        assert_eq!(m.keybinds[3], "K");
        assert_eq!(m.keybinds[0], "W");
    }

    #[test]
    fn set_key_capture_fills_the_clicked_row() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        // `Main.cs:51913-51916` opens the capture on the clicked row, the row
        // shows `_` (`:51871-51874`), and the first pressed key is stored
        // under its name and closes it (`:51917-51981` — `string.Concat(key)`,
        // i.e. the XNA `Keys` spelling the input map and `config.json` use).
        let mut m = menu(Page::Keybindings);
        m.activate(0);
        assert_eq!(m.set_key, Some(0));
        assert_eq!(m.items()[0].label, "Up                _");
        m.key(winit::keyboard::KeyCode::KeyG);
        assert_eq!(m.set_key, None);
        assert_eq!(m.keybinds[0], "G");
        assert_eq!(m.items()[0].label, "Up                G");
        // Navigation keys are captured too — vanilla's `GetPressedKeys` sees Escape.
        // `Main.cs:51901` runs the Back branch BEFORE the capture block
        // (`:51917`), and Escape is the Back key (`UILinksInitializer.cs`), so
        // Escape both rebinds to "Escape" and closes the screen to Settings.
        m.activate(6);
        assert_eq!(m.set_key, Some(6));
        m.key(winit::keyboard::KeyCode::Escape);
        assert_eq!(m.keybinds[6], "Escape");
        assert_eq!(m.page, Page::Settings);
        // The 272727 twin stores into the map binds
        // (`Main.cs:51824-51858`).
        let mut m = menu(Page::MapKeys);
        m.activate(3);
        assert_eq!(m.set_key, Some(3));
        assert_eq!(m.items()[3].label, "Zoom Out                    _");
        m.key(winit::keyboard::KeyCode::KeyN);
        assert_eq!(m.map_binds[3], "N");
        assert_eq!(m.items()[3].label, "Zoom Out                    N");
    }

    #[test]
    fn map_keys_screen_lists_the_six_map_binds() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        // `Main.cs:51771-51860`: `num2 = 200`, `num4 = 30`, `num5 = 14` — but
        // rows 8-13 stay null and the item loop skips them (`Main.cs:53040`),
        // so eight rows show. The bind rows are left-aligned at
        // `array5 = -140`, scale 0.55 (`:51791-51796`), labels [106..111] +
        // the key seeds (`:51776-51790`). Reset: `array7` 0.8,
        // `array4 = 6` (`:51797-51800`); Back keeps the 1.0 default — the
        // branch sets `array7[6]` twice (`:51797-51798`) and never touches
        // `array7[7]`, unlike the mode-27 twin (`:51895`). Draw y
        // (`Main.cs:53155`): Reset 200 + 30*6 + 6 = 386, Back 426.
        let m = menu(Page::MapKeys);
        let items = m.items();
        assert_eq!(items.len(), 8);
        let expected: Vec<String> = vec![
            "Toggle Map Style           Tab".to_string(),
            "Toggle Fullscreen           M".to_string(),
            "Zoom In                      Add".to_string(),
            "Zoom Out                    Subtract".to_string(),
            "Decrease Transparency     PageUp".to_string(),
            "Increase Transparency      PageDown".to_string(),
            crate::lang::menu(86),
            crate::lang::menu(5),
        ];
        let labels: Vec<String> = items.iter().map(|i| i.label.clone()).collect();
        assert_eq!(labels, expected);
        for (i, item) in items.iter().enumerate() {
            if i < 6 {
                assert_eq!(item.x, -140.0, "array5[{i}] = -140");
                assert!(item.left_aligned, "array8[{i}] = true");
                assert_eq!(item.scale, 0.55);
                assert_eq!(item.y, 0.0);
            }
        }
        assert_eq!(items[6].scale, 0.8);
        assert_eq!(items[6].y, 6.0);
        assert_eq!(items[7].scale, 1.0, "array7[7] is never set on 272727");
        assert_eq!(items[7].y, 16.0);
        let layout = Page::MapKeys.layout();
        let draw_y = |i: usize| layout.y0 + layout.row * i as f32 + items[i].y;
        assert_eq!(draw_y(0), 200.0);
        assert_eq!(draw_y(6), 386.0);
        assert_eq!(draw_y(7), 426.0);
        // Reset restores the `Main.cs:2233-2243` seeds (`:51809-51819`);
        // Back opens 11 (`:51803-51808`).
        let mut m = menu(Page::MapKeys);
        m.map_binds[0] = "F4".into();
        m.activate(6);
        assert_eq!(m.map_binds[0], "Tab");
        assert_eq!(m.map_binds[5], "PageDown");
        m.activate(7);
        assert_eq!(m.page, Page::Settings);
    }

    #[test]
    fn selector_rows_show_their_default_labels() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        // `Main.cs:51236-51355` (the selector rows at `:51306-51346`) with the
        // defaults: the minimap key and the resource-set key default to their
        // first entries here, the portrait enum's 0 is Detailed, `ShowText` is
        // true from the static ctor (`BigProgressBarSystem.cs:42`) and
        // `Main.FlashyEffectsInterface = true` (`Main.cs:447`).
        let m = menu(Page::Interface);
        let items = m.items();
        assert_eq!(items[6].label, crate::lang::text_args("UI.SelectMapBorder", &[crate::lang::text("UI.MinimapFrame_Default")]));
        assert_eq!(items[7].label, crate::lang::text_args("UI.SelectHealthStyle", &[crate::lang::text("UI.HealthManaStyle_New")]));
        assert_eq!(items[8].label, crate::lang::text("UI.PortraitsDetailed"));
        assert_eq!(items[9].label, crate::lang::text("UI.ShowBossLifeTextOn"));
        assert_eq!(items[10].label, crate::lang::text("UI.FlashyEffectsInterfaceOn"));
        // An unknown stored name normalizes to the first option for the label
        // (`SelectionHolder.cs:73-81` / `PlayerResourceSetsManager.cs:62-70`).
        let mut m = menu(Page::Interface);
        m.settings.minimap_frame = "Nope".into();
        m.settings.resource_sets = "Nope".into();
        assert_eq!(m.items()[6].label, crate::lang::text_args("UI.SelectMapBorder", &[crate::lang::text("UI.MinimapFrame_Default")]));
        assert_eq!(m.items()[7].label, crate::lang::text_args("UI.SelectHealthStyle", &[crate::lang::text("UI.HealthManaStyle_New")]));
    }

    #[test]
    fn minimap_frame_cycle_walks_backwards_and_wraps() {
        // `SelectionHolder.CycleSelection` (`SelectionHolder.cs:49-66`)
        // activates the option *before* the active one and wraps the first to
        // the last — cycling from `Valkyrie` lands on `Retro`, and the wrap
        // is `Default -> Valkyrie` (the plan's "cycling from Valkyrie lands
        // on Default" drops the wrap direction). The full cycle from the
        // default key visits all nine and returns.
        let mut m = menu(Page::Interface);
        let mut keys = vec![m.settings.minimap_frame.clone()];
        for _ in 0..8 {
            m.activate(6);
            keys.push(m.settings.minimap_frame.clone());
        }
        assert_eq!(
            keys,
            [
                "Default",
                "Valkyrie",
                "Retro",
                "Leaf",
                "TwigLeaf",
                "StoneGold",
                "Sticks",
                "Remix",
                "Golden",
            ]
        );
        m.activate(6);
        assert_eq!(m.settings.minimap_frame, "Default", "the ninth hop closes the cycle");
        // Cycling from the last key lands on its predecessor.
        let mut m = menu(Page::Interface);
        m.settings.minimap_frame = "Valkyrie".into();
        m.activate(6);
        assert_eq!(m.settings.minimap_frame, "Retro");
        // An unknown key normalizes to the first option first, so it wraps to
        // the last (`SelectionHolder.cs:73-81`).
        let mut m = menu(Page::Interface);
        m.settings.minimap_frame = "Nope".into();
        m.activate(6);
        assert_eq!(m.settings.minimap_frame, "Valkyrie");
    }

    #[test]
    fn resource_set_cycle_walks_backwards_and_wraps() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        // `PlayerResourceSetsManager.CycleResourceSet`
        // (`PlayerResourceSetsManager.cs:89-106`) — the same backwards walk
        // over the `:47-52` load order.
        let mut m = menu(Page::Interface);
        let mut keys = vec![m.settings.resource_sets.clone()];
        for _ in 0..5 {
            m.activate(7);
            keys.push(m.settings.resource_sets.clone());
        }
        assert_eq!(
            keys,
            [
                "New",
                "NewWithText",
                "HorizontalBars",
                "HorizontalBarsWithText",
                "HorizontalBarsWithFullText",
                "Default",
            ]
        );
        m.activate(7);
        assert_eq!(m.settings.resource_sets, "New", "the sixth hop closes the cycle");
        // The label tracks the set (`Main.cs:51314-51316`).
        assert_eq!(m.items()[7].label, crate::lang::text_args("UI.SelectHealthStyle", &[crate::lang::text("UI.HealthManaStyle_New")]));
        m.activate(7);
        assert_eq!(m.items()[7].label, crate::lang::text_args("UI.SelectHealthStyle", &[crate::lang::text("UI.HealthManaStyle_NewWithText")]));
    }

    #[test]
    fn portrait_preference_cycles_the_four_modes() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        // `Main.CycleNPCPortraitMode` (`Main.cs:41367-41386`): Detailed ->
        // CloseUp -> FullBodyRetro -> Disabled -> Detailed, labelled by the
        // `UI.Portraits*` values (`Main.cs:51322-51328`).
        let mut m = menu(Page::Interface);
        assert_eq!(m.items()[8].label, crate::lang::text("UI.PortraitsDetailed"));
        m.activate(8);
        assert_eq!(m.settings.portrait_preference, 1);
        assert_eq!(m.items()[8].label, crate::lang::text("UI.PortraitsCloseUp"));
        m.activate(8);
        assert_eq!(m.settings.portrait_preference, 2);
        assert_eq!(m.items()[8].label, crate::lang::text("UI.PortraitsFullBody"));
        m.activate(8);
        assert_eq!(m.settings.portrait_preference, 3);
        assert_eq!(m.items()[8].label, crate::lang::text("UI.PortraitsDisabled"));
        m.activate(8);
        assert_eq!(m.settings.portrait_preference, 0);
        assert_eq!(m.items()[8].label, crate::lang::text("UI.PortraitsDetailed"));
    }

    #[test]
    fn boss_bar_and_inventory_effects_rows_toggle_their_flags() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        // `Main.cs:51334-51346`: `ToggleShowText()` (no sound) and the
        // `FlashyEffectsInterface` flip. The boss-bar flag is stored only —
        // P4's bar owns the numbers rendering.
        let mut m = menu(Page::Interface);
        assert!(m.settings.boss_bar_text);
        m.activate(9);
        assert!(!m.settings.boss_bar_text);
        assert_eq!(m.items()[9].label, crate::lang::text("UI.ShowBossLifeTextOff"));
        m.activate(9);
        assert_eq!(m.items()[9].label, crate::lang::text("UI.ShowBossLifeTextOn"));
        m.activate(10);
        assert!(!m.settings.flashy_effects_interface);
        assert_eq!(m.items()[10].label, crate::lang::text("UI.FlashyEffectsInterfaceOff"));
        m.activate(10);
        assert_eq!(m.items()[10].label, crate::lang::text("UI.FlashyEffectsInterfaceOn"));
    }

    #[test]
    fn input_strings_seed_from_the_vanilla_statics() {
        // `Main.getIP = Main.defaultIP` (`Main.cs:2133`; `defaultIP = ""` at
        // `:752`), `Main.getPort = Convert.ToString(Netplay.ListenPort)`
        // (`:2135`; `ListenPort = 7777`, `Netplay.cs:93`), the
        // passwords start empty (`Netplay.cs:73`) and the blinker is idle.
        let m = Menu::new(Settings::default(), "Test".into());
        assert!(m.get_ip.is_empty());
        assert_eq!(m.get_port, "7777");
        assert!(m.server_password.is_empty() && m.join_password.is_empty());
        assert!(!m.blink_on && m.blink_timer == 0);
        // `Main.MenuServerMode = ServerMode.Lobby | ServerMode.FriendsCanJoin`
        // (`Main.cs:1462`): the Lobby and FriendsCanJoin bits start set, the
        // FriendsOfFriends bit does not (AUDIT 3 c0754).
        assert!(m.server_lobby);
        assert!(m.server_friends_can_join);
        assert!(!m.server_friends_of_friends);
    }

    #[test]
    fn logo_crossfade_state_and_tint_follow_main_cs_49717() {
        // `Main.cs:49717-49718`: `color2 = color * LogoA/255` and
        // `color3 = color * LogoB/255`, where `color` is the backdrop grey
        // `b = (255 + 2*tileColor.R)/3` (`Main.cs:49599-49600`).
        // `Main.LogoA = 255`, `Main.LogoB = 0` (`Main.cs:1248-1250`) and the
        // boot `dayTime = true` (`Main.cs:1276`).
        let mut m = Menu::new(Settings::default(), "Test".into());
        assert_eq!((m.logo_a, m.logo_b), (255, 0));
        assert!(m.day_time);
        // White backdrop (`tileColor.R = 255`): b = 255, so color2 is white at
        // LogoA 255 and color3 is black at LogoB 0.
        assert_eq!(logo_layer_color(255, 255), [1.0, 1.0, 1.0, 1.0]);
        assert_eq!(logo_layer_color(255, 0), [0.0, 0.0, 0.0, 0.0]);
        // Dark backdrop (`tileColor.R = 0`): b = (255 + 0)/3 = 85.
        assert_eq!(
            logo_layer_color(0, 255),
            [85.0 / 255.0, 85.0 / 255.0, 85.0 / 255.0, 1.0]
        );
        // `Main.cs:49738-49764`: day arm LogoA += 2 / LogoB--, else arm
        // LogoB += 2 / LogoA--, clamped at 255/0; LogoT latches on the
        // LogoA underflow (`:49759-49763`).
        m.step_logo_crossfade(); // day: 255/0 holds
        assert_eq!((m.logo_a, m.logo_b), (255, 0));
        assert!(!m.logo_t);
        m.day_time = false;
        m.step_logo_crossfade();
        assert_eq!((m.logo_a, m.logo_b), (254, 2));
        for _ in 0..127 {
            m.step_logo_crossfade();
        }
        assert_eq!(
            (m.logo_a, m.logo_b),
            (127, 255),
            "128 night frames: LogoB clamped, LogoA -1/frame"
        );
        assert!(!m.logo_t);
        for _ in 0..127 {
            m.step_logo_crossfade();
        }
        assert_eq!((m.logo_a, m.logo_b), (0, 255));
        assert!(!m.logo_t, "the latch fires only on the underflow step");
        m.step_logo_crossfade();
        assert!(m.logo_t, "LogoT latches once LogoA underflows");
        for _ in 0..200 {
            m.step_logo_crossfade();
        }
        assert_eq!((m.logo_a, m.logo_b), (0, 255), "the night clamp holds");
        m.day_time = true;
        for _ in 0..255 {
            m.step_logo_crossfade();
        }
        assert_eq!((m.logo_a, m.logo_b), (255, 0), "day returns to LogoA 255 / LogoB 0");
        // `Main.cs:49738`: the day arm requires `!WorldGen.remixWorldGen`.
        m.remix_world = true;
        m.step_logo_crossfade();
        assert_eq!(
            (m.logo_a, m.logo_b),
            (254, 2),
            "a remix world takes the else arm even in daytime"
        );
    }

    #[test]
    fn multiplayer_lobby_join_page_uses_the_1462_controls() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        // C# 1.4.6.2 draws no menuMode 12 rows: the mode-12 arm
        // (`Main.cs:52047-52054`) redirects into the character select with the
        // pending `OpenMPLobbyUI_SetJoinPage` callback (`:53754-53759`), and
        // the removed 1.4.6.2-absent keys `Lang.menu[145]`/`[146]`/`[88]` are
        // gone from the table (AUDIT 4 c6657/c6658). The main menu's
        // Multiplayer row runs that transition (`Action::Multiplayer`,
        // `Main.cs:50268-50273`), and `Page::Multiplayer` is the row-list
        // stand-in for the `UIMultiplayerLobby` Join category
        // (DEVIATION c0753) built from the lobby's own 1.4.6.2 controls
        // (`UIMultiplayerLobby.cs` `OnInitialize` `:1434-1521`):
        //   0 title   `Lang.menu[13]` (`:1488`)
        //   1 notice  `Crossplay.NoGameToJoin` (`:1461`, `:1283` — no servers)
        //   2 Connect `UI.Connect` (`:1505`) → `ConnectClick` (`:1522-1529`)
        //   3 New     `UI.New` (`:1512`) → `NewWorldClick` (`:1524-1534`)
        //   4 Back    `UI.Back` (`:1494`) → `GoBackClick` (`:1543-1551`)
        let m = menu(Page::Multiplayer);
        let items = m.items();
        let expected = [
            crate::lang::menu(13),
            crate::lang::text("Crossplay.NoGameToJoin"),
            crate::lang::text("UI.Connect"),
            crate::lang::text("UI.New"),
            crate::lang::text("UI.Back"),
        ];
        let labels: Vec<String> = items.iter().map(|i| i.label.clone()).collect();
        assert_eq!(labels, expected);
        assert_eq!(items.len(), 5, "title + notice + Connect + New + Back");
        assert!(items[0].header && items[1].header, "title and notice are non-clickable");
        assert!(items[2..].iter().all(|i| !i.header));
        assert!(items.iter().all(|i| i.scale == 1.0 && i.y == 0.0));
        let layout = Page::Multiplayer.layout();
        let draw_y = |i: usize| layout.y0 + layout.row * i as f32;
        assert_eq!(
            (draw_y(0), draw_y(1), draw_y(2), draw_y(3), draw_y(4)),
            (250.0, 330.0, 410.0, 490.0, 570.0)
        );
        // Row 2 `UI.Connect` → `ConnectClick` (`:1522-1529`): 10 + the connect
        // screen (`OpenMPConnect`, `:53775-53780`; the port's menuMode 13
        // `Page::JoinIp` stand-in) after `getIP`/`getPort`/password reset.
        let mut m = menu(Page::Multiplayer);
        m.get_ip = "1.2.3.4".into();
        m.get_port = "1234".into();
        m.join_password = "pw".into();
        assert!(matches!(m.activate(2), Action::None));
        assert_eq!(m.page, Page::JoinIp);
        assert_eq!(m.get_ip, "", "`ConnectClick` clears `Main.getIP`");
        assert_eq!(m.get_port, "7777", "`ConnectClick` resets `Main.getPort`");
        assert!(m.join_password.is_empty() && m.server_password.is_empty());
        assert_eq!(m.take_cue(), Some("Menu_Open"), "`ConnectClick` `:1526` plays 10");
        // Row 3 `UI.New` → `NewWorldClick` (`:1524-1534`): 10 + the port's host
        // chain (`Action::HostAndPlay` opens the character select).
        let mut m = menu(Page::Multiplayer);
        assert!(matches!(m.activate(3), Action::HostAndPlay));
        assert_eq!(m.page, Page::Multiplayer, "the App opens the char select");
        assert_eq!(m.take_cue(), Some("Menu_Open"), "`NewWorldClick` `:1525` plays 10");
        // Row 4 `UI.Back` → `GoBackClick` (`:1543-1551`): 11 + the mode-12
        // transition into the character select with the pending join page —
        // emitted as Action::Multiplayer, page unchanged (the App parks it
        // and opens FrontScreen::CharSelect).
        let mut m = menu(Page::Multiplayer);
        assert!(matches!(m.activate(4), Action::Multiplayer));
        assert_eq!(m.page, Page::Multiplayer, "the App opens the char select");
        assert_eq!(m.take_cue(), Some("Menu_Close"), "`UIMultiplayerLobby.cs:1545` plays 11");
        // Escape on the lobby stand-in is the same Back
        // (`HandleBackButtonUsage` -> `GoBackClick`, `:1538-1551`).
        let mut m = menu(Page::Multiplayer);
        assert!(matches!(m.key(winit::keyboard::KeyCode::Escape), Action::Multiplayer));
        assert_eq!(m.take_cue(), Some("Menu_Close"));
        // The main menu's Multiplayer row (`Lang.menu[13]`) is `menuMode = 12`
        // (`Main.cs:50268-50273`): 10 + the redirect Action, the lobby page
        // is never drawn from it.
        let mut m = menu(Page::Main);
        assert!(matches!(m.activate(1), Action::Multiplayer));
        assert_eq!(m.page, Page::Main, "the App opens the char select");
        assert_eq!(m.take_cue(), Some("Menu_Open"));
    }

    #[test]
    fn join_ip_screen_matches_the_vanilla_rows() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        // `Main.cs:52110-52205`: the header, the input row at
        // `array4[1] = 19`, seven blank recent rows (`array4 = 40`,
        // `array7 = 0.6` — the port keeps no recents), Accept
        // (`array4[9] = 44`) and Back (`array4[10] = 64`).
        let m = menu(Page::JoinIp);
        let items = m.items();
        assert_eq!(items.len(), 11);
        let labels: Vec<&str> = items.iter().map(|i| i.label.as_str()).collect();
        assert_eq!(labels[0], crate::lang::menu(89));
        assert_eq!(labels[1], " ", "the blank frame appends a space to the empty IP");
        assert!(labels[2..9].iter().all(|l| l.is_empty()));
        assert_eq!(labels[9], crate::lang::menu(4));
        assert_eq!(labels[10], crate::lang::menu(5));
        let ys: Vec<f32> = items.iter().map(|i| i.y).collect();
        assert_eq!(ys, [0.0, 19.0, 40.0, 40.0, 40.0, 40.0, 40.0, 40.0, 40.0, 44.0, 64.0]);
        assert!(items[0].header && items[1].header);
        assert!(items[2..9].iter().all(|i| i.header && i.scale == 0.6));
        assert!(items[9].header && items[9].scale == 1.0, "a blank IP disables Accept (`array2[9] = true`)");
        assert!(!items[10].header);
        let layout = Page::JoinIp.layout();
        let draw_y = |i: usize| layout.y0 + layout.row * i as f32 + items[i].y;
        assert_eq!(draw_y(0), 180.0);
        assert_eq!(draw_y(1), 229.0);
        assert_eq!(draw_y(2), 280.0, "the recent rows run 280..460 step 30");
        assert_eq!(draw_y(8), 460.0);
        assert_eq!(draw_y(9), 494.0);
        // Strict 1:1: vanilla's `array4[10] = 64` puts Back 50 px below
        // Accept (the focused text scale makes the rows tight; that is the
        // original layout, not a deviation).
        assert_eq!(draw_y(10), 544.0);
        assert_eq!(draw_y(10) - draw_y(9), 50.0);
        // Typing enables Accept (`array2[9] = false`, `:52138-52152`).
        let mut m = menu(Page::JoinIp);
        m.get_ip = "127.0.0.1".into();
        assert!(!m.items()[9].header);
        // A lone space keeps it disabled.
        let mut m = menu(Page::JoinIp);
        m.get_ip = " ".into();
        assert!(m.items()[9].header);
        // Accept navigates to the port screen (`OnSubmitServerIP`,
        // `Main.cs:53457-53463`, called at `:52190`).
        let mut m = menu(Page::JoinIp);
        m.get_ip = "127.0.0.1".into();
        m.activate(9);
        assert_eq!(m.page, Page::JoinPort);
    }

    #[test]
    fn join_port_screen_matches_the_vanilla_rows() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        // `Main.cs:52263-52343` over the 250/80 defaults: header, input at
        // `array4[1] = -20`, Accept at `array4[2] = 20`, Back.
        let mut m = menu(Page::JoinPort);
        m.get_port = "7777".into();
        let items = m.items();
        let labels: Vec<&str> = items.iter().map(|i| i.label.as_str()).collect();
        let expected = [
            crate::lang::menu(90),
            "7777 ".to_string(),
            crate::lang::menu(4),
            crate::lang::menu(5),
        ];
        assert_eq!(labels, expected);
        let ys: Vec<f32> = items.iter().map(|i| i.y).collect();
        assert_eq!(ys, [0.0, -20.0, 20.0, 0.0]);
        assert!(items[0].header && items[1].header);
        assert!(!items[2].header && !items[3].header);
        let layout = Page::JoinPort.layout();
        let draw_y = |i: usize| layout.y0 + layout.row * i as f32 + items[i].y;
        assert_eq!((draw_y(0), draw_y(1), draw_y(2), draw_y(3)), (250.0, 310.0, 430.0, 490.0));
        // The Accept gate (`Main.cs:52284-52302`): blank, 0, 65536 and
        // non-numeric text disable the row; 1..=65535 enables it.
        // `Convert.ToInt32` tolerates surrounding whitespace, so " 5 " passes.
        for (text, ok) in
            [("", false), ("0", false), ("65536", false), ("abc", false), ("7777", true), ("65535", true), (" 5 ", true)]
        {
            let mut m = menu(Page::JoinPort);
            m.get_port = text.into();
            assert_eq!(port_is_valid(text), ok, "port {text:?}");
            assert_eq!(!m.items()[2].header, ok, "Accept for port {text:?}");
        }
        // Accept connects immediately (`OnSubmitServerPort`,
        // `Main.cs:52339-52342` -> `:53446-53455`): Action::Join on the
        // parsed port, no PlaySound, page unchanged (menuMode 14 overlay);
        // the password screen (31) opens only on the server's 37 request.
        let mut m = menu(Page::JoinPort);
        m.get_port = "27015".into();
        match m.activate(2) {
            Action::Join { addr, password } => {
                assert_eq!(addr, ":27015");
                assert!(password.is_empty(), "autoPass = false");
            }
            _ => panic!("expected Action::Join"),
        }
        assert_eq!(m.page, Page::JoinPort);
        assert_eq!(m.take_cue(), None);
        // A whitespace-padded port accepted by the gate connects on the
        // PARSED number, never the raw text (`Netplay.ListenPort =
        // ushort.Parse(candidatePort)`, `Main.cs:53448`).
        let mut m = menu(Page::JoinPort);
        m.get_ip = "127.0.0.1".into();
        m.get_port = " 5 ".into();
        match m.activate(2) {
            Action::Join { addr, .. } => assert_eq!(addr, "127.0.0.1:5"),
            _ => panic!("expected Action::Join"),
        }
        // An IPv6 literal is bracketed (`[::1]:7777`); C# keeps getIP and
        // `Netplay.ListenPort` separate (`Main.cs:53448-53457`).
        let mut m = menu(Page::JoinPort);
        m.get_ip = "::1".into();
        m.get_port = "7777".into();
        match m.activate(2) {
            Action::Join { addr, .. } => assert_eq!(addr, "[::1]:7777"),
            _ => panic!("expected Action::Join"),
        }
    }

    #[test]
    fn password_screens_match_the_vanilla_rows() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        // `Main.cs:50005-50070` (30) / `:49882-49947` (31): the
        // `Lang.menu[7]` / `Lang.menu[3]` headers, the input at
        // `array4[1] = -20`, Accept at `array4[2] = 20`, Back — `num5 = 4`
        // over the 250/80 defaults.
        for (page, header) in [
            (Page::HostPassword, crate::lang::menu(7)),
            (Page::JoinPassword, crate::lang::menu(3)),
        ] {
            let m = menu(page);
            let items = m.items();
            let expected = [header, " ".to_string(), crate::lang::menu(4), crate::lang::menu(5)];
            let labels: Vec<String> = items.iter().map(|i| i.label.clone()).collect();
            assert_eq!(labels, expected);
            let ys: Vec<f32> = items.iter().map(|i| i.y).collect();
            assert_eq!(ys, [0.0, -20.0, 20.0, 0.0]);
            assert!(items[0].header && items[1].header);
            assert!(!items[2].header && !items[3].header);
            let layout = page.layout();
            let draw_y = |i: usize| layout.y0 + layout.row * i as f32 + items[i].y;
            assert_eq!((draw_y(0), draw_y(1), draw_y(2), draw_y(3)), (250.0, 310.0, 430.0, 490.0));
        }
        // Entering either screen clears the password — vanilla resets
        // `Netplay.ServerPassword` on every entry route (`MessageBuffer.cs
        // :2287-2288` for 31, `Main.cs:50142-50145` for 30).
        let mut m = menu(Page::Multiplayer);
        m.server_password = "leak".into();
        // Row 3 `UI.New` (the lobby Join page's host stand-in,
        // `UIMultiplayerLobby.cs:1524-1534`) emits `Action::HostAndPlay` and
        // the App opens the character select; the password clear is 30's own
        // entry (`:50142-50145`).
        assert!(matches!(m.activate(3), Action::HostAndPlay));
        assert_eq!(m.page, Page::Multiplayer, "the App parks the lobby page");
        m.nav_to(Page::HostPassword);
        assert!(m.server_password.is_empty());
        let mut m = menu(Page::JoinPort);
        m.join_password = "leak".into();
        m.nav_to(Page::JoinPassword);
        assert!(m.join_password.is_empty());
    }

    #[test]
    fn password_rows_mask_while_hide_password_is_set() {
        // `Main.cs:50037-50044` (30) / `:49914-49921` (31): one `*` per
        // character while `Main.HidePassword` is set, the raw text otherwise.
        let mut m = menu(Page::HostPassword);
        m.settings.hide_password = true;
        for ch in "ab3".chars() {
            m.character(ch);
        }
        assert_eq!(m.server_password, "ab3");
        assert_eq!(m.items()[1].label, "*** ");
        let mut m = menu(Page::HostPassword);
        for ch in "ab".chars() {
            m.character(ch);
        }
        assert_eq!(m.items()[1].label, "ab ");
        // The join twin masks its own string.
        let mut m = menu(Page::JoinPassword);
        m.settings.hide_password = true;
        m.character('x');
        assert_eq!(m.join_password, "x");
        assert_eq!(m.items()[1].label, "* ");
    }

    #[test]
    fn the_input_blinker_toggles_every_twentieth_frame() {
        // `Main.cs:52192-52204` (and the 31/30/131 twins at `:49900-49912`/
        // `:50023-50035`/`:52303-52315`): `textBlinkerCount`
        // counts drawn frames and flips `textBlinkerState` on the 20th.
        let mut m = menu(Page::JoinIp);
        for _ in 0..19 {
            m.input_frame();
        }
        assert!(!m.blink_on, "19 frames show no cursor");
        assert_eq!(m.blink_timer, 19);
        assert_eq!(m.items()[1].label, " ");
        assert_eq!(m.items()[1].x, 0.0, "the blank frame carries no nudge");
        m.input_frame();
        assert!(m.blink_on, "the 20th frame toggles the cursor on");
        assert_eq!(m.blink_timer, 0);
        assert_eq!(m.items()[1].label, "|");
        assert_eq!(m.items()[1].x, 1.0, "the cursor frame nudges the row (`array5[1] = 1`)");
        for _ in 0..20 {
            m.input_frame();
        }
        assert!(!m.blink_on, "the 40th frame toggles the cursor back off");
    }

    #[test]
    fn join_ip_wipes_a_leading_space_each_frame() {
        // `Main.cs:52139-52144`: a leading space resets `getIP`.
        let mut m = menu(Page::JoinIp);
        m.get_ip = " 127.0.0.1".into();
        m.input_frame();
        assert!(m.get_ip.is_empty());
        // A space inside the text survives.
        let mut m = menu(Page::JoinIp);
        m.get_ip = "12 34".into();
        m.input_frame();
        assert_eq!(m.get_ip, "12 34");
    }

    #[test]
    fn the_join_chain_collects_ip_port_and_password() {
        // JoinIp Accept → 131 (`OnSubmitServerIP`, `Main.cs:52188-52191` ->
        // `:53457-53463`);
        // the port screen's Accept connects at once (`OnSubmitServerPort`,
        // `Main.cs:52339-52342` -> `:53446-53455`) with the parsed port and no
        // password (autoPass = false); the server's 37 demand
        // (`MessageBuffer.cs:2278-2289`) opens the password screen (31), whose
        // Accept answers on the same connection (`:53331-53335`).
        let mut m = menu(Page::JoinIp);
        for ch in "127.0.0.1".chars() {
            m.character(ch);
        }
        assert_eq!(m.get_ip, "127.0.0.1");
        m.activate(9);
        assert_eq!(m.page, Page::JoinPort);
        // The user wipes the seeded 7777 and types their port.
        m.get_port.clear();
        for ch in "27015".chars() {
            m.character(ch);
        }
        match m.activate(2) {
            Action::Join { addr, password } => {
                assert_eq!(addr, "127.0.0.1:27015");
                assert_eq!(password, "", "autoPass = false (`OnSubmitServerPort`)");
            }
            _ => panic!("expected Action::Join"),
        }
        assert_eq!(m.page, Page::JoinPort, "the connect does not change the page");
        // The server's 37 demand opens the password screen (31) with a clear
        // field (`MessageBuffer.cs:2278-2289`); its Accept answers the demand
        // on the same connection (`OnSubmitServerPasswordFromRequest`).
        m.nav_to(Page::JoinPassword);
        assert!(m.join_password.is_empty(), "the demand clears the password (`MessageBuffer.cs:2287`)");
        m.character('h');
        m.character('i');
        match m.activate(2) {
            Action::Join { addr, password } => {
                assert_eq!(addr, "127.0.0.1:27015");
                assert_eq!(password, "hi");
            }
            _ => panic!("expected Action::Join"),
        }
        // Backspace pops the edited string (`Main.GetInputText`).
        let mut m = menu(Page::JoinPort);
        m.get_port.clear();
        for ch in "777".chars() {
            m.character(ch);
        }
        m.key(winit::keyboard::KeyCode::Backspace);
        assert_eq!(m.get_port, "77");
    }

    #[test]
    fn host_and_play_keeps_the_fixed_port() {
        // DEVIATION (AUDIT 3 c0753): the lobby Join page's `UI.New` row (row 3,
        // `UIMultiplayerLobby.cs:1512`, `NewWorldClick` `:1524-1534`) is the
        // port's host-chain stand-in — it emits `Action::HostAndPlay` and
        // opens the character select, not a direct menuMode 30 hop (1.4.6.2's
        // `NewWorldClick` sets `menuMode = 888` + `new UIWorldCreation()`).
        let mut m = menu(Page::Multiplayer);
        let action = m.activate(3); // `UI.New` (lobby Join page host stand-in)
        assert!(matches!(action, Action::HostAndPlay));
        assert_eq!(m.take_cue(), Some("Menu_Open"), "`NewWorldClick` `:1525` plays 10");
        assert_eq!(m.page, Page::Multiplayer, "the App opens the char select");
        // Once the chain reaches menuMode 30, its Accept still fixes 7777
        // (`Main.HostAndPlay`, `Main.cs:53359-53417`, `ListenPort = 7777` at
        // `:53411`) and carries the password.
        m.nav_to(Page::HostPassword);
        m.character('p');
        match m.activate(2) {
            Action::Host { port, password } => {
                assert_eq!(port, 7777);
                assert_eq!(password, "p");
            }
            _ => panic!("expected Action::Host"),
        }
    }

    #[test]
    fn enter_submits_the_input_screens_from_any_row() {
        // `Main.inputTextEnter` submits regardless of `selectedMenu`
        // (`Main.cs:52188-52191`, `:52339-52342`, `:50066`, `:49943`);
        // 131 keeps its validity gate, and 13's guard is a
        // vanilla quirk that never disables it (`array2[2]` is only ever set
        // on 131), so a blank IP still submits.
        let mut m = menu(Page::JoinIp);
        m.get_ip = "127.0.0.1".into();
        m.selected = 10; // Back
        m.key(winit::keyboard::KeyCode::Enter);
        assert_eq!(m.page, Page::JoinPort);
        let mut m = menu(Page::JoinIp);
        m.key(winit::keyboard::KeyCode::Enter);
        assert_eq!(m.page, Page::JoinPort, "the blank-IP quirk submits too");
        let mut m = menu(Page::JoinPort);
        m.get_ip = "127.0.0.1".into();
        m.get_port = "abc".into();
        m.key(winit::keyboard::KeyCode::Enter);
        assert_eq!(m.page, Page::JoinPort, "an invalid port gate blocks Enter");
        assert!(matches!(m.key(winit::keyboard::KeyCode::Enter), Action::None));
        m.get_port = " 27015 ".into();
        // `OnSubmitServerPort` (`Main.cs:52339-52342` -> `:53446-53455`):
        // Enter connects at once on the parsed port, no password screen.
        match m.key(winit::keyboard::KeyCode::Enter) {
            Action::Join { addr, password } => {
                assert_eq!(addr, "127.0.0.1:27015");
                assert_eq!(password, "");
            }
            _ => panic!("expected Action::Join"),
        }
        assert_eq!(m.page, Page::JoinPort);
        assert_eq!(m.take_cue(), None);
        // menuMode 30 (`Main.cs:50061-50068`): `selectedMenu == 3` is set
        // only by a CLICK (`:53185-53188`), never by hover; Enter is
        // `inputTextEnter` and submits `HostAndPlay` from any row, including
        // with the Back row highlighted (A08-0077). Escape (`flag5`) is the
        // Back arm (`escape_from_the_input_screens_walks_the_parents`).
        let mut m = menu(Page::HostPassword);
        m.selected = 3;
        m.server_password = "pw".into();
        match m.key(winit::keyboard::KeyCode::Enter) {
            Action::Host { port: 7777, password } => {
                assert_eq!(password, "pw", "Enter submits HostAndPlay, keeping the typed password")
            }
            _ => panic!("expected Action::Host"),
        }
        // Enter on the Accept row (or any other row) submits HostAndPlay.
        let mut m = menu(Page::HostPassword);
        m.selected = 2;
        match m.key(winit::keyboard::KeyCode::Enter) {
            Action::Host { port: 7777, password } => assert_eq!(password, ""),
            _ => panic!("expected Action::Host"),
        }
        let mut m = menu(Page::JoinPassword);
        match m.key(winit::keyboard::KeyCode::NumpadEnter) {
            Action::Join { addr, password } => {
                assert_eq!(addr, ":7777", "the vanilla defaults feed the address");
                assert_eq!(password, "");
            }
            _ => panic!("expected Action::Join"),
        }
    }

    #[test]
    fn escape_from_the_input_screens_walks_the_parents() {
        // 1.4.6.2 Back/Escape targets (`flag5` ORs into each Back row):
        // mode 13 -> OpenMPLobbyUI (the lobby stand-in `Page::Multiplayer`),
        // mode 131 -> menuMode 1 (`Action::CharSelect`), mode 30 ->
        // `ExitServerPasswordMenu` (silent, 889/6 -> `Action::ExitServerPassword`),
        // mode 31 -> `CanceledGivingServerPassword` (11 + menuMode 0 +
        // disconnect + clear -> `Action::CancelGivingPassword`), mode 889 ->
        // 11 + menuMode 6 (`Action::OpenWorldSelect`).
        let mut m = menu(Page::JoinIp);
        m.key(winit::keyboard::KeyCode::Escape);
        assert_eq!(m.page, Page::Multiplayer);
        let mut m = menu(Page::JoinPort);
        assert!(matches!(m.key(winit::keyboard::KeyCode::Escape), Action::CharSelect));
        assert_eq!(m.page, Page::JoinPort);
        assert_eq!(m.take_cue(), Some("Menu_Close"), "`:52336` sound 11");
        let mut m = menu(Page::HostPassword);
        assert!(matches!(m.key(winit::keyboard::KeyCode::Escape), Action::ExitServerPassword));
        assert_eq!(m.page, Page::HostPassword);
        // `ExitServerPasswordMenu` (`Main.cs:50061-50065` ->
        // `:53419-53430`) has NO `PlaySound`.
        assert_eq!(m.take_cue(), None, "ExitServerPasswordMenu is silent");
        let mut m = menu(Page::JoinPassword);
        m.join_password = "typed".into();
        assert!(matches!(
            m.key(winit::keyboard::KeyCode::Escape),
            Action::CancelGivingPassword
        ));
        assert_eq!(m.page, Page::JoinPassword);
        assert!(m.join_password.is_empty(), "`Netplay.ServerPassword = \"\"`");
        // `CanceledGivingServerPassword`'s `:53339` plays 11.
        assert_eq!(m.take_cue(), Some("Menu_Close"));
        let mut m = menu(Page::ServerSettings);
        assert!(matches!(m.key(winit::keyboard::KeyCode::Escape), Action::OpenWorldSelect));
        assert_eq!(m.page, Page::ServerSettings);
        assert_eq!(m.take_cue(), Some("Menu_Close"), "`:50151` sound 11");
    }

    #[test]
    fn server_settings_screen_matches_the_vanilla_rows() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        // `Main.cs:50071-50153` (menuMode 889 branch, 1.4.6.2 lines):
        // `num2`/`num4` = 200/60; `array4 = [_, 30, 30, 30, 70, 70]`; the [135]
        // header, the Lobby toggle seeded ENABLED by the `Main.cs:1462`
        // default `Lobby | FriendsCanJoin` (AUDIT 3 c0754), the two
        // Allowed-Users rows `Lang.menu[139]`/`[142]` (`:50097-50107`),
        // [144] Start and Back.
        let mut m = menu(Page::ServerSettings);
        assert!(m.server_lobby, "default MenuServerMode has the Lobby bit");
        assert!(m.server_friends_can_join);
        assert!(!m.server_friends_of_friends);
        let items = m.items();
        let labels: Vec<&str> = items.iter().map(|i| i.label.as_str()).collect();
        let expected = [
            crate::lang::menu(135),
            crate::lang::menu(137),
            crate::lang::menu(139),
            crate::lang::menu(142),
            crate::lang::menu(144),
            crate::lang::menu(5),
        ];
        let labels: Vec<String> = labels.iter().map(|l| l.to_string()).collect();
        assert_eq!(labels, expected);
        let ys: Vec<f32> = items.iter().map(|i| i.y).collect();
        assert_eq!(ys, [0.0, 30.0, 30.0, 30.0, 70.0, 70.0]);
        assert!(items[0].header, "array[0] = true (`:50084`)");
        assert!(
            !items[1].header
                && !items[2].header
                && !items[3].header
                && !items[4].header
                && !items[5].header,
            "array[2]/array[3] stay false while Lobby is set"
        );
        let layout = Page::ServerSettings.layout();
        let draw_y = |i: usize| layout.y0 + layout.row * i as f32 + items[i].y;
        assert_eq!((draw_y(0), draw_y(1), draw_y(2)), (200.0, 290.0, 350.0));
        assert_eq!((draw_y(3), draw_y(4), draw_y(5)), (410.0, 510.0, 570.0));
        // The Lobby row XORs `Main.MenuServerMode & Lobby`
        // (`Main.cs:50129-50132`): turning the bit OFF shows [136], and the
        // Lobby-off branch (`:50085-50093`) blanks + disables rows 2-3 and
        // resets `MenuServerMode` to `None` (`:50087`).
        m.activate(1);
        assert!(!m.server_lobby);
        let items = m.items();
        assert_eq!(items[1].label, crate::lang::menu(136));
        assert_eq!(items[2].label, "");
        assert_eq!(items[3].label, "");
        assert!(items[2].header && items[3].header);
        // Back ON: [137], and the friend bits were cleared with the reset, so
        // rows 2-3 show the [138]/[140] arms (`:50109-50119`).
        m.activate(1);
        assert!(m.server_lobby);
        let items = m.items();
        assert_eq!(items[1].label, crate::lang::menu(137));
        assert_eq!(items[2].label, crate::lang::menu(138));
        assert_eq!(items[3].label, crate::lang::menu(140));
        assert!(!items[2].header && !items[3].header);
        // Row 2 XORs FriendsCanJoin (`:50133-50136`, sound 12): [139]/[142];
        // row 3 XORs FriendsOfFriends (`:50137-50140`): [139]/[143].
        m.activate(2);
        assert_eq!(m.take_cue(), Some("Menu_Tick"));
        assert!(m.server_friends_can_join);
        let items = m.items();
        assert_eq!(items[2].label, crate::lang::menu(139));
        assert_eq!(items[3].label, crate::lang::menu(142));
        m.activate(3);
        assert_eq!(m.take_cue(), Some("Menu_Tick"));
        assert!(m.server_friends_of_friends);
        let items = m.items();
        assert_eq!(items[2].label, crate::lang::menu(139));
        assert_eq!(items[3].label, crate::lang::menu(143));
        // Row 2 OFF with FriendsOfFriends still ON: [138]/[141].
        m.activate(2);
        assert_eq!(m.take_cue(), Some("Menu_Tick"));
        assert!(!m.server_friends_can_join);
        let items = m.items();
        assert_eq!(items[2].label, crate::lang::menu(138));
        assert_eq!(items[3].label, crate::lang::menu(141));
        // Start clears the password and opens the host password screen
        // (`Main.cs:50141-50148`); Back plays 11 and sets menuMode 6
        // (`:50149-50152`, GoToWorldSelect -> Action::OpenWorldSelect).
        m.server_password = "leak".into();
        m.activate(4);
        assert_eq!(m.page, Page::HostPassword);
        assert!(m.server_password.is_empty());
        let mut m = menu(Page::ServerSettings);
        assert!(matches!(m.activate(5), Action::OpenWorldSelect));
        assert_eq!(m.page, Page::ServerSettings);
        assert_eq!(m.take_cue(), Some("Menu_Close")); // `:50151`
    }

    #[test]
    fn confirm_pages_use_the_vanilla_default_row_metrics() {
        // Modes 5/9/40 do not override `num2`/`num4`, so the vanilla defaults
        // of 250/80 hold (`Main.cs:49765 = int num2 = 250`, `:49767 = int
        // num4 = 80`; mode 5 `:50766-50785`, mode 9 `:51039-51056`, mode 40
        // `:50806-50833`); mode 3000 sits at `num2 = 500` with
        // `array7[0] = 0.9f` and keeps the 80 default (`:51058-51070`).
        for page in [Page::ConfirmDeletePlayer, Page::ConfirmDeleteWorld, Page::ConfirmDiscard] {
            let l = page.layout();
            assert_eq!((l.y0, l.row, l.scale), (250.0, 80.0, 1.0), "{page:?}");
        }
        let credits = Page::Credits.layout();
        assert_eq!((credits.y0, credits.row, credits.scale), (500.0, 80.0, 0.9));
    }

    #[test]
    fn confirm_delete_pages_match_the_vanilla_rows() {
        // `Main.cs:50768-50771` (mode 5, `:50766-50785`) and `:51041-51044`
        // (mode 9, `:51039-51056`): the
        // `Lang.menu[46] + " " + name + "?"` header (`array[0] = true`),
        // rows 1-2 `Lang.menu[104]`/`[105]`, `num5 = 3` — three rows over the
        // 250/80 defaults. The English labels below come from the en-US
        // resource, so the row must resolve the key (a bare literal would
        // stay English under the ru-RU assertions at the end).
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let m = Menu::open_confirm_delete_player(Settings::default(), "Bob".into());
        assert_eq!(m.page, Page::ConfirmDeletePlayer);
        let items = m.items();
        let labels: Vec<&str> = items.iter().map(|i| i.label.as_str()).collect();
        assert_eq!(labels, ["Delete Bob?", "Yes", "No"]);
        assert!(items[0].header, "array[0] = true");
        assert!(!items[1].header && !items[2].header);
        assert!(items.iter().all(|i| i.scale == 1.0 && i.y == 0.0));
        // Draw y = `num2 + num4 * i` (`Main.cs:53155`): 250, 330, 410.
        let layout = Page::ConfirmDeletePlayer.layout();
        let draw_y = |i: usize| layout.y0 + layout.row * i as f32 + items[i].y;
        assert_eq!((draw_y(0), draw_y(1), draw_y(2)), (250.0, 330.0, 410.0));
        // The world twin names the world (`:51041`).
        let m = Menu::open_confirm_delete_world(Settings::default(), "World 1".into());
        assert_eq!(m.page, Page::ConfirmDeleteWorld);
        assert_eq!(m.items()[0].label, "Delete World 1?");
        assert_eq!(m.items()[1].label, "Yes");
        assert_eq!(m.items()[2].label, "No");
        // `confirm_index` parks `Main.selectedPlayer`/`selectedWorld`
        // (`UICharacterListItem.cs:250` / `UIWorldListItem.cs:354`): the opener
        // starts the parked row at 0 (the App overwrites it with the clicked
        // card in `app/flow.rs`), and the Yes/No rows resolve through the
        // actions (`Main.cs:50773-50784`) without moving the parked row the
        // App erases on Yes (`clicks.rs` `Action::ConfirmYes`).
        let mut m = Menu::open_confirm_delete_player(Settings::default(), "Bob".into());
        assert_eq!(m.confirm_index, 0, "the opener defaults to the first entry");
        m.confirm_index = 3;
        assert!(matches!(m.activate(1), Action::ConfirmYes));
        assert!(matches!(m.activate(2), Action::ConfirmNo));
        assert_eq!(m.confirm_index, 3, "Yes/No keep the parked row for the App's erase");
        // The rows are `Lang.menu` reads, not literals: both confirm screens
        // follow the culture (`decompiled/…ru-RU.Legacy.json`).
        crate::lang::set_language(tr_core::localization::GameCulture::Russian);
        let m = Menu::open_confirm_delete_player(Settings::default(), "Bob".into());
        let labels: Vec<String> = m.items().iter().map(|i| i.label.clone()).collect();
        assert_eq!(labels, ["Удалить Bob?", "Да", "Нет"]);
        let m = Menu::open_confirm_delete_world(Settings::default(), "World 1".into());
        let labels: Vec<String> = m.items().iter().map(|i| i.label.clone()).collect();
        assert_eq!(labels, ["Удалить World 1?", "Да", "Нет"]);
        crate::lang::set_language(tr_core::localization::GameCulture::English);
    }

    #[test]
    fn confirm_discard_page_names_the_draft() {
        // `Main.cs:50806-50819`: `UI.PlayerCreateDiscardWarningNoName` while
        // `Main.PendingPlayer.name` is empty, `…WithName` ("Discard {0}?")
        // otherwise; rows `…WarningYes` / `…WarningNo`. The English labels are
        // the en-US resource values, and the ru-RU block at the end proves the
        // rows resolve the keys instead of literals.
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let m = Menu::open_confirm_discard(Settings::default(), None);
        assert_eq!(m.page, Page::ConfirmDiscard);
        let items = m.items();
        let labels: Vec<&str> = items.iter().map(|i| i.label.as_str()).collect();
        assert_eq!(labels, ["Discard your new player?", "Yes, discard edits!", "No, keep editing..."]);
        assert!(items[0].header);
        assert!(!items[1].header && !items[2].header);
        let m = Menu::open_confirm_discard(Settings::default(), Some("Zealot".into()));
        assert_eq!(m.items()[0].label, "Discard Zealot?");
        // The `{0}` substitution and the two answers follow the culture.
        crate::lang::set_language(tr_core::localization::GameCulture::Russian);
        let m = Menu::open_confirm_discard(Settings::default(), None);
        let labels: Vec<String> = m.items().iter().map(|i| i.label.clone()).collect();
        assert_eq!(
            labels,
            [
                "Удалить вашего нового персонажа?",
                "Да, удалить изменения!",
                "Нет, продолжить редактирование..."
            ]
        );
        let m = Menu::open_confirm_discard(Settings::default(), Some("Zealot".into()));
        assert_eq!(m.items()[0].label, "Удалить: Zealot?");
        crate::lang::set_language(tr_core::localization::GameCulture::English);
    }

    #[test]
    fn credits_page_has_one_back_row_at_500() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        // `Main.cs:51058-51070`: `num5 = 1`, `num2 = 500`,
        // `array7[0] = 0.9f`, `array9[0] = Lang.menu[5]`; the click (or
        // `flag5`) returns to menuMode 0 (`:51064-51069`). `num4` keeps the
        // 80 default (`:49767`).
        let m = Menu::open_credits(Settings::default());
        assert_eq!(m.page, Page::Credits);
        let items = m.items();
        assert_eq!(items.len(), 1, "num5 = 1");
        assert_eq!(items[0].label, crate::lang::menu(5));
        assert_eq!(items[0].scale, 0.9, "array7[0] = 0.9f");
        assert_eq!(items[0].y, 0.0);
        let layout = Page::Credits.layout();
        assert_eq!(layout.y0 + items[0].y, 500.0, "the row draws at num2 = 500");
        // Back navigates back to the main menu.
        let mut m = Menu::open_credits(Settings::default());
        m.activate(0);
        assert_eq!(m.page, Page::Main);
    }

    #[test]
    fn credits_anchor_is_the_centred_main_menu_y() {
        // `CreditsRollSky.cs:73-77`: anchor Y = `300 * UIScaleMatrix.M22 /
        // BackgroundViewMatrix.Zoom.Y` on the main menu; `CreditsRollComposer.cs:
        // 70-73` anchor `UnitY * 80` and `:330` `anchorOffset.Y -= 40` => +40.
        // `Segments.cs:48-63` draws at `position` with `origin = MeasureString *
        // 0.5` and `baseScale = 0.7`, so the top-left sits half a scaled line
        // height above the centre.
        assert_eq!(credits_anchor_y(1.0, 1.0), 340.0);
        // Non-unit scales move the anchor, like the C# formula.
        assert_eq!(credits_anchor_y(2.0, 1.0), 640.0);
        assert_eq!(credits_anchor_y(1.0, 2.0), 190.0);
        assert_eq!(credits_anchor_y(1.5, 1.5), 340.0);
        let anchor = credits_anchor_y(1.0, 1.0);
        let peak = credits_line_top(anchor, 0.0, 40.0, 0.7);
        assert!((peak - (340.0 - 20.0 * 0.7)).abs() < 1e-4);
        let later = credits_line_top(anchor, 100.0, 40.0, 0.7);
        assert!((later - (peak + 75.0)).abs() < 1e-4);
    }

    /// A08-0262 — `Segments.cs:62-63`: every chained `Color * float` truncates
    /// all channels (alpha included) to bytes in turn, so the credits shadow and
    /// white text are quantised after each multiply, not once at the end.
    #[test]
    fn a08_0262_credits_tints_truncate_at_each_color_mul() {
        let (shadow, text) = credits_tints([200, 100, 51, 255], 0.7, 0.9);
        // (((200,100,51,255 * 0.7) * 0.7) * 0.25) * 0.9:
        // r 140->98->24->21, g 70->49->12->10, b 35->24->6->5, a 178->124->31->27.
        assert_eq!(shadow, [21, 10, 5, 27]);
        // (White * 0.7) * 0.9: 255 -> 178 -> 160 (a continuous product gives 161).
        assert_eq!(text, [160, 160, 160, 160]);
    }

    #[test]
    fn credits_timeline_reproduces_fill_segments_cadence() {
        // `CreditsRollComposer.FillSegments` (`:61-165`, `!inGame`): 180-frame
        // pre-roll, then per text block `totalTime = lines*55 - 55` + 210 +
        // scene `totalTime` + 210; Localization -> SpecialThanks 210;
        // SpecialThanks -> Dedication 420; Dedication -> Princess (785) ->
        // EndingNotes; EndingNotes tail is 450 + 10.
        let mut lines = Vec::new();
        for b in 0..18 {
            lines.push(pages::CreditsLine {
                text: format!("block{b}"),
                title: true,
                category: b,
            });
            lines.push(pages::CreditsLine {
                text: "name".into(),
                title: false,
                category: b,
            });
        }
        let (starts, end) = credits_timeline(&lines);
        assert_eq!(starts.len(), lines.len());
        let block_start = |b: usize| starts[b * 2];
        assert_eq!(block_start(0), 180.0);
        assert_eq!(block_start(1) - block_start(0), 55.0 + 210.0 + 597.0 + 210.0);
        assert_eq!(block_start(16) - block_start(15), 55.0 + 420.0);
        assert_eq!(block_start(17) - block_start(16), 55.0 + 210.0 + 785.0 + 210.0);
        assert_eq!(end, block_start(17) + 55.0 + 450.0 + 10.0);
    }

    /// A08-0255 — `FillSegments` (`CreditsRollComposer.cs:83-161`) runs its 18
    /// `PlaySegment_TextRoll` calls in category order regardless of the rows
    /// returned, and an empty category still contributes `0 * 55 - 55 = -55`
    /// (`:332-340`). The blocks must therefore follow `CreditsLine::category`,
    /// not the `title` flag: a missing/empty caption (no `title` row) or a
    /// fully empty category leaves every later scene gap aligned to its own
    /// category.
    #[test]
    fn a08_0255_credits_timeline_groups_by_category_not_title() {
        let mut lines = Vec::new();
        for b in 0..18 {
            if b == 1 || b == 16 {
                continue; // empty categories: `array.Length == 0` -> totalTime -55
            }
            let rows = match b {
                5 => 1,
                9 => 3,
                _ => 2,
            };
            for k in 0..rows {
                lines.push(pages::CreditsLine {
                    text: format!("b{b}_{k}"),
                    // Category 0 has no caption row (`title` all false).
                    title: b != 0 && k == 0,
                    category: b,
                });
            }
        }
        let (starts, end) = credits_timeline(&lines);
        assert_eq!(starts.len(), lines.len());
        assert_eq!(starts[0], 180.0, "category 0 starts after the 180 pre-roll");
        // cat0 (2 rows: +55) -> gap + Grox scene 0 (597) + gap -> cat1 empty
        // (-55) -> gap + Grox scene 1 (1207) + gap -> cat2 first row.
        // 180 + 55 + (420 + 597) - 55 + (420 + 1207) = 2824.
        assert_eq!(starts[2], 2824.0, "empty category 1 keeps the scene cadence");
        let last = lines
            .iter()
            .position(|l| l.category == 17)
            .expect("category 17 present");
        assert_eq!(end, starts[last] + 55.0 + 450.0 + 10.0);
    }

    /// A08-0083 — `CreditsRollSky` lifetime (`CreditsRollSky.cs:35-66`,
    /// `:110-119`, `:132-135`): a fresh activation starts at opacity 0 and
    /// resets `_currentTime` only from `_opacity == 0`; leaving menuMode 3000
    /// clears `_wantsToBeSeen` (`CanPlayCreditsRoll`, `Main.cs:3338-3349`)
    /// while the sky stays active and fades out at 1/15 per frame with the
    /// roll still advancing; re-entering during that fade keeps `_currentTime`.
    #[test]
    fn a08_0083_credits_sky_fades_out_off_page_and_resets_only_at_zero_opacity() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let dt = 1.0 / 60.0;
        let mut m = menu(Page::Main);
        assert!(!m.credits_active && !m.credits_wants);
        // Main menu row -> menuMode 3000 + `SkyManager.Activate("CreditsRoll")`.
        m.nav_to(Page::Credits);
        assert!(m.credits_active && m.credits_wants);
        assert_eq!(m.credits_scroll, 0.0);
        assert_eq!(m.credits_opacity, 0.0);
        // Fade-in: 1/15 per frame to 1 (`CreditsRollSky.cs:43-47`); scroll 0.75/frame.
        for _ in 0..15 {
            m.step_credits(dt);
        }
        assert!((m.credits_opacity - 1.0).abs() < 1e-4, "reaches full opacity");
        assert!((m.credits_scroll - 15.0 * 0.75).abs() < 1e-4);
        // Back to the main menu (`Main.cs:51064-51069` -> menuMode 0): the sky
        // stays active; one update still ramps up (Update steps opacity before
        // CanPlayCreditsRoll), deactivates, then fades at 1/15 per frame.
        m.activate(0);
        assert_eq!(m.page, Page::Main);
        assert!(m.credits_active, "active while fading out off-page");
        let scroll_before = m.credits_scroll;
        m.step_credits(dt);
        assert!(!m.credits_wants, "CanPlayCreditsRoll false outside menuMode 3000");
        assert!(m.credits_active, "opacity > 0 keeps the sky active");
        assert!(m.credits_scroll > scroll_before, "currentTime keeps running");
        m.step_credits(dt);
        assert!((m.credits_opacity - (1.0 - 1.0 / 15.0)).abs() < 1e-4);
        // Re-enter during the fade-out: `_opacity > 0` so `Activate` does NOT
        // reset `_currentTime` (`CreditsRollSky.cs:114-118`).
        let mid_scroll = m.credits_scroll;
        m.nav_to(Page::Credits);
        assert!(m.credits_wants);
        assert!((m.credits_scroll - mid_scroll).abs() < 1e-6, "no restart mid-fade");
        // Leave and let the fade-out finish: 15 frames to opacity 0 -> inactive
        // (`:48-52`); the next entry restarts at scroll 0 and fades in again.
        m.nav_to(Page::Main);
        for _ in 0..20 {
            m.step_credits(dt);
        }
        assert!(!m.credits_active, "fully faded-out sky deactivates");
        assert_eq!(m.credits_opacity, 0.0);
        m.nav_to(Page::Credits);
        assert!(m.credits_active && m.credits_wants);
        assert_eq!(m.credits_scroll, 0.0, "re-entry at opacity 0 resets currentTime");
        m.step_credits(dt);
        assert!((m.credits_opacity - 1.0 / 15.0).abs() < 1e-5, "fades in again");
    }

    #[test]
    fn version_number_and_main_up_bump_follow_main_cs_322_53258() {
        // `Main.cs:322`: `versionNumber = "v1.4.6.2"`; `:53258-53268` bumps
        // `num114` by 32 only on the title screen (menuMode 0) and only while
        // `!WorldGen.drunkWorldGen` (`:53259`).
        assert_eq!(VERSION_NUMBER, "v1.4.6.2");
        assert_eq!(version_up_bump(Page::Main, false, true), 32.0);
        assert_eq!(
            version_up_bump(Page::Main, true, true),
            0.0,
            "`!WorldGen.drunkWorldGen`"
        );
        assert_eq!(version_up_bump(Page::Settings, false, true), 0.0);
        assert_eq!(version_up_bump(Page::Credits, false, true), 0.0);
        assert_eq!(
            version_up_bump(Page::Main, false, false),
            0.0,
            "menuMode 888 suppresses the strip and the bump"
        );
    }

    /// The credits body (`CreditsRollComposer.cs:75-121`): every
    /// `CreditsRollCategory_*` row in composer order from the en-US resource,
    /// ending on vanilla's `EndingNotes` segment ("Thank you for playing!").
    /// The captions are the categories' row `1` values — not invented labels —
    /// and the long tables keep their file order (Playtesting's `1..79`, not a
    /// lexical sort).
    #[test]
    fn the_credits_body_ports_the_roll_text() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        crate::lang::set_language(tr_core::localization::GameCulture::English);
        let lines = pages::credits_lines();
        let titles: Vec<&str> = lines.iter().filter(|l| l.title).map(|l| l.text.as_str()).collect();
        assert_eq!(
            titles,
            [
                "Creator",
                "Executive Producer",
                "Designer",
                "Programming",
                "Graphics",
                "Music",
                "Sound",
                "Dialog",
                "Quality Assurance",
                "Business Development",
                "Marketing",
                "Public Relations",
                "Webmaster",
                "Playtesting",
                "Localization",
                "Special Thanks to",
                "In memory of Jason Parker (1986-2023)",
                "Thank you for playing!",
            ]
        );
        assert_eq!(lines[0].text, "Creator");
        assert_eq!(lines[1].text, "Andrew “Redigit” Spinks");
        assert!(!lines[1].title);
        // The 18 retail categories alone carry well over a hundred names.
        assert!(
            lines.len() > 100,
            "the vanilla roll has 100+ rows, got {}",
            lines.len()
        );
        // Vanilla's closing "Thank you for playing!" lands last, with no
        // port-authored rows inserted into the roll.
        assert_eq!(lines[lines.len() - 1].text, "Thank you for playing!");
        assert!(lines.iter().all(|l| l.text != "Terrustaria" && l.text != "DreadLord025"));
        // The long tables keep their file order, not a lexical sort: pin the
        // first rows and the last `Playtesting` name from the en-US resource
        // (`Terraria.Localization.Content.en-US.json` rows 1..79), so a re-sort
        // or a lost/duplicated row fails here instead of sliding through.
        let start = lines
            .iter()
            .position(|l| l.text == "Playtesting")
            .expect("the Playtesting caption");
        assert_eq!(lines[start + 1].text, "Atri “m4sterbr0s” Maharaj");
        assert_eq!(lines[start + 2].text, "Brian “TGS” Gilliford");
        assert_eq!(lines[start + 3].text, "Mike “TrinityFlash” Dunn");
        let localization = lines
            .iter()
            .position(|l| l.text == "Localization")
            .expect("the Localization caption");
        assert_eq!(
            localization,
            start + 78,
            "the Playtesting block is the en-US rows 1..79 (78 rows, key 49 absent)"
        );
        assert_eq!(lines[start + 77].text, "Yrimir", "the last Playtesting row");
    }

    #[test]
    fn the_confirms_have_no_parent_and_credits_returns_to_main() {
        // The confirms' nav runs through the actions, Escape included
        // (`Main.cs:50779-50784`, `:51052-51056`); mode 3000's Back returns
        // to menuMode 0 (`:51064-51069`).
        assert_eq!(Menu::parent(Page::ConfirmDeletePlayer), None);
        assert_eq!(Menu::parent(Page::ConfirmDeleteWorld), None);
        assert_eq!(Menu::parent(Page::ConfirmDiscard), None);
        assert_eq!(Menu::parent(Page::Credits), Some(Page::Main));
    }

    #[test]
    fn escape_on_the_confirms_clicks_no() {
        // Vanilla's `flag5` ORs into the No branch (`Main.cs:50779-50784`,
        // `:51052-51056`, `:50826-50832`) — Escape resolves the No row
        // instead of walking a parent.
        for page in [Page::ConfirmDeletePlayer, Page::ConfirmDeleteWorld, Page::ConfirmDiscard] {
            let mut m = match page {
                Page::ConfirmDeletePlayer => {
                    Menu::open_confirm_delete_player(Settings::default(), "Bob".into())
                }
                Page::ConfirmDeleteWorld => {
                    Menu::open_confirm_delete_world(Settings::default(), "W".into())
                }
                _ => Menu::open_confirm_discard(Settings::default(), None),
            };
            assert!(
                matches!(m.key(winit::keyboard::KeyCode::Escape), Action::ConfirmNo),
                "{page:?}"
            );
        }
        // Credits keeps the parent walk: Escape returns to the main menu
        // (`:51064-51069`).
        let mut m = Menu::open_credits(Settings::default());
        m.key(winit::keyboard::KeyCode::Escape);
        assert_eq!(m.page, Page::Main);
    }

    #[test]
    fn main_menu_credits_row_opens_mode_3000() {
        // `Main.cs:50312-50318`: the `UI.Credits` row sets `menuMode = 3000`
        // (the `SkyManager.Activate("CreditsRoll")` cinematic is the
        // documented deviation).
        let mut m = menu(Page::Main);
        m.activate(5);
        assert_eq!(m.page, Page::Credits);
        assert!(m.hint.is_none());
    }

    // ---- W4-g23 wiring witnesses (written not run, code-only mode) --------

    /// W4-g23 — the colour-focus tick wiring (`Main.cs:52496-52497`,
    /// `:52528`/`:52562`/`:52601`/`:52640`, `:52660-52663`): the block-head
    /// capture + reset, the highlight-flag → id map, and the change-edge
    /// queue. Drives the SAME pure pass the chrome calls
    /// (`sliders::color_sliders_update` — the draw wrapper's state half)
    /// with the real bar geometry, then the chrome's own focus helpers
    /// (`color_focus_begin` / `color_focus_finish`, shared with
    /// `draw_color_screen_chrome`).
    #[test]
    fn w4_g23_the_colour_focus_tick_queues_on_the_change_edge() {
        let mut m = menu(Page::CursorColor);
        let left = sliders::color_slider_left(1600.0);
        let tops = sliders::color_slider_tops(320.0);
        let on_hue = Vec2::new(left + 89.0, tops[0] + 8.0);
        // One chrome frame: capture, reset, run the pass, map the flags,
        // compare — the `draw_color_screen_chrome` sequence (`:52496-52668`).
        let mut frame = |m: &mut Menu, mouse: Vec2| {
            let focus_before = m.color_focus_begin(); // `:52496-52497`
            let hl = sliders::color_sliders_update(
                1600.0, 320.0, &mut m.hsl_bars, 0.15, false, mouse, false, false, false,
                &mut m.color_grab,
            );
            m.color_focus_finish(focus_before, &hl); // `:52528`.. / `:52660-52662`
        };
        // Frame 1: pointer enters the hue row — focus 0 → 1, one tick.
        frame(&mut m, on_hue);
        assert_eq!(m.focus_color, 1);
        assert_eq!(m.take_pending_ticks(), vec![12], "the enter edge");
        // Frame 2: still on the hue row — 1 → 1, NO tick.
        frame(&mut m, on_hue);
        assert!(m.take_pending_ticks().is_empty(), "no repeat inside");
        // Frame 3: pointer moves to the luminosity row — 1 → 3, tick.
        frame(&mut m, Vec2::new(left + 89.0, tops[2] + 8.0));
        assert_eq!(m.focus_color, 3);
        assert_eq!(m.take_pending_ticks(), vec![12], "the row-to-row move");
        // Frame 4: pointer leaves every row — 3 → 0, the LEAVE edge ticks
        // (`num52 != focusColor` fires both ways, `:52660`).
        frame(&mut m, Vec2::new(10.0, 10.0));
        assert_eq!(m.focus_color, 0);
        assert_eq!(m.take_pending_ticks(), vec![12], "the leave edge");
    }

    /// W4-g23 — the volume-bar hover tick wiring (`Main.cs:52913-52914`,
    /// `:52925`/`:52937`/`:52949`, `:52959-52961`): the persistent-static
    /// head capture + reset, the bar refill, the change-edge decision.
    /// Exercises the real `volume_drag_pass` with the port's bar geometry.
    #[test]
    fn w4_g23_the_volume_hover_tick_fires_on_enter_move_and_leave() {
        let mut m = menu(Page::Volume);
        // The music bar's hit centre: right_x = 1600/2 - 40 + 37 = 797,
        // cy = 320 - 18 + 30 = 332 (`:52866-52867`, `:52919`).
        let right_x = 1600.0 / 2.0 - 40.0 + 37.0;
        let (_, hit) = sliders::value_bar_rects(right_x, 332.0);
        let on_music = Vec2::new(hit[0] + hit[2] * 0.5, hit[1] + hit[3] * 0.5);
        // Frame 1: pointer enters the music bar — -1 → 0, tick.
        m.mouse = on_music;
        m.mouse_down = false;
        m.drag_volume_screen(1600.0);
        assert_eq!(m.bar_right_hover, 0);
        assert_eq!(m.take_pending_ticks(), vec![12], "the enter edge");
        // Frame 2: same bar — 0 → 0, no tick.
        m.drag_volume_screen(1600.0);
        assert!(m.take_pending_ticks().is_empty(), "no repeat inside");
        // Frame 3: pointer moves to the ambient bar (cy = 392) — 0 → 2, tick.
        let (_, hit) = sliders::value_bar_rects(right_x, 392.0);
        m.mouse = Vec2::new(hit[0] + hit[2] * 0.5, hit[1] + hit[3] * 0.5);
        m.drag_volume_screen(1600.0);
        assert_eq!(m.bar_right_hover, 2);
        assert_eq!(m.take_pending_ticks(), vec![12], "the bar-to-bar move");
        // Frame 4: pointer leaves the bars — 2 → -1, the LEAVE edge ticks.
        m.mouse = Vec2::new(10.0, 10.0);
        m.drag_volume_screen(1600.0);
        assert_eq!(m.bar_right_hover, -1);
        assert_eq!(m.take_pending_ticks(), vec![12], "the leave edge");
    }

    /// W4-g23 - the parallax block is CUE-LESS (`Main.cs:52964-53036` has no
    /// `PlaySound`; the batch-3 doc's "same shape covers parallax" is the
    /// census correction): the pass fills the shared `rightHover` static
    /// but never queues a tick.
    #[test]
    fn w4_g23_the_parallax_bar_fills_right_hover_but_never_ticks() {
        let mut m = menu(Page::Parallax);
        // The parallax bar: right_x = 1600/2 - 40 = 760, cy = 412 (`:53019`).
        let (_, hit) = sliders::value_bar_rects(1600.0 / 2.0 - 40.0, 412.0);
        m.mouse = Vec2::new(hit[0] + hit[2] * 0.5, hit[1] + hit[3] * 0.5);
        m.mouse_down = false;
        m.drag_parallax_screen(1600.0);
        assert_eq!(m.bar_right_hover, 3, "the port's parallax id fills the static");
        assert!(m.take_pending_ticks().is_empty(), "no PlaySound in the block");
        // Leaving also stays silent (the C# block has no comparison tail).
        m.mouse = Vec2::new(10.0, 10.0);
        m.drag_parallax_screen(1600.0);
        assert!(m.take_pending_ticks().is_empty());
    }

    /// W4-g23 union — the IP-submit cue arm (`Main.cs:52188-52191` ->
    /// `:53457-53463`): BOTH the Accept row (`selectedMenu == 9`) and the
    /// Enter path reach `OnSubmitServerIP`'s `PlaySound(12)` (`:53460`).
    /// The union lands the id on g22's `pending_cue` (one activation drain;
    /// g22 left this arm cue-less for g23's site).
    #[test]
    fn w4_g23_the_ip_submit_ticks_on_the_accept_row_and_enter() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        // The Accept row (row 9, enabled once the IP is non-blank).
        let mut m = menu(Page::JoinIp);
        m.get_ip = "127.0.0.1".into();
        m.activate(9);
        assert_eq!(m.page, Page::JoinPort);
        assert_eq!(m.take_cue(), Some("Menu_Tick"), "`:53460` via the row");
        // The Enter path (`Main.inputTextEnter`, `:52188-52191`).
        let mut m = menu(Page::JoinIp);
        m.get_ip = "127.0.0.1".into();
        m.key(winit::keyboard::KeyCode::Enter);
        assert_eq!(m.page, Page::JoinPort);
        assert_eq!(m.take_cue(), Some("Menu_Tick"), "`:53460` via Enter");
    }

    /// W4-g23 union — the password-cancel cue arm (`Main.cs:49938-49942`):
    /// the join-password Back row (`selectedMenu == 3 | flag5`) runs
    /// `CanceledGivingServerPassword` (`:53337-53343`), which plays 11
    /// (`:53339`). The Back row emits `Action::CancelGivingPassword` (the App
    /// runs the menuMode 0 + disconnect + clear); Escape rides the same
    /// `flag5` arm.
    #[test]
    fn w4_g23_the_password_cancel_back_row_ticks_11() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        // `CanceledGivingServerPassword` (`Main.cs:53337-53343`): the Back
        // row plays 11 (`:53339`), sets menuMode 0, disconnects and clears the
        // password -> `Action::CancelGivingPassword`.
        let mut m = menu(Page::JoinPassword);
        m.join_password = "typed".into();
        assert!(matches!(m.activate(3), Action::CancelGivingPassword));
        assert_eq!(m.page, Page::JoinPassword, "the App runs the mode-0 hop");
        assert!(m.join_password.is_empty());
        assert_eq!(m.take_cue(), Some("Menu_Close"), "`:53339`");
        // Escape (`flag5` OR, `Main.cs:49938-49942`) queues the same 11.
        let mut m = menu(Page::JoinPassword);
        assert!(matches!(
            m.key(winit::keyboard::KeyCode::Escape),
            Action::CancelGivingPassword
        ));
        assert_eq!(m.take_cue(), Some("Menu_Close"), "`:49938`'s flag5 OR");
    }

    // ---- W4-g22: the per-site cue queue (1.4.6.2 DrawMenu arms) -----------
    // Written, not run (code-only mode). Every assertion pins the C# site's
    // own `PlaySound` id through the `pending_cue`/`take_cue` seam.

    #[test]
    fn g22_forward_opens_queue_ten_and_back_rows_eleven() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        // Main -> Multiplayer: `menuMode = 12` (`:50271`) plays 10 and emits
        // the redirect Action.
        let mut m = menu(Page::Main);
        assert!(matches!(m.activate(1), Action::Multiplayer));
        assert_eq!(m.take_cue(), Some("Menu_Open"));
        // Lobby stand-in Back (`UI.Back`, row 4) -> character select:
        // `UIMultiplayerLobby.cs:1545` plays 11.
        let mut m = menu(Page::Multiplayer);
        assert!(matches!(m.activate(4), Action::Multiplayer));
        assert_eq!(m.take_cue(), Some("Menu_Close"));
        // Settings -> General: `:51085` plays 10 (mode 11 row 0 -> 112).
        let mut m = menu(Page::Settings);
        m.activate(0);
        assert_eq!(m.take_cue(), Some("Menu_Open"));
        // General Back -> Settings: `:51233` plays 11 (mode 112 Back -> 11).
        let mut m = menu(Page::General);
        m.activate(5);
        assert_eq!(m.take_cue(), Some("Menu_Close"));
        // Credits Back -> Main: `:51067` plays 11 (menuMode 3000 Back -> 0).
        let mut m = Menu::open_credits(Settings::default());
        m.activate(0);
        assert_eq!(m.take_cue(), Some("Menu_Close"));
    }

    #[test]
    fn g22_the_volume_open_is_the_eleven_quirk_and_the_accept_rows_are_silent() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        // Settings row 3 (Volume): `:51106` plays 11 — a FORWARD open with
        // the close cue (the C# quirk, `menuMode = 26` at `:51107`).
        let mut m = menu(Page::Settings);
        m.activate(3);
        assert_eq!(m.page, Page::Volume);
        assert_eq!(m.take_cue(), Some("Menu_Close"));
        // JoinIp Accept -> JoinPort: `OnSubmitServerIP` (`:53457-53463`)
        // plays 12 (`:53460`) — g23's tail site, landed on this queue by
        // the union (g22's probe left the arm cue-less for g23's seam).
        let mut m = menu(Page::JoinIp);
        m.get_ip = "127.0.0.1".into();
        let accept = m.items().iter().position(|i| !i.header && i.label == crate::lang::menu(4)).unwrap();
        m.activate(accept);
        assert_eq!(m.page, Page::JoinPort);
        assert_eq!(m.take_cue(), Some("Menu_Tick"));
        // JoinPort Accept: `OnSubmitServerPort` (`:52339-52342` ->
        // `:53446-53455`) has no PlaySound — silent; emits the Join at once.
        let mut m = menu(Page::JoinPort);
        m.get_port = "7777".into();
        let accept = m.items().iter().position(|i| !i.header && i.label == crate::lang::menu(4)).unwrap();
        assert!(matches!(m.activate(accept), Action::Join { .. }));
        assert_eq!(m.page, Page::JoinPort);
        assert_eq!(m.take_cue(), None);
        // HostPassword Back: `ExitServerPasswordMenu` (`Main.cs:50061-50065`
        // -> `:53419-53430`) is SILENT; clears the password; opens the world
        // select (mode 6; the port has no Steam network).
        let mut m = menu(Page::HostPassword);
        m.server_password = "x".into();
        assert!(matches!(m.activate(3), Action::ExitServerPassword));
        assert!(m.server_password.is_empty());
        assert_eq!(m.take_cue(), None);
        // JoinPassword Back: `CanceledGivingServerPassword`
        // (`Main.cs:49938-49942` -> `:53337-53343`) plays 11, returns to
        // menuMode 0 and disconnects.
        let mut m = menu(Page::JoinPassword);
        assert!(matches!(m.activate(3), Action::CancelGivingPassword));
        assert_eq!(m.take_cue(), Some("Menu_Close"));
    }

    #[test]
    fn g22_toggles_queue_twelve_except_the_silent_cycles_and_quit() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        // AutoSave row 0: `:51161` plays 12 (mode 112 row 0).
        let mut m = menu(Page::General);
        m.activate(0);
        assert_eq!(m.take_cue(), Some("Menu_Tick"));
        // The 889 lobby XOR: `Main.cs:50131` plays 12.
        let mut m = menu(Page::ServerSettings);
        m.activate(1);
        assert_eq!(m.take_cue(), Some("Menu_Tick"));
        // MinimapFrame (`:51311`), ResourceSets (`:51319`), BossBarText
        // (`:51338`): the cycle helpers play NOTHING (mode 1112, `:51236-51355`).
        let mut m = menu(Page::Interface);
        for row in [6, 7, 9] {
            m.activate(row);
            assert_eq!(m.take_cue(), None, "row {row} is a silent cycle");
        }
        // PortraitPreference (`:51331`) and FlashyEffectsInterface
        // (`:51344`) DO play 12.
        for row in [8, 10] {
            m.activate(row);
            assert_eq!(m.take_cue(), Some("Menu_Tick"), "row {row} ticks");
        }
        // The Quit row (`:50321-50324`) sets GameAskedToQuit — NO cue.
        let mut m = menu(Page::Main);
        let action = m.activate(6);
        assert!(matches!(action, Action::Quit));
        assert_eq!(m.take_cue(), None);
    }

    #[test]
    fn g22_the_out_rows_and_confirms_cue_per_site() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        // Singleplayer (`:50263`) and Achievements (`:50278`) play 10.
        let mut m = menu(Page::Main);
        assert!(matches!(m.activate(0), Action::Singleplayer));
        assert_eq!(m.take_cue(), Some("Menu_Open"));
        assert!(matches!(m.activate(2), Action::Achievements));
        assert_eq!(m.take_cue(), Some("Menu_Open"));
        // Confirm Yes plays 10 (`:50776`/`:51049`/`:50823`), No plays 11
        // (`:50782`/`:51054`/`:50829`); Escape ORs into No (`flag5`).
        for page in [Page::ConfirmDeletePlayer, Page::ConfirmDeleteWorld, Page::ConfirmDiscard] {
            let mut m = menu(page);
            assert!(matches!(m.activate(1), Action::ConfirmYes));
            assert_eq!(m.take_cue(), Some("Menu_Open"));
            assert!(matches!(m.activate(2), Action::ConfirmNo));
            assert_eq!(m.take_cue(), Some("Menu_Close"));
            assert!(matches!(m.key(winit::keyboard::KeyCode::Escape), Action::ConfirmNo));
            assert_eq!(m.take_cue(), Some("Menu_Close"));
        }
    }

    #[test]
    fn g22_the_language_rows_split_ten_and_twelve_by_page() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        // The settings language page (1213): `:49868` plays 12, stays up.
        let mut m = menu(Page::Language);
        m.activate(1);
        assert_eq!(m.page, Page::Language);
        assert_eq!(m.take_cue(), Some("Menu_Tick"));
        // The first-launch picker (1212): `:49835` plays 10, jumps to title.
        let mut m = menu(Page::LanguageInitial);
        m.activate(1);
        assert_eq!(m.page, Page::Main);
        assert_eq!(m.take_cue(), Some("Menu_Open"));
        crate::lang::init(tr_core::localization::GameCulture::English);
    }

    #[test]
    fn g22_text_edits_tick_on_change_and_backspace_is_diff_gated() {
        // `character` appends -> the string changed -> 12 (`:52115-52118`).
        let mut m = menu(Page::JoinIp);
        m.character('1');
        assert_eq!(m.take_cue(), Some("Menu_Tick"));
        // Backspace on a non-empty string: changed -> 12.
        m.key(winit::keyboard::KeyCode::Backspace);
        assert_eq!(m.take_cue(), Some("Menu_Tick"));
        // Backspace on the empty string: NO change, NO cue.
        m.key(winit::keyboard::KeyCode::Backspace);
        assert_eq!(m.take_cue(), None);
        // The connecting overlay (mode 14, `Main.cs:49948-49985`) is tested
        // before the input screens in the DrawMenu chain and eats text (the
        // port's `connecting` early return) — no cue.
        let mut m = menu(Page::JoinPassword);
        m.connecting = true;
        m.character('x');
        assert_eq!(m.take_cue(), None);
    }

    /// W4-g22 DOC-SWEEP witness (AUDIT 4 c6699) — the connecting overlay's
    /// Cancel (`Main.cs:49948-49970`): row 0 is the status header
    /// (`array[0] = true`, `:49951-49952`) and a click there is inert; only
    /// the Cancel row (index 1, `selectedMenu == 1`, `:49961`) and Escape
    /// (the flag5 arm) answer `CancelConnect` with ONE Menu_Close queued
    /// (`:49967`), and the text stays eaten (no 12).
    #[test]
    fn doc_sweep_connecting_cancel_queues_eleven() {
        let mut m = menu(Page::JoinPassword);
        m.connecting = true;
        // Row 0 is the status header: clicking it does nothing.
        m.hover = Some(0);
        assert!(matches!(m.click(), Action::None));
        assert_eq!(m.take_cue(), None);
        // The Cancel row (index 1) disconnects and queues 11.
        m.hover = Some(1);
        assert!(matches!(m.click(), Action::CancelConnect));
        assert_eq!(m.take_cue(), Some("Menu_Close"));
        // Escape (the flag5 arm) does the same.
        assert!(matches!(m.key(winit::keyboard::KeyCode::Escape), Action::CancelConnect));
        assert_eq!(m.take_cue(), Some("Menu_Close"));
        // Typing stays silent under the overlay.
        m.character('x');
        assert_eq!(m.take_cue(), None);
        // Once the overlay clears, the page's own semantics return
        // (`JoinPassword` Back/Escape runs `CanceledGivingServerPassword`).
        m.connecting = false;
        assert!(matches!(
            m.key(winit::keyboard::KeyCode::Escape),
            Action::CancelGivingPassword
        ));
    }

    /// A08-0085 — `Main.statusText` is filled when a join/host starts:
    /// `OnSubmitServerPort` (`Main.cs:53454`, also recent rows `:52180`) and
    /// `HostAndPlay` (`:53414`), so the connecting overlay never falls back to
    /// the port placeholder.
    #[test]
    fn a08_0085_connecting_status_filled_on_join_and_host() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let expected_join =
            crate::lang::text_args("Net.ConnectingTo", &["127.0.0.1".to_string()]);
        // Join port Accept by click and by Enter (`OnSubmitServerPort`).
        let mut m = menu(Page::JoinPort);
        m.get_ip = "127.0.0.1".into();
        m.get_port = "7777".into();
        assert!(matches!(m.activate(2), Action::Join { .. }));
        assert_eq!(m.status.as_deref(), Some(expected_join.as_str()));
        let mut m = menu(Page::JoinPort);
        m.get_ip = "127.0.0.1".into();
        m.get_port = "7777".into();
        assert!(matches!(m.key(winit::keyboard::KeyCode::Enter), Action::Join { .. }));
        assert_eq!(m.status.as_deref(), Some(expected_join.as_str()));
        // Password request submit keeps the connecting status.
        let mut m = menu(Page::JoinPassword);
        m.get_ip = "127.0.0.1".into();
        m.get_port = "7777".into();
        assert!(matches!(m.activate(2), Action::Join { .. }));
        assert_eq!(m.status.as_deref(), Some(expected_join.as_str()));
        // Host password Accept by click and by Enter (`HostAndPlay`).
        let expected_host = crate::lang::menu(8);
        let mut m = menu(Page::HostPassword);
        assert!(matches!(m.activate(2), Action::Host { .. }));
        assert_eq!(m.status.as_deref(), Some(expected_host.as_str()));
        let mut m = menu(Page::HostPassword);
        assert!(matches!(m.key(winit::keyboard::KeyCode::Enter), Action::Host { .. }));
        assert_eq!(m.status.as_deref(), Some(expected_host.as_str()));
        // The overlay row 0 renders that status, not the placeholder.
        let mut m = menu(Page::JoinPort);
        m.get_ip = "127.0.0.1".into();
        m.get_port = "7777".into();
        m.activate(2);
        m.connecting = true;
        assert_eq!(m.items()[0].label, expected_join);
    }

    /// W4-g22 DOC-SWEEP witness — the 200/201 pages' rows and cues
    /// (`Main.cs:50172-50206` / `:50207-50225`): 200's Load Backup queues
    /// NOTHING in the menu (the App's `.bak` probe owns the 10/11,
    /// `Main.cs:50188`/`:50194`), its Cancel queues 11 (`:50202`);
    /// 201's "No backup found" row is a non-clickable heading and its Back
    /// queues 11 (`:50221`); Escape rides the same rows (`| flag5`).
    #[test]
    fn doc_sweep_load_failed_pages_queue_their_own_cues() {
        let mut m = menu(Page::LoadFailedBackup);
        let items = m.items();
        assert_eq!(items.len(), 3);
        assert!(items[0].header, "the Load failed! header");
        assert_eq!(items[1].y, 70.0);
        assert_eq!(items[2].y, 50.0);
        assert!(matches!(m.activate(1), Action::LoadBackup));
        assert_eq!(m.take_cue(), None, "the App probe owns the cue");
        assert!(matches!(m.activate(2), Action::CancelLoadFailed));
        assert_eq!(m.take_cue(), Some("Menu_Close")); // `:50202`
        assert!(matches!(m.key(winit::keyboard::KeyCode::Escape), Action::CancelLoadFailed));
        assert_eq!(m.take_cue(), Some("Menu_Close"));
        // 201: the middle row is dead, Back plays 11.
        let mut m = menu(Page::LoadFailedNoBackup);
        let items = m.items();
        assert!(items[1].header, "No backup found is array[1] = true");
        assert_eq!(items[1].y, -30.0);
        assert!(matches!(m.activate(1), Action::None));
        assert_eq!(m.take_cue(), None);
        assert!(matches!(m.activate(2), Action::CancelLoadFailed));
        assert_eq!(m.take_cue(), Some("Menu_Close")); // `:50221`
        // The layouts: num2 -= 30 -> 220 over the 250 default.
        assert_eq!(Page::LoadFailedBackup.layout().y0, 220.0);
        assert_eq!(Page::LoadFailedNoBackup.layout().y0, 220.0);
    }

    #[test]
    fn g22_escape_parent_walk_queues_eleven_and_take_cue_drains_once() {
        let mut m = menu(Page::General);
        m.key(winit::keyboard::KeyCode::Escape);
        assert_eq!(m.page, Page::Settings);
        assert_eq!(m.take_cue(), Some("Menu_Close")); // `:51233`'s flag5 arm
        // The drain is take-once: a second read is None.
        assert_eq!(m.take_cue(), None);
        // The in-game keybinds Back rides IngameFancyUI.Close's loud 11.
        let mut m = menu(Page::Keybindings);
        m.in_game_keybinds = true;
        assert!(matches!(m.key(winit::keyboard::KeyCode::Escape), Action::ReturnToWorld));
        assert_eq!(m.take_cue(), Some("Menu_Close"));
    }

    // ---- W4-g23 union: the 75-site census replay (written not run) --------
    // The g23 window's rows g22's generic arms MISSED, ported in the union.
    // Each assertion pins the census id through the ONE activation drain.

    /// The Video page's two forward opens that play the CLOSE cue
    /// (`Main.cs:51370` Parallax, `:51443` Effects — the `:51106` Volume
    /// quirk's twins g22's window ended before).
    #[test]
    fn w4_g23_union_the_video_parallax_and_effects_opens_play_eleven() {
        let mut m = menu(Page::Video);
        m.activate(1); // Parallax row (`:51370`)
        assert_eq!(m.page, Page::Parallax);
        assert_eq!(m.take_cue(), Some("Menu_Close"));
        let mut m = menu(Page::Video);
        m.activate(9); // Effects row (`:51443`)
        assert_eq!(m.page, Page::Effects);
        assert_eq!(m.take_cue(), Some("Menu_Close"));
        // Resolution stays a plain forward 10 (`:51363`).
        let mut m = menu(Page::Video);
        m.activate(0);
        assert_eq!(m.page, Page::Resolution);
        assert_eq!(m.take_cue(), Some("Menu_Open"));
    }

    /// Both Reset-to-Default rows play 11 (`Main.cs:51818` map /
    /// `:51911` gameplay) — g22's `Act::ResetKeys` arm was cue-less.
    #[test]
    fn w4_g23_union_the_reset_keys_rows_play_eleven() {
        let mut m = menu(Page::MapKeys);
        m.activate(6); // the map Reset row
        assert_eq!(m.take_cue(), Some("Menu_Close")); // `:51818`
        let mut m = menu(Page::Keybindings);
        m.activate(14); // the gameplay Reset row
        assert_eq!(m.take_cue(), Some("Menu_Close")); // `:51911`
        // A bind row opens the capture cue-lessly (`:51820-51823`/`:51913-51916`).
        let mut m = menu(Page::Keybindings);
        m.activate(0);
        assert_eq!(m.take_cue(), None);
    }

    /// The wired Resolution rows keep their vanilla activation cues
    /// (`Main.cs:51550` cycle 12, `:51570` borderless 12, `:51594` Apply 11);
    /// the Fullscreen row delegates to `SetDisplayMode`, which is SILENT
    /// (`:66253-66432` — no `PlaySound`; mode 111 is `Main.cs:51538-51611`).
    #[test]
    fn w4_g23_union_the_resolution_rows_keep_their_cues() {
        let mut m = menu(Page::Resolution);
        assert!(matches!(m.activate(0), Action::CycleResolution)); // `:51550`
        assert_eq!(m.take_cue(), Some("Menu_Tick"));
        assert!(matches!(m.activate(1), Action::ToggleBorderless)); // `:51570`
        assert_eq!(m.take_cue(), Some("Menu_Tick"));
        assert!(matches!(m.activate(2), Action::ToggleFullscreen)); // silent
        assert_eq!(m.take_cue(), None);
        assert!(matches!(m.activate(3), Action::ApplyDisplay)); // `:51594`
        assert_eq!(m.take_cue(), Some("Menu_Close"));
        assert_eq!(m.page, Page::Resolution, "the App applies and opens 1111");
        m.activate(4); // Back (`:51607`)
        assert_eq!(m.page, Page::Video);
        assert_eq!(m.take_cue(), Some("Menu_Close"));
    }

    /// The wired ManageControls row (`Main.cs:52034-52036`, AUDIT 4 c6732 —
    /// `Action::ManageControls`, sound 10) and the Main page's ResourcePacks
    /// row play 10; ResourcePacks is NOT a Hint row — it opens the real pack
    /// screen (`OpenResourcePacksMenu(null)`, `:50301`, mode 0 no-Steam row
    /// `:50297-50302`).
    #[test]
    fn w4_g23_union_the_manage_controls_and_resource_packs_rows_play_ten() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        let mut m = menu(Page::Controls);
        assert!(matches!(m.activate(2), Action::ManageControls)); // `:52034`
        assert!(m.hint.is_none(), "the real ManageControls panel, not a hint");
        assert_eq!(m.take_cue(), Some("Menu_Open"));
        let mut m = menu(Page::Main);
        m.activate(3); // ResourcePacks (`:50297-50302`)
        assert!(m.hint.is_none(), "the real pack screen, not a hint");
        assert_eq!(m.take_cue(), Some("Menu_Open")); // `:50300`
    }

    /// The union queue contract: an ACTIVATION cue lands on `pending_cue`
    /// (the event-loop drain) and NEVER on the chrome `pending_ticks`; a
    /// DRAW-TIME chrome tick lands on `pending_ticks` and never on
    /// `pending_cue`. The two drains cannot double-play one site.
    #[test]
    fn w4_g23_union_the_activation_and_chrome_queues_never_overlap() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        // Activation: the IP Accept queues the submit 12 on pending_cue.
        let mut m = menu(Page::JoinIp);
        m.get_ip = "127.0.0.1".into();
        m.activate(9);
        assert_eq!(m.take_cue(), Some("Menu_Tick"));
        assert!(m.take_pending_ticks().is_empty(), "no chrome leak");
        // Chrome: a volume-bar hover-enter queues on pending_ticks only.
        let mut m = menu(Page::Volume);
        let right_x = 1600.0 / 2.0 - 40.0 + 37.0;
        let (_, hit) = sliders::value_bar_rects(right_x, 332.0);
        m.mouse = Vec2::new(hit[0] + hit[2] * 0.5, hit[1] + hit[3] * 0.5);
        m.mouse_down = false;
        m.drag_volume_screen(1600.0);
        assert_eq!(m.take_pending_ticks(), vec![12]);
        assert_eq!(m.take_cue(), None, "no activation leak");
    }

    /// A08-0248 — `Main.CycleNPCPortraitMode` (`Main.cs:41367-41386`) is a
    /// switch with no default arm: an out-of-range stored value (settings keeps
    /// the raw int, `PortraitPreference = 9`) stays unchanged, and `i32::MAX`
    /// must not overflow the old `(v + 1) % 4`.
    #[test]
    fn a08_0248_portrait_preference_out_of_range_stays_unchanged() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        for raw in [9, -1, i32::MAX, i32::MIN] {
            let mut m = menu(Page::Interface);
            m.settings.portrait_preference = raw;
            m.toggle(Toggle::PortraitPreference);
            assert_eq!(
                m.settings.portrait_preference, raw,
                "out-of-range PortraitPreference {raw} stays unchanged (C# switch has no default)"
            );
        }
        let mut m = menu(Page::Interface);
        m.settings.portrait_preference = 3;
        m.toggle(Toggle::PortraitPreference);
        assert_eq!(m.settings.portrait_preference, 0, "Disabled -> Detailed");
    }

    /// A08-0247 — a language row raises `Main.changeTheTitle` (`Main.cs:49866`
    /// on 1213, `:49832` on 1212); `apply_menu_action` drains it through
    /// `flush_menu_change_title`, which re-rolls `window_title()`.
    #[test]
    fn a08_0247_set_language_raises_change_title() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        let before = crate::lang::active_culture();
        let mut m = menu(Page::Language);
        assert!(!m.change_title, "no title re-roll before a language pick");
        m.activate(1);
        assert!(m.change_title, "1213 language row sets changeTheTitle");
        let mut m = menu(Page::LanguageInitial);
        assert!(!m.change_title);
        m.activate(1);
        assert!(m.change_title, "1212 first-launch pick sets changeTheTitle");
        crate::lang::set_language(before);
        let src = include_str!("../app/clicks.rs").replace("\r\n", "\n");
        assert!(
            src.contains("self.flush_menu_change_title();"),
            "apply_menu_action drains changeTheTitle after the action"
        );
        assert!(
            src.contains("w.set_title(title.as_str())"),
            "the drain calls Window::set_title with the re-rolled title"
        );
    }

    /// A08-0077 — `Main.cs:50061-50068`: Enter is `inputTextEnter` and always
    /// runs `HostAndPlay`; the `selectedMenu == 3` Back arm is click-only and
    /// `selectedMenu` is never set by hover (`Main.cs:53185-53188`). On the
    /// non-input pages plain Enter is inert unless the arrow keys selected
    /// the row (a merely hovered row is never activated by Enter).
    #[test]
    fn a08_0077_enter_ignores_hovered_row_and_hostpassword_submits() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        let mut m = menu(Page::HostPassword);
        m.server_password = "pw".into();
        m.selected = 3; // hovered Back row
        match m.key(winit::keyboard::KeyCode::Enter) {
            Action::Host { port: 7777, password } => assert_eq!(password, "pw"),
            _ => panic!("Enter on HostPassword submits HostAndPlay, even over Back"),
        }
        // Confirm page: hover over Yes (row 1) then Enter must not confirm.
        let mut m = menu(Page::ConfirmDeletePlayer);
        m.selected = 1;
        m.hover = Some(1);
        assert!(matches!(
            m.key(winit::keyboard::KeyCode::Enter),
            Action::None
        ));
        // Main menu: hover over Quit (last row) then Enter must not quit.
        let mut m = menu(Page::Main);
        m.selected = m.items().len() - 1;
        m.hover = Some(m.selected);
        assert!(matches!(
            m.key(winit::keyboard::KeyCode::Enter),
            Action::None
        ));
        // Arrow-key keyboard play still works: Down moves to row 1 and Enter
        // activates that row (the guard does not kill keyboard play).
        let mut m = menu(Page::Main);
        assert_eq!(m.selected, 0);
        m.key(winit::keyboard::KeyCode::ArrowDown);
        assert_eq!(m.selected, 1);
        assert!(matches!(
            m.key(winit::keyboard::KeyCode::Enter),
            Action::Multiplayer
        ));
    }

    /// A08-0249 — `Main.cs:20309-20364`: the Ctrl arm of `GetInputText` never
    /// runs the else-arm key loop, so `inputTextEnter`/`inputTextEscape` stay
    /// false; Ctrl+Enter does not submit JoinPort and Ctrl+Escape does not
    /// Back out. Backspace lives outside the if/else (`:20369`) and
    /// Ctrl+Alt+Enter takes the else arm (`:20309` needs `!PressingAlt`).
    #[test]
    fn a08_0249_ctrl_chords_do_not_enter_or_escape_input_pages() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut m = menu(Page::JoinPort);
        m.get_port = "7777".into();
        assert!(matches!(
            m.key_with_modifiers(winit::keyboard::KeyCode::Enter, true, false, false, false),
            Action::None
        ));
        assert_eq!(m.page, Page::JoinPort, "Ctrl+Enter must not submit");
        assert!(matches!(
            m.key_with_modifiers(winit::keyboard::KeyCode::Escape, true, false, false, false),
            Action::None
        ));
        assert_eq!(m.page, Page::JoinPort, "Ctrl+Escape must not Back out");
        assert_eq!(m.take_cue(), None, "swallowed chords queue no cue");
        // Ctrl+Backspace still trims (`:20369` sits outside the Ctrl if/else).
        assert!(matches!(
            m.key_with_modifiers(winit::keyboard::KeyCode::Backspace, true, false, false, false),
            Action::None
        ));
        assert_eq!(m.get_port, "777");
        // Ctrl+Alt falls into the else arm and submits like plain Enter.
        assert!(matches!(
            m.key_with_modifiers(winit::keyboard::KeyCode::Enter, true, false, true, false),
            Action::Join { .. }
        ));
    }

    /// A08-0250 — `Main.cs:20315-20323`: Ctrl+X / Ctrl+C / Ctrl+Insert (and
    /// Shift+Delete, `:20333-20337`) assign `IClipboard.Value = oldString`
    /// unconditionally, even for an empty field. Source-scan pins the three
    /// clipboard writes outside any `if` guard (the OS clipboard bridge stays
    /// untouched by the test).
    #[test]
    fn a08_0250_copy_and_cut_write_clipboard_unconditionally() {
        let src = include_str!("actions.rs").replace("\r\n", "\n");
        let body = src
            .split("fn input_text_shortcut(")
            .nth(1)
            .and_then(|s| s.split("pub fn key(").next())
            .expect("input_text_shortcut body");
        for arm in ["K::KeyX =>", "K::KeyC | K::Insert =>", "K::Delete =>"] {
            let piece = body.split(arm).nth(1).expect(arm);
            let piece = &piece[..piece.len().min(400)];
            let call = piece
                .find("clipboard::set_text(target.as_str())")
                .expect("set_text call in arm");
            assert!(
                !piece[..call].contains("if "),
                "{arm} must write the clipboard without an emptiness guard: {piece:?}"
            );
        }
    }

    /// A08-0251 — `Main.cs:20388-20392`: Backspace parses the line with
    /// `ChatManager.ParseMessage` and drops a completed `DeleteWhole` tag
    /// (`[i:…]`/`[g:…]`) as a unit; plain text trims one character.
    #[test]
    fn a08_0251_backspace_drops_whole_chat_tag_in_input_pages() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut m = menu(Page::JoinPassword);
        m.join_password = "pw[i:2]".into();
        assert!(matches!(m.key(winit::keyboard::KeyCode::Backspace), Action::None));
        assert_eq!(m.join_password, "pw", "item tag dropped as a unit");
        assert_eq!(m.take_cue(), Some("Menu_Tick"));
        m.key(winit::keyboard::KeyCode::Backspace);
        assert_eq!(m.join_password, "p", "plain tail trims one char");
        let mut m = menu(Page::HostPassword);
        m.server_password = "x[g:0]".into();
        m.key(winit::keyboard::KeyCode::Backspace);
        assert_eq!(m.server_password, "x", "glyph tag dropped as a unit");
    }

    /// A08-0252 — `Main.cs:49785`: `flag5` is the rebindable Inventory Back
    /// key, not a literal Escape. The `back` flag routes any bound key through
    /// the Back arm, while a literal Escape with `back = false` (rebound away)
    /// is inert; `key()` keeps Escape-as-Back for the other tests.
    #[test]
    fn a08_0252_back_flag_drives_menu_back_not_literal_escape() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        // A non-Escape key with back=true acts as Back (Inventory bound to I).
        let mut m = menu(Page::JoinPort);
        assert!(matches!(
            m.key_with_modifiers(winit::keyboard::KeyCode::KeyI, false, false, false, true),
            Action::CharSelect
        ));
        assert_eq!(m.take_cue(), Some("Menu_Close"));
        // A literal Escape with back=false (Inventory rebound away) is inert.
        let mut m = menu(Page::JoinPort);
        assert!(matches!(
            m.key_with_modifiers(winit::keyboard::KeyCode::Escape, false, false, false, false),
            Action::None
        ));
        assert_eq!(m.page, Page::JoinPort);
        assert_eq!(m.take_cue(), None);
    }
}

#[cfg(test)]
mod menu_header_focus_tests {
    use super::*;
    use super::tests::menu;

    /// The Video→Effects page's row 0 is the `UI.Effects` title
    /// (`array[0] = true`, `Main.cs:51466-51481`: `array9[0] = "UI.Effects"`
    /// at `:51477`, `array[0] = true` at `:51478`, in the menuMode 2008 arm
    /// `:51466`); the vanilla navigator only adds clickable rows to
    /// `GamepadMainMenuHandler.MenuItemPositions` (`:53162-53164`), so the
    /// title never highlights or opens the page focused on itself.
    #[test]
    fn the_effects_header_is_skipped_by_focus_and_navigation() {
        let mut m = Menu::new(crate::settings::Settings::default(), String::new());
        m.page = Page::Effects;
        let items = m.items();
        assert!(items[0].header, "the Effects row is a heading");
        assert_eq!(m.first_selectable(), 1, "opens on the first toggle");
        m.selected = 0;
        assert_eq!(m.next_selectable(0, 1), 1, "Down skips the header");
        m.selected = 1;
        assert_eq!(
            m.next_selectable(1, -1),
            1,
            "Up stops at the first selectable row: the chain has Up = -1, no wrap"
        );
        assert_ne!(m.next_selectable(1, -1), 0, "never lands on the header");
        assert_eq!(
            m.next_selectable(items.len() - 1, 1),
            items.len() - 1,
            "Down stops at the last row: the chain has Down = -2, no wrap"
        );
    }

    /// `Main.cs:53171`/`:53196` compare the left/top edges with a strict
    /// `>`: the exact left/top pixel is not a hover (unlike
    /// `Rectangle.Contains`, which `ui::in_rect` ports).
    #[test]
    fn w5_menu_row_hover_uses_strict_left_and_top_edges() {
        let mut m = Menu::new(crate::settings::Settings::default(), String::new());
        m.boxes.push([0.0, 0.0, 100.0, 50.0]);
        m.update_hover(Vec2::new(0.0, 0.0));
        assert_eq!(m.hover, None, "the exact left/top pixel is outside");
        m.update_hover(Vec2::new(0.5, 0.5));
        assert!(m.hover.is_some(), "just inside the strict edge is a hit");
    }

    /// A08-0080 — stale boxes from the previous page may name row indices past
    /// the new page's `items()`; `update_hover` must treat `get(i) == None` as
    /// a miss (C# hit-tests the same frame's row array, `Main.cs:53171-53180`),
    /// not write the out-of-range index into `selected`/`focus_keyboard`.
    #[test]
    fn a08_0080_update_hover_ignores_out_of_range_stale_box() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut m = Menu::new(crate::settings::Settings::default(), String::new());
        m.page = Page::Credits; // one row (Back)
        assert_eq!(m.items().len(), 1);
        m.selected = 0;
        m.focus_keyboard = false;
        m.boxes = (0..4)
            .map(|i| [0.0, 100.0 * i as f32, 200.0, 50.0])
            .collect();
        // Box 3 belongs to the previous page: items().get(3) is None.
        m.update_hover(Vec2::new(10.0, 310.0));
        assert_eq!(m.hover, None, "an out-of-range box is a miss");
        assert_eq!(m.selected, 0, "selected stays in range");
        assert!(!m.focus_keyboard, "no keyboard focus on a miss");
        // A real row still hits.
        m.update_hover(Vec2::new(10.0, 10.0));
        assert_eq!(m.hover, Some(0));
        assert_eq!(m.selected, 0);
        assert!(m.focus_keyboard);
    }

    /// A08-0082 — `DrawMenu` re-reads `Main.mouseX/mouseY` from the live
    /// pointer every frame (`Main.cs:53171`, `PlayerInput.cs:2557`/`:2583`);
    /// `Menu::draw` starts with `set_frame_pointer(live)` so the hover refresh
    /// sees the current pointer even with no `CursorMoved` (menu just opened,
    /// window resized). The old code hit-tested the cached `mouse == ZERO`.
    #[test]
    fn a08_0082_draw_refreshes_hover_from_live_frame_pointer() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut m = Menu::new(crate::settings::Settings::default(), String::new());
        m.page = Page::Credits;
        m.boxes = vec![[400.0, 200.0, 300.0, 50.0]];
        assert_eq!(m.mouse, Vec2::ZERO, "fresh menu has no cached pointer");
        let live = Vec2::new(500.0, 220.0);
        m.set_frame_pointer(live);
        let items = m.items();
        m.refresh_hover_from_mouse(&items);
        assert_eq!(m.hover, Some(0), "hover uses the live frame pointer");
        assert_eq!(m.selected, 0);
        // A fresh menu that has never seen CursorMoved still resolves the row.
        let mut fresh = Menu::new(crate::settings::Settings::default(), String::new());
        fresh.page = Page::Credits;
        fresh.boxes = vec![[400.0, 200.0, 300.0, 50.0]];
        fresh.set_frame_pointer(live);
        let fresh_items = fresh.items();
        fresh.refresh_hover_from_mouse(&fresh_items);
        assert_eq!(fresh.hover, Some(0));
        // The frame loop hands the live logical pointer to `Menu::draw`.
        let draw_src = include_str!("../app/frame/draw.rs").replace("\r\n", "\n");
        assert!(draw_src.contains("let menu_live_pointer = self.menu_pointer();"));
        let call = draw_src.split("menu.draw(").nth(1).unwrap_or("");
        let call = &call[..call.len().min(240)];
        assert!(
            call.contains("menu_live_pointer"),
            "Menu::draw must receive the live logical pointer: {call:?}"
        );
    }

    /// A08-0257 — the P6 legacy modes' numeric `TR_PAGE` aliases match the
    /// `menuMode` values in `Main.cs:50766`/`:50806`/`:51039`/`:51058`.
    #[test]
    fn a08_0257_page_from_name_resolves_p6_numeric_aliases() {
        assert_eq!(Menu::page_from_name("5"), Some(Page::ConfirmDeletePlayer));
        assert_eq!(Menu::page_from_name("9"), Some(Page::ConfirmDeleteWorld));
        assert_eq!(Menu::page_from_name("40"), Some(Page::ConfirmDiscard));
        assert_eq!(Menu::page_from_name("3000"), Some(Page::Credits));
    }

    /// A08-0258 — when the layout moves rows out from under a resting pointer,
    /// the DrawMenu hit-test re-derivation drops the stale mouse focus
    /// (`Main.cs:52477-52479`); arrow-key focus survives a resting pointer
    /// (AUDIT 4 c6536).
    #[test]
    fn a08_0258_refresh_hover_clears_stale_mouse_focus_keeps_keyboard_focus() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut m = Menu::new(crate::settings::Settings::default(), String::new());
        m.page = Page::Main;
        m.hover = Some(1);
        m.selected = 1;
        m.focus_keyboard = true;
        m.keyboard_selected = false;
        m.boxes = vec![[0.0, 0.0, 50.0, 50.0]];
        m.set_frame_pointer(Vec2::new(500.0, 500.0));
        let items = m.items();
        m.refresh_hover_from_mouse(&items);
        assert_eq!(m.hover, None, "the pointer no longer hits a row");
        assert!(!m.focus_keyboard, "stale mouse focus must not outlive the row");
        assert_eq!(m.selected, 1, "selected stays where the cursor can re-arm it");
        // Arrow-key focus with the pointer resting over empty space stays.
        let mut k = Menu::new(crate::settings::Settings::default(), String::new());
        k.page = Page::Main;
        k.hover = None;
        k.selected = 2;
        k.focus_keyboard = true;
        k.keyboard_selected = true;
        k.boxes = vec![[0.0, 0.0, 50.0, 50.0]];
        k.set_frame_pointer(Vec2::new(500.0, 500.0));
        let k_items = k.items();
        k.refresh_hover_from_mouse(&k_items);
        assert_eq!(k.hover, None);
        assert!(k.focus_keyboard, "arrow-key focus survives a resting pointer");
        assert!(k.keyboard_selected, "the keyboard selection is not cleared");
    }

    /// A08-0259 — the DrawMenu hit-test plays sound 12 when `focusMenu` changes
    /// (`Main.cs:53219-53222`): a fresh focus queues one tick on the draw-time
    /// chrome queue, and an unchanged focus does not repeat it.
    #[test]
    fn a08_0259_refresh_hover_queues_tick_on_focus_change() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut m = Menu::new(crate::settings::Settings::default(), String::new());
        m.page = Page::Credits;
        m.boxes = vec![[400.0, 200.0, 300.0, 50.0]];
        m.set_frame_pointer(Vec2::new(500.0, 220.0));
        // Previous frame had no focused row: the hit test picks row 0 -> tick.
        let items = m.items();
        m.refresh_hover_from_mouse(&items);
        assert_eq!(m.hover, Some(0));
        assert_eq!(m.take_pending_ticks(), vec![12]);
        // The same focus on the next frame does not tick again.
        m.refresh_hover_from_mouse(&items);
        assert_eq!(m.hover, Some(0));
        assert!(m.take_pending_ticks().is_empty());
        // The hit test moving to another row ticks once more.
        m.page = Page::Main;
        m.boxes = vec![[0.0, 0.0, 50.0, 50.0], [0.0, 100.0, 50.0, 50.0]];
        m.set_frame_pointer(Vec2::new(10.0, 110.0));
        let main_items = m.items();
        m.refresh_hover_from_mouse(&main_items);
        assert_eq!(m.hover, Some(1));
        assert_eq!(m.take_pending_ticks(), vec![12]);
    }

    /// A08-0260 — after a page change `nav_to` clears `hover`; the row under
    /// the stationary pointer is picked by the next draw's hit test
    /// (`Main.cs:53219-53222`) and plays one tick 12.
    #[test]
    fn a08_0260_refresh_hover_ticks_row_under_pointer_after_page_change() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut m = Menu::new(crate::settings::Settings::default(), String::new());
        m.page = Page::Main;
        m.hover = Some(1);
        m.selected = 1;
        m.focus_keyboard = true;
        m.nav_to(Page::Credits);
        assert_eq!(m.hover, None, "nav_to drops the old page's hover");
        assert!(!m.focus_keyboard);
        m.boxes = vec![[400.0, 200.0, 300.0, 50.0]];
        m.set_frame_pointer(Vec2::new(500.0, 220.0));
        let items = m.items();
        m.refresh_hover_from_mouse(&items);
        assert_eq!(m.hover, Some(0), "the Back row under the stationary pointer");
        assert_eq!(m.take_pending_ticks(), vec![12], "one DrawMenu tick 12");
    }

    /// A08-0261 — C#'s credits segments hold live `LocalizedText` references
    /// (`CreditsRollComposer.cs:332-335`) that `ReloadLanguage` rewrites
    /// (`LanguageManager.cs:316`); the port's cached resolved strings must be
    /// dropped on `SetLanguage` so the roll follows the new culture.
    #[test]
    fn a08_0261_set_language_invalidates_cached_credits_lines() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        let before = crate::lang::active_culture();
        crate::lang::init(tr_core::localization::GameCulture::English);
        crate::lang::set_language(tr_core::localization::GameCulture::English);
        let mut m = Menu::new(crate::settings::Settings::default(), String::new());
        m.page = Page::Language;
        m.persist = false;
        m.activate_credits();
        m.step_credits(1.0 / 60.0);
        assert!(m.credits.is_some(), "the roll cache fills on the first step");
        let en = m.credits.as_ref().unwrap()[0].text.clone();
        // Row 6 is Russian in the 12-culture list (row 0 is the header).
        m.activate(6);
        assert_eq!(
            crate::lang::active_culture(),
            tr_core::localization::GameCulture::Russian
        );
        assert!(m.credits.is_none(), "SetLanguage drops the resolved credits cache");
        m.step_credits(1.0 / 60.0);
        let ru = m.credits.as_ref().unwrap()[0].text.clone();
        assert_ne!(ru, en, "the reloaded roll follows the new culture");
        crate::lang::set_language(before);
    }

    /// C0768 — the draw path passes its already-built `items` into the hover
    /// refresh instead of rebuilding the localized rows, and `update_hover`
    /// reads the cached header flags from the last draw between frames.
    #[test]
    fn a5_c0768_hover_uses_cached_row_headers() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut m = menu(Page::Main);
        // Same page/connecting key as the cache: row 0 is marked a heading in
        // the cache although `Main`'s real row 0 is selectable; reading the
        // cache (not `items()`) must drop the hover on row 0.
        m.row_headers = vec![true, false];
        m.row_headers_key = Some((Page::Main, false));
        m.boxes = vec![[0.0, 0.0, 100.0, 50.0], [0.0, 100.0, 100.0, 50.0]];
        m.update_hover(Vec2::new(10.0, 10.0));
        assert_eq!(m.hover, None, "cached heading row is not hovered");
        m.update_hover(Vec2::new(10.0, 110.0));
        assert_eq!(m.hover, Some(1), "cached selectable row hits");
        assert_eq!(m.selected, 1);
        // A stale cache (different page key) falls back to the current rows.
        m.row_headers_key = Some((Page::Settings, false));
        m.hover = None;
        m.update_hover(Vec2::new(10.0, 10.0));
        assert_eq!(m.hover, Some(0), "page Main row 0 is selectable");
        let src = include_str!("mod.rs").replace("\r\n", "\n");
        let call = concat!("self.refresh_hover_from_mouse(&", "items);");
        assert!(src.contains(call), "draw must pass the built items");
        let old_call = concat!("self.refresh_hover_from_mouse(", ");");
        assert!(!src.contains(old_call), "no zero-arg rebuild call remains");
    }

    /// C0769 — the logo easing steps once per drawn frame with no dt scaling
    /// (`Main.cs:49601-49706`), while `time` keeps its wall-clock dt.
    #[test]
    fn a5_c0769_logo_animation_is_per_frame() {
        let mut slow = menu(Page::Main);
        let mut fast = menu(Page::Main);
        slow.step_animation(1.0 / 30.0);
        fast.step_animation(1.0 / 60.0);
        assert_eq!(slow.logo_scale, fast.logo_scale);
        assert_eq!(slow.logo_speed, fast.logo_speed);
        assert_eq!(slow.logo_rot, fast.logo_rot);
        assert_eq!(slow.rot_speed, fast.rot_speed);
        assert!((fast.logo_scale - (1.0 + 1.0 * 9.0e-6)).abs() < 1e-6);
        assert_eq!(fast.logo_speed, 2.0, "logoScaleSpeed++ once per frame");
        assert!((fast.time - 1.0 / 60.0).abs() < 1e-7, "time stays dt-based");
        // Remix branch: `logoScale += logoScaleSpeed * 9E-05f` per frame.
        // Mid-band scale (0.9..1.0) keeps the direction on +1 so the speed ramps.
        let mut remix = menu(Page::Main);
        remix.remix_world = true;
        remix.logo_scale = 0.95;
        remix.step_animation(1.0 / 30.0);
        assert!((remix.logo_scale - (0.95 + 1.0 * 9.0e-5)).abs() < 1e-5);
        assert_eq!(remix.logo_speed, 2.0);
        // Drunk branch: `logoScale -= 0.05f` and `logoScaleSpeed += 1500f`.
        let mut drunk = menu(Page::Main);
        drunk.drunk_world = true;
        drunk.step_animation(1.0 / 30.0);
        assert!((drunk.logo_scale - 0.95).abs() < 1e-6);
        assert_eq!(drunk.rot_speed, 1501.0);
    }

    /// C0770 — `DrawSocialMediaButtons` and the `num114 += 32f` version bump
    /// are gated on `menuMode == 0` (`Main.cs:53258-53263`); the achievements
    /// `MenuUI` overlay (menuMode 888, `legacy_rows == false`) suppresses both.
    #[test]
    fn a5_c0770_social_strip_and_version_bump_gated_by_legacy_rows() {
        assert_eq!(version_up_bump(Page::Main, false, false), 0.0);
        assert_eq!(version_up_bump(Page::Main, false, true), 32.0);
        assert_eq!(version_up_bump(Page::Main, true, true), 0.0);
        let src = include_str!("mod.rs").replace("\r\n", "\n");
        let strip = concat!(
            "if legacy_rows && self.page == Page::Main",
            " && !self.drunk_world"
        );
        assert!(src.contains(strip), "social strip must be gated on legacy_rows");
        let bump = concat!(
            "version_up_bump(self.page, self.drunk_world, ",
            "legacy_rows)"
        );
        assert!(src.contains(bump), "version bump must pass legacy_rows");
    }

    /// C0771 — the connecting overlay renders `statusText` as its row 0
    /// (`Main.cs:49948-49985`); `Menu::draw` must not echo `self.status` a
    /// second time at the bottom of the screen.
    #[test]
    fn a5_c0771_connecting_status_not_echoed_below_overlay() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut m = menu(Page::JoinPort);
        m.status = Some("Connecting to 127.0.0.1".into());
        m.connecting = true;
        assert_eq!(m.items()[0].label, "Connecting to 127.0.0.1");
        assert_eq!(m.items()[1].label, crate::lang::menu(6), "Cancel row");
        let src = include_str!("mod.rs").replace("\r\n", "\n");
        let echo = concat!("if let Some(status) = &self.", "status");
        assert!(!src.contains(echo), "no HUD status echo block in draw");
        let color = concat!("[0.7, 0.95, ", "0.7, 1.0]");
        assert!(!src.contains(color), "the port-only green echo colour is gone");
    }

    /// C0772 — the credits timeline is computed once with the roll and reused
    /// by `step_credits`/`draw_credits`; dropping `credits` (SetLanguage)
    /// rebuilds lines and timeline together.
    #[test]
    fn a5_c0772_credits_timeline_cached_with_roll() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let lines = pages::credits_lines();
        let (starts, end) = credits_timeline(&lines);
        let mut m = menu(Page::Credits);
        m.activate_credits();
        m.step_credits(1.0 / 60.0);
        assert!(m.credits.is_some());
        assert_eq!(m.credits_starts, starts);
        assert_eq!(m.credits_end_time, end);
        // Sentinels survive subsequent frames: the cache is read, not rebuilt.
        m.credits_starts.clear();
        m.credits_end_time = 12345.0;
        m.step_credits(1.0 / 60.0);
        assert!(m.credits_starts.is_empty(), "step_credits reuses cached starts");
        assert_eq!(m.credits_end_time, 12345.0, "step_credits reuses cached end");
        // Invalidating `credits` recomputes both caches on the next step.
        m.credits = None;
        m.step_credits(1.0 / 60.0);
        assert_eq!(m.credits_starts, starts);
        assert_eq!(m.credits_end_time, end);
    }
}
