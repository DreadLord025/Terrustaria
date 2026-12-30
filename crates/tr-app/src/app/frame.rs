//! The frame orchestrator — `Main.Draw`'s port. One `frame()` per
//! `RedrawRequested`, whose update half only runs on an accepted 1/60 tick
//! (`Main.cs:17281-17295`, see [`App::frame`]): the sim-facing timers, the animated colour cycles,
//! the light parameters, the world-instance cache (G6) and the world plus
//! interface draw. Plus the benchmark epilogue and the two RNG helpers the
//! world simulation shares. (A7: extracted from `main.rs` whole.)

mod world;
pub(crate) mod draw;
use std::time::{Duration, Instant};

use glam::Vec2;
use wgpu::util::DeviceExt;

use crate::app::App;
use crate::sound;
use crate::ui;

/// `Main.TARGET_FRAME_TIME` (`Main.cs:2411`, `1f / 60f`): the fixed update
/// step — the C# stamps it onto `gameTime` before the whole `DoUpdate` body
/// runs (`Main.cs:17290`), so every per-frame counter advances at 60 Hz
/// whatever the display refresh is.
pub(crate) const TARGET_FRAME_TIME: f32 = 1.0 / 60.0;

/// Whether [`App::frame`] gates the update half on the banked 1/60 clock. The
/// real loop presents on the same 1/60 cadence — `about_to_wait` re-arms a
/// `ControlFlow::WaitUntil(last_frame + TARGET_FRAME_TIME)` gate (`app/loop.rs`,
/// the `Main.EndDraw` wait, `Main.cs:63362-63379`) — so it must still bank the
/// wall step exactly like `Main.UpdateTimeAccumulator` (`Main.cs:17281-17295`)
/// to absorb the present jitter; without the bank the whole `DoUpdate` body ran
/// once per **rendered** frame. The headless test harness instead drives one
/// synthetic update per `frame()` call (there is no presenter to bank against),
/// and the `TR_BENCH` pass keeps its uncapped render path (the pacing bypass
/// mirrors the `AutoNoVsync` one), so both keep the wall step.
const FIXED_STEP_CLOCK_LIVE: bool = !cfg!(test);

/// `Main.cs:17281-17295` — the update clock's banked-step decision: given the
/// wall-clock step since the last *accepted* update, yield the fixed 1/60 step
/// to run plus the backlog to keep banked (clamped to three steps, `:17295`),
/// or `None` when less than one step has accrued — the C# returns before every
/// counter on such a refresh (`:17282-17288`), so nothing in the body runs.
fn banked_update_step(wall_step: f32) -> Option<(f32, f32)> {
    if wall_step < TARGET_FRAME_TIME {
        return None;
    }
    let backlog = (wall_step - TARGET_FRAME_TIME).min(3.0 * TARGET_FRAME_TIME);
    Some((TARGET_FRAME_TIME, backlog))
}

/// `Main.GameViewMatrix.RenderZoom` (`Main.cs:63704`,
/// `SpriteViewMatrix.cs:149`): the draw's `ForcedMinimumZoom *
/// Clamp(GameZoomTarget, 1, 2)` snapped to 1/128 with banker's rounding —
/// the `world_zoom` the draw applied (`frame/draw.rs`).
/// `PlayerInput.SetZoom_MouseInWorld` (`PlayerInput.cs:2570`) reads this
/// snapped value, not the raw product.
fn snapped_render_zoom(screen: Vec2, game_zoom: f32) -> f32 {
    let render_zoom = App::forced_minimum_zoom((screen.x, screen.y)) * game_zoom;
    (render_zoom / (1.0 / 128.0)).round_ties_even() * (1.0 / 128.0)
}

/// Records one **draw**-branch phase for the draw-order pinning test
/// (`S1-B-7`). A no-op outside `cfg(test)` — the names make the
/// `Main.DoDraw` order (`Main.cs:63934-64008`) assertable instead of only
/// readable. A free function (not an `App` method): the draw branch holds
/// a mutable borrow of the GPU handle across the passes.
#[inline]
fn draw_phase(#[cfg_attr(not(test), allow(unused_variables))] name: &'static str) {
    #[cfg(test)]
    draw_phase_trace::record(name);
}

/// Whether the live front screen draws its own pointer, so the OS pointer
/// must stay hidden (`Main.instance.IsMouseVisible = false`,
/// `FocusHelper.cs:153-163`'s focused arm).
///
/// The world-load screen's gamepad link cursor (`Main.DrawMenu`'s
/// `Main.DrawCursor` tail, `Main.cs:53273`; the link-point chase,
/// `UILinkPointNavigator.cs:394-417`) draws while the port's
/// `ShowGamepadCursor` stand-in is on — the same predicate as
/// `ui::world_load::draw_cursor` (`state.show_gamepad_cursor`, default true
/// for the keyboard stand-in, cleared by mouse input) — at the position the
/// chase holds. The other front screens draw the standard cursor at the mouse
/// (`frame/draw.rs`). The F5 debug overlay suppresses the gamepad cursor draw
/// (`UIWorldLoad.cs:50-53` swaps the state in the C#).
pub(crate) fn front_draws_own_cursor(
    front: Option<&crate::app::flow::FrontScreen>,
    worldgen_debug_open: bool,
) -> bool {
    matches!(
        front,
        Some(crate::app::flow::FrontScreen::WorldLoad(state))
            if state.show_gamepad_cursor && !worldgen_debug_open
    )
}

/// A09-0008 / `LegacySoundPlayer.cs:386-389`, `Main.cs:53415`: the
/// `Main.netMode == 2` positioned-sound guard belongs only to the dedicated
/// server process. The port's `NetRole::Host` folds that process together
/// with the Host & Play player's netMode-1 client (`Netplay.StartTcpClient`)
/// into one `App`, so the audio listener is a server only when the host has
/// no local player (the headless server harness).
#[inline]
fn listener_is_server(host_role: bool, has_local_player: bool) -> bool {
    host_role && !has_local_player
}

// --- Global-substitution sync (C0175/C0176) ---------------------------------

/// The 24 `NPC.GetFirstNPCNameOrNull` producer net ids from
/// `crate::lang::refresh_global_substitutions`, sorted for `binary_search`.
const SUBSTITUTION_NPC_IDS: [i32; 24] = [
    17, 18, 19, 20, 22, 38, 54, 107, 108, 124, 160, 178, 207, 208, 209, 227, 228, 229, 353, 368,
    369, 441, 550, 588,
];

/// A cheap content digest of every input `lang::refresh_global_substitutions`
/// reads (C0175/C0176): the 65 global `{Name}` producers in C# are lazy
/// `Func<object>`s (`Lang.cs:86-98,100-167`), so the port rebuilds the table
/// only when one of their values actually changes.
fn substitutions_digest(app: &App) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    // `first_npc_name` for each producer type: the first live NPC of that kind
    // (`app.npcs` order), hashed once per kind.
    let mut seen: u32 = 0;
    for n in &app.npcs {
        if n.hp <= 0 {
            continue;
        }
        let id = n.kind.net_id();
        let Ok(pos) = SUBSTITUTION_NPC_IDS.binary_search(&id) else {
            continue;
        };
        if seen & (1 << pos) != 0 {
            continue;
        }
        seen |= 1 << pos;
        id.hash(&mut h);
        n.given_name.hash(&mut h);
    }
    // World / event flags (`Lang.cs:124-135`) and `WorldGen.crimson`.
    app.world.name.hash(&mut h);
    app.world.day_time.hash(&mut h);
    app.world.blood_moon.hash(&mut h);
    app.world.eclipse.hash(&mut h);
    app.world.downed_moon_lord.hash(&mut h);
    app.world.downed_golem.hash(&mut h);
    app.world.downed_fishron.hash(&mut h);
    app.world.downed_frost.hash(&mut h);
    app.world.downed_martians.hash(&mut h);
    app.world.downed_halloween_king.hash(&mut h);
    app.world.downed_christmas_ice_queen.hash(&mut h);
    app.world.hard_mode.hash(&mut h);
    app.world.crimson.hash(&mut h);
    // `Homeless` (`Lang.cs:136`).
    let homeless = app
        .talk_npc
        .and_then(|i| app.npcs.get(i))
        .map(|n| n.homeless)
        .unwrap_or(false);
    homeless.hash(&mut h);
    // The keybinds the producers read: `InventoryKey` plus the `trigger_keys`
    // actions (`Lang.cs:137,146-165`).
    use crate::input_map::Action;
    for action in [
        Action::Inventory,
        Action::Jump,
        Action::Hook,
        Action::Torch,
        Action::Smart,
        Action::Mount,
        Action::QuickHeal,
        Action::QuickMana,
        Action::QuickBuff,
    ] {
        app.settings.keybinds[action.index()].hash(&mut h);
    }
    app.player_name.hash(&mut h);
    app.rain.is_raining().hash(&mut h);
    app.scene_metrics.zone_graveyard.hash(&mut h);
    match &app.player {
        Some(p) => {
            true.hash(&mut h);
            p.angler_quests_finished.hash(&mut h);
            p.deaths_pve.hash(&mut h);
        }
        None => false.hash(&mut h),
    }
    app.settings.reversed_armor_bonuses.hash(&mut h);
    app.settings.quick_trash.hash(&mut h);
    app.settings.disable_left_shift_trash.hash(&mut h);
    app.settings.favorite_key.hash(&mut h);
    crate::lang::active_culture().name().hash(&mut h);
    h.finish()
}

/// Serializes the digest check + materialization (the language manager and
/// `LOCALIZED_INPUTS` are process-global).
static GLOBAL_SUBSTITUTIONS_SYNC: std::sync::Mutex<Option<u64>> = std::sync::Mutex::new(None);

/// Materializes the global substitutions only when [`substitutions_digest`]
/// changed since the last pass (AUDIT-4 c6102 keeps the post-update timing;
/// C0175/C0176 drop the frame-head duplicate and the steady-state rebuild).
fn sync_global_substitutions(app: &App) {
    let digest = substitutions_digest(app);
    let mut last = GLOBAL_SUBSTITUTIONS_SYNC
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    if *last == Some(digest) {
        return;
    }
    crate::lang::refresh_global_substitutions(app);
    *last = Some(digest);
}

impl App {
    /// Records one world-branch phase for the order-pinning test below
    /// (`S1-B-1`). A no-op outside `cfg(test)` — the phase names exist to make
    /// the `Main.DoUpdateInWorld_Inner` order (`Main.cs:18024-18102`) assertable
    /// instead of only readable.
    #[inline]
    fn phase(&self, #[cfg_attr(not(test), allow(unused_variables))] name: &'static str) {
        #[cfg(test)]
        phase_trace::record(name);
    }

    /// `Main.Draw`'s stack-split accelerator (`Main.cs:63466-63512`), ticked
    /// per drawn frame before the interface handlers read it: the idle reset,
    /// then the `stackDelay` decay ladder (30/25/20/15/10/5 frames keyed on
    /// the current delay 7..3) that bottoms the delay at 2 and grows
    /// `superFastStack` once the tries pass 10 (~2 s of holding).
    pub(crate) fn tick_stack_split(&mut self) {
        if self.stack_split == 0 {
            self.times_tried_to_fast_stack = 0;
            self.stack_counter = 0;
            self.stack_delay = 7;
            self.super_fast_stack = 0;
            return;
        }
        self.stack_counter += 1;
        let step = match self.stack_delay {
            7 => 30,
            6 => 25,
            5 => 20,
            4 => 15,
            3 => 10,
            _ => 5,
        };
        if self.stack_counter >= step {
            self.stack_delay -= 1;
            if self.stack_delay < 2 {
                self.stack_delay = 2;
                self.super_fast_stack += 1;
            }
            if self.times_tried_to_fast_stack < 10 {
                self.super_fast_stack = 0;
            }
            self.times_tried_to_fast_stack += 1;
            self.stack_counter = 0;
        }
    }

    /// `Main.cs:64177-64188` — the stack-split decay after the interface's
    /// MouseUI pass: no mouse button held resets the split, then one tick
    /// comes off, and the split's reaching zero clears the carried
    /// quick-craft flag.
    pub(crate) fn decay_stack_split(&mut self) {
        // `Main.cs:64177`: the reset test keeps the cooldown armed while the
        // gamepad quick-craft carry is live and the Grapple trigger is held
        // (`!quickCraftStackSplit || !Triggers.Current.Grapple`). The port has
        // no gamepad trigger set, so "Grapple held" is the Hook action's live
        // binding (`is_bound_hold`: any bound keyboard key OR the tracked mouse
        // button — the `MouseKeys` join, `PlayerInput.cs:1506-1521`) — only the
        // live binding (c0110/a13-109: the hardcoded `KeyG` arm was wrong once
        // `cHook` defaulted to `E`, `Main.cs:2179`).
        let mouse = crate::input_map::MouseHeld {
            left: self.mouse_down,
            right: self.place_down,
            back: self.mouse_back_held,
            middle: self.mouse_middle_held,
            forward: self.mouse_forward_held,
        };
        let grapple_held = crate::input_map::is_bound_hold(
            &self.keybinds,
            crate::input_map::Action::Hook,
            self.keys.iter(),
            mouse,
        );
        if !self.mine_down && !self.place_down && (!self.quick_craft_stack_split || !grapple_held) {
            self.stack_split = 0;
        }
        if self.stack_split > 0 {
            self.stack_split -= 1;
        }
        // `Main.cs:64185-64188`: the carry clears the moment the split hits 0.
        if self.stack_split == 0 {
            self.quick_craft_stack_split = false;
        }
    }

    /// `GUIHotbarDrawInner`'s per-slot scale update (`Main.cs:44747-44757`,
    /// early return `:44733-44736`): the selected slot (no active override)
    /// grows by 0.05 while `< 1.0`; every other slot decays by 0.05 only
    /// while `> 0.75`. Frozen while the inventory is open, the ghost flies,
    /// or the in-game options layer aborts `DrawInterface` before Hotbar
    /// (`Main.cs:47393-47406`). Shared by the in-world click cluster
    /// (`frame/world.rs`) and the focus-paused draw half (c1418).
    pub(crate) fn hotbar_scale_lerp(&mut self) {
        if !self.inventory_open
            && !self.ingame_options.open
            && !self.player.as_ref().is_some_and(|p| p.ghost)
        {
            let overridden = self.selection.has_active_override();
            for (i, scale) in self.hotbar_scales.iter_mut().enumerate() {
                if i == self.selected && !overridden {
                    if *scale < 1.0 {
                        *scale += 0.05;
                    }
                } else if *scale > 0.75 {
                    *scale -= 0.05;
                }
            }
        }
    }

    /// The per-frame head — `Main.Draw`'s top region, named by S1-B-8: the
    /// accepted fixed step, the per-frame
    /// counters the rest of the frame reads (the zoom keys, the adaptive fps
    /// counter, the step-key snapshot pair, the animation clock) and the
    /// always-run UI/animation ticks. Runs once per
    /// **accepted** update — menus and focus pauses included — exactly like the
    /// vanilla's Update/Draw head, so it must stay out of the in-world branch.
    /// The DRAW-side interface state (the reforge head, the IngameOptions
    /// hover, the Settings button, the equip page, the mouse-carried object,
    /// the NPC chat panel)
    /// lives in [`App::frame_draw_side_state`], because the C# computes it in
    /// `DrawInterface` after the whole update (a13-frame-01-4).
    ///
    /// `dt` is the step [`App::frame`]'s update clock accepted: exactly
    /// `TARGET_FRAME_TIME` (1/60, `Main.cs:17290`) in the live loop, the clamped
    /// wall step in the headless / `TR_BENCH` harnesses, and the 1/60 pin under
    /// `TR_SHOT`. Yields `(dt, anim_time)`: that step and the animation clock
    /// snapshot the draw passes key on.
    fn frame_head(&mut self, dt: f32) -> (f32, f32) {
        // W4-g86 research/244 phase 1 — the `DoUpdate` head's ONCE-per-frame
        // `Main.LocalPlayer.cursorItemIconReversed = false` (`Main.cs:17117`,
        // after the showSplash return :17107-17115, before the capture gate
        // :17161). NOT part of `MouseOversClear` (definition `:47742-47752`,
        // called at `:17310`) — Reversed resets at the `DoUpdate` head every
        // frame including menus/pauses; the ID/Text/Push quad is cleared by
        // `MouseOversClear` every accepted non-capturing update, in
        // `frame()` ahead of the focus/menu returns (`:17402`/`:17441`).
        self.cursor_item_icon_reversed = false;
        // A07-0176 / `Main.cs:17122-17127`: `UpdateCreativeGameModeOverride()`
        // and the `Player.BlockInteractionWithProjectiles--` run in the
        // DoUpdate head on EVERY accepted update, ahead of the capture gate
        // (`:17161-17165`), the focus-pause return (`:17402-17413`) and the
        // `gameMenu` return (`:17441-17447`). `UpdateCreativeGameModeOverride`
        // (`:17569-17580`) resets `_gameModeDifficultyOverride` and reads the
        // Journey slider only while `!gameMenu && IsJourneyMode` (`:2833`).
        let in_world_keyboard = matches!(
            self.front.as_ref(),
            Some(crate::app::flow::FrontScreen::Keyboard(s))
                if matches!(
                    s.tail,
                    crate::app::flow::KeyboardTail::ChestRename
                        | crate::app::flow::KeyboardTail::SignEdit
                        | crate::app::flow::KeyboardTail::DebugCommandSearch
                        | crate::app::flow::KeyboardTail::DebugLoadoutSearch
                )
        );
        let game_menu = self.menu.is_some() || (self.front.is_some() && !in_world_keyboard);
        self.game_mode_difficulty_override = if game_menu {
            None
        } else {
            self.creative_powers
                .game_mode_difficulty_override(self.world.game_mode == 3)
        };
        // Mirror `Main._gameModeDifficultyOverride` (`Main.cs:2908-2911`) onto
        // the World each frame so `Main.Difficulty` consumers see the Journey
        // slider value.
        self.world.difficulty_override = self.game_mode_difficulty_override;
        // `Main.cs:17124-17127`: `if (Player.BlockInteractionWithProjectiles > 0
        // && !mouseRight && mouseRightRelease) ...--`. The port's `place_down`
        // is `Main.mouseRight` and `ui_right_release_latch` is
        // `Main.mouseRightRelease` (`Main.cs:62458-62465`).
        if self.block_interaction_with_projectiles > 0
            && !self.place_down
            && self.ui_right_release_latch
        {
            self.block_interaction_with_projectiles -= 1;
        }
        // `Lang.InitGlobalSubstitutions` (`Lang.cs:100-167`) is materialized by
        // the post-update substitution sync after this frame's update, before
        // the draw half (`frame()` below; AUDIT-4 c6102 / C0175/C0176 — once
        // per frame and only when one of its inputs changed).

        // `TR_SHOT` pins the animation clock: the sky's twinkle/drift phases read
        // `anim_time`, and wall-clock jitter between runs would make two shots of
        // the same scene differ in a few pixels. The 1/60 pin is the live
        // clock's accepted step anyway (`Main.cs:17290`), so `anim_time =
        // frames / 60` stays exact; the pin itself lives in `frame()`'s clock.
        self.frame_count += 1;
        // c0111/a13-108 — `Main.GameViewMatrix.Zoom` holds the value the LAST
        // `DoDraw` wrote (`Main.cs:63704`), and `SetZoom_MouseInWorld`
        // (`PlayerInput.cs:2570`) reads that `RenderZoom` during this update's
        // input pass. `update_view_zoom_keys` below mutates `self.zoom` for
        // the draw that has not happened yet, so snapshot the previous draw's
        // zoom first. c23806: the same snapshot feeds the camera pan/clamp
        // (`render_zoom_last_draw`), mirroring `Main.GameViewMatrix.Zoom`.
        let draw_zoom = self.zoom;
        self.last_draw_zoom = draw_zoom;
        // Main.cs:17076-17090,18653 — view zoom keys (S1-B-5). The capture
        // gate returns before the update in C# (`Main.cs:17161-17165`), and
        // the focus-pause return (`:17402-17413`) sits before
        // `DoUpdate_HandleInput` (`:17433` → `:18653`), so neither state may
        // step the zoom.
        if !self.capture.is_capturing() && !self.focus_paused_now() {
            self.update_view_zoom_keys();
        }
        // The adaptive fps loop's per-second block (`Main.cs:17237-17278`,
        // S1-B-6): it reads the drawn-frame count that `draw_region`'s
        // `Main.DoDraw` `fpsCount++` (`:63452`) accumulates. The capture gate
        // freezes this update-side block, not the `DoDraw` count.
        if !self.capture.is_capturing() {
            self.gfx_quality.count_frame(dt);
        }
        // S1-B-3 — the step keys' snapshot pair (`WorldUpdateStepper.cs:39-43`):
        // `down` reads live (the frame's events have landed), then the
        // previous-frame pin shifts — the `Main.oldKeyState = Main.keyState`
        // analog (`Main.cs:18653-18663`, inside `DoUpdate_HandleInput`). Every
        // frame shifts it — menus included — exactly like the C# snapshot. Both
        // the capture gate (`Main.cs:17161-17165`) and the focus-pause return
        // (`:17402-17413`, which precedes `DoUpdate_HandleInput` at `:17433`)
        // sit ahead of the C# snapshot, so either state freezes the pair.
        if !self.capture.is_capturing() && !self.focus_paused_now() {
            self.step_input_was = std::mem::replace(
                &mut self.step_input_down,
                crate::world_stepper::WorldUpdateStepper::get_step_key_state(
                    &self.keys,
                    self.mouse_back_held,
                ),
            );
        }
        // W4-d10 — `PlayerInput.UpdateMainMouse` (`PlayerInput.cs:915-921`,
        // called from `UpdateInput` `:905` inside `DoUpdate_HandleInput`
        // `Main.cs:18655`): `lastMouseX = mouseX` then the fresh sample. The
        // world-update reads run in the `SetZoom_MouseInWorld` basis
        // (`PlayerInput.cs:2563-2577`): both screen coordinates scale by
        // `1 / RenderZoom` and are `(int)`-truncated (`:2572-2575`), where
        // `RenderZoom` is the snapped `GameViewMatrix.RenderZoom` the last
        // draw applied (`Main.cs:63704`, `SpriteViewMatrix.cs:149`), then
        // `Projectile.cs:68564` subtracts the two ints. The counterweight
        // channel push (`Projectile.cs:67521`) drains `mouse_tick_delta`
        // through `YoyoInputs` at the projectile tick. Both update-side
        // returns (the capture gate `Main.cs:17161-17165`, the focus pause
        // `:17402-17413`) sit ahead of `DoUpdate_HandleInput`, so neither
        // shifts the pair (the drawn-frame refresh lives in
        // `frame_shared_setup`).
        if !self.capture.is_capturing() && !self.focus_paused_now() {
            let screen = self.frame_screen();
            let half = screen * 0.5;
            // `float num = 1f / Main.GameViewMatrix.RenderZoom.X`
            // (`PlayerInput.cs:2570`) — the reciprocal multiplies the
            // screen-centred offset, then `(int)` truncates (`:2572-2575`).
            let inv_zoom = 1.0 / snapped_render_zoom(screen, draw_zoom);
            let zoomed = |p: Vec2| {
                Vec2::new(
                    (half.x + (p.x - half.x) * inv_zoom) as i32 as f32,
                    (half.y + (p.y - half.y) * inv_zoom) as i32 as f32,
                )
            };
            self.mouse_tick_delta = zoomed(self.mouse_pos) - zoomed(self.mouse_tick_prev);
            self.mouse_tick_prev = self.mouse_pos;
        }
        // `Main.GlobalTimerPaused` (`CaptureCamera.cs:112`/`:390`): the
        // animation clock is frozen for the capture. `anim_time` feeds the
        // sky/star/shimmer shader phases, so between chunks it must not drift.
        if !self.capture.is_capturing() {
            if FIXED_STEP_CLOCK_LIVE && self.shot_path.is_none() {
                // `Main.cs:17118-17121`: `GlobalTimeWrappedHourly =
                // (float)(gameTime.TotalGameTime.TotalSeconds % 3600.0)` — the
                // wall-clock TotalGameTime, which the fixed-step replacement
                // keeps (`:17290`). A still-running anchor reproduces it; the
                // capture-freeze above holds the last value like the C#
                // `GlobalTimerPaused`. The headless harness and `TR_SHOT`
                // keep the deterministic dt sum (the pin at `:210`).
                let anchor = *self.anim_clock_anchor.get_or_insert_with(Instant::now);
                self.anim_time = anchor.elapsed().as_secs_f32() % 3600.0;
            } else {
                self.anim_time += dt;
            }
        }
        // `UserInterface.Update`'s lockout countdown
        // (`UserInterface.cs:203-204`): the pointer machine's 200 ms
        // state-change gate decays with the frame step, deterministic under
        // `TR_SHOT` (dt pinned to 1/60 above). `Main.UpdateUIStates`
        // (`Main.cs:17767-17780`, called at `:17314`) runs this whichever UI
        // side is live, so it must not sit inside the in-game branch below —
        // see [`App::tick_pointer_clock`]. The capture gate freezes it.
        if !self.capture.is_capturing() {
            self.tick_pointer_clock(dt);
        }
        // `UserInterface.Update`'s hover pass (`:190-212`): the element under
        // the pointer is re-tested every frame, and the false→true edge plays
        // `FadedMouseOver`'s sound 12. The `CursorMoved` arm keeps the cheap
        // early path; this per-frame pass catches a layout change under a
        // stationary pointer (wheel scroll, screen switch), which the C# sees.
        // c0112/a13-107: the capture gate returns from `DoUpdate` at
        // `Main.cs:17161-17165` before `UpdateUIStates` (`:17314`) and its
        // `MenuUI.Update` hover pass, so a capturing frame must not fire the
        // hover edge (it plays `Menu_Tick`).
        if !self.capture.is_capturing() {
            // A08-0238 — `EmoteButton.Update` -> `UpdateFrame`
            // (`EmoteButton.cs:38-50`) runs from `Main.UpdateUIStates`
            // (`Main.cs:17314` -> `InGameUI.Update` `:17775`) on every
            // accepted update, ABOVE the focus return (`:17402-17413`) and
            // the pause gate (`:17469`), independent of
            // `EmoteBubble.UpdateAll` (`:17415-17418`, `!gamePaused`).
            self.emotes.update_buttons();
            if self.front.is_some() {
                let hit = self.front_hit();
                self.front_hover_tick(hit);
            } else {
                self.front_hover_hit = None;
            }
            // A08-0294 — `UIList.DrawSelf`'s `Recalculate` -> `SetView`
            // (`UIList.cs:179-186,130-137`; `UIScrollbar.cs:72-78`) pins the
            // persistent view position every frame; the hover pass above read
            // the previous clamped offset, like the C# Update before Draw.
            self.clamp_front_scroll();
            // A08-0296 — `UIScrollbar.DrawSelf`'s drag arm
            // (`UIScrollbar.cs:109-112`) runs every draw, not only on
            // `CursorMoved`: a handle grab with a stationary pointer still
            // re-derives the view from the `-3`-shifted, `(int)`-truncated
            // handle, and a layout change mid-hold follows.
            if self.front_scroll_drag.is_some() {
                self.front_scrollbar_drag();
            }
        }
        // A07-0039 / `Main.cs:17316-17317`: `Filters.Scene.Update(gameTime);
        // Overlays.Scene.Update(gameTime);` run in the DoUpdate head on every
        // accepted non-capturing update — above the focus-pause return
        // (`:17402-17413`), the gameMenu return (`:17441-17447`) and the
        // `ShouldUpdateEntities() && WorldUpdateStepper.ShouldUpdateWorld()`
        // gate (`:17553`) — while only `SceneState.Update` (`:18096`) stays on
        // the step-gated tail (`camera_scene_tail`). The graphics gates follow
        // the live menu toggles (`TR_*` pins override).
        if !self.capture.is_capturing() {
            self.filter_driver.sync_settings(&self.settings);
            self.filter_driver.update_filters_head(
                dt,
                self.wind.speed_current,
                self.window_focused && !self.game_paused,
            );
        }
        // `Main.cs:17323-17326`: the PVP/team-change lockout counts down once per
        // update, beside the UI-state tick (`UpdateAudio`/`ItemSlot.UpdateInterface`
        // neighbours) — not on the fixed world step. Both sit after the capture
        // gate (`Main.cs:17161-17165`), so a capturing frame freezes them.
        if !self.capture.is_capturing() && self.team_cooldown > 0 {
            self.team_cooldown -= 1;
        }
        // W4-g56 — `ItemSlot.UpdateInterface()` (`Main.cs:17321`): the slot
        // glow decay runs once per game update beside the team cooldown (the
        // same pre-`gameMenu`-return region, menus included). The chest pair
        // also honours `forceClearGlowsOnChest` (`Player.ChestChangeEvents`).
        // The capture gate freezes it with the team cooldown.
        if !self.capture.is_capturing() {
            // `ItemSlot.UpdateInterface`'s pulse loop (`ItemSlot.cs:517-524`)
            // clears a blocked-slot pulse when the slot's live item is air:
            // thread the live `(context, slot)` → `Item.IsAir` here (the
            // armed contexts are grid 0, coins 1, ammo 2 and bank4 32).
            let grid = &self.inventory;
            let equip = &self.equip;
            let bank = self.player.as_ref().map(|p| &p.banks[3]);
            self.slot_glow.update_interface_with_air(|context, slot| {
                let idx = usize::try_from(slot).unwrap_or(usize::MAX);
                match context {
                    0 => grid.get(idx).is_none_or(|s| s.is_air()),
                    1 => equip.coins.get(idx).is_none_or(|s| s.is_air()),
                    2 => equip.ammo.get(idx).is_none_or(|s| s.is_air()),
                    32 => bank.and_then(|b| b.get(idx)).is_none_or(|s| s.is_air()),
                    _ => false,
                }
            });
        }
        // `Main.DoUpdate_AnimateDiscoRGB` (`Main.cs:17421`): the disco-ball
        // colour cycle. It sits after the focus-pause return (`:17402-17413`)
        // and after the capture gate (`:17161-17165`), so both freeze it.
        if !self.capture.is_capturing() && !self.focus_paused_now() {
            self.advance_disco();
        }
        let anim_time = self.anim_time;
        // The debug free-camera pan is player input, so it never runs on a
        // focus-paused (unfocused) or capturing frame.
        if !self.follow_player && !self.capture.is_capturing() && !self.focus_paused_now() {
            self.pan_camera(dt);
        }
        // `Main.UpdateWorld_Time` (`Main.cs:18083-18097`, the `Main.UpdateTime`
        // call) is the last phase of the world branch's entity half, and the C#
        // never reaches it while `Main.gameMenu` is set (`Main.cs:17441-17447`
        // returns before `DoUpdateInWorld`). It therefore runs *inside* the
        // in-world branch below, after the dust pass — see the phase list there
        // (S1-B-1) and `docs/ANALYSIS.md` "World update order".
        // `Main.DoUpdate_AutoSave` (`Main.cs:17220`) runs at the C# call site
        // in [`App::frame`], before the banked-step gate — see
        // [`App::autosave_tick`].

        (dt, anim_time)
    }

