//! The winit event loop — `impl ApplicationHandler for App`: the window
//! and renderer creation (`resumed`), the input routes (`window_event`)
//! and the continuous redraw pump (`about_to_wait`). (A7: extracted from
//! `main.rs` whole.)

use std::sync::Arc;
use std::time::{Duration, Instant};

use glam::Vec2;
use tr_core::TILE_PX;
use tr_render::{Gpu, SpriteRenderer};
use winit::application::ApplicationHandler;
use winit::dpi::{PhysicalPosition, PhysicalSize, Position, Size};
use winit::event::{ElementState, Ime, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Fullscreen, Window, WindowId};

use crate::app::flow::FrontScreenBehaviours;
use crate::app::App;
use crate::map;
use crate::menu;
use crate::ui::pointer::PointerEvent;

/// The port's stand-in for the `UIElement` reference `UserInterface.Update`
/// dispatches the wheel to (`UserInterface.cs:221`): the immediate-mode scroll
/// surfaces are hit-tested by the callers, so the machine only needs to know
/// **that** an element is under the pointer, not which one.
const SCROLL_UI: u32 = 0;

/// The fixed title used only when the picked `GameTitle` row resolves empty
/// (a launch with broken/absent localization resources).
fn fallback_window_title() -> String {
    format!("Terraria {} (Rust port)", crate::GAME_VERSION)
}

/// `Lang.GetRandomGameTitle` (`Lang.cs:312-315`):
/// `Language.RandomFromCategory("GameTitle").Value` — one entry of the hidden
/// title table (`decompiled/Terraria.Localization.Content.<culture>.json`,
/// `"GameTitle"`), picked with `LanguageManager.RandomFromCategory`'s
/// `random.Next(value.Count)` (`Localization/LanguageManager.cs:425-431`). A missing
/// category yields the `LocalizedText` key `"GameTitle.RANDOM"` (`:427-430`).
///
/// The C# stream is the bare `Main.rand`; when it is null the engine seeds it
/// from the wall clock (`Main.cs:6744-6747`,
/// `Main.rand = new UnifiedRandom((int)DateTime.Now.Ticks)`), so the title
/// differs every launch. The port mirrors that seed (100 ns ticks since year 1,
/// truncated to the low 32 bits) here instead of advancing the deterministic
/// world-seeded `NamedRngs::global()` stream: the title is load-time
/// presentation, and shifting the world stream would break the deterministic
/// world/screenshot invariants for no visible gain.
///
/// `Main.SetTitle` (`Main.cs:6675-6681`) follows the title pick with
/// `rand.Next(200) == 0` -> `boulderLogo = true`; the flag rides into the menu
/// logo draw (`TextureAssets.Logo5`/`Logo6`, `:49728-49731`).
///
/// `apply_menu_action` reuses this for `Main.changeTheTitle` (A08-0247).
pub(super) fn window_title() -> String {
    const CATEGORY: &str = "GameTitle";
    let unix_nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    // `Main.cs:6744-6747`: `(int)DateTime.Now.Ticks` — 100 ns ticks since
    // 0001-01-01, truncated to the low 32 bits like the C# cast.
    let ticks = ((unix_nanos / 100) + 621_355_968_000_000_000) as i32;
    let mut rng = tr_core::UnifiedRandom::new(ticks);
    let count = crate::lang::category_size(CATEGORY);
    let title = if count == 0 {
        // `Localization/LanguageManager.cs:427-430`: `LocalizedText(category + ".RANDOM")`.
        format!("{CATEGORY}.RANDOM")
    } else {
        let index = rng.next_max(count as i32) as usize;
        let title = crate::lang::random_from_category(CATEGORY, index);
        if title.is_empty() {
            fallback_window_title()
        } else {
            title
        }
    };
    // `Main.SetTitle` (`Main.cs:6678-6681`): `if (rand.Next(200) == 0) boulderLogo = true`
    // — one-way set, so a re-roll on `changeTheTitle` (A08-0247) never clears
    // an already-lit boulder logo.
    if rng.next_max(200) == 0 {
        crate::menu::set_boulder_logo(true);
    }
    title
}

/// `TR_WINDOW_SIZE=WxH`: the deterministic capture's client size. The legacy
/// baseline is 1600x900; the pin lets a QA run exercise the same lobby at a
/// larger (monitor-like) client rect without touching `config.json`.
fn window_size_pin() -> Option<PhysicalSize<u32>> {
    let raw = std::env::var("TR_WINDOW_SIZE").ok()?;
    let (w, h) = raw.split_once(['x', 'X'])?;
    Some(PhysicalSize::new(
        w.trim().parse().ok()?,
        h.trim().parse().ok()?,
    ))
}

/// Whether the live window is vanilla's *exclusive* fullscreen (the internal
/// backbuffer stretch) rather than its borderless form. Exclusive fullscreen
/// maps to winit's `Fullscreen::Borderless`; the C# borderless form is a
/// windowed decoration-free form (`IsFullScreen == false`) and carries no
/// winit fullscreen state. The persisted `settings.fullscreen`
/// (`Main.startFullscreen`/`graphics.IsFullScreen`) picks the exclusive arm;
/// `TR_FORCE_FULLSCREEN` keeps the QA stretch capture. (`SetDisplayMode`,
/// `Main.cs:68117-68281`, `SetDisplayModeAsBorderless`, `:53717-53727`.)
fn exclusive_fullscreen_state(has_fullscreen: bool, persisted_fullscreen: bool, forced: bool) -> bool {
    has_fullscreen && (persisted_fullscreen || forced)
}

/// `Main.minScreenW/H` (`Main.cs:768-770`): the floor the `SetDisplayMode`
/// clamp and the windowed `MinimumSize` keep.
const MIN_SCREEN_W: i32 = 800;
const MIN_SCREEN_H: i32 = 600;

/// `Main.MaxWorldViewSize` (`Main.cs:758-762`): the Reach profile's screen
/// ceiling (`Main.cs:3927-3929`) and the 4K gate's display threshold
/// (`Main.cs:11118-11121`).
const MAX_WORLD_VIEW_W: i32 = 1920;
const MAX_WORLD_VIEW_H: i32 = 1200;

/// `Main.SetGraphicsProfileInternal` (`Main.cs:3915-3932`): the HiDef arm's
/// `maxScreenW/H = 4096` (`:3921-3923`); the Reach arm sets the ceiling to
/// `MaxWorldViewSize` (`:3927-3929`).
const HIDEF_MAX_SCREEN_W: i32 = 4096;
const HIDEF_MAX_SCREEN_H: i32 = 4096;

// A08-0331 — `Main.Support4K` (`Main.cs:1923`, `:4435` Put / `:4793` Get) is
// read from the persisted config via `Settings::support_4k()` (default true),
// not a fixed constant.

/// The port's `_selectedGraphicsProfile` (`Main.cs:1929`): the XNA build
/// starts on Reach (the static default `maxScreenW/H = 1920x1200`,
/// `Main.cs:764-766`) and `LoadContent_TryEnteringHiDef` (`:11112-11130`)
/// upgrades to HiDef only when `Support4K`, the adapter supports HiDef and
/// the monitor exceeds `MaxWorldViewSize`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum GraphicsProfile {
    Reach,
    HiDef,
}

impl GraphicsProfile {
    /// `Main.maxScreenW/H` after `SetGraphicsProfileInternal`
    /// (`Main.cs:3919-3931`).
    fn max_screen(self) -> (i32, i32) {
        match self {
            GraphicsProfile::Reach => (MAX_WORLD_VIEW_W, MAX_WORLD_VIEW_H),
            GraphicsProfile::HiDef => (HIDEF_MAX_SCREEN_W, HIDEF_MAX_SCREEN_H),
        }
    }
}

/// `Main.LoadContent_TryEnteringHiDef`'s profile pick (`Main.cs:11112-11130`,
/// the XNA arm `:11122-11125`): `flag = Support4K && adapter.
/// IsProfileSupported(HiDef)` and the display must exceed
/// `MaxWorldViewSize` (1920x1200) on at least one axis (`:11118-11121`
/// clears `flag` only when `Width <= 1920 && Height <= 1200`). Without it
/// the profile stays Reach and the ceiling stays 1920x1200 (`:764-766`).
fn selected_graphics_profile(
    support_4k: bool,
    adapter_supports_hidef: bool,
    monitor: (u32, u32),
) -> GraphicsProfile {
    let mut flag = support_4k && adapter_supports_hidef;
    if monitor.0 as i32 <= MAX_WORLD_VIEW_W && monitor.1 as i32 <= MAX_WORLD_VIEW_H {
        flag = false;
    }
    if flag {
        GraphicsProfile::HiDef
    } else {
        GraphicsProfile::Reach
    }
}

/// A09-0232 — `PlayerInput.MouseInput`'s polled `Mouse.GetState()`
/// (`PlayerInput.cs:1418-1427`): winit 0.30 has no cursor-position getter and
/// sends no `CursorMoved` when focus returns without pointer motion, so the
/// OS cursor is read on Windows (`GetCursorPos` minus the client origin from
/// `Window::inner_position`). `None` when the platform/query is unavailable.
#[cfg(windows)]
fn cursor_client_position(window: &Window) -> Option<(i64, i64)> {
    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetCursorPos(lp_point: *mut Point) -> i32;
    }
    let mut pt = Point { x: 0, y: 0 };
    // SAFETY: `pt` is a live, mutable `POINT` (two `i32`s, `#[repr(C)]`) and
    // `GetCursorPos` stores the cursor position into it; no pointer is kept.
    if unsafe { GetCursorPos(&mut pt) } == 0 {
        return None;
    }
    let origin = window.inner_position().ok()?;
    Some((pt.x as i64 - origin.x as i64, pt.y as i64 - origin.y as i64))
}

#[cfg(not(windows))]
fn cursor_client_position(_window: &Window) -> Option<(i64, i64)> {
    None
}

/// The `PlayerInput.RawMouseScale` conversion (`Main.cs:66323`): OS cursor
/// pixels in the client area scaled to the internal backbuffer, identity
/// while the client size is unknown.
fn cursor_to_backbuffer(cursor: (i64, i64), client: (u32, u32), backbuffer: (u32, u32)) -> Vec2 {
    let mut p = Vec2::new(cursor.0 as f32, cursor.1 as f32);
    if client.0 > 0 && client.1 > 0 {
        p.x *= backbuffer.0 as f32 / client.0 as f32;
        p.y *= backbuffer.1 as f32 / client.1 as f32;
    }
    p
}

/// `Main.SetDisplayMode`'s width derivation (`Main.cs:68160-68171`, the
/// `Math.Min(width, maxScreenW)` arm `:68200-68201`, then the even mask and
/// the `minScreenW` floor `:68219-68222`). The C# forces an even backbuffer
/// so the 2x UI grid and the tile pass never land on a half pixel.
fn backbuffer_width(width: i32, max_screen: (i32, i32)) -> u32 {
    (width.clamp(MIN_SCREEN_W, max_screen.0) as u32) & !1
}

/// `Main.SetDisplayMode`'s height derivation (`Main.cs:68160-68171`,
/// `:68200-68201`, `:68219-68222`): the same clamp + even mask as
/// [`backbuffer_width`] - the C# masks both axes (`height &= 0x7FFFFFFE`)
/// before the min floor.
fn backbuffer_height(height: i32, max_screen: (i32, i32)) -> u32 {
    (height.clamp(MIN_SCREEN_H, max_screen.1) as u32) & !1
}

/// `Main.SetDisplayMode`'s configured-size clamp (`Main.cs:68160-68171`): a
/// size over the profile's `maxScreenW/H` is scaled down proportionally -
/// width first, then height (the second arm re-reads the scaled width) -
/// before the even mask and the 800x600 floor (`:68219-68222`). The C#
/// `(int)` casts truncate.
fn clamped_display_size(
    width: i32,
    height: i32,
    max_screen: (i32, i32),
) -> (u32, u32) {
    let mut width = width;
    let mut height = height;
    if width > max_screen.0 {
        let ratio = height as f32 / width as f32;
        width = max_screen.0;
        height = (ratio * width as f32) as i32;
    }
    if height > max_screen.1 {
        let ratio = width as f32 / height as f32;
        height = max_screen.1;
        width = (ratio * height as f32) as i32;
    }
    (
        backbuffer_width(width, max_screen),
        backbuffer_height(height, max_screen),
    )
}

/// The swapchain extent for the live window: fullscreen renders the chosen
/// internal resolution and lets presentation stretch it
/// (`Main.SetDisplayMode`'s `PreferredBackBufferWidth/Height = width/height`,
/// `Main.cs:68117-68281`); windowed uses the client rect, but the C# still
/// forces it even and clamps to 800x600..`maxScreenW/H` (`Main.cs:68160-68171`
/// / `:68200-68201`, the form's `MinimumSize` is `:66344-66345`).
///
/// Fullscreen enters the borderless/maximized/fullscreen arm of
/// `SetDisplayMode` (`Main.cs:68139-68171`: proportional `maxScreenW/H`
/// pre-clamp) and reaches the shared tail (`:68219-68222`: even mask, then
/// the `minScreenW/H` 800x600 floor) — [`clamped_display_size`] is that path.
///
/// `proportional` selects the C# over-cap pre-clamp: the
/// borderless/maximized/fullscreen arm scales the size down proportionally
/// (`Main.cs:68160-68171`), while the plain resizable window's else-branch
/// hard-clamps each axis independently with `Math.Min`
/// (`Main.cs:68200-68201`).
fn surface_size_for(
    fullscreen: bool,
    internal: (u32, u32),
    client: PhysicalSize<u32>,
    proportional: bool,
    max_screen: (i32, i32),
) -> PhysicalSize<u32> {
    if fullscreen {
        // `Main.cs:68160-68171` + `:68219-68222`: the chosen internal pair
        // takes the same proportional `maxScreenW/H` cap, even mask
        // (`width &= 0x7FFFFFFE`) and 800x600 floor as every other arm of
        // `SetDisplayMode` (c0197).
        let (width, height) = clamped_display_size(
            internal.0.min(i32::MAX as u32) as i32,
            internal.1.min(i32::MAX as u32) as i32,
            max_screen,
        );
        PhysicalSize::new(width, height)
    } else if proportional {
        let (width, height) = clamped_display_size(
            client.width.min(i32::MAX as u32) as i32,
            client.height.min(i32::MAX as u32) as i32,
            max_screen,
        );
        PhysicalSize::new(width, height)
    } else {
        // `width = Math.Min(width, maxScreenW); height = Math.Min(height,
        // maxScreenH);` (`Main.cs:68200-68201`) - no aspect-preserving rescale
        // on a plain window; the even mask + 800x600 floor still apply.
        PhysicalSize::new(
            backbuffer_width(client.width.min(i32::MAX as u32) as i32, max_screen),
            backbuffer_height(client.height.min(i32::MAX as u32) as i32, max_screen),
        )
    }
}

/// The boot window's client size for the decorated `Windowed`/`Maximized`
/// arms: `SetDisplayMode`'s `maxScreenW/H` cap, even mask and 800x600 floor
/// (`:68160-68171` proportional on the maximized arm, `:68200-68201` per-axis
/// `Math.Min` on the plain window, `:68219-68222`). The later
/// `Main.ClientInitialize` `CurrentDisplayMode` clamp (`Main.cs:10923-10929`)
/// rewrites only the logical `screenWidth/Height`, not the window/backbuffer
/// this sizes (c2151).
fn boot_window_size(
    width: u32,
    height: u32,
    max_screen: (i32, i32),
    proportional: bool,
) -> (u32, u32) {
    let w = width.min(i32::MAX as u32) as i32;
    let h = height.min(i32::MAX as u32) as i32;
    if proportional {
        clamped_display_size(w, h, max_screen)
    } else {
        (
            backbuffer_width(w, max_screen),
            backbuffer_height(h, max_screen),
        )
    }
}

/// `TR_SHOT`/`TR_BENCH` (and the `TR_WINDOWED=1` dev escape hatch) keep the
/// legacy 1600×900 windowed start so the deterministic capture baselines and
/// benchmark numbers stay resolution-stable.
fn deterministic_windowed() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| {
        crate::env::shot_set()
            || crate::env::bench_frames().is_some()
            || std::env::var_os("TR_WINDOWED").is_some()
    })
}

/// `TR_FORCE_FULLSCREEN=1` (the QA harness): the exclusive-fullscreen arm even
/// under `TR_SHOT`, so the internal-resolution stretch stays capturable.
fn force_fullscreen() -> bool {
    std::env::var("TR_FORCE_FULLSCREEN").as_deref() == Ok("1")
}

/// C0197 — the inputs that determine [`App::sync_surface_size`]'s target
/// backbuffer: the frame path (`RedrawRequested`) re-runs it every frame as a
/// missed-resize guard, so the expensive `primary_monitor()` enumeration,
/// graphics-profile pick and clamp are cached against these cheap-to-read
/// values and only redone when one of them changes.
#[derive(Clone, Copy, PartialEq, Eq)]
struct SurfaceCacheKey {
    window: usize,
    width: u32,
    height: u32,
    fullscreen: bool,
    exclusive: bool,
    maximized: bool,
    borderless: bool,
    support_4k: bool,
    display_width: i32,
    display_height: i32,
    hidef: bool,
}

thread_local! {
    static SURFACE_SIZE_CACHE: std::cell::Cell<Option<(SurfaceCacheKey, (u32, u32))>> =
        const { std::cell::Cell::new(None) };
}

fn surface_cache_get(key: SurfaceCacheKey) -> Option<(u32, u32)> {
    SURFACE_SIZE_CACHE.with(|c| c.get().and_then(|(k, t)| (k == key).then_some(t)))
}

fn surface_cache_put(key: SurfaceCacheKey, target: (u32, u32)) {
    SURFACE_SIZE_CACHE.with(|c| c.set(Some((key, target))));
}

fn surface_cache_clear() {
    SURFACE_SIZE_CACHE.with(|c| c.set(None));
}

/// The boot window state `resumed` derives from the persisted display block
/// (`Main.LoadSettings`, `Main.cs:4520-4585`) before any window exists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BootWindowMode {
    /// `TR_SHOT`/`TR_BENCH`/`TR_WINDOWED=1`: 1600×900, decorated, no override.
    DeterministicWindowed,
    /// `Main.startFullscreen` (`Main.cs:4548`, applied by `FullscreenStartup`,
    /// `:68288-68296`): the fullscreen arm of `SetDisplayMode` (`:68117-68281`).
    Fullscreen,
    /// `screenBorderless && screenMaximized` — vanilla's first-run default
    /// (`Main.cs:1756-1758`), which `SetDisplayModeAsBorderless`
    /// (`:53717-53727`) sizes to the monitor: borderless on the whole screen.
    /// Carries the monitor bounds: the C# borderless form is a decoration-free
    /// *windowed* form at `Screen.Bounds` (`ApplyBorderlessResolution`,
    /// `:53729-53740`), not a winit fullscreen state.
    BorderlessFullscreen { width: u32, height: u32 },
    /// `screenBorderless` without maximize: the borderless form takes the
    /// monitor bounds (`SetDisplayModeAsBorderless`, `Main.cs:53717-53727`),
    /// not the saved `DisplayWidth/DisplayHeight` (those stay the restore pair).
    BorderlessWindow { width: u32, height: u32 },
    /// `WindowMaximized` on a decorated form (`Main.cs:4549`, `:4561-4565`).
    MaximizedWindow { width: u32, height: u32 },
    /// The plain decorated window at the saved size (`Main.cs:4572-4583`).
    Windowed { width: u32, height: u32 },
}

/// Resolve the boot window mode from the persisted display block.
///
/// Order follows `LoadSettings` (`Main.cs:4520-4585`): the deterministic
/// harness override first, then `startFullscreen`, then the borderless form
/// style (`screenBorderless` wins over `screenMaximized`, `:4557-4565`), then
/// the saved `DisplayWidth/DisplayHeight`. `window_maximized` is not part of
/// `DisplayState` (it is not a pending pair, see
/// `ui::ingame_options::DisplayState::write_to`), so it is passed separately.
fn boot_window_mode(
    display: &crate::ui::ingame_options::DisplayState,
    maximized: bool,
    deterministic: bool,
    monitor: PhysicalSize<u32>,
    support_4k: bool,
) -> BootWindowMode {
    // QA harness: `TR_FORCE_FULLSCREEN=1` takes the fullscreen arm even under
    // `TR_SHOT`, so the internal-resolution stretch can be captured
    // deterministically (the display block supplies the chosen backbuffer).
    if std::env::var("TR_FORCE_FULLSCREEN").as_deref() == Ok("1") {
        return BootWindowMode::Fullscreen;
    }
    if deterministic {
        return BootWindowMode::DeterministicWindowed;
    }
    if display.fullscreen {
        return BootWindowMode::Fullscreen;
    }
    let width = display.width.max(1);
    let height = display.height.max(1);
    // `LoadContent_TryEnteringHiDef` (`Main.cs:11112-11130`) runs before
    // `ClientInitialize` -> `LoadSettings` -> `SetDisplayMode` (`:6785-6786`),
    // so the boot cap is the selected profile's `maxScreenW/H` (Reach
    // 1920x1200, HiDef 4096). The adapter HiDef probe needs the GPU, which is
    // created after the window in `resumed`; desktop wgpu adapters clear the
    // 4096 texture limit and `sync_surface_size` re-checks the live adapter.
    let max_screen =
        selected_graphics_profile(support_4k, true, (monitor.width, monitor.height)).max_screen();
    if display.borderless {
        if maximized {
            // `screenBorderless` + `screenMaximized`: the borderless form is
            // styled first and fills the monitor (`:4557-4559`,
            // `SetDisplayModeAsBorderless` `:53717-53727`,
            // `ApplyBorderlessResolution` `:53729-53740`).
            BootWindowMode::BorderlessFullscreen {
                width: monitor.width.max(1),
                height: monitor.height.max(1),
            }
        } else {
            // `Main.cs:53717-53727` (`SetDisplayModeAsBorderless`): a
            // borderless window takes the monitor bounds, not the saved
            // `DisplayWidth/Height` — the saved pair is the *restore* size for
            // leaving borderless/fullscreen.
            BootWindowMode::BorderlessWindow {
                width: monitor.width.max(1),
                height: monitor.height.max(1),
            }
        }
    } else if maximized {
        // The borderless/maximized/fullscreen arm of `SetDisplayMode`
        // (`Main.cs:68139-68186`): proportional over-cap clamp, even mask,
        // 800x600 floor.
        let (width, height) = boot_window_size(width, height, max_screen, true);
        BootWindowMode::MaximizedWindow { width, height }
    } else {
        // Plain resizable window (`Main.cs:68190-68222`): per-axis `Math.Min`
        // to `maxScreenW/H`, even mask, 800x600 floor.
        let (width, height) = boot_window_size(width, height, max_screen, false);
        BootWindowMode::Windowed { width, height }
    }
}

/// `Main.LoadSettings`'s boot `screenBorderlessPendingResizes` (A09-0045 /
/// `Main.cs:4552-4553`, `:4577-4582`): `screenBorderless ? 6 : 0`, then a
/// non-fullscreen borderless boot arms `1` so the first `SetDisplayMode`
/// takes the monitor bounds; a borderless+fullscreen boot keeps the `6` so
/// leaving fullscreen still runs `ApplyBorderlessResolution` on the monitor
/// bounds.
fn boot_borderless_pending_resizes(
    display: &crate::ui::ingame_options::DisplayState,
) -> i32 {
    if display.borderless {
        if display.fullscreen { 6 } else { 1 }
    } else {
        0
    }
}

/// `KeyConfiguration.Processkey`'s `UsedMovementKey` gate
/// (`KeyConfiguration.cs:41-44`): `Up || Down || Left || Right ||
/// HotbarPlus || HotbarMinus || ((Main.gameMenu || Main.ingameOptionsWindow)
/// && (MenuUp || MenuDown || MenuLeft || MenuRight))`. The arrows plus the live
/// `Up`/`Down`/`Left`/`Right` binds mark a movement key; the hotbar and Menu*
/// triggers are not in the 14-row [`Action`] table, so they are read from the
/// controls-profile registry (`input_profiles`) like
/// `world_load_movement_key` in `app/flow.rs`. Called only on the front
/// screens (the loading screen is `gameMenu == true`, `Main.cs:1969`), so the
/// Menu* branch applies. c2034. The key-up seam no longer reads it (the latch
/// is sticky, c2152/c2154), so the predicate is test-only.
#[cfg(test)]
fn front_movement_key(app: &App, code: KeyCode) -> bool {
    use crate::input_map::Action;
    let registry_bound = |trigger: &str| {
        app.ingame_options
            .controls
            .registry
            .current()
            .keys(crate::input_profiles::InputMode::Keyboard, trigger)
            .iter()
            .any(|k| crate::input_map::parse_key(k) == Some(code))
    };
    matches!(
        code,
        KeyCode::ArrowUp | KeyCode::ArrowDown | KeyCode::ArrowLeft | KeyCode::ArrowRight
    ) || app.is_bound(Action::Up, code)
        || app.is_bound(Action::Down, code)
        || app.is_bound(Action::Left, code)
        || app.is_bound(Action::Right, code)
        || registry_bound("HotbarPlus")
        || registry_bound("HotbarMinus")
        || registry_bound("MenuUp")
        || registry_bound("MenuDown")
        || registry_bound("MenuLeft")
        || registry_bound("MenuRight")
}

/// The number of freshly inserted rows at the head of the chat log.
///
/// `ChatMonitor::push_text` inserts every produced line at index 0
/// (`chat.rs`; `RemadeChatMonitor.AddNewMessage`, `RemadeChatMonitor.cs:40-52`)
/// and trims the tail to the 500-line cap (`RemadeChatMonitor.cs:13`), so once
/// the log is full `messages.len()` no longer grows: the new rows are the
/// head prefix ahead of the pre-send `before` snapshot. The C# host relay
/// broadcasts what the command execution produced
/// (`Main.cs:18635-18646`, `ChatHelper.cs:72-79`), independent of the
/// monitor cache (a13-227). Superseded in the live host path by
/// [`crate::chat::ChatMonitor::take_relay_out`] (c2035); kept for that test.
#[cfg(test)]
fn chat_lines_inserted(
    before: &[crate::chat::ChatLine],
    now: &[crate::chat::ChatLine],
) -> usize {
    if now.len() > before.len() {
        // Under the cap every `push_text` grows the log by one, so the new
        // head rows are `now[..delta]` and the old log sits intact at
        // `now[delta..]`. A submit that crossed the cap already has the new
        // rows shuffled with the trimmed tail, so fall through to the
        // alignment walk unless the whole old log survived verbatim.
        let delta = now.len() - before.len();
        if &now[delta..] == before {
            return delta;
        }
    } else if now == before {
        // No output (e.g. `RPS`/`Emoji` act on the emote system only) — or
        // an all-identical log; relay nothing.
        return 0;
    }
    // At the cap the log keeps its length: `now[p..]` is the surviving old
    // prefix `before[..now.len() - p]`, so the smallest matching `p` is the
    // number of rows inserted at the head.
    let min_p = now.len().saturating_sub(before.len()).max(1);
    (min_p..=now.len().min(before.len()))
        .find(|&p| now[p..] == before[..now.len() - p])
        .unwrap_or(0)
}

/// The un-pinned logical front-end pointer: `PlayerInput.SetZoom_UI` calls
/// `SetZoom_Scaled(1f / Main.UIScale)` (`PlayerInput.cs:2537-2540`) and
/// `SetZoom_Scaled` multiplies `_originalMouse` by that reciprocal
/// (`Main.mouseX = (int)((float)_originalMouseX * scale)`, `:2583-2584`).
/// The port must multiply by `1.0 / ui_scale` instead of dividing by
/// `ui_scale`: in f32 `600 / 1.2f = 499.99997 -> 499` while
/// `600 * (1f / 1.2f) = 500.0 -> 500`.
fn scaled_front_pointer(src: Vec2, ui_scale: f32) -> Vec2 {
    let inv = 1.0 / ui_scale;
    Vec2::new((src.x * inv).trunc(), (src.y * inv).trunc())
}

/// The front path's release click dispatch (`UserInterface.cs:247-255`): a
/// release inside `lastDown` raises `ClickEvent(lastDown)` even when the press
/// was a `DoubleClick` (`:236-245` leaves `LastDown` set and the `:247` arm
/// tests only `lastDown.ContainsPoint(MousePosition)` — never the element
/// currently under the pointer or the pressed id; c2157). The `Click` event
/// from [`crate::ui::pointer::PointerState::release_at_live`] already carries
/// that old-element point test (`live_rect` of the pressed id, falling back to
/// the press-time capture).
pub(crate) fn front_release_should_click(event: Option<PointerEvent>) -> bool {
    event == Some(PointerEvent::Click)
}

/// The front screens whose C# controls subscribe `OnLeftMouseDown`, i.e. the
/// activation is the **press** edge (`MouseDownEvent`, `UserInterface.cs:236-
/// 239`), never the release `ClickEvent` (`:247-254`): `UICharacterCreation`
/// (all 29 handlers, e.g. `:1214` `Click_GoBack`, `:1227`
/// `Click_NamingAndCreating`), `UIWorldCreation` (all 9),
/// `UIWorldCreationAdvanced` (the option grid / randomize / seed plate /
/// Apply) and `UIWorldCreationAdvancedSecretSeedsList` (`Click_GoBack` `:378`
/// + the row toggles). c1153.
fn front_activates_on_press(front: Option<&crate::app::flow::FrontScreen>) -> bool {
    use crate::app::flow::FrontScreen;
    matches!(
        front,
        Some(
            FrontScreen::CharCreation(_)
                | FrontScreen::WorldCreation(_)
                | FrontScreen::WorldCreationAdvanced(_)
                | FrontScreen::SecretSeedsList(_)
        )
    )
}

/// The front screens whose cards subscribe `OnLeftDoubleClick` — the only
/// elements for which a `DoubleClick` press is an action
/// (`UICharacterListItem.cs:68-69`, `UIWorldListItem.cs:68-69`/`:97-99`, the
/// workshop list items). On every other screen the `DoubleClick` press raises
/// no subscribed handler and must not re-run the click table (c1151).
fn front_has_double_click_cards(front: Option<&crate::app::flow::FrontScreen>) -> bool {
    use crate::app::flow::FrontScreen;
    matches!(
        front,
        Some(
            FrontScreen::CharSelect
                | FrontScreen::WorldSelect
                | FrontScreen::WorkshopPublishPacks(_)
                | FrontScreen::WorkshopPublishWorlds(_)
                | FrontScreen::WorkshopImportWorlds(_)
        )
    )
}

/// `Main.GetInputText`'s Ctrl/Shift shortcut gate (`Main.cs:20309-20342`):
/// `Ctrl && !Alt` accepts Z/X/C/V and — in the same else-if chain — `Insert`
/// as the copy alias of `C` (`:20320`); otherwise `Shift` accepts
/// `Delete`/`Insert` (`:20333-20342`). The callers use it to decide whether
/// an event with an empty typed queue still reaches `get_input_text` —
/// Ctrl+Insert carries no typed char and was dropped by the early return
/// before the keyboard pass saw it (c0195).
fn input_text_shortcut(
    control: bool,
    alt: bool,
    shift: bool,
    edge: bool,
    code: KeyCode,
) -> bool {
    let ctrl_arm = control && !alt;
    (ctrl_arm
        && edge
        && matches!(
            code,
            KeyCode::KeyZ | KeyCode::KeyX | KeyCode::KeyC | KeyCode::KeyV | KeyCode::Insert
        ))
        || (!ctrl_arm && shift && edge && matches!(code, KeyCode::Insert | KeyCode::Delete))
}

/// Appends an IME `Commit` string to a `UISearchBar` buffer (`Main.GetInputText`'s
/// typed-char queue through `UISearchBar.SetContents`'s 50-UTF-16-unit cap,
/// `UISearchBar.cs:63,155`; A09-0048). Control characters are dropped like the
/// `GetInputText` key queue (`Main.cs:20359`).
fn search_ime_commit(current: &str, text: &str) -> String {
    let sanitized: String = text.chars().filter(|ch| !ch.is_control()).collect();
    crate::ui::keyboard::trim_user_string(&format!("{current}{sanitized}"), 50)
}

/// One `Main.GetInputText` pass over a `UISearchBar`'s `actualContents`
/// (`UISearchBar.cs:155`, `Main.cs:20309-20392`): the Ctrl arm (Z/X/C/V/
/// Insert), else the Shift arm (Delete/Insert) and the typed queue, the
/// Backspace trim (`DeleteWhole` via `ParseMessage`, else
/// `TrimLastCharacter`) and `UITextBox.SetText`'s 50 **UTF-16**-unit cap
/// (`UISearchBar.cs:63`, `Utils.TrimUserString`). Returns the edited text
/// when the event is a text edit (a shortcut chord, Backspace or typed
/// characters), `None` otherwise so the caller keeps its Enter/Escape and
/// menu routes. `repeat` events trim like the press edge (the held-Backspace
/// repeat machine, `Main.cs:20369-20392`). c2047-c2051.
fn search_bar_input(
    physical_keys: &std::collections::HashSet<KeyCode>,
    current: &str,
    code: KeyCode,
    text: Option<&str>,
    repeat: bool,
) -> Option<String> {
    let held = |a: KeyCode, b: KeyCode| {
        physical_keys.contains(&a) || physical_keys.contains(&b)
    };
    let control = held(KeyCode::ControlLeft, KeyCode::ControlRight);
    let shift = held(KeyCode::ShiftLeft, KeyCode::ShiftRight);
    let alt = held(KeyCode::AltLeft, KeyCode::AltRight);
    let edge = !repeat;
    let mut typed = Vec::new();
    // The typed queue lives in the non-`Ctrl && !Alt` arm (`Main.cs:20347-20363`).
    if !control || alt {
        if let Some(text) = text {
            for ch in text.chars() {
                if !ch.is_control() {
                    typed.push(ch as u32);
                }
            }
        }
    }
    let backspace = code == KeyCode::Backspace;
    let shortcut = input_text_shortcut(control, alt, shift, edge, code);
    if typed.is_empty() && !shortcut && !backspace {
        return None;
    }
    let keys = crate::ui::keyboard::InputKeys {
        control,
        alt,
        shift,
        backspace,
        backspace_old: false,
        z_pressed: control && !alt && edge && code == KeyCode::KeyZ,
        x_pressed: control && !alt && edge && code == KeyCode::KeyX,
        c_pressed: control && !alt && edge && code == KeyCode::KeyC,
        v_pressed: control && !alt && edge && code == KeyCode::KeyV,
        insert_pressed: edge && code == KeyCode::Insert,
        delete_pressed: edge && code == KeyCode::Delete,
        typed,
        ime_composition: false,
    };
    // Only a paste shortcut reads the OS clipboard.
    let paste = (control && !alt && edge && code == KeyCode::KeyV)
        || (shift && edge && code == KeyCode::Insert);
    let clipboard = if paste {
        crate::ui::clipboard::get_text().unwrap_or_default()
    } else {
        String::new()
    };
    let mut field = crate::ui::keyboard::TextField::new(current, 50);
    let mut repeat_machine = crate::ui::keyboard::BackspaceRepeat::default();
    let (result, copy) = crate::ui::keyboard::get_input_text(
        &mut field,
        &keys,
        &mut repeat_machine,
        &clipboard,
        false,
    );
    if let Some(copy) = copy {
        crate::ui::clipboard::set_text(&copy);
    }
    Some(result.text)
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }

        // `Main.LoadSettings`' display block (`Main.cs:4520`; the display
        // reads at `:4548-4553` and `:4572-4585`): the saved `Fullscreen` /
        // `WindowMaximized` / `WindowBorderless` / `DisplayWidth` /
        // `DisplayHeight` decide the boot window. Vanilla's first-run default
        // is `borderless && maximized`, which its `SetBorderlessFormStyle` +
        // `SetDisplayModeAsBorderless` arms turn into a borderless window
        // covering the whole monitor (`Main.cs:53742-53746`,
        // `:53717-53727`, `:53729-53740`). The fullscreen arm follows the
        // landed runtime toggle (`ui::ingame_options::apply_display`), so a
        // settings change and a relaunch land in the same window state.
        let display = crate::ui::ingame_options::DisplayState::from_settings(&self.settings);
        // `SetDisplayModeAsBorderless` reads `Screen.FromPoint(form.Location)
        // .Bounds` — the primary monitor's full bounds (the boot form sits at
        // 0,0). winit's `MonitorHandle::size()` is the physical monitor size.
        let monitor_size = event_loop
            .primary_monitor()
            .map(|m| m.size())
            .unwrap_or(PhysicalSize::new(
                display.width.max(1),
                display.height.max(1),
            ));
        let mode = boot_window_mode(
            &display,
            self.settings.window_maximized,
            deterministic_windowed(),
            monitor_size,
            self.settings.support_4k(),
        );
        // `Main.LoadSettings` seeds the pending display block
        // (`Main.cs:4548-4553`, `:4572-4576`): the chosen internal resolution
        // must be live before the first `sync_surface_size`, or a fullscreen
        // boot would render at `DisplayState::default` instead of the saved
        // `DisplayWidth/Height`.
        self.ingame_options.display = display;
        // `Main.LoadSettings`'s borderless arms (`Main.cs:4552-4553`,
        // `:4577-4582`): see `boot_borderless_pending_resizes` (A09-0045).
        self.ingame_options.borderless_pending_resizes =
            boot_borderless_pending_resizes(&display);
        // `Main.SetTitle` (`Main.cs:6382-6399`, deferred to the menu by
        // `Main.changeTheTitle` at `:16896-16900`) replaces the sprite-batch
        // splash title with `Lang.GetRandomGameTitle()`; the port has no
        // authored splash window, so the one title it ever shows is the
        // randomized one (the fixed fallback survives only for a launch with
        // no localization resources).
        let mut attrs = Window::default_attributes().with_title(window_title());
        attrs = match mode {
            BootWindowMode::DeterministicWindowed => attrs
                .with_inner_size(window_size_pin().unwrap_or(PhysicalSize::new(1600, 900))),
            BootWindowMode::Fullscreen => {
                // Exclusive fullscreen maps to winit's borderless-fullscreen
                // arm (no exclusive video mode is selected); the saved
                // windowed size stays the restore size in `DisplayState`.
                attrs.with_fullscreen(Some(Fullscreen::Borderless(event_loop.primary_monitor())))
            }
            // `SetDisplayModeAsBorderless`/`ApplyBorderlessResolution`
            // (`Main.cs:53717-53740`): the C# borderless form is a
            // decoration-free *windowed* form at the monitor bounds
            // (`FormBorderStyle.None`, `form.Width/Height = bounds`,
            // `IsFullScreen == false`), not winit's `Fullscreen::Borderless`
            // state. It still delivers `Resized` when the monitor layout
            // changes, and `sync_surface_size` gives it the proportional
            // backbuffer cap (`Main.cs:68139`).
            BootWindowMode::BorderlessFullscreen { width, height }
            | BootWindowMode::BorderlessWindow { width, height } => attrs
                .with_decorations(false)
                // `Main.SetBorderlessFormStyle` (`Main.cs:53742-53746`):
                // `form.Location = new Point(0, 0)` for the borderless window.
                .with_position(PhysicalPosition::new(0i32, 0i32))
                .with_inner_size(PhysicalSize::new(width, height)),
            BootWindowMode::MaximizedWindow { width, height } => attrs
                .with_inner_size(PhysicalSize::new(width, height))
                .with_maximized(true),
            BootWindowMode::Windowed { width, height } => {
                attrs.with_inner_size(PhysicalSize::new(width, height))
            }
        };
        // `SetDisplayMode`'s plain-windowed arm sets
        // `form.MinimumSize = new Size(Main.minScreenW, Main.minScreenH)`
        // (`Main.cs:68193`) — the plain-windowed else-branch only. The
        // borderless/maximized/fullscreen arm clears it to `new Size(0, 0)`
        // first (`Main.cs:68154`), so those boots carry no floor.
        if matches!(
            mode,
            BootWindowMode::DeterministicWindowed | BootWindowMode::Windowed { .. }
        ) {
            attrs = attrs.with_min_inner_size(PhysicalSize::new(
                MIN_SCREEN_W as u32,
                MIN_SCREEN_H as u32,
            ));
        }
        // Window/taskbar icon, extracted from the repo-root `app.ico` by `build.rs`.
        if let Ok(img) =
            image::load_from_memory(include_bytes!(concat!(env!("OUT_DIR"), "/icon.png")))
        {
            let rgba = img.to_rgba8();
            if let Ok(icon) =
                winit::window::Icon::from_rgba(rgba.clone().into_raw(), rgba.width(), rgba.height())
            {
                attrs = attrs.with_window_icon(Some(icon));
            }
        }
        surface_cache_clear();
        let window = Arc::new(event_loop.create_window(attrs).expect("create window"));

        let gpu = pollster::block_on(Gpu::new(window.clone())).expect("gpu init");
        let atlas = self.atlas.as_ref().expect("atlas");
        // The BC2 font pages upload only when the adapter has the BC feature;
        // without it the built-in bitmap font takes over (GL debug path).
        let font_atlas = if gpu
            .features
            .contains(wgpu::Features::TEXTURE_COMPRESSION_BC)
        {
            self.font_atlas.as_ref()
        } else {
            if self.font_atlas.is_some() {
                log::warn!(
                    "adapter lacks TEXTURE_COMPRESSION_BC; text falls back to the bitmap font"
                );
            }
            None
        };
        let mut renderer = SpriteRenderer::new(&gpu, atlas, 8, font_atlas);
        // The dye pass table is static vanilla data (`DyeInitializer`'s
        // binding constants, deduped in `dye::dye_params`) — one upload at
        // startup, like the C# `Load()` bakes the shader parameters once.
        renderer.set_dye_params(
            &gpu,
            &crate::dye::dye_params()
                .iter()
                .map(|p| tr_render::sprite::DyeParam {
                    mode: p.mode,
                    sat: p.sat,
                    _pad: p._pad,
                    color: p.color,
                    secondary: p.secondary,
                })
                .collect::<Vec<_>>(),
        );

        let fmt = gpu.config.format;
        let info = gpu.adapter.get_info();
        log::info!("renderer: {} [{:?}] | {:?}", info.name, info.backend, fmt);

        self.camera = Vec2::new(
            self.world.width as f32 * TILE_PX * 0.5,
            self.world.spawn_y as f32 * TILE_PX,
        );
        if let Some((x, y)) = crate::env::camera_pin() {
            self.camera = Vec2::new(x * TILE_PX, y * TILE_PX);
        }
        self.zoom = self.settings.zoom.clamp(1.0, 2.0);
        if let Some(z) = crate::env::zoom_pin() {
            // Main.cs:17083-17087 (draw clamp :63694-63704) — vanilla GameZoomTarget clamps to 1.0..2.0;
            // TR_ZOOM must not widen it (S1-B-5).
            self.zoom = z.clamp(1.0, 2.0);
            self.zoom_pinned = true;
        }
        if self.follow_player {
            if let Some(p) = &self.player {
                let (cx, cy) = p.center();
                self.camera = Vec2::new(cx, cy);
            }
        }
        self.last_frame = Instant::now();

        self.gpu = Some(gpu);
        self.renderer = Some(renderer);
        // M1.4-BG-18 phase 2 harness: `TR_POST=1` routes frames through the post
        // pipeline (passthrough until phase 3 ports filter passes). The noise
        // image rides along so filter bindings hold the real content texture.
        if crate::env::post_capture() {
            let gpu = self.gpu.as_ref().expect("gpu");
            let mut post = tr_render::PostPipeline::new(gpu);
            post.resize(gpu, gpu.config.width, gpu.config.height);
            self.noise_tex = crate::app::frame::load_noise_texture(gpu);
            self.noir_noise_tex = crate::app::frame::load_noise_texture_at(
                gpu,
                "Images/NoirNoise.xnb",
            );
            // A07-0269 / `ScreenEffectInitializer.cs:28`: `Sepia` binds
            // `Images/DSTNoise`, not `Images/Misc/noise`.
            self.dst_noise_tex = crate::app::frame::load_noise_texture_at(
                gpu,
                "Images/DSTNoise.xnb",
            );
            self.water_mask = Some(tr_render::WaterMask::new(&gpu.device));
            self.post = Some(post);
        }
        // Deterministic F3 capture hook (dev builds only): open the panel at
        // boot so `TR_SHOT` can prove the panel-under-cursor order without a
        // synthetic key event. No production effect (`debug` feature off).
        #[cfg(feature = "debug")]
        if std::env::var_os("TR_DEBUG_PANEL").is_some() {
            self.debug_panel.open = true;
        }
        self.window = Some(window);
        // c2279 — `Main.LoadSettings`/`SetDisplayMode` leave
        // `graphics.PreferredBackBufferWidth/Height` at the live backbuffer or
        // the borderless monitor bounds (`Main.cs:4572-4575`, `:53722-53724`),
        // not the 1600x900 headless placeholder. Now that the window exists,
        // refresh the display snapshot and write it back into `settings`
        // (consuming the borderless-boot `screenBorderlessPendingResizes = 1`
        // armed above, like `:4581` -> `:53719-53721`). The deterministic
        // capture/bench harness keeps its pinned 1600x900 windowed start.
        if !matches!(mode, BootWindowMode::DeterministicWindowed) {
            crate::ui::ingame_options::sync_display(self);
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => {
                // `Main.QuitGame` (`Main.cs:49184-49193`): `SaveSettings()`
                // and `Exit()` — settings only, no player and no world write
                // (the world survives an X-close through Save-and-Exit or the
                // 10-minute autosave). The live window state (size, maximize,
                // borderless/fullscreen) is read back into `config.json`. The
                // open menu's Settings clone carries the live language/binds,
                // so fold it first or the pick reverts (B11).
                // A09-0023: in Host & Play the exiting host client drops the
                // local server's connection, and C#'s `-autoshutdown` server
                // saves the world on its exit (`Netplay.SaveOnServerExit`,
                // `Netplay.cs:101`, `Main.cs:6046-6050`, `:53362`). The port
                // folds that server into `NetRole::Host`, so the host role
                // writes the world here (world only: `save_world` skips the
                // toon trio for Host; `QuitGame` still saves no player).
                self.fold_menu_settings();
                crate::ui::ingame_options::sync_display(self);
                let _ = self.settings.save();
                if matches!(self.net, crate::app::NetRole::Host(_)) {
                    self.save_world();
                }
                event_loop.exit();
            }
            WindowEvent::Resized(_size) => {
                // The surface size is not always the client rect: while the
                // window is fullscreen the vanilla backbuffer is the chosen
                // internal resolution (`Main.SetResolution`,
                // `Main.cs:68112-68114`), which `sync_surface_size` applies
                // below. Re-read the live window instead of the event payload.
                self.sync_surface_size();
            }
            // `Main.SetResolution` keeps `Main.screenWidth/Height` in step with
            // the backbuffer (`Main.cs:68237-68240`); the port's equivalent is
            // `Gpu.config`. A DPI/monitor change can arrive as
            // `ScaleFactorChanged` without a matching `Resized`, so re-read the
            // live client rect here as well.
            WindowEvent::ScaleFactorChanged { .. } => {
                self.sync_surface_size();
            }
            // `FocusHelper.IsSelectedApplication = Main.instance.IsActive`
            // (`FocusHelper.cs:135-136`, the Windows form refinement aside):
            // the window's focus is the pause source's input. `frame()`'s
            // focus-pause arm (`app/frame.rs`) consumes it with
            // `SettingPlayWhenUnfocused` (`FocusHelper.cs:137-138`).
            //
            // The lost focus also drops every held input bit: the vanilla
            // re-samples the polled state from an unfocused source every
            // update (`keyState = ... default(KeyboardState)` when
            // `!FocusHelper.AllowInputProcessing`, `Main.cs:18662`;
            // `MouseInfo = new MouseState(..., Released)` while unfocused,
            // `PlayerInput.cs:1412-1416`) and hard-resets on the transition
            // (`ResetInputsOnActiveStateChange`, `PlayerInput.cs:507-529`).
            // The winit event routes never deliver the matching key-up or
            // button-up for a key held across the switch, so those bits would
            // stay latched — clear them here instead.
            WindowEvent::Focused(focused) => self.focus_changed(focused),
            // `Main.GetInputText`'s `imeCompositionActive` (`Main.cs:20369`,
            // `:20388`, assigned from `Platform.Get<IImeService>()
            // .CompositionString` at `:20393`): winit's IME feed. A non-empty
            // preedit is an active composition (suppresses the physical
            // Backspace edge/repeat); an empty preedit, a commit or a disable
            // clears it.
            WindowEvent::Ime(ime) => {
                self.ime_composition = match &ime {
                    Ime::Preedit(text, _) => !text.is_empty(),
                    Ime::Commit(_) | Ime::Enabled | Ime::Disabled => false,
                };
                // winit IME for the chat / sign editors (`Main.DrawPlayerChat`'s
                // `IImeService.CompositionString` + the committed text,
                // `Main.cs:42063-42067`, and the parked sign dialog's
                // `NPCChatPanel.cs:244-255`): `Preedit` is the live composition
                // string (shared `ChatMonitor::ime_composition`), `Commit`
                // inserts into `Main.chatText` or the sign keyboard session.
                self.chat_ime_event(ime);
            }
            WindowEvent::RedrawRequested => {
                // Re-anchor before the frame: the whole immediate-mode UI root
                // (`ui::state_root::root_rect([0, 0, screen])`) and every
                // per-screen `uistate::resolve` derive from
                // `App::screen_size()` = `Gpu.config`. A stale config lays the
                // front end out for the OLD height on the NEW surface, which
                // anchors it high in the window — the maximize/restore shift.
                // `Resized` covers the normal path; this guard closes the
                // `ScaleFactorChanged`/missed-event paths.
                self.sync_surface_size();
                // `UIVirtualKeyboard` runs `Main.GetInputText` every frame
                // (`UIVirtualKeyboard.cs:827-850`); the held-Backspace repeat machine counts
                // drawn frames here (K8-21). The pressed keys feed the same
                // pass on the event path.
                self.front_keyboard_tick();
                // A10-0068 — the short-screen inline sign editor's
                // `Main.InputTextSign` pass (`Main.cs:20062-20079`) polls its
                // held-Backspace machine the same way.
                self.sign_inline_tick();
                // The focused search bar / legacy-menu text field runs
                // `Main.GetInputText` every frame too (`UISearchBar.cs:145-
                // 167`, `Main.cs:49894`/`:50017`/`:52114`/`:52277`): its
                // held-Backspace machine counts drawn frames here
                // (c2099/c2100).
                self.text_field_tick();
                // A08-0121 — `Main.cs:68272` `UserInterface.Recalculate` ->
                // `UIList.Recalculate` -> `SetView` (`UIList.cs:132-138`,
                // `UIScrollbar.cs:72-78`) runs every frame before the draw:
                // re-clamp the wheel's live view so a resize cannot leave
                // `emotes.scroll` above the shrunk range.
                self.clamp_emote_scroll();
                self.frame();
                // `SetIMEPanelAnchor` (`Main.cs:42061-42062`): the chat draw
                // records the caret anchor; push it (and the IME-allowed
                // state) to the window after the frame.
                self.sync_chat_ime();
                // `IssueReportsIndicator.Draw` checks the HELD `Main.mouseLeft`
                // inside the hover every drawn frame (`:60-70`); the press-edge
                // handler only catches a press already over the button
                // (c1189/c1190).
                self.issue_indicator_held_click();
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    if event.state == ElementState::Pressed {
                        // K8/L3-3 — winit delivers auto-repeat as further
                        // `Pressed` events (`KeyEvent.repeat == true`), while
                        // the C# reads a key *state* once per 60 Hz update and
                        // arms every one-shot action behind a `release*` latch
                        // (`Player.cs:25075-25086`, `:28818-28828`,
                        // `:24949-24965`). A repeat is "still held": it must
                        // not fire an action, but the vanilla text fields
                        // (`Main.keyString`/`GetInputText`, `Main.cs:20067-20083`)
                        // and the chat scroll (`:18322-18330`, polled every
                        // update) DO consume repeats. `handle_repeat` keeps
                        // exactly those surfaces live.
                        if event.repeat {
                            self.handle_repeat(code, event.text.as_deref());
                            return;
                        }
                        // Raw physical key state (`Main.keyState`) already
                        // holds this press: the DoUpdate handlers and
                        // `Main.GetInputText` read it directly.
                        self.physical_keys.insert(code);
                        // `Main.DoUpdate` (`Main.cs:17427-17434`): the F-key
                        // diagnostics, F11 (`DoUpdate_F11_ToggleUI`) and
                        // Alt+Enter (`DoUpdate_AltEnter_ToggleFullscreen`) run
                        // BEFORE `DoUpdate_HandleInput` -> `PlayerInput.Update`
                        // -> `CheckRebindingProcessKeyboard` (`PlayerInput.cs:
                        // 1532`), so they still fire while a Manage Controls
                        // row listens (c2044) — and the key can still be
                        // captured as the bind below.
                        let alt_enter_consumed = self.alt_enter_key(code, true);
                        // L3-11 — the F-key diagnostic pass runs BEFORE the
                        // `gameMenu`/fancy returns in the C# (`Main.cs:17152-
                        // 17156` before `:17166`); F11 also ignores the chat
                        // (`:18682-18704`), while F7/F8/F9/F10 are gated on
                        // chat/sign/chest inside `diag_key`. The old call sat
                        // after the menu/front/chat returns, so all F-keys
                        // were dead on those surfaces.
                        self.diag_key(code, true);
                        // `PlayerInput.CheckRebindingProcessKeyboard`
                        // (`PlayerInput.cs:1655-1703`): a listening Manage
                        // Controls row binds the key ONLY when the row's mode is
                        // Keyboard/KeyboardUI (`:1662`/`:1680`). A gamepad-tab
                        // listener returns false there, so `KeyboardInput`
                        // still runs `Processkey` with the key and the normal
                        // menu/front/world routes below see it (c2045).
                        if self.ingame_options.open
                            && self.ingame_options.controls_open
                            && self.ingame_options.controls.listening.is_some()
                        {
                            let name = crate::input_map::key_name(code);
                            if self.ingame_options.controls.bind_key(&name) {
                                // `PlayerInput.cs:1645`/`:1663`:
                                // `SoundEngine.PlaySound(12)` on every accepted key.
                                self.audio.play_menu("Menu_Tick");
                                // `:1646-1652` writes the live CurrentProfile; our
                                // live table is settings/App.keybinds (W4-d86).
                                self.sync_controls_binds();
                                // `Main.cs:1655`/`:1673` — `Main.blockKey = newKey`
                                // holds the key blocked until release. The port's
                                // `keys` set is what the world routes poll, so drop
                                // the just-pressed key here (its release removes it
                                // again harmlessly). L3-10.
                                self.keys.remove(&code);
                                return;
                            }
                            // A08-0340 / `PlayerInput.cs:1698`: a mode mismatch
                            // still ran `FixDerpedRebinds`; push any Keyboard
                            // trio repair to the live table.
                            self.sync_controls_binds();
                        }
                        // `DoUpdate_AltEnter_ToggleFullscreen`
                        // (`Main.cs:18665-18680`): the Alt+Enter chord toggles
                        // fullscreen once per press (before the chat/world
                        // routes) and sets `chatRelease = false` so the same
                        // Enter never opens the chat. Returns true = consumed.
                        if alt_enter_consumed {
                            return;
                        }
                        // `PlayerInput.KeyboardInput` (`PlayerInput.cs:1506-
                        // 1510`): with `Main.gameMenu && !WritingText` the UI
                        // profile's `KeyStatus["MouseLeft"]` maps BOTH `Mouse1`
                        // and `Space` (`:2128-2130`), and `Main.mouseLeft =
                        // Triggers.Current.MouseLeft` (`:906`) — Space clicks
                        // the legacy menu / 888 front screen exactly like the
                        // left button. Writing states (the 888 keyboard, the
                        // legacy IP/port/password pages) keep Space as text.
                        if code == KeyCode::Space && self.space_is_mouse_left() {
                            self.mouse_down = true;
                            if self.menu_front_mouse_left(true, event_loop) {
                                return;
                            }
                        }
                        self.keys.insert(code);
                        self.sync_chat_held_keys(code, true);
                        // `PlayerInput.WritingText` clears the pressed-key list
                        // (`PlayerInput.cs:1495-1497`), so the chat input never
                        // feeds the movement triggers. Drop the key here for the
                        // same effect (the world routes below stay live).
                        if self.chat.open {
                            self.keys.remove(&code);
                        }
                        // `DoUpdate_HandleChat` (`Main.cs:18579-18651`): the
                        // open chat eats the keyboard before the world routes —
                        // Enter sends + closes, Escape closes, Backspace trims,
                        // printable text appends (`GetInputText`). The cues
                        // (12 on a change, 11 on submit) and the debug-command /
                        // overhead tails live in `chat_key` (the one path the
                        // live loop and the headless tests share).
                        if self.chat.open {
                            self.chat_key(code, event.text.as_deref());
                            return;
                        }
                        // The Journey search box's text input
                        // (`UISearchBar.DrawSelf`, `UISearchBar.cs:145-167`:
                        // `Main.GetInputText` while `IsWritingText`) — the
                        // port's chat-style `event.text` seam. Enter/Escape
                        // stop the input (`:156-164`), Backspace trims, the
                        // printable text appends (the 50-char cap,
                        // `UISearchBar.cs:63`).
                        if self.journey.search_writing && self.journey_search_drawn() {
                            if matches!(
                                code,
                                KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Escape
                            ) {
                                self.journey.search_writing = false;
                            } else if code == KeyCode::Backspace && self.ime_composition {
                                // A09-0048 / `Main.cs:20388`: the IME owns
                                // Backspace while a composition is live.
                            } else {
                                // `UISearchBar.DrawSelf:155` — `Main.GetInputText`
                                // over `actualContents`: clipboard/undo chords,
                                // Backspace trim and the 50 UTF-16-unit cap
                                // (c2047/c2048/c2049/c2050).
                                let current = self.journey.search.clone();
                                if let Some(edited) = search_bar_input(
                                    &self.physical_keys,
                                    &current,
                                    code,
                                    event.text.as_deref(),
                                    false,
                                ) {
                                    self.journey.search = edited;
                                }
                            }
                            return;
                        }
                        // K7-X2: the crafting panel's OWN `UISearchBar`
                        // (`NewCraftingUI.cs:206`) — its buffer is the separate
                        // `crafting::SEARCH_TEXT` store, never `journey.search`.
                        if crate::ui::crafting::search_focused() {
                            if matches!(
                                code,
                                KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Escape
                            ) {
                                crate::ui::crafting::set_search_focused(false);
                            } else if code == KeyCode::Backspace && self.ime_composition {
                                // A09-0048 / `Main.cs:20388`: IME Backspace.
                            } else {
                                // `UISearchBar.DrawSelf:155` — `Main.GetInputText`
                                // over the crafting bar's `actualContents`
                                // (c2047/c2049/c2051).
                                let current = crate::ui::crafting::search_actual_contents();
                                if let Some(edited) = search_bar_input(
                                    &self.physical_keys,
                                    &current,
                                    code,
                                    event.text.as_deref(),
                                    false,
                                ) {
                                    crate::ui::crafting::set_search_text(&edited);
                                }
                            }
                            return;
                        }
                        // The bestiary search bar's input latch
                        // (`UISearchBar.DrawSelf:145-167`): while writing,
                        // Enter/Escape end the input (NOT the screen),
                        // Backspace trims and printable text appends —
                        // `PlayerInput.WritingText` gates the chat-open
                        // and the world keys the same way.
                        if self.bestiary_open && self.bestiary_ui.search.bar.is_writing_text {
                            if matches!(
                                code,
                                KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Escape
                            ) {
                                self.bestiary_search_end_input();
                            } else if code == KeyCode::Backspace && self.ime_composition {
                                // A09-0048 / `Main.cs:20388`: IME Backspace.
                            } else {
                                // `UISearchBar.DrawSelf:155` — `Main.GetInputText`
                                // over the bestiary bar's `actualContents`
                                // (c2047/c2049/c2051).
                                let current =
                                    self.bestiary_ui.search.bar.actual_contents.clone();
                                if let Some(edited) = search_bar_input(
                                    &self.physical_keys,
                                    &current,
                                    code,
                                    event.text.as_deref(),
                                    false,
                                ) {
                                    self.bestiary_search_set_text(&edited);
                                }
                            }
                            return;
                        }
                        // `UIAchievementsMenu`'s Back (`GoBackClick` sets
                        // `Main.menuMode = 0`): the `Action::Inventory` key
                        // closes the overlay before the legacy menu sees it
                        // (M6-ACH-2). The `Main.inFancyUI` close lives in
                        // `ToggleInv`, so the hard-wired key is the bound
                        // `Inventory` row (Escape by default) — a rebind moves
                        // the whole close into `world_key` (c2114).
                        if self.achievements_open
                            && self.is_bound(crate::input_map::Action::Inventory, code)
                        {
                            self.close_achievements_panel();
                            return;
                        }
                        // Front-end `ManageControlsMenu` (`Main.cs:52035-52036`,
                        // AUDIT 4 c6732): while the panel is up, Escape / the
                        // bound `Inventory` key is `UIManageControls`' Back
                        // (`GoBackClick`, `UIManageControls.cs:949-953` →
                        // `IngameFancyUI.Close`: sound 11), returning to the
                        // still-open menuMode 1127 Controls page; every other
                        // key belongs to the panel (the Keyboard bind capture
                        // is the `CheckRebindingProcessKeyboard` block above).
                        if self.menu.is_some()
                            && self.ingame_options.open
                            && self.ingame_options.controls_open
                        {
                            if code == KeyCode::Escape
                                || self.is_bound(crate::input_map::Action::Inventory, code)
                            {
                                self.sync_controls_binds();
                                self.settings.dash_control =
                                    self.ingame_options.controls.dash_control as i32;
                                self.settings.glyph_style =
                                    self.ingame_options.controls.glyph_style;
                                self.ingame_options.close();
                                let _ = self.settings.save();
                                self.audio.play_menu("Menu_Close");
                            }
                            return;
                        }
                        if self.menu.is_some() {
                            if let Some(text) = event.text.as_ref() {
                                if let Some(m) = self.menu.as_mut() {
                                    for ch in text.chars() {
                                        if !ch.is_control() {
                                            m.character(ch);
                                        }
                                    }
                                }
                                // W4-g22 — the text-edit cue (`Main.cs:
                                // 50794-50797`/`:50899-50902`/`:48549-48552`/
                                // `:48673-48676`): `character` queued 12 on
                                // the change; drain before the key arm runs.
                                if let Some(cue) =
                                    self.menu.as_mut().and_then(|m| m.take_cue())
                                {
                                    self.audio.play_menu(cue);
                                }
                            }
                            // `Main.GetInputText`'s Ctrl/Shift arms on the legacy
                            // input screens read the live key state (AUDIT 4 c6568).
                            let (pressing_control, pressing_shift, pressing_alt) =
                                self.text_modifiers();
                            // A08-0252 — `flag5`: the rebound Inventory Back key.
                            let menu_back = self.menu_back(code);
                            let action = if code == KeyCode::Backspace
                                && self.ime_composition
                                && self.menu.as_ref().is_some_and(|m| m.editing_text())
                            {
                                // A09-0048 / `Main.cs:20388`: an active IME
                                // composition keeps Backspace away from the
                                // legacy text-entry pages.
                                menu::Action::None
                            } else {
                                self.menu
                                    .as_mut()
                                    .map(|m| {
                                        m.key_with_modifiers(
                                            code,
                                            pressing_control,
                                            pressing_shift,
                                            pressing_alt,
                                            menu_back,
                                        )
                                    })
                                    .unwrap_or(menu::Action::None)
                            };
                            // W4-g22 — the per-site cue the key arm queued
                            // (the Back rows' 11, the confirm No's 11, the
                            // backspace change-diff 12). The old blanket
                            // `Menu_Tick` never ran on the key path; the
                            // queue is the C#'s own per-site plays.
                            if let Some(cue) =
                                self.menu.as_mut().and_then(|m| m.take_cue())
                            {
                                self.audio.play_menu(cue);
                            }
                            self.apply_menu_action(action, event_loop);
                            return;
                        }
                        if let Some(front) = self.front.clone() {
                            // `UIVirtualKeyboard`'s physical input is
                            // `Main.GetInputText` (`UIVirtualKeyboard.cs:827-850`): the
                            // clipboard/Ctrl/Shift pass and the held-Backspace
                            // machine are wired here (K8-21), then the screen
                            // behaviour keeps Enter/Escape and the non-text
                            // keys.
                            if self.front_keyboard_input(&event) {
                                return;
                            }
                            // menuMode 888 takes no world keyboard routes
                            // (the screens are mouse-driven; the gamepad snap
                            // points are out of scope, §J.3) — the world
                            // controls stay parked while a front screen is
                            // live. The route goes through the screen
                            // behaviours; the keyboard session is the one
                            // text box.
                            front.key(self, &event);
                            return;
                        }
                        // A10-0068 — `Main.InputTextSign` (`Main.cs:20062-20079`):
                        // the short-screen inline sign editor (`App::sign_inline`,
                        // `CanShowVirtualKeyboard(1)` false) owns the whole
                        // keyboard — `GetInputText(npcChatText, true)` with the
                        // Enter -> '\n' / Escape -> `InputTextSignCancel` arms.
                        if self.sign_inline.is_some() {
                            self.keys.remove(&code);
                            self.sign_inline_key(code, event.text.as_deref(), false);
                            return;
                        }
                        // `DoUpdate_Enter_ToggleChat` (`Main.cs:18544-18560`):
                        // Enter opens the player chat **only in-world**. The C#
                        // gate is `chatRelease && !drawingPlayerChat && !editSign
                        // && !editChest && !CaptureManager.Active &&
                        // !ingameOptionsWindow && ((!gameMenu && !inFancyUI) ||
                        // menuChat) && !Escape held` (`:18548`). The port's
                        // menu/front/options overlays have already consumed the
                        // key above, so only the remaining in-game gates live in
                        // `chat_can_open` (the sign/chest keyboards are front
                        // `Keyboard` sessions, the in-game options live in
                        // `ingame_options`, and the capture/fancy overlays park
                        // the chat).
                        if matches!(code, KeyCode::Enter | KeyCode::NumpadEnter)
                            && self.chat_can_open()
                        {
                            // `:18550` plays sound 10 and `:18552` resets the
                            // text — both live in `chat_key`'s closed arm.
                            self.chat_key(code, event.text.as_deref());
                            return;
                        }
                        // F9 already ran in the pre-route diagnostic pass above
                        // (c2046) — never toggle twice from one press.
                        if code != KeyCode::F9 {
                            self.world_key(code);
                        }
                    } else {
                        self.keys.remove(&code);
                        self.physical_keys.remove(&code);
                        self.sync_chat_held_keys(code, false);
                        // The Space -> MouseLeft release: `Triggers.Current.
                        // MouseLeft` drops with the key (`PlayerInput.cs:2128-
                        // 2130`, `:906`), so the menu/front left-release edges
                        // run (`Main.mouseLeftRelease`). If the press opened a
                        // legacy text-input page the released Space is no
                        // longer MouseLeft (`WritingText`), but the `m.mouse_down`
                        // latch the press set still drops like `Main.mouseLeft`
                        // (`:906`).
                        if code == KeyCode::Space
                            && (self.menu.is_some() || self.front.is_some())
                        {
                            // c2053/c2054 — `MouseLeft` is the OR of `Mouse1`
                            // and `Space` (`PlayerInput.cs:2128-2130`,
                            // `:1521`, `:906`): while the physical left button
                            // is still held (`mine_down`, the `MouseInput Left`
                            // mirror at `:1452-1461`) releasing Space leaves
                            // `Main.mouseLeft` true — no release edge and no
                            // `blockMouse` clear (`TriggersSet.cs:844-847`).
                            if !self.mine_down {
                                self.mouse_down = false;
                                // `TriggersSet.cs:844-847`: a released left
                                // trigger clears `Main.blockMouse`.
                                self.block_mouse = false;
                                if self.space_is_mouse_left() {
                                    self.menu_front_mouse_left(false, event_loop);
                                } else if let Some(m) = self.menu.as_mut() {
                                    m.mouse_down = false;
                                }
                            }
                        }
                        // The Alt+Enter latch re-arms on any key-up (the C#
                        // else-arm runs on every frame without the chord).
                        self.alt_enter_key(code, false);
                        // `UsedMovementKey` (`TriggersSet.cs:13`,
                        // `KeyConfiguration.cs:41-44`) is a sticky latch in the
                        // C#: `TriggersSet.Reset` (`:741-748`) clears only
                        // `KeyStatus`, and the flag is cleared only by mouse
                        // input (`PlayerInput.cs:1460-1464`), the revert-to-
                        // mouse mode (`:124-133`) or the rebind lock
                        // (`:886-889`) — never by a movement-key release, so
                        // the key-up seam touches nothing (c2152/c2154).
                        self.front_release_key(code);
                        // The F-key diagnostic toggles' release latches
                        // (`DoUpdate_F7/F8/F10/F11`, `Main.cs:18682-18794`):
                        // the else-arm re-arms the release flag on key-up.
                        self.diag_key(code, false);
                        // `DoUpdate_F11_ToggleUI`'s else arm (`Main.cs:18700-18703`):
                        // the released key re-arms the press latch.
                        if code == KeyCode::F11 {
                            self.release_ui = true;
                        }
                        // The smart-cursor hold mode (`Player.cs:28829-28839`):
                        // releasing the key turns the wanted state off only
                        // once the use button is also released — with
                        // `SmartCursorSettings.SmartCursorHoldCanReleaseMidUse`
                        // false (the field default) `smartCursorWanted` clears
                        // on `!controlSmart && !controlUseItem`, not the key
                        // release alone. The port models that setting as false.
                        // c2056 — C# tests `controlUseItem` (`TriggersSet.cs:
                        // 837-843` = `MouseLeft && !Main.blockMouse &&
                        // !p.mouseInterface`), not the raw physical button.
                        if self.is_bound(crate::input_map::Action::Smart, code)
                            && !self.settings.smart_cursor_toggle
                            && !(self.mouse_down
                                && !self.block_mouse
                                && !self.mouse_interface_now())
                        {
                            self.smart_cursor_used = false;
                        }
                    }
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                // A09-0228 — `PlayerInput.MouseInput` (`PlayerInput.cs:1412-
                // 1416, 898-903`): while `!FocusHelper.AllowInputProcessing`
                // the wheel value re-bases onto itself (`ScrollWheelValue =
                // ScrollWheelValueOld = Mouse.GetState().ScrollWheelValue`),
                // so `ScrollWheelDelta` and `ScrollWheelDeltaForUI` are 0. An
                // unfocused window ignores wheel events (Windows delivers
                // WM_MOUSEWHEEL to the hovered inactive window).
                if !self.cursor_motion_allowed() {
                    return;
                }
                // Vanilla: the wheel scrolls the hotbar (`HotbarPlus`/`HotbarMinus`);
                // zoom is only changed by the View Zoom keys or the settings screen.
                // c2058 — `PlayerInput.ScrollWheelDelta` (`PlayerInput.cs:898-
                // 902`) is the per-frame sum of the raw 120-unit detents and
                // the consumers divide it with the C# truncating integer
                // division (`Player.cs:32085` `/-120`, `:25371` `/120`):
                // a lone fractional winit delta is 0, never `round()`ed up.
                // Sum the raw units per frame (`frame_count` groups the
                // events between two ticks; `PlayerInput` re-bases
                // `ScrollWheelValueOld` every frame) and truncate once.
                // c2081 — `Player.Update`'s fullscreen-map zoom reads the
                // per-update sum `PlayerInput.ScrollWheelDelta` and applies a
                // single multiplier (`Player.cs:25369-25377`), so
                // `world_wheel_step` queues the raw delta and flushes it once
                // per player update (`flush_map_wheel_zoom`); two notches in
                // one update give `1 + 2*0.3 = 1.6`, not `1.3^2`.
                let step = self.world_wheel_step(delta);
                if step == 0 {
                    // `PlayerInput.ScrollWheelDeltaForUI == 0` (`:219`): no
                    // element receives a wheel event this frame.
                    return;
                }
                let d = step as f32;
                // `Main.DoUpdate_HandleChat` (`Main.cs:18319-18331`) only
                // moves `_startChatLine` from the polled Up/Down keys — there
                // is no mouse-wheel path to `IChatMonitor.Offset` (K8-13).
                // L3-9: the C# does NOT swallow the notch while typing —
                // `Player.HandleHotbarControls` (`Player.cs:31788-31790`) is
                // not gated on `drawingPlayerChat`, so the wheel still cycles
                // the hotbar. Fall through to the world wheel arms.
                // The manage-controls `UIList` (`UIManageControls.cs:231-247`):
                // the wheel scrolls the bind list while the panel is up
                // (`UIList.ScrollWheel`, `UIList.cs:107-114`).
                if self.ingame_options.open && self.ingame_options.controls_open {
                    if d != 0.0 {
                        let (screen, pointer) = self.interface_space();
                        let l = crate::ui::manage_controls::layout(
                            screen,
                            &self.ingame_options.controls,
                        );
                        // c2059/c2060/c2061/c2062 — `UserInterface.Update`
                        // dispatches the wheel only to
                        // `GetElementAt(MousePosition)` (`UserInterface.cs:
                        // 205-206, 223-226`): the bind `UIList` scrolls only
                        // while the pointer is inside its rect; the header,
                        // Back, the sibling scrollbar gutter (`LIST_GUTTER`
                        // keeps it outside `l.list`) and the area outside the
                        // panel all miss.
                        if crate::ui::in_rect(pointer, l.list) {
                            let content = crate::ui::manage_controls::place(
                                &self.ingame_options.controls,
                                l.list,
                            );
                            crate::ui::manage_controls::scroll_by(
                                &mut self.ingame_options.controls,
                                &content,
                                l.list,
                                d.round(),
                            );
                        }
                    }
                    return;
                }
                // The F3 workbench's list scroll (the panel consumes the wheel
                // while it is open and the pointer is over it).
                #[cfg(feature = "debug")]
                {
                    let (dsw, dsh) = self.hud_screen_size();
                    if tr_debug::in_rect(
                        self.hud_pointer(),
                        self.debug_panel.layout(Vec2::new(dsw, dsh)).panel,
                    ) && crate::debug_panel::handle_scroll(self, d)
                    {
                        return;
                    }
                }
                // `UIBestiaryTest.ScrollWheel` (`:846-850`): the wheel goes
                // to the info page's scrollbar while the screen is open
                // (`_infoSpace.UpdateScrollbar`), never the hotbar. The
                // notch is consumed either way (W4-e23 remainder: the
                // info page now scrolls — `ViewPosition -= wheel`,
                // `UIBestiaryEntryInfoPage.cs:59-65`).
                if self.bestiary_open {
                    self.scroll_bestiary_info(d);
                    return;
                }
                // `UIAchievementsMenu`'s list scroll (M6-ACH-2): the wheel
                // moves the overlay's rows while it is open, before the
                // hotbar's `HotbarPlus`/`HotbarMinus` cycle claims it.
                if self.achievements_open {
                    // `UserInterface.Update`'s scroll arm (`:219-223`): the
                    // machine owns `PlayerInput.ScrollWheelDeltaForUI`
                    // (accumulated, then consumed once whatever the hit). The
                    // wheel reaches the list only through `GetElementAt` —
                    // a point inside the list rect lands on the inner list
                    // (`UIList.cs:16-19`'s `ContainsPoint => true`), whose
                    // `ScrollWheel` bubbles to the `UIList`; the scrollbar is
                    // a panel child, so a wheel over it bubbles past the list.
                    let step = d.round() as i32;
                    self.pointer.queue_scroll(step);
                    let hit = if step != 0 {
                        // c2065 — the hit test runs in the same `interface_space`
                        // the scroll itself uses (`scroll_achievements`): the
                        // `SetZoom_UI` front grid/pointer on the menu/front
                        // screens, the HUD grid/pointer in world
                        // (`UserInterface.cs:205-206` has one space).
                        let (screen, pointer) = self.interface_space();
                        let panel = crate::ui::achievements::panel_rect(
                            screen,
                            self.menu.is_some() || self.front.is_some(),
                        );
                        crate::ui::achievements::wheel_target(&panel, pointer)
                            .then_some(SCROLL_UI)
                    } else {
                        None
                    };
                    if let Some(PointerEvent::ScrollWheel { delta }) =
                        self.pointer.scroll_wheel(hit)
                    {
                        self.scroll_achievements(delta);
                    }
                    return;
                }
                // `UIDebugCommandsList`'s list wheel (W4-d85) — the same
                // `UIList.ScrollWheel` arm as the achievements overlay.
                if self.debug_commands_open {
                    self.pointer.queue_scroll(d.round() as i32);
                    if matches!(
                        self.pointer.scroll_wheel(Some(SCROLL_UI)),
                        Some(PointerEvent::ScrollWheel { .. })
                    ) {
                        self.scroll_debug_commands(d.round() as i32);
                    }
                    return;
                }
                // `UIDebugLoadoutsList`'s list wheel (W4-d85 row 8).
                if self.debug_loadouts_open {
                    self.pointer.queue_scroll(d.round() as i32);
                    if matches!(
                        self.pointer.scroll_wheel(Some(SCROLL_UI)),
                        Some(PointerEvent::ScrollWheel { .. })
                    ) {
                        self.scroll_debug_loadouts(d.round() as i32);
                    }
                    return;
                }
                // The Journey duplication grid's list scroll (W4-c24) —
                // `UIList.ScrollWheel` (`UIList.cs:107-114`), before the
                // hotbar cycle claims the notch.
                if self.journey_wheel(d.round() as i32) {
                    return;
                }
                // `UIList.ScrollWheel` through `UserInterface.Update`'s wheel
                // arm (`:219-222`): while a list screen is live the `UIList`
                // under the pointer owns the notch — `ViewPosition -=
                // evt.ScrollWheelValue` (`UIList.cs:107-114`). The C# consumes
                // the accumulator whatever the hit, so the hotbar arm below
                // never sees a front-screen wheel.
                if self.front_wheel(d.round() as i32) {
                    return;
                }
                // `UIReportsPage`'s log wheel (W4-d85) — the page's own
                // `UIList` + attach-on-overflow scrollbar.
                if self.reports_wheel(d.round() as i32) {
                    return;
                }
                // The secret-seeds list's wheel (W4-d85 row 12).
                if self.secret_seeds_wheel(d.round() as i32) {
                    return;
                }
                // `Main.DoScrollingInInventory`'s tail
                // (`Main.cs:17453-17456`): `NewCraftingUI.Visible` sets
                // `flag = false` — the classic crafting list never scrolls
                // while the modern panel is up; the panel's own `UIList`
                // owns the notch through `UserInterface.Update`
                // (`:219-222`), and the accumulator is consumed whatever
                // the hit.
                // `Player.cs:25190-25197`'s `if (Main.mapFullscreen)` comes
                // BEFORE the inventory-scroll `else if`; the map must own the
                // notch even when a craft panel was left open behind it (the
                // map's open arm only clears `inventory_open`, not the modern
                // panel latch).
                if self.menu.is_none()
                    && self.front.is_none()
                    // `NewCraftingUI.Visible` implies the inventory is up
                    // (`NewCraftingUI.Open` requires `playerInventory`,
                    // `NewCraftingUI.cs:877-884`); the boot's preferred-panel
                    // latch alone must not eat the hotbar wheel.
                    && self.inventory_open
                    && self.crafting_open
                    && !self.map.as_ref().is_some_and(|m| m.open)
                    // c2068 — `Player.cs:25186-25192`: `CaptureManager.Instance.Active`
                    // is checked BEFORE `Main.playerInventory`; the camera tab
                    // leaves `inventory_open`/`crafting_open` latched while it
                    // hides the inventory, so the craft arm must not steal the
                    // notch from `CaptureInterface.Scrolling`.
                    && !self.capture.interface.active
                {
                    let step = d.round() as i32;
                    // c2069/c2070 — `Main.DoScrollingInInventory`'s chest arm
                    // runs BEFORE the `NewCraftingUI.Visible` gate
                    // (`Main.cs:17712-17736`): the chest window still scrolls
                    // while the modern crafting panel is up.
                    if step != 0 {
                        crate::ui::chest::scroll(self, step, self.hud_pointer());
                    }
                    self.craft_wheel(step);
                    return;
                }
                if self.map.as_ref().is_some_and(|m| m.open) {
                    // `Player.cs:25190-25197` / `:25369-25377`: while the map
                    // is fullscreen the wheel zooms it instead of cycling the
                    // hotbar. c2081 — the raw delta was queued above
                    // (`map_wheel_pending`) and is applied once per player
                    // update by `flush_map_wheel_zoom`, matching the C#
                    // per-update `PlayerInput.ScrollWheelDelta` sum.
                } else if self.capture.interface.active {
                    // `Player.cs:25199-25202`: Camera mode owns the wheel
                    // (`CaptureManager.Instance.Scrolling()` →
                    // `CaptureInterface.Scrolling`, `CaptureInterface.cs:1510-1531`);
                    // the interface cycles its mode and plays sound 12 on a
                    // change. The port's `d` is in notches, the C# delta / 120.
                    if self.capture.scrolling(d.round() as i32 * 120) {
                        self.audio.play_menu("Menu_Tick");
                    }
                } else {
                    let step = d.round() as i32;
                    // The UI-element scroll surfaces are the elements the
                    // pointer is over: `UIList.ScrollWheel` (`UIList.cs:107-114`)
                    // for the emotes wheel and `Main.DoScrollingInInventory`'s
                    // chest arm (`Main.cs:17435-17452`) for the slot window. The
                    // machine consumes the delta once (`:219-223`) and hands the
                    // consumed value back here.
                    // `UserInterface.Update` sends the wheel only to the
                    // `GetElementAt` hit (`UserInterface.cs:223-226`), so the
                    // emote list is a target only while the pointer is over it
                    // — the Back panel and the scrollbar are misses (c0187).
                    let emote_list = if step != 0 {
                        self.emote_wheel_target()
                    } else {
                        None
                    };
                    let over_ui = step != 0
                        && self.menu.is_none()
                        && self.front.is_none()
                        && (emote_list.is_some() || self.inventory_open);
                    self.pointer.queue_scroll(step);
                    let ui_delta = match self.pointer.scroll_wheel(over_ui.then_some(SCROLL_UI)) {
                        Some(PointerEvent::ScrollWheel { delta }) => delta,
                        _ => 0,
                    };
                    // `UIList.ScrollWheel` (`UIList.cs:109-116`):
                    // `_scrollbar.ViewPosition -= evt.ScrollWheelValue` in
                    // PIXELS, clamped by the setter (`UIScrollbar.cs:45`). The
                    // C# raw value is 120 per detent (`PlayerInput.cs:898-899`)
                    // — the port's shared `WHEEL_STEP`; the old `* CELL` spent
                    // a whole detent on the 36 px emote cell (c0187).
                    if ui_delta != 0 {
                        if let Some(list) = emote_list {
                            self.emote_wheel_scroll(ui_delta, &list);
                        }
                    }
                    // `Main.DoScrollingInInventory`'s chest arm
                    // (`Main.cs:17435-17452`): the wheel scrolls the chest
                    // slot window while the inventory is open and the pointer
                    // is inside the grid (the plan-amendment insertion #10).
                    if ui_delta != 0
                        && self.menu.is_none()
                        && self.front.is_none()
                        && self.inventory_open
                    {
                        crate::ui::chest::scroll(self, ui_delta, self.hud_pointer());
                    }
                    // A08-0013 — `Main.DrawHairWindow`'s wheel scroll
                    // (`Main.cs:44873-44891`): while the pointer is inside the
                    // HairStyleBack panel the Stylist window claims the notch
                    // (±5 hairStart per notch, sound 12) instead of the hotbar.
                    if crate::hair_window::wheel(self, step) {
                        return;
                    }
                    // S1-P-i54 — `HandleHotbarControls` (`Player.cs:
                    // 31766-31796`): `num += ScrollWheelDelta / -120`
                    // (`:31790`) — wheel-UP (+120) steps BACKWARD — and
                    // the offset applies to the HOTBAR latch
                    // (`selectedItemState.Hotbar`, :31794), not the live
                    // slot. The request buffers (`Select`); the apply runs
                    // on the player tick (`selectedItemState.Update`). The
                    // 12 cue plays at the request (`Select`, `:506`).
                    // A09-0229 — `Player.cs:32085-32090`: `Select` runs ONCE
                    // per player update from the summed `ScrollWheelDelta`
                    // (`PlayerInput.cs:902`), so several notches in one frame
                    // queue here and flush as one selection at the tick
                    // (`flush_hotbar_wheel`): one sound 12, one AFK reset.
                    // Only queue while the hotbar gate allows it (`:32083`),
                    // so a paused/closed-gate frame cannot leave a stale notch
                    // for the update after it reopens.
                    if self.hotbar_wheel_allowed() {
                        self.hotbar_wheel_pending += step;
                    }
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let pressed = state == ElementState::Pressed;
                if pressed {
                    // `PlayerInput.MouseInput` (`PlayerInput.cs:1435-1464`):
                    // any pressed mouse button sets `flag`, clearing the sticky
                    // `UsedMovementKey` latch (c2152/c2154).
                    self.clear_world_load_movement_latch();
                }
                match button {
                    // `Main.mouseLeft` (`Main.cs:51101`): the app-side left
                    // hold the UI drags and `controlUseItem` read. The vanilla
                    // has no middle-button consumer (`grep Mouse3` — only the
                    // `PlayerInput.MouseKeys` append), so it must not drive it.
                    MouseButton::Left => {
                        self.mouse_down = pressed;
                        // `TriggersSet.cs:837-847` (`p.controlUseItem` rebuilt
                        // from the polled mouse EVERY update): `Main.mouseLeft`
                        // and `controlUseItem` must mirror the physical button
                        // here, before the menu/front early returns below —
                        // otherwise an LMB release while a sign/chest keyboard
                        // session (or a menu/front screen) is up is dropped and
                        // the use button stays latched.
                        self.mine_down = pressed;
                        if !pressed {
                            // `TriggersSet.CopyInto` (`TriggersSet.cs:844-847`):
                            // the release clears `Main.blockMouse`, so the next
                            // press arms `controlUseItem` again.
                            self.block_mouse = false;
                        }
                        // `PlayerInput.MouseKeys` (`PlayerInput.cs:1435-1459`):
                        // a listening manage-controls row binds any of the five
                        // mouse names (`Mouse1`-`Mouse5`) like a keyboard key
                        // (`:1532` -> `CheckRebindingProcessKeyboard`,
                        // `:1655-1674`). L3-10.
                        if pressed && self.bind_listening_mouse(button) {
                            return;
                        }
                        if pressed && self.front_mouse_back(button) {
                            return;
                        }
                        if self.menu_front_mouse_left(pressed, event_loop) {
                            return;
                        }
                        if !pressed {
                            #[cfg(feature = "debug")]
                            crate::debug_panel::end_drag(self);
                            // `UIScrollbar.LeftMouseUp` (`UIScrollbar.cs:145-149`):
                            // the wheel bar's drag latch clears on release.
                            self.emote_scrollbar_release();
                            // `UIScrollbar.LeftMouseUp` (`UIScrollbar.cs:145-149`):
                            // the achievements bar's drag latch clears on
                            // release (the front screens' twin rides above).
                            self.achievements_scroll_drag = None;
                            // `UIScrollbar.LeftMouseUp` (`UIScrollbar.cs:145-149`):
                            // the bestiary info-page thumb's drag latch clears
                            // on release. W4-e23 remainder.
                            self.bestiary_ui.info_scroll_drag = None;
                            // `UIScrollbar.LeftMouseUp`: the debug lists'
                            // thumb drag latches clear on release.
                            self.debug_commands_scroll_drag = None;
                            self.debug_loadouts_scroll_drag = None;
                        }
                        // `Player.cs:28833-28839`: once the use button is
                        // released in hold mode the wanted state clears on the
                        // next poll (setting `SmartCursorHoldCanReleaseMidUse`
                        // false). Model that tick at the release edge; the
                        // Smart half reads the joined keyboard + mouse list
                        // (`is_bound_hold`, `PlayerInput.cs:1511-1539`).
                        if !pressed {
                            self.smart_hold_release();
                        }
                        if !pressed {
                            // `UIScrollbar.LeftMouseUp` (`UIScrollbar.cs:145-149`)
                            // + the slider row's lock release (`:48-51`).
                            self.ingame_options.controls.release_drag();
                            // `Main.mouseLeftRelease` — the release edge the
                            // achievement popup's click reads
                            // (`InGamePopups.cs:124`), consumed per frame.
                            self.ui_left_release = true;
                            // `UIScrollbar.LeftMouseUp`
                            // (`UIScrollbar.cs:145-149`): the craft bar's
                            // drag latch clears on the release.
                            self.craft_scrollbar_release();
                        }
                        if pressed {
                            self.ui_left_press = true;
                            // `UIScrollbar.LeftMouseDown`
                            // (`UIScrollbar.cs:126-143`): the craft grid's
                            // bar grabs the handle or jumps the track
                            // before the recipe cells see the press
                            // (`evt.Target == this`).
                            if self.menu.is_none()
                                && self.front.is_none()
                                && self.craft_scrollbar_press()
                            {
                                return;
                            }
                            // The debug panel's click (the self-contained
                            // cheat-sheet — the panel consumes the clicks
                            // inside its rect). Clear the press latch like
                            // every other UI consumer so the HUD/inventory/
                            // minimap click cluster does not also run.
                            #[cfg(feature = "debug")]
                            if crate::debug_panel::handle_click(self, self.hud_pointer()) {
                                self.ui_left_press = false;
                                return;
                            }
                        }
                    }
                    MouseButton::Right => {
                        // The Mouse2 half of the listening pass above.
                        if pressed && self.bind_listening_mouse(button) {
                            // `PlayerInput.CheckRebindingProcessKeyboard`
                            // (`PlayerInput.cs:1645`/`:1663`): the mouse keys
                            // are appended to the keyboard scan (`:1500`) and
                            // play the accepted-bind tick 12. L3-10.
                            return;
                        }
                        // `UIWorldGenDebug` search box right click
                        // (`UIWrappedSearchBar.cs:231-238`): clear the query and
                        // start text input (`SetContents(null, forced: true)` +
                        // `ToggleTakingText`); the overlay rides `WorldLoad`.
                        if pressed
                            && self.worldgen_debug_open
                            && matches!(
                                self.front.as_ref(),
                                Some(crate::app::flow::FrontScreen::WorldLoad(_))
                            )
                        {
                            let (sw, sh) = self.front_screen_size();
                            let screen = Vec2::new(sw, sh);
                            let pointer = self.front_pointer();
                            if crate::ui::worldgen_debug::search_box_hit(screen, pointer) {
                                self.worldgen_debug_search.clear();
                                let back = self.front.clone();
                                self.open_keyboard_with_tail(
                                    crate::ui::keyboard::Request {
                                        label: crate::lang::text("UI.PlayerNameSlot"),
                                        initial: String::new(),
                                        allow_empty: true,
                                        max_length: 50,
                                        context: crate::ui::keyboard::Context::Text,
                                    },
                                    back,
                                    crate::app::flow::KeyboardTail::WorldGenDebugSearch,
                                );
                                return;
                            }
                            // A08-0020: the pass rows' / snapshot buttons'
                            // `OnRightClick` (`UIWorldGenDebug.cs:506-514`,
                            // `:539-553`).
                            self.worldgen_debug_right_click(screen, pointer);
                        }
                        self.place_down = pressed;
                        if pressed {
                            self.ui_right_press = true;
                        } else {
                            // `Main.mouseRightRelease` — the release edge the
                            // buff bar's removal reads (`Main.cs:43342`).
                            self.ui_right_release = true;
                        }
                    }
                    // `PlayerInput.cs:1445-1458`: middle = `Mouse3`
                    // (`MiddleButton == ButtonState.Pressed` -> `MouseKeys`),
                    // XButton1 = `Mouse4`, XButton2 = `Mouse5`
                    // (`XButton2 == Pressed`). The held flags track the
                    // physical buttons either way; the listening rebind below
                    // still captures them as `Mouse3`/`Mouse5`.
                    MouseButton::Middle => {
                        self.mouse_middle_held = pressed;
                        if pressed && self.bind_listening_mouse(button) {
                            return;
                        }
                    }
                    MouseButton::Forward => {
                        self.mouse_forward_held = pressed;
                        if pressed && self.bind_listening_mouse(button) {
                            return;
                        }
                    }
                    // `PlayerInput.MouseInfo.XButton1 == ButtonState.Pressed`'s
                    // held state (`WorldUpdateStepper.cs:48` — the step key's
                    // mouse arm; `GetStepKeyState` ORs it with End/NumpadAdd).
                    // The held flag tracks the physical button either way; the
                    // listening rebind captures it as `Mouse4` like any
                    // `MouseKeys` entry.
                    MouseButton::Back => {
                        self.mouse_back_held = pressed;
                        if pressed && self.bind_listening_mouse(button) {
                            return;
                        }
                    }
                    _ => {}
                }
                // `PlayerInput.KeyboardInput` joins `MouseKeys` onto the
                // scanned pressed-key list and runs every entry through
                // `Processkey` (`PlayerInput.cs:1511-1539`), so a row rebound
                // to `Mouse1`-`Mouse5` fires its press edge like a keyboard
                // key. The mouse half of `world_key`'s bindable press arms
                // runs here (the menu/front/listening arms returned above).
                if pressed {
                    if !self.front_mouse_back(button) {
                        self.world_mouse_press(button);
                    }
                } else if !matches!(button, MouseButton::Left) {
                    // `Player.cs:28833-28839` hold mode: releasing the Smart
                    // button (Mouse2-Mouse5 bound) clears the wanted state.
                    self.smart_hold_release();
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                // `PlayerInput.MouseInput` returns before reading the mouse
                // when `!FocusHelper.AllowInputProcessing` (`PlayerInput.cs:
                // 1412-1416`): `MouseX/Y` only advance on a `MouseInfo` change
                // (`:1424-1427`), so an unfocused window must not move the
                // pointer, drag handles or fire hover edges (c0190).
                if !self.cursor_motion_allowed() {
                    return;
                }
                // `PlayerInput.RawMouseScale = width / ClientBounds.Width`
                // (`Main.cs:66323`): with a fullscreen internal backbuffer the
                // OS pointer is in window pixels, while every game/UI read is
                // in backbuffer pixels. Windowed (and scale 1) is the identity.
                let mut p = Vec2::new(position.x as f32, position.y as f32);
                if let (Some(gpu), Some(window)) = (self.gpu.as_ref(), self.window.as_ref()) {
                    let client = window.inner_size();
                    if client.width > 0 && client.height > 0 {
                        p.x *= gpu.config.width as f32 / client.width as f32;
                        p.y *= gpu.config.height as f32 / client.height as f32;
                    }
                }
                // The debug panel's drag (the title-bar drag moves the
                // panel). The grab offset and the origin clamp are in the
                // logical HUD space (`hud_pointer` / `hud_screen_size`), so
                // the drag gets that same scaled pointer from this move —
                // `self.mouse_pos` is only updated below (c32136).
                #[cfg(feature = "debug")]
                {
                    let hp = if crate::env::mouse_pin().is_some() {
                        self.mouse_pos
                    } else {
                        super::hud_scaled_pointer(p, self.hud_ui_scale())
                    };
                    if crate::debug_panel::handle_drag(self, hp) {
                        // The drag consumed the move.
                    }
                }
                // A `TR_SHOT` capture without `TR_MOUSE` parks the pointer
                // offscreen and ignores real motion (`deterministic_pointer_park`).
                if crate::env::mouse_pin().is_none()
                    && !crate::env::deterministic_pointer_park()
                {
                    self.mouse_pos = p;
                }
                // `PlayerInput.MouseInput` (`PlayerInput.cs:1424-1431`,
                // `:1460-1464`): mouse motion clears the sticky
                // `UsedMovementKey` latch (c2152/c2154).
                self.clear_world_load_movement_latch();
                // `UIScrollbar.DrawSelf`'s drag (`UIScrollbar.cs:109-112`) and
                // the slider row's held-bar write (`UIKeybindingSliderItem.cs:84-90`):
                // while the manage-controls panel holds a latch, the value
                // follows the pointer every move.
                if self.ingame_options.open && self.ingame_options.controls_open {
                    let (screen, pointer) = self.interface_space();
                    self.ingame_options.controls.drag(
                        screen,
                        pointer,
                        self.mouse_down,
                    );
                }
                // The menu reads the pinned pointer when `TR_MOUSE` is set, so
                // its hover and value-bar drags stay deterministic.
                let menu_pointer = self.menu_pointer();
                if let Some(m) = self.menu.as_mut() {
                    let before = m.hover;
                    m.update_hover(menu_pointer);
                    // Bug 17: the legacy menu's hover tick (`DoStatefulTickSound`).
                    if m.hover != before && m.hover.is_some() {
                        self.audio.play_menu("Menu_Tick");
                    }
                }
                // `UIScrollbar.DrawSelf`'s drag (`UIScrollbar.cs:109-112`):
                // while the handle is held the view follows the pointer.
                if self.front_scroll_drag.is_some() {
                    self.front_scrollbar_drag();
                }
                // The achievements overlay's twins: the scrollbar drag and
                // the Back panel's `FadedMouseOver` sound-12 edge
                // (`UIAchievementsMenu.cs:150-155`).
                if self.achievements_open {
                    self.achievements_scrollbar_drag();
                    self.achievements_hover_tick();
                }
                // A08-0186: the debug overlays' hover edges tick per frame in
                // `frame/world.rs`'s `in_world_click_cluster` (like the
                // bestiary), not only on `CursorMoved` (`UserInterface.Update`
                // re-evaluates the hovered element every frame).
                // Bug 17: the front-end hover edge — `FadedMouseOver`'s
                // menu tick (`UICharacterSelect.cs:124`, `UIWorldSelect.cs:126`)
                // fires once when the pointer enters an element. W4-g22
                // DOC-SWEEP: only SOUNDING elements tick — the card bodies
                // are colour-only (`front_hit_sounds`' census).
                if self.front.is_some() {
                    let hit = self.front_hit();
                    self.front_hover_tick(hit);
                } else {
                    self.front_hover_hit = None;
                }
                // `EmoteButton.MouseOver`/`MouseOut` (`EmoteButton.cs:77-88`):
                // sound 12 on the cell-enter edge — the same Bug-17 hover
                // cue the front screens fire. The highlight itself is
                // draw-derived (`ui::emotes::draw`'s `card_at`).
                if self.emotes.menu_open && self.menu.is_none() && self.front.is_none() {
                    let (sw, sh) = self.hud_screen_size();
                    let screen = Vec2::new(sw, sh);
                    let pointer = self.hud_pointer();
                    let hit = crate::ui::emotes::card_at_detached(
                        screen,
                        pointer,
                        &self.emotes.groups,
                        self.emotes.scroll,
                        self.emotes.scrollbar_state.detached(),
                    );
                    if hit != self.emotes.hover {
                        if hit.is_some() {
                            self.audio.play_menu("Menu_Tick");
                        }
                        self.emotes.hover = hit;
                    }
                    let panel = crate::ui::emotes::panel_rect(screen, true);
                    // A08-0121: `UIList.Recalculate` -> `SetView`
                    // (`UIList.cs:132-138`, `UIScrollbar.cs:72-78`) re-clamps
                    // the live view every frame; keep the wheel's own field in
                    // sync before the hover/drag/click paths read it.
                    self.clamp_emote_scroll();
                    // `UIEmotesMenu.FadedMouseOver`/`FadedMouseOut`
                    // (`UIEmotesMenu.cs:311-322`): the Back panel plays sound 12
                    // on its hover-enter edge, and the `*0.8` restore sticks
                    // after the first hover-out for the rest of the state.
                    let back_hover = crate::ui::emotes::back_hit(&panel, pointer);
                    if self.emotes.back_hovered && !back_hover {
                        self.emotes.back_faded = true;
                    }
                    let back_edge = crate::ui::elements::GroupOptionButtonState::hover_sound_tick(
                        back_hover,
                        &mut self.emotes.back_hovered,
                    );
                    if back_edge {
                        self.audio.play_menu("Menu_Tick"); // `SoundEngine.PlaySound(12)`
                    }
                    // `UIScrollbar.DrawSelf`'s handle hover (`UIScrollbar.cs:116-121`):
                    // sound 12 on the false→true enter edge; the latch feeds
                    // the handle tint (`:123`).
                    if crate::ui::emotes::scrollbar_attaches(&self.emotes.groups, &panel) {
                        let sb = crate::ui::emotes::scrollbar_rect(&panel);
                        let list = crate::ui::emotes::list_rect(&panel, true);
                        let (hover, edge) = crate::ui::panel::scrollbar_hover_tick(
                            sb,
                            list[3],
                            crate::ui::emotes::list_content_height(&self.emotes.groups),
                            self.emotes.scroll,
                            pointer,
                            self.emotes.scroll_handle_hover,
                        );
                        self.emotes.scroll_handle_hover = hover;
                        if edge {
                            self.audio.play_menu("Menu_Tick"); // `SoundEngine.PlaySound(12)`
                        }
                    } else {
                        self.emotes.scroll_handle_hover = false;
                    }
                } else {
                    self.emotes.hover = None;
                    self.emotes.back_hovered = false;
                    self.emotes.scroll_handle_hover = false;
                }
                // `UIScrollbar.DrawSelf`'s drag (`UIScrollbar.cs:109-112`):
                // while the wheel's handle is held the view follows the
                // pointer — the same latch the front screens use
                // (`front_scrollbar_drag`).
                self.emote_scrollbar_drag();
                // L3-8 — `Mouse3` is only pushed into `PlayerInput.MouseKeys`
                // (`PlayerInput.cs:1445-1449`); the decompiled source has no
                // camera consumer (`grep Mouse3`), so vanilla has no
                // middle-button camera pan (the manage-controls rebind and
                // bound-trigger pass is the MouseInput arm above). The camera
                // stays player-locked; the old drag was a port invention.
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let Some(w) = &self.window else {
            // Startup: `resumed` (the window creation) is still queued — keep
            // the poll so this turn cannot stall the loop before it lands.
            event_loop.set_control_flow(ControlFlow::Poll);
            return;
        };
        // `Main.cs:17228,17236` — `IsFixedTimeStep = ThrottleWhenInactive
        // && !IsActive` / `InactiveSleepTime = (ThrottleWhenInactive ? 20 ms :
        // Zero)`: an unfocused window is throttled to <=50 Hz with the game
        // thread sleeping between frames only while the persisted setting is
        // on (c2077; default true, `Main.cs:2275`/`:4784`).
        if !self.window_focused && self.settings.throttle_when_inactive {
            std::thread::sleep(Duration::from_millis(20));
        }
        if self.bench_frames.is_some() {
            // `TR_BENCH` measures the uncapped render path (the `AutoNoVsync`
            // bypass, `tr-render/src/gpu.rs:106-109`): keep the poll pump.
            event_loop.set_control_flow(ControlFlow::Poll);
            w.request_redraw();
            return;
        }
        // a13-main-01-1 — `Main.EndDraw`'s 1/60 accumulator gate
        // (`Main.cs:63362-63379`): the C# spins until `UpdateTimeAccumulator`
        // reaches `TARGET_FRAME_TIME * 599/600` before presenting. The port's
        // tick gate is the accepted-step clock (`banked_update_step`,
        // `app/frame.rs:42-48`): a refresh with `wall_step < TARGET_FRAME_TIME`
        // returns before every counter (`Main.cs:17282-17288`), so the full
        // `TARGET_FRAME_TIME` is the present deadline. Locating `last_frame` by
        // the banked backlog (`app/frame.rs:905`) leaves an over-budget frame
        // in the past and presents at once, exactly like the C# leftover
        // banked in the accumulator. Waking at the C# 599/600 threshold would
        // re-enter `frame()` below one tick, run nothing and immediately
        // re-request the redraw (a busy spin for the remaining 1/600 tick);
        // the full-tick deadline is the port's deliberate equivalent
        // (c0192). A `WaitUntil` timer replaces the C# busy spin with the
        // identical cadence.
        let due = self.last_frame
            + Duration::from_secs_f32(crate::app::frame::TARGET_FRAME_TIME);
        if Instant::now() >= due {
            w.request_redraw();
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(due));
    }
}

impl App {
    /// The world-side key routes — `Main.UpdateInput`'s keyboard pass as the
    /// port splits it: the `cInv` close chain (Escape by default), the map key
    /// (`Main.cMapFull`, `M`; the style cycle lives in the per-tick
    /// `update_map_style_keys`), the hotbar digits, the debug panel and the
    /// smart-cursor toggle.
    ///
    /// Extracted from `window_event`'s `KeyboardInput` arm (the chat/menu/front
    /// overlays eat the keys first and stay in the event handler, as in
    /// `Main.DoUpdate_HandleChat`) so the chain is reachable headlessly: the
    /// winit `KeyEvent` cannot be built without a live window, but every arm
    /// below is pure `App` state. The method runs on the press only; winit's
    /// auto-repeat `Pressed` events are filtered at the event-loop entry
    /// (`event.repeat`, K8/L3-3), giving the vanilla `release*` machine's
    /// one-action-per-physical-press edge (`Player.cs:25075-25086`).
    /// Is `code` the key bound to `action` (`Main.cUp`..`Main.cMount`,
    /// `Main.cs:67163-67176`)?
    pub(crate) fn is_bound(&self, action: crate::input_map::Action, code: KeyCode) -> bool {
        crate::input_map::is_bound(&self.keybinds, action, code)
    }

    /// Menu/front `Inventory` trigger: `PlayerInput.cs:1506-1510` selects
    /// `CurrentProfile.InputModes[InputMode.KeyboardUI]` while
    /// `Main.gameMenu && !WritingText`; that profile has its own rebindable
    /// `Inventory` row (default Escape, `KB_UI`). `App::is_bound` stays the
    /// gameplay `InputMode.Keyboard` table (in-world + `WritingText`).
    pub(crate) fn is_bound_ui(&self, action: crate::input_map::Action, code: KeyCode) -> bool {
        let trigger = match action {
            crate::input_map::Action::Inventory => "Inventory",
            _ => return self.is_bound(action, code),
        };
        self.ingame_options
            .controls
            .registry
            .current()
            .keys(crate::input_profiles::InputMode::KeyboardUi, trigger)
            .iter()
            .any(|k| crate::input_map::parse_key(k) == Some(code))
    }

    /// Legacy-menu Back (`flag5` = `UILinkPointNavigator.Shortcuts.
    /// BackButtonInUse`, `Main.cs:49785`): the rebindable `Inventory` trigger.
    /// The `KeyboardUI` profile is active while `Main.gameMenu &&
    /// !WritingText` (`PlayerInput.cs:1506-1510`); on the four text-entry
    /// pages (`Menu::editing_text`) `WritingText` clears the pressed-key list
    /// (`:1516-1519`), so the literal Escape remains the Back key there via
    /// `inputTextEscape` (`Main.cs:20357`). The in-world keybinds screen is
    /// `IngameFancyUI` (`Main.gameMenu == false`) and keeps the gameplay
    /// `Keyboard` row. A08-0252.
    pub(crate) fn menu_back(&self, code: KeyCode) -> bool {
        if self.menu.as_ref().is_some_and(|m| m.editing_text()) {
            return code == KeyCode::Escape;
        }
        if self.menu.as_ref().is_some_and(|m| m.in_game_keybinds) {
            return self.is_bound(crate::input_map::Action::Inventory, code);
        }
        self.is_bound_ui(crate::input_map::Action::Inventory, code)
    }

    /// The mouse half of [`Self::is_bound`]: is `button` the row's bind?
    /// `PlayerInput.KeyboardInput` joins `MouseKeys` into the scanned list
    /// (`PlayerInput.cs:1511-1539`), so `Mouse1`-`Mouse5` match a row like a key.
    pub(crate) fn is_bound_mouse(
        &self,
        action: crate::input_map::Action,
        button: winit::event::MouseButton,
    ) -> bool {
        crate::input_map::is_bound_mouse(&self.keybinds, action, button)
    }

    /// The mouse half of [`Self::is_bound_ui`]: the `KeyboardUI` profile's
    /// `Inventory` row matched against `Mouse1`-`Mouse5`
    /// (`PlayerInput.cs:1435-1459`, `:1506-1521`, `:1539`), so a front-end
    /// Back rebound to a mouse button backs out like Escape.
    pub(crate) fn is_bound_ui_mouse(
        &self,
        action: crate::input_map::Action,
        button: winit::event::MouseButton,
    ) -> bool {
        let trigger = match action {
            crate::input_map::Action::Inventory => "Inventory",
            _ => return self.is_bound_mouse(action, button),
        };
        let Some(name) = crate::input_map::mouse_key_name(button) else {
            return false;
        };
        self.ingame_options
            .controls
            .registry
            .current()
            .keys(crate::input_profiles::InputMode::KeyboardUi, trigger)
            .iter()
            .any(|k| k == name)
    }

    /// `UIElement.LeftMouseDown`: the controls subscribed to
    /// `OnLeftMouseDown` activate on the PRESS edge, not the release
    /// `ClickEvent`. The Workshop publish-info form has such controls
    /// (`AWorkshopPublishInfoState.cs:172` Preview, `:396` Publicity, `:428`
    /// Tag, `:216` Disclaimer), and so do the two workshop list screens'
    /// Publish buttons (`UIIconTextButton.LeftMouseDown`, `UIIconTextButton.cs:
    /// 103-107`, A08-0211).
    fn front_press_click(&mut self) {
        let (sw, sh) = self.front_screen_size();
        let screen = Vec2::new(sw, sh);
        let mouse = self.front_pointer();
        // A08-0211 — the Publish buttons of the two workshop list screens are
        // `UIIconTextButton`s: their `LeftMouseDown` plays 12 on the PRESS edge
        // (`UIIconTextButton.cs:103-107`), while the `OnLeftClick` handlers
        // (`PublishButtonClick_Import*`, `UIWorkshopPublish*ListItem.cs`)
        // play nothing. The body double-click (`OnLeftDoubleClick`) hits
        // `PART_BODY`/`PART_ICON`, never `PART_ACTION`, so it stays silent.
        let publish_button_pressed = match self.front.as_ref() {
            Some(crate::app::flow::FrontScreen::WorkshopPublishPacks(state)) => {
                use crate::ui::workshop_publish;
                let rows = state.rows().len();
                let l = workshop_publish::list_layout(screen, rows, 82.0);
                let lookups = &self.lookups;
                workshop_publish::hit_element(
                    &l,
                    lookups,
                    "UI.WorkshopSelectResourcePackToPublishMenuTitle",
                    rows,
                    82.0,
                    state.scroll,
                    |rr, i| workshop_publish::pack_action_rect(lookups, rr, i),
                    |rr, i| workshop_publish::pack_icon_rect(lookups, rr, i),
                    mouse,
                )
            }
            Some(crate::app::flow::FrontScreen::WorkshopPublishWorlds(state)) => {
                use crate::ui::workshop_publish;
                let rows = state.worlds.len();
                let l = workshop_publish::list_layout(screen, rows, 82.0);
                let lookups = &self.lookups;
                workshop_publish::hit_element(
                    &l,
                    lookups,
                    "UI.WorkshopSelectWorldToPublishMenuTitle",
                    rows,
                    82.0,
                    state.scroll,
                    |rr, i| workshop_publish::world_action_rect(lookups, rr, i),
                    |rr, i| workshop_publish::world_icon_rect(lookups, rr, i),
                    mouse,
                )
            }
            _ => None,
        };
        if publish_button_pressed.is_some_and(|id| {
            id >= crate::ui::workshop_publish::ROW_BASE
                && (id - crate::ui::workshop_publish::ROW_BASE)
                    % crate::ui::workshop_publish::ROW_PARTS
                    == crate::ui::workshop_publish::PART_ACTION
        }) {
            self.audio.play_menu("Menu_Tick");
            return;
        }
        let click = match self.front.as_ref() {
            Some(crate::app::flow::FrontScreen::WorkshopPublishInfo { state, .. }) => {
                let tag_count = state.tags.len();
                let l = crate::ui::workshop_publish_info::form_layout(screen, tag_count);
                crate::ui::workshop_publish_info::click_at(&l, tag_count, state.scroll, mouse)
            }
            _ => return,
        };
        match click {
            Some(crate::ui::workshop_publish_info::FormClick::Preview) => {
                // `Click_SetPreviewImage` (`:206-210`): sound 10.
                self.audio.play_menu("Menu_Open");
                if let Some(crate::app::flow::FrontScreen::WorkshopPublishInfo { state, .. }) =
                    self.front.as_mut()
                {
                    state.set_preview_image(None, None);
                }
            }
            Some(crate::ui::workshop_publish_info::FormClick::Publicity(i)) => {
                // `GroupOptionButton.LeftMouseDown` (`GroupOptionButton.cs:255`):
                // sound 12, then `ClickPublicityOption` (`:485-494`).
                self.audio.play_menu("Menu_Tick");
                if let Some(crate::app::flow::FrontScreen::WorkshopPublishInfo { state, .. }) =
                    self.front.as_mut()
                {
                    state.click_publicity(
                        crate::ui::workshop_publish_info::PUBLICITY_OPTIONS[i].0,
                    );
                }
            }
            Some(crate::ui::workshop_publish_info::FormClick::Tag(i)) => {
                // `ClickTagOption` (`:478-483`), 12 from the press.
                self.audio.play_menu("Menu_Tick");
                if let Some(crate::app::flow::FrontScreen::WorkshopPublishInfo { state, .. }) =
                    self.front.as_mut()
                {
                    state.click_tag(i);
                }
            }
            Some(crate::ui::workshop_publish_info::FormClick::Disclaimer) => {
                // The Steam terms page is the excluded Steam half; the
                // group button's own `LeftMouseDown` 12 (`:216`) still plays.
                self.audio.play_menu("Menu_Tick");
            }
            _ => {}
        }
    }

    /// `KeyStatus["ToggleCreativeMenu"]`'s keyboard row (`PlayerInput.cs:2087`,
    /// default `"C"`). The trigger is outside the port's 14-row live
    /// `Action` table, but the manage-controls screen owns its profile entry
    /// (`input_profiles`), so read that row instead of hard-wiring the key.
    fn creative_menu_bound(&self, code: KeyCode) -> bool {
        self.profile_row_bound("ToggleCreativeMenu", code)
    }

    /// Is `code` a key of the live Keyboard profile row `row`
    /// (`PlayerInput.CurrentProfile.InputModes[InputMode.Keyboard].KeyStatus`)?
    /// Covers the rows outside the 14-action `Action` table: the loadout rows
    /// (`Loadout1`..`Loadout3`, `NextLoadout`, `PreviousLoadout`),
    /// `ToggleCreativeMenu`, the hotbar rows.
    fn profile_row_bound(&self, row: &str, code: KeyCode) -> bool {
        self.ingame_options
            .controls
            .registry
            .current()
            .keys(crate::input_profiles::InputMode::Keyboard, row)
            .iter()
            .any(|k| crate::input_map::parse_key(k) == Some(code))
    }

    /// The mouse half of [`Self::profile_row_bound`]: `PlayerInput.KeyboardInput`
    /// joins `MouseKeys` (`Mouse1`-`Mouse5`) into the `Processkey` scan
    /// (`PlayerInput.cs:1511-1539`), so a row rebound to a mouse button fires
    /// like a keyboard key (c2112/c2118).
    fn profile_row_bound_mouse(&self, row: &str, button: MouseButton) -> bool {
        crate::input_map::mouse_key_name(button).is_some_and(|name| {
            self.ingame_options
                .controls
                .registry
                .current()
                .keys(crate::input_profiles::InputMode::Keyboard, row)
                .iter()
                .any(|k| k.as_str() == name)
        })
    }

    /// `PlayerInput.CheckRebindingProcessKeyboard` writes the live
    /// `PlayerInput.CurrentProfile.KeyStatus` (`PlayerInput.cs:1646-1652`);
    /// the port's live tables are `settings.keybinds` + `App.keybinds` and
    /// `settings.map_binds` + `App.map_binds`, so push the Manage Controls
    /// gameplay AND map rows back after every accepted bind (W4-d86 wiring
    /// tail + the a11 map-group half).
    pub(crate) fn sync_controls_binds(&mut self) {
        let changed = self
            .ingame_options
            .controls
            .sync_action_binds(&mut self.settings.keybinds);
        if changed {
            self.keybinds = self.settings.keybinds.clone();
        }
        // The map group's six rows (`UIManageControls.cs:293`, `MAP_BINDS`)
        // write the same `PlayerInput.CurrentProfile.KeyStatus` the gameplay
        // map read consults (`PlayerInput.cs:1673` write / `:1539` read), so
        // push the rebound row into the live `settings.map_binds` too.
        if self
            .ingame_options
            .controls
            .sync_map_binds(&mut self.settings.map_binds)
        {
            self.map_binds = self.settings.map_binds.clone();
        }
    }

    /// Is `code` the key bound to a fullscreen-map row (`Main.cMapStyle`..
    /// `Main.cMapAlphaDown`, `Main.cs:67190-67195`)?
    pub(crate) fn is_map_bound(&self, action: crate::input_map::MapAction, code: KeyCode) -> bool {
        self.map_binds[action.index()].as_str() == crate::input_map::key_name(code)
    }

    /// The front-end key-up half: the C# `UsedMovementKey` latch
    /// (`TriggersSet.cs:13`, `KeyConfiguration.cs:41-44`;
    /// `UILinkPointNavigator.cs:394-417`) is sticky — `TriggersSet.Reset`
    /// (`:741-748`) clears only `KeyStatus`, so a movement-key release clears
    /// nothing and the loading screen's cursor chase stays armed (c2152/c2154).
    pub(crate) fn front_release_key(&mut self, _code: KeyCode) {}

    /// `PlayerInput.MouseInput`'s clear (`PlayerInput.cs:1424-1431`,
    /// `:1435-1464`): mouse motion or any pressed mouse button sets `flag`,
    /// which sets `InputMode.Mouse` and clears the sticky
    /// `Triggers.Current.UsedMovementKey` latch (c2152/c2154).
    pub(crate) fn clear_world_load_movement_latch(&mut self) {
        if let Some(crate::app::flow::FrontScreen::WorldLoad(state)) = self.front.as_mut() {
            state.clear_used_movement_key();
        }
    }

    /// The legacy menu's logical pointer: `PlayerInput.SetZoom_UI`
    /// (`PlayerInput.cs:2544-2552`) divides the physical mouse by the menu's
    /// `UIScale` (`Main.PreDrawMenu`, `Main.cs:52283-52294`). The rows' hit
    /// boxes are logical (`ui::uistate::menu_ui_scale`).
    /// `Main.PreDrawMenu`'s logical grid for the whole front end, the legacy
    /// menu **and** the 888 `ui` screens (`Main.cs:52283-52296`): every
    /// `gameMenu` draw runs through `Main.UIScaleMatrix` and `SetZoom_UI`.
    pub(crate) fn front_ui_scale(&self) -> f32 {
        if self.menu.is_some() || self.front.is_some() {
            let (w, h) = self.screen_size();
            crate::ui::uistate::front_grid(w, h).2
        } else {
            1.0
        }
    }

    /// The logical front-end screen (`Main.screenWidth/Height` after
    /// `PlayerInput.SetZoom_UI`).
    pub(crate) fn front_screen_size(&self) -> (f32, f32) {
        if !(self.menu.is_some() || self.front.is_some()) {
            return self.screen_size();
        }
        let (w, h) = self.screen_size();
        let (lw, lh, _) = crate::ui::uistate::front_grid(w, h);
        // `PlayerInput.SetZoom_Scaled` (`PlayerInput.cs:2550-2551`):
        // `Main.screenWidth/Height = (int)(_originalScreen*scale)` — truncate
        // toward zero (the C# `(int)` cast).
        (lw.trunc(), lh.trunc())
    }

    /// The logical front-end pointer (`PlayerInput.SetZoom_UI`'s
    /// `_originalMouse * (1 / UIScale)`).
    pub(crate) fn front_pointer(&self) -> Vec2 {
        // `PlayerInput.SetZoom_Scaled` (`PlayerInput.cs:2546-2549`) scales
        // `_originalMouse`, an `int` field (`PlayerInput.cs:318-320`), so the
        // source coordinate is truncated BEFORE the scaling — a
        // fractional-DPI winit cursor (x=100.9, scale=1/1.2 → 84) otherwise
        // crosses the next integer the C# never reaches.
        let src = Vec2::new(self.mouse_pos.x.trunc(), self.mouse_pos.y.trunc());
        // `TR_MOUSE` is documented as the logical pointer pin.
        if crate::env::mouse_pin().is_some() {
            src
        } else {
            scaled_front_pointer(src, self.front_ui_scale())
        }
    }

    pub(crate) fn menu_pointer(&self) -> Vec2 {
        self.front_pointer()
    }

    /// `PlayerInput.WritingText` inside the game menu (`PlayerInput.cs:1506-
    /// 1510`: `if (Main.gameMenu && !WritingText) keyConfiguration =
    /// InputModes[InputMode.KeyboardUI]`): the 888 virtual keyboard
    /// (`UIVirtualKeyboard.cs:823`/`:932`) and the legacy input pages
    /// (`Main.cs:49892`/`:50015`/`:52112` run `GetInputText` with
    /// `WritingText = true`; the connecting overlay branch `:49948-49985` does
    /// not) keep the Keyboard profile, so Space stays text instead of
    /// `MouseLeft`.
    pub(crate) fn menu_front_writing_text(&self) -> bool {
        if let Some(front) = self.front.as_ref() {
            return matches!(front, crate::app::flow::FrontScreen::Keyboard(_));
        }
        self.menu.as_ref().is_some_and(|m| {
            !m.connecting
                && matches!(
                    m.page,
                    crate::menu::Page::JoinIp
                        | crate::menu::Page::JoinPort
                        | crate::menu::Page::HostPassword
                        | crate::menu::Page::JoinPassword
                )
        })
    }

    /// `KeyboardUI`'s `KeyStatus["MouseLeft"] = ["Mouse1", "Space"]`
    /// (`PlayerInput.cs:2128-2130`) selected while `Main.gameMenu &&
    /// !WritingText` (`:1506-1510`): Space is the left click on the legacy
    /// menu and the 888 front screens. The bind-capture page
    /// (`Menu::set_key`, `Main.cs:50569-50576`) receives the raw key first
    /// (`CheckRebindingProcessKeyboard`, `PlayerInput.cs:1532`), so it is
    /// excluded.
    fn space_is_mouse_left(&self) -> bool {
        if self.menu.is_none() && self.front.is_none() {
            return false;
        }
        if self.menu.as_ref().is_some_and(|m| m.in_game_keybinds) {
            // The in-game Manage Controls menu is `IngameFancyUI`
            // (`Main.gameMenu == false`): the Keyboard profile keeps Space as
            // Jump, never MouseLeft.
            return false;
        }
        if self.menu_front_writing_text() {
            return false;
        }
        !self.menu.as_ref().is_some_and(|m| m.set_key.is_some())
    }

    /// `PlayerInput.CheckRebindingProcessKeyboard` (`PlayerInput.cs:1655-1674`)
    /// for the five `MouseKeys` names (`:1435-1459`, joined into the keyboard
    /// scan at `:1521`): while a manage-controls row listens, the pressed
    /// button's XNA name (`Mouse1`-`Mouse5`) is the bind, the accepted-input
    /// tick 12 plays and the profile rows are pushed live. Returns true when
    /// the press was consumed by the capture.
    fn bind_listening_mouse(&mut self, button: MouseButton) -> bool {
        if self.ingame_options.open
            && self.ingame_options.controls_open
            && self.ingame_options.controls.listening.is_some()
        {
            if let Some(name) = crate::input_map::mouse_key_name(button) {
                // `PlayerInput.cs:1662`/`:1680`: only a Keyboard/KeyboardUI
                // listener accepts the input; a gamepad-mode listener returns
                // false so the click still reaches the normal menu/world routes
                // (c2045).
                if self.ingame_options.controls.bind_key(name) {
                    // `PlayerInput.cs:1645`/`:1663` (MouseKeys arm):
                    // `SoundEngine.PlaySound(12)` on the accepted input.
                    self.audio.play_menu("Menu_Tick");
                    self.sync_controls_binds();
                    return true;
                }
                // A08-0340 / `PlayerInput.cs:1698`: a mode mismatch still ran
                // `FixDerpedRebinds`; push any Keyboard trio repair live.
                self.sync_controls_binds();
            }
        }
        false
    }

    /// The menu/front halves of `WindowEvent::MouseInput`'s left button, shared
    /// with the `KeyboardUI` Space -> MouseLeft mapping (`PlayerInput.cs:
    /// 2128-2130`, `:1506-1510`; `Main.mouseLeft = Triggers.Current.MouseLeft`,
    /// `:906`). Returns true when the legacy menu or a front screen owned the
    /// input.
    fn menu_front_mouse_left(&mut self, pressed: bool, event_loop: &ActiveEventLoop) -> bool {
        // The flag belongs to whichever side owns the input;
        // while a legacy page is live the 888 side is closed,
        // so a release here must not leak a stale `true` into
        // a restored front screen.
        if self.menu.is_some() {
            self.front_mouse_down = false;
        }
        if self.menu.is_some() {
            // `Main.mouseLeft` (`Main.cs:51101`): the value
            // bars drag off this flag (`Main.cs:51533-51576`),
            // held between the press and release events.
            if let Some(m) = self.menu.as_mut() {
                m.mouse_down = pressed;
            }
            if !pressed {
                // `UIScrollbar.LeftMouseUp` — the achievements
                // bar's drag latch clears on release in the
                // menu arm too (the world arm's twin below).
                self.achievements_scroll_drag = None;
                self.debug_commands_scroll_drag = None;
                self.debug_loadouts_scroll_drag = None;
                // The manage-controls panel's scrollbar/slider drag latches
                // (the world arm's twin).
                self.ingame_options.controls.release_drag();
                // A08-0034/A08-0035 — the debug overlays' `OnLeftClick` arms
                // fire on the release (`UserInterface.cs:247-255`); the world
                // arm's `ui_left_release` is set in the MouseInput handler,
                // which this menu branch bypasses.
                if self.debug_commands_open {
                    self.ui_left_release = true;
                    self.handle_debug_commands_clicks();
                    self.ui_left_release = false;
                }
                if self.debug_loadouts_open {
                    self.ui_left_release = true;
                    self.handle_debug_loadouts_clicks();
                    self.ui_left_release = false;
                }
                // A08-0192 — the achievements overlay's `OnLeftClick` arms
                // (`GoBackClick`/`FilterList`) also fire on the release
                // (`UserInterface.cs:247-255`) while the legacy menu is live.
                if self.achievements_open {
                    self.ui_left_release = true;
                    self.handle_achievements_clicks();
                    self.ui_left_release = false;
                }
            }
            if pressed {
                // `UIManageControls` opened from the Controls page (`Main.cs:
                // 52035-52036`, menuMode 888, AUDIT 4 c6732) owns the press
                // (`UserInterface.HandleClick` → `UIState.Click`); its Back
                // closes the panel back to menuMode 1127.
                if self.ingame_options.open && self.ingame_options.controls_open {
                    self.ui_left_press = true;
                    let (screen, pointer) = self.interface_space();
                    let _ = crate::ui::ingame_options::click(self, screen, pointer);
                    return true;
                }
                // `UIAchievementsMenu` rides over the legacy menu
                // (`Main.MenuUI.SetState`), so its Back and filter
                // toggles take the press first (M6-ACH-2).
                if pressed && self.achievements_open {
                    self.ui_left_press = true;
                    self.handle_achievements_clicks();
                    return true;
                }
                if pressed && self.debug_commands_open {
                    self.ui_left_press = true;
                    self.handle_debug_commands_clicks();
                    return true;
                }
                if pressed && self.debug_loadouts_open {
                    self.ui_left_press = true;
                    self.handle_debug_loadouts_clicks();
                    return true;
                }
                // `IssueReportsIndicator.Draw`'s click arm
                // (`IssueReportsIndicator.cs:64-68`): the
                // menu-tail button draws over the rows
                // (`Main.cs:51886`), so its hover takes the
                // press first — `OpenReportsMenu` + `Hide`.
                if pressed && self.issue_indicator_click() {
                    return true;
                }
                let menu_pointer = self.menu_pointer();
                let action = {
                    let m = self.menu.as_mut().unwrap();
                    m.update_hover(menu_pointer);
                    m.click()
                };
                // W4-g22 — the per-site cue the activation
                // queued (`Main.DrawMenu`'s inline plays:
                // 10 forward / 11 Back / 12 toggles, the
                // g22 window `Main.cs:48489-49727`). The
                // old blanket `Menu_Tick` on every non-None
                // action is gone — the C# never plays a
                // uniform tick (the Quit row `:48975-48978`
                // is silent). The hover tick above stays:
                // it is `DoStatefulTickSound` (`:3244`/
                // `:3256`), g21's site.
                if let Some(cue) = self.menu.as_mut().unwrap().take_cue() {
                    self.audio.play_menu(cue);
                }
                self.apply_menu_action(action, event_loop);
            }
            return true;
        }
        if self.front.is_some() {
            // The indicator draws over the 888 screens too
            // (`DrawMenu`'s tail, `Main.cs:51886` — after
            // `MenuUI.Draw` at `:51063`), so its hover takes
            // the press before the card table.
            if pressed && self.issue_indicator_click() {
                return true;
            }
            // The 888 screens are click-driven: the press
            // routes through the card-hit table (`Main.
            // MouseUI`'s click while `MenuUI` is live). The
            // held flag rides along for the creation screen's
            // HSL drags (`Main.mouseLeft`, `Main.cs:51101`).
            self.front_mouse_down = pressed;
            if !pressed {
                // `UIScrollbar.LeftMouseUp` (`UIScrollbar.cs:145-149`):
                // the drag latch clears on release.
                self.front_scroll_drag = None;
            }
            // `UIScrollbar.LeftMouseDown` (`UIScrollbar.cs:126-143`):
            // a press on the attached bar grabs the handle or
            // jumps the track — `evt.Target == this` keeps it
            // off the cards, so no click table runs.
            if pressed && !self.pointer.clicks_disabled() && self.front_scrollbar_press() {
                return true;
            }
            // `UserInterface.HandleClick` (`:230-255`)'s front
            // path: the machine owns the press/release →
            // click/`DoubleClick` edges. The single-click
            // activation waits for the **release** `ClickEvent`
            // (the C# `ClickEvent` at `:243-250`, produced only
            // when `lastDown.ContainsPoint(MousePosition)`);
            // the double-click still fires on the press, where
            // the C# raises `DoubleClickEvent` (`:236-240`).
            let now = self.anim_time as f64 * 1000.0;
            // The element under the pointer — the framework's
            // `GetElementAt` (`UIElement.cs:324-352`), the id
            // the machine's `LastClicked` compares.
            let hit = self.front_hit();
            if pressed {
                // `IngameFancyUI.Draw`'s `GUIChatDraw` arm
                // (`:212-215`): the sign dialog keeps drawing
                // (and clicking — `DrawButtons`' inline
                // `mouseLeft && mouseLeftRelease`,
                // `NPCChatPanel.cs:150-154`) while the ctx-1
                // keyboard is up. The dialog's Save/Close
                // take the press before the keyboard's own
                // click table (the rects never overlap —
                // the dialog sits at y≈100, the keys at
                // y≈270+). W4-f22.
                if self.sign_editing() {
                    self.ui_left_press = true;
                    self.handle_npc_chat_clicks();
                    let consumed = !self.ui_left_press;
                    self.ui_left_press = false;
                    if consumed {
                        return true;
                    }
                }
                if !self.pointer.clicks_disabled() {
                    let rect = self.front_press_rect(hit);
                    self.pointer_event = self.pointer.press_at(
                        now,
                        crate::ui::pointer::PointerButton::Left,
                        hit,
                        rect,
                    );
                    // `UserInterface.HandleClick`'s press arm (`:236-239`):
                    // `MouseDownEvent` fires before `DoubleClickEvent`;
                    // `OnLeftMouseDown` controls (publish-info
                    // Preview/Publicity/Tag/Disclaimer) activate here (c1173).
                    self.front_press_click();
                }
                // The C# raises `MouseDown` **and**
                // `DoubleClick` on the second press
                // (`:234-240`). Only cards subscribe
                // `OnLeftDoubleClick` (`UICharacterListItem.cs:68-69`,
                // `UIWorldListItem.cs:68-69`), so only the card screens turn
                // the `DoubleClick` press into a click-table action; on every
                // other screen it is a plain `MouseDownEvent` (c1151).
                // Press-driven screens (`OnLeftMouseDown`) run their click
                // table on every press edge (c1153).
                let press_activated = front_activates_on_press(self.front.as_ref());
                match self.pointer_event {
                    Some(crate::ui::pointer::PointerEvent::DoubleClick)
                        if press_activated
                            || front_has_double_click_cards(self.front.as_ref()) =>
                    {
                        self.handle_front_click();
                    }
                    Some(crate::ui::pointer::PointerEvent::Down) if press_activated => {
                        self.handle_front_click();
                    }
                    _ => {}
                }
            } else if self.pointer.clicks_disabled() {
                // `UserInterface.Update` gates both `HandleClick` calls —
                // press AND release — behind the 200 ms lockout
                // (`UserInterface.cs:207-208`, `:218-222`), so the release
                // feed is skipped while disabled.
                self.pointer_event = None;
            } else {
                // `lastDown.ContainsPoint(this.MousePosition)`
                // (`UserInterface.cs:246-255`) against the pressed element's
                // live rect; `hit` is the legacy fallback for a press that
                // carried no rect. C# raises `ClickEvent(lastDown)` on the
                // release after a `DoubleClick` press too (`:236-255`: the
                // press keeps `LastDown` set and the `:247` arm runs either
                // way) — there is no comparison against the element currently
                // under the cursor or the pressed id (c0189/c2157).
                let mouse = self.front_pointer();
                // `lastDown.ContainsPoint(this.MousePosition)`
                // (`UserInterface.cs:246`) reads the LIVE
                // `UIElement._dimensions`, so resolve the pressed
                // element's current rect here instead of testing the
                // press-time capture (a12-s03-4).
                let pressed_id = self
                    .pointer
                    .last_down(crate::ui::pointer::PointerButton::Left);
                let live_rect = self.front_press_rect(pressed_id);
                self.pointer_event = self.pointer.release_at_live(
                    now,
                    crate::ui::pointer::PointerButton::Left,
                    mouse,
                    hit,
                    live_rect,
                );
                // Press-driven screens have no `ClickEvent` subscriber in
                // C# (`OnLeftMouseDown` only) except the Advanced tab's
                // secret-seeds cell (`OnLeftClick`, A08-0210): the release
                // never re-runs the press table, but a release Click over the
                // pressed cell still reaches `release_click`.
                if front_release_should_click(self.pointer_event) {
                    if !front_activates_on_press(self.front.as_ref()) {
                        self.handle_front_click();
                    } else {
                        self.handle_front_release_click();
                    }
                }
            }
            return true;
        }
        false
    }

    /// The space the active interface layout lives in: the front grid +
    /// `front_pointer` on the menu/front screens, the `SetZoom_UI` HUD grid +
    /// `hud_pointer` in world. Used by interfaces that draw in both regimes
    /// (the achievements overlay: `DrawMenu` on the front, `IngameFancyUI` in
    /// world — both under `UIScaleMatrix`, `Main.cs:52295`/`:62403`).
    pub(crate) fn interface_space(&self) -> (Vec2, Vec2) {
        if self.menu.is_some() || self.front.is_some() {
            let (w, h) = self.front_screen_size();
            (Vec2::new(w, h), self.front_pointer())
        } else {
            let (w, h) = self.hud_screen_size();
            (Vec2::new(w, h), self.hud_pointer())
        }
    }

    /// Re-anchor the swapchain to the window's live client rect. The front-end
    /// layout root is `ui::state_root::root_rect([0, 0, screen])` with
    /// `screen = App::screen_size()` = `Gpu.config` (`world_sim::camera`),
    /// mirroring `UserInterface.GetDimensions()`'s
    /// `PlayerInput.OriginalScreenSize` (`UserInterface.cs:332-336`) and
    /// `Main.SetResolution`'s `screenWidth/Height` write
    /// (`Main.cs:68237-68240`). `WindowEvent::Resized` and
    /// `ScaleFactorChanged` both route here so the layout never resolves
    /// against a stale height.
    ///
    /// Fullscreen follows the vanilla internal-resolution rule
    /// (`Main.SetDisplayMode`'s `PreferredBackBufferWidth/Height = width/height`
    /// with `IsFullScreen` unchanged, `Main.cs:68117-68281`): the renderer's
    /// logical screen is the chosen `DisplayWidth/Height` while the swapchain
    /// stays at the client extent, so the sprite shader's NDC maps the internal
    /// grid onto the monitor (the presentation stretch). Windowed keeps the live
    /// client rect (the window itself is resized by `set_resolution`).
    pub(crate) fn sync_surface_size(&mut self) {
        let Some(window) = self.window.as_ref() else {
            return;
        };
        let size = window.inner_size();
        // A minimized window reports 0×0; keep the last surface until it is
        // restored (`Resized`/`RedrawRequested` re-anchor then).
        if size.width == 0 || size.height == 0 {
            return;
        }
        // The C# borderless form is a windowed decoration-free window at the
        // monitor bounds (`SetDisplayModeAsBorderless`, `Main.cs:53717-53727`,
        // `IsFullScreen == false`); only the persisted `Fullscreen`/forced arm
        // carries winit's `Fullscreen::Borderless` state and stretches the
        // chosen internal resolution (`SetDisplayMode`'s `IsFullScreen`
        // branch, `Main.cs:68117-68281`). Borderless sizes its backbuffer to
        // the monitor (proportional cap, `Main.cs:68139`).
        let fullscreen = window.fullscreen().is_some();
        let exclusive_fullscreen = exclusive_fullscreen_state(
            fullscreen,
            self.settings.fullscreen,
            force_fullscreen(),
        );
        // The pending resolution is the persisted `DisplayWidth/Height`
        // (`Main.SetResolution`, `Main.cs:68112-68114`), which survives the
        // `App::new` reset a world swap performs — unlike the menu-local
        // `DisplayState` snapshot.
        // a13-151: `Main.LoadContent_TryEnteringHiDef` (`Main.cs:11112-11130`):
        // `_selectedGraphicsProfile` starts at Reach (`:1929`; static
        // `maxScreenW/H = 1920x1200`, `:764-766`) and is raised to HiDef
        // (`maxScreenW/H = 4096x4096`, `:3921-3923`) only when `Support4K`,
        // the adapter supports HiDef and the monitor exceeds
        // `MaxWorldViewSize` (`:11117-11125`). The port has no XNA/FNA switch;
        // a wgpu adapter whose 2D texture limit reaches 4096 stands in for
        // `IsProfileSupported(HiDef)`.
        // A09-0230 — `GraphicsAdapter.DefaultAdapter.CurrentDisplayMode`
        // (`Main.cs:11118`) is the primary display, not the monitor the
        // window currently sits on (same source as `ingame_options::
        // max_screen_size`).
        let adapter_supports_hidef = self
            .gpu
            .as_ref()
            .is_some_and(|g| g.adapter.limits().max_texture_dimension_2d >= 4096);
        let maximized = window.is_maximized();
        // C0197 — `RedrawRequested` calls this every frame as a guard; reuse
        // the last target while the window state and display settings are
        // unchanged instead of re-enumerating monitors and re-deriving it.
        let cache_key = SurfaceCacheKey {
            window: Arc::as_ptr(window) as usize,
            width: size.width,
            height: size.height,
            fullscreen,
            exclusive: exclusive_fullscreen,
            maximized,
            borderless: self.settings.window_borderless,
            support_4k: self.settings.support_4k(),
            display_width: self.settings.display_width,
            display_height: self.settings.display_height,
            hidef: adapter_supports_hidef,
        };
        let target = if let Some((w, h)) = surface_cache_get(cache_key) {
            PhysicalSize::new(w, h)
        } else {
            let monitor = window
                .primary_monitor()
                .or_else(|| window.current_monitor())
                .map(|m| {
                    let s = m.size();
                    (s.width, s.height)
                })
                .unwrap_or((0, 0));
            let max_screen = selected_graphics_profile(
                self.settings.support_4k(),
                adapter_supports_hidef,
                monitor,
            )
            .max_screen();
            // `Main.SetDisplayMode` (`Main.cs:68160-68171`): BOTH axes are masked
            // even (`width &= 0x7FFFFFFE`, `height &= 0x7FFFFFFE`) around the max
            // clamp (`maxScreenW/H`), the proportional over-cap pre-clamp and the
            // min floor. L3-17.
            let internal = clamped_display_size(
                self.settings.display_width,
                self.settings.display_height,
                max_screen,
            );
            // c2028 — `Main.SetDisplayMode` (`Main.cs:68139-68171` vs `:68200-68201`):
            // a decorated MAXIMIZED window enters the proportional arm with the
            // saved `DisplayWidth/Height` read by `LoadSettings` (`Main.cs:4572-4583`),
            // not the live client rect — the form is maximized separately
            // (`:4561-4565`) and `SetDisplayModeAsBorderless` is a no-op when
            // `screenBorderless` is false. Borderless and plain windowed keep the
            // client rect.
            let maximized_decorated = maximized
                && !self.settings.window_borderless
                && !exclusive_fullscreen;
            let proportional = fullscreen
                || maximized
                || self.settings.window_borderless;
            let source = if maximized_decorated {
                PhysicalSize::new(internal.0, internal.1)
            } else {
                size
            };
            let target = surface_size_for(
                exclusive_fullscreen,
                internal,
                source,
                // The proportional over-cap clamp belongs to the
                // borderless/maximized/fullscreen arm (`Main.cs:68139`,
                // `:68160-68171`); a plain resizable window uses per-axis
                // `Math.Min` (`:68200`). The borderless form is a windowed
                // borderless window in the port (no winit fullscreen state), so
                // `screenBorderless` (`settings.window_borderless`) selects this
                // arm directly.
                proportional,
                max_screen,
            );
            surface_cache_put(cache_key, (target.width, target.height));
            target
        };
        let Some(gpu) = self.gpu.as_mut() else {
            return;
        };
        // The swapchain itself is always the window client rect; the renderer's
        // logical screen (`Gpu.config`, every layout and the sprite shader's
        // `Globals::screen`) is the chosen internal resolution while
        // fullscreen. NDC maps that grid onto the full viewport, which is the
        // vanilla `PreferredBackBufferWidth/Height` stretch. Decoupling the two
        // keeps the Vulkan swapchain on its required currentExtent.
        if gpu.size != size {
            gpu.resize(size);
        }
        // A06-0090 / `Main.SetDisplayMode` (`Main.cs:68230-68265`): when the
        // display size/shape actually changes, C# finishes with
        // `Lighting.Initialize()` (`Lighting.cs:89-98`) -> `NewEngine.Rebuild()`
        // (`LightingEngine.cs:240-247`): the processed areas are emptied, the
        // 4-state cycle restarts at MinimapUpdate and both light maps are
        // replaced (fresh default water-decay slots / blur RNG).
        let resolution_changed =
            gpu.config.width != target.width || gpu.config.height != target.height;
        gpu.config.width = target.width;
        gpu.config.height = target.height;
        if resolution_changed {
            self.light.rebuild();
        }
    }

    /// `Player.cs:25190-25197`: `Main.mapFullscreenScale *= 1 + (delta/120) *
    /// 0.3` while the fullscreen map is open, clamped by the draw's
    /// `map_scale_clamp` (`Main.cs:55387-55395`). `notches` is the wheel's
    /// line delta (one notch = 1), the port's `ScrollWheelDelta / 120`.
    pub(crate) fn map_wheel_zoom(&mut self, notches: f32) {
        let (sw, _) = self.screen_size();
        if let Some(m) = self.map.as_mut() {
            m.scale = map::map_scale_clamp(
                sw,
                self.world.width,
                map::map_wheel_scale(m.scale, notches * 120.0),
            );
        }
    }

    /// c2081 — the per-update half of the fullscreen-map wheel zoom
    /// (`Player.cs:25369-25377`): `PlayerInput.ScrollWheelDelta` is the sum of
    /// the raw 120-unit detents since the last update
    /// (`PlayerInput.cs:877-902`, `:1419`), consumed once by `Player.Update`.
    /// Apply the queued sum with a single multiplier and clear it whatever the
    /// map state, so nothing accumulates while the map is closed.
    pub(crate) fn flush_map_wheel_zoom(&mut self) {
        let pending = std::mem::take(&mut self.map_wheel_pending);
        if pending != 0.0 && self.map.as_ref().is_some_and(|m| m.open) {
            self.map_wheel_zoom(pending / crate::ui::char_select::WHEEL_STEP);
        }
    }

    /// A09-0229 — the per-update half of the hotbar wheel arm
    /// (`Player.cs:32085-32090`, `:25384-25391`): `Select` runs once per
    /// `Player.Update` from the summed `PlayerInput.ScrollWheelDelta`
    /// (`PlayerInput.cs:902`). The queued frame total flushes here as ONE
    /// selection (one sound 12, one AFK reset); a closed gate
    /// (`hotbar_wheel_allowed`) consumes the queue without selecting.
    pub(crate) fn flush_hotbar_wheel(&mut self) {
        let pending = std::mem::take(&mut self.hotbar_wheel_pending);
        if pending != 0 {
            self.apply_hotbar_wheel(pending);
        }
    }

    /// S1-P-i54 + W4-g53 doc-sweep — the hotbar wheel arm's gate:
    /// `Player.cs:25203-25212` routes the wheel to `HandleHotbarControls`
    /// only with the inventory closed (and no map/capture/hair window — the
    /// caller's branches), and `:31788-31791` gates the wheel delta itself
    /// on `!Main.inFancyUI && !Main.ingameOptionsWindow`. The port's fancy
    /// states are the bestiary/emotes overlays (the achievements overlay
    /// consumes the wheel earlier in the handler) and the options window.
    pub(crate) fn hotbar_wheel_allowed(&self) -> bool {
        self.menu.is_none()
            && self.front.is_none()
            && !self.inventory_open
            && !self.bestiary_open
            && !self.emotes.menu_open
            && !self.ingame_options.open
    }

    /// S1-P-i54 — one wheel event's raw 120-unit delta and integer notch step
    /// (`PlayerInput.ScrollWheelDelta`, `PlayerInput.cs:898-902`; c2058: a lone
    /// fractional winit delta is 0, never `round()`ed up, and the per-frame sum
    /// truncates once with the C# division `Player.cs:32085` `/-120`,
    /// `:25371` `/120`). Wheel-UP (`y > 0`) is a positive step, which the
    /// hotbar arm turns into `hotbar - step` (`num += ScrollWheelDelta / -120`).
    pub(crate) fn world_wheel_step(&mut self, delta: MouseScrollDelta) -> i32 {
        let raw = match delta {
            MouseScrollDelta::LineDelta(_, y) => y * crate::ui::char_select::WHEEL_STEP,
            MouseScrollDelta::PixelDelta(p) => {
                p.y as f32 / 60.0 * crate::ui::char_select::WHEEL_STEP
            }
        };
        // c2081 — the fullscreen-map zoom's per-update `ScrollWheelDelta` sum.
        self.map_wheel_pending += raw;
        let (acc_frame, mut accum) = self.wheel_accum;
        if acc_frame != self.frame_count {
            accum = 0.0;
            self.wheel_accum.0 = self.frame_count;
        }
        accum += raw;
        let step = (accum / crate::ui::char_select::WHEEL_STEP) as i32;
        accum -= step as f32 * crate::ui::char_select::WHEEL_STEP;
        self.wheel_accum.1 = accum;
        step
    }

    /// S1-P-i54 — the hotbar wheel arm (`Player.cs:32085` `num +=
    /// ScrollWheelDelta / -120` → `ClampHotbarOffset(Hotbar + num)`, `:32089`;
    /// `HandleHotbarControls` `:31766-31796`): `step` is the `+delta/120` notch
    /// count from [`Self::world_wheel_step`], so the target is
    /// `hotbar - step` (wheel-UP steps BACKWARD) on the HOTBAR latch, not the
    /// live/overridden slot. `Select` buffers the request; the player tick
    /// applies it (`selectedItemState.Update`).
    pub(crate) fn apply_hotbar_wheel(&mut self, step: i32) {
        if step == 0 || !self.hotbar_wheel_allowed() {
            return;
        }
        let target = crate::hotbar::clamp_hotbar_offset(self.selection.hotbar as i32 - step);
        // `Player.cs:482`: `player.inventory[item].IsAir` — the REAL flag
        // (a12-s34-4), not `false`.
        let item_is_air = self.inventory.get(target).is_some_and(|s| s.is_air());
        if self.selection.select(self.selected, target as i32, item_is_air) {
            self.audio.play_menu("Menu_Tick");
        }
        // `Select`'s afk resets (`Player.cs:499-500`) sit PAST the `:482-485`
        // air refusal — the refused arm keeps the counters.
        if target < 10 || !item_is_air {
            if let Some(p) = self.player.as_mut() {
                p.afk_counter = 0;
                p.afk_counter_for_kiting = 0;
            }
        }
    }

    /// A08-0121 — `UIList.DrawSelf`/`Recalculate` -> `SetView`
    /// (`UIList.cs:132-138`, `UIScrollbar.cs:72-78`): clamp the wheel's
    /// `emotes.scroll` to the live `[0, maxScroll]` (a no-op when closed).
    fn clamp_emote_scroll(&mut self) {
        if !self.emotes.menu_open {
            return;
        }
        let (sw, sh) = self.hud_screen_size();
        let panel = crate::ui::emotes::panel_rect(Vec2::new(sw, sh), true);
        let can_scroll = crate::ui::emotes::scrollbar_attaches(&self.emotes.groups, &panel);
        // A08-0323: `UIEmotesMenu.Recalculate`'s attach machine
        // (`UIEmotesMenu.cs:285-303`): attached -> !CanScroll detaches and
        // widens the list to `Width(0, 1)` until a later re-attach.
        self.emotes.scrollbar_state = self.emotes.scrollbar_state.recalc(can_scroll);
        let list = crate::ui::emotes::list_rect_detached(
            &panel,
            self.emotes.scrollbar_state.detached(),
        );
        let max = crate::ui::emotes::max_scroll(&self.emotes.groups, &list);
        let scroll = self.emotes.scroll;
        self.emotes.scroll_to(scroll, max);
    }

    /// The emote wheel's `UIList` rect when the pointer is over it, else
    /// `None`: `UserInterface.Update` dispatches the wheel only to
    /// `GetElementAt`'s hit (`UserInterface.cs:223-226`) and
    /// `UIList.ScrollWheel` (`UIList.cs:109-116`) lives on the list. The Back
    /// panel is a sibling above the list; the attached `UIScrollbar` is
    /// appended to the container after the list (`UIEmotesMenu.cs:287-300`),
    /// so it wins the hit over the list's 7.5 px overlap column and — with no
    /// `ScrollWheel` override — bubbles to the container instead of the
    /// sibling list.
    fn emote_wheel_target(&self) -> Option<[f32; 4]> {
        if self.menu.is_some() || self.front.is_some() || !self.emotes.menu_open {
            return None;
        }
        let (sw, sh) = self.hud_screen_size();
        let panel = crate::ui::emotes::panel_rect(Vec2::new(sw, sh), true);
        let attached = crate::ui::emotes::scrollbar_attaches(&self.emotes.groups, &panel);
        // A08-0323: the detached `Width(0, 1)` list is the wheel's target too.
        let list = crate::ui::emotes::list_rect_detached(
            &panel,
            self.emotes.scrollbar_state.detached(),
        );
        let mouse = self.hud_pointer();
        let over_bar = attached
            && crate::ui::in_rect(mouse, crate::ui::emotes::scrollbar_rect(&panel));
        (crate::ui::in_rect(mouse, list) && !over_bar).then_some(list)
    }

    /// One `UIList.ScrollWheel` step over the emote list
    /// (`UIList.cs:109-116`): `_scrollbar.ViewPosition -= evt.ScrollWheelValue`
    /// in pixels, clamped by the setter (`UIScrollbar.cs:45`). `notches` is the
    /// port's `LineDelta` count; one detent is the C# raw 120 units
    /// (`PlayerInput.cs:898-899`, the shared `WHEEL_STEP`, c0187).
    fn emote_wheel_scroll(&mut self, notches: i32, list: &[f32; 4]) {
        let max = crate::ui::emotes::max_scroll(&self.emotes.groups, list);
        self.emotes
            .scroll_by(notches as f32 * crate::ui::char_select::WHEEL_STEP, max);
    }

    /// S1-P-i54 — one hotbar digit press (`Player.cs:25095-25134` +
    /// `:25174-25177`): the digit latches `num7` and `Select` buffers the
    /// request; the apply + use-timer reset run on the player tick
    /// (`selectedItemState.Update`, `:25218`). The 12 cue plays at the
    /// request (`Select`, `:506`). Vanilla has NO shop-buy on the digit
    /// keys — the shop buys ride `ItemSlot.HandleShopSlot`'s mouse arms
    /// (`ItemSlot.cs:1220`/`:1650`); the port's old "1 buys stock slot 0"
    /// was an invention and is gone (the click-buy stays the shop's
    /// surface). The chat/sign/chest-edit gate (`:25093`) is the caller's:
    /// those overlays eat the key before `world_key` runs.
    fn hotbar_digit(&mut self, slot: usize) {
        // `Player.cs:482`: `player.inventory[item].IsAir` — the real flag
        // (a12-s34-4), read from the grid the digit resolves into.
        let item_is_air = self.inventory.get(slot).is_some_and(|s| s.is_air());
        if self.selection.select(self.selected, slot as i32, item_is_air) {
            self.audio.play_menu("Menu_Tick");
        }
        // `SelectedItemState.Select`'s local arm (`Player.cs:499-500`): every
        // NON-refused selection — including the same-slot no-op and the rebind
        // — clears the AFK counters; the `:482-485` refusal returns first. The
        // wheel path above does the same.
        if slot < 10 || !item_is_air {
            if let Some(p) = self.player.as_mut() {
                p.afk_counter = 0;
                p.afk_counter_for_kiting = 0;
            }
        }
        // `Player.cs:25179-25182` (c2082): a hotbar digit that latched
        // `num7 >= 0` sets `CaptureManager.Instance.Active = false` — through
        // the setter (`CaptureManager.cs:29-42`), so the CaptureModeDisabled
        // gate, the CameraLock early return, the sound-11 edge and the
        // per-mode `ToggleActive` side effects run (`set_active`).
        if self.capture.interface.active {
            if let Some(cue) = self.capture.set_active(false) {
                self.audio.play_menu(cue);
            }
        }
    }

    /// `Player.cs:25271-25355` — the hotbar digits are POLLED every player
    /// update (`PlayerInput.Triggers.Current.Hotbar1..10`), not only on the
    /// press edge: `SelectedItemState.Select` re-runs each frame, and its
    /// same-slot arm clears the buffered/overridden latches plus the AFK
    /// counters (`Player.cs:510-516`). The LAST held digit wins (`num7` is
    /// overwritten 0→9 in order). Call once per player tick beside
    /// `update_map_style_keys` (`world_sim/player.rs`); the press-edge arm in
    /// [`Self::world_key`] stays for the instant response.
    pub(crate) fn update_hotbar_digit_keys(&mut self) {
        // `Player.cs:25271` — `!drawingPlayerChat && !editSign && !editChest`.
        // c2085/c2086 — `PlayerInput.WritingText` also covers the Journey /
        // crafting / bestiary search bars (`UISearchBar.cs:134,150`), and
        // `PlayerInput.KeyboardInput` clears the pressed-key list while it is
        // set (`PlayerInput.cs:1516-1519`), so `Hotbar1..10` triggers never
        // fire while a search field owns the keyboard.
        if self.chat.open
            || self.chest_editing()
            || self.sign_editing()
            || self.text_input_active()
        {
            return;
        }
        // `PlayerInput.Triggers.Current.Hotbar1..10` read the live
        // `KeyStatus["HotbarN"]` rows (`PlayerInput.cs:2110-2119`,
        // `TriggersSet.cs:367-485`, rebindable in Manage Controls), so scan
        // the keys each row is bound to (`hotbar_bound`), not the literal
        // `Digit1`..`Digit0`.
        let mut held: Option<usize> = None;
        for slot in 0..10 {
            if self.keys.iter().any(|&code| self.hotbar_bound(slot, code)) {
                held = Some(slot);
            }
        }
        if let Some(slot) = held {
            self.hotbar_digit(slot);
        }
    }

    /// `Main.DoUpdate_HandleChat`'s input-width trim (`Main.cs:18618-18626`)
    /// on the update-side edit path: typed edits, shortcut edits and the
    /// Enter submit all trim before the change check / send, so the submitted
    /// line is already trimmed and sound 12 only plays when the final
    /// (trimmed) text differs from the pre-edit line. Returns `true` when the
    /// trim changed `chat.text`. The draw-time call in `ui::draw_chat` stays
    /// as the fallback for changes that bypass the editor.
    fn trim_chat_input_now(&mut self) -> bool {
        if !self.chat.open || !self.chat.text_dirty {
            return false;
        }
        let (sw, _) = self.hud_screen_size();
        // The in-world HUD is unscaled (K10), so `ChatLineWidthLimit` uses 1.0.
        let width_limit = crate::chat::chat_line_width_limit(sw, 1.0);
        let before = self.chat.text.clone();
        let font = self.lookups.ui_font.as_ref();
        self.chat.trim_input_width(width_limit, |t| {
            crate::ui::text_wrap::measure_string(font, t).0
        });
        self.chat.text != before
    }

    /// The chat keyboard chain — `DoUpdate_Enter_ToggleChat` +
    /// `DoUpdate_HandleChat` (`Main.cs:18544-18651`). The **live** path:
    /// `window_event` forwards the open-chat keys here, and the in-world
    /// Enter arm calls it to open. Extracted like [`Self::world_key`] so the
    /// chain (and its sound cues) is reachable headlessly. Returns `true`
    /// when the key was consumed (the open chat eats every key; the closed
    /// chat eats only Enter, and only when [`Self::chat_can_open`]). The world
    /// controls stay live like the source.
    ///
    /// Sound sites (W4-g21): `:18550` the open plays 10 (`Menu_Open`) BEFORE
    /// `OpenPlayerChat`; `:18627-18630` any text change plays 12 (`Menu_Tick`);
    /// `:18650` the submit tail plays 11 (`Menu_Close`) AFTER
    /// `ClosePlayerChat`. The Escape close (`:18612-18615`) plays nothing.
    /// The submit also runs the debug-command and Say-overhead tails the C#
    /// does at `:18635-18645`/`ChatHelper.cs:86-87`.
    pub(crate) fn chat_key(&mut self, code: KeyCode, text: Option<&str>) -> bool {
        if self.chat.open {
            // L3-20 — `Main.GetInputText`'s Ctrl/Shift edit accelerators
            // (`Main.cs:20029-20062`) over `Main.chatText`. The chat passes
            // `allowMultiLine: false` (the line is single-line; newlines are
            // rejected by the submit). The change tick is the same
            // `:18347-18350` diff the typed arms use.
            let shortcut_before = self.chat.text.clone();
            if self.chat_edit_shortcut(code) {
                // `Main.cs:18616-18630`: trim first, tick only on a change
                // of the post-trim line.
                self.trim_chat_input_now();
                if self.chat.text != shortcut_before {
                    self.audio.play_menu("Menu_Tick");
                }
                return true;
            }
            // `Main.GetInputText` reads Enter (`:20351-20354`) and Escape
            // (`:20355-20358`) only from the character queue that sits in the
            // `else` of `if (inputText.PressingControl() && !inputText.
            // PressingAlt())` (`Main.cs:20309`): with Ctrl (and no Alt) held the
            // whole queue is skipped, so the chord neither submits nor closes
            // the chat. The key still falls through to `chat_input_key`, whose
            // own `Ctrl && !Alt` arm drops it.
            let (ctrl_held, _, alt_held) = self.text_modifiers();
            let edit_chord = ctrl_held && !alt_held;
            match code {
                // A09-0046/0047 / `Main.cs:18599-18615`, `:20347-20363`: Enter,
                // Escape and Backspace belong to the IME while a composition is
                // active (`imeCompositionActive` consumes them in the key
                // queue, and the escape/backspace arms carry
                // `!imeCompositionActive`); the chat stays open and the keys
                // fall through as inert.
                KeyCode::Enter | KeyCode::NumpadEnter if !edit_chord && !self.ime_composition => {
                    // `DoUpdate_HandleChat` (`Main.cs:18616-18630`): the
                    // width trim runs BEFORE the Enter branch; sound 12 plays
                    // only when the trimmed line differs from the old text.
                    if self.trim_chat_input_now() {
                        self.audio.play_menu("Menu_Tick");
                    }
                    // `DoUpdate_HandleChat` (`Main.cs:18635`): an empty
                    // `chatText` skips the command processor and just closes.
                    let text = self.chat.text.clone();
                    if text.is_empty() {
                        self.chat.text.clear();
                        self.chat.open = false;
                        // `Main.ClosePlayerChat` (`Main.cs:18571-18577`):
                        // the submit tail clears the hook/throw release
                        // latches (`:18647-18648`).
                        if let Some(p) = self.player.as_mut() {
                            p.release_hook = false;
                            p.release_throw = false;
                        }
                        self.chat.reset_offset();
                        self.audio.play_menu("Menu_Close");
                        return true;
                    }
                    // `ChatHelper.SendChatMessageFromClient`
                    // (`ChatHelper.cs:72-79`): a joining client sends the
                    // line to the host, which runs the command processor
                    // and relays the result back as `82` text modules.
                    let is_client = self.is_client();
                    // `Main.cs:18635`: `ChatManager.DebugCommands.Process`
                    // runs BEFORE the chat command processor — a handled
                    // debug command (`/hh`) skips the send.
                    let debug_handled = self.try_debug_command(&text);
                    // c2035 (a13-227): the host relay now takes the lines the
                    // command pass itself appended (`ChatMonitor::take_relay_out`,
                    // `Main.cs:18635-18646`) instead of diffing a pre-send
                    // clone of the 500-line monitor cache.
                    if !debug_handled {
                        if is_client {
                            // `CreateOutgoingMessage` parses the prefix on the
                            // client and ships the real command name (F2).
                            let (command, command_text) =
                                crate::chat::outgoing_command(&text);
                            if crate::chat::command_runs_on_outgoing_side(&command) {
                                // `RPS`/`Emoji` act only in
                                // `ProcessOutgoingMessage`
                                // (`RockPaperScissorsCommand.cs:12-30`,
                                // `EmojiCommand.cs:46-89`); their incoming arm
                                // is empty. A client (netMode 1) does NOT
                                // create a local bubble (`NewBubble` returns
                                // -1 at netMode 1, `EmoteBubble.cs:82-85`): it
                                // rolls/resolves, then sends message `120`
                                // (`C2s::Emoji`) for the host to bubble and
                                // fan out the `91` (`MessageBuffer.cs:4008-
                                // 4022`). The dead gate silences (`netMode !=
                                // 2 && LocalPlayer.dead`).
                                let dead = self.player.as_ref().is_some_and(|p| p.dead);
                                if !dead {
                                    let emote_id = match command.as_str() {
                                        // `Main.rand.NextFromList<int>(37, 38, 36)`
                                        // (`RockPaperScissorsCommand.cs:19`).
                                        "RPS" => Some(
                                            self.rngs.global().next_from_slice(&[37i32, 38, 36]),
                                        ),
                                        // `EmojiCommand.cs:53-75`: int first,
                                        // then the name table (raw remainder).
                                        "Emoji" => {
                                            crate::chat::resolve_emoji_argument(&command_text)
                                        }
                                        _ => None,
                                    };
                                    if let Some(id) = emote_id {
                                        if let crate::app::NetRole::Client(client) = &self.net {
                                            client.send(&crate::net::C2s::Emoji(crate::net::Emoji {
                                                player_id: self.local_id as u8,
                                                emote_id: id as u8,
                                            }));
                                        }
                                    }
                                }
                            } else {
                                self.send_chat_message(&command, &command_text);
                            }
                        } else {
                            let name = self.player_name.clone();
                            // `Main.netMode` for `PartyChatCommand`'s no-team
                            // gate (`team == 0 || Main.netMode == 0`, `:15`):
                            // Off → 0, Host → 2.
                            self.chat.net_mode =
                                if matches!(&self.net, crate::app::NetRole::Host(_)) {
                                    2
                                } else {
                                    0
                                };
                            // `ListPlayersCommand.cs:14-16`, `AllDeathCommand.cs:
                            // 12-25`: the roster walks every ACTIVE `Main.player`
                            // slot — the host's own player at slot 0 plus each
                            // in-world server slot (same order as the peer relay
                            // in `app/netmodules.rs`).
                            self.chat.command_roster.clear();
                            if let crate::app::NetRole::Host(server) = &self.net {
                                if let Some(p) = self.player.as_ref() {
                                    self.chat.command_roster.push((
                                        self.player_name.clone(),
                                        p.deaths_pve.min(i16::MAX as i32) as i16,
                                        p.deaths_pvp.min(i16::MAX as i32) as i16,
                                    ));
                                }
                                let mut slots = server.slot_ids();
                                slots.sort_unstable();
                                for slot in slots {
                                    if server.state(slot) < crate::net::slot_state::IN_WORLD {
                                        continue;
                                    }
                                    let (pve, pvp) = self
                                        .remote_players
                                        .get(&slot)
                                        .map_or((0, 0), |p| (p.deaths_pve, p.deaths_pvp));
                                    self.chat
                                        .command_roster
                                        .push((server.slot_name(slot), pve, pvp));
                                }
                            }
                            // A09-0149 — the host's own `/bossdamage` runs on
                            // the server (`BossDamageCommand.cs:11-25`): each
                            // finished attempt's report goes to every ACTIVE
                            // player slot (`SendChatMessageToClient`), rendered
                            // for that recipient, not broadcast once with the
                            // host's own name.
                            let host_boss_damage = matches!(
                                &self.net,
                                crate::app::NetRole::Host(_)
                            ) && crate::chat::outgoing_command(&text).0 == "BossDamage";
                            if host_boss_damage {
                                let role = std::mem::replace(
                                    &mut self.net,
                                    crate::app::NetRole::Off,
                                );
                                if let crate::app::NetRole::Host(server) = &role {
                                    self.host_broadcast_boss_damage(server);
                                }
                                self.net = role;
                            } else {
                                // Audit 4 c25349 — the `/bossdamage` report
                                // (`BossDamageCommand.cs:11-25`) reads
                                // `NPCDamageTracker.RecentAttempts()`.
                                let reports = self
                                    .npc_damage_trackers
                                    .recent_reports(&self.player_name);
                                self.chat.boss_damage_reports = reports;
                                // The chat commands draw the bare `Main.rand`
                                // stand-in (the C# chat path runs outside every
                                // swap); they also read the player state
                                // (`DeathCommand`'s counters).
                                self.chat.send_with(
                                    &text,
                                    &name,
                                    self.rngs.global(),
                                    &mut self.emotes,
                                    self.player.as_ref(),
                                );
                                // `ChatHelper.DisplayMessage`'s author arm
                                // (`ChatHelper.cs:86-87`): the Say path's bare
                                // text arms the local player's overhead.
                                if let Some((msg, color)) = self.chat.pending_overhead.take() {
                                    if let Some(p) = self.player.as_mut() {
                                        crate::ui::chat_overhead::arm_overhead(p, &msg, color);
                                    }
                                }
                                // `RockPaperScissorsCommand`/`EmojiCommand`
                                // (`:23`/`:81`):
                                // `EmoteBubble.CheckForNPCsToReactToEmoteBubble`
                                // runs right after the local bubble; the monitor
                                // recorded the bubble's emote id for this drain.
                                // A host's `91` fan-out is queued by
                                // `EmoteSystem::new_bubble` (`EmoteBubble.cs:89-92`,
                                // A08-0012).
                                if self.chat.pending_npc_emote_react.take().is_some() {
                                    self.check_npcs_react_to_emote(self.local_id as u8);
                                }
                            }
                        }
                    }
                    // The host relays the lines its own submit produced
                    // (slot 0 is the host's author). The borrow dance: the
                    // server handle borrows `self.net`, so the lines are
                    // collected first.
                    if !is_client && !debug_handled {
                        let outgoing = crate::chat::outgoing_command(&text);
                        // `PartyChatCommand.ProcessIncomingMessage` (`:25-31`):
                        // the team fan-out is authored by the sender's own slot
                        // (`SendChatMessageToClientAs(clientId, …)`) and goes
                        // only to the teammates; the host's local player is
                        // slot 0.
                        let is_party = outgoing.0 == "Party";
                        // `SayChatCommand` broadcasts with the author byte = the
                        // host's own slot; command output (`Roll`, `Emote`, …)
                        // uses `BroadcastChatMessage`'s author 255
                        // (`ChatHelper.cs:46-49/:86-88`, F3).
                        let host_author = if outgoing.0 == "Say" || is_party {
                            0u8
                        } else {
                            255u8
                        };
                        // c2035 — the lines the command pass produced, in push
                        // order (C# relays the outgoing message's output
                        // directly, `Main.cs:18635-18646`, never via the
                        // monitor cache: an identical full log still relays and
                        // duplicate prefixes cannot undercount). Targeted
                        // `/help`/`/players`/`/p` lines stay local
                        // (`ChatHelper.SendChatMessageToClient`).
                        let produced = self
                            .chat
                            .take_relay_out()
                            .into_iter()
                            .filter(|l| l.3)
                            .map(|(text, color, wire, _)| (text, color, wire))
                            .collect::<Vec<_>>();
                        if !produced.is_empty() {
                            if let crate::app::NetRole::Host(server) = &self.net {
                                use crate::app::netmodules::{
                                    module_id, ModuleBody, ServerMessage,
                                };
                                let team = self.player.as_ref().map_or(0, |p| p.team as u8);
                                for (text, color, wire) in produced {
                                    let rgb = crate::net::Rgb(color[0], color[1], color[2]);
                                    // `NetTextModule.SerializeServerMessage`:
                                    // command outputs keep their
                                    // Formattable/Key `NetworkText` mode
                                    // (`RollCommand.cs:14`, `DeathCommand.cs:
                                    // 13-18`); literal lines use mode 0.
                                    let body = match &wire {
                                        Some(w) => {
                                            ServerMessage::net_text_body(host_author, w, rgb)
                                        }
                                        None => ServerMessage {
                                            author: host_author,
                                            text,
                                            color: rgb,
                                        }
                                        .encode(),
                                    };
                                    let frame = crate::net::S2c::NetModule {
                                        module: module_id::TEXT,
                                        body,
                                    };
                                    if is_party {
                                        // `for (i …) if (Main.player[i].team ==
                                        // team) SendChatMessageToClientAs(…)`
                                        // (`PartyChatCommand.cs:25-31`): only
                                        // the peers on the host's team.
                                        for peer in 1..255u32 {
                                            let on_team = self
                                                .remote_players
                                                .get(&peer)
                                                .map(|p| p.team as u8)
                                                .unwrap_or(0)
                                                == team;
                                            if on_team {
                                                server.send(peer, &frame);
                                            }
                                        }
                                    } else {
                                        server.broadcast(&frame);
                                    }
                                }
                            }
                        }
                    }
                    self.chat.text.clear();
                    self.chat.open = false;
                    // `Main.ClosePlayerChat` (`Main.cs:18571-18577`):
                    // `player[myPlayer].releaseHook/releaseThrow = false`
                    // before the `:18650` close cue.
                    if let Some(p) = self.player.as_mut() {
                        p.release_hook = false;
                        p.release_throw = false;
                    }
                    self.chat.reset_offset();
                    // `Main.cs:18650` — the send tail plays sound 11 AFTER
                    // `ClosePlayerChat` + `chatRelease = false`.
                    self.audio.play_menu("Menu_Close");
                }
                KeyCode::Escape if !edit_chord && !self.ime_composition => {
                    // `Main.cs:18612-18615`: Escape only clears
                    // `drawingPlayerChat`; `Main.chatText` keeps its contents
                    // (a later `OpenPlayerChat` calls `clrInput`), and an
                    // active IME composition keeps the chat open (A09-0046).
                    self.chat.open = false;
                    self.chat.reset_offset();
                }
                // `Main.cs:18321-18330` — the arrows are **polled** in
                // `ChatMonitor::update` from the held flags; the event edge
                // only mirrors the state (`sync_chat_held_keys`), never
                // advances the offset (K8-13b).
                KeyCode::ArrowUp | KeyCode::ArrowDown => {}
                KeyCode::Backspace => {
                    // `Main.GetInputText`'s press edge (`:20388`): one pop, then
                    // the per-update repeat machine (K8-21) — both gated on
                    // `!imeCompositionActive` (A09-0047).
                    if !self.ime_composition && self.chat.backspace_press() {
                        self.audio.play_menu("Menu_Tick");
                    }
                }
                _ => {
                    // `Main.GetInputText` (`:20010-20115`): the Ctrl/Shift
                    // clipboard arms + the typed queue. K8-6/K8-21.
                    self.chat_input_key(code, text, false);
                }
            }
            return true;
        }
        // `Main.chatRelease && !drawingPlayerChat` → `OpenPlayerChat`
        // (`Main.cs:18562-18569`): Enter opens the chat, but only in-world —
        // the menus/front screens/options/capture/fancy overlays own the key
        // (`:18548`). `window_event` already routes those before this call;
        // the check keeps every direct caller faithful too.
        if matches!(code, KeyCode::Enter | KeyCode::NumpadEnter) && self.chat_can_open() {
            // `DoUpdate_Enter_ToggleChat` (`Main.cs:18550`): sound 10 plays
            // BEFORE `OpenPlayerChat` + the `chatText = ""` reset.
            self.audio.play_menu("Menu_Open");
            self.chat.open = true;
            self.chat.text.clear(); // `:18552`
            // a13-loop-04-4 — mark the opening frame: C# samples the
            // Alt+Enter chord and the Enter key from ONE state per update
            // (`Main.cs:18667`/`:18546`), so a chord that completes after
            // this Enter still sets `chatRelease = false` and the chat never
            // stays open.
            self.chat_opened_frame = self.frame_count;
            return true;
        }
        false
    }

    /// The live chat editor's clipboard/edit accelerators (`Main.GetInputText`,
    /// `Main.cs:20029-20062`): Ctrl+Z clear, Ctrl+X copy+clear, Ctrl+C/Insert
    /// copy, Ctrl+V / Shift+Insert paste, Shift+Delete copy+clear. Returns
    /// `true` when the key was consumed. L3-20.
    fn chat_edit_shortcut(&mut self, code: KeyCode) -> bool {
        let held = |c: KeyCode, keys: &std::collections::HashSet<KeyCode>| keys.contains(&c);
        let ctrl = held(KeyCode::ControlLeft, &self.physical_keys)
            || held(KeyCode::ControlRight, &self.physical_keys);
        let alt = held(KeyCode::AltLeft, &self.physical_keys)
            || held(KeyCode::AltRight, &self.physical_keys);
        let shift = held(KeyCode::ShiftLeft, &self.physical_keys)
            || held(KeyCode::ShiftRight, &self.physical_keys);
        if ctrl && !alt {
            match code {
                KeyCode::KeyZ => {
                    self.chat.text.clear();
                    self.chat.text_dirty = true;
                    return true;
                }
                KeyCode::KeyX => {
                    crate::ui::clipboard::set_text(&self.chat.text);
                    self.chat.text.clear();
                    self.chat.text_dirty = true;
                    return true;
                }
                KeyCode::KeyC | KeyCode::Insert => {
                    crate::ui::clipboard::set_text(&self.chat.text);
                    return true;
                }
                KeyCode::KeyV => {
                    if let Some(text) = crate::ui::clipboard::get_text() {
                        // `PasteTextIn(allowMultiLine: false)`.
                        let text = crate::ui::keyboard::sanitize_clipboard_text(&text, false);
                        self.chat.text.push_str(&text);
                        self.chat.text_dirty = true;
                    }
                    return true;
                }
                _ => return false,
            }
        }
        if shift {
            match code {
                KeyCode::Delete => {
                    crate::ui::clipboard::set_text(&self.chat.text);
                    self.chat.text.clear();
                    self.chat.text_dirty = true;
                    return true;
                }
                KeyCode::Insert => {
                    if let Some(text) = crate::ui::clipboard::get_text() {
                        let text = crate::ui::keyboard::sanitize_clipboard_text(&text, false);
                        self.chat.text.push_str(&text);
                        self.chat.text_dirty = true;
                    }
                    return true;
                }
                _ => {}
            }
        }
        false
    }

    /// winit IME delivery for the chat and sign editors (`Main.DrawPlayerChat`'s
    /// and `NPCChatPanel.Draw`'s `Platform.Get<IImeService>().CompositionString`,
    /// `Main.cs:42063-42067`, `NPCChatPanel.cs:244-255`):
    /// `Preedit` mirrors the live composition string the draws append in
    /// `imeCompositionStringColor` after the parsed chat text / at the sign
    /// caret; `Commit` inserts the committed text into `Main.chatText` (or the
    /// open sign keyboard session) and clears the preedit; `Disabled` drops it.
    pub(crate) fn chat_ime_event(&mut self, ime: Ime) {
        match ime {
            Ime::Preedit(text, _) => {
                self.chat.ime_composition = text;
            }
            Ime::Commit(text) => {
                self.chat.ime_composition.clear();
                if text.is_empty() {
                    return;
                }
                if self.chat.open {
                    // A09-0231 — `Main.DoUpdate_HandleChat` (`Main.cs:18616-
                    // 18630`): the width trim runs before the change check and
                    // sound 12 plays only when the post-trim line differs from
                    // the pre-edit text (same tail as `chat_input_key`).
                    let before = self.chat.text.clone();
                    self.chat.text.push_str(&text);
                    self.chat.text_dirty = true;
                    self.trim_chat_input_now();
                    if self.chat.text != before {
                        self.audio.play_menu("Menu_Tick");
                    }
                } else if matches!(
                    self.front,
                    Some(crate::app::flow::FrontScreen::Keyboard(_))
                ) {
                    // A09-0048 / `UIVirtualKeyboard.cs:823-824`: every virtual
                    // keyboard session (sign, chest rename, names, seeds)
                    // handles IME through `PlayerInput.WritingText = true`.
                    self.sign_ime_commit(&text);
                } else if self.sign_inline.is_some() {
                    // A10-0068 — the inline sign editor's `GetInputText`
                    // (`Main.cs:20068`): committed glyphs append to `npcChatText`.
                    let clean: String =
                        text.chars().filter(|ch| !ch.is_control()).collect();
                    self.npc_chat_text.push_str(&clean);
                } else if self.journey.search_writing && self.journey_search_drawn() {
                    // A09-0048 / `UISearchBar.cs:150-151`: the focused search
                    // bars enable IME and route the committed glyphs into
                    // `actualContents` (`Main.GetInputText`, `UISearchBar.cs:155`).
                    self.journey.search = search_ime_commit(&self.journey.search, &text);
                } else if crate::ui::crafting::search_focused() {
                    let current = crate::ui::crafting::search_actual_contents();
                    crate::ui::crafting::set_search_text(&search_ime_commit(&current, &text));
                } else if self.bestiary_open && self.bestiary_ui.search.bar.is_writing_text {
                    let current = self.bestiary_ui.search.bar.actual_contents.clone();
                    self.bestiary_search_set_text(&search_ime_commit(&current, &text));
                } else if self.menu.as_ref().is_some_and(|m| m.editing_text()) {
                    // A09-0048 / `Main.cs:49892-49893`, `:50015-50016`,
                    // `:52112-52113`, `:52274-52275`: the legacy IP/port/password
                    // pages run `GetInputText` with `WritingText = true`.
                    if let Some(m) = self.menu.as_mut() {
                        for ch in text.chars() {
                            if !ch.is_control() {
                                m.character(ch);
                            }
                        }
                    }
                    if let Some(cue) = self.menu.as_mut().and_then(|m| m.take_cue()) {
                        self.audio.play_menu(cue);
                    }
                }
            }
            Ime::Enabled => {}
            Ime::Disabled => {
                self.chat.ime_composition.clear();
            }
        }
    }

    /// Inserts a committed IME string into the open virtual-keyboard session
    /// (sign, chest rename, names, seeds) — `Main.GetInputText`'s typed-char
    /// queue (`Main.cs:20067-20083`, `UIVirtualKeyboard.cs:827`) — then syncs
    /// it into `Main.npcChatText` (`CopyTextToSign`/`CopyTextToChest`,
    /// `UIVirtualKeyboard.cs:1049-1067`). A09-0048: every `FrontScreen::Keyboard`
    /// sets `PlayerInput.WritingText = true` and runs `HandleIME`
    /// (`UIVirtualKeyboard.cs:823-824`), not only the sign editor.
    fn sign_ime_commit(&mut self, text: &str) {
        let typed: Vec<u32> = text
            .chars()
            .filter(|ch| !ch.is_control())
            .map(|ch| ch as u32)
            .collect();
        if typed.is_empty() {
            return;
        }
        let keys = crate::ui::keyboard::InputKeys {
            typed,
            ..Default::default()
        };
        if let Some(crate::app::flow::FrontScreen::Keyboard(session)) = self.front.as_mut() {
            session.state.set_ime_composition(false);
            let _ = session.state.get_input_text(&keys, "", true);
        }
        self.keyboard_sync_chat_text();
    }

    /// `Main.HandleIME`'s `PlayerInput.WritingText` source (`Main.cs:41994`):
    /// any live text editor enables the IME — the chat, a virtual-keyboard
    /// session (sign/chest/name/seed), a focused search bar or a legacy
    /// IP/port/password page (A09-0048).
    fn ime_text_active(&self) -> bool {
        self.text_input_active()
            || self.sign_inline.is_some() // A10-0068 — `Main.InputTextSign` (`Main.cs:20066-20067`)
            || matches!(
                self.front,
                Some(crate::app::flow::FrontScreen::Keyboard(_))
            )
            || self.menu.as_ref().is_some_and(|m| m.editing_text())
    }

    /// Pushes the live IME state to the window: `set_ime_allowed(true)` while
    /// any text editor is open (so winit delivers `Ime::Preedit`/`Commit`),
    /// the `SetIMEPanelAnchor` position through `set_ime_cursor_area` — the
    /// chat input's (`Main.cs:42061-42062`: `(88 + x, screenHeight - 36)`,
    /// logical × HUD `UIScale`) or the in-world keyboard editor's
    /// (`NPCChatPanel.cs:253`: `vector2 + (0, 54)`, recorded by
    /// `ui::npc_chat::draw_panel`; A08-0309 / `ChestUI.cs:163`: chest rename
    /// `vector + (0, 56)`, recorded by `ui::chest::draw` — both on
    /// `App::sign_ime_anchor`) — and the release when every editor closes.
    fn sync_chat_ime(&mut self) {
        let Some(window) = self.window.as_ref() else {
            return;
        };
        if self.ime_text_active() {
            if !self.chat.ime_allowed {
                self.chat.ime_allowed = true;
                window.set_ime_allowed(true);
            }
            let anchor = if self.chat.open {
                self.chat.ime_anchor
            } else if self.sign_editing() || self.chest_editing() {
                self.sign_ime_anchor
            } else {
                None
            };
            if let Some((x, y)) = anchor {
                let s = self.hud_ui_scale();
                window.set_ime_cursor_area(
                    Position::Physical(PhysicalPosition::new(
                        (x * s).round() as i32,
                        (y * s).round() as i32,
                    )),
                    Size::Physical(PhysicalSize::new(1, 20)),
                );
            }
        } else {
            if !self.chat.ime_composition.is_empty() {
                self.chat.ime_composition.clear();
            }
            if self.chat.ime_allowed {
                self.chat.ime_allowed = false;
                window.set_ime_allowed(false);
            }
        }
    }

    /// `DoUpdate_Enter_ToggleChat`'s in-world gate (`Main.cs:18546-18548`): the
    /// chat opens only when Alt is NOT held (`!LeftAlt && !RightAlt` — Alt+Enter
    /// is the fullscreen chord, L3-7), and not in a menu, a front screen, the
    /// in-game options window, the capture UI or a fancy overlay, with Escape
    /// not held. `menuChat` has no port feature. The sign/chest keyboards are
    /// front `Keyboard` sessions, so `front.is_none()` covers `!editSign &&
    /// !editChest`.
    fn chat_can_open(&self) -> bool {
        self.menu.is_none()
            && self.front.is_none()
            && self.sign_inline.is_none() // `!editSign` (`Main.cs:18548`), A10-0068
            && !self.ingame_options.open
            && !self.capture.interface.active
            && !self.achievements_open
            && !self.bestiary_open
            && !self.emotes.menu_open
            && !self.debug_commands_open
            && !self.debug_loadouts_open
            // `Main.cs:18546-18548` — `DoUpdate_Enter_ToggleChat` tests the
            // LIVE `keyState` (`!LeftAlt && !RightAlt && !Escape`), i.e. the
            // port's `physical_keys` (the live key state the old check
            // bypassed when a key first pressed while the chat was open was
            // dropped from `keys`). A same-frame Alt/Escape press is caught
            // when it arrived first.
            && !self.physical_keys.contains(&KeyCode::Escape)
            && !self.physical_keys.contains(&KeyCode::AltLeft)
            && !self.physical_keys.contains(&KeyCode::AltRight)
    }

    /// `PlayerInput.WritingText` (`PlayerInput.cs:1495-1497`): the C# clears
    /// the whole pressed-key list every update while a text field owns the
    /// keyboard — the chat (`Main.DrawPlayerChat` sets it every draw,
    /// `Main.cs:40927-40930`), the Journey search bar and the bestiary search
    /// bar (`UISearchBar.DrawSelf`, `UISearchBar.cs:142-145`). Movement and
    /// the quick-use triggers must not see held keys in that state.
    pub(crate) fn text_input_active(&self) -> bool {
        self.chat.open
            || (self.journey.search_writing && self.journey_search_drawn())
            || crate::ui::crafting::search_focused()
            || (self.bestiary_open && self.bestiary_ui.search.bar.is_writing_text)
    }

    /// Mirror the chat polled keys (`Up`/`Down`/`Back`) into [`ChatMonitor`]'s
    /// held flags. `Main.DoUpdate_HandleChat` reads the XNA `keyState` once
    /// per update (`Main.cs:18601-18610`) and `GetInputText` does the same
    /// for Backspace (`:20369-20392`); the event loop is the state source,
    /// not the action source (K8-13b/K8-21).
    fn sync_chat_held_keys(&mut self, code: KeyCode, down: bool) {
        match code {
            KeyCode::ArrowUp => self.chat.scroll_up_held = down,
            KeyCode::ArrowDown => self.chat.scroll_down_held = down,
            KeyCode::Backspace => {
                self.chat.backspace_held = down;
                if !down {
                    // The release arm of the repeat machine (`:20103-20107`)
                    // runs on the next update; clear the old flag now so a
                    // reopened chat never inherits a stale hold.
                    self.chat.backspace_held_old = false;
                }
            }
            _ => {}
        }
    }

    /// One `Main.GetInputText` pass over `Main.chatText` (`Main.cs:20010-
    /// 20115`): the Ctrl arm (Z/X/C/V, `:20031-20047`), the Shift arm
    /// (Delete/Insert, `:20051-20062`) and the typed queue (`:20067-20083`).
    /// Backspace is excluded — `ChatMonitor::backspace_press`/`update` run
    /// that machine per tick. The input width trim stays in `draw_chat`
    /// (`:18338-18345`).
    fn chat_input_key(&mut self, code: KeyCode, text: Option<&str>, repeat: bool) {
        if matches!(code, KeyCode::Backspace) {
            return;
        }
        let (control, shift, alt) = self.text_modifiers();
        let edge = !repeat;
        let mut typed = Vec::new();
        // The typed queue lives in the non-`Ctrl && !Alt` arm
        // (`Main.cs:20049-20084`): Ctrl+Alt and Alt also reach it.
        if !control || alt {
            if let Some(text) = text {
                for ch in text.chars() {
                    if !ch.is_control() {
                        typed.push(ch as u32);
                    }
                }
            }
        }
        let shortcut = input_text_shortcut(control, alt, shift, edge, code);
        if typed.is_empty() && !shortcut {
            return;
        }
        let keys = crate::ui::keyboard::InputKeys {
            control,
            alt,
            shift,
            backspace: false,
            backspace_old: false,
            z_pressed: control && !alt && edge && code == KeyCode::KeyZ,
            x_pressed: control && !alt && edge && code == KeyCode::KeyX,
            c_pressed: control && !alt && edge && code == KeyCode::KeyC,
            v_pressed: control && !alt && edge && code == KeyCode::KeyV,
            insert_pressed: edge && code == KeyCode::Insert,
            delete_pressed: edge && code == KeyCode::Delete,
            typed,
            ime_composition: self.ime_composition,
        };
        // Only a paste shortcut reads the OS clipboard.
        let paste = (control && !alt && edge && code == KeyCode::KeyV)
            || (shift && edge && code == KeyCode::Insert);
        let clipboard = if paste {
            crate::ui::clipboard::get_text().unwrap_or_default()
        } else {
            String::new()
        };
        let mut field = crate::ui::keyboard::TextField::new(&self.chat.text, usize::MAX);
        let before = self.chat.text.clone();
        // The Backspace machine is owned by `ChatMonitor::input_tick`
        // (`Main.cs:20369-20387`, once per update against the live held/old
        // pair); this per-event edit pass must not reset it (`c2092`-`c2095`).
        let mut scratch_repeat = crate::ui::keyboard::BackspaceRepeat::default();
        let (result, copy) = crate::ui::keyboard::get_input_text(
            &mut field,
            &keys,
            &mut scratch_repeat,
            &clipboard,
            false,
        );
        if let Some(copy) = copy {
            crate::ui::clipboard::set_text(&copy);
        }
        if result.text != self.chat.text {
            self.chat.text = result.text;
            self.chat.text_dirty = true; // the width trim gates on this (F13)
        }
        // `Main.cs:18616-18630`: trim the line width before deciding sound
        // 12 — play it only when the post-trim text differs from the pre-edit
        // line (`c2096`/`c2097`).
        self.trim_chat_input_now();
        if self.chat.text != before {
            self.audio.play_menu("Menu_Tick");
        }
    }

    /// The current Ctrl/Shift/Alt held state — the `PressingControl`/
    /// `PressingShift`/`PressingAlt` snapshot (`Main.cs:20029-20051`).
    fn text_modifiers(&self) -> (bool, bool, bool) {
        let held = |a: KeyCode, b: KeyCode| {
            self.physical_keys.contains(&a) || self.physical_keys.contains(&b)
        };
        (
            held(KeyCode::ControlLeft, KeyCode::ControlRight),
            held(KeyCode::ShiftLeft, KeyCode::ShiftRight),
            held(KeyCode::AltLeft, KeyCode::AltRight),
        )
    }

    /// `UIVirtualKeyboard`'s physical edit pass (`UIVirtualKeyboard.cs:750-
    /// 788`): `Main.GetInputText(this.Text, this._editingSign)` every frame.
    /// Returns `true` when the event was consumed (text/clipboard/backspace);
    /// Enter/Escape stay with the screen behaviour.
    fn front_keyboard_input(&mut self, event: &winit::event::KeyEvent) -> bool {
        // `Main.cs:20016-20019` — `if (!FocusHelper.AllowInputProcessing)
        // return oldString;` gates the whole edit pass (including the held
        // Backspace machine); an unfocused window must not edit.
        if !self.window_focused {
            return false;
        }
        if !matches!(&self.front, Some(crate::app::flow::FrontScreen::Keyboard(_))) {
            return false;
        }
        if event.state != ElementState::Pressed {
            return false;
        }
        let PhysicalKey::Code(code) = event.physical_key else {
            return false;
        };
        if matches!(code, KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Escape) {
            return false;
        }
        if code == KeyCode::Backspace {
            // The per-frame poll (`front_keyboard_tick`, `RedrawRequested`)
            // owns the press edge + repeat machine (`Main.cs:20369-20392`);
            // ticking here too double-stepped it on the press frame
            // (`c2091`).
            return true;
        }
        let (control, shift, alt) = self.text_modifiers();
        let edge = !event.repeat;
        let mut typed = Vec::new();
        // The typed queue lives in the non-`Ctrl && !Alt` arm
        // (`Main.cs:20049-20084`): Ctrl+Alt and Alt also reach it.
        if !control || alt {
            if let Some(text) = event.text.as_ref() {
                for ch in text.chars() {
                    if !ch.is_control() {
                        typed.push(ch as u32);
                    }
                }
            }
        }
        let shortcut = input_text_shortcut(control, alt, shift, edge, code);
        if typed.is_empty() && !shortcut {
            return false;
        }
        let keys = crate::ui::keyboard::InputKeys {
            control,
            alt,
            shift,
            backspace: false,
            backspace_old: false,
            z_pressed: control && !alt && edge && code == KeyCode::KeyZ,
            x_pressed: control && !alt && edge && code == KeyCode::KeyX,
            c_pressed: control && !alt && edge && code == KeyCode::KeyC,
            v_pressed: control && !alt && edge && code == KeyCode::KeyV,
            insert_pressed: edge && code == KeyCode::Insert,
            delete_pressed: edge && code == KeyCode::Delete,
            typed,
            ime_composition: self.ime_composition,
        };
        let allow_multi_line = self.sign_editing();
        // Only a paste shortcut reads the OS clipboard.
        let paste = (control && !alt && edge && code == KeyCode::KeyV)
            || (shift && edge && code == KeyCode::Insert);
        let clipboard = if paste {
            crate::ui::clipboard::get_text().unwrap_or_default()
        } else {
            String::new()
        };
        let back_held = self.physical_keys.contains(&KeyCode::Backspace);
        // `Main.imeCompositionActive` (`Main.cs:20369`/`:20388`, assigned from
        // `CompositionString` at `:20393`): the App's winit `WindowEvent::Ime`
        // snapshot, fed to the session's Backspace gate (c22699/c22700).
        let ime = self.ime_composition;
        let Some(crate::app::flow::FrontScreen::Keyboard(session)) = self.front.as_mut() else {
            return false;
        };
        // A typed/shortcut key event is not a `GetInputText` frame: restore
        // the held-Backspace machine (rate/count) and held pair so the
        // per-frame tick owns it — otherwise every typed char resets the
        // repeat timer (`Main.cs:20369-20387`, `c2092`-`c2095`).
        let saved_repeat = session.state.repeat.clone();
        session.state.set_ime_composition(ime);
        let (_, copy) = session
            .state
            .get_input_text(&keys, &clipboard, allow_multi_line);
        session.state.repeat = saved_repeat;
        session.state.backspace_held = back_held;
        if let Some(copy) = copy {
            crate::ui::clipboard::set_text(&copy);
        }
        true
    }

    /// The per-drawn-frame Backspace poll `UIVirtualKeyboard` gets from
    /// `GetInputText` (`UIVirtualKeyboard.cs:827-850`, the machine at
    /// `Main.cs:20369-20392`). Only a
    /// held Backspace touches the string; every other key arrives through
    /// [`Self::front_keyboard_input`].
    fn front_keyboard_tick(&mut self) {
        if !self.window_focused {
            return;
        }
        let held = self.physical_keys.contains(&KeyCode::Backspace);
        let old = match &self.front {
            Some(crate::app::flow::FrontScreen::Keyboard(session)) => {
                session.state.backspace_held
            }
            _ => return,
        };
        if !held && !old {
            return;
        }
        let allow_multi_line = self.sign_editing();
        let ime = self.ime_composition;
        let keys = crate::ui::keyboard::InputKeys {
            backspace: held,
            backspace_old: old,
            ..Default::default()
        };
        if let Some(crate::app::flow::FrontScreen::Keyboard(session)) = self.front.as_mut() {
            session.state.set_ime_composition(ime);
            session
                .state
                .get_input_text(&keys, "", allow_multi_line);
        }
    }

    /// A10-0068 — the short-screen inline sign editor's per-frame
    /// `Main.GetInputText(npcChatText, allowMultiLine: true)` pass
    /// (`Main.InputTextSign`, `Main.cs:20062-20079`): the held-Backspace /
    /// press-edge machine (`Main.cs:20369-20392`) over `App::npc_chat_text`
    /// while `App::sign_inline` is live. The twin of [`Self::front_keyboard_tick`].
    pub(crate) fn sign_inline_tick(&mut self) {
        if self.sign_inline.is_none() || !self.window_focused {
            return;
        }
        let held = self.physical_keys.contains(&KeyCode::Backspace);
        let old = self.sign_inline.as_ref().is_some_and(|s| s.held);
        if !held && !old {
            return;
        }
        let ime = self.ime_composition;
        let keys = crate::ui::keyboard::InputKeys {
            backspace: held,
            backspace_old: old,
            ime_composition: ime,
            ..Default::default()
        };
        let mut field = crate::ui::keyboard::TextField::new(&self.npc_chat_text, usize::MAX);
        let Some(inline) = self.sign_inline.as_mut() else {
            return;
        };
        let (result, _) = crate::ui::keyboard::get_input_text_with_ime(
            &mut field,
            &keys,
            &mut inline.repeat,
            "",
            true, // `allowMultiLine: true` (`Main.cs:20068`)
            ime,
        );
        inline.held = held;
        self.npc_chat_text = result.text;
    }

    /// A10-0068 — one winit key event over the short-screen inline sign
    /// editor (`Main.InputTextSign`, `Main.cs:20062-20079`): the
    /// `Main.GetInputText(npcChatText, allowMultiLine: true)` edit pass
    /// (`Main.cs:20068`, the Ctrl/Shift clipboard chords + typed queue), then
    /// Enter appends `'\n'` (`:20069-20073`, the byte-10 append) and Escape
    /// cancels through `InputTextSignCancel` (`:20074-20077`). Backspace is
    /// owned by [`Self::sign_inline_tick`]; `repeat` events only feed typed
    /// characters.
    pub(crate) fn sign_inline_key(&mut self, code: KeyCode, text: Option<&str>, repeat: bool) {
        if code == KeyCode::Backspace {
            return;
        }
        let (control, shift, alt) = self.text_modifiers();
        let edge = !repeat;
        let mut typed = Vec::new();
        if !control || alt {
            if let Some(text) = text {
                for ch in text.chars() {
                    if !ch.is_control() {
                        typed.push(ch as u32);
                    }
                }
            }
        }
        let shortcut = input_text_shortcut(control, alt, shift, edge, code);
        if !typed.is_empty() || shortcut {
            let keys = crate::ui::keyboard::InputKeys {
                control,
                alt,
                shift,
                backspace: false,
                backspace_old: false,
                z_pressed: control && !alt && edge && code == KeyCode::KeyZ,
                x_pressed: control && !alt && edge && code == KeyCode::KeyX,
                c_pressed: control && !alt && edge && code == KeyCode::KeyC,
                v_pressed: control && !alt && edge && code == KeyCode::KeyV,
                insert_pressed: edge && code == KeyCode::Insert,
                delete_pressed: edge && code == KeyCode::Delete,
                typed,
                ime_composition: self.ime_composition,
            };
            let paste = (control && !alt && edge && code == KeyCode::KeyV)
                || (shift && edge && code == KeyCode::Insert);
            let clipboard = if paste {
                crate::ui::clipboard::get_text().unwrap_or_default()
            } else {
                String::new()
            };
            let mut field =
                crate::ui::keyboard::TextField::new(&self.npc_chat_text, usize::MAX);
            // A scratch repeat: the held-Backspace machine belongs solely to
            // `sign_inline_tick` (the event pass must not reset it).
            let mut scratch_repeat = crate::ui::keyboard::BackspaceRepeat::default();
            let (result, copy) = crate::ui::keyboard::get_input_text_with_ime(
                &mut field,
                &keys,
                &mut scratch_repeat,
                &clipboard,
                true,
                self.ime_composition,
            );
            if let Some(copy) = copy {
                crate::ui::clipboard::set_text(&copy);
            }
            self.npc_chat_text = result.text;
        }
        if repeat {
            return;
        }
        let (ctrl_held, _, alt_held) = self.text_modifiers();
        if (ctrl_held && !alt_held) || self.ime_composition {
            // `Main.cs:20309` skips the typed queue under Ctrl; the IME owns
            // Enter/Escape while a composition is live (`imeCompositionActive`).
            return;
        }
        if matches!(code, KeyCode::Enter | KeyCode::NumpadEnter) {
            // `Main.cs:20069-20073`: `npcChatText += Encoding.ASCII.GetString(new byte[1] { 10 })`.
            self.npc_chat_text.push('\n');
        } else if code == KeyCode::Escape {
            // `Main.cs:20074-20077`: `else if (inputTextEscape) InputTextSignCancel();`
            let live = self.npc_chat_text.clone();
            crate::signs::input_text_sign_cancel(self, &live);
        }
    }

    /// Winit auto-repeat routing (K8/L3-3): a repeated `Pressed` is still the
    /// held key, so it never runs a one-shot action (`Escape`/`M`/`Tab`/digits/
    /// `C`/smart). It only feeds the surfaces the C# counts every update — the
    /// text editors (`Main.GetInputText`/`keyString`, `Main.cs:20067-20083`)
    /// and the chat scrollback (`Main.cs:18322-18330`, polled per update).
    fn handle_repeat(&mut self, code: KeyCode, text: Option<&str>) {
        if self.sign_inline.is_some() {
            // A10-0068 — the inline sign editor's repeats feed the typed queue
            // (`Main.GetInputText`, `Main.cs:20067-20083`); the held Backspace
            // machine stays per-frame (`sign_inline_tick`), never OS repeat.
            self.sign_inline_key(code, text, true);
            return;
        }
        if self.chat.open {
            // Winit repeats feed the same `GetInputText` typed queue; the
            // arrows and Backspace are per-update polls in
            // `ChatMonitor::update`, so a repeat must not advance them
            // (K8-13b/K8-21).
            self.chat_input_key(code, text, true);
            return;
        }
        if self.journey.search_writing && self.journey_search_drawn() {
            // Winit repeats feed the typed queue through `GetInputText`
            // (`Main.cs:20347-20363`, 50 UTF-16-unit cap, `UISearchBar.cs:63`);
            // the held-Backspace machine is polled per frame (`text_field_tick`,
            // `Main.cs:20369-20387`), never from the OS repeat (c2052/c2100).
            if code == KeyCode::Backspace {
                return;
            }
            let current = self.journey.search.clone();
            if let Some(edited) =
                search_bar_input(&self.physical_keys, &current, code, text, true)
            {
                self.journey.search = edited;
            }
            return;
        }
        if crate::ui::crafting::search_focused() {
            // Typed queue only (`text_field_tick` owns the held Backspace).
            if code == KeyCode::Backspace {
                return;
            }
            let current = crate::ui::crafting::search_actual_contents();
            if let Some(edited) =
                search_bar_input(&self.physical_keys, &current, code, text, true)
            {
                crate::ui::crafting::set_search_text(&edited);
            }
            return;
        }
        if self.bestiary_open && self.bestiary_ui.search.bar.is_writing_text {
            // Typed queue only (`text_field_tick` owns the held Backspace).
            if code == KeyCode::Backspace {
                return;
            }
            let current = self.bestiary_ui.search.bar.actual_contents.clone();
            if let Some(edited) =
                search_bar_input(&self.physical_keys, &current, code, text, true)
            {
                self.bestiary_search_set_text(&edited);
            }
            return;
        }
        if self.menu.is_some() {
            // The held-Backspace repeat machine is polled per frame
            // (`text_field_tick`, `Main.cs:20369-20387`); the OS repeat of
            // Backspace must not pop a second time.
            if code == KeyCode::Backspace {
                return;
            }
            if let Some(text) = text {
                if let Some(m) = self.menu.as_mut() {
                    for ch in text.chars() {
                        if !ch.is_control() {
                            m.character(ch);
                        }
                    }
                }
                if let Some(cue) = self.menu.as_mut().and_then(|m| m.take_cue()) {
                    self.audio.play_menu(cue);
                }
            }
            return;
        }
        if self.front.is_some() {
            // The front text box (`UIVirtualKeyboard`/`Main.GetInputText`)
            // repeats characters; Enter/Escape stay press-edge and the
            // Backspace machine is polled per frame (`front_keyboard_tick`),
            // never from the OS repeat (K8-21).
            if let Some(text) = text {
                for ch in text.chars() {
                    if !ch.is_control() {
                        self.keyboard_character(ch);
                    }
                }
            }
        }
    }

    /// `PlayerInput.ResetInputsOnActiveStateChange` (`PlayerInput.cs:507-529`)
    /// plus the unfocused per-update defaults (`Main.cs:18662`,
    /// `PlayerInput.cs:1412-1416`): a window focus loss releases every polled
    /// input — the keyboard (`keyState = default`), the mouse buttons
    /// (`MouseInfo` all-`Released`, so `Main.blockMouse` clears too,
    /// `TriggersSet.cs:844-847`), the held triggers (`Triggers.Reset()` twice)
    /// and the text-field hold (`inputText`/`oldInputText` re-sampled) — while
    /// the first-press latches re-arm (each `release*` local sees the key as up
    /// on the next update). The smart-cursor flag follows
    /// `Player.TryToToggleSmartCursor` (`Player.cs:29053-29083`): toggle mode
    /// keeps `SmartCursorWanted_Mouse` (the C# reset never touches it, so a
    /// `controlSmart = false` update returns early, `:29055-29062`); hold mode
    /// clears it once `!controlSmart && !controlUseItem` (`:29072-29078`, the
    /// port's `SmartCursorHoldCanReleaseMidUse = false`).
    fn reset_held_input(&mut self) {
        self.keys.clear();
        self.physical_keys.clear();
        // `MouseInfo` all-`Released` (`PlayerInput.cs:1414`).
        self.mouse_down = false;
        self.front_mouse_down = false;
        self.mine_down = false;
        self.place_down = false;
        self.mouse_back_held = false;
        self.mouse_middle_held = false;
        self.mouse_forward_held = false;
        // `TriggersSet.CopyInto`'s left-release arm (`TriggersSet.cs:844-847`).
        self.block_mouse = false;
        // `Main.mouseLeft` (the legacy menu mirror) and the UI drag latches:
        // while unfocused `MouseInfo` is all-`Released`
        // (`PlayerInput.ResetInputsOnActiveStateChange`, `PlayerInput.cs:
        // 507-529`), so `UserInterface.HandleClick` fires `LeftMouseUp` and
        // `UIScrollbar.LeftMouseUp` clears `_isDragging`
        // (`UIScrollbar.cs:145-149`). winit delivers no button-up across the
        // switch, so clear the same latches here (c2101).
        if let Some(m) = self.menu.as_mut() {
            m.mouse_down = false;
        }
        self.front_scroll_drag = None;
        self.achievements_scroll_drag = None;
        self.emote_scroll_drag = None;
        self.emotes.scroll_dragging = false;
        self.bestiary_ui.info_scroll_drag = None;
        self.debug_commands_scroll_drag = None;
        self.debug_loadouts_scroll_drag = None;
        self.ingame_options.controls.release_drag();
        self.craft_scrollbar_release();
        #[cfg(feature = "debug")]
        crate::debug_panel::end_drag(self);
        self.ui_left_press = false;
        self.ui_left_release = true;
        // `Main.inputText`/`oldInputText` (`PlayerInput.cs:515-516`) and the
        // held-repeat machine (`Main.cs:20369-20392`).
        self.chat.scroll_up_held = false;
        self.chat.scroll_down_held = false;
        self.chat.backspace_held = false;
        self.chat.backspace_held_old = false;
        // The search-bar / legacy-menu held-Backspace pair (`Main.cs:20369-20387`).
        self.text_backspace_old = false;
        self.text_backspace_repeat = Default::default();
        // The `release*` latches (`:18702`, `:18730`, `:18751`, `:18792`,
        // `:18678`) re-arm on the released key.
        self.release_ui = true;
        self.draw_release = true;
        self.net_release = true;
        self.frame_release = true;
        self.alt_enter_latch = true;
        self.release_inventory = true;
        // Toggle mode: `TryToToggleSmartCursor` returns without touching the
        // wanted flag while `controlSmart` is false (`Player.cs:29055-29062`).
        // Hold mode: the released use button clears it (`:29072-29078`).
        if !self.settings.smart_cursor_toggle {
            self.smart_cursor_used = false;
        }
    }

    /// The `WindowEvent::Focused` flip of `FocusHelper.AllowInputProcessing`
    /// (`PlayerInput.ResetInputsOnActiveStateChange`, `PlayerInput.cs:507-529`).
    /// A focus loss releases every held bit ([`Self::reset_held_input`]) because
    /// the winit event routes deliver no key-up/button-up across the switch.
    ///
    /// On regain the C# re-reads the polled devices:
    /// `Main.keyState = Keyboard.GetState()` and the `Main.inputText`/
    /// `Main.oldInputText` pair (`:514-516`), so a key still physically held
    /// is down again. winit is event-driven and exposes no
    /// `Keyboard.GetState()` poll, so the port cannot re-sample held
    /// keys/buttons here: they stay unset until the next press/repeat event
    /// arrives. Documented deviation (c0185, LOW/PROBABLE).
    fn focus_changed(&mut self, focused: bool) {
        self.window_focused = focused;
        if !focused {
            self.reset_held_input();
            // A09-0049 — `UserInterface.HandleClick` runs with `isDown = false`
            // on the unfocused frame (`UserInterface.cs:247-258`,
            // `PlayerInput.cs:1412-1416`): release the front pointer machine
            // with the frozen pointer position and run the same release-click
            // handler as `menu_front_mouse_left`'s release arm.
            let pressed_id = self
                .pointer
                .last_down(crate::ui::pointer::PointerButton::Left);
            let mouse = self.front_pointer();
            let hit = self.front_hit();
            let live_rect = self.front_press_rect(pressed_id);
            let event = self
                .pointer
                .release_on_focus_loss(mouse, hit, live_rect);
            self.pointer_event = None;
            if self.front.is_some() && front_release_should_click(event) {
                self.pointer_event = event;
                // A08-0210: the press-activated Advanced tab's secret-seeds
                // cell still receives the release `ClickEvent`.
                if front_activates_on_press(self.front.as_ref()) {
                    self.handle_front_release_click();
                } else {
                    self.handle_front_click();
                }
            }
            // The IME session dies with the window focus: drop the live
            // composition (`Main.imeCompositionActive` reads the now-empty
            // `CompositionString`, `Main.cs:20393`).
            self.ime_composition = false;
            self.chat.ime_composition.clear();
        } else {
            // A09-0232 — `PlayerInput.ResetInputsOnActiveStateChange` resets
            // `MouseInfo`/`MouseInfoOld` (`PlayerInput.cs:512-513`) and the
            // next `MouseInput` re-reads the real cursor (`:1418-1427`).
            self.refresh_pointer_on_focus();
        }
    }

    /// A09-0232 — re-sample the real cursor on focus regain like
    /// `PlayerInput.MouseInput` (`PlayerInput.cs:1418-1427`) so `mouse_pos`
    /// does not stay at the pre-Alt-Tab point until winit sends a
    /// `CursorMoved`. Keeps the deterministic-capture pointer guard of the
    /// `CursorMoved` route.
    fn refresh_pointer_on_focus(&mut self) {
        if crate::env::mouse_pin().is_some() || crate::env::deterministic_pointer_park() {
            return;
        }
        let p = {
            let Some(window) = self.window.as_ref() else {
                return;
            };
            let Some(cursor) = cursor_client_position(window) else {
                return;
            };
            let client = window.inner_size();
            let Some(gpu) = self.gpu.as_ref() else {
                return;
            };
            cursor_to_backbuffer(
                cursor,
                (client.width, client.height),
                (gpu.config.width, gpu.config.height),
            )
        };
        self.mouse_pos = p;
    }

    /// `PlayerInput.MouseInput`'s focus gate (`PlayerInput.cs:1412-1416`):
    /// while `!FocusHelper.AllowInputProcessing` the polled `MouseInfo` is
    /// replaced with a placeholder and `MouseX/Y` stay frozen (`:1424-1427`
    /// only advance on a `MouseInfo` change), so cursor motion is ignored
    /// while the window is unfocused (c0190).
    fn cursor_motion_allowed(&self) -> bool {
        self.window_focused
    }

    /// The per-frame `Main.GetInputText` held-Backspace poll (`Main.cs:20369-
    /// 20387`) for the surfaces whose editor calls `GetInputText` every frame:
    /// the focused search bars (`UISearchBar.DrawSelf`, `UISearchBar.cs:145-
    /// 167`: Journey, crafting, bestiary) and the legacy menu input pages
    /// (`Main.cs:52111-52114`/`:52276-52281`/`:49891-49898`/`:50014-50021`).
    /// Typed characters and the clipboard chords arrive on the winit event
    /// edges (`search_bar_input` / `Menu::key_with_modifiers`); like
    /// `front_keyboard_tick`, only the held-Backspace repeat machine counts
    /// frames here (c2099/c2100). Returns early while unfocused
    /// (`!FocusHelper.AllowInputProcessing` defers the whole pass,
    /// `Main.cs:20016-20019`).
    fn text_field_tick(&mut self) {
        if !self.window_focused {
            return;
        }
        let free = !self.chat.open && self.front.is_none();
        let journey = free && self.journey.search_writing && self.journey_search_drawn();
        let crafting = free && !journey && crate::ui::crafting::search_focused();
        let bestiary = free
            && !journey
            && !crafting
            && self.bestiary_open
            && self.bestiary_ui.search.bar.is_writing_text;
        let menu = free
            && !journey
            && !crafting
            && !bestiary
            && self.menu.as_ref().is_some_and(|m| m.editing_text());
        if !journey && !crafting && !bestiary && !menu {
            // No text field owns the keyboard: the next focus starts from the
            // released state (`inputText` re-sampled, `PlayerInput.cs:515-516`).
            self.text_backspace_old = false;
            return;
        }
        let held = self.physical_keys.contains(&KeyCode::Backspace);
        let old = self.text_backspace_old;
        // A09-0048 / `Main.cs:20369,20388`: `!imeCompositionActive` gates the
        // held-Backspace repeat machine (reset arm while composing).
        let fire = self
            .text_backspace_repeat
            .step_ime(held, old, self.ime_composition);
        self.text_backspace_old = held;
        if !fire {
            return;
        }
        if journey {
            self.journey.search =
                crate::ui::search_bar::trim_last_character(&self.journey.search);
        } else if crafting {
            let s = crate::ui::crafting::search_actual_contents();
            let trimmed = crate::ui::search_bar::trim_last_character(&s);
            crate::ui::crafting::set_search_text(&trimmed);
        } else if bestiary {
            self.bestiary_search_backspace();
        } else if menu {
            if let Some(m) = self.menu.as_mut() {
                let _ = m.key(KeyCode::Backspace);
            }
            if let Some(cue) = self.menu.as_mut().and_then(|m| m.take_cue()) {
                self.audio.play_menu(cue);
            }
        }
    }

    /// `DoUpdate_AltEnter_ToggleFullscreen` (`Main.cs:18665-18680`): the
    /// Alt+Enter chord toggles fullscreen once while held (`toggleFullscreen`
    /// `Main.cs:1961` is the press-edge latch) and clears `chatRelease` so the
    /// same Enter never opens the chat. `pressed` is the winit edge; the latch
    /// re-arms only when the chord is NOT held (the C# else-arm), and the Alt
    /// state comes from the raw [`App::physical_keys`] set so an open chat
    /// (which prunes [`App::keys`]) cannot hide it. Returns `true` for a
    /// consumed Enter press (the caller stops before the chat/world routes).
    pub(crate) fn alt_enter_key(&mut self, code: KeyCode, pressed: bool) -> bool {
        let is_enter = matches!(code, KeyCode::Enter | KeyCode::NumpadEnter);
        let alt = self.physical_keys.contains(&KeyCode::AltLeft)
            || self.physical_keys.contains(&KeyCode::AltRight);
        let enter = self.physical_keys.contains(&KeyCode::Enter)
            || self.physical_keys.contains(&KeyCode::NumpadEnter);
        if alt && enter {
            // The C# reads the pair's live state every update
            // (`Main.cs:18665-18680`), so whichever key completes the chord
            // (Enter→Alt or Alt→Enter) toggles once while the latch holds.
            if pressed && self.alt_enter_latch {
                // `Main.ToggleFullScreen()` (`Main.cs:66253-66261`); the
                // window/display helpers own the live state.
                crate::ui::ingame_options::toggle_fullscreen(self);
                // a13-loop-04-4 — the C# `chatRelease = false` half: when the
                // chord completes in the same update as an Enter that already
                // opened the chat, that chat never happens — close it again
                // (it is empty, so nothing is lost).
                if self.chat.open && self.chat_opened_frame == self.frame_count {
                    self.chat.open = false;
                    self.chat.text.clear();
                }
            }
            // `Main.cs:18674`: `Main.toggleFullscreen = false` while held.
            self.alt_enter_latch = false;
            return pressed && is_enter;
        }
        // `Main.cs:18678`: the else-arm re-arms only when the chord is clear.
        self.alt_enter_latch = true;
        false
    }

    /// The F-key diagnostic toggles (`Main.DoUpdate_F10_ToggleFPS` /
    /// `DoUpdate_F8_ToggleNetDiagnostics` / `DoUpdate_F7_ToggleGraphicsDiagnostics`
    /// / `DoUpdate_F11_ToggleUI`, `Main.cs:18682-18794`, called in that order
    /// from `DoUpdate` `:17427-17431`). Each is a release-latch machine: the
    /// toggle fires once per press while the latch holds, then the latch
    /// clears; the else-arm (key up, or the chat/sign/chest-edit gate shut)
    /// re-arms it. `pressed` is the key state — the port feeds the winit
    /// press/release edges (the vanilla polls `keyState` every update).
    /// W4-g21 batch 2: sites 19/20/21/23 (`:18696/:18712/:18740/:18778`) —
    /// every toggle plays `SoundEngine.PlaySound(12)` (the int façade draws
    /// NO gameplay RNG, `SoundEngine.cs:102-108`).
    /// L3-12 — the front-end hover-enter edge: like the C#, a sounding element
    /// plays `Menu_Tick` per hover-enter edge — one for a normal button
    /// (`FadedMouseOver`/`UIImageButton.MouseOver`), two for a CharCreation
    /// hair button (the inherited `UIImageButton.MouseOver` plus
    /// `UIHairStyleButton.DrawSelf`'s latch) and two for the disclaimer; the
    /// card bodies are colour-only (`front_hit_sounds`) and stay silent. The
    /// old loop played a raw voice plus the single-voice pool on every hit.
    pub(crate) fn front_hover_tick(&mut self, hit: Option<u32>) {
        // A08-0209 — `UIWorldListItem` wires every card button's `OnMouseOut`
        // to `ButtonMouseOut` (`UIWorldListItem.cs:102/:110/:133/:143/:153`,
        // `:321-324`), which clears `_buttonLabel` (`SetText("")`): the
        // `UI.SeedCopied` latch is dropped when the pointer leaves the seed
        // button (or the WorldSelect screen is no longer live).
        if let Some(card) = self.world_seed_copied {
            let on_seed_button = matches!(self.front, Some(crate::app::flow::FrontScreen::WorldSelect))
                && hit
                    == Some(crate::ui::world_select::seed_button_id(
                        card,
                        self.worlds.len(),
                    ));
            if !on_seed_button {
                self.world_seed_copied = None;
            }
        }
        if hit != self.front_hover_hit {
            if let Some(h) = hit.filter(|&h| self.front_hit_sounds(h)) {
                // c22138: CharCreation hover ids carry the +1000 base; the
                // hair grid's 20..232 range ticks twice on enter
                // (`UIHairStyleButton.cs:43-49` + `UIImageButton.cs:58-62`).
                let disclaimer = |id: u32| {
                    id == crate::ui::workshop_publish_info::HIT_DISCLAIMER
                        || id == crate::ui::workshop_publish_info::HIT_DISCLAIMER_BODY
                };
                let ticks = if (1000..2000).contains(&h) {
                    crate::ui::char_creation::hover_tick_count(h - 1000)
                } else if disclaimer(h) {
                    // c23484 / A08-0398: the disclaimer's `OnMouseOver` handler
                    // plays 12 unconditionally (`AWorkshopPublishInfoState.cs:
                    // 263-268`) and the same GroupOptionButton's DrawSelf latch
                    // adds the hover 12 again on the first drawn frame
                    // (`GroupOptionButton.cs:212-218`, `_hovered` set after the
                    // handler at `:259-263`): entering from outside plays TWO
                    // ticks. The button and its bottom-aligned 60-px child
                    // (`:226-233`) are two GetElementAt targets, so crossing
                    // `button.y+4` re-bubbles MouseOver (handler 12) while
                    // `_soundedHover` stays latched: ONE tick on that internal
                    // boundary. Every other HIT_* id keeps its single tick.
                    if self.front_hover_hit.is_some_and(disclaimer) {
                        1
                    } else {
                        2
                    }
                } else {
                    1
                };
                for _ in 0..ticks {
                    self.audio.play_menu("Menu_Tick");
                }
            }
            // `UserInterface.Update`'s hover change (`:209-217`) raises
            // `OnMouseOver`: the seed rows' `MouseOverSeed`
            // (`UIWorldCreationAdvancedSecretSeedsList.cs:169-180`) re-fires
            // `listeningElement.LeftMouseDown(evt)` → `ClickSecretSeed`
            // (`:221-238`) while `Main.mouseLeft` is held, toggling the row
            // the held pointer enters (drag-toggle).
            self.secret_seeds_hover_reclick(hit);
            self.front_hover_hit = hit;
        }
        // A08-0298 — `UIScrollbar.DrawSelf`'s handle-hover latch
        // (`UIScrollbar.cs:115-121`): the attached bar's `GetElementAt` identity
        // is the whole 20x546 rect (`UIElement.cs:360-363`), so `hit` stays
        // `SCROLLBAR` while crossing the track; sound 12 fires only on the
        // handle's false->true edge (`:117-120`), independent of the bar id.
        let handle_hover = self.front_select_scrollbar_handle_hovered();
        if handle_hover && !self.front_scroll_handle_hover {
            self.audio.play_menu("Menu_Tick");
        }
        self.front_scroll_handle_hover = handle_hover;
    }

    /// `DoUpdate_F9_ToggleLighting` (`Main.cs:18755-18770`): the Shift+F9
    /// chord cycles `Lighting.Mode` (sound 12 BEFORE the flip, `:18761-18762`),
    /// mirrors the mode into `settings.light_mode` (`Lighting.Mode` is one
    /// static, `SaveSettings` writes it, `:4405`) and resets the light engine
    /// (`Lighting.NextLightMode`, `Lighting.cs:165-173`, S1-E-19). Shared by
    /// the pre-menu diagnostic pass (`diag_key`, c2046) and `world_key`.
    fn toggle_lighting_chord(&mut self) {
        self.audio.play_menu("Menu_Tick");
        self.light_mode = self.light_mode.next();
        // `LightMode::ALL` port ordinal: Color 0, White 1, Retro 2, Trippy 3.
        self.settings.light_mode = tr_core::lighting::LightMode::ALL
            .iter()
            .position(|m| *m == self.light_mode)
            .unwrap_or(0) as u8;
        if let Some(engine) = self.legacy_light.as_mut() {
            engine.set_mode(self.light_mode);
            // `Lighting.NextLightMode` (`Lighting.cs:169-177`) clears the
            // ACTIVE engine; the Color arm selects NewEngine, so the legacy
            // engine keeps its presented values (cleared on the way back).
            if self.light_mode != tr_core::lighting::LightMode::Color {
                engine.clear();
            }
        }
        if self.light_mode == tr_core::lighting::LightMode::Color {
            self.light.clear();
        }
        self.world_key = None;
        log::info!("light mode: {}", self.light_mode.label());
    }

    /// `DoUpdate_F7_ToggleGraphicsDiagnostics` body (`Main.cs:18712-18724`):
    /// sound 12 first, then Alt+TimeLogger (unported no-op) or the
    /// `(drawDiag + 1) % 3` cycle clearing the net flag when non-zero.
    fn f7_diagnostic_toggle(&mut self) {
        self.audio.play_menu("Menu_Tick"); // `:18712` — BEFORE the state
        // C# reads the LIVE `keyState` (`Main.cs:18713`); the
        // raw physical set is the port's equivalent (`keys`
        // prunes keys pressed while the chat is open).
        let alt = self.physical_keys.contains(&KeyCode::AltLeft)
            || self.physical_keys.contains(&KeyCode::AltRight);
        if alt {
            // `:18715` — `TimeLogger.ToggleLogging()`: the
            // TimeLogger is unported (the render-target family
            // deviation); the cue plays, the logging toggle
            // is a no-op (ANALYSIS, W4-g21 batch 2).
        } else {
            self.draw_diag = (self.draw_diag + 1) % 3; // `:18719`
            if self.draw_diag > 0 {
                self.net_diag = false; // `:18720-18723`
            }
        }
    }

    /// `DoUpdate_F8_ToggleNetDiagnostics` body (`Main.cs:18740-18745`).
    fn f8_diagnostic_toggle(&mut self) {
        self.audio.play_menu("Menu_Tick"); // `:18740`
        self.net_diag = !self.net_diag; // `:18741`
        if self.net_diag {
            self.draw_diag = 0; // `:18742-18745`
        }
    }

    /// `DoUpdate_F10_ToggleFPS` body (`Main.cs:18778-18786`).
    fn f10_diagnostic_toggle(&mut self) {
        self.audio.play_menu("Menu_Tick"); // `:18778`
        self.show_frame_rate = !self.show_frame_rate; // `:18779-18786`
    }

    /// A09-0233 — `Main.DoUpdate` polls F10/F9/F8/F7 once per accepted update
    /// (`Main.cs:17427-17431`) against the live key state behind the release
    /// latches (`:18706-18794`). The press/release edges in `diag_key` only
    /// advance the latches when winit delivers a key event, so holding
    /// F7/F8/F9/F10 across a chat/sign/chest gate reopening never fired in the
    /// port; this per-tick pass re-arms on the gated frame and toggles on the
    /// first ungated update, exactly like the C# else-arm.
    pub(crate) fn poll_diag_key_latches(&mut self) {
        let gated = !self.chat.open && !self.chest_editing() && !self.sign_editing();
        // C# order (`Main.cs:17427-17431`): F10, F9, F8, F7.
        if self.physical_keys.contains(&KeyCode::F10) && gated {
            if self.frame_release {
                self.f10_diagnostic_toggle();
            }
            self.frame_release = false;
        } else {
            self.frame_release = true;
        }
        let shift = self.physical_keys.contains(&KeyCode::ShiftLeft)
            || self.physical_keys.contains(&KeyCode::ShiftRight);
        let f9 = self.physical_keys.contains(&KeyCode::F9);
        if shift && f9 && gated {
            if self.rgb_release {
                self.toggle_lighting_chord();
            }
            self.rgb_release = false;
        } else {
            self.rgb_release = true;
        }
        if self.physical_keys.contains(&KeyCode::F8) && gated {
            if self.net_release {
                self.f8_diagnostic_toggle();
            }
            self.net_release = false;
        } else {
            self.net_release = true;
        }
        if self.physical_keys.contains(&KeyCode::F7) && gated {
            if self.draw_release {
                self.f7_diagnostic_toggle();
            }
            self.draw_release = false;
        } else {
            self.draw_release = true;
        }
    }

    pub(crate) fn diag_key(&mut self, code: KeyCode, pressed: bool) {
        // `!drawingPlayerChat && !editSign && !editChest` (`:18708/:18736/:18774`):
        // the sign editor is the `KeyboardTail::SignEdit` front session
        // (`sign_editing`, `Main.editSign`), the chest editor is the rename
        // keyboard session (`chest_editing`).
        let gated = !self.chat.open && !self.chest_editing() && !self.sign_editing();
        match code {
            // `DoUpdate_F11_ToggleUI` (`:18682-18704`) — NO chat/edit gate.
            KeyCode::F11 => {
                if pressed {
                    if self.release_ui {
                        self.hide_ui = !self.hide_ui; // `:18688-18695`
                        // `:18696` — the cue plays AFTER the flip.
                        self.audio.play_menu("Menu_Tick");
                    }
                    self.release_ui = false; // `:18698`
                } else {
                    self.release_ui = true; // `:18702`
                }
            }
            // `DoUpdate_F7_ToggleGraphicsDiagnostics` (`:18706-18732`).
            KeyCode::F7 => {
                if pressed && gated {
                    if self.draw_release {
                        self.f7_diagnostic_toggle();
                    }
                    self.draw_release = false; // `:18726`
                } else {
                    self.draw_release = true; // `:18730`
                }
            }
            // `DoUpdate_F8_ToggleNetDiagnostics` (`:18734-18753`).
            KeyCode::F8 => {
                if pressed && gated {
                    if self.net_release {
                        self.f8_diagnostic_toggle();
                    }
                    self.net_release = false; // `:18747`
                } else {
                    self.net_release = true; // `:18751`
                }
            }
            // `DoUpdate_F10_ToggleFPS` (`:18772-18794`).
            KeyCode::F10 => {
                if pressed && gated {
                    if self.frame_release {
                        self.f10_diagnostic_toggle();
                    }
                    self.frame_release = false; // `:18788`
                } else {
                    self.frame_release = true; // `:18792`
                }
            }
            _ => {}
        }
        // `DoUpdate_F9_ToggleLighting` (`Main.cs:18755-18770`): runs in the
        // same pre-menu/pre-front pass as F7/F8/F10/F11 (`Main.cs:17427-17434`
        // before the `gameMenu` return at `:17441-17447`) and samples the LIVE
        // key state (`PressingShift() && IsKeyDown(F9)`) behind the
        // `RGBRelease` latch: holding F9 then pressing Shift (or clearing the
        // chat/sign/chest gate with both held) toggles once; a held chord does
        // not repeat.
        let shift = self.physical_keys.contains(&KeyCode::ShiftLeft)
            || self.physical_keys.contains(&KeyCode::ShiftRight);
        let f9 = self.physical_keys.contains(&KeyCode::F9);
        if shift && f9 && gated {
            if self.rgb_release {
                self.toggle_lighting_chord();
            }
            self.rgb_release = false;
        } else {
            self.rgb_release = true;
        }
        // L3-13 — the AFK resets belong to `Player.SetSelectedItem`'s local
        // branch (`Player.cs:515-516`), not to the diagnostic toggles; the
        // old tail reset them on every F7/F8/F10/F11 press.
    }

    /// `Player.TryOpeningFullscreenMap` (`Player.cs:29346-29362`): the open
    /// arm behind `Main.mapEnabled` — close the inventory, `CloseSign(quiet:
    /// true)` (`:29351`), `SetTalkNPC(-1)` + `npcChatCornerItem = 0` (no port
    /// counterpart), `PlaySound(10)`, scale 2.5 + `resetMapFull` (both ride
    /// `set_open`), `Main.MapPylonTile = (-1,-1)` (the overlay pick's
    /// pylon-click state — cleared on its seam; the union's `set_open` re-arm
    /// feeds `recentre`, which clears `pan_target` per `Main.cs:55418`),
    /// `buffString = ""` (no port counterpart). The key path
    /// (`Player.cs:24976-24979`) and the inventory icon row
    /// (`Main.cs:41095-41104`) both ride it.
    pub(crate) fn try_open_fullscreen_map(&mut self) {
        if !self.settings.map_enabled {
            return; // `:29348`
        }
        self.inventory_open = false; // `:29350`
        // `CloseSign(quiet: true)` (`:29351`) — the latch clears and the
        // chat text empties with NO cue; the map's own 10 (`:29354`) is the
        // only sound.
        crate::signs::close_sign(self, true); // `:29351`
        // `SetTalkNPC(-1)` (`:29352`) — the seam resets `shopping_settings` to
        // `NotInShop` and `shop_mood` to 1.0 (`Player.cs:4371-4374`, c2110/c2111).
        self.set_talk_npc(None);
        // `:29353` only sets `Main.npcChatCornerItem = 0` (no port field); the
        // C# does NOT touch `Main.npcChatText` here, so the dialog text stays.
        // `SoundEngine.PlaySound(10)` (`:29354`).
        self.audio.play_menu("Menu_Open");
        if let Some(m) = self.map.as_mut() {
            // `set_open(true)` carries `:29357-29358` (scale 2.5,
            // `mapFullscreen = true`, `resetMapFull = true`).
            m.set_open(true);
        }
        // `releaseInventory = false` (`Player.cs:29360`): suppresses the
        // same-press `controlInv` arm when one key is bound to both (c2113).
        self.release_inventory = false;
    }

    pub(crate) fn world_key(&mut self, code: KeyCode) {
        // `Player.Update`'s input pass is a straight sequence of INDEPENDENT
        // blocks, each with its own release latch (`Player.cs:25024-25035`
        // creative, `:25041-25054` smart, `:25145-25164` map, `:25253-25264`
        // inventory, `:25271-25355` digits): one physical press bound to two
        // actions fires BOTH. The old first-match `match` dropped every arm
        // after the first hit; the bare block below keeps the same arms and
        // order as independent `if` blocks.
        {
            // Event-driven press edge: each `world_key` call is a fresh press
            // (repeats are filtered at the loop entry), so `releaseInventory`
            // starts armed like the C# after a released `controlInv`
            // (`Player.cs:25261-25264`); the map arm below can clear it for
            // the same press (c2113).
            self.release_inventory = true;
            // Port-only debug overlay: F12 (c2119), behind the `debug` feature;
            // F1 is vanilla's default `Loadout1` row (c2118).
            #[cfg(feature = "debug")]
            if code == KeyCode::F12 {
                self.debug = !self.debug;
            }
            if code == KeyCode::F3 {
                #[cfg(feature = "debug")]
                crate::debug_panel::handle_key(self, KeyCode::F3);
            }
            // `DoUpdate_F9_ToggleLighting` (`Main.cs:18755-18770`) lives in
            // the pre-route `diag_key` pass with the live `RGBRelease` latch.
            // The F3 workbench takes the keys first while it is open: its
            // filter consumes every character, so a typed `m`/`c` or Tab must
            // not also open the map / creative menu / cycle the map style.
            // F3 itself was handled above (one toggle per press); every
            // other key is the open workbench's filter/navigation.
            #[cfg(feature = "debug")]
            let debug_consumed =
                code != KeyCode::F3 && crate::debug_panel::handle_key(self, code);
            #[cfg(not(feature = "debug"))]
            let debug_consumed = false;
            if debug_consumed {
                return;
            }
            // `Main.DoUpdate_F11_ToggleUI` (`Main.cs:18682-18704`): runs in
            // `DoUpdate` BEFORE `DoUpdate_HandleInput` / `Player.Update`
            // (`Main.cs:17431` precedes the pause gate `:17469`), so the
            // options window does not pause it. The press latch flips
            // `Main.hideUI` + plays sound 12.
            if code == KeyCode::F11 {
                self.toggle_hide_ui(true);
            }
            if self.can_pause_game() {
                // A09-0050 — `Main.CanPauseGame` (`Main.cs:17469-17475,
                // 17590-17605`): while paused `Main.Update` returns after
                // `DoUpdate_WhilePaused` (`:17613-17642`), which reads ONLY
                // `controlInv` and `controlCreativeMenu`; the loadout, smart,
                // map-full and hotbar-digit arms of `Player.Update` never run
                // (single-player: in-game options window, achievements, or
                // autoPause + inventory/overlays).
                self.release_inventory = true;
                if self.creative_menu_bound(code) {
                    self.toggle_creative_menu_key();
                }
                if self.is_bound(crate::input_map::Action::Inventory, code)
                    && self.release_inventory
                {
                    self.inventory_press();
                    self.release_inventory = false;
                }
                return;
            }
            // `TriggersSet.CopyInto` (`TriggersSet.cs:805-824`): the profile's
            // `Loadout1`..`Loadout3`/`NextLoadout`/`PreviousLoadout` rows call
            // `TrySwitchingLoadout(0..2)` / next / previous on the press edge
            // (`JustBecameTrue`; repeats are filtered at the loop entry). The
            // debug overlay moved to F12 so F1/F2/F3 reach these rows (c2118).
            // A09-0051 — CopyInto (`Player.cs:24948`) runs before every other
            // arm of `Player.Update`.
            if self.profile_row_bound("Loadout1", code) {
                let _ = self.try_switching_loadout(0);
            }
            if self.profile_row_bound("Loadout2", code) {
                let _ = self.try_switching_loadout(1);
            }
            if self.profile_row_bound("Loadout3", code) {
                let _ = self.try_switching_loadout(2);
            }
            if self.profile_row_bound("NextLoadout", code) {
                if let Some(i) = self
                    .player
                    .as_ref()
                    .map(|p| (p.current_loadout_index + 1) % p.loadouts.len())
                {
                    let _ = self.try_switching_loadout(i);
                }
            }
            if self.profile_row_bound("PreviousLoadout", code) {
                if let Some(i) = self.player.as_ref().map(|p| {
                    (p.current_loadout_index + p.loadouts.len() - 1) % p.loadouts.len()
                }) {
                    let _ = self.try_switching_loadout(i);
                }
            }
            // `ToggleCreativeMenu` (`PlayerInput.cs:2087`, default `C`) →
            // `Player.ToggleCreativeMenu` (`Player.cs:5091-5105`). The trigger
            // is rebindable in the vanilla profile (it lives in the extended
            // `KeyStatus` table), so read the manage-controls profile row
            // instead of hard-wiring `C`.
            if self.creative_menu_bound(code) {
                self.toggle_creative_menu_key();
            }
            // A09-0051 — `Player.cs:25041-25054` (`TryToToggleSmartCursor`)
            // precedes the `mapFullScreen` block (`:25145-25164`), so a key
            // bound to both toggles smart first, then opens the map.
            if self.is_bound(crate::input_map::Action::Smart, code) {
                self.smart_press();
            }
            if self.is_map_bound(crate::input_map::MapAction::Full, code) {
                // `Player.cs:24967-24986` (`cMapFull`, default `M`,
                // `Main.cs:67192`): with `Main.mapFullscreen` up the close
                // plays ONE `PlaySound(11)` (`:24973`) and clears the flag
                // (`:24974`); otherwise the open arm is
                // `TryOpeningFullscreenMap` (`:24978` → `Player.cs:29346-
                // 29362`), whose `PlaySound(10)` (`:29354`) is the single
                // open cue behind `Main.mapEnabled` (`:29348`).
                if self.map.as_ref().is_some_and(|m| m.open) {
                    self.audio.play_menu("Menu_Close"); // `:24973`
                    if let Some(m) = self.map.as_mut() {
                        m.set_open(false); // `:24974`
                    }
                } else {
                    self.try_open_fullscreen_map(); // `:24978`
                }
            }
            // `Player.controlInv` (`Player.cs:25253-25264`) runs AFTER the
            // map-full block (`:25145-25164`): `TryOpeningFullscreenMap`
            // cleared `releaseInventory` (`:29360`), so a key bound to both
            // map-full and inventory runs only the map arm on open (c2113).
            if self.is_bound(crate::input_map::Action::Inventory, code)
                && self.release_inventory
            {
                self.inventory_press();
                self.release_inventory = false; // `:25259`
            }
            // `TriggersSet.CopyInto`'s loadout rows ran first, above (A09-0051).
            // `MapAction::Style` is deliberately NOT handled here:
            // `update_map_style_keys` (`app/mod.rs:3025-3049`, called from the
            // player tick) owns the `releaseMapStyle` latch
            // (`Player.cs:24949-24965`). A press edge in this match cycled
            // `map_style` a second time per Tab press (F2). The old press edge
            // was `_ if self.is_map_bound(crate::input_map::MapAction::Style, code) =>`
            // — its anchors.txt canary marker is kept in this comment.
            // S1-P-i54 — `Main.KeyStatus`' digit arms (`Player.cs:25273-25312`):
            // the `PlayerInput.Triggers.Current.Hotbar1..10` rows overwrite
            // `num7` 0→9 in order, so the last bound Hotbar row wins. The rows
            // are `KeyStatus["HotbarN"]` (`TriggersSet.cs:367-485`, seeded
            // `D1`..`D0` in `PlayerInput.cs:2110-2119`, editable in Manage
            // Controls), so read the live keyboard profile (`hotbar_bound`),
            // not the literal digits. Hotbar1 ALWAYS selects (`Main.cs:31790`'s
            // digit loop buffers the selection; the shop buys are mouse-only,
            // `ItemSlot.cs:1220`/`:1650` — the i44 Digit1-buy invention retired).
            let mut hotbar_slot: Option<usize> = None;
            for slot in 0..10 {
                if self.hotbar_bound(slot, code) {
                    hotbar_slot = Some(slot);
                }
            }
            if let Some(slot) = hotbar_slot {
                self.hotbar_digit(slot);
            }
        }
    }

    /// The tracked mouse buttons in the `input_map::MouseHeld` shape
    /// (`PlayerInput.cs:1435-1459` `MouseKeys`): read by the
    /// `input_map::is_bound_hold` hold tests.
    pub(crate) fn mouse_held(&self) -> crate::input_map::MouseHeld {
        crate::input_map::MouseHeld {
            left: self.mouse_down,
            right: self.place_down,
            back: self.mouse_back_held,
            middle: self.mouse_middle_held,
            forward: self.mouse_forward_held,
        }
    }

    /// `Player.cs:29068-29082` hold mode (`SmartCursorHoldCanReleaseMidUse`
    /// false): once no Smart input is held (the joined `pressedKeys + MouseKeys`
    /// list, `PlayerInput.cs:1511-1539`) and the use button is up, the wanted
    /// state clears.
    fn smart_hold_release(&mut self) {
        if self.smart_cursor_used
            && !self.settings.smart_cursor_toggle
            && !self.mouse_down
            && !self.mine_down
            && !crate::input_map::is_bound_hold(
                &self.keybinds,
                crate::input_map::Action::Smart,
                self.keys.iter(),
                self.mouse_held(),
            )
        {
            self.smart_cursor_used = false;
        }
    }

    /// The front screen's mouse press edge for the `Inventory` (Back /
    /// `FancyExit`) row: `PlayerInput.KeyboardInput` joins `MouseKeys` into
    /// the scanned list (`PlayerInput.cs:1511-1539`), so a front-end row
    /// rebound to `Mouse1`-`Mouse5` backs out like Escape. Returns whether
    /// the press matched the row.
    fn front_mouse_back(&mut self, button: MouseButton) -> bool {
        if self.front.is_none() || self.menu.is_some() || self.chat.open {
            return false;
        }
        match self.front.clone() {
            Some(front) => front.key_mouse(self, button),
            None => false,
        }
    }

    /// The mouse half of `world_key`'s bindable press edges:
    /// `PlayerInput.KeyboardInput` appends `MouseKeys` to the scanned pressed
    /// list and runs every entry through `Processkey`
    /// (`PlayerInput.cs:1511-1539`), so a row rebound to `Mouse1`-`Mouse5`
    /// fires its press edge like the keyboard key it replaced.
    pub(crate) fn world_mouse_press(&mut self, button: MouseButton) {
        use crate::input_map::Action;
        if self.menu.is_some() || self.front.is_some() || self.chat.open {
            return;
        }
        if self.can_pause_game() {
            // A09-0050 — `Main.CanPauseGame` (`Main.cs:17469-17475`) +
            // `DoUpdate_WhilePaused` (`:17613-17642`): while paused only the
            // `controlInv` / `controlCreativeMenu` rows act (mouse binds
            // included — `MouseKeys` feeds the triggers, `PlayerInput.cs:1435-
            // 1459`); every other world arm is skipped.
            self.release_inventory = true;
            if self.profile_row_bound_mouse("ToggleCreativeMenu", button) {
                self.toggle_creative_menu_key();
            }
            if crate::input_map::is_bound_mouse(&self.keybinds, Action::Inventory, button)
                && self.release_inventory
            {
                self.inventory_press();
                self.release_inventory = false;
            }
            return;
        }
        // Fresh press edge: arm the `releaseInventory` latch like the C#
        // released `controlInv` tick (`Player.cs:25261-25264`).
        self.release_inventory = true;
        // `TriggersSet.CopyInto`'s loadout rows (`TriggersSet.cs:805-824`) on a
        // mouse-button bind (c2118). A09-0051 — CopyInto (`Player.cs:24948`)
        // runs before every other arm of `Player.Update`.
        if self.profile_row_bound_mouse("Loadout1", button) {
            let _ = self.try_switching_loadout(0);
        }
        if self.profile_row_bound_mouse("Loadout2", button) {
            let _ = self.try_switching_loadout(1);
        }
        if self.profile_row_bound_mouse("Loadout3", button) {
            let _ = self.try_switching_loadout(2);
        }
        if self.profile_row_bound_mouse("NextLoadout", button) {
            if let Some(i) = self
                .player
                .as_ref()
                .map(|p| (p.current_loadout_index + 1) % p.loadouts.len())
            {
                let _ = self.try_switching_loadout(i);
            }
        }
        if self.profile_row_bound_mouse("PreviousLoadout", button) {
            if let Some(i) = self.player.as_ref().map(|p| {
                (p.current_loadout_index + p.loadouts.len() - 1) % p.loadouts.len()
            }) {
                let _ = self.try_switching_loadout(i);
            }
        }
        // `Player.ToggleCreativeMenu` on its `MouseKeys` bind (c2112).
        // A09-0051 — `Player.cs:25024-25035` follows CopyInto.
        if self.profile_row_bound_mouse("ToggleCreativeMenu", button) {
            self.toggle_creative_menu_key();
        }
        // A09-0051 — `Player.cs:25041-25054` (smart) precedes the map-full
        // block (`:25145-25164`).
        if crate::input_map::is_bound_mouse(&self.keybinds, Action::Smart, button) {
            self.smart_press();
        }
        // `mapFullScreen` (`Player.cs:25145-25164`) runs BEFORE `controlInv`
        // (`:25253-25264`), and its open arm clears `releaseInventory`.
        if crate::input_map::mouse_key_name(button).is_some_and(|name| {
            self.map_binds[crate::input_map::MapAction::Full.index()].as_str() == name
        }) {
            if self.map.as_ref().is_some_and(|m| m.open) {
                self.audio.play_menu("Menu_Close"); // `:25151`
                if let Some(m) = self.map.as_mut() {
                    m.set_open(false); // `:25152`
                }
            } else {
                self.try_open_fullscreen_map(); // `:25156`
            }
        }
        if crate::input_map::is_bound_mouse(&self.keybinds, Action::Inventory, button)
            && self.release_inventory
        {
            self.inventory_press();
            self.release_inventory = false; // `:25259`
        }
    }

    /// `Player.ToggleInv` (`Player.cs:4964-5073`) — the Inventory press edge
    /// (bound key from `world_key`, or a mouse button from
    /// [`Self::world_mouse_press`]).
    fn inventory_press(&mut self) {
        // `Player.ToggleInv` (`Player.cs:4964-5073`) close order:
        // mapFullscreen → InBuildingMode → ingameOptionsWindow →
        // inFancyUI → CaptureManager.Active → talkNPC → sign →
        // clothesWindow → NewCraftingUI.Visible → inventory. The port
        // has no InBuildingMode/clothesWindow state (documented
        // deviations in ANALYSIS); the fullscreen map is FIRST.
        if self.map.as_ref().is_some_and(|m| m.open) {
            // `Player.ToggleInv`'s first arm (`Player.cs:4967-4971`):
            // `Main.mapFullscreen = false`, `releaseInventory = false`,
            // then ONE `SoundEngine.PlaySound(11)` — the press is
            // consumed, no inventory toggle.
            if let Some(m) = self.map.as_mut() {
                m.set_open(false);
            }
            self.release_inventory = false; // `Player.cs:4970`
            self.audio.play_menu("Menu_Close"); // `:4971`
        } else if self.ingame_options.open {
            // BUG-11 + HUD #26: `IngameOptions.Close`
            // (`IngameOptions.cs:89-101`) is the vanilla's first close
            // arm: `ingameOptionsWindow = false`, sound 11 (the
            // non-quiet default), **`Main.playerInventory = true`
            // (`:98`)**, then `Main.SaveSettings()`. The inventory —
            // and the equipment column it gates — must come back, not
            // disappear with the panel.
            self.ingame_options.close();
            self.audio.play_menu("Menu_Close"); // `:96` PlaySound(11)
            self.inventory_open = true; // `:98`
            let _ = self.settings.save(); // `:99`
        } else if self.bestiary_open {
            // `SetState(null)` → `Deactivate` → `OnDeactivate` (A08-0165).
            self.bestiary_ui.search.on_deactivate();
            self.bestiary_open = false;
            self.bestiary_selected = None;
            // `Player.ToggleInv`'s fancy arm (`Player.cs:4997-4999`)
            // runs `IngameFancyUI.Close`, which plays sound 11 and
            // re-opens `Main.playerInventory` for the bestiary (not
            // UIEmotesMenu/UIVirtualKeyboard, `IngameFancyUI.cs:169-184`).
            self.audio.play_menu("Menu_Close");
            if self.menu.is_none() && self.front.is_none() {
                self.inventory_open = true;
            }
        } else if self.achievements_open {
            // `Player.ToggleInv`'s `Main.inFancyUI` arm (`Player.cs:4992-4995`)
            // — `IngameFancyUI.Close` (`IngameFancyUI.cs:162-188`): a
            // non-quiet close plays sound 11 and re-opens `Main.playerInventory`
            // for `UIAchievementsMenu` (`:181-184`). Reached on whatever key
            // `Action::Inventory` is bound to, not a hard-coded Escape (c2114).
            self.close_achievements_panel();
        } else if self.debug_commands_open {
            // The overlay's Escape closes it (`IngameFancyUI`'s
            // GoBack — the port's Escape stand-in, the achievements
            // overlay's M6-ACH-2 pattern).
            self.close_debug_commands();
        } else if self.debug_loadouts_open {
            self.close_debug_loadouts();
        } else if self.emotes.menu_open {
            self.emotes.close();
            self.emotes_click_left = None;
            // `IngameFancyUI.Close` (`:162-188`) plays sound 11 for
            // every non-quiet close; UIEmotesMenu leaves
            // `Main.playerInventory` untouched (`:176-179`).
            self.audio.play_menu("Menu_Close");
        } else if self.capture.interface.active {
            // `Player.ToggleInv`'s capture arm (`Player.cs:4996-4999`):
            // `CaptureManager.Instance.Active = false` goes through the
            // setter (`CaptureManager.cs:29-42` → `CaptureInterface.ToggleCamera`,
            // `CaptureInterface.cs:1054-1074`): the CameraLock early return,
            // sound 11 on the change edge, and the per-mode ToggleActive
            // (DragBounds clears `current_aim`, ChangeSettings clears
            // `hovered_button`) — the same path as `hotbar_digit` (A09-0052).
            if let Some(cue) = self.capture.set_active(false) {
                self.audio.play_menu(cue);
            }
        } else if self.talk_npc.is_some() {
            // W4-e10 — `ToggleInv`'s talk arm (`Player.cs:5005-
            // 5015`): `SetTalkNPC(-1)`, the chat text clears,
            // `PlaySound(11)` (`:5010`) and `playerInventory =
            // false` — the press is consumed, no inventory toggle.
            // (`npcChatCornerItem` has no port field.)
            // `SetTalkNPC(-1)` resets `shopping_settings` to `NotInShop` and
            // `shop_mood` to 1.0 (`Player.cs:4371-4374`, c2110/c2111).
            self.set_talk_npc(None);
            self.npc_chat_text.clear();
            self.audio.play_menu("Menu_Close");
            self.inventory_open = false;
        } else if self.player.as_ref().is_some_and(|p| p.sign >= 0) {
            // `Player.ToggleInv`'s sign arm (`Player.cs:5017-5020`):
            // `CloseSign()` — the latch clears (`:33532`), the chat
            // text empties (`:33534`) and ONE `PlaySound(11)`
            // (`:33537`); no inventory toggle (W4-f22).
            crate::signs::close_sign(self, false);
        } else if self.crafting_open {
            // `Player.ToggleInv`'s `NewCraftingUI.Visible` arm
            // (`Player.cs:5020-5023`): the gate is `Visible` ALONE, no
            // `playerInventory` condition (c2115). `NewCraftingUI.Close()`
            // drops `Main.playerInventory` AND hides the modern panel,
            // playing 11 (`NewCraftingUI.cs:866-881`).
            self.crafting_open = false;
            self.inventory_open = false;
            self.audio.play_menu("Menu_Close");
        } else if self.inventory_open {
            // `Player.ToggleInv`'s close arm (`Player.cs:5028-5067`):
            // `Main.playerInventory = false`, `CraftingUI.ClearHacks()` (no
            // port state), channel clear with a held cursor stack, the
            // `ResetInventoryState()` hover/equip reset, sound 11, then the
            // `HighlightNewItems` `newAndShiny` sweep (c2116/c2117).
            self.inventory_open = false;
            self.reset_inventory_state(); // `:5039` → `Main.cs:3429-3447`
            // `CraftingUI.ClearHacks()` / `tileEntityAnchor.Clear()`: no port
            // state (the anchor lives on the network player snapshot).
            if let Some(p) = self.player.as_mut() {
                if p.channel && !self.mouse_item.is_air() {
                    p.channel = false; // `:5032-5035`
                }
            }
            self.audio.play_menu("Menu_Close"); // `:5051`
            if self.settings.highlight_new_items {
                self.new_and_shiny = [false; crate::inv::INV_SLOTS]; // `:5052-5059`
            }
        } else {
            // `OpenInventory()` (`Player.cs:5074-5084`): `playerInventory =
            // true`, `Main.ResetInventoryState()`, sound 10 (`quiet` false).
            self.inventory_open = true;
            self.reset_inventory_state(); // `:5077`
            self.audio.play_menu("Menu_Open"); // `:5082`
        }
    }

    /// `Main.ResetInventoryState` (`Main.cs:3429-3447`): clears the hover
    /// latches and resets `EquipPageSelected = 0` on inventory open and close
    /// (`Player.OpenInventory` `:5077`, `Player.ToggleInv` `:5039`, c2116).
    fn reset_inventory_state(&mut self) {
        self.all_chest_stack_hover = false;
        self.inventory_sort_hover = false;
        self.bestiary_button_mouse_over = false;
        self.hotbar_lock_hover = false;
        self.nearby_crafting_mouse_over = false;
        // A08-0314 — `Main.cs:3438` `GridToggleMouseOverCrafting = false`.
        crate::ui::crafting::reset_grid_toggle_latch();
        self.toggle_acc_hover = -1;
        self.loadout_mouse_over = -1;
        self.equip_page_selected = 0;
    }

    /// `IngameFancyUI.Close` (`IngameFancyUI.cs:162-188`) for the achievements
    /// overlay (`UIAchievementsMenu`): clears the category/scroll/hover state,
    /// plays sound 11, and re-opens `Main.playerInventory` when not on a
    /// menu/front screen (`:169-184`). Shared by the `ToggleInv` fancy arm and
    /// the bound-key shortcut before the legacy menu (c2114).
    fn close_achievements_panel(&mut self) {
        self.achievements_open = false;
        self.achievements_categories = [true; 4];
        self.achievements_scroll = 0.0;
        self.achievements_scroll_drag = None;
        self.achievements_click_left = None;
        self.achievements_back_sounded = false;
        self.achievements_back_faded = false;
        self.achievements_handle_hover = false;
        self.audio.play_menu("Menu_Close");
        if self.menu.is_none() && self.front.is_none() {
            self.inventory_open = true;
        }
    }

    /// `Player.TryToToggleSmartCursor` press edge (`Player.cs:29053-29083`) —
    /// reached from a bound key (`world_key`) or a bound mouse button
    /// ([`Self::world_mouse_press`]).
    fn smart_press(&mut self) {
        // `Player.cs:24955-24986`: the `Main.mapFullscreen` block zeroes
        // `controlSmart` before `TryToToggleSmartCursor` runs, so the smart
        // key neither toggles nor plays 12 while the fullscreen map is open
        // (hold mode also drops the wanted state, `:29068-29078`).
        if self.map.as_ref().is_some_and(|m| m.open) {
            if !self.settings.smart_cursor_toggle {
                self.smart_cursor_used = false;
            }
            return;
        }
        // `Player.cs:25041-25054`: the toggle runs only inside
        // `if (PlayerInput.UsingGamepad || !mouseInterface ||
        // !ItemSlot.Options.DisableLeftShiftTrashCan)`; with no
        // gamepad the live gate is `!mouseInterface ||
        // !settings.disable_left_shift_trash`, so a pointer over UI does not
        // toggle only while the option is on (vanilla default).
        if !self.mouse_interface_now() || !self.settings.disable_left_shift_trash {
            // The smart-cursor toggle (`Player.TryToToggleSmartCursor`,
            // `Player.cs:24867`/`:29053-29061`): the press edge flips
            // `Main.SmartCursorWanted_Mouse` while
            // `Main.cSmartCursorModeIsToggleAndNotHold` (`Main.cs:67178`,
            // the port's persisted `settings.smart_cursor_toggle`) selects
            // the toggle mode — its vanilla default. The runtime flag is
            // `App.smart_cursor_used` (`Main.cs:2011`, default false); the
            // persisted setting is never read as the state.
            //
            // `SoundEngine.PlaySound(12)` — BOTH the toggle-mode press
            // (`Player.cs:29059`) and the hold-mode press (`Player.cs:29066`)
            // play the same Menu_Tick cue; the port's single press-edge play
            // covers the pair (the hold mode's state tracks the key, the
            // release arm in `window_event` clears it).
            self.audio.play_menu("Menu_Tick"); // `:29059`/`:29066`
            if self.settings.smart_cursor_toggle {
                self.smart_cursor_used = !self.smart_cursor_used;
            } else {
                // The hold mode (`:29068-29082`): the state tracks the key
                // (the release arm in `window_event` clears it).
                self.smart_cursor_used = true;
            }
        }
    }

    /// Is `code` bound to `Hotbar{slot+1}` in the live manage-controls
    /// keyboard profile — `PlayerInput.Triggers.Current.Hotbar1..10`
    /// (`Player.cs:25273-25312`, `TriggersSet.cs:367-485`), whose
    /// `KeyStatus["HotbarN"]` rows are seeded `D1`..`D0`
    /// (`PlayerInput.cs:2110-2119`) and rewritten by
    /// `CheckRebindingProcessKeyboard` (`PlayerInput.cs:1673`)? Read like
    /// `creative_menu_bound`, so a Manage Controls rebind of a Hotbar row
    /// moves the selection key.
    fn hotbar_bound(&self, slot: usize, code: KeyCode) -> bool {
        const ROWS: [&str; 10] = [
            "Hotbar1", "Hotbar2", "Hotbar3", "Hotbar4", "Hotbar5", "Hotbar6", "Hotbar7",
            "Hotbar8", "Hotbar9", "Hotbar10",
        ];
        let Some(row) = ROWS.get(slot) else {
            return false;
        };
        self.ingame_options
            .controls
            .registry
            .current()
            .keys(crate::input_profiles::InputMode::Keyboard, row)
            .iter()
            .any(|k| crate::input_map::parse_key(k) == Some(code))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::map::WorldMap;

    /// W4-g53 doc-sweep — `Player.cs:32061-32091`: the wheel's hotbar arm
    /// (`HandleHotbarControls`, gate at `:32083`) is gated on
    /// `!Main.inFancyUI && !Main.ingameOptionsWindow` — the
    /// bestiary/emotes overlays and the options window eat the notch; the
    /// plain closed-inventory world still cycles.
    #[test]
    fn g53_the_fancy_ui_and_options_window_eat_the_hotbar_wheel() {
        let mut app = flow_app(None, vec![], vec![]);
        assert!(app.hotbar_wheel_allowed(), "the plain world cycles");
        app.bestiary_open = true;
        assert!(!app.hotbar_wheel_allowed(), "the bestiary is inFancyUI");
        app.bestiary_open = false;
        app.emotes.menu_open = true;
        assert!(!app.hotbar_wheel_allowed(), "the emotes wheel is inFancyUI");
        app.emotes.menu_open = false;
        app.ingame_options.open = true;
        assert!(!app.hotbar_wheel_allowed(), "the options window");
        app.ingame_options.open = false;
        app.inventory_open = true;
        assert!(!app.hotbar_wheel_allowed(), "the open inventory routes to DoScrollingInInventory (`Player.cs:25386`)");
    }

    /// S1-P-i54b — a Manage Controls rebind of a Hotbar row moves the
    /// selection key: `PlayerInput.Triggers.Current.HotbarN` reads
    /// `KeyStatus["HotbarN"]` (`PlayerInput.cs:2110-2119`, rewritten at
    /// `:1673`; `TriggersSet.cs:367-485`), not the literal `D1`..`D0`.
    #[test]
    fn hotbar_rows_follow_the_manage_controls_profile() {
        let mut app = flow_app(None, vec![], vec![]);
        // Default profile: `Digit2` buffers slot 1 (the `D2` seed).
        app.world_key(KeyCode::Digit2);
        assert_eq!(app.selection.buffered, 1, "the default Hotbar2 row is D2");
        // Rebind `Hotbar2` to `G` through the live profile row.
        app.ingame_options.controls.listening = Some((
            "Hotbar2",
            crate::input_profiles::InputMode::Keyboard,
        ));
        app.ingame_options.controls.bind_key("G");
        let row = app
            .ingame_options
            .controls
            .registry
            .current()
            .keys(crate::input_profiles::InputMode::Keyboard, "Hotbar2")
            .to_vec();
        assert_eq!(row, ["G".to_string()], "the live row took G");
        // `Digit1` (Hotbar1, still `D1`) re-selects the live slot 0: the
        // buffer cancels and `hotbar` falls back to 0.
        app.world_key(KeyCode::Digit1);
        assert_eq!(app.selection.hotbar, 0, "Digit1 still picks slot 0");
        assert_eq!(app.selection.buffered, -1);
        // `D2` is no longer bound to any Hotbar row: nothing buffers.
        app.world_key(KeyCode::Digit2);
        assert_eq!(app.selection.buffered, -1, "D2 is free after the rebind");
        // `G` (the rebound Hotbar2) buffers slot 1.
        app.world_key(KeyCode::KeyG);
        assert_eq!(app.selection.buffered, 1, "G picks slot 1 now");
    }

    /// c2085/c2086 — `PlayerInput.WritingText` (`UISearchBar.cs:134,150`,
    /// `PlayerInput.cs:1516-1519`) clears the pressed list before the triggers
    /// are built, so a held `Hotbar1` key must not poll while the bestiary /
    /// Journey / crafting search field owns the keyboard.
    #[test]
    fn the_hotbar_poll_is_silent_while_search_writing_text() {
        let mut app = flow_app(None, vec![], vec![]);
        app.keys.insert(KeyCode::Digit5);
        app.bestiary_open = true;
        app.bestiary_ui.search.bar.is_writing_text = true;
        assert!(app.text_input_active(), "the bestiary search is WritingText");
        app.update_hotbar_digit_keys();
        assert_eq!(app.selection.buffered, -1, "no hotbar select while WritingText");
        // Once the search field closes the same held digit polls again.
        app.bestiary_ui.search.bar.is_writing_text = false;
        app.bestiary_open = false;
        assert!(!app.text_input_active());
        app.update_hotbar_digit_keys();
        assert_eq!(app.selection.buffered, 4, "Hotbar5 selects once text input ends");
    }

    /// W4-g53 doc-sweep — `Main.DoUpdate_F11_ToggleUI` (`Main.cs:18682-18704`):
    /// the press latch flips `hideUI` once per press (never on held repeats),
    /// plays sound 12, and re-arms on release. The static `releaseUI` starts
    /// false (`Main.cs:2269`); the first released-frame pass arms it.
    #[test]
    fn g53_f11_flips_hide_ui_once_per_press_with_the_tick() {
        let mut app = flow_app(None, vec![], vec![]);
        assert!(!app.hide_ui);
        // The first update with the key released arms the latch
        // (`:18700-18702`).
        app.toggle_hide_ui(false);
        assert!(app.release_ui);
        let played = app.audio.played_count();
        // The press frame: flip + sound 12 (`:18688-18696`).
        app.world_key(KeyCode::F11);
        assert!(app.hide_ui, "the press flips hideUI on");
        assert!(!app.release_ui, "the latch drops while held");
        assert!(app.audio.played_count() > played, "PlaySound(12)");
        // Held repeats (winit delivers them as presses): no second flip.
        app.world_key(KeyCode::F11);
        assert!(app.hide_ui, "held frames never re-flip");
        // The release re-arms (`:18700-18702`); the next press flips back.
        app.release_ui = true; // the window_event release arm's write
        app.world_key(KeyCode::F11);
        assert!(!app.hide_ui, "the next press flips hideUI off");
    }

    /// `PlayerInput.ResetInputsOnActiveStateChange` (`PlayerInput.cs:507-529`)
    /// + the unfocused per-update defaults (`Main.cs:18662`,
    /// `PlayerInput.cs:1412-1416`): a focus loss releases every held bit — the
    /// keys, the mouse buttons, the held triggers and the chat hold — and
    /// re-arms the one-shot latches, so nothing stays pressed across the
    /// switch (a release event is never delivered for a key held across it).
    /// The smart-cursor flag follows `TryToToggleSmartCursor`
    /// (`Player.cs:29053-29083`): a toggle-mode `controlSmart = false` update
    /// keeps `SmartCursorWanted_Mouse` (`:29055-29062`); hold mode clears it
    /// because both `controlSmart` and `controlUseItem` are released
    /// (`:29072-29078`).
    #[test]
    fn focus_loss_releases_the_held_input_and_rearms_the_latches() {
        let mut app = flow_app(None, vec![], vec![]);
        app.keys.insert(KeyCode::KeyD);
        app.physical_keys.insert(KeyCode::KeyD);
        app.mouse_down = true;
        app.front_mouse_down = true;
        app.mine_down = true;
        app.place_down = true;
        app.mouse_back_held = true;
        app.block_mouse = true;
        app.chat.scroll_up_held = true;
        app.chat.scroll_down_held = true;
        app.chat.backspace_held = true;
        app.release_ui = false;
        app.draw_release = false;
        app.net_release = false;
        app.frame_release = false;
        app.alt_enter_latch = false;
        app.smart_cursor_used = true;
        app.reset_held_input();
        assert!(app.keys.is_empty(), "keyState = default (`Main.cs:18662`)");
        assert!(app.physical_keys.is_empty());
        assert!(!app.mouse_down && !app.front_mouse_down);
        assert!(!app.mine_down && !app.place_down, "Triggers.Reset()");
        assert!(!app.mouse_back_held, "MouseInfo all-Released (`:1414`)");
        assert!(!app.block_mouse, "TriggersSet.cs:844-847");
        assert!(!app.chat.scroll_up_held && !app.chat.scroll_down_held);
        assert!(!app.chat.backspace_held, "inputText re-sampled (`:515-516`)");
        assert!(app.release_ui && app.draw_release && app.net_release);
        assert!(app.frame_release && app.alt_enter_latch);
        // Toggle mode (`Main.cSmartCursorModeIsToggleAndNotHold`, default
        // true): `TryToToggleSmartCursor` returns on `controlSmart = false`
        // without touching the wanted flag (`Player.cs:29055-29062`), and
        // `ResetInputsOnActiveStateChange` never clears it (`PlayerInput.cs:
        // 507-529`).
        assert!(
            app.smart_cursor_used,
            "toggle mode keeps SmartCursorWanted_Mouse (`Player.cs:29055-29062`)"
        );
        // Hold mode: `!controlSmart && !controlUseItem` clears it (the use
        // button is released above; `SmartCursorHoldCanReleaseMidUse` is the
        // port's false, `Player.cs:29068-29078`).
        app.settings.smart_cursor_toggle = false;
        app.smart_cursor_used = true;
        app.reset_held_input();
        assert!(
            !app.smart_cursor_used,
            "hold mode clears on the released use button (`Player.cs:29072-29078`)"
        );
    }

    /// A headless App with the map live and open (`M` while `mapEnabled`),
    /// ready for the world-key chain.
    pub(super) fn map_app() -> App {
        let mut app = flow_app(None, vec![], vec![]);
        app.map = Some(WorldMap::new(&app.world));
        if let Some(m) = app.map.as_mut() {
            m.set_open(true);
        }
        app
    }

    /// A headless App with the sign editor front session live
    /// (`Main.editSign`).
    fn sign_edit_app() -> App {
        let request = crate::ui::keyboard::Request {
            label: "Sign".into(),
            initial: String::new(),
            allow_empty: true,
            max_length: 20,
            context: crate::ui::keyboard::Context::Text,
        };
        let state = crate::ui::keyboard::KeyboardState::new(&request);
        flow_app(
            Some(crate::app::flow::FrontScreen::Keyboard(Box::new(
                crate::app::flow::KeyboardSession {
                    request,
                    state,
                    back: None,
                    tail: crate::app::flow::KeyboardTail::SignEdit,
                    rename_index: None,
                    text_tint: [1.0; 4],
                },
            ))),
            vec![],
            vec![],
        )
    }

    /// L3-11 remainder — F7/F8/F10 are gated on `Main.editSign` too
    /// (`Main.cs:18708/18736/18774`); the sign editor is the port's
    /// `KeyboardTail::SignEdit` session.
    #[test]
    fn l3_11_the_sign_editor_gates_the_diagnostic_toggles() {
        let mut app = sign_edit_app();
        let before = app.draw_diag;
        app.diag_key(KeyCode::F7, true);
        assert_eq!(app.draw_diag, before, "F7 must not flip under editSign");
        // With the editor closed the same key reaches the toggle.
        app.front = None;
        app.diag_key(KeyCode::F7, true);
        assert_eq!(app.draw_diag, (before + 1) % 3);
    }

    /// `Player.cs:25369-25377`: the fullscreen map's wheel arm scales by
    /// `1 + (delta/120) * 0.3` per notch — up zooms in, down out — and the
    /// draw clamp (`Main.cs:56894-56902`) holds the range.
    #[test]
    fn the_fullscreen_map_wheel_scales_per_notch() {
        let mut app = map_app();
        // The fixture world is 8 tiles wide; a real world keeps the
        // `screen/world * 0.599` floor below the 2.5 start so the clamp does
        // not swallow the first notch.
        app.world = tr_core::World::new("map-wheel".into(), 4200, 1200);
        let start = app.map.as_ref().unwrap().scale;
        assert_eq!(start, crate::map::MAP_FULLSCREEN_SCALE_DEFAULT);
        app.map_wheel_zoom(1.0);
        let zoomed = app.map.as_ref().unwrap().scale;
        assert!((zoomed - start * 1.3).abs() < 1e-5, "{start} -> {zoomed}");
        app.map_wheel_zoom(-1.0);
        let after_down = app.map.as_ref().unwrap().scale;
        assert!(after_down < zoomed, "down shrinks the map");
        assert!((after_down - zoomed * 0.7).abs() < 1e-4);
        // Holding the wheel down past the floor clamps at 0.599 * screen/world.
        app.map.as_mut().unwrap().scale = start;
        for _ in 0..200 {
            app.map_wheel_zoom(-1.0);
        }
        let (sw, _) = app.screen_size();
        let floor = sw / app.world.width as f32 * 0.599;
        assert!((app.map.as_ref().unwrap().scale - floor).abs() < 1e-5);
    }

    /// c2081 — `Player.cs:25369-25377`: the wheel zoom uses the per-update
    /// summed `PlayerInput.ScrollWheelDelta` with ONE multiplier, so two
    /// notches in one update give `1 + 2*0.3 = 1.6` (not `1.3^2 = 1.69`) and
    /// two half-notch events sum to one notch (1.3).
    #[test]
    fn the_fullscreen_map_wheel_sums_per_update() {
        let mut app = map_app();
        app.world = tr_core::World::new("map-wheel-sum".into(), 4200, 1200);
        let start = app.map.as_ref().unwrap().scale;
        // Two notches queued in one update: 1.6x, not 1.69x.
        app.map_wheel_zoom(0.0); // no-op sanity
        app.map_wheel_pending = 240.0;
        app.flush_map_wheel_zoom();
        let two = app.map.as_ref().unwrap().scale;
        assert!((two - start * 1.6).abs() < 1e-4, "{start} -> {two}");
        // Two half-notch (60-unit) events before one update sum to 120 -> 1.3x.
        app.map.as_mut().unwrap().scale = start;
        app.map_wheel_pending += 60.0;
        app.map_wheel_pending += 60.0;
        app.flush_map_wheel_zoom();
        let one = app.map.as_ref().unwrap().scale;
        assert!((one - start * 1.3).abs() < 1e-4, "{start} -> {one}");
        // Closed map: the queued delta is consumed, never applied later.
        if let Some(m) = app.map.as_mut() {
            m.set_open(false);
        }
        app.map_wheel_pending = 240.0;
        app.flush_map_wheel_zoom();
        assert_eq!(app.map_wheel_pending, 0.0);
        assert!((app.map.as_ref().unwrap().scale - one).abs() < 1e-4);
    }

    #[test]
    fn escape_closes_the_ingame_options_window_in_the_close_chain() {
        // BUG-11 + HUD #26: `IngameOptions.Close` (`IngameOptions.cs:99-111`,
        // the `Close()` wrapper `:94-97`) is the THIRD arm of the vanilla
        // close chain (`Player.ToggleInv`, `Player.cs:4967-4991`):
        // mapFullscreen (`:4967`) → InBuildingMode (`:4977`) →
        // ingameOptionsWindow (`:4981`). The options window shuts, sound 11
        // plays (`:106`), and `Main.playerInventory = true` (`:108`) re-opens
        // the inventory instead of leaving the player with a blank HUD.
        let mut app = flow_app(None, vec![], vec![]);
        app.ingame_options.open = true;
        app.inventory_open = false;
        let before = app.audio.played_count();
        app.world_key(KeyCode::Escape);
        assert!(!app.ingame_options.open, "Escape closes the options window");
        assert!(app.inventory_open, "`Main.playerInventory = true` (`:108`)");
        assert_eq!(app.audio.played_count(), before + 1, "`Close()` plays 11");
    }

    #[test]
    fn escape_closes_the_map_before_an_open_ingame_options_window() {
        // `Player.ToggleInv` (`Player.cs:4967-4991`): the mapFullscreen arm
        // (`:4967`) precedes the ingameOptionsWindow arm (`:4981`), so with
        // both up the map closes and the options window is untouched.
        let mut app = map_app();
        app.ingame_options.open = true;
        app.world_key(KeyCode::Escape);
        assert!(
            !app.map.as_ref().is_some_and(|m| m.open),
            "the map closes first"
        );
        assert!(app.ingame_options.open, "the options window survives the press");
    }

    #[test]
    fn escape_falls_through_when_the_options_window_is_shut() {
        // The window shut: Escape keeps its old behaviour (the inventory
        // toggle), so the new arm does not eat the key.
        let mut app = flow_app(None, vec![], vec![]);
        app.ingame_options.open = false;
        app.world_key(KeyCode::Escape);
        assert!(app.inventory_open, "the inventory still toggles open");
    }

    #[test]
    fn escape_closes_the_open_map_before_the_inventory() {
        // `Player.ToggleInv` (`Player.cs:4967-4976`): with the fullscreen map
        // up, the inventory key (`cInv`, Escape) closes the map and returns —
        // the press must not also toggle the inventory open.
        let mut app = map_app();
        assert!(!app.inventory_open);
        app.world_key(KeyCode::Escape);
        assert!(
            !app.map.as_ref().is_some_and(|m| m.open),
            "Escape closes the map"
        );
        assert!(
            !app.inventory_open,
            "the press is consumed: the inventory stays shut"
        );
    }

    #[test]
    fn escape_falls_through_to_the_inventory_when_the_map_is_shut() {
        // The vanilla close order (map → inventory → pause): with the map
        // closed the same key keeps its old behaviour — the inventory toggle.
        let mut app = map_app();
        if let Some(m) = app.map.as_mut() {
            m.set_open(false);
        }
        app.world_key(KeyCode::Escape);
        assert!(app.inventory_open, "the inventory opens with the map shut");
        app.world_key(KeyCode::Escape);
        assert!(!app.inventory_open, "and closes again");
    }

    #[test]
    fn the_map_key_still_toggles_the_map() {
        // `Player.cs:25145-25164` (`cMapFull`, `M`): the map key opens the
        // closed map — the extraction kept the arm.
        let mut app = map_app();
        if let Some(m) = app.map.as_mut() {
            m.set_open(false);
        }
        app.world_key(KeyCode::KeyM);
        assert!(app.map.as_ref().is_some_and(|m| m.open), "M opens the map");
        app.world_key(KeyCode::KeyM);
        assert!(!app.map.as_ref().is_some_and(|m| m.open), "M closes it");
    }

    /// AUDIT 4 p01270 (c2110/c2111/c2112/c2113/c2116/c2117/c2118) — the
    /// ToggleInv anchors: `SetTalkNPC(-1)` resets the shop settings, one key
    /// bound to both map-full and inventory runs only the map arm on open,
    /// closing the inventory resets `EquipPageSelected` and clears
    /// `new_and_shiny` (`HighlightNewItems`), a mouse-bound `MapFull` fires,
    /// and F1/F2 are the Loadout1/2 rows.
    #[test]
    fn audit4_toggleinv_talk_shop_map_latch_inventory_reset_and_loadouts() {
        // c2110/c2111: closing the talk arm resets shopping_settings/shop_mood.
        let mut app = flow_app(None, vec![], vec![]);
        app.talk_npc = Some(0);
        app.shop_mood = 0.8;
        app.shopping_settings.price_adjustment = 0.8;
        app.shopping_settings.happiness_report = "happy".into();
        app.world_key(KeyCode::Escape);
        assert!(app.talk_npc.is_none());
        assert_eq!(app.shop_mood, 1.0, "SetTalkNPC(-1) resets shop_mood");
        assert_eq!(app.shopping_settings.price_adjustment, 1.0, "NotInShop");
        assert!(app.shopping_settings.happiness_report.is_empty());
        // c2116/c2117: the close arm resets the inventory state and clears
        // the new-item glow when HighlightNewItems is on.
        let mut app = flow_app(None, vec![], vec![]);
        app.settings.highlight_new_items = true;
        app.inventory_open = true;
        app.equip_page_selected = 2;
        app.new_and_shiny[3] = true;
        app.world_key(KeyCode::Escape);
        assert!(!app.inventory_open);
        assert_eq!(app.equip_page_selected, 0, "ResetInventoryState");
        assert!(!app.new_and_shiny[3], "close clears newAndShiny");
        // c2113: M bound to Inventory too: from closed, the map arm opens the
        // map and TryOpeningFullscreenMap clears releaseInventory (no inventory).
        let mut app = map_app();
        if let Some(m) = app.map.as_mut() {
            m.set_open(false);
        }
        app.settings.keybinds[crate::input_map::Action::Inventory.index()] = "M".into();
        app.apply_settings();
        app.world_key(KeyCode::KeyM);
        assert!(app.map.as_ref().is_some_and(|m| m.open), "the map arm opens");
        assert!(!app.inventory_open, "releaseInventory suppressed ToggleInv");
        // From the open map the map block closes it first (`:25145` precedes
        // the `controlInv` arm `:25253`).
        app.world_key(KeyCode::KeyM);
        assert!(!app.map.as_ref().is_some_and(|m| m.open), "the map closes");
        // c2112: Mouse2 bound to MapFull fires on world_mouse_press.
        let mut app = map_app();
        if let Some(m) = app.map.as_mut() {
            m.set_open(false);
        }
        app.settings.map_binds[crate::input_map::MapAction::Full.index()] = "Mouse2".into();
        app.apply_settings();
        app.world_mouse_press(MouseButton::Right);
        assert!(app.map.as_ref().is_some_and(|m| m.open), "Mouse2 opens the map");
        // c2118: F2 is the default Loadout2 row and switches the loadout.
        let mut app = flow_app(None, vec![], vec![]);
        app.player = Some(crate::player::Player::spawn(&app.world));
        app.world_key(KeyCode::F1);
        assert_eq!(app.player.as_ref().unwrap().current_loadout_index, 0, "F1 = Loadout1 (already current)");
        app.world_key(KeyCode::F2);
        assert_eq!(app.player.as_ref().unwrap().current_loadout_index, 1, "F2 = Loadout2");
    }

    /// W4-e18 final sweep (written, not run - code-only):
    /// `TryOpeningFullscreenMap` (`Player.cs:29346-29362`) — the open arm
    /// closes the inventory (`:29350`), clears the talk-NPC latch (`:29352`,
    /// `SetTalkNPC(-1)`) and opens at scale 2.5 with the recentre armed
    /// (`:29355-29358`, both ride `set_open(true)`); `Main.mapEnabled` off
    /// refuses the whole block (`:29348`).
    #[test]
    fn w4_e18_the_map_open_arm_closes_the_inventory_and_dialog() {
        let mut app = map_app();
        if let Some(m) = app.map.as_mut() {
            m.set_open(false);
        }
        app.inventory_open = true;
        app.talk_npc = Some(0);
        app.npc_chat_text = "hello".into();
        app.world_key(KeyCode::KeyM);
        assert!(app.map.as_ref().is_some_and(|m| m.open), "M opens the map");
        assert!(!app.inventory_open, "the open arm closes the inventory");
        assert_eq!(app.talk_npc, None, "SetTalkNPC(-1)");
        // `:29353` only zeroes `Main.npcChatCornerItem`; the C# does NOT
        // touch `Main.npcChatText` here, so the dialog text stays.
        assert_eq!(app.npc_chat_text, "hello", "the dialog text stays");
        let m = app.map.as_ref().unwrap();
        assert_eq!(m.scale, crate::map::MAP_FULLSCREEN_SCALE_DEFAULT, "2.5");
        // `mapEnabled` off: the key does nothing (`:29348`).
        app.world_key(KeyCode::KeyM); // close first
        app.settings.map_enabled = false;
        app.world_key(KeyCode::KeyM);
        assert!(!app.map.as_ref().unwrap().open, "mapEnabled gates the open");
    }

    /// W4-f46 closeout census (written, not run - code-only): `cMapStyle`
    /// (`Main.cs:2243`, default `Tab`) cycles `Main.mapStyle` 0 → 1 → 2 → 0
    /// on the press edge (`Player.cs:25127-25143`), from the default 1
    /// (`Main.cs:898`). The rebind row is the one the input reads.
    #[test]
    fn w4_f46_the_style_key_cycles_zero_one_two() {
        let mut app = map_app();
        if let Some(m) = app.map.as_mut() {
            m.set_open(false);
        }
        // The cycle rides `releaseMapStyle` (`Player.cs:25127-25143`), not a
        // key edge: hold the bound key for the tick, then release it.
        let press = |app: &mut App, key: KeyCode| {
            app.keys.insert(key);
            app.update_map_style_keys();
            app.keys.remove(&key);
            app.update_map_style_keys();
        };
        app.map_style = 1;
        app.release_map_style = true;
        press(&mut app, KeyCode::Tab);
        assert_eq!(app.map_style, 2);
        press(&mut app, KeyCode::Tab);
        assert_eq!(app.map_style, 0, "the >2 wrap (`Player.cs:25133-25136`)");
        press(&mut app, KeyCode::Tab);
        assert_eq!(app.map_style, 1);
        // A rebind moves the row (`PlayerInput.cs:1673`'s single-key profile).
        app.settings.map_binds[crate::input_map::MapAction::Style.index()] = "G".into();
        app.apply_settings();
        press(&mut app, KeyCode::Tab);
        assert_eq!(app.map_style, 1, "Tab is free after the rebind");
        press(&mut app, KeyCode::KeyG);
        assert_eq!(app.map_style, 2);
    }

    /// W4-f46 closeout census: the style key is in the NOT-fullscreen arm
    /// only — the `else` of `if (Main.mapFullscreen)` (`Player.cs:25076`/
    /// `:25087`, the cycle at `:25127-25143`); while the fullscreen map is up
    /// `update_map_style_keys` returns before the cycle.
    #[test]
    fn w4_f46_the_style_key_is_dead_while_the_map_is_fullscreen() {
        let mut app = map_app(); // the fixture opens the map
        app.map_style = 1;
        app.release_map_style = true;
        let before = app.audio.played_count();
        // The cycle lives in `update_map_style_keys` (the per-tick poll), not
        // in `world_key`: hold Tab for the tick, then release it.
        app.keys.insert(KeyCode::Tab);
        app.update_map_style_keys();
        app.keys.remove(&KeyCode::Tab);
        app.update_map_style_keys();
        assert_eq!(app.map_style, 1, "the fullscreen arm skips the cycle");
        assert_eq!(app.audio.played_count(), before, "no tick under the map");
        assert!(app.map.as_ref().is_some_and(|m| m.open), "the map stays open");
    }

    #[test]
    fn the_smart_cursor_toggle_flips_the_runtime_flag() {
        // `Player.TryToToggleSmartCursor` (`Player.cs:29053-29062`) reads
        // `Player.controlSmart`, i.e. `Main.cSmart` — **LeftControl**
        // (`Main.cs:2185`), not `cTorch`'s LeftShift (`:2181`). The runtime
        // `Main.SmartCursorWanted_Mouse` analogue starts off (the vanilla
        // default, `Main.cs:2193`) and every press edge flips it.
        let mut app = flow_app(None, vec![], vec![]);
        assert!(!app.smart_cursor_used, "the default is off");
        app.world_key(KeyCode::ControlLeft);
        assert!(app.smart_cursor_used, "the press turns it on");
        app.world_key(KeyCode::ControlLeft);
        assert!(!app.smart_cursor_used, "the second press turns it off");
        // The old port bound it to LeftShift, which is `cTorch` — the
        // auto-select row, unported.
        app.world_key(KeyCode::ShiftLeft);
        assert!(!app.smart_cursor_used, "LeftShift is not the smart-cursor key");
    }

    /// AUDIT 4 c2128/c2130 — `Player.cs:25041-25054`: the smart-cursor gate
    /// is `!mouseInterface || !DisableLeftShiftTrashCan`; with the option off
    /// the toggle runs even while the pointer is over UI.
    #[test]
    fn c2128_smart_cursor_toggles_over_ui_when_the_trash_option_is_off() {
        let mut app = flow_app(None, vec![], vec![]);
        app.chat_mouse_interface = true; // `mouseInterface` claimed (UI hover)
        app.settings.disable_left_shift_trash = true;
        app.world_key(KeyCode::ControlLeft);
        assert!(!app.smart_cursor_used, "default option gates over UI");
        app.settings.disable_left_shift_trash = false;
        app.world_key(KeyCode::ControlLeft);
        assert!(app.smart_cursor_used, "option off: `:25041` third disjunct");
    }

    /// AUDIT 4 c2129 — `Player.cs:24955-24986` zeroes `controlSmart` while
    /// `Main.mapFullscreen` is up, so the smart key neither toggles nor plays.
    #[test]
    fn c2129_smart_cursor_key_is_dead_while_the_map_is_fullscreen() {
        let mut app = map_app();
        let before = app.audio.played_count();
        app.world_key(KeyCode::ControlLeft);
        assert!(!app.smart_cursor_used, "controlSmart = false under the map");
        assert_eq!(app.audio.played_count(), before, "no Menu_Tick under the map");
    }

    #[test]
    fn m7_ui_5_a_rebound_key_drives_the_action_and_frees_the_old_one() {
        // `Main.cMapFull` (`Main.cs:2241`, default `M`): the row the
        // settings screen edits is the row the input pass reads, so a rebind
        // moves the action instead of adding a second key.
        let mut app = map_app();
        if let Some(m) = app.map.as_mut() {
            m.set_open(false);
        }
        app.settings.map_binds[crate::input_map::MapAction::Full.index()] = "F".into();
        app.apply_settings();
        app.world_key(KeyCode::KeyM);
        assert!(!app.map.as_ref().is_some_and(|m| m.open), "M is no longer the map key");
        app.world_key(KeyCode::KeyF);
        assert!(app.map.as_ref().is_some_and(|m| m.open), "F opens the map now");
        // The inventory row (`Main.cInv`, `:2183`) works the same way.
        let mut app = flow_app(None, vec![], vec![]);
        app.settings.keybinds[crate::input_map::Action::Inventory.index()] = "I".into();
        app.apply_settings();
        app.world_key(KeyCode::KeyI);
        assert!(app.inventory_open, "I toggles the inventory now");
        app.world_key(KeyCode::KeyI);
        assert!(!app.inventory_open);
    }

    /// W4-d86 tail — a Manage Controls rebind writes the live
    /// `CurrentProfile.KeyStatus` in C# (`PlayerInput.cs:1662-1674`, the
    /// `Keyboard` write at `:1673`); the
    /// port's live table is `settings.keybinds`/`App.keybinds`.
    #[test]
    fn manage_controls_rebinds_reach_the_live_keybinds() {
        let mut app = flow_app(None, vec![], vec![]);
        app.ingame_options.controls.listening =
            Some(("Inventory", crate::input_profiles::InputMode::Keyboard));
        app.ingame_options.controls.bind_key("I");
        app.sync_controls_binds();
        assert_eq!(
            app.settings.keybinds[crate::input_map::Action::Inventory.index()],
            "I"
        );
        assert!(app.is_bound(crate::input_map::Action::Inventory, KeyCode::KeyI));
        assert!(!app.is_bound(crate::input_map::Action::Inventory, KeyCode::Escape));
    }

    /// A08-0252 — `Main.cs:49785` (`flag5` = `BackButtonInUse` =
    /// `PlayerInput.Triggers.JustPressed.Inventory`): the legacy menu's Back
    /// key follows the rebindable `KeyboardUI` Inventory row while
    /// `Main.gameMenu && !WritingText` (`PlayerInput.cs:1506-1510`); on the
    /// four text-entry pages (`WritingText`) it stays the literal Escape
    /// (`inputTextEscape`, `Main.cs:20357`).
    #[test]
    fn a08_0252_menu_back_follows_the_ui_inventory_rebind() {
        let mut app = flow_app(None, vec![], vec![]);
        app.menu = Some(crate::menu::Menu::new(
            crate::settings::Settings::default(),
            String::new(),
        ));
        assert!(
            app.menu_back(KeyCode::Escape),
            "the default KeyboardUI Inventory row is Escape"
        );
        assert!(!app.menu_back(KeyCode::KeyI));
        // Rebind the KeyboardUI Inventory row to I (Manage Controls UI profile).
        app.ingame_options.controls.listening = Some((
            "Inventory",
            crate::input_profiles::InputMode::KeyboardUi,
        ));
        assert!(app.ingame_options.controls.bind_key("I"));
        assert!(app.menu_back(KeyCode::KeyI), "the rebound Back key backs out");
        assert!(!app.menu_back(KeyCode::Escape), "Escape is no longer Back");
        // Text-entry pages (WritingText) keep the literal Escape as Back.
        app.menu.as_mut().unwrap().page = crate::menu::Page::JoinPort;
        assert!(app.menu_back(KeyCode::Escape));
        assert!(!app.menu_back(KeyCode::KeyI));
    }

    /// a13-159 — `MouseKeys` carries all five buttons (`Mouse1`-`Mouse5`,
    /// `PlayerInput.cs:1435-1459`: Left `Mouse1`, Right `Mouse2`, Middle
    /// `Mouse3`, XButton1 `Mouse4`, XButton2 `Mouse5`) and `KeyboardInput`
    /// runs them through `CheckRebindingProcessKeyboard` (`:1521`/`:1532`,
    /// `:1655-1674`): the listening manage-controls row binds
    /// `Mouse3`/`Mouse4`/`Mouse5` like `Mouse1`/`Mouse2`.
    #[test]
    fn a13_159_listening_row_binds_all_mousekeys_names() {
        let mut app = flow_app(None, vec![], vec![]);
        app.ingame_options.open = true;
        app.ingame_options.controls_open = true;
        for (button, expected) in [
            (MouseButton::Middle, "Mouse3"),
            (MouseButton::Back, "Mouse4"),
            (MouseButton::Forward, "Mouse5"),
        ] {
            app.ingame_options.controls.listening =
                Some(("Jump", crate::input_profiles::InputMode::Keyboard));
            assert!(
                app.bind_listening_mouse(button),
                "{expected} is captured while listening"
            );
            assert_eq!(
                app.settings.keybinds[crate::input_map::Action::Jump.index()],
                expected,
                "the live bind table took {expected}"
            );
            assert!(
                !app.is_bound(crate::input_map::Action::Jump, KeyCode::Space),
                "the old Space bind is replaced"
            );
        }
        app.ingame_options.controls.listening = None;
        assert!(!app.bind_listening_mouse(MouseButton::Middle));
    }

    /// c5724-c5736 — a row rebound to a mouse button fires its press edge
    /// like the keyboard key it replaced (`PlayerInput.cs:1511-1539` joins
    /// `MouseKeys` into the `Processkey` scan): Smart hold on `Mouse3`,
    /// Inventory on `Mouse4`.
    #[test]
    fn c5724_mouse_bound_rows_fire_their_press_edge() {
        let mut app = flow_app(None, vec![], vec![]);
        app.settings.smart_cursor_toggle = false; // hold mode
        app.settings.keybinds[crate::input_map::Action::Inventory.index()] = "Mouse4".into();
        app.settings.keybinds[crate::input_map::Action::Smart.index()] = "Mouse3".into();
        app.apply_settings();
        // Smart hold mode on Mouse3: press engages, the release helper clears
        // only once the middle button is up.
        app.world_mouse_press(MouseButton::Middle);
        assert!(app.smart_cursor_used, "Mouse3 engages the hold-mode smart cursor");
        app.mouse_middle_held = true;
        app.smart_hold_release();
        assert!(app.smart_cursor_used, "still held on Mouse3");
        app.mouse_middle_held = false;
        app.smart_hold_release();
        assert!(!app.smart_cursor_used, "released Mouse3 clears the hold");
        // Inventory on Mouse4.
        app.world_mouse_press(MouseButton::Back);
        assert!(app.inventory_open, "Mouse4 toggles the inventory");
        app.world_mouse_press(MouseButton::Back);
        assert!(!app.inventory_open, "a second Mouse4 closes it");
    }

    /// c5724 — a front screen's `KeyboardUI` `Inventory` (Back / `FancyExit`)
    /// row rebound to `Mouse4` (`MouseKeys`, `PlayerInput.cs:1435-1459`,
    /// `:1506-1521`, `:1539`) backs out on the mouse press like Escape.
    #[test]
    fn c5724_front_mouse_back_fires_for_a_mouse_bound_ui_inventory_row() {
        use crate::app::flow::FrontScreen;
        let mut app = flow_app(None, vec![], vec![]);
        app.front = Some(FrontScreen::CharSelect);
        app.ingame_options.controls.listening = Some((
            "Inventory",
            crate::input_profiles::InputMode::KeyboardUi,
        ));
        assert!(app.ingame_options.controls.bind_key("Mouse4"));
        assert!(app.is_bound_ui_mouse(crate::input_map::Action::Inventory, MouseButton::Back));
        assert!(!app.is_bound_ui_mouse(crate::input_map::Action::Inventory, MouseButton::Middle));
        assert!(app.front_mouse_back(MouseButton::Back), "Mouse4 backs out");
        assert!(app.front.is_none(), "CharSelect Back leaves the front screen");
        assert!(app.menu.is_some(), "and lands on the main menu");
    }

    /// a13-161 — `KeyboardUI`'s `KeyStatus["MouseLeft"] = ["Mouse1", "Space"]`
    /// (`PlayerInput.cs:2128-2130`) is selected while `Main.gameMenu &&
    /// !WritingText` (`:1506-1510`) and `Main.mouseLeft = Triggers.Current.
    /// MouseLeft` (`:906`): Space clicks the legacy menu and the 888 front
    /// screens, but stays text on the virtual keyboard / legacy input pages
    /// and stays Jump in-world.
    #[test]
    fn a13_161_space_maps_to_mouse_left_only_in_non_writing_game_menu() {
        let mut app = flow_app(None, vec![], vec![]);
        assert!(
            !app.space_is_mouse_left(),
            "in-world Keyboard profile: Space is Jump"
        );
        app.menu = Some(crate::menu::Menu::new(
            crate::settings::Settings::default(),
            String::new(),
        ));
        assert!(app.space_is_mouse_left(), "legacy menu page");
        for page in [
            crate::menu::Page::JoinIp,
            crate::menu::Page::JoinPort,
            crate::menu::Page::HostPassword,
            crate::menu::Page::JoinPassword,
        ] {
            app.menu.as_mut().unwrap().page = page;
            assert!(!app.space_is_mouse_left(), "WritingText page {page:?}");
        }
        app.menu.as_mut().unwrap().page = crate::menu::Page::Settings;
        app.menu.as_mut().unwrap().set_key = Some(0);
        assert!(!app.space_is_mouse_left(), "bind capture takes the raw key");
        app.menu.as_mut().unwrap().set_key = None;
        app.menu.as_mut().unwrap().in_game_keybinds = true;
        assert!(
            !app.space_is_mouse_left(),
            "in-game Manage Controls is IngameFancyUI, not gameMenu"
        );
        app.menu.as_mut().unwrap().in_game_keybinds = false;
        app.menu.as_mut().unwrap().page = crate::menu::Page::JoinPassword;
        app.menu.as_mut().unwrap().connecting = true;
        assert!(
            app.space_is_mouse_left(),
            "the connecting overlay is menuMode 14 (WritingText false) and clicking Cancel is MouseLeft"
        );
        app.menu = None;
        app.front = Some(crate::app::flow::FrontScreen::CharSelect);
        assert!(app.space_is_mouse_left(), "888 front screen");
        let sign = sign_edit_app();
        assert!(
            !sign.space_is_mouse_left(),
            "UIVirtualKeyboard sets WritingText (`UIVirtualKeyboard.cs:823`)"
        );
    }

    /// a13-228 — `front_pointer` scales by `1f / UIScale` (`PlayerInput.cs:
    /// 2539`, `:2579-2587`): the C# multiplies by the reciprocal, and in f32
    /// `600 * (1f / 1.2f) = 500.0 -> 500` while `600 / 1.2f = 499.99997 ->
    /// 499`.
    #[test]
    fn a13_228_front_pointer_multiplies_by_the_reciprocal_ui_scale() {
        assert_eq!(
            scaled_front_pointer(Vec2::new(600.0, 600.0), 1.2),
            Vec2::new(500.0, 500.0),
            "SetZoom_Scaled: (int)(600 * (1f / 1.2f)) = 500"
        );
        assert_eq!(
            (600.0f32 / 1.2f32).trunc(),
            499.0,
            "the old division truncates one pixel short"
        );
        // The source int fields truncate BEFORE scaling (`_originalMouseX`):
        // 100.9 -> 100; 100 * (1 / 1.2) = 83.33 -> 83.
        assert_eq!(
            scaled_front_pointer(Vec2::new(100.9f32.trunc(), 1200.0), 1.2),
            Vec2::new(83.0, 1000.0)
        );
        assert_eq!(
            scaled_front_pointer(Vec2::new(640.0, 360.0), 1.0),
            Vec2::new(640.0, 360.0)
        );
    }

    /// W4-e10 — the ToggleInv/menu sound witnesses: the inventory open plays
    /// 10 (`Player.OpenInventory`, `Player.cs:5082`), the close plays 11
    /// (`ToggleInv`'s close arm, `:5051`); the fullscreen-map open rides
    /// `TryOpeningFullscreenMap`'s 10 (`:29354`) and the closes play 11
    /// (`ToggleInv`'s map arm `:4971`, the `cMapFull` close `:25151`).
    #[test]
    fn w4_e10_the_inventory_toggle_plays_open_and_close() {
        let mut app = flow_app(None, vec![], vec![]);
        let before = app.audio.played_count();
        app.world_key(KeyCode::Escape); // open
        assert!(app.inventory_open);
        assert_eq!(app.audio.played_count(), before + 1, "the open chime");
        app.world_key(KeyCode::Escape); // close
        assert!(!app.inventory_open);
        assert_eq!(app.audio.played_count(), before + 2, "the close chime");
        // The rebound `cInv` key rides the same arms.
        app.settings.keybinds[crate::input_map::Action::Inventory.index()] = "I".into();
        app.apply_settings();
        app.world_key(KeyCode::KeyI);
        assert_eq!(app.audio.played_count(), before + 3, "the rebound open chime");
    }

    #[test]
    fn w4_e10_the_map_toggles_play_their_menu_cues() {
        let mut app = map_app(); // the map live and OPEN
        let before = app.audio.played_count();
        app.world_key(KeyCode::Escape); // ToggleInv's map-close arm, `:4971`
        assert!(!app.map.as_ref().is_some_and(|m| m.open));
        assert_eq!(app.audio.played_count(), before + 1, "the map close chime");
        app.world_key(KeyCode::KeyM); // TryOpeningFullscreenMap, `:29354`
        assert!(app.map.as_ref().is_some_and(|m| m.open));
        assert_eq!(app.audio.played_count(), before + 2, "the map open chime");
        app.world_key(KeyCode::KeyM); // the cMapFull close, `:25151`
        assert_eq!(app.audio.played_count(), before + 3, "the cMapFull close chime");
    }

    /// W4-e10 gap census — `ToggleInv`'s sign arm (`Player.cs:5012-5015`):
    /// with a live sign latch (and no map/talk ahead of it), Escape runs
    /// `CloseSign()` — ONE Menu_Close (`:33857`), the latch clears, the
    /// chat text empties, the inventory does NOT toggle. The map-open
    /// prologue's `CloseSign(quiet: true)` (`:29351`) clears the latch
    /// with NO extra cue (only the map's own 10 plays).
    #[test]
    fn w4_e10_the_escape_sign_arm_closes_with_one_menu_close() {
        let mut app = flow_app(None, vec![], vec![]);
        app.player = Some(crate::player::Player::spawn(&app.world));
        app.world.signs.push(Some(tr_core::wld::sections::WldSign {
            text: "note".into(),
            x: 3,
            y: 3,
        }));
        crate::signs::open_sign(&mut app, 0);
        let before = app.audio.played_count();
        app.world_key(KeyCode::Escape);
        assert_eq!(app.player.as_ref().unwrap().sign, -1, "`:33852`");
        assert!(app.npc_chat_text.is_empty(), "`:33854`");
        assert!(!app.inventory_open, "the press is consumed");
        assert_eq!(app.audio.played_count(), before + 1, "`:33857` once");
        // The map-open prologue: quiet sign close + the map's own 10.
        crate::signs::open_sign(&mut app, 0);
        app.map = Some(WorldMap::new(&app.world));
        let mid = app.audio.played_count();
        app.world_key(KeyCode::KeyM);
        assert!(app.map.as_ref().is_some_and(|m| m.open));
        assert_eq!(app.player.as_ref().unwrap().sign, -1, "`:29351` quiet");
        assert_eq!(app.audio.played_count(), mid + 1, "only the map's `:29354`");
    }

    /// W4-e10 — the map-style cycle key (`Main.cMapStyle`, default Tab,
    /// `Player.cs:25127-25143`): each press plays 12 and cycles
    /// `Main.mapStyle` 0→1→2→0; the fullscreen map parks the row (the C#
    /// arm sits in the not-fullscreen branch, `:25087`'s else).
    #[test]
    fn w4_e10_the_map_style_key_cycles_with_the_tick() {
        let mut app = flow_app(None, vec![], vec![]);
        let press = |app: &mut App, key: KeyCode| {
            app.keys.insert(key);
            app.update_map_style_keys();
            app.keys.remove(&key);
            app.update_map_style_keys();
        };
        app.map_style = 1;
        app.release_map_style = true;
        let before = app.audio.played_count();
        press(&mut app, KeyCode::Tab); // 1 -> 2
        assert_eq!(app.map_style, 2);
        assert_eq!(app.audio.played_count(), before + 1, "the 12 tick");
        press(&mut app, KeyCode::Tab); // 2 -> 0 (the wrap)
        assert_eq!(app.map_style, 0);
        press(&mut app, KeyCode::Tab); // 0 -> 1
        assert_eq!(app.map_style, 1);
        assert_eq!(app.audio.played_count(), before + 3);
        // The fullscreen map parks the style row.
        app.map = Some(WorldMap::new(&app.world));
        if let Some(m) = app.map.as_mut() {
            m.set_open(true);
        }
        press(&mut app, KeyCode::Tab);
        assert_eq!(app.map_style, 1, "the fullscreen branch keeps the style");
        assert_eq!(app.audio.played_count(), before + 3, "no tick under the map");
    }

    #[test]
    fn m7_ui_5_a_movement_rebind_steers_the_player() {
        // `Main.cRight` (`Main.cs:2167`, default `D`): the movement rows are
        // the same table, so rebinding Right to `L` walks the player right and
        // leaves `D` free.
        let mut app = flow_app(None, vec![], vec![]);
        app.settings.keybinds[crate::input_map::Action::Right.index()] = "L".into();
        app.apply_settings();
        let binds = app.keybinds.clone();
        app.keys.insert(KeyCode::KeyL);
        let input = crate::world_sim::player::player_input(&app, &binds, false, false, false, false);
        assert!(input.right, "L is the right row now");
        app.keys.clear();
        app.keys.insert(KeyCode::KeyD);
        let input = crate::world_sim::player::player_input(&app, &binds, false, false, false, false);
        assert!(!input.right, "D is free after the rebind");
    }

    // -- W4-g21: the chat chain's sound cues (`Main.cs:18544/:18579/:18627`) --

    /// `DoUpdate_Enter_ToggleChat` (`Main.cs:18544-18560`): the closed chat's
    /// Enter plays sound 10 (`Menu_Open`, `:18550`) BEFORE `OpenPlayerChat`,
    /// and resets `chatText` (`:18552`).
    #[test]
    fn w4_g21_the_chat_open_plays_menu_open() {
        let mut app = flow_app(None, vec![], vec![]);
        app.chat.text = "stale".into();
        let before = app.audio.played_count();
        assert!(app.chat_key(KeyCode::Enter, None), "Enter opens the chat");
        assert!(app.chat.open);
        assert!(app.chat.text.is_empty(), "`chatText = \"\"` (`:18552`)");
        assert_eq!(app.audio.played_count(), before + 1, "one Menu_Open cue");
    }

    /// `DoUpdate_HandleChat` (`Main.cs:18579-18651`; the change tick at
    /// `:18627-18630`): a text change (append or trim) plays sound 12; an
    /// unchanged line plays nothing.
    #[test]
    fn w4_g21_the_chat_edit_ticks_only_on_a_change() {
        let mut app = flow_app(None, vec![], vec![]);
        app.chat.open = true;
        let before = app.audio.played_count();
        // The append half (`GetInputText`).
        assert!(app.chat_key(KeyCode::KeyA, Some("a")));
        assert_eq!(app.chat.text, "a");
        assert_eq!(app.audio.played_count(), before + 1, "the append tick");
        // A control-only input changes nothing — no cue.
        assert!(app.chat_key(KeyCode::KeyB, Some("\u{1}")));
        assert_eq!(app.audio.played_count(), before + 1, "no change, no cue");
        // The trim half (Backspace).
        assert!(app.chat_key(KeyCode::Backspace, None));
        assert!(app.chat.text.is_empty());
        assert_eq!(app.audio.played_count(), before + 2, "the trim tick");
        // An empty-line Backspace changes nothing.
        assert!(app.chat_key(KeyCode::Backspace, None));
        assert_eq!(app.audio.played_count(), before + 2, "no change, no cue");
    }

    /// L3-20 — the live chat editor honours `Main.GetInputText`'s Ctrl+Z
    /// clear (`Main.cs:20309-20314`). The change tick is the same 12.
    #[test]
    fn l3_20_the_chat_ctrl_z_clears_the_line() {
        let mut app = flow_app(None, vec![], vec![]);
        app.chat.open = true;
        app.chat.text = "hello".into();
        app.physical_keys.insert(KeyCode::ControlLeft);
        let before = app.audio.played_count();
        assert!(app.chat_key(KeyCode::KeyZ, None));
        assert!(app.chat.text.is_empty(), "Ctrl+Z clears chatText");
        assert_eq!(app.audio.played_count(), before + 1, "the change tick");
    }

    /// L3-9 — the open chat does NOT swallow the wheel: `Player.
    /// HandleHotbarControls` (`Player.cs:32061-32091`, the wheel gate at
    /// `:32083`) is not gated on `drawingPlayerChat`, so the hotbar gate stays
    /// open while typing.
    #[test]
    fn l3_9_the_chat_leaves_the_hotbar_wheel_live() {
        let mut app = flow_app(None, vec![], vec![]);
        app.chat.open = true;
        assert!(app.hotbar_wheel_allowed());
    }

    /// L3-13 — the AFK resets belong to `SelectedItemState.Select` /
    /// `SetSelectedItem` (`Player.cs:499-500`), not the F7/F8/F10/F11 debug
    /// pass.
    #[test]
    fn l3_13_the_debug_keys_do_not_reset_the_afk_counters() {
        let mut app = flow_app(None, vec![], vec![]);
        app.player = Some(crate::player::Player::spawn(&app.world));
        if let Some(p) = app.player.as_mut() {
            p.afk_counter = 7;
            p.afk_counter_for_kiting = 9;
        }
        // `frameRelease` starts false (`Main.cs:1072`); arm it with a released
        // frame first so the F10 press actually fires the toggle
        // (`DoUpdate_F10_ToggleFPS`, `Main.cs:18772-18794`).
        app.frame_release = true;
        let before = app.show_frame_rate;
        app.diag_key(KeyCode::F10, true);
        assert_ne!(app.show_frame_rate, before, "the F10 toggle fired");
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.afk_counter, 7);
        assert_eq!(p.afk_counter_for_kiting, 9);
    }

    /// L3-14 — `Player.ToggleInv`'s `NewCraftingUI.Visible` arm
    /// (`Player.cs:5020-5023`): Escape closes the modern panel AND the
    /// inventory (`NewCraftingUI.cs:866-881`), playing 11 (`:878`).
    #[test]
    fn l3_14_escape_closes_the_modern_crafting_panel_with_the_inventory() {
        let mut app = flow_app(None, vec![], vec![]);
        app.inventory_open = true;
        app.crafting_open = true;
        let before = app.audio.played_count();
        app.world_key(KeyCode::Escape);
        assert!(!app.inventory_open);
        assert!(!app.crafting_open, "the panel latch clears");
        assert_eq!(app.audio.played_count(), before + 1, "one sound 11");
        // `NewCraftingUI.Visible` alone gates the arm (c2115): a visible panel
        // with `playerInventory` already false (map-open/talk arm) closes the
        // panel (sound 11) and leaves the inventory shut, like `Close()`
        // (`NewCraftingUI.cs:866-881`).
        app.crafting_open = true;
        app.inventory_open = false;
        let before = app.audio.played_count();
        app.world_key(KeyCode::Escape);
        assert!(!app.crafting_open, "the visible panel closes");
        assert!(!app.inventory_open, "Close() keeps playerInventory false");
        assert_eq!(app.audio.played_count(), before + 1, "one sound 11");
        // With the panel hidden the closed inventory opens as usual.
        app.world_key(KeyCode::Escape);
        assert!(app.inventory_open, "the closed inventory opens with no panel");
    }

    /// L3-14 remainder — the rebound `cInv` key runs the same
    /// `NewCraftingUI.Visible` close (`Player.cs:5020-5023`).
    #[test]
    fn l3_14_the_rebound_inventory_key_closes_the_modern_crafting_panel() {
        let mut app = flow_app(None, vec![], vec![]);
        app.settings.keybinds[crate::input_map::Action::Inventory.index()] = "I".into();
        app.apply_settings();
        app.inventory_open = true;
        app.crafting_open = true;
        let before = app.audio.played_count();
        app.world_key(KeyCode::KeyI);
        assert!(!app.crafting_open, "the panel latch clears");
        assert!(!app.inventory_open, "`Close()` drops playerInventory");
        assert_eq!(app.audio.played_count(), before + 1, "one sound 11");
    }

    /// L3-12 — one menu tick per sounding hover-enter edge; the card body
    /// stays silent.
    #[test]
    fn l3_12_a_front_hover_plays_one_tick_and_bodies_stay_silent() {
        let mut app = flow_app(Some(crate::app::flow::FrontScreen::CharSelect), vec![], vec![]);
        let before = app.audio.played_count();
        app.front_hover_tick(Some(crate::ui::select_hit::BACK));
        assert_eq!(app.audio.played_count(), before + 1);
        app.front_hover_tick(Some(crate::ui::select_hit::BACK));
        assert_eq!(app.audio.played_count(), before + 1, "same element, no re-tick");
        // A card BODY (`CARD_BASE + PART_BODY`) swaps colours only.
        app.front_hover_tick(Some(
            crate::ui::select_hit::CARD_BASE + crate::ui::select_hit::PART_BODY,
        ));
        assert_eq!(app.audio.played_count(), before + 1, "card bodies are silent");
    }

    /// A08-0298 — the attached scrollbar's track is the bar's `GetElementAt`
    /// identity (`UIElement.cs:360-363`) but silent; sound 12 is the handle's
    /// false->true edge only (`UIScrollbar.cs:115-121`).
    #[test]
    fn a08_0298_scrollbar_track_is_silent_and_the_handle_ticks_once() {
        use crate::app::flow::FrontScreen;
        let players = (0..8)
            .map(|i| crate::ui::save_list::PlayerEntry {
                name: format!("P{i}"),
                difficulty: 0,
                life_max: 100,
                mana_max: 20,
                is_favorite: false,
                playable: true,
                load_status: 0,
                deletable: false,
                path: None,
                appearance: crate::ui::save_list::Appearance::default(),
                inv_favorites: 0,
                play_time_ticks: 0,
                last_played: 0,
            })
            .collect();
        let mut app = flow_app(Some(FrontScreen::CharSelect), players, vec![]);
        let (sw, sh) = app.front_screen_size();
        let header = crate::ui::char_select::select_player();
        let l = crate::ui::char_select::resolved_layout(
            Vec2::new(sw, sh),
            app.front_header_w(&header),
            8,
        );
        assert_eq!(l.scrollbar, [933.0, 232.0, 20.0, 366.0]);
        assert!(!app.front_hit_sounds(crate::ui::select_hit::SCROLLBAR));
        // Track (y 500 is below the y 234..402 handle): identity yes, sound no.
        app.mouse_pos = Vec2::new(943.0, 500.0);
        assert_eq!(app.front_hit(), Some(crate::ui::select_hit::SCROLLBAR));
        let before = app.audio.played_count();
        app.front_hover_tick(Some(crate::ui::select_hit::SCROLLBAR));
        assert_eq!(app.audio.played_count(), before, "track entry is silent");
        // Moving onto the handle (same bar id) still ticks once on the edge.
        app.mouse_pos = Vec2::new(943.0, 300.0);
        assert_eq!(app.front_hit(), Some(crate::ui::select_hit::SCROLLBAR));
        app.front_hover_tick(Some(crate::ui::select_hit::SCROLLBAR));
        assert_eq!(app.audio.played_count(), before + 1, "handle enter ticks");
        app.front_hover_tick(Some(crate::ui::select_hit::SCROLLBAR));
        assert_eq!(app.audio.played_count(), before + 1, "latched, no re-tick");
        // Back to the track and onto the handle again: another edge.
        app.mouse_pos = Vec2::new(943.0, 500.0);
        app.front_hover_tick(Some(crate::ui::select_hit::SCROLLBAR));
        assert_eq!(app.audio.played_count(), before + 1, "leaving the handle is silent");
        app.mouse_pos = Vec2::new(943.0, 300.0);
        app.front_hover_tick(Some(crate::ui::select_hit::SCROLLBAR));
        assert_eq!(app.audio.played_count(), before + 2, "second handle enter ticks");
    }

    /// L3-17 / a13-151 — `Main.SetDisplayMode` forces an even backbuffer
    /// width AND height (`Main.cs:68160-68171`, `:68200-68201`,
    /// `:68219-68222`) and clamps to the profile's `maxScreenW/H`
    /// (`Main.cs:3921-3929`): Reach 1920x1200, HiDef 4096x4096.
    #[test]
    fn l3_17_the_backbuffer_width_and_height_are_even_and_clamped() {
        let reach = GraphicsProfile::Reach.max_screen();
        let hidef = GraphicsProfile::HiDef.max_screen();
        assert_eq!(reach, (1920, 1200), "Main.cs:3927-3929 / :764-766");
        assert_eq!(hidef, (4096, 4096), "Main.cs:3921-3923");
        assert_eq!(backbuffer_width(1601, reach), 1600);
        assert_eq!(backbuffer_width(799, reach), 800);
        assert_eq!(backbuffer_width(5000, reach), 1920);
        assert_eq!(backbuffer_width(5000, hidef), 4096);
        assert_eq!(backbuffer_height(901, reach), 900);
        assert_eq!(backbuffer_height(599, reach), 600);
        assert_eq!(backbuffer_height(5000, reach), 1200);
        assert_eq!(backbuffer_height(5000, hidef), 4096);
    }

    /// a13-151 — `Main.LoadContent_TryEnteringHiDef` (`Main.cs:11112-11130`):
    /// the profile starts at Reach (`Main.cs:1929`; `maxScreenW/H =
    /// 1920x1200`, `:764-766`) and is raised to HiDef (4096) only when
    /// `Support4K`, the adapter supports HiDef and the monitor exceeds
    /// `MaxWorldViewSize` on at least one axis (`:11117-11121`: the gate is
    /// cleared only when WIDTH <= 1920 AND HEIGHT <= 1200).
    #[test]
    fn a13_151_the_4k_profile_is_gated_by_support4k_adapter_and_monitor() {
        assert_eq!(
            selected_graphics_profile(true, true, (1920, 1200)),
            GraphicsProfile::Reach,
            "1920x1200 stays Reach"
        );
        assert_eq!(
            selected_graphics_profile(true, true, (1920, 1080)),
            GraphicsProfile::Reach
        );
        assert_eq!(
            selected_graphics_profile(true, true, (2560, 1440)),
            GraphicsProfile::HiDef
        );
        assert_eq!(
            selected_graphics_profile(true, true, (2000, 1000)),
            GraphicsProfile::HiDef,
            "width alone over 1920 clears the gate"
        );
        assert_eq!(
            selected_graphics_profile(false, true, (3840, 2160)),
            GraphicsProfile::Reach,
            "Support4K off keeps Reach"
        );
        assert_eq!(
            selected_graphics_profile(true, false, (3840, 2160)),
            GraphicsProfile::Reach,
            "adapter without HiDef keeps Reach"
        );
    }

    /// A08-0331 — the profile pick reads the persisted `Support4K`
    /// (`Main.cs:11117`, `:4793`): with `Support4K=false` the boot cap stays
    /// Reach (1920x1200) even on a 4K monitor.
    #[test]
    fn a08_0331_boot_cap_honours_support_4k_false() {
        let mut d = crate::ui::ingame_options::DisplayState::default();
        d.fullscreen = false;
        d.borderless = false;
        d.width = 5000;
        d.height = 3000;
        assert_eq!(
            boot_window_mode(&d, false, false, PhysicalSize::new(5120, 2880), false),
            BootWindowMode::Windowed {
                width: 1920,
                height: 1200
            },
            "Support4K=false keeps the Reach ceiling"
        );
        assert!(crate::settings::Settings::default().support_4k());
    }

    /// L3-8/L3-11 source witnesses: the middle-button pan is gone and the F-key
    /// diagnostic pass runs before the menu/front/chat returns.
    #[test]
    fn l3_8_l3_11_the_debug_pass_is_unconditional_and_the_pan_is_gone() {
        let src = include_str!("loop.rs");
        // The needle is built at runtime: a literal here would appear in
        // this very file (the test reads `include_str!("loop.rs")`) and would make
        // the negation trivially fail.
        let pan_needle = ["self.camera", "-= delta /", "self.zoom"].join(" ");
        assert!(
            !src.contains(&pan_needle),
            "Mouse3 has no C# consumer - no middle-button camera pan"
        );
        let diag = src.find("self.diag_key(code, true);").expect("the pre-route pass");
        // Compare offsets, not membership: the first `if self.chat.open {` /
        // `if self.menu.is_some() {` in the file are the real post-`diag_key`
        // returns in `window_event` (`Main.cs:17427-17434`). A tail slice
        // (`&src[diag..]`) also matches later unrelated functions and the test
        // literals, so it would stay green with `diag_key` moved after them.
        let chat = src
            .find("if self.chat.open {")
            .expect("the chat return exists");
        let menu = src
            .find("if self.menu.is_some() {")
            .expect("the menu return exists");
        assert!(diag < chat, "the chat return comes after the diagnostic pass");
        assert!(diag < menu, "the menu return comes after the diagnostic pass");
    }

    /// a13-227: the host relay counts the rows a submit produced even after
    /// the chat log sits at its 500-line cap (`chat.rs` inserts at 0 and
    /// pops the tail; C# `Main.cs:18635-18646` broadcasts from the command
    /// execution, independent of the monitor cache).
    #[test]
    fn a13_227_chat_lines_inserted_counts_new_rows_at_the_log_cap() {
        use crate::chat::ChatMonitor;
        let mut chat = ChatMonitor::default();
        for i in 0..520 {
            chat.new_text(format!("line {i}"), crate::chat::COLOR_DEATH);
        }
        assert_eq!(chat.messages.len(), 500, "RemadeChatMonitor cap");
        assert_eq!(chat.messages[0].text, "line 519");
        let before = chat.messages.clone();
        chat.new_text("host hello", crate::chat::COLOR_DEATH);
        assert_eq!(
            chat_lines_inserted(&before, &chat.messages),
            1,
            "one new head row even though the len stayed 500"
        );
        assert_eq!(chat.messages[0].text, "host hello");
        // Two appends in one submit: the two newest rows sit at the head,
        // in reverse push order.
        let before = chat.messages.clone();
        chat.new_text("first", crate::chat::COLOR_DEATH);
        chat.new_text("second", crate::chat::COLOR_DEATH);
        assert_eq!(chat_lines_inserted(&before, &chat.messages), 2);
        assert_eq!(chat.messages[0].text, "second");
        assert_eq!(chat.messages[1].text, "first");
        // No output (RPS/Emoji touch the emote system only) -> 0.
        let before = chat.messages.clone();
        assert_eq!(chat_lines_inserted(&before, &chat.messages), 0);
        // Under the cap the plain length delta still counts.
        let mut small = ChatMonitor::default();
        let empty: Vec<crate::chat::ChatLine> = Vec::new();
        small.new_text("one", crate::chat::COLOR_DEATH);
        small.new_text("two", crate::chat::COLOR_DEATH);
        assert_eq!(chat_lines_inserted(&empty, &small.messages), 2);
        // Crossing the cap inside one submit (498 -> 500 after 3 pushes):
        // the two oldest rows are trimmed, so the raw len delta (2) is short
        // and the head alignment must return all 3.
        let mut near = ChatMonitor::default();
        for i in 0..498 {
            near.new_text(format!("near {i}"), crate::chat::COLOR_DEATH);
        }
        let before = near.messages.clone();
        near.new_text("a", crate::chat::COLOR_DEATH);
        near.new_text("b", crate::chat::COLOR_DEATH);
        near.new_text("c", crate::chat::COLOR_DEATH);
        assert_eq!(near.messages.len(), 500);
        assert_eq!(chat_lines_inserted(&before, &near.messages), 3);
        assert_eq!(near.messages[0].text, "c");
        assert_eq!(near.messages[2].text, "a");
    }

    /// `DoUpdate_HandleChat` (`Main.cs:18579-18651`): an empty `chatText` skips the
    /// command processor entirely — no name-only "Belsin " line, no send —
    /// and still closes the input (`:18635-18650`).
    #[test]
    fn w4_g21_an_empty_chat_submit_sends_nothing() {
        let mut app = flow_app(None, vec![], vec![]);
        app.player = Some(crate::player::Player::spawn(&app.world));
        app.chat.open = true;
        app.chat.text.clear();
        let before = app.chat.messages.len();
        assert!(app.chat_key(KeyCode::Enter, None), "the submit consumes");
        assert!(!app.chat.open);
        assert_eq!(app.chat.messages.len(), before, "no message appended");
    }

    /// `DoUpdate_HandleChat` (`Main.cs:18579-18651`; the arrows at
    /// `:18601-18610`): while the chat is open
    /// the arrows move the scrollback instead of reaching the world.
    #[test]
    fn w4_g21_the_chat_arrows_scroll_the_log() {
        let mut app = flow_app(None, vec![], vec![]);
        app.player = Some(crate::player::Player::spawn(&app.world));
        app.chat.open = true;
        for i in 0..15 {
            app.chat.new_text(format!("line {i}"), crate::chat::COLOR_DEATH);
        }
        assert_eq!(app.chat.start_line, 0);
        // K8-13b: the event only mirrors the held state; the update polls.
        assert!(app.chat_key(KeyCode::ArrowUp, None));
        app.chat.scroll_up_held = true;
        app.chat.update();
        assert_eq!(app.chat.start_line, 1);
        assert!(app.chat_key(KeyCode::ArrowDown, None));
        app.chat.scroll_up_held = false;
        app.chat.scroll_down_held = true;
        app.chat.update();
        assert_eq!(app.chat.start_line, 0);
        app.chat.scroll_down_held = false;
        assert!(app.chat.open, "the arrows do not close the input");
    }

    /// `DoUpdate_HandleChat` (`Main.cs:18579-18651`; submit cue at `:18650`):
    /// the submit tail plays sound
    /// 11 (`Menu_Close`) AFTER the close; the Escape close (`:18612-18615`)
    /// plays nothing.
    #[test]
    fn w4_g21_the_chat_submit_plays_menu_close_but_escape_is_silent() {
        let mut app = flow_app(None, vec![], vec![]);
        app.player = Some(crate::player::Player::spawn(&app.world));
        app.chat.open = true;
        app.chat.text = "hello".into();
        let before = app.audio.played_count();
        assert!(app.chat_key(KeyCode::Enter, None), "the submit consumes");
        assert!(!app.chat.open);
        assert!(app.chat.text.is_empty());
        assert_eq!(app.audio.played_count(), before + 1, "one Menu_Close cue");
        // The Escape close is silent.
        app.chat.open = true;
        let before = app.audio.played_count();
        assert!(app.chat_key(KeyCode::Escape, None));
        assert!(!app.chat.open);
        assert_eq!(app.audio.played_count(), before, "Escape plays nothing");
    }

    /// K8/L3-3 — the auto-repeat route (`handle_repeat`) keeps the text and
    /// chat-scroll surfaces live, but never re-fires a one-shot action.
    #[test]
    fn repeat_keeps_text_and_chat_scroll_but_not_actions() {
        let mut app = flow_app(None, vec![], vec![]);
        app.player = Some(crate::player::Player::spawn(&app.world));
        app.chat.open = true;
        for i in 0..15 {
            app.chat.new_text(format!("line {i}"), crate::chat::COLOR_DEATH);
        }
        // K8-13b: the arrows are per-update polls, not OS repeats.
        app.chat.scroll_up_held = true;
        app.chat.update();
        assert_eq!(app.chat.start_line, 1, "held Up scrolls the log");
        app.chat.scroll_up_held = false;
        app.chat.scroll_down_held = true;
        app.chat.update();
        assert_eq!(app.chat.start_line, 0);
        app.chat.scroll_down_held = false;
        let before = app.audio.played_count();
        app.handle_repeat(KeyCode::KeyA, Some("a"));
        assert_eq!(app.chat.text, "a", "held key repeats its character");
        assert_eq!(app.audio.played_count(), before + 1, "the change tick");
        // A Backspace repeat is the per-update machine, not the OS repeat.
        app.chat.text = "ab".into();
        app.handle_repeat(KeyCode::Backspace, None);
        assert_eq!(app.chat.text, "ab", "the repeat event does not trim");
        // A repeat is not a press edge: the action keys stay inert.
        app.chat.open = false;
        let inv = app.inventory_open;
        app.handle_repeat(KeyCode::Escape, None);
        assert_eq!(app.inventory_open, inv, "Escape repeat does not toggle");
        let map_open = app.map.as_ref().is_some_and(|m| m.open);
        app.handle_repeat(KeyCode::KeyM, None);
        assert_eq!(
            app.map.as_ref().is_some_and(|m| m.open),
            map_open,
            "M repeat does not toggle"
        );
    }

    /// K8-21 — the front keyboard's held-Backspace poll wires
    /// `GetInputText`'s repeat machine (`Main.cs:20369-20392`) into the live
    /// `UIVirtualKeyboard` session (`UIVirtualKeyboard.cs:827-850`).
    #[test]
    fn front_keyboard_tick_polls_the_backspace_machine() {
        let request = crate::ui::keyboard::Request {
            label: String::new(),
            initial: "abc".into(),
            allow_empty: true,
            max_length: 20,
            context: crate::ui::keyboard::Context::Text,
        };
        let state = crate::ui::keyboard::KeyboardState::new(&request);
        let mut app = flow_app(
            Some(crate::app::flow::FrontScreen::Keyboard(Box::new(
                crate::app::flow::KeyboardSession {
                    request,
                    state,
                    back: None,
                    tail: crate::app::flow::KeyboardTail::Name,
                    rename_index: None,
                    text_tint: [1.0; 4],
                },
            ))),
            vec![],
            vec![],
        );
        app.physical_keys.insert(KeyCode::Backspace);
        app.front_keyboard_tick();
        let text = |app: &crate::app::App| match &app.front {
            Some(crate::app::flow::FrontScreen::Keyboard(s)) => s.state.text.clone(),
            _ => panic!("keyboard front"),
        };
        assert_eq!(text(&app), "ab", "the press edge trims once");
        for _ in 0..15 {
            app.front_keyboard_tick();
        }
        assert_eq!(text(&app), "ab", "15 held frames only seed the counter");
        app.front_keyboard_tick();
        assert_eq!(text(&app), "a", "the 16th held frame fires");
        app.physical_keys.remove(&KeyCode::Backspace);
        app.front_keyboard_tick();
        assert_eq!(text(&app), "a", "releasing never trims");
    }

    /// L3-1 — `DoUpdate_Enter_ToggleChat` requires `!LeftAlt && !RightAlt &&
    /// !Escape` from the LIVE `keyState` (`Main.cs:18546-18548`; the port's
    /// `physical_keys`, see [`App::chat_can_open`]): Alt+Enter leaves the chat
    /// closed.
    #[test]
    fn alt_enter_does_not_open_the_chat() {
        let mut app = flow_app(None, vec![], vec![]);
        app.physical_keys.insert(KeyCode::AltLeft);
        assert!(!app.chat_key(KeyCode::Enter, None));
        assert!(!app.chat.open, "Alt+Enter is the fullscreen chord");
        app.physical_keys.clear();
        assert!(app.chat_key(KeyCode::Enter, None));
        assert!(app.chat.open);
    }

    /// `DoUpdate_F9_ToggleLighting` (`Main.cs:18755-18770`): the Shift+F9 chord
    /// plays sound 12 BEFORE `Lighting.NextLightMode()`; a bare F9 is inert
    /// (the port has no save key on F9).
    #[test]
    fn w4_g21_the_lighting_cycle_ticks_before_the_mode_switch() {
        let mut app = flow_app(None, vec![], vec![]);
        let mode_before = app.light_mode;
        let before = app.audio.played_count();
        // F9 alone: the chord is not complete.
        app.physical_keys.insert(KeyCode::F9);
        app.diag_key(KeyCode::F9, true);
        assert_eq!(app.light_mode, mode_before, "F9 alone does not cycle");
        assert_eq!(app.audio.played_count(), before, "no bare-F9 cue");
        // Shift pressed while F9 is already held completes the chord
        // (`RGBRelease` is armed, `Main.cs:18757-18769`).
        app.physical_keys.insert(KeyCode::ShiftLeft);
        app.diag_key(KeyCode::ShiftLeft, true);
        assert_eq!(app.light_mode, mode_before.next(), "the mode cycled");
        assert_eq!(app.audio.played_count(), before + 1, "one Menu_Tick cue");
        // A held chord does not repeat (`RGBRelease = false`).
        app.diag_key(KeyCode::F9, true);
        assert_eq!(app.light_mode, mode_before.next(), "no repeat while held");
        assert_eq!(app.audio.played_count(), before + 1);
        // Releasing Shift re-arms the latch; pressing it again toggles once.
        app.physical_keys.remove(&KeyCode::ShiftLeft);
        app.diag_key(KeyCode::ShiftLeft, false);
        app.physical_keys.insert(KeyCode::ShiftLeft);
        app.diag_key(KeyCode::ShiftLeft, true);
        assert_eq!(app.light_mode, mode_before.next().next());
        assert_eq!(app.audio.played_count(), before + 2);
    }

    // ------------------------------------------------------------------
    // W4-g21 batch 2 — the F-key diagnostic toggles (sites 19/20/21/23).
    // ------------------------------------------------------------------

    /// `DoUpdate_F11_ToggleUI` (`Main.cs:18682-18704`): the release latch
    /// fires the flip + sound 12 once per press; the key-up re-arms it.
    #[test]
    fn w4_g21_f11_toggles_hide_ui_once_per_press() {
        let mut app = flow_app(None, vec![], vec![]);
        app.release_ui = true; // the boot latch is armed by the first key-up
        let before = app.audio.played_count();
        app.diag_key(KeyCode::F11, true);
        assert!(app.hide_ui, "the first press hides the UI");
        assert_eq!(app.audio.played_count(), before + 1, "`PlaySound(12)`");
        // A held repeat cannot re-fire (the latch cleared).
        app.diag_key(KeyCode::F11, true);
        assert!(app.hide_ui);
        assert_eq!(app.audio.played_count(), before + 1, "no second cue");
        // Key-up re-arms; the next press shows the UI again.
        app.diag_key(KeyCode::F11, false);
        app.diag_key(KeyCode::F11, true);
        assert!(!app.hide_ui);
        assert_eq!(app.audio.played_count(), before + 2);
    }

    /// `DoUpdate_F7_ToggleGraphicsDiagnostics` (`Main.cs:18706-18732`): the
    /// `(drawDiag + 1) % 3` cycle plays sound 12 first; `drawDiag > 0` clears
    /// the net-diagnostics flag.
    #[test]
    fn w4_g21_f7_cycles_draw_diag_and_clears_net_diag() {
        let mut app = flow_app(None, vec![], vec![]);
        app.draw_release = true;
        app.net_diag = true;
        let before = app.audio.played_count();
        app.diag_key(KeyCode::F7, true);
        assert_eq!(app.draw_diag, 1);
        assert!(!app.net_diag, "`:18720-18723` clears the net flag");
        assert_eq!(app.audio.played_count(), before + 1);
        app.diag_key(KeyCode::F7, false);
        app.diag_key(KeyCode::F7, true);
        assert_eq!(app.draw_diag, 2);
        app.diag_key(KeyCode::F7, false);
        app.diag_key(KeyCode::F7, true);
        assert_eq!(app.draw_diag, 0, "the cycle wraps at 3");
    }

    /// `DoUpdate_F8_ToggleNetDiagnostics` (`Main.cs:18734-18753`): turning the
    /// net flag on zeroes `drawDiag`; the cue plays before the flip.
    #[test]
    fn w4_g21_f8_toggles_net_diag_and_zeroes_draw_diag() {
        let mut app = flow_app(None, vec![], vec![]);
        app.net_release = true;
        app.draw_diag = 2;
        let before = app.audio.played_count();
        app.diag_key(KeyCode::F8, true);
        assert!(app.net_diag);
        assert_eq!(app.draw_diag, 0, "`:18742-18745`");
        assert_eq!(app.audio.played_count(), before + 1);
    }

    /// `DoUpdate_F10_ToggleFPS` (`Main.cs:18772-18794`): the FPS flag flips
    /// with sound 12.
    #[test]
    fn w4_g21_f10_toggles_show_frame_rate() {
        let mut app = flow_app(None, vec![], vec![]);
        app.frame_release = true;
        let before = app.audio.played_count();
        app.diag_key(KeyCode::F10, true);
        assert!(app.show_frame_rate);
        assert_eq!(app.audio.played_count(), before + 1);
        app.diag_key(KeyCode::F10, false);
        app.diag_key(KeyCode::F10, true);
        assert!(!app.show_frame_rate);
    }

    /// The chat/edit gate (`:18708/:18736/:18757/:18774`): while the chat is
    /// open the F7/F8/F10 and Shift+F9 toggles stand down (and re-arm their
    /// latches); F11 has no gate.
    #[test]
    fn w4_g21_the_chat_gate_shuts_f7_f8_f10_but_not_f11() {
        let mut app = flow_app(None, vec![], vec![]);
        app.chat.open = true;
        app.draw_release = true;
        app.net_release = true;
        app.frame_release = true;
        app.release_ui = true;
        let before = app.audio.played_count();
        app.diag_key(KeyCode::F7, true);
        app.diag_key(KeyCode::F8, true);
        app.diag_key(KeyCode::F10, true);
        assert_eq!(app.draw_diag, 0);
        assert!(!app.net_diag);
        assert!(!app.show_frame_rate);
        assert_eq!(app.audio.played_count(), before, "the gated toggles play nothing");
        app.diag_key(KeyCode::F11, true);
        assert!(app.hide_ui, "F11 has no chat gate");
        assert_eq!(app.audio.played_count(), before + 1);
        // Shift+F9 carries the same `!drawingPlayerChat && !editSign &&
        // !editChest` gate (`Main.cs:18757`): the mode stands down while the
        // chat is open, and the else arm re-arms `RGBRelease`.
        app.physical_keys.insert(KeyCode::ShiftLeft);
        app.physical_keys.insert(KeyCode::F9);
        let mode_before = app.light_mode;
        app.diag_key(KeyCode::F9, true);
        assert_eq!(app.light_mode, mode_before, "chat gates Shift+F9");
        assert_eq!(
            app.audio.played_count(),
            before + 1,
            "no cue for the gated chord"
        );
        // Closing the chat lets the held chord fire exactly once.
        app.chat.open = false;
        app.diag_key(KeyCode::F9, true);
        assert_eq!(app.light_mode, mode_before.next(), "the chord cycles once");
        assert_eq!(app.audio.played_count(), before + 2, "one Menu_Tick cue");
        app.diag_key(KeyCode::F9, true);
        assert_eq!(app.light_mode, mode_before.next(), "held chord does not repeat");
    }

    /// Item A2 / AUDIT 4 c2118-c2119 — F4 must leave the legacy `debug_overlay`
    /// latch untouched; F1 is vanilla's default `Loadout1` row, so it is no
    /// longer a debug toggle (the debug overlay moved to F12 and is compiled
    /// in only under `feature = "debug"`).
    #[test]
    fn f4_is_no_longer_a_debug_window_binding() {
        let mut app = flow_app(None, vec![], vec![]);
        assert!(!app.debug_overlay);
        app.world_key(KeyCode::F4);
        assert!(!app.debug_overlay, "F4 must not open a debug window");
        app.debug = false;
        app.world_key(KeyCode::F1);
        assert!(!app.debug, "F1 is Loadout1, not a debug toggle");
        #[cfg(feature = "debug")]
        {
            app.world_key(KeyCode::F12);
            assert!(app.debug, "F12 toggles the debug overlay in debug builds");
        }
    }

    /// f2 L3-5 — `DoUpdate_AltEnter_ToggleFullscreen` (`Main.cs:18665-18680`):
    /// the chord toggles once while held, re-arms on release, and the same
    /// Enter is consumed (never opens the chat).
    #[test]
    fn f2_l3_5_alt_enter_toggles_fullscreen_once_per_press() {
        let mut app = flow_app(None, vec![], vec![]);
        app.physical_keys.insert(KeyCode::AltLeft);
        app.physical_keys.insert(KeyCode::Enter);
        let before = app.ingame_options.display.fullscreen;
        assert!(
            app.alt_enter_key(KeyCode::Enter, true),
            "the chord consumes the Enter"
        );
        assert_ne!(
            app.ingame_options.display.fullscreen, before,
            "the chord toggles fullscreen"
        );
        let toggled = app.ingame_options.display.fullscreen;
        // Held repeats do not re-toggle (the latch is false).
        assert!(app.alt_enter_key(KeyCode::Enter, true));
        assert_eq!(
            app.ingame_options.display.fullscreen, toggled,
            "held Alt+Enter never re-toggles"
        );
        // An unrelated key while the chord is held does NOT re-arm the latch.
        app.alt_enter_key(KeyCode::KeyW, true);
        assert!(app.alt_enter_key(KeyCode::Enter, true));
        assert_eq!(
            app.ingame_options.display.fullscreen, toggled,
            "the latch stays disarmed while Alt+Enter is held"
        );
        // Releasing Enter clears the chord and re-arms; the next press flips.
        app.physical_keys.remove(&KeyCode::Enter);
        app.alt_enter_key(KeyCode::Enter, false);
        app.physical_keys.insert(KeyCode::Enter);
        assert!(app.alt_enter_key(KeyCode::Enter, true));
        assert_eq!(
            app.ingame_options.display.fullscreen, before,
            "the re-armed press flips back"
        );
        // The raw physical set survives the chat's `keys` prune: with the
        // chat open Alt+Enter still toggles (and the Enter is consumed).
        app.chat.open = true;
        app.physical_keys.insert(KeyCode::AltLeft);
        app.keys.remove(&KeyCode::AltLeft);
        app.physical_keys.remove(&KeyCode::Enter);
        app.alt_enter_key(KeyCode::Enter, false);
        app.physical_keys.insert(KeyCode::Enter);
        assert!(app.alt_enter_key(KeyCode::Enter, true));
        assert_eq!(
            app.ingame_options.display.fullscreen, toggled,
            "Alt+Enter works with the chat open"
        );
        // Plain Enter (no Alt) falls through to the chat route.
        app.physical_keys.remove(&KeyCode::AltLeft);
        assert!(!app.alt_enter_key(KeyCode::Enter, true));
        // Enter pressed first, then Alt: the C# polls the pair every update,
        // so the completed chord still toggles (`Main.cs:18665-18680`).
        let before_enter_first = app.ingame_options.display.fullscreen;
        app.physical_keys.insert(KeyCode::AltLeft);
        assert!(
            !app.alt_enter_key(KeyCode::AltLeft, true),
            "the Alt press is not an Enter edge"
        );
        assert_ne!(
            app.ingame_options.display.fullscreen, before_enter_first,
            "Enter->Alt completes the chord and toggles"
        );
    }

    /// Item A3 — `Lang.GetRandomGameTitle` (`Lang.cs:312-315`) →
    /// `Language.RandomFromCategory("GameTitle")` (`Localization/LanguageManager.cs:425-431`):
    /// the title is one of the shipped rows; a missing category yields the
    /// `LocalizedText` key `"GameTitle.RANDOM"` (`:427-430`).
    #[test]
    fn the_window_title_reads_the_game_title_category() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let fallback = format!("Terraria {} (Rust port)", crate::GAME_VERSION);
        let title = window_title();
        let size = crate::lang::category_size("GameTitle");
        if size == 0 {
            assert_eq!(
                title, "GameTitle.RANDOM",
                "no resources: RandomFromCategory returns the key"
            );
        } else {
            // The shipped `GameTitle` rows include non-"Terraria"-prefixed
            // entries ("Super Terraria Kart"), so the `ne` proves the random
            // row came from the category rather than the fixed fallback arm.
            assert!(!title.is_empty(), "got {title:?}");
            assert_ne!(title, fallback, "the category replaces the fixed title");
            assert!(
                !crate::lang::random_from_category("GameTitle", 0).is_empty(),
                "the category resolves through the manager"
            );
        }
    }

    /// Item A1b — the boot window derives from the persisted display block
    /// (`Main.LoadSettings`, `Main.cs:4520-4585`): vanilla's
    /// `borderless && maximized` default fills the monitor, `fullscreen` takes
    /// the fullscreen arm, a non-maximized borderless window takes the monitor
    /// bounds (`SetDisplayModeAsBorderless`, `Main.cs:53717-53727`), and the
    /// harness override wins.
    #[test]
    fn boot_window_mode_reads_the_persisted_display_block() {
        let mut d = crate::ui::ingame_options::DisplayState::from_settings(
            &crate::settings::Settings::default(),
        );
        let monitor = PhysicalSize::new(2560, 1440);
        // Vanilla's first-run defaults (`Main.cs:1756-1758`).
        assert!(!d.fullscreen && d.borderless);
        assert_eq!(
            boot_window_mode(&d, true, false, monitor, true),
            BootWindowMode::BorderlessFullscreen {
                width: 2560,
                height: 1440
            },
            "borderless + maximized fills the monitor with a borderless window"
        );
        // `SetDisplayModeAsBorderless` (`Main.cs:53717-53727`): a borderless
        // window without maximize takes the MONITOR bounds, not the saved pair.
        d.width = 1920;
        d.height = 1080;
        assert_eq!(
            boot_window_mode(&d, false, false, monitor, true),
            BootWindowMode::BorderlessWindow {
                width: 2560,
                height: 1440
            }
        );
        // `startFullscreen` takes the fullscreen arm regardless of maximize.
        d.fullscreen = true;
        assert_eq!(
            boot_window_mode(&d, true, false, monitor, true),
            BootWindowMode::Fullscreen
        );
        // Decorated: the plain and maximized arms (`Main.cs:4549-4565`).
        d.fullscreen = false;
        d.borderless = false;
        assert_eq!(
            boot_window_mode(&d, false, false, monitor, true),
            BootWindowMode::Windowed {
                width: 1920,
                height: 1080
            }
        );
        assert_eq!(
            boot_window_mode(&d, true, false, monitor, true),
            BootWindowMode::MaximizedWindow {
                width: 1920,
                height: 1080
            }
        );
        // The deterministic harness override wins over every persisted state.
        d.fullscreen = true;
        d.borderless = true;
        assert_eq!(
            boot_window_mode(&d, true, true, monitor, true),
            BootWindowMode::DeterministicWindowed
        );
    }

    /// a13-152/a13-153 — the boot windowed/maximized arms clamp the saved
    /// `DisplayWidth/Height` like `SetDisplayMode`: the profile ceiling
    /// (plain window per-axis `Math.Min`, `Main.cs:68200-68201`; the
    /// borderless/maximized arm proportional, `:68160-68171`), the even mask
    /// and 800x600 floor (`:68219-68222`). The later `ClientInitialize`
    /// `CurrentDisplayMode` clamp (`:10923-10929`) rewrites only the logical
    /// `screenWidth/Height`, so the window keeps the maxScreen-capped size
    /// (c2151). Reach caps at 1920x1200 (`:3927-3929`), HiDef at 4096
    /// (`:3921-3923`).
    #[test]
    fn a13_152_boot_windowed_sizes_clamp_to_monitor_and_profile() {
        let mut d = crate::ui::ingame_options::DisplayState::default();
        d.fullscreen = false;
        d.borderless = false;
        d.width = 5000;
        d.height = 3000;
        // 1920x1080 monitor: Reach cap 1920x1200; the logical
        // `CurrentDisplayMode` clamp does not shrink the window (c2151).
        assert_eq!(
            boot_window_mode(&d, false, false, PhysicalSize::new(1920, 1080), true),
            BootWindowMode::Windowed {
                width: 1920,
                height: 1200
            },
            "windowed clamps to the Reach ceiling, not the monitor"
        );
        // 2560x1440 monitor: HiDef (4096) ceiling -> 4096x3000.
        assert_eq!(
            boot_window_mode(&d, false, false, PhysicalSize::new(2560, 1440), true),
            BootWindowMode::Windowed {
                width: 4096,
                height: 3000
            }
        );
        // 5120x2880 monitor (HiDef): the plain window hard-clamps each axis
        // (`Math.Min`, :68200-68201) -> 4096x3000; the maximized arm
        // proportionally scales 5000x3000 -> 4096x2456 (:68160-68171).
        assert_eq!(
            boot_window_mode(&d, false, false, PhysicalSize::new(5120, 2880), true),
            BootWindowMode::Windowed {
                width: 4096,
                height: 3000
            }
        );
        assert_eq!(
            boot_window_mode(&d, true, false, PhysicalSize::new(5120, 2880), true),
            BootWindowMode::MaximizedWindow {
                width: 4096,
                height: 2456
            }
        );
        // The even mask + 800x600 floor (:68219-68222).
        d.width = 801;
        d.height = 601;
        assert_eq!(
            boot_window_mode(&d, false, false, PhysicalSize::new(1920, 1080), true),
            BootWindowMode::Windowed {
                width: 800,
                height: 600
            }
        );
        d.width = 799;
        d.height = 599;
        assert_eq!(
            boot_window_mode(&d, false, false, PhysicalSize::new(1920, 1080), true),
            BootWindowMode::Windowed {
                width: 800,
                height: 600
            }
        );
        // `boot_window_size` unit checks with explicit profile ceilings.
        let reach = GraphicsProfile::Reach.max_screen();
        let hidef = GraphicsProfile::HiDef.max_screen();
        assert_eq!(
            boot_window_size(5000, 3000, reach, false),
            (1920, 1200),
            "plain Math.Min on Reach"
        );
        assert_eq!(
            boot_window_size(5000, 3000, reach, true),
            (1920, 1152),
            "proportional on Reach (:68160-68171)"
        );
        assert_eq!(
            boot_window_size(5000, 3000, hidef, false),
            (4096, 3000),
            "no CurrentDisplayMode cap on the window (:10923-10929, c2151)"
        );
    }

    /// c2152/c2154 — `UsedMovementKey` (`TriggersSet.cs:13`;
    /// `KeyConfiguration.cs:41-44`) is a sticky latch in the C#:
    /// `TriggersSet.Reset` (`:741-748`) clears only `KeyStatus`, and the flag
    /// is cleared only by mouse input (`PlayerInput.cs:1424-1464`), the
    /// revert-to-mouse mode (`:124-133`) or the rebind lock (`:886-889`) —
    /// never by a movement-key release, so the loading screen's cursor chase
    /// survives the last key-up.
    #[test]
    fn front_movement_release_keeps_the_world_load_cursor_latch() {
        let mut app = flow_app(None, vec![], vec![]);
        app.enter_front(crate::app::flow::FrontScreen::WorldLoad(Box::new(
            crate::ui::world_load::WorldLoadState::new(),
        )));
        // A movement key arms the sticky latch and seeds the chase
        // (`KeyConfiguration.cs:41-44`).
        app.keys.insert(KeyCode::ArrowUp);
        app.keys.insert(KeyCode::ArrowDown);
        let Some(crate::app::flow::FrontScreen::WorldLoad(s)) = app.front.as_mut() else {
            panic!("the loading screen is live");
        };
        // Mouse input put the screen in mouse mode (`PlayerInput.cs:1460-1464`);
        // the movement key then seeds `PlayerInput.MouseX/Y` at the mouse.
        s.clear_used_movement_key();
        s.activate_cursor([400.0, 300.0], 1.0, [64, 64, 64, 64]);
        assert!(s.used_movement_key, "a movement key sets UsedMovementKey");
        let seeded = s.cursor;
        s.tick_cursor_chase();
        assert_ne!(s.cursor, seeded, "the chase runs while the latch is set");
        // Releasing a key — even the last movement key — clears nothing.
        app.keys.remove(&KeyCode::ArrowUp);
        app.front_release_key(KeyCode::ArrowUp);
        app.keys.remove(&KeyCode::ArrowDown);
        app.front_release_key(KeyCode::ArrowDown);
        let Some(crate::app::flow::FrontScreen::WorldLoad(s)) = app.front.as_mut() else {
            panic!("the loading screen is live");
        };
        assert!(s.used_movement_key, "no movement key left: the latch stays");
        assert!(s.cursor_active, "the chase stays armed on key-up");
        let before = s.cursor;
        s.tick_cursor_chase();
        assert_ne!(s.cursor, before, "the chase keeps running after key-up");
        // Only mouse input / revert-to-mouse clears the latch
        // (`PlayerInput.cs:1460-1464`) via `clear_used_movement_key`.
        s.clear_used_movement_key();
        assert!(!s.used_movement_key);
        let frozen = s.cursor;
        s.tick_cursor_chase();
        assert_eq!(s.cursor, frozen, "cleared: the chase stops");
        // c2153 — `KeyConfiguration.cs:41-44` is broader than arrows +
        // `Up`/`Down`/`Left`/`Right`: `HotbarPlus`, `HotbarMinus` and the
        // `MenuUp`/`MenuDown`/`MenuLeft`/`MenuRight` rows (the loading screen
        // is `Main.gameMenu == true`, `Main.cs:1969`) count too. The default
        // keyboard preset binds none of them, so rebind them in the
        // controls-profile registry.
        app.ingame_options.controls.listening =
            Some(("HotbarPlus", crate::input_profiles::InputMode::Keyboard));
        assert!(app.ingame_options.controls.bind_key("P"));
        assert!(front_movement_key(&app, KeyCode::KeyP), "rebound HotbarPlus");
        app.ingame_options.controls.listening =
            Some(("HotbarMinus", crate::input_profiles::InputMode::Keyboard));
        assert!(app.ingame_options.controls.bind_key("F6"));
        assert!(front_movement_key(&app, KeyCode::F6), "rebound HotbarMinus");
        app.ingame_options.controls.listening =
            Some(("MenuUp", crate::input_profiles::InputMode::Keyboard));
        assert!(app.ingame_options.controls.bind_key("F7"));
        assert!(front_movement_key(&app, KeyCode::F7), "rebound MenuUp");
        app.ingame_options.controls.listening =
            Some(("MenuLeft", crate::input_profiles::InputMode::Keyboard));
        assert!(app.ingame_options.controls.bind_key("F8"));
        assert!(front_movement_key(&app, KeyCode::F8), "rebound MenuLeft");
        app.ingame_options.controls.listening =
            Some(("MenuDown", crate::input_profiles::InputMode::Keyboard));
        assert!(app.ingame_options.controls.bind_key("F10"));
        assert!(front_movement_key(&app, KeyCode::F10), "rebound MenuDown");
        app.ingame_options.controls.listening =
            Some(("MenuRight", crate::input_profiles::InputMode::Keyboard));
        assert!(app.ingame_options.controls.bind_key("F12"));
        assert!(front_movement_key(&app, KeyCode::F12), "rebound MenuRight");
        // The live `W/S/A/D` binds and arrows stay movement keys; an
        // unrelated key is not one.
        assert!(front_movement_key(&app, KeyCode::KeyW));
        assert!(front_movement_key(&app, KeyCode::KeyA));
        assert!(front_movement_key(&app, KeyCode::ArrowLeft));
        assert!(!front_movement_key(&app, KeyCode::KeyQ));
    }

    /// c0185 — `PlayerInput.ResetInputsOnActiveStateChange`
    /// (`PlayerInput.cs:507-529`): the focus flip resets the held input on
    /// loss and reopens the gate on regain. winit exposes no
    /// `Keyboard.GetState()` poll, so the regain re-sample is a documented
    /// limitation (`focus_changed`).
    #[test]
    fn c0185_focus_flip_clears_on_loss_and_reopens_the_gate() {
        let mut app = flow_app(None, vec![], vec![]);
        app.keys.insert(KeyCode::KeyD);
        app.physical_keys.insert(KeyCode::KeyD);
        app.focus_changed(false);
        assert!(!app.window_focused);
        assert!(!app.cursor_motion_allowed(), "unfocused freezes cursor motion");
        assert!(app.keys.is_empty(), "focus loss releases the held keys");
        assert!(app.physical_keys.is_empty());
        app.focus_changed(true);
        assert!(app.window_focused, "regain reopens the input gate");
        assert!(app.cursor_motion_allowed());
    }

    /// c0190 — `PlayerInput.MouseInput` returns before reading the mouse when
    /// `!FocusHelper.AllowInputProcessing` (`PlayerInput.cs:1412-1416`):
    /// cursor motion is ignored while the window is unfocused.
    #[test]
    fn c0190_cursor_motion_is_ignored_while_unfocused() {
        let mut app = flow_app(None, vec![], vec![]);
        assert!(app.cursor_motion_allowed(), "the focused window reads motion");
        app.focus_changed(false);
        assert!(!app.cursor_motion_allowed(), "unfocused freezes the pointer");
        app.focus_changed(true);
        assert!(app.cursor_motion_allowed());
    }

    /// c0187 (a13-157 / a03-055 / a03-056) — the emote wheel is a `UIList`:
    /// `UserInterface.Update` delivers the wheel only to the element under the
    /// pointer (`UserInterface.cs:223-226`; `UIList.ScrollWheel`,
    /// `UIList.cs:109-116`), and `ViewPosition -= evt.ScrollWheelValue` spends
    /// the raw 120-unit detent (`PlayerInput.cs:898-899`, `WHEEL_STEP`), not
    /// the 36 px cell stride.
    #[test]
    fn c0187_emote_wheel_hit_tests_the_list_and_spends_120_per_detent() {
        let mut app = flow_app(None, vec![], vec![]);
        app.emotes.open();
        let (sw, sh) = app.hud_screen_size();
        let panel = crate::ui::emotes::panel_rect(Vec2::new(sw, sh), true);
        let attached = crate::ui::emotes::scrollbar_attaches(&app.emotes.groups, &panel);
        assert!(attached, "the default page has an attached scrollbar");
        let list = crate::ui::emotes::list_rect(&panel, attached);
        // Inside the list rect: the list is the scroll target.
        app.mouse_pos = Vec2::new(list[0] + 10.0, list[1] + 10.0);
        assert_eq!(app.emote_wheel_target(), Some(list));
        // The Back panel is outside the list: the wheel misses.
        let back = crate::ui::emotes::back_rect(&panel);
        app.mouse_pos = Vec2::new(back[0] + back[2] * 0.5, back[1] + back[3] * 0.5);
        assert!(app.emote_wheel_target().is_none(), "Back is not a UIList");
        // The scrollbar is a container sibling appended after the list
        // (`UIEmotesMenu.cs:295-299`): a wheel over it bubbles past the list.
        let bar = crate::ui::emotes::scrollbar_rect(&panel);
        app.mouse_pos = Vec2::new(bar[0] + bar[2] * 0.5, bar[1] + bar[3] * 0.5);
        assert!(
            app.emote_wheel_target().is_none(),
            "the scrollbar misses the list"
        );
        // A point outside the panel entirely misses too.
        app.mouse_pos = Vec2::new(5.0, 5.0);
        assert!(app.emote_wheel_target().is_none());
        // One wheel-down detent moves the view by 120 px, not CELL (36).
        let max = crate::ui::emotes::max_scroll(&app.emotes.groups, &list);
        assert!(max >= 120.0, "the default page scrolls past one detent (max {max})");
        app.emotes.scroll = 0.0;
        app.emote_wheel_scroll(-1, &list);
        assert_eq!(app.emotes.scroll, 120.0, "one detent = WHEEL_STEP px");
        app.emotes.close();
        assert!(app.emote_wheel_target().is_none(), "the closed wheel has no target");
    }

    /// c0189/c2157 — `UserInterface.HandleClick` (`UserInterface.cs:236-255`):
    /// a `DoubleClick` press leaves `LastDown` set, so the release still raises
    /// `ClickEvent(lastDown)` whenever `lastDown.ContainsPoint(MousePosition)`
    /// (`:250`) — there is no comparison against the element currently under
    /// the cursor or the pressed id. `release_at_live` carries that old-element
    /// point test into the `Click` event (`ui/pointer.rs:434-437`).
    #[test]
    fn c0189_release_after_double_press_still_clicks_the_pressed_element() {
        use crate::ui::pointer::{PointerButton, PointerEvent, PointerState};
        let rect = [10.0f32, 10.0, 20.0, 20.0];
        // Press → release inside element 4 sets `LastClicked = 4`; a second
        // press of element 4 within 500 ms raises `DoubleClick` and keeps
        // `LastDown = 4` (`UserInterface.cs:240-245`).
        let mut pointer = PointerState::default();
        assert_eq!(
            pointer.press_at(1000.0, PointerButton::Left, Some(4), Some(rect)),
            Some(PointerEvent::Down)
        );
        assert_eq!(
            pointer.release_at_live(
                1050.0,
                PointerButton::Left,
                Vec2::new(15.0, 15.0),
                Some(4),
                Some(rect),
            ),
            Some(PointerEvent::Click)
        );
        assert_eq!(
            pointer.press_at(1100.0, PointerButton::Left, Some(4), Some(rect)),
            Some(PointerEvent::DoubleClick)
        );
        // The trailing release lands inside the pressed element's live rect
        // even though the current hit id is another element (9): C# still
        // raises `ClickEvent(lastDown)` on element 4 (c2157).
        let event = pointer.release_at_live(
            1150.0,
            PointerButton::Left,
            Vec2::new(15.0, 15.0),
            Some(9),
            Some(rect),
        );
        assert_eq!(event, Some(PointerEvent::Click));
        assert!(front_release_should_click(event));
        assert_eq!(pointer.last_clicked(PointerButton::Left), Some(4));
        // Outside the pressed element's rect the release is `MouseUp` only,
        // even when the live hit id equals the pressed id.
        let mut pointer = PointerState::default();
        pointer.press_at(1000.0, PointerButton::Left, Some(4), Some(rect));
        let event = pointer.release_at_live(
            1050.0,
            PointerButton::Left,
            Vec2::new(50.0, 50.0),
            Some(4),
            Some(rect),
        );
        assert_eq!(event, Some(PointerEvent::Up));
        assert!(!front_release_should_click(event));
        assert!(!front_release_should_click(Some(PointerEvent::Down)));
        assert!(!front_release_should_click(None));
    }

    /// c1151/c1153 — the press/release screen classification: the
    /// `OnLeftMouseDown` screens activate on the press edge; only the card
    /// screens consume the `DoubleClick` press.
    #[test]
    fn c1151_c1153_front_press_and_double_click_screens() {
        use crate::app::flow::FrontScreen;
        let creation = FrontScreen::CharCreation(crate::ui::char_creation::CreationState::new());
        assert!(front_activates_on_press(Some(&creation)));
        let world = FrontScreen::WorldCreation(crate::ui::world_creation::NewWorldDraft::new(0, 0));
        assert!(front_activates_on_press(Some(&world)));
        assert!(!front_activates_on_press(Some(&FrontScreen::CharSelect)));
        assert!(!front_activates_on_press(Some(&FrontScreen::WorldSelect)));
        assert!(front_has_double_click_cards(Some(&FrontScreen::CharSelect)));
        assert!(front_has_double_click_cards(Some(&FrontScreen::WorldSelect)));
        assert!(!front_has_double_click_cards(Some(&creation)));
        assert!(!front_has_double_click_cards(Some(&world)));
    }

    /// A08-0211 — the workshop list screens' Publish buttons are
    /// `UIIconTextButton`s: `LeftMouseDown` (`UIIconTextButton.cs:103-107`)
    /// plays 12 on the PRESS edge; the release handler
    /// (`PublishButtonClick_ImportWorldToLocalFiles`, `:73-79`) and the body
    /// double-click play nothing. Press on the button ticks once, release
    /// opens the form silently; a press on the row BODY ticks nothing.
    #[test]
    fn a08_0211_workshop_publish_button_ticks_on_press_not_release() {
        use crate::app::flow::FrontScreen;
        use crate::ui::workshop_publish;
        let mut state = workshop_publish::PublishWorldsState::default();
        state.worlds.push(crate::ui::save_list::WorldEntry {
            name: "World".into(),
            valid: true,
            ..Default::default()
        });
        let mut app = flow_app(
            Some(FrontScreen::WorkshopPublishWorlds(Box::new(state.clone()))),
            vec![],
            vec![],
        );
        let (sw, sh) = app.front_screen_size();
        let screen = Vec2::new(sw, sh);
        let l = workshop_publish::list_layout(screen, 1, 82.0);
        let row_rect = [l.list[0], l.list[1], l.list[2], l.list[3]];
        let action = workshop_publish::world_action_rect(&app.lookups, row_rect, 0);
        app.mouse_pos = Vec2::new(action[0] + action[2] * 0.5, action[1] + action[3] * 0.5);
        let before = app.audio.played_count();
        app.pointer_event = None;
        app.front_press_click();
        assert_eq!(
            app.audio.played_count(),
            before + 1,
            "`UIIconTextButton.LeftMouseDown` tick 12 on the press edge"
        );
        app.handle_front_click();
        assert!(
            matches!(app.front, Some(FrontScreen::WorkshopPublishInfo { .. })),
            "the release `OnLeftClick` opens the publish-info form"
        );
        assert_eq!(
            app.audio.played_count(),
            before + 1,
            "the release handler and the hop are silent (no second 12, no 10)"
        );
        // A press on the row body (double-click publish path) ticks nothing.
        let mut body_app = flow_app(
            Some(FrontScreen::WorkshopPublishWorlds(Box::new(state))),
            vec![],
            vec![],
        );
        body_app.mouse_pos = Vec2::new(
            row_rect[0] + row_rect[2] * 0.5,
            row_rect[1] + 10.0,
        );
        let body_hit = workshop_publish::hit_element(
            &l,
            &body_app.lookups,
            "UI.WorkshopSelectWorldToPublishMenuTitle",
            1,
            82.0,
            0.0,
            |rr, i| workshop_publish::world_action_rect(&body_app.lookups, rr, i),
            |rr, i| workshop_publish::world_icon_rect(&body_app.lookups, rr, i),
            body_app.mouse_pos,
        );
        assert!(
            body_hit.is_some_and(|id| {
                id >= workshop_publish::ROW_BASE
                    && (id - workshop_publish::ROW_BASE) % workshop_publish::ROW_PARTS
                        == workshop_publish::PART_BODY
            }),
            "the probe point is the row body"
        );
        let before = body_app.audio.played_count();
        body_app.front_press_click();
        assert_eq!(
            body_app.audio.played_count(),
            before,
            "the card body is not a `UIIconTextButton` — no press tick"
        );
    }

    /// c0195 — `Main.GetInputText`'s `Ctrl && !Alt` arm includes `Insert` as
    /// the copy alias of `C` (`Main.cs:20320`): the early return in the chat
    /// and virtual-keyboard passes must let Ctrl+Insert through with an empty
    /// typed queue.
    #[test]
    fn c0195_ctrl_insert_reaches_get_input_text() {
        assert!(
            input_text_shortcut(true, false, false, true, KeyCode::Insert),
            "Ctrl+Insert is the copy shortcut (`Main.cs:20320`)"
        );
        assert!(input_text_shortcut(true, false, false, true, KeyCode::KeyC));
        assert!(
            !input_text_shortcut(true, true, false, true, KeyCode::Insert),
            "Ctrl+Alt skips the Ctrl arm (the else branch needs Shift)"
        );
        assert!(
            !input_text_shortcut(true, false, false, false, KeyCode::Insert),
            "repeat events are not a press edge"
        );
        assert!(input_text_shortcut(false, false, true, true, KeyCode::Insert));
        assert!(input_text_shortcut(false, false, true, true, KeyCode::Delete));
        assert!(!input_text_shortcut(false, false, true, true, KeyCode::KeyZ));
        // c2042 — the Shift arm is the `else` of `Ctrl && !Alt`
        // (`Main.cs:20309`/`:20329`/`:20331`): Ctrl+Shift+Delete enters the
        // Ctrl arm and ignores Delete; Ctrl+Alt+Shift+Insert reaches the Shift
        // arm (Ctrl+Alt fails `!PressingAlt`).
        assert!(
            !input_text_shortcut(true, false, true, true, KeyCode::Delete),
            "Ctrl+Shift+Delete never reaches the Shift arm"
        );
        assert!(input_text_shortcut(true, true, true, true, KeyCode::Insert));
    }

    /// c0427 follow-up (a04-005) — `Lighting.Mode` is one static in C#
    /// (`Main.cs:18762`) and `SaveSettings` writes it (`:4405`): the Shift+F9
    /// toggle mirrors the mode into `settings.light_mode`, so the next
    /// `apply_settings` (options toggle, zoom drag, …) keeps it.
    #[test]
    fn c0427_f9_toggle_mirrors_the_mode_into_settings_light_mode() {
        let mut app = flow_app(None, vec![], vec![]);
        app.settings.light_mode = 0;
        app.light_mode = tr_core::lighting::LightMode::ALL[0];
        app.physical_keys.insert(KeyCode::ShiftLeft);
        app.physical_keys.insert(KeyCode::F9);
        app.diag_key(KeyCode::F9, true);
        let expected = tr_core::lighting::LightMode::ALL[0].next();
        assert_eq!(app.light_mode, expected, "Shift+F9 cycles the live mode");
        let ordinal = tr_core::lighting::LightMode::ALL
            .iter()
            .position(|m| *m == expected)
            .unwrap() as u8;
        assert_eq!(
            app.settings.light_mode, ordinal,
            "the persisted setting follows the live mode"
        );
        app.apply_settings();
        assert_eq!(
            app.light_mode, expected,
            "apply_settings keeps the toggled mode"
        );
    }

    /// c2046 — `DoUpdate_F9_ToggleLighting` (`Main.cs:18755-18770`) runs in
    /// the pre-menu diagnostic pass (`diag_key`, called before the chat/menu/
    /// front returns): Shift+F9 cycles the mode there, gated only on chat/
    /// sign/chest.
    #[test]
    fn c2046_shift_f9_toggles_lighting_in_the_pre_menu_pass() {
        let mut app = flow_app(None, vec![], vec![]);
        let before = app.light_mode;
        // Bare F9 is inert (the Shift chord gate, `Main.cs:18758`).
        app.physical_keys.insert(KeyCode::F9);
        app.diag_key(KeyCode::F9, true);
        assert_eq!(app.light_mode, before, "F9 without Shift does nothing");
        // Shift+F9 cycles through the pre-route pass.
        app.physical_keys.insert(KeyCode::ShiftLeft);
        app.diag_key(KeyCode::F9, true);
        assert_eq!(app.light_mode, before.next(), "Shift+F9 cycles the mode");
        // `!drawingPlayerChat` closes the gate.
        app.chat.open = true;
        app.diag_key(KeyCode::F9, true);
        assert_eq!(app.light_mode, before.next(), "chat gates F9");
    }

    /// c2045 — a gamepad-tab Manage Controls listener does not accept a
    /// mouse key (`CheckRebindingProcessKeyboard` returns false for the
    /// non-Keyboard/KeyboardUI modes), so the click passes through and the
    /// listener stays armed.
    #[test]
    fn c2045_gamepad_listener_mouse_click_passes_through() {
        let mut app = flow_app(None, vec![], vec![]);
        app.ingame_options.open = true;
        app.ingame_options.controls_open = true;
        app.ingame_options.controls.listening = Some((
            "Jump",
            crate::input_profiles::InputMode::XBoxGamepad,
        ));
        assert!(!app.bind_listening_mouse(MouseButton::Left));
        assert!(app.ingame_options.controls.listening.is_some());
    }

    /// c2047-c2051 — the search bars run `Main.GetInputText`
    /// (`UISearchBar.cs:155`): Ctrl+Z clears, Ctrl+Shift+Delete stays in the
    /// Ctrl arm (`Main.cs:20309`), typed text appends, Backspace trims, and
    /// the 50 cap counts UTF-16 code units (`Utils.TrimUserString`).
    #[test]
    fn c2047_c2051_search_bar_input_runs_get_input_text() {
        let mut keys = std::collections::HashSet::new();
        keys.insert(KeyCode::ControlLeft);
        assert_eq!(
            search_bar_input(&keys, "iron", KeyCode::KeyZ, None, false).as_deref(),
            Some(""),
            "Ctrl+Z clears the box"
        );
        keys.insert(KeyCode::ShiftLeft);
        assert_eq!(
            search_bar_input(&keys, "iron", KeyCode::Delete, None, false),
            None,
            "Ctrl+Shift+Delete enters the Ctrl arm and ignores Delete"
        );
        keys.clear();
        assert_eq!(
            search_bar_input(&keys, "iro", KeyCode::KeyN, Some("n"), false).as_deref(),
            Some("iron"),
            "typed text appends"
        );
        assert_eq!(
            search_bar_input(&keys, "iron", KeyCode::Backspace, None, false).as_deref(),
            Some("iro"),
            "Backspace trims the last character"
        );
        // c2050 — 24 emoji + 'a' = 49 UTF-16 units; an astral char needs two
        // more (51) and `TrimUserString` drops the split pair.
        let mut base = "\u{1F600}".repeat(24);
        base.push('a');
        let next =
            search_bar_input(&keys, &base, KeyCode::KeyX, Some("\u{1F600}"), false).unwrap();
        assert_eq!(next, base, "the 51st/52nd unit is trimmed whole");
        assert_eq!(next.encode_utf16().count(), 49);
    }
}

#[cfg(test)]
mod display_surface_tests {
    use super::*;
    use super::tests::map_app;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::ui::ingame_options::DisplayState;

    /// `Main.SetDisplayMode` (`Main.cs:68117-68281`): fullscreen keeps the
    /// chosen internal backbuffer; windowed follows the client rect.
    #[test]
    fn fullscreen_uses_the_chosen_internal_resolution() {
        let hidef = GraphicsProfile::HiDef.max_screen();
        let reach = GraphicsProfile::Reach.max_screen();
        let mut d = DisplayState::default();
        d.width = 1920;
        d.height = 1080;
        assert_eq!(
            surface_size_for(true, (d.width, d.height), PhysicalSize::new(2560, 1440), false, hidef),
            PhysicalSize::new(1920, 1080)
        );
        assert_eq!(
            surface_size_for(false, (d.width, d.height), PhysicalSize::new(1600, 900), false, hidef),
            PhysicalSize::new(1600, 900)
        );
        // Windowed also clamps to 800x600..4096, scales an over-cap size down
        // PROPORTIONALLY only on the borderless/maximized arm
        // (`Main.cs:68160-68171`); a plain window hard-clamps each axis
        // (`Math.Min`, `Main.cs:68200-68201`). Both mask the axes even
        // (`:68219-68222`).
        assert_eq!(
            surface_size_for(false, (d.width, d.height), PhysicalSize::new(801, 601), false, hidef),
            PhysicalSize::new(800, 600)
        );
        // 5000x3000 on a plain window: per-axis `Math.Min` -> 4096x3000
        // (both already even); the borderless/maximized arm instead keeps the
        // aspect: height = 3000 / 5000 * 4096 = 2457, masked to 2456.
        assert_eq!(
            surface_size_for(false, (d.width, d.height), PhysicalSize::new(5000, 3000), false, hidef),
            PhysicalSize::new(4096, 3000)
        );
        assert_eq!(
            surface_size_for(false, (d.width, d.height), PhysicalSize::new(5000, 3000), true, hidef),
            PhysicalSize::new(4096, 2456)
        );
        // a13-151: the Reach profile caps at `MaxWorldViewSize` 1920x1200
        // (`Main.cs:3927-3929`, `:764-766`). Plain window: per-axis
        // `Math.Min` -> 1920x1200; proportional arm: width 5000 -> 1920,
        // height = 3000 / 5000 * 1920 = 1152 (even, under 1200).
        assert_eq!(
            surface_size_for(false, (d.width, d.height), PhysicalSize::new(5000, 3000), false, reach),
            PhysicalSize::new(1920, 1200)
        );
        assert_eq!(
            surface_size_for(false, (d.width, d.height), PhysicalSize::new(5000, 3000), true, reach),
            PhysicalSize::new(1920, 1152)
        );
        // A zero pending size is floored to 800x600, like the C# locals
        // (`Main.cs:68219-68222`).
        d.width = 0;
        d.height = 0;
        assert_eq!(
            surface_size_for(true, (d.width, d.height), PhysicalSize::new(800, 600), false, reach),
            PhysicalSize::new(800, 600)
        );
    }

    /// f2 L3-4 — winit reports the borderless form and exclusive fullscreen
    /// through the same `Fullscreen` state; only the persisted
    /// `Fullscreen`/`TR_FORCE_FULLSCREEN` arm stretches the chosen internal
    /// resolution. `SetDisplayModeAsBorderless` (`Main.cs:53717-53727`) uses
    /// the monitor, so a borderless window must NOT stretch the saved pair.
    #[test]
    fn f2_l3_4_borderless_fullscreen_is_not_the_internal_resolution_arm() {
        assert!(exclusive_fullscreen_state(true, true, false), "startFullscreen");
        assert!(
            exclusive_fullscreen_state(true, false, true),
            "the QA force pin"
        );
        assert!(
            !exclusive_fullscreen_state(true, false, false),
            "borderless fullscreen uses the monitor, not the saved grid"
        );
        assert!(!exclusive_fullscreen_state(false, true, false), "windowed");
        // The borderless boot itself takes the monitor bounds (L3-5).
        let d = DisplayState {
            fullscreen: false,
            borderless: true,
            width: 1600,
            height: 900,
        };
        assert_eq!(
            boot_window_mode(&d, false, false, PhysicalSize::new(1920, 1080), true),
            BootWindowMode::BorderlessWindow {
                width: 1920,
                height: 1080
            }
        );
    }

    /// c0197 — `Main.SetDisplayMode` (`Main.cs:68160-68171`, `:68219-68222`):
    /// the fullscreen arm also runs the proportional `maxScreenW/H` cap, the
    /// even mask (`&= 0x7FFFFFFE`) and the 800x600 floor on the chosen
    /// internal resolution.
    #[test]
    fn c0197_fullscreen_internal_resolution_is_capped_masked_and_floored() {
        let hidef = GraphicsProfile::HiDef.max_screen();
        let reach = GraphicsProfile::Reach.max_screen();
        // Odd internal pair: both axes mask even.
        assert_eq!(
            surface_size_for(
                true,
                (1921, 1081),
                PhysicalSize::new(2560, 1440),
                false,
                hidef
            ),
            PhysicalSize::new(1920, 1080)
        );
        // Over the HiDef 4096 ceiling: proportional cap (3000/5000*4096 =
        // 2457.6 -> 2457), then the even mask -> 2456.
        assert_eq!(
            surface_size_for(
                true,
                (5000, 3000),
                PhysicalSize::new(5120, 2880),
                false,
                hidef
            ),
            PhysicalSize::new(4096, 2456)
        );
        // Over the Reach 1920x1200 ceiling: 5000x3000 -> 1920x1152.
        assert_eq!(
            surface_size_for(
                true,
                (5000, 3000),
                PhysicalSize::new(2560, 1440),
                false,
                reach
            ),
            PhysicalSize::new(1920, 1152)
        );
        // Below the floor: 0x0 -> 800x600.
        assert_eq!(
            surface_size_for(true, (0, 0), PhysicalSize::new(800, 600), false, hidef),
            PhysicalSize::new(800, 600)
        );
    }

    /// c23484 — the Steam disclaimer's own `OnMouseOver` handler plays 12
    /// unconditionally (`AWorkshopPublishInfoState.cs:263-268`, sound 12 at
    /// :265) and the same GroupOptionButton's DrawSelf latch plays 12 again on
    /// the first drawn hover frame (`GroupOptionButton.cs:212-218`; `_hovered`
    /// is set after the handler at `:259-263`). Entering HIT_DISCLAIMER
    /// therefore plays TWO Menu_Ticks; every other hit keeps one.
    #[test]
    fn c23484_disclaimer_hover_edge_plays_two_menu_ticks() {
        let mut app = flow_app(None, vec![], vec![]);
        let before = app.audio.played_count();
        app.front_hover_tick(Some(crate::ui::workshop_publish_info::HIT_DISCLAIMER));
        assert_eq!(
            app.audio.played_count(),
            before + 2,
            "two 12s on the disclaimer's enter edge"
        );
        app.front_hover_tick(Some(crate::ui::workshop_publish_info::HIT_DISCLAIMER));
        assert_eq!(app.audio.played_count(), before + 2, "no repeat inside");
        app.front_hover_tick(Some(crate::ui::workshop_publish_info::HIT_BACK));
        assert_eq!(
            app.audio.played_count(),
            before + 3,
            "other hits stay at one tick"
        );
    }

    /// A08-0398 — `CreateSteamDisclaimer` (`AWorkshopPublishInfoState.cs:
    /// 212-255`): the nested 60-px `UIElement` (`:226-233`) is a separate
    /// `GetElementAt` target from the group button (top 4 px). Entering
    /// either from outside still plays the handler 12 + the DrawSelf latch
    /// 12 (two ticks), but crossing `button.y+4` inside the disclaimer
    /// re-bubbles `MouseOver` (handler 12 once; `_soundedHover` stays
    /// latched), so it plays exactly one tick.
    #[test]
    fn a08_0398_disclaimer_inner_boundary_reticks_once() {
        use crate::ui::workshop_publish_info::{HIT_DISCLAIMER, HIT_DISCLAIMER_BODY};
        let mut app = flow_app(None, vec![], vec![]);
        let before = app.audio.played_count();
        app.front_hover_tick(Some(HIT_DISCLAIMER_BODY));
        assert_eq!(
            app.audio.played_count(),
            before + 2,
            "entering the nested body from outside plays two ticks"
        );
        app.front_hover_tick(Some(HIT_DISCLAIMER));
        assert_eq!(
            app.audio.played_count(),
            before + 3,
            "crossing to the button's top 4 px replays the handler tick once"
        );
        app.front_hover_tick(Some(HIT_DISCLAIMER_BODY));
        assert_eq!(
            app.audio.played_count(),
            before + 4,
            "crossing back to the nested body ticks once"
        );
        app.front_hover_tick(None);
        app.front_hover_tick(Some(HIT_DISCLAIMER));
        assert_eq!(
            app.audio.played_count(),
            before + 6,
            "re-entering from outside plays two ticks again"
        );
    }

    /// c2107 — the release latches start armed (the C# per-update else-arm
    /// arms them on the first key-up frame, `Main.cs:18678`/`:18702`/`:18730`/
    /// `:18751`/`:18792`), so the first F7/F8/F10/F11 press after launch
    /// toggles instead of being swallowed.
    #[test]
    fn c2107_f_key_latches_start_armed() {
        let mut app = flow_app(None, vec![], vec![]);
        assert!(app.release_ui && app.draw_release && app.net_release && app.frame_release);
        app.diag_key(KeyCode::F11, true);
        assert!(app.hide_ui, "the first F11 press after launch toggles");
    }

    /// c2108/c2109 — F7's Alt test reads the live `physical_keys`
    /// (`Main.cs:18713` `keyState`), not the chat-pruned `keys`.
    #[test]
    fn c2108_f7_alt_reads_live_physical_keys() {
        let mut app = flow_app(None, vec![], vec![]);
        app.physical_keys.insert(KeyCode::AltLeft);
        app.diag_key(KeyCode::F7, true);
        assert_eq!(app.draw_diag, 0, "Alt branch leaves drawDiag alone");
        app.physical_keys.remove(&KeyCode::AltLeft);
        app.diag_key(KeyCode::F7, false);
        app.diag_key(KeyCode::F7, true);
        assert_eq!(app.draw_diag, 1, "plain F7 cycles drawDiag");
    }

    /// c2101 — a focus loss clears the legacy-menu `mouseLeft` mirror and the
    /// UI drag latches (C# releases `MouseInfo` while unfocused,
    /// `PlayerInput.cs:507-529`).
    #[test]
    fn c2101_focus_loss_clears_menu_and_ui_drag_latches() {
        let mut app = flow_app(None, vec![], vec![]);
        let mut m = crate::menu::Menu::new(crate::settings::Settings::default(), String::new());
        m.mouse_down = true;
        app.menu = Some(m);
        app.front_scroll_drag = Some(4.0);
        app.achievements_scroll_drag = Some(4.0);
        app.emote_scroll_drag = Some(4.0);
        app.bestiary_ui.info_scroll_drag = Some(4.0);
        app.ui_left_press = true;
        app.ui_left_release = false;
        app.focus_changed(false);
        assert!(!app.menu.as_ref().unwrap().mouse_down);
        assert_eq!(app.front_scroll_drag, None);
        assert_eq!(app.achievements_scroll_drag, None);
        assert_eq!(app.emote_scroll_drag, None);
        assert_eq!(app.bestiary_ui.info_scroll_drag, None);
        assert!(!app.ui_left_press && app.ui_left_release);
    }

    /// c2099/c2100 — the per-frame `GetInputText` held-Backspace machine
    /// (`Main.cs:20369-20387`) repeats into the crafting search bar and the
    /// legacy menu input pages (15-frame delay, then the trim).
    #[test]
    fn c2100_text_field_tick_repeats_held_backspace() {
        let mut app = flow_app(None, vec![], vec![]);
        app.window_focused = true;
        crate::ui::crafting::set_search_text("abcdefghij");
        crate::ui::crafting::set_search_focused(true);
        app.physical_keys.insert(KeyCode::Backspace);
        app.text_field_tick(); // press frame: the machine resets (count 15)
        assert_eq!(crate::ui::crafting::search_text(), "abcdefghij");
        for _ in 0..15 {
            app.text_field_tick();
        }
        assert_eq!(crate::ui::crafting::search_text(), "abcdefghij");
        app.text_field_tick();
        assert_eq!(crate::ui::crafting::search_text(), "abcdefghi");
        crate::ui::crafting::set_search_focused(false);
        crate::ui::crafting::set_search_text("");

        let mut m = crate::menu::Menu::new(crate::settings::Settings::default(), String::new());
        m.page = crate::menu::Page::HostPassword;
        m.server_password = "secret".into();
        app.menu = Some(m);
        app.text_backspace_repeat = Default::default();
        app.text_backspace_old = false;
        app.text_field_tick();
        for _ in 0..15 {
            app.text_field_tick();
        }
        assert_eq!(app.menu.as_ref().unwrap().server_password, "secret");
        app.text_field_tick();
        assert_eq!(app.menu.as_ref().unwrap().server_password, "secre");
    }

    /// A09-0230 — `GraphicsAdapter.DefaultAdapter.CurrentDisplayMode`
    /// (`Main.cs:11118`) is the primary display: `sync_surface_size` takes
    /// `primary_monitor().or_else(current_monitor)` like
    /// `ingame_options::max_screen_size`, not the window's current monitor.
    #[test]
    fn a09_0230_sync_surface_size_profile_reads_primary_monitor() {
        let src = include_str!("loop.rs");
        let start = src
            .find("pub(crate) fn sync_surface_size")
            .expect("sync_surface_size");
        let body = &src[start..];
        let end = body
            .find("selected_graphics_profile")
            .expect("the profile selection");
        let slice = &body[..end];
        assert!(
            slice.contains(".primary_monitor()"),
            "A09-0230: the profile ceiling reads the primary monitor"
        );
        assert!(
            slice.contains(".or_else(|| window.current_monitor())"),
            "A09-0230: fall back to the current monitor only when none is primary"
        );
    }

    /// C0197 — the per-frame `RedrawRequested` guard reuses the cached surface
    /// target while the window state/display settings key is unchanged; the
    /// monitor enumeration sits behind the cache miss.
    #[test]
    fn a5_c0197_surface_size_cache_skips_monitor_query() {
        let key = SurfaceCacheKey {
            window: 0x1000,
            width: 1280,
            height: 720,
            fullscreen: false,
            exclusive: false,
            maximized: false,
            borderless: false,
            support_4k: true,
            display_width: 1280,
            display_height: 720,
            hidef: true,
        };
        surface_cache_clear();
        assert_eq!(surface_cache_get(key), None);
        surface_cache_put(key, (1280, 720));
        assert_eq!(surface_cache_get(key), Some((1280, 720)));
        let mut resized = key;
        resized.width = 1600;
        assert_eq!(surface_cache_get(resized), None);
        let mut fullscreen = key;
        fullscreen.fullscreen = true;
        assert_eq!(surface_cache_get(fullscreen), None);
        surface_cache_clear();
        assert_eq!(surface_cache_get(key), None);
        let src = include_str!("loop.rs");
        let start = src
            .find("pub(crate) fn sync_surface_size")
            .expect("sync_surface_size");
        let body = &src[start..];
        let hit = body
            .find("surface_cache_get(cache_key)")
            .expect("surface cache lookup");
        let monitor = body.find(".primary_monitor()").expect("primary monitor");
        assert!(
            hit < monitor,
            "monitor enumeration sits behind the cache lookup"
        );
    }

    /// A09-0231 — `Main.DoUpdate_HandleChat` (`Main.cs:18616-18630`): an IME
    /// commit into the open chat runs the width trim and plays `Menu_Tick`
    /// only when the post-trim line changed, like typed characters.
    #[test]
    fn a09_0231_ime_commit_trims_chat_and_plays_the_tick() {
        let mut app = flow_app(None, vec![], vec![]);
        app.chat.open = true;
        app.chat.text.clear();
        let before = app.audio.played_count();
        app.chat_ime_event(Ime::Commit("你好".into()));
        assert_eq!(app.chat.text, "你好");
        assert_eq!(
            app.audio.played_count(),
            before + 1,
            "Menu_Tick on a changed committed chat line"
        );
        app.chat_ime_event(Ime::Commit(String::new()));
        assert_eq!(
            app.audio.played_count(),
            before + 1,
            "an empty commit is not a change"
        );
    }

    /// A09-0232 — `PlayerInput.MouseInput` (`PlayerInput.cs:1418-1427`):
    /// on focus regain the real cursor is re-read and converted with the
    /// `RawMouseScale` ratio (client pixels -> internal backbuffer) instead of
    /// staying at the pre-Alt-Tab point.
    #[test]
    fn a09_0232_focus_regain_resamples_pointer_with_raw_mouse_scale() {
        assert_eq!(
            cursor_to_backbuffer((120, 60), (1920, 1080), (3840, 2160)),
            Vec2::new(240.0, 120.0),
            "fullscreen internal backbuffer scales the OS cursor pixels"
        );
        assert_eq!(
            cursor_to_backbuffer((-10, 5), (0, 0), (3840, 2160)),
            Vec2::new(-10.0, 5.0),
            "unknown client rect stays identity"
        );
        let src = include_str!("loop.rs");
        let start = src
            .find("fn focus_changed(&mut self, focused: bool)")
            .expect("focus_changed");
        let end = src[start..]
            .find("fn cursor_motion_allowed")
            .expect("cursor_motion_allowed")
            + start;
        let slice = &src[start..end];
        assert!(
            slice.contains("self.refresh_pointer_on_focus();"),
            "A09-0232: regain re-reads the cursor"
        );
        assert!(
            slice.contains("cursor_client_position(window)"),
            "A09-0232: the OS cursor is queried for the focused window"
        );
    }

    /// A09-0233 — `Main.DoUpdate` polls F10/F9/F8/F7 every accepted update
    /// (`Main.cs:17427-17431`): holding the key through a chat gate re-arms
    /// the latch and toggles on the first ungated update without a new key
    /// event.
    #[test]
    fn a09_0233_polled_f_key_latches_fire_after_the_chat_gate_opens() {
        let mut app = flow_app(None, vec![], vec![]);

        // F7 held across the chat gate.
        let before = app.audio.played_count();
        app.physical_keys.insert(KeyCode::F7);
        app.chat.open = true;
        app.poll_diag_key_latches();
        assert_eq!(app.draw_diag, 0, "gated out while the chat is open");
        assert!(app.draw_release, "the gated frame re-arms the latch");
        assert_eq!(app.audio.played_count(), before);
        app.chat.open = false;
        app.poll_diag_key_latches();
        assert_eq!(app.draw_diag, 1, "held F7 fires on the first ungated update");
        assert_eq!(app.audio.played_count(), before + 1, "one Menu_Tick");
        app.poll_diag_key_latches();
        assert_eq!(app.draw_diag, 1, "a held key does not repeat");
        app.physical_keys.remove(&KeyCode::F7);

        // F8.
        let before = app.audio.played_count();
        app.physical_keys.insert(KeyCode::F8);
        app.chat.open = true;
        app.poll_diag_key_latches();
        app.chat.open = false;
        app.poll_diag_key_latches();
        assert!(app.net_diag);
        assert_eq!(app.draw_diag, 0, "F8 clears drawDiag (`:18742-18745`)");
        assert_eq!(app.audio.played_count(), before + 1);
        app.physical_keys.remove(&KeyCode::F8);

        // F10.
        let before = app.audio.played_count();
        app.physical_keys.insert(KeyCode::F10);
        app.chat.open = true;
        app.poll_diag_key_latches();
        app.chat.open = false;
        app.poll_diag_key_latches();
        assert!(app.show_frame_rate);
        assert_eq!(app.audio.played_count(), before + 1);
        app.physical_keys.remove(&KeyCode::F10);

        // Shift+F9 chord.
        let before = app.audio.played_count();
        let mode = app.light_mode;
        app.physical_keys.insert(KeyCode::ShiftLeft);
        app.physical_keys.insert(KeyCode::F9);
        app.chat.open = true;
        app.poll_diag_key_latches();
        assert!(app.rgb_release, "the gated chord re-arms RGBRelease");
        app.chat.open = false;
        app.poll_diag_key_latches();
        assert_eq!(app.light_mode, mode.next());
        assert_eq!(app.audio.played_count(), before + 1);
        app.poll_diag_key_latches();
        assert_eq!(app.light_mode, mode.next(), "a held chord does not repeat");
    }

    /// A09-0050 — `Main.CanPauseGame` (`Main.cs:17469-17475, 17590-17605`):
    /// with the in-game options window open in single-player the world is
    /// paused and `DoUpdate_WhilePaused` (`:17613-17642`) only reads the
    /// Inventory / Creative rows; the map, loadout, smart-cursor and
    /// hotbar-digit arms of `Player.Update` are ignored. F11 runs in
    /// `DoUpdate` before the pause gate (`Main.cs:17431`).
    #[test]
    fn a09_0050_ingame_options_pause_keeps_only_inventory_and_creative() {
        let mut app = map_app();
        if let Some(m) = app.map.as_mut() {
            m.set_open(false);
        }
        app.player = Some(crate::player::Player::spawn(&app.world));
        app.ingame_options.open = true;
        app.settings.smart_cursor_toggle = true;
        app.selection.hotbar = 4;
        app.selection.buffered = -1;
        let before = app.audio.played_count();
        app.world_key(KeyCode::KeyM);
        assert!(
            !app.map.as_ref().unwrap().open,
            "A09-0050: M is ignored while the options window pauses the world"
        );
        app.world_key(KeyCode::F2);
        assert_eq!(
            app.player.as_ref().unwrap().current_loadout_index,
            0,
            "A09-0050: F2 loadout is ignored while paused"
        );
        app.world_key(KeyCode::Digit2);
        assert_eq!(app.selection.buffered, -1, "A09-0050: hotbar digit ignored");
        app.world_key(KeyCode::ControlLeft);
        assert!(!app.smart_cursor_used, "A09-0050: smart cursor ignored");
        assert_eq!(app.audio.played_count(), before, "no cues while paused");
        // F11 is `DoUpdate_F11_ToggleUI`, before the pause gate.
        app.world_key(KeyCode::F11);
        assert!(app.hide_ui, "F11 still toggles hideUI while paused");
        // The Inventory row still closes the options window (`ToggleInv`).
        app.world_key(KeyCode::Escape);
        assert!(!app.ingame_options.open, "Escape still closes the options window");
        assert!(app.inventory_open, "and re-opens the inventory");
    }

    /// A09-0051 — `Player.Update` arm order (`Player.cs:24948` CopyInto
    /// loadouts → `:25024-25035` creative → `:25041-25054` smart → `:25145-
    /// 25164` map-full → `:25253-25264` inventory): one key bound to both
    /// Smart and MapFull toggles smart first and then opens the map, on the
    /// keyboard and mouse halves alike.
    #[test]
    fn a09_0051_world_key_arms_run_in_player_update_order() {
        let mut app = map_app();
        if let Some(m) = app.map.as_mut() {
            m.set_open(false);
        }
        app.settings.smart_cursor_toggle = true;
        app.settings.keybinds[crate::input_map::Action::Smart.index()] = "M".into();
        app.apply_settings();
        app.world_key(KeyCode::KeyM);
        assert!(
            app.smart_cursor_used,
            "A09-0051: smart toggles BEFORE the map opens"
        );
        assert!(app.map.as_ref().unwrap().open, "and the map still opens");

        let mut app = map_app();
        if let Some(m) = app.map.as_mut() {
            m.set_open(false);
        }
        app.settings.smart_cursor_toggle = true;
        app.settings.keybinds[crate::input_map::Action::Smart.index()] = "Mouse1".into();
        app.settings.map_binds[crate::input_map::MapAction::Full.index()] = "Mouse1".into();
        app.apply_settings();
        app.world_mouse_press(MouseButton::Left);
        assert!(
            app.smart_cursor_used,
            "A09-0051: mouse half — smart toggles before the map opens"
        );
        assert!(app.map.as_ref().unwrap().open, "mouse half — the map opens");
    }

    /// A09-0052 — `Player.ToggleInv` (`Player.cs:4996-4999`):
    /// `CaptureManager.Instance.Active = false` goes through the setter,
    /// which runs `ToggleCamera`: sound 11 on the change edge, the per-mode
    /// `ToggleActive` side effects, and the CameraLock early return.
    #[test]
    fn a09_0052_inventory_capture_close_uses_set_active() {
        let mut app = flow_app(None, vec![], vec![]);
        app.capture.interface.active = true;
        app.capture.interface.selected_mode = 1;
        app.capture.interface.drag_bounds.current_aim = 2;
        let before = app.audio.played_count();
        app.inventory_press();
        assert!(!app.capture.interface.active, "Inventory closes the camera mode");
        assert_eq!(
            app.capture.interface.drag_bounds.current_aim, -1,
            "ToggleActive's DragBounds arm clears the drag aim"
        );
        assert!(!app.inventory_open, "the capture arm does not toggle the inventory");
        assert_eq!(app.audio.played_count(), before + 1, "one sound 11 cue");
        assert_eq!(
            app.audio.played_cues().last().map(String::as_str),
            Some("Menu_Close"),
            "CaptureInterface.ToggleCamera's PlaySound(11)"
        );
        // CameraLock: `ToggleCamera` returns before writing `active`.
        let mut app = flow_app(None, vec![], vec![]);
        app.capture.interface.active = true;
        app.capture.interface.camera_lock = true;
        let before = app.audio.played_count();
        app.inventory_press();
        assert!(app.capture.interface.active, "CameraLock keeps the camera active");
        assert_eq!(app.audio.played_count(), before, "no cue on the locked early return");
        assert!(!app.inventory_open, "the press is consumed by the capture arm");
    }

    /// A09-0228 — `PlayerInput.MouseInput` (`PlayerInput.cs:1412-1416, 898-
    /// 903`): while `!FocusHelper.AllowInputProcessing` the wheel value
    /// re-bases onto itself, so `ScrollWheelDelta`/`ScrollWheelDeltaForUI`
    /// are 0; the winit `MouseWheel` arm returns before `world_wheel_step`
    /// when the window is unfocused (`cursor_motion_allowed`).
    #[test]
    fn a09_0228_unfocused_window_ignores_mouse_wheel() {
        let mut app = flow_app(None, vec![], vec![]);
        app.focus_changed(false);
        assert!(!app.cursor_motion_allowed(), "unfocused window");
        app.focus_changed(true);
        assert!(app.cursor_motion_allowed(), "focused window");
        // Needles are split so this test's own literals never match the scan.
        let arm_needle = ["WindowEvent::MouseWheel { delta,", ".. } => {"].join(" ");
        let gate_needle = ["if !self.cursor_motion_allowed()", "{"].join(" ");
        let step_needle = ["world_wheel_step(", "delta)"].join("");
        let src = include_str!("loop.rs");
        let start = src.find(&arm_needle).expect("the MouseWheel arm");
        let rest = &src[start..];
        let gate = rest
            .find(&gate_needle)
            .expect("A09-0228: the unfocused-wheel gate is missing");
        let step = rest.find(&step_needle).expect("the wheel step call");
        assert!(
            gate < step,
            "A09-0228: the focus gate precedes world_wheel_step in the MouseWheel arm"
        );
    }

    /// A09-0229 — `Player.cs:32085-32090` + `PlayerInput.cs:902`: the hotbar
    /// wheel `Select` runs once per player update from the summed
    /// `ScrollWheelDelta`; two notches in one update flush as ONE selection
    /// (one sound 12, one AFK reset) and a closed gate consumes the queue.
    #[test]
    fn a09_0229_hotbar_wheel_flushes_once_per_update() {
        let mut app = flow_app(None, vec![], vec![]);
        app.player = Some(crate::player::Player::spawn(&app.world));
        app.selected = 5;
        app.selection.hotbar = 5;
        let before = app.audio.played_count();
        // Two wheel notches queued in the same frame (the event arm only
        // accumulates; it never calls Select).
        app.hotbar_wheel_pending += 1;
        app.hotbar_wheel_pending += 1;
        assert_eq!(app.audio.played_count(), before, "no Select before the tick");
        if let Some(p) = app.player.as_mut() {
            p.afk_counter = 7;
            p.afk_counter_for_kiting = 9;
        }
        app.flush_hotbar_wheel();
        assert_eq!(app.selection.hotbar, 3, "5 - 2 wraps to the latched hotbar slot");
        assert_eq!(app.selection.buffered, 3, "one buffered selection");
        assert_eq!(app.audio.played_count(), before + 1, "ONE sound 12");
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.afk_counter, 0, "AFK reset once");
        assert_eq!(p.afk_counter_for_kiting, 0);
        // A closed gate consumes the pending step without selecting.
        app.inventory_open = true;
        app.selection.hotbar = 5;
        app.selection.buffered = -1;
        app.hotbar_wheel_pending = 2;
        let before = app.audio.played_count();
        app.flush_hotbar_wheel();
        assert_eq!(app.selection.hotbar, 5, "inventory open: no hotbar Select");
        assert_eq!(app.selection.buffered, -1);
        assert_eq!(app.audio.played_count(), before, "no cue");
        assert_eq!(app.hotbar_wheel_pending, 0, "the queue is drained either way");
    }

    /// A09-0045 — `Main.LoadSettings` (`Main.cs:4552-4553`, `:4577-4582`):
    /// the boot borderless pending-resize counter is 6 for borderless (also
    /// when fullscreen, so leaving fullscreen still restores the monitor
    /// bounds via `ApplyBorderlessResolution`) and 1 for borderless windowed.
    #[test]
    fn a09_0045_boot_borderless_pending_resizes_follows_load_settings() {
        let mut d = DisplayState::from_settings(&crate::settings::Settings::default());
        d.borderless = true;
        d.fullscreen = true;
        assert_eq!(boot_borderless_pending_resizes(&d), 6, "Main.cs:4553 keeps 6");
        d.fullscreen = false;
        assert_eq!(
            boot_borderless_pending_resizes(&d),
            1,
            "Main.cs:4579-4582 drops to 1 on a windowed boot"
        );
        d.borderless = false;
        d.fullscreen = true;
        assert_eq!(boot_borderless_pending_resizes(&d), 0);
        d.fullscreen = false;
        assert_eq!(boot_borderless_pending_resizes(&d), 0, "decorated window");
    }

    /// A09-0046/0047 — `Main.DoUpdate_HandleChat` (`Main.cs:18599-18615`) and
    /// `Main.GetInputText` (`Main.cs:20369`, `:20388`): while an IME
    /// composition is active, Escape/Enter do not close or submit the chat and
    /// Backspace/arrow keys do not touch the line or scroll the log.
    #[test]
    fn a09_0046_0047_chat_ime_composition_owns_escape_enter_backspace_and_scroll() {
        let mut app = flow_app(None, vec![], vec![]);
        app.chat.open = true;
        app.chat.text = "abc".into();
        for i in 0..15 {
            app.chat.new_text(format!("line {i}"), crate::chat::COLOR_DEATH);
        }
        app.ime_composition = true;
        app.chat.ime_composition = "にほ".into();
        assert!(app.chat_key(KeyCode::Escape, None));
        assert!(app.chat.open, "Escape belongs to the IME (`Main.cs:18612`)");
        assert!(app.chat_key(KeyCode::Enter, None));
        assert!(app.chat.open, "Enter does not submit during composition");
        assert_eq!(app.chat.text, "abc");
        let before = app.audio.played_count();
        let _ = app.chat_key(KeyCode::Backspace, None);
        assert_eq!(app.chat.text, "abc", "press edge is gated (`Main.cs:20388`)");
        assert_eq!(app.audio.played_count(), before);
        // Held scroll + Backspace repeat poll (`ChatMonitor::input_tick`).
        app.chat.scroll_up_held = true;
        app.chat.backspace_held = true;
        app.chat.backspace_held_old = true;
        for _ in 0..20 {
            app.chat.input_tick();
        }
        assert_eq!(app.chat.start_line, 0, "scroll poll skipped (`Main.cs:18599`)");
        assert_eq!(app.chat.text, "abc", "repeat is reset while composing");
        // Composition ends: the same keys act again.
        app.ime_composition = false;
        app.chat.ime_composition.clear();
        app.chat.input_tick();
        assert_eq!(app.chat.start_line, 1, "scroll resumes");
        app.chat.scroll_up_held = false;
        assert!(app.chat.backspace_press());
        app.chat.backspace_held = false;
        assert!(app.chat_key(KeyCode::Escape, None));
        assert!(!app.chat.open, "Escape closes once the IME is idle");
    }

    /// A09-0048 — `Main.HandleIME` (`Main.cs:41992-42006`) enables the IME
    /// for every `WritingText` surface: the chat, virtual keyboards
    /// (`UIVirtualKeyboard.cs:823-824`), search bars (`UISearchBar.cs:150-151`)
    /// and the legacy text-entry pages (`Main.cs:49893` etc.). Committed text
    /// lands in the active field's buffer.
    #[test]
    fn a09_0048_ime_is_enabled_for_all_text_fields_and_commit_routes_to_them() {
        let mut app = flow_app(None, vec![], vec![]);
        assert!(!app.ime_text_active(), "plain world: no text field");
        assert!(!app.text_input_active());
        // Bestiary search bar.
        app.bestiary_open = true;
        app.bestiary_ui.search.bar.is_writing_text = true;
        assert!(app.ime_text_active(), "focused search bar enables IME");
        app.chat_ime_event(Ime::Commit("日本".into()));
        assert_eq!(app.bestiary_ui.search.bar.actual_contents, "日本");
        app.bestiary_ui.search.bar.is_writing_text = false;
        app.bestiary_open = false;
        // Legacy IP page.
        let mut menu = crate::menu::Menu::new(
            crate::settings::Settings::default(),
            String::new(),
        );
        menu.page = crate::menu::Page::JoinIp;
        assert!(menu.editing_text());
        app.menu = Some(menu);
        assert!(app.ime_text_active(), "legacy text page enables IME");
        let before = app.audio.played_count();
        app.chat_ime_event(Ime::Commit("abc".into()));
        assert_eq!(app.menu.as_ref().unwrap().get_ip, "abc");
        assert_eq!(app.audio.played_count(), before + 1, "Menu_Tick on commit");
        app.menu = None;
        // A virtual keyboard session (world/player name, seed, chest rename).
        let request = crate::ui::keyboard::Request {
            label: crate::ui::keyboard::enter_world_name(),
            initial: "A".into(),
            allow_empty: true,
            max_length: 27,
            context: crate::ui::keyboard::Context::Text,
        };
        let state = crate::ui::keyboard::KeyboardState::new(&request);
        app.front = Some(crate::app::flow::FrontScreen::Keyboard(Box::new(
            crate::app::flow::KeyboardSession {
                request,
                state,
                back: None,
                tail: crate::app::flow::KeyboardTail::WorldName,
                rename_index: None,
                text_tint: [1.0; 4],
            },
        )));
        assert!(app.ime_text_active(), "every virtual keyboard enables IME");
        app.chat_ime_event(Ime::Commit("B".into()));
        match app.front.as_ref() {
            Some(crate::app::flow::FrontScreen::Keyboard(session)) => {
                assert_eq!(session.state.text, "AB")
            }
            other => panic!("the keyboard session is live, got {other:?}"),
        }
        app.front = None;
        assert!(!app.ime_text_active());
        // Chat still routes through its own buffer.
        app.chat.open = true;
        assert!(app.ime_text_active());
        app.chat_ime_event(Ime::Commit("hi".into()));
        assert_eq!(app.chat.text, "hi");
        app.chat.open = false;
        // Search-bar text append helper caps at 50 UTF-16 units.
        let mut long = "x".repeat(49);
        long.push('y');
        assert_eq!(search_ime_commit(&long, "z").encode_utf16().count(), 50);
    }

    /// A09-0049 — a focus loss releases the front `PointerState` caches like
    /// `UserInterface.HandleClick` with `isDown = false`
    /// (`UserInterface.cs:247-258`): the next press after Alt-Tab is a fresh
    /// edge instead of being swallowed by a stale `WasDown`.
    #[test]
    fn a09_0049_focus_loss_releases_the_front_pointer_cache() {
        use crate::ui::pointer::{PointerButton, PointerEvent};
        let mut app = flow_app(None, vec![], vec![]);
        // Cursor outside the pressed rect: the release is a bare Up (no click).
        app.mouse_pos = Vec2::new(500.0, 500.0);
        assert_eq!(
            app.pointer.press_at(
                1000.0,
                PointerButton::Left,
                Some(7),
                Some([0.0, 0.0, 10.0, 10.0]),
            ),
            Some(PointerEvent::Down)
        );
        assert!(app.pointer.mouse_captured());
        app.focus_changed(false);
        assert_eq!(app.pointer.last_down(PointerButton::Left), None);
        assert!(!app.pointer.mouse_captured(), "WasDown cleared on focus loss");
        assert!(app.pointer_event.is_none());
        assert_eq!(
            app.pointer.press_at(
                1001.0,
                PointerButton::Left,
                Some(7),
                Some([0.0, 0.0, 10.0, 10.0]),
            ),
            Some(PointerEvent::Down),
            "the first click after Alt-Tab is not swallowed"
        );
    }
}

#[cfg(test)]
mod a08_0165_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;

    /// A08-0165 — `Player.ToggleInv`'s fancy arm (`Player.cs:4997-4999`) →
    /// `IngameFancyUI.Close` → `SetState(null)` → `Deactivate` →
    /// `UISearchBar.OnDeactivate` (`UISearchBar.cs:190-196`): closing the
    /// bestiary from the inventory key ends the search's writing latch and
    /// restores the theme border.
    #[test]
    fn a08_0165_toggle_inv_close_deactivates_the_bestiary_search() {
        let mut app = flow_app(None, vec![], vec![]);
        app.bestiary_open = true;
        assert!(app.bestiary_ui.search.search_area_click(false));
        assert!(app.bestiary_ui.search.bar.is_writing_text);
        app.inventory_press();
        assert!(!app.bestiary_open, "ToggleInv closed the bestiary");
        assert!(
            !app.bestiary_ui.search.bar.is_writing_text,
            "OnDeactivate ended the writing latch"
        );
        assert_eq!(
            app.bestiary_ui.search.border_color,
            crate::ui::search_bar::search_box_color(crate::ui::search_bar::SearchTheme::Blue),
            "OnEndTakingInput restored the theme border"
        );
    }
}
