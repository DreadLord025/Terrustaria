//! The world-loading screen's state + progress math — `UIWorldLoad`
//! (`GameContent/UI/States/UIWorldLoad.cs:16-137`) and its
//! `UIGenProgressBar` (`GameContent/UI/Elements/UIGenProgressBar.cs:8-135`).
//!
//! S1-E-17: wired as `FrontScreen::WorldLoad` — the generation worker
//! (`app/worldgen_job.rs`) feeds the progress through the `GenProgressHook`
//! seam; the sprite draw below paints the bar + header. The
//! `CaptureManager` GPU chunk render is the S1-G-13 render-target seam.
//!
//! W4-d86 re-verification (research/18c, f22 conflict 5): the PARTIAL row
//! in research/18 was STALE — this is a first-class screen, nothing was
//! folded into `world_select`/`save_list`; verdict PORTED with recorded
//! deferrals. Scope-outs recorded here: the F5 `UIWorldGenDebug.Open()`
//! arm (`UIWorldLoad.cs:50-52`) is debug-only (`DebugOptions.
//! enableDebugCommands`; `UIWorldGenDebug` is excluded with `Testing/**`,
//! research/18c); `OnActivate`'s `ChangePoint(3000)` (`:37-44`) and
//! `UpdateGamepadSquiggle` (`:122-127`) are the Stage-1 gamepad exclusion;
//! `Main.gameTips` (`:117-118`) is research/19 M3.
//! SOUND CENSUS (W4-g24 FINAL, research/146 §4): the screen's ONE audible
//! cue is `Update`'s Inventory-abort `PlaySound(11)`
//! (`UIWorldLoad.cs:57`) — landed whole in
//! `session.rs::world_load_queue_abort` (`Menu_Close`, once per queue via the
//! `!QueuedAbort` gate; that arm also owns the `CurrentController != null`
//! job gate and the flag write, so this module carries no abort queuer).
//! The bar itself (`UIGenProgressBar`) is CUE-LESS — zero
//! `PlaySound` in the element; the F5 arm (`:50-53`) opens `UIWorldGenDebug`
//! which is ALSO cue-less (f23's pass-icons/debug-elements ports carry no
//! sound sites) and stays DEBUG-DEFERRED. The generation-start 10
//! (`WorldGen.cs:6593`) and completion 10 (`:6603`) bracket the screen —
//! both landed (g24 batch 1 / S1-E-17). No gen-progress cue is missing.

use tr_core::scene::get_lerp_value;

/// The worldgen progress snapshot — `GenerationProgress`'s three fields the
/// loading screen reads (`UIWorldLoad.cs:83-85`: `TotalProgress`, `Value`,
/// `Message`). Doubles in C#; the draw side casts to float
/// (`UIWorldLoad.cs:83-84`), which [`GenProgressBar::draw_frame`] mirrors.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct GenerationProgress {
    /// `GenerationProgress.TotalProgress` — the whole worldgen's fraction.
    pub total_progress: f64,
    /// `GenerationProgress.Value` — the current pass's fraction.
    pub value: f64,
    /// `GenerationProgress.Message` — the current pass's label.
    pub message: String,
}

/// `UIGenProgressBar` (`UIGenProgressBar.cs:8-135`) — the two target/visual
/// progress pairs and the bar-width constants. The visual fields are kept
/// even though the 1.4.5.8 `DrawSelf` assigns them straight from the targets
/// (`:68-69` — no smoothing lerp in this version); the fields exist in the
/// source and the port mirrors them 1:1.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct GenProgressBar {
    visual_overall_progress: f32,
    target_overall_progress: f32,
    visual_current_progress: f32,
    target_current_progress: f32,
}

/// `UIGenProgressBar._smallBarWidth = 508` / `_longBarWidth = 570`
/// (`UIGenProgressBar.cs:26-28`).
pub(crate) const SMALL_BAR_WIDTH: i32 = 508;
pub(crate) const LONG_BAR_WIDTH: i32 = 570;

/// The gamepad cursor's lemniscate under the progress bar —
/// `UIWorldLoad.UpdateGamepadSquiggle` (`UIWorldLoad.cs:122-127`):
/// `new Vector2(cos(GlobalTimeWrappedHourly * 2π),
/// sin(GlobalTimeWrappedHourly * 2π * 2)) * new Vector2(30, 15) +
/// Vector2.UnitY * 20`.
///
/// The same expression is the fallback menu-cursor path when a page has no
/// interactive items (`Main.cs:51837-51841`) and the title screen's cursor
/// when `GamepadMainMenuHandler.CanRun` is still false
/// (`GamepadMainMenuHandler.cs:22-28`). `x = cos t`, `y = sin 2t` is the
/// lemniscate of Gerono, the infinity/figure-eight the owner saw.
pub(crate) fn squiggle_offset(global_time_wrapped_hourly: f32) -> [f32; 2] {
    let phase = global_time_wrapped_hourly * std::f32::consts::TAU;
    [phase.cos() * 30.0, (phase * 2.0).sin() * 15.0 + 20.0]
}

/// The link point the squiggle drives — `UIWorldLoad.cs:126`:
/// `new Vector2(Main.screenWidth, Main.screenHeight) / 2f + vector`. This is
/// the LOGICAL point (`Main.screenWidth/Height` under `SetZoom_UI`); the
/// navigator stores it multiplied by `Main.UIScale`
/// ([`squiggle_point_physical`]).
pub(crate) fn squiggle_point(global_time_wrapped_hourly: f32, screen: [f32; 2]) -> [f32; 2] {
    let offset = squiggle_offset(global_time_wrapped_hourly);
    [screen[0] / 2.0 + offset[0], screen[1] / 2.0 + offset[1]]
}

/// The link point in PHYSICAL pixels — `UILinkPointNavigator.SetPosition`
/// (`UILinkPointNavigator.cs:477-480`): `Points[ID].Position = Position *
/// Main.UIScale` applied to [`squiggle_point`] (`UIWorldLoad.cs:126`);
/// `Main.UIScale = max(1, screenHeight / 900)` in `Main.PreDrawMenu`
/// (`Main.cs:53686-53697`). `UILinkPointNavigator.Update` chases this in the
/// unscaled space (`Main.cs:18657-18658`), so the 5 px snap is physical
/// (c2626).
pub(crate) fn squiggle_point_physical(
    global_time_wrapped_hourly: f32,
    screen: [f32; 2],
    ui_scale: f32,
) -> [f32; 2] {
    let point = squiggle_point(global_time_wrapped_hourly, screen);
    [point[0] * ui_scale, point[1] * ui_scale]
}

/// `SetZoom_UI` / `SetZoom_Scaled(1 / UIScale)` (`PlayerInput.cs:2537-2540`,
/// `:2579-2587`): the menu draw reads `Main.mouseX/Y = (int)(_originalMouse *
/// (1 / UIScale))` where `_originalMouse` is the physical `PlayerInput.
/// MouseX/Y` cached at `PlayerInput.cs:905,923-926,936-941` — the logical
/// cursor `Main.DrawCursor` paints on the `UIScaleMatrix` grid (`Main.cs:
/// 53697`). `(int)` truncation matches `SetZoom_Scaled`'s cast.
pub(crate) fn cursor_logical(cursor: [f32; 2], ui_scale: f32) -> [f32; 2] {
    let inv = 1.0 / ui_scale.max(1e-6);
    [
        (cursor[0] * inv) as i32 as f32,
        (cursor[1] * inv) as i32 as f32,
    ]
}

/// `UILinkPointNavigator.Update`'s cursor chase (`UILinkPointNavigator.cs:
/// 394-417`), reached whenever `UsedMovementKey` is set:
/// `amount = 0.3f` (the port has no `InvisibleGamepadInMenus` arm — no
/// gamepad surface), `Vector2.Lerp(mouse, point, amount)`, then in the menu
/// (`Main.gameMenu`) each axis within 5 px snaps onto the point, and the
/// result is stored through the `(int)` truncation into `PlayerInput.MouseX/
/// MouseY` (`PlayerInput.cs:919-920` copies those into `Main.mouseX/Y`).
/// The update runs under `SetZoom_Unscaled` (`Main.cs:18657-18658`), so
/// every term here is a PHYSICAL pixel (the link point arrives from
/// [`squiggle_point_physical`]).
///
/// The first step seeds the cursor at the mouse, mirroring
/// `PlayerInput.MouseX/Y`'s last mouse-mode position before the gamepad
/// cursor takes over.
pub(crate) fn chase_cursor(cursor: [f32; 2], target: [f32; 2]) -> [f32; 2] {
    let mut next = [
        cursor[0] + (target[0] - cursor[0]) * 0.3,
        cursor[1] + (target[1] - cursor[1]) * 0.3,
    ];
    if (next[0] - target[0]).abs() <= 5.0 {
        next[0] = target[0];
    }
    if (next[1] - target[1]).abs() <= 5.0 {
        next[1] = target[1];
    }
    [next[0] as i32 as f32, next[1] as i32 as f32]
}

/// The per-frame geometry `UIGenProgressBar.DrawSelf` computes
/// (`UIGenProgressBar.cs:68-80`) — the inputs the deferred sprite draw will
/// consume at the S1-G-13 seam.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GenBarFrame {
    /// `(int)(_visualOverallProgress * (float)_longBarWidth)` after
    /// `DrawFilling2`'s even round-down (`:71`, `:127-130`).
    pub overall_width: i32,
    /// `(int)(_visualCurrentProgress * (float)_smallBarWidth)` after the
    /// same round-down (`:72`, `:127-130`).
    pub current_width: i32,
    /// The long bar's `Color.PackedValue` (`:74-77`): random-evil
    /// `4292696893`, crimson `4286836223`, corrupt `4283888223`.
    pub overall_color: u32,
    /// The small bar's fixed `Color.PackedValue = 4290947159` (`:79`).
    pub current_color: u32,
}

impl GenProgressBar {
    /// `SetProgress` (`UIGenProgressBar.cs:51-55`): only the targets move;
    /// the visual pair follows on the next draw (`:68-69`). Current first,
    /// overall second — the source's assignment order.
    pub(crate) fn set_progress(&mut self, overall_progress: f32, current_progress: f32) {
        self.target_current_progress = current_progress;
        self.target_overall_progress = overall_progress;
    }