    /// `Main.saveTime.ElapsedMilliseconds` (`Main.cs:20025`/`:20037`): the
    /// stopped portion [`App::autosave_elapsed`] plus the running anchor.
    fn autosave_elapsed_ms(&self) -> u128 {
        (self.autosave_elapsed
            + self.autosave_start.map_or(Duration::ZERO, |t| t.elapsed()))
        .as_millis()
    }

    /// `Main.DoUpdate_AutoSave` (`Main.cs:20017-20051`), run at its C# call
    /// site (`:17220`, every refresh after the capture gate and before the
    /// update accumulator's sub-step return): a wall-clock `saveTime`
    /// Stopwatch, not a sum of accepted fixed steps. The three branches — a
    /// client (netMode 1) saves its toon every 300 s (no world write); a
    /// host/server (netMode 2) or single-player with Autosave on world-saves
    /// every 600 s (the toon rides along for single-player only); otherwise
    /// the stopwatch is stopped (`:20047-20050`) and its elapsed time is
    /// PRESERVED, not reset. In C# Host & Play the human player's process is
    /// itself a `netMode == 1` client (`Main.HostAndPlay` → `StartTcpClient`,
    /// `Netplay.cs:707`), so it keeps the 300 s toon cadence while the
    /// separate server process world-saves every 600 s; `NetRole::Host` folds
    /// both roles, so it runs both cadences here (c3628). The `gameMenu`
    /// check (`!gameMenu`, `:20019`/`:20031`) freezes it on menu/front
    /// frames; c1416: the in-game chest/sign keyboard is a `Main.InGameUI`
    /// overlay that never sets `Main.gameMenu`, so it must not freeze
    /// autosave.
    fn autosave_tick(&mut self) {
        let in_world_keyboard = matches!(
            self.front.as_ref(),
            Some(crate::app::flow::FrontScreen::Keyboard(s))
                if matches!(
                    s.tail,
                    crate::app::flow::KeyboardTail::ChestRename
                        | crate::app::flow::KeyboardTail::SignEdit
                        | crate::app::flow::KeyboardTail::DebugCommandSearch
                        | crate::app::flow::KeyboardTail::DebugLoadoutSearch
                )
        );
        let game_menu = self.menu.is_some() || (self.front.is_some() && !in_world_keyboard);
        let client = matches!(self.net, crate::app::NetRole::Client(_));
        let host = matches!(self.net, crate::app::NetRole::Host(_));
        if game_menu || !(client || host || self.settings.auto_save) {
            // `saveTime.Stop()` (`:20047-20050`): stop, preserving elapsed.
            if let Some(t) = self.autosave_start.take() {
                self.autosave_elapsed += t.elapsed();
            }
            return;
        }
        if self.autosave_start.is_none() {
            self.autosave_start = Some(Instant::now());
        }
        let elapsed_ms = self.autosave_elapsed_ms();
        if host {
            // Local client toon save every 300 s (`Main.cs:20019-20029`)
            // + in-process server world save every 600 s
            // (`:20031-20045`). The toon half only applies when a local
            // player is present (the dedicated server process skips it).
            let local = self.player.is_some();
            if elapsed_ms > 600_000 {
                // `saveTime.Reset()` (`:20039`): zero the stopwatch.
                self.autosave_elapsed = Duration::ZERO;
                self.autosave_start = None;
                self.autosave_toon_done = false;
                if local {
                    self.save_toon();
                }
                self.save_world();
            } else if local && !self.autosave_toon_done && elapsed_ms > 300_000 {
                self.autosave_toon_done = true;
                self.save_toon();
            }
        } else if elapsed_ms > if client { 300_000 } else { 600_000 } {
            // `saveTime.Reset()` (`:20027`/`:20039`).
            self.autosave_elapsed = Duration::ZERO;
            self.autosave_start = None;
            if client {
                self.save_toon();
            } else {
                // `WorldGen.saveAndPlay` (`:20044`): the single-player
                // arm drains the toon trio inside `save_world`
                // (`saveglue.rs`, `:298-303`).
                self.save_world();
            }
        }
    }

    /// The draw side's per-frame interface state — the block `frame_head`
    /// used to compute (a13-frame-01-4). Every call here is a DRAW-side pass in
    /// the C#: `DrawInventory`'s reforge head (`Main.cs:42650-42671`),
    /// `IngameOptions.Draw`'s hover/scale cues, `DrawInterface_29_SettingsButton`
    /// (`Main.cs:46750-46765`), `DrawPageIcons`' tail (`Main.cs:43996-44000`)
    /// and `DrawInterface_38_MouseCarriedObject` (`Main.cs:46347`). All of them
    /// are reached from `DrawInterface(gameTime)` (`Main.cs:46087`) inside
    /// `DoDraw` (`Main.cs:63392`), i.e. AFTER the whole `DoUpdate` ended
    /// (`SceneState.Update` is its tail, `Main.cs:18096`), so they must run
    /// after `update_world_frame`, not in the update head — otherwise the
    /// world tick reads one frame of stale/early UI state.
    pub(crate) fn frame_draw_side_state(&mut self) {
        // `DrawInterface`'s layer walk stops at the first layer that returns
        // false (`Main.cs:46094-46098`): layer 8 (`hideUI`, `:47408-47416`) and
        // layer 10 (`CaptureManager.Instance.Active` — the capture-selection
        // interface, `:47418-47427`) abort before layers 11/26/27/29/38.
        if self.hide_ui || self.capture.interface.active {
            return;
        }
        // Layer 11 (`DrawInterface_11_IngameOptionsMenu`, `Main.cs:47393-47406`)
        // draws `IngameOptions.Draw` while the window is open and returns false:
        // layers 12..41 (the layer-26 `InReforgeMenu` clear, the layer-27
        // `DrawInventory` reforge head, layer 29's SettingsButton and layer 38's
        // MouseCarriedObject) never run. `IngameOptions.Draw`'s own tail calls
        // `Main.DrawInterface_29_SettingsButton()` (`IngameOptions.cs:1458`), so
        // the Settings-button pass below still runs while the options are open.
        let options_open = self.ingame_options.open;
        if options_open {
            // `IngameOptions.Draw`'s per-frame hover/animation state and its
            // `SoundEngine.PlaySound(12)`/`(10)` cues (`IngameOptions.cs:157-199`,
            // `:421-436`) — plus the sticky bar drag (`:424`). The drag reads
            // `Main.mouseLeft` — the physical left button (`mine_down`), not
            // the removed front-end pointer machine `left_held` helper, which
            // only tracked the cached `WasDown` of the 888 screens' presses.
            if let Some(cue) = crate::ui::ingame_options::update(self, self.mine_down) {
                // W4-d79 — the options-screen hover/animation cues (cases 10/12)
                // ride the single-voice pool (draw-free).
                self.audio.play_menu(cue);
            }
        } else {
            // `Main.GUIChatDraw` (`Main.cs:47949-47955`) → `NPCChatPanel.Draw`
            // → `PrepareText` (`NPCChatPanel.cs:190-215`): the Dryad cola
            // display override + reroll `GetChat` state machine run at the
            // draw-time slot (c1822/c1823).
            self.update_dryad_chat_override();
            // `Main.DrawInterface_26_InterfaceLogic3` (`Main.cs:46896-46909`):
            // with the inventory closed, `InReforgeMenu = false` and the slot item
            // returns through `dropItemCheck` (`Player.cs:5123-5127`); C# leaves
            // the `mouseReforge` latch untouched here. Layer 26
            // (`Main.cs:45998-46002`) runs BEFORE layer 27 (`:46003-46006`), so
            // this clear precedes the reforge head below.
            if !self.inventory_open && self.in_reforge_menu {
                self.in_reforge_menu = false;
                self.return_reforge_slot();
            }
            // `ItemSlot.ResetInventoryStateCounters` (`ItemSlot.cs:3270-3273`),
            // called from `Main.DrawInterface_26_InterfaceLogic3` (`Main.cs:46908`):
            // the static `dyeSwapCounter` is zeroed on every frame the inventory is
            // closed, so `DyeSwap` restarts its round-robin at 0 on reopen.
            if !self.inventory_open {
                self.dye_swap_counter = 0;
            }
            // `Main.DrawInventory`'s reforge head (`Main.cs:42650-42671`): the
            // button's hover-scale animation, the unhovered cooldown clear and
            // the force-close gate. Layer 27 calls `DrawInventory()` only when
            // `playerInventory` (`Main.cs:46869-46877`), so it never steps with
            // the inventory closed.
            if self.inventory_open {
                self.update_reforge_menu();
            }
            // `Main.DrawPageIcons`' tail (`Main.cs:43996-44000`,
            // `ItemSlot.SelectEquipPage` + the `EquipPage = EquipPageSelected`
            // fallback): the drawn page is whatever the held item forces, else the
            // page the player selected with the tabs. Recomputed every frame so the
            // auto-jump is undone the moment the cursor stack empties.
            self.resolve_equip_page();
            // `DrawInterface_38_MouseCarriedObject`'s per-frame head lifecycle
            // (`Main.cs:46347-46410`) + the closed-inventory clear (`:46892`).
            self.refresh_mouse_npc();
        }
        // `Main.DrawInterface_29_SettingsButton` (`Main.cs:46750-46765`): the
        // Settings button's position, its `exitScale` hover animation and the
        // `_settingsButtonIsPushedToSide` latch. Runs every frame the button is
        // live (`playerInventory || ingameOptionsWindow || dead`,
        // `Main.cs:46753`) because the inventory's accessory column reads the
        // latch. While the options window is open the layer-11 draw aborts
        // `DrawInterface`, but `IngameOptions.Draw`'s tail calls
        // `Main.DrawInterface_29_SettingsButton()` itself
        // (`IngameOptions.cs:1458`), with `ingameOptionsWindow = true` so the
        // column-avoidance branch is skipped (`Main.cs:46730`) and
        // `clickAction = IngameOptions.Close`.
        // c0612 — an active `IngameFancyUI` overlay (bestiary / achievements /
        // emote wheel / debug) makes `DrawInterface_12_IngameFancyUI` return
        // false (`IngameFancyUI.cs:190-229`), so layer 29 never runs while one
        // is up; the button's layout and hover latch stay frozen there.
        if self.ingame_options.open
            || (!self.fancy_overlay_open()
                && (self.inventory_open
                    || self.player.as_ref().is_some_and(|p| p.dead)))
        {
            // `Main.DrawInterface_29_SettingsButton` runs under `SetZoom_UI`
            // (`Main.cs:62403` -> `DrawInterface`): the button layout and
            // hover read the logical interface screen/pointer, not the raw
            // backbuffer (review confirm P1).
            let (sw, sh) = self.hud_screen_size();
            let (m_h, mouse) = (self.main_m_h(), self.hud_pointer());
            let dead = self.player.as_ref().is_some_and(|p| p.dead);
            // `Main.cs:46821` `&& !LocalPlayer.mouseInterface`: the options
            // panel's `_GUIHover` rect (`IngameOptions.cs:143-148`) and the
            // port's HUD hover claims (before the button's own claim, A08-0127)
            // suppress the button's hover latch; `IgnoreMouseInterface` is the
            // separate `:46823` arm (`refresh_button` keeps the latch then).
            let mouse_claimed = self.mouse_interface_before_settings_button()
                || (self.ingame_options.open
                    && crate::ui::ingame_options::contains(
                        mouse,
                        crate::ui::ingame_options::panel_rect(Vec2::new(sw, sh)),
                    ));
            // W4-g22 — the previous frame's `Main.mouseExit` latch: the C#'s
            // `ref mouseOver` reads last frame's value at `:45599`.
            let was_over = self.ingame_options.button_mouse_over;
            let ignore_mouse = self.ignore_mouse_interface();
            crate::ui::ingame_options::refresh_button(
                &mut self.ingame_options,
                &self.lookups,
                Vec2::new(sw, sh),
                m_h,
                dead,
                mouse,
                // `Main.cs:45508`: the LIVE row count (W4-g87) — the Demon
                // Heart's slot-8 row shifts the Settings-button avoidance.
                crate::ui::inventory::ExtraAccessoryShow::of(self.player.as_ref()).count(),
                false,
                mouse_claimed,
                ignore_mouse,
            );
            // W4-g22 — `Main.DrawSettingButton`'s hover-enter cue
            // (`Main.cs:46825-46828`): ONE sound 12 on the `!mouseOver` edge.
            // The `IgnoreMouseInterface` gate (`:46823`) is the port's
            // `ignore_mouse_interface()`; `mouseInterface` already cleared the
            // latch above.
            if let Some(cue) = crate::main_sounds::settings_button_tick(
                self.ingame_options.button_mouse_over,
                was_over,
                !self.ignore_mouse_interface(),
            ) {
                // c0114/a13-106: `SoundEngine.PlaySound(12)` (`Main.cs:46827`)
                // is the single-voice `Menu_Tick` slot (case 12,
                // `LegacySoundPlayer.cs:771-781` — Stop old + recreate), the
                // same pool the IngameOptions cues ride above.
                self.audio.play_menu(cue);
            }
        }
    }

    /// The shared per-frame setup — the region between the head and the two
    /// frame branches: the GPU (or the inline 1600×900) screen size the whole
    /// frame draws into, the minimap's `m_h`, the OS cursor visibility, the
    /// audio listener and pool update, the ambience waterfall/lavafall loops,
    /// the menu music, and the front end's pending **world swap** at a frame
    /// boundary (after the swap, before the world branch, so a half-ticked world
    /// never shows).
    ///
    /// Yields `(screen, m_h)` — both are consumed deep in the draw half.
    /// `FocusHelper.UpdateFocus`'s OS-pointer rule (`FocusHelper.cs:153-163`):
    /// hidden while this window is the selected application on EVERY screen —
    /// the world (its own cursor draws with the HUD and over the fullscreen
    /// map, `Main.cs:56037-56040`, `:62160-62164`), the front screens and the
    /// menu (`Main.DrawMenu`'s cursor tail, `Main.cs:53273`) — and restored
    /// when unfocused.
    fn in_world_os_cursor_hidden(&self, _no_hud: bool) -> bool {
        // `FocusHelper.UpdateFocus` (`FocusHelper.cs:153-163`): `!IsSelectedApplication`
        // restores the OS pointer and returns; focused hides it.
        self.window_focused
    }

    /// The screen the frame draws into (`Main.screenWidth/Height`): the GPU
    /// swapchain, else the inline 1600x900 headless fallback. Shared by the
    /// setup and the update head's `SetZoom_MouseInWorld` base
    /// (`PlayerInput.cs:2563-2577`), which read the SAME single screen in the
    /// C# — `App::screen_size()`'s 1280x720 fallback is not the frame's.
    fn frame_screen(&self) -> Vec2 {
        self.gpu
            .as_ref()
            .map(|g| Vec2::new(g.config.width as f32, g.config.height as f32))
            .unwrap_or(Vec2::new(1600.0, 900.0))
    }

    fn frame_shared_setup(&mut self, dt: f32) -> (Vec2, f32) {
        // The fullscreen map's pylon marker click reads the left-press edge
        // in the DRAW (`TeleportPylonsMapLayer.cs:83`), which runs after the
        // click cluster consumes `ui_left_press` — snapshot it here, before
        // `update_world_frame`'s `in_world_click_cluster` clears it.
        self.map_left_press = self.ui_left_press;
        // c0111/a13-108 — `PlayerInput.UpdateMainMouse` at the `DoDraw` head
        // (`Main.cs:63411`, `PlayerInput.cs:915-921`): every drawn frame
        // re-snapshots `Main.lastMouse` to the live pointer — the focus-paused
        // and capture frames included — so the next update's
        // `SetZoom_MouseInWorld` delta (`PlayerInput.cs:2563-2577`) only spans
        // the motion since the last drawn frame. `mouse_tick_prev` is that
        // `lastMouse` raw-screen position.
        self.mouse_tick_prev = self.mouse_pos;
        // S1-E-17 — `Main.mouseLeftRelease` for `CaptureManager.Instance.Update`
        // (`Main.cs:46187` world / `:62166` map). The C# sets it to
        // `!Main.mouseLeft` at the draw tail (`:51905-51912`, `:62172-62179`),
        // so it is LAST frame's raw-button-up (`Main.mouseLeft` =
        // `Triggers.Current.MouseLeft`, `PlayerInput.cs:906` — the raw
        // `mouse_down`, not the controlUseItem-folded `mine_down`).
        self.capture_left_release = !self.mouse_prev_down;
        self.mouse_prev_down = self.mouse_down;
        let screen = self.frame_screen();

        // `Main.DrawInterface_16_MapOrMinimap` (`Main.cs:46998-47026`): `mH =
        // 256` (`:47007`) while the minimap HUD is live — `mapEnabled && !mapFullscreen
        // && mapStyle == 1` (the fullscreen map draws no HUD at all,
        // `Main.cs:62147-62181`); the `+ 600` push-up clamp sits in `main_m_h`.
        // The SETUP's own `screen` (the 1600x900 inline fallback when no GPU)
        // is the height the whole frame draws into, so `mH` must clamp against
        // THAT logical height, not `App::screen_size()`'s 720 fallback — the
        // two differ headlessly (the do-not-unify note, S1-B-8 DW-1.3). The
        // `+600` push-up divides by the applied UI scale (K10-6) and folds the
        // K10-22 extra-accessory row, exactly like `App::main_m_h`.
        let minimap_live = self.settings.map_enabled
            && self.map.as_ref().is_some_and(|m| !m.open)
            && self.map_style == 1;
        let hud_h = screen.y / self.settings.applied_ui_scale(screen.x, screen.y);
        let extra_row =
            crate::ui::inventory::ExtraAccessoryShow::of(self.player.as_ref()).count() > 0;
        let m_h = crate::ui::minimap::main_m_h_with_map_enabled(
            self.settings.map_enabled,
            minimap_live,
            hud_h,
            extra_row,
        );

        // `FocusHelper.UpdateFocus` (`FocusHelper.cs:153-163`): the OS pointer
        // is hidden whenever this window is the selected application, on every
        // screen; unfocused it is restored (`:156`). The game's own cursor
        // draws on the front/menu screens (`frame/draw.rs`, `Main.cs:53273`)
        // as well as in the world (`DrawInterface_36_Cursor`,
        // `Main.cs:46420-46486`).
        let in_world_cursor = self.in_world_os_cursor_hidden(crate::env::no_hud());
        let vanilla_cursor = in_world_cursor;
        if self.os_cursor_hidden != Some(vanilla_cursor) {
            if let Some(w) = &self.window {
                w.set_cursor_visible(!vanilla_cursor);
            }
            self.os_cursor_hidden = Some(vanilla_cursor);
        }

        // `Main.NotifyOfEvent(GameNotificationType.Damage)` (`Main.cs:17092-
        // 17101`, `Player.cs:38606`): the queued `Damage` notification flashes
        // the taskbar icon while the window is unfocused
        // (`FocusHelper.AllowTaskbarFlash = !IsSelectedApplication`,
        // `FocusHelper.cs:131`); winit's `Informational` is the taskbar-button
        // flash. `FlashIconForEvents` (default `All`, `Main.cs:292`) stays
        // unmodelled (settings.rs `UNMODELLED`), so the `Damage` bit is
        // treated as armed. C#'s `QueueMainThreadAction` -> this frame.
        if self
            .player
            .as_mut()
            .is_some_and(|p| p.take_damage_notification())
            && !self.window_focused
        {
            if let Some(w) = &self.window {
                w.request_user_attention(Some(winit::window::UserAttentionType::Informational));
            }
        }
        // `Main.NotifyOfEvent(GameNotificationType.SpawnOrDeath)` (`Player.cs:
        // 37907` Spawn / `:39211` KillMe, `Main.cs:17092-17101`): the same
        // unfocused taskbar flash as the `Damage` bit. A10-0061.
        if self
            .player
            .as_mut()
            .is_some_and(|p| p.take_spawn_or_death_notification())
            && !self.window_focused
        {
            if let Some(w) = &self.window {
                w.request_user_attention(Some(winit::window::UserAttentionType::Informational));
            }
        }

        // a13-mod-05-2 / c1416: the in-game chest/sign rename is a `Main.InGameUI`
        // overlay (`IngameFancyUI.OpenVirtualKeyboard`, `IngameFancyUI.cs:86-160`)
        // that never touches `Main.gameMenu` (the world branch reads the same
        // predicate). Hoisted ahead of the play-timer, listener, ambience and
        // menu-music gates below so none of them classify it as gameMenu.
        let in_world_keyboard = matches!(
            self.front.as_ref(),
            Some(crate::app::flow::FrontScreen::Keyboard(s))
                if matches!(
                    s.tail,
                    crate::app::flow::KeyboardTail::ChestRename
                        | crate::app::flow::KeyboardTail::SignEdit
                        | crate::app::flow::KeyboardTail::DebugCommandSearch
                        | crate::app::flow::KeyboardTail::DebugLoadoutSearch
                )
        );
        // `Main.Camera.Center` + the volume sliders for `LegacySoundPlayer.PlaySound`.
        // `Main.UpdateAudio` (`Main.cs:17319`) sits after the capture gate
        // (`:17161-17165`), so a capturing frame freezes the listener + pool.
        if !self.capture.is_capturing() {
            // c3645 - `Main.cs:17166-17169`: `ActivePlayerFileData.
            // UpdatePlayTimer()` sits right after the capture gate.
            // `FocusHelper.AllowCountingPlayerTime` (`FocusHelper.cs:59-71`)
            // counts only while the window is focused and not in the menu
            // (`Main.gameMenu` = `menu.is_some() || front.is_some()` here; the
            // `gamePaused && !IsSelectedApplication` term only matters while
            // unfocused, where `IsActive` is already false). The paused half
            // folds into `play_time_base_ticks` (the `PausePlayTimer` ->
            // `StopPlayTimer` `_playTime += _timer.Elapsed` shape,
            // `PlayerFileData.cs:167-202`), so `save_player_plr` still writes
            // `base + running elapsed`.
            if self.window_focused
                && self.menu.is_none()
                && (self.front.is_none() || in_world_keyboard)
            {
                if self.play_time_started.is_none() && self.player.is_some() {
                    self.play_time_started = Some(std::time::Instant::now());
                }
            } else if let Some(t) = self.play_time_started.take() {
                self.play_time_base_ticks += (t.elapsed().as_nanos() / 100) as i64;
            }
            self.audio.set_listener(sound::Listener {
                camera_center: (self.camera.x, self.camera.y),
                sound_volume: self.settings.sound_volume,
                ambient_volume: self.settings.ambient_volume,
                // `FocusHelper.QuietAmbientSounds => !IsSelectedApplication`
                // (`FocusHelper.cs:109`): with "play when unfocused" on, every
                // ambient-volume cue is scaled by zero while the window is
                // unfocused (`LegacySoundPlayer.cs:415-423`). `window_focused`
                // is the port's `IsSelectedApplication` (`Focused` event).
                quiet_ambient_sounds: !self.window_focused,
                game_menu: self.menu.is_some()
                    || (self.front.is_some() && !in_world_keyboard),
                // The worldgen worker never plays (the port's generation runs to
                // completion before the frame loop starts).
                generating_or_loading: false,
                // A09-0008 / `LegacySoundPlayer.cs:386-389`, `Main.cs:53415`:
                // `netMode == 2` guards only the dedicated server process; the
                // Host & Play human is a netMode-1 client (`Netplay.StartTcpClient`)
                // that owns the local player here, so it hears positioned cues.
                server: listener_is_server(
                    matches!(self.net, crate::app::NetRole::Host(_)),
                    self.player.is_some(),
                ),
            });
            // `Main.musicVolume` — the tracked `SoundType.Music` slider
            // (`ActiveSound.cs:160-162`), mirrored next to the listener.
            self.audio.set_music_volume(self.settings.music_volume);
            // A07-0105 / `Main.starGame` — the Everything/ZENITH trigger
            // (`WorldGen.cs:11238-11241`) is generation-only: on the first
            // non-generating draw `DrawSunAndMoon` clears it (`Main.cs:64615`),
            // so only the running `WorldLoad` job's ZENITH bit counts, never
            // the persisted world seed. AUDIT-4 c3938-c3940.
            let star_game = crate::app::star_game_active(
                self.front.as_ref(),
                self.world_gen_job.as_ref().map(|j| j.seed_flags),
            );
            self.audio.set_star_game(star_game);

            // `SoundEngine.Update` (`SoundEngine.cs:48-68`, S1-E-23): the pause
            // edge (`FocusHelper.PauseSounds` = `!GameplayActive && netMode == 0`,
            // where `GameplayActive = IsSelectedApplication && !gamePaused` —
            // `FocusHelper.cs:11-20`/`:97-105`) rides the window-focus and the
            // S1-B-3 pause gate, then the pool's per-frame update re-volumes
            // every tracked `ActiveSound` against the fresh listener and reaps
            // the dead.
            let pause_sounds = (!self.window_focused || self.game_paused)
                && matches!(self.net, crate::app::NetRole::Off);
            self.audio.update_tracked(pause_sounds);
        }

        // `Main.Ambience` (`Main.cs:13739-13782`): every 15 ticks (¼ s) the
        // waterfall/lavafall loops re-volume from the strength scans; the
        // volume math is the LegacySoundPlayer case 34/35 (the distance
        // attenuation + strength/50 + the 0.2/0.65 multipliers). The strength
        // scans ran in the waterfall pass this frame. The decision half is
        // `ambient_sound::liquid_loop_update` — the (int) PlaySound casts,
        // the lavafall arm's ambientLava Manhattan pick + strength sum
        // (`:13761-13770`) and the out-of-range keep-last-volume arm
        // (`LegacySoundPlayer.cs:383-397` — `flag` false skips the block;
        // the case bodies are `:1249-1279` + `:1279-1307`).
        // `Main.Ambience` runs only at `:17508` — after the focus return
        // (`:17402-17413`), the `gameMenu` return (`:17441-17447`) and the
        // `CanPauseGame` return (`:17469-17474`), with `gamePaused = false`
        // written at `:17476` right before it. The live gate therefore mirrors
        // those four early returns; the stored `game_paused` is stale here
        // (the refocus frame still carries the previous frame's
        // `gamePaused = true` until `update_world_frame`'s pause gate clears
        // it), so reading it skipped Ambience on the first refocus frame
        // (c0115/a13-111). It is NOT net-gated: the call is a plain statement
        // in `Update` (`:17508`); the only nearby `netMode` gates are
        // `updateCloudLayer` (`:17499`) and `snowing` (`:17509`). The
        // `netMode != 1` belongs to `Main.AmbienceServer.Update` (`:17489`), a
        // different system. Its internal cadence is 15 *calls*
        // (`Main.cs:13741-13746`), not a wall-clock accumulator.
        // `Main.cs:17441-17450`: the `gameMenu` block only returns when
        // `netMode != 2`; a Host/server (`netMode == 2`) falls through to
        // `Ambience()` (`:17508`). The focus return (`:17402-17413`) and the
        // `CanPauseGame` return (`:17469-17474`, always false off-line) still
        // gate it, as does the capture gate (`:17161-17165`).
        let host = matches!(self.net, crate::app::NetRole::Host(_));
        let amb_world_live = (host
            || (self.menu.is_none() && (self.front.is_none() || in_world_keyboard)))
            && !self.capture.is_capturing()
            && !self.focus_paused_now()
            && !self.can_pause_game();
        if amb_world_live {
            self.ambient_counter += 1.0;
        }
        if amb_world_live && self.ambient_counter >= 15.0 {
            self.ambient_counter = 0.0;
            // `Main.screenPosition + (screenWidth/2, screenHeight/2)` with
            // the int halving (`Main.cs:13761-13762`); the view's top-left
            // is the same unscaled camera - screen/2 the draw pass feeds
            // `ScreenInfo`.
            let centre = (
                self.camera.x - screen.x * 0.5 + (screen.x as i32 / 2) as f32,
                self.camera.y - screen.y * 0.5 + (screen.y as i32 / 2) as f32,
            );
            for channel in 0..2 {
                let triple = if channel == 0 {
                    self.ambient_waterfall
                } else {
                    self.ambient_lavafall
                };
                let update = crate::ambient_sound::liquid_loop_update(
                    channel,
                    triple,
                    self.ambient_lava,
                    centre,
                    (self.camera.x, self.camera.y),
                    self.settings.ambient_volume,
                    // `LegacySoundPlayer.cs:419-423`: the case-34/35 volume is
                    // zeroed in a menu AND while `QuietAmbientSounds`
                    // (`!IsSelectedApplication`, `FocusHelper.cs:109`) — the
                    // two live in the one `quiet_or_menu` multiplier.
                    self.menu.is_some()
                        || (self.front.is_some() && !in_world_keyboard)
                        || !self.window_focused,
                    self.audio.liquid_loop_playing(channel),
                    self.scene_state.shimmer_alpha,
                );
                if let Some((volume, pan)) = update.volume_pan {
                    self.audio.set_liquid_loop(channel, volume, pan, update.pitch);
                } else if !update.playing {
                    // The stop arm (`:1257-1262`/`:1287-1292`) — volume 0
                    // stops the slot; the out-of-range arm (playing kept)
                    // leaves the live loop untouched.
                    self.audio.set_liquid_loop(channel, 0.0, 0.0, None);
                }
            }
        }

        // `Main.UpdateAudio` runs on every frame, in the menus as well as in
        // the world (`Main.cs:17319`, and the splash path `:17110`); the
        // `Main.gameMenu` arm of `UpdateAudio_DecideOnNewMusic` (`:12455`)
        // picks the title track. The port's audio clock was wired to the world
        // step only, so the front-end screens were silent (BUG-01). The call
        // sits after the capture gate, so a capturing frame freezes it.
        if !self.capture.is_capturing()
            && (self.menu.is_some() || (self.front.is_some() && !in_world_keyboard))
        {
            self.update_menu_music();
        }

        // S1-E-17: the loading screen's per-frame update (`UIWorldLoad.Update`
        // + the `worldGenCallback` completion tail) — the progress latch and
        // the result poll run before the draw, exactly as the C# `UpdateMenu`
        // drives `MenuUI.Update` ahead of `DoDraw`. The capture gate
        // (`Main.cs:17161-17165`) returns before every `UpdateMenu` path, so a
        // capturing frame freezes it.
        if !self.capture.is_capturing() {
            self.update_world_load();
        }

        // `UIVirtualKeyboard.DrawSelf`'s tail (`:789-796`): the sign/chest
        // editor syncs its live text into `Main.npcChatText` every drawn
        // frame (`CopyTextToSign`/`CopyTextToChest`) — the dialog draw
        // reads it. Runs on the front path too (the world branch parks
        // while a front screen is live). W4-f22. The capture gate
        // (`Main.cs:17161-17165`) freezes the UI-state pass it rides.
        if !self.capture.is_capturing() {
            self.keyboard_sync_chat_text();
        }

        // The Advanced tab's Everything-icon glitch walker — the
        // `UIImageFramed.OnUpdate` closure ticks on every `MenuUI.Update`
        // (`WorldSeedOption_Everything.cs:79-96`), drawing from the bare
        // `Main.rand` (the front end runs outside every swap). The capture
        // gate (`Main.cs:17161-17165`) returns before `MenuUI.Update`, so a
        // capturing frame freezes it.
        if !self.capture.is_capturing()
            && matches!(
                self.front,
                Some(crate::app::flow::FrontScreen::WorldCreationAdvanced(_))
            )
        {
            self.world_advanced_glitch.tick(self.rngs.global());
        }

        // The Select World cards' icon animations — each Zenith card's
        // `UIImageFramed.OnUpdate` (`UpdateGlitchAnimation`, `AWorldListItem.cs:
        // 21-41`) and the `UICyclingImage` frame counter tick once per
        // `MenuUI.Update` while the screen is live. The capture gate
        // (`Main.cs:17161-17165`) returns before `MenuUI.Update`, so a
        // capturing frame freezes them; `resort_worlds` restarts both when the
        // list is rebuilt.
        if !self.capture.is_capturing()
            && matches!(
                self.front,
                Some(crate::app::flow::FrontScreen::WorldSelect)
            )
        {
            self.world_icon_state
                .tick(&self.worlds, self.rngs.global());
        }

        // A08-0052 — the workshop publish/import world lists build fresh
        // `UIWorkshopPublishWorldListItem`/`UIWorkshopImportWorldListItem`
        // rows on `OnActivate` (`UIWorkshopSelectWorldToPublish.cs:125-149`,
        // `UIWorkshopWorldImport.cs:131-166`): their `GetIconElement`
        // (`AWorldListItem.cs:171-185`) `UICyclingImage` frame counters and
        // Zenith `UpdateGlitchAnimation` walkers tick once per `MenuUI.Update`
        // while the screen is live (same capture gate as the WorldSelect
        // cards above).
        if !self.capture.is_capturing() {
            let App { front, rngs, .. } = self;
            match front.as_mut() {
                Some(crate::app::flow::FrontScreen::WorkshopPublishWorlds(state)) => {
                    state.icon_state.tick(&state.worlds, rngs.global());
                }
                Some(crate::app::flow::FrontScreen::WorkshopImportWorlds(state)) => {
                    state.icon_state.tick(&state.worlds, rngs.global());
                }
                _ => {}
            }
        }

        // The front end's Play tail (`UIWorldListItem.PlayGame` →
        // `Main.LoadWorld`, BUG-04): the pending world is swapped at a frame
        // boundary — after the front screens' clicks parked it and before the
        // world branch runs, so the swap never interleaves a half-ticked world.
        if let Some(path) = self.play_world.take() {
            // `WorldGen.cs:6711-6715`: `WorldFile.LoadWorld()` runs twice — a
            // failed first attempt is retried once before the `.bak` probe
            // (`:6718`) and the `menuMode` 200/201 load-failed page. A failed
            // `swap_world` leaves the current world untouched, so the retry is
            // safe.
            let mut attempt = self.swap_world(&path);
            if attempt.is_err() {
                attempt = self.swap_world(&path);
            }
            match attempt {
                Ok(()) => {
                    // `Main.LoadWorld` leaves `Main.gameMenu` false, so nothing
                    // may draw over the world the swap just installed (BUG-21:
                    // the lobby used to come back and the Play looked like it
                    // "dropped back" to the menu). `swap_world` ends on
                    // `enter_loaded_world`; this is the tripwire for any path
                    // that reinstates an overlay after it.
                    debug_assert!(
                        self.menu.is_none() && self.front.is_none(),
                        "the world swap must close both front-end sides"
                    );
                    log::info!("world: {}", path.display())
                }
                Err(e) => {
                    // A failed load keeps the current world: the menu stays
                    // alive with its own world rather than a black screen (the
                    // vanilla's `LoadWorld` failure keeps `Main.gameMenu`).
                    log::warn!("world load failed: {e:#}");
                    self.front_hint = Some(format!("world load failed: {e:#}"));
                    // W4-g22 DOC-SWEEP — `WorldGen.playWorldCallBack`'s
                    // failure hop (`WorldGen.cs:6711-6736`): after the double
                    // `LoadWorld` retry (`:6711`/`:6714`) fails, the `.bak`
                    // probe (`:6718`) picks menuMode 200 (backup) / 201
                    // (none); the probe is the same `.bak` sidecar existence.
                    // The page's rows carry the 10/11 cues
                    // (`Main.cs:48843-48876`).
                    let has_backup = {
                        let mut bak = path.as_os_str().to_os_string();
                        bak.push(".bak");
                        std::path::Path::new(&bak).exists()
                    };
                    self.front = None;
                    self.park_menu();
                    self.menu = Some(crate::menu::Menu::open_load_failed(
                        self.settings.clone(),
                        path.clone(),
                        has_backup,
                    ));
                }
            }
        }

        (screen, m_h)
    }

