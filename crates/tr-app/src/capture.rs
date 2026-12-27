//! The capture-mode family — `Terraria.Graphics.Capture`
//! (`CaptureManager.cs`, `CaptureInterface.cs`, `CaptureCamera.cs`,
//! `CaptureSettings.cs`, `CaptureBiome.cs`). S1-E-17: the manager +
//! interface + camera plumbing, 1:1 on the state machines; the GPU
//! half (the chunk renders through `Main.DrawCapture`,
//! `Main.cs:56673-57066`) is the documented S1-G-13 render-target seam —
//! [`CaptureCamera::draw_tick`] drains the queue through the
//! [`CaptureRenderer`] trait whose GPU implementation lands with the
//! layer targets.
//!
//! The C# statics (`CaptureInterface.EdgeA/EdgeB/CameraLock/...`) live on
//! the one [`CaptureManager`] instance the App owns — the port's
//! `CaptureManager.Instance` (`CaptureManager.cs:10`, `:110-113`).

use crate::ui::color;
use glam::Vec2;

/// `CaptureSettings` (`CaptureSettings.cs:6-28`). `OutputName`'s
/// `DateTime.Now` stamp (`:24-28`) is the one non-deterministic field in
/// the family; the port keeps the same `"Capture yyyy-MM-dd HH_mm_ss"`
/// shape, stamped by the caller (`CaptureSettings::with_timestamp`).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CaptureSettings {
    /// `Area` (`:8`) — tile coordinates, inclusive width/height.
    pub area: CaptureRect,
    /// `UseScaling = true` (`:10`).
    pub use_scaling: bool,
    /// `OutputName` (`:12`) — the ctor stamps the host LOCAL clock (`:24-28`;
    /// [`CaptureSettings::now`]), matching C#'s `DateTime.Now`.
    pub output_name: String,
    /// `CaptureEntities = true` (`:14`).
    pub capture_entities: bool,
    /// `Biome = CaptureBiome.DefaultPurity` (`:16`).
    pub biome: CaptureBiome,
    /// `CaptureMech` (`:18`).
    pub capture_mech: bool,
    /// `CaptureBackground` (`:20`).
    pub capture_background: bool,
    /// `CameraSpaceEffects` (`:22`) — `StartCamera` sets it from the
    /// full-screen containment (`CaptureInterface.cs:1591`).
    pub camera_space_effects: bool,
}

impl Default for CaptureSettings {
    /// The field initializers (`CaptureSettings.cs:10-22`); the ctor's
    /// timestamp stamp is [`CaptureSettings::now`] (the tests pin the
    /// `with_timestamp` shape, not the wall clock).
    fn default() -> Self {
        CaptureSettings {
            area: CaptureRect::default(),
            use_scaling: true,
            output_name: String::new(),
            capture_entities: true,
            biome: CaptureBiome::DEFAULT_PURITY,
            capture_mech: false,
            capture_background: false,
            camera_space_effects: false,
        }
    }
}

impl CaptureSettings {
    /// The ctor's `OutputName` stamp (`CaptureSettings.cs:24-28`):
    /// `"Capture " + yyyy-MM-dd + " " + HH_mm_ss`, D4/D2 pads, from the host
    /// LOCAL clock (`DateTime.Now`) — Windows `GetLocalTime`, unix
    /// `localtime_r`, else the UTC epoch breakdown.
    pub(crate) fn now() -> Self {
        let (year, month, day, hour, minute, second) = local_clock();
        Self::with_timestamp(year, month, day, hour, minute, second)
    }

    /// The ctor's `OutputName` stamp (`CaptureSettings.cs:24-28`):
    /// `"Capture " + yyyy-MM-dd + " " + HH_mm_ss`, D4/D2 pads. The caller
    /// supplies the clock fields — [`CaptureSettings::now`] passes the host's
    /// LOCAL now (the `DateTime.Now` seam).
    pub(crate) fn with_timestamp(
        year: i32,
        month: u32,
        day: u32,
        hour: u32,
        minute: u32,
        second: u32,
    ) -> Self {
        CaptureSettings {
            output_name: format!(
                "Capture {year:04}-{month:02}-{day:02} {hour:02}_{minute:02}_{second:02}"
            ),
            ..Self::default()
        }
    }
}

/// Host LOCAL wall clock `(year, month, day, hour, minute, second)` — the
/// `DateTime.Now` the ctor stamps (`CaptureSettings.cs:26`). Windows asks
/// `GetLocalTime`, unix `localtime_r`; a target with neither (or an OS that
/// leaves the fields zeroed) falls back to the UTC epoch breakdown.
fn local_clock() -> (i32, u32, u32, u32, u32, u32) {
    #[cfg(any(windows, unix))]
    {
        if let Some(clock) = local_clock_os() {
            return clock;
        }
    }
    utc_clock()
}

/// The LOCAL wall clock via Win32 `GetLocalTime` (`SYSTEMTIME` gives all six
/// fields). `None` only if the OS left the month zeroed.
#[cfg(windows)]
fn local_clock_os() -> Option<(i32, u32, u32, u32, u32, u32)> {
    /// `SYSTEMTIME` (`minwinbase.h`): eight `WORD`s — year, month, day-of-week,
    /// day, hour, minute, second, millisecond.
    type SystemTime = [u16; 8];

    #[link(name = "kernel32")]
    unsafe extern "system" {
        /// `void GetLocalTime(LPSYSTEMTIME lpSystemTime);` — `system` ABI.
        unsafe fn GetLocalTime(lp_system_time: *mut SystemTime);
    }

    let mut st: SystemTime = [0; 8];
    // SAFETY: `st` is a live, mutable buffer of eight `u16`s — the exact
    // `SYSTEMTIME` layout `GetLocalTime` writes — and the call keeps no
    // pointer, so the borrow ends when it returns.
    unsafe { GetLocalTime(&mut st) };
    if st[1] == 0 {
        return None;
    }
    Some((
        i32::from(st[0]),
        u32::from(st[1]),
        u32::from(st[3]),
        u32::from(st[4]),
        u32::from(st[5]),
        u32::from(st[6]),
    ))
}

/// The LOCAL wall clock via POSIX `localtime_r` — the non-Windows twin of
/// [`local_clock_os`].
#[cfg(unix)]
fn local_clock_os() -> Option<(i32, u32, u32, u32, u32, u32)> {
    /// POSIX `struct tm`, first nine `int` fields (the layout `localtime_r`
    /// fills) plus trailing slack so the call cannot write past the buffer.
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
        _tail: [u8; 32],
    }

    /// `time_t` width follows the target pointer width on every POSIX ABI.
    #[cfg(target_pointer_width = "64")]
    type TimeT = i64;
    #[cfg(not(target_pointer_width = "64"))]
    type TimeT = i32;

    unsafe extern "C" {
        /// `struct tm *localtime_r(const time_t *timep, struct tm *result);`
        unsafe fn localtime_r(timep: *const TimeT, result: *mut Tm) -> *mut Tm;
    }

    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0) as TimeT;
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
    // SAFETY: `secs` is a live `time_t` and `tm` a live, correctly sized
    // `struct tm` buffer; `localtime_r` keeps no pointer past the call.
    let ret = unsafe { localtime_r(&secs, &mut tm) };
    if ret.is_null() || (tm.tm_mon == 0 && tm.tm_mday == 0) {
        return None;
    }
    Some((
        tm.tm_year + 1900,
        (tm.tm_mon + 1) as u32,
        tm.tm_mday as u32,
        tm.tm_hour as u32,
        tm.tm_min as u32,
        tm.tm_sec as u32,
    ))
}

/// The UTC unix-epoch breakdown (Hinnant's `civil_from_days`) — the fallback
/// when no local-time seam is available.
fn utc_clock() -> (i32, u32, u32, u32, u32, u32) {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let (hour, minute, second) = (
        (rem / 3_600) as u32,
        ((rem / 60) % 60) as u32,
        (rem % 60) as u32,
    );
    // Hinnant's civil_from_days (the `death.rs`/`world_select` twin).
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    let year = (y + (month <= 2) as i64) as i32;
    (year, month, day, hour, minute, second)
}

/// `Microsoft.Xna.Framework.Rectangle` — the capture family's area type
/// (tile coordinates for the selection, pixels for the chunk blits).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct CaptureRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl CaptureRect {
    pub(crate) const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        CaptureRect { x, y, width, height }
    }

    /// `Rectangle.Contains(Point)` — half-open on the right/bottom edges.
    pub(crate) fn contains(&self, x: i32, y: i32) -> bool {
        self.x <= x && x < self.x + self.width && self.y <= y && y < self.y + self.height
    }

    /// `Rectangle.Intersect` (`System.Drawing`-style): the overlap rect,
    /// empty (zero width/height at the origin) when disjoint.
    pub(crate) fn intersect(&self, other: &CaptureRect) -> CaptureRect {
        let x1 = self.x.max(other.x);
        let y1 = self.y.max(other.y);
        let x2 = (self.x + self.width).min(other.x + other.width);
        let y2 = (self.y + self.height).min(other.y + other.height);
        if x2 > x1 && y2 > y1 {
            CaptureRect::new(x1, y1, x2 - x1, y2 - y1)
        } else {
            CaptureRect::default()
        }
    }
}

/// `CaptureBiome.TileColorStyle` (`CaptureBiome.cs:5-12`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum TileColorStyle {
    #[default]
    Normal,
    Jungle,
    Crimson,
    Corrupt,
    Mushroom,
}

/// `CaptureBiome` (`CaptureBiome.cs:94-109`): the background/water/tile
/// colour triple a capture renders with. The `Styles` table is the const
/// twin of the static ctor (`:56-74`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CaptureBiome {
    pub water_style: i32,
    pub background_index: i32,
    pub tile_color: TileColorStyle,
}

impl CaptureBiome {
    /// `new CaptureBiome(backgroundIndex, waterStyle, tileColorStyle)`
    /// (`CaptureBiome.cs:104-109`).
    pub(crate) const fn new(
        background_index: i32,
        water_style: i32,
        tile_color: TileColorStyle,
    ) -> Self {
        CaptureBiome { water_style, background_index, tile_color }
    }

    /// `Styles.Purity` (`CaptureBiome.cs:58`).
    pub(crate) const PURITY: CaptureBiome = CaptureBiome::new(0, 0, TileColorStyle::Normal);
    /// `Styles.Purity2` (`:59`).
    pub(crate) const PURITY2: CaptureBiome = CaptureBiome::new(10, 0, TileColorStyle::Normal);
    /// `Styles.Purity3` (`:60`).
    pub(crate) const PURITY3: CaptureBiome = CaptureBiome::new(11, 0, TileColorStyle::Normal);
    /// `Styles.Purity4` (`:61`).
    pub(crate) const PURITY4: CaptureBiome = CaptureBiome::new(12, 0, TileColorStyle::Normal);
    /// `Styles.Corruption` (`:62`).
    pub(crate) const CORRUPTION: CaptureBiome = CaptureBiome::new(1, 2, TileColorStyle::Corrupt);
    /// `Styles.Jungle` (`:63`).
    pub(crate) const JUNGLE: CaptureBiome = CaptureBiome::new(3, 3, TileColorStyle::Jungle);
    /// `Styles.Hallow` (`:64`).
    pub(crate) const HALLOW: CaptureBiome = CaptureBiome::new(6, 4, TileColorStyle::Normal);
    /// `Styles.Snow` (`:65`).
    pub(crate) const SNOW: CaptureBiome = CaptureBiome::new(7, 5, TileColorStyle::Normal);
    /// `Styles.Desert` (`:66`).
    pub(crate) const DESERT: CaptureBiome = CaptureBiome::new(2, 6, TileColorStyle::Normal);
    /// `Styles.DirtLayer` (`:67`).
    pub(crate) const DIRT_LAYER: CaptureBiome = CaptureBiome::new(0, 7, TileColorStyle::Normal);
    /// `Styles.RockLayer` (`:68`).
    pub(crate) const ROCK_LAYER: CaptureBiome = CaptureBiome::new(0, 8, TileColorStyle::Normal);
    /// `Styles.BloodMoon` (`:69`).
    pub(crate) const BLOOD_MOON: CaptureBiome = CaptureBiome::new(0, 9, TileColorStyle::Normal);
    /// `Styles.Crimson` (`:70`).
    pub(crate) const CRIMSON: CaptureBiome = CaptureBiome::new(8, 10, TileColorStyle::Crimson);
    /// `Styles.UndergroundDesert` (`:71`).
    pub(crate) const UNDERGROUND_DESERT: CaptureBiome =
        CaptureBiome::new(2, 12, TileColorStyle::Normal);
    /// `Styles.Ocean` (`:72`).
    pub(crate) const OCEAN: CaptureBiome = CaptureBiome::new(4, 13, TileColorStyle::Normal);
    /// `Styles.Mushroom` (`:73`).
    pub(crate) const MUSHROOM: CaptureBiome = CaptureBiome::new(9, 7, TileColorStyle::Mushroom);
    /// `DefaultPurity` (`:94`, `:226`).
    pub(crate) const DEFAULT_PURITY: CaptureBiome = CaptureBiome::new(0, 0, TileColorStyle::Normal);

    /// `BiomesByWaterStyle` (`CaptureBiome.cs:227-244`) — the 15-slot
    /// table, `None` where the C# parks null (0, 1, 11).
    pub(crate) const BIOMES_BY_WATER_STYLE: [Option<CaptureBiome>; 15] = [
        None,
        None,
        Some(Self::CORRUPTION),
        Some(Self::JUNGLE),
        Some(Self::HALLOW),
        Some(Self::SNOW),
        Some(Self::DESERT),
        Some(Self::DIRT_LAYER),
        Some(Self::ROCK_LAYER),
        Some(Self::BLOOD_MOON),
        Some(Self::CRIMSON),
        None,
        Some(Self::UNDERGROUND_DESERT),
        Some(Self::OCEAN),
        Some(Self::MUSHROOM),
    ];

    /// `GetBiomeByWater` (`CaptureBiome.cs:156-168`): the first table slot
    /// whose `WaterStyle` matches `Main.CalculateWaterStyle(ignoreFountains:
    /// true)` — the port passes the resolved style in (the App's
    /// `biome::calculate_water_style`).
    pub(crate) fn biome_by_water(water_style: i32) -> Option<CaptureBiome> {
        Self::BIOMES_BY_WATER_STYLE
            .iter()
            .flatten()
            .find(|b| b.water_style == water_style)
            .copied()
    }

    /// `GetBiomeByLocation` (`CaptureBiome.cs:170-204`): the
    /// `Main.GetPreferredBGStyleForPlayer` switch, verbatim arms.
    pub(crate) fn biome_by_location(bg_style: i32) -> Option<CaptureBiome> {
        match bg_style {
            0 => Some(Self::PURITY),
            10 => Some(Self::PURITY2),
            11 => Some(Self::PURITY3),
            12 => Some(Self::PURITY4),
            1 => Some(Self::CORRUPTION),
            2 | 5 | 13 | 14 => Some(Self::DESERT),
            3 => Some(Self::JUNGLE),
            4 => Some(Self::OCEAN),
            6 => Some(Self::HALLOW),
            7 => Some(Self::SNOW),
            8 => Some(Self::CRIMSON),
            9 => Some(Self::MUSHROOM),
            _ => None,
        }
    }

    /// `GetPurityForPlayer` (`CaptureBiome.cs:206-222`): the player's tile
    /// X against `Main.treeX[0..2]`. The App passes `World::tree_x` in
    /// (W4-g70): generated worlds keep the `WorldGen.Reset` maxTilesX
    /// boundaries (every player lands in Purity), loaded worlds the file's.
    pub(crate) fn purity_for_player(player_center_x: f32, tree_x: [i32; 3]) -> CaptureBiome {
        let num = (player_center_x / 16.0) as i32;
        if num < tree_x[0] {
            return Self::PURITY;
        }
        if num < tree_x[1] {
            return Self::PURITY2;
        }
        if num < tree_x[2] {
            return Self::PURITY3;
        }
        Self::PURITY4
    }

    /// `GetCaptureBiome` (`CaptureBiome.cs:111-154`): the explicit
    /// `BiomeChoiceIndex` arms, else the location → water → purity
    /// fall-through chain. The inputs are the three resolved probes the
    /// App owns (`preferred_bg_style`, `calculate_water_style`, the
    /// player centre + treeX).
    pub(crate) fn get_capture_biome(
        biome_choice: i32,
        bg_style: i32,
        water_style: i32,
        player_center_x: f32,
        tree_x: [i32; 3],
    ) -> CaptureBiome {
        match biome_choice {
            1 => Self::purity_for_player(player_center_x, tree_x), // Purity
            2 => Self::CORRUPTION,
            3 => Self::JUNGLE,
            4 => Self::HALLOW,
            5 => Self::SNOW,
            6 => Self::DESERT,
            7 => Self::DIRT_LAYER,
            8 => Self::ROCK_LAYER,
            9 => Self::CRIMSON,
            10 => Self::UNDERGROUND_DESERT,
            11 => Self::OCEAN,
            12 => Self::MUSHROOM,
            _ => {
                // `AutomatedForPlayer` (-1) and every other index: the
                // location probe, then the water probe, then purity.
                if let Some(b) = Self::biome_by_location(bg_style) {
                    return b;
                }
                if let Some(b) = Self::biome_by_water(water_style) {
                    return b;
                }
                Self::purity_for_player(player_center_x, tree_x)
            }
        }
    }
}

/// `CaptureInterface.Settings` (`CaptureInterface.cs:17-39`) — the static
/// settings block, ported as plain fields on the interface (the one
/// instance owns them). The ctor defaults (`:31-38`): PackImage true,
/// IncludeEntities true, BiomeChoiceIndex -1, ScreenAnchor 0,
/// MarkedAreaColor `new Color(0.8f, 0.8f, 0.8f, 0f) * 0.3f`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CaptureInterfaceSettings {
    pub pack_image: bool,
    pub include_entities: bool,
    pub transparent_background: bool,
    pub biome_choice_index: i32,
    pub screen_anchor: i32,
    /// XNA packed ABGR (`Color.PackedValue`): the ctor's
    /// `(0.8, 0.8, 0.8, 0) * 0.3` truncates every channel — R/G/B
    /// `(byte)(204 * 0.3) = 61`, alpha `(byte)(0 * 0.3) = 0`.
    pub marked_area_color: u32,
}

impl Default for CaptureInterfaceSettings {
    fn default() -> Self {
        CaptureInterfaceSettings {
            pack_image: true,
            include_entities: true,
            transparent_background: false,
            biome_choice_index: -1,
            screen_anchor: 0,
            // 0xFF000000 | (61 << 16) | (61 << 8) | 61 — ABGR, alpha 0.
            marked_area_color: 0x003D3D3D,
        }
    }
}

/// `CaptureInterface.SelectionContext` (`CaptureInterface.cs:68-72`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SelectionContext {
    World,
    Map,
}

/// The three selection modes (`CaptureInterface.FillModes`,
/// `CaptureInterface.cs:951-968`): 0 edge selection, 1 drag bounds,
/// 2 change settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CaptureMode {
    EdgeSelection = 0,
    DragBounds = 1,
    ChangeSettings = 2,
}

/// `ModeDragBounds`'s live drag state (`CaptureInterface.cs:338-344`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct DragBoundsState {
    /// `currentAim = -1` (`:338`) — the hovered/caught edge index 0..3.
    pub current_aim: i32,
    /// `dragging` (`:340`).
    pub dragging: bool,
    /// `caughtEdge = -1` (`:342`) — which pinned edge (0 = A, 1 = B) moves.
    pub caught_edge: i32,
    /// `inMap` (`:344`).
    pub in_map: bool,
}

impl Default for DragBoundsState {
    /// The C# field initializers (`CaptureInterface.cs:338-344`):
    /// `currentAim = -1`, `caughtEdge = -1` (0 is a valid aim/edge).
    fn default() -> Self {
        DragBoundsState { current_aim: -1, dragging: false, caught_edge: -1, in_map: false }
    }
}

/// `ModeChangeSettings`'s hover state (`CaptureInterface.cs:662-668`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ChangeSettingsState {
    /// `hoveredButton = -1` (`:666`).
    pub hovered_button: i32,
    /// `inUI` (`:668`).
    pub in_ui: bool,
}

impl Default for ChangeSettingsState {
    fn default() -> Self {
        ChangeSettingsState { hovered_button: -1, in_ui: false }
    }
}

/// The per-frame input snapshot `CaptureInterface.Update` reads — the
/// `Main.mouseX/Y`, `Main.mouseLeft/Right`, `mouseLeftRelease`,
/// `Main.MouseWorld`, `PlayerInput.Triggers.Current.ToggleCameraMode`,
/// `Main.mapFullscreen` and the player gates (`:984`). The App fills it
/// once per update; the pure state machine below never touches the App.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct CaptureInput {
    /// `Main.mouseX/Y` in `PlayerInput.SetZoom_UI` space — the
    /// `(int)(raw / Main.UIScale)` pointer the toolbar (`CaptureInterface.cs:996`,
    /// `:1012`) and settings panel (`:821-822`) hit-test against.
    pub mouse_x: f32,
    pub mouse_y: f32,
    /// `Main.mouseX/Y` after `PlayerInput.SetZoom_World` (`CaptureInterface.cs:350-351`,
    /// `PlayerInput.cs:2563-2577`): `(int)(screen/2 + (raw - screen/2) / RenderZoom)`.
    /// The DragBounds screen pointer (initial pin and hover boxes, `:394`, `:503-508`).
    pub mouse_zoom_x: f32,
    pub mouse_zoom_y: f32,
    /// `Main.mouseX/Y` after `PlayerInput.SetZoom_Unscaled` (`PlayerInput.cs:2553-2561`):
    /// the raw pointer the fullscreen-map selection arms read (`CaptureInterface.cs:117`,
    /// `:398`, `:466`; `CaptureInterface.SetZoom_Context` -> `SetZoom_Unscaled` for
    /// `SelectionContext.Map`).
    pub mouse_raw_x: f32,
    pub mouse_raw_y: f32,
    pub mouse_left: bool,
    pub mouse_right: bool,
    pub mouse_left_release: bool,
    /// `Main.MouseWorld` — world pixels.
    pub mouse_world_x: f32,
    pub mouse_world_y: f32,
    pub toggle_camera_mode: bool,
    /// `Main.CaptureModeDisabled` (`CaptureInterface.cs:998`) — gates only the
    /// `ToggleCamera` edge, never the rest of `Update`.
    pub capture_mode_disabled: bool,
    pub map_fullscreen: bool,
    /// `Main.mouseItem.type == 0` (`:984`) — the held-item gate.
    pub mouse_item_empty: bool,
    /// `Main.player[Main.myPlayer].dead` / `.ghost` (`:984`).
    pub player_dead: bool,
    pub player_ghost: bool,
    /// `Main.player[Main.myPlayer].gravDir == -1f` (`:200`, `:426`).
    pub gravity_reversed: bool,
    /// `Main.graphics.IsFullScreen` (`:1064`) — the open-folder button gate.
    pub is_fullscreen: bool,
    /// `Main.mapEnabled` (`:1113`).
    pub map_enabled: bool,
    /// `WiresUI.Settings.DrawWires` (`:1088`) — CaptureMech's source.
    pub draw_wires: bool,
}

/// The world/screen probes the selection math needs — `Main.maxTilesX/Y`,
/// `Main.screenWidth/Height`, `Main.screenPosition` (world pixels).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct CaptureWorldInfo {
    pub max_tiles_x: i32,
    pub max_tiles_y: i32,
    pub screen_width: i32,
    pub screen_height: i32,
    pub screen_position_x: f32,
    pub screen_position_y: f32,
    /// `Main.mapFullscreenPos` (`WorldMap::pos`, tiles) and
    /// `Main.mapFullscreenScale` (`WorldMap::scale`, px per tile) — the
    /// `GetMapCoords` inputs (`CaptureInterface.cs:1351-1377`).
    pub map_pos: [f32; 2],
    pub map_scale: f32,
}