    /// `DrawSelf`'s math head (`UIGenProgressBar.cs:61-80`) minus the
    /// `spriteBatch.Draw` calls (deferred to S1-G-13). `evil_crimson` =
    /// `WorldGen.crimson`, `random_evil` = `WorldGen.generatingRandomEvil`
    /// (`:61-62`); on a drunk world (`:63-67`) the pair is re-rolled from
    /// `Main.rand` on every draw — outer `Next(2)`, then `Next(2)`/`Next(4)`
    /// only when it returns 0 — so the bar flickers (`rand` = `Main.rand`).
    pub(crate) fn draw_frame(
        &mut self,
        evil_crimson: bool,
        random_evil: bool,
        drunk_world_gen: bool,
        rand: &mut tr_core::UnifiedRandom,
    ) -> GenBarFrame {
        // `:61-67` — the drunk-world flicker, in C# call order (the outer
        // `Next(2)` is spent on every drunk draw even when it is non-zero).
        let (mut evil_crimson, mut random_evil) = (evil_crimson, random_evil);
        if drunk_world_gen && rand.next_max(2) == 0 {
            evil_crimson = rand.next_max(2) == 0;
            random_evil = rand.next_max(4) == 0;
        }
        // `:68-69` — the 1.4.5.8 version copies the targets verbatim.
        self.visual_overall_progress = self.target_overall_progress;
        self.visual_current_progress = self.target_current_progress;
        // `:71-72` — float multiply, C# `(int)` truncation toward zero.
        let completed_width = (self.visual_overall_progress * LONG_BAR_WIDTH as f32) as i32;
        let completed_width2 = (self.visual_current_progress * SMALL_BAR_WIDTH as f32) as i32;
        GenBarFrame {
            overall_width: filling_even_width(completed_width),
            current_width: filling_even_width(completed_width2),
            // `:74-77` — flag2 ? 4292696893 : (flag ? 4286836223 : 4283888223).
            overall_color: if random_evil {
                4292696893
            } else if evil_crimson {
                4286836223
            } else {
                4283888223
            },
            current_color: 4290947159, // `:79`
        }
    }
}

/// `DrawFilling2`'s head (`UIGenProgressBar.cs:127-130`): an odd completed
/// width loses one pixel so the fill stays on 2 px steps. (`DrawFilling`,
/// `:99-102`, rounds the same way.)
pub(crate) fn filling_even_width(completed_width: i32) -> i32 {
    if completed_width % 2 != 0 {
        completed_width - 1
    } else {
        completed_width
    }
}

/// `Color.Lerp(value1, value2, amount)` (XNA) as the bars use it —
/// `Color.Lerp(color, Color.Black, 0.5f)` (`UIGenProgressBar.cs:78`, `:80`):
/// a per-byte `MathHelper.Lerp` (unclamped float lerp) truncated to byte by
/// the `Color(byte, byte, byte, byte)` ctor. The packed values are XNA's
/// ABGR (`0xAARRGGBB` reversed in memory).
pub(crate) fn lerp_color_packed(value1: u32, value2: u32, amount: f32) -> u32 {
    let mut out = 0u32;
    for shift in [0, 8, 16, 24] {
        let a = ((value1 >> shift) & 0xFF) as f32;
        let b = ((value2 >> shift) & 0xFF) as f32;
        let lerped = (a + (b - a) * amount) as u8;
        out |= (lerped as u32) << shift;
    }
    out
}

/// `UIWorldLoad`'s state (`UIWorldLoad.cs:16-137`): the progress bar, the
/// cached `_progress` reference (taken once per `Draw`, `:69`), the
/// `QueuedAbort` flag the Update's Inventory trigger sets (`:54-58`, on
/// `WorldGenerator.CurrentController`), and the bar's vertical position the
/// Update lerps by screen height (`:60-61`).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct WorldLoadState {
    /// `_progressBar` (`:18`).
    pub bar: GenProgressBar,
    /// `_progress` (`:22`) — `None` while `WorldGenerator.
    /// CurrentGenerationProgress` is null; `Draw` then skips the whole
    /// screen (`:70-73`).
    pub progress: Option<GenerationProgress>,
    /// `WorldGenerator.CurrentController.QueuedAbort` (`:54-58`, read at
    /// `:86`). The controller itself (the abortable worldgen thread) is the
    /// deferred piece; the flag's UI behaviour is ported here.
    pub queued_abort: bool,
    /// `_progressBar.Top.Pixels` — 270 from the ctor (`:26`), re-lerped
    /// every Update (`:60`).
    pub bar_top: f32,
    /// `_progressMessage.Top.Pixels` — always `bar_top - 70` (`:31`, `:61`).
    pub message_top: f32,
    /// The secret-seed message overrides' inputs (`UIWorldLoad.cs:93-116`),
    /// resolved from the live job's seed at start (`WorldGen.Reset`).
    pub flags: WorldLoadFlags,
    /// A08-0050 — `UIWorldGenDebug`'s own `UIGenProgressBar`/`UIHeader`
    /// children (`UIWorldGenDebug.cs:878-896`) read `WorldGen.drunkWorldGen`
    /// for the bar flicker (`UIGenProgressBar.cs:63-67`) but never the
    /// `UIWorldLoad.DrawSelf` drunk/bees/get-good text overrides
    /// (`UIWorldLoad.cs:93-116`). The debug overlay state sets this so only
    /// the message overrides are skipped while `flags.drunk_world_gen` still
    /// drives the bar.
    pub suppress_message_overrides: bool,
    /// `WorldGen.crimson` (`UIGenProgressBar.cs:61`) — the bar's colour pick.
    pub evil_crimson: bool,
    /// `WorldGen.generatingRandomEvil` (`UIGenProgressBar.cs:62`).
    pub random_evil: bool,
    /// The gamepad cursor's position in PHYSICAL pixels — `PlayerInput.
    /// MouseX/MouseY`, the unscaled space `UILinkPointNavigator.Update`
    /// chases in (`PlayerInput.cs:919-920` copies those into `Main.mouseX/Y`,
    /// drawn by `Main.DrawCursor`, `Main.cs:49320-49387`, as the logical
    /// `cursor_logical` of the current `ui_scale`). The lemniscate link point
    /// chases it every frame while `used_movement_key` (c2625/c2626).
    pub cursor: [f32; 2],
    /// A movement key has set `UsedMovementKey` (`KeyConfiguration.cs:41-44`),
    /// so the cursor follows the link point. The key arm only arms this; the
    /// per-frame [`WorldLoadState::tick_cursor`] runs the lerp/chase. The
    /// sticky latch is [`Self::used_movement_key`]; a key-up seam does not
    /// clear either flag (`App::front_release_key` is a no-op, c2152/c2154).
    pub cursor_active: bool,
    /// `PlayerInput.Triggers.Current.UsedMovementKey` (`TriggersSet.cs:13`,
    /// `KeyConfiguration.cs:41-44`): the STICKY latch, **true by default**
    /// (`TriggersSet.UsedMovementKey = true`). `TriggersSet.Reset` (`:741-748`)
    /// clears only `KeyStatus`; the flag is cleared only by mouse input
    /// (`PlayerInput.cs:1424-1464`), the revert-to-mouse mode (`:124-133`) or
    /// the rebind lock (`:886-889`), never by a movement-key release (c2625).
    pub used_movement_key: bool,
    /// `PlayerInput.SettingsForUI.ShowGamepadCursor` (`PlayerInput.cs:72-86`)
    /// — whether `Main.DrawCursor`'s gamepad branch (`Main.cs:49337-49380`)
    /// runs. The port never reports a gamepad (c1135 keyboard stand-in), so
    /// the loading screen starts in gamepad-cursor mode and falls back to the
    /// mouse cursor on mouse input, matching C#'s
    /// `CurrentInputMode = InputMode.Mouse` (`PlayerInput.cs:1462`).
    pub show_gamepad_cursor: bool,
    /// `Main.UIScale` (`Main.cs:53686-53697`: `UIScale = max(1, screenHeight /
    /// 900)` clamped by the setter to `UIScaleMax`, `Main.cs:2762-2782`),
    /// fed from the physical screen size by [`Self::update_layout`]. The
    /// link point is stored physical (`SetPosition` multiplies by UIScale,
    /// `UILinkPointNavigator.cs:477-480`) and the chase runs in physical px
    /// (`:394-417`, `Main.cs:18657-18658`); `draw_cursor` converts back to
    /// the logical grid (`PlayerInput.cs:2537-2540`, `:2579-2587`) (c2626).
    pub ui_scale: f32,
    /// `Main.cursorScale` (`Main.cs:52491`) captured from `App.cursor` when the
    /// cursor is armed; the gamepad draw uses it (`Main.cs:48041`).
    pub cursor_scale: f32,
    /// `Main.MouseBorderColor` (`Main.cs:66514`, default `(64,64,64,64)`):
    /// the gamepad `DrawThickCursor` ring tint (`Main.cs:48126-48129`).
    pub mouse_border_color: [u8; 4],
    /// `UILinkPointNavigator.Points[3000].Position` in physical px — the
    /// lemniscate link point `UIWorldLoad.UpdateGamepadSquiggle`
    /// (`UIWorldLoad.cs:119-127`, `SetPosition` scales by `Main.UIScale`)
    /// wrote at the end of the previous frame's `DrawSelf`. The Update-phase
    /// chase (`UILinkPointNavigator.Update`, `Main.cs:18658`) lerps toward
    /// THIS stored point, so the drawn cursor trails the squiggle by one
    /// frame exactly as in the C# (c1146/c1147).
    pub squiggle_target: [f32; 2],
    /// `UIWorldGenDebug`'s pass-list `UIScrollbar._isHoveringOverHandle`
    /// latch (`UIScrollbar.cs:25,116-121`): the overlay draw recomputes the
    /// handle hover each frame and plays sound 12 on the false→true edge
    /// (c23657/c23658).
    pub worldgen_scroll_handle_hover: bool,
}