    /// `FocusHelper.UpdateFocus`'s `wantsToPause` half (`FocusHelper.cs:140-141`,
    /// `Main.cs:17400-17413`): `(!IsActive && netMode == 0) && !SettingPlayWhenUnfocused`.
    /// Exposed as a pure predicate so the pre-gate head ticks (`frame_head`) can
    /// skip exactly the work the C#'s early `return` never reaches without
    /// duplicating the condition at every site.
    fn focus_paused_now(&self) -> bool {
        !self.window_focused
            && !self.settings.play_when_unfocused
            && matches!(self.net, crate::app::NetRole::Off)
    }

    /// The focus pause arm (S1-B-3), named by S1-B-8. Returns whether this frame
    /// is focus-paused; the caller gates the in-world branch on the flag, which
    /// is how the port's fused frame reproduces the C#'s early `return` from
    /// *Update* while Draw keeps running (the details at the site below).
    fn frame_focus_pause(&mut self) -> bool {
        // S1-B-3 — the focus pause (`FocusHelper.UpdateFocus`'s `wantsToPause`
        // arm, `Main.cs:17400-17413`): `wantsToPause = (!IsActive &&
        // netMode == 0) && !SettingPlayWhenUnfocused`. A Host/Client never takes
        // the arm (`FocusHelper.cs:141`), so its world keeps updating unfocused.
        // The C# clears the mouse release edges, runs `UpdateMenu` when
        // `gameMenu` (the menu/front path keeps flowing) and returns from
        // *Update* — Draw keeps running, so the port's fused `frame()` gates the
        // world branch instead of returning.
        let focus_paused = self.focus_paused_now();
        if focus_paused {
            // `Main.cs:17404-17405`: the mouse release edges clear every
            // focus-paused frame, so no edge accumulated while unfocused fires
            // on refocus. The port's frame-consumed click edges are the
            // press-edge pair the click cluster reads (`mouseLeftRelease` has
            // no stored per-frame flag here — releases are window events); the
            // held flags stay untouched exactly like the C# leaves `mouseLeft`
            // alone.
            self.ui_left_press = false;
            self.ui_right_press = false;
            // `Main.cs:17410`: `Main.gamePaused = true` (the `UpdateMenu` arm
            // above it keeps the menu/front path alive — nothing to call here,
            // its per-frame work is draw/event-driven).
            self.game_paused = true;
        } else if self.menu.is_some() || self.front.is_some() {
            // `Main.UpdateMenu` (`Main.cs:20136`, reached from the `gameMenu`
            // arm at `:17443`): a live menu/front update clears `gamePaused`,
            // so the pause a previous focus-paused frame latched never rides
            // into `pause_sounds`/`amb_world_live`.
            self.game_paused = false;
        }

        focus_paused
    }

    /// `IngameFancyUI.OpenUIState` → `UIBestiaryTest.OnOpenPage`
    /// (`UIBestiaryTest.cs:63-66`): the env-driven open (`TR_BESTIARY`)
    /// builds its working set on the first open frame; the click-open
    /// already ran `on_open`. Closing re-arms the latch. W4-e23.
    /// Snapshot the world flags the bestiary stat card and `ByStat` sort read
    /// live from `Main`: `Main.hardMode` (`ScaleStats_ForExpertHardmode`,
    /// `NPC.cs:18195`), `NPC.downedPlantBoss` (the bump's `num2` 80/100,
    /// `:18589-18593`), `Main.getGoodWorld` (the twin arms, `:18232-18261`) and
    /// the active-NPC `type` list for `NPC.AnyNPCs` (`NPC.cs:91133-91143`).
    pub(crate) fn sync_bestiary_ui_flags(&mut self) {
        self.bestiary_ui.hard_mode = self.world.hard_mode;
        self.bestiary_ui.downed_plant_boss = self.world.downed_plant_boss;
        self.bestiary_ui.get_good_world = self
            .world
            .seeds
            .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
        self.bestiary_ui.live_npcs.clear();
        self.bestiary_ui
            .live_npcs
            .extend(self.npcs.iter().filter(|n| n.hp > 0).map(|n| n.kind.cs_id() as i32));
        // `Main.netMode` (`NPC.GetActivePlayerCount`, `NPC.cs:18540-18555`) and
        // the `(active, ghost)` slots: the local player plus the net mirrors.
        let net_mode = crate::bug_net::app_net_mode(self) as i32;
        let local_slot = self.player.as_ref().map(|p| (true, p.ghost));
        let remote_count = self.remote_players.len();
        // `ItemDropBestiaryInfoElement.ShouldShowItem` → `CanShowItemDropInUI`
        // (`ItemDropBestiaryInfoElement.cs:31-46`): the live mode/seed snapshot.
        let seeds = self.world.seeds;
        let skyblock = self.world.skyblock_low_tiles;
        let ui = &mut self.bestiary_ui;
        // A08-0107 — the rest of the `NPC.SetDefaults` seed tail
        // (`NPC.cs:17883-17890`) for the stat card and ByStat sort.
        ui.zenith_world = seeds.contains(tr_core::seeds::SeedFlags::ZENITH);
        ui.remix_world = seeds.contains(tr_core::seeds::SeedFlags::REMIX);
        ui.tenth_anniversary = seeds.contains(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY);
        ui.net_mode = net_mode;
        ui.player_slots.clear();
        if let Some(slot) = local_slot {
            ui.player_slots.push(slot);
        }
        ui.player_slots.extend((0..remote_count).map(|_| (true, false)));
        ui.drop_world = crate::bestiary_filter::DropUiWorld::from_world(
            ui.difficulty,
            ui.hard_mode,
            ui.crimson,
            seeds,
            skyblock,
        );
    }

    fn bestiary_open_latch(&mut self, screen: Vec2) {
        if self.bestiary_open {
            // C# reads `Main.expertMode` (`Main.cs:2899` = `Difficulty >=
            // Expert`), `Main.Difficulty` (`Main.cs:2901`) and
            // `WorldGen.crimson` live. Refresh all three identity fields on
            // every open frame (not only the env-open latch): the click-open
            // path sets only `expert` before `on_open`, which sets `opened`
            // (clicks.rs), so a `!opened`-guarded snapshot left difficulty at
            // its Classic default and crimson false.
            // The faithful ladder in `App::expert_mode()` (creative override +
            // the For-the-Worthy bump included), not the raw `game_mode`.
            self.bestiary_ui.expert = self.expert_mode();
            // `Main.Difficulty` (`Main.cs:2901`) — the stat card's
            // `ScaleStats_ByDifficulty` curves (`NPC.cs:18215-18224`).
            self.bestiary_ui.difficulty = self.world_difficulty();
            // `WorldGen.crimson` (the live `World.crimson`): the
            // Desert Djinn / Tomb Crawler portrait-backdrop arm
            // (`BestiaryPortraitBackgroundBasedOnWorldEvilProviderPreference
            // InfoElement.cs:22-28`, a11-best-07-1).
            self.bestiary_ui.crimson = self.world.crimson;
            // `Main.hardMode`, `NPC.downedPlantBoss`, `Main.getGoodWorld` and
            // the live `NPC.AnyNPCs` scan: the stat card's `NPC.ScaleStats`
            // inputs (`NPC.cs:18190-18213`, `:18232-18261`, `:18557-18605`).
            self.sync_bestiary_ui_flags();
            if !self.bestiary_ui.opened {
                // `SetState` → `state.Activate()` → `OnActivate` (`A08-0165`).
                self.bestiary_search_activate();
                self.bestiary_ui.on_open(&self.bestiary, screen);
            } else if self.bestiary_ui.on_resize(&self.bestiary, screen) {
                // `UIBestiaryTest.Recalculate` → `FillBestiarySpaceWithEntries`
                // deselects on a layout change (`UIBestiaryTest.cs:335-343`).
                self.bestiary_selected = None;
            }
        } else {
            self.bestiary_ui.opened = false;
            self.bestiary_ui.last_screen = None;
        }
    }

    pub(crate) fn frame(&mut self) {
        // `Main.cs:2271-2273`: the 1.4.6.2 defaults are
        // `FrameSkipMode.Subtle` + `improvedSubtleFrameSkip = true`. The
        // accumulator gate at `Main.cs:17279`
        // (`Off || (Subtle && !improvedSubtleFrameSkip)`) is therefore false by
        // default: the block `:17281-17295` (sub-tick return + fixed 1/60
        // stamp) does not run, `IsFixedTimeStep` is false while the window is
        // active (`:17228`), and `DoUpdate` receives the real elapsed step on
        // every presented frame. `Main.EndDraw` (`:63360-63379`) only paces
        // the presents to ~1/60 (the port's WaitUntil in `app/loop.rs`).
        // `IMPROVED_SUBTLE_FRAME_SKIP` mirrors the default; the old fixed-step
        // banked gate belongs to the non-default `FrameSkipMode.Off` /
        // `!improvedSubtleFrameSkip` branch and stays behind the flag.
        const IMPROVED_SUBTLE_FRAME_SKIP: bool = true;
        // The frame's wall-clock stamp: the update clock consumes it and the
        // draw half's filter/render passes timestamp off it, so the
        // orchestrator takes it and hands it down.
        let now = Instant::now();
        let wall_step = now.duration_since(self.last_frame).as_secs_f32();
        // `Netplay.UpdateInMainThread` (`Main.cs:17170`) sits in the DoUpdate
        // head — after the capture gate (`:17161-17165`) and BEFORE autosave
        // (`:17220`), the accumulator gate (`:17279-17290`) and all UI/audio
        // work (`MouseOversClear` `:17310`, `UpdateUIStates` `:17314`,
        // `UpdateAudio` `:17319`) — and runs on every update (menu/front
        // frames included, per the `gameMenu` return at `:17441-17447`;
        // `:17180-17183` is only the `mapFullscreen = false` reset).
        // A07-0017: drain the queued packets BEFORE the save so an autosave
        // frame sees this frame's edits (host world / client toon).
        if !self.capture.is_capturing() {
            self.poll_net();
        }
        let step = if self.shot_path.is_some() {
            // The `TR_SHOT` pin: the fixed 1/60 step whatever the wall clock says.
            Some((TARGET_FRAME_TIME, 0.0))
        } else if FIXED_STEP_CLOCK_LIVE
            && !IMPROVED_SUBTLE_FRAME_SKIP
            && self.bench_frames.is_none()
        {
            banked_update_step(wall_step)
        } else {
            // `improvedSubtleFrameSkip = true` default (and the headless /
            // `TR_BENCH` harnesses): the real elapsed wall step is the update
            // dt; clamp a hitch at FNA's `Game.MaxElapsedTime` (0.5 s), the
            // framework limit on `ElapsedGameTime` (`A07-0146`).
            Some((wall_step.clamp(0.0, 0.5), 0.0))
        };
        // The net-offset decay (`UpdateNetOffset`, `Player.cs:28721-28749`)
        // follows the applied snapshots; it decays per 60 Hz simulation tick,
        // so it stays on the accepted path with the world body.
        if let Some((dt, _)) = step {
            if !self.capture.is_capturing() {
                self.net_interp_tick(dt);
            }
        }
        // `Main.DoUpdate_AutoSave` (`Main.cs:17220`): every refresh after the
        // capture gate (`:17161-17165`), Netplay (`:17170`) and BEFORE the
        // update accumulator's sub-step return (`:17281-17289`), on a
        // wall-clock Stopwatch (`Main.cs:20017-20051`, [`App::autosave_tick`]).
        if !self.capture.is_capturing() {
            self.autosave_tick();
        }
        let (dt, banked) = match step {
            Some(accepted) => accepted,
            // Non-default frame-skip mode only: less than a whole tick
            // banked. `Main.cs:17282-17289` returns from *Update* AFTER
            // the `DoUpdate` head (`:17103-17278`): the once-per-frame
            // `cursorItemIconReversed` clear (`:17117`), the capture gate
            // (`:17161-17165`), `Netplay.UpdateInMainThread` (`:17170`, above),
            // `autosave_tick`/`DoUpdate_AutoSave` (`:17220`, above) and the
            // fps/gfx counter (`:17237-17278`) all still run — only the body
            // from `MouseOversClear` (`:17310`) on (world tick + draw,
            // `SuppressDraw`) is suppressed.
            None => {
                self.cursor_item_icon_reversed = false;
                sync_global_substitutions(self);
                if !self.capture.is_capturing() {
                    self.gfx_quality.count_frame(wall_step);
                }
                return;
            }
        };
        // The stamp the clock consumed: `now` minus the banked backlog (the
        // `UpdateTimeAccumulator` left after `:17294-17295`); a short bank is
        // carried into the next refresh.
        self.last_frame = now - Duration::from_secs_f32(banked);
        let (dt, anim_time) = self.frame_head(dt);
        let (screen, m_h) = self.frame_shared_setup(dt);
        // W4-g86 research/244 phase 1 — `Main.MouseOversClear` (called at
        // `Main.cs:17310`, definition `:47742-47752`), the FULL cursor-icon
        // quad: `enabled = false; ID = 0; Text = ""; Push = 0` (:47746-47749),
        // ahead of the player pass that re-arms them in reach. The PLAYER field
        // is the one g79's paint gates + the icon pass read (Batch-H
        // keep-one). The `_mouseTextCache` pair (:47744-47745) has no port
        // cache; the `signHover = -1`/`signBubble = false` pair (:47750-47751)
        // rides the unported sign-hover lane (f22's neighbour, research/244
        // §4.4). `cursorItemIconReversed` is NOT cleared here — it resets once
        // per frame at the `DoUpdate` head (`:17117`, `frame_head`).
        //
        // The C# order is capture gate (:17161-17165) → `MouseOversClear()`
        // (:17310) → focus return (:17402-17413) → `gameMenu` return
        // (:17441-17447): the quad therefore clears on EVERY accepted
        // non-capturing update — menu/front frames and the in-world keyboard
        // (IngameFancyUI never sets `gameMenu`) included — and never while
        // capturing.
        // a13-mod-05-2 / c1416: the in-game chest/sign rename is a `Main.InGameUI`
        // overlay, NOT a menu (`IngameFancyUI.OpenVirtualKeyboard`,
        // `IngameFancyUI.cs:86-160`, never touches `Main.gameMenu`), so the
        // world keeps advancing under the keyboard and `CanPauseGame`
        // (`Main.cs:17590-17605`) decides the entity pause instead.
        let in_world_keyboard = matches!(
            self.front.as_ref(),
            Some(crate::app::flow::FrontScreen::Keyboard(s))
                if matches!(
                    s.tail,
                    crate::app::flow::KeyboardTail::ChestRename
                        | crate::app::flow::KeyboardTail::SignEdit
                        | crate::app::flow::KeyboardTail::DebugCommandSearch
                        | crate::app::flow::KeyboardTail::DebugLoadoutSearch
                )
        );
        if !self.capture.is_capturing() {
            if let Some(p) = self.player.as_mut() {
                p.cursor_item_icon_enabled = false;
            }
            self.cursor_item_icon_enabled = false;
            self.cursor_item_icon_id = 0;
            self.cursor_item_icon_text.clear();
            self.cursor_item_icon_push = 0;
            // `signHover = -1; signBubble = false;` (`Main.cs:47750-47751`, the
            // tail of `MouseOversClear` at `:17310`, ahead of the focus/menu
            // returns): the sign half clears on every accepted update too (c1510).
            crate::signs::mouse_overs_clear(self);
        }
        let focus_paused = self.frame_focus_pause();
        // `Main.cs:17437-17440`: `if (++timeForVisualEffects >= 216000.0)
        // timeForVisualEffects = 0.0;` sits after the capture gate
        // (`Main.cs:17161-17165`) and the focus-pause return
        // (`:17402-17413`), before the `gameMenu` return (`:17441`), so it
        // advances once per accepted non-paused update (menus included) and
        // freezes while focus-paused.
        if !self.capture.is_capturing() && !focus_paused {
            // A09-0233 — `Main.DoUpdate` polls F10/F9/F8/F7 once per accepted
            // update before the `gameMenu` return (`Main.cs:17427-17431`).
            self.poll_diag_key_latches();
            self.time_for_visuals += 1.0;
            if self.time_for_visuals >= 216000.0 {
                self.time_for_visuals = 0.0;
            }
        }
        // S1-B-8 — the in-world branch (`DoUpdateInWorld`'s port): one fn
        // per phase, in the C#'s order — see `frame/world.rs`.
        let in_world_branch = !focus_paused
            && self.menu.is_none()
            && (self.front.is_none() || in_world_keyboard);
        // `Main.cs:63886` / `:64139`: the fullscreen-map state the DoDraw gates
        // below read (`map.open` behind `mapEnabled`; cleared on `gameMenu`
        // updates at `:17182`, so a front/menu frame never takes it). c1426/
        // c1427: hoisted so `frame_draw_side_state` and the focus-paused
        // draw-side stack steps can gate on it.
        let map_fullscreen = self.menu.is_none()
            && self.front.is_none()
            && self.settings.map_enabled
            && self.map.as_ref().is_some_and(|m| m.open);
        // `InGameNotificationsTracker.Update()` (`Main.cs:17320`): the popup
        // timers tick on every update — menus included (the call sits before
        // the `gameMenu` return at `:17441`), and the capture gate
        // (`:17161-17165`) freezes it like the rest of the update. S1-E-26.
        // c1419-c1422: C# runs it BEFORE `DoUpdate_AnimateBackgrounds`
        // (`:17327`), the gfx budgets (`:17329-17388`) and `reforgeCooldown--`
        // (`:17396-17399`), so it is hoisted ahead of the pre-return block.
        if !self.capture.is_capturing() {
            self.notifications.update();
        }
        // c0116/a13-040 + c0119/a13-058 — the work the C# `DoUpdate` owes
        // EVERY accepted update above the focus return (`Main.cs:17402-17413`)
        // and the `gameMenu` return (`:17441-17447`):
        // `DoUpdate_AnimateBackgrounds` (`:17327`) and the gfx-quality
        // budgets (`:17329-17388`) plus the `reforgeCooldown--` (`:17396-17399`)
        // — `Animation.UpdateAll` (`:17328`) has no live port twin (no
        // temporary-animation registry on `App`). The in-world branch calls
        // the same pair inside `frame/world.rs::update_world_frame`; a
        // focus-paused or menu/front frame never enters that branch, so it
        // runs them here instead (exactly once per frame either way). The
        // capture gate returns at `:17161-17165`, ahead of all of them, so a
        // capturing frame runs none.
        if !in_world_branch && !self.capture.is_capturing() {
            // c0161/a13-237: `Main.UpdateAudio()` (`Main.cs:17319`) sits above
            // the focus return (`:17402-17413`) and `DoUpdate_AnimateBackgrounds`
            // (`:17327`). A focus-paused in-world frame runs this pre-return
            // block but never enters `update_world_frame`, so the music ladder
            // runs here too (no `phase(...)` trace entry; in-world frames call
            // it at the same slot inside `update_world_frame`).
            if focus_paused
                && self.menu.is_none()
                && (self.front.is_none() || in_world_keyboard)
            {
                self.music_phase(screen);
            }
            self.animate_backgrounds_phase();
            self.phase("gfx_quality");
            let mut gfx = std::mem::take(&mut self.gfx_quality);
            gfx.apply(self);
            self.gfx_quality = gfx;
            self.waterfall.set_gfx_quality(self.gfx_quality.quality);
            self.phase("reforge_cooldown");
            if self.reforge_cooldown > 0 {
                self.reforge_cooldown -= 1;
            }
        }

        // c1418 + c1472 — `Main.Draw`'s stack-split accelerator
        // (`Main.cs:63466-63512`) belongs to `DoDraw` and runs on EVERY drawn
        // frame, above the `gameMenu` return (`:63822-63835`) and the
        // fullscreen-map return (`:63886`). The stack-split decay
        // (`:64177-64188`) and `GUIHotbarDrawInner`'s hotbar scale lerp
        // (`:44747-44757`) also run there: they keep ticking on the
        // focus-paused and capturing in-world frames (only *Update* returns at
        // `:17402-17413` / `:17161-17165`), while the `gameMenu` and
        // fullscreen-map returns skip them and `hideUI` skips `DrawInterface`
        // (`:64039`). The in-world update branch ticks them inside
        // `update_world_frame`'s click cluster; this block covers every other
        // drawn frame (focus-paused, capturing, and the accelerator on menus).
        let draw_click_cluster_here = !in_world_branch || self.capture.is_capturing();
        if draw_click_cluster_here {
            self.tick_stack_split();
            if self.menu.is_none()
                && (self.front.is_none() || in_world_keyboard)
                && !map_fullscreen
            {
                self.decay_stack_split();
                if !self.hide_ui {
                    self.hotbar_scale_lerp();
                }
            }
        }

        // c0121/a13-038: under `gameMenu` the C# runs
        // `SkyManager.Instance.Update` (`Main.cs:17414`),
        // `DoUpdate_AnimateWaterfalls` (`:17423`), `AnimateTiles` (`:17425`)
        // and `DoUpdate_AnimateItemIcons` (`:17426`) above the `UpdateMenu` /
        // `gameMenu` return (`:17441-17447`); the focus-paused arm returns
        // earlier at `:17402-17413` and the capture gate at `:17161-17165`.
        // A07-0147: `animate_item_icons_phase` ticks Main.itemAnimations on
        // menu/front frames too, like the world branch's copy.
        if !in_world_branch && !focus_paused && !self.capture.is_capturing() {
            self.event_skies_phase(dt);
            self.waterfalls_phase(dt);
            self.animate_tiles_phase(dt);
            self.animate_item_icons_phase();
        }

        if in_world_branch {
            // S1-E-17 / c1424-c1425: `DoUpdate`'s capture gate
            // (`Main.cs:17161-17165`):
            // `if (CaptureManager.Instance.IsCapturing) { FocusHelper.UpdateFocus;
            // return; }` — the world branch (bestiary latch included) sits after
            // this return. The port also freezes every update-side tick it can
            // (anim_time, disco, zoom, fps, pointer clock, autosave, the
            // team-cooldown/slot-glow pair and the audio listener + pool); the
            // Draw half still runs.
            if !self.capture.is_capturing() {
                // `IngameFancyUI.OpenUIState` → `UIBestiaryTest.OnOpenPage`
                // (`:63-66`): the env-driven open (`TR_BESTIARY`) builds its
                // working set on the first open frame; the click-open already
                // ran `on_open`. Closing re-arms the latch. The bestiary draws on
                // the logical `ui_screen` (`SetZoom_UI`), so `on_open`/`on_resize`
                // must build `grid_capacity`/`at` from the same grid (review
                // confirm P3: a physical screen fired a spurious resize +
                // deselect on the first frame and clamped `at` to a foreign box).
                let (hud_w, hud_h) = self.hud_screen_size();
                self.bestiary_open_latch(Vec2::new(hud_w, hud_h));
                self.update_world_frame(dt, screen);
            }
        }
        // AUDIT-4 c6102 — the C# global substitutions are lazy `Func<object>`
        // producers invoked on every `LocalizedText.Value`/`ConditionsMet`
        // read (`Lang.GetGlobalSubstitution`, `Lang.cs:86-98`,
        // `LocalizedText.cs:21,41`), so the draw after this frame's update sees
        // the post-update flags/counters. Materialize the state-derived rows
        // once here, after the update and before the draw half, instead of
        // leaving the draw on the frame-head snapshot (one frame stale).
        // C0175/C0176: the frame-head duplicate is gone and the digest cache
        // skips the rebuild while all producer inputs are unchanged.
        sync_global_substitutions(self);
        // c1472 — `Main.DoDraw`'s map block (`Main.cs:63522-63529` countdown /
        // `gameMenu` re-arm, `:63566` `MapUpdateQueue.Update`, the map export):
        // it runs on every drawn frame — focus-paused, capturing and
        // front/menu frames included (`Main.DoDraw` is a separate override from
        // `Update`; only the reveal driver's `updateMap` consume arm at
        // `:63590` is `!gamePaused`-gated, inside the draw-side reveal pass).
        self.map_phase(dt);
        // The `OnAchievementCompleted` subscribers (`AchievementManager.cs:
        // 200-207` → `InGameNotificationsTracker.AddCompleted` +
        // `AchievementInitializer.OnAchievementCompleted`): the completions
        // the update branch queued this frame become popups + the chat line
        // + the cue. S1-E-26 wave A.
        self.drain_achievement_completions();
        // W4-g23 — the `Main.NewText`/`NewTextMultiline` cue tails
        // (`Main.cs:64635`/`:64641`), centralized in `ChatMonitor::new_text`:
        // every chat append this frame (deaths, rolls, server messages, the
        // bed/spawn notices) plays its 12, in append order. The achievement
        // subscriber drained its own lines already; this covers the rest.
        self.chat.drain_new_text_cues(&mut self.audio);
        // a13-frame-01-4 — the draw-side interface state (the reforge head, the
        // IngameOptions hover/scale cues, the Settings button, the equip page
        // and the mouse-carried object) belongs to `DrawInterface`
        // (`Main.cs:46087`, inside `DoDraw` `Main.cs:63392`), which the C# only
        // reaches AFTER the whole `DoUpdate` (`Main.cs:18096`). It therefore
        // runs here — the draw half's boundary — not in the update head.
        // c1426/c1427: `DrawInterface` is only reached after the C# `DoDraw`
        // early returns for `gameMenu` (`:63822-63835`), the fullscreen map
        // (`:63852-63886`, `:64139`) and outside the `!hideUI` block
        // (`:64039`); the in-world keyboard is not gameMenu and keeps it.
        if self.menu.is_none()
            && (self.front.is_none() || in_world_keyboard)
            && !self.hide_ui
            && !map_fullscreen
        {
            self.frame_draw_side_state();
        }
        // S1-E-17: `CaptureManager.Instance.DrawTick()` at the `DoDraw` head
        // (`Main.cs:63414`) — the countdown advances and a started capture
        // drains one chunk (the GPU render is the S1-G-13 seam). c1428: it
        // sits BEFORE the draw-time camera walk (`DoDraw_UpdateCameraPosition`,
        // `Main.cs:63536`, inside `draw_half_pre_snapshots`), matching the C#
        // order, so a chunk's `screenPosition.Y` (`Main.cs:58299`) reads the
        // previous frame's camera.
        self.capture_draw_tick();
        // S1-B-8 — the draw-half pre-snapshot spine (see `frame/world.rs`);
        // the pure field snapshots below stay inline: the draw region's
        // borrow scaffolding, consumed by the destructure.
        self.draw_half_pre_snapshots(dt);
        // c0117/a13-039 — `Main.DoDraw`'s `if (mapFullscreen)` branch returns
        // at `Main.cs:63886` BEFORE `WorldUpdateStepper.DrawnThisUpdate = true`
        // (`:64189`); the step head's reset (`:18027`) therefore stays false
        // for that frame. `mapFullscreen` is cleared on every `gameMenu`
        // update (`:17182`), so a front/menu frame never takes the branch;
        // the port's map-fullscreen state is `map.open` behind `mapEnabled`
        // (computed above as `map_fullscreen`).
        // S1-E-17: `CaptureManager.Instance.Update` at the interface-pass
        // call site (`Main.cs:47420` world / `:63871` map) — the capture
        // selection UI is an in-game interface. The C# runs it INSIDE
        // `DoDraw` — `DrawInterface` (`Main.cs:64143` → layer 10, `:47420`)
        // is not gated by the update-side focus pause (`:17402-17413` returns
        // from *Update* only), so the selection UI keeps updating while the
        // window is unfocused (a13-cap-01-9). It still sits after the
        // `DrawTick` head (`:63414`), so a countdown that locks/unlocks the
        // camera this frame is seen by the interface's CameraLock early return
        // (:992-995) on the SAME frame.
        // c1429 — mirror the C# DoDraw gates: gameMenu (menu/front) returns at
        // `Main.cs:63822-63835`, so no `Update(World)` there; the in-world
        // keyboard is `InGameUI.FancyUI` (not gameMenu) and layer 10
        // (`:47420`) runs before layer 12; `hideUI` skips `DrawInterface`
        // entirely (`:64039`), so `Update(World)` stops too, while the map
        // path calls `Update(Map)` at `:63871` regardless of hideUI.
        if self.menu.is_none()
            && (self.front.is_none() || in_world_keyboard)
            && (!self.hide_ui || map_fullscreen)
        {
            self.update_capture(screen);
        }
        // S1-B-8 — the draw region (`Main.DoDraw`'s body): the pre-snapshot
        // locals, the destructure and the gpu block live in
        // `frame/draw.rs::draw_region`, verbatim; it yields the frame's stats.
        //
        // a11-cs-02-5 / A08-0300: `front_scroll_drawn` is updated AFTER the
        // draw. Inside `draw_region` it still carries the offset the PREVIOUS
        // draw used — the one `UserInterface.Update`'s GetElementAt/MouseOver
        // resolved the hover at (`UserInterface.cs:206-215`), while
        // `UIList.DrawSelf` (`UIList.cs:179-186`) already lifts the painted
        // rows by the live `front_scroll`. After the draw the snapshot becomes
        // this Draw's offset for next frame's input pass.
        let drawn = self.draw_region(now, dt, anim_time, screen, m_h);
        self.front_scroll_drawn = self.front_scroll;
        // `WorldUpdateStepper.DrawnThisUpdate = true` (`Main.cs:64189`: the
        // END-of-Draw mark, after the passes ran). c1430/c1431/c1432: C#
        // DoDraw returns early for gameMenu (`:63822-63835`), the
        // fancy-UI-only arm (`:63837-63848`) and mapFullscreen (`:63852-63886`)
        // BEFORE `:64189`, so menu/front/map frames never mark it; the
        // in-world keyboard is not gameMenu and does reach the tail. The
        // W4-g13 dust emitters read `FocusHelper.Allow*` (= `!DrawnThisUpdate`)
        // DURING `draw_region`, so the flag stays clear through the draw and
        // is set here. a13-draw-07-4: also set when the surface acquire failed
        // — `DoDraw` has no early exit on that path, so the tail (this mark
        // included) runs on that frame too.
        if !map_fullscreen && self.menu.is_none() && (self.front.is_none() || in_world_keyboard) {
            self.stepper.drawn_this_update = true;
        }
        let (stats, tile_stats) = match drawn {
            Some(pair) => pair,
            None => return,
        };
        self.tile_stats = tile_stats;
        if self.stats_on {
            self.stats_acc.add(&tile_stats);
            if self.stats_acc.frames >= 120 {
                self.stats_acc.log_and_reset();
            }
        }
        self.last_stats = stats;
        // The frame-time sample the debug readout and `TR_BENCH` average: in the
        // live loop it is the real wall interval the tick was accepted on (the
        // fixed step is 1/60 by construction, so `dt` alone would read 60 fps
        // even when the loop runs slower); the harnesses keep the step.
        let ms = if FIXED_STEP_CLOCK_LIVE && self.shot_path.is_none() {
            wall_step * 1000.0
        } else {
            dt * 1000.0
        };
        self.frame_history.push_back(ms);
        if self.frame_history.len() > 240 {
            self.frame_history.pop_front();
        }

        if let Some(target) = self.bench_frames {
            self.bench_samples.push(ms);
            if self.bench_samples.len() as u32 >= target {
                self.finish_bench();
            }
        }
    }
}