/// `CaptureInterface` (`CaptureInterface.cs:15-1607`) — the selection UI's
/// state machine. The C# statics are fields here (the App owns the one
/// instance through [`CaptureManager`]).
#[derive(Clone, Debug)]
pub(crate) struct CaptureInterface {
    /// `Active` (`:895`).
    pub active: bool,
    /// `JustActivated` (`:897`) — the first-release latch (`:994-997`).
    pub just_activated: bool,
    /// `KeyToggleActiveHeld` (`:899`).
    key_toggle_active_held: bool,
    /// `SelectedMode` (`:901`).
    pub selected_mode: i32,
    /// `HoveredMode` (`:903`).
    pub hovered_mode: i32,
    /// A09-0172 — the latest `Main.graphics.IsFullScreen` / `Main.mapEnabled`
    /// (`CaptureInterface.cs:1079`, `:1113`, `:1253`, `:1259`), cached from
    /// `CaptureInput` by [`Self::update`] for the `DrawButtons` `Cd` ring and
    /// hover tooltip.
    pub is_fullscreen: bool,
    pub map_enabled: bool,
    /// `EdgeAPinned`/`EdgeBPinned` (`:905-907`).
    pub edge_a_pinned: bool,
    pub edge_b_pinned: bool,
    /// `EdgeA`/`EdgeB` (`:909-911`) — tile coordinates.
    pub edge_a: (i32, i32),
    pub edge_b: (i32, i32),
    /// `CameraLock` (`:913`).
    pub camera_lock: bool,
    /// `CameraFrame` (`:915`) — the 0..5 countdown.
    pub camera_frame: f32,
    /// `CameraWaiting` (`:917`) — the 0..60 wait counter.
    pub camera_waiting: f32,
    /// `CameraSettings` (`:923`).
    pub camera_settings: Option<CaptureSettings>,
    /// `_selectionContext` (`:891`).
    pub selection_context: SelectionContext,
    /// `Settings` (`:17-39`).
    pub settings: CaptureInterfaceSettings,
    /// `ModeDragBounds` (`:342-660`).
    pub drag_bounds: DragBoundsState,
    /// `ModeChangeSettings` (`:662-889`).
    pub change_settings: ChangeSettingsState,
}

impl Default for CaptureInterface {
    fn default() -> Self {
        CaptureInterface {
            active: false,
            just_activated: false,
            key_toggle_active_held: false,
            selected_mode: 0,
            hovered_mode: -1,
            is_fullscreen: false,
            map_enabled: false,
            edge_a_pinned: false,
            edge_b_pinned: false,
            edge_a: (0, 0),
            edge_b: (0, 0),
            camera_lock: false,
            camera_frame: 0.0,
            camera_waiting: 0.0,
            camera_settings: None,
            selection_context: SelectionContext::World,
            settings: CaptureInterfaceSettings::default(),
            drag_bounds: DragBoundsState::default(),
            change_settings: ChangeSettingsState::default(),
        }
    }
}

/// `CameraMaxFrame = 5f` / `CameraMaxWait = 60f`
/// (`CaptureInterface.cs:919-921`).
pub(crate) const CAMERA_MAX_FRAME: f32 = 5.0;
pub(crate) const CAMERA_MAX_WAIT: f32 = 60.0;

/// A07-0032 — one `Utils.DrawCursorSingle(sb, White, rot, scale, anchor,
/// cursorSlot 4/5, specialMode)` call from `CaptureInterface.DrawCursors`
/// (`CaptureInterface.cs:177-333`). `slot` 0 = `Cursors[4]` (edge A),
/// 1 = `Cursors[5]` (edge B); `anchor` is the XNA `position` in `UIScale`-logical
/// pixels; `rot` is the final rotation after `DrawCursorSingle`'s
/// `rot -= 3π/4` + 90° snap (`Utils.cs:2910-2964`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CaptureEdgeCursor {
    pub slot: usize,
    pub anchor: [f32; 2],
    pub rot: f32,
    pub scale: f32,
}

/// `MathHelper.Clamp` (two comparisons: safe when `min > max` or NaN).
fn xna_clamp(v: f32, min: f32, max: f32) -> f32 {
    if v < min {
        min
    } else if v > max {
        max
    } else {
        v
    }
}

/// XNA `Vector2.ToRotation` (`Math.Atan2(Y, X)` in double, cast to float).
fn xna_to_rotation(v: Vec2) -> f32 {
    (v.y as f64).atan2(v.x as f64) as f32
}

/// `Utils.DrawCursorSingle`'s rotation tail for `cursorSlot` 4/5
/// (`Utils.cs:2921-2949`): the caller's `rot` minus 3π/4, snapped to the
/// nearest 90° multiple when `specialMode == 0`.
pub(crate) fn cursor_single_rotation(rot: f32, special_mode: i32) -> f32 {
    let pi = std::f32::consts::PI;
    let mut rot = rot - pi * 3.0 / 4.0;
    if special_mode == 0 {
        let mut num = rot;
        if num < 0.0 {
            num += pi * 2.0;
        }
        for k in 0..4 {
            let target = pi / 2.0 * k as f32;
            if (num - target).abs() <= pi / 4.0 {
                rot = target;
                break;
            }
        }
    }
    rot
}

/// A09-0170 — the 2-px marked-area bound tint (`DrawMarkedArea` /
/// `DrawBound`, `CaptureInterface.cs:152-155`, `:610-652`): mode 0
/// (EdgeSelection) draws all four bounds `Color.White`; DragBounds
/// (`selected_mode == 1`) draws `Color.Silver` except the aimed bound (white,
/// `Color.Gold` while dragging); ChangeSettings (`selected_mode == 2` forces
/// `ModeDragBounds.currentAim = -1`, `:851`) draws all silver.
fn marked_bound_tint(selected_mode: i32, aim: i32, dragging: bool, index: i32) -> [f32; 4] {
    if selected_mode == 0 {
        [1.0; 4]
    } else if aim == index {
        if dragging {
            [1.0, 215.0 / 255.0, 0.0, 1.0]
        } else {
            [1.0; 4]
        }
    } else {
        [0.75, 0.75, 0.75, 1.0] // Color.Silver
    }
}

/// A09-0172 — the `DrawButtons` `Cd` disable gate
/// (`CaptureInterface.cs:1243-1268`): button 1 (area capture) needs both
/// edges pinned, button 7 (open folder) is off in fullscreen, button 5
/// (map toggle) needs `Main.mapEnabled`.
fn toolbar_button_disabled(
    i: usize,
    edge_a_pinned: bool,
    edge_b_pinned: bool,
    is_fullscreen: bool,
    map_enabled: bool,
) -> bool {
    match i {
        1 => !edge_a_pinned || !edge_b_pinned,
        5 => !map_enabled,
        7 => is_fullscreen,
        _ => false,
    }
}

/// A09-0172 — `DrawButtons`' `HoveredMode` tooltip string
/// (`CaptureInterface.cs:1270-1330`): the `Lang.inter[...]` row per button,
/// the disabled-button second line (`Lang.inter[112..114]`) and the `"???"`
/// default; `-1` (no hover) yields the empty string.
fn toolbar_hover_text(
    hovered_mode: i32,
    map_fullscreen: bool,
    edge_a_pinned: bool,
    edge_b_pinned: bool,
    is_fullscreen: bool,
    map_enabled: bool,
) -> String {
    let mut text = match hovered_mode {
        0 => crate::lang::inter(111),
        1 => crate::lang::inter(67),
        2 => crate::lang::inter(69),
        3 => crate::lang::inter(70),
        4 => crate::lang::inter(78),
        5 => crate::lang::inter(if map_fullscreen { 109 } else { 108 }),
        6 => crate::lang::inter(68),
        7 => crate::lang::inter(110),
        8 => crate::lang::inter(71),
        -1 => String::new(),
        _ => "???".to_string(),
    };
    match hovered_mode {
        1 if !edge_a_pinned || !edge_b_pinned => {
            text.push('\n');
            text.push_str(&crate::lang::inter(112));
        }
        5 if !map_enabled => {
            text.push('\n');
            text.push_str(&crate::lang::inter(114));
        }
        7 if is_fullscreen => {
            text.push('\n');
            text.push_str(&crate::lang::inter(113));
        }
        _ => {}
    }
    text
}

impl CaptureInterface {
    /// `GetArea` (`CaptureInterface.cs:970-973`): the min corner + the
    /// absolute span + 1 on each axis.
    pub(crate) fn get_area(&self) -> CaptureRect {
        CaptureRect::new(
            self.edge_a.0.min(self.edge_b.0),
            self.edge_a.1.min(self.edge_b.1),
            (self.edge_a.0 - self.edge_b.0).abs() + 1,
            (self.edge_a.1 - self.edge_b.1).abs() + 1,
        )
    }

    /// `ResetFocus` (`CaptureInterface.cs:1502-1508`).
    pub(crate) fn reset_focus(&mut self) {
        self.edge_a_pinned = false;
        self.edge_b_pinned = false;
        self.edge_a = (-1, -1);
        self.edge_b = (-1, -1);
    }