/// The secret-seed message overrides `DrawSelf` reads (`UIWorldLoad.cs:93`,
/// `:104`, `:108`): `WorldGen.drunkWorldGen` (also `WorldGen.drunkWorldGenText`:
/// `WorldGen.Reset` sets `drunkWorldGenText = drunkWorldGen`,
/// `WorldGen.cs:11164`) / `notTheBees` / `getGoodWorldGen` plus the two gates
/// (`placingTraps`, `noTrapsWorldGen`) and `Main.zenithWorld`. The drunk
/// random-digit message (`:93-103`) and the bar's drunk evil flicker
/// (`UIGenProgressBar.cs:63-67`) roll the bare `Main.rand` in source order.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct WorldLoadFlags {
    pub drunk_world_gen: bool,
    pub not_the_bees: bool,
    pub get_good_world_gen: bool,
    pub no_traps_world_gen: bool,
    pub placing_traps: bool,
    pub zenith_world: bool,
    /// `WorldGen.tenthAnniversaryWorldGen` — `UIHeader.DrawSelf`'s HotPink
    /// arm (`UIHeader.cs:54-57`).
    pub tenth_anniversary_world_gen: bool,
}

impl WorldLoadState {
    /// The `UIWorldLoad` ctor (`UIWorldLoad.cs:24-35`): bar top 270, the
    /// message header copies the style 70 px above (`:30-31`).
    pub(crate) fn new() -> Self {
        Self {
            bar_top: 270.0,
            message_top: 200.0,
            // `Main.UIScale` identity until `update_layout` derives it from
            // the physical screen height (`Main.cs:53686-53697`).
            ui_scale: 1.0,
            // `Main.cursorScale` at the source's post-first-`CursorColor`
            // 0.6 alpha floor: `0.6 * 0.3 + 0.7 + 0.1` (`Main.cs:52487`,
            // `:52491`). Replaced with the live `App.cursor.scale()` when the
            // cursor is armed.
            cursor_scale: 0.98,
            // `TriggersSet.UsedMovementKey = true` (`TriggersSet.cs:13`):
            // the chase runs from the first tick until mouse input clears it.
            used_movement_key: true,
            // ShowGamepadCursor for the keyboard stand-in (c1135).
            show_gamepad_cursor: true,
            // `Main.MouseBorderColor` default (`Main.cs:66514`).
            mouse_border_color: [64, 64, 64, 64],
            ..Self::default()
        }
    }

    /// `Main.UIScale` with the 1.0 identity guard for a `Default`-built
    /// state (the real ctor always runs [`Self::new`]).
    fn ui_scale_or_one(&self) -> f32 {
        if self.ui_scale > 0.0 {
            self.ui_scale
        } else {
            1.0
        }
    }

    /// The key arm's half — `KeyConfiguration.cs:41-44` sets
    /// `UsedMovementKey`, and `PlayerInput.MouseX/Y` seeds at the mouse's last
    /// position (`PlayerInput.cs:1424-1427`). Only arms the cursor; the
    /// per-frame [`Self::tick_cursor`] owns the chase.
    ///
    /// `PlayerInput.MouseX/Y` is physical (`MouseInput` stores
    /// `MouseInfo * RawMouseScale`, `PlayerInput.cs:1424-1427`), so the
    /// logical `mouse` is multiplied by `ui_scale` here (c2626). The seed
    /// only runs when coming back from mouse mode
    /// (`!show_gamepad_cursor`, the port's `CurrentInputMode == Mouse`): the
    /// `UsedMovementKey` latch is sticky (`TriggersSet.cs:13`, `:741-748`), so
    /// a later press in gamepad-cursor mode never teleports back to the mouse.
    pub(crate) fn activate_cursor(
        &mut self,
        mouse: [f32; 2],
        scale: f32,
        mouse_border_color: [u8; 4],
    ) {
        if !self.show_gamepad_cursor {
            let uis = self.ui_scale_or_one();
            self.cursor = [
                (mouse[0] * uis) as i32 as f32,
                (mouse[1] * uis) as i32 as f32,
            ];
        }
        self.used_movement_key = true;
        self.cursor_active = true;
        self.show_gamepad_cursor = true;
        self.cursor_scale = scale;
        self.mouse_border_color = mouse_border_color;
    }

    /// Clears the sticky `UsedMovementKey` latch — `PlayerInput.cs:1460-1464`
    /// (mouse input), `:124-133` (revert-to-mouse mode) and `:886-889` (the
    /// rebind lock) — and leaves gamepad-cursor mode (`InputMode.Mouse`,
    /// `:1462`: `ShowGamepadCursor` is false, `PlayerInput.cs:72-86`). Called
    /// from `App::clear_world_load_movement_latch` on mouse motion / button
    /// press (c2152/c2154).
    pub(crate) fn clear_used_movement_key(&mut self) {
        self.used_movement_key = false;
        self.cursor_active = false;
        self.show_gamepad_cursor = false;
    }

    /// The per-frame chase — `UILinkPointNavigator.Update`
    /// (`UILinkPointNavigator.cs:394-417`) toward the link point
    /// `UIWorldLoad.UpdateGamepadSquiggle` sets (`UIWorldLoad.cs:122-127`,
    /// `UILinkPointNavigator.SetPosition`: `Position * Main.UIScale`,
    /// `:477-480`).
    ///
    /// `screen` is the logical `Main.screenWidth/Height` (after
    /// `SetZoom_UI`), so the squiggle point is logical and is scaled by
    /// `ui_scale` here; the lerp/5 px snap/`(int)` then run in physical px
    /// against the physical `PlayerInput.MouseX/Y` (`Main.cs:18657-18658`
    /// runs the update under `SetZoom_Unscaled`). Runs every tick while the
    /// sticky `used_movement_key` latch is set — a movement-key release does
    /// not clear it (c2625/c2626).
    pub(crate) fn tick_cursor(&mut self, global_time_wrapped_hourly: f32, screen: [f32; 2]) {
        if !self.used_movement_key && !self.cursor_active {
            return;
        }
        self.cursor = chase_cursor(
            self.cursor,
            squiggle_point_physical(
                global_time_wrapped_hourly,
                screen,
                self.ui_scale_or_one(),
            ),
        );
    }

    /// `UIWorldLoad.UpdateGamepadSquiggle` (`UIWorldLoad.cs:122-127`): stores
    /// the lemniscate link-point 3000 position for the current
    /// `GlobalTimeWrappedHourly`, scaled to physical px (`SetPosition`
    /// multiplies by `Main.UIScale`, `UILinkPointNavigator.cs:477-480`). Runs
    /// at the END of the loading screen's draw (`DrawSelf`'s `:119`), so the
    /// next Update's chase targets the point this frame drew (c1146/c1147).
    pub(crate) fn update_gamepad_squiggle(
        &mut self,
        global_time_wrapped_hourly: f32,
        screen: [f32; 2],
    ) {
        self.squiggle_target = squiggle_point_physical(
            global_time_wrapped_hourly,
            screen,
            self.ui_scale_or_one(),
        );
    }

    /// The Update-phase chase (`UILinkPointNavigator.Update`,
    /// `UILinkPointNavigator.cs:394-417`, called from `Main.cs:18658` before
    /// the draw): one 0.3 lerp toward the link point the previous draw stored
    /// in [`Self::squiggle_target`]. Runs once per Update tick from
    /// `update_world_load`, NOT from the draw pass (c1147).
    pub(crate) fn tick_cursor_chase(&mut self) {
        if !self.used_movement_key && !self.cursor_active {
            return;
        }
        self.cursor = chase_cursor(self.cursor, self.squiggle_target);
    }

    /// `Update`'s screen-height lerp (`UIWorldLoad.cs:60-61`):
    /// `MathHelper.Lerp(270, 370, Utils.GetLerpValue(600, 700,
    /// Main.screenHeight, clamped: true))`, message 70 px above.
    /// `screen_height` is the physical screen height (`Main.screenHeight`
    /// under `SetZoom_Unscaled` during `Update`, `Main.cs:18657`); it also
    /// derives `Main.UIScale = num` (`Main.cs:53686-53697`), written through
    /// the setter that clamps to `Main.UIScaleMax` (`Main.cs:2762-2782`) —
    /// [`uistate::front_grid`]'s scale — for the physical link-point chase
    /// (c2626). A08-0411.
    pub(crate) fn update_layout(&mut self, screen_width: f32, screen_height: f32) {
        let t = get_lerp_value(600.0, 700.0, screen_height, true);
        self.bar_top = 270.0 + (370.0 - 270.0) * t;
        self.message_top = self.bar_top - 70.0;
        self.ui_scale = uistate::front_grid(screen_width, screen_height).2;
    }

    /// `Draw`'s progress latch (`UIWorldLoad.cs:69`): `_progress =
    /// WorldGenerator.CurrentGenerationProgress`. `None` hides the screen
    /// (`:70-73` — `base.Draw` only runs when the snapshot exists).
    pub(crate) fn set_progress(&mut self, progress: Option<GenerationProgress>) {
        self.progress = progress;
    }

    /// Whether `Draw` renders anything (`UIWorldLoad.cs:70-73`).
    pub(crate) fn draws(&self) -> bool {
        self.progress.is_some()
    }