impl App {
    pub(crate) fn finish_bench(&mut self) {
        let mut s = self.bench_samples.clone();
        s.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let n = s.len();
        let avg = s.iter().sum::<f32>() / n as f32;
        let pct = |p: f32| s[((n as f32 - 1.0) * p) as usize];
        println!(
            "BENCH frames={n} avg={avg:.3}ms ({:.1} fps) p50={:.3} p95={:.3} p99={:.3} max={:.3}",
            if avg > 0.0 { 1000.0 / avg } else { 0.0 },
            pct(0.50),
            pct(0.95),
            pct(0.99),
            s[n - 1]
        );
        println!(
            "BENCH draws={} instances={} visible_world={} zoom={:.2}",
            self.last_stats.draw_calls,
            self.last_stats.instances,
            self.world.tiles.len(),
            self.zoom
        );
        self.bench_frames = None;
        std::process::exit(0);
    }
}

/// `S1-B-1` order pin: the world branch records each phase name it runs, so a
/// headless `App::frame` can *prove* the `Main.DoUpdateInWorld_Inner`
/// (`Main.cs:18024-18102`) sequence instead of a reviewer only reading it.
///
/// Thread-local because the test binary runs cases on parallel threads, and
/// `cfg(test)`-only so the release build pays nothing.
#[cfg(test)]
pub(crate) mod phase_trace {
    use std::cell::RefCell;

    thread_local! {
        static PHASES: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
    }

    pub(crate) fn record(name: &'static str) {
        PHASES.with(|p| p.borrow_mut().push(name));
    }

    /// Drains the current thread's trace (one frame's worth).
    pub(crate) fn take() -> Vec<&'static str> {
        PHASES.with(|p| std::mem::take(&mut *p.borrow_mut()))
    }
}

/// The draw branch's phase trace (`S1-B-7`): the `Main.DoDraw` order
/// (`Main.cs:63934-64008`) made assertable. Separate from the update
/// trace — the two run in different branches of `frame()`.
pub(crate) mod draw_phase_trace {
    use std::cell::RefCell;

    thread_local! {
        static PHASES: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
    }

    pub(crate) fn record(name: &'static str) {
        PHASES.with(|p| p.borrow_mut().push(name));
    }

    /// Drains the current thread's trace (one frame's worth).
    pub(crate) fn take() -> Vec<&'static str> {
        PHASES.with(|p| std::mem::take(&mut *p.borrow_mut()))
    }
}

#[cfg(test)]
mod tests {
    use super::draw_phase_trace;
    use super::phase_trace;
    use crate::app::App;
    use crate::app::flow::FrontScreen;
    use glam::Vec2;
    use winit::keyboard::KeyCode;

    /// The world-load screen draws its own gamepad link cursor while the
    /// `ShowGamepadCursor` stand-in is on (`ui::world_load::draw_cursor`:
    /// `Main.cs:53273`, `PlayerInput.cs:72-86`, the chase at
    /// `UILinkPointNavigator.cs:394-417`); mouse input hands it back to the
    /// standard mouse cursor and the F5 overlay suppresses the draw
    /// (`UIWorldLoad.cs:50-53`).
    #[test]
    fn the_os_pointer_hides_only_while_the_front_draws_its_own_cursor() {
        assert!(!super::front_draws_own_cursor(None, false));
        let mut state = crate::ui::world_load::WorldLoadState::new();
        let front = FrontScreen::WorldLoad(Box::new(state.clone()));
        assert!(
            super::front_draws_own_cursor(Some(&front), false),
            "ShowGamepadCursor is on from the start, before any movement key"
        );
        assert!(
            !super::front_draws_own_cursor(Some(&front), true),
            "the F5 overlay suppresses the cursor draw"
        );
        // Mouse input leaves gamepad-cursor mode (`PlayerInput.cs:1460-1464`):
        // the standard mouse cursor takes over.
        state.clear_used_movement_key();
        let front = FrontScreen::WorldLoad(Box::new(state.clone()));
        assert!(!super::front_draws_own_cursor(Some(&front), false));
        // A movement key (the keyboard stand-in for gamepad input) re-arms it.
        state.activate_cursor([0.0, 0.0], 1.0, [64, 64, 64, 64]);
        let front = FrontScreen::WorldLoad(Box::new(state));
        assert!(super::front_draws_own_cursor(Some(&front), false));
        assert!(!super::front_draws_own_cursor(
            Some(&FrontScreen::CharSelect),
            false
        ));
    }

    /// `FocusHelper.UpdateFocus` (`FocusHelper.cs:153-163`): the OS pointer is
    /// hidden whenever the window is focused — on every screen, F11 included
    /// (the game draws its own cursor there, `Main.cs:53273` /
    /// `Main.cs:46420-46486`) — and restored when the window loses focus.
    #[test]
    fn the_f11_hide_ui_keeps_hiding_the_os_pointer() {
        let mut app = in_world_app();
        app.window_focused = true;
        // c1435/c1436: drive the real `frame_shared_setup` path so the F11
        // (`hide_ui`) input is actually consumed. C# FocusHelper.cs:153-163
        // keys the OS pointer only on `IsSelectedApplication`, so F11 keeps it
        // hidden and the focused front screens keep it hidden too.
        app.hide_ui = true;
        app.frame_shared_setup(0.0);
        assert_eq!(
            app.os_cursor_hidden,
            Some(true),
            "F11 must keep the OS arrow hidden"
        );
        app.hide_ui = false;
        app.frame_shared_setup(0.0);
        assert_eq!(app.os_cursor_hidden, Some(true), "still hidden without F11");
        app.front = Some(FrontScreen::CharSelect);
        app.frame_shared_setup(0.0);
        assert_eq!(
            app.os_cursor_hidden,
            Some(true),
            "a focused front screen keeps the OS pointer hidden (FocusHelper)"
        );
        app.window_focused = false;
        app.frame_shared_setup(0.0);
        assert_eq!(
            app.os_cursor_hidden,
            Some(false),
            "unfocused restores the OS pointer"
        );
    }

    /// The world-branch sequence, transcribed from the C#:
    ///
    /// - players → spawn NPCs → NPCs (`Main.cs:18036`, `:18041`, `:18049`)
    /// - gores → **projectiles** → **items** → dust → floating text → **time**
    ///   (`:18053`, `:18057`, `:18061`, `:18065`, `:18073`, `:18077`)
    /// - `WorldGen.UpdateWorld` (`WorldGen.cs:72263`): wiring → tile
    ///   entities → lunar → liquid → growth (`:72277-72299`, growth from
    ///   `:72318`)
    /// - then the environment cluster (rain / weather / windy day / ambience /
    ///   event skies), the tile-edit pass, the net pass (`:18088`), the ambient
    ///   wind system (`:18091`), the step-gated `SceneState.Update` tail
    ///   (`:18096`) and — last of the
    ///   update-branch list because it is a `DoDraw` pass (`:63522-63524`,
    ///   `:63566`) — the map; the chat tail (`:17557`) runs before the map.
    ///
    /// PARTIAL SUBSET (c1437): the C# `DoUpdateInWorld_Inner` also runs
    /// `using (SwapRandom("UpdateParticleSystems_World")) UpdateParticleSystems_World()`
    /// (`Main.cs:18029-18032`, before the players) and
    /// `using (SwapRandom("UpdateLeashedEntities")) LeashedEntity.UpdateEntities()`
    /// (`:18067-18070`, between dust and floating text); both are unported
    /// (`rng.rs` `RESERVED_UNPORTED_STAGES`), so this pin covers the ported
    /// phases only.
    ///
    /// c1438: the `rain` phase is a deliberate 60 Hz port cadence (W4-d130,
    /// `docs/ANALYSIS.md`): C# `Rain.MakeRain` (`Main.cs:17497`) is update-side
    /// but the drop simulation `rain.Update()` lives in `DrawRain` inside
    /// `DoDraw` (`Main.cs:63984` -> `:39870`); the port runs both in the
    /// update branch between `ambience` and `weather` (c1861: `Rain.MakeRain`
    /// runs before `updateCloudLayer`/`UpdateWeather` in the C#), before `players`.
    ///
    /// Every phase name is emitted once per in-world frame.
    const WORLD_PHASES: [&str; 32] = [
        // `Main.DoUpdate_AnimateBackgrounds` (`Main.cs:17327`, W4-g70): the
        // pre-gate forest-set hill animators (F-10).
        "animate_backgrounds",
        // The gfx-quality budgets (`Main.cs:17329-17388`, C# after
        // `DoUpdate_AnimateBackgrounds` at `:17327`).
        "gfx_quality",
        // `Main.reforgeCooldown--` (`Main.cs:17396-17399`), above the focus
        // return (`:17402-17413`) and the pause gate.
        "reforge_cooldown",
        // `SkyManager.Instance.Update` (`Main.cs:17414`, F-04): the event skies
        // (lantern / party / sandstorm / slime), pre-gate, BEFORE the
        // waterfalls (`:17423`) and `AnimateTiles` (`:17425`) — the C# order
        // (the old array inverted the three line numbers it cited).
        "event_skies",
        "waterfalls",
        // `Main.AnimateTiles` (`Main.cs:17425`): the pre-gate Animate cluster.
        "animate_tiles",
        // `Main.DoUpdate_AnimateItemIcons` (`Main.cs:17426`), right after
        // `AnimateTiles` (`:17425`).
        "animate_item_icons",
        // `Main.CheckInvasionProgressDisplay()` (`Main.cs:17458`) runs before
        // `Main.UpdateWindyDayState` (`Main.cs:17460`, F-03): pre-gate.
        "windy_day",
        // F-05: `AmbienceServer.Update` (`Main.cs:17491`) before the weather.
        "ambience",
        // c1479 — `Main.LocalGolfState.Update()` (`Main.cs:17494`), right
        // after `WorldGen.BackgroundsCache.UpdateFlashValues()` (`:17493`) and
        // BEFORE `Rain.MakeRain` (`:17497`) / `updateCloudLayer` (`:17501`) /
        // `UpdateWeather` (`:17505`).
        "golf",
        // F-06a: `Rain.MakeRain` (`Main.cs:17497`) + `UpdateWeather` (`:17505`).
        // c1438: the port runs the rain drop sim (`rain.Update()`) in this
        // update-branch phase on its own 60 Hz accumulator (deliberate
        // deviation W4-d130; the C# drop sim sits in `DrawRain`, `:63984`).
        // c1861: `Rain.MakeRain` (`:17495-17498`) precedes `updateCloudLayer`
        // (`:17499-17502`) and `UpdateWeather` (`:17503-17506`) in the C#, so
        // `rain` now precedes `weather` (the old order inverted the two).
        "rain",
        "weather",
        // `Main.snowing()`/`Sandstorm.EmitDust()` (`Main.cs:17513`/`:17522`),
        // every unpaused update ABOVE the stepper gate (`:17553`).
        "weather_dust",
        // --- the `DoUpdateInWorld` step body (`Main.cs:17553`) ---
        "players",
        // F-01: `Player.ItemCheck` (`Player.cs:43000`, called at `:32122`) is
        // the tail of `Player.Update`, i.e. inside `UpdateWorld_Players`
        // (`Main.cs:18036`).
        "editing",
        "npcs",
        // `Main.UpdateWorld_Gores` (`Main.cs:18053`, called from
        // `DoUpdateInWorld_Inner`) sits between the NPCs and the projectiles.
        "gores",
        "projectiles",
        "items",
        "dust",
        // `Main.UpdateWorld_FloatingText` (`Main.cs:18073`, F-02): the
        // combat + popup text walk between Dust and Time.
        "floating_text",
        // E3-1: `Main.UpdateWorld_Time` (`Main.cs:18077` -> `UpdateTime`
        // `:66658`), including the rain/slime half (F-06b).
        "time",
        "wiring",
        "tile_entities",
        // `WorldGen.UpdateLunarApocalypse` (`WorldGen.cs:72279` call,
        // `:88289` definition, F-15).
        "lunar_apocalypse",
        "liquids",
        "growth",
        // `Main.UpdateWorld_ServerOrClient` (`Main.cs:18088`).
        "net",
        // `Main._ambientWindSys.Update()` (`Main.cs:18091`, FIXED-TEST): the
        // graveyard wind-gore spawner sits after the `UpdateServerOrClient`
        // scope (`:18086-18089`) and its `Chest.UpdateChestFrames()` (`:18090`),
        // before `TilesRenderer.Update()`/`SceneState.Update` (`:18092-18096`).
        "ambient_wind",
        // S1-B-3 Phase 2 (decision #5): `SceneState.Update` sits in
        // `DoUpdateInWorld_Inner`'s step-gated tail (`Main.cs:18096`), after
        // the camera walks (`:18094-18095`) — i.e. inside the UPDATE.
        "scene_state",
        // `Main.chatMonitor.Update()` (`Main.cs:17557`): the update tail after
        // the gated `DoUpdateInWorld` (`:17553-17555`), under the `!paused` arm
        // — it runs in `DoUpdate`, BEFORE the `DoDraw` map block.
        "chat",
        // a13-world-04-5: the map half (`Main.mapTime--` `Main.cs:63522-63524`,
        // `MapUpdateQueue.Update()` `:63566`) lives in `DoDraw` (`:63392`),
        // which runs after the whole `DoUpdate` (so after `chatMonitor.Update`)
        // — `chat` precedes `map`, as in the C#.
        "map",
    ];

    /// An in-world headless `App`: the flow fixture plus a spawned player, so
    /// `frame()` takes the `menu.is_none() && front.is_none()` branch.
    fn in_world_app() -> App {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        // The flow fixture's 8x8 stub inverts the growth walker's
        // `worldSurface - 1 .. maxTilesY - 20` pick range; use a vanilla-scale
        // world so the in-world branch is representable (`WorldGen.cs:71619`).
        crate::app::flow::front_flow_tests::install_frame_world(&mut app);
        app.player = Some(crate::player::Player::spawn(&app.world));
        // c1498: `phase_trace` is a thread-local drained only by `take()`;
        // drop any leftovers an earlier test left behind on this thread
        // (visible under `--test-threads=1`) so exact-trace asserts start clean.
        phase_trace::take();
        app
    }

    /// The draw-phase call names of a source file, in order.
    fn draw_phase_calls(src: &str) -> Vec<&str> {
        let mut out = Vec::new();
        let mut rest = src;
        // The needle is assembled at run time — the literal must not appear
        // in this helper's own source.
        let needle = ["draw_phase", "(\""].concat();
        while let Some(at) = rest.find(needle.as_str()) {
            rest = &rest[at + needle.len()..];
            let end = rest.find('"').expect("a closed phase name");
            out.push(&rest[..end]);
            rest = &rest[end..];
        }
        // A phase may appear at two mutually exclusive source sites: the
        // `ScreenExtras` and fused `All` tile-filter paths each host the
        // behind-tiles NPC pass (`Main.cs:63279` vs `:63293`), and only one
        // path runs per frame. Keep each name's first appearance so the
        // probe describes the per-frame order, not the source census.
        let mut seen: Vec<&str> = Vec::new();
        out.retain(|name| {
            if seen.contains(name) {
                false
            } else {
                seen.push(name);
                true
            }
        });
        out
    }