    /// `ToggleCamera` (`CaptureInterface.cs:1039-1059`): the CameraLock
    /// gate, the mode-validity AND, the sound-10/11 edge (returned for the
    /// caller — `SoundEngine.PlaySound(On ? 10 : 11)`), the per-mode
    /// `ToggleActive` side effects and the JustActivated latch.
    pub(crate) fn toggle_camera(&mut self, on: bool) -> Option<&'static str> {
        if self.camera_lock {
            return None;
        }
        let active = self.active;
        // `Modes.ContainsKey(SelectedMode) & On` — modes 0..2 exist.
        self.active = (0..=2).contains(&self.selected_mode) && on;
        let cue = if active != self.active {
            // `SoundEngine.PlaySound(On ? 10 : 11)` — Menu_Open/Menu_Close.
            Some(if on { "Menu_Open" } else { "Menu_Close" })
        } else {
            None
        };
        // The per-mode ToggleActive (`:1051-1054`): DragBounds clears its
        // aim when its mode deactivates (`:371-377`), ChangeSettings
        // clears the hover when it activates (`:877-883`).
        let drag_selected = self.active && self.selected_mode == 1;
        if !drag_selected {
            self.drag_bounds.current_aim = -1;
        }
        let settings_selected = self.active && self.selected_mode == 2;
        if settings_selected {
            self.change_settings.hovered_button = -1;
        }
        if on && !active {
            self.just_activated = true;
        }
        cue
    }

    /// `Utils.ToTileCoordinates` (`Utils.cs:1807-1810`): `(int)X >> 4`.
    /// The C# cast truncates toward zero and the arithmetic shift then
    /// floors the negative result — a plain `/16.0 as i32` truncates.
    fn to_tile_coordinates(x: f32, y: f32) -> (i32, i32) {
        ((x as i32) >> 4, (y as i32) >> 4)
    }

    /// `Main.ReverseGravitySupport(Rectangle)` (`Main.cs:3378-3386`): the
    /// identity unless `gravDir == -1f`; then `box.Y = screenHeight - box.Y -
    /// box.Height`. The port reads the gravity state from the input snapshot
    /// instead of `Main.player[Main.myPlayer].gravDir`.
    fn reverse_gravity_support(
        rect: CaptureRect,
        screen_height: i32,
        gravity_reversed: bool,
    ) -> CaptureRect {
        if !gravity_reversed {
            return rect;
        }
        CaptureRect::new(
            rect.x,
            screen_height - rect.y - rect.height,
            rect.width,
            rect.height,
        )
    }

    /// `PointWorldClamp` (`CaptureInterface.cs:1473-1491`): the fluff-40
    /// world-boundary clamp on one pinned edge.
    fn point_world_clamp(point: &mut (i32, i32), fluff: i32, info: &CaptureWorldInfo) {
        if point.0 < fluff {
            point.0 = fluff;
        }
        if point.0 > info.max_tiles_x - 1 - fluff {
            point.0 = info.max_tiles_x - 1 - fluff;
        }
        if point.1 < fluff {
            point.1 = fluff;
        }
        if point.1 > info.max_tiles_y - 1 - fluff {
            point.1 = info.max_tiles_y - 1 - fluff;
        }
    }

    /// `ConstraintPoints` (`CaptureInterface.cs:1460-1471`): clamp both
    /// pinned edges with fluff 40.
    pub(crate) fn constraint_points(&mut self, info: &CaptureWorldInfo) {
        let fluff = 40;
        if self.edge_a_pinned {
            Self::point_world_clamp(&mut self.edge_a, fluff, info);
        }
        if self.edge_b_pinned {
            Self::point_world_clamp(&mut self.edge_b, fluff, info);
        }
    }

    /// `GetMapCoords` (`CaptureInterface.cs:1333-1486`): the fullscreen-map
    /// screen→tile (Goal 0) / tile→screen (Goal 1) mapping. The C# writes its
    /// scale/pos clamps back into `Main.mapFullscreenScale/Pos`; the port
    /// clamps local copies (the map draw clamps the live axes itself). The
    /// 8400/6400/6300/4200 texture-size ladder (`:1386-1443`) only feeds
    /// `num11..num14`, which neither Goal arm reads.
    fn get_map_coords(
        input: &CaptureInput,
        info: &CaptureWorldInfo,
        pin_x: i32,
        pin_y: i32,
        goal: i32,
    ) -> Option<(i32, i32)> {
        if !input.map_fullscreen {
            return None;
        }
        let max_tiles_x = info.max_tiles_x as f32;
        let max_tiles_y = info.max_tiles_y as f32;
        let num4 = 10f32;
        let num5 = 10f32;
        let num6 = max_tiles_x - 10f32;
        let num7 = max_tiles_y - 10f32;
        let mut scale = info.map_scale;
        let num8 = info.screen_width as f32 / max_tiles_x * 0.8f32;
        if scale < num8 {
            scale = num8;
        }
        if scale > 16f32 {
            scale = 16f32;
        }
        let num3 = scale;
        let pos_x = info.map_pos[0].clamp(num4, num6);
        let pos_y = info.map_pos[1].clamp(num5, num7);
        let num9 = pos_x * num3;
        let y = pos_y * num3;
        let mut num = -num9 + (info.screen_width / 2) as f32;
        let mut num2 = -y + (info.screen_height / 2) as f32;
        num += num4 * num3;
        num2 += num5 * num3;
        match goal {
            0 => {
                let num15 = ((-num + pin_x as f32) / num3 + num4) as i32;
                let num16 = ((-num2 + pin_y as f32) / num3 + num5) as i32;
                let flag = (num15 as f32) < num4
                    || (num15 as f32) >= num6
                    || (num16 as f32) < num5
                    || (num16 as f32) >= num7;
                if flag { None } else { Some((num15, num16)) }
            }
            1 => {
                let vx = num + (pin_x as f32 * num3 - 10f32 * num3);
                let vy = num2 + (pin_y as f32 * num3 - 10f32 * num3);
                Some((vx as i32, vy as i32))
            }
            _ => None,
        }
    }

    /// `ModeEdgeSelection.EdgePlacement` (`CaptureInterface.cs:97-131`):
    /// left pins A, right pins B at `MouseWorld`'s tile (world) or the
    /// `GetMapCoords` tile (fullscreen map, `:117-129`), then the constraint
    /// clamp.
    fn edge_placement(&mut self, input: &CaptureInput, info: &CaptureWorldInfo) {
        if self.just_activated {
            return;
        }
        if !input.map_fullscreen {
            if input.mouse_left {
                self.edge_a_pinned = true;
                self.edge_a =
                    Self::to_tile_coordinates(input.mouse_world_x, input.mouse_world_y);
            }
            if input.mouse_right {
                self.edge_b_pinned = true;
                self.edge_b =
                    Self::to_tile_coordinates(input.mouse_world_x, input.mouse_world_y);
            }
        } else if let Some(result) = Self::get_map_coords(
            input,
            info,
            input.mouse_raw_x as i32,
            input.mouse_raw_y as i32,
            0,
        ) {
            if input.mouse_left {
                self.edge_a_pinned = true;
                self.edge_a = result;
            }
            if input.mouse_right {
                self.edge_b_pinned = true;
                self.edge_b = result;
            }
        }
        self.constraint_points(info);
    }

    /// `ModeDragBounds.DragBounds` (`CaptureInterface.cs:379-560`): the
    /// initial both-edges pin (`:381-416`, world or fullscreen-map
    /// `GetMapCoords(..., 0)`), the marked-area screen intersection
    /// (`:417-450`, world or map `GetMapCoords(..., 1)` rects), the
    /// drag/aim/caught-edge machine (`:451-558`) and the constraint tail
    /// (`:559`).
    fn drag_bounds_update(&mut self, input: &CaptureInput, info: &CaptureWorldInfo) {
        // `mouse = new Vector2(Main.mouseX, Main.mouseY)` (`:351`):
        // `SetZoom_Context` leaves the raw pointer in the Map context
        // (`SetZoom_Unscaled`) and the world-zoom pointer in World.
        let mx = if input.map_fullscreen { input.mouse_raw_x } else { input.mouse_zoom_x };
        let my = if input.map_fullscreen { input.mouse_raw_y } else { input.mouse_zoom_y };
        if !self.edge_a_pinned || !self.edge_b_pinned {
            if input.mouse_left {
                let point = if !input.map_fullscreen {
                    Some(Self::to_tile_coordinates(
                        info.screen_position_x + input.mouse_zoom_x,
                        info.screen_position_y + input.mouse_zoom_y,
                    ))
                } else {
                    Self::get_map_coords(input, info, mx as i32, my as i32, 0)
                };
                if let Some(point) = point {
                    if !self.edge_a_pinned {
                        self.edge_a_pinned = true;
                        self.edge_a = point;
                    }
                    if !self.edge_b_pinned {
                        self.edge_b_pinned = true;
                        self.edge_b = point;
                    }
                }
                self.drag_bounds.current_aim = 3;
                self.drag_bounds.caught_edge = 1;
            }
        }
        let num = self.edge_a.0.min(self.edge_b.0);
        let num2 = self.edge_a.1.min(self.edge_b.1);
        let num3 = (self.edge_a.0 - self.edge_b.0).abs();
        let num4 = (self.edge_a.1 - self.edge_b.1).abs();
        // `num5 = 1 - gravDir==-1`, `num6 = gravDir==-1` (`:426-428`).
        let value = input.gravity_reversed;
        let num5 = if value { 0 } else { 1 };
        let num6 = if value { 1 } else { 0 };
        // `:427-450`: the world arm intersects the ×16 tile rect (both rects
        // through `Main.ReverseGravitySupport`); the map arm builds the rect
        // from the two `GetMapCoords(..., 1)` corners against the raw screen.
        let (value2, value3) = if !input.map_fullscreen {
            (
                Self::reverse_gravity_support(
                    CaptureRect::new(num * 16, num2 * 16, (num3 + 1) * 16, (num4 + 1) * 16),
                    info.screen_height,
                    value,
                ),
                Self::reverse_gravity_support(
                    CaptureRect::new(
                        info.screen_position_x as i32,
                        info.screen_position_y as i32,
                        info.screen_width + 1,
                        info.screen_height + 1,
                    ),
                    info.screen_height,
                    value,
                ),
            )
        } else {
            let r3 = Self::get_map_coords(input, info, num, num2, 1).unwrap_or((-1, -1));
            let r4 =
                Self::get_map_coords(input, info, num + num3 + 1, num2 + num4 + 1, 1)
                    .unwrap_or((-1, -1));
            (
                CaptureRect::new(r3.0, r3.1, r4.0 - r3.0, r4.1 - r3.1),
                CaptureRect::new(0, 0, info.screen_width + 1, info.screen_height + 1),
            )
        };
        let mut result2 = value3.intersect(&value2);
        if result2.width == 0 || result2.height == 0 {
            return;
        }
        result2.x -= value3.x;
        result2.y -= value3.y;
        self.drag_bounds.dragging = false;
        if !input.mouse_left {
            self.drag_bounds.current_aim = -1;
        }
        if self.drag_bounds.current_aim != -1 {
            self.drag_bounds.dragging = true;
            // `:459-471`: MouseWorld's tile (world) or `GetMapCoords(..., 0)`
            // (map, early return on failure).
            let point = if !input.map_fullscreen {
                Self::to_tile_coordinates(input.mouse_world_x, input.mouse_world_y)
            } else {
                match Self::get_map_coords(input, info, mx as i32, my as i32, 0) {
                    Some(point) => point,
                    None => return,
                }
            };
            match self.drag_bounds.current_aim {
                0 | 1 => {
                    if self.drag_bounds.caught_edge == 0 {
                        self.edge_a.1 = point.1;
                    }
                    if self.drag_bounds.caught_edge == 1 {
                        self.edge_b.1 = point.1;
                    }
                }
                2 | 3 => {
                    if self.drag_bounds.caught_edge == 0 {
                        self.edge_a.0 = point.0;
                    }
                    if self.drag_bounds.caught_edge == 1 {
                        self.edge_b.0 = point.0;
                    }
                }
                _ => {}
            }
        } else {
            self.drag_bounds.caught_edge = -1;
            // `drawbox = value2.Offset(-value3.X, -value3.Y)` (`:506-508`).
            let drawbox = CaptureRect::new(
                value2.x - value3.x,
                value2.y - value3.y,
                value2.width,
                value2.height,
            );
            let mx = mx as i32;
            let my = my as i32;
            self.drag_bounds.in_map = drawbox.contains(mx, my);
            for i in 0..4 {
                let bound = Self::get_bound(&drawbox, i);
                // `bound.Inflate(8, 8)` (`:512`).
                let inflated =
                    CaptureRect::new(bound.x - 8, bound.y - 8, bound.width + 16, bound.height + 16);
                if !inflated.contains(mx, my) {
                    continue;
                }
                self.drag_bounds.current_aim = i;
                match i {
                    0 => {
                        self.drag_bounds.caught_edge =
                            if self.edge_a.1 < self.edge_b.1 { num6 } else { num5 };
                    }
                    1 => {
                        self.drag_bounds.caught_edge =
                            if self.edge_a.1 >= self.edge_b.1 { num6 } else { num5 };
                    }
                    2 => {
                        self.drag_bounds.caught_edge =
                            if self.edge_a.0 < self.edge_b.0 { 0 } else { 1 };
                    }
                    3 => {
                        self.drag_bounds.caught_edge =
                            if self.edge_a.0 >= self.edge_b.0 { 0 } else { 1 };
                    }
                    _ => {}
                }
                break;
            }
        }
        self.constraint_points(info);
    }

    /// `ModeDragBounds.GetBound` (`CaptureInterface.cs:562-572`): the four
    /// 2-px edge strips of the marked area.
    pub(crate) fn get_bound(drawbox: &CaptureRect, bound_index: i32) -> CaptureRect {
        match bound_index {
            0 => CaptureRect::new(drawbox.x, drawbox.y - 2, drawbox.width, 2),
            1 => CaptureRect::new(drawbox.x, drawbox.y + drawbox.height, drawbox.width, 2),
            2 => CaptureRect::new(drawbox.x - 2, drawbox.y, 2, drawbox.height),
            3 => CaptureRect::new(drawbox.x + drawbox.width, drawbox.y, 2, drawbox.height),
            _ => CaptureRect::default(),
        }
    }

    /// `ModeChangeSettings.GetRect` (`CaptureInterface.cs:665-674`): the
    /// 224x170 panel at (227 - 112, 80) for ScreenAnchor 0.
    pub(crate) fn settings_panel_rect(&self) -> CaptureRect {
        let mut result = CaptureRect::new(0, 0, 224, 170);
        if self.settings.screen_anchor == 0 {
            result.x = 227 - result.width / 2;
            result.y = 80;
        }
        result
    }

    /// `ModeChangeSettings.Update` (`CaptureInterface.cs:815-842`) + the
    /// `DrawWaterChoices` hit-test (`:734-783`): the panel hover + the seven
    /// 16-px button rows at 20-px pitch, the left-release press, and the 2x7
    /// water-choice grid. Returns `(pressed_button, biome_clicked)` — the
    /// caller runs `PressButton`'s toggle and the sound-12 cue(s).
    fn change_settings_update(&mut self, input: &CaptureInput) -> (Option<i32>, bool) {
        let value = (input.mouse_x as i32, input.mouse_y as i32);
        let rect = self.settings_panel_rect();
        // `DrawWaterChoices` (`:734-783`, called from `Draw`, `:884`): a 2x7
        // grid of 20x20 cells at `start = rect.TopLeft() + (rect.Width / 2 -
        // 84, 90)`, `x = start.X + 24*j + 12*i`, `y = start.Y + 24*i`;
        // `i == 1 && j == 6` is skipped and the cell index is `j + i*7`.
        // The click is pure input gating (sound 12 + `Settings.BiomeChoiceIndex
        // = num2`, `:752-756`), so it rides the update pass here.
        let start = (rect.x + rect.width / 2 - 84, rect.y + 90);
        let mut biome_clicked = false;
        'grid: for i in 0..2 {
            for j in 0..7 {
                if i == 1 && j == 6 {
                    continue;
                }
                let cell =
                    CaptureRect::new(start.0 + 24 * j + 12 * i, start.1 + 24 * i, 20, 20);
                if cell.contains(value.0, value.1) {
                    if input.mouse_left && input.mouse_left_release {
                        self.settings.biome_choice_index = j + i * 7;
                        biome_clicked = true;
                    }
                    break 'grid;
                }
            }
        }
        if self.just_activated {
            return (None, biome_clicked);
        }
        self.change_settings.hovered_button = -1;
        self.change_settings.in_ui = rect.contains(value.0, value.1);
        // `rect.Inflate(-20, -20); rect.Height = 16` (`:826-827`).
        let row_x = rect.x + 20;
        let row_w = rect.width - 40;
        let y = rect.y + 20;
        for i in 0..7 {
            let row = CaptureRect::new(row_x, y + i * 20, row_w, 16);
            if row.contains(value.0, value.1) {
                self.change_settings.hovered_button = i;
                break;
            }
        }
        if input.mouse_left && input.mouse_left_release && self.change_settings.hovered_button != -1
        {
            return (Some(self.change_settings.hovered_button), biome_clicked);
        }
        (None, biome_clicked)
    }

    /// `ModeChangeSettings.PressButton` (`CaptureInterface.cs:703-732`):
    /// the three toggles + the reset row; returns whether a change fired
    /// (the caller plays sound 12 — `Menu_Tick`).
    pub(crate) fn press_settings_button(&mut self, button: i32) -> bool {
        let mut flag = false;
        match button {
            0 => {
                self.settings.pack_image = !self.settings.pack_image;
                flag = true;
            }
            1 => {
                self.settings.include_entities = !self.settings.include_entities;
                flag = true;
            }
            2 => {
                self.settings.transparent_background = !self.settings.transparent_background;
                flag = true;
            }
            6 => {
                self.settings.pack_image = true;
                self.settings.include_entities = true;
                self.settings.transparent_background = false;
                self.settings.biome_choice_index = -1;
                flag = true;
            }
            _ => {}
        }
        flag
    }

    /// `UpdateButtons` (`CaptureInterface.cs:1076-1153`): the nine 42x42
    /// toolbar buttons at (24 + 46*i, 24). Returns `(hover_consumed,
    /// action)` — the C# returns true when the pointer is over a button
    /// (the mode update is skipped while the left button is held,
    /// `:1013-1016`); the action is the pressed button's effect.
    fn update_buttons(&mut self, input: &CaptureInput) -> (bool, Option<ToolbarAction>) {
        self.hovered_mode = -1;
        let flag = !input.is_fullscreen;
        let mx = input.mouse_x as i32;
        let my = input.mouse_y as i32;
        for i in 0..9 {
            let rect = CaptureRect::new(24 + 46 * i, 24, 42, 42);
            if !rect.contains(mx, my) {
                continue;
            }
            self.hovered_mode = i;
            let pressed = input.mouse_left && input.mouse_left_release;
            let action = match i {
                0 if pressed => Some(ToolbarAction::QuickScreenshot),
                1 if pressed && self.edge_a_pinned && self.edge_b_pinned => {
                    Some(ToolbarAction::CaptureArea)
                }
                2 if pressed && self.selected_mode != 0 => Some(ToolbarAction::SelectMode(0)),
                3 if pressed && self.selected_mode != 1 => Some(ToolbarAction::SelectMode(1)),
                4 if pressed => Some(ToolbarAction::ResetFocus),
                5 if pressed && input.map_enabled => Some(ToolbarAction::ToggleMapFullscreen),
                6 if pressed && self.selected_mode != 2 => Some(ToolbarAction::SelectMode(2)),
                7 if pressed && flag => Some(ToolbarAction::OpenFolder),
                8 if pressed => Some(ToolbarAction::Close),
                _ => None,
            };
            return (true, action);
        }
        (false, None)
    }

    /// `Update` (`CaptureInterface.cs:989-1023`): the context latch, the
    /// CameraLock early return, the F4 toggle edge (`:997-1002`), the
    /// JustActivated release latch (`:1008-1011`), the toolbar gate
    /// (`:1013-1016`) and the selected mode's update. Returns the cues and
    /// toolbar actions for the App to run (the sound plays and the
    /// camera start are side effects the pure machine reports).
    pub(crate) fn update(
        &mut self,
        context: SelectionContext,
        input: &CaptureInput,
        info: &CaptureWorldInfo,
    ) -> CaptureUpdateEffects {
        let mut effects = CaptureUpdateEffects::default();
        self.selection_context = context;
        // A09-0172 — `DrawButtons` reads the live `IsFullScreen`/`mapEnabled`.
        self.is_fullscreen = input.is_fullscreen;
        self.map_enabled = input.map_enabled;
        if self.camera_lock {
            return effects;
        }
        let toggle = input.toggle_camera_mode;
        if toggle
            && !self.key_toggle_active_held
            && (input.mouse_item_empty || self.active)
            && !input.capture_mode_disabled
            && !input.player_dead
            && !input.player_ghost
        {
            if let Some(cue) = self.toggle_camera(!self.active) {
                effects.cues.push(cue);
            }
        }
        self.key_toggle_active_held = toggle;
        if !self.active {
            return effects;
        }
        // `Main.blockMouse = true` (`:1007`) — the App's pointer gate reads
        // `active` directly; no field needed here.
        if self.just_activated && input.mouse_left_release && !input.mouse_left {
            self.just_activated = false;
        }
        let (over_button, action) = self.update_buttons(input);
        if let Some(action) = action {
            effects.toolbar = Some(action);
        }
        if over_button && input.mouse_left {
            return effects;
        }
        // The selected mode's Update (`:1017-1021`).
        match self.selected_mode {
            0 => self.edge_placement(input, info),
            1 => {
                if !self.just_activated {
                    self.drag_bounds_update(input, info);
                }
            }
            2 => {
                let (button, biome_clicked) = self.change_settings_update(input);
                if let Some(button) = button {
                    if self.press_settings_button(button) {
                        effects.cues.push("Menu_Tick"); // sound 12 (`:730`)
                    }
                }
                if biome_clicked {
                    effects.cues.push("Menu_Tick"); // sound 12 (`:754`)
                }
            }
            _ => {}
        }
        effects
    }

    /// `UsingMap` (`CaptureInterface.cs:1521-1528`): CameraLock forces
    /// true, else the selected mode's answer — EdgeSelection always true
    /// (`:92-95`), DragBounds while an edge is caught (`:374-377`),
    /// ChangeSettings while the pointer is in the panel (`:895-898`).
    pub(crate) fn using_map(&self) -> bool {
        if self.camera_lock {
            return true;
        }
        match self.selected_mode {
            0 => true,
            1 => self.drag_bounds.caught_edge != -1,
            2 => self.change_settings.in_ui,
            _ => false,
        }
    }

    /// `Scrolling` (`CaptureInterface.cs:1538-1560`): the wheel cycles the
    /// three modes; returns whether the mode changed (the caller plays
    /// sound 12).
    pub(crate) fn scrolling(&mut self, scroll_wheel_delta: i32) -> bool {
        let mut num = scroll_wheel_delta / 120 % 30;
        if num < 0 {
            num += 30;
        }
        let selected = self.selected_mode;
        self.selected_mode -= num;
        while self.selected_mode < 0 {
            self.selected_mode += 2;
        }
        while self.selected_mode > 2 {
            self.selected_mode -= 2;
        }
        self.selected_mode != selected
    }

    /// `UpdateCameraCountdown` (`CaptureInterface.cs:1562-1585`): at frame
    /// 4 the capture starts (returned as the settings to hand
    /// `CaptureManager.Capture`), the frame counts up while locked (clamped
    /// 0..5), the wait counter runs at frame 5 (clamped 60).
    pub(crate) fn update_camera_countdown(&mut self) -> Option<CaptureSettings> {
        let mut start = None;
        if self.camera_lock && self.camera_frame == 4.0 {
            start = self.camera_settings.clone();
        }
        self.camera_frame += if self.camera_lock { 1.0 } else { -1.0 };
        if self.camera_frame < 0.0 {
            self.camera_frame = 0.0;
        }
        if self.camera_frame > CAMERA_MAX_FRAME {
            self.camera_frame = CAMERA_MAX_FRAME;
        }
        if self.camera_frame == CAMERA_MAX_FRAME {
            self.camera_waiting += 1.0;
        }
        if self.camera_waiting > CAMERA_MAX_WAIT {
            self.camera_waiting = CAMERA_MAX_WAIT;
        }
        start
    }

    /// `StartCamera` (`CaptureInterface.cs:1618-1625`): the
    /// CameraSpaceEffects containment flag, sound 40 (returned), the
    /// settings park, the lock and the wait reset. `full_screen_area` is
    /// the caller's `FullScreenArea()` result.
    pub(crate) fn start_camera(
        &mut self,
        mut settings: CaptureSettings,
        full_screen_area: CaptureRect,
    ) -> &'static str {
        settings.camera_space_effects = full_screen_area.contains_rect(&settings.area);
        self.camera_settings = Some(settings);
        self.camera_lock = true;
        self.camera_waiting = 0.0;
        "Camera" // SoundEngine.PlaySound(40) — the camera shutter cue
    }

    /// `EndCamera` (`CaptureInterface.cs:1627-1630`).
    pub(crate) fn end_camera(&mut self) {
        self.camera_lock = false;
    }

    /// `FullScreenArea` (`CaptureInterface.cs:1155-1174`): the camera's
    /// scaled view rect in tiles — ceil on the min corner, floor on the
    /// max, width/height the difference (no +1). The port passes the
    /// scaled position/size in (the App's camera + screen/zoom).
    pub(crate) fn full_screen_area(
        scaled_position: (f32, f32),
        scaled_size: (f32, f32),
    ) -> CaptureRect {
        let min_x = (scaled_position.0 / 16.0).ceil() as i32;
        let min_y = (scaled_position.1 / 16.0).ceil() as i32;
        let max_x = ((scaled_position.0 + scaled_size.0) / 16.0).floor() as i32;
        let max_y = ((scaled_position.1 + scaled_size.1) / 16.0).floor() as i32;
        CaptureRect::new(min_x, min_y, max_x - min_x, max_y - min_y)
    }

    /// `DrawCameraLock`'s math (`CaptureInterface.cs:1587-1616`): the
    /// black-fade alpha (frame/5) and the progress readout's fade-in
    /// (`waiting - 60 + 5`, /5, only when > 0) + the clamped percent.
    /// Returns `(fade_alpha, Option<(percent_text, alpha)>)`.
    pub(crate) fn camera_lock_overlay(&self, progress: f32) -> (f32, Option<(String, f32)>) {
        if self.camera_frame == 0.0 {
            return (0.0, None);
        }
        let fade = self.camera_frame / CAMERA_MAX_FRAME;
        if self.camera_frame != CAMERA_MAX_FRAME {
            return (fade, None);
        }
        let mut num = self.camera_waiting - CAMERA_MAX_WAIT + CAMERA_MAX_FRAME;
        if num <= 0.0 {
            return (fade, None);
        }
        num /= CAMERA_MAX_FRAME;
        let mut percent = progress * 100.0;
        if percent > 100.0 {
            percent = 100.0;
        }
        // `num2.ToString("##")` (`CaptureInterface.cs:1607`) — rounds half
        // away from zero, renders a 0 integer part as the empty string (so
        // a progress below 0.5 is just the trailing space) and passes NaN
        // through.
        let rounded = percent.round();
        let text = if rounded.is_nan() {
            "NaN ".to_string()
        } else if rounded == 0.0 {
            " ".to_string()
        } else {
            format!("{} ", rounded as i32)
        };
        (fade, Some((text, num)))
    }

    /// The marked-area draw rect both selection modes share
    /// (`ModeEdgeSelection.DrawMarkedArea`, `CaptureInterface.cs:133-175`;
    /// `ModeDragBounds.DrawMarkedArea`, `:574-634`): the tile span ×16,
    /// intersected with the screen, offset into screen space. The world arm
    /// goes through `Main.ReverseGravitySupport` (`Main.cs:3378-3386`); the
    /// fullscreen-map arm (`:160-174`, `:598-608`) uses the two
    /// `GetMapCoords(..., 1)` corners against `(0, 0, screenWidth + 1,
    /// screenHeight + 1)` with no gravity flip. `None` when an edge is
    /// unpinned or the intersection is empty.
    pub(crate) fn marked_area_screen_rect(
        &self,
        info: &CaptureWorldInfo,
        gravity_reversed: bool,
        map_fullscreen: bool,
    ) -> Option<CaptureRect> {
        if !self.edge_a_pinned || !self.edge_b_pinned {
            return None;
        }
        let num = self.edge_a.0.min(self.edge_b.0);
        let num2 = self.edge_a.1.min(self.edge_b.1);
        let num3 = (self.edge_a.0 - self.edge_b.0).abs();
        let num4 = (self.edge_a.1 - self.edge_b.1).abs();
        let input = CaptureInput { map_fullscreen, ..Default::default() };
        let (value, value2) = if !map_fullscreen {
            (
                Self::reverse_gravity_support(
                    CaptureRect::new(num * 16, num2 * 16, (num3 + 1) * 16, (num4 + 1) * 16),
                    info.screen_height,
                    gravity_reversed,
                ),
                Self::reverse_gravity_support(
                    CaptureRect::new(
                        info.screen_position_x as i32,
                        info.screen_position_y as i32,
                        info.screen_width + 1,
                        info.screen_height + 1,
                    ),
                    info.screen_height,
                    gravity_reversed,
                ),
            )
        } else {
            let r2 = Self::get_map_coords(&input, info, num, num2, 1).unwrap_or((-1, -1));
            let r3 = Self::get_map_coords(&input, info, num + num3 + 1, num2 + num4 + 1, 1)
                .unwrap_or((-1, -1));
            (
                CaptureRect::new(r2.0, r2.1, r3.0 - r2.0, r3.1 - r2.1),
                CaptureRect::new(0, 0, info.screen_width + 1, info.screen_height + 1),
            )
        };
        let mut result = value2.intersect(&value);
        if result.width == 0 || result.height == 0 {
            return None;
        }
        result.x -= value2.x;
        result.y -= value2.y;
        Some(result)
    }

    /// A07-0032 — `ModeEdgeSelection.DrawCursors` (`CaptureInterface.cs:177-333`):
    /// the edge cursors `Cursors[4]` (edge A) and `Cursors[5]` (edge B), both
    /// `Color.White` (`:188-191`). With no edge pinned they are the plain
    /// rotated mode cursors at the pointer; with one pinned the other is aimed
    /// at the pointer; with both pinned each cursor sits on its corner of the
    /// marked area (clamped to `[screenPosition + 30, + screen - 30]` in the
    /// world, `[30, screen - 30]` on the fullscreen map) and points at the
    /// opposite corner. Rotation/scale follow `Utils.DrawCursorSingle`
    /// (`Utils.cs:2910-2964`): `cursorScale * (1/cursorScale) * (0.8*cursorScale)`
    /// = `0.8 * cursorScale` for the unpinned cursors, `cursorScale * (1/cursorScale)`
    /// = `1.0` for the pinned ones; `origin = (8, 8)`; no shadow.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn edge_cursor_draws(
        &self,
        info: &CaptureWorldInfo,
        mouse: Vec2,
        map_fullscreen: bool,
        gravity_reversed: bool,
        cursor_scale: f32,
    ) -> Vec<CaptureEdgeCursor> {
        if !self.active || self.selected_mode != 0 {
            return Vec::new();
        }
        let pi = std::f32::consts::PI;
        let cs = if cursor_scale > 0.0 { cursor_scale } else { 1.0 };
        let num = 1.0 / cs; // `1f / Main.cursorScale`
        let num2 = 0.8 / num; // `0.8f / num`
        let sp = Vec2::new(info.screen_position_x, info.screen_position_y);
        let sw = info.screen_width as f32;
        let sh = info.screen_height as f32;
        let mut lo = sp + Vec2::splat(30.0);
        let mut hi = lo + Vec2::new(sw, sh) - Vec2::splat(60.0);
        if map_fullscreen {
            lo -= sp;
            hi -= sp;
        }
        let clamp = |v: Vec2| -> Vec2 {
            Vec2::new(xna_clamp(v.x, lo.x, hi.x), xna_clamp(v.y, lo.y, hi.y))
        };
        let reverse_gravity = |v: Vec2| -> Vec2 {
            if gravity_reversed {
                Vec2::new(v.x, sh - v.y)
            } else {
                v
            }
        };
        let map_coords = |x: i32, y: i32| -> (i32, i32) {
            let input = CaptureInput { map_fullscreen, ..Default::default() };
            Self::get_map_coords(&input, info, x, y, 1).unwrap_or((x, y))
        };
        let mut out = Vec::new();
        let emit = |out: &mut Vec<CaptureEdgeCursor>,
                    slot: usize,
                    rot: f32,
                    scale: f32,
                    anchor: Vec2,
                    special_mode: i32| {
            out.push(CaptureEdgeCursor {
                slot,
                anchor: [anchor.x, anchor.y],
                rot: cursor_single_rotation(rot, special_mode),
                scale,
            });
        };

        // --- Cursors[4], `CaptureInterface.cs:193-263` ---
        if !self.edge_a_pinned {
            emit(
                &mut out,
                0,
                3.926991,
                cs * num * num2,
                mouse + Vec2::new(-5.0 + 12.0, 2.5 + 12.0),
                0,
            );
        } else {
            let mut special = 0;
            let mut num3 = 0.0f32;
            let mut zero = Vec2::ZERO;
            if !map_fullscreen {
                let mut v3 = Vec2::new(self.edge_a.0 as f32 * 16.0, self.edge_a.1 as f32 * 16.0);
                if !self.edge_b_pinned {
                    special = 1;
                    v3 += Vec2::splat(8.0);
                    zero = v3;
                    num3 = xna_to_rotation(-v3 + reverse_gravity(mouse) + sp);
                    if gravity_reversed {
                        num3 = -num3;
                    }
                    zero = clamp(v3);
                    if zero != v3 {
                        num3 = xna_to_rotation(v3 - zero);
                    }
                } else {
                    let v4 = Vec2::new(
                        (self.edge_a.0 > self.edge_b.0) as i32 as f32 * 16.0,
                        (self.edge_a.1 > self.edge_b.1) as i32 as f32 * 16.0,
                    );
                    v3 += v4;
                    zero = clamp(v3);
                    let eb = Vec2::new(
                        self.edge_b.0 as f32 * 16.0,
                        self.edge_b.1 as f32 * 16.0,
                    );
                    num3 = xna_to_rotation(eb + Vec2::splat(16.0) - v4 - zero);
                    if zero != v3 {
                        num3 = xna_to_rotation(v3 - zero);
                        special = 1;
                    }
                    if gravity_reversed {
                        num3 *= -1.0;
                    }
                }
                emit(
                    &mut out,
                    0,
                    num3 - pi / 2.0,
                    cs * num,
                    reverse_gravity(zero - sp),
                    special,
                );
            } else {
                let mut result = self.edge_a;
                if self.edge_b_pinned {
                    let num4 = (self.edge_a.0 > self.edge_b.0) as i32;
                    let num5 = (self.edge_a.1 > self.edge_b.1) as i32;
                    result.0 += num4;
                    result.1 += num5;
                    result = map_coords(result.0, result.1);
                    let mut result2 = self.edge_b;
                    result2.0 += 1 - num4;
                    result2.1 += 1 - num5;
                    result2 = map_coords(result2.0, result2.1);
                    zero = Vec2::new(result.0 as f32, result.1 as f32);
                    zero = clamp(zero);
                    num3 = xna_to_rotation(
                        Vec2::new(result2.0 as f32, result2.1 as f32) - zero,
                    );
                } else {
                    result = map_coords(result.0, result.1);
                }
                emit(
                    &mut out,
                    0,
                    num3 - pi / 2.0,
                    cs * num,
                    Vec2::new(result.0 as f32, result.1 as f32),
                    0,
                );
            }
        }

        // --- Cursors[5], `CaptureInterface.cs:264-332` ---
        if !self.edge_b_pinned {
            emit(
                &mut out,
                1,
                0.7853981,
                cs * num * num2,
                mouse + Vec2::new(2.5 + 12.0, -5.0 + 12.0),
                0,
            );
        } else {
            let mut special2 = 0;
            let mut num6 = 0.0f32;
            let mut zero2 = Vec2::ZERO;
            if !map_fullscreen {
                let mut v5 = Vec2::new(self.edge_b.0 as f32 * 16.0, self.edge_b.1 as f32 * 16.0);
                if !self.edge_a_pinned {
                    special2 = 1;
                    v5 += Vec2::splat(8.0);
                    zero2 = v5;
                    num6 = xna_to_rotation(-v5 + reverse_gravity(mouse) + sp);
                    if gravity_reversed {
                        num6 = -num6;
                    }
                    zero2 = clamp(v5);
                    if zero2 != v5 {
                        num6 = xna_to_rotation(v5 - zero2);
                    }
                } else {
                    let v6 = Vec2::new(
                        (self.edge_b.0 >= self.edge_a.0) as i32 as f32 * 16.0,
                        (self.edge_b.1 >= self.edge_a.1) as i32 as f32 * 16.0,
                    );
                    v5 += v6;
                    zero2 = clamp(v5);
                    let ea = Vec2::new(
                        self.edge_a.0 as f32 * 16.0,
                        self.edge_a.1 as f32 * 16.0,
                    );
                    num6 = xna_to_rotation(ea + Vec2::splat(16.0) - v6 - zero2);
                    if zero2 != v5 {
                        num6 = xna_to_rotation(v5 - zero2);
                        special2 = 1;
                    }
                    if gravity_reversed {
                        num6 *= -1.0;
                    }
                }
                emit(
                    &mut out,
                    1,
                    num6 - pi / 2.0,
                    cs * num,
                    reverse_gravity(zero2 - sp),
                    special2,
                );
            } else {
                let mut r3 = self.edge_b;
                if self.edge_a_pinned {
                    let num7 = (self.edge_b.0 >= self.edge_a.0) as i32;
                    let num8 = (self.edge_b.1 >= self.edge_a.1) as i32;
                    r3.0 += num7;
                    r3.1 += num8;
                    r3 = map_coords(r3.0, r3.1);
                    let mut r4 = self.edge_a;
                    r4.0 += 1 - num7;
                    r4.1 += 1 - num8;
                    r4 = map_coords(r4.0, r4.1);
                    zero2 = Vec2::new(r3.0 as f32, r3.1 as f32);
                    zero2 = clamp(zero2);
                    num6 = xna_to_rotation(Vec2::new(r4.0 as f32, r4.1 as f32) - zero2);
                } else {
                    r3 = map_coords(r3.0, r3.1);
                }
                emit(
                    &mut out,
                    1,
                    num6 - pi / 2.0,
                    cs * num,
                    Vec2::new(r3.0 as f32, r3.1 as f32),
                    0,
                );
            }
        }
        out
    }

    /// Draws [`Self::edge_cursor_draws`] through `push_ui_sprite_rot` with the
    /// `Utils.DrawCursorSingle` cursorSlot-4/5 geometry (`Utils.cs:2930-2963`):
    /// origin `(8, 8)` texture pixels, `scale`, `Color.White`, no shadow.
    #[allow(clippy::too_many_arguments)]
    fn draw_edge_cursors(
        &self,
        r: &mut tr_render::SpriteRenderer,
        lookups: &crate::assets::Lookups,
        info: &CaptureWorldInfo,
        mouse: Vec2,
        map_fullscreen: bool,
        gravity_reversed: bool,
        cursor_scale: f32,
        s: f32,
    ) {
        let draws = self.edge_cursor_draws(
            info,
            mouse,
            map_fullscreen,
            gravity_reversed,
            cursor_scale,
        );
        if draws.is_empty() {
            return;
        }
        let (aw, ah) = (lookups.atlas_size.0 as f32, lookups.atlas_size.1 as f32);
        for c in draws {
            let Some(sheet) = lookups.cursor_capture.get(c.slot).and_then(|x| x.as_ref())
            else {
                continue;
            };
            // `manualPosition == Vector2.Zero` falls back to the pointer
            // (`Utils.cs:2916-2920`).
            let anchor = if c.anchor == [0.0, 0.0] {
                [mouse.x, mouse.y]
            } else {
                c.anchor
            };
            let anchor = [anchor[0] * s, anchor[1] * s];
            let scale = c.scale * s;
            let uv = [
                sheet.x as f32 / aw,
                sheet.y as f32 / ah,
                (sheet.x + sheet.width) as f32 / aw,
                (sheet.y + sheet.height) as f32 / ah,
            ];
            let (rs, rc) = c.rot.sin_cos();
            let ox = 8.0 * scale;
            let oy = 8.0 * scale;
            let tl = [
                anchor[0] - (ox * rc - oy * rs),
                anchor[1] - (ox * rs + oy * rc),
            ];
            r.push_ui_sprite_rot(
                tl,
                [sheet.width as f32 * scale, sheet.height as f32 * scale],
                uv,
                [1.0; 4],
                c.rot,
            );
        }
    }

    /// `CaptureInterface.Draw` (`CaptureInterface.cs:1025-1052`): the active
    /// capture overlay — the marked area + its bounds (`ModeEdgeSelection.
    /// DrawMarkedArea`, `:133-175` / `ModeDragBounds.DrawMarkedArea`,
    /// `:574-634`), the mode-0 edge cursors (`ModeEdgeSelection.DrawCursors`,
    /// `:177-333`; A07-0032), the mode-2 settings panel (`ModeChangeSettings.Draw`,
    /// `:844-885`, with the 2x7 water-style grid), the nine toolbar cells
    /// (`DrawButtons`, `:1189-1331`) and the title (`Lang.inter[81]`, centered
    /// at `(screenWidth * 0.5, 100)`). The camera-lock fade/progress
    /// (`DrawCameraLock`, `:1587-1616`) is a separate pass,
    /// [`Self::draw_camera_lock`], because the cursor (`:1048`) is drawn
    /// between the two (a09-0226). `mouse` is `Main.mouseX/Y` in
    /// `SetZoom_UI` space, `info.screen_width/height` the logical screen.
    /// `scale` pre-multiplies every coordinate: 1.0 in the UIScaled world
    /// pass, the applied ui scale on the fullscreen-map path (whose renderer
    /// ui scale is pinned to 1.0). `cursor_scale` is `Main.cursorScale`
    /// (`ui::cursor::CursorState::scale`) and `gravity_reversed` the local
    /// player's `gravDir == -1f`; the regular cursor (`DrawCursorSingle`,
    /// `:1048`) rides the caller's cursor pass. `pulse` carries the live
    /// `Main.mouseTextColor` / `ThickMouse` / held-item state the hover
    /// tooltips (`:757`, `:1327-1330`) tint and offset by.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw(
        &self,
        r: &mut tr_render::SpriteRenderer,
        lookups: &crate::assets::Lookups,
        info: &CaptureWorldInfo,
        mouse: Vec2,
        map_fullscreen: bool,
        scale: f32,
        cursor_scale: f32,
        gravity_reversed: bool,
        pulse: crate::ui::UiPulse,
    ) {
        if !self.active {
            return;
        }
        let s = if scale > 0.0 { scale } else { 1.0 };
        // `Utils.DrawBorderStringBig`'s 3x3 ring (`Utils.cs:2520-2535`).
        const BIG_RING: [[f32; 2]; 9] = [
            [-1.0, -1.0],
            [0.0, -1.0],
            [1.0, -1.0],
            [-1.0, 0.0],
            [0.0, 0.0],
            [1.0, 0.0],
            [-1.0, 1.0],
            [0.0, 1.0],
            [1.0, 1.0],
        ];
        let gold: [f32; 4] = [1.0, 215.0 / 255.0, 0.0, 1.0];
        let white: [f32; 4] = [1.0; 4];
        // `Settings.MarkedAreaColor` (`:151`): XNA packed ABGR -> RGBA floats.
        let packed = self.settings.marked_area_color;
        let marked: [f32; 4] = [
            (packed & 0xff) as f32 / 255.0,
            ((packed >> 8) & 0xff) as f32 / 255.0,
            ((packed >> 16) & 0xff) as f32 / 255.0,
            ((packed >> 24) & 0xff) as f32 / 255.0,
        ];
        // Marker pass (`:133-175` / `:574-634`): every mode draws the pinned
        // area (mode 2 draws the DragBounds one) and its four 2-px bounds —
        // silver, the aimed edge white, the dragged edge gold (`DrawBound`,
        // `:636-654`).
        if let Some(rect) = self.marked_area_screen_rect(info, gravity_reversed, map_fullscreen) {
            r.push_ui_rect(
                [rect.x as f32 * s, rect.y as f32 * s],
                [rect.width as f32 * s, rect.height as f32 * s],
                marked,
            );
            let aim = if self.selected_mode == 1 { self.drag_bounds.current_aim } else { -1 };
            let dragging = self.selected_mode == 1 && self.drag_bounds.dragging;
            let bounds = [
                CaptureRect::new(rect.x, rect.y - 2, rect.width, 2),
                CaptureRect::new(rect.x, rect.y + rect.height, rect.width, 2),
                CaptureRect::new(rect.x - 2, rect.y, 2, rect.height),
                CaptureRect::new(rect.x + rect.width, rect.y, 2, rect.height),
            ];
            let mut aimed: Option<(CaptureRect, [f32; 4])> = None;
            for (i, b) in bounds.iter().enumerate() {
                // A09-0170 (mode-0 white bounds) / A09-0340 (live gravity).
                let tint = marked_bound_tint(self.selected_mode, aim, dragging, i as i32);
                if aim == i as i32 {
                    // A09-0342 / `CaptureInterface.cs:610-652`: the aimed
                    // DragBounds edge is drawn after the other bounds as
                    // `DrawBound` mode 1 (white) / mode 2 (gold), widened by
                    // 2 px on both sides across its thin axis.
                    aimed = Some((*b, tint));
                    continue;
                }
                r.push_ui_rect(
                    [b.x as f32 * s, b.y as f32 * s],
                    [b.width as f32 * s, b.height as f32 * s],
                    tint,
                );
            }
            if let Some((b, tint)) = aimed {
                let (x, y, w, h) = (b.x as f32, b.y as f32, b.width as f32, b.height as f32);
                r.push_ui_rect([(x - 2.0) * s, y * s], [(w + 4.0) * s, h * s], tint);
                r.push_ui_rect([x * s, (y - 2.0) * s], [w * s, (h + 4.0) * s], tint);
                r.push_ui_rect([x * s, y * s], [w * s, h * s], tint);
            }
        }
        // A07-0032: `ModeEdgeSelection.Draw` draws `DrawMarkedArea(sb)` then
        // `DrawCursors(sb)` (`CaptureInterface.cs:82-83`), before the buttons
        // and title. Only mode 0 (`selected_mode == 0`) runs it.
        self.draw_edge_cursors(
            r,
            lookups,
            info,
            mouse,
            map_fullscreen,
            gravity_reversed,
            cursor_scale,
            s,
        );
        // `ModeChangeSettings.Draw` (`:844-885`): `Utils.DrawInvBG` at
        // `(63, 65, 151, 255) * 0.485` (truncated bytes 30/31/73/123), the
        // seven button rows and the 2x7 water-style grid (`:734-783`).
        if self.selected_mode == 2 {
            let rect = self.settings_panel_rect();
            let panel = [30.0 / 255.0, 31.0 / 255.0, 73.0 / 255.0, 123.0 / 255.0];
            crate::ui::tooltip::draw_inv_bg(
                r,
                lookups,
                [
                    rect.x as f32 * s,
                    rect.y as f32 * s,
                    rect.width as f32 * s,
                    rect.height as f32 * s,
                ],
                panel,
            );
            for i in 0..7usize {
                let (key, value) = match i {
                    0 => (
                        crate::lang::inter(74),
                        crate::lang::inter(73 - self.settings.pack_image as usize),
                    ),
                    1 => (
                        crate::lang::inter(75),
                        crate::lang::inter(73 - self.settings.include_entities as usize),
                    ),
                    2 => (
                        crate::lang::inter(76),
                        crate::lang::inter(73 - (!self.settings.transparent_background) as usize),
                    ),
                    6 => (crate::lang::menu(86), String::new()),
                    _ => (String::new(), String::new()),
                };
                if key.is_empty() {
                    continue;
                }
                let color = if self.change_settings.hovered_button == i as i32 {
                    gold
                } else {
                    white
                };
                let y = rect.y as f32 + 20.0 + 20.0 * i as f32;
                if value.is_empty() {
                    // A09-0343 / `CaptureInterface.cs:866-877`: a key with no
                    // value (`Lang.menu[86]` Reset) is centred in the panel and
                    // shrunk to `rect.Width - 10` when wider than that.
                    let mut kw =
                        crate::ui::text::hud_item_text_width(r, lookups, &key, 1.0);
                    let max_w = rect.width as f32 - 10.0;
                    let mut kscale = 1.0f32;
                    if kw > max_w {
                        kscale = max_w / kw;
                        kw = max_w;
                    }
                    let kx = (rect.x as f32 + rect.width as f32 * 0.5) - kw * 0.5;
                    crate::ui::text::draw_border_string_faded(
                        r,
                        lookups,
                        crate::ui::text::BorderFont::Item,
                        kx * s,
                        y * s,
                        kscale * s,
                        &crate::ui::text::BORDER_STRING_SHADOW,
                        color,
                        &key,
                    );
                } else {
                    let kx = rect.x as f32 + 20.0;
                    crate::ui::text::draw_border_string_faded(
                        r,
                        lookups,
                        crate::ui::text::BorderFont::Item,
                        kx * s,
                        y * s,
                        s,
                        &crate::ui::text::BORDER_STRING_SHADOW,
                        color,
                        &key,
                    );
                    // A09-0344 / `CaptureInterface.cs:881`: the value is
                    // measured and drawn with `FontAssets.ItemStack`
                    // (`Item_Stack`), not the `Mouse_Text` ui font.
                    let w = crate::ui::text::hud_item_text_width(r, lookups, &value, 1.0);
                    let vx = rect.x as f32 + rect.width as f32 - 20.0 - w;
                    crate::ui::text::draw_border_string_faded(
                        r,
                        lookups,
                        crate::ui::text::BorderFont::Item,
                        vx * s,
                        y * s,
                        s,
                        &crate::ui::text::BORDER_STRING_SHADOW,
                        color,
                        &value,
                    );
                }
            }
            // `DrawWaterChoices` (`:734-783`): cells 20x20 at
            // `start = rect.TopLeft() + (rect.Width / 2 - 84, 90)`,
            // `x = start.X + 24*j + 12*i`, `y = start.Y + 24*i`, skip
            // `i == 1 && j == 6`, index `j + i*7`. Each cell draws the
            // `Extra[130]` frame `(index*18, 0, 16, 16)` at TopLeft + (2, 2)
            // (`:764-780`) and the hovered cell raises the `CaptureBiomeChoice`
            // tooltip (`:757`).
            let start = (rect.x + rect.width / 2 - 84, rect.y + 90);
            let mut biome_hover: Option<i32> = None;
            for i in 0..2 {
                for j in 0..7 {
                    if i == 1 && j == 6 {
                        continue;
                    }
                    let index = j + i * 7;
                    let cell =
                        CaptureRect::new(start.0 + 24 * j + 12 * i, start.1 + 24 * i, 20, 20);
                    let hovered = cell.contains(mouse.x as i32, mouse.y as i32);
                    if hovered {
                        biome_hover = Some(index);
                    }
                    let selected = self.settings.biome_choice_index == index;
                    let tint = if hovered {
                        gold
                    } else {
                        [1.0, 1.0, 1.0, if selected { 1.0 } else { 0.5 }]
                    };
                    r.push_ui_rect(
                        [cell.x as f32 * s, cell.y as f32 * s],
                        [cell.width as f32 * s, cell.height as f32 * s],
                        tint,
                    );
                    if let Some(sheet) = lookups.extra_130.as_ref() {
                        let uv = crate::assets::uv_rect(
                            sheet,
                            lookups.atlas_size,
                            index * 18,
                            0,
                            16,
                            16,
                        );
                        // `num3 = hovered + 2*selected`; `num4 = 0.5` while
                        // `num3 < 2` (`:748-771`), i.e. the selected icon is
                        // fully opaque and every other one half.
                        let icon_tint =
                            [1.0, 1.0, 1.0, if selected { 1.0 } else { 0.5 }];
                        r.push_ui_sprite(
                            [(cell.x + 2) as f32 * s, (cell.y + 2) as f32 * s],
                            [16.0 * s, 16.0 * s],
                            uv,
                            icon_tint,
                        );
                    }
                }
            }
            if let Some(index) = biome_hover {
                let name = crate::lang::text(&format!("CaptureBiomeChoice.{index}"));
                crate::ui::tooltip::draw_mouse_text_scaled(
                    r,
                    lookups,
                    mouse,
                    &name,
                    Vec2::new(info.screen_width as f32, info.screen_height as f32),
                    pulse,
                    s,
                );
            }
        }
        // `DrawButtons` (`:1189-1269`): nine cells at `(24 + 46*i, 24)`,
        // InventoryBack at scale 0.8 (`Main.inventoryBack * 0.8`); the
        // selected mode's cell is InventoryBack14 (`ui_back_sel`), the two
        // mode cells InventoryBack2 (`ui_back2`). Each cell then draws its
        // `Camera`/`MapIcon` glyph at `vector + (26, 26)*0.8`, centred on its
        // own size (`:1216-1242`), and the `Cd` ring at `Color.White * 0.65`
        // when gated (`:1243-1268`).
        // A09-0345 / `CaptureInterface.cs:1198`: `Color color = Main.inventoryBack * 0.8f`
        // — XNA's byte-truncating multiply of the live invAlpha grey
        // (`Main.cs:46934`), not a constant white.
        let ib = (pulse.inventory_back[0] * 255.0).round().clamp(0.0, 255.0) as u8;
        let inv_back_tint = crate::ui::color::tint(crate::ui::color::mul([ib; 4], 0.8));
        for i in 0..9usize {
            let sheet = if (self.selected_mode == 0 && i == 2)
                || (self.selected_mode == 1 && i == 3)
                || (self.selected_mode == 2 && i == 6)
            {
                lookups.ui_back_sel.as_ref()
            } else if i == 2 || i == 3 {
                lookups.ui_back2.as_ref()
            } else {
                lookups.ui_back.as_ref()
            };
            if let Some(sheet) = sheet {
                let w = sheet.width as f32 * 0.8;
                let h = sheet.height as f32 * 0.8;
                crate::ui::push_whole(
                    r,
                    lookups,
                    sheet,
                    [(24.0 + 46.0 * i as f32) * s, 24.0 * s, w * s, h * s],
                    inv_back_tint,
                );
            }
            // A09-0172 — `DrawButtons` glyph (`:1216-1242`) and `Cd` ring
            // (`:1243-1268`), both `origin = texture.Size() / 2` at scale 1.
            let cx = (24.0 + 46.0 * i as f32 + 26.0 * 0.8) * s;
            let cy = (24.0 + 26.0 * 0.8) * s;
            let glyph = match i {
                0 => lookups.capture_camera[7].as_ref(),
                1 => lookups.capture_camera[0].as_ref(),
                2 | 3 | 4 => lookups.capture_camera[i].as_ref(),
                5 => lookups.map_icons[if map_fullscreen { 0 } else { 4 }].as_ref(),
                6 => lookups.capture_camera[1].as_ref(),
                7 => lookups.capture_camera[6].as_ref(),
                8 => lookups.capture_camera[5].as_ref(),
                _ => None,
            };
            if let Some(glyph) = glyph {
                let w = glyph.width as f32;
                let h = glyph.height as f32;
                crate::ui::push_whole(
                    r,
                    lookups,
                    glyph,
                    [cx - w * 0.5 * s, cy - h * 0.5 * s, w * s, h * s],
                    white,
                );
            }
            if toolbar_button_disabled(
                i,
                self.edge_a_pinned,
                self.edge_b_pinned,
                self.is_fullscreen,
                self.map_enabled,
            ) {
                if let Some(cd) = lookups.ui_cd.as_ref() {
                    let w = cd.width as f32;
                    let h = cd.height as f32;
                    crate::ui::push_whole(
                        r,
                        lookups,
                        cd,
                        [cx - w * 0.5 * s, cy - h * 0.5 * s, w * s, h * s],
                        [1.0, 1.0, 1.0, 0.65],
                    );
                }
            }
        }
        // `:1270-1330`: the hovered button's tooltip (`Main.instance.MouseText`).
        let hover_text = toolbar_hover_text(
            self.hovered_mode,
            map_fullscreen,
            self.edge_a_pinned,
            self.edge_b_pinned,
            self.is_fullscreen,
            self.map_enabled,
        );
        if !hover_text.is_empty() {
            crate::ui::tooltip::draw_mouse_text_scaled(
                r,
                lookups,
                mouse,
                &hover_text,
                Vec2::new(info.screen_width as f32, info.screen_height as f32),
                pulse,
                s,
            );
        }
        // `Utils.DrawBorderStringBig(sb, Lang.inter[81].Value, new
        // Vector2((float)Main.screenWidth * 0.5f, 100f), Color.White, 1f,
        // 0.5f, 0.5f)` (`:1047`): the title centered on the logical screen.
        // A09-0346 / `Utils.cs:2682-2696`: the `(0.5, 0.5)` anchor subtracts
        // half the measured DeathText size, so the baseline anchor is
        // `(screenWidth * 0.5, 100)` vertically centred, not top-left at 100.
        let title = crate::lang::inter(81);
        let title_w = crate::ui::text::large_text_width(r, lookups, &title);
        let title_h = crate::ui::text::death_font_text_height(lookups, &title)
            .unwrap_or_else(|| crate::ui::text::death_line_height(lookups));
        let title_x = info.screen_width as f32 * 0.5 - title_w * 0.5;
        let title_y = 100.0 - title_h * 0.5;
        crate::ui::text::draw_border_string(
            r,
            lookups,
            crate::ui::text::BorderFont::Death,
            title_x * s,
            title_y * s,
            s,
            &BIG_RING,
            white,
            &title,
        );
    }

    /// `DrawCameraLock` (`CaptureInterface.cs:1049`, `:1587-1616`): the
    /// black fade at `CameraFrame / 5`, then the progress readout at frame 5.
    /// Kept out of [`Self::draw`] (a09-0226) so the caller draws the cursor
    /// between title (`:1047`) and this pass (`:1049`), as C# `Draw` does.
    pub(crate) fn draw_camera_lock(
        &self,
        r: &mut tr_render::SpriteRenderer,
        lookups: &crate::assets::Lookups,
        info: &CaptureWorldInfo,
        progress: f32,
        scale: f32,
    ) {
        let s = if scale > 0.0 { scale } else { 1.0 };
        let (fade, overlay_text) = self.camera_lock_overlay(progress);
        if fade > 0.0 {
            r.push_ui_rect(
                [0.0, 0.0],
                [info.screen_width as f32 * s, info.screen_height as f32 * s],
                [0.0, 0.0, 0.0, fade],
            );
        }
        if let Some((pct, alpha)) = overlay_text {
            let cx = info.screen_width as f32 * 0.5;
            let cy = info.screen_height as f32 * 0.5;
            let pct_w = crate::ui::text::death_font_width(lookups, &pct).unwrap_or(0.0);
            // A09-0348 / `CaptureInterface.cs:1609-1614`: both halves sit at
            // `screen / 2 + (0, -MeasureString(text).Y / 2)`, and the second
            // half is the literal `"/ 100%"` with no leading space.
            let pct_h = crate::ui::text::death_font_text_height(lookups, &pct)
                .unwrap_or_else(|| crate::ui::text::death_line_height(lookups));
            let rest = "/ 100%";
            let rest_h = crate::ui::text::death_font_text_height(lookups, rest)
                .unwrap_or_else(|| crate::ui::text::death_line_height(lookups));
            crate::ui::text::draw_border_string_faded(
                r,
                lookups,
                crate::ui::text::BorderFont::Death,
                (cx - pct_w) * s,
                (cy - pct_h * 0.5) * s,
                s,
                &crate::ui::text::BORDER_STRING_SHADOW,
                [1.0, 1.0, 1.0, alpha],
                &pct,
            );
            crate::ui::text::draw_border_string_faded(
                r,
                lookups,
                crate::ui::text::BorderFont::Death,
                cx * s,
                (cy - rest_h * 0.5) * s,
                s,
                &crate::ui::text::BORDER_STRING_SHADOW,
                [1.0, 1.0, 1.0, alpha],
                rest,
            );
        }
    }
}