    /// `DrawSelf`'s message assembly + `SetProgress` feed
    /// (`UIWorldLoad.cs:78-116`), in source order: the snapshot's fields
    /// (zero/empty when null, `:78-85`), the `UI.Canceling` override when
    /// the abort is queued (`:86-89`), the bar feed (`:91`), the drunk
    /// random-digit override (`:93-103`, rolls the bare `Main.rand`), then
    /// the secret-seed overrides — bees (`:104-107`) and the get-good
    /// reversal (`:108-116`). `Main.gameTips` (`:117-118`) is research-19
    /// M3, out of this round's scope.
    pub(crate) fn draw_self_message(
        &mut self,
        flags: WorldLoadFlags,
        rand: &mut tr_core::UnifiedRandom,
    ) -> String {
        let (overall, current, mut text) = match &self.progress {
            Some(p) => (p.total_progress as f32, p.value as f32, p.message.clone()),
            None => (0.0, 0.0, String::new()),
        };
        if self.progress.is_some() && self.queued_abort {
            // `:86-89` — Language.GetTextValue("UI.Canceling").
            text = crate::lang::text("UI.Canceling");
        }
        // `:91-92` — the bar feed and the header text land before the
        // secret-seed overrides rewrite the header only.
        self.bar.set_progress(overall, current);
        // A08-0050 — the `UIWorldLoad.DrawSelf` secret-seed message overrides
        // (`:93-116`); `UIWorldGenDebug`'s own header keeps the pass `Message`
        // (`UIWorldGenDebug.cs:896`) while its bar still reads the drunk flag.
        if !self.suppress_message_overrides {
            if flags.drunk_world_gen && !flags.placing_traps && !flags.get_good_world_gen {
                // `:93-103` — the drunk-world text: one `Main.rand.Next(999999999)`
                // digit run, then three `Next(2) == 0` gates that each append
                // another `Next(999999999)` (rolls in source order).
                text = rand.next_max(999999999).to_string();
                for _ in 0..3 {
                    if rand.next_max(2) == 0 {
                        text.push_str(&rand.next_max(999999999).to_string());
                    }
                }
            }
            if flags.not_the_bees && !flags.zenith_world {
                // `:104-107`.
                text = crate::lang::text("UI.WorldGenEasterEgg_GeneratingBees");
            }
            if flags.get_good_world_gen && (!flags.no_traps_world_gen || !flags.placing_traps) {
                // `:108-116` — the message reversed character by character.
                // The C# walks UTF-16 code units (`Text.Substring(num, 1)`);
                // `chars()` walks Unicode scalars — they differ only on
                // surrogate-pair characters (emoji etc.), which the gen
                // messages never contain (ANALYSIS "The loading screen").
                text = text.chars().rev().collect();
            }
        }
        text
    }

    /// `GetStatusText` (`UIWorldLoad.cs:129-136`): `"{0:0.0%} - {Message} -
    /// {1:0.0%}"`, or `"0.0% - ... - 0.0%"` with no snapshot. C#
    /// `string.Format` runs under `Thread.CurrentThread.CurrentCulture`, which
    /// `LanguageManager.SetLanguage` sets to the active game culture
    /// (`LanguageManager.cs:95-98`), so both percentages follow the active
    /// culture's decimal separator (`format_percent_for_culture`).
    pub(crate) fn status_text(&self) -> String {
        let culture = crate::lang::active_culture();
        let pct = |value: f64| {
            tr_core::generation_progress::format_percent_for_culture(value, culture)
        };
        match &self.progress {
            None => format!("{} - ... - {}", pct(0.0), pct(0.0)),
            Some(p) => format!(
                "{} - {} - {}",
                pct(p.total_progress),
                p.message,
                pct(p.value)
            ),
        }
    }
}

/// .NET's `"0.0%"` custom format on the progress doubles
/// (`UIWorldLoad.cs:133`, `:135`): ×100, one decimal, `%` appended, under the
/// default (en-US) separator. .NET rounds the scaled value half-away-from-zero
/// — a tie IS representable (e.g. `0.0625` → `6.25%` → `"6.3%"`), where
/// Rust's `{:.1}` half-to-even would print `"6.2%"`. The status text and the
/// `Message` `{0:0.0%}` substitution ride the same maths through
/// [`tr_core::generation_progress::format_percent_for_culture`] with the
/// active game culture.
#[cfg(test)]
pub(crate) fn format_percent_tenth(value: f64) -> String {
    tr_core::generation_progress::format_percent(value)
}

// --- The draw (UIWorldLoad.Draw + UIGenProgressBar.DrawSelf) ------------------

use tr_render::SpriteRenderer;

use crate::assets;

use super::color;
use super::text::{font_width, push_font_text};
use super::uistate::{self, Style};

/// `UIWorldLoad.Draw` + `DrawSelf` + the `UIGenProgressBar`/`UIHeader`
/// children (`UIWorldLoad.cs:67-120`, `UIGenProgressBar.cs:57-95`,
/// `UIHeader.cs:46-62`). The frame has already latched the progress
/// snapshot and run `draw_self_message` (the `SetProgress` feed + the
/// message overrides); this paints the bar and the header.
///
/// Both drunk-world `Main.rand` consumers run here in source order: the
/// random-digit message (`UIWorldLoad.cs:93-103`, inside `draw_self_message`)
/// first, then the bar's evil flicker (`UIGenProgressBar.cs:63-67`, inside
/// `draw_frame`) when the bar draws.
///
/// A08-0412 — `UIGenProgressBar.DrawSelf` wraps its whole body (drunk flicker
/// included) in the four-texture `IsLoaded` gate (`UIGenProgressBar.cs:59`), so
/// a missing `Outer_*` sheet skips both the bar fills/frame and the roll.
pub(crate) fn draw(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    state: &mut WorldLoadState,
    screen: glam::Vec2,
    rand: &mut tr_core::UnifiedRandom,
) {
    // `UIWorldLoad.Draw`'s null gate (`:70-73`): no snapshot, nothing draws.
    if !state.draws() {
        return;
    }
    // The message `DrawSelf` assembled (the bar feed already ran in
    // `draw_self_message`; re-run it here so the draw owns the header text
    // exactly as the C# `DrawSelf` does, `:91-92`).
    let text = state.draw_self_message(state.flags, rand);
    // A08-0412 — `UIGenProgressBar.DrawSelf`'s `IsLoaded` gate
    // (`UIGenProgressBar.cs:59`): everything inside runs only when all four
    // Outer_* sheets are loaded; otherwise the drunk flicker makes no roll.
    if bar_textures_loaded(lookups) {
        // The bar's resolved geometry (`UIGenProgressBar.DrawSelf`, `:61-80`).
        let frame = state.bar.draw_frame(
            state.evil_crimson,
            state.random_evil,
            state.flags.drunk_world_gen,
            rand,
        );

        // `UIGenProgressBar.Recalculate` (`:42-49`): 612x70, HAlign 0.5 /
        // VAlign 0 (`UIWorldLoad.cs:27-28`), Top = bar_top. The parent is the
        // screen rect (`UIState`'s full-screen root).
        let bar_rect = uistate::resolve(
            super::state_root::root_rect([0.0, 0.0, screen.x, screen.y]), // `UIState.cs:9-11`
            Style::px(0.0),
            Style::px(state.bar_top),
            Style::px(612.0),
            Style::px(70.0),
            0.5,
            0.0,
            0.0,
            0.0,
            screen.x,
            [0.0; 4],
        );
        draw_bar(r, lookups, bar_rect, frame);
    }

    // `UIHeader` (`UIWorldLoad.cs:30-31`): CopyStyle the bar, Top -= 70;
    // the Text setter measures the Death font (`UIHeader.cs:25-27`) so the
    // header's own width is the text width, HAlign 0.5 centres it.
    let header_w = match &lookups.death_font {
        Some(f) => font_width(f, &text, 1.0),
        None => r.text_width(&text, 1.0),
    };
    let header_rect = uistate::resolve(
        super::state_root::root_rect([0.0, 0.0, screen.x, screen.y]), // `UIState.cs:9-11`
        Style::px(0.0),
        Style::px(state.message_top),
        Style::px(header_w),
        Style::px(0.0),
        0.5,
        0.0,
        0.0,
        0.0,
        screen.x,
        [0.0; 4],
    );
    draw_header(
        r,
        lookups,
        header_rect,
        &text,
        state.flags.tenth_anniversary_world_gen && !state.flags.zenith_world,
    );
}

/// C#'s `(int)` truncation of the bar origin (`UIGenProgressBar.cs:81-82`,
/// `:131`: `(int)topLeft.X/Y` and `GetDimensions().ToRectangle()`).
fn bar_origin(rect: [f32; 4]) -> [f32; 2] {
    [rect[0].trunc(), rect[1].trunc()]
}

/// The outer-frame pick (`UIGenProgressBar.cs:84-91`): random evil ? Random
/// (index 2) : crimson ? Crimson (index 1) : Corrupt (index 0), keyed on the
/// packed bar colour (`:74-77`).
fn outer_frame_index(overall_color: u32) -> usize {
    if overall_color == 4292696893 {
        2 // Random
    } else if overall_color == 4286836223 {
        1 // Crimson
    } else {
        0 // Corrupt
    }
}

/// `UIGenProgressBar.DrawSelf`'s four-texture `IsLoaded` gate
/// (`UIGenProgressBar.cs:59`): the bar (fills, outer frame, lower strip) and
/// its drunk-world flicker roll run only when all four `Outer_*` sheets are
/// loaded. A08-0412.
pub(crate) fn bar_textures_loaded(lookups: &assets::Lookups) -> bool {
    lookups.worldgen_outer.iter().all(|s| s.is_some())
}

/// `UIGenProgressBar.DrawSelf`'s sprite half (`UIGenProgressBar.cs:57-95`):
/// the two `DrawFilling2` bars, then the outer frame + the lower strip.
fn draw_bar(r: &mut SpriteRenderer, lookups: &assets::Lookups, rect: [f32; 4], frame: GenBarFrame) {
    // C# truncates the bar origin at every use: `DrawFilling2` casts each
    // `(int)topLeft.X/Y` (`:131-133`) and the frame comes from
    // `GetDimensions().ToRectangle()` (`:81-82`, `(int)` on X/Y). An odd
    // screen width puts X at `(screenW - 612) / 2 = N.5`, which the source
    // snaps DOWN, so truncate once here (`.trunc()` == `(int)` for these
    // non-negative coords) and let the integer offsets stay integral.
    let [x, y] = bar_origin(rect);
    // `:74-78` — the long bar: filled = the evil colour, separator =
    // Lerp(color, Black, 0.5), empty = (48,48,48). DrawFilling2 at
    // topLeft + (20,40), height 16, total 570.
    let overall = color::tint(packed_rgba(frame.overall_color));
    let overall_sep = color::tint(packed_rgba(lerp_color_packed(
        frame.overall_color,
        0xFF000000,
        0.5,
    )));
    draw_filling2(
        r,
        [x + 20.0, y + 40.0],
        16,
        frame.overall_width,
        LONG_BAR_WIDTH,
        overall,
        overall_sep,
        color::tint([48, 48, 48, 255]),
    );
    // `:79-80` — the small bar: fixed colour, empty = (33,33,33),
    // topLeft + (50,60), height 8, total 508.
    let current = color::tint(packed_rgba(frame.current_color));
    let current_sep = color::tint(packed_rgba(lerp_color_packed(
        frame.current_color,
        0xFF000000,
        0.5,
    )));
    draw_filling2(
        r,
        [x + 50.0, y + 60.0],
        8,
        frame.current_width,
        SMALL_BAR_WIDTH,
        current,
        current_sep,
        color::tint([33, 33, 33, 255]),
    );
    // `:81-84` — the outer frame at (rect.X - 8, rect.Y), the lower strip
    // at + (44,60). The frame pick: random ? Random : crimson ? Crimson :
    // Corrupt (`:83`).
    let outer_idx = outer_frame_index(frame.overall_color);
    if let Some(sheet) = lookups.worldgen_outer[outer_idx] {
        super::push_whole(
            r,
            lookups,
            &sheet,
            [x - 8.0, y, sheet.width as f32, sheet.height as f32],
            [1.0, 1.0, 1.0, 1.0],
        );
    }
    if let Some(sheet) = lookups.worldgen_outer[3] {
        super::push_whole(
            r,
            lookups,
            &sheet,
            [
                x - 8.0 + 44.0,
                y + 60.0,
                sheet.width as f32,
                sheet.height as f32,
            ],
            [1.0, 1.0, 1.0, 1.0],
        );
    }
}