    /// The source of the `fn` whose declaration starts at `at` in `src`,
    /// bounded at the method's closing `    }` line instead of a fixed byte
    /// offset or EOF (c1476/c1477): a multibyte character at the cut cannot
    /// panic, and the scan cannot match a later function or a comment outside
    /// the body.
    fn method_src<'a>(src: &'a str, at: usize) -> &'a str {
        let rest = &src[at..];
        let mut off = 0usize;
        for line in rest.split_inclusive('\n') {
            if off > 0 && line.trim_end() == "    }" {
                return &rest[..off + line.len()];
            }
            off += line.len();
        }
        rest
    }

    #[test]
    fn the_draw_passes_run_in_the_csharp_order() {
        let tiles = include_str!("../render/tiles.rs");
        // The draw passes moved to `frame/draw.rs` with the draw region
        // (S1-B-8 phase 3); the pin scans that module's text.
        let frame = include_str!("frame/draw.rs");
        // The world pass's entity phases, in `DoDraw_WallsTilesNPCs`'s order
        // (`Main.cs:64983-65019`): the moon-moon NPCs → the NPCs behind the
        // non-solid tiles → the NPCs behind the solid tiles → the players
        // locked to a tile (`DrawPlayers_BehindNPCs`, `:65018`) → the NPCs over
        // the tiles → the cached NPC projectiles (`:65108-65109`). The
        // after-projectile tail (`DrawPlayers_AfterProjectiles` `:63961`, the
        // cached over-player NPCs `:63968`, `DrawItems` `:63983`) and the
        // foreground water (`:64005`) moved to `frame/draw.rs` after the
        // projectile pass (c1443-c1447).
        assert_eq!(
            draw_phase_calls(tiles),
            [
                "npcs_moon_moon",
                "npcs_behind_non_solid",
                "npcs_behind_tiles",
                "players_behind_npcs",
                "npcs",
                "npcs_projectiles",
            ],
            "the entities must follow Main.cs:64983-65019"
        );
        // The frame's draw passes, in `DoDraw`'s order (`Main.cs:63392`): the
        // sky/background (`:63914`) → the world pass (`DoDraw_WallsTilesNPCs`,
        // `:63934`) → **the projectiles** (`:63956`) → the players after the
        // projectiles (`:63961`) → the cached NPCs over the players (`:63968`)
        // → the items (`:63983`) → the rain (`:63984`) → the gore (`:63987`) →
        // the dust (`:63998`) → the waters/wires (`:64005-64008`) → the combat
        // text (`:64046-64104`, the `Main.combatText` walk that closes
        // `DoDraw`) → the ordinary NPC health bars
        // (`DrawInterface_14_EntityHealthBars`, `:47037`, called at `:45950`).
        assert_eq!(
            draw_phase_calls(frame),
            [
                "sky",
                "world",
                "projectiles",
                "player",
                "npcs_over_players",
                "items",
                "rain",
                "gore",
                "dust",
                "waters",
                "wires",
                "combat_text",
                "entity_health_bars"
            ],
            "the draw passes must follow Main.cs:63934-64008 (projectiles before players/items/rain/gore/dust/waters/wires)"
        );
    }

    #[test]
    fn the_world_branch_runs_in_the_csharp_update_order() {
        let mut app = in_world_app();
        app.frame();
        assert_eq!(
            phase_trace::take(),
            WORLD_PHASES,
            "the world branch must follow Main.cs:18024-18102 (projectiles before \
             items, time after dust, WorldGen after time; partial subset — unported \
             UpdateParticleSystems_World/LeashedEntity.UpdateEntities omitted)"
        );
        // A second frame records the same sequence: the trace is per frame.
        app.frame();
        assert_eq!(phase_trace::take(), WORLD_PHASES);
    }

    /// S1-E-17: the `DoUpdate` capture gate (`Main.cs:17161-17165`):
    /// `if (CaptureManager.Instance.IsCapturing) { FocusHelper.UpdateFocus;
    /// return; }` — while a capture renders the whole world update freezes
    /// (the sim, Sandstorm.EmitDust's dust RNG, SceneState.Update all sit
    /// after the return). The world clock must not age and no world phase
    /// may run while capturing; the capture interface itself still updates.
    #[test]
    fn capturing_freezes_the_world_update() {
        let mut app = in_world_app();
        app.frame();
        phase_trace::take(); // drain the warm-up frame
        let settings = crate::capture::CaptureSettings {
            // 300x300 tiles -> a 3x3 grid of 126-stride chunks (9 chunks), so
            // the capture spans multiple frames (draw_tick drains one chunk
            // per frame); a 1-chunk capture would finish on frame 1 and the
            // gate would clear before the later frames.
            area: crate::capture::CaptureRect::new(0, 0, 300, 300),
            ..Default::default()
        };
        app.capture.capture(settings).unwrap();
        assert!(app.capture.is_capturing());
        let frozen_time = app.world.time;
        app.stack_split = 5;
        for _ in 0..3 {
            app.frame();
            assert!(app.capture.is_capturing(), "the 9-chunk capture must still be active");
        }
        assert_eq!(app.world.time, frozen_time, "the world clock must not age while capturing");
        // c1472: `Main.DoDraw` is a separate override from `Update`, so it
        // still runs while capturing — its map block (`Main.cs:63522-63529`,
        // `:63566`) emits `map` once per drawn frame; every Update phase is
        // frozen behind the capture gate (`Main.cs:17161-17165`).
        assert_eq!(
            phase_trace::take(),
            ["map", "map", "map"],
            "no update phase runs while capturing; only the DoDraw map block does"
        );
        assert_eq!(
            app.stack_split, 0,
            "DoDraw's stack-split decay runs while capturing (Main.cs:64177-64188)"
        );
    }

    /// S1-B-2, landed with the clock move: the C# returns on `Main.gameMenu`
    /// before `DoUpdateInWorld` (`Main.cs:17553-17556`), so `UpdateTime` never
    /// runs while a front-end screen owns the frame.
    #[test]
    fn the_clock_only_advances_inside_the_world_branch() {
        let mut app = in_world_app();
        let before = app.world.time;
        app.frame();
        assert!(
            app.world.time > before,
            "the in-world clock advances ({before} -> {})",
            app.world.time
        );

        // A front-end frame: the world BRANCH does not run, but the menu
        // clock still advances `Main.time` at the fast rate
        // (`Main.UpdateMenu`, Main.cs:20108-20279) - the animated menu
        // background's day/night cycle. The world branch stays off.
        phase_trace::take(); // drain the in-world frame's trace
        app.front = Some(FrontScreen::CharSelect);
        let frozen = app.world.time;
        for _ in 0..3 {
            // The menu clock rides `Main.UpdateMenu`'s 60 Hz accumulator
            // The menu clock is one `UpdateMenu` time step per update
            // (`Main.cs:20243-20249`), so each frame needs a real 1/60 wall
            // step; back-to-back calls would otherwise deliver ~0 dt.
            app.last_frame = std::time::Instant::now()
                - std::time::Duration::from_secs_f64(1.0 / 60.0);
            app.frame();
        }
        let delta = app.world.time - frozen;
        // c0118/a13-041: no negative-delta escape hatch — any backwards move
        // or reset of `Main.time` must fail the contract (`Main.UpdateMenu`
        // only advances the clock forward: `time += 33.88235294117647` at
        // `Main.cs:20245`).
        assert!(
            (delta - 3.0 * super::draw::MENU_DAY_RATE).abs() < 1e-6,
            "the menu clock advances at the fast rate, not the world branch ({delta})"
        );
        // c0116/a13-040 + c0121/a13-038: every accepted update — the front
        // screens included — runs `DoUpdate_AnimateBackgrounds` (`Main.cs:17327`),
        // the gfx-quality budgets (`:17329-17388`), `reforgeCooldown--`
        // (`:17396-17399`), then the pre-menu cluster `SkyManager.Update`
        // (`:17414`), `DoUpdate_AnimateWaterfalls` (`:17423`), `AnimateTiles`
        // (`:17425`) and `DoUpdate_AnimateItemIcons` (`:17426`) above the
        // `gameMenu` return (`:17441-17447`); the world branch still never
        // runs.
        assert_eq!(
            phase_trace::take(),
            [
                "animate_backgrounds",
                "gfx_quality",
                "reforge_cooldown",
                "event_skies",
                "waterfalls",
                "animate_tiles",
                "animate_item_icons",
                // c1472: the DoDraw map block (`Main.cs:63522-63529`, `:63566`)
                // runs on a front-end frame too (it sits above the `gameMenu`
                // return at `:63822-63835`).
                "map",
                "animate_backgrounds",
                "gfx_quality",
                "reforge_cooldown",
                "event_skies",
                "waterfalls",
                "animate_tiles",
                "animate_item_icons",
                "map",
                "animate_backgrounds",
                "gfx_quality",
                "reforge_cooldown",
                "event_skies",
                "waterfalls",
                "animate_tiles",
                "animate_item_icons",
                "map",
            ],
            "the world branch did not run on the front end, only the pre-menu work + DoDraw map"
        );
    }

    // ---- S1-B-3: the pause gates (Main.cs:17402-17413, 17469-17475) ----

    /// A world tick helper for the freeze tests: `frame()` derives `dt` from
    /// the wall clock, and back-to-back test frames would give the fixed
    /// steppers nothing to accumulate — parking `last_frame` 100 ms back makes
    /// each frame run ~6 fixed steps (the clamp at the top of `frame()`).
    fn step_frame(app: &mut App) {
        app.last_frame = std::time::Instant::now() - std::time::Duration::from_millis(100);
        app.frame();
    }

    /// DW-1.1 — `CanPauseGame`'s truth table (`Main.cs:17590-17605`), the
    /// port-expressible arms: the options window and the achievements/bestiary
    /// overlays pause unconditionally; the `autoPause` arm adds the inventory
    /// (and re-adds the overlays); nothing open never pauses, even with
    /// autoPause on (the boundary). netMode is always 0 in the port, so the
    /// C#'s `netMode == 0` wrapper is the whole table.
    #[test]
    fn s1_b_3_can_pause_game_matches_the_csharp_table() {
        let mut app = in_world_app();
        // Nothing open → false, with and without autoPause.
        assert!(!app.can_pause_game(), "nothing open never pauses");
        app.settings.auto_pause = true;
        assert!(
            !app.can_pause_game(),
            "autoPause with every window closed stays unpaused (the boundary)"
        );
        app.settings.auto_pause = false;
        // The unconditional arms (`flag |= ingameOptionsWindow | (InGameUI…)`).
        app.ingame_options.open = true;
        assert!(app.can_pause_game(), "the in-game options window pauses");
        app.ingame_options.open = false;
        app.achievements_open = true;
        assert!(app.can_pause_game(), "the achievements overlay pauses");
        app.achievements_open = false;
        app.bestiary_open = true;
        // The bestiary is an `InGameUI` state (`Main.cs:43592-43593`,
        // `UI/IngameFancyUI.cs:78`) but its
        // `CurrentState` is neither `ManageControlsMenu` nor `AchievementsMenu`
        // (`Main.cs:17596`), so without autoPause it never pauses — only the
        // autoPause arm's bare `InGameUI.IsVisible` catches it (`:17601`).
        assert!(
            !app.can_pause_game(),
            "the bestiary overlay alone never pauses without autoPause"
        );
        app.bestiary_open = false;
        // The autoPause arm (`flag |= playerInventory | … | InGameUI.IsVisible`).
        app.settings.auto_pause = true;
        app.inventory_open = true;
        assert!(app.can_pause_game(), "autoPause + the inventory pauses");
        app.inventory_open = false;
        app.achievements_open = true;
        assert!(
            app.can_pause_game(),
            "autoPause + the achievements overlay pauses"
        );
        app.achievements_open = false;
        app.bestiary_open = true;
        assert!(
            app.can_pause_game(),
            "autoPause + the bestiary overlay pauses"
        );
        // autoPause off with only the inventory open stays unpaused.
        app.settings.auto_pause = false;
        app.bestiary_open = false;
        app.inventory_open = true;
        assert!(
            !app.can_pause_game(),
            "the inventory alone never pauses without autoPause"
        );
    }

    /// The plan's dirty check: pause with the achievements overlay open, close
    /// it (the `UIAchievementsMenu` Escape arm, `app/loop.rs`), and the world
    /// unpauses on the next frame — the C#'s `CanPauseGame` re-evaluation
    /// (`Main.cs:17469-17475`) picks the flag change up with no extra state.
    #[test]
    fn s1_b_3_closing_the_pausing_overlay_unpauses_the_next_frame() {
        let mut app = in_world_app();
        app.achievements_open = true;
        app.frame();
        assert!(app.game_paused, "the achievements overlay pauses");
        assert_eq!(
            phase_trace::take(),
            [
                "animate_backgrounds",
                "gfx_quality",
                "reforge_cooldown",
                "event_skies",
                "waterfalls",
                "animate_tiles",
                "animate_item_icons",
                "windy_day",
                // Gate-4 D1 / B2-F4: the map half lives in `Main.DoDraw`
                // (`Main.cs:63522-63529`, `:63566`), which keeps running
                // under an auto-pause (and a focus pause only returns from
                // `Update`, `Main.cs:17402-17413`), so `map` is the one
                // post-gate phase a paused frame still emits.
                "map",
            ]
        );
        // The overlay's close route (`loop.rs`'s Escape arm).
        app.achievements_open = false;
        app.frame();
        assert!(!app.game_paused, "the next frame unpaused");
        assert_eq!(phase_trace::take(), WORLD_PHASES);
    }

    /// DW-1.2 (trace half) — a paused frame runs only the pre-gate cluster:
    /// `DoUpdate_AnimateWaterfalls` (`Main.cs:17423`) and
    /// `UpdateWindyDayState` (`:17460`); every gated phase is skipped and
    /// `gamePaused` reads back true. Closing the pause source resumes the
    /// whole pinned branch on the next frame (the C# `:17469-17476` gate).
    #[test]
    fn s1_b_3_a_paused_frame_runs_only_the_pregate_phases() {
        let mut app = in_world_app();
        assert!(
            app.should_update_entities(),
            "the sync load is always Ready (Main.cs:17997-18004)"
        );
        app.ingame_options.open = true;
        app.frame();
        assert!(app.game_paused, "the gate wrote gamePaused (Main.cs:17472)");
        assert_eq!(
            phase_trace::take(),
            [
                "animate_backgrounds",
                "gfx_quality",
                "reforge_cooldown",
                "event_skies",
                "waterfalls",
                "animate_tiles",
                "animate_item_icons",
                "windy_day",
                // Gate-4 D1 / B2-F4: the map half lives in `Main.DoDraw`
                // (`Main.cs:63522-63529`, `:63566`), which keeps running
                // under an auto-pause (and a focus pause only returns from
                // `Update`, `Main.cs:17402-17413`), so `map` is the one
                // post-gate phase a paused frame still emits.
                "map",
            ],
            "a paused frame keeps only the pre-gate Animate cluster alive"
        );
        app.ingame_options.open = false;
        app.frame();
        assert!(!app.game_paused, "the gate's else arm clears gamePaused");
        assert_eq!(
            phase_trace::take(),
            WORLD_PHASES,
            "unpausing resumes the full world branch, order unchanged"
        );
    }

    /// DW-1.2 (state half) — 20 paused frames (≈120 fixed world steps) freeze
    /// the NPC, the clock, the rain countdown, the falling water and the step
    /// counter; the same frames unpaused move all of them.
    #[test]
    fn s1_b_3_a_paused_world_freezes_entities_clock_liquids_and_weather() {
        let mut app = in_world_app();
        // A 220-tall ground world: `world_surface = height * 0.25` = 55 opens
        // the rain machine's `worldSurface > 50` gate (`Main.cs:2998`'s
        // `isThereAWorldSurface`).
        let mut w = tr_core::World::new("t".into(), 220, 220);
        for x in 0..220 {
            for y in 120..220 {
                let i = w.index(x, y);
                w.tiles[i] = tr_core::Tile {
                    kind: 1,
                    ..Default::default()
                };
                w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
            }
        }
        // `spawn_slime` places on `surface_of` — the cached column scan.
        w.compute_column_surface();
        app.world = w;
        app.npcs = vec![crate::npc::Npc::spawn_slime(&app.world, 20).expect("the slime spawns")];
        // Free-falling water in open air (the dirt starts at y=120): the tile
        // carries the volume, `add_water` wakes the cell into the active list
        // (`Liquid.cs`'s `LiquidBuffer` shape) — the sim is rebuilt for the
        // swapped world's dimensions first.
        let cell = app.world.index(30, 100);
        app.world.tiles[cell].liquid = 255;
        app.liquids = tr_core::liquid::LiquidSystem::new(&app.world);
        app.liquids.add_water(&mut app.world, app.rngs.stream(crate::app::RngKey::UpdateLiquid), 30, 100);
        // The rain event state (`Rain::restore_saved` — `SetOngoingToTemps`'s
        // triple): raining with a live countdown.
        app.rain.restore_saved(true, 4000, 0.8);
        let (npc_x, npc_y) = (app.npcs[0].x, app.npcs[0].y);
        let time0 = app.world.time;
        let rain_time0 = app.rain.rain_time();
        let liquid0 = app.world.tile(30, 100).map(|t| t.liquid).unwrap_or(0);
        let count0 = app.game_update_count;
        // CanPauseGame through the options window.
        app.ingame_options.open = true;
        for _ in 0..20 {
            step_frame(&mut app);
        }
        assert!(app.game_paused);
        assert_eq!(app.npcs[0].x, npc_x, "the NPC never moved while paused");
        assert_eq!(app.npcs[0].y, npc_y);
        assert_eq!(app.world.time, time0, "the clock froze");
        assert_eq!(
            app.rain.rain_time(),
            rain_time0,
            "the rain countdown froze (UpdateWeather/UpdateTime are post-gate)"
        );
        assert_eq!(
            app.world.tile(30, 100).map(|t| t.liquid).unwrap_or(0),
            liquid0,
            "the falling water did not settle while paused"
        );
        assert!(
            app.liquids.active_len() > 0,
            "the water cell stayed woken, untouched"
        );
        assert_eq!(
            app.game_update_count, count0,
            "GameUpdateCount advanced per executed step, so it froze (Main.cs:18026)"
        );
        // One more paused frame, drained alone, for the per-frame trace check.
        phase_trace::take();
        app.frame();
        assert_eq!(
            phase_trace::take(),
            [
                "animate_backgrounds",
                "gfx_quality",
                "reforge_cooldown",
                "event_skies",
                "waterfalls",
                "animate_tiles",
                "animate_item_icons",
                "windy_day",
                // Gate-4 D1 / B2-F4: the map half lives in `Main.DoDraw`
                // (`Main.cs:63522-63529`, `:63566`), which keeps running
                // under an auto-pause (and a focus pause only returns from
                // `Update`, `Main.cs:17402-17413`), so `map` is the one
                // post-gate phase a paused frame still emits.
                "map",
            ]
        );
        // The positive control: the same frames unpaused move everything.
        app.ingame_options.open = false;
        for _ in 0..20 {
            step_frame(&mut app);
        }
        assert!(app.world.time > time0, "the clock ran again");
        assert!(
            app.rain.rain_time() < rain_time0,
            "the rain countdown drained again"
        );
        assert_ne!(
            app.world.tile(30, 100).map(|t| t.liquid).unwrap_or(0),
            liquid0,
            "the falling water settled"
        );
        assert!(
            app.game_update_count > count0,
            "one increment per executed world step"
        );
        assert!(
            app.npcs[0].x != npc_x || app.npcs[0].y != npc_y,
            "the slime moved again"
        );
        phase_trace::take();
        app.frame();
        assert_eq!(phase_trace::take(), WORLD_PHASES);
    }

    /// DW-1.3 — the UI cluster stays live while paused. The C# toggle runs
    /// inside `DoUpdate_WhilePaused` (the `controlInv` edge, `Main.cs:17630-17641`);
    /// the port's toggle fires on the key event (`world_key`,
    /// `Main.cInv`'s route) and nothing gates it on the pause — the autoPause
    /// UX (items movable while the world is frozen) holds.
    #[test]
    fn s1_b_3_the_inventory_toggles_while_paused() {
        let mut app = in_world_app();
        app.ingame_options.open = true;
        assert!(app.can_pause_game(), "the fixture starts paused");
        app.settings.keybinds[crate::input_map::Action::Inventory.index()] = "I".into();
        // The live bind table mirrors `settings` only through `apply_settings`.
        app.apply_settings();
        assert!(!app.inventory_open);
        app.world_key(KeyCode::KeyI);
        assert!(app.inventory_open, "the inventory opens while paused");
        app.world_key(KeyCode::KeyI);
        assert!(!app.inventory_open, "and closes again while paused");
    }

    /// DW-1.3 — the click cluster (the pre-gate interface pass,
    /// `Main.cs:17433`'s `DoUpdate_HandleInput` neighbour) runs on paused
    /// frames: the stack-split decay (`Main.cs:64177-64188`) advances with
    /// the gate holding. The hotbar scale update belongs to
    /// `GUIHotbarDrawInner`, behind the Ingame Options layer, whose
    /// `DrawInterface_11_IngameOptionsMenu` returns false while
    /// `ingameOptionsWindow` is set (`Main.cs:47393-47406`), so the scales
    /// stay frozen on this fixture; with the options window closed the C#
    /// branches advance them (`Main.cs:44747-44757`).
    #[test]
    fn s1_b_3_the_click_cluster_still_runs_while_paused() {
        let mut app = in_world_app();
        app.ingame_options.open = true;
        app.stack_split = 5;
        app.mine_down = false;
        app.place_down = false;
        app.frame();
        assert!(app.game_paused, "the fixture paused");
        assert_eq!(
            app.stack_split, 0,
            "the interface pass decayed the stack split while paused"
        );
        app.selected = 0;
        app.hotbar_scales[0] = 0.75;
        app.hotbar_scales[1] = 1.0;
        app.frame();
        assert!(
            (app.hotbar_scales[0] - 0.75).abs() < 1e-6
                && (app.hotbar_scales[1] - 1.0).abs() < 1e-6,
            "the options window aborts DrawInterface before the Hotbar layer"
        );
        app.ingame_options.open = false;
        app.frame();
        assert!(
            (app.hotbar_scales[0] - 0.80).abs() < 1e-6,
            "the selected hotbar slot grows by 0.05 while below 1.0"
        );
        assert!(
            (app.hotbar_scales[1] - 0.95).abs() < 1e-6,
            "the non-selected slot decays by 0.05 while above 0.75"
        );
    }

    /// W4-c46 final — `GUIHotbarDrawInner`'s ghost early-return
    /// (`Main.cs:44733`: `playerInventory || LocalPlayer.ghost || spectating
    /// >= 0`): the hardcore ghost freezes the hotbar scale lerp (it lives
    /// inside the function, `:44749-44757`) and refuses the hotbar hit-test
    /// (`:44762-44780`'s hover/click sits after the return). Written NOT run
    /// (code-only mode).
    #[test]
    fn w4_c46_the_ghost_freezes_the_hotbar_and_refuses_its_hits() {
        let mut app = in_world_app();
        app.selected = 0;
        app.hotbar_scales[0] = 0.75;
        app.hotbar_scales[1] = 1.0;
        app.player.as_mut().unwrap().ghost = true;
        app.frame();
        assert_eq!(
            app.hotbar_scales[0], 0.75,
            "the ghost's GUIHotbarDrawInner returns before the scale lerp"
        );
        assert_eq!(app.hotbar_scales[1], 1.0, "no hotbar scale moves for the ghost");
        // The closed-hotbar hit-test refuses too (slot 0's rect at (20,20)).
        app.mouse_pos = Vec2::new(30.0, 30.0);
        assert!(app.slot_at_mouse().is_none(), "no hotbar hover for the ghost");
        // The living player keeps both (the C# branches advance: the selected
        // slot 0.75 -> 0.80, the non-selected 1.0 -> 0.95; the hit lands).
        app.player.as_mut().unwrap().ghost = false;
        app.frame();
        assert!(
            (app.hotbar_scales[0] - 0.80).abs() < 1e-6,
            "the living selected hotbar slot grows"
        );
        assert!(
            (app.hotbar_scales[1] - 0.95).abs() < 1e-6,
            "the living non-selected slot decays"
        );
        app.hotbar_scales[0] = 1.0;
        assert_eq!(app.slot_at_mouse(), Some(0), "the living hotbar is hoverable");
    }

    /// DW-1.4 — the focus pause (`Main.cs:17400-17413`): an unfocused window
    /// freezes the world unless `SettingPlayWhenUnfocused`
    /// (`FocusHelper.cs:140-141`) holds.
    #[test]
    fn s1_b_3_focus_loss_freezes_unless_play_when_unfocused() {
        let mut app = in_world_app();
        app.window_focused = false;
        let time0 = app.world.time;
        let count0 = app.game_update_count;
        app.reforge_cooldown = 5;
        app.stack_split = 5;
        app.mine_down = false;
        app.place_down = false;
        app.frame();
        assert!(
            app.game_paused,
            "an unfocused window pauses the world (Main.cs:17410)"
        );
        // c0116/a13-040 + c0119/a13-058: the C# runs
        // `DoUpdate_AnimateBackgrounds` (`Main.cs:17327`), the gfx-quality
        // budgets (`:17329-17388`) and `reforgeCooldown--` (`:17396-17399`)
        // ABOVE the focus return (`:17402-17413`), so a focus-paused frame
        // keeps them alive (the temporary-animation `Animation.UpdateAll` at
        // `:17328` has no live port twin); every Update-side world phase is
        // skipped. c1472: `DoDraw` still runs (the focus arm only returns from
        // `Update`), so its map block (`Main.cs:63522-63529`, `:63566`) emits
        // `map` on the same frame.
        assert_eq!(
            phase_trace::take(),
            ["animate_backgrounds", "gfx_quality", "reforge_cooldown", "map"],
            "a focus-paused frame runs the pre-return work + the DoDraw map block"
        );
        assert_eq!(
            app.stack_split, 0,
            "DoDraw's stack-split decay runs under a focus pause (Main.cs:64177-64188)"
        );
        assert_eq!(app.gfx_quality.render_phases, 4, "gfx budgets applied (quality 1.0)");
        assert_eq!(app.gfx_quality.gore_time, 600, "Gore.goreTime (Main.cs:17350)");
        assert_eq!(app.reforge_cooldown, 4, "reforgeCooldown-- (Main.cs:17396-17399)");
        assert_eq!(app.world.time, time0, "the clock froze");
        assert_eq!(app.game_update_count, count0, "no world step ran");
        // The setting releases the pause and the branch resumes.
        app.settings.play_when_unfocused = true;
        // weather_383: `Main.UpdateTime` now rides the 60 Hz `time_step`
        // (`Main.cs:18087` — once per fixed game update, not per rendered
        // frame), so a frame only advances the clock after a full 1/60 s of
        // dt has accumulated. Backdate the head's stamp so this frame owes
        // exactly one fixed step.
        app.last_frame =
            std::time::Instant::now() - std::time::Duration::from_millis(17);
        app.frame();
        assert!(
            !app.game_paused,
            "play_when_unfocused keeps the world running unfocused"
        );
        assert!(app.world.time > time0, "the clock ran again");
        assert_eq!(phase_trace::take(), WORLD_PHASES);
    }

    /// DW-1.4 — the menu/front path keeps flowing while unfocused (the C#'s
    /// `UpdateMenu` arm, `Main.cs:17406-17409`): the port's front screens are
    /// event/draw-driven, so the focus arm must not early-return the frame.
    #[test]
    fn s1_b_3_the_front_path_keeps_flowing_while_unfocused() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(
            Some(FrontScreen::CharSelect),
            vec![],
            vec![],
        );
        app.window_focused = false;
        let frames0 = app.frame_count;
        let anim0 = app.anim_time;
        app.frame();
        assert_eq!(app.frame_count, frames0 + 1, "the front frame still ran");
        assert!(app.anim_time > anim0, "the frame clock advanced");
        assert!(
            app.front.is_some(),
            "the front screen stayed live"
        );
        assert_eq!(
            phase_trace::take(),
            ["animate_backgrounds", "gfx_quality", "reforge_cooldown", "map"],
            "a front frame runs the pre-return work (Main.cs:17327-17399) + the DoDraw map block, never the world branch"
        );
    }

    /// DW-1.4 — the focus arm clears the frame-consumed click edges every
    /// unfocused frame (`Main.cs:17404-17405` clears `mouseLeftRelease`/
    /// `mouseRightRelease`; the port's press-edge pair is what the click
    /// cluster consumes — releases are window events here, no stored flag).
    #[test]
    fn s1_b_3_the_focus_pause_clears_the_pointer_edges() {
        let mut app = in_world_app();
        app.ui_left_press = true;
        app.ui_right_press = true;
        app.window_focused = false;
        app.frame();
        assert!(app.game_paused);
        assert!(
            !app.ui_left_press && !app.ui_right_press,
            "no edge accumulated while unfocused fires on refocus"
        );
    }

    /// DW-1.5 — a world never enters paused (the C# `gamePaused = false`
    /// tails `Main.cs:17476` and `Main.cs:20136` (`UpdateMenu`)): the shared
    /// world-install tail resets the flag, and the constructor carries the
    /// same reset for the `swap_world`/`client_install_world` path (the C#'s
    /// `OnWorldLoad` → `ResetGameCounter` hook, `Main.cs:6890`).
    #[test]
    fn s1_b_3_entering_a_loaded_world_resets_the_pause() {
        let mut app = in_world_app();
        app.game_paused = true;
        app.enter_loaded_world();
        assert!(!app.game_paused, "enter_loaded_world cleared the pause");
        let fresh = in_world_app();
        assert!(!fresh.game_paused, "a fresh App boots unpaused");
        assert_eq!(
            fresh.game_update_count, 65536,
            "ResetGameCounter's initial value (Main.cs:6725-6728)"
        );
    }

    /// W4-f40 DOC-SWEEP — the lantern quad SURVIVES `enter_loaded_world`:
    /// the C# `LoadWorld` runs `WorldGen.clearWorld()` (which calls
    /// `LanternNight.WorldClear`, `WorldGen.cs:6944`) at
    /// `IO/WorldFile.cs:2003`, BEFORE `LoadWorldFlags` reads the lantern temps
    /// and `SetOngoingToTemps` (`IO/WorldFile.cs:174-177`) restores them. The port's
    /// restore rides `App::new` (the f45 `from_wld` block), so the clear
    /// lives in `swap_world` ahead of the rebuild — this tail must not
    /// clear, or a saved lantern night dies on every load.
    #[test]
    fn w4_f40_entering_a_loaded_world_keeps_the_restored_lantern_quad() {
        let mut app = in_world_app();
        app.world_events.genuine_lanterns = true;
        app.world_events.manual_lanterns = true;
        app.world_events.next_night_is_lantern_night = true;
        app.world_events.lantern_nights_on_cooldown = 5;
        app.enter_loaded_world();
        let ev = &app.world_events;
        assert!(ev.genuine_lanterns && ev.manual_lanterns, "the up flags ride");
        assert!(ev.next_night_is_lantern_night, "the armed next night rides");
        assert_eq!(ev.lantern_nights_on_cooldown, 5, "the cooldown rides");
        // The source-order pin (c2281): `swap_world` has no dead clear/reset
        // on the old `App` — the fresh `App::new` starts cleared and restores
        // the loaded temps, and the shared tail carries no clear. Each scan is
        // bounded to its own method body (c1476/c1477).
        let src = include_str!("mod.rs");
        let swap_at = src.find("fn swap_world(").expect("swap_world");
        let swap_body = method_src(src, swap_at);
        let rebuild_at = swap_body.find("*self = App::new(").expect("the rebuild");
        assert!(
            !swap_body[..rebuild_at].contains("world_clear(")
                && !swap_body[..rebuild_at].contains("lantern_sky.reset()"),
            "no dead clear/reset on the old App ahead of the fresh rebuild"
        );
        let enter_at = src.find("fn enter_loaded_world(").expect("the tail");
        let enter_body = method_src(src, enter_at);
        assert!(
            enter_body.len() > 2600 && enter_body.contains("apply_session_appearance"),
            "the enter_loaded_world body is scanned whole, not a 2600-byte prefix"
        );
        assert!(
            !enter_body.contains("world_clear("),
            "the post-restore tail must not clear the quad"
        );
    }

    /// W4-f40 FINAL item 4 — the f45 compose-contract for the lantern quad.
    /// f45 (`task/W4-f45-wld-header-2`, tip `6352d384`) owns the .wld halves:
    /// - save: `saveglue.rs:132-136` snapshots `world_events`' quad into
    ///   `World.lantern_night_{cooldown,genuine,manual,next_night_is_genuine}`
    ///   (`SetTempToOngoing`, `IO/WorldFile.cs:1076-1079`);
    /// - the flags block writes them at tail 1940..1946
    ///   (`flags.rs:211-214`, `IO/WorldFile.cs:1398-1401`) and reads them back
    ///   at version >= 207 (`flags.rs:670-673`, `:2326-2329`);
    /// - restore: `App::new`'s `from_wld` block (`mod.rs:4123-4127`,
    ///   `SetOngoingToTemps` `IO/WorldFile.cs:174-177`) copies the four World fields into
    ///   `world_events.{lantern_nights_on_cooldown: i32, genuine_lanterns:
    ///   bool, manual_lanterns: bool, next_night_is_lantern_night: bool}`.
    /// THIS witness pins the f40 half of that contract: the exact field
    /// names + types the f45 assignments read/write (a rename or retype on
    /// this branch breaks the compile here, before the merge silently
    /// breaks the restore), and the net-install clear-then-install order.
    #[test]
    fn w4_f40_the_lantern_quad_matches_the_f45_restore_shape() {
        // The typed mirror of f45's `from_wld` assignments (mod.rs:4123-4127):
        // the World-side types (i32 + three bools, flags.rs:670-673's reader)
        // flow into the WorldEvents fields with NO conversion. If this
        // branch renames/retypes any of the four, this stops compiling.
        let (cooldown, genuine, manual, next): (i32, bool, bool, bool) = (7, true, false, true);
        let mut app = in_world_app();
        app.world_events.lantern_nights_on_cooldown = cooldown;
        app.world_events.genuine_lanterns = genuine;
        app.world_events.manual_lanterns = manual;
        app.world_events.next_night_is_lantern_night = next;
        // The restore-onto-live path ends at the shared tail — it must keep
        // all four (the clear ran BEFORE, at the install sites).
        app.enter_loaded_world();
        assert_eq!(app.world_events.lantern_nights_on_cooldown, 7);
        assert!(app.world_events.genuine_lanterns);
        assert!(!app.world_events.manual_lanterns);
        assert!(app.world_events.next_night_is_lantern_night);
        // The net-install order pin: `client_install_world` clears the quad
        // + resets the sky BEFORE `self.world = world` (the tile install)
        // and before the `enter_loaded_world` tail (`Netplay.cs:737-753`'s
        // state-4 `WorldGen.clearWorld` precedes the section apply).
        let src = include_str!("netglue.rs");
        let at = src.find("fn client_install_world(").expect("the install");
        let body = method_src(src, at);
        let clear_at = body.find("world_clear(").expect("the install clear");
        let sky_at = body.find("lantern_sky.reset()").expect("the sky reset");
        let install_at = body.find("self.world = world;").expect("the install");
        let tail_at = body.find("self.enter_loaded_world()").expect("the tail");
        assert!(clear_at < install_at, "clear before the tile install");
        assert!(sky_at < install_at, "the sky reset rides the same site");
        assert!(install_at < tail_at, "the tail runs after the install");
        assert!(
            body.trim_end().ends_with("true\n    }") || body.contains("log::info!("),
            "the scan stays inside client_install_world's body"
        );
    }

    /// The Phase-2 stepper tests' fixture: the in-world app with a slime on a
    /// ground world — the DW-1.2 shape, minus the water/rain instruments the
    /// pacing doesn't read. The liquid sim is rebuilt for the swapped world's
    /// dimensions like DW-1.2 does.
    fn stepper_app() -> App {
        let mut app = in_world_app();
        let mut w = tr_core::World::new("t".into(), 220, 220);
        for x in 0..220 {
            for y in 120..220 {
                let i = w.index(x, y);
                w.tiles[i] = tr_core::Tile {
                    kind: 1,
                    ..Default::default()
                };
                w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
            }
        }
        w.compute_column_surface();
        app.world = w;
        app.npcs = vec![crate::npc::Npc::spawn_slime(&app.world, 20).expect("the slime spawns")];
        app.liquids = tr_core::liquid::LiquidSystem::new(&app.world);
        app
    }

    /// One frame at ~1/60 s (a single world step's dt), the pacing tests'
    /// driver.
    fn step_one_frame(app: &mut App) {
        app.last_frame = std::time::Instant::now() - std::time::Duration::from_millis(17);
        app.frame();
    }

    /// DW-2.3 — the stepper-paused world steps exactly once per allowed
    /// frame: held frames 1-11 advance nothing (counter and clock static),
    /// the 12th held frame advances the counter by exactly one and ticks the
    /// clock, held 13 nothing, held 14 exactly one more — the `Main.cs:17553`
    /// gate wraps the whole `DoUpdateInWorld` body, one counter increment per
    /// executed step (`:18026`).
    #[test]
    fn s1_b_3_stepper_paused_world_steps_once_per_allowed_frame() {
        let mut app = stepper_app();
        // `pauseworld` — the stepper's own pause, not the in-game gate.
        app.stepper.toggle_paused(app.game_update_count);
        app.keys.insert(KeyCode::End);
        let count0 = app.game_update_count;
        let time0 = app.world.time;
        for held in 1..=11 {
            step_one_frame(&mut app);
            assert_eq!(
                app.game_update_count, count0,
                "held frame {held} steps nothing"
            );
            assert_eq!(
                app.world.time, time0,
                "the frozen world clock ticks nothing on held frame {held}"
            );
        }
        step_one_frame(&mut app);
        assert_eq!(
            app.game_update_count,
            count0 + 1,
            "the 12th held frame steps exactly once"
        );
        assert!(app.world.time > time0, "the stepped world ticked the clock");
        step_one_frame(&mut app);
        assert_eq!(
            app.game_update_count,
            count0 + 1,
            "held frame 13 (odd) steps nothing"
        );
        step_one_frame(&mut app);
        assert_eq!(
            app.game_update_count,
            count0 + 2,
            "held frame 14 (even) steps exactly one more"
        );
    }

    /// DW-2.3 — `DrawnThisUpdate` (`WorldUpdateStepper.cs:9`): the draw half
    /// marks every in-world frame (`Main.cs:64189`) — blocked, paused and
    /// stepping frames alike end the frame marked, because the fused frame
    /// keeps the C#'s Update→Draw order (a step head resets at `:18027`, the
    /// draw half's set follows it). A stepping frame ending unmarked would
    /// mean the set-site drifted ahead of the reset.
    #[test]
    fn s1_b_3_stepper_drawn_this_update_flips_per_step_and_draw() {
        let mut app = stepper_app();
        assert!(
            !app.stepper.drawn_this_update,
            "the constructor starts unmarked (the C# static's default)"
        );
        app.frame();
        assert!(
            app.stepper.drawn_this_update,
            "an unpaused in-world frame ends marked"
        );
        // Stepper-paused blocked frames keep the mark (no reset runs, the
        // draw half still marks).
        app.stepper.toggle_paused(app.game_update_count);
        app.keys.insert(KeyCode::End);
        for held in 1..=11 {
            step_one_frame(&mut app);
            assert!(
                app.stepper.drawn_this_update,
                "blocked frame {held} keeps the draw mark"
            );
        }
        // The stepping frame: the step head reset (`:18027`) runs, then the
        // draw half marks — the end value is `true`, the C#'s post-Draw state.
        step_one_frame(&mut app);
        assert!(
            app.stepper.drawn_this_update,
            "a stepping frame ends marked (the reset precedes the draw set)"
        );
        // The in-game pause (a different pause source) also keeps drawing —
        // the overlay guard is the stepper's own `Paused`.
        app.keys.remove(&KeyCode::End);
        app.ingame_options.open = true;
        app.frame();
        assert!(
            app.stepper.drawn_this_update,
            "an in-game-paused frame still draws, still marked"
        );
    }

    /// The plan's Phase-2 dirty check — `pauseworld` toggled mid-hold
    /// re-pins the counter mid-pacing (`TogglePaused`'s unconditional
    /// `StartUpdateCount` write, `WorldUpdateStepper.cs:45-49`) and the next
    /// allowed frame still steps exactly once (the pacing count itself
    /// freezes across the toggles — only `should_update_world` moves it).
    #[test]
    fn s1_b_3_stepper_pauseworld_mid_hold_repins_and_next_step_is_single() {
        let mut app = stepper_app();
        app.stepper.toggle_paused(app.game_update_count);
        app.keys.insert(KeyCode::End);
        for _ in 0..12 {
            step_one_frame(&mut app);
        }
        assert_eq!(app.game_update_count, 65537, "held 12 stepped once");
        // Toggle OFF then ON mid-hold — each write re-pins to the current
        // count.
        app.stepper.toggle_paused(app.game_update_count);
        app.stepper.toggle_paused(app.game_update_count);
        assert!(app.stepper.paused, "back to paused");
        assert_eq!(
            app.stepper.start_update_count, 65537,
            "the mid-hold toggle re-pinned"
        );
        // Held 13 (odd) steps nothing; held 14 steps exactly once — the
        // pacing count survived the toggles untouched.
        step_one_frame(&mut app);
        assert_eq!(app.game_update_count, 65537, "held 13 no step");
        step_one_frame(&mut app);
        assert_eq!(
            app.game_update_count, 65538,
            "held 14 steps exactly once after the mid-hold re-pin"
        );
        // The overlay diffs against the re-pin: exactly one update since.
        assert_eq!(
            app.stepper.hud_text(app.game_update_count).as_deref(),
            Some("Updates Since Paused: 1")
        );
    }

    /// Decision #5 resolved — `SceneState.Update` rides the step gate:
    /// `Main.cs:18096` sits inside `DoUpdateInWorld_Inner`'s tail (after the
    /// camera walks `:18094-18095`), so a stepper-blocked frame freezes it
    /// while the pre-gate weather cluster stays live (decision #6 — the
    /// C# `:17553` gate sits after that cluster). A stepping frame runs the
    /// full pinned branch with `scene_state` at the tail of the update body.
    #[test]
    fn s1_b_3_scene_state_is_step_gated() {
        let mut app = in_world_app();
        app.stepper.toggle_paused(app.game_update_count);
        app.frame();
        let trace = phase_trace::take();
        assert!(
            !trace.contains(&"scene_state"),
            "a stepper-blocked frame freezes SceneState.Update (Main.cs:18096)"
        );
        assert!(
            trace.contains(&"weather") && trace.contains(&"rain"),
            "the weather cluster stays live on stepper-blocked frames (decision #6)"
        );
        // The 12th held frame steps — the full branch, `scene_state` at the
        // update-body tail (the `map`/`chat` entries that follow are its
        // draw-side/update-tail neighbours, `Main.cs:63524` / `:17557`).
        app.keys.insert(KeyCode::End);
        for _ in 1..=11 {
            app.frame();
            phase_trace::take();
        }
        app.frame();
        assert_eq!(
            phase_trace::take(),
            WORLD_PHASES,
            "the stepping frame runs the full pinned branch, scene_state at the update-body tail"
        );
    }

    /// Batch review fix 1 — the step gate now encloses the whole C#
    /// `DoUpdateInWorld` body: a stepper-blocked frame cannot mine. The C#'s
    /// `LookForTileInteractions`/`ItemCheck` ride `Player.Update` inside
    /// `DoUpdateInWorld` (`Player.cs:27616`/`:32122`, definitions `:32215`/`:43000`),
    /// so vanilla cannot mine while
    /// the stepper has the world frozen — the port's `update_editing` used to
    /// run under the plain pause gate and mined anyway (the reviewer's
    /// probe). The positive control runs the identical rig unblocked, proving
    /// the fixture mines at all.
    #[test]
    fn s1_b_3_a_stepper_blocked_frame_cannot_mine() {
        let mut app = mining_rig();
        // `pauseworld` — the stepper's own pause, no step key held.
        app.stepper.toggle_paused(app.game_update_count);
        for _ in 0..89 {
            // The camera re-pins each frame so the screen-centre cursor stays
            // on the target tile (the camera walks are step-gated and would
            // drift toward the player otherwise).
            app.camera = Vec2::new(
                30.0 * tr_core::TILE_PX + 8.0,
                260.0 * tr_core::TILE_PX + 8.0,
            );
            step_one_frame(&mut app);
            phase_trace::take();
        }
        app.camera = Vec2::new(
            30.0 * tr_core::TILE_PX + 8.0,
            260.0 * tr_core::TILE_PX + 8.0,
        );
        step_one_frame(&mut app);
        assert_eq!(
            app.game_update_count, 65536,
            "90 blocked frames stepped nothing"
        );
        assert_eq!(
            app.world.tile(30, 260).map(|t| t.kind),
            Some(1),
            "a stepper-blocked frame never mines the dirt"
        );
        // The blocked frame's trace pins the gate composition: the pre-gate
        // cluster + ambience + the map reveal (draw-side in the C#) — the
        // tile-edit and net halves are inside the gate now.
        assert_eq!(
            phase_trace::take(),
            [
                "animate_backgrounds",
                "gfx_quality",
                "reforge_cooldown",
                "event_skies",
                "waterfalls",
                "animate_tiles",
                "animate_item_icons",
                "windy_day",
                "ambience",
                // c1479: `LocalGolfState.Update()` (`Main.cs:17494`) precedes
                // `Rain.MakeRain` (`:17497`) / `updateCloudLayer` (`:17501`) /
                // `UpdateWeather` (`:17505`).
                "golf",
                "rain",
                "weather",
                "weather_dust",
                // `Main.chatMonitor.Update()` (`Main.cs:17557`) sits after
                // the `DoUpdateInWorld` gate - it ticks on blocked frames,
                // BEFORE the `DoDraw` map block.
                "chat",
                "map",
            ],
            "a stepper-blocked frame runs no editing or net pass"
        );

        // The positive control: the identical rig, gate open — the tile mines.
        let mut app = mining_rig();
        for _ in 0..90 {
            app.camera = Vec2::new(
                30.0 * tr_core::TILE_PX + 8.0,
                260.0 * tr_core::TILE_PX + 8.0,
            );
            step_one_frame(&mut app);
        }
        assert_ne!(app.game_update_count, 65536, "the unblocked rig stepped");
        assert_eq!(
            app.world.tile(30, 260).map(|t| t.kind),
            Some(0),
            "the unblocked rig mines the dirt"
        );
    }

    /// The mining rig — the `mining_app` fixture shape (`world_sim/editing.rs`'s
    /// tests) driven through `frame()` instead of `update_editing` directly:
    /// a dirt row, the player beside the target, the Iron Pickaxe (pick 40)
    /// held, LMB (`mine_down`) held, the cursor at the screen centre (the
    /// headless screen is 1280x720, so the centre maps onto the camera).
    fn mining_rig() -> App {
        let mut app = in_world_app();
        let mut w = tr_core::World::new("t".into(), 64, 800);
        for x in 0..64 {
            let i = w.index(x, 260);
            w.tiles[i] = tr_core::Tile {
                kind: 1,
                ..Default::default()
            };
            w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        w.compute_column_surface();
        app.world = w;
        app.liquids = tr_core::liquid::LiquidSystem::new(&app.world);
        let mut p = crate::player::Player::spawn(&app.world);
        p.x = 33.0 * tr_core::TILE_PX;
        // The hitbox top sits one player-height above the row top, so the
        // player STANDS on the dirt row (spawning inside it depenetrates
        // downward into the air below the one-tile row and falls out of
        // reach mid-mine).
        p.y = 260.0 * tr_core::TILE_PX - crate::player::HEIGHT as f32;
        app.player = Some(p);
        app.inventory[app.selected].kind = 1; // the Iron Pickaxe (pick 40)
        app.inventory[app.selected].count = 1;
        app.camera = Vec2::new(
            30.0 * tr_core::TILE_PX + 8.0,
            260.0 * tr_core::TILE_PX + 8.0,
        );
        // The screen centre of frame()'s headless screen (1600x900 —
        // `frame()`'s `screen` differs from the editing tests' MINE_SCREEN),
        // so the cursor's world point is exactly the camera = the tile.
        app.mouse_pos = Vec2::new(800.0, 450.0);
        app.mine_down = true;
        app
    }

    /// Batch review fix 2's App-level half — the NumpadAdd arm rides the same
    /// `keys` set End does (the frame-head snapshot pins it into
    /// `step_input_down`), and the XButton1 arm steps through
    /// `mouse_back_held` alone. Each arm alone paces to a step at the 12th
    /// held frame, through the real `Main.cs:17553` gate.
    #[test]
    fn s1_b_3_step_key_arms_drive_the_gate_numpadadd_and_mouse_back() {
        // The NumpadAdd arm (`Keys.Add`).
        let mut app = stepper_app();
        app.stepper.toggle_paused(app.game_update_count);
        app.keys.insert(KeyCode::NumpadAdd);
        let count0 = app.game_update_count;
        for _ in 0..11 {
            step_one_frame(&mut app);
        }
        assert_eq!(
            app.game_update_count, count0,
            "NumpadAdd-held frames 1-11 step nothing"
        );
        assert!(
            app.step_input_down,
            "the frame head pinned the NumpadAdd arm into step_input_down"
        );
        step_one_frame(&mut app);
        assert_eq!(
            app.game_update_count,
            count0 + 1,
            "the 12th NumpadAdd-held frame steps"
        );

        // The XButton1 arm (`PlayerInput.MouseInfo.XButton1` — the port's
        // `mouse_back_held`, fed by loop.rs's `MouseButton::Back`), no key held.
        let mut app = stepper_app();
        app.stepper.toggle_paused(app.game_update_count);
        app.mouse_back_held = true;
        let count0 = app.game_update_count;
        for _ in 0..11 {
            step_one_frame(&mut app);
        }
        assert_eq!(
            app.game_update_count, count0,
            "mouse-back-held frames 1-11 step nothing"
        );
        step_one_frame(&mut app);
        assert_eq!(
            app.game_update_count,
            count0 + 1,
            "the 12th mouse-back-held frame steps"
        );
    }

    // ---- S1-B-8 phase 1: the frame's named head / setup / pause arms ----

    /// S1-B-8 DW-1.1 (behavioural) — the three named fns are the frame's
    /// head/setup/pause contract, asserted on the state each one moves: the
    /// head advances the clock by one accepted step and pins the step key, the
    /// setup yields the inline 1600x900 fallback plus the live minimap height,
    /// and the pause arm yields `false` for a focused window.
    #[test]
    fn s1_b_8_phase1_the_head_setup_and_pause_yield_their_behaviour() {
        let mut app = in_world_app();
        app.map = Some(crate::map::WorldMap::new(&app.world));
        let frames0 = app.frame_count;
        let anim0 = app.anim_time;
        app.keys.insert(KeyCode::End);
        let (dt, anim_time) = app.frame_head(super::TARGET_FRAME_TIME);
        assert_eq!(
            dt,
            super::TARGET_FRAME_TIME,
            "the head runs the accepted fixed step"
        );
        assert_eq!(app.frame_count, frames0 + 1, "one head run per accepted tick");
        assert!(
            (anim_time - (anim0 + dt)).abs() < 1e-6,
            "the yielded animation clock is the post-step value"
        );
        assert!(app.step_input_down, "End pinned the live step key");
        let (screen, m_h) = app.frame_shared_setup(dt);
        assert_eq!(
            screen,
            Vec2::new(1600.0, 900.0),
            "the setup yields the inline headless screen"
        );
        assert!(
            (m_h - 256.0).abs() < 1e-6,
            "the setup yields the live minimap height ({m_h})"
        );
        assert!(
            !app.frame_focus_pause(),
            "a focused window is not focus-paused (Main.cs:17400-17413)"
        );
    }

    /// A08-0238 — `EmoteButton.Update` (`EmoteButton.cs:38-50`) runs from
    /// `Main.UpdateUIStates` (`Main.cs:17314`), which sits ABOVE the focus
    /// return (`:17402-17413`) and the pause gate (`:17469`). The frame head
    /// therefore ticks the wheel's button counter every accepted update, even
    /// while `game_paused` is set from the previous frame, and the world-step
    /// `EmoteBubble.UpdateAll` leaves it alone.
    #[test]
    fn a08_0238_emote_button_tick_runs_in_the_ui_update_head() {
        let mut app = in_world_app();
        app.emotes.open();
        app.game_paused = true;
        let before = app.emotes.button_tick;
        app.frame_head(super::TARGET_FRAME_TIME);
        assert_eq!(
            app.emotes.button_tick,
            before + 1,
            "UpdateUIStates ticks EmoteButton.Update on a paused frame"
        );
        app.emotes.update_all();
        assert_eq!(
            app.emotes.button_tick,
            before + 1,
            "EmoteBubble.UpdateAll does not tick the wheel buttons"
        );
    }

    /// W4-d10 — the frame head's `UpdateMainMouse` snapshot
    /// (`PlayerInput.cs:915-921`): `mouse_tick_prev` takes the pre-shift
    /// position, `mouse_tick_delta` is the raw screen delta divided by
    /// `RenderZoom` (the `SetZoom_MouseInWorld` basis, `:2563-2577`). A still
    /// pointer yields a zero delta — the counterweight push stays inert.
    #[test]
    fn w4_d10_the_frame_head_shifts_the_mouse_tick_delta() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.zoom = 2.0;
        app.mouse_pos = Vec2::new(100.0, 50.0);
        app.mouse_tick_prev = Vec2::new(90.0, 40.0);
        app.frame_head(super::TARGET_FRAME_TIME);
        assert_eq!(app.mouse_tick_delta, Vec2::new(5.0, 5.0), "(10,10)/zoom 2");
        assert_eq!(app.mouse_tick_prev, Vec2::new(100.0, 50.0), "the shift");
        // The next frame with no motion: the delta zeroes (lastMouse catches
        // up — the C# pair converges when the pointer rests).
        app.frame_head(super::TARGET_FRAME_TIME);
        assert_eq!(app.mouse_tick_delta, Vec2::ZERO, "a still pointer");
        assert_eq!(app.mouse_tick_prev, Vec2::new(100.0, 50.0));
    }

    /// A08-0296 — `UIScrollbar.DrawSelf`'s drag arm (`UIScrollbar.cs:109-112`)
    /// runs on every draw, not only on `CursorMoved`: the grabbed handle's
    /// `-3`-shifted, `(int)`-truncated rectangle moves the view on the first
    /// frame even with a stationary pointer.
    #[test]
    fn a08_0296_front_scrollbar_drag_runs_every_frame() {
        let players: Vec<crate::ui::save_list::PlayerEntry> = (0..8)
            .map(|i| crate::ui::save_list::PlayerEntry {
                name: format!("P{i}"),
                difficulty: 0,
                life_max: 100,
                mana_max: 20,
                is_favorite: false,
                playable: true,
                load_status: 0,
                deletable: true,
                path: None,
                appearance: Default::default(),
                inv_favorites: 0,
                play_time_ticks: 0,
                last_played: 0,
            })
            .collect();
        let mut app = crate::app::flow::front_flow_tests::flow_app(
            Some(FrontScreen::CharSelect),
            players,
            vec![],
        );
        // 1280x720: bar [933,232,20,366], inner y 237 / h 356, content 808,
        // view 366 -> max 442. Handle at 120: top trunc(237 + 356*120/808) -
        // 3 = 286, so a press at y 300 grabs it with offset 14.
        app.front_scroll = 120.0;
        app.front_scroll_drawn = 120.0;
        app.mouse_pos = Vec2::new(943.0, 300.0);
        assert!(app.front_scrollbar_press(), "the handle takes the press");
        assert_eq!(app.front_scroll, 120.0, "the grab leaves the live view");
        assert_eq!(app.front_scroll_drag, Some(14.0), "latched drag offset");
        // No mouse motion: the per-frame DrawSelf pass still re-derives the
        // view from the truncated handle: (300 - 237 - 14) / 356 * 808.
        app.frame_head(super::TARGET_FRAME_TIME);
        assert!(
            (app.front_scroll - 111.2135).abs() < 0.01,
            "the stationary drag frame moved the view: {}",
            app.front_scroll
        );
        // A track press (y 500 is below the handle) jumps and latches no drag,
        // so the frame head leaves the jumped value alone.
        app.mouse_pos = Vec2::new(943.0, 500.0);
        assert!(app.front_scrollbar_press(), "the track takes the press");
        assert_eq!(app.front_scroll_drag, None, "a track press does not drag");
        let jumped = app.front_scroll;
        assert!(jumped > 111.0, "the track jump moved the view: {jumped}");
        app.frame_head(super::TARGET_FRAME_TIME);
        assert_eq!(app.front_scroll, jumped, "no drag latch, no per-frame write");
    }

    /// S1-B-8 DW-1.1 (behavioural half) — `frame_head` runs on the accepted
    /// update step: `anim_time` advances by exactly the yielded step, the
    /// step-key snapshot shifts, and the update clock (`Main.cs:17281-17295`,
    /// `banked_update_step`) banks the wall step, gates the sub-step refreshes,
    /// hands the body exactly one 1/60 tick and clamps the backlog to three.
    #[test]
    fn s1_b_8_phase1_the_frame_head_yields_the_pinned_dt_and_clock() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        let frames0 = app.frame_count;
        let anim0 = app.anim_time;
        let down0 = app.step_input_down;
        app.keys.insert(KeyCode::End);
        let (dt, anim_time) = app.frame_head(super::TARGET_FRAME_TIME);
        assert!(
            (dt - super::TARGET_FRAME_TIME).abs() < 1e-9,
            "the head runs the accepted fixed step ({dt})"
        );
        assert_eq!(app.frame_count, frames0 + 1, "one head run per accepted tick");
        assert!(
            (app.anim_time - (anim0 + dt)).abs() < 1e-6,
            "anim_time advanced by exactly dt"
        );
        assert!(
            anim_time == app.anim_time,
            "the yield is the post-step animation clock"
        );
        // The step-key snapshot pair (`WorldUpdateStepper.cs:39-43`): `down`
        // reads live, the previous frame's value shifts into `was`.
        assert!(app.step_input_down, "End pinned the live step key");
        assert!(
            app.step_input_was == down0,
            "the previous frame's pin shifted into step_input_was"
        );
        // The update clock (`Main.cs:17281-17295`): a sub-step refresh banks
        // and runs nothing, a whole step is accepted as exactly 1/60, and the
        // backlog clamps to three steps (`:17294-17295`).
        assert!(
            super::banked_update_step(super::TARGET_FRAME_TIME * 0.5).is_none(),
            "less than a tick banked runs nothing"
        );
        let (step, backlog) =
            super::banked_update_step(super::TARGET_FRAME_TIME).expect("a whole tick is accepted");
        assert_eq!(step, super::TARGET_FRAME_TIME);
        assert_eq!(backlog, 0.0, "a whole tick banks no backlog");
        let (step, backlog) = super::banked_update_step(0.1).expect("a late frame is accepted");
        assert_eq!(step, super::TARGET_FRAME_TIME, "the step is always 1/60");
        assert!(
            (backlog - 3.0 * super::TARGET_FRAME_TIME).abs() < 1e-9,
            "the backlog clamps to three ticks ({backlog})"
        );
    }

    /// W4-g86 research/244 phase 1 — the four cursorItemIcon fields start
    /// at the C# defaults (`Player.cs:1834-1842`: enabled false, Reversed
    /// false, ID 0, Push 0, Text "") beside g81's enabled latch. WRITTEN NOT RUN
    /// (code-only lane).
    #[test]
    fn w4_g86_the_cursor_item_icon_fields_default_to_the_csharp_values() {
        let app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        assert!(!app.cursor_item_icon_enabled, "Player.cs:1834 bool default");
        assert_eq!(app.cursor_item_icon_id, 0, "Player.cs:1838 int default");
        assert_eq!(app.cursor_item_icon_text, "", "Player.cs:1842 = \"\"");
        assert_eq!(app.cursor_item_icon_push, 0, "Player.cs:1840 int default");
        assert!(!app.cursor_item_icon_reversed, "Player.cs:1836 bool default");
    }

    /// W4-g86 research/244 phase 1 (corrected by audit 4 c1407-c1414) — the
    /// `MouseOversClear` quad (enabled/ID/Text/Push, `Main.cs:47742-47752`,
    /// called at `:17310`) runs on EVERY accepted non-capturing update —
    /// menu/front frames and the in-world keyboard included — AFTER the
    /// `DoUpdate` head's `cursorItemIconReversed = false` (`:17117`,
    /// `frame_head`) and BEFORE the player pass re-arms it in reach. A
    /// front-end frame therefore clears all five fields, exactly like an
    /// in-world frame.
    #[test]
    fn w4_g86_the_clear_quad_and_the_reversed_once_per_frame_order() {
        let mut app = in_world_app();
        // Arm every field like a hover pass did last tick.
        app.cursor_item_icon_enabled = true;
        app.cursor_item_icon_id = 6135;
        app.cursor_item_icon_text = "Chest".into();
        app.cursor_item_icon_push = 6;
        app.cursor_item_icon_reversed = true;
        // A front-end frame: C# runs `MouseOversClear()` at :17310 before the
        // `gameMenu` return (:17441-17447), so the quad clears here too.
        app.front = Some(FrontScreen::CharSelect);
        app.frame();
        assert!(!app.cursor_item_icon_reversed, ":17117 clears every frame");
        assert!(!app.cursor_item_icon_enabled, ":17310 -> :47746 (menu frame too)");
        assert_eq!(app.cursor_item_icon_id, 0, ":47747");
        assert_eq!(app.cursor_item_icon_text, "", ":47748");
        assert_eq!(app.cursor_item_icon_push, 0, ":47749");
        // Back in-world: the full quad clears ahead of the player pass
        // (nothing re-arms it in this fixture — no tool, no hovered altar).
        app.front = None;
        app.cursor_item_icon_enabled = true;
        app.cursor_item_icon_id = 6135;
        app.cursor_item_icon_text = "Chest".into();
        app.cursor_item_icon_push = 6;
        app.cursor_item_icon_reversed = true;
        app.frame();
        assert!(!app.cursor_item_icon_enabled, ":47746");
        assert_eq!(app.cursor_item_icon_id, 0, ":47747");
        assert_eq!(app.cursor_item_icon_text, "", ":47748");
        assert_eq!(app.cursor_item_icon_push, 0, ":47749");
        assert!(!app.cursor_item_icon_reversed, ":17117 again this frame");
        phase_trace::take();
    }

    /// S1-B-8 DW-1.3 — the setup's inline 1600x900 fallback (not
    /// `App::screen_size()`'s 1280x720) is what the whole frame draws into,
    /// and `m_h` comes from that fallback: with a live minimap the setup
    /// yields 256 while `App::main_m_h()` — the un-unified twin the plan's
    /// do-not-unify note covers — clamps to 120 (`Main.cs:47022-47025`).
    #[test]
    fn s1_b_8_phase1_the_setup_returns_the_inline_screen_fallback() {
        let mut app = in_world_app();
        // A live, non-fullscreen minimap: `mapEnabled && !mapFullscreen &&
        // mapStyle == 1` (`Main.cs:47001-47005`).
        app.map = Some(crate::map::WorldMap::new(&app.world));
        let (screen, m_h) = app.frame_shared_setup(1.0 / 60.0);
        assert_eq!(
            screen,
            Vec2::new(1600.0, 900.0),
            "the headless frame draws into the inline 1600x900 fallback"
        );
        assert!(
            (m_h - 256.0).abs() < 1e-6,
            "m_h is computed from the 900-tall fallback ({m_h})"
        );
        assert!(
            (app.main_m_h() - 120.0).abs() < 1e-6,
            "App::main_m_h() is the same logical space; only the headless \
             fallback differs (screen_size() 720 vs this setup's 1600x900)"
        );
    }

    /// S1-B-8 DW-1.3 — the front end's pending world swap is taken inside the
    /// setup (a frame boundary: after the front screens' clicks parked it and
    /// before the world branch), and its failure arm keeps the current world
    /// with the `front_hint` the menus render (`UIWorldListItem.PlayGame` →
    /// `Main.LoadWorld`, BUG-04).
    #[test]
    fn s1_b_8_phase1_the_world_swap_yields_inside_the_setup() {
        let mut app = in_world_app();
        let world0 = app.world.name.clone();
        app.play_world = Some(std::path::PathBuf::from("nowhere-s1-b-8.wld"));
        let (screen, _m_h) = app.frame_shared_setup(1.0 / 60.0);
        assert!(
            app.play_world.is_none(),
            "the pending world is taken at the frame boundary"
        );
        let hint = app.front_hint.as_deref().unwrap_or_default();
        assert!(
            hint.starts_with("world load failed"),
            "the Err arm keeps the menu with its front_hint ({hint})"
        );
        assert_eq!(
            app.world.name, world0,
            "a failed load keeps the current world (Main.LoadWorld's failure)"
        );
        assert_eq!(
            screen,
            Vec2::new(1600.0, 900.0),
            "the frame still draws at the fallback after the failed swap"
        );
    }

    /// S1-B-8 DW-1.4 — the Phase-3 re-borrow contract, pinned: the three
    /// extracted fns are `&mut self` re-borrows with the documented param sets,
    /// so a param-set rewrite of the frame head (the shape-A spike the
    /// discovery rejected) fails this test instead of compiling. The sequence
    /// below also drives the three sequential re-borrows in the orchestrator's
    /// own order — the shape the draw phases of Phase 3 follow.
    #[test]
    fn s1_b_8_phase1_the_re_borrow_strategy_is_the_frame_contract() {
        // The signatures as function items: a coercion failure is the pin. The
        // head takes the update clock's accepted step, not the wall stamp.
        let _head: fn(&mut App, f32) -> (f32, f32) = App::frame_head;
        let _setup: fn(&mut App, f32) -> (Vec2, f32) = App::frame_shared_setup;
        let _pause: fn(&mut App) -> bool = App::frame_focus_pause;
        // The orchestrator's head, driven straight: one accepted step, then the
        // three sequential `&mut self` re-borrows (each borrow ends at its call).
        let mut app = in_world_app();
        let frames0 = app.frame_count;
        let anim0 = app.anim_time;
        let (dt, anim_time) = app.frame_head(super::TARGET_FRAME_TIME);
        let (screen, m_h) = app.frame_shared_setup(dt);
        let focus_paused = app.frame_focus_pause();
        // The behavioural half (a13-frame-03-4 — the old `dt > 0`/`m_h >= 0`
        // asserts were tautologies): the head really ran its per-frame work.
        assert_eq!(
            dt,
            super::TARGET_FRAME_TIME,
            "the head echoes the accepted fixed step"
        );
        assert_eq!(app.frame_count, frames0 + 1, "one head run per accepted tick");
        assert!(
            (app.anim_time - (anim0 + dt)).abs() < 1e-6,
            "the animation clock advanced by exactly dt"
        );
        assert_eq!(
            anim_time, app.anim_time,
            "the yield is the post-step animation clock"
        );
        assert_eq!(screen, Vec2::new(1600.0, 900.0), "the setup yielded the fallback");
        assert_eq!(m_h, 0.0, "no live minimap -> Main.mH = 0 (Main.cs:47000)");
        assert!(
            !focus_paused,
            "a focused window is not focus-paused (Main.cs:17400-17413)"
        );
    }

    /// S1-B-8 DW-1.3 (behavioural) — the head's capture gate freezes every read
    /// behind `Main.cs:17161-17165` while the always-run `:17117`
    /// `cursorItemIconReversed` clear still fires: a capturing frame moves no
    /// animation clock, no step-key snapshot, no `UpdateMainMouse` pair and no
    /// team cooldown.
    #[test]
    fn s1_b_8_phase1_the_head_reads_freeze_behind_the_capture_gate() {
        let mut app = in_world_app();
        let settings = crate::capture::CaptureSettings {
            area: crate::capture::CaptureRect::new(0, 0, 300, 300),
            ..Default::default()
        };
        app.capture.capture(settings).unwrap();
        assert!(app.capture.is_capturing());
        app.cursor_item_icon_reversed = true;
        app.team_cooldown = 5;
        app.mouse_pos = Vec2::new(200.0, 100.0);
        app.mouse_tick_prev = Vec2::new(10.0, 10.0);
        let anim0 = app.anim_time;
        let was0 = app.step_input_was;
        let delta0 = app.mouse_tick_delta;
        app.keys.insert(KeyCode::End);
        app.frame_head(super::TARGET_FRAME_TIME);
        assert!(
            !app.cursor_item_icon_reversed,
            "the always-run :17117 clear fires while capturing"
        );
        assert_eq!(app.anim_time, anim0, "the animation clock is frozen");
        assert_eq!(
            app.mouse_tick_prev,
            Vec2::new(10.0, 10.0),
            "no UpdateMainMouse shift"
        );
        assert_eq!(app.mouse_tick_delta, delta0, "the tick delta is frozen");
        assert_eq!(app.step_input_was, was0, "no step-key snapshot shift");
        assert_eq!(app.team_cooldown, 5, "the team cooldown is frozen");
    }

    /// S1-B-8 phase 2 (behavioural) — each named phase of the in-world branch
    /// runs exactly once per frame: the trace is the single
    /// `Main.DoUpdateInWorld` walk (`Main.cs:18024-18102`), not a per-phase
    /// fan-out — and a front-end frame runs none of them.
    #[test]
    fn s1_b_8_phase2_the_world_branch_calls_the_named_phase_fns() {
        let mut app = in_world_app();
        app.frame();
        let trace = phase_trace::take();
        assert_eq!(
            trace.len(),
            WORLD_PHASES.len(),
            "one phase record per named phase, no doubles"
        );
        for name in WORLD_PHASES {
            assert_eq!(
                trace.iter().filter(|n| **n == name).count(),
                1,
                "the phase `{name}` runs exactly once per in-world frame"
            );
        }
        app.front = Some(FrontScreen::CharSelect);
        app.frame();
        assert_eq!(
            phase_trace::take(),
            [
                "animate_backgrounds",
                "gfx_quality",
                "reforge_cooldown",
                "event_skies",
                "waterfalls",
                "animate_tiles",
                "animate_item_icons",
                // c1472: the DoDraw map block (`Main.cs:63522-63529`, `:63566`)
                // runs on a front-end frame too.
                "map",
            ],
            "a front-end frame runs the pre-menu work + the DoDraw map block, never the world branch (Main.cs:17327-17426)"
        );
    }

    /// S1-B-8 phase 2 (behavioural) — the pause and step gates wrap exactly the
    /// phases they wrapped before the split: a stepper-blocked frame keeps the
    /// pre-gate Animate cluster, the weather cluster, the map and the chat tail
    /// live while every step-gated entity/net phase stays frozen.
    #[test]
    fn s1_b_8_phase2_the_pause_and_step_gates_wrap_the_step_phases() {
        let mut app = in_world_app();
        app.stepper.toggle_paused(app.game_update_count);
        app.frame();
        let blocked = phase_trace::take();
        for live in [
            "animate_backgrounds",
            "event_skies",
            "waterfalls",
            "animate_tiles",
            "windy_day",
            "ambience",
            "rain",
            "weather",
            "chat",
            "map",
        ] {
            assert!(
                blocked.contains(&live),
                "a stepper-blocked frame keeps `{live}` live (Main.cs:17553 sits after it)"
            );
        }
        for frozen in [
            "players",
            "editing",
            "npcs",
            "gores",
            "projectiles",
            "items",
            "dust",
            "floating_text",
            "time",
            "wiring",
            "tile_entities",
            "lunar_apocalypse",
            "liquids",
            "growth",
            "net",
            "scene_state",
        ] {
            assert!(
                !blocked.contains(&frozen),
                "`{frozen}` is inside the Main.cs:17553 step gate"
            );
        }
        // The positive control: the same rig unpaused runs the whole step body.
        let mut app = in_world_app();
        app.frame();
        let stepping = phase_trace::take();
        for step_only in ["players", "net", "scene_state"] {
            assert!(
                stepping.contains(&step_only),
                "an unpaused frame runs `{step_only}`"
            );
        }
    }

    /// S1-B-8 phase 2 / E6-7 (behavioural) — `Main.DoDraw_UpdateCameraPosition`
    /// walks ONCE per drawn frame (`Main.cs:64301`, called at `:63536`): one `draw_half_pre_snapshots`
    /// decays `camera_y` by exactly one 2-unit step, not two (the old duplicate
    /// call doubled the lerp/decay rate).
    #[test]
    fn s1_b_8_phase2_the_camera_at_draw_call_is_singular() {
        let mut app = in_world_app();
        app.follow_player = true;
        app.camera_state.camera_y = 6.0;
        app.draw_half_pre_snapshots(0.0);
        assert_eq!(
            app.camera_state.camera_y, 4.0,
            "one draw-time camera walk decays camera_y by exactly 2"
        );
    }

    /// S1-B-8 phase 3 (behavioural) — the draw half runs on every drawn frame,
    /// the front end included, but a front-screen frame does NOT mark
    /// `WorldUpdateStepper.DrawnThisUpdate`: C# DoDraw returns at the gameMenu
    /// arm (`Main.cs:63822-63835`) before the sole `DrawnThisUpdate = true`
    /// (`:64189`), while the pre-menu work still runs (`:17327-17425`).
    #[test]
    fn s1_b_8_phase3_the_draw_half_does_not_mark_a_front_end_frame() {
        let mut app = in_world_app();
        app.front = Some(FrontScreen::CharSelect);
        app.stepper.drawn_this_update = false;
        app.frame();
        assert!(
            !app.stepper.drawn_this_update,
            "gameMenu returns at Main.cs:63835 before DrawnThisUpdate = true (:64189)"
        );
        assert_eq!(
            phase_trace::take(),
            [
                "animate_backgrounds",
                "gfx_quality",
                "reforge_cooldown",
                "event_skies",
                "waterfalls",
                "animate_tiles",
                "animate_item_icons",
                // c1472: the DoDraw map block runs above the gameMenu return.
                "map",
            ],
            "the front-end frame runs the pre-menu work + the DoDraw map block (Main.cs:17327-17426, :63522-63566), never the world branch"
        );
    }

    /// S1-B-8 phase 3 (behavioural) — the orchestrator runs exactly one accepted
    /// step, one world branch and one `DoDraw` tail per `frame()`: the frame and
    /// game-update counters move by one and the draw mark is set.
    #[test]
    fn s1_b_8_phase3_the_orchestrator_runs_one_step_and_one_draw() {
        let mut app = in_world_app();
        let frames0 = app.frame_count;
        let updates0 = app.game_update_count;
        app.stepper.drawn_this_update = false;
        app.frame();
        assert_eq!(app.frame_count, frames0 + 1, "one frame head per frame()");
        assert_eq!(
            app.game_update_count,
            updates0 + 1,
            "one world step per frame()"
        );
        assert!(app.stepper.drawn_this_update, "one DoDraw tail per frame()");
        phase_trace::take(); // c1498: leave the thread-local trace clean
    }

    /// W4-f14 + c0121/a13-038 (behavioural) — `Main.AnimateTiles_CritterCages()`
    /// rides the `AnimateTiles` tail (`Main.cs:19583`), and `DoUpdate` runs
    /// `AnimateTiles()` at `:17425` BEFORE the `gameMenu` return
    /// (`:17441-17447`), so the animator advances behind a front-end screen too
    /// (the capture gate and the focus return `:17402-17413` are the only exits).
    #[test]
    fn w4_f14_the_cage_tick_rides_the_animate_tiles_tail() {
        let mut app = in_world_app();
        app.cages.critter_cage = true;
        let key0 = app.cages.anim_key();
        app.front = Some(FrontScreen::CharSelect);
        // A real 1/60 wall step, so the shared `tile_anim_step` accumulator
        // fires its per-tick closure on this front-screen frame.
        app.last_frame =
            std::time::Instant::now() - std::time::Duration::from_secs_f64(1.0 / 60.0);
        app.frame();
        let key1 = app.cages.anim_key();
        assert_ne!(
            key1,
            key0,
            "AnimateTiles (Main.cs:17425) runs before the gameMenu return (:17441-17447)"
        );
        app.front = None;
        // The front frame's draw clears the proximity flag (`TileDrawing.cs:474`).
        app.cages.critter_cage = true;
        // A real 1/60 wall step, so the shared `tile_anim_step` accumulator
        // fires its per-tick closure on this frame.
        app.last_frame =
            std::time::Instant::now() - std::time::Duration::from_secs_f64(1.0 / 60.0);
        app.frame();
        assert_ne!(
            app.cages.anim_key(),
            key1,
            "the in-world frame's AnimateTiles tail ticks the cage animator"
        );
        phase_trace::take(); // c1498: leave the thread-local trace clean
    }

    /// W4-f14 (behavioural) — the G6 `cage_anim` key input is the animator's
    /// `anim_key()`: stable while the tables stand still, changed the moment
    /// `AnimateTiles_CritterCages` steps a slot (`Main.cs:19583`). The draw's
    /// active-cage view gate is not observable headlessly, so it is no longer
    /// pinned by a source scan.
    #[test]
    fn w4_f14_the_cage_key_tracks_the_animator_state() {
        let mut app = in_world_app();
        let key0 = app.cages.anim_key();
        assert_eq!(app.cages.anim_key(), key0, "the key is stable without a tick");
        app.cages.critter_cage = true;
        app.cages
            .animate_critter_cages(&mut tr_core::UnifiedRandom::new(1));
        assert_ne!(
            app.cages.anim_key(),
            key0,
            "a cage tick changes the key the draw hashes"
        );
    }

    // ---- W4-g86 research/244 phase 1: the cursorItemIcon clears ------------
    // audit 4 c1407-c1414: BOTH clears run on EVERY accepted non-capturing
    // update — `Reversed` at the `DoUpdate` head (`Main.cs:17117`) and the
    // `MouseOversClear` quad at `:17310` (definition `:47742-47752`), which
    // sits BEFORE the focus return (`:17402-17413`) and the `gameMenu` return
    // (`:17441-17447`) — these witnesses pin both halves + the order.

    /// `Main.MouseOversClear` (`Main.cs:47742-47752`, called at `:17310`
    /// before the focus return `:17402-17413` and the `gameMenu` return
    /// `:17441-17447`): the FULL quad — enabled false, ID 0, Text "", Push 0
    /// — clears on every accepted update, while `Reversed` (NOT part of the
    /// quad, `:17117`) survives it. The `_mouseTextCache` pair
    /// (`:47744-47745`) and the sign pair (`:47750-47751`) have no port
    /// fields yet (research/244 §3.2).
    #[test]
    fn w4_g86_the_mouse_overs_clear_quad_runs_on_the_world_update() {
        let mut app = in_world_app();
        // Arm every field the quad clears + Reversed, which it must NOT.
        app.cursor_item_icon_enabled = true;
        app.cursor_item_icon_id = 6135;
        app.cursor_item_icon_text = "Chest".into();
        app.cursor_item_icon_push = 6;
        app.cursor_item_icon_reversed = true;
        app.frame();
        assert!(!app.cursor_item_icon_enabled, "enabled clears (:47746)");
        assert_eq!(app.cursor_item_icon_id, 0, "ID clears (:47747)");
        assert!(app.cursor_item_icon_text.is_empty(), "Text clears (:47748)");
        assert_eq!(app.cursor_item_icon_push, 0, "Push clears (:47749)");
        // `frame_head` runs FIRST (:17117 clears Reversed every frame), so
        // after a whole frame Reversed is false too — but through its OWN
        // clear, not the quad's. The next witness pins the split.
        assert!(!app.cursor_item_icon_reversed, "the frame head cleared it");
        phase_trace::take();
    }

    /// `Main.cs:17117` vs `:17310` (`:47742-47752`): the `DoUpdate` head's
    /// `Reversed` clear runs every frame including menus, and `MouseOversClear`
    /// sits BEFORE the focus return (`:17402-17413`) and the `gameMenu` return
    /// (`:17441-17447`), so a menu/front frame clears the quad too (audit 4
    /// c1407-c1414 — the old world-branch placement was the deviation).
    #[test]
    fn w4_g86_reversed_clears_every_frame_the_quad_only_in_world() {
        let mut app = in_world_app();
        app.menu = Some(crate::menu::Menu::new(app.settings.clone(), "flow".into()));
        app.cursor_item_icon_enabled = true;
        app.cursor_item_icon_id = 1293;
        app.cursor_item_icon_text = "kept".into();
        app.cursor_item_icon_push = 10;
        app.cursor_item_icon_reversed = true;
        app.frame();
        assert!(!app.cursor_item_icon_reversed, ":17117 runs under menus");
        assert!(!app.cursor_item_icon_enabled, ":17310 -> :47746 under menus too");
        assert_eq!(app.cursor_item_icon_id, 0, ":47747");
        assert_eq!(app.cursor_item_icon_text, "", ":47748");
        assert_eq!(app.cursor_item_icon_push, 0, ":47749");
        phase_trace::take();
    }

    // ---- AUDIT 3 F203: c0110/c0111/c0112/c0115/c0116/c0117/c0119/c0120 ----

    /// c0110/a13-109 — `Main.cs:64177`: the stack-split reset test keeps the
    /// split armed only while `PlayerInput.Triggers.Current.Grapple` holds;
    /// the port's Grapple is the live `Action::Hook` binding (default `E`,
    /// `input_map.rs:174`), never a hardcoded `KeyG`.
    #[test]
    fn c0110_decay_stack_split_keeps_only_the_bound_hook_key() {
        let mut app = in_world_app();
        app.settings.keybinds[crate::input_map::Action::Hook.index()] = "E".into();
        app.apply_settings();
        app.mine_down = false;
        app.place_down = false;
        app.quick_craft_stack_split = true;
        app.stack_split = 5;
        app.keys.insert(KeyCode::KeyG);
        app.decay_stack_split();
        assert_eq!(
            app.stack_split, 0,
            "KeyG is not the Hook trigger (default E, Main.cs:64177)"
        );
        assert!(!app.quick_craft_stack_split, "the split's zero clears the carry");
        app.quick_craft_stack_split = true;
        app.stack_split = 5;
        app.keys.clear();
        app.keys.insert(KeyCode::KeyE);
        app.decay_stack_split();
        assert_eq!(
            app.stack_split, 4,
            "the bound Hook key keeps the split armed (one tick comes off)"
        );
        assert!(
            app.quick_craft_stack_split,
            "the carry survives while Grapple holds"
        );
        // c1367: Grapple is mouse-aware (`Triggers.Current.Grapple` joins
        // `MouseKeys`): Hook bound to Mouse3 (Middle, not mine/place) keeps the
        // split armed off the tracked mouse button (`input_map::is_bound_hold`).
        app.settings.keybinds[crate::input_map::Action::Hook.index()] = "Mouse3".into();
        app.apply_settings();
        app.keys.clear();
        app.quick_craft_stack_split = true;
        app.stack_split = 5;
        app.mouse_middle_held = true;
        app.decay_stack_split();
        assert_eq!(
            app.stack_split, 4,
            "a mouse-bound Hook trigger keeps the split armed (Main.cs:64177)"
        );
        assert!(
            app.quick_craft_stack_split,
            "the carry survives while the mouse-bound Grapple holds"
        );
    }

    /// c1371 — `ItemSlot.UpdateInterface`'s pulse loop (`ItemSlot.cs:517-524`)
    /// clears a blocked-slot pulse when the slot's live item is air: the
    /// frame head threads the live `(context, slot)` → `Item.IsAir` predicate.
    #[test]
    fn c1371_the_blocked_pulse_clears_when_the_live_slot_is_air() {
        let mut app = in_world_app();
        app.inventory[3] = crate::item::ItemSlot {
            kind: 1,
            count: 5,
            ..crate::item::EMPTY_SLOT
        };
        app.slot_glow.add_blocked_pulse_with_air(0, 3, false);
        app.frame_head(super::TARGET_FRAME_TIME);
        assert!(
            app.slot_glow.blocked_pulse(0, 3).is_some(),
            "an occupied slot keeps its pulse"
        );
        app.inventory[3] = crate::item::EMPTY_SLOT;
        app.frame_head(super::TARGET_FRAME_TIME);
        assert!(
            app.slot_glow.blocked_pulse(0, 3).is_none(),
            "IsAir clears the pulse before the 40-tick timer"
        );
    }

    /// c0113/a13-110 — `Main.DoUpdate_AutoSave`'s third arm stops the
    /// wall-clock stopwatch without resetting it (`Main.cs:20047-20050`), so
    /// the elapsed time survives an Autosave-off stretch and the clock resumes
    /// from it.
    #[test]
    fn c0113_autosave_stops_without_resetting_elapsed() {
        let mut app = in_world_app();
        app.settings.auto_save = false;
        app.net = crate::app::NetRole::Off;
        app.autosave_elapsed = std::time::Duration::from_secs(123);
        app.autosave_start = None;
        app.frame();
        assert_eq!(
            app.autosave_elapsed,
            std::time::Duration::from_secs(123),
            "the stopped stopwatch keeps its elapsed time (Main.cs:20047-20050)"
        );
        app.settings.auto_save = true;
        app.shot_path = Some(std::path::PathBuf::from("c0113-witness.png"));
        app.frame();
        assert!(
            app.autosave_start.is_some() && app.autosave_elapsed_ms() >= 123_000,
            "the restarted clock resumes from the preserved elapsed ({})",
            app.autosave_elapsed_ms()
        );
        phase_trace::take();
    }

    /// c0114/a13-106 — the Settings button's hover cue rides the single-voice
    /// `play_menu` slot (`Main.cs:46827` `PlaySound(12)`, case 12
    /// `LegacySoundPlayer.cs:771-781`), not the raw `Audio::play` voice.
    #[test]
    /// c0114/a13-106 — the Settings button's hover cue rides the single-voice
    /// `play_menu` slot (`Main.cs:46827` `PlaySound(12)`, case 12
    /// `LegacySoundPlayer.cs:771-781`), not the raw `Audio::play` voice.
    /// Driven at runtime through `frame_draw_side_state`: the cue counts once
    /// on the hover-enter edge, the latch holds it silent, and case 12's
    /// `AllowInputProcessing` gate (`quiet_ambient_sounds`, AUDIT-3 c0455)
    /// refuses the `Menu_Tick` play — an outcome only the menu pool gives
    /// (raw `play()` would count while unfocused).
    #[test]
    fn c0114_settings_button_cue_uses_the_single_voice_menu_pool() {
        let mut app = in_world_app();
        app.inventory_open = true;
        app.window_focused = true;
        app.mouse_pos = Vec2::new(0.0, 0.0);
        app.frame_draw_side_state();
        assert!(
            !app.ingame_options.button_mouse_over,
            "the pointer starts off the button"
        );
        let layout = app.ingame_options.button_layout;
        // The hit box is `posY - h/2 < y < posY + h/2 - 10` (`:45589`): the
        // midpoint `posY - 5` sits inside it for any label height above 10 px.
        let on_button = Vec2::new(layout.pos[0], layout.pos[1] - 5.0);
        assert!(layout.hit(on_button), "the probe point sits inside the hit box");
        // Focused (`quiet_ambient_sounds = false`): the hover-enter edge plays
        // one `Menu_Tick` through the single-voice pool.
        let before = app.audio.played_count();
        app.mouse_pos = on_button;
        app.frame_draw_side_state();
        assert!(app.ingame_options.button_mouse_over, "the hover latched");
        assert_eq!(
            app.audio.played_count(),
            before + 1,
            "one Menu_Tick on the hover-enter edge (`Main.cs:46827`)"
        );
        // The latch holds: no repeat cue while the pointer stays on the button.
        app.frame_draw_side_state();
        assert_eq!(app.audio.played_count(), before + 1, "the latch holds");
        // The listener `frame_shared_setup` writes for an unfocused window
        // (`quiet_ambient_sounds: !window_focused`): case 12's
        // `AllowInputProcessing` gate (`LegacySoundPlayer.cs:771`) refuses the
        // tick, while raw `play()` would still have counted the cue.
        app.audio.set_listener(crate::sound::Listener {
            camera_center: (app.camera.x, app.camera.y),
            sound_volume: app.settings.sound_volume,
            ambient_volume: app.settings.ambient_volume,
            quiet_ambient_sounds: true,
            game_menu: false,
            generating_or_loading: false,
            server: false,
        });
        app.mouse_pos = Vec2::new(0.0, 0.0);
        app.frame_draw_side_state();
        assert!(
            !app.ingame_options.button_mouse_over,
            "the pointer left the button"
        );
        app.mouse_pos = on_button;
        app.frame_draw_side_state();
        assert!(app.ingame_options.button_mouse_over, "the hover re-latched");
        assert_eq!(
            app.audio.played_count(),
            before + 1,
            "the Menu_Tick focus gate refuses the play (play_menu, not raw play)"
        );
    }

    /// c22557/c22559/c22564/c22565 — `Main.DrawInterface_29_SettingsButton`
    /// runs from `IngameOptions.Draw`'s tail every frame while the options
    /// window is open (`IngameOptions.cs:1458`, `Main.cs:46753`): the layout,
    /// scale and hover latch must refresh with the open-state position
    /// (`ingameOptionsWindow` skips the accessory-column push, `Main.cs:46730`).
    #[test]
    fn c22557_settings_button_refreshes_while_the_options_window_is_open() {
        let mut app = in_world_app();
        app.inventory_open = false;
        app.ingame_options.open = true;
        app.mouse_pos = Vec2::new(0.0, 0.0);
        let (sw, sh) = app.hud_screen_size();
        app.frame_draw_side_state();
        assert_eq!(
            app.ingame_options.button_layout.pos,
            [sw - 110.0, sh - 20.0],
            "open window: `pos = screen - (110, 20)` (`Main.cs:46721-46722`)"
        );
        assert!(!app.ingame_options.button_layout.pushed_to_side);
        // `Main.DrawSettingButton`'s `(double)scale > 0.8` guard (`Main.cs:46773-46783`):
        // 0.8f as a double is 0.8000000119 > 0.8, so the first resting frame
        // steps the f32 accumulation one step down and it settles at ~0.78.
        let resting = app.ingame_options.button_scale;
        assert!(
            (resting - 0.78).abs() < 0.001,
            "resting f32 accumulation settles one step below 0.8 (got {resting})"
        );
        // The hover latch animates the scale while the panel is up.
        let layout = app.ingame_options.button_layout;
        app.mouse_pos = Vec2::new(layout.pos[0], layout.pos[1] - 5.0);
        app.frame_draw_side_state();
        assert!(
            app.ingame_options.button_mouse_over,
            "the hover latch runs while the options window is open"
        );
        app.frame_draw_side_state();
        assert!(
            app.ingame_options.button_scale > resting,
            "the scale steps up while the options window is open"
        );
    }

    /// c1379 — `DrawInterface` aborts at layer 10 while
    /// `CaptureManager.Instance.Active` (`Main.cs:47418-47427`), so the later
    /// layers (26 `InReforgeMenu` clear, 27 `DrawInventory` reforge head,
    /// 29 SettingsButton, 38 MouseCarriedObject) never run.
    #[test]
    fn c1379_capture_interface_aborts_the_draw_side_layers() {
        let mut app = in_world_app();
        app.inventory_open = false;
        app.in_reforge_menu = true;
        app.capture.interface.active = true;
        app.frame_draw_side_state();
        assert!(
            app.in_reforge_menu,
            "layer-10 abort: layer 26 must not clear InReforgeMenu"
        );
        app.capture.interface.active = false;
        app.frame_draw_side_state();
        assert!(
            !app.in_reforge_menu,
            "layer 26 clears InReforgeMenu once the capture interface is closed"
        );
    }

    /// c1380/c1381 — layer 11 (`IngameOptions`, `Main.cs:47393-47406`) returns
    /// false while the options window is open, so layers 26/27/38 (and 29's own
    /// later pass) never run; `IngameOptions.Draw`'s tail calls the Settings
    /// button itself (`IngameOptions.cs:1458`). Layer 26 also precedes layer 27
    /// (`Main.cs:45998-46006`), so the reforge head never steps with the
    /// inventory closed (`Main.cs:46869-46877`).
    #[test]
    fn c1380_options_window_aborts_the_later_draw_side_layers() {
        let mut app = in_world_app();
        app.inventory_open = false;
        app.ingame_options.open = true;
        app.in_reforge_menu = true;
        app.equip_page = 2;
        app.frame_draw_side_state();
        assert!(
            app.in_reforge_menu,
            "layer-11 abort: layer 26 must not clear InReforgeMenu under the options window"
        );
        assert_eq!(
            app.equip_page, 2,
            "layer-11 abort: layer 27's closed arm must not zero EquipPage"
        );
        app.ingame_options.open = false;
        app.frame_draw_side_state();
        assert!(!app.in_reforge_menu, "layer 26 clears once the options close");
        assert_eq!(app.equip_page, 0, "layer 27's closed arm zeroes EquipPage");

        // c1381 — the layer-26 clear runs before the layer-27 reforge head, so
        // the head never touches the scale/cooldown step with the inventory
        // closed (the old order ran `update_reforge_menu` first, zeroing
        // `reforgeCooldown`).
        let mut app = in_world_app();
        app.inventory_open = false;
        app.in_reforge_menu = true;
        app.reforge_cooldown = 7;
        app.frame_draw_side_state();
        assert!(!app.in_reforge_menu, "layer 26 cleared the reforge menu");
        assert_eq!(
            app.reforge_cooldown, 7,
            "the closed inventory never reaches the layer-27 reforge head"
        );
    }

    /// c0111/a13-108 — the `SetZoom_MouseInWorld` basis uses the zoom the
    /// LAST draw applied (`Main.cs:63704`, `SpriteViewMatrix.cs:149`), not
    /// the zoom this update's view-zoom key step just produced: pressing `-`
    /// moves `self.zoom` to 1.98, but the tick delta still scales by the
    /// previous draw's 2.0.
    #[test]
    fn c0111_mouse_tick_basis_uses_the_previous_draws_zoom() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.zoom = 2.0;
        app.mouse_pos = Vec2::new(900.0, 500.0);
        app.mouse_tick_prev = Vec2::new(100.0, 50.0);
        app.keys.insert(KeyCode::Minus);
        app.frame_head(super::TARGET_FRAME_TIME);
        assert!((app.zoom - 1.98).abs() < 1e-5, "the zoom key stepped this frame");
        assert_eq!(
            app.mouse_tick_delta,
            Vec2::new(400.0, 225.0),
            "the basis is the previous draw's RenderZoom 2.0, not this tick's 1.98"
        );
    }

    /// c0120/a13-059 + c0111/a13-108 — `SetZoom_MouseInWorld`
    /// (`PlayerInput.cs:2572-2575`) `(int)`-truncates both zoom-scaled
    /// coordinates before `Projectile.cs:68564` subtracts them, and the
    /// divisor is the 1/128-snapped `RenderZoom` (`SpriteViewMatrix.cs:149`):
    /// zoom 1.503 snaps to 1.5. The headless frame's screen is the draw's
    /// 1600x900 fallback (`frame_screen`), centre (800, 450): the 11 px
    /// motion truncates to (8, 8), not the un-truncated (7.33, 7.33).
    #[test]
    fn c0120_mouse_tick_delta_truncates_the_zoomed_ints() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.zoom = 1.503;
        app.mouse_pos = Vec2::new(101.0, 51.0);
        app.mouse_tick_prev = Vec2::new(90.0, 40.0);
        app.frame_head(super::TARGET_FRAME_TIME);
        assert_eq!(
            app.mouse_tick_delta,
            Vec2::new(8.0, 8.0),
            "truncated zoomed ints differenced (PlayerInput.cs:2572-2575, Projectile.cs:68564)"
        );
    }

    /// c0111/a13-108 — `DoDraw`'s `PlayerInput.UpdateMainMouse`
    /// (`Main.cs:63411`) refreshes `lastMouse` on every drawn frame, the
    /// focus-paused and capture frames included: a frozen update leaves the
    /// tick pair alone, then the shared setup snaps `mouse_tick_prev` to the
    /// live pointer so the next update's delta spans one frame.
    #[test]
    fn c0111_mouse_tick_prev_refreshes_on_frozen_frames() {
        let mut app = in_world_app();
        app.window_focused = false;
        app.mouse_pos = Vec2::new(300.0, 200.0);
        app.mouse_tick_prev = Vec2::new(10.0, 10.0);
        app.frame_head(super::TARGET_FRAME_TIME);
        assert_eq!(
            app.mouse_tick_prev,
            Vec2::new(10.0, 10.0),
            "the focus-paused update skips the tick pair"
        );
        app.frame_shared_setup(super::TARGET_FRAME_TIME);
        assert_eq!(
            app.mouse_tick_prev,
            Vec2::new(300.0, 200.0),
            "the drawn-frame UpdateMainMouse refresh (Main.cs:63411)"
        );
    }

    /// c0112/a13-107 — the capture gate (`Main.cs:17161-17165`) returns
    /// before `UpdateUIStates` (`:17314`) and its hover pass: a capturing
    /// frame does not re-test the front hover (no `Menu_Tick` edge), while a
    /// normal frame does.
    #[test]
    fn c0112_capture_freezes_the_front_hover_tick() {
        let mut app = in_world_app();
        app.front = Some(FrontScreen::CharSelect);
        let settings = crate::capture::CaptureSettings {
            area: crate::capture::CaptureRect::new(0, 0, 300, 300),
            ..Default::default()
        };
        app.capture.capture(settings).unwrap();
        app.front_hover_hit = Some(0xDEAD_BEEF);
        app.frame_head(super::TARGET_FRAME_TIME);
        assert_eq!(
            app.front_hover_hit,
            Some(0xDEAD_BEEF),
            "a capturing frame skips the hover pass"
        );
        let mut app = in_world_app();
        app.front = Some(FrontScreen::CharSelect);
        app.front_hover_hit = Some(0xDEAD_BEEF);
        app.frame_head(super::TARGET_FRAME_TIME);
        assert_ne!(
            app.front_hover_hit,
            Some(0xDEAD_BEEF),
            "a normal frame re-tests the front hover"
        );
    }

    /// c0115/a13-111 — `Main.cs:17476` clears `gamePaused = false` on the
    /// refocus frame before `Main.Ambience()` (`:17508`), so the first frame
    /// after a focus pause still ticks the ambience cadence (the port's
    /// stored `game_paused` was stale at the shared setup).
    #[test]
    fn c0115_ambience_runs_on_the_first_refocus_frame() {
        let mut app = in_world_app();
        app.frame();
        app.window_focused = false;
        app.frame();
        assert!(app.game_paused, "the unfocused frame latched the pause");
        app.window_focused = true;
        app.ambient_counter = 14.0;
        app.frame();
        assert!(!app.game_paused, "the world pause gate cleared gamePaused");
        assert_eq!(
            app.ambient_counter, 0.0,
            "Ambience advanced and wrapped on the refocus frame (Main.cs:17476 -> :17508)"
        );
        phase_trace::take();
    }

    /// c0116/a13-040 + c0119/a13-058 — `DoUpdate_AnimateBackgrounds`
    /// (`Main.cs:17327`), the gfx-quality budgets (`:17329-17388`) and
    /// `reforgeCooldown--` (`:17396-17399`) run above the focus return
    /// (`:17402-17413`) and the `gameMenu` return (`:17441-17447`): a focused
    /// menu frame still ticks them; the capture gate (`:17161-17165`) freezes
    /// them.
    #[test]
    fn c0116_c0119_pre_return_work_runs_on_menu_frames_but_not_capture() {
        let mut app = in_world_app();
        app.menu = Some(crate::menu::Menu::new(app.settings.clone(), "flow".into()));
        app.gfx_quality.render_phases = 8;
        app.reforge_cooldown = 5;
        phase_trace::take();
        app.frame();
        assert_eq!(
            phase_trace::take(),
            [
                "animate_backgrounds",
                "gfx_quality",
                "reforge_cooldown",
                "event_skies",
                "waterfalls",
                "animate_tiles",
                "animate_item_icons",
                // c1472: the DoDraw map block (`Main.cs:63522-63529`, `:63566`)
                // runs on a menu frame too.
                "map",
            ],
            "the menu frame runs the pre-return and pre-menu work + the DoDraw map block (Main.cs:17327-17426, :63522-63566)"
        );
        assert_eq!(app.gfx_quality.render_phases, 4, "gfx budgets applied (quality 1.0)");
        assert_eq!(app.gfx_quality.gore_time, 600, "Gore.goreTime (Main.cs:17350)");
        assert_eq!(app.reforge_cooldown, 4, "reforgeCooldown-- (Main.cs:17396-17399)");

        let mut app = in_world_app();
        let settings = crate::capture::CaptureSettings {
            area: crate::capture::CaptureRect::new(0, 0, 300, 300),
            ..Default::default()
        };
        app.capture.capture(settings).unwrap();
        app.reforge_cooldown = 5;
        phase_trace::take();
        app.frame();
        assert_eq!(
            phase_trace::take(),
            ["map"],
            "a capturing frame runs no update phase (Main.cs:17161-17165); only the DoDraw map block emits (c1472)"
        );
        assert_eq!(app.reforge_cooldown, 5, "the capture gate froze the cooldown");
    }

    /// c0117/a13-039 — `Main.DoDraw` returns at `Main.cs:63886` on
    /// `mapFullscreen` before `WorldUpdateStepper.DrawnThisUpdate = true`
    /// (`:64189`), so the fullscreen-map frame keeps the step head's `false`
    /// (`:18027`); closing the map resumes the mark.
    #[test]
    fn c0117_fullscreen_map_frame_does_not_mark_drawn_this_update() {
        let mut app = in_world_app();
        app.settings.map_enabled = true;
        app.map = Some(crate::map::WorldMap::new(&app.world));
        app.map.as_mut().unwrap().set_open(true);
        app.stepper.drawn_this_update = false;
        app.frame();
        assert!(
            !app.stepper.drawn_this_update,
            "the fullscreen map returns before DrawnThisUpdate = true (Main.cs:63886 vs :64189)"
        );
        app.map.as_mut().unwrap().set_open(false);
        app.frame();
        assert!(
            app.stepper.drawn_this_update,
            "the normal draw tail marks DrawnThisUpdate"
        );
        phase_trace::take();
    }

    // ---- AUDIT 3 F270: c0121, c0123, c0161 (F207 cross-file patch) ----

    /// c0123/a13-037 - the dust `DustRng` seam IS the C# `UnifiedRandom`
    /// (`UnifiedRandom.cs:121-142`): `tr_core::UnifiedRandom` implements the
    /// trait with the 56-int subtractive generator and its 31-bit `Sample()`,
    /// pinned here against the dotnet-oracle vectors
    /// (`tr-core/src/unified_random.rs`): a normal range, the empty range that
    /// still pays one `Sample()`, the two-draw `GetSampleForLargeRange` arm
    /// (`:111-119`) and `Next(maxValue)` (`:141`).
    #[test]
    fn fix_f270_c0123_dust_rng_seam_is_the_unified_random_golden_stream() {
        use tr_core::particles::DustRng;
        use tr_core::UnifiedRandom;
        // Seed 42 oracle (tr-core/src/unified_random.rs golden_next_range):
        // Next(10, 20) -> 16, 11, ...
        let mut r = UnifiedRandom::new(42);
        assert_eq!(DustRng::next_range(&mut r, 10, 20), 16);
        assert_eq!(DustRng::next_range(&mut r, 10, 20), 11);
        // min == max: C# still draws `Sample() * 0 + min` (`:130`), so the next
        // raw draw is the SECOND InternalSample value (302596119).
        let mut r = UnifiedRandom::new(42);
        assert_eq!(DustRng::next_range(&mut r, 5, 5), 5);
        assert_eq!(r.next(), 302596119, "the empty range paid one Sample() draw");
        // A span wider than i32::MAX takes the large-range arm (`:132`): two
        // InternalSample draws per call (golden_next_large_range).
        let mut r = UnifiedRandom::new(42);
        assert_eq!(DustRng::next_range(&mut r, i32::MIN, i32::MAX), 1434747709);
        assert_eq!(DustRng::next_range(&mut r, i32::MIN, i32::MAX), -269548476);
        // Next(100) (`:141`) and NextFloat = (float)NextDouble (`Utils.cs:1227`).
        let mut r = UnifiedRandom::new(42);
        assert_eq!(DustRng::next_max(&mut r, 100), 66);
        assert_eq!(DustRng::next_max(&mut r, 100), 14);
        let mut r = UnifiedRandom::new(42);
        assert_eq!(DustRng::next_float(&mut r).to_bits(), 0x3f2b0906);
    }

    #[test]
    #[should_panic(expected = "minValue must be less than maxValue")]
    fn fix_f270_c0123_next_range_rejects_min_above_max() {
        use tr_core::particles::DustRng;
        use tr_core::UnifiedRandom;
        let mut rng = UnifiedRandom::new(1);
        let _ = DustRng::next_range(&mut rng, 10, 9);
    }

    #[test]
    #[should_panic(expected = "maxValue must be positive.")]
    fn fix_f270_c0123_next_max_rejects_negative_max() {
        use tr_core::particles::DustRng;
        use tr_core::UnifiedRandom;
        let mut rng = UnifiedRandom::new(1);
        let _ = DustRng::next_max(&mut rng, -1);
    }

    /// c0161/a13-237 (F207 cross-file patch) - `Main.UpdateAudio()`
    /// (`Main.cs:17319`) runs above the focus return (`:17402-17413`), so a
    /// focus-paused frame still updates the music (and pays the ladder's
    /// `Main.rand` draws) BEFORE `AnimateBackgrounds` (`:17327`).
    #[test]
    fn fix_f270_c0161_focus_paused_frame_runs_the_music_ladder() {
        let mut app = in_world_app();
        app.window_focused = false;
        assert_eq!(app.music.cur_music, 0, "the boot state is silent");
        phase_trace::take(); // drain any earlier trace so this frame is isolated
        app.frame();
        assert!(
            app.game_paused,
            "the unfocused window latched the focus pause (Main.cs:17410)"
        );
        assert_ne!(
            app.music.cur_music, 0,
            "UpdateAudio ran on the focus-paused frame (Main.cs:17319 < :17402-17413)"
        );
        // The runtime phase trace of the focus-paused pre-return block
        // (Main.cs:17327-17399): AnimateBackgrounds leads, then the gfx budgets
        // and the reforge cooldown, like the focused menu/front frames.
        let trace = phase_trace::take();
        assert_eq!(
            trace.first().copied(),
            Some("animate_backgrounds"),
            "AnimateBackgrounds leads the focus-paused pre-return trace (Main.cs:17327)"
        );
        assert!(
            trace.contains(&"gfx_quality") && trace.contains(&"reforge_cooldown"),
            "the gfx budgets and reforgeCooldown-- ride the same pre-return block \
             (Main.cs:17329-17399): {trace:?}"
        );
    }

    /// c0121/a13-038 - under `gameMenu` C# `DoUpdate` runs the pre-menu
    /// cluster (`SkyManager.Update` `Main.cs:17414`, `DoUpdate_AnimateWaterfalls`
    /// `:17423`, `AnimateTiles` `:17425`, `DoUpdate_AnimateItemIcons` `:17426`)
    /// above the `gameMenu` return
    /// (`:17441-17447`), while the focus return (`:17402-17413`) and the capture
    /// gate (`:17161-17165`) precede it.
    #[test]
    fn fix_f270_c0121_front_frames_run_the_pre_menu_animate_cluster() {
        // Focused front screen: the cluster runs in C# order after the
        // pre-return work.
        let mut app = in_world_app();
        app.front = Some(FrontScreen::CharSelect);
        app.frame();
        assert_eq!(
            phase_trace::take(),
            [
                "animate_backgrounds",
                "gfx_quality",
                "reforge_cooldown",
                "event_skies",
                "waterfalls",
                "animate_tiles",
                "animate_item_icons",
                // c1472: the DoDraw map block (`Main.cs:63522-63529`, `:63566`)
                // runs on every front frame too.
                "map",
            ],
            "SkyManager.Update/waterfalls/AnimateTiles/AnimateItemIcons run before the gameMenu return + the DoDraw map block"
        );
        // Focus-paused front frame: the focus arm returns at :17412 BEFORE
        // SkyManager (`:17414`), so only the pre-return work + the DoDraw map
        // block run.
        let mut app = in_world_app();
        app.front = Some(FrontScreen::CharSelect);
        app.window_focused = false;
        app.frame();
        assert_eq!(
            phase_trace::take(),
            ["animate_backgrounds", "gfx_quality", "reforge_cooldown", "map"],
            "the focus return (:17402-17413) precedes SkyManager/AnimateTiles; DoDraw still runs"
        );
        // Capture gate: returns at :17161-17165 before everything on the
        // Update side; DoDraw still runs its map block.
        let mut app = in_world_app();
        app.front = Some(FrontScreen::CharSelect);
        let settings = crate::capture::CaptureSettings {
            area: crate::capture::CaptureRect::new(0, 0, 300, 300),
            ..Default::default()
        };
        app.capture.capture(settings).unwrap();
        app.frame();
        assert_eq!(
            phase_trace::take(),
            ["map"],
            "the capture gate precedes the pre-menu cluster; only the DoDraw map block emits"
        );
    }

    /// A09-0008 — `LegacySoundPlayer.cs:386-389`, `Main.cs:53415`: the
    /// `netMode == 2` guard belongs only to the dedicated server process; the
    /// Host & Play player is a netMode-1 client, so its listener must not be
    /// flagged `server` and positioned cues must reach `play_sound`.
    #[test]
    fn a09_0008_host_player_listener_is_not_the_dedicated_server() {
        assert!(
            !super::listener_is_server(true, true),
            "Host with its local player is the netMode-1 client"
        );
        assert!(
            super::listener_is_server(true, false),
            "a headless host (no local player) keeps the server guard"
        );
        assert!(!super::listener_is_server(false, true));
        assert!(!super::listener_is_server(false, false));
        let host_player = crate::sound::Listener {
            camera_center: (0.0, 0.0),
            sound_volume: 1.0,
            ambient_volume: 1.0,
            quiet_ambient_sounds: false,
            game_menu: false,
            generating_or_loading: false,
            server: super::listener_is_server(true, true),
        };
        assert!(
            crate::sound::play_sound(0, 8.0, 8.0, host_player, 1.0).is_some(),
            "the hosting player hears a positioned cue"
        );
        let headless = crate::sound::Listener {
            server: super::listener_is_server(true, false),
            ..host_player
        };
        assert!(
            crate::sound::play_sound(0, 8.0, 8.0, headless, 1.0).is_none(),
            "the headless netMode-2 host stays silent for positioned cues"
        );
    }

    /// A07-0017 — `Netplay.UpdateInMainThread` (`Main.cs:17170`) runs before
    /// `DoUpdate_AutoSave` (`:17220`) on every refresh after the capture gate
    /// (`:17161-17165`): frame() drains `poll_net` (and the accepted-tick
    /// `net_interp_tick`) ahead of `autosave_tick`, exactly once; the
    /// accumulator's sub-tick return arm no longer polls after the save.
    #[test]
    fn a07_0017_netplay_poll_precedes_autosave_in_frame() {
        let src = include_str!("frame.rs");
        let at = src.find("pub(crate) fn frame(&mut self)").expect("frame");
        let body = method_src(src, at);
        let gate = body
            .find("self.capture.is_capturing()")
            .expect("the head capture gate");
        let poll = body.find("self.poll_net();").expect("poll_net");
        let interp = body
            .find("self.net_interp_tick(dt);")
            .expect("net_interp_tick");
        let save = body.find("self.autosave_tick();").expect("autosave_tick");
        assert!(
            gate < poll && poll < save,
            "poll_net (Main.cs:17170) is gated by the capture gate and precedes autosave (:17220)"
        );
        assert!(
            poll < interp && interp < save,
            "net_interp_tick rides the accepted path ahead of the save"
        );
        assert_eq!(
            body.matches("self.poll_net();").count(),
            1,
            "the sub-tick return arm does not poll after the save (Netplay runs once, before autosave)"
        );
    }

    /// A07-0146 — the default `Subtle` + `improvedSubtleFrameSkip` path passes
    /// the real `gameTime.ElapsedGameTime` (`Main.cs:17279` gate skipped);
    /// FNA's `Game.MaxElapsedTime` (0.5 s) is the only clamp, so a hitch past
    /// 100 ms is no longer truncated to 0.1 s.
    #[test]
    fn a07_0146_default_step_keeps_the_real_elapsed_time_up_to_the_fna_clamp() {
        let mut app = in_world_app();
        // A 300 ms hitch: the old 0.1 s clamp would have yielded 0.1 s.
        app.last_frame = std::time::Instant::now() - std::time::Duration::from_millis(300);
        let anim0 = app.anim_time;
        app.frame();
        let dt = app.anim_time - anim0;
        assert!(
            dt > 0.25 && dt <= 0.5,
            "a 300 ms hitch advances dt by the real elapsed time, not 0.1 s ({dt})"
        );
        phase_trace::take();
        // A 2 s stall clamps at FNA's MaxElapsedTime (0.5 s).
        let mut app = in_world_app();
        app.last_frame = std::time::Instant::now() - std::time::Duration::from_secs(2);
        let anim0 = app.anim_time;
        app.frame();
        let dt = app.anim_time - anim0;
        assert!(
            dt > 0.45 && dt <= 0.5,
            "a long stall clamps at FNA's MaxElapsedTime = 0.5 s ({dt})"
        );
        phase_trace::take();
    }

    /// A07-0147 — `DoUpdate_AnimateItemIcons` (`Main.cs:17426`) runs before the
    /// `gameMenu` return (`:17441-17447`), so a menu/front frame ticks the item
    /// animation registry too; the focus return (`:17402-17413`) still
    /// precedes it.
    #[test]
    fn a07_0147_front_frame_ticks_the_item_animation_registry() {
        // Front screen (`!in_world_branch`, gameMenu): the phase trace carries
        // `animate_item_icons` between `animate_tiles` and the map block, and
        // the monotonic tick advances.
        let mut app = in_world_app();
        app.front = Some(FrontScreen::CharSelect);
        let t0 = crate::ui::slot::item_animation_tick();
        app.frame();
        let trace = phase_trace::take();
        assert!(
            crate::ui::slot::item_animation_tick() > t0,
            "a front frame ticks Main.itemAnimations (Main.cs:17426)"
        );
        let tiles = trace
            .iter()
            .position(|n| *n == "animate_tiles")
            .expect("animate_tiles on the front frame");
        assert_eq!(
            trace.get(tiles + 1).copied(),
            Some("animate_item_icons"),
            "DoUpdate_AnimateItemIcons follows AnimateTiles before the gameMenu return: {trace:?}"
        );
        assert_eq!(
            trace.iter().filter(|n| **n == "animate_item_icons").count(),
            1,
            "one animate_item_icons record per front frame: {trace:?}"
        );
        // Menu arm (`app.menu`): same pre-return cluster.
        let mut app = in_world_app();
        app.menu = Some(crate::menu::Menu::new(app.settings.clone(), "flow".into()));
        let t0 = crate::ui::slot::item_animation_tick();
        app.frame();
        assert!(
            crate::ui::slot::item_animation_tick() > t0,
            "a menu frame ticks Main.itemAnimations (Main.cs:17426)"
        );
        assert_eq!(
            phase_trace::take(),
            [
                "animate_backgrounds",
                "gfx_quality",
                "reforge_cooldown",
                "event_skies",
                "waterfalls",
                "animate_tiles",
                "animate_item_icons",
                "map",
            ],
            "the menu frame's pre-return cluster ends at DoUpdate_AnimateItemIcons before the DoDraw map block"
        );
        // Focus-paused front frame: the focus return (:17402-17413) sits
        // ahead of DoUpdate_AnimateItemIcons (:17426), so the phase stays off.
        let mut app = in_world_app();
        app.front = Some(FrontScreen::CharSelect);
        app.window_focused = false;
        app.frame();
        let trace = phase_trace::take();
        assert!(
            !trace.contains(&"animate_item_icons"),
            "a focus-paused frame never reaches DoUpdate_AnimateItemIcons: {trace:?}"
        );
    }
    /// C0175/C0176 — the frame orchestrator materializes the 65 global
    /// substitutions once per frame (post-update, before the draw half) through
    /// the digest cache; the frame head no longer repeats the pass.
    #[test]
    fn a5_c0175_global_substitutions_refresh_once_after_update() {
        let src = include_str!("frame.rs").replace("\r\n", "\n");
        // Built at run time so this test's own source does not count as a call.
        let materialize = ["refresh_global_substitutions", "("].concat();
        assert_eq!(
            src.matches(&materialize).count(),
            1,
            "only the digest cache calls the materializer"
        );
        let head = src.find("fn frame_head(").expect("frame_head");
        let head_end = src[head..]
            .find("fn autosave_elapsed_ms")
            .expect("autosave_elapsed_ms")
            + head;
        assert!(
            !src[head..head_end].contains("sync_global_substitutions"),
            "the frame head no longer runs the substitution pass"
        );
        let at = src.find("pub(crate) fn frame(&mut self)").expect("frame");
        let body = method_src(&src, at);
        assert_eq!(
            body.matches("sync_global_substitutions(self);").count(),
            2,
            "the banked-return arm and the post-update site each sync once"
        );
        let update = body
            .find("self.update_world_frame(dt, screen);")
            .expect("update");
        let post = body[update..]
            .find("sync_global_substitutions(self);")
            .expect("post-update sync")
            + update;
        let map = body.find("self.map_phase(dt);").expect("map");
        assert!(
            update < post && post < map,
            "post-update sync sits between update_world_frame and map_phase"
        );
        let cache = src
            .find("fn sync_global_substitutions(app: &App)")
            .expect("sync fn");
        let cache_end = src[cache..].find("impl App {").expect("impl App") + cache;
        let cache_body = &src[cache..cache_end];
        assert!(
            cache_body.contains("if *last == Some(digest)"),
            "cache skips unchanged digests"
        );
        assert!(cache_body.contains(&materialize));
        assert!(cache_body.contains("crate::lang::"));
    }

    /// C0176 — the digest tracks every producer input (world/player flags,
    /// keybinds, settings, the first live NPC per producer type, culture) and
    /// ignores unrelated state, so the table is rebuilt only on real changes.
    #[test]
    fn a5_c0176_substitution_digest_tracks_producer_inputs() {
        let mut app = in_world_app();
        let base = super::substitutions_digest(&app);
        assert_eq!(
            base,
            super::substitutions_digest(&app),
            "stable without changes"
        );
        app.anim_time += 1.0;
        app.camera.x += 32.0;
        assert_eq!(
            base,
            super::substitutions_digest(&app),
            "unrelated state is ignored"
        );

        app.world.name = "DigestWorld".into();
        let d = super::substitutions_digest(&app);
        assert_ne!(base, d, "world name");
        app.world.day_time = !app.world.day_time;
        let d2 = super::substitutions_digest(&app);
        assert_ne!(d, d2, "day flag");
        app.player_name = "DigestPlayer".into();
        let d3 = super::substitutions_digest(&app);
        assert_ne!(d2, d3, "player name");
        app.settings.favorite_key = "DigestKey".into();
        let d4 = super::substitutions_digest(&app);
        assert_ne!(d3, d4, "favorite key");
        let action = crate::input_map::Action::Inventory;
        let old_bind = app.settings.keybinds[action.index()].clone();
        app.settings.keybinds[action.index()] = "DigestBind".into();
        let d5 = super::substitutions_digest(&app);
        assert_ne!(d4, d5, "inventory keybind");
        app.settings.keybinds[action.index()] = old_bind;
        assert_eq!(
            d4,
            super::substitutions_digest(&app),
            "restored keybind restores the digest"
        );

        // First live NPC of a producer type (`first_npc_name`): adding a Guide
        // changes the digest, renaming it changes it again, killing it reverts.
        let idx = app.npcs.len();
        let mut guide = crate::npc::Npc::new(crate::npc::NpcKind::Guide, 100.0, 200.0, 1, 0.0);
        guide.hp = 100;
        guide.given_name = String::new();
        app.npcs.push(guide);
        let with_guide = super::substitutions_digest(&app);
        assert_ne!(d4, with_guide, "NPC presence");
        app.npcs[idx].given_name = "DigestGuide".into();
        let named = super::substitutions_digest(&app);
        assert_ne!(with_guide, named, "NPC given name");
        app.npcs[idx].hp = 0;
        assert_eq!(
            d4,
            super::substitutions_digest(&app),
            "dead NPC is ignored"
        );
    }
}