impl CaptureRect {
    /// `Rectangle.Contains(Rectangle)` — full containment
    /// (`StartCamera`'s CameraSpaceEffects gate, `:1620`).
    pub(crate) fn contains_rect(&self, other: &CaptureRect) -> bool {
        self.x <= other.x
            && self.y <= other.y
            && other.x + other.width <= self.x + self.width
            && other.y + other.height <= self.y + self.height
    }
}

/// The side effects [`CaptureInterface::update`] reports — the sound cues
/// (`SoundEngine.PlaySound` ids mapped to the port's cue names) and the
/// toolbar action the App runs.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct CaptureUpdateEffects {
    pub cues: Vec<&'static str>,
    pub toolbar: Option<ToolbarAction>,
}

/// `UpdateButtons`' nine pressed-button effects
/// (`CaptureInterface.cs:1090-1149`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ToolbarAction {
    /// Button 0 — `QuickScreenshot` (`:1090-1093`).
    QuickScreenshot,
    /// Button 1 — the area capture (`:1094-1110`).
    CaptureArea,
    /// Buttons 2/3/6 — the mode pick + `ToggleCamera` (`:1111-1138`).
    SelectMode(i32),
    /// Button 4 — `ResetFocus` (`:1123-1127`).
    ResetFocus,
    /// Button 5 — the fullscreen-map toggle (`:1128-1132`).
    ToggleMapFullscreen,
    /// Button 7 — `Utils.OpenFolder(SavePath/Captures)` (`:1139-1143`).
    OpenFolder,
    /// Button 8 — close (`:1144-1149`).
    Close,
}