/// `DrawFilling2` (`UIGenProgressBar.cs:125-134`): three `MagicPixel`
/// rects — the filled span, the empty remainder, the 2 px separator at the
/// boundary. The even round-down already ran in `draw_frame`.
#[allow(clippy::too_many_arguments)]
fn draw_filling2(
    r: &mut SpriteRenderer,
    top_left: [f32; 2],
    height: i32,
    completed_width: i32,
    total_width: i32,
    filled: [f32; 4],
    separator: [f32; 4],
    empty: [f32; 4],
) {
    let (x, y) = (top_left[0], top_left[1]);
    let h = height as f32;
    // `:131` — the filled span.
    r.push_ui_rect([x, y], [completed_width as f32, h], filled);
    // `:132` — the empty remainder.
    r.push_ui_rect(
        [x + completed_width as f32, y],
        [(total_width - completed_width) as f32, h],
        empty,
    );
    // `:133` — the 2 px separator at the boundary.
    r.push_ui_rect([x + completed_width as f32 - 2.0, y], [2.0, h], separator);
}

/// `UIHeader.DrawSelf`'s colour pass (`UIHeader.cs:54-61`): HotPink on the
/// tenth-anniversary seed when not zenith, else White.
fn header_colour(hot_pink: bool) -> [f32; 4] {
    // `Color.HotPink` = (255, 105, 180, 255) (XNA's named colour).
    if hot_pink {
        color::tint([255, 105, 180, 255])
    } else {
        [1.0, 1.0, 1.0, 1.0]
    }
}

/// `UIHeader.DrawSelf`'s five text passes (`UIHeader.cs:46-62`): the four
/// ±1.2 px black corner passes (`:50-53`), then the colour pass (`:56`/`:60`)
/// at the origin. An empty text pushes nothing (`DrawString("")` draws no
/// glyphs).
fn header_passes(text: &str, x: f32, y: f32, hot_pink: bool) -> Vec<([f32; 2], [f32; 4])> {
    if text.is_empty() {
        return Vec::new();
    }
    let num = 1.2f32;
    let black = [0.0, 0.0, 0.0, 1.0];
    vec![
        ([x - num, y - num], black),
        ([x + num, y - num], black),
        ([x - num, y + num], black),
        ([x + num, y + num], black),
        ([x, y], header_colour(hot_pink)),
    ]
}

/// `UIHeader.DrawSelf` (`UIHeader.cs:46-62`): the four ±1.2 px black corner
/// passes, then the colour on top — White, or HotPink on the
/// tenth-anniversary seed when not zenith (`:54-57`). The Death font, or
/// the bitmap fallback.
fn draw_header(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    rect: [f32; 4],
    text: &str,
    hot_pink: bool,
) {
    for (pos, c) in header_passes(text, rect[0], rect[1], hot_pink) {
        match &lookups.death_font {
            Some(f) => push_font_text(r, f, pos[0], pos[1], 1.0, c, text),
            None => r.push_text(pos[0], pos[1], 1.0, c, text),
        }
    }
}

/// `Main.DrawMenu`'s cursor tail (`Main.cs:53273`) for the loading screen: the
/// gamepad cursor (`Main.DrawCursor`'s gamepad branch, `Main.cs:49337-49380`)
/// at the position the lemniscate chase holds in the state. Gated on
/// `ShowGamepadCursor` (`PlayerInput.cs:72-86`), not on `UsedMovementKey`:
/// the cursor draws from the start for a gamepad user (keyboard stand-in,
/// c1135) and yields to the standard mouse cursor on mouse input. The state
/// cursor is physical (`PlayerInput.MouseX/Y`); `SetZoom_UI`'s
/// `SetZoom_Scaled(1 / UIScale)` (`PlayerInput.cs:2537-2540`, `:2579-2587`)
/// truncates it back onto the logical draw grid (c2626).
pub(crate) fn draw_cursor(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    state: &WorldLoadState,
) {
    if !state.show_gamepad_cursor {
        return;
    }
    let pos = cursor_logical(state.cursor, state.ui_scale_or_one());
    // `DrawCursor`'s gamepad branch runs here with `smart = false` (the
    // loading screen has no smart cursor) and `flag = false`
    // (`UILinkPointNavigator` is not on this screen): the non-smart
    // `Cursors[15]` arm (`Main.cs:49375-49379`), which ignores
    // `GamepadCursorAlpha` (`Color.White`, `:49377`).
    super::cursor::draw_gamepad(
        r,
        lookups,
        glam::Vec2::new(pos[0], pos[1]),
        state.cursor_scale,
        state.mouse_border_color,
        false,
        false,
        1.0,
        glam::Vec2::ZERO,
        0.0,
    );
}