/// M1.4-BG-18 phase 2 harness: uploads `Images/Misc/noise` — the noise image every
/// M1 screen filter binds (`ScreenEffectInitializer.cs:30-40`) — for the post pass
/// bindings. Missing content returns None and `PostPipeline::apply_filter` binds
/// its checkerboard fallback instead (plan edge case).
pub(crate) fn load_noise_texture(gpu: &tr_render::Gpu) -> Option<wgpu::Texture> {
    load_noise_texture_at(gpu, "Images/Misc/noise.xnb")
}

/// As [`load_noise_texture`], for any content image path relative to `Content/`
/// (c32205: `Noir` binds `Images/NoirNoise.xnb`, `ScreenEffectInitializer.cs:29`).
pub(crate) fn load_noise_texture_at(gpu: &tr_render::Gpu, rel: &str) -> Option<wgpu::Texture> {
    let path = crate::assets::content_dir()?.join(rel);
    let img = tr_content::load_texture(&path).ok()?;
    let tex = gpu.device.create_texture_with_data(
        &gpu.queue,
        &wgpu::TextureDescriptor {
            label: Some("post-noise"),
            size: wgpu::Extent3d {
                width: img.width,
                height: img.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        &img.pixels,
    );
    Some(tex)
}

pub(crate) fn next_rand(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}