// --- CaptureCamera ----------------------------------------------------------

/// `CaptureCamera`'s constants (`CaptureCamera.cs:34-42`).
pub(crate) const CHUNK_SIZE: i32 = 128;
pub(crate) const FRAMEBUFFER_PIXEL_SIZE: i32 = 2048;
pub(crate) const INNER_CHUNK_SIZE: i32 = 126;
pub(crate) const MAX_IMAGE_SIZE: i32 = 4096;
pub(crate) const CAPTURE_DIRECTORY: &str = "Captures";

/// `CaptureCamera.CaptureChunk` (`CaptureCamera.cs:19-30`): the tile area
/// plus its scaled pixel rect in the output image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CaptureChunk {
    pub area: CaptureRect,
    pub scaled_area: CaptureRect,
}

/// The GPU seam (S1-G-13): `CaptureCamera.DrawTick`'s render half
/// (`CaptureCamera.cs:186-209`) — prepare the area, draw the chunk through
/// `Main.DrawCapture` into the 2048² framebuffer, downscale when
/// `UseScaling`, read the pixels back. The port's trait keeps the queue
/// machine pure; the wgpu implementation lands with the render-target
/// family. `render_chunk` returns the chunk's RGBA bytes (scaled size when
/// `use_scaling`, else the raw 16-px tile render cropped to the chunk).
pub(crate) trait CaptureRenderer {
    fn render_chunk(
        &mut self,
        chunk: &CaptureChunk,
        settings: &CaptureSettings,
        scaled_framebuffer_size: i32,
    ) -> Option<Vec<u8>>;

    /// S1-G-13 consumers: the no-scaling chunk save
    /// (`CaptureCamera.DrawTick`'s `SaveImage` arm, `CaptureCamera.cs:205-
    /// 209`) — the GPU renderer writes `Captures/<name>/<x>-<y>.png` from
    /// the raw framebuffer bytes. The default is a no-op (the stub renders
    /// nothing); `draw_tick` calls it only when `use_scaling` is false.
    ///
    /// The `chunk.scaled_area` handed here is anchored at the framebuffer
    /// origin (`0, 0`): C# passes only its `Width`/`Height` to
    /// `SaveImage(Texture2D, width, height, ...)` (`CaptureCamera.cs:208`),
    /// and that overload copies from the texture's own `(0, 0)` (`:330-341`)
    /// — `ScaledArea.Y/X` is the chunk's offset in the OUTPUT image (`:173`),
    /// never a crop origin in the 2048² framebuffer. `chunk.area` keeps the
    /// real tile rect (the `"<x>-<y>.png"` filename, `:208`).
    fn save_chunk(&mut self, _chunk: &CaptureChunk, _settings: &CaptureSettings, _rgba: &[u8]) {}
}

/// `CaptureCamera` (`CaptureCamera.cs:17-425`) — the capture entity: the
/// active settings, the chunk queue, the output buffer and the progress
/// counters. The render targets themselves are the S1-G-13 seam; the
/// queue/scaling/blit/finish machine is ported whole.
#[derive(Clone, Debug)]
pub(crate) struct CaptureCamera {
    /// `_activeSettings` (`:60`) — `Some` while capturing (`IsCapturing`).
    active_settings: Option<CaptureSettings>,
    /// `_renderQueue` (`:62`).
    render_queue: std::collections::VecDeque<CaptureChunk>,
    /// `_outputData` (`:68`) — the packed RGBA output image.
    output_data: Option<Vec<u8>>,
    /// `_outputImageSize` (`:70`).
    output_image_size: (i32, i32),
    /// `_scaledFrameData`'s width (`:153-154`: `floor(num * 2048)`).
    scaled_framebuffer_size: i32,
    /// `_tilesProcessed` (`:74`).
    tiles_processed: f32,
    /// `_totalTiles` (`:76`).
    total_tiles: f32,
    /// `_isDisposed` (`:58`).
    is_disposed: bool,
    /// The completed image handed to the App's save seam on the finish tick:
    /// C# `FinishCapture` saves `_outputData` inline and nulls it (`:373-391`),
    /// whereas the port's save runs right after `draw_tick` in the same tick
    /// (`app/capture_driver.rs`) — the buffer is parked here until
    /// [`CaptureCamera::take_output_image`] collects it.
    finished_output: Option<(Vec<u8>, i32, i32)>,
    /// `catch (OutOfMemoryException)` latch (`CaptureCamera.cs:126-133`):
    /// the fallible `_outputData` allocation failed and the camera already
    /// ran the `_renderQueue.Clear()` / `_outputData = null` / `FinishCapture`
    /// cleanup; the App drains this on the same tick to run
    /// `CaptureInterface.EndCamera()` (`:394`) and the
    /// `Error.CaptureOutOfMemory` NewText (`:132`).
    out_of_memory: bool,
}

impl Default for CaptureCamera {
    fn default() -> Self {
        CaptureCamera {
            active_settings: None,
            render_queue: std::collections::VecDeque::new(),
            output_data: None,
            output_image_size: (0, 0),
            scaled_framebuffer_size: 0,
            tiles_processed: 0.0,
            total_tiles: 0.0,
            is_disposed: false,
            finished_output: None,
            out_of_memory: false,
        }
    }
}

/// Fallible zeroed byte buffer — the `new byte[...]` allocations of `_Capture`
/// (`CaptureCamera.cs:152`, `:159`) whose failure the C# catches as
/// `OutOfMemoryException` (`:126-133`). `None` when the allocator refuses
/// (including a capacity overflow), instead of aborting the process.
pub(crate) fn alloc_zeroed(len: usize) -> Option<Vec<u8>> {
    let mut buf: Vec<u8> = Vec::new();
    buf.try_reserve_exact(len).ok()?;
    buf.resize(len, 0);
    Some(buf)
}

/// `Capture`'s error arms (`CaptureCamera.cs:110-134`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CaptureError {
    /// `Invariant.Assert(!_isDisposed)` (`:113`).
    Disposed,
    /// `InvalidOperationException` (`:114-117`).
    AlreadyCapturing,
}

impl CaptureCamera {
    /// `IsCapturing` (`CaptureCamera.cs:78-87`): `_activeSettings != null`.
    pub(crate) fn is_capturing(&self) -> bool {
        self.active_settings.is_some()
    }

    /// S1-G-13 consumers: the active capture's `OutputName`
    /// (`CaptureSettings.cs:12`) — the finished-image save path reads it
    /// before `FinishCapture` drops the settings (`CaptureCamera.cs:375`).
    pub(crate) fn active_settings_name(&self) -> Option<String> {
        self.active_settings.as_ref().map(|s| s.output_name.clone())
    }

    /// `Capture` + `_Capture` (`CaptureCamera.cs:110-176`): the disposed /
    /// already-active guards, the scaling math (`:139-155`), the output
    /// buffer allocation and the 126-stride chunk queue (`:161-175`).
    /// `Main.GlobalTimerPaused = true` (`:112`) has no write here; the App
    /// freezes the world update on `is_capturing` instead (frame.rs:661-663).
    pub(crate) fn capture(&mut self, settings: CaptureSettings) -> Result<(), CaptureError> {
        if self.is_disposed {
            return Err(CaptureError::Disposed);
        }
        if self.active_settings.is_some() {
            return Err(CaptureError::AlreadyCapturing);
        }
        // A previous finish's uncollected output (headless path) dies here.
        self.finished_output = None;
        self.out_of_memory = false;
        self.active_settings = Some(settings.clone());
        let area = settings.area;
        let mut num = 1.0f32;
        if settings.use_scaling {
            if area.width * 16 > MAX_IMAGE_SIZE {
                num = MAX_IMAGE_SIZE as f32 / (area.width * 16) as f32;
            }
            if area.height * 16 > MAX_IMAGE_SIZE {
                num = num.min(MAX_IMAGE_SIZE as f32 / (area.height * 16) as f32);
            }
            num = num.min(1.0);
            // `MathHelper.Clamp((int)(num * (area.Width * 16)), 1, 4096)`
            // (`:151`) — the (int) truncation first, then the clamp.
            let w = ((num * (area.width * 16) as f32) as i32).clamp(1, MAX_IMAGE_SIZE);
            let h = ((num * (area.height * 16) as f32) as i32).clamp(1, MAX_IMAGE_SIZE);
            self.output_image_size = (w, h);
            // `_outputData = new byte[4 * W * H]` (`:152`) — fallible so the
            // `catch (OutOfMemoryException)` cleanup (`:126-133`) runs.
            let Some(data) = alloc_zeroed(4 * w as usize * h as usize) else {
                self.fail_capture_out_of_memory();
                return Ok(());
            };
            self.output_data = Some(data);
            let num2 = (num * FRAMEBUFFER_PIXEL_SIZE as f32).floor() as i32;
            self.scaled_framebuffer_size = num2;
        } else {
            // `new byte[16777216]` (`:159`) — the 2048² RGBA scratch. Nothing
            // fills it in this arm (the per-chunk PNG save is the output), so
            // clear the SCALED capture's size fields: they used to survive into
            // this arm and made `output_image()` expose 16 MiB of zeros as a
            // finished image with a stale width/height (`capture_driver.rs`'s
            // `w > 0 && h > 0` guard then passed and wrote it).
            self.output_image_size = (0, 0);
            self.scaled_framebuffer_size = 0;
            let Some(data) = alloc_zeroed(16_777_216) else {
                self.fail_capture_out_of_memory();
                return Ok(());
            };
            self.output_data = Some(data);
        }
        self.tiles_processed = 0.0;
        self.total_tiles = (area.width * area.height) as f32;
        // The chunk grid (`:163-175`): 126-stride, 128-cap chunks.
        let mut i = area.x;
        while i < area.x + area.width {
            let mut j = area.y;
            while j < area.y + area.height {
                let num3 = CHUNK_SIZE.min(area.x + area.width - i);
                let num4 = CHUNK_SIZE.min(area.y + area.height - j);
                let width = (num * (num3 * 16) as f32).floor() as i32;
                let height = (num * (num4 * 16) as f32).floor() as i32;
                let x = (num * ((i - area.x) * 16) as f32).floor() as i32;
                let y = (num * ((j - area.y) * 16) as f32).floor() as i32;
                self.render_queue.push_back(CaptureChunk {
                    area: CaptureRect::new(i, j, num3, num4),
                    scaled_area: CaptureRect::new(x, y, width, height),
                });
                j += INNER_CHUNK_SIZE;
            }
            i += INNER_CHUNK_SIZE;
        }
        Ok(())
    }

    /// `catch (OutOfMemoryException)` (`CaptureCamera.cs:126-133`):
    /// `_renderQueue.Clear()`, `_outputData = null`, then `FinishCapture()`
    /// (`:391-400`: `_outputData = null`, `GlobalTimerPaused = false`,
    /// `EndCamera()`, `_activeSettings = null`). The `EndCamera`/NewText half
    /// belongs to the App (which owns the interface) — the latch is drained
    /// by [`CaptureCamera::take_out_of_memory`] on the same tick. C# `Capture`
    /// returns void and swallows the exception, so this returns no error.
    fn fail_capture_out_of_memory(&mut self) {
        self.render_queue.clear();
        self.output_data = None;
        self.output_image_size = (0, 0);
        self.scaled_framebuffer_size = 0;
        self.tiles_processed = 0.0;
        self.total_tiles = 0.0;
        self.active_settings = None;
        self.finished_output = None;
        self.out_of_memory = true;
    }

    /// Drains the `OutOfMemoryException` latch (`:126-133`): `true` when the
    /// last `capture` ran the OOM cleanup, so the App runs `EndCamera`
    /// (`:394`) and `Main.NewText(Error.CaptureOutOfMemory)` (`:132`).
    pub(crate) fn take_out_of_memory(&mut self) -> bool {
        std::mem::take(&mut self.out_of_memory)
    }

    /// `DrawTick` (`CaptureCamera.cs:178-217`): dequeue one chunk, render
    /// it through the [`CaptureRenderer`] seam, blit the scaled bytes into
    /// the output (or hand the raw chunk to the renderer's save path),
    /// advance the tile counter; when the queue drains, `FinishCapture` runs
    /// in the SAME tick (`:212-215` → `:373-401`). Returns the finish flag;
    /// `CaptureManager::draw_tick` then runs `CaptureInterface.EndCamera`
    /// (`:394`) on that tick (CameraLock clears and the fade-out starts here,
    /// matching C#). The completed output is parked in `finished_output` for
    /// the App's save seam (`take_output_image`), which runs right after this
    /// call on the same tick.
    pub(crate) fn draw_tick(&mut self, renderer: &mut dyn CaptureRenderer) -> bool {
        if self.active_settings.is_none() {
            return false;
        }
        if let Some(chunk) = self.render_queue.pop_front() {
            let settings = self.active_settings.clone().expect("active above");
            if let Some(bytes) =
                renderer.render_chunk(&chunk, &settings, self.scaled_framebuffer_size)
            {
                if settings.use_scaling {
                    // `DrawBytesToBuffer` (`:203`, `:238-272`).
                    if let Some(out) = self.output_data.as_mut() {
                        draw_bytes_to_buffer(
                            &bytes,
                            out,
                            self.scaled_framebuffer_size,
                            self.output_image_size.0,
                            &chunk.scaled_area,
                        );
                    }
                }
                // The no-scaling arm saves the chunk PNG directly
                // (`:205-209`) — the renderer's save path owns it (the
                // bytes are the cropped chunk; the seam's GPU impl writes
                // `Captures/<name>/<x>-<y>.png`). The chunk rendered at the
                // framebuffer origin (`render_chunk` sets
                // `screenPosition = area * 16`, `CaptureCamera.cs:193`), and
                // C# copies from the texture's `(0, 0)` using only
                // `ScaledArea.Width/Height` (`:208` + `:330-341`), so hand
                // the save path an origin-anchored rect — `scaled_area.x/y`
                // is the chunk's offset in the OUTPUT image (`:173`), which
                // would crop past the 2048-px framebuffer for the 2nd/3rd
                // chunk column.
                if !settings.use_scaling {
                    let origin_chunk = CaptureChunk {
                        area: chunk.area,
                        scaled_area: CaptureRect::new(
                            0,
                            0,
                            chunk.scaled_area.width,
                            chunk.scaled_area.height,
                        ),
                    };
                    renderer.save_chunk(&origin_chunk, &settings, &bytes);
                }
            }
            self.tiles_processed += (chunk.area.width * chunk.area.height) as f32;
        }
        if self.render_queue.is_empty() {
            // `if (_renderQueue.Count == 0) FinishCapture();` (`:212-215`) —
            // same tick as the last chunk's blit.
            self.finish_capture();
            return true;
        }
        false
    }

    /// `GetProgress` (`CaptureCamera.cs:274-277`): processed / total tiles.
    pub(crate) fn get_progress(&self) -> f32 {
        self.tiles_processed / self.total_tiles
    }

    /// `FinishCapture` (`CaptureCamera.cs:373-401`) — the PNG write (with its
    /// bounded retry, `:377-389`) is the App seam's (`capture_driver.rs`):
    /// the scaled output buffer is parked for the App's save seam
    /// (`take_output_image`), the camera output drops and the settings clear
    /// (so `IsCapturing` clears on this tick, C# `:400`).
    /// `CaptureManager::draw_tick` runs `CaptureInterface.EndCamera`
    /// (`:394`) on the same tick.
    pub(crate) fn finish_capture(&mut self) {
        if self.output_image_size.0 > 0 && self.output_image_size.1 > 0 {
            let (w, h) = self.output_image_size;
            self.finished_output = self
                .output_data
                .take()
                .map(|d| (d, w, h));
        }
        self.output_data = None;
        self.active_settings = None;
    }

    /// Takes the completed output image parked by `finish_capture`
    /// (`Captures/<OutputName>.png`, `:375`). `None` when the capture was
    /// not scaled (no-scaling saves per chunk, `output_image_size` is
    /// (0, 0)) or no capture has finished since the last take.
    pub(crate) fn take_output_image(&mut self) -> Option<(Vec<u8>, i32, i32)> {
        self.finished_output.take()
    }

    /// The finished output image (read-only view of `finished_output`).
    pub(crate) fn output_image(&self) -> Option<(&[u8], i32, i32)> {
        self.finished_output
            .as_ref()
            .map(|(d, w, h)| (d.as_slice(), *w, *h))
    }

    /// `Dispose` (`CaptureCamera.cs:400-424`): the one-shot disposed latch.
    pub(crate) fn dispose(&mut self) {
        if self.is_disposed {
            return;
        }
        self.is_disposed = true;
    }
}

/// `DrawBytesToBuffer` (`CaptureCamera.cs:238-272`), the FNA arm
/// (`Program.IsXna` false — the port keeps RGBA order, no BGRA swap):
/// the chunk's image sits at the source framebuffer origin (`ptr3 = ptr2`,
/// `:244`), so the source index is chunk-local with the framebuffer stride,
/// while the destination is offset by `area` (`ptr4 = ptr + (... area.X << 2)`,
/// `:245`). Row-stride aware.
pub(crate) fn draw_bytes_to_buffer(
    source: &[u8],
    destination: &mut [u8],
    source_width: i32,
    destination_width: i32,
    area: &CaptureRect,
) {
    let sw = source_width as usize;
    let dw = destination_width as usize;
    for i in 0..area.height as usize {
        for j in 0..area.width as usize {
            let src = (i * sw + j) * 4;
            let dst = ((area.y as usize + i) * dw + (area.x as usize + j)) * 4;
            if src + 4 <= source.len() && dst + 4 <= destination.len() {
                destination[dst..dst + 4].copy_from_slice(&source[src..src + 4]);
            }
        }
    }
}

// --- CaptureManager ---------------------------------------------------------

/// `CaptureManager` (`CaptureManager.cs:8-114`) — the facade over the
/// interface + camera. The C# `Instance` static is the App's one owned
/// value; `Main.dedServ` is always false in the port (no dedicated server
/// render path), so the camera always exists.
#[derive(Clone, Debug, Default)]
pub(crate) struct CaptureManager {
    pub interface: CaptureInterface,
    pub camera: CaptureCamera,
    /// `Main.CaptureModeDisabled` (`Main.cs:293`) — the ctor's
    /// render-target allocation failure sets it (`CaptureCamera.cs:104`);
    /// the port starts false (the targets are the S1-G-13 seam).
    pub capture_mode_disabled: bool,
}

impl CaptureManager {
    /// `IsCapturing` (`CaptureManager.cs:16-27`): the camera's active flag
    /// (dedServ false in the port).
    pub(crate) fn is_capturing(&self) -> bool {
        self.camera.is_capturing()
    }

    /// `Active`'s setter (`CaptureManager.cs:29-42`): the
    /// CaptureModeDisabled gate + the change edge → `ToggleCamera`.
    /// Returns the sound cue the toggle fired.
    pub(crate) fn set_active(&mut self, value: bool) -> Option<&'static str> {
        if !self.capture_mode_disabled && self.interface.active != value {
            self.interface.toggle_camera(value)
        } else {
            None
        }
    }

    /// `UsingMap` (`CaptureManager.cs:44-54`): false while inactive, else
    /// the interface's answer.
    pub(crate) fn using_map(&self) -> bool {
        if !self.interface.active {
            return false;
        }
        self.interface.using_map()
    }

    /// `Scrolling` (`CaptureManager.cs:65-68`).
    pub(crate) fn scrolling(&mut self, scroll_wheel_delta: i32) -> bool {
        self.interface.scrolling(scroll_wheel_delta)
    }

    /// `Update` (`CaptureManager.cs:70-73`).
    pub(crate) fn update(
        &mut self,
        context: SelectionContext,
        input: &CaptureInput,
        info: &CaptureWorldInfo,
    ) -> CaptureUpdateEffects {
        self.interface.update(context, input, info)
    }

    /// `GetProgress` (`CaptureManager.cs:80-83`).
    pub(crate) fn get_progress(&self) -> f32 {
        self.camera.get_progress()
    }

    /// `Capture()` (`CaptureManager.cs:85-92`): the debug default —
    /// area (2660, 100, 1000, 1000), UseScaling false.
    pub(crate) fn capture_default(&mut self) -> Result<(), CaptureError> {
        self.capture(CaptureSettings {
            area: CaptureRect::new(2660, 100, 1000, 1000),
            use_scaling: false,
            ..CaptureSettings::now()
        })
    }

    /// `Capture(settings)` (`CaptureManager.cs:94-97`).
    pub(crate) fn capture(&mut self, settings: CaptureSettings) -> Result<(), CaptureError> {
        self.camera.capture(settings)
    }

    /// `DrawTick` (`CaptureManager.cs:99-103`): the countdown first (its
    /// frame-4 arm starts the capture through `Capture`), then the
    /// camera's queue drain. Returns `(start_settings, finished)`; the App
    /// discards `start_settings` (its `is_capturing` freeze is the pause),
    /// and the finish's `EndCamera` runs here, leaving only the unpause to
    /// the App.
    pub(crate) fn draw_tick(
        &mut self,
        renderer: &mut dyn CaptureRenderer,
    ) -> (Option<CaptureSettings>, bool) {
        let start = self.interface.update_camera_countdown();
        if let Some(settings) = start.clone() {
            // `CaptureManager.Instance.Capture(CameraSettings)` (`:1537`).
            // C# throws `InvalidOperationException` on a second start
            // (`CaptureCamera.cs:114-117`); this frame path has no error
            // channel, so keep the active capture and report the rejection in
            // release builds too instead of only debug_assert!.
            if let Err(err) = self.camera.capture(settings) {
                debug_assert!(
                    false,
                    "capture start rejected ({err:?}); C# throws InvalidOperationException"
                );
                eprintln!(
                    "capture start rejected ({err:?}); C# would throw InvalidOperationException"
                );
            }
        }
        let finished = self.camera.draw_tick(renderer);
        if finished {
            // `FinishCapture`'s `CaptureInterface.EndCamera()` (`:394`).
            self.interface.end_camera();
        }
        (start, finished)
    }

    /// `Dispose` (`CaptureManager.cs:105-108`).
    pub(crate) fn dispose(&mut self) {
        self.camera.dispose();
    }
}