/// XNA `Color.PackedValue` is ABGR (`0xAABBGGRR`); the renderer tint wants
/// RGBA bytes. Unpack the four bytes in order.
fn packed_rgba(packed: u32) -> [u8; 4] {
    [
        (packed & 0xFF) as u8,
        ((packed >> 8) & 0xFF) as u8,
        ((packed >> 16) & 0xFF) as u8,
        ((packed >> 24) & 0xFF) as u8,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn progress(total: f64, value: f64, message: &str) -> GenerationProgress {
        GenerationProgress {
            total_progress: total,
            value,
            message: message.to_string(),
        }
    }

    /// A throwaway bare-`Main.rand` stream for the non-drunk draws (no roll).
    fn no_rand() -> tr_core::UnifiedRandom {
        tr_core::UnifiedRandom::new(0)
    }

    /// `SetProgress` (`:51-55`) moves targets only; the visual pair follows
    /// on the draw copy (`:68-69`) — the 1.4.5.8 "smoothing" is a verbatim
    /// assignment, pinned here so a later lerp cannot sneak in unnoticed.
    #[test]
    fn set_progress_moves_targets_and_draw_copies_verbatim() {
        let mut bar = GenProgressBar::default();
        bar.set_progress(0.25, 0.5);
        assert_eq!(bar.target_overall_progress, 0.25);
        assert_eq!(bar.target_current_progress, 0.5);
        assert_eq!(bar.visual_overall_progress, 0.0);
        assert_eq!(bar.visual_current_progress, 0.0);
        let frame = bar.draw_frame(false, false, false, &mut no_rand());
        assert_eq!(bar.visual_overall_progress, 0.25);
        assert_eq!(bar.visual_current_progress, 0.5);
        // `(int)(0.25 * 570) = 142` (even), `(int)(0.5 * 508) = 254`.
        assert_eq!(frame.overall_width, 142);
        assert_eq!(frame.current_width, 254);
    }

    /// `:71-72` truncation then `DrawFilling2`'s odd round-down
    /// (`:127-130`): `(int)(0.333 * 570) = 189 -> 188`,
    /// `(int)(0.333 * 508) = 169 -> 168`.
    #[test]
    fn widths_truncate_then_round_down_to_even() {
        let mut bar = GenProgressBar::default();
        bar.set_progress(0.333, 0.333);
        let frame = bar.draw_frame(false, false, false, &mut no_rand());
        assert_eq!(frame.overall_width, 188);
        assert_eq!(frame.current_width, 168);
        assert_eq!(filling_even_width(0), 0);
        assert_eq!(filling_even_width(1), 0);
        assert_eq!(filling_even_width(2), 2);
        assert_eq!(filling_even_width(571), 570);
    }

    /// Full progress fills the exact bar widths (`:71-72` at 1.0).
    #[test]
    fn full_progress_fills_the_bars() {
        let mut bar = GenProgressBar::default();
        bar.set_progress(1.0, 1.0);
        let frame = bar.draw_frame(false, false, false, &mut no_rand());
        assert_eq!(frame.overall_width, LONG_BAR_WIDTH);
        assert_eq!(frame.current_width, SMALL_BAR_WIDTH);
    }

    /// The packed-colour selection (`:74-79`): random evil wins over
    /// crimson; the small bar is fixed.
    #[test]
    fn bar_colors_match_the_packed_constants() {
        let mut bar = GenProgressBar::default();
        let corrupt = bar.draw_frame(false, false, false, &mut no_rand());
        assert_eq!(corrupt.overall_color, 4283888223);
        let crimson = bar.draw_frame(true, false, false, &mut no_rand());
        assert_eq!(crimson.overall_color, 4286836223);
        let random = bar.draw_frame(true, true, false, &mut no_rand());
        assert_eq!(random.overall_color, 4292696893);
        assert_eq!(random.current_color, 4290947159);
        // Color.Lerp(color, Color.Black, 0.5f) (`:78`, `:80`): each RGB
        // byte halves; Color.Black is (0,0,0,255) so alpha stays 255.
        let half = lerp_color_packed(corrupt.overall_color, 0xFF000000, 0.5);
        assert_eq!(
            half & 0xFF,
            ((corrupt.overall_color & 0xFF) as f32 * 0.5) as u32
        );
        assert_eq!((half >> 24) & 0xFF, 255);
    }

    /// The ctor + Update layout (`:26`, `:31`, `:60-61`): 270 at <=600 px,
    /// 370 at >=700 px, the clamped midpoint 320 at 650; the message header
    /// always rides 70 px above.
    #[test]
    fn layout_lerps_270_to_370_over_screen_height() {
        let mut state = WorldLoadState::new();
        assert_eq!(state.bar_top, 270.0);
        assert_eq!(state.message_top, 200.0);
        state.update_layout(800.0, 500.0);
        assert_eq!(state.bar_top, 270.0);
        state.update_layout(800.0, 650.0);
        assert_eq!(state.bar_top, 320.0);
        assert_eq!(state.message_top, 250.0);
        state.update_layout(800.0, 800.0);
        assert_eq!(state.bar_top, 370.0);
        assert_eq!(state.message_top, 300.0);
    }

    /// `Draw`'s null gate (`:69-73`) and `DrawSelf`'s zero defaults
    /// (`:78-80`): no snapshot -> nothing draws, the bar still receives
    /// (0, 0) when DrawSelf runs.
    #[test]
    fn null_progress_hides_the_screen_and_zeroes_the_bar() {
        let mut state = WorldLoadState::new();
        assert!(!state.draws());
        let text = state.draw_self_message(WorldLoadFlags::default(), &mut no_rand());
        assert_eq!(text, "");
        assert_eq!(state.bar.target_overall_progress, 0.0);
        assert_eq!(state.bar.target_current_progress, 0.0);
        state.set_progress(Some(progress(0.5, 0.25, "Generating")));
        assert!(state.draws());
    }

    /// `DrawSelf`'s feed + message (`:83-92`): the snapshot's floats reach
    /// the bar, the message is the pass label.
    #[test]
    fn draw_self_feeds_the_bar_and_message() {
        let mut state = WorldLoadState::new();
        state.set_progress(Some(progress(0.5, 0.25, "Generating structures")));
        let text = state.draw_self_message(WorldLoadFlags::default(), &mut no_rand());
        assert_eq!(text, "Generating structures");
        assert_eq!(state.bar.target_overall_progress, 0.5);
        assert_eq!(state.bar.target_current_progress, 0.25);
    }

    /// The `UI.Canceling` override (`:86-89`) — needs lang init like the
    /// other localization tests (`world_creation.rs:1430`).
    #[test]
    fn queued_abort_overrides_the_message() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut state = WorldLoadState::new();
        state.set_progress(Some(progress(0.5, 0.25, "Generating")));
        // The flag is written by `session.rs::world_load_queue_abort` (the C#
        // arm's whole body); `DrawSelf` only reads it (`:86`).
        state.queued_abort = true;
        let text = state.draw_self_message(WorldLoadFlags::default(), &mut no_rand());
        assert_eq!(text, crate::lang::text("UI.Canceling"));
        assert!(!text.is_empty());
    }

    /// The bees override (`:104-107`) and its zenith gate; the get-good
    /// reversal (`:108-116`) and its noTraps+placingTraps gate.
    #[test]
    fn secret_seed_message_overrides() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut state = WorldLoadState::new();
        state.set_progress(Some(progress(0.0, 0.0, "abc")));
        let bees = WorldLoadFlags {
            not_the_bees: true,
            ..Default::default()
        };
        assert_eq!(
            state.draw_self_message(bees, &mut no_rand()),
            crate::lang::text("UI.WorldGenEasterEgg_GeneratingBees")
        );
        let bees_zenith = WorldLoadFlags {
            zenith_world: true,
            ..bees
        };
        assert_eq!(state.draw_self_message(bees_zenith, &mut no_rand()), "abc");
        let good = WorldLoadFlags {
            get_good_world_gen: true,
            ..Default::default()
        };
        assert_eq!(state.draw_self_message(good, &mut no_rand()), "cba");
        // noTraps && placingTraps -> no reversal (`:108`).
        let good_traps = WorldLoadFlags {
            no_traps_world_gen: true,
            placing_traps: true,
            ..good
        };
        assert_eq!(state.draw_self_message(good_traps, &mut no_rand()), "abc");
        // noTraps but not placing traps -> reversal returns (`:108`).
        let good_no_traps = WorldLoadFlags {
            placing_traps: false,
            ..good_traps
        };
        assert_eq!(state.draw_self_message(good_no_traps, &mut no_rand()), "cba");
    }

    /// The drunk-world random-digit message (`UIWorldLoad.cs:93-103`): the
    /// first `Next(999999999)` digit run, then three `Next(2) == 0` gates
    /// that each append another `Next(999999999)` — C# roll order. The
    /// placingTraps / getGoodWorldGen guards and the bees override order
    /// are pinned too.
    #[test]
    fn drunk_world_random_digit_message_rolls_in_source_order() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut state = WorldLoadState::new();
        state.set_progress(Some(progress(0.0, 0.0, "abc")));
        let drunk = WorldLoadFlags {
            drunk_world_gen: true,
            ..Default::default()
        };
        let mut rand = tr_core::UnifiedRandom::new(42);
        let text = state.draw_self_message(drunk, &mut rand);
        assert_ne!(text, "abc");
        assert!(!text.is_empty());
        assert!(
            text.chars().all(|c| c.is_ascii_digit()),
            "digits only: {text}"
        );
        // Same stream position and same digits as the transcribed C# arm:
        // Next(999999999), then 3x { if Next(2) == 0 { Next(999999999) } }.
        let mut want_rng = tr_core::UnifiedRandom::new(42);
        let mut want = want_rng.next_max(999999999).to_string();
        for _ in 0..3 {
            if want_rng.next_max(2) == 0 {
                want.push_str(&want_rng.next_max(999999999).to_string());
            }
        }
        assert_eq!(text, want);
        assert_eq!(rand.peek(), want_rng.peek(), "draw order and count");
        // Guards: placingTraps / getGoodWorldGen skip the branch (no rolls).
        for gate in [
            WorldLoadFlags {
                placing_traps: true,
                ..drunk
            },
            WorldLoadFlags {
                get_good_world_gen: true,
                ..drunk
            },
        ] {
            let mut untouched = tr_core::UnifiedRandom::new(42);
            let before = untouched.peek();
            assert_eq!(
                state.draw_self_message(gate, &mut untouched),
                if gate.get_good_world_gen { "cba" } else { "abc" }
            );
            assert_eq!(untouched.peek(), before, "guarded branch must not roll");
        }
        // Bees run after the drunk branch: they overwrite the digits but
        // the rolls still happen.
        let bees_drunk = WorldLoadFlags {
            not_the_bees: true,
            ..drunk
        };
        let mut r = tr_core::UnifiedRandom::new(42);
        assert_eq!(
            state.draw_self_message(bees_drunk, &mut r),
            crate::lang::text("UI.WorldGenEasterEgg_GeneratingBees")
        );
        assert_ne!(r.peek(), tr_core::UnifiedRandom::new(42).peek(), "rolls ran");
    }

    /// The drunk-world bar flicker (`UIGenProgressBar.cs:61-67`): on a drunk
    /// world the outer `Next(2)` is always spent; a 0 re-rolls
    /// `crimson` (Next(2)) and `generatingRandomEvil` (Next(4)) in order.
    /// Seed 1 rolls 0, 0, 1 -> crimson; seed 42 rolls 1 -> flags kept.
    #[test]
    fn drunk_world_bar_flicker_rolls_in_source_order() {
        let mut bar = GenProgressBar::default();
        let mut r = tr_core::UnifiedRandom::new(1);
        let frame = bar.draw_frame(false, false, true, &mut r);
        assert_eq!(frame.overall_color, 4286836223, "seed 1: crimson re-roll");
        // Three draws spent (outer 2, inner 2, inner 4).
        let mut check = tr_core::UnifiedRandom::new(1);
        check.next_max(2);
        check.next_max(2);
        check.next_max(4);
        assert_eq!(r.peek(), check.peek(), "three draws in C# order");
        // Seed 42: the outer roll is 1 -> only one draw, flags kept.
        let mut r42 = tr_core::UnifiedRandom::new(42);
        let frame = bar.draw_frame(false, false, true, &mut r42);
        assert_eq!(frame.overall_color, 4283888223, "seed 42: outer roll 1");
        let mut check42 = tr_core::UnifiedRandom::new(42);
        check42.next_max(2);
        assert_eq!(r42.peek(), check42.peek(), "only the outer draw");
        // Non-drunk: no draw at all, flags verbatim.
        let mut quiet = tr_core::UnifiedRandom::new(1);
        let before = quiet.peek();
        let frame = bar.draw_frame(true, false, false, &mut quiet);
        assert_eq!(frame.overall_color, 4286836223);
        assert_eq!(quiet.peek(), before, "no drunk roll off the drunk world");
    }

    /// `GetStatusText` (`:129-136`): both arms, tenth-percent formatting.
    #[test]
    fn status_text_formats_tenth_percents() {
        let mut state = WorldLoadState::new();
        assert_eq!(state.status_text(), "0.0% - ... - 0.0%");
        state.set_progress(Some(progress(0.5, 0.1234, "Resetting")));
        assert_eq!(state.status_text(), "50.0% - Resetting - 12.3%");
        assert_eq!(format_percent_tenth(0.0), "0.0%");
        assert_eq!(format_percent_tenth(1.0), "100.0%");
        assert_eq!(format_percent_tenth(0.1236), "12.4%");
        assert_eq!(format_percent_tenth(0.1234), "12.3%");
        // The exactly-representable tie: 0.0625 * 100 = 6.25. .NET's "0.0%"
        // rounds half-away-from-zero ("6.3%"); Rust's {:.1} half-to-even
        // would print "6.2%" — the shared tr_core formatter must win.
        assert_eq!(format_percent_tenth(0.0625), "6.3%");
    }

    /// `GetStatusText` formats under `Thread.CurrentThread.CurrentCulture`
    /// (`UIWorldLoad.cs:133-135`) = the active game language
    /// (`LanguageManager.cs:95-98`): a comma culture prints `50,0%` (and the
    /// no-snapshot arm `0,0%`), not the en-US dot.
    #[test]
    fn status_text_follows_the_active_culture_decimal_separator() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::German);
        let mut state = WorldLoadState::new();
        assert_eq!(state.status_text(), "0,0% - ... - 0,0%");
        state.set_progress(Some(progress(0.5, 0.1234, "Resetting")));
        assert_eq!(state.status_text(), "50,0% - Resetting - 12,3%");
        crate::lang::init(tr_core::localization::GameCulture::English);
    }

    fn close(a: [f32; 2], b: [f32; 2]) {
        assert!((a[0] - b[0]).abs() < 1e-3, "{a:?} != {b:?}");
        assert!((a[1] - b[1]).abs() < 1e-3, "{a:?} != {b:?}");
    }

    /// The path is the lemniscate of Gerono from `UIWorldLoad.cs:124`:
    /// `(cos(t*2π) * 30, sin(t*2π*2) * 15 + 20)`. t=0 and t=0.5 are the two
    /// x extremes on the same y line; t=0.25/0.75 cross the centre column at
    /// a single point. The y lobe peak is at t=0.125.
    #[test]
    fn the_progress_cursor_path_is_the_lemniscate_of_gerono() {
        close(squiggle_offset(0.0), [30.0, 20.0]);
        close(squiggle_offset(0.5), [-30.0, 20.0]);
        close(squiggle_offset(0.25), [0.0, 20.0]);
        close(squiggle_offset(0.75), [0.0, 20.0]);
        close(squiggle_offset(0.125), [21.213_203, 35.0]);
        // The link point rides the screen centre (`UIWorldLoad.cs:126`).
        close(squiggle_point(0.0, [800.0, 600.0]), [430.0, 320.0]);
    }

    /// `UILinkPointNavigator.cs:394-417`: the 0.3 lerp, the 5 px snap, and the
    /// `(int)` truncation into `PlayerInput.MouseX/Y`.
    #[test]
    fn the_cursor_chases_the_link_point_with_the_vanilla_lerp_and_snap() {
        // Untouched: the point is (430, 320); from the mouse at 0,0 the first
        // step is exactly (129, 96).
        assert_eq!(chase_cursor([0.0, 0.0], [430.0, 320.0]), [129.0, 96.0]);
        // Inside 5 px on both axes: the step snaps onto the point.
        assert_eq!(chase_cursor([426.0, 318.0], [430.0, 320.0]), [430.0, 320.0]);
        // Only the near axis snaps; the far one keeps the raw lerp.
        assert_eq!(chase_cursor([426.0, 0.0], [430.0, 320.0]), [430.0, 96.0]);
        // `(int)` truncates toward zero (the C# cast): 21.36 -> 21, 25.5 -> 25.
        assert_eq!(
            chase_cursor([0.0, 0.0], squiggle_point(0.125, [100.0, 100.0])),
            [21.0, 25.0]
        );
    }

    /// `activate_cursor` seeds `PlayerInput.MouseX/Y` at the mouse but does not
    /// move (`KeyConfiguration.cs:41-44` sets the flag; the chase is the next
    /// tick's `UILinkPointNavigator.Update`).
    #[test]
    fn arming_the_cursor_seeds_at_the_mouse_without_moving_it() {
        let mut state = WorldLoadState::new();
        assert!(!state.cursor_active);
        // Mouse input put the state in mouse mode (`PlayerInput.cs:1462`);
        // the next movement key seeds `PlayerInput.MouseX/Y` at the mouse.
        state.clear_used_movement_key();
        state.activate_cursor([400.0, 300.0], 1.0, [64, 64, 64, 64]);
        assert!(state.cursor_active);
        assert_eq!(state.cursor, [400.0, 300.0], "the key arm only seeds");
        assert_eq!(state.cursor_scale, 1.0);
        assert_eq!(state.mouse_border_color, [64, 64, 64, 64]);
        // Re-arming (another press) must not teleport back to the mouse.
        state.cursor = [100.0, 100.0];
        state.activate_cursor([700.0, 500.0], 1.1, [1, 2, 3, 4]);
        assert_eq!(state.cursor, [100.0, 100.0]);
        assert_eq!(state.cursor_scale, 1.1);
    }

    /// The per-frame chase (`UILinkPointNavigator.cs:394-417`): consecutive
    /// ticks with no new input keep lerping at 0.3 toward the last link point,
    /// then the 5 px snap lands on it.
    #[test]
    fn consecutive_frames_keep_chasing_without_new_input() {
        let mut state = WorldLoadState::new();
        // Mouse input clears the latch (`PlayerInput.cs:1460-1464`) -> no tick.
        state.clear_used_movement_key();
        state.tick_cursor(0.0, [800.0, 600.0]);
        assert_eq!(state.cursor, [0.0, 0.0]);
        state.activate_cursor([0.0, 0.0], 1.0, [64, 64, 64, 64]);
        // t=0 point is (430, 320) for an 800x600 screen.
        state.tick_cursor(0.0, [800.0, 600.0]);
        assert_eq!(state.cursor, [129.0, 96.0]);
        // Frame 2, same time and no key event: chase continues.
        state.tick_cursor(0.0, [800.0, 600.0]);
        assert_eq!(
            state.cursor,
            chase_cursor([129.0, 96.0], [430.0, 320.0])
        );
        assert_ne!(state.cursor, [129.0, 96.0], "kept moving without input");
        // Enough frames converge into the 5 px window and snap exactly.
        for _ in 0..40 {
            state.tick_cursor(0.0, [800.0, 600.0]);
        }
        assert_eq!(state.cursor, [430.0, 320.0]);
        // While the point moves with GlobalTimeWrappedHourly, the per-frame
        // chase follows the new target (not a frozen first-frame target).
        state.tick_cursor(0.5, [800.0, 600.0]);
        assert_eq!(
            state.cursor,
            chase_cursor([430.0, 320.0], squiggle_point(0.5, [800.0, 600.0]))
        );
    }

    /// c2625 — `UsedMovementKey` is sticky (`TriggersSet.cs:13`;
    /// `TriggersSet.Reset` `:741-748` clears only `KeyStatus`). The C# clears
    /// it only on mouse input (`PlayerInput.cs:1424-1464`), the
    /// revert-to-mouse mode (`:124-133`) or the rebind lock (`:886-889`) —
    /// never on a movement-key release, so `UILinkPointNavigator.Update`
    /// chases every tick after one press (`UILinkPointNavigator.cs:394-417`).
    /// The port's key-up seam (`App::front_release_key`, `loop.rs`) only
    /// clears the legacy `cursor_active` flag; the sticky latch must keep the
    /// chase running.
    #[test]
    fn c2625_the_cursor_latch_survives_the_movement_key_release_seam() {
        let mut state = WorldLoadState::new();
        assert!(
            state.used_movement_key,
            "TriggersSet.UsedMovementKey defaults to true (TriggersSet.cs:13)"
        );
        state.activate_cursor([0.0, 0.0], 1.0, [64, 64, 64, 64]);
        assert!(state.used_movement_key);
        state.tick_cursor(0.0, [800.0, 600.0]);
        assert_eq!(state.cursor, [129.0, 96.0]);
        // The release seam clears only the legacy held-key flag.
        state.cursor_active = false;
        state.tick_cursor(0.0, [800.0, 600.0]);
        assert_eq!(state.cursor, chase_cursor([129.0, 96.0], [430.0, 320.0]));
        assert_ne!(state.cursor, [129.0, 96.0], "kept chasing after key release");
        // A later movement key re-arms without teleporting to the mouse
        // (`KeyConfiguration.Processkey` only sets the flag, `:41-44`).
        state.activate_cursor([700.0, 500.0], 1.0, [64, 64, 64, 64]);
        assert_ne!(state.cursor, [700.0, 500.0]);
        // Mouse input / revert-to-mouse clears the latch (`PlayerInput.cs:
        // 1463`): the chase stops where it was.
        state.clear_used_movement_key();
        let frozen = state.cursor;
        state.tick_cursor(0.0, [800.0, 600.0]);
        assert_eq!(state.cursor, frozen);
        assert!(!state.cursor_active);
        assert!(!state.used_movement_key);
    }

    /// c2626 — `UILinkPointNavigator.SetPosition` stores the link point in
    /// physical pixels (`Position * Main.UIScale`, `UILinkPointNavigator.cs:
    /// 477-480`; `Main.UIScale = max(1, screenHeight / 900)`, `Main.cs:
    /// 53686-53697`) and `Update` runs under `SetZoom_Unscaled`
    /// (`Main.cs:18657-18658`), so the 0.3 lerp, the 5 px snap and the
    /// `(int)` are physical (`:394-417`). `SetZoom_UI` truncates the physical
    /// `PlayerInput.MouseX/Y` back to the logical grid for `DrawCursor`
    /// (`PlayerInput.cs:2537-2540`, `:2579-2587`).
    #[test]
    fn c2626_the_chase_runs_in_physical_pixels_at_ui_scale() {
        let mut state = WorldLoadState::new();
        // 1800 px tall at 16:9 -> UIScale = min(max(1, 1800/900), UIScaleMax) = 2.
        state.update_layout(3200.0, 1800.0);
        assert_eq!(state.ui_scale, 2.0);
        // 800x450 logical screen: t=0 squiggle is (430, 245) logical.
        close(squiggle_point(0.0, [800.0, 450.0]), [430.0, 245.0]);
        // SetPosition multiplies the whole point by UIScale: (860, 490).
        close(
            squiggle_point_physical(0.0, [800.0, 450.0], 2.0),
            [860.0, 490.0],
        );
        state.cursor = [850.0, 480.0];
        state.used_movement_key = true;
        state.tick_cursor(0.0, [800.0, 450.0]);
        // Physical lerp: (850 + 0.3*10, 480 + 0.3*10) = (853, 483); 7 px from
        // the point is > 5 physical px, so no snap. (A logical-space chase
        // saw 2 logical px = 4 physical px and snapped to (860, 490).)
        assert_eq!(state.cursor, [853.0, 483.0]);
        assert_ne!(state.cursor, [860.0, 490.0]);
        // Inside 5 physical px -> snaps onto the physical point.
        state.cursor = [856.0, 486.0];
        state.tick_cursor(0.0, [800.0, 450.0]);
        assert_eq!(state.cursor, [860.0, 490.0]);
        // DrawCursor's logical grid: (int)(physical * (1 / UIScale)).
        assert_eq!(cursor_logical([860.0, 490.0], 2.0), [430.0, 245.0]);
        assert_eq!(cursor_logical([853.0, 483.0], 2.0), [426.0, 241.0]);
        // First arming after mouse mode scales the logical mouse into physical
        // px: [640, 450] -> [1280, 900].
        let mut fresh = WorldLoadState::new();
        fresh.update_layout(3200.0, 1800.0);
        fresh.clear_used_movement_key();
        fresh.activate_cursor([640.0, 450.0], 1.0, [64, 64, 64, 64]);
        assert_eq!(fresh.cursor, [1280.0, 900.0]);
    }

    /// c1146/c1147 — `UpdateGamepadSquiggle` stores the link point during the
    /// draw (`UIWorldLoad.cs:119-127`); the Update-phase chase
    /// (`UILinkPointNavigator.Update`, `Main.cs:18658` / `:394-417`) targets
    /// the point stored by the PREVIOUS draw, so the cursor trails the
    /// squiggle by one frame.
    #[test]
    fn the_chase_targets_the_link_point_stored_by_the_previous_draw() {
        let mut state = WorldLoadState::new();
        state.activate_cursor([0.0, 0.0], 1.0, [64, 64, 64, 64]);
        // Previous draw (t=0) stored its point; this update chases it.
        state.update_gamepad_squiggle(0.0, [800.0, 600.0]);
        let first = squiggle_point_physical(0.0, [800.0, 600.0], 1.0);
        state.tick_cursor_chase();
        assert_eq!(state.cursor, chase_cursor([0.0, 0.0], first));
        // This frame's draw at t=0.5 stores a new point; the NEXT update
        // chases that one.
        state.update_gamepad_squiggle(0.5, [800.0, 600.0]);
        let second = squiggle_point_physical(0.5, [800.0, 600.0], 1.0);
        let before = state.cursor;
        state.tick_cursor_chase();
        assert_eq!(state.cursor, chase_cursor(before, second));
        // Mouse input cleared the latch: no chase.
        let mut idle = WorldLoadState::new();
        idle.clear_used_movement_key();
        idle.update_gamepad_squiggle(0.5, [800.0, 600.0]);
        idle.tick_cursor_chase();
        assert_eq!(idle.cursor, [0.0, 0.0]);
    }

    /// c23580 — XNA `Color.PackedValue` is ABGR (R in the low byte);
    /// `packed_rgba` unpacks the bar constants and `lerp_color_packed` is
    /// `Color.Lerp(x, Black, 0.5f)` per byte (`UIGenProgressBar.cs:74-80`).
    #[test]
    fn packed_colours_unpack_and_lerp_like_xna() {
        // `Color.PackedValue` = R | G<<8 | B<<16 | A<<24.
        assert_eq!(packed_rgba(0xFF336699), [0x99, 0x66, 0x33, 0xFF]);
        // The three long-bar constants (`UIGenProgressBar.cs:74-77`).
        assert_eq!(packed_rgba(4283888223), [95, 242, 86, 255]); // corrupt
        assert_eq!(packed_rgba(4286836223), [255, 237, 131, 255]); // crimson
        assert_eq!(packed_rgba(4292696893), [61, 91, 221, 255]); // random
        // The small bar's fixed colour (`:79`).
        assert_eq!(packed_rgba(4290947159), [87, 168, 194, 255]);
        // `Color.Lerp(x, Black, 0.5f)`: each RGB byte halves and truncates;
        // Color.Black is (0, 0, 0, 255) so alpha stays 255.
        assert_eq!(
            packed_rgba(lerp_color_packed(0xFF56F25F, 0xFF000000, 0.5)),
            [47, 121, 43, 255]
        );
        assert_eq!(
            packed_rgba(lerp_color_packed(0xFFFFFFFF, 0xFF000000, 0.5)),
            [127, 127, 127, 255]
        );
        assert_eq!(
            packed_rgba(lerp_color_packed(0xFFC2A857, 0xFF000000, 0.5)),
            [43, 84, 97, 255]
        );
    }

    /// c23580 — the outer-frame pick (`UIGenProgressBar.cs:84-91`) for the
    /// corrupt / crimson / random packed colours and the C# `(int)`
    /// truncation of the bar origin (`:81-82`, `:131`), including a
    /// fractional layout-derived origin.
    #[test]
    fn bar_outer_frame_and_origin_match_the_csharp_picks() {
        assert_eq!(outer_frame_index(4292696893), 2, "Random");
        assert_eq!(outer_frame_index(4286836223), 1, "Crimson");
        assert_eq!(outer_frame_index(4283888223), 0, "Corrupt");
        assert_eq!(outer_frame_index(0), 0, "unknown colour falls to Corrupt");
        assert_eq!(bar_origin([94.5, 270.75, 612.0, 70.0]), [94.0, 270.0]);
        assert_eq!(bar_origin([93.5, 320.0, 612.0, 70.0]), [93.0, 320.0]);
        // 801 px wide: the 612 px bar's HAlign 0.5 origin is 94.5 -> 94.
        let mut state = WorldLoadState::new();
        state.update_layout(801.0, 650.0);
        let bar_rect = crate::ui::uistate::resolve(
            crate::ui::state_root::root_rect([0.0, 0.0, 801.0, 600.0]),
            crate::ui::uistate::Style::px(0.0),
            crate::ui::uistate::Style::px(state.bar_top),
            crate::ui::uistate::Style::px(612.0),
            crate::ui::uistate::Style::px(70.0),
            0.5,
            0.0,
            0.0,
            0.0,
            801.0,
            [0.0; 4],
        );
        assert_eq!(bar_rect[0], 94.5);
        assert_eq!(bar_origin(bar_rect), [94.0, 320.0]);
    }

    /// c23580 — `UIHeader.DrawSelf` (`UIHeader.cs:46-62`): the four ±1.2 px
    /// black corner passes then White or HotPink (tenth-anniversary seed,
    /// not zenith), nothing for an empty message, and the bitmap fallback
    /// when the Death font is absent.
    #[test]
    fn header_passes_colour_and_empty_text_match_the_csharp() {
        assert!(header_passes("", 100.0, 50.0, false).is_empty());
        assert!(header_passes("", 100.0, 50.0, true).is_empty());
        let white = header_passes("Generating", 100.0, 50.0, false);
        assert_eq!(white.len(), 5);
        for (i, (dx, dy)) in [(-1.2f32, -1.2f32), (1.2, -1.2), (-1.2, 1.2), (1.2, 1.2)]
            .into_iter()
            .enumerate()
        {
            assert!((white[i].0[0] - (100.0 + dx)).abs() < 1e-4);
            assert!((white[i].0[1] - (50.0 + dy)).abs() < 1e-4);
            assert_eq!(white[i].1, [0.0, 0.0, 0.0, 1.0]);
        }
        assert_eq!(white[4], ([100.0, 50.0], [1.0, 1.0, 1.0, 1.0]));
        let pink = header_passes("Generating", 100.0, 50.0, true);
        assert_eq!(pink.len(), 5);
        assert_eq!(pink[4].0, [100.0, 50.0]);
        assert_eq!(pink[4].1, header_colour(true));
        assert_eq!(pink[4].1[0], 1.0);
        assert!((pink[4].1[1] - 105.0 / 255.0).abs() < 1e-6);
        assert!((pink[4].1[2] - 180.0 / 255.0).abs() < 1e-6);
        assert_eq!(pink[4].1[3], 1.0);
        assert_ne!(pink[4].1, white[4].1, "HotPink differs from White");
        // `crate::assets::Lookups::default()` has no Death font loaded, so the
        // header takes the `r.push_text` bitmap fallback path.
        let lookups = crate::assets::Lookups::default();
        assert!(lookups.death_font.is_none());
        assert!(lookups.worldgen_outer.iter().all(|s| s.is_none()));
    }

    /// c23580 — `Main.PreDrawMenu` (`Main.cs:53686-53697`):
    /// `SettingDontScaleMainMenuUp` forces `UIScale = 1`; `update_layout`
    /// feeds `Main.UIScale` from the screen height.
    #[test]
    fn update_layout_feeds_ui_scale_and_dont_scale_forces_one() {
        let mut state = WorldLoadState::new();
        state.update_layout(3200.0, 1800.0);
        assert_eq!(state.ui_scale, 2.0);
        state.update_layout(800.0, 650.0);
        assert_eq!(state.ui_scale, 1.0, "height / 900 below 1 floors at 1");
        assert_eq!(crate::ui::uistate::menu_ui_scale_with(1800.0, true), 1.0);
        assert_eq!(crate::ui::uistate::menu_ui_scale_with(1800.0, false), 2.0);
    }

    /// A08-0411 — `Main.UIScale`'s setter clamps the `PreDrawMenu` value to
    /// `Main.UIScaleMax` (`Main.cs:2762-2782`): an 800x1200 portrait window
    /// stays at 1.0 instead of 1200/900 = 1.333.
    #[test]
    fn a08_0411_ui_scale_clamps_to_ui_scale_max() {
        let mut state = WorldLoadState::new();
        state.update_layout(800.0, 1200.0);
        assert_eq!(state.ui_scale, 1.0, "800x1200 portrait clamps to UIScaleMax 1");
        state.update_layout(1920.0, 1080.0);
        assert_eq!(state.ui_scale, 1.2);
        state.update_layout(2560.0, 1600.0);
        assert!((state.ui_scale - 1600.0 / 900.0).abs() < 1e-6);
    }

    /// A08-0412 — `UIGenProgressBar.DrawSelf`'s `IsLoaded` gate
    /// (`UIGenProgressBar.cs:59`): missing any of the four Outer_* sheets
    /// suppresses the bar draw and its drunk-world flicker roll.
    #[test]
    fn a08_0412_bar_gate_needs_all_four_outer_sheets() {
        let sheet = tr_render::SheetRect {
            x: 0,
            y: 0,
            width: 1,
            height: 1,
            plain_frame: (0, 0),
        };
        let mut lookups = crate::assets::Lookups::default();
        assert!(!bar_textures_loaded(&lookups), "default lookups load none");
        for slot in &mut lookups.worldgen_outer {
            *slot = Some(sheet);
        }
        assert!(bar_textures_loaded(&lookups));
        for i in 0..4 {
            let saved = lookups.worldgen_outer[i];
            lookups.worldgen_outer[i] = None;
            assert!(!bar_textures_loaded(&lookups), "slot {i} missing");
            lookups.worldgen_outer[i] = saved;
        }
    }
}