/// The marked-area colour as a renderer tint — the packed ABGR unpack.
pub(crate) fn packed_to_tint(packed: u32) -> [f32; 4] {
    color::tint([
        (packed & 0xFF) as u8,
        ((packed >> 8) & 0xFF) as u8,
        ((packed >> 16) & 0xFF) as u8,
        ((packed >> 24) & 0xFF) as u8,
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info() -> CaptureWorldInfo {
        CaptureWorldInfo {
            max_tiles_x: 4200,
            max_tiles_y: 1200,
            screen_width: 1600,
            screen_height: 900,
            screen_position_x: 16000.0,
            screen_position_y: 4000.0,
            map_pos: [100.0, 100.0],
            map_scale: 2.0,
        }
    }

    // --- CaptureBiome -------------------------------------------------------

    /// `GetCaptureBiome`'s explicit arms (`CaptureBiome.cs:110-135`).
    #[test]
    fn s1_e_17_biome_choice_arms_match_the_styles_table() {
        let pick = |choice| CaptureBiome::get_capture_biome(choice, 0, 0, 0.0, [0; 3]);
        assert_eq!(pick(2), CaptureBiome::CORRUPTION);
        assert_eq!(pick(3), CaptureBiome::JUNGLE);
        assert_eq!(pick(4), CaptureBiome::HALLOW);
        assert_eq!(pick(5), CaptureBiome::SNOW);
        assert_eq!(pick(6), CaptureBiome::DESERT);
        assert_eq!(pick(7), CaptureBiome::DIRT_LAYER);
        assert_eq!(pick(8), CaptureBiome::ROCK_LAYER);
        assert_eq!(pick(9), CaptureBiome::CRIMSON);
        assert_eq!(pick(10), CaptureBiome::UNDERGROUND_DESERT);
        assert_eq!(pick(11), CaptureBiome::OCEAN);
        assert_eq!(pick(12), CaptureBiome::MUSHROOM);
        // The Styles constants themselves (`CaptureBiome.cs:24-54`).
        assert_eq!(CaptureBiome::CORRUPTION.background_index, 1);
        assert_eq!(CaptureBiome::CORRUPTION.water_style, 2);
        assert_eq!(CaptureBiome::CORRUPTION.tile_color, TileColorStyle::Corrupt);
        assert_eq!(CaptureBiome::MUSHROOM.background_index, 9);
        assert_eq!(CaptureBiome::MUSHROOM.water_style, 7);
        assert_eq!(CaptureBiome::MUSHROOM.tile_color, TileColorStyle::Mushroom);
    }

    /// The automated fall-through (`CaptureBiome.cs:137-149`): location
    /// first, then water, then the treeX purity split.
    #[test]
    fn s1_e_17_automated_biome_falls_through_location_water_purity() {
        // Location wins: bg 3 -> Jungle regardless of water.
        assert_eq!(
            CaptureBiome::get_capture_biome(-1, 3, 5, 0.0, [0; 3]),
            CaptureBiome::JUNGLE
        );
        // The desert-variant group 2/5/13/14 (`:181-185`).
        for bg in [2, 5, 13, 14] {
            assert_eq!(
                CaptureBiome::get_capture_biome(-1, bg, 0, 0.0, [0; 3]),
                CaptureBiome::DESERT
            );
        }
        // No location match (bg 99): water 5 -> Snow.
        assert_eq!(
            CaptureBiome::get_capture_biome(-1, 99, 5, 0.0, [0; 3]),
            CaptureBiome::SNOW
        );
        // Water 0/1/11 have no table slot -> purity; treeX splits it.
        let tree_x = [100, 200, 300];
        assert_eq!(
            CaptureBiome::get_capture_biome(-1, 99, 0, 50.0 * 16.0, tree_x),
            CaptureBiome::PURITY
        );
        assert_eq!(
            CaptureBiome::get_capture_biome(-1, 99, 0, 150.0 * 16.0, tree_x),
            CaptureBiome::PURITY2
        );
        assert_eq!(
            CaptureBiome::get_capture_biome(-1, 99, 0, 250.0 * 16.0, tree_x),
            CaptureBiome::PURITY3
        );
        assert_eq!(
            CaptureBiome::get_capture_biome(-1, 99, 0, 350.0 * 16.0, tree_x),
            CaptureBiome::PURITY4
        );
        // Choice 1 (Purity) runs the same treeX split (`:112-113`).
        assert_eq!(
            CaptureBiome::get_capture_biome(1, 3, 5, 150.0 * 16.0, tree_x),
            CaptureBiome::PURITY2
        );
    }

    // --- the interface state machine ----------------------------------------

    /// `ToggleCamera` (`CaptureInterface.cs:1054-1074`): the sound edge,
    /// the JustActivated latch, the CameraLock gate.
    #[test]
    fn s1_e_17_toggle_camera_edges_and_latches() {
        let mut i = CaptureInterface::default();
        assert_eq!(i.toggle_camera(true), Some("Menu_Open")); // sound 10
        assert!(i.active);
        assert!(i.just_activated);
        // No edge on a repeat.
        assert_eq!(i.toggle_camera(true), None);
        assert_eq!(i.toggle_camera(false), Some("Menu_Close")); // sound 11
        assert!(!i.active);
        // CameraLock blocks the toggle entirely.
        i.camera_lock = true;
        assert_eq!(i.toggle_camera(true), None);
        assert!(!i.active);
    }

    /// `Update`'s F4 toggle edge (`:997-1002`): the held-key gate, the
    /// mouse-item gate, the dead/ghost gates.
    #[test]
    fn s1_e_17_f4_toggle_respects_the_gates() {
        let mut i = CaptureInterface::default();
        let mut input = CaptureInput {
            toggle_camera_mode: true,
            mouse_item_empty: true,
            ..Default::default()
        };
        let effects = i.update(SelectionContext::World, &input, &info());
        assert!(i.active);
        assert_eq!(effects.cues, vec!["Menu_Open"]);
        // Held: no re-toggle.
        let effects = i.update(SelectionContext::World, &input, &info());
        assert!(i.active);
        assert!(effects.cues.is_empty());
        // Release + re-press toggles off.
        input.toggle_camera_mode = false;
        i.update(SelectionContext::World, &input, &info());
        input.toggle_camera_mode = true;
        i.update(SelectionContext::World, &input, &info());
        assert!(!i.active);
        // A held item blocks activation (but not deactivation).
        input.mouse_item_empty = false;
        input.toggle_camera_mode = false;
        i.update(SelectionContext::World, &input, &info());
        input.toggle_camera_mode = true;
        i.update(SelectionContext::World, &input, &info());
        assert!(!i.active, "the held item blocked the toggle");
        // ... but deactivation with a held item is allowed (`|| Active`).
        input.mouse_item_empty = true;
        input.toggle_camera_mode = false;
        i.update(SelectionContext::World, &input, &info());
        input.toggle_camera_mode = true;
        i.update(SelectionContext::World, &input, &info());
        assert!(i.active, "activated with an empty hand");
        input.mouse_item_empty = false;
        input.toggle_camera_mode = false;
        i.update(SelectionContext::World, &input, &info());
        input.toggle_camera_mode = true;
        i.update(SelectionContext::World, &input, &info());
        assert!(!i.active, "the held item did not block deactivation");
        // Dead player blocks too.
        input.mouse_item_empty = true;
        input.player_dead = true;
        input.toggle_camera_mode = false;
        i.update(SelectionContext::World, &input, &info());
        input.toggle_camera_mode = true;
        i.update(SelectionContext::World, &input, &info());
        assert!(!i.active);
        // Ghost player blocks both directions (`!ghost`, `:998`).
        input.player_dead = false;
        input.player_ghost = true;
        input.toggle_camera_mode = false;
        i.update(SelectionContext::World, &input, &info());
        input.toggle_camera_mode = true;
        i.update(SelectionContext::World, &input, &info());
        assert!(!i.active, "the ghost gate blocked activation");
        input.player_ghost = false;
        input.toggle_camera_mode = false;
        i.update(SelectionContext::World, &input, &info());
        input.toggle_camera_mode = true;
        i.update(SelectionContext::World, &input, &info());
        assert!(i.active, "a live player activates again");
        input.player_ghost = true;
        input.toggle_camera_mode = false;
        i.update(SelectionContext::World, &input, &info());
        input.toggle_camera_mode = true;
        i.update(SelectionContext::World, &input, &info());
        assert!(i.active, "the ghost gate blocked deactivation");
    }

    /// `EdgePlacement` (`:97-131`): left pins A, right pins B at the
    /// MouseWorld tile; the fluff-40 clamp rides after.
    #[test]
    fn s1_e_17_edge_selection_pins_and_clamps() {
        let mut i = CaptureInterface::default();
        i.active = true;
        i.selected_mode = 0;
        let mut input = CaptureInput {
            mouse_left: true,
            mouse_world_x: 100.0 * 16.0,
            mouse_world_y: 200.0 * 16.0,
            ..Default::default()
        };
        i.update(SelectionContext::World, &input, &info());
        assert!(i.edge_a_pinned);
        assert_eq!(i.edge_a, (100, 200));
        assert!(!i.edge_b_pinned);
        input.mouse_left = false;
        input.mouse_right = true;
        input.mouse_world_x = 300.0 * 16.0;
        input.mouse_world_y = 400.0 * 16.0;
        i.update(SelectionContext::World, &input, &info());
        assert!(i.edge_b_pinned);
        assert_eq!(i.edge_b, (300, 400));
        // The clamp: beyond the world edge snaps to maxTiles-1-40.
        input.mouse_world_x = 5000.0 * 16.0;
        input.mouse_world_y = 5000.0 * 16.0;
        i.update(SelectionContext::World, &input, &info());
        assert_eq!(i.edge_b, (4200 - 1 - 40, 1200 - 1 - 40));
        // Below the fluff snaps to 40.
        input.mouse_world_x = 0.0;
        input.mouse_world_y = 0.0;
        i.update(SelectionContext::World, &input, &info());
        assert_eq!(i.edge_b, (40, 40));
    }

    /// `GetArea` (`:980-987`) and `ResetFocus` (`:1530-1536`).
    #[test]
    fn s1_e_17_get_area_and_reset_focus() {
        let mut i = CaptureInterface::default();
        i.edge_a = (300, 400);
        i.edge_b = (100, 200);
        assert_eq!(i.get_area(), CaptureRect::new(100, 200, 201, 201));
        i.reset_focus();
        assert!(!i.edge_a_pinned);
        assert!(!i.edge_b_pinned);
        assert_eq!(i.edge_a, (-1, -1));
        assert_eq!(i.edge_b, (-1, -1));
    }

    /// `Scrolling` (`:1538-1560`): the /120 %30 wrap, the ±2 fold, the
    /// change edge.
    #[test]
    fn s1_e_17_scrolling_cycles_the_three_modes() {
        let mut i = CaptureInterface::default();
        i.selected_mode = 0;
        // One notch down: 0 - 1 = -1 -> +2 = 1.
        assert!(i.scrolling(120));
        assert_eq!(i.selected_mode, 1);
        // One notch up: num = -1 % 30 = -1 -> +30 = 29; 1 - 29 = -28 ->
        // the +2 fold walks it to 0 (the C#'s while loop, `:1548-1555`).
        assert!(i.scrolling(-120));
        assert_eq!(i.selected_mode, 0);
        // Another up: 0 - 29 = -29 -> +2 fold -> 1.
        assert!(i.scrolling(-120));
        assert_eq!(i.selected_mode, 1);
        // A zero delta is no change.
        assert!(!i.scrolling(0));
        assert_eq!(i.selected_mode, 1);
    }

    /// `ModeChangeSettings` (`:815-842`, `:703-732`): the panel hover, the
    /// button rows, the toggles and the reset row.
    #[test]
    fn s1_e_17_settings_panel_buttons_toggle_and_reset() {
        let mut i = CaptureInterface::default();
        i.active = true;
        i.selected_mode = 2;
        let rect = i.settings_panel_rect();
        assert_eq!(rect, CaptureRect::new(115, 80, 224, 170));
        // Row 0 (PackImage) at (rect.X+20, rect.Y+20), 16 px tall.
        let mut input = CaptureInput {
            mouse_x: (rect.x + 30) as f32,
            mouse_y: (rect.y + 25) as f32,
            mouse_left: true,
            mouse_left_release: true,
            ..Default::default()
        };
        let effects = i.update(SelectionContext::World, &input, &info());
        assert_eq!(effects.cues, vec!["Menu_Tick"]); // sound 12
        assert!(!i.settings.pack_image);
        assert!(i.change_settings.in_ui);
        // Rows 1/2 (IncludeEntities OFF, TransparentBackground ON) — the
        // toggle arms the reset row hides (a12-s37-4).
        input.mouse_y = (rect.y + 20 + 20 + 5) as f32;
        i.update(SelectionContext::World, &input, &info());
        assert!(!i.settings.include_entities, "row 1 toggles entities off");
        input.mouse_y = (rect.y + 20 + 2 * 20 + 5) as f32;
        i.update(SelectionContext::World, &input, &info());
        assert!(
            i.settings.transparent_background,
            "row 2 turns the transparent background on"
        );
        // Row 6 (reset) at y + 20 + 6*20. Seed the biome choice so the
        // reset's `Settings.BiomeChoiceIndex = -1` (`CaptureInterface.cs:724`)
        // is actually exercised.
        i.settings.biome_choice_index = 3;
        input.mouse_y = (rect.y + 20 + 120 + 5) as f32;
        i.update(SelectionContext::World, &input, &info());
        assert!(i.settings.pack_image);
        assert!(i.settings.include_entities);
        assert!(!i.settings.transparent_background);
        assert_eq!(i.settings.biome_choice_index, -1);
        // Rows 3/4/5 are no-ops (`:701-704`).
        input.mouse_y = (rect.y + 20 + 3 * 20 + 5) as f32;
        let effects = i.update(SelectionContext::World, &input, &info());
        assert!(effects.cues.is_empty());
    }

    /// `UpdateButtons` (`:1076-1153`): the toolbar geometry + the pressed
    /// actions; the mode-select rows re-toggle the camera.
    #[test]
    fn s1_e_17_toolbar_buttons_route_their_actions() {
        let mut i = CaptureInterface::default();
        i.active = true;
        // Button 1 needs both edges pinned.
        let mut input = CaptureInput {
            mouse_x: 24.0 + 46.0 + 10.0,
            mouse_y: 30.0,
            mouse_left: true,
            mouse_left_release: true,
            ..Default::default()
        };
        let effects = i.update(SelectionContext::World, &input, &info());
        assert_eq!(effects.toolbar, None, "unpinned edges: no capture");
        i.edge_a_pinned = true;
        i.edge_b_pinned = true;
        let effects = i.update(SelectionContext::World, &input, &info());
        assert_eq!(effects.toolbar, Some(ToolbarAction::CaptureArea));
        // Button 8 closes.
        input.mouse_x = 24.0 + 46.0 * 8.0 + 10.0;
        let effects = i.update(SelectionContext::World, &input, &info());
        assert_eq!(effects.toolbar, Some(ToolbarAction::Close));
        // Button 7 is fullscreen-gated.
        input.mouse_x = 24.0 + 46.0 * 7.0 + 10.0;
        input.is_fullscreen = true;
        let effects = i.update(SelectionContext::World, &input, &info());
        assert_eq!(effects.toolbar, None);
        input.is_fullscreen = false;
        let effects = i.update(SelectionContext::World, &input, &info());
        assert_eq!(effects.toolbar, Some(ToolbarAction::OpenFolder));
        // Button 0: the quick screenshot (a12-s37-3).
        input.mouse_x = 24.0 + 10.0;
        let effects = i.update(SelectionContext::World, &input, &info());
        assert_eq!(effects.toolbar, Some(ToolbarAction::QuickScreenshot));
        // Button 3: switch to mode 1 (mode 0 makes button 2 a no-op).
        input.mouse_x = 24.0 + 46.0 * 3.0 + 10.0;
        let effects = i.update(SelectionContext::World, &input, &info());
        assert_eq!(effects.toolbar, Some(ToolbarAction::SelectMode(1)));
        i.selected_mode = 1; // the App applies the reported action
        // Button 2 now selects mode 0.
        input.mouse_x = 24.0 + 46.0 * 2.0 + 10.0;
        let effects = i.update(SelectionContext::World, &input, &info());
        assert_eq!(effects.toolbar, Some(ToolbarAction::SelectMode(0)));
        i.selected_mode = 0;
        // Button 4: reset the focus.
        input.mouse_x = 24.0 + 46.0 * 4.0 + 10.0;
        let effects = i.update(SelectionContext::World, &input, &info());
        assert_eq!(effects.toolbar, Some(ToolbarAction::ResetFocus));
        // Button 5 is map-gated.
        input.mouse_x = 24.0 + 46.0 * 5.0 + 10.0;
        let effects = i.update(SelectionContext::World, &input, &info());
        assert_eq!(effects.toolbar, None);
        input.map_enabled = true;
        let effects = i.update(SelectionContext::World, &input, &info());
        assert_eq!(effects.toolbar, Some(ToolbarAction::ToggleMapFullscreen));
        // Button 6: mode 2.
        input.mouse_x = 24.0 + 46.0 * 6.0 + 10.0;
        let effects = i.update(SelectionContext::World, &input, &info());
        assert_eq!(effects.toolbar, Some(ToolbarAction::SelectMode(2)));
        i.selected_mode = 2;
        // Outside the toolbar: no hover.
        input.mouse_x = 1000.0;
        let effects = i.update(SelectionContext::World, &input, &info());
        assert_eq!(effects.toolbar, None);
        assert_eq!(i.hovered_mode, -1);
    }

    /// `UsingMap` (`:1521-1528`) per mode + the CameraLock override.
    #[test]
    fn s1_e_17_using_map_follows_the_mode() {
        let mut i = CaptureInterface::default();
        i.selected_mode = 0;
        assert!(i.using_map());
        i.selected_mode = 1;
        assert!(!i.using_map());
        i.drag_bounds.caught_edge = 0;
        assert!(i.using_map());
        i.selected_mode = 2;
        i.drag_bounds.caught_edge = -1;
        assert!(!i.using_map());
        i.change_settings.in_ui = true;
        assert!(i.using_map());
        i.camera_lock = true;
        i.change_settings.in_ui = false;
        assert!(i.using_map(), "CameraLock forces true");
    }

    /// `ModeDragBounds` (`:379-560`): the initial pin, the edge hover
    /// catch and the drag move.
    #[test]
    fn s1_e_17_drag_bounds_pins_catches_and_drags() {
        let mut i = CaptureInterface::default();
        i.active = true;
        i.selected_mode = 1;
        let inf = info();
        // First press pins both edges at the screen+mouse tile.
        let mut input = CaptureInput {
            mouse_x: 100.0,
            mouse_y: 100.0,
            mouse_zoom_x: 100.0,
            mouse_zoom_y: 100.0,
            mouse_left: true,
            // The drag machine reads MouseWorld for the move; the pin
            // itself uses screenPosition + mouse (`:399`).
            mouse_world_x: inf.screen_position_x + 100.0,
            mouse_world_y: inf.screen_position_y + 100.0,
            ..Default::default()
        };
        i.update(SelectionContext::World, &input, &inf);
        assert!(i.edge_a_pinned && i.edge_b_pinned);
        let tile = (
            ((inf.screen_position_x + 100.0) / 16.0) as i32,
            ((inf.screen_position_y + 100.0) / 16.0) as i32,
        );
        assert_eq!(i.edge_a, tile);
        assert_eq!(i.edge_b, tile);
        assert_eq!(i.drag_bounds.current_aim, 3);
        assert_eq!(i.drag_bounds.caught_edge, 1);
        // Spread the edges so the marked area has a real on-screen rect
        // (the screen covers tiles x 1000..1100, y 250..306).
        i.edge_a = (1010, 260);
        i.edge_b = (1090, 300);
        // Release: the aim clears, the hover catches an edge. The top
        // edge strip sits at screen y = 260*16 - 4000 - 2 = 158.
        input.mouse_left = false;
        input.mouse_zoom_x = (1050 * 16 - inf.screen_position_x as i32) as f32;
        input.mouse_zoom_y = (260 * 16 - inf.screen_position_y as i32 - 2) as f32;
        i.update(SelectionContext::World, &input, &inf);
        assert_eq!(i.drag_bounds.current_aim, 0, "the top edge caught");
        // A.Y < B.Y -> caughtEdge = num6 = 0 (normal gravity): edge A moves.
        assert_eq!(i.drag_bounds.caught_edge, 0);
        // Press + drag: the caught edge follows the MouseWorld tile Y.
        input.mouse_left = true;
        input.mouse_world_x = 1050.0 * 16.0;
        input.mouse_world_y = 280.0 * 16.0;
        i.update(SelectionContext::World, &input, &inf);
        assert!(i.drag_bounds.dragging);
        assert_eq!(i.edge_a.1, 280);
        assert_eq!(i.edge_b.1, 300, "the other edge stayed");
    }

    // --- the camera countdown + capture lifecycle ----------------------------

    /// `UpdateCameraCountdown` (`:1562-1585`): the frame-4 capture start,
    /// the 0..5 clamp, the wait counter at 5.
    #[test]
    fn s1_e_17_camera_countdown_starts_at_frame_four() {
        let mut i = CaptureInterface::default();
        let settings = CaptureSettings::default();
        i.start_camera(settings.clone(), CaptureRect::new(0, 0, 100, 100));
        assert!(i.camera_lock);
        assert_eq!(i.camera_waiting, 0.0);
        // `StartCamera` stamped CameraSpaceEffects (`:1620`) — the parked
        // settings carry it.
        let parked = i.camera_settings.clone().unwrap();
        // Frames 0->1->2->3->4: the start fires exactly at the 4->5 tick.
        for frame in 1..=4 {
            assert_eq!(i.update_camera_countdown(), None);
            assert_eq!(i.camera_frame, frame as f32);
        }
        assert_eq!(i.update_camera_countdown(), Some(parked));
        assert_eq!(i.camera_frame, 5.0);
        // The wait counter runs at frame 5, clamped at 60.
        for _ in 0..70 {
            i.update_camera_countdown();
        }
        assert_eq!(i.camera_waiting, 60.0);
        // Unlock: the frame counts back down to 0.
        i.end_camera();
        for _ in 0..10 {
            i.update_camera_countdown();
        }
        assert_eq!(i.camera_frame, 0.0);
    }

    /// `StartCamera`'s CameraSpaceEffects containment (`:1620`) and
    /// `FullScreenArea`'s ceil/floor tile rect (`:1155-1174`).
    #[test]
    fn s1_e_17_start_camera_sets_the_space_effects_flag() {
        let mut i = CaptureInterface::default();
        let full = CaptureInterface::full_screen_area((16000.0, 4000.0), (1600.0, 900.0));
        // ceil(1000)=1000, ceil(250)=250, floor(1100)=1100, floor(306.25)=306.
        assert_eq!(full, CaptureRect::new(1000, 250, 100, 56));
        let inside = CaptureSettings { area: CaptureRect::new(1010, 260, 10, 10), ..Default::default() };
        i.start_camera(inside, full);
        assert!(i.camera_settings.as_ref().unwrap().camera_space_effects);
        i.end_camera();
        let outside = CaptureSettings { area: CaptureRect::new(0, 0, 10, 10), ..Default::default() };
        i.start_camera(outside, full);
        assert!(!i.camera_settings.as_ref().unwrap().camera_space_effects);
    }

    /// `DrawCameraLock`'s overlay math (`:1587-1616`).
    #[test]
    fn s1_e_17_camera_lock_overlay_fades_and_reports() {
        let mut i = CaptureInterface::default();
        assert_eq!(i.camera_lock_overlay(0.5), (0.0, None));
        i.camera_frame = 2.0;
        assert_eq!(i.camera_lock_overlay(0.5), (0.4, None));
        i.camera_frame = 5.0;
        // waiting 0: num = -55 -> no readout yet.
        assert_eq!(i.camera_lock_overlay(0.5), (1.0, None));
        i.camera_waiting = 58.0;
        // num = 58 - 60 + 5 = 3 -> alpha 0.6, percent 50.
        let (fade, readout) = i.camera_lock_overlay(0.5);
        assert_eq!(fade, 1.0);
        assert_eq!(readout, Some(("50 ".to_string(), 0.6)));
        // The percent clamps at 100.
        let (_, readout) = i.camera_lock_overlay(1.5);
        assert_eq!(readout.unwrap().0, "100 ");
        // The 0% / NaN / fractional arms (a12-s37-5): a progress below half a
        // percent rounds to 0 -> the bare trailing space; NaN passes through;
        // 0.506 -> 51.
        let (_, readout) = i.camera_lock_overlay(0.004);
        assert_eq!(readout.unwrap().0, " ");
        let (_, readout) = i.camera_lock_overlay(f32::NAN);
        assert_eq!(readout.unwrap().0, "NaN ");
        let (_, readout) = i.camera_lock_overlay(0.506);
        assert_eq!(readout.unwrap().0, "51 ");
    }

    /// A stub renderer: every chunk returns its scaled-area-sized RGBA
    /// block filled with a marker byte. The fill starts at the buffer ORIGIN:
    /// the chunk framebuffer is chunk-local (`CaptureCamera.cs:202-209`) and
    /// `scaled_area.x/.y` is only the DESTINATION offset in the output image
    /// (`:173`), so the blit reads source (0,0).. (a12-s37-2).
    struct StubRenderer;
    impl CaptureRenderer for StubRenderer {
        fn render_chunk(
            &mut self,
            chunk: &CaptureChunk,
            _settings: &CaptureSettings,
            scaled_framebuffer_size: i32,
        ) -> Option<Vec<u8>> {
            let n = (scaled_framebuffer_size * scaled_framebuffer_size * 4) as usize;
            let mut bytes = vec![0u8; n];
            // Fill the chunk's scaled size from the ORIGIN with 0xAB.
            let w = scaled_framebuffer_size as usize;
            for y in 0..chunk.scaled_area.height as usize {
                for x in 0..chunk.scaled_area.width as usize {
                    let off = (y * w + x) * 4;
                    bytes[off..off + 4].fill(0xAB);
                }
            }
            Some(bytes)
        }
    }

    /// `Capture`/`_Capture`'s chunk grid (`CaptureCamera.cs:136-176`):
    /// the 126-stride / 128-cap tiling and the scaling math.
    #[test]
    fn s1_e_17_capture_queues_the_chunk_grid() {
        let mut cam = CaptureCamera::default();
        // 300x300 tiles at scale 1: 16*300 = 4800 > 4096 -> num = 4096/4800.
        let settings = CaptureSettings {
            area: CaptureRect::new(100, 200, 300, 300),
            ..CaptureSettings::default()
        };
        cam.capture(settings).unwrap();
        assert!(cam.is_capturing());
        // 300 = 126 + 126 + 48 -> 3x3 = 9 chunks.
        assert_eq!(cam.render_queue.len(), 9);
        let first = cam.render_queue[0];
        assert_eq!(first.area, CaptureRect::new(100, 200, 128, 128));
        assert_eq!(first.scaled_area.x, 0);
        assert_eq!(first.scaled_area.y, 0);
        let last = cam.render_queue[8];
        assert_eq!(last.area, CaptureRect::new(100 + 252, 200 + 252, 48, 48));
        // The output size: (int)(4096/4800 * 4800) = 4096.
        assert_eq!(cam.output_image_size, (4096, 4096));
        // The double-capture guard (`:114-117`).
        assert_eq!(
            cam.capture(CaptureSettings::default()),
            Err(CaptureError::AlreadyCapturing)
        );
        // The progress starts at 0.
        assert_eq!(cam.get_progress(), 0.0);
    }

    /// The no-scaling arm (`:157-160`): the 16 MiB scratch, the chunk
    /// rects at scale 1.
    #[test]
    fn s1_e_17_no_scaling_keeps_full_size_chunks() {
        let mut cam = CaptureCamera::default();
        let settings = CaptureSettings {
            area: CaptureRect::new(0, 0, 10, 10),
            use_scaling: false,
            ..CaptureSettings::default()
        };
        cam.capture(settings).unwrap();
        assert_eq!(cam.output_data.as_ref().unwrap().len(), 16_777_216);
        assert_eq!(cam.render_queue.len(), 1);
        let chunk = cam.render_queue[0];
        assert_eq!(chunk.area, CaptureRect::new(0, 0, 10, 10));
        assert_eq!(chunk.scaled_area, CaptureRect::new(0, 0, 160, 160));
    }

    /// Records every `save_chunk` call: the seam's file IO is the GPU
    /// renderer's, but the rect it is handed is the camera's contract.
    #[derive(Default)]
    struct RecordingRenderer {
        saved: Vec<(CaptureRect, CaptureRect)>,
    }
    impl CaptureRenderer for RecordingRenderer {
        fn render_chunk(
            &mut self,
            _chunk: &CaptureChunk,
            _settings: &CaptureSettings,
            _scaled_framebuffer_size: i32,
        ) -> Option<Vec<u8>> {
            // The saved crop rect is what this stub pins; the bytes are not
            // read by the no-scaling arm.
            Some(vec![0u8; 16])
        }
        fn save_chunk(&mut self, chunk: &CaptureChunk, _settings: &CaptureSettings, _rgba: &[u8]) {
            self.saved.push((chunk.area, chunk.scaled_area));
        }
    }

    /// The no-scaling save crops each chunk from the framebuffer ORIGIN
    /// (`CaptureCamera.cs:208` — `SaveImage(texture, ScaledArea.Width,
    /// ScaledArea.Height, ...)`; that overload copies from the texture's own
    /// `(0, 0)`, `:330-341`). `scaled_area.x` is the chunk's offset in the
    /// OUTPUT image (`:173`), so for a 2-column capture it is 2016 px with a
    /// 1184-px width — past the 2048-px framebuffer — and must not be used
    /// as a crop origin (`a12-s36-2`).
    #[test]
    fn s1_e_17_no_scaling_saves_each_chunk_from_the_origin() {
        let mut cam = CaptureCamera::default();
        let settings = CaptureSettings {
            area: CaptureRect::new(0, 0, 200, 126),
            use_scaling: false,
            ..CaptureSettings::default()
        };
        cam.capture(settings).unwrap();
        assert_eq!(cam.render_queue.len(), 2);
        // The second chunk's output offset + width runs past the framebuffer.
        let second = cam.render_queue[1].scaled_area;
        assert!(second.x + second.width > FRAMEBUFFER_PIXEL_SIZE);
        let mut renderer = RecordingRenderer::default();
        assert!(!cam.draw_tick(&mut renderer)); // chunk 0
        assert!(cam.draw_tick(&mut renderer)); // chunk 1 -> finishes on the same tick
        assert!(!cam.is_capturing());
        assert_eq!(renderer.saved.len(), 2);
        // `chunk.area` keeps the real tile rect (the `"<x>-<y>.png"` name).
        assert_eq!(renderer.saved[0].0, CaptureRect::new(0, 0, 128, 126));
        assert_eq!(renderer.saved[1].0, CaptureRect::new(126, 0, 74, 126));
        // Both crops start at the origin and carry only the chunk width/height.
        assert_eq!(renderer.saved[0].1, CaptureRect::new(0, 0, 2048, 2016));
        assert_eq!(renderer.saved[1].1, CaptureRect::new(0, 0, 1184, 2016));
    }

    /// The full lifecycle: capture -> draw_tick drains the queue ->
    /// finish clears the active settings; the progress climbs to 1.
    #[test]
    fn s1_e_17_capture_entity_lifecycle() {
        let mut cam = CaptureCamera::default();
        let settings = CaptureSettings {
            area: CaptureRect::new(0, 0, 126, 126),
            ..CaptureSettings::default()
        };
        cam.capture(settings).unwrap();
        assert!(cam.is_capturing());
        let mut renderer = StubRenderer;
        // One chunk: the drain tick renders (and blits) it AND finishes in the
        // same tick (`if (_renderQueue.Count == 0) FinishCapture();`,
        // `CaptureCamera.cs:212-215`) — the completed output is parked for the
        // App's save seam (`take_output_image`).
        assert!(cam.draw_tick(&mut renderer), "finish runs on the drain tick");
        assert!(!cam.is_capturing(), "IsCapturing clears like C# (:400)");
        assert_eq!(cam.get_progress(), 1.0);
        let (data, w, h) = cam
            .output_image()
            .expect("the completed output is parked for the save seam");
        assert_eq!((w, h), (126 * 16, 126 * 16));
        assert!(data[0..4].iter().all(|&b| b == 0xAB), "the last chunk was blitted");
        assert!(cam.output_data.is_none(), "the camera output buffer dropped");
        assert!(cam.take_output_image().is_some(), "the App collects it same tick");
        // A finished camera is idle again (`_activeSettings == null`).
        assert!(!cam.draw_tick(&mut renderer));
        // A disposed camera refuses new captures (`:113`).
        cam.dispose();
        assert_eq!(
            cam.capture(CaptureSettings::default()),
            Err(CaptureError::Disposed)
        );
        // Dispose is one-shot.
        cam.dispose();
    }

    /// The multi-chunk drain: the progress climbs chunk by chunk and the
    /// output image carries every chunk's blit.
    #[test]
    fn s1_e_17_multi_chunk_capture_blits_the_output() {
        let mut cam = CaptureCamera::default();
        // 126x126 tiles = 2016 px < 4096 -> scale 1, one chunk... use
        // 200x126: 3200 px wide, two columns (126 + 74).
        let settings = CaptureSettings {
            area: CaptureRect::new(0, 0, 200, 126),
            ..CaptureSettings::default()
        };
        cam.capture(settings).unwrap();
        assert_eq!(cam.render_queue.len(), 2);
        let mut renderer = StubRenderer;
        assert!(!cam.draw_tick(&mut renderer));
        assert!(cam.is_capturing());
        // 128*126 of 200*126 tiles processed.
        let expected = (128 * 126) as f32 / (200 * 126) as f32;
        assert_eq!(cam.get_progress(), expected);
        // The last chunk renders AND finishes on the same tick (`:212-215`),
        // so the completed image (both columns blitted) is parked for the save
        // seam.
        assert!(cam.draw_tick(&mut renderer));
        assert!(!cam.is_capturing());
        assert!(cam.output_data.is_none());
        let (data, w, h) = cam.output_image().expect("the completed image");
        assert_eq!((w, h), (200 * 16, 126 * 16));
        // The second chunk's first pixel past chunk 1's dest span: chunk 2
        // starts at `scaled_area.x = 126*16`, chunk 1's dest width is 2048
        // (`a12-s37-2`; the old assertion at 126*16 was satisfied by chunk 1).
        let off = 2048 * 4;
        assert!(
            data[off..off + 4].iter().all(|&b| b == 0xAB),
            "chunk 2 was blitted"
        );
        // The tail column proves chunk 2's full-width blit (a12-s37-2): the
        // stub fills from the source origin, and chunk 1's 2048-px span ends
        // long before the output's last column, which only chunk 2 reaches.
        let last = (w as usize - 1) * 4;
        assert!(
            data[last..last + 4].iter().all(|&b| b == 0xAB),
            "chunk 2 covers the tail"
        );
        // The finished camera is idle again (no deferred cleanup tick).
        assert!(!cam.draw_tick(&mut renderer));
        assert!(cam.output_data.is_none());
        assert!(!cam.is_capturing());
        // The C# counter overshoots: the 128-cap chunks sum 128+72 = 200
        // columns... the second chunk is 72 wide (200-126=74? no: the
        // stride is 126, so chunk 2 starts at 126 with width min(128,
        // 200-126)=74) — 128+74 = 202 > 200, so `_tilesProcessed /
        // _totalTiles` = 202/200 = 1.01 (`CaptureCamera.cs:210`, no clamp;
        // the UI clamps at 100, `CaptureInterface.cs:1574-1577`).
        assert_eq!(cam.get_progress(), 202.0 / 200.0);
    }

    /// `DrawBytesToBuffer` (`:238-272`): the row-stride-aware sub-rect
    /// copy, RGBA order (the FNA arm).
    #[test]
    fn s1_e_17_draw_bytes_to_buffer_copies_the_subrect() {
        // A 4x4 source, copy the 2x2 rect into a 3x3 dest at (1,1). The C#
        // starts `ptr3` at the SOURCE ORIGIN (`CaptureCamera.cs:244`) —
        // `area`'s X/Y only offset the DESTINATION (`:245`) — because the
        // source buffer is the chunk's own framebuffer (`:202`, read from
        // 0,0) while `ScaledArea` is the chunk's offset in the output image
        // (`:173`). So the copied pixels are source (0,0)..(1,1), not
        // source (1,1)..(2,2).
        let mut source = vec![0u8; 4 * 4 * 4];
        for y in 0..4 {
            for x in 0..4 {
                let off = (y * 4 + x) * 4;
                source[off..off + 4].fill((y * 4 + x) as u8);
            }
        }
        let mut dest = vec![0u8; 3 * 3 * 4];
        draw_bytes_to_buffer(&source, &mut dest, 4, 3, &CaptureRect::new(1, 1, 2, 2));
        for y in 1..3 {
            for x in 1..3 {
                let off = (y * 3 + x) * 4;
                let src = ((y - 1) * 4 + (x - 1)) as u8;
                assert_eq!(dest[off], src, "dest ({x},{y}) reads source origin");
            }
        }
        // Outside the rect stays zero.
        assert_eq!(dest[0], 0);
    }

    /// The manager facade: the Active gate, the draw_tick countdown ->
    /// capture -> finish chain, the EndCamera tail.
    #[test]
    fn s1_e_17_manager_draw_tick_runs_the_whole_chain() {
        let mut m = CaptureManager::default();
        // Active setter: the disabled gate.
        m.capture_mode_disabled = true;
        assert_eq!(m.set_active(true), None);
        assert!(!m.interface.active);
        m.capture_mode_disabled = false;
        assert_eq!(m.set_active(true), Some("Menu_Open"));
        assert!(m.interface.active);
        // UsingMap is false while inactive.
        m.interface.active = false;
        assert!(!m.using_map());
        // Start the camera through the interface, then tick: the frame-4
        // arm starts the capture, the queue drains, EndCamera unlocks.
        let settings = CaptureSettings {
            area: CaptureRect::new(0, 0, 10, 10),
            ..CaptureSettings::default()
        };
        m.interface
            .start_camera(settings, CaptureRect::new(0, 0, 1000, 1000));
        let mut renderer = StubRenderer;
        let mut started = false;
        let mut finished = false;
        for _ in 0..10 {
            let (start, done) = m.draw_tick(&mut renderer);
            started |= start.is_some();
            finished |= done;
            if finished {
                break;
            }
        }
        assert!(started, "the countdown started the capture");
        assert!(finished, "the queue drained");
        assert!(!m.interface.camera_lock, "EndCamera ran");
        assert!(!m.is_capturing());
    }

    /// `CaptureSettings`' defaults + the timestamp shape
    /// (`CaptureSettings.cs:10-28`).
    #[test]
    fn s1_e_17_settings_defaults_and_timestamp() {
        let s = CaptureSettings::default();
        assert!(s.use_scaling);
        assert!(s.capture_entities);
        assert!(!s.capture_mech);
        assert!(!s.capture_background);
        assert!(!s.camera_space_effects);
        assert_eq!(s.biome, CaptureBiome::DEFAULT_PURITY);
        let s = CaptureSettings::with_timestamp(2026, 11, 18, 6, 5, 9);
        assert_eq!(s.output_name, "Capture 2026-11-18 06_05_09");
        // The live ctor stamps the host LOCAL clock (`GetLocalTime` /
        // `localtime_r`, `CaptureSettings.cs:26` `DateTime.Now`).
        let before = local_clock();
        let now = CaptureSettings::now().output_name;
        let after = local_clock();
        let stamp = |(y, mo, d, h, mi, se): (i32, u32, u32, u32, u32, u32)| {
            CaptureSettings::with_timestamp(y, mo, d, h, mi, se).output_name
        };
        assert!(now == stamp(before) || now == stamp(after), "{now}");
        assert!(now.starts_with("Capture "), "{now}");
        assert_eq!(now.len(), "Capture 2026-11-18 06_05_09".len());
    }

    /// The marked-area screen rect (`CaptureInterface.cs:133-176` /
    /// `:574-634`): the tile span ×16 intersected with the screen, offset
    /// into screen space.
    #[test]
    fn s1_e_17_marked_area_screen_rect() {
        let mut i = CaptureInterface::default();
        let inf = info();
        assert_eq!(i.marked_area_screen_rect(&inf, false, false), None, "unpinned");
        i.edge_a_pinned = true;
        i.edge_b_pinned = true;
        // Tiles (1000,250)-(1010,260): pixels (16000,4000)-(16176,4176).
        i.edge_a = (1000, 250);
        i.edge_b = (1010, 260);
        let r = i.marked_area_screen_rect(&inf, false, false).unwrap();
        assert_eq!(r, CaptureRect::new(0, 0, 176, 176));
        // Fully offscreen: no rect.
        i.edge_a = (0, 0);
        i.edge_b = (10, 10);
        assert_eq!(i.marked_area_screen_rect(&inf, false, false), None);
    }

    /// `Main.ReverseGravitySupport` (`Main.cs:3378-3386`): with
    /// `gravDir == -1f` both rects flip Y about `screenHeight`
    /// (`CaptureInterface.cs:429-430`, marked area `:587-588`).
    #[test]
    fn s1_e_17_reverse_gravity_flips_the_marked_area_and_drag_rects() {
        let inf = info();
        assert_eq!(
            CaptureInterface::reverse_gravity_support(CaptureRect::new(10, 100, 20, 30), 900, false),
            CaptureRect::new(10, 100, 20, 30)
        );
        assert_eq!(
            CaptureInterface::reverse_gravity_support(CaptureRect::new(10, 100, 20, 30), 900, true),
            CaptureRect::new(10, 770, 20, 30)
        );
        let mut i = CaptureInterface::default();
        i.edge_a_pinned = true;
        i.edge_b_pinned = true;
        i.edge_a = (1000, 250);
        i.edge_b = (1010, 260);
        // Normal gravity: the screen-space rect starts at the origin.
        assert_eq!(
            i.marked_area_screen_rect(&inf, false, false),
            Some(CaptureRect::new(0, 0, 176, 176))
        );
        // Reversed: tile rect 4000..4176 -> 900-4000-176 = -3276..-3100;
        // screen rect 4000..4901 -> 900-4000-901 = -4001..-3100; after the
        // offset into screen space the rect starts at y = -3276 + 4001 = 725.
        assert_eq!(
            i.marked_area_screen_rect(&inf, true, false),
            Some(CaptureRect::new(0, 725, 176, 176))
        );
        // The drag machine's drawbox uses the same flipped rects: the top
        // edge strip sits at screen y = 725 - 2 = 723 (not 0).
        i.active = true;
        i.selected_mode = 1;
        let input = CaptureInput {
            mouse_x: 50.0,
            mouse_y: 724.0,
            mouse_zoom_x: 50.0,
            mouse_zoom_y: 724.0,
            gravity_reversed: true,
            ..Default::default()
        };
        i.update(SelectionContext::World, &input, &inf);
        assert_eq!(i.drag_bounds.current_aim, 0, "the flipped top edge caught");
        // Reversed gravity -> num6 = 1 -> edge B moves (`:518`/`:522`).
        assert_eq!(i.drag_bounds.caught_edge, 1);
    }

    /// c4549-c4553 — the fullscreen-map arms (`CaptureInterface.cs:117-129`,
    /// `:398`, `:440-449`, `:466-470`, `:160-174`): `GetMapCoords` maps the raw
    /// pointer to tiles (Goal 0) and the tile corners back to screen px
    /// (Goal 1) for pinning, dragging and the marked-area rect.
    #[test]
    fn c4549_map_fullscreen_selection_pins_drags_and_maps_the_rect() {
        let inf = info(); // pos (100,100), scale 2, screen 1600x900 -> origin (620,270)
        let mut i = CaptureInterface::default();
        i.active = true;
        i.selected_mode = 0;
        let mut input = CaptureInput {
            map_fullscreen: true,
            mouse_left: true,
            mouse_raw_x: 820.0,
            mouse_raw_y: 470.0,
            ..Default::default()
        };
        i.update(SelectionContext::Map, &input, &inf);
        assert!(i.edge_a_pinned);
        assert_eq!(i.edge_a, (110, 110));
        input.mouse_left = false;
        input.mouse_right = true;
        input.mouse_raw_x = 842.0;
        input.mouse_raw_y = 492.0;
        i.update(SelectionContext::Map, &input, &inf);
        assert_eq!(i.edge_b, (121, 121));
        // Goal 1 back to screen px: (110,110) -> (820,470),
        // (121+11+1, 121+11+1) -> (844,494) => the rect spans 24 px (C#
        // DrawMarkedArea `:160-162` builds the second corner from
        // `num + num3 + 1`, then `Rectangle(r2.X, r2.Y, r3.X - r2.X, ...)`).
        assert_eq!(
            i.marked_area_screen_rect(&inf, false, true),
            Some(CaptureRect::new(820, 470, 24, 24))
        );
        // DragBounds: the map pin and the drag point both come from GetMapCoords.
        let mut d = CaptureInterface::default();
        d.active = true;
        d.selected_mode = 1;
        d.edge_a_pinned = true;
        d.edge_b_pinned = true;
        d.edge_a = (110, 110);
        d.edge_b = (121, 121);
        d.drag_bounds.current_aim = 3;
        d.drag_bounds.caught_edge = 1;
        let drag = CaptureInput {
            map_fullscreen: true,
            mouse_left: true,
            mouse_raw_x: 830.0,
            mouse_raw_y: 470.0,
            ..Default::default()
        };
        d.update(SelectionContext::Map, &drag, &inf);
        assert!(d.drag_bounds.dragging);
        assert_eq!(d.edge_b, (115, 121), "the caught right edge follows the map x");
        // A pointer outside the world window fails Goal 0: no pin.
        let outside = CaptureInput {
            map_fullscreen: true,
            mouse_left: true,
            mouse_raw_x: 0.0,
            mouse_raw_y: 0.0,
            ..Default::default()
        };
        let mut o = CaptureInterface::default();
        o.active = true;
        o.selected_mode = 0;
        o.update(SelectionContext::Map, &outside, &inf);
        assert!(!o.edge_a_pinned && !o.edge_b_pinned);
    }

    /// The Settings ctor's MarkedAreaColor (`CaptureInterface.cs:29`):
    /// `(0.8,0.8,0.8,0) * 0.3` truncates to RGB 61, alpha 0.
    #[test]
    fn s1_e_17_marked_area_color_truncates() {
        let s = CaptureInterfaceSettings::default();
        assert_eq!(s.marked_area_color & 0xFF, 61);
        assert_eq!((s.marked_area_color >> 8) & 0xFF, 61);
        assert_eq!((s.marked_area_color >> 16) & 0xFF, 61);
        assert_eq!((s.marked_area_color >> 24) & 0xFF, 0);
        assert!(s.pack_image);
        assert!(s.include_entities);
        assert_eq!(s.biome_choice_index, -1);
        assert_eq!(s.screen_anchor, 0);
    }

    /// A07-0032 — `CaptureInterface.DrawCursors` (`CaptureInterface.cs:177-333`)
    /// + `Utils.DrawCursorSingle` (`Utils.cs:2910-2964`): the two 90°-snapped
    /// cursor rotations (slots 4/5 constants 3.926991f and 0.7853981f).
    #[test]
    fn a07_0032_cursor_single_rotation_snaps_and_respects_special_mode() {
        let pi = std::f32::consts::PI;
        let close = |a: f32, b: f32| (a - b).abs() < 1e-5;
        // `3.926991f - 3PI/4 = PI/2` -> snapped to PI/2.
        assert!(close(cursor_single_rotation(3.926991, 0), pi / 2.0));
        // `0.7853981f - 3PI/4 = -PI/2` -> +2PI = 3PI/2 -> snapped to 3PI/2.
        assert!(close(cursor_single_rotation(0.7853981, 0), pi * 3.0 / 2.0));
        // `-PI/2 - 3PI/4 = -5PI/4` -> +2PI = 3PI/4 -> first within PI/4 is
        // k=1 (PI/2), so it snaps to PI/2.
        assert!(close(cursor_single_rotation(-pi / 2.0, 0), pi / 2.0));
        // specialMode 1 skips the snap: raw `rot - 3PI/4`.
        assert!(close(
            cursor_single_rotation(0.5, 1),
            0.5 - pi * 3.0 / 4.0
        ));
    }

    /// A07-0032 — Mode 0 with no pinned edge draws both cursors at the pointer
    /// (`mouse + (-5+12, 2.5+12)` / `(2.5+12, -5+12)`), scale
    /// `cursorScale * (1/cursorScale) * (0.8*cursorScale) = 0.8*cursorScale`,
    /// and returns nothing for the other selection modes / inactive capture.
    #[test]
    fn a07_0032_unpinned_edge_mode_draws_both_pointer_cursors() {
        let inf = info();
        let mut i = CaptureInterface::default();
        let mouse = Vec2::new(400.0, 300.0);
        // Inactive or another mode: no edge cursors (`ModeEdgeSelection.Selected`).
        assert!(i.edge_cursor_draws(&inf, mouse, false, false, 1.25).is_empty());
        i.active = true;
        i.selected_mode = 1;
        assert!(i.edge_cursor_draws(&inf, mouse, false, false, 1.25).is_empty());
        i.selected_mode = 0;
        let d = i.edge_cursor_draws(&inf, mouse, false, false, 1.25);
        assert_eq!(d.len(), 2);
        assert_eq!(d[0].slot, 0);
        assert_eq!(d[1].slot, 1);
        assert_eq!(d[0].anchor, [407.0, 314.5]);
        assert_eq!(d[1].anchor, [414.5, 307.0]);
        assert!((d[0].scale - 0.8 * 1.25).abs() < 1e-5, "slot 4 scale");
        assert!((d[1].scale - 0.8 * 1.25).abs() < 1e-5, "slot 5 scale");
        let pi = std::f32::consts::PI;
        assert!((d[0].rot - pi / 2.0).abs() < 1e-5, "slot 4 rot {}", d[0].rot);
        assert!((d[1].rot - pi * 3.0 / 2.0).abs() < 1e-5, "slot 5 rot {}", d[1].rot);
        // Map mode takes the same unpinned branch (no MapCoords involved).
        let dm = i.edge_cursor_draws(&inf, mouse, true, false, 1.25);
        assert_eq!(dm, d);
    }

    /// A07-0032 — world branch with both edges pinned: cursor 4 sits on the
    /// marked area's own corner (`EdgeA*16 + (A>B ? 16 : 0)`) and points at B's
    /// corner (`EdgeB*16 + (16,16) - vector4 - zero`), cursor 5 mirrors it;
    /// scale is `cursorScale * (1/cursorScale) = 1.0`, anchor is
    /// `zero - screenPosition` (`CaptureInterface.cs:222-237, 292-307`).
    #[test]
    fn a07_0032_world_both_edges_pinned_cursors_point_at_the_corners() {
        let mut inf = info();
        inf.screen_position_x = 0.0;
        inf.screen_position_y = 0.0;
        inf.screen_width = 1600;
        inf.screen_height = 900;
        let mut i = CaptureInterface::default();
        i.active = true;
        i.selected_mode = 0;
        i.edge_a_pinned = true;
        i.edge_b_pinned = true;
        i.edge_a = (10, 10);
        i.edge_b = (20, 20);
        let d = i.edge_cursor_draws(&inf, Vec2::new(100.0, 100.0), false, false, 1.3);
        assert_eq!(d.len(), 2);
        let pi = std::f32::consts::PI;
        // A (upper-left of B): zero = (160,160); aim = (176,176) -> PI/4;
        // rot arg = -PI/4 -> snapped to PI (180°).
        assert_eq!(d[0].anchor, [160.0, 160.0]);
        assert!((d[0].rot - pi).abs() < 1e-5, "A rot {}", d[0].rot);
        assert!((d[0].scale - 1.0).abs() < 1e-5, "A scale {}", d[0].scale);
        // B (lower-right): zero = (336,336); aim = (-176,-176) -> -3PI/4;
        // rot arg = -5PI/4 -> snapped to 0.
        assert_eq!(d[1].anchor, [336.0, 336.0]);
        assert!(d[1].rot.abs() < 1e-5, "B rot {}", d[1].rot);
        assert!((d[1].scale - 1.0).abs() < 1e-5, "B scale {}", d[1].scale);
        // Reversed gravity flips both anchors about the logical screen height.
        let dg = i.edge_cursor_draws(&inf, Vec2::new(100.0, 100.0), false, true, 1.3);
        assert_eq!(dg[0].anchor, [160.0, 900.0 - 160.0]);
        assert_eq!(dg[1].anchor, [336.0, 900.0 - 336.0]);
    }

    /// A07-0032 — world branch with only edge A pinned: cursor 4 sits on A's
    /// tile centre `(EdgeA*16 + (8,8))` (inside the clamp box meanwhile),
    /// points at the pointer, and keeps its raw rotation (`specialMode = 1`,
    /// no 90° snap); cursor 5 is the plain pointer cursor.
    #[test]
    fn a07_0032_world_only_edge_a_pinned_aims_the_other_cursor() {
        let mut inf = info();
        inf.screen_position_x = 0.0;
        inf.screen_position_y = 0.0;
        inf.screen_width = 1600;
        inf.screen_height = 900;
        let mut i = CaptureInterface::default();
        i.active = true;
        i.selected_mode = 0;
        i.edge_a_pinned = true;
        i.edge_a = (10, 10);
        let mouse = Vec2::new(500.0, 300.0);
        let d = i.edge_cursor_draws(&inf, mouse, false, false, 1.0);
        assert_eq!(d.len(), 2);
        // A centre = (168,168), within the [30, 1570]x[30, 870] clamp box.
        assert_eq!(d[0].anchor, [168.0, 168.0]);
        let aim = (500.0f32 - 168.0, 300.0f32 - 168.0);
        let expected = (aim.1 as f64).atan2(aim.0 as f64) as f32
            - std::f32::consts::FRAC_PI_2
            - std::f32::consts::PI * 3.0 / 4.0;
        assert!(
            (d[0].rot - expected).abs() < 1e-4,
            "rot {} vs {expected}",
            d[0].rot
        );
        // B unpinned: pointer cursor at mouse + (14.5, 7), scale 0.8*1.0.
        assert_eq!(d[1].anchor, [514.5, 307.0]);
        assert!((d[1].scale - 0.8).abs() < 1e-5);
    }

    /// A07-0032 — fullscreen-map branch: cursor 4/5 anchors come from
    /// `GetMapCoords(..., 1)` and are clamped to `[30, screen - 30]`
    /// (`CaptureInterface.cs:239-262, 309-332`).
    #[test]
    fn a07_0032_map_branch_uses_map_coords_and_clamps() {
        let inf = info();
        let mut i = CaptureInterface::default();
        i.active = true;
        i.selected_mode = 0;
        i.edge_a_pinned = true;
        i.edge_a = (100, 100);
        let d = i.edge_cursor_draws(&inf, Vec2::new(800.0, 450.0), true, false, 1.0);
        assert_eq!(d.len(), 2);
        let input = CaptureInput { map_fullscreen: true, ..Default::default() };
        let expect_a = CaptureInterface::get_map_coords(&input, &inf, 100, 100, 1).unwrap();
        assert_eq!(d[0].anchor, [expect_a.0 as f32, expect_a.1 as f32]);
        // specialMode 0 on the map branch: raw -PI/2 -> snapped to PI/2.
        assert!((d[0].rot - std::f32::consts::PI / 2.0).abs() < 1e-5);
        // B is unpinned -> pointer cursor.
        assert_eq!(d[1].anchor, [814.5, 457.0]);

        // Both pinned: corners go through GetMapCoords, clamped to 30..-30.
        i.edge_b_pinned = true;
        i.edge_b = (110, 110);
        let e1 = CaptureInterface::get_map_coords(&input, &inf, 100, 100, 1).unwrap();
        let d2 = i.edge_cursor_draws(&inf, Vec2::new(800.0, 450.0), true, false, 1.0);
        assert_eq!(d2[0].anchor, [e1.0 as f32, e1.1 as f32]);
        // A < B -> num4 = num5 = 0; cursor B corner is B + (1,1) via MapCoords.
        let b_corner = CaptureInterface::get_map_coords(&input, &inf, 111, 111, 1).unwrap();
        assert_eq!(d2[1].anchor, [b_corner.0 as f32, b_corner.1 as f32]);

        // A far corner B maps off-screen: `GetMapCoords(.., 1)` and the
        // cursor-5 anchor are unclamped (only the rotation reference `zero2`
        // is clamped, `CaptureInterface.cs:309-332`, verbatim); corner A's
        // own GetMapCoords point (600,250) stays unclamped too.
        i.edge_a = (0, 0);
        i.edge_b = (4199, 1199);
        let d3 = i.edge_cursor_draws(&inf, Vec2::new(800.0, 450.0), true, false, 1.0);
        let a_far = CaptureInterface::get_map_coords(&input, &inf, 0, 0, 1).unwrap();
        assert_eq!(d3[0].anchor, [a_far.0 as f32, a_far.1 as f32]);
        let b_far = CaptureInterface::get_map_coords(&input, &inf, 4200, 1200, 1).unwrap();
        assert_eq!(d3[1].anchor, [b_far.0 as f32, b_far.1 as f32]);
        assert!(b_far.0 > 1570 && b_far.1 > 870, "map coords exceed the 30px border box");
    }

    /// A07-0032 — the wiring: both capture draw sites pass `cursor_scale` +
    /// gravity, the `draw` calls `draw_edge_cursors`, and `Cursors[4/5]` are
    /// packed into `cursor_capture`.
    #[test]
    fn a07_0032_capture_cursors_are_wired_and_packed() {
        let draw_src = include_str!("app/frame/draw.rs");
        assert!(
            draw_src.matches("self.cursor.scale(),").count() >= 2,
            "both capture draw sites pass Main.cursorScale"
        );
        let cap_src = include_str!("capture.rs").replace("\r\n", "\n");
        let draw_fn = cap_src
            .find("pub(crate) fn draw(\n        &self,\n        r: &mut tr_render::SpriteRenderer,")
            .expect("CaptureInterface::draw");
        let body = &cap_src[draw_fn..];
        assert!(
            body[..body.find("ModeChangeSettings").expect("settings pass")]
                .contains("self.draw_edge_cursors("),
            "mode-0 edge cursors draw after the marked area, before the settings/buttons"
        );
        let assets_src = include_str!("assets.rs");
        for name in ["UI/Cursor_4", "UI/Cursor_5"] {
            assert!(assets_src.contains(&format!("\"{name}\"")), "{name} packed");
        }
        assert!(assets_src.contains("cursor_capture:"));
    }

    /// A09-0348 — `DrawCameraLock`'s readout (`CaptureInterface.cs:1607-1614`):
    /// the second half is the literal `"/ 100%"` (the leading space came from
    /// the first half's `num2.ToString("##") + " "`), and both halves are
    /// vertically centered with `-MeasureString(text).Y / 2`.
    #[test]
    fn a09_0348_camera_lock_readout_has_no_leading_space_and_is_centered() {
        let src = include_str!("capture.rs").replace("\r\n", "\n");
        let start = src
            .find("pub(crate) fn draw_camera_lock(")
            .expect("draw_camera_lock");
        let body = &src[start..];
        let end = body.find("\n    }\n").expect("end of draw_camera_lock");
        let body = &body[..end];
        assert!(
            !body.contains("\" / 100%\""),
            "the leading space duplicates the trailing space of the percent text"
        );
        assert!(body.contains("\"/ 100%\""), "literal '/ 100%'");
        assert!(
            body.contains("(cy - pct_h * 0.5) * s") && body.contains("(cy - rest_h * 0.5) * s"),
            "both halves subtract half of their DeathText MeasureString height"
        );
        assert!(
            body.contains("death_font_text_height(lookups, &pct)")
                && body.contains("death_font_text_height(lookups, rest)"),
            "heights are measured from the DeathText sheet"
        );
    }

    /// A09-0170 — `ModeEdgeSelection.DrawMarkedArea` (`CaptureInterface.cs:152-155`)
    /// draws all four 2-px bounds `Color.White`; `ModeDragBounds.DrawMarkedArea`
    /// (`:610-652`) draws silver except the aimed bound (white / gold while
    /// dragging); `ModeChangeSettings` (`:851`, `currentAim = -1`) draws all
    /// silver.
    #[test]
    fn a09_0170_edge_selection_bounds_are_white() {
        let white = [1.0f32; 4];
        let silver = [0.75, 0.75, 0.75, 1.0];
        let gold = [1.0, 215.0 / 255.0, 0.0, 1.0];
        for i in 0..4 {
            assert_eq!(marked_bound_tint(0, -1, false, i), white, "mode 0 index {i}");
            assert_eq!(marked_bound_tint(0, 2, true, i), white, "mode 0 ignores aim/drag");
            assert_eq!(marked_bound_tint(2, -1, false, i), silver, "mode 2 index {i}");
            assert_eq!(marked_bound_tint(1, -1, false, i), silver, "mode 1 no aim");
            let aimed = if i == 2 { white } else { silver };
            assert_eq!(marked_bound_tint(1, 2, false, i), aimed, "mode 1 aimed index {i}");
            let dragged = if i == 2 { gold } else { silver };
            assert_eq!(marked_bound_tint(1, 2, true, i), dragged, "mode 1 dragged index {i}");
        }
    }

    /// A09-0340 — the marked-area world rect goes through
    /// `Main.ReverseGravitySupport` (`Main.cs:3378-3386`) with the live
    /// `gravDir == -1f`, not a hardcoded `false`.
    #[test]
    fn a09_0340_marked_area_honours_gravity_reversed() {
        let inf = info();
        let mut i = CaptureInterface::default();
        i.edge_a_pinned = true;
        i.edge_b_pinned = true;
        i.edge_a = (1001, 251);
        i.edge_b = (1010, 260);
        let normal = i.marked_area_screen_rect(&inf, false, false).expect("normal");
        assert_eq!((normal.x, normal.y, normal.width, normal.height), (16, 16, 160, 160));
        let flipped = i.marked_area_screen_rect(&inf, true, false).expect("flipped");
        assert_eq!((flipped.x, flipped.y, flipped.width, flipped.height), (16, 725, 160, 160));
        let src = include_str!("capture.rs").replace("\r\n", "\n");
        let at = src.find("pub(crate) fn draw(\n").expect("draw");
        let body = &src[at..];
        let draw = &body[..body.find("pub(crate) fn draw_camera_lock(").expect("lock")];
        let live = ["marked_area_screen_rect(info, ", "gravity_reversed, map_fullscreen)"].concat();
        assert!(draw.contains(&live), "draw passes gravity_reversed to the marker rect");
        let stale = ["marked_area_screen_rect(info, ", "false, map_fullscreen)"].concat();
        assert!(!draw.contains(&stale), "no hardcoded false gravity in draw");
    }

    /// A09-0171 — the `Extra[130]` biome strip is packed and drawn in
    /// `DrawWaterChoices` (`CaptureInterface.cs:734-783`), with the
    /// `CaptureBiomeChoice.<index>` hover tooltip.
    #[test]
    fn a09_0171_biome_icons_and_tooltip_are_wired() {
        let assets = include_str!("assets.rs");
        assert!(assets.contains("\"Extra_130\""), "Extra_130 packed");
        assert!(assets.contains("extra_130: atlas.sheet(\"Extra_130\")"), "lookup populated");
        let src = include_str!("capture.rs").replace("\r\n", "\n");
        let at = src.find("pub(crate) fn draw(\n").expect("draw");
        let body = &src[at..];
        let settings = &body[body.find("if self.selected_mode == 2 {").expect("settings")..];
        let settings = &settings[..settings.find("DrawButtons").expect("buttons")];
        assert!(settings.contains("lookups.extra_130.as_ref()"), "Extra[130] icon drawn");
        assert!(settings.contains("index * 18,"), "frame x = num * 18");
        assert!(settings.contains("CaptureBiomeChoice.{index}"), "hover tooltip key");
        assert!(settings.contains("draw_mouse_text_scaled("), "tooltip drawn");
    }

    /// A09-0172 — `DrawButtons` (`CaptureInterface.cs:1189-1331`): the
    /// `Camera[0..8]` / `MapIcon[0/4]` glyphs, the `Cd` disable gate
    /// (`:1243-1268`) and the `HoveredMode` tooltip (`:1270-1330`).
    #[test]
    fn a09_0172_toolbar_disable_gate_and_hover_text() {
        for i in 0..9 {
            assert!(
                !toolbar_button_disabled(i, true, true, false, true),
                "all-enabled state leaves button {i} active"
            );
        }
        assert!(toolbar_button_disabled(1, true, false, false, true));
        assert!(toolbar_button_disabled(1, false, true, false, true));
        assert!(toolbar_button_disabled(5, true, true, false, false));
        assert!(toolbar_button_disabled(7, true, true, true, true));
        assert!(!toolbar_button_disabled(7, true, true, false, true));
        for i in [0, 2, 3, 4, 6, 8] {
            assert!(!toolbar_button_disabled(i, false, false, true, false));
        }
        assert_eq!(toolbar_hover_text(-1, false, true, true, false, true), "");
        assert_eq!(toolbar_hover_text(99, false, true, true, false, true), "???");
        let hint = toolbar_hover_text(1, false, true, false, false, true);
        assert_eq!(hint.matches('\n').count(), 1, "button 1 unpinned adds Lang.inter[112]");
        let no_hint = toolbar_hover_text(1, false, true, true, false, true);
        assert_eq!(no_hint.matches('\n').count(), 0, "button 1 pinned has no extra line");
        let map_hint = toolbar_hover_text(5, false, true, true, false, false);
        assert_eq!(map_hint.matches('\n').count(), 1, "button 5 without map adds [114]");
        assert_eq!(
            toolbar_hover_text(5, false, true, true, false, true).matches('\n').count(),
            0
        );
        let fs_hint = toolbar_hover_text(7, false, true, true, true, true);
        assert_eq!(fs_hint.matches('\n').count(), 1, "button 7 fullscreen adds [113]");
    }

    /// A09-0172 — wiring: all eight `UI/Camera_*` sheets are packed into the
    /// `capture_camera` lookup, and `draw` uses them plus `map_icons` and
    /// `ui_cd` and the hover tooltip.
    #[test]
    fn a09_0172_toolbar_glyphs_cd_and_tooltip_are_wired() {
        let assets = include_str!("assets.rs");
        for i in 0..8 {
            let name = format!("\"UI/Camera_{i}\"");
            assert!(assets.contains(&name), "{name} packed");
        }
        assert!(assets.contains("capture_camera: std::array::from_fn(|i| {"));
        let src = include_str!("capture.rs").replace("\r\n", "\n");
        let at = src.find("pub(crate) fn draw(\n").expect("draw");
        let body = &src[at..];
        let draw = &body[..body.find("pub(crate) fn draw_camera_lock(").expect("lock")];
        assert!(draw.contains("lookups.capture_camera[7].as_ref()"));
        assert!(draw.contains("lookups.map_icons[if map_fullscreen { 0 } else { 4 }].as_ref()"));
        assert!(draw.contains("lookups.ui_cd.as_ref()"));
        assert!(draw.contains("toolbar_button_disabled("));
        assert!(draw.contains("toolbar_hover_text("));
        let draw_rs = include_str!("app/frame/draw.rs");
        assert!(
            draw_rs.matches("A09-0172").count() >= 2,
            "both capture draw sites pass the UiPulse tooltip state"
        );
    }

    fn draw_body_from(src: &str) -> &str {
        let at = src.find("pub(crate) fn draw(\n").expect("draw");
        let body = &src[at..];
        &body[..body.find("pub(crate) fn draw_camera_lock(").expect("lock")]
    }

    /// A09-0342 — `DrawBound` mode 1/2 (`CaptureInterface.cs:610-653`): the
    /// aimed DragBounds edge is drawn last as three rects widened by 2 px
    /// (white / gold when dragging), not just the bare 2-px strip.
    #[test]
    fn a09_0342_draw_bound_widens_aimed_edge() {
        let src = include_str!("capture.rs").replace("\r\n", "\n");
        let draw = draw_body_from(&src);
        for needle in [
            "r.push_ui_rect([(x - 2.0) * s, y * s], [(w + 4.0) * s, h * s], tint);",
            "r.push_ui_rect([x * s, (y - 2.0) * s], [w * s, (h + 4.0) * s], tint);",
            "r.push_ui_rect([x * s, y * s], [w * s, h * s], tint);",
        ] {
            assert!(draw.contains(needle), "DrawBound mode 1/2 rect: {needle}");
        }
        assert!(draw.contains("if let Some((b, tint)) = aimed {"));
    }

    /// A09-0343 — `ModeChangeSettings.Draw` (`CaptureInterface.cs:866-877`):
    /// a key with an empty value (`Lang.menu[86]` Reset) is centred in the
    /// panel and shrunk to `rect.Width - 10` when wider.
    #[test]
    fn a09_0343_reset_button_is_centred_and_fitted() {
        let src = include_str!("capture.rs").replace("\r\n", "\n");
        let draw = draw_body_from(&src);
        for needle in [
            "if value.is_empty() {",
            "let max_w = rect.width as f32 - 10.0;",
            "kscale = max_w / kw;",
            "kw = max_w;",
            "let kx = (rect.x as f32 + rect.width as f32 * 0.5) - kw * 0.5;",
            "kscale * s,",
        ] {
            assert!(draw.contains(needle), "Reset button fit/centre: {needle}");
        }
    }

    /// A09-0344 — the settings value is measured with the same
    /// `FontAssets.ItemStack` (`Item_Stack`) font it is drawn with
    /// (`CaptureInterface.cs:881`), not the `Mouse_Text` ui font.
    #[test]
    fn a09_0344_value_width_uses_item_font() {
        let src = include_str!("capture.rs").replace("\r\n", "\n");
        let draw = draw_body_from(&src);
        assert!(
            draw.contains(
                "let w = crate::ui::text::hud_item_text_width(r, lookups, &value, 1.0);"
            ),
            "value width measured with ItemStack"
        );
        assert!(
            !draw.contains("ui_font_width(lookups, &value"),
            "no Mouse_Text measurement for the value"
        );
    }

    /// A09-0345 — the toolbar background is `Main.inventoryBack * 0.8f`
    /// (`CaptureInterface.cs:1198`, `Main.cs:46934`), not white, and the
    /// invAlpha pulse freezes while an active capture stops the layer walk
    /// before layer 24 (`Main.cs:47418-47427`).
    #[test]
    fn a09_0345_toolbar_tint_uses_live_inventory_back() {
        let src = include_str!("capture.rs").replace("\r\n", "\n");
        let draw = draw_body_from(&src);
        assert!(draw.contains("pulse.inventory_back[0]"));
        assert!(draw.contains("crate::ui::color::mul([ib; 4], 0.8)"));
        assert!(
            !draw.contains("let inv_back_tint = [1.0, 1.0, 1.0, 0.8];"),
            "no constant white toolbar tint"
        );
        let draw_rs = include_str!("app/frame/draw.rs").replace("\r\n", "\n");
        let call = ["self.capture.interface.", "draw("].concat();
        let mut rest = draw_rs.as_str();
        let mut sites = 0;
        while let Some(at) = rest.find(call.as_str()) {
            let tail = &rest[at..];
            let end = tail.find(");").expect("draw call end");
            assert!(
                tail[..end].contains("inventory_back: self.inv_pulse.inventory_back(),"),
                "capture draw site passes Main.inventoryBack"
            );
            sites += 1;
            rest = &tail[end..];
        }
        assert!(sites >= 2, "both capture draw sites wired");
        assert!(draw_rs.contains("capture_stops_interface_walk"));
        assert!(draw_rs.contains("&& self.capture.interface.active;"));
    }

    /// A09-0346 — `Utils.DrawBorderStringBig(..., new Vector2(screenWidth * 0.5f,
    /// 100f), ..., 0.5f, 0.5f)` (`CaptureInterface.cs:1047`, `Utils.cs:2696`):
    /// the title is vertically centred on y = 100, so its top is `100 - H/2`.
    #[test]
    fn a09_0346_title_is_vertically_centred() {
        let src = include_str!("capture.rs").replace("\r\n", "\n");
        let draw = draw_body_from(&src);
        for needle in [
            "let title_h = crate::ui::text::death_font_text_height(lookups, &title)",
            "let title_y = 100.0 - title_h * 0.5;",
            "title_y * s,",
        ] {
            assert!(draw.contains(needle), "title anchor 0.5: {needle}");
        }
        assert!(
            !draw.contains("100.0 * s,"),
            "title top is no longer pinned at y=100"
        );
    }
}