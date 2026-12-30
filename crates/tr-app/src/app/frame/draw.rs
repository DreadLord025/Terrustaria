//! The draw region of the frame orchestrator — `Main.DoDraw`'s body
//! (S1-B-8 phase 3): the pre-draw state (the sky tint, the animators, the
//! light parameters, the zooms, the waterfall walk, the wind sway, the G6
//! `WorldFrameKey` and the atmosphere) and the marker-ordered passes (sky →
//! world → rain → wires → projectiles) plus the interface, the map, the
//! debug overlays, the post/filters and the present path. The `draw_phase`
//! markers stay at their exact sites so the S1-B-7 order pin keeps
//! detecting a reordering; the marker-level fn split is the follow-up
//! refinement.

use std::time::Instant;

use glam::Vec2;
use tr_core::TILE_PX;
use tr_core::lighting::{LightParams, LightStyle};

use crate::app::flow::{FrontDraw, FrontScreenBehaviours};
use crate::app::{App, WorldFrameKey};
use crate::assets;
use crate::craft;
use crate::item::{self};
use crate::map;
use crate::npc::{self, NpcKind};
use crate::render::bg::cave_parallax;
use crate::render::debug::{capture_frame, draw_debug};
use crate::render::entities::draw_player_map_icon;
use crate::render::sky::draw_sky;
use crate::render::tiles::draw_tiles;
use crate::render::tiles::TileDrawStats;
use crate::ui;
use crate::ui::text::{border_string, hud_text, hud_text_width};

use super::draw_phase;

/// c1443-c1445: move the `world`-range instances pushed since `start` into the
/// `fx` range, converting world coordinates to the `fx` range's screen-pixel
/// space (`screen = (world - cam) * zoom + screen * 0.5`, the `sprite.wgsl`
/// world transform; the `fx` range rides the identity `bind_ui` transform).
/// Used to composite the post-projectile entity tail (`Main.cs:63961-63983`)
/// and the foreground water (`:64005`) after `DrawProjectiles` (`:63956`) and
/// at their C# `DoDraw` positions — the world pass used to draw them under
/// every `fx` pass.
fn retag_world_range_to_fx(
    renderer: &mut tr_render::SpriteRenderer,
    start: usize,
    cam: Vec2,
    zoom: f32,
    screen: Vec2,
) {
    if renderer.world.len() <= start {
        return;
    }
    let half = screen * 0.5;
    let moved: Vec<_> = renderer.world.drain(start..).collect();
    renderer.fx.extend(moved.into_iter().map(|mut inst| {
        inst.pos = [
            (inst.pos[0] - cam.x) * zoom + half.x,
            (inst.pos[1] - cam.y) * zoom + half.y,
        ];
        inst.size = [inst.size[0] * zoom, inst.size[1] * zoom];
        inst
    }));
}

/// `Main.UpdateMenu`'s fast menu clock (`Main.cs:20243-20273`, the
/// `netMode == 0 && gameMenu` arm): one drawn menu frame advances the title
/// world's clock by `33.88235294117647` (day) / `30.857142857142858` (night)
/// instead of the normal 1-per-tick rate, wrapping at 54000/32400 and
/// stepping `Main.moonPhase` on each night→day wrap.
pub(super) const MENU_DAY_RATE: f64 = 33.88235294117647;
const MENU_NIGHT_RATE: f64 = 30.857142857142858;

/// The two `Main.menuBGChangedDay/Night` statics (`Main.cs:1973-1975`) plus the
/// one-shot boot clock seed (`Main.cs:1276`/`:1278`: `dayTime = true`,
/// `time = 13500`). The C# keeps these process-global; the port keeps them in
/// a thread-local because the live menu background outlives the parked legacy
/// `Menu` while a 888 screen is up.
struct MenuCycle {
    started: bool,
    changed_day: bool,
    changed_night: bool,
    /// `Main.lockMenuBGChange` (`Main.cs:1977`): set while a world is
    /// generating/loading, cleared on the title screen (`menuMode == 0`).
    /// The port generates on a worker job (`App.world_gen_job`), so the flag
    /// has a real producer here.
    locked: bool,
    /// `Main.seedMoonGoal` (`Main.cs:2421`, init 16200): the
    /// don't-starve drunk menu clock's target tick.
    seed_moon_goal: i32,
    /// `WorldGen.isGeneratingOrLoadingWorld` / `Main.menuMode == 0` as sampled
    /// by `menu_background_update` for the `lockMenuBGChange` gate.
    generating: bool,
    root_menu: bool,
}

impl Default for MenuCycle {
    fn default() -> Self {
        Self {
            started: false,
            changed_day: false,
            changed_night: false,
            locked: false,
            // `Main.cs:2421`: `private static int seedMoonGoal = 16200;`
            seed_moon_goal: 16200,
            generating: false,
            root_menu: false,
        }
    }
}

thread_local! {
    static MENU_CYCLE: std::cell::RefCell<MenuCycle> =
        std::cell::RefCell::new(MenuCycle::default());
    /// `Main.UpdateMenu` runs from `Main.Update` at the fixed 60 Hz cadence,
    /// not per drawn frame (`Main.cs:17443`). The fast clock and the
    /// remix-drunk `-20` camera crawl ride this accumulator so a 120/144 Hz
    /// display does not run them 2-2.4x fast. (`Main.DrawMenu`'s `+4`
    /// `MenuXMovement` is per DRAWN frame — `Main.cs:49577`/`:49586` — and
    /// stays outside it, a13-draw-01-2.)
    static MENU_STEP: std::cell::RefCell<crate::world_sim::step::FixedStepper> =
        std::cell::RefCell::new(crate::world_sim::step::FixedStepper::new(
            1.0 / 60.0,
            8,
        ));
    /// `Main.DoUpdate_AnimateCursorColors` / `DoUpdate_AnimateTileGlows` run
    /// from the fixed 60 Hz `Main.Update` (`Main.cs:17419-17420`), not per
    /// drawn frame — the four global oscillators (mouseTextColor, masterColor,
    /// demonTorch, martianLight) ride this accumulator so a 120/144 Hz display
    /// does not run them 2-2.4x fast (a13-draw-02-2; the `cursorAlpha`
    /// accumulator in `ui/cursor.rs` is the precedent).
    static GLOBAL_ANIM_STEP: std::cell::RefCell<crate::world_sim::step::FixedStepper> =
        std::cell::RefCell::new(crate::world_sim::step::FixedStepper::new(
            1.0 / 60.0,
            8,
        ));
}

/// `WorldGen.RandomizeBackgrounds`'s `setBG` write half: the C# interleaves
/// pure table expansions into the roll (`WorldGen.cs:7965-8011`); the port's
/// `bg_rolls::randomize_backgrounds` returns the style bytes and its caller
/// writes every slot.
fn apply_menu_background_styles(
    world: &mut tr_core::World,
    styles: &tr_core::worldgen::bg_rolls::BackgroundStyles,
) {
    for (slot, style) in [
        (0, styles.forest[0]),
        (10, styles.forest[1]),
        (11, styles.forest[2]),
        (12, styles.forest[3]),
        (1, styles.corrupt),
        (2, styles.jungle),
        (3, styles.snow),
        (4, styles.hallow),
        (5, styles.crimson),
        (6, styles.desert),
        (7, styles.ocean),
        (8, styles.mushroom),
        (9, styles.underworld),
    ] {
        world.set_surface_bg_style(slot, style);
    }
}

/// `Main.UpdateMenu`'s drunk-world head (`Main.cs:20116-20134`): on a drunk
/// world `numClouds` re-rolls every menu update (50 for the don't-starve
/// variant, else `rand.Next(100, 200)`), then `statusText` draws on the same
/// `Main.rand` stream — consumed here so the falling-star roll below keeps
/// the C# stream order (`statusText` itself is not ported).
fn menu_drunk_cloud_roll(
    num_clouds: &mut i32,
    drunk: bool,
    dont_starve: bool,
    rng: &mut tr_core::UnifiedRandom,
) {
    if !drunk {
        return;
    }
    if dont_starve {
        *num_clouds = 50;
    } else {
        *num_clouds = rng.next_range(100, 200);
    }
    let _ = rng.next_max(999_999_999);
    for _ in 0..3 {
        if rng.next_max(2) == 0 {
            let _ = rng.next_max(999_999_999);
        }
    }
}

/// `Main.UpdateMenu`'s menu arm (`Main.cs:20153-20273`): the pre-advance
/// `menuBGChangedDay/Night` rerolls, then the fast clock tick. The rerolls read
/// the time BEFORE the tick (the C# order: the background block at `:20153`
/// precedes `Main.time +=` at `:20243`). Returns `true` when a reroll ran, so
/// the caller can re-seed the live far-hill ids from the new styles
/// (`Main.treeMntBGSet*`, a13-draw-01-1).
/// A07-0018 / `WorldGen.cs:11141-11149`, `:11123-11129`: `Main.UpdateMenu`
/// reads the `WorldGen` seed statics (`drunkWorldGen`, `remixWorldGen`,
/// `dontStarveWorldGen`, `drunkWorldGenText`), which `WorldGen.Reset()` writes
/// when generation starts and `GenerateWorld`'s finally only clears when it
/// ends. The port's sentinel menu world keeps the default seeds, so while the
/// loading screen generation job runs (`FrontScreen::WorldLoad`) the live
/// flags come from that job — the same OR `update_menu_music`'s
/// `menu_seed_flags` performs.
fn menu_worldgen_seed_flags(
    load_flags: Option<&crate::ui::world_load::WorldLoadFlags>,
    job_flags: Option<tr_core::seeds::SeedFlags>,
) -> tr_core::seeds::SeedFlags {
    match load_flags {
        Some(flags) => crate::app::menu_seed_flags(flags, job_flags),
        None => tr_core::seeds::SeedFlags::default(),
    }
}

fn menu_clock_tick(
    world: &mut tr_core::World,
    cycle: &mut MenuCycle,
    rng: &mut tr_core::UnifiedRandom,
) -> bool {
    let seeds = world.seeds;
    menu_clock_tick_with_seeds(world, cycle, rng, seeds)
}

/// `seeds` is the effective `WorldGen` seed word for the title clock: the
/// menu world's seeds OR'd with the running generation job's flags on the
/// loading screen (A07-0018).
fn menu_clock_tick_with_seeds(
    world: &mut tr_core::World,
    cycle: &mut MenuCycle,
    rng: &mut tr_core::UnifiedRandom,
    seeds: tr_core::seeds::SeedFlags,
) -> bool {
    let mut rerolled = false;
    if !cycle.started {
        cycle.started = true;
        // `Main.cs:1276`/`:1278`: the process starts on a day at 13500 ticks.
        // The port's sentinel world is built by `World::new` (time 0), so this
        // is the menu's first-frame equivalent of the C# initializer.
        if world.time == 0.0 && world.day_time {
            world.time = 13500.0;
        }
    }
    // `Main.cs:20155-20162`: `lockMenuBGChange` is armed while a world
    // generates/loads and cleared only on the title screen (`menuMode == 0`).
    if cycle.generating {
        cycle.locked = true;
    } else if cycle.root_menu {
        cycle.locked = false;
    }
    if !cycle.locked {
        // `Main.cs:20169-20183`: the day-side reroll keeps the live corrupt
        // style and retries twice when the rolled forest set's first tree id
        // is 173.
        if world.day_time {
            cycle.changed_day = false;
        } else if !cycle.changed_day && world.time >= 16200.0 {
            cycle.changed_day = true;
            let corrupt_style = world.corrupt_bg_style as i32;
            let mut styles = tr_core::worldgen::bg_rolls::randomize_backgrounds(rng);
            let mut tries = 0;
            while tries < 2 && tr_core::World::forest_bg_set(styles.forest[0]).1[0] == 173 {
                styles = tr_core::worldgen::bg_rolls::randomize_backgrounds(rng);
                tries += 1;
            }
            apply_menu_background_styles(world, &styles);
            world.set_surface_bg_style(1, corrupt_style);
            rerolled = true;
        }
        // `Main.cs:20184-20195`: the night-side reroll picks the new moon type,
        // rerolls everything and restores the night's first forest set.
        if !world.day_time {
            cycle.changed_night = false;
        } else if !cycle.changed_night && world.time >= 27000.0 {
            cycle.changed_night = true;
            world.moon_type = rng.next_max(9) as u8;
            let tree_bg = world.forest_bg_styles[0] as i32;
            let styles = tr_core::worldgen::bg_rolls::randomize_backgrounds(rng);
            apply_menu_background_styles(world, &styles);
            world.set_surface_bg_style(0, tree_bg);
            rerolled = true;
        }
    } else {
        // `Main.cs:20197-20201`: while the rerolls are locked both edge flags
        // are forced true, so the first unlocked frame does not reroll.
        cycle.changed_day = true;
        cycle.changed_night = true;
    }
    // `Main.cs:20207-20241`: the drunk world replaces the fast clock with a
    // slow backwards crawl (`time -= 1000` by day, `-= 6` by night; the
    // don't-starve variant chases `seedMoonGoal` by ±200).
    if seeds.contains(tr_core::seeds::SeedFlags::DRUNK)
        && !seeds.contains(tr_core::seeds::SeedFlags::REMIX)
    {
        if world.day_time {
            world.time -= 1000.0;
        }
        if seeds.contains(tr_core::seeds::SeedFlags::DONT_STARVE) {
            let num2 = 200;
            if rng.next_max(300) == 0 {
                cycle.seed_moon_goal = rng.next_range(100, 32300);
            }
            if world.time < (cycle.seed_moon_goal - num2 - 1) as f64 {
                world.time += num2 as f64;
            } else if world.time > (cycle.seed_moon_goal + num2 + 1) as f64 {
                world.time -= num2 as f64;
            } else {
                world.time = cycle.seed_moon_goal as f64;
            }
        } else {
            world.time -= 6.0;
        }
        if world.time < 0.0 {
            world.time = 32400.0;
            world.day_time = false;
        }
    } else if world.day_time {
        // `Main.cs:20243-20250`: the fast day/night tick (one fixed update).
        world.time += MENU_DAY_RATE;
    } else {
        world.time += MENU_NIGHT_RATE;
    }
    // `Main.cs:20251-20273`: the wraps. The night→day wrap re-holds night when
    // `Main.starGame` is active (`:20258-20261`): `WorldGen.Reset` sets
    // `Main.starGame = true` for the Everything seed (`WorldGen.cs:11238-11241`,
    // the port's `SeedFlags::ZENITH`, the same mapping `world_sim/weather.rs`
    // uses for `Star.Fall`). The day→night wrap (`:20269-20273`) has no such arm.
    if !world.day_time {
        if world.time > 32400.0 {
            world.blood_moon = false;
            world.time = 0.0;
            world.day_time = true;
            if seeds.contains(tr_core::seeds::SeedFlags::ZENITH) {
                world.day_time = false;
            }
            world.moon_phase = (world.moon_phase + 1) % 8;
        }
    } else if world.time > 54000.0 {
        world.time = 0.0;
        world.day_time = false;
    }
    rerolled
}

/// `Main.DrawMenu`'s anchor (`Main.cs:49576-49594`) + `PostDrawMenu`
/// (`:53675-53681`): the menu renders the surface at the BOTTOM of the
/// backbuffer (`screenPosition.Y = worldSurface*16 - screenHeight`, so the
/// view centre is `worldSurface*16 - screenHeight/2`), and `MenuXMovement = 4`
/// scrolls X once per DRAWN FRAME (`Main.cs:49577/49586`, called from
/// `DoDraw`), wrapping to 0 past the int rail.
fn menu_camera_anchor(camera: &mut Vec2, world_surface: f64, screen: Vec2) {
    camera.y = world_surface as f32 * TILE_PX - screen.y * 0.5;
    camera.x += 4.0;
    if camera.x > 2_147_483_500.0 {
        camera.x = 0.0;
    } else if camera.x < -2_147_483_500.0 {
        camera.x = 0.0;
    }
}

/// A07-0003 / `Main.cs:17441-17443`, `:63822-63835`: `Main.gameMenu` stays
/// false under the in-world virtual keyboard — `IngameFancyUI.OpenVirtualKeyboard`
/// sets `Main.inFancyUI = true; Main.InGameUI.SetState(new UIVirtualKeyboard(...))`
/// and never touches `gameMenu` (`IngameFancyUI.cs:86-160`). The four in-game
/// tails are `Main.InGameUI` overlays; every other keyboard tail (character /
/// world naming, seed input, ...) is a front-end screen.
fn is_in_world_keyboard(front: Option<&crate::app::flow::FrontScreen>) -> bool {
    matches!(
        front,
        Some(crate::app::flow::FrontScreen::Keyboard(s))
            if matches!(
                s.tail,
                crate::app::flow::KeyboardTail::ChestRename
                    | crate::app::flow::KeyboardTail::SignEdit
                    | crate::app::flow::KeyboardTail::DebugCommandSearch
                    | crate::app::flow::KeyboardTail::DebugLoadoutSearch
            )
    )
}

impl App {
    /// The menu/888 loop's `Main.UpdateMenu` + `Main.DrawMenu` head: the fast
    /// title clock, the dawn/dusk background rerolls and the surface-bottom
    /// camera anchor. `Main.UpdateMenu` runs from the fixed `Main.Update`
    /// (`Main.cs:17443`), so the clock work is driven by the shared 60 Hz
    /// accumulator; the `MenuXMovement = 4` camera scroll is a per-drawn-frame
    /// step (`Main.cs:49577-49586`, audit #186 B4).
    fn menu_background_update(&mut self, screen: Vec2, dt: f32, in_world_keyboard: bool) {
        // A07-0003 / `Main.cs:17441-17443`: only `Main.gameMenu` runs
        // `UpdateMenu`; the in-world virtual keyboard is a `Main.InGameUI`
        // overlay (`IngameFancyUI.cs:86-160`) and never sets `gameMenu`.
        if self.menu.is_none() && (self.front.is_none() || in_world_keyboard) {
            return;
        }
        let generating = self.world_gen_job.is_some();
        let root_menu = self.menu.is_some();
        // `Main.UpdateMenu`'s netMode fork (`Main.cs:20143-20278`): the title
        // rerolls + fast clock run only under `netMode == 0`; a client
        // (`netMode == 1`) calls `UpdateTime()` (`:20275-20278`); a host
        // (`netMode == 2`) skips both (`:17441-17450`). `Action::Join` sets
        // `NetRole::Client` while the menu is still up, so the fork matters.
        let role = match &self.net {
            crate::app::NetRole::Off => 0u8,
            crate::app::NetRole::Client(_) => 1,
            crate::app::NetRole::Host(_) => 2,
        };
        let focused = self.window_focused;
        // A07-0018 / `WorldGen.cs:11141-11149`, `WorldGen.cs:11123-11129`:
        // `Main.UpdateMenu` reads the `WorldGen` seed statics (`drunkWorldGen`,
        // `remixWorldGen`, `dontStarveWorldGen`, ...), set by `WorldGen.Reset()`
        // while generation runs. The port's sentinel menu world keeps the
        // default seeds, so the loading screen's running job supplies them.
        let load_flags = match self.front.as_ref() {
            Some(crate::app::flow::FrontScreen::WorldLoad(state)) => Some(&state.flags),
            _ => None,
        };
        let gen_flags = menu_worldgen_seed_flags(
            load_flags,
            self.world_gen_job.as_ref().map(|j| j.seed_flags),
        );
        let gen_micro_bits = if load_flags.is_some() {
            self.world_gen_job
                .as_ref()
                .map_or(0, |j| j.micro_flags.bits())
        } else {
            0
        };
        let seeds = self.world.seeds | gen_flags;
        let drunk = seeds.contains(tr_core::seeds::SeedFlags::DRUNK);
        let remix = seeds.contains(tr_core::seeds::SeedFlags::REMIX);
        let dont_starve = seeds.contains(tr_core::seeds::SeedFlags::DONT_STARVE);
        if role == 1 {
            // `Main.cs:20275-20278`: `else if (netMode == 1) { UpdateTime(); }`
            // — the port's `Main.UpdateTime` is `App::time_phase`; it rides the
            // same 60 Hz `MENU_STEP` cadence as `Main.Update`.
            MENU_STEP.with(|step| {
                let mut step = step.borrow_mut();
                step.tick(dt, |_| {
                    self.time_phase(1.0 / 60.0);
                    // `Main.cs:20110-20115` — the head arm sits OUTSIDE the
                    // `netMode == 0` fork.
                    if drunk {
                        menu_drunk_cloud_roll(
                            &mut self.cloud_field.num_clouds,
                            drunk,
                            dont_starve,
                            self.rngs.global(),
                        );
                    }
                    if drunk && remix {
                        self.camera.x -= 20.0;
                    }
                });
            });
            // `Main.DrawMenu` (`Main.cs:49595-49596`): `Star.UpdateStars()` and
            // `Cloud.UpdateClouds()` run once per drawn menu frame.
            let (day, time) = (self.world.day_time, self.world.time);
            // A07-0105: `Main.starGame` is generation-only.
            let star_game = gen_flags.contains(tr_core::seeds::SeedFlags::ZENITH);
            self.stars.update_stars(day, time, 1, star_game);
            let menu_vx = self.player.as_ref().map(|p| p.vx).unwrap_or(0.0);
            let mut env = crate::cloud::CloudEnv::gather(
                &self.world,
                screen,
                self.wind.speed_current,
                menu_vx,
                true,
                self.world.day_rate(),
                self.rain.raw_alpha(),
                self.bg_alpha_front[4],
            )
            // A07-0045 / `Cloud.cs:352-392`: the drunk-menu cloud types ride
            // the generation-only `WorldGen` statics, never persisted seeds.
            .with_gen_flags(gen_flags);
            env.net_mode = role as i32;
            self.cloud_field.update_clouds(&env, &self.lookups);
            menu_camera_anchor(&mut self.camera, self.world.world_surface, screen);
            return;
        }
        let Self {
            world,
            rngs,
            camera,
            forest_hills,
            stars,
            cloud_field,
            ..
        } = self;
        MENU_STEP.with(|step| {
            let mut step = step.borrow_mut();
            step.tick(dt, |_| {
                // `Main.cs:20116-20134`: the drunk-world `numClouds` re-roll
                // sits at the UpdateMenu head, before the netMode fork.
                if drunk {
                    menu_drunk_cloud_roll(
                        &mut cloud_field.num_clouds,
                        drunk,
                        dont_starve,
                        rngs.global(),
                    );
                }
                if role == 0 {
                    // `Main.cs:20145-20152`: the falling-star roll at the top
                    // of the `netMode == 0` arm, ahead of the `gameMenu`
                    // background rerolls (`:20153`). `FocusHelper.LetStarsFallInMenu`
                    // is `IsSelectedApplication` (`FocusHelper.cs:125`).
                    if focused
                        && (!world.day_time || remix)
                        && (rngs.global().next_max(12) == 0 || (drunk && !remix))
                    {
                        let num_stars = stars.stars.len() as i32;
                        if num_stars > 0 {
                            let num = rngs.global().next_max(num_stars) as usize;
                            if let Some(s) = stars.stars.get_mut(num) {
                                if !s.hidden && !s.falling {
                                    // `Star.Fall` (`Star.cs:160-169`): the
                                    // secret-seed gate, then the two rolls
                                    // (Y first, then X).
                                    let any_secret_seed =
                                        world.micro_seeds.bits() != 0 || gen_micro_bits != 0;
                                    // A07-0105: `Main.starGame` — generation-only.
                                    let star_game =
                                        gen_flags.contains(tr_core::seeds::SeedFlags::ZENITH);
                                    if !any_secret_seed || star_game {
                                        s.fall_time = 0;
                                        s.falling = true;
                                        s.fall_speed_y =
                                            rngs.global().next_range(700, 1001) as f32 * 0.01;
                                        s.fall_speed_x =
                                            rngs.global().next_range(-400, 401) as f32 * 0.01;
                                    }
                                }
                            }
                        }
                    }
                    let rerolled = MENU_CYCLE.with(|cycle| {
                        let mut cycle = cycle.borrow_mut();
                        cycle.generating = generating;
                        cycle.root_menu = root_menu;
                        menu_clock_tick_with_seeds(world, &mut cycle, rngs.global(), seeds)
                    });
                    // `WorldGen.setBG(0/10/11/12, ...)` re-derives
                    // `Main.treeMntBGSetN` from the rolled forest styles
                    // (`WorldGen.cs:7167-7182`, reached from
                    // `RandomizeBackgrounds`, `:7911-7914`); the port's
                    // `set_surface_bg_style` writes only the world's style bytes, so
                    // the live far-hill ids must be re-seeded here or the menu's
                    // dawn/dusk reroll leaves the mountains on the startup set
                    // (a13-draw-01-1). On the reroll tick only — re-deriving every
                    // tick would reset the 94/180-frame hill animation.
                    if rerolled {
                        *forest_hills = crate::world_sim::bg_animation::hills_from_styles(
                            &world.forest_bg_styles,
                        );
                    }
                }
                // `Main.UpdateMenu`'s head (`Main.cs:20110-20115`):
                // `if (drunkWorldGen) { if (remixWorldGen) screenPosition.X -=
                // 20f; }` — the extra backwards crawl per UPDATE, on top of the
                // per-frame DrawMenu `+4`.
                if drunk && remix {
                    camera.x -= 20.0;
                }
            });
        });
        // `Main.DrawMenu` (`Main.cs:49595`): `Star.UpdateStars()` runs once per
        // drawn menu frame.
        let (day, time) = (world.day_time, world.time);
        stars.update_stars(day, time, 1, gen_flags.contains(tr_core::seeds::SeedFlags::ZENITH));
        // `Main.DrawMenu` (`Main.cs:49595-49596`, called once per drawn frame
        // from `DoDraw`) — the `MenuXMovement = 4f` scroll is a per-PRESENT
        // step, NOT a per-60 Hz-tick one (a13-draw-01-2 / audit #186 B4).
        menu_camera_anchor(camera, world.world_surface, screen);
        // `Cloud.UpdateClouds();` (`Main.cs:49596`): once per drawn menu
        // frame, its head still skipping the host (`netMode == 2`).
        let menu_vx = self.player.as_ref().map(|p| p.vx).unwrap_or(0.0);
        let mut env = crate::cloud::CloudEnv::gather(
            &self.world,
            screen,
            self.wind.speed_current,
            menu_vx,
            true,
            self.world.day_rate(),
            self.rain.raw_alpha(),
            self.bg_alpha_front[4],
        )
        // A07-0045 / `Cloud.cs:352-392`.
        .with_gen_flags(gen_flags);
        env.net_mode = role as i32;
        self.cloud_field.update_clouds(&env, &self.lookups);
    }
}

/// `Main.DoUpdate_AnimateCursorColors`' masterColor / `DoUpdate_AnimateTileGlows`'
/// martianLight + demonTorch bounce (`Main.cs:18493-18516`/`:18518-18542`):
/// `value += dir * step`, clamped to `[0, 1]` with the direction flipping at
/// each rail. W4-e7 lane 23 — the shared oscillator the three global-flicker
/// pulses ride (the per-tile torch flicker itself is the scanner's, d56/e8).
/// RNG-free. Returns the new `(value, dir)`.
fn bounce_oscillator(value: f32, dir: f32, step: f32) -> (f32, f32) {
    let mut value = value + dir * step;
    let mut dir = dir;
    if value > 1.0 {
        value = 1.0;
        dir = -1.0;
    }
    if value < 0.0 {
        value = 0.0;
        dir = 1.0;
    }
    (value, dir)
}

/// `Main.cs:63687` + `:64357-64358` + `:64905`: the argument of
/// `Main.UpdateAtmosphereTransparencyToSkyColor`,
/// `screenPosition.Y + (float)(screenHeight / 2)`. `camera` is the view
/// centre (`Main.PlayerFocusedScreenPosition` + `UnscaledSize * 0.5`), so
/// the `(int)`-truncated top-left is `(camera.y - screenHeight / 2).trunc()`
/// and the `screenHeight / 2` term is C#'s integer division (`floor` of the
/// exact half). The result is the view centre in world pixels — no zoom
/// factor (`c0125`).
fn atmo_input_y(camera_y: f32, screen_h: f32) -> f32 {
    (camera_y - screen_h * 0.5).trunc() + (screen_h * 0.5).floor()
}

/// `PlayerInput.SetZoom_Background` -> `SetZoom_Scaled(1f / RenderZoom.X)`
/// (`PlayerInput.cs:2542-2545`, `:2579-2587`): the logical screen size that
/// `Cloud.resetClouds`/`addCloud` read (`Cloud.cs:108-136`) is the original
/// backbuffer size scaled by `1 / RenderZoom(Q)` where `Q` is the 1/128
/// quantized background zoom (`SpriteViewMatrix.cs:149`) and truncated to
/// int (`c0132`).
fn cloud_reset_logical_screen(screen: Vec2, bg_zoom: f32) -> Vec2 {
    let q = (bg_zoom / (1.0 / 128.0)).round_ties_even() * (1.0 / 128.0);
    let scale = 1.0 / q;
    Vec2::new(
        (screen.x * scale) as i32 as f32,
        (screen.y * scale) as i32 as f32,
    )
}

/// `Main.cs:63737` (`screenPosition += BackgroundViewMatrix.Translation`)
/// before `DrawBG`: the background-space view top read by the `cloudBGAlpha`
/// ramp gate (`Main.cs:61023`) is `camera.y - screen.y * 0.5 / bg_zoom`
/// (`c0133`), the same background focus `render::screen_fx` uses.
fn cloud_bg_ramp_view_top(draw_cam_y: f32, screen_h: f32, bg_zoom: f32) -> f32 {
    draw_cam_y - screen_h * 0.5 / bg_zoom
}

/// W4-d127: the `wof_key` bit-pack (`Main.DrawWoF`'s draw inputs): clock
/// [0,8), band top [8,24), band bottom [24,40), tongue [40,41).
pub(crate) fn pack_wof_key(clock: i32, top: i32, bottom: i32, tongue: bool) -> u64 {
    (clock as u64)
        | ((top as i64 as u64) << 8)
        | ((bottom as i64 as u64) << 24)
        | ((tongue as u64) << 40)
}

/// W4-g34: mix the critter-cage animator key into the tile-anim key with one
/// FNV-1a round per byte. Retained as the documented key-mix helper; the world
/// range now samples the cage animator on the RenderToTargets refresh phase.
#[allow(dead_code)]
pub(crate) fn mix_cage_anim_key(base: u64, cage_key: u64) -> u64 {
    let mut h = base;
    for b in cage_key.to_le_bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// A07-0255: fold the wall-animation tick count (`DrawScratch::wall_anim_ticks`,
/// `Main.DoUpdate_AnimateWalls`, `Main.cs:19611-19823`) into the `tile_anim`
/// key slot with one FNV-1a round per byte, so a cached world-range hit does
/// not freeze the source rows of the animated wall types. Retained as the
/// documented key-mix helper; the world range now samples the tick count on the
/// RenderToTargets refresh phase.
#[allow(dead_code)]
pub(crate) fn mix_wall_anim_key(base: u64, ticks: i32) -> u64 {
    let mut h = base;
    for b in ticks.to_le_bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// W4-g80: the herb-83 maturity sheet-swap weather/clock gates (`cloudAlpha`,
/// deathweed moon gate, fireblossom time) — 0 when no herb 83 is in view.
/// Retained as the documented gate helper; the world range now samples the
/// herb weather on the RenderToTargets refresh phase.
#[allow(dead_code)]
pub(crate) fn herb_weather_key(
    any_herb: bool,
    is_raining: bool,
    cloud_alpha: f32,
    blood_moon: bool,
    moon_phase: i32,
    time: f64,
) -> u32 {
    if any_herb {
        ((is_raining || cloud_alpha > 0.0) as u32)
            | (((blood_moon || moon_phase == 0) as u32) << 1)
            | (((time > 40500.0) as u32) << 2)
            | ((is_raining as u32) << 3)
    } else {
        0
    }
}

/// A07-0157 / `TileDrawing.cs:1297-1303`: the 725 NoirMonolith glow overlay
/// drawn inside the cached tile pass tints by `Filters.Scene["Noir"].Opacity`;
/// the opacity rides the key only while a lit 725 (`frame_y >= 54`) is in view
/// (zero otherwise — monolith-free views keep the pre-wiring key bit-for-bit).
/// Retained as the documented gate helper; the world range now samples the live
/// filter opacity on the RenderToTargets refresh phase (AUDIT-5 C0001/C0014).
#[allow(dead_code)]
pub(crate) fn noir_opacity_key(any_lit_noir: bool, opacity: f32) -> u32 {
    if any_lit_noir {
        opacity.to_bits()
    } else {
        0
    }
}

/// A07-0160 / `Main.cs:28617-28769` — `DrawProjDirect`'s owner anchor: the
/// string is anchored on `Main.player[proj.owner]`'s mounted centre / arm, not
/// the hitbox centre, and tinted by the owner's `stringColor`. Returns
/// `(hand anchor, gfxOffY add, string colour id)`.
pub(crate) fn proj_owner_string_anchor(
    pl: &crate::player::Player,
    proj_kind: u16,
) -> (Option<(f32, f32)>, f32, i32) {
    let (hx, hy) = if crate::projectile_ai_kites::KITE_KINDS.contains(&proj_kind) {
        // c1653 — `Main.cs:28769`: DrawKite anchors the string on
        // `player.GetArmPosition()` (+ netOffset, folded into `pl.x/y`).
        let arm = crate::projectile_ai_kites::get_arm_position(
            pl,
            pl.item_animation_active as i32,
        );
        (arm.x, arm.y)
    } else if crate::yoyo_string::is_yoyo_sprite(proj_kind) {
        // `Main.cs:28645-28654`: MountedCenter + mount-52 nudge +
        // `ApplyItemPositionOffsetFromMount`.
        crate::projectile::Projectile::yoyo_hand_anchor(pl)
    } else {
        let (mut x, mut y) = pl.mounted_center();
        if pl.mount.is_active() && pl.mount.kind() == 52 {
            x += pl.facing as f32 * 14.0;
            y -= 10.0;
        }
        (x, y)
    };
    (
        Some((hx, hy)),
        pl.gfx_off_y,
        crate::projectile::Projectile::player_string_color(pl),
    )
}

/// A07-0160 — the remote-owner twin of [`proj_owner_string_anchor`]: rebuilds
/// the peer's draw snapshot from `PlayerNet` (mount-aware hitbox, selected
/// held item, `itemAnimation > 0`) and returns the same
/// `(hand, gfxOffY, stringColor)` triple. `gfxOffY` stays 0.0: `PlayerNet`
/// carries no peer `gfxOffY` (the port does not simulate remote step
/// smoothing; folding it in needs the net-layer snapshot extension).
pub(crate) fn remote_proj_owner_string_anchor(
    rp: &crate::net::PlayerNet,
    proj_kind: u16,
    world: &tr_core::World,
) -> (Option<(f32, f32)>, f32, i32) {
    let (mut pl, _, _) = crate::render::tiles::remote_draw_player(rp, world);
    // `MessageBuffer.cs:1073-1080` — the `13 PlayerState` mount body:
    // `SetMount(type)` while bitsByte27 bit 7 is set. Apply it on the fresh
    // snapshot BEFORE re-seating the hitbox on the synced position + netOffset
    // (the C# synced position is already the post-resize one).
    if rp.control_flags_b.get(7) && rp.mount_type != 0 {
        pl.set_mount(rp.mount_type as i32, false);
    }
    let rx = rp.x + rp.off_x;
    let ry = rp.y + rp.off_y;
    pl.x = rx;
    pl.y = ry;
    pl.prev_x = rx;
    pl.prev_y = ry;
    pl.facing = rp.facing;
    // `Player.itemAnimation > 0` (`Player.cs:17124`): the swing state the
    // kite arm's mount-54 nudge and `ApplyItemPositionOffsetFromMount` read.
    pl.item_animation_active = rp.item_animation > 0;
    pl.frame_inputs.swing_active = rp.item_animation > 0;
    // `Player.HeldItem` = `inventory[selectedItem]` (`Player.cs:3158-3176`):
    // the mount-54 offset reads its use/hold style, so keep items whose
    // holdStyle is 0 too (`remote_draw_player` filters to holdStyle != 0).
    pl.held_item_kind = rp
        .inventory
        .get(&(rp.selected.min(58) as i16))
        .filter(|it| it.kind != 0 && it.stack != 0)
        .map_or(0, |it| it.kind as u16);
    pl.extra_accessory = rp.extra_accessory;
    proj_owner_string_anchor(&pl, proj_kind)
}

/// W4-d70: `GetMoonLordColoring` rides the key only while a Moon Lord part is
/// present (zero otherwise).
pub(crate) fn is_moon_lord_kind(kind: crate::npc::NpcKind) -> bool {
    matches!(
        kind,
        crate::npc::NpcKind::MoonLordHead
            | crate::npc::NpcKind::MoonLordHand
            | crate::npc::NpcKind::MoonLordCore
            | crate::npc::NpcKind::MoonLordFreeEye
    )
}

pub(crate) fn moon_lord_strength_key(has_moon_lord: bool, strength: f32) -> u32 {
    if has_moon_lord {
        strength.to_bits()
    } else {
        0
    }
}

/// S1-H-15: the style brightness bits the cached world range's tint reads.
pub(crate) fn brightness_key(brightness: f32) -> u32 {
    brightness.to_bits()
}

/// AUDIT-5 C0001: the structural half of `LightParams` for the G6 world-range
/// key. C# `RenderToTargets` re-rasterises the tile/wall targets once per
/// 4-state `LightingEngine.ProcessArea` cycle (`renderNow || renderCount == 3`,
/// `Main.cs:58892-58907`), never per draw on per-draw clocks. The world range
/// mirrors that cadence: `light_present` forces the rebuild on the Blur phase
/// (which recomputes the light map, tracked by `light_generation`), so the
/// per-draw clocks (`mouse_text_color`, `disco`, `global_time`,
/// `time_for_visuals`, `time`, `sky`, `hell_glow`, `demon_torch`, `cage_mode`,
/// `rng_seed`, the dial cooldowns and the decay/shimmer ramps) are sampled on
/// that refresh instead of invalidating the cache every frame. Keying them via
/// `params.identity()` made G6 impossible to hit in normal play.
pub(crate) fn world_key_light_params(params: &LightParams) -> u64 {
    let mut p = *params;
    p.sky = [0.0; 3];
    p.hell_glow = 0.0;
    p.mouse_text_color = 0;
    p.demon_torch = 0.0;
    p.disco = [0; 3];
    p.master_color = 0.0;
    p.global_time = 0.0;
    p.time_for_visuals = 0.0;
    p.time = 0.0;
    p.shimmer_darken = 0.0;
    p.shimmer_alpha = 0.0;
    p.sundial_cooldown = 0;
    p.moondial_cooldown = 0;
    p.cage_mode = [[0; tr_core::tile_light::CAGE_FRAMES]; 3];
    p.rng_seed = 0;
    p.air_light_decay = 0.0;
    p.solid_light_decay = 0.0;
    p.identity()
}

/// c0135 — the cached tile pass's `GetTileDrawData` per-frame environment
/// inputs the G6 `WorldFrameKey` omitted (`drawdata_cases_b.rs`):
/// `PressurePlateHelper.PressurePlatesPressed` (case 428,
/// `TileDrawing.cs:5713-5715`) and `BirthdayParty.PartyIsUp` (case 455,
/// `TileDrawing.cs:5489-5494`; the echo-sight case 541's
/// `_shouldShowInvisibleBlocks` already rides `light_params.
/// draw_invisible_walls`). Gated on an active 428/455 cell in the view rect
/// (the `tile_anim` convention): a plate/monolith-free view returns 0 and
/// keeps the pre-wiring key bit-for-bit. The hash is FNV-1a over each
/// relevant cell (kind, coords, pressed/party bit), so the value changes
/// whenever a visible plate shifts frame or the party gate flips.
/// Retained as the documented wiring-gate helper; the world range now samples
/// plate/party state on the RenderToTargets refresh phase (AUDIT-5 C0013/C0014).
#[allow(dead_code)]
fn tile_wiring_key(
    world: &tr_core::World,
    vx0: i32,
    vx1: i32,
    vy0: i32,
    vy1: i32,
    wiring: &tr_core::wiring::Wiring,
    party_is_up: bool,
) -> u64 {
    const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;
    let mut any = false;
    let mut h = FNV_OFFSET;
    let mut mix = |h: &mut u64, v: u64| {
        for b in v.to_le_bytes() {
            *h = (*h ^ b as u64).wrapping_mul(FNV_PRIME);
        }
    };
    for ty in vy0..=vy1 {
        for tx in vx0..=vx1 {
            let Some(t) = world.tile(tx, ty) else {
                continue;
            };
            if !t.active() {
                continue;
            }
            match t.kind {
                428 => {
                    any = true;
                    mix(&mut h, 428);
                    mix(&mut h, tx as i64 as u64);
                    mix(&mut h, ty as i64 as u64);
                    mix(&mut h, wiring.plate_is_pressed(tx, ty) as u64);
                }
                455 => {
                    any = true;
                    mix(&mut h, 455);
                    mix(&mut h, tx as i64 as u64);
                    mix(&mut h, ty as i64 as u64);
                    mix(&mut h, party_is_up as u64);
                }
                _ => {}
            }
        }
    }
    if any {
        h
    } else {
        0
    }
}

/// c0149 — `Main.frameRate` (`Main.cs:17264`): the `fpsCount` accumulated
/// over the trailing one-second `fpsTimer` window (`:17237-17265`; each
/// draw increments the count, the `ElapsedMilliseconds >= 1000` check runs
/// after the increment so the crossing frame is counted, and `Restart()`
/// drops the overshoot). The port's `frame_history` holds one wall ms
/// sample per drawn frame (capped at 240): walk it newest-first until the
/// accumulated window reaches 1000 ms; anything short of that leaves the
/// rate at 0 like the C#'s pre-first-second `frameRate` (`:17238-17266`,
/// which never rescales a sub-second window).
fn frame_rate_from_history(history: &std::collections::VecDeque<f32>) -> u32 {
    let mut acc = 0.0f32;
    let mut frames = 0u32;
    for ms in history.iter().rev() {
        acc += ms.max(0.0);
        frames += 1;
        if acc >= 1000.0 {
            break;
        }
    }
    if acc >= 1000.0 {
        return frames;
    }
    0
}

/// c0149 — `Main.DrawFPS` (`Main.cs:21910-21943`): `frameRate + "fps " +
/// updateRate + "ups"`, then `" (" + (Liquid.numLiquid +
/// LiquidBuffer.numLiquidBuffer) + ")"` (`:21915`, the port's
/// `LiquidSystem::num_liquid_total`), then `" (" + (int)(gfxQuality * 100f)
/// + "%)"` (`:21916`), then the client ping suffix `" (" + Ping.CurrentPing
/// + "ms)"` when `netMode == 1` (`:21917-21920`; the port's `Ping.CurrentPing`
/// is `App.net_rtt_ms`, passed only for a client). `Main.debugWords` (`:686`)
/// has no writer anywhere in 1.4.6.2 (always `""`), so the `" " + debugWords`
/// tail (`:21930`) adds no glyphs; `DebugOptions.Shared_ServerPing` (`:21921-
/// 21924`) is `App.debug_shared.server_ping`; the net-diagnostics byte suffix
/// (`:21925-21928`) has no port state.
fn draw_fps_text(
    frame_rate: u32,
    update_rate: u32,
    liquid_count: usize,
    gfx_quality: f32,
    ping_ms: Option<u32>,
    server_ping: i32,
) -> String {
    let mut text = format!(
        "{frame_rate}fps {update_rate}ups ({liquid_count}) ({}%)",
        (gfx_quality * 100.0) as i32
    );
    if let Some(ms) = ping_ms {
        // `Main.cs:21917-21920`: `if (netMode == 1) text = text + " (" +
        // Ping.CurrentPing + "ms)";`
        use std::fmt::Write as _;
        let _ = write!(text, " ({ms}ms)");
    }
    if server_ping > 0 {
        // `Main.cs:21921-21924`: `if (DebugOptions.Shared_ServerPing > 0)
        // text = text + " target ~" + DebugOptions.Shared_ServerPing + "ms";`
        use std::fmt::Write as _;
        let _ = write!(text, " target ~{server_ping}ms");
    }
    text
}

/// `SpriteViewMatrix.Rebuild` (`SpriteViewMatrix.cs:149`): `vector2 =
/// Utils.Round(_zoom / (1f / 128f)) * (1f / 128f)` — the view zoom snapped to
/// 1/128 with banker's rounding (`Utils.Round` = `Math.Round`,
/// `Utils.cs:112-115`). `bg_zoom` and `world_zoom` snap independently from
/// their raw products (`Main.cs:61998-61999`, `:63703-63704`) (`c0127`).
/// Shared with `app/frame/world.rs` (`PopupText.TargetScale`, c1870).
pub(super) fn snap_view_zoom(zoom: f32) -> f32 {
    (zoom / (1.0 / 128.0)).round_ties_even() * (1.0 / 128.0)
}

/// The world-draw view centre for a snapped `world_zoom`: `Main.screenPosition`
/// truncates to int (`Main.cs:64357-64358`), `SpriteViewMatrix.Translation =
/// Utils.Round(V/2 - (V/2)/q)` (`SpriteViewMatrix.cs:151`) and the world draw
/// maps `(p - screenPosition - translation) * q`; in the port's
/// `(p - draw_cam) * q + screen/2` form the centre is
/// `screenPosition + translation + (screen/2)/q` (`c0127`).
fn draw_cam_for(camera_center: Vec2, screen: Vec2, world_zoom: f32) -> Vec2 {
    let half = screen * 0.5;
    let screen_position = (camera_center - half).trunc();
    let translation = Vec2::new(
        (half.x - half.x / world_zoom).round_ties_even(),
        (half.y - half.y / world_zoom).round_ties_even(),
    );
    screen_position + translation + half / world_zoom
}

/// A07-0162 / `Main.cs:64096-64100`, `Main.cs:22342-22346`: the `gravDir == -1`
/// Y mirror is applied in the real world-zoom coordinates *before* the UI
/// overlay compensation. The callees mirror Y around `screenHeight` using the
/// `(camera, zoom)` they receive; feeding them the overlay pair mirrors in the
/// wrong frame. The overlay camera is shifted in Y by `2 * (t_overlay -
/// t_real)` (`t = round(screen/2 - screen/(2*zoom))`) so that the callee's
/// mirror with `(shifted overlay_cam, overlay_zoom)`, restored by the `* S` UI
/// transform, lands on the real world-zoom mirror (`mirrored_real / S`). Only
/// the Y changes; the non-mirrored branch keeps the plain `overlay_cam`.
fn overlay_grav_cam(
    overlay_cam: Vec2,
    screen_y: f32,
    world_zoom: f32,
    overlay_zoom: f32,
) -> Vec2 {
    if world_zoom <= 0.0 || overlay_zoom <= 0.0 {
        return overlay_cam;
    }
    let t_real = (screen_y * 0.5 - screen_y * 0.5 / world_zoom).round_ties_even();
    let t_overlay = (screen_y * 0.5 - screen_y * 0.5 / overlay_zoom).round_ties_even();
    Vec2::new(
        overlay_cam.x,
        overlay_cam.y + 2.0 * (t_overlay - t_real),
    )
}

/// One `Lighting.LightTiles` call into the modern `LightingEngine.ProcessArea`
/// (`Lighting.cs:100-107`, `LightingEngine.cs:79-116`): the Scan state (2)
/// runs the tile scanner's `Update()` -> `FastRandom.NextSeed`
/// (`LightingEngine.cs:124`), then `IncrementState` wraps mod 4. Returns
/// `true` when this call ran Blur (3), the state that recomputes and presents
/// the active light map (`:103-107`, `:138-142`). Never call this for the
/// legacy modes: `Lighting.Mode` points `_activeEngine` at LegacyEngine there
/// (`Lighting.cs:45-56`), so `NewEngine.ProcessArea` does not run at all.
/// A06-0020.
fn light_tiles_step(light: &mut tr_core::lighting::LightMap, seed: &mut u64) -> bool {
    let state = light.engine_state;
    if state == 2 {
        // Scan: `_tileScanner.Update()` -> `_random.NextSeed()`.
        let mut light_rng = tr_core::tile_light::FastRandom::new(*seed);
        light_rng.next_seed_in_place();
        *seed = light_rng.seed;
    }
    // `IncrementState` (`LightingEngine.cs:113-116`): wraps mod 4.
    light.engine_state = (state + 1) % 4;
    state == 3
}

/// `PlayerInput.SetZoom_Scaled` (`PlayerInput.cs:2581-2586`, through
/// `SetZoom_UI` at `:2537-2540` with `scale = 1f / Main.UIScale`): the scaled
/// screen size and pointer are `(int)`-truncated products
/// (`(int)((float)_originalScreenWidth * scale)` / `(int)((float)_originalMouseX
/// * scale)`). Truncate per component toward zero like the C# cast (`c0124`).
fn ui_zoom_scaled(v: Vec2, ui_scale: f32) -> Vec2 {
    let scale = 1.0 / ui_scale;
    Vec2::new((v.x * scale) as i32 as f32, (v.y * scale) as i32 as f32)
}

/// `TileDrawing.GetScreenDrawArea` (`TileDrawing.cs:6672-6696`) as read by
/// `EnsureWindGridSize` (`:7926-7930`): `Main.Camera.ScaledPosition/Size`
/// (`Graphics/Camera.cs:12-14`) from the game-view zoom `world_zoom` and its
/// zoom-frame `Translation` (`SpriteViewMatrix.cs:149-151`), the `-1/+2/+5`
/// padding and the `4..maxTiles-4` world clamps. `use_offscreen_range` is
/// `!Main.drawToScreen` (`:7928`; `offScreenRange = 192` at `Main.cs:59802`)
/// (`c0130`).
pub(super) fn screen_draw_area_tiles(
    camera_center: Vec2,
    screen: Vec2,
    world_zoom: f32,
    use_offscreen_range: bool,
    max_tiles_x: i32,
    max_tiles_y: i32,
) -> (i32, i32, i32, i32) {
    let half = screen * 0.5;
    let screen_position = (camera_center - half).trunc(); // `Main.cs:64357-64358`
    let translation = Vec2::new(
        (half.x - half.x / world_zoom).round_ties_even(),
        (half.y - half.y / world_zoom).round_ties_even(),
    );
    let scaled_position = screen_position + translation; // `Camera.ScaledPosition`
    let scaled_size = screen - translation * 2.0; // `Camera.ScaledSize`
    let pad = if use_offscreen_range { 192.0 } else { 0.0 };
    let mut first_tile_x = ((scaled_position.x - pad) / TILE_PX - 1.0) as i32;
    let mut last_tile_x = ((scaled_position.x + scaled_size.x + pad) / TILE_PX) as i32 + 2;
    let mut first_tile_y = ((scaled_position.y - pad) / TILE_PX - 1.0) as i32;
    let mut last_tile_y = ((scaled_position.y + scaled_size.y + pad) / TILE_PX) as i32 + 5;
    if first_tile_x < 4 {
        first_tile_x = 4;
    }
    if last_tile_x > max_tiles_x - 4 {
        last_tile_x = max_tiles_x - 4;
    }
    if first_tile_y < 4 {
        first_tile_y = 4;
    }
    if last_tile_y > max_tiles_y - 4 {
        last_tile_y = max_tiles_y - 4;
    }
    (first_tile_x, last_tile_x, first_tile_y, last_tile_y)
}

/// A07-0153 — the inclusive tile rect the live `draw_tiles` pass walks:
/// `TileDrawing.GetScreenDrawArea` (`TileDrawing.cs:6672-6696`, called with
/// `!drawToScreen` and `Main.offScreenRange = 192`) plus the `Draw` loop's
/// own padding (`:509-511`, `tile_pass::draw_loop_bounds`). AUDIT-5 C0013/
/// C0014: the ten per-frame gate scans are gone; the only caller left is the
/// rare temporary-animation gate (`self.temporary_animations.anim_key() != 0`).
fn key_gate_tile_rect(
    light_mode: tr_core::lighting::LightMode,
    camera_center: Vec2,
    world_zoom: f32,
    screen: Vec2,
    world_width: i32,
    world_height: i32,
) -> (i32, i32, i32, i32) {
    // A07-0118: `draw_to_screen` is Retro/Trippy AND zoom <= 1
    // (`Lighting.cs:77-87`, `Main.cs:2784-2794`) — the same predicate
    // `draw_tiles`/`draw_foreground_water` use.
    let draw_to_screen = crate::render::tiles::draw_to_screen_for(light_mode, world_zoom);
    let area = crate::render::tile_pass::get_screen_draw_area(
        !draw_to_screen,
        crate::render::tile_pass::screen_draw_origin(
            [camera_center.x, camera_center.y],
            world_zoom,
            [screen.x, screen.y],
        ),
        [screen.x / world_zoom, screen.y / world_zoom],
        192,
        world_width,
        world_height,
        false,
        false,
    );
    let (lx0, lx1, ly0, ly1) = crate::render::tile_pass::draw_loop_bounds(&area);
    let max_x = (world_width - 1).max(0);
    let max_y = (world_height - 1).max(0);
    (
        lx0.clamp(0, max_x),
        (lx1 - 1).clamp(0, max_x),
        ly0.clamp(0, max_y),
        (ly1 - 1).clamp(0, max_y),
    )
}

/// `Main.cs:57238-57246`/`:57267-57274`: the minimap head/death pins are
/// computed in raw transform space (`num49/num50` before the
/// `transformMatrix2` `Main.MapScale` multiply, `:56836`) and only then scaled
/// by `MapScale`; the `-6`, `-2` and `(2 - num5/5*2)` constants therefore sit
/// inside the raw value (`c0143`).
fn minimap_scaled_pos(raw: [f32; 2], map_scale: f32) -> [f32; 2] {
    [raw[0] * map_scale, raw[1] * map_scale]
}

fn live_render_player(player: Option<&crate::player::Player>) -> Option<&crate::player::Player> {
    player.filter(|p| !p.dead)
}

/// `Main.cs:47342-47358`: remote health bars key on the synced
/// `stat_life_max2` (Lifeforce/equipment bonuses), floored at the base
/// `max_hp` like `PlayerNet::paladin_shield` (`net.rs:2190`).
fn remote_life_max(rp: &crate::net::PlayerNet) -> i32 {
    rp.stat_life_max2.max(rp.max_hp)
}

/// `Main.Difficulty` (`Main.cs:2905-2925`): `GameDifficultyLevel.Classic` 1,
/// Expert 2, Master 3; the Journey difficulty-slider override
/// `Main._gameModeDifficultyOverride` (`UpdateCreativeGameModeOverride`,
/// `:17569-17580`) replaces the GameMode base as-is; then +1 for For the
/// Worthy (`getGoodWorld`, the legendary 4) (`c0148`).
fn hud_difficulty(
    game_mode: i32,
    difficulty_override: Option<f32>,
    for_the_worthy: bool,
) -> f32 {
    let base = difficulty_override.unwrap_or(match game_mode {
        1 => 2.0,
        2 => 3.0,
        _ => 1.0,
    });
    if for_the_worthy {
        base + 1.0
    } else {
        base
    }
}

/// `Main.cs:47342-47358`: the layer-14 remote-player health-bar gate and
/// anchor — `k != myPlayer && active && !ghost && !dead && !invis &&
/// statLife != statLifeMax2`, drawn at `Bottom + netOffset + (0, gfxOffY)`
/// with `+10` under `HealthBarDrawSettings == 1` (the port's constant) and
/// `-20` under `== 2`. Returns `(X, Y, filled_width)` — `X` is the bar centre
/// in world pixels, `Y` the strip's top (`Main.DrawHealthBar`,
/// `:22328-22340`). The port's `PlayerNet` snapshots are active by
/// construction; `dead` gates the death state (`c0138`), `control_flags_b`
/// bit 6 is `ghost` (`MessageBuffer.cs:1041`) and buff 10 is `invis`
/// (`Player.cs:10064-10067`).
fn remote_player_health_bar(
    rp: &crate::net::PlayerNet,
    settings: u8,
) -> Option<(f32, f32, i32)> {
    let ghost = rp.control_flags_b.get(6);
    let invis = rp.has_live_buff(10);
    if rp.dead || ghost || invis || settings == 0 {
        return None;
    }
    let offset_y = match settings {
        1 => 10.0,
        2 => -20.0,
        _ => return None,
    };
    let hitbox = crate::combat_text::Rect {
        x: rp.x,
        y: rp.y,
        width: crate::player::WIDTH,
        height: crate::player::HEIGHT,
    };
    let life_max = remote_life_max(rp);
    let bar = crate::combat_text::health_bar_rect(hitbox, rp.hp, life_max)?;
    let x = rp.x + rp.off_x + crate::player::WIDTH * 0.5;
    let y = rp.y + rp.off_y + crate::player::HEIGHT + offset_y;
    Some((x, y, bar.width as i32))
}

/// A07-0154 — FNV-1a fold of one remote peer's drawn snapshot into the G6
/// world key: `render/tiles.rs::remote_draw_player` rebuilds the peer's full
/// `Player` from the `PlayerNet` fields (`Player.cs:3840` HeldItem,
/// `:37092` UpdateVisibleAccessories, `4 PlayerInfo` looks, `5 PlayerInventory`
/// armour/dye rows), so every one of those inputs must invalidate the cached
/// range. Inventory slots walk a fixed order (HashMap order is random).
fn mix_remote_player(h: &mut u32, rp: &crate::net::PlayerNet) {
    let mut mix = |h: &mut u32, v: u32| {
        for b in v.to_le_bytes() {
            *h = (*h ^ b as u32).wrapping_mul(0x0100_0193);
        }
    };
    let rgb = |c: crate::net::Rgb| (c.0 as u32) | ((c.1 as u32) << 8) | ((c.2 as u32) << 16);
    mix(h, rp.id);
    mix(h, (rp.x + rp.off_x).to_bits());
    mix(h, (rp.y + rp.off_y).to_bits());
    mix(h, rp.leg_frame);
    mix(h, rp.body_frame);
    mix(h, rp.hp as u32);
    mix(h, rp.vx.to_bits());
    mix(h, rp.vy.to_bits());
    mix(h, rp.facing as u32);
    mix(h, rp.on_ground as u32);
    mix(h, rp.immune_alpha as u32);
    mix(h, rp.dead as u32);
    mix(h, rp.team as u32);
    mix(h, rp.skin_variant as u32 | ((rp.voice_variant as u32) << 8));
    mix(h, rp.hair as u32 | ((rp.hair_dye as u32) << 8));
    mix(
        h,
        rp.hide_visible_accessory as u32 | ((rp.hide_misc as u32) << 16),
    );
    mix(h, rgb(rp.hair_color));
    mix(h, rgb(rp.skin_color));
    mix(h, rgb(rp.eye_color));
    mix(h, rgb(rp.shirt_color));
    mix(h, rgb(rp.under_shirt_color));
    mix(h, rgb(rp.pants_color));
    mix(h, rgb(rp.shoe_color));
    mix(h, rp.brain_of_confusion_dodge_animation_counter as u32);
    // Functional + vanity armour rows (59..=78) and dyes (79..=88).
    for slot in 59i16..89 {
        let (kind, stack, prefix) = rp
            .inventory
            .get(&slot)
            .map_or((0i16, 0i16, 0u8), |it| (it.kind, it.stack, it.prefix));
        mix(h, kind as u16 as u32);
        mix(h, (stack != 0) as u32 | ((prefix as u32) << 8));
    }
    // Held item (`Player.HeldItem` = inventory[selectedItem], `Player.cs:3840`).
    let sel = rp.selected.min(58) as i16;
    let (kind, stack, prefix) = rp
        .inventory
        .get(&sel)
        .map_or((0i16, 0i16, 0u8), |it| (it.kind, it.stack, it.prefix));
    mix(h, kind as u16 as u32);
    mix(h, (stack != 0) as u32 | ((prefix as u32) << 8));
}

/// `Main.DrawInterface_14_EntityHealthBars`'s player loop (`Main.cs:47342-47358`):
/// each remote peer's bar draws `Main.DrawHealthBar`'s slices
/// (`combat_text::bar_slices`) at `stealth * Lighting.Brightness` alpha
/// (`c0138`).
#[allow(clippy::too_many_arguments)]
fn draw_remote_player_health_bars(
    r: &mut tr_render::SpriteRenderer,
    lookups: &assets::Lookups,
    remote_players: &std::collections::HashMap<u32, crate::net::PlayerNet>,
    light: &tr_core::lighting::LightMap,
    style: &LightStyle,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    reversed_gravity: bool,
) {
    let settings = crate::ui::bars::HEALTH_BAR_DRAW_SETTINGS;
    if settings == 0 {
        return;
    }
    let (Some(hb1), Some(hb2)) = (
        lookups.ui_health_bar1.as_ref(),
        lookups.ui_health_bar2.as_ref(),
    ) else {
        return;
    };
    // `Main.cs:47342`: `for (int k = 0; k < 255; k++)` walks the slots in
    // ascending index order; a `HashMap`'s iteration order is randomized per
    // process, so the peers are sorted by slot id for a deterministic draw
    // order (c1534/c1535).
    let mut ordered: Vec<&crate::net::PlayerNet> = remote_players.values().collect();
    ordered.sort_by_key(|rp| rp.id);
    for rp in ordered {
        let Some((wx, wy, bar_w)) = remote_player_health_bar(rp, settings) else {
            continue;
        };
        let ratio = rp.hp as f32 / remote_life_max(rp) as f32;
        let rgb = crate::combat_text::bar_color(ratio);
        // `Lighting.Brightness((int)((position.X + width/2)/16f),
        // (int)((position.Y + height/2 + gfxOffY)/16f))` — the remote
        // `gfxOffY` is unported and stays 0.
        let tx = ((rp.x + crate::player::WIDTH * 0.5) / TILE_PX) as i32;
        let ty = ((rp.y + crate::player::HEIGHT * 0.5) / TILE_PX) as i32;
        let raw = light.get(tx, ty);
        let brightness = style.brightness * (raw[0] + raw[1] + raw[2]) / 3.0;
        // `DrawHealthBar`'s `num5 = num5 * alpha * 0.95f` + channel clamps.
        let a = rp.stealth * brightness * 0.95;
        let color = [
            (rgb[0] as f32 / 255.0 * a).clamp(0.0, 1.0),
            (rgb[1] as f32 / 255.0 * a).clamp(0.0, 1.0),
            (rgb[2] as f32 / 255.0 * a).clamp(0.0, 1.0),
            a.clamp(0.0, 1.0),
        ];
        let sx = (wx - camera.x) * zoom + screen.x * 0.5 - 18.0 * zoom;
        let sy_raw = (wy - camera.y) * zoom + screen.y * 0.5;
        // `Main.DrawHealthBar` (`Main.cs:22342-22346`, A07-0162): with the local
        // player's `gravDir == -1` (and `noFlip` false at the remote call
        // sites) the world Y mirrors about `screenHeight` in pre-zoom
        // coordinates, then the zoom matrix maps it — the same formula as
        // `entities::health_bar_screen_y` / `combat_text::screen_base_y` /
        // `popup_text::screen_origin`.
        let sy = if reversed_gravity && zoom > 0.0 {
            let raw_y = wy - camera.y;
            let half_zoom_y = screen.y * 0.5 / zoom;
            let translation_y = (screen.y * 0.5 - half_zoom_y).round_ties_even();
            (screen.y - raw_y - 2.0 * translation_y - half_zoom_y) * zoom
        } else if reversed_gravity {
            screen.y - sy_raw
        } else {
            sy_raw
        };
        for (is_hb1, src_x, dst_x, width) in crate::combat_text::bar_slices(bar_w) {
            let sheet = if is_hb1 { hb1 } else { hb2 };
            let uv = lookups.health_bar_uv(
                sheet,
                src_x,
                0,
                width,
                crate::combat_text::BAR_HEIGHT as u32,
            );
            r.push_ui_sprite(
                [sx + dst_x as f32 * zoom, sy],
                [width as f32 * zoom, crate::combat_text::BAR_HEIGHT * zoom],
                uv,
                color,
            );
        }
    }
}

/// The minimap map-icon frame (`Main.cs:55537-55544` + `:55703`): the
/// transform-space top-left `(num12, num13)` and the sub-tile offset
/// `(num10, num11)` folded with `Main.MapScale` (`:55309-55329`). Returns
/// `(map_position_tiles, map_offset_px, map_scale_px, panel_rect_px)`.
fn minimap_icon_frame(
    view_center: [f32; 2],
    minimap_scale: f32,
    map_scale: f32,
    origin_raw: [f32; 2],
) -> ([f32; 2], [f32; 2], f32, [f32; 4]) {
    // `Main.cs:57031-57038`: `mapMinimapScale` is clamped to `0.2..=3` first
    // and the clamped `num5` feeds the window, the sub-tile offset and the
    // returned scale alike.
    let s = minimap_scale.clamp(0.2, 3.0);
    let win = 240.0 / s;
    let left = view_center[0].floor() - win * 0.5;
    let top = view_center[1].floor() - win * 0.5;
    let sub = [
        -(view_center[0] - view_center[0].floor()) * s,
        -(view_center[1] - view_center[1].floor()) * s,
    ];
    (
        [left, top],
        [
            (origin_raw[0] + sub[0]) * map_scale,
            (origin_raw[1] + sub[1]) * map_scale,
        ],
        s * map_scale,
        crate::ui::minimap::scale_rect(
            [origin_raw[0], origin_raw[1], 240.0, 240.0],
            map_scale,
        ),
    )
}

/// `IngameFancyUI.Draw`'s layer-12 return value for the in-world virtual
/// keyboard (`IngameFancyUI.cs:190-203`): `Main.screenWidth >= 1705 ||
/// !PlayerInput.UsingGamepad`. `true` lets the interface layer walk continue
/// past layer 12 (the HUD layers 13..41 still draw; the keyboard is layer 12).
/// `screen_w` is the physical backbuffer width (`Main.screenWidth` at layer 12,
/// unscaled); the port has no gamepad input (`using_gamepad` false). c1726.
fn fancy_keyboard_continues_layers(screen_w: f32, using_gamepad: bool) -> bool {
    screen_w >= 1705.0 || !using_gamepad
}

/// `Player.HasUnityPotion` (`Player.cs:42703-42723`): a Unity Potion (item
/// 2997, stack > 0) in `inventory[0..58]` — the 50-slot grid plus the coin and
/// ammo rows — or in the void vault (`bank4`) while `useVoidBag()` holds.
/// A07-0036.
pub(crate) fn has_unity_potion(
    inventory: &[crate::item::ItemSlot],
    coins: &[crate::item::ItemSlot],
    ammo: &[crate::item::ItemSlot],
    vault: Option<&crate::bank::BankStore>,
) -> bool {
    inventory
        .iter()
        .chain(coins)
        .chain(ammo)
        .any(|s| s.kind == 2997 && s.count > 0)
        || vault.is_some_and(|v| v.iter().any(|s| s.kind == 2997 && s.count > 0))
}

/// `Player.TakeUnityPotion` (`Player.cs:42725-42755`): decrement the first
/// Unity Potion in `inventory[0..58]`, else in the void vault (`Some` only
/// while `useVoidBag()` holds). A07-0036.
pub(crate) fn take_unity_potion_from(
    inventory: &mut [crate::item::ItemSlot],
    coins: &mut [crate::item::ItemSlot],
    ammo: &mut [crate::item::ItemSlot],
    vault: Option<&mut crate::bank::BankStore>,
) {
    fn take(slots: &mut [crate::item::ItemSlot]) -> bool {
        for slot in slots.iter_mut() {
            if slot.kind == 2997 && slot.count > 0 {
                slot.count -= 1;
                if slot.count == 0 {
                    *slot = crate::item::EMPTY_SLOT;
                }
                return true;
            }
        }
        false
    }
    if take(inventory) || take(coins) || take(ammo) {
        return;
    }
    if let Some(vault) = vault {
        take(vault);
    }
}

impl App {
    /// The buff bar's cancel gate — `Main.mouseRight && Main.mouseRightRelease`
    /// (`Main.cs:44478`) with the vanilla's end-of-draw latch recompute
    /// (`:64169-64176`: `mouseRightRelease = !mouseRight`). Called once per
    /// interface draw; the conjunction is true only on the press frame
    /// after a released frame, never while held.
    pub(crate) fn buff_cancel_gate(&mut self) -> bool {
        let gate = self.place_down && self.ui_right_release_latch;
        self.ui_right_release_latch = !self.place_down; // `:64169-64176`
        gate
    }

    /// `Main.cs:62150-62153`: the fullscreen map's draw head —
    /// `talkNPC >= 0 || sign >= 0 || (playerInventory &&
    /// !CaptureManager.Instance.Active)` → `Player.ToggleInv()`. The C# runs
    /// this every draw, ahead of `DrawMap`; `ToggleInv`'s FIRST arm is
    /// `if (Main.mapFullscreen) { Main.mapFullscreen = false; ... }`
    /// (`Player.cs:4972-4981`), so with the map already open the call closes
    /// THE MAP and leaves the dialog/inventory as they are.
    /// (The earlier port inverted this — it kept the map and cleared
    /// `talk_npc`/`npc_chat_text`/`inventory_open`; audit #187 F2.)
    /// The capture gate's `!Active` arm keeps the inventory while a capture
    /// renders the interface; the sign editor has no port state.
    pub(crate) fn close_dialog_behind_fullmap(&mut self) {
        if !self.settings.map_enabled || !self.map.as_ref().is_some_and(|m| m.open) {
            return;
        }
        let dialog_open = self.talk_npc.is_some();
        let inv_open = self.inventory_open && !self.capture.interface.active;
        if dialog_open || inv_open {
            // `Player.cs:4967-4976`: close the MAP (`releaseInventory = false`
            // is the unported sign-editor latch) and play Menu_Close; the
            // dialog/inventory state is deliberately left alone.
            if let Some(m) = self.map.as_mut() {
                m.set_open(false);
            }
            self.audio.play_menu("Menu_Close"); // `SoundEngine.PlaySound(11)`
        }
    }

    /// `Player.TakeUnityPotion` (`Player.cs:42725-42755`): decrement the first
    /// Unity Potion in `inventory[0..58]`, else in the void vault when
    /// `useVoidBag()` holds. A07-0036.
    pub(crate) fn take_unity_potion(&mut self) {
        let void = crate::chest::use_void_bag(self);
        let vault = if void {
            self.player.as_mut().map(|p| &mut p.banks[3])
        } else {
            None
        };
        take_unity_potion_from(
            &mut self.inventory,
            &mut self.equip.coins,
            &mut self.equip.ammo,
            vault,
        );
    }

    /// The fullscreen-map Unity Potion warp (`Main.cs:57530-57537`):
    /// `mouseLeftRelease = false; mapFullscreen = false;` then
    /// `Player.UnityTeleport(position + (target.Bottom - Bottom))` and
    /// `Player.TakeUnityPotion()`. A07-0036.
    pub(crate) fn unity_map_warp(&mut self, x: f32, y: f32) {
        self.ui_left_press = false;
        self.map_left_press = false;
        if let Some(m) = self.map.as_mut() {
            m.set_open(false);
        }
        // `Player.UnityTeleport` (`Player.cs:42757-42768`): netMode 0 teleports
        // locally with style 3; otherwise `NetMessage.SendData(65, -1, -1,
        // null, 2, whoAmI, x, y, 3)` (kind 2 to the server).
        if matches!(self.net, crate::app::NetRole::Off) {
            if let Some(p) = self.player.as_mut() {
                p.teleport_style_with_extra(x, y, 3, 0);
            }
        } else {
            self.send_player_teleport_65(x, y, 3, 2, None);
        }
        self.take_unity_potion();
    }

    /// The draw region, verbatim from the pre-snapshot locals through the
    /// present: one borrow region as landed (the 55-field destructure and
    /// the gpu/renderer gate move with it unchanged). Returns the frame's
    /// render/tile stats for the orchestrator's epilogue.
    pub(super) fn draw_region(
        &mut self,
        now: Instant,
        dt: f32,
        anim_time: f32,
        screen: Vec2,
        m_h: f32,
    ) -> Option<(tr_render::sprite::RenderStats, TileDrawStats)> {
            // `Main.DoDraw`'s `fpsCount++` (`Main.cs:63452`): the adaptive
            // `gfxQuality` window counts DRAWN frames. `DoDraw` is separate
            // from the update-side capture gate (`:17161-17165`), so the
            // count keeps accumulating while capturing/unfocused; `TR_SHOT`
            // pins one drawn frame to 60 (the dt-pinned harness clock).
            self.gfx_quality
                .note_drawn_frame(if self.shot_path.is_some() { 60 } else { 1 });
            // `Main.DoDraw`'s `_rainbowBoulderMusicFramesCounter` tick
            // (`Main.cs:63530-63534` decrement at the draw head, `:33516`
            // reset to 6 while a 1047 RainbowBoulder passes the
            // `DrawProjectiles` filter — `:22615-22621` active && !hide &&
            // drawLayer == 0): one call per draw frame, so
            // `ShouldPlayRainbowBoulderMusic` (`:3229`) gates the 102/103
            // music arm in the next `UpdateAudio`.
            let drew_rainbow_boulder = self.projectiles.slots().iter().any(|p| {
                p.active
                    && p.kind == crate::projectile::RAINBOW_BOULDER
                    && !p.hide
                    && p.draw_layer == 0
            });
            self.music.count_rainbow_boulder_draw(drew_rainbow_boulder);
            // l8-assets L8-3 — the previous frame's draw recorded any tile/wall
            // type that was placed after the atlas build. Repack the world half
            // now, before the renderer is borrowed (the C# loads the image
            // inline at first draw: `TileDrawing.cs:531-533`,
            // `WallDrawing.cs:118`).
            // `Mount.cs:5820`: the Fairy Queen dev-name colour switch reads
            // `Main.player[whoAmI].name` (`app.player_name`).
            crate::render::player_layers::set_fairy_player_name(&self.player_name);
            self.ensure_world_sheets();
            // `Main.UpdateMenu`'s clock/background rerolls + `Main.DrawMenu`'s
            // surface-bottom camera anchor (`Main.cs:19873-19993`,
            // `:48230-48248`): the title world advances on the fast menu clock
            // and the horizon sits at the backbuffer bottom, exactly like the
            // C# front end. Must run before any sky/background read of
            // `world.time` or `camera`.
            // A07-0003 / `Main.cs:17441-17443`, `:63822-63835`: only
            // `Main.gameMenu` runs `UpdateMenu`/`DrawMenu` and returns before
            // the world pass. The in-world virtual keyboard is a
            // `Main.InGameUI` overlay (`IngameFancyUI.cs:86-160`) that never
            // sets `gameMenu`, so it is excluded from `is_front` and from
            // `menu_background_update` below.
            let in_world_keyboard = is_in_world_keyboard(self.front.as_ref());
            self.menu_background_update(screen, dt, in_world_keyboard);
            // `Main.PreDrawMenu` / `PlayerInput.SetZoom_UI`
            // (`Main.cs:52283-52296`, `PlayerInput.cs:2502-2505`): the whole
            // `gameMenu` UI — the legacy lobby **and** the 888 `ui` screens —
            // lays out on the logical grid, and the physical pointer divides
            // back into it. `screen` here is the renderer's logical backbuffer
            // (already the chosen internal resolution while fullscreen).
            let is_front = self.menu.is_some() || (self.front.is_some() && !in_world_keyboard);
            // The fullscreen map lays out in physical pixels (it is a
            // separate `UIScaleMatrix` run, ANALYSIS "UI scale"); the HUD and
            // its overlays only ride `Main.UIScale` while the map is shut.
            let fullscreen_map_open = self.map.as_ref().is_some_and(|m| m.open);
            // K10-6: in-world the HUD lays out on the `Main.UIScale` logical
            // grid (`PlayerInput.SetZoom_UI`'s `screenWidth/Height =
            // original / UIScale`); the renderer scales the UI/map ranges by
            // the same factor. The front end keeps its own `front_ui_scale`
            // + `screen_override` path.
            let ui_scale = if is_front {
                self.front_ui_scale()
            } else if fullscreen_map_open {
                1.0
            } else {
                self.settings.applied_ui_scale(screen.x, screen.y)
            };
            let ui_screen = ui_zoom_scaled(screen, ui_scale);
            let ui_mouse = if crate::env::mouse_pin().is_some() {
                self.mouse_pos
            } else {
                // `PlayerInput.SetZoom_Scaled` (`:2581-2586`): `Main.mouseX/Y`
                // goes through an `(int)` cast — same truncation as
                // `App::hud_pointer` (a13-mod-03-2/3).
                ui_zoom_scaled(self.mouse_pos, ui_scale)
            };
            // K10-7: the fancy-UI overlays (achievements / debug) are drawn
            // AFTER the HUD and re-paint the cursor over them; only then is
            // the layer-36 cursor suppressed and the tail pass emitted. In
            // normal play the cursor stays at layer 36, under the carried
            // mouse item (layer 38, K10-2).
            // A07-0175 / A08-0135: the emote wheel opens through
            // `IngameFancyUI.OpenUIState` (`Main.cs:43537`) -> `Main.inFancyUI`,
            // so layer 12 (`Main.cs:47386-47389`) returns false under it too.
            // Its state draws inside `ui::draw_hud` like the bestiary (which
            // early-returns after the bars / DrawMouseOver / cursor), so
            // `fancy_ui_open` keeps only the exclusive overlays whose state is
            // painted by the fancy tail; `in_fancy_ui_stop` is the full
            // layer-12 stop predicate for the layers after 12.
            let fancy_ui_open = self.achievements_open
                || self.debug_commands_open
                || self.debug_loadouts_open;
            let in_fancy_ui_stop = fancy_ui_open || self.emotes.menu_open;
            // `Main.cs:63515-63516`: `lastMouseInterface = mouseInterface;
            // mouseInterface = false` at the DoDraw head; the layer-13 toast
            // hover re-claims `mouseInterface` (`InGamePopups.cs:124`).
            self.notifications.hovered = false;
            // K10-6 review P2: `Player.mouseInterface` includes the open
            // inventory/chest/bank/craft panels, not only the closed hotbar.
            // Snapshot it before the field destructure (a whole-`self` call
            // cannot run inside the borrow region).
            let mouse_interface_now = self.mouse_interface_now();
            // `PlayerInput.IgnoreMouseInterface` for the toast's `OnMouseOver`
            // gate (`InGamePopups.cs:120`) — snapshotted before the field
            // destructure (same reason as `mouse_interface_now`).
            let ignore_mouse_interface = self.ignore_mouse_interface();
            // S1-G-13: `Main.Draw`'s `EnsureRenderTargetContent` head call
            // (`Main.cs:61644`, `:59779-59785`) — allocate/refresh the
            // render-target family (`Main.InitTargets`, `:59787-59843`)
            // when absent or stale. The port runs HiDef
            // (the non-XNA default, `Main.cs:67047`) with
            // `SupportWideScreen = false` (`:67046`). Allocation only: no
            // draw pass consumes the layers yet — the frame path below is
            // unchanged (ANALYSIS "The render-target family (S1-G-13)").
            if let Some(gpu) = self.gpu.as_ref() {
                if !tr_render::RenderTargetFamily::ensure(
                    &mut self.targets,
                    &gpu.device,
                    gpu.config.format,
                    (gpu.config.width, gpu.config.height),
                    true,
                    false,
                    tr_render::RENDER_TARGET_MAX_HIDEF,
                ) {
                    // A07-0137 / `Main.cs:59830-59842`: the `InitTargets`
                    // catch arm. The layout does not fit the device's
                    // `max_texture_dimension_2d`, so `ensure` dropped the
                    // family instead of letting wgpu abort in `create_texture`:
                    // fall back to Retro lighting + map off and persist it
                    // (`SaveSettings`, `:59834`). The guard makes the fallback
                    // save once instead of every frame. The OOM half of the C#
                    // catch stays unported (wgpu has no catchable allocation
                    // error — ANALYSIS "The render-target family").
                    let retro = tr_core::lighting::LightMode::Retro;
                    if self.light_mode != retro || self.settings.map_enabled {
                        self.light_mode = retro;
                        // `LightMode::ALL` port ordinal: Color 0, White 1,
                        // Retro 2, Trippy 3 (loop.rs:4846).
                        self.settings.light_mode = 2;
                        self.settings.map_enabled = false;
                        // `Lighting.Mode` setter (`Lighting.cs:29-61`): reset
                        // the render counts and clear the previous engine
                        // (same pair as `apply_settings`, settings_ui.rs:236-249).
                        self.layer_render_count = 0;
                        self.render_now = false;
                        if let Some(engine) = self.legacy_light.as_mut() {
                            engine.set_mode(retro);
                            engine.clear();
                        }
                        self.world_key = None;
                        let _ = self.settings.save(); // `Main.SaveSettings()` (:59834)
                    }
                }
            }
            // fix/player-motion-blur: the draw reads the RAW fixed-step
            // position, exactly like the C#. `Main.DrawPlayers` hands
            // `player.position` to the renderer (`Main.cs:22298` →
            // `LegacyPlayerRenderer.DrawPlayerFull`, the final draw at
            // `LegacyPlayerRenderer.cs:468-475` is `position + netOffset +
            // (0, gfxOffY)` — no blend with `oldPosition`), and the layers
            // truncate the screen position to whole pixels per component
            // (`(int)(drawinfo.Position.X - Main.screenPosition.X + ...)` —
            // `PlayerDrawLayers.cs:1907/1939`). `Main.screenPosition` is
            // itself `(int)`-truncated at draw time
            // (`DoDraw_UpdateCameraPosition`, `Main.cs:62646-62647`, ported in
            // `world_sim::camera::update_camera_at_draw`). The port's old
            // `Player::interpolated(residual)` blend was invented: it moved
            // the sprite to sub-pixel positions BETWEEN the snapped integer
            // camera steps, so every rendered frame re-rasterised the
            // nearest-sampled art on a shifted grid — the "character smears
            // during any movement" bug. C# motion is a 60 Hz whole-pixel
            // step; the render is now the same. `gfxOffY` stays a separate
            // draw offset (`draw_player`'s `gfx_off_y`), not baked into `y`.
            // The dead player renders nothing until the respawn (vanilla draws
            // no corpse); the hardcore ghost draws its own sheet in the
            // post-projectile player pass (W4-c46 + A07-0158,
            // `draw_post_projectile_players_and_npcs`).
            // W4-d115 wiring round — `LegacyPlayerRenderer.cs:433-448`:
            // `shadowDodgeCount` steps ±1 per DRAW frame (cap 30/floor 0,
            // keyed on the buff-scan `shadowDodge` flag). The C# mutates
            // the live Player inside the renderer; the port steps the
            // live field here, before the render clone below, so the
            // clone, the G6 key and the ghost draw all read the stepped
            // value. Dead non-ghost players still step the counter every draw
            // frame (`LegacyPlayerRenderer.cs:437-452` has no dead guard; only
            // the ghost branch at `:274-283` skips it), so only `ghost` holds —
            // the sim tick and the respawn never touch it (writer census: the
            // renderer is the field's ONLY writer).
            if let Some(p) = self.player.as_mut().filter(|p| !p.ghost) {
                p.step_shadow_dodge_draw_counter();
            }
            // A5 C0179/C0180: set the draw-set transient directly on the live
            // `Player` instead of deep-cloning it every drawn frame. C# hands
            // `Main.player[]` references to the renderer
            // (`LegacyPlayerRenderer.cs:34-40`, `Main.cs:22725`); the field is
            // draw-only and not part of `Player::render_key`.
            if let Some(p) = self.player.as_mut() {
                p.selected_drawn_projectile = if !p.dead && p.held_proj >= 0 {
                    self.projectiles
                        .slots()
                        .get(p.held_proj as usize)
                        .map(|q| crate::render::player_layers::SelectedDrawnProjectile {
                            active: q.active,
                            kind: q.kind as i32,
                            ai1: q.ai[1],
                        })
                } else {
                    None
                };
            }
            // The body rows — the item-use rows included — are all computed by
            // `Player::update_frames` (`PlayerFrame()`) inside the fixed step.
            let player_key = self.player.as_ref().filter(|p| !p.dead).map_or(0, |p| {
                let mut k = p.render_key();
                // W4-d115 wiring round: while the shadow-dodge ghosts
                // draw, their two `Next(-10,11)` alpha rolls are pinned
                // per frame (the sparkle-seed convention), so the frame
                // count changes the cached range's pixels — it rides the
                // key only while the counter is live (the vine-grid gate
                // convention: a ghost-free frame keeps the pre-wiring
                // key bit-for-bit).
                if p.shadow_dodge_count > 0.0 {
                    k ^= (self.frame_count as u32).wrapping_mul(0x2545_F491);
                }
                k
            });
            // `NPC.GetNPCColorTintedByBuffs`'s Hunter-potion floor
            // (`NPC.cs:92370-92399`) keys on the perspective player's
            // `detectCreature` (`:92277-92280`): the potion gain/loss must
            // rebuild the cached world range (`npc::render_key` folds
            // `npc_hunter_tint::hunter_key` while it is armed).
            let npc_key = npc::render_key(
                &self.npcs,
                self.player
                    .as_ref()
                    .is_some_and(|p| !p.dead && p.detect_creature),
            );
            let mut stats = tr_render::sprite::RenderStats::default();
            let mut tile_stats = self.tile_stats;

            // The chest-rename editor's per-frame reads — `Main.editChest`
            // (`Main.cs:1747`), `Main.npcChatText`'s editor copy
            // (`UIVirtualKeyboard.cs:1061-1067`) and the stored `Chest.name`
            // (`ChestUI.cs:115-122`, the `WorldChest` entity's own field since the
            // M6-SAVE-1 phase-3 fold) — parked before the draw site's field
            // borrows (the keyboard session owns the editor state; the name
            // reads the entity directly so the borrow stays field-scoped).
            let chest_editing = self.chest_editing();
            // A10-0068 — `Main.editSign`: the in-world keyboard session OR the
            // short-screen inline `InputTextSign` editor (`App::sign_inline`).
            // The HUD branch owns the dialog's Save/caret draw for the inline
            // editor (`front` is `None` there).
            let sign_editing = self.sign_editing();
            let chest_edit_text = self.chest_edit_text().to_string();
            let chest_open = self.open_container();
            let chest_stored_name = crate::chest::stored_name(&self.world_chests, chest_open).to_string();
            // `Chest.item.Length` (`ChestUI.cs:376-377`) — the open chest's own
            // per-chest slot count from the file (`Chest.maxItems`), the default
            // 40 for every port-created chest.
            let chest_max_items = crate::chest::chest_max_items(&self.world_chests, chest_open);
            // `Main.DrawPVPIcons`'s state block, snapshotted before the disjoint
            // borrow below (it reads `self.player` / `self.net`).
            let pvp_icon_state = self.pvp_icon_state();
            // The team-based-spawns seed gate (`TeamBasedSpawnMapLayer.cs:10`)
            // and the vampire-seed — snapshotted before the disjoint borrows.
            let team_based_spawns = self
                .world
                .micro_seeds
                .contains(tr_core::seeds::MicroSeedFlags::TEAM_BASED_SPAWNS);
            // `Main.cs:62150-62153`: the fullscreen map's draw head closes
            // the inventory / NPC dialog / sign via `ToggleInv` when any is
            // open — every drawn frame, BEFORE `DrawMap` (`:62155`), so the
            // pylon scan below reads the post-close state like the C#.
            self.close_dialog_behind_fullmap();
            // `Main.PylonSystem.Pylons` (`TeleportPylonsMapLayer.cs:32`): the map
            // layers read the live network. The scan walks the TE book, so it stays
            // off the per-frame path unless the map or the minimap or the style-2
            // overlay (`Main.cs:57143`'s same `MapIcons.Draw`) is drawing.
            let map_layer_pylons = if (self.map.as_ref().is_some_and(|m| m.open)
                || (self.settings.map_enabled && (self.map_style == 1 || self.map_style == 2)))
                && !crate::env::no_hud()
            {
                tr_core::pylons::scan_pylons(&self.world)
            } else {
                Vec::new()
            };
            // The buff bar's inputs (`Main.DrawInterface_Resources_Buffs`,
            // `Main.cs:43203`): the cancel gate is `Main.mouseRight &&
            // Main.mouseRightRelease` (`:43333`). The vanilla latch is
            // recomputed at the END of every interface draw (`:62458-62465`:
            // false while held, true otherwise), so the conjunction fires on
            // the PRESS frame after a released frame and never while held.
            // The port mirrors the latch (`ui_right_release_latch`, updated
            // per draw below — the button state cannot change mid-draw, so
            // the head-of-draw update equals the C#'s tail-of-draw one); the
            // bare release edge the port used fired one frame late, on the
            // RELEASE frame. The vampire-seed gate (`Main.vampireSeed`)
            // drives the duration hides (`:43298`). The removals drain in
            // the tick.
            let _right_release_edge = std::mem::take(&mut self.ui_right_release);
            let buff_right_click = self.buff_cancel_gate();
            // `Main.mouseLeftRelease` — the achievement popup's click gate
            // (`InGamePopups.cs:125`: `if (!Main.mouseLeft ||
            // !Main.mouseLeftRelease) return;`). `Main.mouseLeftRelease` is
            // `!Main.mouseLeft` of the PREVIOUS frame (`Main.cs:64161-64168`
            // sets it at the draw tail), so the conjunction is true on the
            // first HELD frame after a released frame — the PRESS edge, never
            // the release event (`ui_left_release` is only written on the
            // button-UP event, loop.rs:1301). `capture_left_release` is the
            // frame head's snapshot of exactly that vanilla latch
            // (`frame.rs:406`); `mine_down` is the live button (a13-draw-02-1).
            let _left_release_edge = std::mem::take(&mut self.ui_left_release);
            let left_press = self.mine_down && self.capture_left_release;
            let vampire_seed = self
                .world
                .micro_seeds
                .contains(tr_core::seeds::MicroSeedFlags::VAMPIRISM);
            // `Player.hideVisibleAccessory` (`Player.cs:1708`) — snapshotted for the
            // same reason (the accessory ticks, `Main.cs:41425-41460`).
            let hide_visible_accessory = self
                .player
                .as_ref()
                .map(|p| p.hide_visible_accessory)
                .unwrap_or([false; 10]);
            // The misc-page tick inputs (`Main.cs:41226-41283`, W4-g21 batch 2).
            let hide_misc = self.player.as_ref().map(|p| p.hide_misc).unwrap_or([false; 8]);
            let unlocked_super_cart = self.player.as_ref().is_some_and(|p| p.unlocked_super_cart);
            let enabled_super_cart = self.player.as_ref().is_some_and(|p| p.enabled_super_cart);
            // The hotbar-lock + builder-accessory icon inputs (`Main.cs:42479-42596`,
            // W4-g21 batch 5 hosts 71/72/73).
            let hb_locked = self.player.as_ref().is_some_and(|p| p.hb_locked);
            let unlocked_biome_torches =
                self.player.as_ref().is_some_and(|p| p.unlocked_biome_torches);
            let using_biome_torches =
                self.player.as_ref().is_some_and(|p| p.using_biome_torches());
            let tile_replacement_enabled =
                self.player.as_ref().is_some_and(|p| p.tile_replacement_enabled());
            let info_acc_mech_show_wires =
                self.player.as_ref().is_some_and(|p| p.info_acc_mech_show_wires);
            let ruler_line = self.player.as_ref().is_some_and(|p| p.ruler_line);
            let ruler_grid = self.player.as_ref().is_some_and(|p| p.ruler_grid);
            let auto_actuator = self.player.as_ref().is_some_and(|p| p.auto_actuator);
            let auto_paint = self.player.as_ref().is_some_and(|p| p.auto_paint);
            // `Main.ActivePlayerFileData.Player.difficulty` for the world-select
            // grey-out (`UIWorldSelect.cs:179`) — snapshotted before the disjoint
            // borrow below (it reads the active character's difficulty).
            let active_difficulty = self.active_player_difficulty();
            // A5 C0181 / `Main.cs:42800-42806`: the frame-head snapshots of the
            // `Recipe.UpdateRecipeList` gates needed before the field
            // destructure, so the draw-side rebuild can skip the states where
            // C# does not call it (reforge/anchor/CreativeMenu).
            let tile_entity_anchor_in_use_pre =
                self.net_te_anchors.contains_key(&(self.local_id as u8));
            let journey_menu_enabled_pre = active_difficulty == 3
                && !ui::journey::blocked(
                    self.talk_npc.is_some(),
                    tile_entity_anchor_in_use_pre
                        || self
                            .player
                            .as_ref()
                            .map_or(crate::bank::CHEST_CLOSED, |p| p.chest)
                            != crate::bank::CHEST_CLOSED,
                    self.crafting_open,
                )
                && self.journey.enabled;
            // `NewCraftingUI.cs:486-489`'s toggle-shift gate — snapshotted here
            // for the same reason as `active_difficulty` (a whole-`self` call
            // inside the field destructure below is E0502).
            let craft_toggle_shift = ui::crafting::journey_toggle_shift(
                active_difficulty,
                self.talk_npc.is_some(),
            );
            // S1-G-1 wave D: the void lens's `Update` gate
            // (`TileDrawing.cs:8717`, `!Main.gamePaused`) — snapshotted before
            // the field destructuring (the pass borrows `entity_lights` mutably).
            let game_paused_for_specials = self.game_paused;
            // `Main.dayRate` (`Main.cs:6482-6508`): the Journey
            // `ModifyTimeRate`/`FreezeTime` fold (`weather_day_rate`), read by
            // the draw-side `cloudAlpha`/`cloudBGAlpha` ramps; snapshotted
            // before the field destructure (`c0131`).
            let folded_day_rate = crate::world_sim::weather::weather_day_rate(self);
            // W4-f6 wiring: the dust spawn ctx for the draw-side emitters
            // (lava bubbles + pylon/void-lens) — snapshotted before the
            // destructure (it reads camera/zoom, which the block borrows).
            let draw_spawn_ctx = self.spawn_ctx();
            // W4-g56 — `Main.DrawProjDirect`'s per-lens
            // `TryInteractingWithVoidLens` call (`Main.cs:27924`): the
            // draw-time interaction pass runs here (the right-press toggle
            // fires inside it, exactly like the C#), the selection modes
            // land on `void_lens_selection` for the projectile draw loop.
            if !self.game_paused && self.menu.is_none() && self.front.is_none() {
                crate::void_lens::update_selection(self);
            } else {
                self.void_lens_selection.clear();
            }
            // The achievement popup's click target (`InGamePopups.cs:138`'s
            // `OpenAchievementsAndGoto`) — parked here because the goto
            // mutates `self` while the draw destructure holds its fields;
            // applied after the gpu block (S1-E-26 wave A).
            let mut popup_goto: Option<&'static str> = None;
            // S1-G-13 consumers: park the render-target family + compositor
            // before the field destructure (the gated draw path borrows them
            // alongside the destructured `&mut` fields; `self.targets` would
            // conflict). Put back after the gpu block.
            let mut targets_parked = self.targets.take();
            let mut compositor_parked = self.target_compositor.take();
            // The fullscreen pylon marker click (`TeleportPylonsMapLayer.cs:
            // 90-109`): resolved during the map draw, drained after the gpu
            // block releases the field borrows (the popup_goto convention).
            let mut pylon_click: Option<crate::map_layers::PylonClick> = None;
            // A07-0036 / `Main.cs:57530-57537`: the fullscreen map's Unity
            // Potion click (`num80`) — destination `position + target.Bottom -
            // Bottom` parked in the draw, warped after the gpu block.
            let mut unity_warp: Option<(f32, f32)> = None;
            // `Main.cs:63850` `Lighting.LightTiles` runs BEFORE the world
            // draw (`:63934`) and `DoDraw_Waterfalls` (`:65034`): the waterfall
            // `AddLight` list produced this frame feeds the NEXT frame's light
            // pass (`LightingEngine.ApplyPerFrameLights`'s swap,
            // `LightingEngine.cs:211-236`). Park it here until the frame's
            // light computes have read the previous frame's list
            // (`c0128`/a13-051).
            let mut waterfall_lights_next: Vec<tr_core::lighting::DynamicLight> = Vec::new();
            // a13-draw-07-4: `false` when the surface acquire fails — the tail
            // still runs (C# `DoDraw` has no early exit), but the frame returns
            // no stats (nothing was presented).
            let mut frame_acquired = false;
            // The builder-accessory column's hover latch (`DrawBuilderAccToggles`
            // sets `player.mouseInterface`, `Main.cs:47353-47590`) — parked
            // outside the field destructure so the draw tail can OR it into
            // `last_mouse_interface` (a13-draw-07-2: the unconditional
            // `mouse_interface_now()` recompute there made the toggle's write a
            // dead store).
            let mut builder_toggle_hover = false;
            // A07-0167: `DrawBuilderAccToggles` is layer 31 — between the
            // hotbar (30) and the mouse text (33). Its UI quads are captured
            // right after the call below (`renderer.ui.drain`) and handed to
            // `ui::draw_hud`, which splices them at the layer-31 seam instead
            // of letting them paint UNDER layers 25-30.
            let mut builder_acc_quads: Vec<tr_render::SpriteInstance> = Vec::new();
            // The craft RAW-list rebuild (`Recipe.UpdateRecipeList`) and the
            // worldgen-debug feed — computed BEFORE the field destructure
            // below: both read many `self` fields disjointly, and a whole-`self`
            // method call inside the destructure block would conflict with the
            // live `&mut` field bindings (E0502). The owned results are used
            // inside the block (W4-f23 closeout).
            let craft_refresh_gate = self.inventory_open
                && self.menu.is_none()
                && self.front.is_none()
                && !crate::env::no_hud()
                && !(self.settings.map_enabled && self.map.as_ref().is_some_and(|m| m.open))
                && (self.crafting_open
                    || (!self.in_reforge_menu
                        && !tile_entity_anchor_in_use_pre
                        && !journey_menu_enabled_pre));
            let (craft_raw_pre, craft_owned_pre, craft_env_pre) = if craft_refresh_gate {
                self.craft_raw_and_owned()
            } else {
                (Vec::new(), std::collections::HashMap::new(), None)
            };
            // `NewCraftingUI.UpdateContents` (`NewCraftingUI.cs:589-617`): keep
            // the persistent `_recipes` / `_filteredRecipes` grid cache current
            // while the panel is visible (the click path syncs it too). The
            // persistent `craft_grid_shown` list is borrowed directly in the
            // draw block instead of being cloned in (A5 C0189).
            if self.inventory_open && self.crafting_open {
                self.craft_grid_sync(&craft_raw_pre);
            }
            let worldgen_debug_pre = self.worldgen_debug_feed();
            // `Main.cs:47166-47176`: the Destroyer bar's nearest-segment scan
            // reads `player[myPlayer].Center` — captured before the field
            // destructure below borrows `self.player` immutably.
            let player_center = self.player.as_ref().map(|p| p.center());
            // `LanternSky.Draw` (`LanternSky.cs:156-165`) and `PartySky.Draw`
            // (`PartySky.cs:173-181`): on a front screen both skies clear
            // their latch and every lantern/balloon BEFORE the
            // `Main.gameMenu` return, so neither band draws behind the menu.
            // Parked before the field destructure below (the clear mutates
            // `self.lantern_sky`/`self.event_skies`, which the block borrows).
            // A07-0003: only `Main.gameMenu` clears them; the in-world keyboard
            // is a `Main.InGameUI` overlay (`IngameFancyUI.cs:86-160`).
            if is_front {
                self.lantern_sky.menu_clear();
                self.event_skies.menu_clear();
                // `AmbientSky.Draw` (`AmbientSky.cs:1405-1409`): on the
                // single-player front end the sky clears `_entities` and
                // deactivates (`gameMenu && netMode == 0`), so stale ambience
                // entities never draw over the main-menu backdrop (c0143).
                self.ambience
                    .menu_clear(matches!(self.net, crate::app::NetRole::Off));
            }
            // `Main.expertMode` (`Main.cs:2899`): snapshotted before the field
            // destructure below (a whole-`self` method cannot run inside the
            // borrow region); the boss-bar env reads it.
            let boss_expert = self.expert_mode();
            // `Main.SmartCursorIsUsed` (`Main.cs:2889`): same snapshot rule.
            let smart_cursor_pre = crate::world_sim::smart_cursor::enabled(self);
            // A07-0036 — `Player.HasUnityPotion` (`Player.cs:42703-42723`):
            // the fullscreen map's unity-potion team-hover gate reads the
            // local inventory + coin/ammo rows, plus the void vault while
            // `useVoidBag()` holds.
            let unity_potion_pre = {
                let vault = if crate::chest::use_void_bag(self) {
                    self.player.as_ref().map(|p| &p.banks[3])
                } else {
                    None
                };
                has_unity_potion(
                    &self.inventory,
                    &self.equip.coins,
                    &self.equip.ammo,
                    vault,
                )
            };
            // A08-0082 — `Main.mouseX/mouseY` are re-read from the live logical
            // pointer every frame before `DrawMenu` (`PlayerInput.cs:2557`/`:2583`);
            // hand it to `Menu::draw` for this frame's row hit test (`Main.cs:53171`).
            let menu_live_pointer = self.menu_pointer();
            // A08-0152 — `NurseHeal.TryAddCoins` (`NPCInteractions.cs:263-268`)
            // reads `Main.GetNurseHealCost()` and the latched
            // `currentShoppingSettings.PriceAdjustment` every frame; snapshot
            // them before the field destructure (a whole-`self` method cannot
            // run inside the destructure's live borrows).
            let npc_chat_nurse_cost = self.nurse_heal_cost();
            let npc_chat_price_adjustment = self.shopping_settings.price_adjustment;

            {
                let App {
                    gpu,
                    renderer,
                    post,
                    noise_tex,
                    noir_noise_tex,
                    dst_noise_tex,
                    water_mask,
                    filter_driver,
                    world,
                    atlas,
                    lookups,
                    cloud_field,
                    sky,
                    bg_alpha_front,
                    bg_alpha_far,
                    forest_hills,
                    bg_flash,
                    ug_back,
                    stars,
                    player_assets,
                    player,
                    npcs,
                    combat_texts,
                    npc_assets,
                    // a13-draw-05-2 — the boss bar's latched target.
                    tracked_boss,
                    // `Main.destroyerHB` (`Main.cs:366`).
                    destroyer_hb,
                    inventory,
                    selected,
                    edit_target,
                    hit_tile,
                    hit_replace,
                    mine_crack_styles,
                    mine_crack_rng,
                    camera,
                    zoom,
                    debug,
                    frame_history,
                    last_stats,
                    frame_count,
                    shot_path,
                    shot_at,
                    atlas_stats,
                    light,
                    scratch,
                    debug_cache,
                    light_mode,
                    legacy_light,
                    liquids,
                    waterfall,
                    rain,
                    sandstorm,
                    sand,
                    dust,
                    gore,
                    liquid_alpha,
                    // W4-g11 union-exec (research/116 gap 4): the
                    // `Main.waterStyle` static write (`DrawWaters` :59084).
                    water_style,
                    wind,
                    tree_wind_counter,
                    grass_wind_counter,
                    sunflower_wind_counter,
                    vine_wind_counter,
                    items,
                    swing,
                    projectiles,
                    world_key,
                    // `Main.renderNow` (`Main.cs:598`) and `Main.BlackFadeIn` (`:562`).
                    render_now,
                    black_fade_in,
                    menu,
                    front,
                    front_hint,
                    issue_indicator,
                    settings,
                    remote_players,
                    map,
                    hell_black_box_bottom,
                    scene_state,
                    ..
                } = self;

                // A07-0105 / A07-0106 / `WorldGen.cs:11141-11149`,
                // `:11123-11130`, `:11238-11241`: the generation-only
                // `WorldGen` statics (`drunkWorldGen`, `Main.starGame`'s
                // Everything trigger) belong to the running `WorldLoad` job;
                // outside the loading screen they are empty, so the persisted
                // `world.seeds` bits must not drive them.
                let generation_flags = crate::app::generation_seed_flags(
                    front.as_ref(),
                    self.world_gen_job.as_ref().map(|j| j.seed_flags),
                );

                if let (Some(gpu), Some(renderer)) = (gpu.as_ref(), renderer.as_mut()) {
                    // K10-6: the UI/map ranges ride `Main.UIScale` for the
                    // in-world HUD; the minimap's tile/backdrop ranges are
                    // part of that HUD, the fullscreen map is not (it keeps
                    // the physical coordinate space, a separate unit).
                    let fullscreen_map_now = map.as_ref().is_some_and(|m| m.open);
                    renderer.set_ui_scale(if is_front || fullscreen_map_now {
                        1.0
                    } else {
                        ui_scale
                    });
                    // B12/B13/B15: the front end rasterizes the `ui` range at
                    // the logical `ui_screen` (`set_screen_override` below) and
                    // the viewport stretches it to the backbuffer, so the clip
                    // rects need that same factor — `ui_scale` is pinned to 1.0
                    // on that path.
                    renderer.set_clip_scale(if is_front { ui_scale } else { 1.0 });
                    let minimap_scaled = !is_front
                        && settings.map_enabled
                        && map.as_ref().is_some_and(|m| !m.open && m.map_ready)
                        && self.map_style == 1;
                    // K10-6 review P2: the style-2 overlay branch now lays out
                    // on the same logical grid, so its tile/backdrop batches
                    // must ride the scaled UI transform too (the icons already
                    // do); otherwise tiles stay physical while icons scale.
                    let overlay_scaled = !is_front
                        && settings.map_enabled
                        && map.as_ref().is_some_and(|m| !m.open && m.map_ready)
                        && self.map_style == 2;
                    renderer.set_map_ui_scale(minimap_scaled || overlay_scaled);
                    // `Main.PreDrawMenu`'s logical grid was computed before the
                    // field destructure (`ui_screen` / `ui_scale`).
                    // `TR_DAY` overrides the time of day (0 = midnight, 1 = noon) so a
                    // screenshot can be compared against the original at a fixed time.
                    // The override only sets the clock — the sky/tile colour comes from
                    // the same `SetBackColor` path as the natural clock (the old
                    // night→day lerp bypassed the ramps and the moon-phase floor).
                    let override_day = crate::env::day_override();
                    let (is_day, natural_time) = match override_day {
                        Some(d) => crate::env::day_clock(d),
                        None => (world.day_time, world.time),
                    };
                    // `Main.SetBackColor` + `ApplyColorOfTheSkiesToTiles`:
                    // the live `Main.time` clock feeds every ramp
                    // (`Main.cs:65172` `double num = time;`), no 60-tick
                    // quantisation.
                    let clock_time = natural_time;
                    // `Main.SetBackColor` (`Main.cs:63675`) runs BEFORE
                    // `UpdateAtmosphereTransparencyToSkyColor` (`:63687`), so
                    // `SetBackColor`'s rain dim (`:65264-65270`) and its
                    // `ModifyHorizonLight` tail (`:65640`, reading `Main.atmo`
                    // at `NextHorizonRenderer.cs:205`) consume the PREVIOUS
                    // draw's `Main.atmo` (`c0126`). `self.atmo` is refreshed at
                    // the C# `:63687` site below, after the tile colour
                    // (`ApplyColorOfTheSkiesToTiles`, `:63686`).
                    let atmo_prev = self.atmo;
                    // W4-g70 lane 8: the whole `SetBackColor` chain
                    // (`Main.cs:63452-63924`) in byte space — the blood-moon
                    // night, the eclipse tint, the biome/graveyard dims, the
                    // lightning flash and the remix override all ride it.
                    let rain_alpha = rain.visual_alpha();
                    // `Main.SmoothedMushroomLightInfluence`'s per-draw walk
                    // (`Main.cs:61945-61970`), ahead of SetBackColor.
                    self.mushroom_light_influence = tr_core::sky_color::smooth_mushroom_influence(
                        self.mushroom_light_influence,
                        self.scene_metrics.mushroom_tile_count,
                    );
                    // `Lighting.NotRetro` (`Lighting.cs:63-73`): the port's
                    // internal mode order is Color 0 / White 1 / Retro 2 /
                    // Trippy 3 (`lighting/params.rs`).
                    let not_retro = !matches!(
                        *light_mode,
                        tr_core::lighting::LightMode::Retro | tr_core::lighting::LightMode::Trippy
                    );
                    // `Main.cs:63642-63646`: in the menu / listen-server the
                    // draw pins `bgDelay = 1000` and overwrites `EvilTileCount`
                    // from `bgAlphaFrontLayer[1]` before `SetBackColor` reads
                    // CorruptionBiomeInfluence (F568 c3144). `Main.gameMenu`:
                    // the in-world virtual keyboard (`ChestRename`/`SignEdit`/
                    // `DebugCommandSearch`/`DebugLoadoutSearch`, A07-0003) is a
                    // `Main.InGameUI` overlay (`IngameFancyUI.cs:86-160`) and
                    // never sets `gameMenu`; the hoisted predicate covers all
                    // four in-game tails.
                    let game_menu = menu.is_some() || (front.is_some() && !in_world_keyboard);
                    // A09-0242: `gameMenu || netMode == 2` — the port has no
                    // dedicated server process, and `NetRole::Host` is Host &
                    // Play, a `netMode == 1` client in the C# (A09-0068), so
                    // only `gameMenu` pins bgDelay/EvilTileCount/atmo/menu sky.
                    let menu_or_server = game_menu;
                    // A09-0327 / `Main.cs:63713-63725`: in Draw's `gameMenu`
                    // block `dontStarveWorld && WorldGen.generatingWorld`
                    // activates the `Sepia` filter directly (and deactivates it
                    // once generation ends). The port generates on the worker
                    // job, whose resolved seed flags carry DONT_STARVE; the
                    // sentinel menu world does not. `apply_visuals` never runs
                    // on front screens, so the row is driven from Draw here.
                    if game_menu {
                        let generating_dont_starve =
                            self.world_gen_job.as_ref().is_some_and(|j| {
                                j.seed_flags
                                    .contains(tr_core::seeds::SeedFlags::DONT_STARVE)
                            });
                        filter_driver.manage_menu_sepia(
                            generating_dont_starve,
                            camera.y / 16.0,
                            world.world_surface as f32,
                            rain_alpha,
                            world.day_time,
                            world.time,
                            world.moon_phase,
                            world.blood_moon,
                            // A07-0105: `Main.starGame` is generation-only.
                            generation_flags.contains(tr_core::seeds::SeedFlags::ZENITH),
                            stars.stars_hit,
                        );
                    }
                    if menu_or_server {
                        self.bg_delay = 1000;
                    }
                    // `info.isInGameMenuOrIsServer` (`Main.cs:63677`); the remix
                    // flatten gate (`:65618`) reads the bare `Main.gameMenu`.
                    let blood_moon_monolith_shader = player
                        .as_ref()
                        .is_some_and(|p| p.blood_moon_monolith_shader);
                    let mut back_inputs = tr_core::sky_color::inputs_from(
                        world,
                        &self.scene_metrics,
                        scene_state.graveyard_visual_intensity,
                        self.mushroom_light_influence,
                        self.eclipse_light,
                        rain_alpha,
                        atmo_prev,
                        rain.flash(),
                        natural_time,
                        is_day,
                        not_retro,
                        menu_or_server,
                        game_menu,
                        blood_moon_monolith_shader,
                    );
                    tr_core::sky_color::apply_menu_server_corruption(
                        &mut back_inputs,
                        bg_alpha_front[1],
                    );
                    let back = tr_core::sky_color::set_back_color(&back_inputs);
                    self.eclipse_light = back.eclipse_light;
                    // `Main.instance.HorizonRenderer.ModifyHorizonLight`
                    // (`Main.cs:65640`, the LAST step of SetBackColor): the
                    // sunrise/sunset gradient entries blend into the sky colour
                    // before it becomes the tile light. The
                    // `ShouldDrawSurfaceBackground` gate
                    // (`NextHorizonRenderer.cs:158`, `Main.cs:61306-61318`) —
                    // false on a remix world in-game, true for the front end;
                    // the `gameMenu && drunkWorldGen` kill zeroes the
                    // visibilities (`NextHorizonRenderer.cs:235-238`). NOTE: the
                    // gate does NOT read `BackgroundEnabled` — the tint survives
                    // the backgrounds-off toggle in vanilla.
                    let mut sky_bytes = back.bg;
                    let background_enabled =
                        crate::render::sky::should_draw_surface_background(
                            world.seeds.contains(tr_core::seeds::SeedFlags::REMIX),
                            game_menu,
                            fullscreen_map_now,
                            // A07-0225: the generation-only WorldGen statics
                            // (`remixWorldGen`/`drunkWorldGen`) of the running
                            // `WorldLoad` job (false outside generation).
                            generation_flags.contains(tr_core::seeds::SeedFlags::REMIX),
                            generation_flags.contains(tr_core::seeds::SeedFlags::DRUNK),
                        );
                    crate::render::sky::modify_horizon_light(
                        &mut sky_bytes,
                        world.moon_phase,
                        is_day,
                        natural_time,
                        atmo_prev,
                        rain_alpha,
                        self.mushroom_light_influence,
                        world.eclipse,
                        background_enabled,
                        game_menu,
                        // A07-0106: `WorldGen.drunkWorldGen` is generation-only
                        // (`NextHorizonRenderer.cs:235-238`), never the
                        // persisted DRUNK seed bit.
                        generation_flags.contains(tr_core::seeds::SeedFlags::DRUNK),
                    );
                    // `Main.ApplyColorOfTheSkiesToTiles` (`Main.cs:63686`) —
                    // the integer 7/10 blend BEFORE the atmo dim.
                    let tile_bytes = tr_core::sky_color::apply_sky_to_tiles(sky_bytes);
                    let tile_bytes = tr_core::sky_color::process_tile_color(
                        tile_bytes,
                        &self.event_skies.tile_color_skies(&self.scene_metrics),
                    );
                    let sky_light = tile_bytes.map(|c| c as f32 / 255.0);
                    // `Main.tileColor.R` feeds `DrawMenu`'s backdrop grey
                    // (`Main.cs:49599-49600`): the paused menu draws over this
                    // world, so hand the byte over before `Menu::draw`.
                    if let Some(m) = menu.as_mut() {
                        m.backdrop_r = tile_bytes[0];
                        // `Main.dayTime` + the seed flags `DrawMenu` reads:
                        // the logo crossfade day arm (`Main.cs:49738`), the
                        // remix/drunk logo motion (`:49601-49662`) and the
                        // drunk-world version suppression (`:53264-53268`).
                        m.day_time = world.day_time;
                        // A07-0148 / `Main.cs:49601-49646`, `:49738`, `:53259-53268`:
                        // `DrawMenu` reads the generation-only `WorldGen.remixWorldGen`/
                        // `drunkWorldGen`/`notTheBees`, which `WorldGen.GenerateWorld`'s
                        // `finally` clears (`WorldGen.cs:11123-11130`), so they are
                        // `false` whenever the menu is drawn (a persisted seed
                        // flag from a loaded world must not spin/shrink the logo
                        // or hide the version/social labels).
                        m.remix_world = false;
                        m.drunk_world = false;
                        m.not_the_bees = false;
                    }
                    // `Main.UpdateAtmosphereTransparencyToSkyColor`
                    // (`Main.cs:63687`, `:64901-64926`): input
                    // `screenPosition.Y + (float)(screenHeight / 2)`, i.e. the
                    // truncated view top-left plus integer `screenHeight / 2`
                    // (`:64357-64358`). Zoom-independent: the view centre in
                    // world pixels (`c0125`).
                    self.atmo = tr_core::sky::atmosphere_transparency(
                        atmo_input_y(camera.y, screen.y),
                        world.world_surface,
                        world.width,
                    );
                    // `Main.cs:64914-64917`: `if (gameMenu || netMode == 2)
                    // atmo = 1f;` — the title/front screens and a net server
                    // always take the UNDIMMED sky. Without the override the
                    // sentinel title world (`worldSurface == 0`) yields atmo 0
                    // and `atmo_dim_sky` blanks the whole sky + hills.
                    if menu_or_server {
                        self.atmo = 1.0;
                    }
                    // `UpdateAtmosphereTransparencyToSkyColor`'s colour half
                    // (`Main.cs:64918-64926`): the SKY colour is dimmed by the
                    // NEW atmo (black at <= 0.01) while the tile light keeps the
                    // undimmed bytes.
                    let sky_dim = tr_core::sky_color::atmo_dim_sky(sky_bytes, self.atmo);
                    let sky_tint = sky_dim.map(|c| c as f32 / 255.0);
                    // `Main.DoUpdate_AnimateCursorColors` (`Main.cs:18493-18503`)
                    // and `Main.DoUpdate_AnimateTileGlows` (`:18523-18541`) run
                    // from the fixed 60 Hz `Main.Update` (`:17419-17420`), NOT once
                    // per drawn frame — and the C# Update early-returns while the
                    // window is focus-paused (`:17402-17413`). The four global
                    // oscillators (mouseTextColor, masterColor, demonTorch,
                    // martianLight) therefore step on the shared 1/60 accumulator
                    // (the `cursorAlpha`/`MENU_STEP` precedent, `ui/cursor.rs:12-15`
                    // — the draw runs at 500+ FPS uncapped, so the old per-frame
                    // steps ran 2-8x fast, a13-draw-02-2). The draw below only
                    // reads them; the C# draws the same values on a frame-skipped
                    // present.
                    let mut osc_mtc = self.mouse_text_color;
                    let mut osc_mtc_dir = self.mouse_text_color_dir;
                    let mut osc_master = self.master_color;
                    let mut osc_master_dir = self.master_color_dir;
                    let mut osc_demon = self.demon_torch;
                    let mut osc_demon_dir = self.demon_torch_dir;
                    let mut osc_martian = self.martian_light;
                    let mut osc_martian_dir = self.martian_light_dir;
                    // `Main.cs:17401-17420`: the oscillators step unless the
                    // C# Update early-returns — the capture gate (`:17161-17165`)
                    // or the focus-pause `wantsToPause3` (`:17402-17413`,
                    // `!window_focused && !play_when_unfocused && net Off`).
                    let anim_dt = if !self.capture.is_capturing()
                        && (self.window_focused
                            || settings.play_when_unfocused
                            || !matches!(self.net, crate::app::NetRole::Off))
                    {
                        dt
                    } else {
                        0.0
                    };
                    GLOBAL_ANIM_STEP.with(|step| {
                        step.borrow_mut().tick(anim_dt, |_| {
                            // `Main.cs:18493-18503`: `mouseTextColor +=
                            // (byte)mouseTextColorChange` — a byte add that wraps
                            // mod 256, so from the default 0 it warm-fades
                            // 0..=255 and then oscillates 190..=255 at ±1 per
                            // tick, driving light flicker.
                            osc_mtc = osc_mtc.wrapping_add(osc_mtc_dir as u8);
                            if osc_mtc >= 255 {
                                osc_mtc_dir = -1;
                            }
                            if osc_mtc <= 190 {
                                osc_mtc_dir = 1;
                            }
                            // `Main.cs:18505-18515`: `masterColor += dir * 0.05`,
                            // the master-rarity pulse (`PopupText.cs:667`).
                            osc_master += osc_master_dir as f32 * 0.05;
                            if osc_master > 1.0 {
                                osc_master = 1.0;
                                osc_master_dir = -1;
                            }
                            if osc_master < 0.0 {
                                osc_master = 0.0;
                                osc_master_dir = 1;
                            }
                            // `Main.cs:18517-18521`: the demon torch colour ramp.
                            osc_demon += osc_demon_dir * 0.01;
                            if osc_demon > 1.0 {
                                osc_demon = 1.0;
                                osc_demon_dir = -1.0;
                            }
                            if osc_demon < 0.0 {
                                osc_demon = 0.0;
                                osc_demon_dir = 1.0;
                            }
                            // `Main.cs:18523-18541`: `martianLight` ±0.015, the
                            // Martian Madness glow (`TileDrawing.cs:498`'s
                            // `_martianGlow`). RNG-free.
                            let (l, d) =
                                bounce_oscillator(osc_martian, osc_martian_dir, 0.015);
                            osc_martian = l;
                            osc_martian_dir = d;
                        });
                    });
                    self.mouse_text_color = osc_mtc;
                    self.mouse_text_color_dir = osc_mtc_dir;
                    self.master_color = osc_master;
                    self.master_color_dir = osc_master_dir;
                    self.demon_torch = osc_demon;
                    self.demon_torch_dir = osc_demon_dir;
                    self.martian_light = osc_martian;
                    self.martian_light_dir = osc_martian_dir;
                    // `Main.DrawInterface_24_InterfaceLogic2`
                    // (`Main.cs:46921-46934`): the invAlpha pulse runs once
                    // per draw-interface pass — the crafting selection
                    // overlay's `Main.inventoryBack` tint. `DoDraw` returns
                    // before `DrawInterface` on `gameMenu` (`Main.cs:63822-
                    // 63835`), `mapFullscreen` (`:63852-63886`) and the
                    // `onlyDrawFancyUI` path (`:63837-63847`), so the tick
                    // must not run on the front end / fullscreen map / fancy
                    // overlays (a13-draw-02-3).
                    // A09-0345 / `Main.cs:47418-47427`, `:45990`: an active
                    // capture returns false at layer 10, before layer 24 runs
                    // `DrawInterface_24_InterfaceLogic2` (`:46921-46934`), so
                    // `Main.invAlpha` / `Main.inventoryBack` stays frozen at
                    // the pre-capture value while the capture overlay is up
                    // (`CaptureInterface.cs:1198`).
                    let capture_stops_interface_walk = menu.is_none()
                        && (front.is_none() || in_world_keyboard)
                        && !crate::env::no_hud()
                        && !fullscreen_map_open
                        && !self.hide_ui
                        && self.capture.interface.active;
                    if !is_front
                        && !fullscreen_map_open
                        && !in_fancy_ui_stop
                        && !capture_stops_interface_walk
                    {
                        self.inv_pulse.tick();
                    }
                    // `Main.mouseColor = Main.selColor` runs every frame the colour
                    // screen is open (`Main.cs:51688-51695`, the `menuMode == 25`
                    // arm), and `CursorColor` (`Main.cs:53927`) reads that static,
                    // so the tint follows the
                    // bars live during a drag and keeps the stored colour once the
                    // menu closes. The menu owns the live copy while it is open.
                    self.cursor.mouse_color = match menu {
                        Some(m) => m.settings.mouse_color,
                        None => settings.mouse_color,
                    };
                    // `Main.CursorColor()` (`Main.cs:53927-53947`) runs from
                    // `DoUpdate_AnimateCursorColors` (`Main.cs:18493-18495`),
                    // once per accepted 60 Hz `Main.Update` after the capture
                    // gate (`Main.cs:17161-17165`) and the focus-pause return
                    // (`Main.cs:17402-17413`, `wantsToPause3` — the
                    // `focus_paused_now` predicate). Feed the frame's accepted
                    // step, zeroed on either early return.
                    let cursor_dt = if !self.capture.is_capturing()
                        && (self.window_focused
                            || settings.play_when_unfocused
                            || !matches!(self.net, crate::app::NetRole::Off))
                    {
                        dt
                    } else {
                        0.0
                    };
                    self.cursor.tick(cursor_dt);
                    // `Lighting.LightTiles(GetAreaToLight())` (`Main.cs:63850`)
                    // -> `LightingEngine.ProcessArea` (`LightingEngine.cs:79-116`)
                    // steps a 4-state cycle per call: MinimapUpdate ->
                    // ExportMetrics -> Scan -> Blur. `TileLightScanner.Update()`
                    // (NextSeed, `LightingEngine.cs:124`) runs only in Scan and
                    // the blur/present only in Blur. A06-0020: the cycle advances
                    // once per `LightTiles` call, not once per drawn frame, and
                    // only while the modern engine is active — in White/Retro/
                    // Trippy `_activeEngine` is LegacyEngine (`Lighting.cs:45-56`),
                    // so `NewEngine.ProcessArea` (and its Scan seed) is frozen:
                    //   * `Main.UpdateWeather`'s lightning arm (`Main.cs:60407-
                    //     60408`, `:60413-60414`) calls `LightTiles` twice per
                    //     tick while the flash rises/decays (queued on Rain by
                    //     the weather tick, consumed here);
                    //   * `Main.DoDraw`'s renderNow block (`Main.cs:63546-63552`)
                    //     calls it twice more with `renderCount = 99` around
                    //     them, ahead of RenderToTargets;
                    //   * the `:63850` call itself runs only past the `gameMenu`
                    //     return (`Main.cs:63822-63835`), so the front end only
                    //     ever takes the UpdateWeather lightning steps.
                    let modern_light = *light_mode == tr_core::lighting::LightMode::Color;
                    let light_first_phase = light.engine_state;
                    // Drain every frame, even in the legacy modes, so a mode
                    // switch back to Color does not replay stale steps.
                    let lightning_steps = rain.take_lightning_light_steps();
                    let mut light_steps_blur = false;
                    if modern_light {
                        for _ in 0..lightning_steps {
                            light_steps_blur |=
                                light_tiles_step(light, &mut self.light_rng_seed);
                        }
                    }
                    // `Main.cs:63543-63552`: the renderNow block sits under
                    // `!gameMenu && !onlyDrawFancyUI` — the port's `is_front` /
                    // `fancy_ui_open` (same gate as the waterfall / legacy
                    // `LightTiles` sites, A07-0019/0022).
                    let render_now_frame = !is_front && !fancy_ui_open && *render_now;
                    if render_now_frame && modern_light {
                        // `renderCount = 99; LightTiles(); LightTiles();
                        // renderCount = 99;` — two more `ProcessArea` calls.
                        light_steps_blur |= light_tiles_step(light, &mut self.light_rng_seed);
                        light_steps_blur |= light_tiles_step(light, &mut self.light_rng_seed);
                    }
                    // State of the `:63850` call (the frame's last `LightTiles`
                    // call): its Blur presents the map drawn below, and the call
                    // right before it published `renderCount == 1` when this
                    // state is 3 (Scan is next, `LightingEngine.cs:99-106`).
                    let light_phase = light.engine_state;
                    if !is_front && modern_light {
                        light_steps_blur |= light_tiles_step(light, &mut self.light_rng_seed);
                    }
                    let light_present = !is_front && light_steps_blur;
                    // A06-0091: the `ProcessArea` states run sequentially mod
                    // 4, so the call count plus the first state tell whether
                    // this frame hit the Scan state (2).
                    let light_calls = if modern_light {
                        lightning_steps
                            + if render_now_frame { 2 } else { 0 }
                            + u32::from(!is_front)
                    } else {
                        0
                    };
                    let light_had_scan = light_calls > 0
                        && u32::from((6 - light_first_phase) % 4) < light_calls;
                    // W4-g78 — `Main.ShouldShowInvisibleBlocksAndWalls`
                    // (`Main.cs:59650-59657`) via the landed scene scan
                    // (`SceneMetrics.EchoMonolith`, tile 657 `frameY >= 54`)
                    // and the player's `CanSeeInvisibleBlocks` (the 4409
                    // Spectre Goggles / vanity-5345 grants). ONE per-frame
                    // value feeds the light options (`LightingEngine.cs:124`),
                    // the tile pass's `IsVisible`/case-541 row
                    // (`TileDrawing.Update` `:379`) and the pylon/trophy
                    // passes (`WallDrawing.Update` `:45`'s wall twin rides
                    // the light params). `TR_SHOW_INVISIBLE=1` keeps pinning
                    // it on for A/B shots. The perspective player is
                    // `Main.LocalPlayer` (`SceneMetrics.AddPlayerEffects`
                    // `:749`) — the sim player, dead or not.
                    let show_invisible = crate::env::show_invisible()
                        || tr_core::scene::should_show_invisible_blocks_and_walls(
                            self.scene_metrics.echo_monolith,
                            player
                                .as_ref()
                                .is_some_and(|p| p.can_see_invisible_blocks),
                        );
                    // Mirror the live `Main.ShouldShowInvisibleBlocksAndWalls()`
                    // for the edit-time reframes (`Framing.cs:344`,
                    // `WorldGen.cs:86351`); tr-core has no app state.
                    tr_core::framing::set_show_invisible_blocks_and_walls(show_invisible);
                    // `Main.ForcedMinimumZoom` (`Main.cs:63694-63704`) splits
                    // the two view matrices (S1-B-5). Hoisted above the light
                    // params because the light pass reads the PREVIOUS
                    // frame's stored `Main.waterStyle` — `LightTiles` runs at
                    // `Main.cs:63850`, BEFORE `DrawWaters` (`:64005`) writes
                    // the current frame's style (`Main.cs:59084`).
                    // Each `SpriteViewMatrix.Rebuild` snaps its own zoom to
                    // 1/128 with banker's rounding (`SpriteViewMatrix.cs:149`,
                    // `c0127`): `bg_zoom` and `world_zoom` snap independently
                    // from `ForcedMinimumZoom` and `ForcedMinimumZoom *
                    // Clamp(GameZoomTarget, 1, 2)` (`Main.cs:63703-63704`).
                    let forced_minimum_zoom = App::forced_minimum_zoom((screen.x, screen.y));
                    let bg_zoom = snap_view_zoom(forced_minimum_zoom);
                    let world_zoom = snap_view_zoom(forced_minimum_zoom * *zoom);
                    // `Main.cs:64357-64358` truncates `screenPosition` and
                    // `SpriteViewMatrix.Translation` (`:151`) rounds the
                    // zoom-frame offset (`c0127`).
                    let draw_cam = draw_cam_for(*camera, screen, world_zoom);
                    // c32255-c32258: `Main.drawToScreen = Lighting.UpdateEveryFrame`
                    // (`Main.cs:63436-63443`, `Lighting.cs:77-87`) =
                    // `!RenderTargetsRequired && !NotRetro` (`Main.cs:2784-2793`):
                    // Retro/Trippy lighting while both zooms are at 1.
                    // `Main.DefaultSamplerState` (`Main.cs:2984-2994`) then selects
                    // LinearClamp; the world/fx ranges read the flag in `draw_ranges`.
                    renderer.set_draw_to_screen(
                        matches!(
                            *light_mode,
                            tr_core::lighting::LightMode::Retro
                                | tr_core::lighting::LightMode::Trippy
                        ) && *zoom <= 1.0
                            && world_zoom <= 1.0,
                    );
                    let mut water_style_now = crate::biome::calculate_water_style_with_fountain(
                        world,
                        &self.scene_metrics,
                        self.bg_style,
                        self.scene_metrics.active_fountain_color,
                    );
                    // `TR_WATER_STYLE=<n>`: the debug pin the tile pass and the
                    // legacy engine already honour (`render/tiles.rs:666`,
                    // `draw.rs:1628`) so A/B shots keep the light engine in
                    // step with the pinned water pass.
                    if let Some(n) = crate::env::water_style() {
                        water_style_now = n.min(14);
                    }
                    // c1579-c1582 — `Main.DrawWaters(bool isBackground = false)`
                    // (`Main.cs:59074-59099`), the foreground pass only, returns
                    // at `:59076-59079` while `DebugOptions.hideWater` is set,
                    // then writes `Main.waterStyle` (`:59084`) and ramps
                    // `liquidAlpha` (`:59085-59098`). It runs from `RenderWater`
                    // (`:58980-58987`), which `RenderToTargets` picks only on the
                    // `renderCount == 1` phase (`Main.cs:58892-58894`), or per
                    // frame on the drawToScreen path (`Main.cs:64003-64005`,
                    // `Lighting.UpdateEveryFrame`, `Lighting.cs:77-87`).
                    // `Main.renderCount` at `RenderToTargets` is the count the
                    // last `Lighting.LightTiles` call BEFORE it published: on an
                    // ordinary frame the previous frame's `:63850` call (the
                    // modern engine's `engine_state == 3` here means that call
                    // was Scan and published 1, `LightingEngine.cs:99-106`), on
                    // a lightning frame the second UpdateWeather call (same
                    // `light_phase == 3` equivalence, two calls earlier), and on
                    // a renderNow frame the block's explicit `renderCount = 99`
                    // (`Main.cs:63551`) where `renderNow || renderCount == 1`
                    // (`:58892`) still selects the water pass. The legacy engine
                    // publishes `render_count == 1` (`LegacyLighting.cs:327`)
                    // and also takes the water pass on `renderNow` (`:58892`).
                    // The ramp therefore steps once per render phase (not per
                    // drawn frame), and the write/ramp land BEFORE the params
                    // below so the light pass reads the post-ramp
                    // `liquid_alpha[13]` (`Main.cs:63850` runs after
                    // `RenderToTargets`).
                    let draw_to_screen = matches!(
                        *light_mode,
                        tr_core::lighting::LightMode::Retro
                            | tr_core::lighting::LightMode::Trippy
                    ) && *zoom <= 1.0
                        && world_zoom <= 1.0;
                    let draw_waters = !is_front
                        && (draw_to_screen
                            || render_now_frame
                            || if *light_mode == tr_core::lighting::LightMode::Color {
                                light_phase == 3
                            } else {
                                legacy_light
                                    .as_ref()
                                    .is_some_and(|e| e.render_count() == 1)
                            });
                    if draw_waters && !crate::debug_options::hide_water() {
                        // `Main.waterStyle = Main.CalculateWaterStyle()`
                        // (`Main.cs:59084`): the STORED static the
                        // `TeleportEffect` style-5 arm reads (research/116
                        // gap 4).
                        *water_style = water_style_now as i32;
                        // The `liquidAlpha` cross-fade (`:59085-59098`): ramps
                        // while the current water style is a plain water style —
                        // lava (1), honey (11) and shimmer (14) sit outside it.
                        // The style carries the fountain head arm
                        // (`CalculateWaterStyle`, `Main.cs:58997-59063`).
                        if crate::render::liquids::is_liquid_style_water(water_style_now) {
                            for (i, a) in liquid_alpha.iter_mut().enumerate() {
                                *a = if i == water_style_now {
                                    (*a + 0.2).min(1.0)
                                } else {
                                    (*a - 0.2).max(0.0)
                                };
                            }
                        }
                    }
                    // The stored style the light passes below read: the last
                    // `DrawWaters` write (on a `renderCount == 1` frame that is
                    // this frame's, written just above; `LightTiles` at
                    // `Main.cs:63850` runs after `RenderToTargets` at `:63556`).
                    let prev_water_style = *water_style;
                    let params = LightParams {
                        sky: sky_light,
                        // `TileLightScanner.cs:3245`:
                        // `0.55f + (float)Math.Sin(Main.GlobalTimeWrappedHourly * 2f) * 0.08f`
                        // — the sin runs in double, then narrows to f32 (W4-d66:
                        // the driver had pinned the static 0.55 base).
                        hell_glow: 0.55
                            + ((anim_time % 3600.0 * 2.0) as f64).sin() as f32 * 0.08,
                        mouse_text_color: self.mouse_text_color,
                        demon_torch: self.demon_torch,
                        disco: self.disco,
                        // `Main.masterColor` (the live master-rarity pulse,
                        // `Main.cs:18505-18515`): read by the 698 jar lid
                        // (`TileDrawing.cs:9757`), not a light input.
                        master_color: self.master_color,
                        // `Main.GlobalTimeWrappedHourly = TotalGameTime.TotalSeconds % 3600`.
                        global_time: anim_time % 3600.0,
                        // `Main.timeForVisualEffects`: the per-accepted-Update
                        // tick counter (`app/frame.rs`, `Main.cs:17437-17440`),
                        // wrapped at 216000 and frozen by the focus return.
                        time_for_visuals: self.time_for_visuals,
                        time: clock_time as f32,
                        day_time: is_day,
                        raining: rain.is_raining(),
                        // `Main.shimmerDarken` (SceneState.UpdateShimmer ramps).
                        shimmer_darken: scene_state.shimmer_darken,
                        // `Main.liquidAlpha[13]` (TileLightScanner.cs:3160-3166):
                        // the deep-water shimmer blue boost. The earlier "NO
                        // writer" census (W4-e19) was WRONG: `DrawWaters`' ramp
                        // (`Main.cs:59085-59098`) runs `for (i = 0; i < 15; i++)`
                        // and `IsLiquidStyleWater(13)` is true — only styles 1
                        // (lava), 11 (honey) and 14 (shimmer) sit outside it — so
                        // ocean style 13 raises `liquidAlpha[13]` by 0.2 per
                        // DrawWaters phase to 1.0 (`CalculateWaterStyle`'s ocean
                        // arm returns 13 at `Main.cs:59032-59033`, `case 4`).
                        // Feed the LIVE array (E1-N1). The ramp ran above on a
                        // `renderCount == 1` DrawWaters phase (`RenderToTargets`
                        // `Main.cs:58892-58894`, before `LightTiles` at `:63850`),
                        // so on those frames this is the POST-ramp value, exactly
                        // as the C# scan reads it (c1581).
                        shimmer_alpha: liquid_alpha[13],
                        // `Main.sundialCooldown`/`Main.moondialCooldown`
                        // (`Main.cs:2161`/`:2165`): the scanner and the glow pass
                        // mute the dial light while one ticks (0..=8, u8 on World).
                        sundial_cooldown: i32::from(world.sundial_cooldown),
                        moondial_cooldown: i32::from(world.moondial_cooldown),
                        // `Main.jellyfishCageMode` (`Main.cs:66948`): the wired
                        // critter-cage animator's mode bytes (W4-g34 union). The
                        // scanner's jellyfish arm (`TileLightScanner.cs:714-768`)
                        // brightens the cage while mode == 2; feeding the live
                        // table keeps that pulse in step with the draw frames.
                        // a13-frame-03-1: the ONE animator the tile draw reads
                        // (`self.cages`), not a second cloned-stream copy.
                        cage_mode: self.cages.jellyfish_mode,
                        rng_seed: self.light_rng_seed,
                        // `Main.ShouldShowInvisibleBlocksAndWalls` (`Main.cs:59650`):
                        // W4-g78 wired — the EchoMonolith scan + the 4409/5345
                        // grants above; `TR_SHOW_INVISIBLE=1` still pins it on.
                        draw_invisible_walls: show_invisible,
                        // `Main.waterStyle` (`LightingEngine.cs:147`): the
                        // stored style `LightTiles` reads at `Main.cs:63850` —
                        // on a `renderCount == 1` frame the `DrawWaters` write
                        // (`Main.cs:59084`) above already landed the current
                        // style (`RenderToTargets` runs before `LightTiles`).
                        // A07-0149: the tile pass draws the liquids with the
                        // LIVE `CalculateWaterStyle()` from the same scan /
                        // `bg_style` (`render/tiles.rs::draw_tiles`), so the
                        // LightParams/key must carry that same live style —
                        // otherwise a biome/fountain switch before the next
                        // `DrawWaters` phase leaves the stored style in the
                        // key and a cache hit serves the old liquid sheet.
                        water_style: water_style_now as u8,
                        // `SceneState.UpdateLightDecay` (`:255-281`).
                        air_light_decay: scene_state.air_light_decay,
                        solid_light_decay: scene_state.solid_light_decay,
                        // `SceneMetrics.PerspectivePlayer` buff flags
                        // (`LightingEngine.cs:183-203`). `blackout` is buff 80
                        // and `headcovered` buff 163, both wired into the
                        // player tick (`buff_frame_wiring.rs:380/384`).
                        night_vision: player.as_ref().is_some_and(|p| p.night_vision),
                        blind: player.as_ref().is_some_and(|p| p.blind),
                        blackout: player.as_ref().is_some_and(|p| p.blackout),
                        headcovered: player.as_ref().is_some_and(|p| p.headcovered),
                        // `Main.netMode` / `Main.myPlayer` (`PortalHelper.cs:383-390`):
                        // the net-game portal hue for tile 209.
                        net_mode: crate::bug_net::role_net_mode(&self.net),
                        my_player: self.local_id as i32,
                    };
                    // S1-G-13 consumers: park the frame's ambient light
                    // parameters for the capture chunk render
                    // (`Main.DrawCapture`'s `Lighting.LightTiles`,
                    // `Main.cs:56727-56732` — the capture tick runs at the
                    // next frame's head, before this region recomputes them).
                    self.capture_light_params = Some(params);
                    // A06-0091 / `LightingEngine.cs:99-102,118-129`: a Scan
                    // step this frame seeds with THIS frame's statics and
                    // `Main.GetAreaToLight` rect; hand the snapshot to the
                    // engine so the Blur call seeds with them while keeping
                    // its own frame's decay/buff/waterStyle (`:131-136,144-209`).
                    if light_had_scan {
                        let (sx0, sy0, sx1, sy1) = crate::render::tiles::light_area_rect(
                            draw_cam,
                            world_zoom,
                            screen,
                            world.width,
                            world.height,
                        );
                        light.set_scan_snapshot(tr_core::lighting::ScanSnapshot {
                            params,
                            x0: sx0,
                            y0: sy0,
                            x1: sx1,
                            y1: sy1,
                        });
                    }
                    // `Main.essScale`'s drift now runs at the C# position
                    // (`Main.cs:63969-63982`, after `DrawCachedNPCs` and
                    // before `DrawItems`): inside the fused `draw_tiles` pass
                    // (render/tiles.rs) between the over-player NPC pass and
                    // the items loop; the cached/layer fallbacks live below.
                    // `WorldItem.UpdateItem_VisualEffects` lights (S1-E-5)
                    // (`WorldItem.cs:1333-1680`). The C# runs them once per live
                    // drop per tick, in `Main.item` slot order, at the end of
                    // `WorldItem.Update` (`:436`); `items` here is that same slot
                    // order after the step. No arm in THIS feed draws `Main.rand`
                    // (the rand/essScale head `:1223-1323` feeds from the fixed
                    // step instead, `item_lights.rs`), so the placement relative
                    // to the sim leaves the stream untouched.
                    // `Lighting.AddLight`'s `!Main.gamePaused` gate
                    // (`Lighting.cs:163`), the `Main.GameUpdateCount` freshness
                    // stamp and `CaptureManager.Instance.IsCapturing`
                    // (`LightingEngine.cs:51-57`, `:211-238`); sample all three
                    // once for the whole entity-light feed below.
                    self.entity_lights.set_frame(
                        self.game_paused,
                        self.game_update_count,
                        self.capture.is_capturing(),
                    );
                    for drop in items.iter() {
                        // `WorldItem.UpdateShimmer`'s shimmered glow is fed from
                        // the fixed step (`world_sim/items.rs`), where the C#
                        // adds it (`WorldItem.cs:491`) with the pre-ramp
                        // `shimmerTime` and pre-move `Center`.
                        let Some(def) = crate::registry::get(drop.kind) else {
                            continue;
                        };
                        let wet = drop.box_is_wet(world);
                        if let Some((x, y, rgb)) = crate::entity_lights::item_light(
                            def,
                            drop.pos,
                            crate::item::SIZE,
                            wet,
                            &params,
                        ) {
                            self.entity_lights.add(x, y, rgb);
                        }
                    }
                    // The NPC `AI` lights (S1-E-5): the aiStyle-8 tail
                    // (`NPC.cs:21280-21373`) runs per live NPC per update in
                    // `Main.npc` slot order; the port collects the same
                    // sources here after the step, in the same slot order.
                    // The C# adds `netOffset` around the chain (`:21371`/
                    // `:21469`), but aiStyle 8 is in `NoMultiplayerSmoothingByAI`
                    // (`NPCID.cs:4821` = {6,8,37}), where the C# zeroes it
                    // (`NPC.cs:91545-91548`) — so the raw top-left is exact. The
                    // same raw `pos` serves the arms with no bracket at all
                    // (25409/26582/34746/35455/49225/61832).
                    // No arm draws `Main.rand` (the dust halves are skipped,
                    // `npc_lights.rs`), so the placement relative to the sim
                    // leaves the stream untouched.
                    // W4-c20: the probe light's `FindClosestPlayer` gate
                    // (`NPC.cs:36572-36576`) — no live player reads as
                    // -1/dead in the C#'s single-player slot.
                    let player_dead = player.as_ref().map_or(true, |p| p.dead);
                    for n in npcs.iter() {
                        if n.hp <= 0 {
                            continue;
                        }
                        let (w, h) = n.size();
                        let pos = Vec2::new(n.x, n.y);
                        // Audit 4 c12610/c12611 — the `npc_lights` sources
                        // (`NPC.cs:21399`/`:21455`/`:21460`/`:35455`/`:49225`/
                        // `:61832`) call `Lighting.AddLight` inside `AI()`,
                        // BEFORE the post-AI integration (`NPC.cs:91729-91737`):
                        // feed them the AI-entry position snapshot
                        // (`pre_ai_x`/`pre_ai_y`, stamped in
                        // `Npc::update_style_ai_gore_inner`), not the post-step
                        // `n.x`/`n.y` (the `npc_lights_a` c12612/c12616
                        // convention).
                        let ai_pos = Vec2::new(n.pre_ai_x, n.pre_ai_y);
                        if let Some((x, y, rgb)) = crate::npc_lights::npc_light(
                            n.kind,
                            ai_pos,
                            w,
                            h,
                            n.ai[0],
                        ) {
                            self.entity_lights.add(x, y, rgb);
                        }
                        // W4-f47 keep-one 144 — the ShimmerSlime 676's
                        // `AddLight(base.Center, 23)` (`NPC.cs:61130`):
                        // the shimmer-torch pulse, RNG-free (the
                        // npc_lights seam; the dust half rides the sim's
                        // slot-turn drain).
                        if let Some((x, y, rgb)) = crate::npc_lights::shimmer_slime_light(
                            n.kind,
                            ai_pos,
                            w,
                            h,
                            &params,
                        ) {
                            self.entity_lights.add(x, y, rgb);
                        }
                        // W4-c20: the FIRST-half NPC AddLight sites
                        // (`NPC.cs:21307-:48641`, `npc_lights_a.rs`).
                        // The kind sets are disjoint from the aiStyle-8
                        // tail above, so no site double-feeds. The
                        // BurningSphere's else arm sits inside the C#'s
                        // 2-iteration dust loop (`:21517`) — the count
                        // is part of the port (the list pair's key
                        // hashes every entry). No arm draws RNG.
                        if let Some((x, y, rgb)) =
                            crate::npc_lights_a::npc_light_a(n, world, player_dead)
                        {
                            for _ in 0..crate::npc_lights_a::npc_light_a_emits(n.kind) {
                                self.entity_lights.add(x, y, rgb);
                            }
                        }
                        // The NPC lights SECOND half (W4-e7, S1-E-5):
                        // `NPC.cs:49929-92412`'s 40 sites — the destroyer
                        // airborne / probe / town / Medusa / torch-zombie /
                        // fighter-tail / slime AI arms, the buff-VFX fire
                        // lights, the trail mode-4 duplicates and the
                        // cast-light arms (`npc_lights_b.rs`). Same slot
                        // order, same one-list-pair feed; no arm draws
                        // `Main.rand` (the rand halves are cited skips),
                        // so the placement leaves the streams untouched.
                        // The Horseman `:63168` is fed below (W-10) — the
                        // module records it as a census-only no-double-feed.
                        for (x, y, rgb) in crate::npc_lights_b::npc_lights_b(n, world, &params) {
                            self.entity_lights.add(x, y, rgb);
                        }
                        // S1-D-4 W-10: the Horseman's unconditional
                        // `Lighting.AddLight(Center, 0.4, 0.36, 0.2)`
                        // (`NPC.cs:63168`) — slice B's pure fn, no RNG
                        // (the npc_lights precedent above). C# passes
                        // `Center` of the raw `position` (no `netOffset`
                        // bracket in the type-315 block), so `pos` stays raw.
                        if let Some((x, y, rgb)) = crate::npc_ai_unicorn_b::horseman_light(
                            n.kind,
                            pos,
                            w,
                            h,
                        ) {
                            self.entity_lights.add(x, y, rgb);
                        }
                        // W4-f8 (S1-E-5 third NPC batch): the DD2 body
                        // casts — `Utils.PlotTileLine(Top, Bottom, width,
                        // CastLightOpen)` for the etherian skeletons
                        // 566/567 (`NPC.cs:64349`, AI_107's case
                        // head) and the Dark Mages 564/565 (`:66686`,
                        // AI_109's per-kind block). RAW position
                        // (neither arm wraps netOffset), RNG-free — the
                        // same draw-side feed precedent as above.
                        for (x, y, rgb) in crate::npc_lights_c::dd2_body_cast_light(n, world) {
                            self.entity_lights.add(x, y, rgb);
                        }
                        // The small-kinds wiring wave (S1-D-3-wire-smallkinds):
                        // the BlazingWheel's centre light (`NPC.cs:24815-24816` —
                        // the green term reads the pulsing `Main.mouseTextColor`).
                        // The ForceBubble's constant (0.1, 0.5, 0.7) at the
                        // truncated centre tile (`NPC.cs:35455`) is owned by the
                        // `npc_lights::npc_light` table above (fed once per live
                        // bubble; the pop tick zeroes hp, the `hp <= 0` gate). Both
                        // are RNG-free.
                        match n.kind {
                            NpcKind::BlazingWheel => {
                                // `NPC.cs:24815-24816` — the arm reads the
                                // RAW `position` (no `netOffset`; contrast the
                                // aiStyle-8 tail), so the smoothing offset must
                                // not reach the light. Prefer the PRE-move tile
                                // the sim stored from `ai_style21` (C# casts
                                // inside `AI()`, before `UpdateCollision`); the
                                // post-step re-derive is the fallback.
                                if let Some((x, y)) = n.blazing_wheel_light {
                                    let g =
                                        0.3 + (270 - self.mouse_text_color as i32) as f32 / 400.0;
                                    self.entity_lights.add(x, y, [0.9, g, 0.2]);
                                } else {
                                    let (x, y, rgb) =
                                        crate::npc_ai_style21::blazing_wheel_light(
                                            n.x,
                                            n.y,
                                            (w, h),
                                            self.mouse_text_color,
                                        );
                                    self.entity_lights.add(x, y, rgb);
                                }
                            }
                            // W4-c9 — the snail family's aiStyle-67
                            // lights (`NPC.cs:34746`/`:34750`): the
                            // 360 blue / 655 orange at the truncated
                            // centre tile. RNG-free (the npc_lights
                            // convention).
                            NpcKind::GlowingSnail | NpcKind::MagmaSnail => {
                                // a04-s118-4: prefer the arm's PRE-move
                                // request (`NPC.cs:34746`/`:34750`, cast inside
                                // `AI()`); the post-step re-derive is the
                                // fallback for a tick the arm did not run.
                                if let Some((x, y, rgb)) = n.snail_light {
                                    self.entity_lights.add(x, y, rgb);
                                } else if let Some((x, y, rgb)) = crate::npc_lights::snail_light(
                                    n.kind,
                                    pos,
                                    w,
                                    h,
                                ) {
                                    self.entity_lights.add(x, y, rgb);
                                }
                            }
                            // W4-c11: the Tesla Turret's blue light — the
                            // ai[1]/60-scaled fade (`NPC.cs:35532`) then
                            // the constant (0.1, 0.5, 0.7) (`:35540`), at
                            // the truncated centre tile 10 px up. RNG-free.
                            NpcKind::MartianTurret => {
                                let (x, y, rgb) = crate::npc_ai_style73::turret_light(
                                    n.ai[1],
                                    (pos.x + w / 2.0, pos.y + h / 2.0),
                                );
                                self.entity_lights.add(x, y, rgb);
                            }
                            _ => {}
                        }
                        // A02-0021 — the Cultist Tablet 437's constant light
                        // (`NPC.cs:37320-37323`) has ONE owner: the sim's
                        // style-83 step (`world_sim/npcs.rs`: `out.light` ->
                        // `cultist_tablet_light`). The old stale draw-side
                        // `cs_id() == 437` arm double-fed every live tablet
                        // (once here, once from the sim) and fired on the
                        // early-return ticks the C# tail skips.
                    }
                    // `Player.UpdateBuffs`' Shine arm (`Player.cs:10068-10071`,
                    // S1-E-7 wave A): the 0.8/0.95/1.0 light at the player's
                    // center tile while buff 11 is held. No RNG — the feed
                    // leaves the streams untouched. The source is captured in
                    // the fixed `Player::update` right after
                    // `update_buffs_tick` (before `remove_expired_buffs`, at the
                    // pre-movement centre), so the 1 → 0 expiry tick still
                    // emits; `player_lights.rs` below deliberately skips buff
                    // 11 so the family never double-feeds it.
                    // (Feed order follows `Main.Update`'s family order:
                    // Players, NPCs, Projectiles, Items, Dust —
                    // `Main.cs:17754-17783`.)
                    if let Some(p) = player.as_ref() {
                        if let Some((x, y, rgb)) = p.shine_light {
                            self.entity_lights.add(x, y, rgb);
                        }
                    }
                    // The Player `AddLight` family (S1-E-5,
                    // `player_lights.rs`): the `UpdateBuffs` buff arms
                    // (`Player.cs:10215`/`:10316`/`:10466` — Shine `:9995`
                    // is fed above by S1-E-7a), the `UpdateEquips`
                    // accessory walk (`:15224-15262`) and
                    // `ItemCheck_EmitHeldItemLight` (`:49810-50194`) —
                    // the C# runs them in that order inside
                    // `Player.Update` (`:25566`/`:25633`/`:31827`); the
                    // port collects them here after the step, like the
                    // item/NPC feeds above, feeding the SAME
                    // `EntityLights` pair. No ported arm draws
                    // `Main.rand` — every rand-bearing dust branch is
                    // skipped wholesale — so the placement leaves the
                    // UpdatePlayers stream untouched. The dead player
                    // is skipped like the dead NPCs (the port's death
                    // path clears the buffs; vanilla's residual light
                    // while dead needs the unported death visuals).
                    if let Some(p) = player.as_ref().filter(|p| !p.dead) {
                        let held_kind = inventory
                            .get(*selected)
                            .filter(|s| s.count > 0)
                            .map_or(0, |s| s.kind);
                        // c1572 — the held slot's rolled prefix: the Chillet
                        // swing light's `GetAdjustedItemScale(sItem)` reads
                        // the prefixed `item.scale` (`Item.cs:577`,
                        // `Player.cs:45504`/`:45600-45602`).
                        let held_prefix = inventory
                            .get(*selected)
                            .filter(|s| s.count > 0)
                            .map_or(0, |s| s.prefix);
                        // The rest anchor's `heldItemFrame.Width` — the
                        // same icon width the draw layer reads
                        // (`render/entities.rs::held_item_quad`).
                        let held_frame_w = lookups
                            .item_icon(held_kind)
                            .map_or(0.0, |(_, w, _)| w);
                        for (x, y, rgb) in crate::player_lights::player_lights(
                            p,
                            held_kind,
                            held_frame_w,
                            p.zones,
                            world,
                            &params,
                            &self.player_name,
                        ) {
                            self.entity_lights.add(x, y, rgb);
                        }
                        // The Player GAP batch (S1-E-5 W4-e7 census close,
                        // `player_lights_b.rs`): the 10 dropped sites whose
                        // mount/armor/wing/melee/phase-color dependencies have
                        // since landed — Rudolph's trail, the three armor-set
                        // lights, the Chillet dash + melee-swing lights, the
                        // Kazzymodus wing and the phase-blade held light. Same
                        // ONE `EntityLights` pair, no RNG (every rand-bearing
                        // dust branch skipped wholesale). The held frame's
                        // height rides the swing lights' hitbox; the held
                        // slot's prefix feeds the Chillet swing light's
                        // prefixed item scale (c1572).
                        let held_frame_h = lookups
                            .item_icon(held_kind)
                            .map_or(0.0, |(_, _, h)| h);
                        for (x, y, rgb) in crate::player_lights_b::player_lights_b_prefixed(
                            p,
                            held_kind,
                            held_prefix,
                            held_frame_w,
                            held_frame_h,
                        ) {
                            self.entity_lights.add(x, y, rgb);
                        }
                    }
                    // The world gore `AddLight` family (S1-E-5, J8-5,
                    // `Gore.cs:1059-1082`): `Main.UpdateWorld_Gores` walks
                    // slots 0..600 between the NPC and projectile passes
                    // (`Main.cs:17771-17777`); the port collects the same
                    // sources here after the step, in slot order. Only types
                    // 16/17 carry a non-zero `light`, and no arm draws
                    // `Main.rand`, so the stream is untouched.
                    crate::gore_lights::feed_gore_lights(
                        gore,
                        &mut self.entity_lights,
                        // `Main.timeForVisualEffects` (double, `Main.cs:1280`;
                        // c5550: pass the f64 tick count un-narrowed).
                        self.time_for_visuals,
                    );
                    // c1574 — `Projectile.ProjLight` (`Projectile.cs:16153-
                    // 16661`) is NOT fed here any more: the C# calls it once per
                    // movement sub-step inside `Update`'s `while (numUpdates >=
                    // 0)` loop (`:17041`, after `HandleMovement` and the
                    // `if (!active) return;` at `:17037-17040`), so a
                    // sub-stepped projectile lights every intermediate box.
                    // `projectile.rs::update_dust` captures the chain per
                    // sub-step through `proj_lights::proj_light` into the pool's
                    // `pending_proj_lights`, which the world-sim pass drains into
                    // the same `EntityLights` pair. This loop keeps only the
                    // AI-side lights that sit outside `ProjLight`.
                    for p in projectiles.slots().iter().filter(|p| p.active) {
                        // A04-0094 — the 1092 book's per-tick `Lighting.AddLight
                        // (base.Center, 0.3f, 0.25f, 0.1f)` (`Projectile.cs:
                        // 25653`) is owned by `proj_lights_a.rs`'s 1092 arm
                        // (`:25651-25653`), which already feeds both the draw
                        // pass and the per-sub-step sim capture; the duplicate
                        // draw-side arm (and its stale `:25394` cite) is gone.
                        // W4-g56 — `AI_154_VoidLens`'s `VoidLensHelper.Update`
                        // (`Projectile.cs:53053` → `VoidLensHelper.cs:34-38`):
                        // `AddLight(Center, 0.4, 0.2, 0.9)` — the Vector2
                        // overload tiles by `(int)(v / 16f)`
                        // (`Lighting.cs:140-143`). The lens row's `light` is
                        // 0, so the ProjLight chain contributes
                        // nothing; this is the AI-side source, collected
                        // here like the tile lens's (one frame late, the
                        // EntityLights convention). The dust half stays
                        // skipped (the S1-G-1 wave-D RNG-order rule).
                        if p.kind == crate::projectile::VOID_LENS && !self.game_paused {
                            let cx = p.pos.x + p.w * 0.5;
                            let cy = p.pos.y + p.h * 0.5;
                            self.entity_lights.add(
                                (cx / TILE_PX) as i32,
                                (cy / TILE_PX) as i32,
                                [0.4, 0.2, 0.9],
                            );
                        }
                    }
                    // The projectile AI-arm lights, second wave (S1-E-5,
                    // W4-e6, `proj_ai_lights.rs`): the `AddLight` sites
                    // OUTSIDE `ProjLight` — `AI_001`'s per-type arms
                    // (`Projectile.cs:55113`…`:56120`), `AI_026`'s foxsparks
                    // pair (`:59188`/`:59201`), `AI_062`'s StardustCell
                    // (`:66141`), `AI_075`'s LaserDrill (`:67306`),
                    // `AI_130`'s FlameBurst tower pairs (`:69172-69273`) and
                    // `AI_138`'s ExplosiveTrap tail (`:70398`). Like the
                    // `ProjLight` feed above, the port collects the sources
                    // here after the step in `Main.projectile` slot order;
                    // an arm whose kind has no `proj_data` row is absent
                    // wholesale. No ported arm draws `Main.rand`, so the
                    // placement leaves the UpdateProjectiles stream
                    // untouched. The anchor box is the slot's pre-integration
                    // `old_position` (the C# `AI()` box, latched before
                    // `UpdatePosition`'s `position += velocity`); a freshly
                    // spawned slot (old_position still ZERO, no AI tick yet)
                    // emits nothing, matching the C# spawn tick.
                    for p in projectiles.slots().iter().filter(|p| p.active) {
                        if p.old_position == Vec2::ZERO {
                            continue;
                        }
                        // The 445 LaserDrill's distance gate reads the
                        // owner's `RotatedRelativePoint(MountedCenter)`
                        // (`AI_075`'s `vector`, `Projectile.cs:67165`).
                        // The port is single-player: `owner == 0` resolves
                        // the local player (the `map_layers.rs` /
                        // `ai_drill` precedent); every other owner has no
                        // player slot, so the hand stays `None` and the
                        // arm skips (the C# reads `Main.player[owner]`
                        // unconditionally — the no-owner kill precedent).
                        let hand = player.as_ref().filter(|_| p.owner == 0).map(|pl| {
                            let (mx, my) = pl.mounted_center();
                            pl.rotated_relative_point(Vec2::new(mx, my), 0)
                        });
                        for (x, y, rgb) in crate::proj_ai_lights::proj_ai_lights_vel(
                            p.kind,
                            p.old_position,
                            p.vel,
                            p.w,
                            p.h,
                            p.alpha,
                            p.local_ai[0],
                            hand,
                        ) {
                            self.entity_lights.add(x, y, rgb);
                        }
                    }
                    // The projectile AI-arm lights, FIRST wave (S1-E-5,
                    // W4-c19, `proj_lights_a.rs`): sites 1-67 of the 107
                    // (`Projectile.cs:16655`…`:54071`). A04-0076 — this
                    // draw-side post-step feed was REMOVED: C# emits these
                    // lights BEFORE `oldPosition = position; HandleMovement`
                    // (`:16733-16735`, `:16785`, `:17023-17025`), so the
                    // per-sub-step capture in `projectile.rs::update_dust`
                    // (pre-AI/pre-move point) is their single owner; a
                    // post-step sample here lit the next tile one tick ahead.
                    // `Lighting.NotRetro` (`Lighting.cs:63-73`): the 895/896
                    // pet casts dim their base colour by `0.8` in the
                    // Retro/Trippy modes (`Projectile.cs:35612`/`:35626`).
                    let retro_light = matches!(
                        *light_mode,
                        tr_core::lighting::LightMode::Retro
                            | tr_core::lighting::LightMode::Trippy
                    );
                    for p in projectiles
                        .slots()
                        .iter()
                        .filter(|p| p.active && !game_paused_for_specials)
                    {
                        // The hooks' anchor is the owner's `MountedCenter`
                        // (`AI_007`, `Projectile.cs:52572`). Single-player
                        // fold: `owner == 0` resolves the local player (the
                        // e6 `ai_drill` hand precedent); every other owner
                        // has no player slot, so the anchor stays `None`
                        // and the arm skips.
                        let mounted_center =
                            player.as_ref().filter(|_| p.owner == 0).map(|pl| {
                                let (mx, my) = pl.mounted_center();
                                Vec2::new(mx, my)
                            });
                        // A04-0076 — site 3's Chillet mount light and sites
                        // 4-67's AI-arm lights (`proj_lights_a.rs`) are owned
                        // by `projectile.rs::update_dust`'s pre-move capture;
                        // the post-step `chillet_mount_light` /
                        // `proj_lights_a_ctx` calls are gone (they sampled the
                        // next tile, one tick ahead of C#).
                        // W4-c39 (the surviving graft, research/114 §1c) —
                        // `AI_166_Dove`'s lantern light cast
                        // (`Projectile.cs:47568-47569`): `(1, 0.6, 0.1) *
                        // (1 - alpha/255)` at the lantern's centre. The AI
                        // writes it per tick (not the SetDefaults `light`
                        // slice), so it rides the feed directly. d17's
                        // in-file `ai_dove` machine skips the light (no pool
                        // layer); this frame-side seam is c39's unique
                        // contribution, grafted beside the canonical machine.
                        if p.kind == crate::projectile::RELEASE_LANTERN {
                            let num2 = 1.0 - p.alpha as f32 / 255.0;
                            let cx = (p.pos.x + p.w * 0.5) / TILE_PX;
                            let cy = (p.pos.y + p.h * 0.5) / TILE_PX;
                            self.entity_lights.add(
                                cx as i32,
                                cy as i32,
                                [num2, 0.6 * num2, 0.1 * num2],
                            );
                        }
                        // a07-pets-01-1 — `AI_124`'s light half
                        // (`Projectile.cs:35598-35634`): the 650 Suspicious
                        // Looking Tentacle and the 895 Fairy Queen / 896
                        // Pumpking pets cast FOUR `Utils.PlotTileLine(...,
                        // CastLightOpen)` walks per tick — the pet's own
                        // `Center → Center + velocity * 6` and
                        // `Left → Right` pairs plus the owner's. Multi-light
                        // AI sources are collected draw-side (the `ProjLight`
                        // family's convention), one frame late through
                        // `EntityLights`; the sim's single-light
                        // `wants_ai_light` seam cannot carry four walks.
                        if matches!(
                            p.kind,
                            crate::projectile::SUSPICIOUS_TENTACLE
                                | crate::projectile::FAIRY_QUEEN_PET
                                | crate::projectile::PUMPKING_PET
                        ) {
                            // The single-player `owner == 0` fold (the
                            // `ai_drill` hand precedent): the owner walks read
                            // `player13`; every other owner has no player slot.
                            if let Some(pl) = player.as_ref().filter(|_| p.owner == 0) {
                                for (x, y, rgb) in pet_light_casts(world, p, pl, retro_light) {
                                    self.entity_lights.add(x, y, rgb);
                                }
                            }
                        }
                        // c16145 — `AI_075`'s Laser Drill 445 beam flood
                        // (`Projectile.cs:67298-67305`): the `>= 30f` hand
                        // distance `PlotTileLine(Center - vector6, Center, 8f,
                        // CastLightOpen)` at `vector5 * 0.8f`; draw-side and
                        // one frame late like the pet casts, RNG-free.
                        if p.kind == crate::projectile::LASER_DRILL {
                            if let Some(pl) = player.as_ref().filter(|_| p.owner == 0) {
                                for (x, y, rgb) in laser_drill_light_cast(world, p, pl) {
                                    self.entity_lights.add(x, y, rgb);
                                }
                            }
                        }
                        // `Main.DrawProj`'s hook-chain light arms (`Main.cs:
                        // 29729-29783` type 332 Christmas Hook, `:29925-29929`
                        // type 488 Illuminant Hook): the port's hook-chain
                        // draw (`render/ropes.rs::draw_hook_chain`) owns only
                        // the generic aiStyle-7 links, so the 332/488 tiles
                        // feed from here into the same `EntityLights` pair
                        // (one frame late, the draw-side convention). The 488
                        // chain sheet is `TextureAssets.Chains[488 - 486] =
                        // Chains[2]` (`:29810-29813`), 12 px high. C#
                        // `mountedCenter` carries the mount-52 offset
                        // (`:28645-28649`). RNG-free.
                        if matches!(
                            p.kind,
                            crate::projectile::CHRISTMAS_HOOK
                                | crate::projectile::ILLUMINANT_HOOK
                        ) {
                            if let Some(mut mc) = mounted_center {
                                if let Some(pl) = player.as_ref().filter(|_| p.owner == 0) {
                                    if pl.mount.is_active() && pl.mount.kind() == 52 {
                                        mc += Vec2::new(pl.facing as f32 * 14.0, -10.0);
                                    }
                                }
                                let (cx, cy) = p.center();
                                let mut chain = Vec::new();
                                if p.kind == crate::projectile::CHRISTMAS_HOOK {
                                    crate::tile_lights::christmas_hook_chain_lights(
                                        Vec2::new(cx, cy),
                                        mc,
                                        &mut chain,
                                    );
                                } else {
                                    crate::tile_lights::illuminant_hook_chain_lights(
                                        Vec2::new(cx, cy),
                                        mc,
                                        12.0,
                                        &mut chain,
                                    );
                                }
                                for (x, y, rgb) in chain {
                                    self.entity_lights.add(x, y, rgb);
                                }
                            }
                        }
                    }
                    // The Dust `UpdateDust` lights (S1-E-5, dust family):
                    // the RNG-free AddLight arms of the FIRST ladder
                    // (`Dust.cs:483-1047`, `dust_lights.rs`) run per active
                    // dust per update in `Main.dust` slot order; the port
                    // collects the same sources here after the dust pass,
                    // in the same slot order. No arm draws `Main.rand` and
                    // none mutates the pool (the witness test in
                    // `dust_lights.rs` pins the stream), so the placement
                    // relative to the sim leaves the fixed-step order exact.
                    crate::dust_lights::feed_dust_lights(dust, &params, &mut self.entity_lights);
                    let sky_uv = atlas
                        .as_ref()
                        .and_then(|a| assets::Lookups::sheet_uv(a, "Background_0"));
                    let mut style = LightStyle::for_mode(*light_mode);
                    // S1-E-19: White/Retro/Trippy select the LEGACY engine
                    // (`Lighting.Mode` setter, `Lighting.cs:45-56`); the style
                    // transforms become pass-throughs — the engine itself
                    // produces the mode's light (White's luminance collapse,
                    // Retro's subtractive falloff, Trippy's per-channel
                    // falloff). Color keeps the modern engine and its style.
                    let legacy_active = *light_mode != tr_core::lighting::LightMode::Color;
                    if legacy_active {
                        style.grayscale = false;
                        style.levels = 0;
                        style.perturb = 0.0;
                    }
                    // `Lighting.UpdateGlobalBrightness` (`Lighting.cs:108-116`):
                    // the Darkness debuff's `blind` flag drops GlobalBrightness
                    // 1.2 → 1.0 while it lasts.
                    if player
                        .as_ref()
                        .is_some_and(|p: &crate::player::Player| p.blind)
                    {
                        style.brightness = 1.0;
                    }
                    // The Dust `UpdateDust` SECOND-chain lights (S1-E-5,
                    // W4-g13 — the research/202 flag-a orphan closure): the 52
                    // RNG-free AddLight arms `Dust.cs:1061-2312`
                    // (`dust_lights_b.rs`), fed immediately after the FIRST
                    // ladder in the same `Main.dust` slot order, reading the
                    // POST-move pool (d50 owns the move). The 244-247/43
                    // ambient sample is `Lighting.GetColor` (the light map ×
                    // GlobalBrightness, `main_dust::light_color_bytes`); the
                    // 27/45 player push and the 35 wet probe ride the same
                    // seams d50's `DustPhysicsEnv` uses. No arm draws
                    // `Main.rand` (the witness in `dust_lights_b.rs` pins the
                    // stream), so the placement leaves the fixed-step order
                    // exact. Placed after the brightness block so the ambient
                    // sample reads the Darkness-adjusted GlobalBrightness.
                    {
                        let (pvx, pvy, pwet) = player
                            .as_ref()
                            .map_or((0.0, 0.0, false), |p| (p.vx, p.vy, p.wet));
                        let brightness = style.brightness;
                        let lc = |x: i32, y: i32| {
                            crate::main_dust::light_color_bytes(light, brightness, x, y)
                        };
                        let wet = |pos: Vec2, w: f32, h: f32| {
                            crate::player::wet_collision(world, pos.x, pos.y, w, h)
                        };
                        let chain_env = crate::dust_lights_b::ChainLightEnv {
                            player_wet: pwet,
                            player_velocity: Vec2::new(pvx, pvy),
                            light_color: &lc,
                            wet_collision: &wet,
                        };
                        crate::dust_lights_b::feed_dust_chain_lights(
                            dust,
                            &params,
                            &chain_env,
                            &mut self.entity_lights,
                        );
                    }
                    // A05-0115 — the `ParticleOrchestrator.Spawn_LightningSmall`
                    // `Lighting.AddLight(settings.PositionInWorld, (0.4, 0.8, 1) * 0.7)`
                    // (`ParticleOrchestrator.cs:3635`): the emitter queued its tile
                    // coords on the dust pool at spawn time; drain them into the
                    // one per-frame list pair alongside the dust lights.
                    for (x, y, rgb) in dust.pending_lights.drain(..) {
                        self.entity_lights.add(x, y, rgb);
                    }
                    // `Main.ForcedMinimumZoom` (`Main.cs:63694-63704`, computed per
                    // draw) splits the two view matrices: the background chain
                    // zooms to the bare floor (`BackgroundViewMatrix.Zoom`,
                    // `:63703`) and the world chain multiplies it by the clamped
                    // `GameZoomTarget` (`GameViewMatrix.Zoom`, `:63704`) — the
                    // port's `zoom` is that clamp (S1-B-5, S1-G-7).
                    // `bg_zoom`/`world_zoom`/`draw_cam` were hoisted above the
                    // light params (the water style they feed is read there).
                    let surface_px = world.world_surface as f32 * TILE_PX;
                    // `Main.DrawWaters`' `liquidAlpha` ramp and `Main.waterStyle`
                    // write (`Main.cs:59074-59099`) now run once per
                    // `renderCount == 1` DrawWaters phase and skip under
                    // `DebugOptions.hideWater` (c1579-c1582), above — before the
                    // light params that read them.
                    // `Main.DoDraw_Waterfalls` + `WaterfallManager.AddLight`: the
                    // waterfall walk runs once per frame, before the light map and
                    // outside the G6-cached world pass — its quads are buffered for
                    // the tile pass and its `AddLight` list feeds the light compute.
                    // Running it unconditionally (not only on world-range rebuilds)
                    // keeps the light feed a pure function of the frame index.
                    // W4-g68: the leaf spawns go straight into `App.gore`
                    // (`Main.gore`) during the tile/foliage passes — no
                    // intermediate Vec. The `Main.rand` stand-in for the
                    // draw-side `NewGore*` internals is the bare global
                    // stream (the C# `DrawTiles_EmitParticles` runs outside
                    // every SwapRandom block; the per-frame pinning of the
                    // gate stream stays below in `draw_tiles`).
                    // `Main.cs:65028-65038` (`DoDraw_Waterfalls`): the whole
                    // `waterfallManager.Draw()` walk is wrapped in
                    // `if (!DebugOptions.hideWater)` (`c0128`). Hiding water
                    // therefore also suppresses `Draw`'s `AddLight` feed, the
                    // sparkle drain and the quad collection, while
                    // `FindWaterfalls` (`Main.cs:63545`) keeps running.
                    // A07-0019 / `Main.cs:63543-63545`, `:63822-63835`,
                    // `:63850`, `:65028-65038`: `DoDraw_Waterfalls` sits inside
                    // `DoDraw_WallsTilesNPCs`, after the `gameMenu` return, the
                    // `onlyDrawFancyUI` return and the `mapFullscreen` return
                    // (`:63886`), so the waterfall walk (`AddLight`,
                    // `TrySparkling`'s `Main.rand` roll, quads) never runs on
                    // those frames.
                    if !is_front && !fancy_ui_open && !fullscreen_map_open {
                    if !crate::env::no_waterfall() && !crate::debug_options::hide_water() {
                        // `Main.screenPosition` / `screenWidth` / `screenHeight`
                        // for both ambience scans and the rain-arm view cull
                        // (`WaterfallManager.cs:381`/`:687-691`/`:710-714`): the
                        // unscaled world-pixel view, top-left = draw_cam -
                        // screen/2 (the S1-E-19 `Camera.UnscaledPosition`
                        // convention).
                        let screen_info = tr_core::waterfall::ScreenInfo {
                            position: [draw_cam.x - screen.x * 0.5, draw_cam.y - screen.y * 0.5],
                            width: screen.x,
                            height: screen.y,
                        };
                        // `Main.drewLava` (`Main.cs:1200`; reset at the
                        // `DrawWaters` head `:59081`, set true at `:59564`):
                        // the port's liquid passes do not port the true-store,
                        // so the flag rides false; `WaterfallManager.Draw`
                        // clears it at `:1125` either way.
                        // `WaterfallManager.Draw`'s head (`WaterfallManager.cs:1120`):
                        // the `_shouldShowInvisibleBlocksAndWalls` latch GetAlpha's
                        // default arm reads (`:1037`) — the same value the light
                        // params carry (`Main.ShouldShowInvisibleBlocksAndWalls`,
                        // `Main.cs:59650-59657`).
                        waterfall.set_show_invisible(params.draw_invisible_walls);
                        // `Main.DiscoR/G/B` (`Main.cs:959-963`): the disco fall
                        // (tile 160 → type 2) reads the SHARED statics the
                        // lighting scanner reads (`StylizeColor` case 2,
                        // `WaterfallManager.cs:1010-1012`; `AddLight` case 2,
                        // `:1084`). The cycle is `DoUpdate_AnimateDiscoRGB`
                        // (`Main.cs:19591-19648`), stepped by `advance_disco`;
                        // latch the same values the `LightParams` carry.
                        // (W4-g75 final sweep `d118f7ba`, folded.)
                        waterfall.set_disco_rgb(params.disco);
                        let (lights, waterfall_scan, lavafall_scan) = waterfall.draw_with_rng(
                            world,
                            light,
                            &style,
                            anim_time,
                            liquid_alpha,
                            params.mouse_text_color,
                            // `TrySparkling` rolls and `Dust.NewDust` draws on
                            // the global `Main.rand` (`WaterfallManager.cs:1048`,
                            // `:1061-1064`): the bare global stream, the same
                            // `Main.rand` stand-in the gore/leaf draw paths use.
                            self.rngs.global(),
                            screen_info,
                            false,
                            Some((&mut *dust, &draw_spawn_ctx)),
                        );
                        scratch.waterfall_quads = waterfall.take_quads();
                        // `Main.ambientWaterfallX/Y/Strength` +
                        // `Main.ambientLavafallX/Y/Strength`
                        // (`WaterfallManager.cs:685-729` scans, `:960-965`
                        // stores): the near-screen strength sums and the
                        // nearest segments' cell-centre world pixels — the
                        // waterfall/lavafall loops' volume/pan inputs
                        // (`Main.Ambience`, `Main.cs:13475-13508`). Honey
                        // falls feed neither triple (`:708`'s kind-14 skip).
                        self.ambient_waterfall = (
                            waterfall_scan.strength,
                            waterfall_scan.x,
                            waterfall_scan.y,
                        );
                        self.ambient_lavafall = (
                            lavafall_scan.strength,
                            lavafall_scan.x,
                            lavafall_scan.y,
                        );
                        // `Main.cs:63850` runs `Lighting.LightTiles` BEFORE the
                        // world draw (`:63934`) and `DoDraw_Waterfalls`
                        // (`:65034`): `WaterfallManager.Draw`'s `AddLight` calls
                        // (`WaterfallManager.cs:464`/`:548`) land in the NEXT
                        // frame's light pass (`LightingEngine.cs:211-236`), not
                        // this one. `scratch.waterfall_lights` still carries the
                        // PREVIOUS frame's list that the computes below read;
                        // this frame's list is published at the draw tail
                        // (`c0128`/a13-051).
                        // `Lighting.AddLight` (`Lighting.cs:161-167`) drops
                        // every source while `Main.gamePaused`, the waterfall
                        // `AddLight` calls included, so a paused frame publishes
                        // no waterfall light rows (`c1585`).
                        if !self.game_paused {
                            waterfall_lights_next = lights; // c1585
                        }
                        // `WaterfallManager.TrySparkling`: drain the walk's spawns
                        // into the rain module's dust particles.
                        rain.spawn_sparkles(waterfall.take_sparkles());
                    } else {
                        scratch.waterfall_quads.clear();
                        // `scratch.waterfall_lights` still carries the previous
                        // frame's list into this frame's light pass; this frame
                        // drew none (`hideWater` skips `waterfallManager.Draw`,
                        // `Main.cs:65030`) and the draw-tail publish clears the
                        // slot for the next frame.
                    }
                    }
                    // A07-0021 / `LightingEngine.cs:131-136`, `:211-238`:
                    // `ApplyPerFrameLights`'s swap + clear is the tail of
                    // `ProcessBlur` — the modern engine's `engine_state == 3`
                    // `LightTiles` phase — so frames 0..2 only accumulate into
                    // `current` (`_perFrameLights`); Blur then applies every
                    // source added since the previous Blur (up to 4 updates).
                    // The legacy engine owns its `_tempLights` dictionary and
                    // consumes the frame's sources on every `ProcessArea`, so
                    // its swap stays per-frame. `end_frame` itself keeps the
                    // paused (`GameUpdateCount` frozen -> `_oldPerFrameLights`)
                    // and capture arms (`c1586`, `LightingEngine.cs:229-237`).
                    if (legacy_active && !is_front && !fancy_ui_open) || light_present {
                        self.entity_lights.end_frame(); // A07-0021 / c1586
                    }

                    // S1-E-19: `Lighting.LightTiles` (`Main.cs:63850`, after
                    // `FindWaterfalls` at `:63545`) — the legacy engine's
                    // `ProcessArea` for White/Retro/Trippy. The camera inputs
                    // are `Camera.UnscaledPosition/Size` (`Camera.cs:8-10`):
                    // the port's `draw_cam` is the view centre and `screen`
                    // the backbuffer, so the unscaled top-left is
                    // `draw_cam - screen/2`. The `AddLight` list is the
                    // same-update union the modern compute reads.
                    // A07-0019 / `Main.cs:63837-63850`: `Lighting.LightTiles`
                    // is skipped on `gameMenu` and the `onlyDrawFancyUI` early
                    // return (`fullscreen_map` returns later, after `:63850`).
                    if legacy_active && !is_front && !fancy_ui_open {
                        scratch.all_lights.clear();
                        scratch.all_lights.extend_from_slice(&scratch.waterfall_lights);
                        scratch.all_lights.extend_from_slice(self.entity_lights.visible());
                        // `LegacyInputs.water_style` is the stored
                        // `Main.waterStyle`: the last `DrawWaters` write
                        // (`Main.cs:59084`) snapshotted above — on a
                        // `renderCount == 1` phase this frame's, written before
                        // `LightTiles` (`:63850`).
                        let legacy_inputs = tr_core::lighting::legacy::LegacyInputs {
                            render_phases: self.gfx_quality.render_phases,
                            water_style: prev_water_style as u8,
                            // NightOwl (buff 12) arms `nightVision` per tick
                            // (`Player.cs:9999`, S1-E-7 wave A); `blackout` is
                            // buff 80 and `headcovered` buff 163, both live in
                            // the player tick (`buff_frame_wiring.rs:380/384`).
                            night_vision: player.as_ref().is_some_and(|p| p.night_vision),
                            blind: player.as_ref().is_some_and(|p| p.blind),
                            blackout: player.as_ref().is_some_and(|p| p.blackout),
                            headcovered: player.as_ref().is_some_and(|p| p.headcovered),
                            game_paused: self.game_paused,
                            // `GameViewMatrix.Translation`
                            // (`SpriteViewMatrix.cs:149-153`): the zoom
                            // frame's offset — `Round(screen/2 - (screen/2)
                            // / Round(zoom/(1/128))*(1/128))`, banker's
                            // rounding (`Utils.Round`, `Utils.cs:112-115`).
                            // The minimap export reads it (`:375-382`).
                            view_translation: {
                                let q = [
                                    (world_zoom / (1.0 / 128.0)).round_ties_even()
                                        * (1.0 / 128.0),
                                    (world_zoom / (1.0 / 128.0)).round_ties_even()
                                        * (1.0 / 128.0),
                                ];
                                [
                                    (screen.x * 0.5 - screen.x * 0.5 / q[0]).round_ties_even(),
                                    (screen.y * 0.5 - screen.y * 0.5 / q[1]).round_ties_even(),
                                ]
                            },
                            // `Netplay.Connection.StatusMax > 0` (`:341`).
                            net_connecting: self.net_status_max > 0,
                            // `Main.wofNPCIndex >= 0 &&
                            // Main.player[Main.myPlayer].gross`
                            // (`LegacyLighting.cs:678`, S1-E-19d): the
                            // Horrified + living-WoF gate carries the indexed
                            // WoF's position/direction into the gross light
                            // floor. An out-of-range index is the C# try's
                            // abort before any write (`:684`) — `None` here.
                            wof_gross: if world.wof_npc_index >= 0
                                && player.as_ref().is_some_and(|p| p.gross)
                            {
                                npcs.get(world.wof_npc_index as usize).map(|n| {
                                    tr_core::lighting::legacy::WofGrossLight {
                                        position_x: n.x,
                                        direction: n.facing,
                                    }
                                })
                            } else {
                                None
                            },
                            dev_light_tiles_cheat: false,
                        };
                        let engine = legacy_light.get_or_insert_with(|| {
                            tr_core::lighting::legacy::LegacyLighting::new(*light_mode)
                        });
                        let want_mode = match *light_mode {
                            tr_core::lighting::LightMode::White => 1,
                            tr_core::lighting::LightMode::Retro => 2,
                            tr_core::lighting::LightMode::Trippy => 3,
                            _ => 0,
                        };
                        if engine.mode() != want_mode {
                            engine.set_mode(*light_mode);
                        }
                        // `CaptureManager.Instance.IsCapturing`
                        // (`LegacyLighting.cs:827`/`:223`): the two `_tempLights`
                        // clears stay gated while a camera-mode capture runs
                        // (`Main.DoUpdate` returns early, `Main.cs:17161-17165`,
                        // so no new `AddLight` calls arrive and the retained
                        // dictionary is the only dynamic-light source).
                        engine.set_capturing(self.capture.is_capturing());
                        // A07-0022 / `Main.cs:63546-63552`: on a `renderNow`
                        // frame the C# sets `Main.renderCount = 99`, runs two
                        // extra `LightTiles` passes, resets `renderCount = 99`
                        // again and then runs the regular `:63850` pass. For the
                        // legacy engine that is a full `PreRenderPhase`
                        // (count 100 > RenderPhases), a DoColors/shift frame
                        // (count 1) and a second full `PreRenderPhase`
                        // (`LegacyLighting.cs:327-367`).
                        if render_now_frame {
                            let cam_pos = [
                                draw_cam.x - screen.x * 0.5,
                                draw_cam.y - screen.y * 0.5,
                            ];
                            engine.set_render_count(99);
                            engine.process_area(
                                world,
                                cam_pos,
                                [screen.x, screen.y],
                                &params,
                                &legacy_inputs,
                                &scratch.all_lights,
                                None,
                            );
                            engine.process_area(
                                world,
                                cam_pos,
                                [screen.x, screen.y],
                                &params,
                                &legacy_inputs,
                                &scratch.all_lights,
                                None,
                            );
                            engine.set_render_count(99);
                        }
                        // `Main.renderCount` BEFORE this frame's `ProcessArea`
                        // increment (`LegacyLighting.cs:327`): C#
                        // `RenderToTargets` (`Main.cs:58886-58901`) runs ahead
                        // of `Lighting.LightTiles` (`:63850`) and picks the
                        // water RT from the previous count; `light` still holds
                        // the previous frame's presented map here (the C# RT
                        // reads that map; `present_into` runs below).
                        let prev_render_count = engine.render_count();
                        // `RenderToTargets`'s `oldDrawWater` passes write
                        // `Main.ambientLava*` (`Main.cs:59220-59227` scan,
                        // `:59558-59564` store): the foreground pass (`bg=false`,
                        // brightness-gated) on the previous `renderCount == 1`,
                        // the background pass (`bg=true`, brightness gate
                        // bypassed per `:59211`) on the previous `renderCount
                        // == 2`; the triple holds on the other frames of the
                        // `RenderPhases` cycle. Non-retro modes never write (the
                        // triple keeps its last value until a retro frame).
                        if matches!(
                            *light_mode,
                            tr_core::lighting::LightMode::Retro
                                | tr_core::lighting::LightMode::Trippy
                        ) && (render_now_frame
                            || prev_render_count == 1
                            || prev_render_count == 2)
                        {
                            // Live `Main.offScreenRange` (`InitTargets`,
                            // `Main.cs:59794-59806`): the same pure layout
                            // math the target family uses — 192, clamped to
                            // `(_renderTargetMaxSize - num) / 2` when the
                            // padded width overflows the cap.
                            let off_screen_range = tr_render::init_target_layout(
                                (screen.x as u32, screen.y as u32),
                                true,  // FNA runs the HiDef profile
                                false, // `SupportWideScreen = false` (`Main.cs:1927`)
                                tr_render::RENDER_TARGET_MAX_HIDEF,
                            )
                            .offscreen_range as f32;
                            let scan = tr_core::retro_water::ambient_lava_scan(
                                world,
                                light,
                                tr_core::waterfall::ScreenInfo {
                                    position: [
                                        draw_cam.x - screen.x * 0.5,
                                        draw_cam.y - screen.y * 0.5,
                                    ],
                                    width: screen.x,
                                    height: screen.y,
                                },
                                // `bg`: the previous-renderCount==2 background
                                // pass (brightness gate bypassed); `renderNow`
                                // always picks `RenderWater`'s foreground scan
                                // (`Main.cs:58892`, A07-0022).
                                prev_render_count == 2 && !render_now_frame,
                                // `Main.drawToScreen = Lighting.UpdateEveryFrame`
                                // (`Main.cs:63436-63443`, `Lighting.cs:77-87`):
                                // `!RenderTargetsRequired`, i.e. GameViewMatrix
                                // M11 == 1 (`Main.cs:2784-2793`) — this
                                // `world_zoom` is that M11 (a03-W1-1).
                                world_zoom <= 1.0,
                                off_screen_range,
                                false,
                            );
                            self.ambient_lava = (scan.strength, scan.x, scan.y);
                        }
                        // S1-E-19 wave B: the minimap light export
                        // (`TryUpdatingMapWithLight`, `LegacyLighting.cs:371-433`)
                        // rides the engine's `ProcessArea` gate block
                        // (`:341-358`). The `Main.Map` seam borrows the
                        // WorldMap's tiles + `mapTime`; `map_enabled` is
                        // `Main.mapEnabled` (`Main.cs:813`). The changed tiles
                        // come back through the seam and queue for re-upload
                        // (`MapRenderer.QueueChange`'s analog).
                        // c6395/c6396: the legacy export's `CreateMapTile` reads
                        // the live `Main.SceneMetrics` (`MapHelper.cs:2045-2123`)
                        // — attach the frame snapshot instead of `scene = None`.
                        let mut export = map.as_mut().map(|m| {
                            m.legacy_light_export_with_scene(
                                settings.map_enabled,
                                Some(&self.scene_metrics),
                            )
                        });
                        engine.process_area(
                            world,
                            [draw_cam.x - screen.x * 0.5, draw_cam.y - screen.y * 0.5],
                            [screen.x, screen.y],
                            &params,
                            &legacy_inputs,
                            &scratch.all_lights,
                            export.as_mut(),
                        );
                        // Consume the seam (ending its tile/counter borrows)
                        // before re-borrowing the map for the dirty push.
                        let consumed = export.map(|e| (e.changed, e.update_map));
                        if let Some((changed, update_map)) = consumed {
                            if let Some(m) = map.as_mut() {
                                // The legacy export's changed tiles upload
                                // directly (`LegacyLighting.cs:429` calls
                                // `UpdateLighting`, NOT `QueueChange` — only
                                // `MapUpdateQueue` queues, `:82`/`:97`); the
                                // IsChanged bit rides the next DrawToMap walk.
                                m.push_dirty(changed);
                                // `LegacyLighting.cs:432`: `Main.updateMap =
                                // rect` — the consume arm (`Main.cs:61886-61894`)
                                // reads it next frame.
                                if let Some(rect) = update_map {
                                    m.update_map = Some(rect);
                                }
                            }
                        }
                        engine.present_into(light);
                        // The retro `ambientLava*` scan above ran ahead of
                        // `engine.process_area` on the previous frame's light
                        // map, following C# `RenderToTargets`'s renderCount
                        // schedule (`Main.cs:58886-58901`); the legacy scan
                        // that used to sit after `present_into` is retired.
                    }

                    // `TileDrawing.Update` (`TileDrawing.cs:371-391`): the wind WALK
                    // itself lives on the shared world tick now
                    // (`world_sim::weather::update_world_tick`, ×`Main.dayRate`,
                    // `Main.cs:17228-17231`); the sway counters advance in the
                    // 1/60 step below, like the C# (`TilesRenderer.Update()` at
                    // `Main.cs:18092` runs from the fixed 60 Hz `Main.Update`).
                    wind.sway_enabled = settings.tiles_sway && !crate::env::no_wind();
                    // `TR_WIND_FORCE=<speed>`: pin `windSpeedCurrent` so the sway and
                    // the leaf frequency are screenshotable at a chosen strength.
                    if let Some(f) = crate::env::wind_force() {
                        wind.speed_current = f.clamp(-1.24, 1.24);
                    }
                    // c1899: `TilesRenderer.Update()` (`TileDrawing.cs:371-391`:
                    // the four sway counters, `EnsureWindGridSize`,
                    // `_windGrid.Update` and `ScanPlayers`) and
                    // `WallsRenderer.Update()` moved to the step-gated world tail
                    // (`world.rs::tiles_renderer_phase`, `Main.cs:18092-18093`,
                    // under the `:17553` gate), so they no longer ride the draw
                    // cadence.

                    // `LiquidRenderer.Update` (`LiquidRenderer.cs:826-843`,
                    // called once per client update at `Main.cs:17043`): the
                    // liquid texture clock is WIND-driven — `wind*25 ± 6`
                    // frames/s for the body/edge rows, a wind-independent
                    // 0.5 frames/s for the interior waterfall rows. The C#
                    // skips the whole update while `FocusHelper.PauseLiquidRenderer`
                    // = `!GameplayActive` (`FocusHelper.cs:11-21, 37`:
                    // `IsSelectedApplication && !Main.gamePaused`), so a paused
                    // or unfocused frame keeps the previous integer frames; a
                    // calm world advances at 6 fps (the old wind-independent
                    // `anim_time*8` approximation is retired — ANALYSIS "the
                    // liquid render-gaps census").
                    let (liquid_anim_frame, liquid_waterfall_frame) =
                        if self.window_focused && !game_paused_for_specials {
                            self.liquid_clock.update(dt, wind.speed_current)
                        } else {
                            (
                                self.liquid_clock.frame_state as i32,
                                self.liquid_clock.waterfall_frame_state as i32,
                            )
                        };
                    // a13-mod-06-3: no "world has liquid" gate — the C# has no
                    // such static and animates the liquid frames whenever
                    // gameplay is active (`LiquidRenderer.cs:826-843`); the boot
                    // `O(maxTiles)` scan that fed the old gate also went stale
                    // for later-placed liquid. (The frames reach the tile pass
                    // directly; they are no longer folded into the G6 key —
                    // AUDIT-5 C0001.)

                    // A07-0251 / AUDIT-5 C0013/C0014: temporary animations
                    // (349/441/468/593/594) are rare. `anim_key()` is 0 while no
                    // registry entry is live, so the common path stays scan-free;
                    // only a world with a live temp animation pays the one
                    // viewport gate (the old `tile_anim` contribution).
                    let temp_anim_key = if self.temporary_animations.anim_key() != 0 {
                        let (vx0, vx1, vy0, vy1) = key_gate_tile_rect(
                            *light_mode,
                            draw_cam,
                            world_zoom,
                            screen,
                            world.width,
                            world.height,
                        );
                        let any_temp_anim = (vy0..=vy1).any(|ty| {
                            (vx0..=vx1).any(|tx| {
                                world.tile(tx, ty).is_some_and(|t| {
                                    t.active()
                                        && matches!(t.kind, 349 | 441 | 468 | 593 | 594)
                                })
                            })
                        });
                        if any_temp_anim {
                            let temp = self.temporary_animations.anim_key();
                            temp
                        } else {
                            0
                        }
                    } else {
                        0
                    };
                    // G6: the whole world range (sky strips, tiles, walls, dark rects)
                    // depends on exactly these values. A hit reuses last frame's uploaded
                    // instance range and only rebuilds the UI.
                    let key = WorldFrameKey {
                        cam_tile: [
                            (camera.x / TILE_PX).floor() as i32,
                            (camera.y / TILE_PX).floor() as i32,
                        ],
                        // The effective GameView zoom — the floor times the
                        // clamped target (`Main.cs:61999`) — is what the cached
                        // world range's pixels depend on.
                        zoom: world_zoom.to_bits(),
                        screen: [screen.x.to_bits(), screen.y.to_bits()],
                        // AUDIT-5 C0001 + C# `Main.cs:58892-58907`: the tile/wall
                        // targets are re-rasterised only on the
                        // `renderNow || renderCount == 3` phase — once per 4-state
                        // `LightingEngine.ProcessArea` cycle — and otherwise reused
                        // untouched. `sky_light`/`hell_glow` (day ramps, sin of
                        // `GlobalTimeWrappedHourly`) and `LightParams::identity()`
                        // (per-draw clocks) change every draw; keying them made G6
                        // impossible to hit in normal play. They are sampled on the
                        // phase refresh (`!light_present` below forces the rebuild on
                        // the Blur step, and the stored key takes the post-compute
                        // `light_generation`), so the key carries only structural
                        // light inputs here.
                        sky_light: [0; 3],
                        hell_glow: 0,
                        light_params: world_key_light_params(&params),
                        light_mode: *light_mode as u32,
                        // S1-E-19: the legacy engines advance their blue wave /
                        // swipe RNG every frame and re-publish their presented light
                        // values, so the world range must rebuild every draw there.
                        // Modern per-draw animation clocks (liquid frame, wind sway,
                        // vine push, essScale/martian/master pulses, liquid alphas,
                        // Noir opacity, hideWater, tile/cage/wall/chest/wiring/herb
                        // gates) are sampled on the RenderToTargets phase refresh
                        // instead of being keyed per frame (AUDIT-5 C0001/C0013/C0014).
                        anim: if style.perturb > 0.0 || legacy_active {
                            anim_time.to_bits()
                        } else {
                            (temp_anim_key ^ (temp_anim_key >> 32)) as u32
                        },
                            // W4-f41 + a13-mod-02-1: the EFFECTIVE armor trio
                            // (`PlayerFrame`'s `GetEffectiveArmor`, `Player.cs:
                            // 35765-35767` → `visible_armor_kinds`,
                            // `player_layers.rs:45`) rides the G6 key — a vanity
                            // Party Hat / body / leg swap changes the drawn layer
                            // with no player/world motion (the brightness key's
                            // S1-H-15 convention). Each part is gated on a worn
                            // slot so bare frames keep the pre-wiring key
                            // bit-for-bit. The wing sheet (`wings_logic` /
                            // `wing_frame`, `entities.rs:4550-4551`) is the same
                            // class of unkeyed pixel input.
                            player_key: {
                                let kind_of = |i: usize| {
                                    self.equip
                                        .armor
                                        .get(i)
                                        .filter(|s| s.count > 0)
                                        .map_or(0, |s| s.kind)
                                };
                                // `visible_armor_kinds` resolves the social
                                // column by each slot's own id (head/body/legs
                                // `>= 0`), so the effective kind is the real one
                                // unless the matching vanity slot is a real
                                // armour piece.
                                let real = [kind_of(0), kind_of(1), kind_of(2)];
                                let social = [kind_of(10), kind_of(11), kind_of(12)];
                                let social_ok = [
                                    crate::registry::get(social[0])
                                        .is_some_and(|d| d.head_slot >= 0),
                                    crate::registry::get(social[1])
                                        .is_some_and(|d| d.body_slot >= 0),
                                    crate::registry::get(social[2])
                                        .is_some_and(|d| d.leg_slot >= 0),
                                ];
                                let mut k = player_key;
                                for i in 0..3 {
                                    let eff = if social_ok[i] { social[i] } else { real[i] };
                                    if eff != 0 {
                                        k ^= (eff as u32)
                                            .wrapping_mul(0x9E37_79B1)
                                            .rotate_left(9 * i as u32);
                                    }
                                }
                                if let Some(p) = live_render_player(player.as_ref()) {
                                    if p.wings_logic != 0 {
                                        k ^= (p.wings_logic as u32).wrapping_mul(0x85EB_CA77)
                                            ^ (p.wing_frame as u32).rotate_left(11);
                                    }
                                    // A07-0152 / `Player.cs:37092-37173`
                                    // (`UpdateVisibleAccessories`) + `UpdateDyes`
                                    // (`:9674-9826`): the drawn accessory/vanity
                                    // layers (`visible_accessory_slots`) and every
                                    // `c*` dye cache/inventory hair dye are pixel
                                    // inputs of the cached player composite. Gated
                                    // on a non-default state so a bare default
                                    // player keeps the old key.
                                    let acc =
                                        crate::render::player_layers::visible_accessory_slots(p);
                                    let dyed = p.c_head != 0
                                        || p.c_body != 0
                                        || p.c_legs != 0
                                        || p.c_neck != 0
                                        || p.c_wings != 0
                                        || p.hair_dye != 0
                                        || p.neck != -1
                                        || p.face != -1
                                        || p.face_head != -1;
                                    if acc
                                        != crate::render::player_layers::AccessorySlots::default()
                                        || dyed
                                    {
                                        let mut a: u32 = 0xcbf2_9ce4;
                                        for v in [
                                            acc.back as u16 as u32,
                                            acc.backpack as u16 as u32,
                                            acc.tail as u16 as u32,
                                            acc.front as u16 as u32,
                                            acc.waist as u16 as u32,
                                            acc.shoe as u16 as u32,
                                            acc.balloon as u16 as u32,
                                            acc.balloon_front as u16 as u32,
                                            acc.hand_on as u16 as u32,
                                            acc.hand_off as u16 as u32,
                                            acc.face as u16 as u32,
                                            acc.face_head as u16 as u32,
                                            acc.face_flower as u16 as u32,
                                            acc.beard as u16 as u32,
                                            acc.face_mask as u16 as u32,
                                            acc.coat as u16 as u32,
                                            acc.shield as u16 as u32,
                                            acc.has_floating_tube as u32
                                                | ((acc.leinfors_hair as u32) << 1)
                                                | ((acc.has_unicorn_horn as u32) << 2)
                                                | ((acc.has_angel_halo as u32) << 3),
                                            acc.c_back,
                                            acc.c_backpack,
                                            acc.c_tail,
                                            acc.c_front,
                                            acc.c_waist,
                                            acc.c_shoe,
                                            acc.c_flame_waker,
                                            acc.c_balloon,
                                            acc.c_balloon_front,
                                            acc.c_floating_tube,
                                            acc.c_unicorn_horn,
                                            acc.c_angel_halo,
                                            acc.c_hand_on,
                                            acc.c_hand_off,
                                            acc.c_face,
                                            acc.c_face_head,
                                            acc.c_face_flower,
                                            acc.c_beard,
                                            acc.c_face_mask,
                                            acc.c_coat,
                                            acc.c_shield,
                                            acc.c_carpet,
                                            acc.c_portable_stool,
                                            p.neck as u16 as u32,
                                            p.face as u16 as u32,
                                            p.face_head as u16 as u32,
                                            p.c_head,
                                            p.c_body,
                                            p.c_legs,
                                            p.c_neck,
                                            p.c_wings,
                                            p.hair_dye as u32,
                                        ] {
                                            a = (a ^ v).wrapping_mul(0x0100_0193);
                                        }
                                        k ^= a.rotate_left(15);
                                    }
                                }
                                k
                            },
                        npc_key,
                        // AUDIT-5 C0001: the ground-bob `anim_step`
                        // (`(anim_time * 8) & 15`) was a pure clock that changed
                        // 8×/s even with zero drops, so no item-free frame could
                        // ever reuse the range. The droplist identity (and the
                        // aura/gFade `anim_time` term when such a drop is
                        // present) stays; bob animation refreshes on the
                        // RenderToTargets phase.
                        items_key: item::render_key(items, 0, anim_time),
                        hand_key: {
                            let slot = inventory.get(*selected).filter(|s| s.count > 0);
                            let held = slot.map_or(0, |s| s.kind as u32);
                            let phase = if *swing > 0.0 {
                                (((1.0 - *swing / self.swing_max.max(f32::EPSILON)) * 40.0) as u32)
                                    .min(40)
                            } else {
                                0
                            };
                            // S1-P-i05: the prefix rides the key — the
                            // thrust's `GetAdjustedItemScale` reads the
                            // PREFIXED scale (`Player.cs:42566`), so a
                            // reforge changes the held item's pixels.
                            let prefix = slot.map_or(0, |s| s.prefix as u32);
                            held | (phase << 16) | (prefix << 24)
                        },
                        light_generation: light.generation(),
                        // S1-H-15: `shade` multiplies every tile tint by the style's
                        // brightness, and the Darkness debuff's `blind` flag drops it
                        // 1.2 → 1.0 (`Lighting.cs:108-116`) — the input must ride the
                        // key or a blind gain/loss keeps the previous frame's tints.
                        brightness: brightness_key(style.brightness),
                        // AUDIT-5 C0001/C0013/C0014: the waterfall frame, the
                        // tile/cage/wall/chest/temp-animation animators, the 428/455
                        // wiring state and the herb-maturity weather gates are all
                        // tile-target pixels. C# only re-rasterises that target on
                        // the `renderCount == 3` phase (`Main.cs:58902-58907`); the
                        // phase refresh samples them here without any per-frame
                        // viewport scan.
                        waterfall: 0,
                        tile_anim: 0,
                        chest_frames: 0,
                        cage_anim: 0,
                        net_key: {
                            // FNV-1a over the peers' smoothed state and the NPC
                            // smoothing accumulators (`npc_key` covers the base
                            // positions; the offsets decay every frame without
                            // moving the base).
                            let mut h: u32 = 0xcbf2_9ce4;
                            let mut mix = |h: &mut u32, v: u32| {
                                for b in v.to_le_bytes() {
                                    *h = (*h ^ b as u32).wrapping_mul(0x0100_0193);
                                }
                            };
                            for rp in remote_players.values() {
                                // A07-0154: the peer's full drawn snapshot
                                // (looks, armour, dyes, held item, dead, hide
                                // flags), not just id/position/frames/hp.
                                mix_remote_player(&mut h, rp);
                            }
                            for n in npcs.iter() {
                                mix(&mut h, n.net_offset.x.to_bits());
                                mix(&mut h, n.net_offset.y.to_bits());
                            }
                            h
                        },
                        // W4-g80 herb-83 maturity weather gates: sampled on the
                        // RenderToTargets phase refresh like the other tile-target
                        // animation clocks (comment above `waterfall: 0`).
                        herb_weather: 0,
                        // W4-g12: `DrawGoreBehind`'s drip quads draw inside
                        // the cached range — 0 while no drip slot draws
                        // (the waterfall convention).
                        back_gore: WorldFrameKey::back_gore_key(gore),
                        // W4-d70: the Moon Lord parts' `GetMoonLordColoring`
                        // tint rides the cached world range; the strength only
                        // rides the key while a part is present (the tile_anim
                        // key's convention — Moon-Lord-free worlds keep the
                        // pre-wiring cache behaviour bit-for-bit).
                        moon_lord_strength: moon_lord_strength_key(
                            npcs.iter().any(|n| is_moon_lord_kind(n.kind)),
                            filter_driver.latest_filter_strength,
                        ),
                        world_revision: world.revision,
                        // `Main.gfxQuality` (`TileDrawing.cs:479-486`): the sliced-block
                        // light tiers (`render/tiles.rs:1082-1083`) pick the slice arm
                        // from the adaptive quality; a change must invalidate the cache.
                        gfx_quality: self.gfx_quality.quality.to_bits(),
                        // W4-d127 — the WoF draw inputs inside the cached
                        // world range (`Main.DrawWoF`, `Main.cs:39411-39565`):
                        // the mouth clock, the band statics and the tongue
                        // gate. Non-zero only while a wall lives, so wall-free
                        // worlds keep the pre-wiring cache behaviour. The
                        // clock is the value `draw_tiles` DRAWS with this frame
                        // (c1614/c1615/c1616): `Main.cs:39464-39467` reads the
                        // PRE-increment `wofDrawFrameIndex` for `num7` and
                        // ticks it after the body, and the port hands
                        // `scratch.wof_draw_frame_index` to `draw_wof` before
                        // its post-draw tick (`render/tiles.rs`), so the key
                        // must pack the same pre-tick value in BOTH the paused
                        // and unpaused branches.
                        wof_key: if world.wof_present {
                            let frame_idx = scratch.wof_draw_frame_index;
                            let tongue = player.as_ref().is_some_and(|p| p.tongued && !p.dead)
                                || remote_players
                                    .values()
                                    .any(|rp| rp.has_live_buff(38) && !rp.dead);
                            // W4-d127 re-verify (by inspection): the four fields
                            // occupy disjoint bit ranges — clock [0,8), band top
                            // [8,24), band bottom [24,40), tongue [40,41). The
                            // band statics are i32 but ALWAYS valid while a wall
                            // lives: the first style27_step initialises them
                            // (ease_band's -1 -> target branch) in the update
                            // half, which runs ahead of this draw half, and the
                            // clamps hold them in [underworld+10, +80]*16 (max
                            // 2400*16 = 38400 < 2^16). So the sign-extended
                            // `as i64 as u64` shift never sees a negative and the
                            // fields never overlap — the pack is injective over
                            // reachable states (the wof_key_field_layout witness
                            // pins it). The clock is the pre-tick index the
                            // draw pass consumes, so the key matches the drawn
                            // frame (and no longer collides on unpaused->paused).
                            pack_wof_key(
                                frame_idx,
                                world.wof_draw_top,
                                world.wof_draw_bottom,
                                tongue,
                            )
                        } else {
                            0
                        },
                    };
                    // B10 — `Main.gameMenu` returns from `Main.Draw` before the
                    // world pass (`Main.cs:63822-63835`): never reuse the world
                    // range on a front screen, or the previous world frame would
                    // sit under the menu.
                    // a13-draw-04-1 / c2193 — `DrawBackGore`'s one-frame-late
                    // latch (`Main.cs:64993` consumes it at `:65135`; this
                    // frame's `DrawGore` re-latches at `Main.cs:22295-22305`)
                    // is folded into `WorldFrameKey::back_gore` as its low bit
                    // (`back_gore_key`): the onboarding frame keys false, the
                    // next frame keys true (one rebuild that lets `draw_behind`
                    // paint and clears the latch inside the tile pass), and
                    // every steady drip frame re-latches the same key and
                    // reuses the cached range instead of rebuilding forever.
                    // `:64260`/`:37819` — `Main.renderNow` (`Main.cs:63546-63558`):
                    // one forced fresh world rebuild + relight, then clear.
                    // A07-0022 / `Main.cs:63543-63558`: the flag is consumed
                    // inside the `!gameMenu && !onlyDrawFancyUI` branch (the two
                    // extra `LightTiles` steps above, the legacy full relight
                    // and the forced world-range rebuild); on front screens and
                    // fancy-UI frames it is NOT cleared — it survives until the
                    // world draw.
                    if render_now_frame {
                        *render_now = false;
                        *world_key = None;
                    }
                    // A07-0023 / `Main.cs:63852-63886`: the fullscreen-map
                    // branch returns from `DoDraw` before the world/entity
                    // passes (`:63895-64008`) and before the filter capture
                    // (`flag3` at `:63727` requires `!mapFullscreen`). Same
                    // predicate as `frame.rs`'s `map_fullscreen`.
                    let fullscreen_map_frame = !is_front
                        && front.is_none()
                        && settings.map_enabled
                        && map.as_ref().is_some_and(|m| m.open);
                    let reuse_world = !is_front
                        && !fullscreen_map_frame
                        // AUDIT-5 C0001: C# re-rasterises the tile/wall targets on
                        // the `renderNow || renderCount == 3` phase
                        // (`Main.cs:58902-58907`) — here the modern engine's Blur
                        // step (`light_present`). Force the rebuild there so the
                        // per-draw clocks/animations the key no longer carries are
                        // sampled on the same 4-phase cadence instead of freezing.
                        && !light_present
                        && !crate::env::no_cache()
                        && *world_key == Some(key);
                    if reuse_world {
                        renderer.begin_frame_keep_world();
                        tile_stats.draw_ms = 0.0;
                        tile_stats.light_ms = 0.0;
                        tile_stats.world_reused = true;
                    } else {
                        renderer.begin_frame();
                        // B10: a front screen forces the fresh range; the
                        // stats must not claim the previous frame's reuse.
                        if is_front {
                            tile_stats.world_reused = false;
                        }
                    }
                    // The parallax sky follows the camera continuously; it lives in the
                    // always-rebuilt back range so the world range can stay cached.
                    // `self.atmo` was refreshed at the C# `:63687`
                    // (`UpdateAtmosphereTransparencyToSkyColor`) site above.
                    // `Main.cs:63605-63641` — the `cloudAlpha` ramp sits at
                    // `DoDraw` method level: ONCE per drawn frame (no
                    // `gamePaused` return), with the `gameMenu` ×20 multiplier
                    // (`:63611-63614`). Front screens step it too.
                    rain.cloud_alpha_paused_step(folded_day_rate, is_front);
                    draw_phase("sky");
                    // `Main.cs:61832-61833`: `Cloud.UpdateCloudParallax` runs
                    // per draw, right after the camera update — each active
                    // cloud shifts against the camera-centre X delta by its
                    // own `GetParallax` fraction (W4-g69).
                    cloud_field.update_parallax(draw_cam);
                    // `Main.DrawBG`'s head (`Main.cs:63980-63984`): the
                    // `resetClouds` latch — `windSpeedCurrent = windSpeedTarget`
                    // then the full respawn (`Cloud.cs:39-58`).
                    if cloud_field.reset_pending {
                        wind.speed_current = wind.speed_target;
                        // `Main.cs:63736` (`PlayerInput.SetZoom_Background`):
                        // `Cloud.addCloud` (`Cloud.cs:108-136`) reads the logical
                        // `Main.screenWidth/screenHeight = original / RenderZoom`
                        // (`PlayerInput.cs:2542-2545`, `:2579-2587`), not the
                        // physical backbuffer (`c0132`).
                        let logical_screen = cloud_reset_logical_screen(screen, bg_zoom);
                        let mut env = crate::cloud::CloudEnv::gather(
                            world,
                            logical_screen,
                            wind.speed_current,
                            player.as_ref().map(|p| p.vx).unwrap_or(0.0),
                            is_front,
                            world.day_rate(),
                            rain.raw_alpha(),
                            bg_alpha_front[4],
                        );
                        // `Main.netMode` (`bug_net::app_net_mode`): a host is
                        // `2`, so `add_cloud` returns early (`Cloud.cs:62-65`)
                        // and the reset spawns nothing, as in C#.
                        env.net_mode = match self.net {
                            crate::app::NetRole::Host(_) => 2,
                            crate::app::NetRole::Client(_) => 1,
                            crate::app::NetRole::Off => 0,
                        };
                        cloud_field.reset_clouds(&env, lookups);
                        cloud_field.reset_pending = false;
                    }
                    // `DrawSurfaceBG`'s `cloudBGAlpha` ramp
                    // (`Main.cs:59358-59373`) — per draw, gated on
                    // `!drunkWorldGen && ShouldDrawSurfaceBackground() &&
                    // screenPosition.Y/16 <= worldSurface + 10` (`:59354`)
                    // AND `BackgroundEnabled` (`:59356`); the same gate
                    // chain `draw_sky`'s storm-bank block folds (W4-g69
                    // deviation fix — the retired 10×-per-tick intensity
                    // chase is gone). The C# runs it between the distant
                    // and closer cloud passes; the port runs it at the draw
                    // head — no pass before the storm banks reads the value.
                    {
                        // `Main.cs:63737`: the background zoom shifts
                        // `screenPosition` (`BackgroundViewMatrix.Translation`),
                        // so the `:61023` gate reads the logical view top
                        // (`camera.y - screen.y * 0.5 / bg_zoom`), not the
                        // unscaled top (`c0133`).
                        let ramp_view_top =
                            cloud_bg_ramp_view_top(draw_cam.y, screen.y, bg_zoom);
                        // A07-0225: `Main.cs:61023` `!WorldGen.drunkWorldGen &&
                        // ShouldDrawSurfaceBackground()` (`Main.cs:61306-61318`:
                        // `(!remixWorld || (gameMenu && !remixWorldGen)) &&
                        // (!remixWorldGen || !drunkWorldGen)`, false while
                        // `mapFullscreen`). Both generation-only terms come from
                        // the running `WorldLoad` job; outside generation they
                        // are false (c1619: the old unconditional `!REMIX` also
                        // blocked the front-end remix draw).
                        let gen_remix =
                            generation_flags.contains(tr_core::seeds::SeedFlags::REMIX);
                        let gen_drunk =
                            generation_flags.contains(tr_core::seeds::SeedFlags::DRUNK);
                        let ramp_should_draw = !gen_drunk
                            && crate::render::sky::should_draw_surface_background(
                                world.seeds.contains(tr_core::seeds::SeedFlags::REMIX),
                                is_front,
                                settings.map_enabled && map.as_ref().is_some_and(|m| m.open),
                                gen_remix,
                                gen_drunk,
                            );
                        if ramp_should_draw
                            && ramp_view_top <= surface_px + 10.0 * TILE_PX
                            && settings.background
                        {
                            rain.cloud_bg_draw_step(
                                cloud_field.cloud_bg_active,
                                folded_day_rate,
                            );
                        }
                    }
                    // S1-G-13 consumers: the gated layer path renders the sky
                    // into the skyTarget at the present site (after the surface
                    // is acquired) and the underground backdrop into the
                    // backgroundTarget via the `RenderBackground` callback;
                    // the fused default keeps both in this pass.
                    // A07-0037 / `Main.cs:63436-63447` + `:63554-63557`: the
                    // Retro/Trippy zoom<=1 `drawToScreen` path releases the
                    // target family (`ReleaseTargets`, `offScreenRange = 0`)
                    // and draws walls/tiles/water straight to the screen —
                    // `if (!drawToScreen) RenderToTargets();`. The gated layer
                    // path is the `RenderToTargets` arm, so it must stand
                    // down when `draw_to_screen` holds and let the fused
                    // direct-screen passes run.
                    let layer_targets_on = crate::env::layer_targets() && !draw_to_screen;
                    // c2019: the gated layer path's `gore::draw` runs early in
                    // this pass (fx range) while C# consumes the previous
                    // frame's `drawBackGore` latch in `DrawBackGore`
                    // (`Main.cs:64993` -> `:65133-65139`) BEFORE `DrawGore`
                    // (`:63987` -> `:22295`/`:22304`) re-latches it. Hold the
                    // new latch here until `render_layer_targets`' behind pass
                    // has consumed the previous one.
                    let mut deferred_back_gore: Option<bool> = None;
                    // `Main.cs:63538-63542`: `Main.sunCircle` advances once per `DoDraw`,
                    // before the `gameMenu` early return (`:63822-63835`). The world paths
                    // tick it inside `draw_tiles` / the cached branch below (draw.rs);
                    // front screens skip both, so tick the orb clock here.
                    if is_front {
                        crate::render::tiles::advance_sun_circle(&mut scratch.sun_circle);
                    }
                    // A07-0139 / `Main.cs:63923-63931`: `magmaBGFrameCounter++`
                    // runs only for in-world draws — after the `gameMenu`
                    // (`:63822-63835`) and `mapFullscreen` (`:63852-63886`)
                    // early returns (`onlyDrawFancyUI`, `:63837-63847`, is
                    // never set in the port). Latch the frame before `draw_sky`
                    // reads it; the capture chunk at the DoDraw head still
                    // reads the previous frame's latch, like the C# static.
                    if !is_front && !fullscreen_map_open {
                        crate::render::bg::tick_magma_bg_frame();
                    }
                    draw_sky(
                        renderer,
                        draw_cam,
                        bg_zoom,
                        // `Main.GameZoomTarget` — the hell stack's push-up.
                        *zoom,
                        screen,
                        world,
                        cloud_field,
                        sky,
                        &mut stars.stars,
                        surface_px,
                        is_day,
                        clock_time,
                        anim_time,
                        sky_uv,
                        sky_tint,
                        rain.cloud_bg(),
                        settings.background,
                        settings.map_enabled && map.as_ref().is_some_and(|m| m.open),
                        cave_parallax(settings.parallax_scroll),
                        bg_alpha_front,
                        bg_alpha_far,
                        light,
                        not_retro,
                        hell_black_box_bottom,
                        // `Main.shimmerAlpha` (W4-e19 aether arm): the live
                        // SceneState ramp — 1 skips the underground backdrop
                        // + the natural stars, >0 dims them.
                        scene_state.shimmer_alpha,
                        // `SkyManager.DrawDepthRange` (`SkyManager.cs:62-68`)
                        // walks only the active skies; an inactive Ambience
                        // sky contributes no entities (c0143).
                        self.ambience.draw_entities(),
                        lookups,
                        // W4-f39: the SlimeSky draws only while active
                        // (the SkyManager's active list).
                        self.slime_sky.is_active().then_some(&self.slime_sky),
                        sky_tint,
                        self.atmo,
                        self.game_update_count,
                        self.mouse_text_color,
                        // W4-c39 exec: the PartySky balloons ride the sky
                        // pass's depth boundaries (research/114 §1e).
                        &self.event_skies,
                        // `DrawStarsInBackground`'s head (W4-g69 retire sweep):
                        // the graveyard/shimmer statics + the RAW cloudAlpha
                        // for the `:64766` star gate.
                        scene_state.graveyard_visual_intensity,
                        rain.raw_alpha(),
                        &*forest_hills,
                        std::array::from_fn(|n| bg_flash.get_flash_power(n)),
                        back.sun,
                        back.moon,
                        world.eclipse,
                        self.mushroom_light_influence,
                        // `Main.player[Main.myPlayer].head` — the effective
                        // head armour slot (`Player.cs:36103`: the social slot
                        // `GetEffectiveArmor(10)` wins whenever its headSlot
                        // >= 0, else `GetEffectiveArmor(0)`). The Sunglasses
                        // (237) resolve to 12 (c1620-c1623: the old slot-0-only
                        // read ignored a vanity head). Same resolution as the
                        // tile-draw head argument below.
                        {
                            let real = self
                                .equip
                                .armor
                                .first()
                                .filter(|s| s.count > 0)
                                .map_or(-1, |s| {
                                    crate::registry::get(s.kind).map_or(-1, |d| d.head_slot)
                                });
                            let vanity = self
                                .equip
                                .armor
                                .get(10)
                                .filter(|s| s.count > 0)
                                .and_then(|s| {
                                    crate::registry::get(s.kind)
                                        .filter(|d| d.head_slot >= 0)
                                        .map(|d| d.head_slot)
                                });
                            vanity.unwrap_or(real)
                        },
                        scene_state.graveyard_visual_intensity,
                        // W4-g72: the live style pick's inputs — the scene
                        // metrics + the underground style latch.
                        &self.scene_metrics,
                        ug_back,
                        // W4-c40: the SandstormSky tint — only the ACTIVE
                        // sky draws (`SkyManager` walks `_activeSkies`).
                        self.sandstorm_sky
                            .is_active()
                            .then_some(&self.sandstorm_sky),
                        sandstorm.severity,
                        // S1-G-13 consumers: the gated path moves the
                        // underground backdrop to the backgroundTarget.
                        layer_targets_on,
                        &self.lantern_sky,
                        anim_time % 3600.0,
                        wind.speed_current,
                        folded_day_rate,
                        // `FocusHelper.AllowSkyMovement` = IsSelectedApplication
                        // && !gamePaused (`FocusHelper.cs:11-25`).
                        self.window_focused && !self.game_paused,
                        // B09: `Main.gameMenu` — the front-end background layout.
                        is_front,
                        // A06-0040: `Main.netMode == 2` (`NetRole::Host`) — the
                        // listen-server host also pins `Main.bgTopY` to 0
                        // (`Main.cs:63746-63749`), without taking the
                        // front-end `gameMenu` layout.
                        matches!(self.net, crate::app::NetRole::Host(_)),
                        // `Lighting.GlobalBrightness` (`Lighting.cs:109-116`):
                        // 1.0 while the local player is blinded, else 1.2 — the
                        // base the underground backdrop's ramp blends toward 1.0
                        // (`Main.cs:54282`, a17-bg-02-1/-08-1).
                        if player.as_ref().is_some_and(|p| p.blind) { 1.0 } else { 1.2 },
                        // `Main.cs:64874-64886`: the star-game hit context —
                        // `DrawBG` runs under `PlayerInput.SetZoom_Background()`
                        // (`Main.cs:63736`), so `Main.mouseX/Y` is the
                        // background-zoomed, `(int)`-truncated pointer.
                        Some(crate::render::sky::StarHitCtx {
                            mouse: {
                                let inv_bg = 1.0 / bg_zoom;
                                let orig = [
                                    (self.mouse_pos.x as i32) as f32,
                                    (self.mouse_pos.y as i32) as f32,
                                ];
                                [
                                    (orig[0] * inv_bg) as i32 as f32,
                                    (orig[1] * inv_bg) as i32 as f32,
                                ]
                            },
                            // A07-0105: `Main.starGame` — set only while the
                            // Everything/ZENITH generation job runs, cleared
                            // on the first non-generating draw.
                            star_game: generation_flags
                                .contains(tr_core::seeds::SeedFlags::ZENITH),
                            stars_hit: &mut stars.stars_hit,
                            audio: &mut self.audio,
                            rng: self.rngs.global(),
                        }),
                        // A07-0106: `WorldGen.drunkWorldGen` — generation-only
                        // (the running `WorldLoad` job's DRUNK bit).
                        generation_flags.contains(tr_core::seeds::SeedFlags::DRUNK),
                        // A07-0225: `WorldGen.remixWorldGen` — generation-only
                        // (the running `WorldLoad` job's REMIX bit).
                        generation_flags.contains(tr_core::seeds::SeedFlags::REMIX),
                    );
                    // `Main.cs:54305`/`:54312`: the drawToScreen arm's
                    // `DrawBackground` (`:63914`, run inside this sky pass)
                    // leaves `Lighting.GlobalBrightness = 1.2 - 0.2*value`
                    // for the rest of the frame — `DoDraw_WallsTilesNPCs`
                    // (`:63934`) draws tiles/walls/entities with it. The
                    // default target path's `LightTiles` (`:63850` ->
                    // `Lighting.cs:109-116`) resets it to 1.2/1.0 before the
                    // tiles, so only this arm takes the post-pass ramp (the
                    // legacy modes rebuild the frame key every frame anyway,
                    // so the pre-bg key above cannot serve a stale range).
                    if draw_to_screen {
                        style.brightness =
                            crate::render::bg::post_bg_global_brightness();
                    }
                    // `Main.cs:64698-64699`: the sun/moon drag-offset decay
                    // (`* 0.999`, after the body + hit-rect reads at `:64659`,
                    // `:64678`, `:64696`) lives inside `DrawSunAndMoon` and is
                    // gated with it (`!mapFullscreen`, view top above the
                    // surface, remix-day early return). `draw_sky` owns it now
                    // (`render/sky.rs`, A07-0155).
                    // `Main.cs:63822-63825`: the `gameMenu` branch draws the
                    // sunrise/sunset lens flare right after `DrawBG`
                    // (`DrawLensFlare()`) and before `PreDrawMenu`/`DrawMenu`.
                    // `NextHorizonRenderer.cs:370` gates it on
                    // `ShouldDrawSurfaceBackground() && SunVisibilityEnabled`:
                    // in the menu `WorldGen.remixWorldGen` is false, so
                    // `ShouldDrawSurfaceBackground` (`Main.cs:61306-61320`) is
                    // just `!mapFullscreen` (the remix seed draws its menu
                    // background too); `SunVisibilityEnabled` is the live
                    // `ForegroundSunlightEffects && NotRetro` latch (same as
                    // the in-world call). The `:235-238` `gameMenu &&
                    // drunkWorldGen` kill is applied inside via `game_menu`.
                    // `Main.gameMenu` excludes the in-world virtual keyboard
                    // (`FrontScreen::Keyboard` is `Main.InGameUI`,
                    // `IngameFancyUI.cs:86-160`). A07-0003: only the four
                    // in-game keyboard tails are excluded from `gameMenu`.
                    let game_menu = menu.is_some() || (front.is_some() && !in_world_keyboard);
                    if game_menu {
                        let map_fullscreen =
                            settings.map_enabled && map.as_ref().is_some_and(|m| m.open);
                        crate::render::screen_fx::draw_lens_flare_with_visibility(
                            renderer,
                            lookups,
                            world,
                            player.as_ref(),
                            draw_cam,
                            bg_zoom,
                            screen,
                            self.atmo,
                            rain.visual_alpha(),
                            self.mushroom_light_influence,
                            !map_fullscreen,
                            settings.foreground_sunlight && not_retro,
                            true,
                            // A06-0040: `Main.netMode == 2` (`NetRole::Host`).
                            matches!(self.net, crate::app::NetRole::Host(_)),
                            generation_flags.contains(tr_core::seeds::SeedFlags::DRUNK),
                            1.0,
                        );
                    }
                    // The LanternSky is f40's `render/lantern_sky.rs`
                    // depth-band module (the surviving form at the merge,
                    // research/114 §1b); the c39 lantern batch that drew in
                    // the `DrawRemainingDepth` slot is deleted. The PartySky
                    // balloons ride draw_sky's depth boundaries
                    // (research/114 §1e).
                    // B10 — `Main.cs:63822-63835`: `if (Main.gameMenu) {
                    // PreDrawMenu; DrawMenu; PostDrawMenu; return; }` — the
                    // world scene (tiles + entity/effect passes) never draws on
                    // a front screen. The sky, parallax and menu backdrop above
                    // stay; the front layout's own background comes from B09.
                    // A07-0023: when the fullscreen map is open `DoDraw`
                    // returns at `Main.cs:63886` before `DrawWaters` /
                    // `DrawBackground` / `DoDraw_WallsTilesNPCs` /
                    // `DrawProjectiles` / `DrawPlayers` / `DrawItems` /
                    // `DrawRain` / `DrawGore` / `DrawDust` / `DrawWires`
                    // and before the filter capture (`flag3`, `:63727`).
                    // The `Main.UIScale`-logical pulse snapshot shared by the
                    // chat bubbles here and the `ui::draw_hud` call below.
                    let hud_pulse = ui::UiPulse {
                        // `Main.mouseTextColor / 255` (`Main.cs:20355`).
                        text: self.mouse_text_color as f32 / 255.0,
                        cursor_scale: self.cursor.scale(),
                        // W4-g35: the item-slot glow clocks
                        // (`ItemSlot.cs:2891-2929`).
                        misc_counter: player.as_ref().map_or(0, |p| p.misc_counter),
                        disco: self.disco,
                        global_time: anim_time % 3600.0,
                        item_anim_ticks: crate::ui::slot::item_animation_tick(),
                        // `Main.ThickMouse` + `!Main.mouseItem.IsAir`
                        // (`Main.cs:20203-20211`, K8-4).
                        thick_mouse: ui::cursor::is_thick_mouse(settings.mouse_border_color),
                        holding_item: !self.mouse_item.is_air(),
                        ess_scale: self.ess_scale,
                        g_fade: crate::item::main_g_fade(anim_time),
                        inventory_back: self.inv_pulse.inventory_back(),
                        inv_alpha: self.inv_pulse.inv_alpha(),
                        highlight_new_items: settings.highlight_new_items,
                        new_and_shiny: self.new_and_shiny,
                        potion_delay: player.as_ref().map_or(0, |p| p.potion_delay),
                        mana_potion_delay: player
                            .as_ref()
                            .map_or(0, |p| p.mana_potion_delay),
                        expert_mode: player
                            .as_ref()
                            .is_some_and(|p| p.buffs.expert_mode),
                        player_colors: ui::PlayerColors::from_player(player.as_ref()),
                    };
                    // A07-0040: the projectile `fx`-range prefix length, set
                    // by the in-world pass below and read by the layer-target
                    // render path.
                    let mut projectile_fx_len = 0usize;
                    if !is_front && !fullscreen_map_frame {
                    // `Main.cs:63922`: `ScreenDarkness.DrawBack` sits right
                    // after `Overlays.Scene.Draw(Background)` and AFTER the
                    // `gameMenu` return (`:63822-63835`), so the wash belongs
                    // to the world pass only (c0134).
                    crate::render::screen_fx::draw_darkness_back(renderer, screen, scene_state);
                    draw_phase("world");
                    // F537 c2235/c2247 draw.rs residual:
                    // - `Main.gfxQuality` feeds the sliced-block tier
                    //   thresholds (`TileDrawing.cs:479-486`); keep the live
                    //   adaptive value on the shared scratch before either tile
                    //   path so `render_layer_targets` sees the same tier as the
                    //   fused pass (it used to be set only inside the fused
                    //   branch below).
                    // - C# advances `Main.sunCircle` once per `DoDraw`
                    //   (`Main.cs:63538-63542`), independent of the tile cache.
                    //   A G6-cached frame skips `draw_tiles` (where
                    //   `advance_sun_circle` lives), so tick it here once per
                    //   reused frame to keep the per-drawn-frame cadence.
                    scratch.gfx_quality = self.gfx_quality.quality;
                    if reuse_world && !layer_targets_on {
                        crate::render::tiles::advance_sun_circle(&mut scratch.sun_circle);
                    }
                    // S1-G-13 consumers: the gated path renders the world
                    // through the layer family at the present site (the
                    // executor + composites need the surface view); the
                    // fused default keeps the single cached world range.
                    // `Main.essScale` snapshot for the te-furniture pass
                    // below: the C# special-draw furniture runs inside
                    // `DrawTiles`, before the `Main.cs:63969-63982` drift, so
                    // it reads the value the previous draw left (the drift
                    // inside `draw_tiles` steps the shared field for the later
                    // items/entity passes).
                    let ess_scale_before_drift = self.ess_scale;
                    // c1637 — `DrawWaters(isBackground: true)`
                    // (`Main.cs:63895-63898`) runs BEFORE
                    // `DoDraw_WallsTilesNPCs()` (`:63934`), whose tile pass can
                    // consume the same global `Main.rand` stream (leaf gores),
                    // so the background retro liquid-dust feed must precede
                    // `draw_tiles`. Retro/Trippy only (`!Lighting.NotRetro`).
                    {
                        let allow_effects = !self.stepper.drawn_this_update;
                        let dust_ctx = crate::app::spawn_ctx_from(
                            is_front,
                            self.game_paused,
                            draw_cam,
                            screen,
                            world_zoom,
                            self.gfx_quality.max_dust_to_draw,
                        );
                        let retro = matches!(
                            *light_mode,
                            tr_core::lighting::LightMode::Retro
                                | tr_core::lighting::LightMode::Trippy
                        );
                        let draw_to_screen = *zoom <= 1.0 && world_zoom <= 1.0;
                        if retro {
                            // `DrawWaters(isBackground:true)` (`Main.cs:59074-59124`):
                            // the current waterStyle plus one `oldDrawWater` pass per
                            // fading water style (`liquidAlpha[j] > 0 && j != waterStyle`).
                            let mut drew_lava = false;
                            crate::main_dust::retro_liquid_dust_feed_styled(
                                world, light, style.brightness, *camera, screen,
                                true, allow_effects, water_style_now, &*liquid_alpha, &mut drew_lava,
                                self.rngs.global(), dust, &dust_ctx, draw_to_screen,
                            );
                        }
                    }
                    // C# order: the Draw loop's `EmitLiquidDrops` gates
                    // (`TileDrawing.cs:693-699`, `_rand.Next(num*2)` at
                    // `:7756`) precede `PostDrawTiles(false)` → `DrawTrees`
                    // (`:433`) whose leaf/light gates step the same `_rand`
                    // (`:7983`, `:8283`). Draining the drips first keeps the
                    // shared `tile_draw_rand` stream in that order
                    // (c20045-c20057).
                    if !crate::env::no_wind() {
                        // `Main.waterStyle = CalculateWaterStyle()` (default
                        // `ignoreFountains: false`, `Main.cs:59084`) — the
                        // fountain colour drives the drip gore type
                        // (`TileDrawing.cs:7779-7794`).
                        let mut water_style = crate::biome::calculate_water_style_with_fountain(
                            world,
                            &self.scene_metrics,
                            self.bg_style,
                            self.scene_metrics.active_fountain_color,
                        ) as i32;
                        if let Some(n) = crate::env::water_style() {
                            water_style = n.min(14) as i32;
                        }
                        crate::render::foliage::emit_liquid_drops_area(
                            world,
                            // A07-0075 / `TileDrawing.cs:501`: `!Main.drawToScreen`
                            // (the frame's Retro/Trippy-at-1-zoom flag).
                            draw_to_screen,
                            draw_cam,
                            world_zoom,
                            screen,
                            192,
                            water_style,
                            self.scene_metrics.zone_corrupt,
                            self.scene_metrics.zone_crimson,
                            self.scene_metrics.zone_hallow,
                            &mut self.tile_draw_rand,
                            self.rngs.global(),
                            gore,
                        );
                    }
                    if !reuse_world && !layer_targets_on {
                        // A07-0004 / `Main.cs:1391`: `Main.rand` is ONE global
                        // stream — the orb-family `NewDust` rolls and the
                        // foliage/bone-arm draws share `rngs.global()` (the bare
                        // `Main.rand` stand-in), never `world.frame_rng` (the
                        // worldgen `genRand` framing stream).
                        let orb_ctx = crate::app::spawn_ctx_from(
                            is_front,
                            game_paused_for_specials,
                            *camera,
                            screen,
                            *zoom,
                            self.gfx_quality.max_dust_to_draw,
                        );
                        tile_stats = draw_tiles(
                            renderer,
                            world,
                            lookups,
                            atlas.as_ref(),
                            draw_cam,
                            world_zoom,
                            screen,
                            light_present,
                            &params,
                            &mut self.ess_scale,
                            &mut self.ess_dir,
                            light,
                            scratch,
                            &style,
                            &self.entity_lights,
                            anim_time,
                            (liquid_anim_frame, liquid_waterfall_frame),
                            waterfall,
                            live_render_player(player.as_ref()),
                            player_assets,
                            // `DrawPlayer_27_HeldItem`'s gate
                            // (`PlayerDrawLayers.cs:3084-3086`): the item rides the
                            // player layers while it is being used (`flag =
                            // itemAnimation > 0 && useStyle != 0`) OR when its
                            // `holdStyle` keeps it in the hand at rest (`flag2 =
                            // holdStyle != 0`) — torches.
                            match live_render_player(player.as_ref()) {
                                Some(_)
                                    if *swing > 0.0
                                        || inventory.get(*selected).is_some_and(|s| {
                                            s.kind != 0 && item::hold_style(s.kind) != 0
                                        }) =>
                                {
                                    inventory
                                        .get(*selected)
                                        .filter(|slot| slot.kind != 0)
                                        .map(|slot| {
                                            // The builders consume the remaining
                                            // use fraction (`itemAnimation /
                                            // itemAnimationMax`); the prefix
                                            // rides along for the thrust's
                                            // `GetAdjustedItemScale` (S1-P-i05).
                                            (
                                                slot.kind,
                                                *swing / self.swing_max.max(f32::EPSILON),
                                                slot.prefix,
                                            )
                                        })
                                }
                                _ => None,
                            },
                            // `Player.armor[0..3]`'s item kinds — the armor draw
                            // input (head/body/legs, 0 = the empty slot).
                            // W4-f41: `PlayerFrame`'s head resolution
                            // (`Player.cs:35765`): the VANITY head (armor[10])
                            // wins when its headSlot >= 0 — the Party Hat 3732
                            // (headSlot 195) draws from the social row.
                            [
                                {
                                    let real = self
                                        .equip
                                        .armor
                                        .first()
                                        .map_or(0, |s| if s.count > 0 { s.kind } else { 0 });
                                    let vanity = self
                                        .equip
                                        .armor
                                        .get(10)
                                        .map_or(0, |s| if s.count > 0 { s.kind } else { 0 });
                                    if crate::registry::get(vanity)
                                        .is_some_and(|d| d.head_slot >= 0)
                                    {
                                        vanity
                                    } else {
                                        real
                                    }
                                },
                                self.equip
                                    .armor
                                    .get(1)
                                    .map_or(0, |s| if s.count > 0 { s.kind } else { 0 }),
                                self.equip
                                    .armor
                                    .get(2)
                                    .map_or(0, |s| if s.count > 0 { s.kind } else { 0 }),
                            ],
                            npcs,
                            npc_assets,
                            items,
                            &{
                                // `RefreshPlayerDrawOrder` (`Main.cs:22687-22710`): the
                                // peers draw in `Main.player[0..255]` slot order, not
                                // the HashMap's randomized iteration order.
                                let mut peers: Vec<_> =
                                    remote_players.values().cloned().collect();
                                peers.sort_by_key(|rp| rp.id);
                                peers
                            },
                            // a13-mod-02-3: the tile-target box is a port-only
                            // aid (no C# draw reads `Player.tileTargetX/Y`),
                            // and it is NOT part of the G6 `WorldFrameKey`, so
                            // inside this cached range a still camera froze it
                            // on the previous cell. The layer-targets path
                            // still forwards `edit_target` (per-frame range);
                            // the fused cached pass draws no box.
                            None,
                            liquid_alpha,
                            // The `CalculateWaterStyle` inputs
                            // (`Main.cs:58997-59063`): the
                            // scene scan and the live `Main.bgStyle`.
                            &self.scene_metrics,
                            self.bg_style,
                            // `TrySparkling`'s draw thread: the frame count pins it.
                            (*frame_count as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ world.seed,
                            wind,
                            *grass_wind_counter,
                            *tree_wind_counter,
                            *sunflower_wind_counter,
                            // W4-g68: the leaf spawns land in the gore pool
                            // directly; `Main.rand` is the bare global stream
                            // (the tile-draw emission runs outside every
                            // SwapRandom block in the C#).
                            gore,
                            self.rngs.global(),
                            // `TileDrawing._isActiveAndNotPaused` =
                            // `FocusHelper.AllowTileDrawingToEmitEffects`
                            // (`TileDrawing.cs:474`) = `!WorldUpdateStepper.
                            // DrawnThisUpdate` (`FocusHelper.cs:27`) — the
                            // stepper flag, not `!gamePaused`; the leaf
                            // spawns also need the wind arm enabled.
                            !self.stepper.drawn_this_update && !crate::env::no_wind(),
                            // `FocusHelper.AllowMiscDustEffects` (`:39`) —
                            // the bone-arm tip puffs' own gate (a18-mb1-1).
                            !self.stepper.drawn_this_update,
                            *vine_wind_counter,
                            // S1-F-9 slice B: the engine-driven DrawData cases'
                            // inputs (plates 428, party 455, echo sight 541).
                            &self.wiring,
                            crate::world_events::party_is_up(&self.world_events),
                            // W4-g78: `_shouldShowInvisibleBlocks` — the real
                            // sight value (echo monolith / goggles), not the
                            // bare env pin.
                            show_invisible,
                            // W4-g80: `Main.cloudAlpha` for the 83 herb-maturity
                            // sheet swap's waterleaf gate
                            // (`WorldGen.IsAlchemyPlantHarvestable`,
                            // `WorldGen.cs:66779-66811`) — the same live value
                            // the smart-cursor harvest arm reads
                            // (`world_sim/smart_cursor.rs`).
                            rain.visual_alpha(),
                            // S1-G-1f: the wired tile animator's rows/counters
                            // (`Main.tileFrame[kind]`, `TileDrawing.cs:4533`).
                            &self.tile_anim,
                            // W4-g34 union: the `Main.critterCage` proximity
                            // flag the pass raises (`TileDrawing.cs:474`/`:5672`).
                            &mut self.critter_cage,
                            // W4-d58: `Main.chest[]` — the chest rewrite's
                            // lid-frame input (`TileDrawing.cs:4311`).
                            &self.world_chests,
                            // S1-G-13 consumers: the fused default draws every
                            // cell (the frozen path); the layer callbacks pass
                            // the `solidLayer` halves (`Main.cs:57329-57348`).
                            crate::render::tiles::TileFilter::All,
                            // W4-f14: the critter-cage animator — the draw
                            // clears/sets `Main.critterCage` and reads the
                            // `Main.*CageFrame` tables (TileDrawing.cs:474/
                            // :5672-5907).
                            &mut self.cages,
                            // W4-f6 wiring: the lava-bubble private stream +
                            // the pool/ctx (`LiquidRenderer._random`, :132).
                            &mut self.liquid_rand,
                            dust,
                            &draw_spawn_ctx,
                            // W4-g12: the live `Main.martianLight` bounce
                            // (`_martianGlow`, `TileDrawing.cs:498-499`).
                            self.martian_light,
                            // W4-g85: the orb-family emit slice
                            // (`DrawTiles_EmitParticles`' :7335/:7413 arms).
                            // The pool is the same `dust` above; the NewDust
                            // internals ride the single `main_rand` stream
                            // (Main.rand, S1-E-1, A07-0004). `game_paused` is
                            // the WoF mouth clock's pause gate (`Main.cs:38427`).
                            &orb_ctx,
                            game_paused_for_specials,
                            // W4-d70: the Moon Lord parts' `GetMoonLordColoring`
                            // input (`Main.cs:26325`).
                            filter_driver.latest_filter_strength,
                            // `draw_3204`: the drama pieces/blasts the fused
                            // `All` walk emits at the behind-gore seam. The
                            // destructured field is `&mut`; the emit only
                            // reads, so hand the walk a shared reborrow.
                            Some(&*scene_state),
                            // `Main.DrawTiles` default args: no
                            // `waterStyleOverride` (-1), the player's own
                            // `lavaOpacity`, the live `offScreenRange = 192`.
                            None,
                            None,
                            192,
                            &self.temporary_animations,
                            // The live path's perspective player is `player`.
                            None,
                            // `TileDrawing._rand` stand-in: the foliage
                            // leaf/light gates share this persistent stream
                            // with the drip gate (c20045-c20057).
                            &mut self.tile_draw_rand,
                            // `Filters.Scene["Noir"].Opacity` (`TileDrawing.cs:1297`) —
                            // the 725 monolith overlay gate (c20814).
                            filter_driver
                                .board
                                .state_opacity(tr_core::scene::FilterId::Noir),
                            // `Main.netMode` / `Main.myPlayer` — the 209 glow
                            // portal colour (`PortalHelper.cs:383-391`).
                            crate::bug_net::role_net_mode(&self.net),
                            self.local_id as i32,
                            // c5263: `Main.LocalPlayer.Center.X` — the live
                            // local player, unfiltered by `dead` (C# reads it
                            // while dead, `TileDrawing.cs:5194`).
                            player.as_ref().map(|p| p.center().0),
                        );
                        // AUDIT-5 C0001: the key was built BEFORE `draw_tiles`,
                        // which may have just incremented `light.generation()` (the
                        // Blur-phase light recompute). Re-key with the post-compute
                        // generation so the next non-Blur frames compare equal and
                        // reuse for the rest of the 4-phase cycle.
                        let key = WorldFrameKey {
                            light_generation: light.generation(),
                            ..key
                        };
                        *world_key = Some(key);
                    }
                    // `Main.essScale`'s drift (`Main.cs:63969-63982`) now runs
                    // once per draw from the post-projectile tail below (between
                    // the over-player NPCs and `DrawItems`), for cached and
                    // fresh frames alike; the layer path borrows the live field
                    // into `LayerFrame` and steps it inside the split `Screen`
                    // entity tail at that same seam (A07-0172).

                    // W4-c46 + A07-0158 — the hardcore ghost
                    // (`LegacyPlayerRenderer.DrawPlayerFull`'s ghost arm,
                    // `:274-283`): the dead player renders no body, but the
                    // ghost flies and draws every frame. C# draws it from
                    // `DrawPlayers_AfterProjectiles` (`Main.cs:63961`), i.e.
                    // AFTER `DrawProjectiles` (`:63956`) and the tile-entity
                    // furniture/cracks/pylons, and before the over-player
                    // NPCs (`:63968`). It now rides the post-projectile player
                    // pass (`draw_post_projectile_players_and_npcs`' local
                    // slot) via the ghost-or-body player argument there, not
                    // this post-tile slot.
                    // J9-2: the tile-entity furniture draws — the item
                    // frames (395), food platters (520), weapon racks (471),
                    // display dolls (470) and hat racks (475) over
                    // `world.tile_entities` (`TileDrawing.CacheSpecialDraws_
                    // Part1` + `DrawSpecialTilesLegacy` + the `PostDrawTiles`
                    // doll halves, `TileDrawing.cs:4152-4247`, `:7951-8050`).
                    // They ride the per-frame range right after the (cached)
                    // tile pass so a cached world still animates them.
                    crate::render::te_furniture::draw(
                        renderer,
                        &crate::render::te_furniture::TeDrawCtx {
                            world,
                            lookups,
                            player_assets,
                            light,
                            style: &style,
                            anim_time,
                            item_anim_ticks: self.game_update_count,
                            camera: draw_cam,
                            zoom: world_zoom,
                            screen,
                            ess_scale: ess_scale_before_drift,
                            disco: self.disco,
                            local_misc_counter: player
                                .as_ref()
                                .map_or(0, |p| p.misc_counter),
                            mouse_text_color: self.mouse_text_color,
                            player_colors: crate::ui::PlayerColors::from_player(
                                player.as_ref(),
                            ),
                        },
                    );
                    // W4-g13 — the Main.cs dust-site draw-call feeds (batch 3,
                    // sites 17-19 here; A07-0024 moved sites 20-23 to their
                    // `DrawItems`/`DrawWaters` slots below). They roll the bare
                    // `Main.rand` slot (`rngs.global()`) and spawn into the dust
                    // pool, so they ride the per-frame world-effect range
                    // OUTSIDE the G6 cached world pass (the rain/sand/gore dust
                    // precedent) — the C# runs them inside DrawNPCDirect /
                    // DrawNPCExtras, which the port fuses into the cached
                    // `draw_tiles`, so the spawns are lifted here in the C#
                    // relative order. `FocusHelper.Allow*` is
                    // `!DrawnThisUpdate` (the mark now sets AFTER draw_region,
                    // so it reads clear through the draw on a stepping frame).
                    {
                        let dust_ctx = crate::app::spawn_ctx_from(
                            is_front,
                            self.game_paused,
                            draw_cam,
                            screen,
                            world_zoom,
                            self.gfx_quality.max_dust_to_draw,
                        );
                        let rng = self.rngs.global();
                        // Site 17 — the Moon Lord core tentacle-tip puff
                        // (`DrawNPCDirect`'s type-398 arm, the dead flag8 latch).
                        crate::main_dust::moon_lord_tentacle_feed(npcs, rng, dust, &dust_ctx, world);
                        // Sites 18/19 — the Tavernkeep ale-toss sparkle
                        // (`DrawNPCExtras`' 550 arm, `!beforeDraw`).
                        crate::main_dust::tavernkeep_ale_feed(
                            npcs,
                            player.as_ref(),
                            self.local_id as i32,
                            remote_players,
                            rng,
                            dust,
                            &dust_ctx,
                            world,
                        );
                        // A07-0024 / `Main.cs:63956-64005`: site 20
                        // (`DrawItems` → `DrawItem`, `:63983`/`:39677`) now runs
                        // right before the items phase below, and sites
                        // 21-23 (`DrawWaters`, `:64005`) right after the dust
                        // loop — in the C# `Main.rand` order (projectiles →
                        // players → items → rain → gore → dust → waters).
                    }

                    // S1-G-1 wave C: the tile-crack overlay
                    // (`Main.DrawTileCracks`, `Main.cs:61533-61626`; the
                    // solid-layer sites `TileDrawing.cs:732-733`). It rides
                    // the per-frame world range right after the cached tile
                    // pass — the damage timer advances every frame, so the
                    // crack cannot live inside the G6-cached range (the
                    // `WorldFrameKey` is untouched). The port's stand-in for
                    // the solid-layer site; ANALYSIS "The tile-crack
                    // overlay (S1-G-1 wave C)".
                    // S1-G-1 wave C / W4-g77: the tile-crack overlay
                    // (`Main.DrawTileCracks`, `Main.cs:61533-61626`) over
                    // the local player's two real i29 `HitTile` books — all
                    // four sites in the C# layer order: the wall pair
                    // (`WallDrawing.cs:203-204`, crack type 2) then the
                    // solid-tile pair (`TileDrawing.cs:732-733`, crack
                    // type 1), `hitReplace` before `hitTile` in each pair
                    // (a16-tc1-1 wired the replacement book). Every damaged
                    // slot draws its crack
                    // stage, TTL decay included. It rides the per-frame
                    // world range right after the cached tile pass — the
                    // book decays every tick, so the crack cannot live
                    // inside the G6-cached range (the `WorldFrameKey` is
                    // untouched). The port's stand-in for the two layer
                    // epilogues; the deviations live in the
                    // `render/tile_cracks.rs` module doc (ANALYSIS
                    // "The tile-crack overlay (S1-G-1 wave C)" — the
                    // W4-g77 re-arm supersedes its projection paragraph).
                    crate::render::tile_cracks::draw_mining_cracks(
                        renderer,
                        world,
                        light,
                        &style,
                        draw_cam,
                        anim_time,
                        hit_tile,
                        hit_replace,
                        mine_crack_styles,
                        mine_crack_rng,
                        // W4-g78: the ONE per-frame computed value (env pin
                        // included at the definition above); the raw env pin
                        // here would ignore the Spectre Goggles/echo scan.
                        show_invisible,
                    );
                    // a16-tc1-2: `HitTile.DrawFreshAnimations`
                    // (`HitTile.cs:333-470`) — the miner's wobble overlay,
                    // drawn right after the cracks (`Main.cs:65066-65067`:
                    // `hitReplace` then `hitTile`). The per-book clocks ride
                    // `mine_crack_styles`, and the clock advances even while
                    // the setting is off (the module note).
                    crate::render::tile_cracks::draw_fresh_animations(
                        renderer,
                        world,
                        light,
                        &style,
                        anim_time,
                        hit_replace,
                        mine_crack_styles,
                        true,
                        show_invisible,
                        settings.miners_wobble,
                    );
                    crate::render::tile_cracks::draw_fresh_animations(
                        renderer,
                        world,
                        light,
                        &style,
                        anim_time,
                        hit_tile,
                        mine_crack_styles,
                        false,
                        show_invisible,
                        settings.miners_wobble,
                    );
                    // W4-g86: the smart-cursor tile-outline overlay
                    // (`TileDrawing.GetTileOutlineInfo` :4518-4529 + the
                    // draw tail :1422-1428). Audit-4 c20844-c20848: the
                    // outline quads ride the fused `world` range on the
                    // inter-layer key between the finished tile passes and
                    // the entity tail (`push_sprite_between_tiles_and_entities`),
                    // so they draw in the tile layer UNDER the NPC/player
                    // sprites (`TileDrawing.cs:885-896`/`:1427`). The highlight
                    // lists track the mouse every tick, so the stale quads of
                    // the previous frame are stripped first — a G6-cached
                    // frame keeps the `world` instances (`WorldFrameKey` stays
                    // untouched); only the box/arrow stay per-frame in `fx`.
                    // The lists come from the
                    // `SmartInteractLookup` feed (`world_sim/
                    // smart_interact.rs`, the `Player.cs:25447` seam).
                    // The `GetTileDrawData` world corrections' weather inputs
                    // (the fused pass's `WeatherCtx` shape: `Main.raining` +
                    // the raw cloudAlpha + `Main.remixWorld`, A07-0159 —
                    // `WorldGen.IsAlchemyPlantHarvestable` `:66797-66805`
                    // reads it for the fireblossom outline frame).
                    renderer.clear_world_between_tiles_and_entities();
                    let outline_wx = tr_core::growth::WeatherCtx {
                        raining: params.raining,
                        cloud_alpha: rain.visual_alpha(),
                        remix_world: world.seeds.contains(tr_core::seeds::SeedFlags::REMIX),
                    };
                    crate::render::tile_outlines::draw_tile_outlines(
                        renderer,
                        world,
                        light,
                        draw_cam,
                        world_zoom,
                        screen,
                        &self.smart_interact,
                        &self.tile_anim,
                        wind,
                        &self.wiring,
                        crate::world_events::party_is_up(&self.world_events),
                        // Same ONE computed `ShouldShowInvisibleBlocksAndWalls`
                        // value the crack/tile/pylon passes read.
                        show_invisible,
                        player.as_ref().map(|p| p.center().0),
                        anim_time % 3600.0,
                        // `SmartCursorHelper.LockedDesiredDirection` (`Main.cs:47882`):
                        // the locked-direction arrow input (`DrawSmartCursor`).
                        self.smart_cursor.locked_desired_direction,
                        self.tile_anim.weather_vane_bobframe,
                        &outline_wx,
                        // `Main.DrawSmartCursor`'s `player.dead` refusal
                        // (`Main.cs:46611`).
                        player.as_ref().is_some_and(|p| p.dead),
                        // `Main.hideUI` (`Main.cs:4161`): the outline is
                        // suppressed while the UI is hidden (F11).
                        self.hide_ui,
                        // `Main.player[Main.myPlayer].blind` (`Lighting.cs:109-116`):
                        // `GlobalBrightness` drops to 1.0 under Darkness.
                        player.as_ref().is_some_and(|p| p.blind),
                        // `Main.chest[]` — the BasicChest open-lid outline row
                        // shift (`TileDrawing.cs:4342-4353`).
                        &self.world_chests,
                        &self.temporary_animations,
                    );
                    // S1-G-1 wave D: `TileDrawing.PostDrawTiles(solidLayer:
                    // false)`'s pylon / trophy / void-lens passes
                    // (`TileDrawing.cs:423-425`). The sprites ride the
                    // always-rebuilt world-effect range (screen space, like
                    // the leaf gores), so the G6-cached world range and its
                    // key stay untouched; the C# draws them between the tile
                    // layers — the port's fused pass keeps the documented
                    // z-order approximation (ANALYSIS "The pylon/trophy/
                    // void-lens passes"). The pylon/void-lens frame counters
                    // are the animator's raw `Main.tileFrameCounter[597]`/
                    // `[491]` (`Main.cs:19564-19567`/`:19507-19510`, ticked
                    // pre-gate every 60 Hz by `App::animate_tiles_phase`; the
                    // old `game_update_count` wraps froze with the world-step
                    // gate and started the lens at 16 — F493 c2183/c2184).
                    {
                        let special_env = crate::render::pylons::SpecialEnv {
                            global_time: anim_time % 3600.0,
                            pylon_counter: self.tile_anim.tile_frame_counter[597].max(0) as u32,
                            lens_counter: self.tile_anim.tile_frame_counter[491].max(0) as u32,
                            show_invisible,
                        };
                        // W4-f6 wiring: the special-tile dust rolls — the
                        // pylon gates on the private `tile_draw_rand`, the
                        // void lens + the pylon spawn on the bare global.
                        // W4-g86: the pylon/void-lens selection glow reads the
                        // same smart-interact highlight area the outline pass
                        // uses (`TileDrawing.cs:8687-8695`/`:8721-8729`).
                        let highlight_area = crate::render::tile_outlines::HighlightArea {
                            coords: &self.smart_interact.coords,
                            selected: &self.smart_interact.selected,
                            // `Main.hideUI` (`Main.cs:4161`): the pylon/void-lens
                            // selection glow refuses while the UI is hidden.
                            hide_ui: self.hide_ui,
                            lx: self.smart_interact.lx,
                            ly: self.smart_interact.ly,
                            hx: self.smart_interact.hx,
                            hy: self.smart_interact.hy,
                        };
                        crate::render::pylons::draw_pylons_trophies_void(
                            renderer,
                            world,
                            light,
                            &style,
                            draw_cam,
                            world_zoom,
                            screen,
                            anim_time,
                            &special_env,
                            game_paused_for_specials,
                            !self.stepper.drawn_this_update,
                            &mut self.entity_lights,
                            &mut self.tile_draw_rand,
                            self.rngs.global(),
                            dust,
                            &draw_spawn_ctx,
                            &highlight_area,
                        );
                    }

                    // W4-g68: the leaf gores live in `App.gore` now — the
                    // foliage/tile passes spawned them during the world
                    // pass, `Gore_UpdateLeaf` ticks them in the `gores`
                    // phase (`Main.cs:17971`), and `Main.DrawGore` below
                    // draws them in the world-effect range like the rain.
                    // The old private 400-cap `LeafGore` Vec and its
                    // draw-time tick are retired.

                    draw_phase("projectiles");
                    // `Main.Draw`'s generic projectile pass (`Main.cs:63956`,
                    // `DrawProjectiles`) runs BEFORE `DrawItems` (`:63983`),
                    // `DrawRain` (`:63984`), `DrawGore` (`:63987`) and `DrawDust`
                    // (`:63998`) — the pass keeps that slot (a13-draw-04-2: it
                    // used to sit fused at the over-wire seam after
                    // DrawWaters/DrawWires, so every projectile painted over the
                    // rain/gore/dust). `projectile.rs` emits through the
                    // screen-space `push_ui_*` range (the only dynamic range);
                    // the port's `fx` range is the world-effect range drawn AFTER
                    // the world and BEFORE the map/interface
                    // (`sprite.rs:1967-1997`). Re-tag this pass's quads into `fx`
                    // so a persistent sentry (Lunar Portal) can no longer paint
                    // over the fullscreen map / HUD.
                    let projectile_ui_start = renderer.ui.len();
                    let local_owner = self.local_id as u8;
                    // c1651 — `Main.CacheProjDraws` (`Main.cs:39181-39216`) +
                    // `DrawProjectiles` (`:22618`: active, type > 0, !hide,
                    // drawLayer == 0): the live pass walks the layer buckets
                    // in the C# call order (6 FirstFractals / 3 BehindProjectiles
                    // / 0 DrawProjectiles), each in ascending slot order; layer 4
                    // (OverPlayers) draws AFTER `DrawPlayers_AfterProjectiles`
                    // in the fused tail below (`:63961-63962`, A5 C0186). Layers
                    // 1/2 (`DrawCacheProjsBehindNPCsAndTiles`/`BehindNPCs`,
                    // `:65104`/`:65120`) need the tile/NPC seams inside
                    // `render/tiles.rs::draw_tiles` (deadline: CROSS_FILE note
                    // in the A5 report); layers 7/8 held-item kinds stay in the
                    // effect range until the player layers own them (documented
                    // deviation, ANALYSIS "drawLayer 7"). Layer 5 (Wire Kite
                    // 651) is drawn by the over-wire pass below; `hide` comes
                    // from `set_defaults_hide`.
                    macro_rules! draw_proj_layers {
                        ($layers:expr) => {
                    for layer in $layers {
                    for (pi, p) in projectiles.slots().iter().enumerate().filter(|(_, p)| {
                        p.active && p.kind != 0 && !p.hide && p.draw_layer == layer
                    }) {
                        // W4-g56 — `Main.DrawProjDirect`'s type-734 arm
                        // (`Main.cs:27920-27931`): the Void Lens draws via
                        // `VoidLensHelper.DrawToDrawData` (the projectile
                        // ctor — Center / Opacity / frame), never the
                        // generic emit. `selectionMode` is the per-frame
                        // `TryInteractingWithVoidLens` answer
                        // (`App.void_lens_selection`, the draw pass runs it
                        // per lens slot); the smart-cursor arm is unported
                        // (mode 0/1 only).
                        if p.kind == crate::projectile::VOID_LENS {
                            let selection = self
                                .void_lens_selection
                                .get(pi)
                                .copied()
                                .unwrap_or(0);
                            crate::render::pylons::draw_void_lens_projectile(
                                renderer,
                                light,
                                &style,
                                draw_cam,
                                world_zoom,
                                screen,
                                anim_time,
                                anim_time % 3600.0,
                                [p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5],
                                p.frame,
                                1.0 - p.alpha as f32 / 255.0,
                                selection,
                            );
                            continue;
                        }
                        // F7-5 — `Main.cs:27936`/`:29204`: the hook chain
                        // (aiStyle 7) anchors on `player.MountedCenter`, NOT
                        // the box centre + `gfxOffY`. On mounts 54/57-60 the
                        // difference is the mount's `player_offset_hitbox`
                        // that `mounted_center()` folds in. (The yoyo arm's
                        // C# `gfxOffY` add, `:27944`, is the same anchor's
                        // separate draw half; the shared hand stays
                        // MountedCenter so the hook AI's own
                        // `p.mounted_center()` read and the chain agree.)
                        // c1654/c1655 — `Main.cs:28617-28622`: the anchor is
                        // `Main.player[proj.owner]`'s, resolved per slot
                        // (local render snapshot or the remote peer), not the
                        // local player for every projectile; `:28646-28649`
                        // adds the mount-52 `(direction * 14, -10)` nudge and
                        // `:28752`/`:28039` take the owner's stringColor.
                        let owner_data = if p.owner == local_owner {
                            live_render_player(player.as_ref())
                                .map(|pl| proj_owner_string_anchor(pl, p.kind))
                        } else {
                            // A07-0160 / `Main.cs:28618-28769`: a remote owner
                            // anchors on the peer's player state (MountedCenter
                            // / GetArmPosition, mount-52 nudge, yoyo mount
                            // offset) with the peer's stringColor — not on the
                            // hitbox centre with colour 0. Only the kinds that
                            // read the owner anchor pay for the peer snapshot
                            // (string sprites, aiStyle 7 hooks and the
                            // usesOwnerLight probes); minions and other
                            // owner-independent projectiles skip it.
                            remote_players.get(&(p.owner as u32)).map(|rp| {
                                let reads_owner = p.uses_owner_light
                                    || crate::projectile_ai_kites::KITE_KINDS.contains(&p.kind)
                                    || crate::yoyo_string::is_yoyo_sprite(p.kind)
                                    || crate::projectile::proj_data(p.kind)
                                        .is_some_and(|d| d.ai_style == 7)
                                    // A09-0162: the Anchor 383 and Flairon
                                    // 404/1058 chain arms (`Main.cs:29785`).
                                    || matches!(
                                        p.kind,
                                        383 | crate::projectile::FLAIRON
                                            | crate::projectile::FLAIRON_HEAD
                                    );
                                if reads_owner {
                                    remote_proj_owner_string_anchor(rp, p.kind, world)
                                } else {
                                    (None, 0.0, 0)
                                }
                            })
                        };
                        let (hand, hand_gfx, string_color) = match owner_data {
                            Some(v) => v,
                            None => (None, 0.0, 0),
                        };
                        let disco = [
                            self.disco[0] as f32 / 255.0,
                            self.disco[1] as f32 / 255.0,
                            self.disco[2] as f32 / 255.0,
                        ];
                        // `Main.GlobalTimeWrappedHourly` (`anim_time % 3600`, the
                        // same wrapped value the world pass keys on) — the Rainbow
                        // Rod's trail hue scrolls by it (`RainbowRodDrawer.cs:25`).
                        // W4-d16: the kite draw's two scene reads —
                        // `Main.WindForVisuals` (`Main.cs:28056`) and the
                        // `timeForVisualEffects` tick clock (`:37467`, the
                        // world pass's `anim_time * 60 % 216000` form).
                        // A07-0049 / `Main.GetProjectileDesiredShader`
                        // (`Main.cs:22642-22676`): the local owner's pet/light/
                        // minion/grapple dye caches feed the projectile's
                        // generic sprite (remote peers' misc-dye caches are
                        // not reconstructed by `remote_draw_player` → 0).
                        let proj_dye = if p.owner == local_owner {
                            crate::player::Player::projectile_desired_shader(
                                live_render_player(player.as_ref()),
                                p,
                            )
                        } else {
                            0
                        };
                        p.draw_with_hand(
                            renderer,
                            lookups,
                            light,
                            draw_cam,
                            world_zoom,
                            screen,
                            hand,
                            hand_gfx,
                            anim_time % 3600.0,
                            wind.speed_current,
                            self.time_for_visuals,
                            string_color,
                            disco,
                            &style,
                            anim_time,
                            self.mouse_text_color,
                            self.rngs.global(),
                            p.owner == local_owner
                                && live_render_player(player.as_ref())
                                    .is_some_and(|pl| pl.slow_magic_use),
                            (p.owner == local_owner
                                && live_render_player(player.as_ref()).is_some())
                                .then_some(self.player_name.as_str()),
                            // `Main.LocalPlayer.miscCounter` for the 1101/1102
                            // phase glow (`Item.cs:41286-41296`, p00535 c15297-c15301).
                            player.as_ref().map_or(0, |pl| pl.misc_counter),
                            proj_dye,
                        );
                    }
                    }
                        };
                    }
                    // A5 C0186: the generic `DrawProjectiles` slot carries
                    // FirstFractals (6) → BehindProjectiles (3) → DrawProjectiles
                    // (0), then layers 1/2 (cross-file seam) and the documented
                    // 7/8 held-item deviation. Layer 4 is deferred until after
                    // the players in the fused tail; the layer-target path keeps
                    // it in this prefix because its split renders the prefix at
                    // `LayerPass::Projectiles`.
                    draw_proj_layers!([1u8, 2, 6, 3, 0, 7, 8]);
                    if layer_targets_on {
                        draw_proj_layers!([4u8]);
                    }
                    // The re-tag above: move this pass's UI-range quads into
                    // the world-effect range, preserving their push order (and
                    // each quad's blend mode, which `draw_ranges` splits).
                    if renderer.ui.len() > projectile_ui_start {
                        let moved: Vec<_> =
                            renderer.ui.drain(projectile_ui_start..).collect();
                        renderer.fx.extend(moved);
                    }
                    // A07-0040 / `Main.cs:63956`: the generic projectile pass is
                    // the FIRST content of this frame's `fx` range (rain/gore/
                    // dust/wire-kite/screen-fx push after it). The layer path
                    // splits this prefix out to draw `DrawProjectiles` before
                    // the entity tail (`Main.cs:63961`-`:63983`).
                    projectile_fx_len = renderer.fx.len();

                    // c1443-c1445/c1447: `Main.DoDraw` draws the after-projectile
                    // tail — `DrawPlayers_AfterProjectiles` (`Main.cs:63961`),
                    // the cached over-player NPCs (`:63968`), the `essScale`
                    // drift (`:63969-63982`) and `DrawItems` (`:63983`) — AFTER
                    // `DrawProjectiles` (`:63956`) and BEFORE `DrawRain`
                    // (`:63984`). The fused world pass stops at
                    // `npcs_projectiles` now, so the tail pushes in the
                    // per-frame range and is re-tagged into `fx` after the
                    // projectiles (before rain/gore/dust).
                    if !layer_targets_on {
                        let tail_start = renderer.world.len();
                        let tail_held = match live_render_player(player.as_ref()) {
                            Some(_)
                                if *swing > 0.0
                                    || inventory.get(*selected).is_some_and(|s| {
                                        s.kind != 0 && item::hold_style(s.kind) != 0
                                    }) =>
                            {
                                inventory
                                    .get(*selected)
                                    .filter(|slot| slot.kind != 0)
                                    .map(|slot| {
                                        (
                                            slot.kind,
                                            *swing / self.swing_max.max(f32::EPSILON),
                                            slot.prefix,
                                        )
                                    })
                            }
                            _ => None,
                        };
                        let tail_armor = [
                            {
                                let real = self
                                    .equip
                                    .armor
                                    .first()
                                    .map_or(0, |s| if s.count > 0 { s.kind } else { 0 });
                                let vanity = self
                                    .equip
                                    .armor
                                    .get(10)
                                    .map_or(0, |s| if s.count > 0 { s.kind } else { 0 });
                                if crate::registry::get(vanity)
                                    .is_some_and(|d| d.head_slot >= 0)
                                {
                                    vanity
                                } else {
                                    real
                                }
                            },
                            self.equip
                                .armor
                                .get(1)
                                .map_or(0, |s| if s.count > 0 { s.kind } else { 0 }),
                            self.equip
                                .armor
                                .get(2)
                                .map_or(0, |s| if s.count > 0 { s.kind } else { 0 }),
                        ];
                        let mut tail_peers: Vec<_> =
                            remote_players.values().cloned().collect();
                        tail_peers.sort_by_key(|rp| rp.id);
                        draw_phase("player");
                        draw_phase("npcs_over_players");
                        let _ = crate::render::tiles::draw_post_projectile_players_and_npcs(
                            renderer,
                            world,
                            lookups,
                            player_assets,
                            // A07-0158: the hardcore ghost (dead, so
                            // `render_player` is None) rides the LocalPlayer
                            // slot of `DrawPlayers_AfterProjectiles`
                            // (`Main.cs:63961`, `LegacyPlayerRenderer.cs:274-283`).
                            live_render_player(player.as_ref())
                                .or_else(|| player.as_ref().filter(|p| p.ghost)),
                            tail_held,
                            tail_armor,
                            &*light,
                            &style,
                            anim_time,
                            draw_cam,
                            world_zoom,
                            screen,
                            // A07-0055: the bare `Main.rand` stand-in — the
                            // dodge afterimages (8+2 rolls) and the Pumpking's
                            // 18 face-copy rolls consume it in C# draw order.
                            self.rngs.global(),
                            &tail_peers,
                            npc_assets,
                            npcs,
                            filter_driver.latest_filter_strength,
                            params.mouse_text_color,
                            atlas.as_ref(),
                            // A07-0214 — `Colors.CurrentLiquidColor` for the
                            // mount 12 glow (`Mount.cs:5853`).
                            crate::render::player_layers::current_liquid_color(liquid_alpha),
                            // A07-0274 — `Main.netMode` for Team Dye (1969).
                            crate::bug_net::role_net_mode(&self.net),
                        );
                        // A5 C0186 / `Main.cs:63961-63962`: the players and the
                        // over-player NPCs above pushed into the world range;
                        // re-tag them into `fx` now, then draw the layer-4
                        // OverPlayers cache so it composites OVER the players
                        // (`DrawCachedProjs(DrawCacheProjsOverPlayers)`) and
                        // UNDER `DrawItems` (pushed into world below and
                        // re-tagged at the end of this block).
                        retag_world_range_to_fx(
                            renderer, tail_start, draw_cam, world_zoom, screen,
                        );
                        let over_player_ui_start = renderer.ui.len();
                        draw_proj_layers!([4u8]);
                        if renderer.ui.len() > over_player_ui_start {
                            let moved: Vec<_> =
                                renderer.ui.drain(over_player_ui_start..).collect();
                            renderer.fx.extend(moved);
                        }
                        // `LegacyPlayerRenderer.cs:176` — `DrawPlayer_07_LeinforsHairShampoo`
                        // runs inside EVERY drawn player's legacy draw, between
                        // `06_WebbedDebuffBack` and `08_Backpacks` (`PlayerDrawLayers.cs:398-433`).
                        // `DrawPlayers` draws the remote slots first (ascending
                        // slot order, `RefreshPlayerDrawOrder`), `LocalPlayer`
                        // last; the type-204 feed runs in that same order on the
                        // bare `Main.rand` slot (`A05-0020`).
                        for rp in &tail_peers {
                            let (pl, held, armor) =
                                crate::render::tiles::remote_draw_player(rp, world);
                            crate::main_dust::leinfors_hair_feed_with_emit(
                                &pl,
                                held,
                                armor,
                                light,
                                &style,
                                anim_time,
                                world,
                                self.rngs.global(),
                                dust,
                                &draw_spawn_ctx,
                                !self.stepper.drawn_this_update,
                            );
                        }
                        if let Some(pl) = live_render_player(player.as_ref()) {
                            crate::main_dust::leinfors_hair_feed_with_emit(
                                pl,
                                tail_held,
                                tail_armor,
                                light,
                                &style,
                                anim_time,
                                world,
                                self.rngs.global(),
                                dust,
                                &draw_spawn_ctx,
                                !self.stepper.drawn_this_update,
                            );
                        }
                        // `Main.cs:63969-63982`: the `essScale` drift sits
                        // between the over-player NPCs and `DrawItems`, behind
                        // `!Main.gamePaused` — the items below read the stepped
                        // value, everything above read the previous draw's.
                        if !game_paused_for_specials {
                            crate::item_lights::update_ess_scale(
                                &mut self.ess_scale,
                                &mut self.ess_dir,
                            );
                        }
                        // A07-0024 / `Main.cs:63983` → `DrawItem` `:39677`: the
                        // world-item coin/heart sparkle `Main.rand.Next(500)`
                        // runs inside `DrawItems`, AFTER the projectile/player
                        // tail and BEFORE `DrawRain`/`DrawGore`/`DrawDust`/
                        // `DrawWaters` (`:63984-64005`).
                        crate::main_dust::item_sparkle_feed(
                            items,
                            !self.stepper.drawn_this_update,
                            style.brightness,
                            light,
                            self.rngs.global(),
                            dust,
                            &draw_spawn_ctx,
                            world,
                        );
                        draw_phase("items");
                        let item_player_colors =
                            crate::ui::PlayerColors::from_player(player.as_ref());
                        for it in items.iter_mut() {
                            // `Main.DrawItem_AnimateSlot` (`Main.cs:39634-39640`):
                            // the frame counter advances per RENDERED drop,
                            // before `draw` reads the frame (`:39600-39601`).
                            it.advance_render_frame();
                            let _ = it.draw(
                                renderer,
                                lookups,
                                light,
                                &style,
                                anim_time,
                                params.mouse_text_color,
                                self.ess_scale,
                                params.disco,
                                player.as_ref().map_or(0, |p| p.misc_counter),
                                item_player_colors,
                            );
                        }
                        retag_world_range_to_fx(
                            renderer, tail_start, draw_cam, world_zoom, screen,
                        );
                    }

                    draw_phase("rain");
                    rain.draw(
                        renderer,
                        lookups,
                        light,
                        style.brightness,
                        draw_cam,
                        world_zoom,
                        screen,
                        scene_state.shimmer_alpha,
                    );
                    // `Main.DrawGore` (`Main.cs:63987`, body `:22292-22326`):
                    // the gore pool's front pass between the rain and the
                    // dust, in the same world-effect range (S1-E-4b).
                    draw_phase("gore");
                    let prev_back_gore = crate::render::gore::back_gore_latch();
                    crate::render::gore::draw(
                        gore, renderer, lookups, light, &style, anim_time, draw_cam, world_zoom,
                        screen,
                    );
                    if layer_targets_on {
                        deferred_back_gore = Some(crate::render::gore::back_gore_latch());
                        crate::render::gore::set_draw_back_gore(prev_back_gore);
                    }
                    // `Main.DrawDust` (`Main.cs:39877-40095`; `DoDraw` `:63998`):
                    // ONE loop over the dust slots in index order (`:39885`
                    // `i < Main.maxDustToDraw`), each slot dispatched on
                    // `dust.type` inside the same loop. c1656/c1657: the port
                    // ran five family passes (sand, splashes, minecart sparks,
                    // snow, generic) that reordered cross-family dust; the
                    // per-slot drawers now share this C# slot walk.
                    draw_phase("dust");
                    // A07-0134: every quad the dust slot walk and the type-43
                    // sparkle lane below push is a `Main.DrawDust` draw whose
                    // batch pins `SamplerState.PointClamp` (`Main.cs:39884`),
                    // tagged here for the fx-range run split.
                    let fx_dust_from = renderer.fx_len();
                    let dust_globals = tr_core::dust_table::DustDrawGlobals {
                        mouse_text_color: self.mouse_text_color,
                        day_time: world.day_time,
                        disco_rgb: self.disco.map(i32::from),
                    };
                    let dust_limit = (self.gfx_quality.max_dust_to_draw.max(0) as usize)
                        .min(tr_core::particles::DUST_SENTINEL);
                    // The type-76 flake and type-268 sand culls read the
                    // integer `Main.screenPosition` (`(camera - screen/2).trunc()`,
                    // `Main.cs:64357-64358`, a20-s19-2 / A10-0067); the other
                    // families the un-zoomed `camera - screen * 0.5`.
                    let dust_snow_screen_pos = (*camera - screen * 0.5).trunc();
                    let mut dust_quads: Vec<crate::dust_draw::DustQuad> =
                        Vec::with_capacity(64);
                    for di in 0..dust_limit {
                        if !dust.slot(di).active {
                            continue;
                        }
                        let dtype = dust.slot(di).dust_type;
                        if dtype == 268 {
                            // The flying sand (`W4-d50`).
                            crate::sand::draw_slot(
                                dust,
                                di,
                                renderer,
                                lookups,
                                light,
                                style.brightness,
                                draw_cam,
                                world_zoom,
                                screen,
                                dust_snow_screen_pos,
                            );
                        } else if crate::rain::is_splash_type(dtype) {
                            // The `dustWater()` collision splashes (`g67`).
                            crate::rain::draw_splash_slot(
                                dust,
                                di,
                                renderer,
                                lookups,
                                light,
                                style.brightness,
                                draw_cam,
                                world_zoom,
                                screen,
                            );
                        } else if matches!(dtype, 213 | 260 | 211 | 107) {
                            // The cart wheel sparks (self-lit 213|260, the
                            // light-tinted 211/107).
                            crate::minecart::draw_slot(
                                dust,
                                di,
                                renderer,
                                lookups,
                                light,
                                style.brightness,
                                draw_cam,
                                world_zoom,
                                screen,
                            );
                        } else if dtype == 76 {
                            // The type-76 snowflakes (`W4-d130`).
                            crate::snow::draw_slot(
                                dust,
                                di,
                                renderer,
                                lookups,
                                light,
                                style.brightness,
                                draw_cam,
                                world_zoom,
                                screen,
                                dust_snow_screen_pos,
                            );
                        } else {
                            // J8-3: `Main.DrawDust`'s generic body
                            // (`Main.cs:39896-40090`) over every other type.
                            dust_quads.clear();
                            crate::dust_draw::plan_slot(
                                dust,
                                di,
                                lookups,
                                light,
                                style.brightness,
                                draw_cam,
                                world_zoom,
                                screen,
                                &dust_globals,
                                self.rngs.global(),
                                &mut dust_quads,
                            );
                            for q in &dust_quads {
                                // A07-0046 / `Main.cs:39899-39912`: a
                                // shader-bearing dust goes through the fx dye
                                // channel, everything else stays plain.
                                if q.dye != 0 {
                                    renderer.push_fx_sprite_dye(
                                        q.pos, q.size, q.uv, q.color, q.rotation, q.dye,
                                    );
                                } else {
                                    renderer.push_fx_sprite_rot(
                                        q.pos, q.size, q.uv, q.color, q.rotation,
                                    );
                                }
                            }
                        }
                    }
                    // `WaterfallManager.TrySparkling`'s type-43 sparkles —
                    // `Main.DrawDust`'s generic path (`Main.cs:39877-40095`)
                    // at the DrawDust position after `DrawGore`, culled and
                    // bounded by `maxDustToDraw` like the sibling passes. The
                    // port's sparkle lane is a separate `Vec` (documented
                    // deviation: it cannot ride the dust-slot loop).
                    rain.draw_sparkles(
                        renderer,
                        lookups,
                        light,
                        style.brightness,
                        draw_cam,
                        world_zoom,
                        screen,
                        self.gfx_quality.max_dust_to_draw,
                    );
                    renderer.pin_fx_point_clamp(fx_dust_from);
                    // A07-0024 / `Main.cs:64005` → `DrawWaters` →
                    // `oldDrawWater` (`:59372`/`:59400`/`:59404`): the
                    // foreground retro liquid-dust feed (`Main.rand.Next(20000)`
                    // per liquid cell plus the lava bubbles) runs inside
                    // `DrawWaters`, i.e. AFTER `DrawDust` (`:63998`) and BEFORE
                    // `draw_foreground_water` below. It used to run in the
                    // lifted site block before `DrawProjectiles`/`DrawDust`,
                    // which reversed the `Main.rand` order vs C#.
                    if matches!(
                        *light_mode,
                        tr_core::lighting::LightMode::Retro
                            | tr_core::lighting::LightMode::Trippy
                    ) {
                        let allow_effects = !self.stepper.drawn_this_update;
                        let dust_ctx = crate::app::spawn_ctx_from(
                            is_front,
                            self.game_paused,
                            draw_cam,
                            screen,
                            world_zoom,
                            self.gfx_quality.max_dust_to_draw,
                        );
                        // `Main.drawToScreen = Lighting.UpdateEveryFrame`
                        // (`Main.cs:63436-63443`, `Lighting.cs:77-87`): true
                        // while `!RenderTargetsRequired` (both zooms at 1).
                        let draw_to_screen = *zoom <= 1.0 && world_zoom <= 1.0;
                        let mut drew_lava_fg = false;
                        crate::main_dust::retro_liquid_dust_feed_styled(
                            world, light, style.brightness, *camera, screen,
                            false, allow_effects, water_style_now, &*liquid_alpha, &mut drew_lava_fg,
                            self.rngs.global(), dust, &dust_ctx, draw_to_screen,
                        );
                    }
                    // c1443/c1449: `Main.DrawWaters()` (`Main.cs:64005`) — the
                    // foreground liquid pass draws after `DrawDust` (`:63998`)
                    // and before `DrawWires` (`:64008`); the fused world pass
                    // no longer emits it. Re-tag into `fx` so it sits over the
                    // rain/gore/dust already queued there.
                    if !layer_targets_on {
                        let water_start = renderer.world.len();
                        draw_phase("waters");
                        let _ = crate::render::tiles::draw_foreground_water(
                            renderer,
                            world,
                            &*lookups,
                            atlas.as_ref(),
                            draw_cam,
                            world_zoom,
                            screen,
                            &*light,
                            &style,
                            anim_time,
                            (liquid_anim_frame, liquid_waterfall_frame),
                            liquid_alpha,
                            &self.scene_metrics,
                            self.bg_style,
                            live_render_player(player.as_ref()),
                            self.time_for_visuals,
                            &*waterfall,
                            // A07-0250 / `Main.cs:59099-59105`: the per-frame
                            // `PrepareDraw` bubble drain rides this pass so G6
                            // cached frames that skip `draw_tiles` still drain.
                            &mut self.liquid_rand,
                            self.rngs.global(),
                            dust,
                            !self.stepper.drawn_this_update,
                            &draw_spawn_ctx,
                        );
                        retag_world_range_to_fx(
                            renderer, water_start, draw_cam, world_zoom, screen,
                        );
                    }
                    // `Main.DrawWires` (`Main.cs:64008`): the wire overlay rides
                    // the tile batch after the liquids, over the generic
                    // projectile pass (`:63956`) and under the over-wire cached
                    // draws (`DrawCachedProjsOverWiresUI`, `:64020`).
                    // `WiresUI.Settings.DrawWires` gates the whole pass
                    // (`CaptureInterface.cs:1088`/`:1170` set `CaptureMech`):
                    // a held mech tool or the lens/kite draws it, else nothing.
                    draw_phase("wires");
                    let held = inventory.get(*selected).copied().unwrap_or(crate::item::EMPTY_SLOT);
                    let held_mech = crate::registry::get(held.kind).is_some_and(|d| d.mech);
                    let wire_view = player.as_ref().and_then(|p| {
                        crate::render::wires::wire_view(
                            held.kind,
                            held.count,
                            held_mech,
                            p.info_acc_mech_show_wires,
                            &p.builder_acc_status,
                            world.seeds.contains(tr_core::seeds::SeedFlags::NO_TRAPS),
                            world.downed_skeletron,
                        )
                    });
                    if let Some(view) = wire_view {
                        crate::render::wires::draw_wires(
                            renderer, world, light, &style, draw_cam, world_zoom, screen, &view,
                        );
                    }
                    // S1-W4-g81 residuals — the Wire Kite's placement ghost
                    // (`Main.cs:32417-32706`, drawLayer 5): the over-wire
                    // cached projectile draws right after `DrawWires`
                    // (`Main.cs:64008` → the `DrawCachedProjsOverWiresUI`
                    // seam `:64020`), i.e. AFTER the generic projectile pass
                    // (`:63956`). The generic pass skips 651
                    // (the C#'s CacheProjDraws routes it out of the main
                    // walk).
                    // `mapFullscreen` returns at `Main.cs:63886`, before the
                    // over-wire cached draws (`:64020`); the ghost queues into
                    // the fx range (the world-effect range, drawn before the
                    // map/interface and the scene filters), so gate it on the
                    // map being shut.
                    if let Some(pl) = player.as_ref().filter(|_| !fullscreen_map_open) {
                        let local_owner = self.local_id as u8;
                        for p in projectiles.slots().iter().filter(|p| p.active) {
                            // `Main.cs:32419-32422`: the placement ghost is
                            // drawn only by the owning player.
                            if p.kind == crate::projectile::WIRE_KITE && p.owner == local_owner {
                                crate::render::wire_kite::draw_wire_kite(
                                    renderer,
                                    lookups,
                                    p,
                                    self.wire_tool_mode,
                                    pl.facing == 1,
                                    draw_cam,
                                    world_zoom,
                                    screen,
                                    world.width,
                                    world.height,
                                );
                            }
                        }
                    }
                    // `draw_3204`: `MoonlordDeathDrama.DrawPieces`/`DrawExplosions`
                    // (`Main.cs:64994-64995`) no longer emit here — they run at
                    // the fused `draw_tiles` behind-gore seam, under both tile
                    // layers (`:64998` non-solid / `:65013` solid).

                    // `Main.cs:64021-64022`: `DrawInfernoRings` then
                    // `DrawPaladinsShield`, after the over-wire cached
                    // projectiles and before `DrawLensFlare`. `FocusHelper.
                    // AllowPlayerToEmitEffects` (`FocusHelper.cs:29`) is
                    // `!WorldUpdateStepper.DrawnThisUpdate` — the ring
                    // animation advances only on a frame that did not step.
                    //
                    // c0136 — `Main.DrawInfernoRings` (`Main.cs:66041-66086`)
                    // is ONE `for (int i = 0; i < 255; i++)` slot walk: the
                    // local player draws at its own `Main.myPlayer` slot and
                    // the peers at theirs, in ascending slot order. The
                    // emitters are therefore collected with their slot ids,
                    // sorted, drawn once, and each ring's counters written
                    // back to its own slot. A remote peer whose synced buffs
                    // carry `116 Inferno` (`Player.cs:10287-10289`) draws its
                    // own rings; `flameRingScale`/`flameRingRot` live per slot
                    // (`Player.cs:934-936`).
                    {
                        let allow_emit = !self.stepper.drawn_this_update;
                        // `Player.Update`'s remote `outOfRange` (`Player.cs:24678-24710`):
                        // a peer whose centre tile leaves `WorldGen.InWorld(x, y, 4)`
                        // (the ±3 tile probes are then in bounds) is skipped by
                        // `Main.cs:66043`'s `!player[i].active || player[i].outOfRange`
                        // gate; `active` is implicit in `remote_players` membership.
                        let in_range = |rp: &crate::net::PlayerNet| -> bool {
                            let tx = ((rp.x + crate::player::WIDTH * 0.5) as i32) / TILE_PX as i32;
                            let ty = ((rp.y + crate::player::HEIGHT * 0.5) as i32) / TILE_PX as i32;
                            tx >= 4
                                && tx < world.width - 4
                                && ty >= 4
                                && ty < world.height - 4
                        };
                        let has_remote_inferno = remote_players
                            .values()
                            .any(|rp| rp.buffs.contains(&116) && !rp.dead && in_range(rp));
                        if !has_remote_inferno {
                            // Lone emitter (the pre-existing fast path; the
                            // slot order is trivial with no peers).
                            if let Some(p) = player.as_mut() {
                                crate::render::screen_fx::draw_inferno_rings(
                                    renderer,
                                    lookups,
                                    p,
                                    draw_cam,
                                    world_zoom,
                                    screen,
                                    allow_emit,
                                );
                            }
                        } else {
                            // `(slot, remote map key, emitter)`: `None` = the
                            // local player.
                            let mut entries: Vec<(
                                u32,
                                Option<u32>,
                                crate::render::screen_fx::InfernoRingEmitter,
                            )> = Vec::new();
                            if let Some(p) = player.as_mut() {
                                let (cx, cy) = p.center();
                                entries.push((
                                    self.local_id,
                                    None,
                                    crate::render::screen_fx::InfernoRingEmitter {
                                        center: [cx, cy],
                                        inferno: p.inferno,
                                        dead: p.dead,
                                        scale: p.flame_ring_scale,
                                        rot: p.flame_ring_rot,
                                    },
                                ));
                            }
                            for (&key, rp) in remote_players.iter() {
                                if rp.buffs.contains(&116) && !rp.dead && in_range(rp) {
                                    entries.push((
                                        rp.id,
                                        Some(key),
                                        crate::render::screen_fx::InfernoRingEmitter {
                                            center: [
                                                rp.x + crate::player::WIDTH * 0.5,
                                                rp.y + crate::player::HEIGHT * 0.5,
                                            ],
                                            inferno: true,
                                            dead: false,
                                            scale: rp.flame_ring_scale,
                                            rot: rp.flame_ring_rot,
                                        },
                                    ));
                                }
                            }
                            entries.sort_by_key(|(slot, _, _)| *slot);
                            let owners: Vec<Option<u32>> =
                                entries.iter().map(|(_, key, _)| *key).collect();
                            let mut emitters: Vec<crate::render::screen_fx::InfernoRingEmitter> =
                                entries.into_iter().map(|(_, _, e)| e).collect();
                            crate::render::screen_fx::draw_inferno_rings_multi(
                                renderer,
                                lookups,
                                &mut emitters,
                                draw_cam,
                                world_zoom,
                                screen,
                                allow_emit,
                            );
                            for (owner, e) in owners.into_iter().zip(emitters.iter()) {
                                match owner {
                                    None => {
                                        if let Some(p) = player.as_mut() {
                                            p.flame_ring_scale = e.scale;
                                            p.flame_ring_rot = e.rot;
                                        }
                                    }
                                    Some(key) => {
                                        if let Some(rp) = remote_players.get_mut(&key) {
                                            rp.flame_ring_scale = e.scale;
                                            rp.flame_ring_rot = e.rot;
                                        }
                                    }
                                }
                            }
                        }
                    }
                    if let Some(p) = player.as_ref() {
                        // The C# walks `Main.player[0..255]` skipping
                        // `Main.myPlayer` (`Main.cs:57205-57231`); the port's
                        // peers are the `remote_players` snapshots, whose
                        // team/dead ride the `13`/`12`/`45` wires and whose
                        // shield flag re-derives from the synced inventory
                        // (`PlayerNet::paladin_shield`, gated by the world's
                        // expert/master modes for accessory slots 8/9,
                        // `IsItemSlotUnlockedAndUsable` `Player.cs:12656-12681`).
                        // Slot order, like the C#'s array walk.
                        let (expert_mode, master_mode) =
                            (crate::npc::npc_expert_mode(world), crate::npc::npc_master_mode(world));
                        let mut peers: Vec<_> = remote_players.values().collect();
                        peers.sort_by_key(|rp| rp.id);
                        let peers: Vec<_> = peers
                            .into_iter()
                            .map(|rp| crate::render::screen_fx::PaladinPeer {
                                mounted_center: [
                                    rp.x + crate::player::WIDTH * 0.5,
                                    rp.y + crate::player::HEIGHT * 0.5,
                                ],
                                team: rp.team,
                                has_paladin_shield: rp.paladin_shield(expert_mode, master_mode),
                                dead: rp.dead,
                                hp: rp.hp,
                                max_hp: rp.max_hp,
                            })
                            .collect();
                        crate::render::screen_fx::draw_paladins_shield(
                            renderer,
                            lookups,
                            p,
                            &peers,
                            draw_cam,
                            world_zoom,
                            screen,
                        );
                    }
                    // `Main.cs:62320`: `DrawLensFlare`, under the background
                    // zoom (`PlayerInput.SetZoom_Background`). The
                    // `ShouldDrawSurfaceBackground` gate (`Main.cs:61306-61318`)
                    // and `HorizonHelper.SunVisibilityEnabled` (the sun-occlusion
                    // pixel target, unported → assumed visible) gate the chain.
                    {
                        let remix = world.seeds.contains(tr_core::seeds::SeedFlags::REMIX);
                        let drunk = world.seeds.contains(tr_core::seeds::SeedFlags::DRUNK);
                        let map_fullscreen =
                            settings.map_enabled && map.as_ref().is_some_and(|m| m.open);
                        let should_draw_surface_bg = !remix && !(remix && drunk) && !map_fullscreen;
                        crate::render::screen_fx::draw_lens_flare_with_visibility(
                            renderer,
                            lookups,
                            world,
                            // W4-d70 DOC-SWEEP: the advanced-shadow offset +
                            // the sun-scorch override read the local player.
                            player.as_ref(),
                            draw_cam,
                            bg_zoom,
                            screen,
                            self.atmo,
                            rain.visual_alpha(),
                            self.mushroom_light_influence,
                            should_draw_surface_bg,
                            // `HorizonHelper.cs:31-38`: `SunVisibilityEnabled`
                            // needs `Main.ForegroundSunlightEffects` (and a
                            // render target; the port's single pass is always
                            // up to date) and `Lighting.NotRetro` (J6-12).
                            settings.foreground_sunlight && not_retro,
                            // In-world `Main.DrawLensFlare` (`Main.cs:64220`):
                            // `Main.gameMenu` is false here.
                            false,
                            // A06-0040: `Main.netMode == 2` (`NetRole::Host`) pins
                            // `sceneArea.bgTopY` to 0 for `LastCelestialBodyPosition`
                            // (`Main.cs:63746-63749`).
                            matches!(self.net, crate::app::NetRole::Host(_)),
                            generation_flags.contains(tr_core::seeds::SeedFlags::DRUNK),
                            1.0,
                        );
                    }
                    // `Main.cs:62322-62324`: `ScreenDarkness.DrawFront`,
                    // `MoonlordDeathDrama.DrawWhite` and `ScreenObstruction.Draw`
                    // close the world pass, after the projectiles (`:62251`) and
                    // the over-wire cached projectiles (`:62315`).
                    crate::render::screen_fx::draw_darkness_front(renderer, screen, scene_state);
                    crate::render::screen_fx::draw_white(renderer, screen, scene_state);
                    // A07-0161 / `Main.cs:64124-64137`: the `BlackFadeIn` overlay
                    // (armed by `BlackFadeCameraTeleport`, `:64263`) is drawn in
                    // the `!hideUI` block AFTER the combat/popup text and the
                    // FPS/stepper HUD, just before `DrawInterface` — the call
                    // sits at that seam below.
                    // `:55` — `PerspectivePlayer.getRect()` + `ScreenObstruction.cs:55-57`:
                    // C# truncates `position.Y`, `screenPosition.Y` and `gfxOffY`
                    // SEPARATELY (`(int)` casts) before `Inflate`/`Offset`, whereas
                    // `obstruction_rect_from_fb` truncates the recovered scaled Y once.
                    // Encode that exact integer world Y in the framebuffer Y so the
                    // helper's `as i32` lands on it (bias 0.5 toward zero absorbs the
                    // `1/zoom` round trip; `obstruction_rect_from_fb` subtracts the
                    // same rounded `translation_y`).
                    let screen_pos_y =
                        ui::bars::main_screen_position(*camera, screen)[1] as i32;
                    let translation_y =
                        (screen.y * 0.5 - screen.y * 0.5 / world_zoom).round_ties_even();
                    let player_rect = live_render_player(player.as_ref())
                        .or(player.as_ref())
                        .map(|p| {
                            let sx = (p.x - draw_cam.x) * world_zoom + screen.x * 0.5;
                            let target_y = ((p.y as i32) - screen_pos_y
                                + (p.gfx_off_y as i32))
                                as f32;
                            let bias = if target_y < 0.0 { -0.5 } else { 0.5 };
                            [
                                sx,
                                (target_y + bias - translation_y) * world_zoom,
                                // `getRect()` uses the live `Player.width/height`
                                // (`Player.cs:42518-42521`), which mounts shrink/grow.
                                p.width * world_zoom,
                                p.height * world_zoom,
                            ]
                        })
                        .unwrap_or([0.0, 0.0, 0.0, 0.0]);
                    crate::render::screen_fx::draw_obstruction(
                        renderer,
                        lookups,
                        screen,
                        player_rect,
                        scene_state.screen_obstruction,
                        world_zoom,
                    );
                    // `Main.cs:62340-62396`: the combat-text pass closes `DoDraw`,
                    // under the interface. Then `DrawInterface_14_EntityHealthBars`
                    // (`Main.cs:45810`) paints the ordinary mob bars.
                    // `Main.cs:62334`: the `!Main.hideUI` block — the combat
                    // text skips while F11 hides the interface.
                    draw_phase("combat_text");
                    // c1667 — these four world-anchored passes compute physical
                    // pixel coordinates from `screen`/`world_zoom` but queue into
                    // the `ui` range, which the renderer draws through
                    // `bind_ui_scaled` (`ui_scale_globals`: zoom = UIScale), i.e.
                    // scaled a second time when UIScale != 1. C# draws combat/popup
                    // text under `GameViewMatrix.ZoomMatrix` (`Main.cs:64045`,
                    // `:64104`/`:64113`) and layer-14 bars as
                    // `InterfaceScaleType.Game` (`:45948-45952`), with no UIScale
                    // factor. Compensate camera/zoom so the callee's physical
                    // pixel is `physical / S`; the ui transform restores it
                    // exactly (`(p - overlay_cam) * overlay_zoom + screen/2`,
                    // then `* S`). `screen` itself stays physical (the destroyer
                    // `screenWidth` check in `draw_npc_health_bars`).
                    let overlay_s = if ui_scale > 0.0 { ui_scale } else { 1.0 };
                    let overlay_zoom = world_zoom / overlay_s;
                    let overlay_cam =
                        draw_cam + screen * ((overlay_s - 1.0) / (2.0 * world_zoom));
                    // A07-0162: the `gravDir == -1` mirror must use the real
                    // `draw_cam`/`world_zoom` translation, not the overlay pair.
                    let grav_dir = player.as_ref().map_or(1.0, |p| p.grav_dir);
                    let grav_overlay_cam = if grav_dir == -1.0 {
                        overlay_grav_cam(overlay_cam, screen.y, world_zoom, overlay_zoom)
                    } else {
                        overlay_cam
                    };
                    // The `Main.UIScale`-logical pulse snapshot shared by the
                    // chat bubbles here and the `ui::draw_hud` call below.
                    if !self.hide_ui {
                        // A08-0347 — `Main.cs:64039-64047`: inside `if (!hideUI)`
                        // `DrawPlayerChatBubbles()` draws under `UIScaleMatrix`
                        // BEFORE the combat-text loop and
                        // `PopupText.DrawItemTextPopups` (`:64113`); its old
                        // site at the head of `ui::draw_hud` painted the
                        // overhead bubbles over both.
                        crate::ui::chat_overhead::draw(
                            renderer,
                            lookups,
                            player.as_ref(),
                            remote_players,
                            *camera,
                            *zoom / ui_scale.max(1e-6),
                            ui_screen,
                            ui_scale,
                            hud_pulse,
                            settings.glyph_style,
                        );
                        crate::combat_text::draw(
                            renderer,
                            lookups,
                            combat_texts,
                            grav_overlay_cam,
                            overlay_zoom,
                            screen,
                            // `Main.cs:64096`: the local player's `gravDir == -1f`
                            // mirrors the combat-text Y.
                            player.as_ref().map_or(1.0, |p| p.grav_dir),
                        );
                    }
                    // `Main.cs:62397-62402` — `PopupText.DrawItemTextPopups`
                    // closes the floating-text pair right after the combat
                    // text (W4-g57): the reforge reveal's rise/fade + the
                    // best-tier rainbow. Same `TargetScale` the update tick
                    // used (`PopupText.cs:88` + the `:62398-62400` guard).
                    // `Main.cs:62334`: the whole popup-text pair sits inside the
                    // `if (!Main.hideUI)` block, so F11 suppresses it.
                    if !self.hide_ui {
                        let ui_scale = settings.applied_ui_scale(screen.x, screen.y);
                        let mut target_scale = if world_zoom > 0.0 {
                            ui_scale / world_zoom
                        } else {
                            0.0
                        };
                        if target_scale == 0.0 {
                            target_scale = 1.0;
                        }
                        crate::popup_text::draw(
                            renderer,
                            lookups,
                            &self.popup_texts,
                            grav_overlay_cam,
                            overlay_zoom,
                            screen,
                            target_scale,
                            crate::popup_text::Env {
                                disco: self.disco,
                                master_color: self.master_color,
                                mouse_text_color: self.mouse_text_color,
                                global_time_wrapped_hourly: anim_time % 3600.0,
                                // A07-0027 / `PopupText.cs:966-969`: the local
                                // player's `gravDir == -1f` mirrors the popup Y
                                // (`Main.player[Main.myPlayer].gravDir`), same
                                // source as the combat text above (`:64096`).
                                grav_dir: player.as_ref().map_or(1.0, |p| p.grav_dir),
                            },
                        );
                    }
                    // A07-0168 / `Main.cs:45889-45893`, `:46960-46963`:
                    // `DrawInterface_20_MultiplayerPlayerNames`
                    // (`ActiveClosePlayersTeamOverlay.Draw()`) is the SECOND
                    // element of the interface layer list — before the layer-8
                    // hide stop, the layer-10 capture stop, the layer-12 fancy
                    // stop and the layers 13-16 (toasts / entity health bars /
                    // invasion / minimap). The port emits it here, after the
                    // combat/popup texts and before the house banners (layer 7)
                    // and the health-bar/invasion/minimap UI quads, instead of
                    // just before `ui::draw_hud` (where the plates painted OVER
                    // layers 13-16). Like everything in `DrawInterface` it is
                    // inside `!hideUI` (`Main.cs:64039` wraps the whole
                    // `DrawInterface` call), and the world pass already
                    // excludes `gameMenu` and the fullscreen map (`:64139`).
                    if !self.hide_ui && !crate::env::no_hud() {
                        crate::ui::chat_overhead::draw_close_players_overlay(
                            renderer,
                            lookups,
                            player_assets,
                            world,
                            remote_players,
                            player.as_ref(),
                            // `Main.myPlayer` (`NewMultiplayerClosePlayersOverlay.cs:108,126`):
                            // the spectating-local-player arm compares against it (A08-0302).
                            self.local_id,
                            match self.net {
                                crate::app::NetRole::Off => 0,
                                crate::app::NetRole::Client(_) => 1,
                                crate::app::NetRole::Host(_) => 2,
                            },
                            settings.team_nameplate_distance,
                            self.mouse_text_color,
                            *camera,
                            *zoom / ui_scale.max(1e-6),
                            ui_screen,
                        );
                    }
                    // `DrawInterface_7_TownNPCHouseBanners` (`Main.cs:45929-45933`
                    // layer; body `:47447-47459`; `DrawNPCHousesInWorld`
                    // `:41791-41915`): the world housing banners draw while
                    // `EquipPage == 1` (the housing tab). The hover boxes park on
                    // the App for the right-click kick-out (`Main.cs:41907-41911`,
                    // W4-g21 batch 4 host 53).
                    //
                    // c0139 — C# draws the combat/popup texts (`:64045-64113`)
                    // BEFORE `DrawInterface` (`:64143`), whose house-banner layer
                    // (`:45929-45933`) therefore paints OVER them. The port's fx
                    // range draws before the ui range (`sprite.rs:2460-2499`), so
                    // the banner quads are queued into fx and immediately moved
                    // into ui here — after the combat/popup-text pushes above and
                    // before the layer-13/14 interface passes below (layer 7 <
                    // 13/14 in the C# list).
                    // `Main.cs:45929-45934`: the banner layer (7) runs BEFORE the
                    // layer-8 `Hide UI Toggle`, whose `hideUI` branch only stops
                    // later layers; `DrawInterface_7_TownNPCHouseBanners`
                    // (`:47447-47455`) has no `hideUI` check (`EquipPage == 1`,
                    // plus the unported gamepad `NPCS_IconsDisplay` branch), so
                    // F11 does not hide the banners.
                    if self.equip_page == 1 {
                        let house_fx_start = renderer.fx.len();
                        let banners = crate::house_banners::draw_house_banners(
                            renderer,
                            lookups,
                            world,
                            npcs,
                            &self.town_rooms,
                            light,
                            &style,
                            anim_time,
                            draw_cam,
                            world_zoom,
                            screen,
                            // `Main.cs:41874-41881`: the local player's `gravDir == -1`.
                            player.as_ref().is_some_and(|p| p.grav_dir == -1.0),
                            // A07-0028: the layer is InterfaceScaleType.Game
                            // (no UIScaleMatrix); the quads ride the ui range
                            // (scaled by UIScale), so pre-divide them here.
                            ui_scale,
                        );
                        if renderer.fx.len() > house_fx_start {
                            let moved: Vec<_> =
                                renderer.fx.drain(house_fx_start..).collect();
                            renderer.ui.extend(moved);
                        }
                        self.house_banners = banners;
                    } else {
                        self.house_banners.clear();
                    }
                    // `DrawInterface_13_AchievementCompletePopups`
                    // (`:45943-45947` in this revision, body `:47376-47379`):
                    // the unlock toasts draw at layer 13 — AFTER the fancy UI
                    // (layer 12, whose `IngameFancyUI.Draw` returning false
                    // STOPS the layer loop, `:47386-47389`) and BEFORE the
                    // entity health bars (layer 14). The port's fullscreen
                    // fancy overlays are painted later in the frame, so the
                    // same `fancy_ui_open`/bestiary stop is applied here or the
                    // toasts would sit over them. The menu twin
                    // (`Main.cs:48457`) draws them over the legacy menu too;
                    // the port's popups only ever exist in-world (the drain
                    // runs on the world branch and `SaveAndQuit` clears the
                    // tracker, `WorldGen.cs:6714`). S1-E-26 wave A.
                    // a13-draw-06-3: this is the layer-13 slot, not the tail.
                    // c1674: layer 11 returns false while `ingameOptionsWindow`
                    // (`Main.cs:47393-47406`), stopping the layer walk before 13.
                    if !crate::env::no_hud()
                        && !self.hide_ui
                        && !fullscreen_map_open
                        && !self.bestiary_open
                        && !in_fancy_ui_stop
                        && !self.ingame_options.open
                    {
                        // The port has no gamepad input (`PlayerInput.UsingGamepad`
                        // is always false), so the anchor drop stays off.
                        if let Some(name) = ui::notifications::draw(
                            renderer,
                            lookups,
                            ui_screen,
                            &mut self.notifications,
                            ui_mouse,
                            self.mouse_text_color,
                            left_press,
                            ignore_mouse_interface,
                            false,
                        ) {
                            // `OnMouseOver` (`InGamePopups.cs:129`):
                            // `Main.mouseLeftRelease = false` — the toast
                            // click consumes the press edge.
                            self.capture_left_release = false;
                            // `OnMouseOver` → `IngameFancyUI.
                            // OpenAchievementsAndGoto` (`InGamePopups.cs:139`,
                            // `UI/IngameFancyUI.cs`): open the overlay and
                            // scroll the list to the row (`UIList.Goto`'s
                            // `ViewPosition = item.Top.Pixels`) — applied
                            // after the gpu block releases the field borrows.
                            popup_goto = Some(name);
                        }
                    }
                    draw_phase("entity_health_bars");
                    // Layer 14 (`Main.cs:44784-44788`) sits after the layer-8
                    // hide check. `DrawInterface_12_IngameFancyUI` returns false
                    // under `Main.inFancyUI` (`:47381-47391`), and the layer
                    // enumerator's `while (MoveNext() && Current.Draw())`
                    // (`:46094-46099`) then skips every later layer — 14 and 15
                    // included. The port's fancy states are `bestiary_open` plus
                    // the achievements/debug overlays (`fancy_ui_open`), so both
                    // stand the entity bars down (a13-draw-05-3). c1680/c1681:
                    // the fullscreen map never reaches DrawInterface
                    // (`Main.cs:63852`, `:64139-64153`), and layer 11 returns
                    // false while the in-game options window is open
                    // (`Main.cs:47393-47406`), so neither may show layer 14.
                    if !self.hide_ui
                        && !fullscreen_map_open
                        && !self.bestiary_open
                        && !in_fancy_ui_stop
                        && !self.ingame_options.open
                    {
                        crate::render::entities::draw_npc_health_bars(
                            renderer,
                            lookups,
                            npcs,
                            light,
                            &style,
                            anim_time,
                            grav_overlay_cam,
                            overlay_zoom,
                            screen,
                            crate::npc::npc_expert_mode(world),
                            player_center,
                            &*world,
                            destroyer_hb,
                            // `Main.cs:22342`: local player's `gravDir == -1f`.
                            grav_dir == -1.0,
                        );
                        // `Main.cs:47342-47358`: the layer-14 remote-player
                        // health bars (`c0138`).
                        draw_remote_player_health_bars(
                            renderer,
                            lookups,
                            remote_players,
                            light,
                            &style,
                            grav_overlay_cam,
                            overlay_zoom,
                            screen,
                            grav_dir == -1.0,
                        );
                    }
                    } else {
                        // B10: no world pass — drop the cached water mask
                        // rects so the WaterDistortion filter's water pass is
                        // the identity (the front screen draws no water).
                        scratch.water_rects.clear();
                        // The house banners are a world-pass layer: no stale
                        // hover boxes survive the `gameMenu` return.
                        self.house_banners.clear();
                        // A07-0023: a fullscreen-map frame skipped the world
                        // block, so drop the cached world key and rebuild the
                        // world range on the next normal frame (C# runs no
                        // world pass while `mapFullscreen`, `Main.cs:63852-63886`).
                        if fullscreen_map_frame {
                            *world_key = None;
                        }
                        // AUDIT-5 C0001: a front-screen frame ran
                        // `begin_frame()` (the world range is empty), so the
                        // cached key must go too — otherwise the first frame back
                        // in the world could take a key-equal reuse hit against
                        // an empty world range.
                        if is_front {
                            *world_key = None;
                        }
                    }

                    // The vanilla boss bar (`Main.BossBar` / the
                    // `BigProgressBarSystem` selection): the nearest active
                    // boss inside the screen rect inflated by 5000, validated
                    // by its per-boss bar (`BigProgressBarSystem.cs:180-227`).
                    // Every boss with a `BossHeadTextures` row reaches a bar,
                    // not just the two the old stand-in listed.
                    // B10: on a front screen `set_selected(None)` clears the
                    // parked selection (no world scene is drawn).
                    let boss_bar = if is_front {
                        None
                    } else {
                        // `Player.ZoneTower*` (`Player.cs:16818-16821`): the
                        // `SceneMetrics.CloseEnoughTo*Tower` probes stand in
                        // for the per-player flags the Lunar Pillar bars'
                        // `IsPlayerInCombatArea()` reads
                        // (`LunarPillarBigProgessBar.cs:28-31`, a12-s01-3).
                        let tower_zones = [
                            self.scene_metrics.close_enough_to_solar_tower(),
                            self.scene_metrics.close_enough_to_vortex_tower(),
                            self.scene_metrics.close_enough_to_nebula_tower(),
                            self.scene_metrics.close_enough_to_stardust_tower(),
                        ];
                        player.as_ref().and_then(|p| {
                        // c2382 — `Main.screenPosition` for the tracking rect is
                        // the UNSCALED `PlayerFocusedScreenPosition()` (`Main.cs:
                        // 63733`/`:64278-64281`, `Camera.UnscaledSize`), truncated,
                        // with no `/ zoom` — `ui::bars::main_screen_position`
                        // (`bars.rs:229-239`). The old `screen / (2 * zoom)` half
                        // mixed a zoom-shrunk top-left with the unzoomed size.
                        let screen_top_left = ui::bars::main_screen_position(*camera, screen);
                        // A08-0267 — `BigProgressBarSystem.Update` runs from
                        // `UpdateUIStates` under `PlayerInput.SetZoom_UI()`
                        // (`Main.cs:17313-17314`): `Main.screenWidth/Height`
                        // are `(int)(_originalScreen * 1f / Main.UIScale)`
                        // (`PlayerInput.cs:2537-2540`, `:2579-2586`) — the
                        // logical `ui_screen`, not the physical backbuffer.
                        let screen_size = [ui_screen.x, ui_screen.y];
                        let shield_max = crate::world_sim::npcs::tower_shield_max(world);
                        // `Main.getGoodWorld` — the FOR THE WORTHY seed.
                        let get_good_world = world
                            .seeds
                            .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
                        let env = ui::bars::BossBarEnv {
                        // `Main.expertMode` (`Main.cs:2899`): `Difficulty
                        // >= Expert (2)`, where `Difficulty` honours the
                        // Journey `_gameModeDifficultyOverride` first
                        // (`Main.cs:2905-2923`), and is bumped +1 by
                        // `getGoodWorld` (`:2721-2723`). c1683/c1684.
                            expert: boss_expert,
                            get_good_world,
                            tower_shields: [
                                (world.tower_shield_solar, shield_max),
                                (world.tower_shield_vortex, shield_max),
                                (world.tower_shield_nebula, shield_max),
                                (world.tower_shield_stardust, shield_max),
                            ],
                            tower_zones,
                        };
                        // A08-0088 — `Player.OnHit` (`Player.cs:6914-6917`)
                        // calls `BigBossProgressBar.TryTracking(victim.whoAmI)`
                        // on every local-player hit. Replay the queued hits in
                        // order (`BigProgressBarSystem.cs:121-149`): a valid
                        // target replaces the latch immediately even outside
                        // the 5000-px rect / nearer boss; a refused one leaves
                        // the previous latch untouched.
                        for uid in ui::bars::take_track_requests() {
                            if let Some(i) = npcs.iter().position(|n| n.uid != 0 && n.uid == uid) {
                                if let Some((latch, _)) = ui::bars::try_tracking(
                                    npcs,
                                    i,
                                    screen_top_left,
                                    screen_size,
                                    &env,
                                ) {
                                    tracked_boss.set(Some(latch));
                                }
                            }
                        }
                        // a13-draw-05-2 + F497 c2383 + c1685 + A08-0089 — `BigProgressBarSystem.
                        // Update` (`BigProgressBarSystem.cs:82-92`): only
                        // re-scan while the latch is empty; otherwise
                        // re-validate the latched target through the latched
                        // `_currentBar` class. A vanished aimed uid counts as
                        // the C# inactive aimed NPC, so the class's
                        // `TryFindingAnother*Piece` redirect still runs
                        // (`ui::bars::bar_for_latch`); only a refusal clears
                        // the latch and re-scans on the next tick.
                        if let Some(latch) = tracked_boss.get().filter(|l| l.uid() != 0) {
                            return ui::bars::bar_for_latch(
                                npcs,
                                &latch,
                                screen_top_left,
                                screen_size,
                                &env,
                            )
                            .map(|(next, bar)| (bar, (next.uid() != 0).then_some(next)));
                        }
                        let hit = ui::bars::select_boss_latch(
                            npcs,
                            p.center(),
                            screen_top_left,
                            screen_size,
                            &env,
                        );
                        hit.map(|(latch, bar)| (bar, (latch.uid() != 0).then_some(latch)))
                    })
                    };
                    let (boss_bar, next_track) = match boss_bar {
                        Some((bar, track)) => (Some(bar), track),
                        None => (None, None),
                    };
                    tracked_boss.set(next_track);
                    // The `ui::draw_hud` seam only carries `(hp, max_hp)`; the
                    // head index / shield pair ride the parked selection.
                    ui::bars::set_selected(boss_bar);
                    let boss = boss_bar.map(|bar| (bar.life_current, bar.life_max));
                    // `Main.cs:62147-62181`: while the fullscreen map is open `Main.Draw`
                    // returns early after `DrawMap`, before `DrawInterface` (`62432`), so
                    // the HUD (hotbar, life, inventory) is not drawn over the map.
                    let fullscreen_map = settings.map_enabled && map.as_ref().is_some_and(|m| m.open);
                    // `DrawInterface_16_MapOrMinimap` (`Main.cs:44794-44798`) sits
                    // AFTER the F11 hide toggle in the layer list, so `hideUI`
                    // stands the minimap down too (W4-g21 batch 2).
                    let hide_ui = self.hide_ui;
                    // `DrawInterface_15_InvasionProgressBars` (`Main.cs:44789-44793`):
                    // invasion then the big boss bar, BEFORE the Map/Minimap layer
                    // 16 and the HUD's layer 25/27/30. The layer-8 hide check
                    // (`:44730-44788`) stops both when F11 hides the interface, and
                    // the fullscreen map never reaches DrawInterface. Layer 15 also
                    // sits after the layer-12 `inFancyUI` stop, so the bestiary and
                    // the achievement/debug overlays suppress it (a13-draw-05-3).
                    // K10-10/K10-11; `c0140`: `DrawInterface_11_IngameOptionsMenu`
                    // (`Main.cs:47393-47406`) returns false while
                    // `ingameOptionsWindow`, stopping the layer loop before 15.
                    if !hide_ui
                        && !fullscreen_map
                        && !self.bestiary_open
                        && !in_fancy_ui_stop
                        && !self.ingame_options.open
                    {
                        // `Main.cs:47030-47034` (`DrawInterface_15_
                        // InvasionProgressBars`): `DrawInvasionProgress()`
                        // FIRST, then `BigBossProgressBar.Draw` — the two
                        // rectangles overlap below ~960 px logical width.
                        ui::draw_invasion_progress(
                            renderer,
                            lookups,
                            ui_screen,
                            self.invasion_progress,
                            self.invasion_progress_max,
                            self.invasion_progress_icon,
                            self.invasion_progress_wave,
                            self.invasion_progress_alpha,
                        );
                        if let Some((hp, max_hp)) = boss {
                            if ui::bars::HEALTH_BAR_DRAW_SETTINGS != 0 {
                                ui::bars::draw_fancy_bar(
                                    renderer,
                                    lookups,
                                    ui_screen,
                                    hp,
                                    max_hp,
                                    settings.boss_bar_text,
                                );
                            }
                        }
                    }
                    // The minimap branch draws **before** the HUD: the vanilla
                    // interface passes are ordered 16 (map/minimap,
                    // `Main.cs:44796`) < 25/27/30 (resources/inventory/hotbar,
                    // `:44831/:44841/:44861`), so the hearts and the open inventory
                    // paint over the frame. `Main.DrawMap`'s `mapStyle == 1`
                    // branch (`Main.cs:55503-55547`): the three vanilla passes in
                    // draw order — the `DrawTo` black backdrop (`:55546`, via
                    // `map_back` so it lands under the tiles), the tile pass
                    // (`MapRenderer.DrawMap`, `:57127`) and the frame foreground
                    // batch (`:55768-55769`). `mapStyle == 2` (the overlay)
                    // draws its tile pass + layer walk below (D18's draw arm,
                    // `Main.cs:57069-57086`/`:57127`/`:57135-57159`).
                    let view_center = [camera.x / TILE_PX, camera.y / TILE_PX];
                    // `Main.MapScale` (`Main.cs:67297`, clamp `Main.cs:4494`): the
                    // minimap anchor and the whole panel's render scale, through the
                    // `Matrix.CreateScale(Main.MapScale)` batch transform
                    // (`Main.cs:55309-55329`). The full map keeps
                    // `Main.mapFullscreenScale` (`Main.cs:55390`, default 4f
                    // `:66756`) and the zoom axis `Main.mapMinimapScale` is a
                    // separate multiplier (`Main.cs:55515-55522`).
                    let map_scale = settings.map_scale;
                    if settings.map_enabled
                        && menu.is_none()
                        // A07-0003: the in-world keyboard keeps the HUD layers
                        // (`IngameFancyUI.Draw` returns true, `Main.cs:47386-47390`
                        // -> layer 16 `DrawInterface_16_MapOrMinimap`).
                        && (front.is_none() || in_world_keyboard)
                        && !crate::env::no_hud()
                        && !fullscreen_map
                        && !hide_ui
                        // `Main.hideUI` stops the layer loop before layer 16
                        // (Map/Minimap, `Main.cs:44794-44798`).
                        && !self.hide_ui
                        // `Main.inFancyUI` (`IngameFancyUI.cs:64-72`): the
                        // bestiary state covers the interface — the minimap HUD
                        // does not draw under it. c1676: layer 12 returns false
                        // under `inFancyUI` (`Main.cs:47381-47391`), stopping
                        // the walk before layer 16 (`fancy_ui_open` included).
                        // Not gated on the Ingame Options window: C# layer 11
                        // draws DrawInterface_16_MapOrMinimap itself
                        // (`Main.cs:47397`).
                        && !self.bestiary_open
                        && !in_fancy_ui_stop
                        && self.map_style == 1
                    {
                        // K10-6: the minimap is interface layer 16 under
                        // `Main.UIScaleMatrix`; lay it out on the logical grid
                        // and read the logical pointer. The renderer scales its
                        // `ui`/`map`/`map_back` ranges by the same factor.
                        let screen = ui_screen;
                        if let Some(m) = map.as_mut().filter(|m| m.map_ready) {
                            // `Main.DrawMap`'s second gate (`Main.cs:55283`):
                            // `!Main.mapEnabled || !Main.mapReady` — no map
                            // pixels until the first `DrawToMap` completes
                            // (`MapRenderer.cs:196`).
                            // `Main.cs:57031-57046`: the drawn frame clamps the
                            // stored minimap scale/alpha and writes them back
                            // (`if (mapMinimapScale < 0.2) = 0.2; if (> 3) = 3;`
                            // and 0.01..1) — the tick keys leave them raw.
                            m.clamp_minimap_axis();
                            let pos = ui::minimap::draw_to_position(ui::minimap::minimap_origin_raw(
                                screen, map_scale,
                            ));
                            // `Main.mapMinimapAlpha` (`Main.cs:66753` seed 1;
                            // the MapAlphaUp/Down keys step it — W4-f46 dup
                            // fold of g53 `a9774d2a`/e18 `249a0c1b`).
                            // `Main.mapMinimapAlpha` (`Main.cs:66753`, the
                            // MapAlphaUp/Down keys step it — W4-g53).
                            ui::minimap::draw_background(renderer, lookups, pos, m.minimap_alpha, map_scale);
                            m.draw_minimap(renderer, world, screen, view_center, map_scale);
                            // `Main.cs:55703` + the `MapIcons.Draw` site
                            // (`:57223`): the layer walk gets the folded
                            // `mapPosition` / `mapOffset` / `MapScale` frame
                            // and the fixed 240x240 panel clip
                            // (`new Rectangle(miniMapX, miniMapY, miniMapWidth,
                            // miniMapHeight)`), NOT the world-clamped tile quad
                            // (`c1693`). `minimap_icon_frame` below computes
                            // the frame + `mm_panel`.
                            let num46 = ((m.minimap_scale * 0.25 * 2.0 + 1.0) / 3.0).min(1.0);
                            // `Main.cs:55537-55544` (`num12/num13`, `num10/num11`)
                            // + `:55703` folded with `Main.MapScale`
                            // (`:55309-55329`): the icon frame shared by the
                            // layer walk, revenge/misc markers and the panel
                            // clip (`c0142`).
                            let mm_origin_raw =
                                ui::minimap::minimap_origin_raw(screen, map_scale);
                            let (misc_top_left, misc_offset, misc_scale, mm_panel) =
                                minimap_icon_frame(
                                    view_center,
                                    m.minimap_scale,
                                    map_scale,
                                    mm_origin_raw,
                                );
                            // c6515/c6516: the C# misc/revenge passes floor, clip and
                            // hover in the RAW transform space (`Main.cs:58079`/`:58103`/
                            // `:58127`, `CoinLossRevengeSystem.cs:271-273`/`:289`) and
                            // only the `Matrix.CreateScale(MapScale)` batch scales the
                            // floored result (`Main.cs:56833-56836`, `:57228`).
                            let mm_raw_scale = m.minimap_scale.clamp(0.2, 3.0);
                            let mm_raw_sub = [
                                -(view_center[0] - view_center[0].floor()) * mm_raw_scale,
                                -(view_center[1] - view_center[1].floor()) * mm_raw_scale,
                            ];
                            let mm_raw_offset = [
                                mm_origin_raw[0] + mm_raw_sub[0],
                                mm_origin_raw[1] + mm_raw_sub[1],
                            ];
                            let mm_raw_panel =
                                [mm_origin_raw[0], mm_origin_raw[1], 240.0, 240.0];
                            let digtoise = crate::map_layers::digtoise_marker(
                                player.as_ref(),
                                projectiles,
                                self.local_id as u8,
                            );
                            let near_pylon = player.as_ref().is_some_and(|p| {
                                tr_core::pylons::is_player_near_a_pylon(
                                    world,
                                    (p.x, p.y),
                                    p.width,
                                    p.height,
                                )
                            });
                            let (layer_hover, layer_click, _) = crate::map_layers::map_layers_draw(
                                renderer,
                                lookups,
                                &crate::map_layers::MapIconInputs {
                                    world,
                                    player: player.as_ref(),
                                    item_drops: items,
                                    digtoise,
                                    pings: crate::map_layers::map_pings(m),
                                    pylons: &map_layer_pylons,
                                    near_pylon,
                                    map: Some(&*m),
                                    team_based_spawns,
                                    mouse: ui_mouse,
                                    map_fullscreen: false,
                                    pylon_tile: m.pylon_tile,
                                    screen,
                                    left_press: self.map_left_press,
                                },
                                misc_top_left,
                                misc_offset,
                                Some(mm_panel),
                                misc_scale,
                                num46 * map_scale,
                                m.minimap_alpha, // `b` (`Main.cs:55532` → `:55703`)
                            );
                            // `TeleportPylonsMapLayer.cs:91-110` runs on the
                            // minimap `MapIcons.Draw` site too (`Main.cs:57223`,
                            // `mapFullscreen == false` -> `context.Draw` ->
                            // `onScreen = true` -> `Teleport`): drain the click
                            // in `handle_pylon_map_click` (`c0141`).
                            pylon_click = pylon_click.or(layer_click);
                            // `Main.cs:55705-55706`: the revenge markers +
                            // the misc icons (return portals / golf ball),
                            // between the icon layers and the NPC heads, on the
                            // same folded frame hoisted above.
                            let revenge_hover = crate::map_player_icons::draw_revenge_map_icons(
                                renderer,
                                lookups,
                                &self.revenge_markers,
                                misc_top_left,
                                mm_raw_offset,
                                Some(mm_raw_panel),
                                mm_raw_scale,
                                num46,
                                ui_mouse,
                                map_scale,
                            );
                            let golf_ball = self.golf_state.last_hit_golf_ball().and_then(|stored| {
                                let live = projectiles.slots().get(stored.who_am_i).map(|q| {
                                    let (cx, cy) = q.center();
                                    tr_core::golf_state::GolfBall {
                                        who_am_i: stored.who_am_i,
                                        kind: q.kind as i32,
                                        owner: q.owner as i32,
                                        active: q.active,
                                        position: q.pos,
                                        center: glam::Vec2::new(cx, cy),
                                        ai1: q.ai[1],
                                        local_ai1: q.local_ai[1],
                                    }
                                });
                                self.golf_state
                                    .last_hit_ball_for_draw(live.as_ref(), self.local_id as i32)
                            });
                            let misc_hover = crate::map_player_icons::draw_misc_map_icons(
                                renderer,
                                lookups,
                                &crate::map_player_icons::MiscIconInputs {
                                    player: player.as_ref(),
                                    golf_ball,
                                    mouse: ui_mouse,
                                },
                                misc_top_left,
                                mm_raw_offset,
                                Some(mm_raw_panel),
                                mm_raw_scale,
                                num46,
                                map_scale,
                            );
                            // `Main.cs:55709`: `DrawNPCMapIcons2` — the
                            // minimap's boss/town head pass, between the
                            // icon layers and the player heads. The C#
                            // runs it in the `MapScale` batch transform
                            // (`transformMatrix2`, `:55708`), so the panel
                            // origin / left / top / sub-offsets ride the
                            // raw transform space and the clip is the raw
                            // 240x240 rect; the port folds the transform
                            // into the positions (the `minimap_origin_raw`
                            // convention). The hover text rides the same
                            // `ref text` chain — the layers' write wins
                            // over the heads' (`:55703` runs first).
                            let mm_origin = ui::minimap::minimap_origin_raw(screen, map_scale);
                            let mm_scale = m.minimap_scale;
                            let win = 240.0 / mm_scale.clamp(0.2, 3.0);
                            let left = view_center[0].floor() - win * 0.5;
                            let top = view_center[1].floor() - win * 0.5;
                            let sub = [
                                -(view_center[0] - view_center[0].floor()) * mm_scale,
                                -(view_center[1] - view_center[1].floor()) * mm_scale,
                            ];
                            let head_hover = crate::map_npc_icons::draw_npc_map_icons_minimap(
                                renderer,
                                lookups,
                                npcs,
                                [mm_origin[0] * map_scale, mm_origin[1] * map_scale],
                                &crate::map_npc_icons::NpcIconView {
                                    map_position: [left, top],
                                    sub_offset: [sub[0] * map_scale, sub[1] * map_scale],
                                    minimap_rect: Some(ui::minimap::scale_rect(
                                        [mm_origin[0], mm_origin[1], 240.0, 240.0],
                                        map_scale,
                                    )),
                                    map_scale: mm_scale * map_scale,
                                    // The head draws at `num46` inside the
                                    // `MapScale` transform — the screen-space
                                    // size/hover rect is `num46 * MapScale`
                                    // (the C# compares in transform space
                                    // against the `num16`-divided mouse,
                                    // `Main.cs:55512-55513`).
                                    head_scale: num46 * map_scale,
                                    // `b/255` (`Main.cs:55709` → the live
                                    // minimap alpha, D17 — research/140 §8.3).
                                    alpha: m.minimap_alpha,
                                    mouse: ui_mouse,
                                    global_time: anim_time % 3600.0,
                                },
                            );
                            // `Main.cs:55712-55766`: the 255-player head loop
                            // — the local head plus the remote peers' pins,
                            // then the death markers. The C# runs it in the
                            // `MapScale` transform with the `num16`-divided
                            // mouse; the port folds the transform into the
                            // positions/sizes and compares the screen mouse
                            // against the scaled rects (the same convention
                            // as the NPC head pass above).
                            let net_mode = match self.net {
                                crate::app::NetRole::Host(_) => 2,
                                crate::app::NetRole::Client(_) => 1,
                                crate::app::NetRole::Off => 0,
                            };
                            let local_team = player.as_ref().map_or(0, |p| p.team);
                            let local_hostile = player.as_ref().is_some_and(|p| p.hostile);
                            let mm_hs = num46 * map_scale;
                            let mut pin_hover: Option<String> = None;
                            let mut death_hover: Option<String> = None;
                            let mut death_hovered = false;
                            // `Main.cs:57232-57288`: one ascending slot walk
                            // (0..254) — the local player (`Main.myPlayer`)
                            // and the peers interleaved by slot id, the highest
                            // overlapping slot winning the hover. The port's
                            // `remote_players` is a std HashMap (randomized
                            // iteration order), so the slots are collected and
                            // sorted (`c1697`/`c1699`-`c1702`).
                            let local_slot = self.local_id;
                            let mut slots: Vec<(u32, bool)> =
                                Vec::with_capacity(remote_players.len() + 1);
                            if player.is_some() {
                                slots.push((local_slot, true));
                            }
                            for &id in remote_players.keys() {
                                if id != local_slot || player.is_none() {
                                    slots.push((id, false));
                                }
                            }
                            slots.sort_unstable_by_key(|&(slot, _)| slot);
                            for (slot, is_local) in slots {
                                if is_local {
                                    let Some(p) = player.as_ref() else {
                                        continue;
                                    };
                                    let center = [
                                        p.x + p.width * 0.5,
                                        p.y + p.gfx_off_y + p.height * 0.5,
                                    ];
                                    let pin_raw = crate::map_player_icons::minimap_pin_pos(
                                        center,
                                        [left, top],
                                        mm_origin,
                                        sub,
                                        mm_scale,
                                    );
                                    let pin = minimap_scaled_pos(pin_raw, map_scale);
                                    if !p.dead
                                        && crate::map_player_icons::minimap_head_gate(pin, mm_panel)
                                    {
                                        let border = crate::map_player_icons::player_head_borders_color(
                                            p.dead, p.team, p.hostile, true, local_team, net_mode,
                                        );
                                        // `b/255` (`Main.cs:55729`, D17).
                                        draw_player_map_icon(renderer, player_assets, p, pin, mm_hs, border, m.minimap_alpha);
                                        // `Main.cs:57251-57261`: the hover name
                                        // is peers only (`j != myPlayer`).
                                    }
                                    if p.show_last_death {
                                        if let Some(d) = p.last_death_position {
                                            let dp_raw = crate::map_player_icons::death_marker_pos(
                                                [d.0, d.1],
                                                [left, top],
                                                mm_origin,
                                                mm_scale,
                                                [-sub[0], -sub[1]],
                                            );
                                            let dp = minimap_scaled_pos(dp_raw, map_scale);
                                            // `:55746-55751`: the minimap death
                                            // position adds `num10/num11` (the
                                            // sub-offset) — the inset pair is
                                            // the negated sub, not 10*scale.
                                            if crate::map_player_icons::minimap_death_gate(dp, mm_panel) {
                                                // `Main.cs:57274-57276`: the marker
                                                // draws regardless of hover.
                                                crate::map_player_icons::draw_death_marker(
                                                    // `White * b/255` (`:57276`, D17).
                                                    renderer, lookups, dp, mm_hs, m.minimap_alpha, ui_mouse,
                                                    // `:57279-57280`: the minimap
                                                    // inline copy's extra -4/-4
                                                    // hover shift (W4-f29 F5).
                                                    true,
                                                );
                                                // `Main.cs:57277-57286`: the minimap
                                                // death hover box is raw (`num49/num50`
                                                // + (4,2) - 14*num48 - 4), compared with
                                                // the raw-truncated mouse (`:57028-57029`);
                                                // evaluate both in raw space (c1705/c1706).
                                                let hr = crate::map_player_icons::death_hover_rect(
                                                    dp_raw, num46, true,
                                                );
                                                let raw_mouse = Vec2::new(
                                                    ((ui_mouse.x * (1.0 / map_scale)) as i32) as f32,
                                                    ((ui_mouse.y * (1.0 / map_scale)) as i32) as f32,
                                                );
                                                if crate::map_player_icons::hover_inclusive(hr, raw_mouse) {
                                                    death_hovered = true;
                                                    if let Some(t) = p.last_death_time {
                                                        death_hover = Some(
                                                            crate::map_player_icons::death_hover_text(
                                                                &self.player_name, t,
                                                            ),
                                                        );
                                                    }
                                                }
                                            }
                                        }
                                    }
                                } else {
                                    // The remote peers (`Main.player[j]`, j !=
                                    // myPlayer): the snapshot players. Hover = the name.
                                    let Some(rp) = remote_players.get(&slot) else {
                                        continue;
                                    };
                                    // `Main.cs:57234-57237`: `DrawPlayerMapIcon_CanBeSeen(j)`
                                    // with the peer's own hostile/team state (`c0144`).
                                    if !crate::map_player_icons::player_map_icon_can_be_seen(
                                        false, rp.hostile, rp.team, local_hostile, local_team,
                                        rp.has_live_buff(10), rp.item_animation,
                                    ) {
                                        continue;
                                    }
                                    let pp = crate::map_player_icons::remote_pin_player(world, rp);
                                    let center = [
                                        pp.x + pp.width * 0.5,
                                        pp.y + pp.gfx_off_y + pp.height * 0.5,
                                    ];
                                    let pin_raw = crate::map_player_icons::minimap_pin_pos(
                                        center,
                                        [left, top],
                                        mm_origin,
                                        sub,
                                        mm_scale,
                                    );
                                    let pin = minimap_scaled_pos(pin_raw, map_scale);
                                    // `Main.cs:57247`: `!dead` gates only the
                                    // HEAD; the `showLastDeath` marker below
                                    // still draws for a dead peer
                                    // (`c1695`/`c1696`/`c1698`).
                                    if !rp.dead
                                        && crate::map_player_icons::minimap_head_gate(pin, mm_panel)
                                    {
                                        let border = crate::map_player_icons::player_head_borders_color(
                                            rp.dead, rp.team, rp.hostile, false, local_team, net_mode,
                                        );
                                        // `b/255` (`Main.cs:55729`, D17).
                                        draw_player_map_icon(renderer, player_assets, &pp, pin, mm_hs, border, m.minimap_alpha);
                                        // `:55730-55740` / `Main.cs:57253-57257`: the peer hover
                                        // rect is built in the RAW transform space (`num49 + 4f
                                        // - 14f*num48`, constants unscaled) and compared against
                                        // the mouse already divided by `MapScale` and truncated
                                        // (`Main.cs:57028-57029`); evaluate both in raw space
                                        // (c1704).
                                        let hr = crate::map_player_icons::head_hover_rect(pin_raw, num46);
                                        let raw_mouse = Vec2::new(
                                            ((ui_mouse.x * (1.0 / map_scale)) as i32) as f32,
                                            ((ui_mouse.y * (1.0 / map_scale)) as i32) as f32,
                                        );
                                        if crate::map_player_icons::hover_inclusive(hr, raw_mouse) {
                                            pin_hover = Some(rp.name.clone());
                                        }
                                    }
                                    // `Main.cs:57263-57287`: the peer's own
                                    // `showLastDeath` marker + death hover,
                                    // outside the `!dead` head gate
                                    // (`c1695`/`c1696`/`c1698`/`c1703`).
                                    if rp.show_last_death {
                                        if let Some(d) = rp.last_death_position {
                                            let dp_raw = crate::map_player_icons::death_marker_pos(
                                                [d.0, d.1],
                                                [left, top],
                                                mm_origin,
                                                mm_scale,
                                                [-sub[0], -sub[1]],
                                            );
                                            let dp = minimap_scaled_pos(dp_raw, map_scale);
                                            if crate::map_player_icons::minimap_death_gate(dp, mm_panel) {
                                                // `Main.cs:57274-57279`: the marker
                                                // draws regardless of hover.
                                                crate::map_player_icons::draw_death_marker(
                                                    renderer, lookups, dp, mm_hs, m.minimap_alpha, ui_mouse,
                                                    true,
                                                );
                                                let hr = crate::map_player_icons::death_hover_rect(
                                                    dp_raw, num46, true,
                                                );
                                                let raw_mouse = Vec2::new(
                                                    ((ui_mouse.x * (1.0 / map_scale)) as i32) as f32,
                                                    ((ui_mouse.y * (1.0 / map_scale)) as i32) as f32,
                                                );
                                                if crate::map_player_icons::hover_inclusive(hr, raw_mouse) {
                                                    death_hovered = true;
                                                    if let Some(t) = rp.last_death_time {
                                                        death_hover = Some(
                                                            crate::map_player_icons::death_hover_text(
                                                                &rp.name, t,
                                                            ),
                                                        );
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            // The hover highlight is `MinimapFrame.Update`'s
                            // `buttonUnderMouse.IsHighlighted`
                            // (`MinimapFrame.cs:163`), resolved per frame in
                            // `handle_minimap_clicks` — like the source, where
                            // `DrawTo` runs `Update` before the foreground batch
                            // (`MinimapFrameManager.cs:45`, `Main.cs:55769`).
                            // a13-draw-05-4: `DrawMap` paints the frame
                            // foreground FIRST (`Main.cs:57290-57291`
                            // `MinimapFrameManagerInstance.DrawForeground`) and
                            // only then resolves/draws the hover label; the
                            // port had it the other way round.
                            let s = ui::minimap::style_index(&settings.minimap_frame);
                            ui::minimap::draw_foreground(
                                renderer,
                                lookups,
                                s,
                                pos,
                                self.minimap_hover,
                                map_scale,
                            );
                            // The hover precedence is the C#'s `ref text`
                            // write order: layers (`:55703`) → revenge/misc
                            // (`:55705-55706`) → NPC heads (`:55709`) →
                            // peer names (`:55738`) → the death duration
                            // (`Main.cs:57294-57298`, num19 wins over the
                            // revenge UseMouseOver). When no death marker is
                            // hovered, `revengeMarker?.UseMouseOver(...)` runs
                            // (`:57301`) and its first statement clears
                            // `mouseTextString = ""` (`CoinLossRevengeSystem.cs:292-294`),
                            // wiping every label set above (c1707-c1709; same
                            // clearing as the style-2 `ov_text` arm).
                            let mm_text = if !death_hovered && revenge_hover.is_some() {
                                None
                            } else {
                                death_hover
                                    .or(pin_hover)
                                    .or(head_hover)
                                    .or(misc_hover)
                                    .or(layer_hover)
                            };
                            // `Main.cs:57578-57580`: `if (text != "")
                            // MouseText(text, 0, 0);` -> `MouseTextInner`
                            // (`Main.cs:20482-20610`): mouse + 14 (+6
                            // ThickMouse, +34 held item, 40-px clamp,
                            // `mouseTextColor` tint, scale 1, four-way
                            // shadow) — the same draw_mouse_text helper as
                            // the style-2 arm below (A07-0030).
                            if let Some(t) = mm_text {
                                crate::ui::tooltip::draw_mouse_text(
                                    renderer,
                                    lookups,
                                    ui_mouse,
                                    &t,
                                    ui_screen,
                                    ui::UiPulse {
                                        text: self.mouse_text_color as f32 / 255.0,
                                        thick_mouse: ui::cursor::is_thick_mouse(
                                            settings.mouse_border_color,
                                        ),
                                        holding_item: !self.mouse_item.is_air(),
                                        ..ui::UiPulse::default()
                                    },
                                );
                            }
                            // `Main.cs:57301`: no death hover (`num19 == -1`)
                            // → `revengeMarker?.UseMouseOver(spriteBatch, ref
                            // text)` with the default `drawScale = 1f`
                            // (`CoinLossRevengeSystem.cs:292-297`). The minimap
                            // branch already divided `mouseX/Y` by `MapScale`
                            // (`Main.cs:57028-57029`, `num16 = 1f / MapScale` at
                            // `:56815-56816`), so the money row sits at
                            // `ui_mouse / map_scale - 24` under `UIScaleMatrix`
                            // (`:57293`); `num46` is the marker icon scale and
                            // never enters `UseMouseOver` (c0145, F010-c0743).
                            if !death_hovered {
                                if let Some(i) = revenge_hover {
                                    crate::map_player_icons::draw_revenge_mouse_over(
                                        renderer,
                                        lookups,
                                        self.revenge_markers[i].coins_value,
                                        ui_mouse,
                                        map_scale,
                                        1.0,
                                    );
                                }
                            }
                        }
                    }
                    // A07-0165 / `Main.cs:57578-57580`, `:46103`, `:46185-46198`:
                    // `DrawMap`'s `MouseText(text, 0, 0)` only fills the pending
                    // cache; the label paints in `DrawPendingMouseText` at the
                    // very end of the interface pass (after the HUD layers) and
                    // `DrawInterface_36_Cursor` re-runs after it. Hold the
                    // style-2 hover label until that tail.
                    let mut overlay_hover_text: Option<String> = None;
                    // `Main.cs:63934-63950`: the style-2 overlay's call site
                    // is the in-world draw, right after `DoDraw_WallsTilesNPCs`
                    // (`:63934`) and BEFORE `DrawProjectiles` (`:63956`) and the
                    // rest of the fx passes — NOT interface pass 16. The gate
                    // is only `!mapFullscreen && mapStyle == 2` plus `DrawMap`'s
                    // own `mapEnabled && mapReady` head (`:56783`). The port's
                    // map batches sit under the UI batch, so the overlay
                    // draws under the HUD/bestiary like the source; the
                    // menu/front/no_hud gates mirror the minimap branch
                    // (the in-world path does not run on the front screens).
                    // c1710: the style-2 overlay batch (map quad + overlay
                    // icons) is routed by `set_overlay_target` into the
                    // renderer's `overlay_map`/`overlay_ui` ranges, which are
                    // drawn between `world` and `fx` (`Main.cs:63940` before
                    // `DrawProjectiles` :63956 etc.).
                    if settings.map_enabled
                        && menu.is_none()
                        // A07-0003: `Main.cs:63936-63940` gates the style-2
                        // overlay only on `!mapFullscreen && mapStyle == 2`, not
                        // on the in-world `Main.InGameUI` keyboard.
                        && (front.is_none() || in_world_keyboard)
                        && !crate::env::no_hud()
                        && !fullscreen_map
                        && self.map_style == 2
                    {
                        if let Some(m) = map.as_ref().filter(|m| m.map_ready) {
                            renderer.set_overlay_target(true);
                            // `Main.cs:57069-57086` + `:57127`: the clamps ran
                            // in the prepare block above; the tile pass tints
                            // `(byte)(255*mapOverlayAlpha)` (`:57086`).
                            let (overlay_offset, num5, alpha) =
                                m.draw_overlay(renderer, world, screen, view_center, ui_scale);
                            // `Main.cs:57137-57142`: `num37` is computed from
                            // the PHYSICAL `mapOverlayScale` then `*= UIScale`.
                            // In this logical/scaled batch the `*S` is the
                            // renderer's, so the base uses `m.overlay_scale`
                            // (review confirm P3: `num5` is already `/S`).
                            let num37 = map::overlay_icon_scale(m.overlay_scale);
                            let digtoise = crate::map_layers::digtoise_marker(
                                player.as_ref(),
                                projectiles,
                                self.local_id as u8,
                            );
                            let near_pylon = player.as_ref().is_some_and(|p| {
                                tr_core::pylons::is_player_near_a_pylon(
                                    world,
                                    (p.x, p.y),
                                    p.width,
                                    p.height,
                                )
                            });
                            // The third `MapIconInputs` site gains the f29
                            // tip's 4 fields (research/140 §8.5/§11.1):
                            // `map_fullscreen: false` + `pylon_tile: (-1,-1)`
                            // (no network lines — `TeleportPylonsMapLayer.cs:45`
                            // gates fullscreen); the click block (`:91-110`)
                            // still runs on every `MapIcons.Draw` site
                            // (`Main.cs:57143`, `mapStyle == 2`), so the press
                            // is wired and the returned `PylonClick` drained
                            // into `handle_pylon_map_click` (`c0141`).
                            let (layer_hover, layer_click, _) = crate::map_layers::map_layers_draw(
                                renderer,
                                lookups,
                                &crate::map_layers::MapIconInputs {
                                    world,
                                    player: player.as_ref(),
                                    item_drops: items,
                                    digtoise,
                                    pings: crate::map_layers::map_pings(m),
                                    pylons: &map_layer_pylons,
                                    near_pylon,
                                    map: Some(m),
                                    team_based_spawns,
                                    mouse: ui_mouse,
                                    map_fullscreen: false,
                                    pylon_tile: (-1, -1),
                                    screen: ui_screen,
                                    left_press: self.map_left_press,
                                },
                                [0.0, 0.0],
                                overlay_offset,
                                None,
                                num5,
                                num37,
                                alpha,
                            );
                            pylon_click = pylon_click.or(layer_click);
                            // `Main.cs:57144-57145`: the revenge markers +
                            // the misc icons at the overlay transform —
                            // `Vector2.Zero` / `(num - 10*num5, num2 -
                            // 10*num5)` (the inset-free origin draw_overlay
                            // returned), no clip. Like the fullscreen pair
                            // these take NO `b` in C#.
                            let ov_revenge_hover = crate::map_player_icons::draw_revenge_map_icons(
                                renderer,
                                lookups,
                                &self.revenge_markers,
                                [0.0, 0.0],
                                overlay_offset,
                                None,
                                num5,
                                num37,
                                ui_mouse,
                                1.0,
                            );
                            let ov_golf_ball = self.golf_state.last_hit_golf_ball().and_then(|stored| {
                                let live = projectiles.slots().get(stored.who_am_i).map(|q| {
                                    let (cx, cy) = q.center();
                                    tr_core::golf_state::GolfBall {
                                        who_am_i: stored.who_am_i,
                                        kind: q.kind as i32,
                                        owner: q.owner as i32,
                                        active: q.active,
                                        position: q.pos,
                                        center: glam::Vec2::new(cx, cy),
                                        ai1: q.ai[1],
                                        local_ai1: q.local_ai[1],
                                    }
                                });
                                self.golf_state
                                    .last_hit_ball_for_draw(live.as_ref(), self.local_id as i32)
                            });
                            let ov_misc_hover = crate::map_player_icons::draw_misc_map_icons(
                                renderer,
                                lookups,
                                &crate::map_player_icons::MiscIconInputs {
                                    player: player.as_ref(),
                                    golf_ball: ov_golf_ball,
                                    mouse: ui_mouse,
                                },
                                [0.0, 0.0],
                                overlay_offset,
                                None,
                                num5,
                                num37,
                                1.0,
                            );
                            // `Main.cs:57147-57159`: the revenge marker's
                            // UseMouseOver runs BETWEEN the misc icons and
                            // the NPC heads in this arm (no death gate —
                            // the loop's num19 hover only feeds the shared
                            // MouseText tail).
                            if let Some(i) = ov_revenge_hover {
                                crate::map_player_icons::draw_revenge_mouse_over(
                                    renderer,
                                    lookups,
                                    self.revenge_markers[i].coins_value,
                                    ui_mouse,
                                    num37,
                                    1.0,
                                );
                            }
                            // `Main.cs:57089-57096`: `num`/`num2` are recomputed
                            // EVERY frame from the LIVE view centre (`overlay_offset`
                            // + the `10*num5` inset draw_overlay folded out, in
                            // the physical-then-/UIScale space) — never the
                            // fullscreen `m.pos`, which is stale while the map
                            // is closed (c1714).
                            let ov_origin = [
                                overlay_offset[0] + 10.0 * num5,
                                overlay_offset[1] + 10.0 * num5,
                            ];
                            // `Main.cs:57163`: `DrawNPCMapIcons3(num, num2, ...)`
                            // — the overlay head pass (fullscreen geometry, no
                            // hover text), now WIRED (research/140 §11.1).
                            crate::map_npc_icons::draw_npc_map_icons_overlay(
                                renderer,
                                lookups,
                                npcs,
                                ov_origin,
                                &crate::map_npc_icons::NpcIconView {
                                    map_position: [0.0, 0.0],
                                    sub_offset: [0.0, 0.0],
                                    minimap_rect: None,
                                    map_scale: num5,
                                    head_scale: num37,
                                    alpha,
                                    mouse: ui_mouse,
                                    global_time: anim_time % 3600.0,
                                },
                            );
                            // `Main.cs:57171-57215`: the 255-player loop —
                            // the overlay arm SKIPS the local head
                            // (`i != Main.myPlayer`, `:57177`) but draws
                            // EVERY player's death marker (`:57200`), at
                            // the `:57179-57187` offsets (position.Y only,
                            // no gfxOffY/height half on the head). The
                            // remote peers stand in for the 255 slots.
                            let ov_net_mode = match self.net {
                                crate::app::NetRole::Host(_) => 2,
                                crate::app::NetRole::Client(_) => 1,
                                crate::app::NetRole::Off => 0,
                            };
                            let ov_local_team = player.as_ref().map_or(0, |p| p.team);
                            let ov_local_hostile = player.as_ref().is_some_and(|p| p.hostile);
                            // `Main.cs:56825-56828`: the style-2 arm runs under
                            // `Matrix.Identity`, so its `-6`/`-2`/`2 - num5/5*2`
                            // literals are PHYSICAL pixels. In this logical
                            // (UIScale-scaled) batch they divide by `ui_scale`
                            // like `num5` already does (c1719).
                            let inv = 1.0 / ui_scale.max(1e-6);
                            // `Main.cs:57171-57212`: C# walks the 255 slots in
                            // fixed index order and draws each slot's head then
                            // its death marker — merge the local slot
                            // (`Main.myPlayer`, marker only) with the peers
                            // sorted by slot id (`c1702`/`c1703`).
                            let ov_local_slot = self.local_id;
                            let mut ov_slots: Vec<(u32, bool)> =
                                Vec::with_capacity(remote_players.len() + 1);
                            if player.is_some() {
                                ov_slots.push((ov_local_slot, true));
                            }
                            for &id in remote_players.keys() {
                                if id != ov_local_slot || player.is_none() {
                                    ov_slots.push((id, false));
                                }
                            }
                            ov_slots.sort_unstable_by_key(|&(slot, _)| slot);
                            for (slot, is_local) in ov_slots {
                                if is_local {
                                    // The local player's death marker
                                    // (`i == myPlayer` still runs `:57200`).
                                    // c0146 — the style-2 arm's loop only
                                    // stores `num19 = i` on hover
                                    // (`Main.cs:57207-57210`) and never
                                    // converts `num19` to `text` before the
                                    // arm ends (`:57215`); the death-time
                                    // conversion lives only in the minimap
                                    // (`:57294-57297`) and fullscreen
                                    // (`:57515-57518`) arms, so no hover text
                                    // is derived here.
                                    if let Some(p) = player.as_ref() {
                                        if p.show_last_death {
                                            if let Some(d) = p.last_death_position {
                                                // `Main.cs:57193-57199`: the death
                                                // marker's `-(2 - num5/5*2)` carries the
                                                // same physical `2` literal; the extra
                                                // `2*inv - 2` in the inset folds it into
                                                // the scaled batch's `inv` space (c1719).
                                                let dp = crate::map_player_icons::death_marker_pos(
                                                    [d.0, d.1],
                                                    [0.0, 0.0],
                                                    ov_origin,
                                                    num5,
                                                    [10.0 * num5, 10.0 * num5 + (2.0 * inv - 2.0)],
                                                );
                                                crate::map_player_icons::draw_death_marker(
                                                    renderer, lookups, dp, num37, alpha, ui_mouse,
                                                    true,
                                                );
                                            }
                                        }
                                    }
                                    continue;
                                }
                                let Some(rp) = remote_players.get(&slot) else {
                                    continue;
                                };
                                // `Main.cs:57173-57188`: the peer's own
                                // `CanBeSeen` state and `!dead` head gate
                                // (`c0144`).
                                if !crate::map_player_icons::player_map_icon_can_be_seen(
                                    false, rp.hostile, rp.team, ov_local_hostile, ov_local_team,
                                    rp.has_live_buff(10), rp.item_animation,
                                ) {
                                    continue;
                                }
                                if !rp.dead {
                                    let pp = crate::map_player_icons::remote_pin_player(world, rp);
                                    // `:57179-57187`: `(position + (width/2, 0))
                                    // /16*num5 + origin - (6, 2 + (2 - num5/5*2))
                                    // - 10*num5` — the head Y has NO gfxOffY /
                                    // height-half (unlike fullscreen `:57467-57468`).
                                    // The literal `6`/`2`/`2` scale by `inv`
                                    // (c1719).
                                    let ov_pin = [
                                        (pp.x + pp.width * 0.5) / 16.0 * num5 + ov_origin[0]
                                            - 6.0 * inv - 10.0 * num5,
                                        pp.y / 16.0 * num5 + ov_origin[1]
                                            - 2.0 * inv - (2.0 * inv - num5 / 5.0 * 2.0)
                                            - 10.0 * num5,
                                    ];
                                    let border = crate::map_player_icons::player_head_borders_color(
                                        rp.dead, rp.team, rp.hostile, false, ov_local_team, ov_net_mode,
                                    );
                                    draw_player_map_icon(renderer, player_assets, &pp, ov_pin, num37, border, alpha);
                                }
                                // `Main.cs:57191-57200`: the peer's death
                                // marker draws outside the `!dead` head gate
                                // (`c1695`/`c1696`/`c1698`/`c1703`).
                                if rp.show_last_death {
                                    if let Some(d) = rp.last_death_position {
                                        let dp = crate::map_player_icons::death_marker_pos(
                                            [d.0, d.1],
                                            [0.0, 0.0],
                                            ov_origin,
                                            num5,
                                            [10.0 * num5, 10.0 * num5 + (2.0 * inv - 2.0)],
                                        );
                                        crate::map_player_icons::draw_death_marker(
                                            renderer, lookups, dp, num37, alpha, ui_mouse,
                                            true,
                                        );
                                    }
                                }
                            }
                            // `Main.cs:57578-57580`: `if (text != "")
                            // MouseText(text, 0, 0);` — the `ref text` write
                            // order in the style-2 arm is `MapIcons.Draw`
                            // (`:57143`) -> revenge (`:57144`, ignored) ->
                            // `DrawMiscMapIcons` (`:57145`) ->
                            // `revengeMarker.UseMouseOver(spriteBatch, ref
                            // text, …)` (`:57152`), whose first statement is
                            // `mouseTextString = ""`
                            // (`CoinLossRevengeSystem.cs:294`): a hovered
                            // revenge marker clears whatever `layer_hover` /
                            // `ov_misc_hover` had set (c0146).
                            let ov_text = if ov_revenge_hover.is_some() {
                                None
                            } else {
                                ov_misc_hover.or(layer_hover)
                            };
                            // The overlay batch is complete; disarm the overlay
                            // target before the rest of the frame.
                            renderer.set_overlay_target(false);
                            // A07-0165 / `Main.cs:57578-57580`: `MouseText(text,
                            // 0, 0)` only fills `_mouseTextCache`; the label is
                            // painted by `DrawPendingMouseText` (`:46185-46198`)
                            // after the HUD layers, with the layer-36 cursor
                            // re-drawn after it.
                            overlay_hover_text = ov_text;
                        }
                    }
                    // The in-world virtual keyboard (`Main.InGameUI`'s
                    // `UIVirtualKeyboard` opened through `IngameFancyUI.
                    // OpenVirtualKeyboard`, `IngameFancyUI.cs:86-160`) is an
                    // `IngameFancyUI` overlay, NOT `Main.gameMenu`: the port
                    // models it as a `front` keyboard session whose tail is
                    // `ChestRename`/`SignEdit`/`DebugCommandSearch`/
                    // `DebugLoadoutSearch` (`back: None`). This is the same
                    // in-world-keyboard predicate the frame branch uses
                    // (`app/frame.rs`); c0156/c0152/c1757 read it below.
                    let in_world_keyboard = matches!(
                        front.as_ref(),
                        Some(crate::app::flow::FrontScreen::Keyboard(s))
                            if matches!(
                                s.tail,
                                crate::app::flow::KeyboardTail::ChestRename
                                    | crate::app::flow::KeyboardTail::SignEdit
                                    | crate::app::flow::KeyboardTail::DebugCommandSearch
                                    | crate::app::flow::KeyboardTail::DebugLoadoutSearch
                            )
                    );
                    // c1726 — the in-world keyboard is layer 12's
                    // `UIVirtualKeyboard && KeyboardContext > 0`: when
                    // `IngameFancyUI.Draw` returns `true` the layer walk keeps
                    // going and the HUD layers 13..41 draw beneath/after it.
                    // The port has no gamepad input, so `!UsingGamepad` holds
                    // and the keyboard always keeps the HUD; `screen.x` is the
                    // physical backbuffer width (`Main.screenWidth` at layer
                    // 12). `IngameFancyUI.Draw`'s GUIBarsDraw/DrawCursor tail
                    // runs either way and rides the HUD branch when kept.
                    // c1757 — only the sign (1) / chest (2) editors have
                    // `KeyboardContext > 0` (`IngameFancyUI.cs:136-156`); the
                    // debug-lists' search bar opens a context-0 keyboard
                    // (`UIWrappedSearchBar.cs:174` -> the default
                    // `inputMode = 0`), so `IngameFancyUI.Draw` returns false
                    // and the walk stops at layer 12 (the HUD branch is
                    // skipped for it, while the CoinSlot tick / wire radial /
                    // map sweep below still run — `gameMenu` stays false).
                    let keyboard_keeps_layers = matches!(
                        front.as_ref(),
                        Some(crate::app::flow::FrontScreen::Keyboard(s))
                            if matches!(
                                s.tail,
                                crate::app::flow::KeyboardTail::ChestRename
                                    | crate::app::flow::KeyboardTail::SignEdit
                            )
                    ) && fancy_keyboard_continues_layers(screen.x, false);
                    // c1743 + c1749 — `Main.DrawFPS` (`Main.cs:21910-21945`):
                    // the `:64117-64121` UIScale batch is inside `DoDraw`'s
                    // `if (!hideUI)` (`:64039`), runs BEFORE the
                    // `!mapFullscreen` gate (`:64139`) and before
                    // `DrawInterface` (`:64143`), so in-world the fps/ups line
                    // sits at `(4, screenHeight - 24)` (`:21931-21935`) under
                    // every interface layer — the layer-12 fancy overlays and
                    // an in-world keyboard (any `KeyboardContext`) included.
                    // The game-menu path calls `DrawFPS` from `DrawMenu`
                    // (`:49597`) with `gameMenu` true, i.e. at `(4, 4)`. The
                    // fullscreen map returned earlier (`:63886`) and has its
                    // own copy in the map tail (`:63864`). `DoUpdate_F7`'s
                    // `drawDiag > 0` forces `showFrameRate = true`; the
                    // DetailedFPS graph / TimeLogger draws are unported (W4-g21
                    // batch 2). The fps count is `Main.frameRate`'s
                    // once-per-second `fpsCount` (`:17264`) recovered from the
                    // trailing 1 s of `frame_history`; the ups count is the
                    // latched `Main.updateRate = uCount` (`:17263`) measured by
                    // `GfxQuality::count_frame` (c1745).
                    let show_fps = self.show_frame_rate || self.draw_diag > 0;
                    let fps_game_menu = menu.is_some() || (front.is_some() && !in_world_keyboard);
                    // A07-0034 / `Main.cs:49597` + `:21912`: the game-menu
                    // `DrawMenu` calls `DrawFPS()` unconditionally (it checks
                    // only `showFrameRate`); `hideUI` gates only the in-world
                    // `DoDraw` batch (`:64039`), so F11 does not hide the
                    // menu/front fps line.
                    if show_fps
                        && !crate::env::no_hud()
                        && (fps_game_menu || (!self.hide_ui && !fullscreen_map))
                    {
                        let text = draw_fps_text(
                            frame_rate_from_history(frame_history),
                            self.gfx_quality.update_rate,
                            liquids.num_liquid_total(),
                            self.gfx_quality.quality,
                            matches!(self.net, crate::app::NetRole::Client(_))
                                .then_some(self.net_rtt_ms),
                            self.debug_shared.server_ping,
                        );
                        let c = self.mouse_text_color as f32 / 255.0;
                        let y = if fps_game_menu { 4.0 } else { ui_screen.y - 24.0 };
                        hud_text(
                            renderer,
                            lookups,
                            4.0,
                            y,
                            1.0,
                            [c, c, c, c],
                            &text,
                        );
                    }
                    // A07-0166 / `Main.cs:45940-45942`, `:47418-47427`: the
                    // Capture Manager layer (10) runs BEFORE the Fancy UI /
                    // keyboard layer (12), and an active capture returns false
                    // there (`:47424`), stopping the layer walk — so the
                    // in-world keyboard (layer 12) must not draw while capture
                    // is active. The layer-10 gate mirrors layer 9: any
                    // in-world keyboard keeps the earlier layers (it is not
                    // tied to `keyboard_keeps_layers`, which is layer 12's
                    // HUD continuation).
                    let capture_layer_active = menu.is_none()
                        && (front.is_none() || in_world_keyboard)
                        && !crate::env::no_hud()
                        && !fullscreen_map
                        && !self.hide_ui
                        && self.capture.interface.active;
                    if let Some(front) = front.as_mut().filter(|_| !capture_layer_active) {
                        // `Main.menuMode == 888` (`Main.cs:51059-51064`): the
                        // front-end draws over the world backdrop the frame
                        // already rendered — the draw site picks `front` first,
                        // then `menu` (Review Focus 1).
                        let mut d = FrontDraw {
                            renderer: &mut *renderer,
                            lookups: &*lookups,
                            screen: ui_screen,
                            players: &self.players,
                            worlds: &self.worlds,
                            world_seed_copied: self.world_seed_copied,
                            active_difficulty,
                            player_assets: &*player_assets,
                            anim_time,
                            mouse: ui_mouse,
                            front_mouse_down: self.front_mouse_down,
                            scroll: self.front_scroll,
                            // A08-0300: still the PREVIOUS draw's offset here
                            // (`frame()` snapshots the new one after this call).
                            scroll_drawn: self.front_scroll_drawn,
                            scroll_drag: self.front_scroll_drag.is_some(),
                            scroll_drag_enabled: self.front_scroll_drag_enabled,
                            cursor_scale: self.cursor.scale(),
                            vk_grid: self.vk_grid,
                            frame_count: *frame_count,
                            sign_cancel_cache: &self.sign_cancel_cache,
                            sign_chat_lines: ui::npc_chat::panel_lines(
                                lookups,
                                self.chat_text_override
                                    .as_deref()
                                    .unwrap_or(&self.npc_chat_text),
                            )
                            .len(),
                            everything_glitch: self.world_advanced_glitch,
                            world_icon_state: &self.world_icon_state,
                            secret_seeds: &settings.secret_seeds,
                            audio: &mut self.audio,
                            rng_global: self.rngs.global(),
                            worldgen_debug: worldgen_debug_pre.clone(),
                            worldgen_debug_open: self.worldgen_debug_open,
                            worldgen_debug_search: self.worldgen_debug_search.as_str(),
                            worldgen_debug_overlay: &self.worldgen_debug_ui,
                            hint: &mut *front_hint,
                            // `Main.mouseTextColor` (`UICharacterCreation.cs:2017`).
                            mouse_text_color: self.mouse_text_color,
                            // A08-0206 — `Main.tileColor` (`ApplyColorOfTheSkiesToTiles`
                            // + `ProcessTileColor`, `Main.cs:64891-64899`): the live
                            // frame bytes computed above for every draw (menu and
                            // world), feeding the keyboard text tint
                            // (`UIVirtualKeyboard.cs:875-878`).
                            tile_color: tile_bytes,
                            // `Main.keyState.PressingShift()` (`Main.cs:20051`).
                            shift_pressed: self.keys.contains(&winit::keyboard::KeyCode::ShiftLeft)
                                || self.keys.contains(&winit::keyboard::KeyCode::ShiftRight),
                            // A08-0375 — the live per-frame `Main.*`/`Main.mouseTextColor`
                            // pulse the front screens' `UIText` `[i:]`/`[g:]` snippets read
                            // (the same pulse as the in-world chat draw).
                            pulse: ui::UiPulse {
                                text: self.mouse_text_color as f32 / 255.0,
                                cursor_scale: self.cursor.scale(),
                                misc_counter: player.as_ref().map_or(0, |p| p.misc_counter),
                                disco: self.disco,
                                global_time: anim_time % 3600.0,
                                item_anim_ticks: crate::ui::slot::item_animation_tick(),
                                thick_mouse: ui::cursor::is_thick_mouse(settings.mouse_border_color),
                                holding_item: !self.mouse_item.is_air(),
                                ess_scale: self.ess_scale,
                                g_fade: crate::item::main_g_fade(anim_time),
                                inventory_back: self.inv_pulse.inventory_back(),
                                inv_alpha: self.inv_pulse.inv_alpha(),
                                highlight_new_items: settings.highlight_new_items,
                                new_and_shiny: self.new_and_shiny,
                                potion_delay: player.as_ref().map_or(0, |p| p.potion_delay),
                                mana_potion_delay: player
                                    .as_ref()
                                    .map_or(0, |p| p.mana_potion_delay),
                                expert_mode: player
                                    .as_ref()
                                    .is_some_and(|p| p.buffs.expert_mode),
                                player_colors: ui::PlayerColors::from_player(player.as_ref()),
                            },
                            // `GlyphTagHandler.GlyphStyle` (`settings.glyph_style`).
                            glyph_style: settings.glyph_style,
                        };
                        front.draw(&mut d);
                        // `IngameFancyUI.Draw`'s sign-dialog arm
                        // (`IngameFancyUI.cs:212-215`): while the ctx-1
                        // keyboard is up, `GUIChatDraw` still draws — the
                        // sign text edits in the NPCChatPanel dialog (the
                        // keyboard's own textbox is parked off-screen,
                        // `UIVirtualKeyboard.cs:176`). W4-f22.
                        if matches!(front, crate::app::flow::FrontScreen::Keyboard(s) if s.tail == crate::app::flow::KeyboardTail::SignEdit) {
                            let sign_open = player.as_ref().is_some_and(|p| p.sign >= 0);
                            let sign_ctx = ui::npc_chat::InteractionCtx {
                                sign_open,
                                edit_sign: true,
                                ..Default::default()
                            };
                            // `Main.imePanelAnchor` (`NPCChatPanel.cs:253`): the
                            // sign editor's IME panel target, handed to the
                            // window layer (`app/loop.rs` `sync_chat_ime`).
                            let mut sign_ime_anchor_out: Option<(f32, f32)> = None;
                            ui::npc_chat::draw_panel(
                                renderer,
                                lookups,
                                ui_screen,
                                &self.npc_chat_text,
                                ui::UiPulse {
                                    text: self.mouse_text_color as f32 / 255.0,
                                    cursor_scale: 1.0,
                                    // The item-slot glow clocks (W4-g35).
                                    misc_counter: player
                                        .as_ref()
                                        .map_or(0, |p| p.misc_counter),
                                    disco: self.disco,
                                    global_time: anim_time % 3600.0,
                                    ess_scale: self.ess_scale,
                                    g_fade: crate::item::main_g_fade(anim_time),
                                inventory_back: self.inv_pulse.inventory_back(), inv_alpha: self.inv_pulse.inv_alpha(),
                                    highlight_new_items: settings.highlight_new_items,
                                    new_and_shiny: self.new_and_shiny,
                                    potion_delay: player
                                        .as_ref()
                                        .map_or(0, |p| p.potion_delay),
                                    mana_potion_delay: player
                                        .as_ref()
                                        .map_or(0, |p| p.mana_potion_delay),
                                    expert_mode: player
                                        .as_ref()
                                        .is_some_and(|p| p.buffs.expert_mode),
                                    ..ui::UiPulse::default()
                                },
                                ui_mouse,
                                // A08-0369 — the panel's own private
                                // `textBlinkerCount/State` (`NPCChatPanel.cs:20-22`),
                                // not `Main.instance`'s shared `text_blinker`.
                                &mut self.npc_chat_blinker,
                                &sign_ctx,
                                settings.glyph_style,
                                &self.chat.ime_composition,
                                &mut sign_ime_anchor_out,
                            );
                            self.sign_ime_anchor = sign_ime_anchor_out;
                        }
                        // `ChestUI.DrawName` (`ChestUI.cs:102-180`): the
                        // chest-rename editor's live name line. The in-game
                        // keyboard is a front screen in the port and the front
                        // arm suppresses the whole HUD (the `else if` below
                        // owns `ui::draw_hud`, which carries the chest panel),
                        // so without this arm the typed chest name has NO
                        // drawn surface (`ChestUI.cs:107-112` draws it while
                        // `Main.editChest`). a12-s22-1: this is the prerequisite
                        // the keyboard's `ShouldHideText` gate
                        // (`UITextBox.cs:82-85`) needs before the port may
                        // blank its box. Same text chain (editing -> edit
                        // text, `:113-116`), the same (504, invBottom) anchor
                        // and 1.5 px shadow spread (`:154-159`), and the same
                        // 20-frame caret blink (`:160-179`) as
                        // `ui::chest::draw_name`; only the name line draws
                        // here (the chest window stays with the HUD).
                        if chest_editing && !keyboard_keeps_layers {
                            let text = ui::chest::draw_name_text(
                                true,
                                &chest_edit_text,
                                &chest_stored_name,
                                // `:211-214`: the stored name by tile style -
                                // unreachable in the edit arm (the edit text
                                // wins), so the tile read stays with the HUD.
                                None,
                            );
                            // A08-0310 / `:154-156`: `Color.White * (1 - (255 -
                            // mouseTextColor) / 255 * 0.5)` in XNA byte space,
                            // alpha opaque.
                            let color = ui::chest::text_pulse_color(
                                ui::UiPulse {
                                    text: self.mouse_text_color as f32 / 255.0,
                                    ..Default::default()
                                },
                                false,
                            );
                            let shadow = [0.0, 0.0, 0.0, 1.0];
                            for (dx, dy) in
                                [(-1.0f32, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)]
                            {
                                hud_text(
                                    renderer,
                                    lookups,
                                    504.0 + dx * 1.5,
                                    ui::chest::INV_BOTTOM + dy * 1.5,
                                    1.0,
                                    shadow,
                                    &text,
                                );
                            }
                            hud_text(
                                renderer,
                                lookups,
                                504.0,
                                ui::chest::INV_BOTTOM,
                                1.0,
                                color,
                                &text,
                            );
                            // A08-0309 / `ChestUI.cs:162-169`: the IME panel
                            // anchor (`vector + (0, 56)`) and the live
                            // composition string (yellow, 1.5 px four-way
                            // shadow) follow the name; the composition advances
                            // the caret x.
                            let mut cx = 504.0
                                + hud_text_width(renderer, lookups, &text, 1.0);
                            self.sign_ime_anchor =
                                Some((cx, ui::chest::INV_BOTTOM + 56.0));
                            if !self.chat.ime_composition.is_empty() {
                                let ime_rgb = ui::IME_COMPOSITION_STRING_COLOR;
                                let ime_color = [
                                    ime_rgb[0] as f32 / 255.0,
                                    ime_rgb[1] as f32 / 255.0,
                                    ime_rgb[2] as f32 / 255.0,
                                    1.0,
                                ];
                                for (dx, dy) in [(-1.0f32, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
                                    hud_text(
                                        renderer,
                                        lookups,
                                        cx + dx * 1.5,
                                        ui::chest::INV_BOTTOM + dy * 1.5,
                                        1.0,
                                        shadow,
                                        &self.chat.ime_composition,
                                    );
                                }
                                hud_text(
                                    renderer,
                                    lookups,
                                    cx,
                                    ui::chest::INV_BOTTOM,
                                    1.0,
                                    ime_color,
                                    &self.chat.ime_composition,
                                );
                                cx += hud_text_width(
                                    renderer,
                                    lookups,
                                    &self.chat.ime_composition,
                                    1.0,
                                );
                            }
                            // `:160-179`: the caret after the text; the
                            // blinker advances once per editing draw (`:170-174`)
                            // and the caret draws while `textBlinkerState == 1`
                            // (`:175-178`), in the text's own colour. `:177`
                            // routes the caret through
                            // `ChatManager.DrawColorCodedStringWithShadow(...,
                            // 1.5f)` — the same four ±1.5 black shadow passes
                            // the name line gets (`:159`), then the glyph
                            // (c1723).
                            self.text_blinker.advance();
                            if self.text_blinker.on {
                                for (dx, dy) in
                                    [(-1.0f32, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)]
                                {
                                    hud_text(
                                        renderer,
                                        lookups,
                                        cx + dx * 1.5,
                                        ui::chest::INV_BOTTOM + dy * 1.5,
                                        1.0,
                                        shadow,
                                        "|",
                                    );
                                }
                                hud_text(
                                    renderer,
                                    lookups,
                                    cx,
                                    ui::chest::INV_BOTTOM,
                                    1.0,
                                    color,
                                    "|",
                                );
                            }
                        }
                        // The port's not-ported notice for the front screens
                        // (ours, like `Menu.hint` — not in the original).
                        if let Some(hint) = front_hint {
                            let w = hud_text_width(renderer, lookups, hint, 0.8);
                            hud_text(
                                renderer,
                                lookups,
                                (ui_screen.x - w) * 0.5,
                                ui_screen.y - 64.0,
                                0.8,
                                [1.0, 0.8, 0.45, 1.0],
                                hint,
                            );
                        }
                        // `Main.DrawMenu`'s cursor tail (`Main.cs:53273`): the
                        // game's own cursor draws on every front screen (the
                        // focused window hides the OS pointer on all of them,
                        // `FocusHelper.cs:153-163`). WorldLoad's latched gamepad
                        // link cursor draws itself in `flow.rs`; everywhere else
                        // the standard cursor follows the mouse.
                        if !crate::app::frame::front_draws_own_cursor(
                            Some(&*front),
                            self.worldgen_debug_open,
                        ) {
                            ui::cursor::draw_thick_cursor(
                                renderer,
                                lookups,
                                &self.cursor,
                                ui_mouse,
                                ui::has_rainbow_cursor(
                                    player.as_ref(),
                                    &self.equip,
                                    &hide_visible_accessory,
                                ),
                                anim_time % 3600.0,
                                settings.mouse_border_color,
                            );
                        }
                    }
                    // S1-W4-g81 residuals — `Main.DrawInterface_9_WireSelection`
                    // (`Main.cs:47429-47437` → `WiresUI.HandleWiresUI`,
                    // `WiresUI.cs:700-704`): the tool-mode radial's Update+Draw,
                    // layer 9 of the interface walk — BEFORE the layer-12
                    // fancy-UI stop (`Main.cs:47386-47389`), so it keeps running
                    // while the bestiary or an achievements/debug overlay is
                    // open (c1727); only the layer-8 `!hideUI` stop and the
                    // `!mapFullscreen` gate hold here. The petal clicks XOR
                    // `wire_tool_mode`; the hover write folds into the
                    // mine-suppression stand-in through `wires_radial.hovering`.
                    if menu.is_none()
                        && (front.is_none() || in_world_keyboard)
                        && !crate::env::no_hud()
                        && !fullscreen_map
                        && !self.hide_ui
                    {
                        {
                            let held = inventory.get(*selected).copied().unwrap_or(crate::item::EMPTY_SLOT);
                            // A07-0031 — `DrawInterface_9_WireSelection`
                            // (`Main.cs:47429-47437`): `!hideUI` (outer gate)
                            // draws `DrawInterface_Resources_GolfPower()` +
                            // `DrawInterface_GolfBallIndicator()` (`:44660-44729`)
                            // BEFORE `WiresUI.HandleWiresUI`.
                            crate::golf_ui::draw_layer9(
                                renderer,
                                lookups,
                                &crate::golf_ui::GolfLayer9Inputs {
                                    player: player.as_ref(),
                                    held_kind: held.kind,
                                    held_count: held.count,
                                    projectiles: projectiles.slots(),
                                    local_id: self.local_id as i32,
                                    golf_state: &self.golf_state,
                                    draw_cam,
                                    world_zoom,
                                    screen,
                                    ui_scale,
                                    ui_screen,
                                    anim_time,
                                    mouse_color: self.cursor.mouse_color,
                                },
                            );
                            let tool_mode_ui =
                                ui::wires_ui::draw_tool_mode_ui(held.kind, held.count);
                            let allow_actuators = ui::wires_ui::draw_tool_allow_actuators(
                                held.kind,
                                held.count,
                                &mut self.wires_radial.last_actuator_enabled,
                            );
                            // The cursor-icon latch (`Player.cs:46756-46760`)
                            // — the sim's per-update in-reach write (the
                            // PLAYER field, the batch-H keep-one — g79's
                            // paint gates share it). The `:125` ID gate reads
                            // `self.cursor_item_icon_id` (the g86 research/244
                            // override latch: a hovered bed/chest/interactable
                            // sets a non-zero ID, so the gate trips for every
                            // icon except the Multicolor Wrench 3625).
                            let icon_enabled =
                                player.as_ref().is_some_and(|p| p.cursor_item_icon_enabled);
                            // `Main.HoveringOverAnNPC` (`WiresUI.cs:165`): the
                            // port's `HoverOverNPCs` chat-bubble pick — the
                            // same `npc_chat::bubble_npc` stand-in the layer-40
                            // head gate uses (`Main.cs:44204-44208`).
                            let hover_mouse_world = Vec2::new(
                                (self.mouse_pos.x - screen.x * 0.5) / *zoom + camera.x,
                                (self.mouse_pos.y - screen.y * 0.5) / *zoom + camera.y,
                            );
                            let hovering_over_npc = ui::npc_chat::bubble_npc(
                                &npcs[..],
                                player.as_ref(),
                                lookups,
                                hover_mouse_world,
                                mouse_interface_now,
                            )
                            .is_some();
                            // The slot-surface hit tests over disjoint fields
                            // (the destructure holds `renderer`/`lookups` —
                            // a whole-`self` method call would conflict).
                            let over_ui_slot = crate::app::clicks::slot_at_mouse_fields(
                                ui_mouse,
                                self.inventory_open,
                                &self.hotbar_scales,
                                player.as_ref().is_some_and(|p| p.ghost),
                            )
                            .is_some()
                                || crate::app::clicks::coin_ammo_at_mouse_fields(
                                    ui_mouse,
                                    self.inventory_open,
                                    self.bestiary_open,
                                    lookups.ui_back.map_or(52.0, |b| b.width as f32),
                                )
                                .is_some()
                                || self.wires_radial.hovering;
                            let inp = ui::wires_ui::RadialInputs {
                                mouse: ui_mouse,
                                dead: player.as_ref().is_some_and(|p| p.dead),
                                mouse_item: self.mouse_item.count > 0,
                                icon_enabled,
                                cursor_icon_id: self.cursor_item_icon_id,
                                chat_open: self.chat.open,
                                mouse_interface: over_ui_slot,
                                last_mouse_interface: self.last_mouse_interface,
                                // `WiresUI.cs:131`: `Main.ingameOptionsWindow ||
                                // Main.InGameUI.IsVisible` — every InGameUI
                                // state counts: the bestiary, the
                                // achievements/debug overlays (`fancy_ui_open`)
                                // and the in-world keyboard (c1729/c1730).
                                options_or_fancy: self.ingame_options.open
                                    || self.bestiary_open
                                    || in_fancy_ui_stop
                                    || in_world_keyboard,
                                right_press: buff_right_click,
                                // `Main.mouseRight && Main.mouseRightRelease`
                                // (`WiresUI.cs:165`, the latch recomputed at the
                                // draw tail `Main.cs:64169-64176`). `buff_right_click`
                                // is the frame-head snapshot of that same
                                // conjunction (`buff_cancel_gate`, `:592`); the
                                // old `place_down && !place_prev_down` was dead
                                // because the sim overwrites `place_prev_down`
                                // before the draw (`world_sim/editing.rs:2681`).
                                left_press: self.mine_down && self.capture_left_release,
                                no_throw: self.no_throw != 0,
                                talking: self.talk_npc.is_some(),
                                hovering_over_npc,
                                smart_interact_showing: self.smart_interact.showing_genuine,
                            };
                            self.wires_radial.update(tool_mode_ui, allow_actuators, &inp);
                            self.wires_radial.draw(
                                renderer,
                                lookups,
                                &mut self.wire_tool_mode,
                                allow_actuators,
                                &inp,
                            );
                        }
                    }
                    // `DrawInterface_10_CheckCaptureManager` (`Main.cs:47418-
                    // 47427`): an Active capture draws its own interface and
                    // stops the HUD layer walk (`return false`). A07-0166: layer
                    // 10 precedes layer 12 (`:45940` before `:45942`), so its
                    // gate is layer 9's `in_world_keyboard`, not layer 12's
                    // `keyboard_keeps_layers`.
                    if capture_layer_active
                    {
                        let cap_info = crate::capture::CaptureWorldInfo {
                            max_tiles_x: world.width,
                            max_tiles_y: world.height,
                            screen_width: ui_screen.x as i32,
                            screen_height: ui_screen.y as i32,
                            screen_position_x: camera.x - screen.x * 0.5,
                            screen_position_y: camera.y - screen.y * 0.5,
                            map_pos: map.as_ref().map_or([0.0, 0.0], |m| m.pos),
                            map_scale: map.as_ref().map_or(1.0, |m| m.scale),
                        };
                        let progress = self.capture.get_progress();
                        self.capture.interface.draw(
                            renderer,
                            lookups,
                            &cap_info,
                            ui_mouse,
                            false,
                            1.0,
                            // A07-0032: `Main.cursorScale` + local `gravDir == -1`.
                            self.cursor.scale(),
                            player.as_ref().is_some_and(|p| p.grav_dir == -1.0),
                            // A09-0172: the live `Main.mouseTextColor` pulse the
                            // capture hover tooltips tint/offset by.
                            ui::UiPulse {
                                text: self.mouse_text_color as f32 / 255.0,
                                cursor_scale: self.cursor.scale(),
                                thick_mouse: ui::cursor::is_thick_mouse(
                                    settings.mouse_border_color,
                                ),
                                holding_item: !self.mouse_item.is_air(),
                                // A09-0345: `Main.inventoryBack` for the
                                // toolbar cell tint (`* 0.8`).
                                inventory_back: self.inv_pulse.inventory_back(),
                                ..ui::UiPulse::default()
                            },
                        );
                        crate::ui::cursor::draw_thick_cursor(
                            renderer,
                            lookups,
                            &self.cursor,
                            ui_mouse,
                            ui::has_rainbow_cursor(
                                player.as_ref(),
                                &self.equip,
                                &hide_visible_accessory,
                            ),
                            anim_time % 3600.0,
                            settings.mouse_border_color,
                        );
                        // a09-0226 / `CaptureInterface.cs:1047-1049`: C# `Draw`
                        // runs title -> DrawCursorSingle -> DrawCameraLock, so
                        // the CameraLock fade/readout sits OVER the cursor.
                        self.capture.interface.draw_camera_lock(
                            renderer,
                            lookups,
                            &cap_info,
                            progress,
                            1.0,
                        );
                    }
                    if menu.is_none()
                        && (front.is_none() || keyboard_keeps_layers)
                        && !crate::env::no_hud()
                        && !fullscreen_map
                        && !self.capture.interface.active
                        // `Main.cs:64039-64155`: the whole `DrawInterface` call
                        // (with the chat bubbles, combat text, item popups, FPS
                        // and stepper HUD) sits inside `if (!hideUI)`, so F11
                        // skips every interface layer — cursor, mouse text and
                        // the layer-1_1 emote/NPC bubbles — not only the layers
                        // after the layer-8 stop
                        // (`DrawInterface_8_CheckF11UIHideToggle`, `:47408-47416`).
                        // The `hide_ui` argument below is therefore always
                        // false at this sole call site (c0151).
                        && !self.hide_ui
                        // c1724/c1725 — `Main.inFancyUI` (`IngameFancyUI.cs:64-72`)
                        // stops the layer walk at layer 12 (`Main.cs:47386-47389`)
                        // for the achievements / debug-commands / debug-loadouts
                        // states (`IngameFancyUI.Draw` returns false for them), so
                        // the layers after 12 (resources 25, inventory 27, hotbar
                        // 30, mouse text 33, death 35, cursor 36) never draw under
                        // them; the fancy tail repaints only the resource bars and
                        // the cursor (below).
                        && !fancy_ui_open
                        // c1728 — the bestiary is NOT excluded here: its state is
                        // drawn inside `ui::draw_hud` (`bestiary::draw_screen_pulsed`
                        // + `resources::draw` + cursor, the `IngameFancyUI.Draw`
                        // layer-12 equivalent) and then early-returns; gating on it
                        // left the bestiary with no draw site at all.
                    {
                        // A07-0033 / `Main.cs:47386-47389` + `:47395-47404`:
                        // the layer-12 fancy stop (bestiary: `inFancyUI &&
                        // !IngameFancyUI.Draw`) and the layer-11 options stop
                        // (`ingameOptionsWindow`) return false before layers
                        // 13..41, so the layer-side effects below — the
                        // layer-27 recipe refocus/scroll/nearby-toggle
                        // sounds, the layer-31 builder toggles and the
                        // layer-35 respawn-skip counter — must not run while
                        // either screen is up. The screens themselves stay
                        // drawn by `ui::draw_hud`. (Layer 40's
                        // `ItemIconCacheVerification` is ALSO called from the
                        // options arm in C#, `:47402`, so it is gated on the
                        // bestiary stop only — below.)
                        // A08-0135 — the emote wheel is `inFancyUI` too: layer
                        // 12 (`Main.cs:47386-47389`) stops the walk, so the
                        // layers 27/31/35 side effects must not run under it.
                        let layers_past_fancy_stop =
                            !self.bestiary_open && !self.ingame_options.open && !self.emotes.menu_open;
                        let craft_available = craft_raw_pre;
                        // The unified open-container state (`Player.chest`,
                        // `Player.cs:2876`/`:2878`/:2880) — the panel reads the
                        // player's fields now that one field covers every kind.
                        let panel_chest = player
                            .as_ref()
                            .map_or(crate::bank::CHEST_CLOSED, |p| p.chest);
                        let (panel_chest_x, panel_chest_y) =
                            player.as_ref().map_or((0, 0), |p| (p.chest_x, p.chest_y));
                        let tile_entity_anchor_in_use =
                            self.net_te_anchors.contains_key(&(self.local_id as u8));
                        // `flag9 = CreativeMenu.Enabled && !Blocked`
                        // (`Main.cs:42799`, `CreativeUI.cs:47-65`): the
                        // difficulty-3 player, unblocked, with the powers
                        // window up. `CreativeUI.Blocked` is true for ANY
                        // open container (`chest != -1`: -2 piggy bank ..
                        // -5 void vault) or a tile-entity anchor in use
                        // (`CreativeUI.cs:47-65`). Reads the frame-head
                        // `active_difficulty` snapshot (`Main.LocalPlayer.
                        // difficulty`, A09-0010) — a whole-`self` call
                        // conflicts with the live `gpu` borrow.
                        let journey_menu_enabled = active_difficulty == 3
                            && !ui::journey::blocked(
                                self.talk_npc.is_some(),
                                tile_entity_anchor_in_use
                                    || panel_chest != crate::bank::CHEST_CLOSED,
                                self.crafting_open,
                            )
                            && self.journey.enabled;
                        // `Recipe.UpdateRecipeList` (`Recipe.cs:230-259`) +
                        // its refocus tail (`:232-233`, `:257`,
                        // `TryRefocusingRecipe` `:477-495`): the RAW
                        // availableRecipe list rebuilds and the focus
                        // follows the recipe it pointed at. The C# runs it
                        // from TWO draw sites — the modern grid
                        // (`NewCraftingUI.Draw` → `UpdateContents` `:585`,
                        // while `NewCraftingUI.Visible`) AND the classic
                        // arm (`Main.cs:42800-42806`: only while
                        // `!InReforgeMenu && !tileEntityAnchor.InUse &&
                        // !flag9`, i.e. NOT while the crafting panel is
                        // visible and the closed grid is gated out). The
                        // classic pip-list DRAW (`CraftingUI.DrawRecipesList`,
                        // `Main.cs:42809`) stays unported — the modern grid
                        // replaces it (ANALYSIS "Crafting panel").
                        // A07-0033: layer 27 does not run past the layer-11/12
                        // stops, so neither does the refocus update.
                        if layers_past_fancy_stop
                            && (self.crafting_open
                                || (!self.in_reforge_menu
                                    && !tile_entity_anchor_in_use
                                    && !journey_menu_enabled))
                        {
                            // `Recipe.UpdateRecipeList`'s refocus tail: the
                            // old `availableRecipe[focusRecipe]` is followed
                            // into the rebuilt list and the snapshot replaced
                            // (c0981). Inlined over the disjoint fields —
                            // `craft_refocus_tail` takes `&mut self` and cannot
                            // run inside the destructure's live borrows.
                            if self.inventory_open {
                                let old_recipe = self
                                    .craft_last_available
                                    .get(self.focus_recipe.max(0) as usize)
                                    .copied()
                                    .unwrap_or(0);
                                self.focus_recipe = craft::try_refocusing_recipe(
                                    &craft_available,
                                    old_recipe,
                                    self.focus_recipe,
                                );
                                // A5 C0189: reuse the persistent snapshot buffer
                                // (clear + refill in place) instead of allocating
                                // a fresh Vec every drawn frame; skip entirely
                                // when the raw list is unchanged.
                                if self.craft_last_available.as_slice() != craft_available.as_slice() {
                                    self.craft_last_available.clear();
                                    self.craft_last_available.extend_from_slice(&craft_available);
                                }
                            }
                        }
                        // `NewCraftingUI.UpdateContents` (`:596-617`): the
                        // persistent `_filteredRecipes` list (synced before the
                        // field destructure, includes lapsed unavailable rows);
                        // the raw list above stays the focus/available index space.
                        // A5 C0189: borrow the persistent list directly (no
                        // per-frame clone).
                        let craft_shown: &[usize] = &self.craft_grid_shown;
                        // S1-W4-g81 residuals — `DrawInterface_31_BuilderAccToggles`
                        // (`Main.cs:46702-46705` → `DrawBuilderAccToggles(10, 77)`,
                        // `:48665-48916`): the wire-channel cycle column + the
                        // ruler/actuator/paint on/off rows + the block-replacer/
                        // torch-swap side icons. The layer rides between the
                        // hotbar (30) and the mouse text (33): A07-0167 — the
                        // call's UI quads are captured right after it and
                        // spliced into `draw_hud` at that seam (the call used to
                        // emit just before `draw_hud` and paint UNDER layers
                        // 25-30); the column's own `playerInventory` gate is
                        // inside.
                        // The click's sound-12 (`Main.cs:48725` etc.) plays here.
                        // (`builder_toggle_hover` is declared above the field
                        // destructure — the draw tail folds it into the
                        // `last_mouse_interface` latch.)
                        // A07-0033: layer 31 stops at the layer-11/12 stops
                        // (`Main.cs:47386-47389`, `:47405-47406`): no hidden
                        // toggle clicks / `Menu_Tick` while the bestiary or
                        // ingame options cover the HUD.
                        let builder_ui_start = renderer.ui.len();
                        if let Some(p) = player.as_mut().filter(|_| layers_past_fancy_stop) {
                            let (hovered, toggled, toggle_tick) =
                                ui::builder_toggles::draw_builder_acc_toggles_with_latch(
                                renderer,
                                lookups,
                                p,
                                &ui::builder_toggles::ToggleInputs {
                                    mouse: ui_mouse,
                                    screen: ui_screen,
                                    // a12-s20-3: `Main.mouseLeft &&
                                    // Main.mouseLeftRelease` (`:48706`) — the
                                    // frame-head latch snapshot
                                    // (`frame.rs:430`), NOT `mine_prev_down`,
                                    // which the sim tail has already cleared
                                    // by draw time.
                                    left_press: self.mine_down && self.capture_left_release,
                                    inventory_open: self.inventory_open,
                                    ignore_mouse_interface,
                                    pulse: ui::UiPulse {
                                        text: self.mouse_text_color as f32 / 255.0,
                                        cursor_scale: self.cursor.scale(),
                                        // The item-slot glow clocks (W4-g35);
                                        // the live player rides the `p` borrow.
                                        misc_counter: p.misc_counter,
                                        disco: self.disco,
                                        global_time: anim_time % 3600.0,
                                        item_anim_ticks: crate::ui::slot::item_animation_tick(),
                                        // `Main.ThickMouse` + `!Main.mouseItem.IsAir`
                                        // (`Main.cs:20203-20211`, K8-4).
                                        thick_mouse: ui::cursor::is_thick_mouse(
                                            settings.mouse_border_color,
                                        ),
                                        holding_item: !self.mouse_item.is_air(),
                                        ess_scale: self.ess_scale,
                                        g_fade: crate::item::main_g_fade(anim_time),
                                        inventory_back: self.inv_pulse.inventory_back(), inv_alpha: self.inv_pulse.inv_alpha(),
                                    highlight_new_items: settings.highlight_new_items,
                                    new_and_shiny: self.new_and_shiny,
                                        potion_delay: p.potion_delay,
                                        mana_potion_delay: p.mana_potion_delay,
                                        expert_mode: p.buffs.expert_mode,
                                        player_colors: ui::PlayerColors::from_player(Some(&*p)),
                                    },
                                },
                                &mut self.toggle_acc_hover,
                            );
                            // `Main.cs:48718` et al. — a builder-toggle hover
                            // sets `mouseInterface`, so the same press cannot
                            // also fire the held item. Applied after the player
                            // borrow ends.
                            builder_toggle_hover = hovered;
                            if toggled == Some(true) || toggle_tick {
                                self.audio.play_menu("Menu_Tick");
                            }
                        }
                        // A07-0167: park the layer-31 column quads for
                        // `draw_hud` (the call pushes only into `ui`: toggle
                        // icons, hover rings and the hover MouseText).
                        builder_acc_quads.extend(renderer.ui.drain(builder_ui_start..));
                        // `Main.cs:48718` et al. — a builder-toggle hover sets
                        // `mouseInterface`; the tail folds it into the
                        // `lastMouseInterface` latch (`:63515-63516`), where an
                        // unconditional recompute used to clobber it
                        // (a13-draw-07-2).
                        // `NewCraftingUI.OnActivate` (`:904`):
                        // `_selectedRecipeIndex = Main.numAvailableRecipes < 0
                        // ? null : Main.availableRecipe[Main.focusRecipe]` —
                        // the recipe-table index the grid's selection overlay
                        // marks. `UpdateContents` (`:618-629`) keeps it while
                        // the persistent lookup entry exists (even after its
                        // ingredients run out: SelectedEntry stays non-null
                        // with Available=false), clearing it only on a lookup
                        // miss or a station-filter rejection. `selected_recipe`
                        // is that persisted selection; deriving it from
                        // `available[focus_recipe]` retargeted the highlight
                        // and detail to another recipe when the selected one
                        // lapsed (A08-0015 / NewCraftingUI.cs:242-251).
                        let craft_selected = self.selected_recipe;
                        // A08-0139 — `Main.availableRecipe[Main.focusRecipe]` (the raw
                        // `recipe[]` index): the classic Guide slot's requirement line
                        // reads it (`Main.cs:42788` → `:43322`).
                        let craft_focus_recipe = craft_available
                            .get(self.focus_recipe.max(0) as usize)
                            .copied();
                        // The craft grid's scrollbar frame, in
                        // `UIScrollbar.DrawSelf`'s order (`:103-124`):
                        // `SetView`'s clamp rides every rebuild
                        // (`UIList.UpdateScrollbar` `:130-137`), the drag
                        // arm re-derives the position from the pointer
                        // (`:109-112`), then the handle hover latch with
                        // its enter-edge sound 12 (`:115-120`). The drag
                        // and the clamp only run while the bar can scroll
                        // (`AutoHide`'s `CanScroll` gate, `:105`); when it
                        // cannot scroll the hover latch is left untouched
                        // (C# only updates `_isHoveringOverHandle` inside the
                        // gate, `:105-121`).
                        // A07-0033: layer 27 scrollbar drag/hover/sound stops
                        // with the layer walk.
                        if layers_past_fancy_stop && self.crafting_open {
                            let cl = ui::crafting::layout_with_guide(
                                ui_screen,
                                ui::crafting::title_width_for(lookups, self.craft_filter.as_ref()),
                                false,
                                self.in_guide_craft_menu,
                            );
                            let content_h =
                                ui::crafting::grid_content_height(&cl, craft_shown.len());
                            self.craft_scroll = ui::char_select::clamp_scroll(
                                self.craft_scroll,
                                cl.list[3],
                                content_h,
                            );
                            if ui::char_select::scrollbar_attaches(cl.list[3], content_h) {
                                if let Some(offset) = self.craft_scroll_drag {
                                    self.craft_scroll = ui::crafting::scrollbar_drag(
                                        &cl,
                                        craft_shown.len(),
                                        offset,
                                        ui_mouse.y,
                                    );
                                }
                                let handle = ui::panel::scrollbar_handle_at(
                                    cl.scrollbar,
                                    cl.list[3],
                                    content_h,
                                    self.craft_scroll,
                                );
                                let hovering = ui::in_rect(ui_mouse, handle);
                                if hovering && !self.craft_scroll_hover {
                                    self.audio.play_menu("Menu_Tick"); // `:119`
                                }
                                // `UIScrollbar._isHoveringOverHandle` is a
                                // pure handle-hover latch (`:116-121`); the
                                // drag enters only the handle tint
                                // (`_isDragging || _isHoveringOverHandle`,
                                // `:122`), applied at the `draw_hud` call.
                                self.craft_scroll_hover = hovering;
                            }
                        }
                        // The nearby-chests toggle's hover cue
                        // (`CraftingUI.DrawCraftFromNearbyChestsToggle`,
                        // `:354`'s `DoStatefulTickSound(ref
                        // Main.nearbyCraftingMouseOver, flag)`): the latch
                        // follows the ±15 px hover square, the enter edge
                        // plays sound 12 (`Main.cs:3244`). The C# runs it in
                        // BOTH states: `NewCraftingUI.DrawChildren` while the
                        // panel is open and `Main.DrawInventory`
                        // (`Main.cs:42824`) while it is closed, so the
                        // latch follows the drawn centre. The closed toggles
                        // are hidden by the `!InReforgeMenu &&
                        // !tileEntityAnchor.InUse && !flag9` gate
                        // (`Main.cs:42804`); the C# leaves
                        // `Main.nearbyCraftingMouseOver` untouched when the
                        // toggle is not drawn (no reset path; only the
                        // world-load clear at `Main.cs:3437`), so the latch
                        // is NOT cleared here either.
                        let inventory_toggles_visible = layers_past_fancy_stop
                            && self.inventory_open
                            && !self.in_reforge_menu
                            && !tile_entity_anchor_in_use
                            && !journey_menu_enabled;
                        if layers_past_fancy_stop && self.crafting_open {
                            // `CraftingUI.cs:339`: the hover flag ends
                            // `&& !PlayerInput.IgnoreMouseInterface`; the
                            // guide menu never draws the nearby toggle
                            // (`NewCraftingUI.cs:496`).
                            let nearby_hover = !ignore_mouse_interface
                                && !self.in_guide_craft_menu
                                && ui::crafting::nearby_toggle_hit(
                                    ui_screen,
                                    ui_mouse,
                                    craft_toggle_shift,
                                );
                            if ui::crafting::stateful_tick_sound(
                                &mut self.nearby_crafting_mouse_over,
                                nearby_hover,
                            ) {
                                self.audio.play_menu("Menu_Tick");
                            }
                        } else if inventory_toggles_visible {
                            let nearby_hover = !ignore_mouse_interface
                                && ui::crafting::inventory_nearby_toggle_hit_for(
                                    ui_screen,
                                    ui_mouse,
                                    self.in_guide_craft_menu,
                                );
                            if ui::crafting::stateful_tick_sound(
                                &mut self.nearby_crafting_mouse_over,
                                nearby_hover,
                            ) {
                                self.audio.play_menu("Menu_Tick");
                            }
                        }
                        // The debug cheat-sheet panel — drawn before the
                        // cursor (the cursor is the last interface element,
                        // `Main.cs:44939`), so the pointer stays on top.
                        #[cfg(feature = "debug")]
                        if self.debug_panel.open {
                            crate::debug_panel::draw(
                                renderer,
                                lookups,
                                ui_screen,
                                &self.debug_panel,
                                npcs,
                                world,
                                self.stepper.paused,
                                player.as_ref().is_some_and(|p| p.debug_god_mode),
                                rain.is_raining(),
                                sandstorm.happening,
                            );
                        }
                        // `Main._framesWithRespawnSkipAvailable` (`Main.cs:
                        // 46513-46548`): ticks inside `DrawDeathText` — up while
                        // the skip is allowed, zeroed otherwise. K10-12.
                        // A07-0033: layer 35 stops at the layer-11/12 stops,
                        // so the counter must not ripen behind the bestiary or
                        // the ingame options window.
                        if layers_past_fancy_stop
                            && player.as_ref().is_some_and(|p| p.hp <= 0 && !self.hide_ui)
                        {
                            if self.respawn_skip_available {
                                self.respawn_skip_frames =
                                    self.respawn_skip_frames.saturating_add(1);
                            } else {
                                self.respawn_skip_frames = 0;
                            }
                        }
                        // Layer 35 (`Main.cs:46488-46554`), passed into the
                        // HUD so it draws before the layer-36 cursor.
                        let death = player
                            .as_ref()
                            .filter(|p| p.hp <= 0 && !self.hide_ui)
                            .map(|p| ui::DeathScreen {
                                death_text: self.death_text.as_str(),
                                lost_coins: self.lost_coins,
                                lost_coin_string: self.lost_coin_string.as_str(),
                                respawn_timer: p.respawn_timer,
                                skip_frames: self.respawn_skip_frames,
                                immune_alpha: p.immune_alpha,
                                // A08-0132: the local `Player` carries no
                                // `spectating` field (spectate camera unported).
                                spectating: false,
                            });
                        // `Main.Difficulty` (`Main.cs:2905-2925`):
                        // `GameDifficultyLevel.Classic` 1, Expert 2, Master 3,
                        // the Journey override `_gameModeDifficultyOverride`
                        // as-is (`UpdateCreativeGameModeOverride`,
                        // `:17569-17580`), +1 for `getGoodWorld` (FTW) — the
                        // legendary 4. K10-31, c0148.
                        let difficulty = hud_difficulty(
                            world.game_mode,
                            self.game_mode_difficulty_override,
                            world
                                .seeds
                                .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY),
                        );
                        // S1-W4-g81 residuals — `Main.ItemIconCacheVerification`
                        // (`Main.cs:46201`, the head of `DrawInterface_40`; the
                        // call at `:46226`): the
                        // linger's per-draw decay runs BEFORE the icon pass reads
                        // `_itemIconCacheTime` for flag2 (`:46227`), so a >4 px move or a
                        // selected-item change zeroes here and the stale icon is
                        // not drawn for one extra frame (a13-draw-06-2). Calls
                        // the shared `item_icon_cache_verify` (over disjoint
                        // fields — a whole-`self` method cannot run inside the
                        // destructure's live borrows) so the cache witnesses
                        // exercise the same `:47761-47779` predicate.
                        // `Main.cs:47765` reads `MouseScreen` under
                        // `SetZoom_UI` — the logical `ui_mouse`, not the raw
                        // winit position (a13-mod-03-3).
                        // A07-0033 / `Main.cs:47386-47389`: the bestiary stop
                        // returns at layer 12, so layer 40 never runs and the
                        // linger does not decay. The options arm DOES call
                        // `DrawInterface_40_InteractItemIcon` explicitly
                        // (`:47402`) — keep it running under options.
                        if !self.bestiary_open {
                            crate::app::item_icon_cache_verify(
                                &mut self.item_icon_cache_time,
                                self.item_icon_cache_pos,
                                self.item_icon_cache_kind,
                                ui_mouse,
                                inventory[*selected].kind,
                            );
                        }
                        // `ChatManager.WaveColor` reads the live
                        // `Main.mouseTextColor` (`ChatManager.cs:37-42`); the
                        // monitor carries it into the pure draw.
                        self.chat.wave_color = self.mouse_text_color;
                        // c1743 — `Main.DrawFPS`'s DoDraw batch (`Main.cs:
                        // 64117-64121`, inside `if (!hideUI)` `:64039`) runs
                        // BEFORE `DrawInterface` (`:64143`) and before the
                        // `!mapFullscreen` gate (`:64139`), so the fps line is
                        // hoisted above the HUD/front branches (it draws under
                        // the layer-12 fancy overlays and an in-world keyboard
                        // too); the menu/front `(4, 4)` copy rides the same
                        // block, and the fullscreen map keeps its own copy in
                        // the map tail (`:63864`).

                        if *debug {
                            draw_debug(
                                renderer,
                                ui_screen,
                                tile_stats,
                                frame_history,
                                *camera,
                                *zoom,
                                *last_stats,
                                world,
                                *atlas_stats,
                                gpu,
                                dt,
                                params.sky,
                                debug_cache,
                                style.mode.label(),
                                player.as_ref(),
                                npcs.len(),
                                liquids.active_len(),
                                rain.visual_alpha(),
                                rain.drop_count(),
                                // W4-g11: the flakes are the shared pool's live
                                // type-76 population (`Main.snowing`'s spawns).
                                crate::minecart::live_type(dust, 76),
                            );
                        }

                        // `WorldUpdateStepper.DrawHUD` (`Main.cs:64120`, the
                        // UIScale batch after DrawFPS; `WorldUpdateStepper.cs:51-57`):
                        // the `Updates Since Paused` border string, bottom-right at
                        // `ScreenSize - (5, 22)` with anchorx 1 — the right edge sits
                        // at `screen.x - 5`. The guard is the stepper's own `Paused`
                        // (`:53-54`), so it draws while stepper-paused regardless of
                        // `game_paused`; `Color.White` at scale 1. `Main.cs:64118-64120`
                        // sits inside the `!Main.hideUI` block (`:64039`), so F11
                        // suppresses it (c1749).
                        if !self.hide_ui {
                            if let Some(text) = self.stepper.hud_text(self.game_update_count) {
                                let w = hud_text_width(renderer, lookups, &text, 1.0);
                                border_string(
                                    renderer,
                                    lookups,
                                    ui_screen.x - 5.0 - w,
                                    ui_screen.y - 22.0,
                                    [1.0, 1.0, 1.0, 1.0],
                                    &text,
                                );
                            }
                        }
                        // A07-0161 / `Main.cs:64124-64137`: the `BlackFadeIn`
                        // overlay sits inside `if (!hideUI)` (`:64039`) after
                        // the combat/popup text (`:64045-64113`) and the
                        // net/FPS/stepper HUD (`:64117-64120`), right before
                        // `DrawInterface` (`:64143`). `draw_black_fade` also
                        // does the `BlackFadeIn -= 25` decrement, so F11
                        // freezes the fade instead of advancing it unseen.
                        if !self.hide_ui {
                            crate::render::screen_fx::draw_black_fade(
                                renderer,
                                screen,
                                black_fade_in,
                            );
                        }
                        // a13-world-01-2 — `PrepareText`'s local
                        // `chatTextToShow` (`NPCChatPanel.cs:191-206`): the
                        // Dryad cola reminder is display-only. Hoisted so the
                        // HUD call's `&mut self.<field>` args do not conflict.
                        let chat_display_text = self
                            .chat_text_override
                            .clone()
                            .unwrap_or_else(|| self.npc_chat_text.clone());
                        // c22830 — `NPCChatPanel.Close`'s `Main.npcChatText = ""`
                        // (`NPCChatPanel.cs:54-57`, `:267-276`) runs inside the
                        // dialog draw: `draw_hud` raises this flag when the
                        // dialog gate passes but `CanHoldConversation` fails.
                        let mut close_chat_text = false;
                        // `NPCChatPanel.cs:253` — the sign editor's
                        // `SetIMEPanelAnchor(vector2 + (0, 54), 0)` target,
                        // recorded by `draw_hud`'s `npc_chat::draw_panel` call.
                        let mut sign_ime_anchor: Option<(f32, f32)> = None;
                        // `Main.SmartCursorIsUsed` (`Main.cs:2889`, `:46478-46480`):
                        // the smart-select cursor and its `Cursors[12]` ring.
                        let smart_cursor = smart_cursor_pre;
                        // `DrawInterface_20_MultiplayerPlayerNames`
                        // (`Main.cs:46960-46963`, layer 1): the multiplayer team
                        // name plates now draw in the pre-HUD pass above (before
                        // the house banners / layers 13-16), A07-0168.
                        ui::draw_hud(
                            renderer,
                            *camera,
                            *zoom,
                            ui_screen,
                            lookups,
                            inventory,
                            &self.favorite_slots,
                            &self.equip,
                            self.equip_page,
                            *selected,
                            // `Player.selectedItemState.HasActiveOverride`
                            // (`Player.cs:428`, tested at `:438`; c1749).
                            self.selection.has_active_override(),
                            // `Player.selectedItemState.Hotbar`
                            // (`Player.cs:472-475`).
                            self.selection.hotbar,
                            &self.hotbar_scales,
                            &npcs[..],
                            &self.house_banners,
                            // A07-0029: `banner_at` (right-click) hit-tests the
                            // physical pointer against the physical banner boxes;
                            // hand the same pointer to the hover-tip pass.
                            self.mouse_pos,
                            player.as_ref(),
                            boss,
                            // `BigProgressBarSystem.ShowText` (`ShowBossBarHealthText`,
                            // `BigProgressBarSystem.cs:231`/`:236`): the gate on the
                            // boss bar's numbers (`BigProgressBarHelper.cs:53-55`).
                            settings.boss_bar_text,
                            difficulty,
                            self.inventory_open,
                            self.crafting_open,
                            self.in_guide_craft_menu,
                            tile_entity_anchor_in_use,
                            self.craft_filters.active_flags(),
                            // `NewCraftingUI._filter`: the open station filter.
                            self.craft_filter.as_ref(),
                            &self.mouse_item,
                            // `Main.FakeCursorItem` → `MouseDisplayItem`
                            // (`Main.cs:3167-3177`).
                            &self.fake_cursor,
                            ui_mouse,
                            &self.cursor,
                            settings.mouse_border_color,
                            smart_cursor,
                            &craft_available,
                            craft_shown,
                            &craft_owned_pre,
                            // `Main.guideItem` (`NewCraftingUI.cs:441-448`).
                            &self.guide_item,
                            craft_env_pre.as_ref(),
                            craft_selected,
                            craft_focus_recipe,
                            // `Main.inventoryBack` when the crafting grid
                            // draws: Interface Logic 2 pulses `invAlpha`
                            // 180..240 by 0.2/tick (`Main.cs:46921-46934`,
                            // ticked in the per-frame animation block above)
                            // — the byte colour, no more midpoint stand-in.
                            self.inv_pulse.inventory_back(),
                            self.craft_scroll,
                            // `UIScrollbar.cs:122`: handle tint is
                            // `_isDragging || _isHoveringOverHandle`; the
                            // stored latch is pure hover (c1733-c1735).
                            self.craft_scroll_hover || self.craft_scroll_drag.is_some(),
                            settings.craft_from_nearby_chests,
                            hud_pulse,
                            m_h,
                            self.map_style,
                            // `Main.mapEnabled` (`Main.cs:41056`): the map-style
                            // icon row draws only while the map is enabled (B4).
                            settings.map_enabled,
                            self.bestiary_open,
                            self.bestiary_selected,
                            &self.bestiary_ui,
                            &self.bestiary,
                            &mut self.chat,
                            &self.emotes,
                            // BUG-11: the in-game options window's state
                            // (`Main.ingameOptionsWindow`) — the Settings button
                            // and the panel draw over the open inventory.
                            Some((settings, &self.ingame_options)),
                            self.shop_npc.map(|_| {
                                (
                                    self.shop_stock.as_slice(),
                                    // `Main.cs:41793` — the chrome reads the
                                    // LATCHED `currentShoppingSettings.
                                    // PriceAdjustment`, not the shop-open
                                    // `shop_mood` capture (the buy-lane
                                    // repoint, research/240).
                                    self.shopping_settings.price_adjustment,
                                    self.discount_available,
                                )
                            }),
                            // W4-f28 — the shop price row's session inputs:
                            // `ItemSlot.ShiftInUse` (the pressed-codes set,
                            // the clicks.rs:41 shape) + the sellback memo.
                            self.shop_npc.map(|_| ui::ShopTooltipState {
                                shift_in_use: self.keys.contains(&winit::keyboard::KeyCode::ShiftLeft)
                                    || self.keys.contains(&winit::keyboard::KeyCode::ShiftRight),
                                sellback: &self.shop_sellback,
                            }),
                            // `ChestUI.Draw`'s state (`Main.player[myPlayer].chest`
                            // + the statics) — the plan-amendment insertion
                            // (#10): the disjoint `App` fields the panel reads
                            // and animates per frame. The unified open state is
                            // `Player.chest` (M3-CHEST-INT) — `panel_chest`
                            // carries the full index space; the panel itself is
                            // the world-chest surface (the `>= 0` gate in
                            // `ui::chest::draw`, the STORE-1 two-panel shape).
                            ui::chest::PanelState {
                                chest: panel_chest,
                                origin: (panel_chest_x, panel_chest_y),
                                crafting_open: self.crafting_open,
                                tile: world
                                    .tile(panel_chest_x, panel_chest_y)
                                    .filter(|t| t.active())
                                    .map(|t| (t.kind, t.frame_x)),
                                slots: (panel_chest > -1)
                                    .then(|| {
                                        crate::chest::chest_slots(
                                            &self.world_chests,
                                            panel_chest as usize,
                                        )
                                    })
                                    .flatten(),
                                editing: chest_editing,
                                name: &chest_stored_name,
                                max_items: chest_max_items,
                                edit_text: &chest_edit_text,
                                blinker: &mut self.text_blinker,
                                scroll_row: &mut self.chest_scroll_row,
                                button_scales: &mut self.chest_button_scales,
                                button_hovered: &mut self.chest_button_hovered,
                                // W4-g56 — the world-chest glow (context 3).
                                glow: Some(&self.slot_glow),
                                audio: &mut self.audio,
                                coin_slot: &mut self.coin_slot,
                            },
                            // A08-0369 — `NPCChatPanel`'s own private
                            // `textBlinkerCount/State` (`NPCChatPanel.cs:20-22`,
                            // `:256-260`), disjoint from `App::text_blinker`.
                            &mut self.npc_chat_blinker,
                            self.in_reforge_menu.then(|| {
                                let cost = self
                                    .reforge_slot
                                    .kind
                                    .gt(&0)
                                    .then(|| {
                                        crate::shop::reforge_cost(
                                            crate::prefix::prefixed_stats(
                                                self.reforge_slot.kind,
                                                self.reforge_slot.prefix,
                                            )
                                            .map(|s| s.value)
                                            .unwrap_or(0),
                                            self.reforge_slot.count.max(1),
                                            // `Main.cs:41591` — the LATCHED
                                            // `currentShoppingSettings.
                                            // PriceAdjustment`, the same
                                            // value the charge reads
                                            // (`reforge_click`).
                                            self.shopping_settings.price_adjustment,
                                            self.discount_available,
                                        )
                                    })
                                    .unwrap_or(0);
                                (
                                    &self.reforge_slot,
                                    cost,
                                    self.reforge_scale,
                                    self.mouse_reforge,
                                    // A08-0157 — `Main.reforgeItem.favorited`.
                                    self.reforge_favorite,
                                )
                            }),
                            // W4-d122: the savings coin machine rides
                            // `chest_panel.coin_slot` (the ONE
                            // `App.coin_slot`; a second `&mut` would alias).
                            // `ItemSlot._customCurrencyForSavings` — the
                            // medal-savings latch (`ItemSlot.cs:308`).
                            &mut self.custom_currency_for_savings,
                            player.as_ref().and_then(|p| {
                                crate::bank::bank_for_chest(p.chest)
                                    .map(|bi| (&p.banks[bi][..], p.chest))
                            }),
                            // W4-g56 — the void vault's favorite bits ride
                            // the draw (context 32's `Inventory_Back19`).
                            player.as_ref().and_then(|p| {
                                (p.chest == -5).then_some(&p.vault_favorites)
                            }),
                            // W4-g56 — the chest-glow state (contexts 3/4/32).
                            Some(&self.slot_glow),
                            // `Main.DrawPVPIcons`'s state (`Main.cs:43787`): the
                            // net-mode / team-based-spawns gates, the local
                            // player's `hostile` + `team` and `Main.teamCooldown`.
                            &pvp_icon_state,
                            // `Player.hideVisibleAccessory` (`Player.cs:1708`): the
                            // accessory visible/hidden ticks in `DrawInventory`
                            // (`Main.cs:41425-41460`).
                            &hide_visible_accessory,
                            // The misc-page ticks (`Main.cs:41226-41283`).
                            &hide_misc,
                            unlocked_super_cart,
                            enabled_super_cart,
                            // The quick-stack/sort buttons (`Main.cs:41833-41897`).
                            settings.stack_to_chests_mode as u8,
                            &mut self.all_chest_stack_hover,
                            &mut self.inventory_sort_hover,
                            // The hotbar-lock + builder-accessory icons
                            // (`Main.cs:42479-42596`, W4-g21 batch 5).
                            hb_locked,
                            unlocked_biome_torches,
                            using_biome_torches,
                            tile_replacement_enabled,
                            info_acc_mech_show_wires,
                            ruler_line,
                            ruler_grid,
                            auto_actuator,
                            auto_paint,
                            &mut self.hotbar_lock_hover,
                            &mut self.toggle_acc_hover,
                            // The buff bar (`Main.DrawInterface_Resources_Buffs`).
                            &mut self.buff_alpha,
                            &mut self.buff_removals,
                            buff_right_click,
                            vampire_seed,
                            // `Player.HasNPCBannerBuff`'s table — the Monster
                            // Banner's hover list (`Main.cs:21360-21388`).
                            &self.scene_metrics.npc_banner_buff,
                            // `Main.mouseNPCIndex/mouseNPCType` — the carried
                            // housing head (`Main.cs:45200-45216`).
                            ui::housing::MouseNpc {
                                index: self.mouse_npc_index,
                                ty: self.mouse_npc_type,
                            },
                            // The town-chatter UI (S1-E-10b) — the panel
                            // draws while the talk latch holds; the sign
                            // half (W4-f22) rides the same panel.
                            self.talk_npc,
                            // a13-world-01-2 — `PrepareText`'s local
                            // `chatTextToShow`: the Dryad cola reminder is a
                            // display-only override of `Main.npcChatText`.
                            &chat_display_text,
                            // c22830 — `NPCChatPanel.Close`'s `Main.npcChatText
                            // = ""` (`NPCChatPanel.cs:54-57`, `:267-276`).
                            &mut close_chat_text,
                            // `Main.cursorOverride` — the shift-hover sell/
                            // trash/transfer cursor (W4-e19).
                            self.cursor_override,
                            // W4-g79 — the cursor interact-icon pass's world
                            // (the biome hold-style conversions).
                            world,
                            // S1-W4-g81 — the 10-frame cache linger pair
                            // (the batch-H keep-one compose).
                            (self.item_icon_cache_kind, self.item_icon_cache_time),
                            // `GUIChatDraw`'s sign gate + the panel's own
                            // blinker (`Main.cs:46713`, `NPCChatPanel.cs:
                            // 254-261`).
                            player.as_ref().is_some_and(|p| p.sign >= 0),
                            sign_editing,
                            chest_editing,
                            &mut sign_ime_anchor,
                            // `Main.signBubble`/`signX`/`signY` — the
                            // placed-sign bubble anchor (W4-f22).
                            self.sign_bubble.then_some((self.sign_x, self.sign_y)),
                            // `Main.signHover`'s record text — the hover
                            // tooltip's preview (W4-f22). Reads the
                            // destructured `world` binding (the `self.world`
                            // field is already borrowed by the draw site).
                            (self.sign_hover >= 0)
                                .then(|| {
                                    tr_core::wld::sections::signs::get(
                                        &world.signs,
                                        self.sign_hover as usize,
                                    )
                                    .map(|s| s.text.as_str())
                                })
                                .flatten(),
                            // `Main.LocalPlayer.difficulty` (`Main.cs:21736`):
                            // the research rows' gate (0 softcore .. 3
                            // Journey) + the live sacrifice tracker,
                            // independent of `CreativeUI.Blocked` below.
                            active_difficulty,
                            &self.research,
                            // `ItemSlot.ShiftInUse` (`ItemSlot.cs:300-310`):
                            // the live pressed shift, shop or not.
                            self.keys.contains(&winit::keyboard::KeyCode::ShiftLeft)
                                || self.keys.contains(&winit::keyboard::KeyCode::ShiftRight),
                            // The Journey powers menu (W4-c24) —
                            // `CreativeUI.Draw`'s gate (`CreativeUI.cs:98-102`):
                            // the difficulty-3 player, unblocked. `active_difficulty`
                            // (frame-head snapshot of `active_player_difficulty`,
                            // A09-0010) also holds for a `.plr`-loaded card after
                            // `swap_world`, where `session_draft` is None.
                            (active_difficulty == 3
                                && !ui::journey::blocked(
                                    self.talk_npc.is_some(),
                                    tile_entity_anchor_in_use
                                        || panel_chest != crate::bank::CHEST_CLOSED,
                                    self.crafting_open,
                                ))
                                .then(|| {
                                    (
                                        &self.journey,
                                        &self.research,
                                        &self.creative_powers,
                                        (
                                            wind.speed_current,
                                            wind.speed_target,
                                            rain.cloud_alpha(),
                                            rain.max_raining(),
                                        ),
                                        // `Main.netMode` + `Main.countsAsHostForGameplay[Main.myPlayer]`
                                        // (`CreativePowersHelper.IsAvailableForPlayer`).
                                        (
                                            crate::bug_net::role_net_mode(&self.net),
                                            self.counts_as_host,
                                        ),
                                        // A08-0057: `PlayerInput.IgnoreMouseInterface`
                                        // (snapshotted above the field destructure).
                                        ignore_mouse_interface,
                                    )
                                }),
                            // `Player.CurrentLoadoutIndex` (`Player.cs:3207`) +
                            // the loadout-change flash (`ItemSlot.cs:2786-2791`)
                            // + the hovered-button latch (`Main.cs:41990`).
                            player.as_ref().map_or(0, |p| p.current_loadout_index),
                            ui::inventory::loadout_flash(
                                self.loadout_change_time,
                                self.time_for_visuals as f32,
                                settings.flashy_effects_interface,
                            ),
                            &mut self.loadout_mouse_over,
                            self.equip_share_flags,
                            // W4-f28 — the tooltip's world/session gates.
                            ui::tooltip_lines2::TooltipWorld {
                                expert_mode: player
                                    .as_ref()
                                    .map_or(false, |p| p.buffs.expert_mode),
                                downed_plant_boss: world.downed_plant_boss,
                                // `Player.downedDD2EventAnyDifficulty` (`Player.cs:1900`);
                                // `Main.cs:21405` reads the persistent per-player flag
                                // (`:24629-24632` latches it from `DD2Event.
                                // DownedInvasionAnyDifficulty` = T1 ‖ T2 ‖ T3), NOT
                                // the world getter (c1753).
                                downed_dd2_any: player
                                    .as_ref()
                                    .is_some_and(|p| p.downed_dd2_any_difficulty),
                                tenth_anniversary: world
                                    .seeds
                                    .contains(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY),
                                get_good_world: world
                                    .seeds
                                    .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY),
                                // `SpecialSeedFeatures.Mechdusa`
                                // (`SpecialSeedFeatures.cs:119-129`).
                                mechdusa: world.seeds.contains(tr_core::seeds::SeedFlags::REMIX)
                                    && world
                                        .seeds
                                        .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY),
                                // `Main.npcShop > 0` — filled at the draw site
                                // from the shop panel's presence.
                                npc_shop: false,
                                master_color: self.master_color,
                                disco: self.disco,
                            },
                            // `ReportHappiness.Condition`
                            // (`NPCInteractions.cs:291-298`).
                            !crate::happiness::can_show_homeless_text(
                                self.talk_npc.and_then(|i| npcs.get(i)),
                            ) && !self.shopping_settings.happiness_report.is_empty(),
                            // The chat portrait (W4-g58 retire): the hop
                            // clock (`&mut`; `Main.cs:40335` reads THEN
                            // increments inside `draw_portrait` after its
                            // gates), the `DialoguePortraitPreference`
                            // setting and the Zoologist lycanthrope predicate.
                            &mut self.npc_chat_portrait_frame_counter,
                            settings.portrait_preference as u8,
                            crate::happiness::should_bestiary_girl_be_lycantrope(
                                world.blood_moon,
                                world.day_time,
                                world.moon_phase,
                            ),
                        // W4-f30 — the Dryad's Purify button gate.
                            crate::dryad_stardew::can_dryad_play_stardew_animation_slot(
                                inventory.get(*selected),
                                self.talk_npc.and_then(|i| npcs.get(i)),
                            ),
                            // `Main.item[]` — the world-hover item walk.
                            items,
                            // `Main.hideUI` — always false at this sole call
                            // site (the enclosing branch is gated
                            // `!self.hide_ui`, `Main.cs:64039`); kept for the
                            // `draw_hud` seam (c0151).
                            self.hide_ui,
                            self.cursor_item_icon_enabled,
                            // W4-g86 research/244 phase 1 — the layer-40 ID
                            // override state (`Player.cs:1852-1858`).
                            (
                                self.cursor_item_icon_id,
                                self.cursor_item_icon_push,
                                self.cursor_item_icon_reversed,
                                self.cursor_item_icon_text.as_str(),
                            ),
                            // The layer-40 head gate (`Main.cs:45039`): the
                            // NPC-hover bubble pick (`Main.HoveringOverAnNPC`
                            // via the port's `npc_chat::bubble_npc` stand-in)
                            // OR `Player.mouseInterface` — the minimap button
                            // (`MinimapFrame.cs:164`), the closed hotbar hover
                            // (`ItemSlot.Handle`) and the OPEN panels
                            // (inventory grid/chest/bank/craft, the review e1
                            // P2 gap) via `mouse_interface_now()`.
                            {
                                let mouse_world = Vec2::new(
                                    (self.mouse_pos.x - screen.x * 0.5) / *zoom + camera.x,
                                    (self.mouse_pos.y - screen.y * 0.5) / *zoom + camera.y,
                                );
                                ui::npc_chat::bubble_npc(
                                    &npcs[..],
                                    player.as_ref(),
                                    lookups,
                                    mouse_world,
                                    mouse_interface_now,
                                )
                                .is_some()
                                    || mouse_interface_now
                                    // c22865 — the closed-hotbar hover only claims
                                    // the mouse when `GUIHotbarDrawInner`'s gates
                                    // allow it (`Main.cs:44762`: `!hbLocked &&
                                    // !IgnoreMouseInterface && !controlTorch &&
                                    // !channel`) and the row is actually drawn
                                    // (`:44733` skips the hardcore ghost; the
                                    // layer-11 options stop skips layer 30), matching
                                    // `closed_hotbar_hover` in `ui::draw_hud`.
                                    || (!self.inventory_open
                                        && !self.ingame_options.open
                                        && !player.as_ref().is_some_and(|p| p.ghost)
                                        && !ignore_mouse_interface
                                        && !player.as_ref().is_some_and(|p| {
                                            p.hb_locked || p.control_torch || p.channel
                                        })
                                        && ui::tooltip::hovered_slot(
                                            ui_mouse,
                                            &self.hotbar_scales,
                                            inventory,
                                        )
                                        .is_some())
                            },
                            // W4-g50: the emote-bubble anchors (local slot id,
                            // peer snapshots, projectile pool) — the three
                            // bindings the union restored to `draw_hud`.
                            self.local_id,
                            remote_players,
                            projectiles,
                            // K10-7: with a fancy overlay open the cursor is
                            // re-painted at the end of the interface pass
                            // (vanilla's `IngameFancyUI.Draw` /
                            // `Main.DrawCursor` tail).
                            fancy_ui_open,
                            // K10-6: the world-anchored HUD elements divide
                            // their zoom by this (see `draw_hud`'s `ui_scale`).
                            ui_scale,
                            self.minimap_hover.is_some(),
                            death,
                            // c22256 - `PlayerInput.IgnoreMouseInterface`.
                            ignore_mouse_interface,
                            // `Main.LocalPlayerHasPendingInventoryActions()`
                            // (`Main.cs:43731-43738`; c0743).
                            self.fake_cursor.item_type() != 0,
                            // `Main.CaptureModeDisabled` (`Main.cs:293`): the
                            // page-tab 3 hover label (`Main.cs:42254`).
                            self.capture.capture_mode_disabled,
                            // `Player.mouseInterface` (`Main.cs:44200`): the
                            // hover chat-bubble pick's gate (`HoverOverNPCs`).
                            mouse_interface_now,
                            // `GlyphTagHandler.GlyphStyle` (`Main.cs:4621`):
                            // the chat `[g:N]` glyph row (-1 auto).
                            settings.glyph_style,
                            // A08-0016 — `Main.Achievements` and the
                            // `Main.achievementAdvisorMouseOver` hover latch
                            // (`UI/AchievementAdvisor.cs:75`, `:167-183`).
                            &self.achievements,
                            &mut self.achievement_advisor_mouse_over,
                            // A08-0013 — `DrawInterface_21_HairWindow` →
                            // `DrawHairWindow` (`Main.cs:46952-46958`,
                            // `:44856-45293`): the hair previews read
                            // `player_assets`, the state snapshot the
                            // `hair_window::frame_tick` half produced this frame.
                            player_assets,
                            ui::hair_window::HairWindowDrawState {
                                open: self.hair_window,
                                hair_start: self.hair_start,
                                h_bar: self.hair_h_bar,
                                s_bar: self.hair_s_bar,
                                l_bar: self.hair_l_bar,
                                buy_hover: self.hair_buy_hover,
                                cancel_hover: self.hair_cancel_hover,
                                grab_slider: self.hair_grab_slider,
                                old_hair_style: self.old_hair_style,
                                old_hair_color: self.old_hair_color,
                                discount_available: self.discount_available,
                                price_adjustment: self.shopping_settings.price_adjustment,
                            },
                            // A07-0167: layer-31 builder-toggle quads, spliced
                            // between the hotbar (30) and the mouse text (33).
                            builder_acc_quads,
                            // A08-0118 — `BirthdayParty.PartyIsUp`: the
                            // CloseUp/FullBodyRetro portrait dummy's party hat
                            // (`Main.DrawNPCExtras` `:27601` via
                            // `DrawNPCDirect` `:26897-26900`).
                            crate::world_events::party_is_up(&self.world_events),
                            // A08-0152 — `TryAddCoins` (`NPCInteractions.cs:238-243`,
                            // `:263-268`): `Main.GetNurseHealCost()` and the latched
                            // `currentShoppingSettings.PriceAdjustment`.
                            npc_chat_nurse_cost,
                            npc_chat_price_adjustment,
                            // A08-0356 — the layer-31 builder-toggle hover
                            // (`Main.cs:48718-48720` et al.): raises
                            // `mouseText` and `mouseInterface` in `draw_hud`.
                            builder_toggle_hover,
                        );
                        self.sign_ime_anchor = sign_ime_anchor;
                        // c22830 — `NPCChatPanel.Close` (`NPCChatPanel.cs:54-57`,
                        // `:267-276`): the draw's `CanHoldConversation` false arm
                        // cleared `Main.npcChatText` and reset `_lastHovered`.
                        if close_chat_text {
                            self.npc_chat_text.clear();
                            self.npc_chat_last_hovered = -1;
                        }
                        // `CoinSlot.UpdateSlotAnims()` (`Main.cs:46100`, S1-H-9):
                        // the coin cells' animation clocks step per frame after
                        // the interface layers draw (c0152; the bestiary /
                        // in-world-keyboard arm below covers the frames that
                        // skip this branch).
                        self.coin_slot.update_slot_anims();
                        // `Main.DrawNPCPortrait` (`Main.cs:41388-41405`): the
                        // hop counter's read-then-increment
                        // (`int num = npcChatPortraitFrameCounter++;` at
                        // `:41405`) now lives INSIDE `draw_portrait`
                        // (`ui::chat_portrait`), after the Disabled/provider/
                        // texture gates, and only on frames where `draw_hud`
                        // actually reaches the panel draw (`GUIChatDraw`'s gate).
                        // No separate tick here: panel-not-drawn / gated frames
                        // must not advance the counter.
                        // K10-12: the death text moved into `draw_hud` (layer
                        // 35, before the layer-36 cursor); the respawn-skip
                        // counter ticks just before the call.
                        // K10-11: the invasion bar draws at layer 15, before the
                        // minimap and the HUD (moved above, next to the boss bar).
                    } else if let Some(menu) = menu.as_mut() {
                        // A07-0035 / `Main.cs:50242` + `:52438-52444`: with
                        // the achievements screen open in the menu
                        // (`menuMode == 888`) the legacy `menuMode == 0` rows
                        // are not drawn — only the logo/version chrome below
                        // and the overlay after this branch.
                        menu.draw(
                            renderer,
                            lookups,
                            ui_screen,
                            menu_live_pointer,
                            dt,
                            ui_scale,
                            bg_zoom,
                            !self.achievements_open,
                        );
                        // W4-g23 — the chrome-pass cue drain: `DrawMenu`'s
                        // draw-time slider-block `PlaySound`s (the colour-
                        // focus tick `Main.cs:51276`, the volume-bar hover
                        // tick `:51575`) queue on the menu because the draw
                        // half cannot borrow `Audio`; they play here, in
                        // C# statement order, right after the draw. Union
                        // contract: the ACTIVATION cues (row clicks/keys —
                        // `:52059`/`:51952` included) ride g22's
                        // `pending_cue` and drain in the event loop
                        // (`app/loop.rs`) BEFORE this draw; this queue is
                        // chrome-only, so the two never double-play.
                        for id in menu.take_pending_ticks() {
                            self.audio.play_menu(match id {
                                10 => "Menu_Open",
                                11 => "Menu_Close",
                                _ => "Menu_Tick", // 12
                            });
                        }
                        // `Main.cs:52035-52036` (menuMode 888
                        // `ManageControlsMenu`, AUDIT 4 c6732): the
                        // `UIManageControls` panel opened by the Controls
                        // "Keybindings" row draws over the live menu page.
                        if self.ingame_options.open && self.ingame_options.controls_open {
                            ui::manage_controls::draw_screen(
                                renderer,
                                lookups,
                                &self.ingame_options.controls,
                                ui_screen,
                                ui_mouse,
                            );
                        }
                        // A07-0035: the menu cursor moved to the `DrawMenu`
                        // tail below, AFTER the `menuMode == 888`
                        // `MenuUI.Draw` overlays (`Main.cs:53273`).
                    }
                    // c0152 — `CoinSlot.UpdateSlotAnims()` (`Main.cs:46100`,
                    // S1-H-9) runs right after the layer walk unconditionally:
                    // even when the walk stops at layer 12 (`Main.cs:47386-47389`)
                    // or at layer 10 with an active capture
                    // (`DrawInterface_10_CheckCaptureManager`, `Main.cs:47418-47427`,
                    // returns false) the coin cells' clocks still step
                    // (A07-0169). The HUD branch above ticks them for every
                    // in-world frame it draws (the bestiary included now that
                    // it flows through `ui::draw_hud`, c1728); this arm covers
                    // only the frames that skip that branch: the
                    // achievements/debug overlays (`c1724`), an active capture
                    // interface, and an in-world keyboard whose
                    // `IngameFancyUI.Draw` returns false (`c1726`), inside
                    // `DrawInterface`'s `!hideUI` (`Main.cs:64039`) and
                    // `!mapFullscreen` (`Main.cs:64139`) gates.
                    if menu.is_none()
                        && !crate::env::no_hud()
                        && !fullscreen_map
                        && !self.hide_ui
                        && (fancy_ui_open
                            || self.capture.interface.active
                            || (in_world_keyboard && !keyboard_keeps_layers))
                    {
                        self.coin_slot.update_slot_anims();
                    }
                    // `UIAchievementsMenu` (`Main.cs:48931`'s menuMode 888 +
                    // `MenuUI.SetState(Main.AchievementsMenu)`): the state draws
                    // over whatever the frame rendered — the menu's world
                    // backdrop here, the world itself in the fancy-UI arm. Its
                    // `OnActivate` picks the container's Top by `Main.gameMenu`.
                    // Layer 12 (Fancy UI) sits after the layer-8 hide check.
                    // c0154 — the whole `DrawInterface` (layer 12 Fancy UI
                    // included) sits inside `if (!hideUI)` (`Main.cs:64039`)
                    // and is skipped for the fullscreen map (`Main.cs:64139`),
                    // so all three overlays share both gates.
                    // A07-0034 / `Main.cs:52438-52444`: in the game menu
                    // (`menuMode == 888`, `MenuUI.SetState(AchievementsMenu)`)
                    // `DrawMenu` never checks `hideUI` — F11 gates only the
                    // in-world `DrawInterface`, so the menu's achievements
                    // screen stays visible under `hideUI`.
                    if self.achievements_open
                        && (menu.is_some() || !self.hide_ui)
                        && !fullscreen_map
                    {
                        ui::achievements::draw_screen(
                            renderer,
                            lookups,
                            ui_screen,
                            &self.achievements,
                            self.achievements_scroll,
                            &self.achievements_categories,
                            &self.achievements_order,
                            ui_mouse,
                            is_front,
                            self.mouse_text_color,
                            self.achievements_scroll_drag.is_some(),
                            self.achievements_handle_hover,
                            self.achievements_back_faded,
                        );
                    }
                    // `UIDebugCommandsList` (W4-d85 row 7): the same overlay
                    // treatment — the state draws over whatever the frame
                    // rendered (`IngameFancyUI.OpenUIState`).
                    if self.debug_commands_open && !self.hide_ui && !fullscreen_map {
                        let multiplayer = !matches!(self.net, crate::app::NetRole::Off);
                        ui::debug_commands::draw_screen(
                            renderer,
                            lookups,
                            ui_screen,
                            &self.debug_commands_search,
                            self.debug_commands_scroll,
                            ui_mouse,
                            multiplayer,
                            self.debug_commands_scroll_drag.is_some(),
                            self.debug_commands_back_faded,
                            // A08-0421: the hovered row's fake-item tooltip
                            // pulses with the live `Main.mouseTextColor`/`ThickMouse`.
                            ui::UiPulse {
                                text: self.mouse_text_color as f32 / 255.0,
                                thick_mouse: ui::cursor::is_thick_mouse(settings.mouse_border_color),
                                ..ui::UiPulse::default()
                            },
                        );
                    }
                    // `UIDebugLoadoutsList` (W4-d85 row 8) — the twin overlay.
                    if self.debug_loadouts_open && !self.hide_ui && !fullscreen_map {
                        ui::debug_loadouts::draw_screen(
                            renderer,
                            lookups,
                            ui_screen,
                            &self.debug_loadouts,
                            &self.debug_loadouts_search,
                            self.debug_loadouts_scroll,
                            ui_mouse,
                            // `UIDebugLoadoutItem`'s `UIItemIcon` rows read the live
                            // HUD clocks / player colours (`draw_item_icon_32_pulse`).
                            ui::UiPulse {
                                misc_counter: player
                                    .as_ref()
                                    .map_or(0, |p| p.misc_counter),
                                disco: self.disco,
                                global_time: anim_time % 3600.0,
                                item_anim_ticks: crate::ui::slot::item_animation_tick(),
                                ess_scale: self.ess_scale,
                                g_fade: crate::item::main_g_fade(anim_time),
                                player_colors: ui::PlayerColors::from_player(player.as_ref()),
                                ..ui::UiPulse::default()
                            },
                            self.debug_loadouts_scroll_drag.is_some(),
                            // `UISearchBar.IsWritingText` (`UISearchBar.cs:169-188`):
                            // the in-world keyboard keeps the search box focused
                            // between `OnStartTakingInput` and `OnEndTakingInput`
                            // (`UIWrappedSearchBar.cs:200-212`).
                            matches!(
                                front.as_ref(),
                                Some(crate::app::flow::FrontScreen::Keyboard(s))
                                    if s.tail == crate::app::flow::KeyboardTail::DebugLoadoutSearch
                            ),
                            self.debug_loadouts_back_faded,
                        );
                    }
                    // `Main.IssueReporterIndicator.Draw` (`Main.cs:51886`,
                    // `DrawMenu`'s tail right before `DrawCursor` — AFTER the
                    // 888 `MenuUI.Draw` at `:51063`, the legacy rows and the
                    // fancy-UI overlays, so it covers both menu regimes):
                    // the issue-report button slides in from the right edge
                    // while a report needs attention (`IssueReportsIndicator.
                    // cs:45-79`). The percent ticks once per DRAWN frame here
                    // — the C# advances it inside Draw, not Update. Never
                    // shows in the port (no producer), the exact vanilla
                    // state on a pack-free, no-Steam install.
                    if (menu.is_some() || front.is_some()) && issue_indicator.tick_draw() {
                        ui::reports::draw_indicator(
                            renderer,
                            lookups,
                            ui_screen,
                            issue_indicator.display_up_percent,
                            ui_mouse,
                            ui::UiPulse {
                                text: self.mouse_text_color as f32 / 255.0,
                                cursor_scale: self.cursor.scale(),
                                // The item-slot glow clocks (W4-g35).
                                misc_counter: player
                                    .as_ref()
                                    .map_or(0, |p| p.misc_counter),
                                disco: self.disco,
                                global_time: anim_time % 3600.0,
                                item_anim_ticks: crate::ui::slot::item_animation_tick(),
                                // `Main.ThickMouse` + `!Main.mouseItem.IsAir`
                                // (`Main.cs:20203-20211`, K8-4).
                                thick_mouse: ui::cursor::is_thick_mouse(settings.mouse_border_color),
                                holding_item: !self.mouse_item.is_air(),
                                ess_scale: self.ess_scale,
                                g_fade: crate::item::main_g_fade(anim_time),
                                inventory_back: self.inv_pulse.inventory_back(), inv_alpha: self.inv_pulse.inv_alpha(),
                                    highlight_new_items: settings.highlight_new_items,
                                    new_and_shiny: self.new_and_shiny,
                                potion_delay: player
                                    .as_ref()
                                    .map_or(0, |p| p.potion_delay),
                                mana_potion_delay: player
                                    .as_ref()
                                    .map_or(0, |p| p.mana_potion_delay),
                                expert_mode: player
                                    .as_ref()
                                    .is_some_and(|p| p.buffs.expert_mode),
                                player_colors: ui::PlayerColors::from_player(player.as_ref()),
                            },
                        );
                    }
                    // `Main.DrawMenu`'s cursor tail (`Main.cs:53273`): the
                    // game draws its own cursor on the menu screens too
                    // (`FocusHelper.cs:153-163` hides the OS pointer on every
                    // focused screen) — AFTER the `menuMode == 888`
                    // `MenuUI.Draw` (`:52438-52444`: the achievements overlay
                    // above) and `IssueReporterIndicator.Draw` (`:53272`).
                    // A07-0035.
                    if menu.is_some() {
                        ui::cursor::draw_thick_cursor(
                            renderer,
                            lookups,
                            &self.cursor,
                            ui_mouse,
                            ui::has_rainbow_cursor(
                                player.as_ref(),
                                &self.equip,
                                &hide_visible_accessory,
                            ),
                            anim_time % 3600.0,
                            settings.mouse_border_color,
                        );
                    }
                    // K10-7 / c0155: vanilla draws the cursor after the fancy
                    // state inside `IngameFancyUI.Draw` (`IngameFancyUI.cs:224-227`,
                    // `DrawMouseOver` then `DrawCursor(DrawThickCursor())`),
                    // then the layer walk stops at layer 12
                    // (`Main.cs:47386-47389`), and the post-loop
                    // `DrawPendingMouseText` (`Main.cs:46103` → `:46185-46198`)
                    // paints the cached mouse text and re-runs
                    // `DrawInterface_36_Cursor` — but only inside
                    // `if (_mouseTextCache.isValid)` and `if (!mapFullscreen)`
                    // (`Main.cs:46190-46196`). The cache is filled by
                    // `DrawMouseOver` (`IngameFancyUI.cs:224` → `Main.cs:44004-44125`,
                    // the dropped-item / NPC hovers through `MouseTextHackZoom`),
                    // NOT by the overlays' inline hover text (the achievements
                    // category tooltip draws directly via `DrawBorderStringFourWay`,
                    // `UIAchievementsMenu.cs:132`). So the tail computes that
                    // hover text first, emits the `IngameFancyUI.cs:227` cursor
                    // pass, then emits the pending text and the SECOND cursor
                    // pass only when the hover text is valid — the exact C#
                    // order (`!mapFullscreen` is the enclosing `!fullscreen_map`
                    // branch). In normal play the layer-36 cursor stays under
                    // the carried item (K10-2).
                    // A07-0170 / `IngameFancyUI.cs:190-229`: the layer-12
                    // `IngameFancyUI.Draw` tail (GUIBarsDraw / DrawMouseOver /
                    // DrawCursor) runs for ANY in-world state, including the
                    // context-0 search keyboard behind the debug-commands /
                    // debug-loadouts overlays (`UIVirtualKeyboard` with
                    // `KeyboardContext == 0`: `result = false` only stops the
                    // layer walk AFTER that tail). The HUD branch is skipped
                    // for those keyboard fronts (`keyboard_keeps_layers` is
                    // false), so they ride this tail too.
                    if fancy_ui_open
                        && menu.is_none()
                        && (front.is_none()
                            || (in_world_keyboard && !keyboard_keeps_layers))
                        && !fullscreen_map
                        && !self.hide_ui
                        && !crate::env::no_hud()
                    {
                        // c1724/c1725 — `IngameFancyUI.Draw`'s `!gameMenu`
                        // block (`IngameFancyUI.cs:204-223`): the layer-12 stop
                        // skips the layer-25 resource bars, but the fancy draw
                        // itself calls `Main.instance.GUIBarsDraw()` (`:211`,
                        // life / mana / breath) after the state and then
                        // `DrawMouseOver()` / `DrawCursor()` (`:224-227`).
                        // The HUD branch is skipped for these overlays, so the
                        // bars repaint here (the same `ui::resources::draw`
                        // the bestiary tail and layer 25 use).
                        let fancy_pulse = ui::UiPulse {
                            text: self.mouse_text_color as f32 / 255.0,
                            cursor_scale: self.cursor.scale(),
                            thick_mouse: ui::cursor::is_thick_mouse(
                                settings.mouse_border_color,
                            ),
                            holding_item: !self.mouse_item.is_air(),
                            disco: self.disco,
                            ..ui::UiPulse::default()
                        };
                        ui::resources::draw(
                            renderer,
                            lookups,
                            ui_screen,
                            player.as_ref(),
                            *camera,
                            *zoom / ui_scale.max(1e-6),
                            fancy_pulse,
                            self.inventory_open,
                            self.ingame_options.open,
                            true,
                            // A08-0017 — the `PlayerResourcesSet` style key.
                            settings.resource_sets.as_str(),
                        );
                        // `IngameFancyUI.MouseOver` (`IngameFancyUI.cs:232-238`):
                        // `Main.inFancyUI && Main.InGameUI.IsElementUnderMouse()`
                        // raises `Main.mouseText`, which shuts `DrawMouseOver`'s
                        // world-hover pass (`Main.cs:44019`/`:44094`). The
                        // overlay panel is the `IsElementUnderMouse` stand-in
                        // (the bestiary arm's `panel_rect` convention).
                        let over_overlay = if self.achievements_open {
                            ui::in_rect(ui_mouse, ui::achievements::panel_rect(ui_screen, false))
                        } else if self.debug_commands_open {
                            ui::in_rect(
                                ui_mouse,
                                ui::debug_commands::panel_rect(
                                    &ui::debug_commands::container_rect(ui_screen),
                                ),
                            )
                        } else if self.debug_loadouts_open {
                            ui::in_rect(
                                ui_mouse,
                                ui::debug_loadouts::panel_rect(
                                    &ui::debug_loadouts::container_rect(ui_screen),
                                ),
                            )
                        } else {
                            false
                        };
                        // `Main.DrawMouseOver` (`Main.cs:44004-44125`): the
                        // dropped-item walk then `HoverOverNPCs`; both call
                        // `MouseTextHackZoom` (`_mouseTextCache.isValid = true`)
                        // and the text only paints later in
                        // `DrawPendingMouseText`.
                        // A07-0171 / `Main.cs:20955-20964`, `:44032-44042`: the
                        // drop hover's name colour reads the live
                        // `Main.masterColor` / `Main.DiscoR/G/B` through the
                        // same `TooltipWorld` the HUD call passes (not STOCK).
                        let fancy_tooltip_world = ui::tooltip_lines2::TooltipWorld {
                            expert_mode: player
                                .as_ref()
                                .is_some_and(|p| p.buffs.expert_mode),
                            downed_plant_boss: world.downed_plant_boss,
                            downed_dd2_any: player
                                .as_ref()
                                .is_some_and(|p| p.downed_dd2_any_difficulty),
                            tenth_anniversary: world
                                .seeds
                                .contains(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY),
                            get_good_world: world
                                .seeds
                                .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY),
                            mechdusa: world.seeds.contains(tr_core::seeds::SeedFlags::REMIX)
                                && world
                                    .seeds
                                    .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY),
                            npc_shop: false,
                            master_color: self.master_color,
                            disco: self.disco,
                        };
                        let mut fancy_mouse_text: Option<(String, [f32; 4])> = None;
                        if !over_overlay && !player.as_ref().is_some_and(|p| p.ghost) {
                            let mouse_world = ui::world_hover::mouse_world_point(
                                ui_mouse,
                                *camera,
                                *zoom / ui_scale.max(1e-6),
                                ui_screen,
                                player.as_ref().map_or(1.0, |p| p.grav_dir),
                            );
                            if let Some(drop) =
                                ui::world_hover::hovered_drop(&items[..], lookups, mouse_world)
                            {
                                fancy_mouse_text = Some(
                                    ui::world_hover::drop_hover_text_with_world(
                                        drop,
                                        &fancy_tooltip_world,
                                    ),
                                );
                            } else if let Some(rp) = ui::world_hover::hovered_remote_player(
                                remote_players,
                                mouse_world,
                            ) {
                                // `Main.cs:44048-44071`: the stealthed remote
                                // player's `name: life/lifeMax2` (+ PvP flag)
                                // in the difficulty colour.
                                fancy_mouse_text =
                                    Some(ui::world_hover::remote_player_hover_text(rp));
                            } else if let Some(i) =
                                ui::world_hover::hovered_npc_with_lookups_and_hunter(
                                    &npcs[..],
                                    mouse_world,
                                    lookups,
                                    player.as_ref().is_some_and(|p| p.detect_creature),
                                )
                            {
                                fancy_mouse_text =
                                    Some((ui::world_hover::npc_hover_text(&npcs[..], i), [1.0; 4]));
                            }
                        }
                        // K10-29: `Main.LocalPlayer.hasRainbowCursor` (item
                        // 5075 equipped) recolours the cursor with
                        // `hslToRgb(GlobalTimeWrappedHourly*0.25 % 1, 1, 0.5)`.
                        // `UpdateVisibleAccessories` (`Player.cs:37092-37144`):
                        // slots 3..9 need `!hideVisibleAccessory[i]` + the
                        // unlock/usable gate, slots 13..19 under the same gate
                        // (`IsItemSlotUnlockedAndUsable(j)`), each
                        // through `GetEffectiveArmor`; misc_equips never
                        // counts. c1761-c1764: the shared helper models it.
                        let rainbow_cursor = ui::has_rainbow_cursor(
                            player.as_ref(),
                            &self.equip,
                            &hide_visible_accessory,
                        );
                        // `IngameFancyUI.cs:227` → `DrawCursor(DrawThickCursor())`
                        // (`Main.cs:63843`, the non-smart `Cursor_0` arm): pass 1.
                        // Then `DrawPendingMouseText` (`Main.cs:46190-46196`):
                        // ONLY on `_mouseTextCache.isValid` does `MouseTextInner`
                        // paint and `DrawInterface_36_Cursor()` run again.
                        let cursor_passes = if fancy_mouse_text.is_some() { 2 } else { 1 };
                        for pass in 0..cursor_passes {
                            if pass == 1 {
                                if let Some((label, color)) = fancy_mouse_text.as_ref() {
                                    ui::world_hover::draw_hover_text(
                                        renderer,
                                        lookups,
                                        ui_mouse,
                                        false,
                                        label,
                                        *color,
                                        ui_screen,
                                        fancy_pulse,
                                    );
                                }
                            }
                            if !ui::cursor::draw_override(
                                renderer,
                                lookups,
                                &self.cursor,
                                ui_mouse,
                                self.cursor_override,
                            ) {
                                // `IngameFancyUI.cs:227` / `Main.cs:63843` draw
                                // the non-smart `DrawCursor(DrawThickCursor())`,
                                // so the fancy-UI tail keeps the plain Cursor_0
                                // arm.
                                ui::cursor::draw_thick_cursor(
                                    renderer,
                                    lookups,
                                    &self.cursor,
                                    ui_mouse,
                                    rainbow_cursor,
                                    anim_time % 3600.0,
                                    settings.mouse_border_color,
                                );
                            }
                        }
                    }
                    // A07-0165 / `Main.cs:46103`, `:46185-46198`: the pending
                    // `MouseText` cache (`MouseTextInner` -> `:20482-20610`:
                    // mouse + 14 (+6 ThickMouse, +34 held item, 40-px clamp),
                    // `mouseTextColor`, scale 1 with the four-way shadow,
                    // `ChatManager.cs:333-344`) paints in `DrawPendingMouseText`
                    // AFTER the interface layers, followed by
                    // `DrawInterface_36_Cursor` (`:46195`). `DrawInterface` runs
                    // only inside `!hideUI` (`:64039`) and `!mapFullscreen`
                    // (`:64139`).
                    if let Some(t) = overlay_hover_text.as_deref() {
                        if !fullscreen_map && !self.hide_ui && !crate::env::no_hud() {
                            crate::ui::tooltip::draw_mouse_text(
                                renderer,
                                lookups,
                                ui_mouse,
                                t,
                                ui_screen,
                                ui::UiPulse {
                                    text: self.mouse_text_color as f32 / 255.0,
                                    // `Main.ThickMouse` + `!Main.mouseItem.IsAir`
                                    // (`Main.cs:20489-20497`).
                                    thick_mouse: ui::cursor::is_thick_mouse(
                                        settings.mouse_border_color,
                                    ),
                                    holding_item: !self.mouse_item.is_air(),
                                    ..ui::UiPulse::default()
                                },
                            );
                            // `Main.cs:46195`: `DrawInterface_36_Cursor` re-runs
                            // after the pending text.
                            if !ui::cursor::draw_override(
                                renderer,
                                lookups,
                                &self.cursor,
                                ui_mouse,
                                self.cursor_override,
                            ) {
                                ui::cursor::draw_thick_cursor(
                                    renderer,
                                    lookups,
                                    &self.cursor,
                                    ui_mouse,
                                    ui::has_rainbow_cursor(
                                        player.as_ref(),
                                        &self.equip,
                                        &hide_visible_accessory,
                                    ),
                                    anim_time % 3600.0,
                                    settings.mouse_border_color,
                                );
                            }
                        }
                    }
                    // W4-f46 salvage (research/84 §3): the section-draw
                    // driver (`Main.cs:63566-63600`, the `DoDraw` tail
                    // after `MapUpdateQueue.Update` `:63566`): the 5
                    // ms-budgeted spiral walk paints the map texture one
                    // 200x150 section at a time (`GetNextMapDraw` →
                    // `DrawToMap_Section`), unlocking each while
                    // `DebugOptions.unlockMap != 0`, then the `updateMap`
                    // / `refreshMap` flag lifecycle. The `!gameMenu &&
                    // !WorldGen.generatingWorld` gate (`:63569`) is the
                    // in-world gate here; the `!Main.loadMap` gate (`:63567`)
                    // rides inside `map_reveal_draw`. The in-world virtual
                    // keyboard (SignEdit / chest rename) is an `IngameFancyUI`
                    // overlay (`gameMenu` stays false), so it must not mute the
                    // sweep — only the front-end screens and the legacy menu
                    // do (c0156). `player_pos` is
                    // `Main.player[myPlayer].position` in world PIXELS
                    // (`:63575`); `[0, 0]` without a player
                    // (`TR_NOPLAYER` — the C# always has one).
                    if menu.is_none() && (front.is_none() || in_world_keyboard) {
                        let player_pos =
                            player.as_ref().map_or([0.0, 0.0], |p| [p.x, p.y]);
                        Self::map_reveal_draw(
                            map,
                            &mut self.section_manager,
                            &mut self.debug_unlock_map,
                            world,
                            player_pos,
                            settings.map_enabled,
                            self.game_paused,
                            Some(&self.scene_metrics),
                            renderer,
                            gpu,
                        );
                    }
                    // Task 6b: upload the revealed tiles into the world-sized map texture
                    // and clamp/recentre the fullscreen map. Vanilla centres the
                    // fullscreen map on the view centre (`Main.cs:56927-56928`,
                    // the `resetMapFull` arm): `(screenPosition + screenSize/2)/16`
                    // — `view_center` is computed above, where the minimap branch
                    // consumes it.
                    if settings.map_enabled {
                        if let Some(m) = map.as_mut() {
                            // `Main.cs:55363`: a held left press cancels the
                            // offscreen-pylon pan (sampled before `prepare`
                            // runs the lerp).
                            m.pan_cancel_press = self.mine_down && self.map_left_press;
                            // `Main.cs:55550-55566`: the style-2 overlay's
                            // draw-side clamps ride the same draw half as
                            // the minimap's — `world_zoom` IS `RenderZoom`
                            // (`:61999`, the `ForcedMinimumZoom *
                            // Clamp(GameZoomTarget)` product computed above).
                            m.clamp_overlay_axes(screen.x, world.width, world_zoom);
                            m.prepare(renderer, gpu, world, screen, view_center, settings.map_enabled);
                        }
                    }
                    if let Some(map) = map.as_mut() {
                        if !crate::env::no_hud()
                            && menu.is_none()
                            && front.is_none()
                            && settings.map_enabled
                            // `Main.DrawMap`'s second gate (`Main.cs:56783`):
                            // `!Main.mapEnabled || !Main.mapReady` returns before
                            // the fullscreen branch too — no backdrop/frame until
                            // the first `DrawToMap` completes (`MapRenderer.cs:196`).
                            && map.map_ready
                            // `Main.cs:62147-62182`: the fullscreen map draws on
                            // its own branch BEFORE `DrawInterface` and the F11
                            // `!Main.hideUI` block (`:62334`), and returns early
                            // — so `hide_ui` must NOT gate it (we used to, which
                            // blanked the map under F11).
                        {
                            if map.open {
                                // `Main.cs:56999-57001`: the biome `MapBG` backdrop is
                                // drawn before the wooden frame, so it goes into
                                // `map_back` first (`draw_full` pushes the frame).
                                // `Main.player[myPlayer]` always exists in vanilla;
                                // with no player we fall back to the view centre.
                                let player_tile = player
                                    .as_ref()
                                    .map(|p| {
                                        let (cx, cy) = p.center();
                                        ((cx / TILE_PX) as i32, (cy / TILE_PX) as i32)
                                    })
                                    .unwrap_or((
                                        (camera.x / TILE_PX) as i32,
                                        (camera.y / TILE_PX) as i32,
                                    ));
                                if let Some(bg) = map::map_bg_index(
                                    world,
                                    &self.scene_metrics,
                                    *camera,
                                    screen,
                                    player_tile,
                                ) {
                                    let sky = [sky_tint[0], sky_tint[1], sky_tint[2], 1.0];
                                    map::draw_map_background(renderer, bg, screen, sky);
                                }
                                // `Main.cs:57528`: the icon overlay layers ride the
                                // fullscreen map's offset/scale — the layer walk in
                                // registration order, the hover text collected.
                                let (map_offset, _map_draw_scale) =
                                    map.draw_full(renderer, lookups, world, screen);
                                let digtoise = crate::map_layers::digtoise_marker(
                                    player.as_ref(),
                                    projectiles,
                                    self.local_id as u8,
                                );
                                let near_pylon = player.as_ref().is_some_and(|p| {
                                    tr_core::pylons::is_player_near_a_pylon(
                                        world,
                                        (p.x, p.y),
                                        p.width,
                                        p.height,
                                    )
                                });
                                // `Main.cs:57332-57442`: the hovered map
                                // cell's name (chests/dressers/legend) is
                                // the hover text's base; the icon layers'
                                // `ref text` writes (`:57452-57453`) win.
                                // c1766: `Main.mouseX/Y` are ints (truncated
                                // by `SetZoom_UI`/`PlayerInput`; the fullscreen
                                // branch never rescales them), so the hover
                                // tests read the int-truncated `ui_mouse`
                                // (fullscreen `ui_scale` is 1.0).
                                let tile_hover = crate::map::fullscreen_hover_name(
                                    world,
                                    map,
                                    &self.world_chests,
                                    ui_mouse,
                                    screen,
                                );
                                // `Main.cs:57445-57451`: `num77` — the
                                // `(scale*0.25*2+1)/3` formula is dead code
                                // (the `:57450-57451` unconditional writes
                                // overwrite it); the head scale is
                                // `Main.UIScale`.
                                let num77 = settings.applied_ui_scale(screen.x, screen.y);
                                // `Main.cs:57452-57453`: the revenge markers
                                // + the misc icons, BEFORE the NPC heads.
                                // The fullscreen pair is `Vector2.Zero` /
                                // `(num - 10*scale, num2 - 10*scale)` — the
                                // same offset `draw_full` returned.
                                let revenge_hover = crate::map_player_icons::draw_revenge_map_icons(
                                    renderer,
                                    lookups,
                                    &self.revenge_markers,
                                    [0.0, 0.0],
                                    map_offset,
                                    None,
                                    map.scale,
                                    num77,
                                    ui_mouse,
                                    1.0,
                                );
                                let golf_ball = self.golf_state.last_hit_golf_ball().and_then(|stored| {
                                    let live = projectiles.slots().get(stored.who_am_i).map(|q| {
                                        let (cx, cy) = q.center();
                                        tr_core::golf_state::GolfBall {
                                            who_am_i: stored.who_am_i,
                                            kind: q.kind as i32,
                                            owner: q.owner as i32,
                                            active: q.active,
                                            position: q.pos,
                                            center: glam::Vec2::new(cx, cy),
                                            ai1: q.ai[1],
                                            local_ai1: q.local_ai[1],
                                        }
                                    });
                                    self.golf_state
                                        .last_hit_ball_for_draw(live.as_ref(), self.local_id as i32)
                                });
                                let misc_hover = crate::map_player_icons::draw_misc_map_icons(
                                    renderer,
                                    lookups,
                                    &crate::map_player_icons::MiscIconInputs {
                                        player: player.as_ref(),
                                        golf_ball,
                                        mouse: ui_mouse,
                                    },
                                    [0.0, 0.0],
                                    map_offset,
                                    None,
                                    map.scale,
                                    num77,
                                    1.0,
                                );
                                // `Main.cs:57456`: `DrawNPCMapIcons` — the
                                // boss/town head pass, AFTER the revenge/
                                // misc icons and BEFORE the player heads;
                                // its hover text overrides the tile hover.
                                // c1766: the town/boss hover compares the
                                // int `Main.mouseX/Y` (`:57793`/`:57833`),
                                // never rescaled in the fullscreen branch.
                                let head_hover = crate::map_npc_icons::draw_npc_map_icons_fullscreen(
                                    renderer,
                                    lookups,
                                    npcs,
                                    map::map_origin(map.pos, map.scale, screen),
                                    &crate::map_npc_icons::NpcIconView {
                                        map_position: [0.0, 0.0],
                                        sub_offset: [0.0, 0.0],
                                        minimap_rect: None,
                                        map_scale: map.scale,
                                        head_scale: num77,
                                        alpha: 1.0,
                                        mouse: ui_mouse,
                                        global_time: anim_time % 3600.0,
                                    },
                                );
                                // `Main.cs:57461-57507`: the 255-player head
                                // loop — the local head at its slot plus the
                                // remote peers, drawn in ASCENDING player-slot
                                // order (higher slots paint over lower ones and
                                // the LAST hovered slot's name wins), then the
                                // death markers (`:57508-57514`).
                                let net_mode = match self.net {
                                    crate::app::NetRole::Host(_) => 2,
                                    crate::app::NetRole::Client(_) => 1,
                                    crate::app::NetRole::Off => 0,
                                };
                                let local_team = player.as_ref().map_or(0, |p| p.team);
                                let local_hostile = player.as_ref().is_some_and(|p| p.hostile);
                                let fs_origin = map::map_origin(map.pos, map.scale, screen);
                                let mut pin_hover: Option<String> = None;
                                // A07-0036 / `Main.cs:57457-57506`: `flag3` (an
                                // eligible same-team Unity Potion head hovered
                                // this frame) and `num80` (the clicked target,
                                // parked as the outer `unity_warp` destination).
                                let mut unity_flag3 = false;
                                // c1767-c1769: C# walks `k = 0..254` in slot
                                // order; the HashMap iteration order was
                                // randomized. Merge the local slot (`local_id`)
                                // with the peer slots and sort ascending (the
                                // same slot list the death-marker loop below
                                // uses, c1771/c1772).
                                let fs_pin_local_slot = self.local_id;
                                let mut fs_head_slots: Vec<(u32, bool)> =
                                    Vec::with_capacity(remote_players.len() + 1);
                                if player.is_some() {
                                    fs_head_slots.push((fs_pin_local_slot, true));
                                }
                                for &id in remote_players.keys() {
                                    if id != fs_pin_local_slot || player.is_none() {
                                        fs_head_slots.push((id, false));
                                    }
                                }
                                fs_head_slots.sort_unstable_by_key(|&(slot, _)| slot);
                                for (slot, is_local) in fs_head_slots {
                                    if is_local {
                                        if let Some(p) = player.as_ref() {
                                            if !p.dead {
                                                let (cx, cy) = p.center();
                                                // `Main.cs:57467-57468`: `position.Y + gfxOffY + height/2`.
                                                let center_px = [cx, cy + p.gfx_off_y];
                                                let icon_pos = map::head_icon_pos(
                                                    center_px, map.pos, map.scale, screen,
                                                );
                                                let border = crate::map_player_icons::player_head_borders_color(
                                                    p.dead, p.team, p.hostile, true, local_team, net_mode,
                                                );
                                                draw_player_map_icon(
                                                    // Fullscreen `b = 255` (`Main.cs:55291`).
                                                    renderer, player_assets, p, icon_pos, num77, border, 1.0,
                                                );
                                                // `:57486-57491`: the local head's
                                                // hover writes the name too; the
                                                // wormhole branch is `k != myPlayer`
                                                // only (`:57491`) — remote arm below.
                                                let hr = crate::map_player_icons::head_hover_rect(icon_pos, num77);
                                                if crate::map_player_icons::hover_inclusive(hr, ui_mouse) {
                                                    pin_hover = Some(self.player_name.clone());
                                                }
                                            }
                                        }
                                        continue;
                                    }
                                    let Some(rp) = remote_players.get(&slot) else {
                                        continue;
                                    };
                                    // `Main.cs:57461-57485`: the fullscreen
                                    // loop's `CanBeSeen`, `!dead` and peer
                                    // border inputs (`c0144`).
                                    if rp.dead
                                        || !crate::map_player_icons::player_map_icon_can_be_seen(
                                            false, rp.hostile, rp.team, local_hostile, local_team,
                                            rp.has_live_buff(10), rp.item_animation,
                                        )
                                    {
                                        continue;
                                    }
                                    let pp = crate::map_player_icons::remote_pin_player(world, rp);
                                    let center_px = [
                                        pp.x + pp.width * 0.5,
                                        pp.y + pp.gfx_off_y + pp.height * 0.5,
                                    ];
                                    let pin = crate::map_player_icons::fullscreen_pin_pos(
                                        center_px, fs_origin, map.scale,
                                    );
                                    let border = crate::map_player_icons::player_head_borders_color(
                                        rp.dead, rp.team, rp.hostile, false, local_team, net_mode,
                                    );
                                    draw_player_map_icon(renderer, player_assets, &pp, pin, num77, border, 1.0);
                                    let hr = crate::map_player_icons::head_hover_rect(pin, num77);
                                    if crate::map_player_icons::hover_inclusive(hr, ui_mouse) {
                                        pin_hover = Some(rp.name.clone());
                                        // A07-0036 / `Main.cs:57491-57506`: the
                                        // MP-client Unity Potion branch — a
                                        // same-team head (`k != myPlayer`,
                                        // local team > 0, team match), client
                                        // `netMode == 1`, `HasUnityPotion()`,
                                        // not already claimed this frame, and
                                        // the pylon hover did not cancel the
                                        // wormhole.
                                        // A5 C0177 / `Main.cs:57491`: Host &
                                        // Play is `NetRole::Host` (net_mode 2)
                                        // but runs the C# `netMode == 1`
                                        // client arm; only `NetRole::Off`
                                        // (net_mode 0) is excluded.
                                        let unity_eligible = slot != fs_pin_local_slot
                                            && local_team > 0
                                            && local_team == rp.team
                                            && net_mode != 0
                                            && unity_potion_pre
                                            && !unity_flag3
                                            && !map.cancel_wormhole;
                                        if unity_eligible {
                                            unity_flag3 = true;
                                            // `:57494-57498`: `if (!unityMouseOver)
                                            // PlaySound(12); unityMouseOver = true`.
                                            if crate::main_sounds_batch3::unity_map_hover_tick(
                                                true,
                                                self.unity_mouse_over,
                                            ) {
                                                self.audio.play_menu("Menu_Tick");
                                            }
                                            self.unity_mouse_over = true;
                                            // `:57499-57500`: the highlighted head
                                            // (OurFavoriteColor border, scale
                                            // `num79 + 0.5`) paints over the base
                                            // head.
                                            draw_player_map_icon(
                                                renderer,
                                                player_assets,
                                                &pp,
                                                pin,
                                                num77 + 0.5,
                                                crate::map_player_icons::OUR_FAVORITE_COLOR,
                                                1.0,
                                            );
                                            // `:57501`: `Game.TeleportTo`.
                                            pin_hover = Some(crate::lang::text_args(
                                                "Game.TeleportTo",
                                                &[rp.name.clone()],
                                            ));
                                            // `:57502-57505`: `mouseLeft &&
                                            // mouseLeftRelease` → `num80 = k`;
                                            // destination `position +
                                            // (target.Bottom - Bottom)`.
                                            if self.map_left_press {
                                                if let Some(p) = player.as_ref() {
                                                    let (lx, ly) = (p.x, p.y);
                                                    let (lbx, lby) = p.bottom();
                                                    let (tbx, tby) = pp.bottom();
                                                    unity_warp = Some((
                                                        lx + (tbx - lbx),
                                                        ly + (tby - lby),
                                                    ));
                                                }
                                            }
                                        }
                                    }
                                }
                                // `Main.cs:57508-57514`: the 255-slot death
                                // marker loop — every visible player
                                // (`DrawPlayerMapIcon_CanBeSeen`) with
                                // `showLastDeath` draws its marker; the LAST
                                // hovered slot (`num19`) supplies the
                                // `Game.PlayerDeathTime` text (`:57515-57518`).
                                // The port merges the local slot (`local_id`)
                                // with the peers sorted by slot id (c1771/
                                // c1772).
                                let mut death_hover: Option<String> = None;
                                let mut death_hovered = false;
                                let fs_local_slot = self.local_id;
                                let mut fs_death_slots: Vec<(u32, bool)> =
                                    Vec::with_capacity(remote_players.len() + 1);
                                if player.is_some() {
                                    fs_death_slots.push((fs_local_slot, true));
                                }
                                for &id in remote_players.keys() {
                                    if id != fs_local_slot || player.is_none() {
                                        fs_death_slots.push((id, false));
                                    }
                                }
                                fs_death_slots.sort_unstable_by_key(|&(slot, _)| slot);
                                for (slot, is_local) in fs_death_slots {
                                    let (show, death_pos, name, death_time) = if is_local {
                                        let Some(p) = player.as_ref() else {
                                            continue;
                                        };
                                        (
                                            p.show_last_death,
                                            p.last_death_position,
                                            self.player_name.clone(),
                                            p.last_death_time,
                                        )
                                    } else {
                                        let Some(rp) = remote_players.get(&slot) else {
                                            continue;
                                        };
                                        if !crate::map_player_icons::player_map_icon_can_be_seen(
                                            false, rp.hostile, rp.team, local_hostile, local_team,
                                            rp.has_live_buff(10), rp.item_animation,
                                        ) {
                                            continue;
                                        }
                                        (
                                            rp.show_last_death,
                                            rp.last_death_position,
                                            rp.name.clone(),
                                            rp.last_death_time,
                                        )
                                    };
                                    if !show {
                                        continue;
                                    }
                                    let Some(d) = death_pos else {
                                        continue;
                                    };
                                    let dp = crate::map_player_icons::death_marker_pos(
                                        [d.0, d.1],
                                        [0.0, 0.0],
                                        fs_origin,
                                        map.scale,
                                        [10.0 * map.scale, 10.0 * map.scale],
                                    );
                                    if crate::map_player_icons::draw_death_marker(
                                        renderer, lookups, dp, num77, 1.0, ui_mouse,
                                        // `DrawPlayerDeathMarker` (`:56455-56462`):
                                        // NO -4 shift (W4-f29 F5).
                                        false,
                                    ) {
                                        death_hovered = true;
                                        death_hover = death_time.map(|t| {
                                            crate::map_player_icons::death_hover_text(&name, t)
                                        });
                                    }
                                }
                                // `Main.cs:57520-57527`: no death marker hovered
                                // and a revenge marker is under the cursor →
                                // `revengeMarker.UseMouseOver(spriteBatch, ref
                                // text, num79)` runs BEFORE `MapIcons.Draw`
                                // (`:57528`): it clears the shared mouse text
                                // (`CoinLossRevengeSystem.cs:294`) and draws the
                                // coin row, which the icon layers then paint
                                // over.
                                if !death_hovered {
                                    if let Some(i) = revenge_hover {
                                        crate::map_player_icons::draw_revenge_mouse_over(
                                            renderer,
                                            lookups,
                                            self.revenge_markers[i].coins_value,
                                            ui_mouse,
                                            num77,
                                            num77.max(1e-6),
                                        );
                                    }
                                }
                                // `Main.cs:57528`: `Main.MapIcons.Draw(...)`
                                // runs LAST in the fullscreen branch — after
                                // the player pins, the death markers and the
                                // revenge row, over their heads. The layer walk
                                // in registration order; the hover text is
                                // collected (and wins on overlap, `:57578-57580`).
                                let (hover, click, pylon_hovered) =
                                    crate::map_layers::map_layers_draw(
                                        renderer,
                                        lookups,
                                        &crate::map_layers::MapIconInputs {
                                            world,
                                            player: player.as_ref(),
                                            item_drops: items,
                                            digtoise,
                                            pings: crate::map_layers::map_pings(map),
                                            pylons: &map_layer_pylons,
                                            near_pylon,
                                            map: Some(map),
                                            team_based_spawns,
                                            mouse: ui_mouse,
                                            map_fullscreen: true,
                                            pylon_tile: map.pylon_tile,
                                            screen,
                                            left_press: self.map_left_press,
                                        },
                                        [0.0, 0.0],
                                        map_offset,
                                        None,
                                        map.scale,
                                        // `Main.cs:57450-57451`/`:57528`: the
                                        // icon draw-scale is `num77 =
                                        // Main.UIScale`, NOT the map zoom
                                        // (`mapFullscreenScale`).
                                        num77,
                                        1.0,
                                    );
                                pylon_click = click;
                                // `TeleportPylonsMapLayer.cs:81`: a pylon
                                // marker hover claims `Main.cancelWormHole`.
                                if pylon_hovered {
                                    map.cancel_wormhole = true;
                                }
                                // A07-0036 / `Main.cs:57530-57542`:
                                // `if (!cancelWormHole && num80 > -1) {
                                // mouseLeftRelease = false; mapFullscreen = false;
                                // ... UnityTeleport(...); TakeUnityPotion(); }`
                                // — the warp itself drains after the gpu block
                                // (`unity_map_warp`); the press is consumed and
                                // the map closes now, like the pylon click.
                                // `cancelWormHole = false;` follows every frame
                                // (`:57538`), then the failed hover clears
                                // `unityMouseOver` (`:57539-57542`).
                                if map.cancel_wormhole {
                                    unity_warp = None;
                                } else if unity_warp.is_some() {
                                    self.ui_left_press = false;
                                    self.map_left_press = false;
                                    map.set_open(false);
                                }
                                map.cancel_wormhole = false;
                                if !unity_flag3 {
                                    self.unity_mouse_over = false;
                                }
                                // `Main.cs:57452-57528`: the hover text is the
                                // C#'s `ref text` write order — the tile name
                                // (`:57441`), the revenge/misc icons
                                // (`:57452-57453`), the NPC heads (`:57456`),
                                // the player names (`:57490`), then the death
                                // duration (`:57515-57518`) or, when no death
                                // marker hovers, `revengeMarker.UseMouseOver`
                                // (`:57524`, which clears `mouseTextString =
                                // ""` — `CoinLossRevengeSystem.cs:294`) — and
                                // FINALLY `MapIcons.Draw` (`:57528`), whose
                                // hovered layer overwrites whatever text was
                                // written before. So the layer hover `hover`
                                // beats the death text, and a revenge hover
                                // clears the tile/pin/head/misc text first.
                                let base_text = pin_hover.or(head_hover).or(misc_hover).or(tile_hover);
                                let after_death = if death_hovered {
                                    death_hover.or(base_text)
                                } else if revenge_hover.is_some() {
                                    None
                                } else {
                                    base_text
                                };
                                let fs_text = hover.or(after_death);
                                // `Main.cs:57461-57507`: the local player's head
                                // is drawn once by the 255-player loop above (the
                                // local slot arm); the former second copy here
                                // was a merge artifact (audit #187 F1) — it
                                // bypassed the `dead` gate and painted a white
                                // border over the team border.
                                // `Main.cs:57548-57567`: the close button draws
                                // AFTER the hover text (`:57578-57581`'s
                                // `MouseText` rides the batch the icon calls
                                // run in; the button's `:57545` batch is the
                                // UI one) — the bottom-left `Map_0`/`Map_4`
                                // icon. K10-6r/K10-28: the block is
                                // `SetZoom_UI`+`UIScaleMatrix`, i.e. logical.
                                let close_scale =
                                    settings.applied_ui_scale(screen.x, screen.y).max(1e-6);
                                // `Main.cs:63862-63867`: the post-map batch
                                // switches to `UIScaleMatrix` + `SetZoom_UI()`,
                                // whose `(int)` casts truncate the logical
                                // screen and pointer (`PlayerInput.cs:2585-2586`,
                                // `:2581-2584`) (`c0124`).
                                let close_screen = ui_zoom_scaled(screen, close_scale);
                                let close_mouse = ui_zoom_scaled(self.mouse_pos, close_scale);
                                let close_pos = ui::chrome::fullmap_close_button_pos(
                                    close_screen,
                                    self.show_frame_rate,
                                );
                                let close_hovered =
                                    ui::chrome::fullmap_close_hover(close_pos, close_mouse);
                                ui::chrome::draw_fullmap_close_button(
                                    renderer,
                                    lookups,
                                    close_screen,
                                    close_scale,
                                    self.show_frame_rate,
                                    close_hovered,
                                );
                                // `Main.cs:57569-57572`'s cursor (and the map's
                                // `MouseText` flush, `:57578-57581`) are deferred
                                // to the map tail below — vanilla draws them AFTER `DrawPlayerChat`
                                // (`Main.cs:63865-63867`: FPS, chat,
                                // `DrawPendingMouseText`, then the second
                                // `DrawCursor(DrawThickCursor())`), so the
                                // tooltip and the pointer are the topmost map
                                // layers (a13-draw-07-1).
                                // The union's single local-head block DROPS
                                // here (research/140 §8.2 hunk 5): the f29
                                // 255-player head loop (`Main.cs:57461-57507`,
                                // above) replaces it — local + remote pins
                                // with the team borders + name hovers.
                                // `Main.cs:63862-63869`: the fullscreen map's
                                // post-map batch is `UIScaleMatrix` +
                                // `SetZoom_UI()`: `DrawFPS()` (`:63864`),
                                // `DrawPlayerChat()` (`:63865`),
                                // `DrawPendingMouseText()` (`:63866`) and
                                // `DrawCursor(DrawThickCursor())` (`:63867`) in
                                // logical UI coordinates. The port pins the
                                // renderer's `ui_scale` to 1.0 for the map
                                // (`draw.rs:1207-1212`), so every layer below
                                // is laid out on the logical `close_screen` /
                                // `close_mouse` and pre-multiplied by
                                // `close_scale` (the same workaround
                                // `draw_fullmap_close_button` uses).
                                // `Main.cs:63864`: `DrawFPS` (`:21910-21945`),
                                // `(4, screenHeight - 24)` logical.
                                // A07-0023 / `Main.cs:63864` → `DrawFPS`
                                // (`:21912`): the map arm sits BEFORE the
                                // `if (!hideUI)` block (`:64039`), so the F11
                                // hide does not suppress the map FPS readout
                                // (`DrawFPS` checks only `showFrameRate`).
                                let show_fps = self.show_frame_rate || self.draw_diag > 0;
                                if show_fps && !crate::env::no_hud()
                                {
                                    let text = draw_fps_text(
                                        frame_rate_from_history(frame_history),
                                        self.gfx_quality.update_rate,
                                        liquids.num_liquid_total(),
                                        self.gfx_quality.quality,
                                        matches!(self.net, crate::app::NetRole::Client(_))
                                            .then_some(self.net_rtt_ms),
                                        self.debug_shared.server_ping,
                                    );
                                    let c = self.mouse_text_color as f32 / 255.0;
                                    hud_text(
                                        renderer,
                                        lookups,
                                        4.0 * close_scale,
                                        (close_screen.y - 24.0) * close_scale,
                                        close_scale,
                                        [c, c, c, c],
                                        &text,
                                    );
                                }
                                // `Main.cs:63865`: `DrawPlayerChat` on the
                                // logical screen (the chat log + input strip
                                // draw over the map; the HUD is suppressed,
                                // the chat is not); `draw_chat` multiplies its
                                // coordinates by the applied `ui_scale`.
                                self.chat.wave_color = self.mouse_text_color;
                                ui::draw_chat(
                                    renderer,
                                    lookups,
                                    close_screen,
                                    &mut self.chat,
                                    &mut self.text_blinker,
                                    close_scale,
                                    ui::UiPulse {
                                        text: self.mouse_text_color as f32 / 255.0,
                                        cursor_scale: self.cursor.scale(),
                                        misc_counter: player
                                            .as_ref()
                                            .map_or(0, |p| p.misc_counter),
                                        disco: self.disco,
                                        global_time: anim_time % 3600.0,
                                        item_anim_ticks:
                                            crate::ui::slot::item_animation_tick(),
                                        thick_mouse: ui::cursor::is_thick_mouse(
                                            settings.mouse_border_color,
                                        ),
                                        holding_item: !self.mouse_item.is_air(),
                                        ess_scale: self.ess_scale,
                                        ..ui::UiPulse::default()
                                    },
                                    settings.glyph_style,
                                );
                                // `Main.cs:63866-63867`: the deferred
                                // `DrawPendingMouseText` (the map's own
                                // `MouseText`, `:57578-57580`) through
                                // `MouseTextInner` (`:20482-20610`: `mouse + 14`,
                                // `+6` ThickMouse, `+34` held item, 40 px clamp,
                                // `mouseTextColor`, four-way shadow at scale 1)
                                // and the thick cursor, over the chat.
                                if let Some(t) = fs_text {
                                    crate::ui::tooltip::draw_mouse_text_scaled(
                                        renderer,
                                        lookups,
                                        close_mouse,
                                        &t,
                                        close_screen,
                                        ui::UiPulse {
                                            text: self.mouse_text_color as f32 / 255.0,
                                            // `Main.ThickMouse` +
                                            // `!Main.mouseItem.IsAir`
                                            // (`Main.cs:20489-20497`).
                                            thick_mouse: ui::cursor::is_thick_mouse(
                                                settings.mouse_border_color,
                                            ),
                                            holding_item: !self.mouse_item.is_air(),
                                            ..ui::UiPulse::default()
                                        },
                                        close_scale,
                                    );
                                }
                                // `Main.cs:63867`: `DrawCursor(DrawThickCursor())`
                                // in the same `UIScaleMatrix` batch — the thick
                                // border ring (`:48064-48134`) and the `(2, 2)`
                                // bonus at the logical pointer, scaled by the
                                // applied `Main.UIScale`. `!Main.gameMenu &&
                                // !Main.InGameUI.IsVisible` — the port draws no
                                // in-game UI over the map (the options window
                                // rides the inventory, which is shut). The
                                // rainbow test is `Player.hasRainbowCursor`
                                // (`Player.cs:37333-37336`), which
                                // `ui::has_rainbow_cursor` models over the
                                // visible accessory slots only.
                                let bonus = crate::ui::cursor::draw_thick(
                                    renderer,
                                    lookups,
                                    &self.cursor,
                                    close_mouse,
                                    settings.mouse_border_color,
                                    close_scale,
                                );
                                crate::ui::cursor::draw_with_bonus(
                                    renderer,
                                    lookups,
                                    &self.cursor,
                                    close_mouse,
                                    bonus,
                                    ui::has_rainbow_cursor(
                                        player.as_ref(),
                                        &self.equip,
                                        &hide_visible_accessory,
                                    ),
                                    anim_time % 3600.0,
                                    close_scale,
                                );
                                // `Main.cs:63871-63875`: the fullscreen-map
                                // arm runs `CaptureManager.Instance.Update(Map)`
                                // then `Draw` when Active, after `DrawMap` and
                                // the cursor.
                                if self.capture.interface.active {
                                    let cap_info = crate::capture::CaptureWorldInfo {
                                        max_tiles_x: world.width,
                                        max_tiles_y: world.height,
                                        screen_width: close_screen.x as i32,
                                        screen_height: close_screen.y as i32,
                                        screen_position_x: camera.x - screen.x * 0.5,
                                        screen_position_y: camera.y - screen.y * 0.5,
                                        map_pos: map.pos,
                                        map_scale: map.scale,
                                    };
                                    let progress = self.capture.get_progress();
                                    self.capture.interface.draw(
                                        renderer,
                                        lookups,
                                        &cap_info,
                                        close_mouse,
                                        true,
                                        close_scale,
                                        // A07-0032: `Main.cursorScale` + local `gravDir == -1`.
                                        self.cursor.scale(),
                                        player.as_ref().is_some_and(|p| p.grav_dir == -1.0),
                                        // A09-0172: `Main.mouseTextColor` pulse.
                                        ui::UiPulse {
                                            text: self.mouse_text_color as f32 / 255.0,
                                            cursor_scale: self.cursor.scale(),
                                            thick_mouse: ui::cursor::is_thick_mouse(
                                                settings.mouse_border_color,
                                            ),
                                            holding_item: !self.mouse_item.is_air(),
                                            // A09-0345: `Main.inventoryBack`
                                            // for the toolbar cell tint.
                                            inventory_back: self.inv_pulse.inventory_back(),
                                            ..ui::UiPulse::default()
                                        },
                                    );
                                    // a09-0226: `DrawCameraLock`
                                    // (`CaptureInterface.cs:1049`) is a
                                    // separate pass after the UI/title.
                                    self.capture.interface.draw_camera_lock(
                                        renderer,
                                        lookups,
                                        &cap_info,
                                        progress,
                                        close_scale,
                                    );
                                }
                            }
                            // The `else if self.map_style == 1` minimap branch
                            // (`Main.cs:55503-55547`) draws above `ui::draw_hud`
                            // now — vanilla renders interface layer 16 (the
                            // minimap, `Main.cs:44796`) before layers 25/27/30
                            // (`:44831/:44841/:44861`), so the hearts and the
                            // inventory paint over the frame.
                        }
                    }

                    // `Main.DrawFPS` / `DebugVisualizer` / `WorldUpdateStepper.
                    // DrawHUD` moved to the pre-interface slot (before
                    // `ui::draw_hud`, a13-draw-07-3): the C# draws them in the
                    // UIScale batch at `Main.cs:64117-64121`, BEFORE
                    // `DrawInterface` (`:64143`), so they sit under the
                    // interface sprites. They also need the HUD branch's
                    // `!fullscreen_map` gate (`DoDraw` returns at `:63852-63886`).

                    let frame = match gpu.surface.get_current_texture() {
                        wgpu::CurrentSurfaceTexture::Success(f)
                        | wgpu::CurrentSurfaceTexture::Suboptimal(f) => Some(f),
                        other => {
                            // a13-draw-07-4 — `DoDraw` has NO early exit
                            // (`Main.cs:63402-64218`): an acquire failure only
                            // skips the present; the tail below (targets
                            // restore, popup/pylon drain, `cancelWormHole`
                            // clear, `lastMouseInterface` latch) still runs.
                            log::debug!("surface acquire skipped: {other:?}");
                            None
                        }
                    };
                    frame_acquired = frame.is_some();
                    if let Some(frame) = frame {
                    let view = frame
                        .texture
                        .create_view(&wgpu::TextureViewDescriptor::default());

                    renderer.aberration = style.aberration_px;
                    // S1-G-13 consumers (`TR_LAYER_TARGETS=1`): the world
                    // renders through the render-target family — the
                    // `RenderToTargets` executor drives the per-layer
                    // callbacks, the skyTarget bind captures the sky range,
                    // and the six `DoDraw` composites land on the screen in
                    // order with the direct-screen entity blocks interleaved
                    // (`Main.cs:57277-57327`, `:62021-62027`, `:62196-63447`).
                    // The fused default below is untouched.
                    if layer_targets_on {
                        // A07-0172 / `Main.cs:63969-63982`: the layer path no
                        // longer drifts `Main.essScale` here (before the layer
                        // callbacks). `LayerFrame` borrows the live pair and
                        // the split `Screen` entity tail steps it between the
                        // players/NPCs and `DrawItems`, exactly as in C#.
                        let now_secs = now.elapsed().as_secs_f32();
                        if let Some(family) = targets_parked.as_mut() {
                            let compositor = compositor_parked
                                .get_or_insert_with(|| tr_render::TargetCompositor::new(&gpu.device));
                            let mut remote_vec: Vec<_> =
                                remote_players.values().cloned().collect();
                            remote_vec.sort_by_key(|rp| rp.id);
                            let held = match live_render_player(player.as_ref()) {
                                Some(_)
                                    if *swing > 0.0
                                        || inventory.get(*selected).is_some_and(|s| {
                                            s.kind != 0 && item::hold_style(s.kind) != 0
                                        }) =>
                                {
                                    inventory
                                        .get(*selected)
                                        .filter(|slot| slot.kind != 0)
                                        .map(|slot| {
                                            (
                                                slot.kind,
                                                *swing / self.swing_max.max(f32::EPSILON),
                                                slot.prefix,
                                            )
                                        })
                                }
                                _ => None,
                            };
                            let armor = [
                                self.equip.armor.first().map_or(0, |s| if s.count > 0 { s.kind } else { 0 }),
                                self.equip.armor.get(1).map_or(0, |s| if s.count > 0 { s.kind } else { 0 }),
                                self.equip.armor.get(2).map_or(0, |s| if s.count > 0 { s.kind } else { 0 }),
                            ];
                            // A07-0004 / `Main.cs:1391`: the layer path's orb
                            // rolls ride the same single `Main.rand` stand-in
                            // (`self.rngs.global()` in `main_rand` below), not
                            // `world.frame_rng`.
                            let layer_orb_ctx = crate::app::spawn_ctx_from(
                                is_front,
                                game_paused_for_specials,
                                *camera,
                                screen,
                                *zoom,
                                self.gfx_quality.max_dust_to_draw,
                            );
                            let mut lf = crate::app::layer_targets::LayerFrame {
                                world,
                                lookups,
                                atlas: atlas.as_ref(),
                                sky,
                                light,
                                scratch,
                                params: &params,
                                ess_scale: &mut self.ess_scale,
                                ess_dir: &mut self.ess_dir,
                                style: &style,
                                entity_lights: &self.entity_lights,
                                anim_time,
                                waterfall,
                                liquid_alpha,
                                sparkle_seed: (*frame_count as u64)
                                    .wrapping_mul(0x9E37_79B9_7F4A_7C15)
                                    ^ world.seed,
                                wind,
                                grass_wind_counter: *grass_wind_counter,
                                tree_wind_counter: *tree_wind_counter,
                                sunflower_wind_counter: *sunflower_wind_counter,
                                vine_wind_counter: *vine_wind_counter,
                                wiring: &self.wiring,
                                party_is_up: crate::world_events::party_is_up(&self.world_events),
                                // W4-g78/a16-rr1-3: the frame's ONE combined
                                // sight value (env pin + the scene's echo
                                // monolith / Spectre Goggles scan, computed at
                                // the `show_invisible` definition above), not
                                // the raw env pin — the layered predicate's 4th
                                // argument is `shouldShowInvisibleBlocks`
                                // (`TileDrawing.cs:1447-1450`).
                                show_invisible_blocks: show_invisible,
                                not_retro: !matches!(
                                    *light_mode,
                                    tr_core::lighting::LightMode::Retro
                                        | tr_core::lighting::LightMode::Trippy
                                ),
                                background_enabled: settings.background,
                                // `Lighting.GlobalBrightness` (`Lighting.cs:
                                // 109-116`): 1.0 while the local player is
                                // blinded, else 1.2 (the backdrop ramp base).
                                global_brightness: if player
                                    .as_ref()
                                    .is_some_and(|p| p.blind)
                                {
                                    1.0
                                } else {
                                    1.2
                                },
                                // `LiquidRenderer` frames, `Main.cloudAlpha`,
                                // `Main.critterCage`, `Main.chest[]` and the
                                // cage animator (`draw_tiles`' g68/f14/d58
                                // tail).
                                liquid_frames: (liquid_anim_frame, liquid_waterfall_frame),
                                rain_cloud_alpha: rain.visual_alpha(),
                                critter_cage: &mut self.critter_cage,
                                chests: &self.world_chests,
                                cage_anim: &mut self.cages,
                                // `LiquidRenderer._random` + `Main.dust` + the
                                // `NewDust` cull ctx + `Main.martianLight`.
                                liquid_rand: &mut self.liquid_rand,
                                dust,
                                spawn_ctx: &draw_spawn_ctx,
                                martian_light: self.martian_light,
                                orb_ctx: &layer_orb_ctx,
                                game_paused: game_paused_for_specials,
                                latest_filter_strength: filter_driver.latest_filter_strength,
                                // `Filters.Scene["Noir"].Opacity` (`TileDrawing.cs:1297`).
                                noir_opacity: filter_driver
                                    .board
                                    .state_opacity(tr_core::scene::FilterId::Noir),
                                // `Main.netMode` / `Main.myPlayer` — the 209
                                // glow portal colour (`PortalHelper.cs:383-391`).
                                net_mode: crate::bug_net::role_net_mode(&self.net),
                                my_player: self.local_id as i32,
                                tile_draw_rand: &mut self.tile_draw_rand,
                                tile_anim: &self.tile_anim,
                                temporary_animations: &self.temporary_animations,
                                camera: draw_cam,
                                zoom: world_zoom,
                                screen,
                                sky_zoom: bg_zoom,
                                cave_parallax: cave_parallax(settings.parallax_scroll),
                                // `filters[...]`: the local player's center for
                                // the 579 eye row (`TileDrawing.cs:5194`, c5263).
                                local_player_center_x: player.as_ref().map(|p| p.center().0),
                                // A07-0158: the split `Screen` layer tail also
                                // draws the hardcore ghost in the LocalPlayer
                                // slot (`draw_post_projectile_players_and_npcs`).
                                player: live_render_player(player.as_ref())
                                    .or_else(|| player.as_ref().filter(|p| p.ghost)),
                                player_assets,
                                held,
                                armor,
                                npcs,
                                npc_assets,
                                items,
                                remote: &remote_vec,
                                edit_target: *edit_target,
                                // W4-g68: the leaf spawns land in the gore pool
                                // directly; `Main.rand` is the bare global
                                // stream (the tile-draw emission runs outside
                                // every SwapRandom block in the C#).
                                gore,
                                main_rand: self.rngs.global(),
                                // `TileDrawing._isActiveAndNotPaused` =
                                // `!WorldUpdateStepper.DrawnThisUpdate`
                                // (`TileDrawing.cs:474`, `FocusHelper.cs:27`)
                                // — the C# does NOT include `gamePaused`; a
                                // second draw in one update is what suppresses
                                // the cell dust.
                                emit_effects: !self.stepper.drawn_this_update
                                    && !crate::env::no_wind(),
                                // `FocusHelper.AllowMiscDustEffects`
                                // (`FocusHelper.cs:39`) — the bone-arm tip
                                // puffs' own gate (a18-mb1-1).
                                allow_misc_dust: !self.stepper.drawn_this_update,
                                // W4-g72 closeout delta 64d §2: the frame's
                                // scene metrics + the App's cavern-style
                                // latch for the 14-arg draw_background.
                                metrics: &self.scene_metrics,
                                bg_style: self.bg_style,
                                ug_back: &mut self.ug_back,
                                // `draw_3204`: the drama pieces/blasts the
                                // `All` walk emits at the behind-gore seam.
                                scene_state,
                            };
                            // The skyTarget gate (`Main.cs:62021-62027`):
                            // `CanCapture || ForegroundSunlightEffects` (the
                            // live setting `Main.cs:441`, default true
                            // `:66574`) AND the target
                            // path / not-fullscreen-map / not-fancy-UI /
                            // not-Retro. The port's `onlyDrawFancyUI` is false.
                            let can_capture = tr_core::scene::FilterId::ALL
                                .iter()
                                .any(|&id| filter_driver.board.in_list(id));
                            let not_retro = !matches!(
                                *light_mode,
                                tr_core::lighting::LightMode::Retro
                                    | tr_core::lighting::LightMode::Trippy
                            );
                            let map_fullscreen =
                                settings.map_enabled && map.as_ref().is_some_and(|m| m.open);
                            let sky_active = tr_render::sky_target_active(
                                can_capture,
                                settings.foreground_sunlight,
                                false,
                                map_fullscreen,
                                false,
                                not_retro,
                            );
                            // A07-0041 / `Main.cs:63805`, `FilterManager.cs:146-199`:
                            // when `flag3` (`sky_active`) holds and the post pipeline is
                            // present, `BeginCapture(screenTarget)` routes the whole world
                            // (skyTarget + layers + direct-screen blocks + fx + water) into
                            // `screenTarget`; `EndCapture` then composites it and runs the
                            // active `Filters.Scene` chain onto the backbuffer before the
                            // map/interface. Without the post pipeline (or with `flag3`
                            // false) the old direct-to-view path stays.
                            let capture = sky_active
                                && post.is_some()
                                && !fullscreen_map_frame;
                            let capture_view = if capture {
                                family.screen.clear_transparent(&gpu.device, &gpu.queue);
                                Some(family.screen.view().clone())
                            } else {
                                None
                            };
                            let world_dst: &wgpu::TextureView =
                                capture_view.as_ref().unwrap_or(&view);
                            crate::app::layer_targets::render_sky_target(
                                gpu, renderer, family, &lf, compositor, world_dst, sky_active, now_secs,
                            );
                            tile_stats = crate::app::layer_targets::render_layer_targets(
                                gpu, renderer, family, &mut lf, compositor,
                                &mut self.layer_render_count, render_now_frame, projectile_fx_len,
                                world_dst, now_secs,
                            );
                            // c2019: the behind pass consumed the previous
                            // frame's latch; publish this frame's re-latch for
                            // the next frame's `DrawBackGore`.
                            if let Some(on) = deferred_back_gore.take() {
                                crate::render::gore::set_draw_back_gore(on);
                            }
                            // The fx-range passes the frame pushed above
                            // (rain/gore/dust/leaves/wires/projectiles, the
                            // screen-fx tail) ride the world range; render
                            // them over the tile composite, under the water
                            // (`Main.cs:62279-62315`'s entity section).
                            let fx_stats = renderer.render_fx_only(
                                gpu, world_dst, draw_cam.to_array(), world_zoom, now_secs,
                            );
                            stats.instances += fx_stats.instances;
                            stats.draw_calls += fx_stats.draw_calls;
                            stats.uploaded_bytes += fx_stats.uploaded_bytes;
                            // The waterTarget composite after the entity
                            // passes (`Main.cs:62308`).
                            crate::app::layer_targets::composite_water(
                                gpu, renderer, family, &lf, compositor, world_dst, now_secs,
                            );
                            if capture {
                                if let Some(post) = post.as_mut() {
                                    // A07-0041 / `FilterManager.cs:146-199`:
                                    // EndCapture clears the final target, draws the
                                    // captured screenTarget into it, then runs the active
                                    // `Filters.Scene` chain (with the `ColorOfTheSkies`
                                    // tint) onto the backbuffer. `post.scene_view` is the
                                    // port's `screenTargetSwap` / filter source texture.
                                    let scene = post.scene_view(gpu).clone();
                                    let size = family.screen.texture().size();
                                    renderer.draw_target_with(
                                        compositor,
                                        gpu,
                                        &scene,
                                        family.screen.view(),
                                        (size.width, size.height),
                                        [0.0, 0.0],
                                        [screen.x * 0.5, screen.y * 0.5],
                                        1.0,
                                        screen.to_array(),
                                        now_secs,
                                        wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                                    );
                                    let noise = noise_tex.as_ref();
                                    let water_in_view = filter_driver.water_wanted()
                                        && !scratch.water_rects.is_empty();
                                    if let Some(mask) = water_mask.as_mut() {
                                        if water_in_view {
                                            mask.render(
                                                &gpu.device,
                                                &gpu.queue,
                                                (gpu.config.width, gpu.config.height),
                                                draw_cam.to_array(),
                                                world_zoom,
                                                &scratch.water_rects,
                                            );
                                        } else {
                                            mask.release();
                                        }
                                    }
                                    let mut chain = filter_driver.chain(water_in_view);
                                    if chain.is_empty() {
                                        // No filter: the `Color.White` passthrough
                                        // (`FilterManager.cs:198`).
                                        chain.push(tr_render::FilterPass {
                                            params: tr_render::FilterParams::NEUTRAL,
                                            pass: tr_render::PassId::PASSTHROUGH,
                                        });
                                    } else {
                                        let tint =
                                            [sky_tint[0], sky_tint[1], sky_tint[2], 1.0];
                                        for pass in chain.iter_mut() {
                                            pass.params.tint = tint;
                                        }
                                    }
                                    post.apply_filters(
                                        gpu,
                                        &view,
                                        &chain,
                                        tr_render::FilterImages {
                                            noise,
                                            noir_noise: noir_noise_tex.as_ref(),
                                            dst_noise: dst_noise_tex.as_ref(),
                                            water_mask: water_mask
                                                .as_ref()
                                                .and_then(|m| m.texture()),
                                        },
                                    );
                                }
                            }
                            // The map batches + the interface over the
                            // composited world (the fx range holds the
                            // rain/gore/projectile passes pushed above).
                            // A07-0003: the front-end UIScaleMatrix override
                            // is a `gameMenu` path only; the in-world keyboard
                            // renders its UI in the normal in-world batch.
                            if is_front {
                                renderer.set_screen_override(Some([
                                    ui_screen.x,
                                    ui_screen.y,
                                ]));
                            }
                            let ui_stats = renderer.render_map_ui(
                                gpu, &view, draw_cam.to_array(), *zoom, now_secs,
                            );
                            renderer.set_screen_override(None);
                            stats.instances += ui_stats.instances;
                            stats.draw_calls += ui_stats.draw_calls;
                            stats.uploaded_bytes += ui_stats.uploaded_bytes;
                        }
                        if let Some(on) = deferred_back_gore.take() {
                            crate::render::gore::set_draw_back_gore(on);
                        }
                    } else if let Some(post) = post.as_mut().filter(|_| !fullscreen_map_frame) {
                        // A07-0023 / `Main.cs:63727`: `flag3` requires
                        // `!mapFullscreen`, so a fullscreen-map frame takes the
                        // direct renderer arm below (no filter capture or
                        // filter composite).
                        let scene = post.scene_view(gpu);
                        // The vanilla order puts the filters between the world draw
                        // and `DrawMap`/`DrawInterface` (`Main.DoDraw`): the world
                        // and the world-effect ranges render into the post target,
                        // the filter chain lands on the screen, then the map
                        // batches and the interface draw over the filtered frame.
                        let now_secs = now.elapsed().as_secs_f32();
                        stats = renderer.render_world_fx(
                            gpu,
                            scene,
                            draw_cam.to_array(),
                            world_zoom,
                            now_secs,
                            wgpu::Color {
                                r: 0.045,
                                g: 0.055,
                                b: 0.085,
                                a: 1.0,
                            },
                        );
                        let noise = noise_tex.as_ref();
                        // Phase 4: the water mask exists only while the
                        // WaterDistortion filter is visible AND the liquid pass
                        // drew water this frame (plan: "the second target only
                        // while WaterDistortion is active"; with no water the pass
                        // is the identity, so it and the target are skipped).
                        let water_in_view =
                            filter_driver.water_wanted() && !scratch.water_rects.is_empty();
                        if let Some(mask) = water_mask.as_mut() {
                            if water_in_view {
                                mask.render(
                                    &gpu.device,
                                    &gpu.queue,
                                    (gpu.config.width, gpu.config.height),
                                    draw_cam.to_array(),
                                    world_zoom,
                                    &scratch.water_rects,
                                );
                            } else {
                                mask.release();
                            }
                        }
                        let mut chain = filter_driver.chain(water_in_view);
                        if chain.is_empty() {
                            // No filter: the NEUTRAL passthrough (DW-2.1 identity).
                            // `FilterManager.cs:198` draws this branch with `Color.White`.
                            chain.push(tr_render::FilterPass {
                                params: tr_render::FilterParams::NEUTRAL,
                                pass: tr_render::PassId::PASSTHROUGH,
                            });
                        } else {
                            // `FilterManager.EndCapture` multiplies every filtered
                            // composite by `Main.ColorOfTheSkies` (`FilterManager.cs:172`
                            // intermediate, `:194` final) — the atmo-dimmed sky bytes
                            // (`sky_tint`, from `UpdateAtmosphereTransparencyToSkyColor`,
                            // `Main.cs:64918-64926`). NEUTRAL's white tint stays the
                            // no-filter `Color.White` draw (`:198`).
                            let tint = [sky_tint[0], sky_tint[1], sky_tint[2], 1.0];
                            for pass in chain.iter_mut() {
                                pass.params.tint = tint;
                            }
                        }
                        post.apply_filters(
                            gpu,
                            &view,
                            &chain,
                            tr_render::FilterImages {
                                noise,
                                noir_noise: noir_noise_tex.as_ref(),
                                dst_noise: dst_noise_tex.as_ref(),
                                water_mask: water_mask.as_ref().and_then(|m| m.texture()),
                            },
                        );
                        if is_front {
                            renderer.set_screen_override(Some([ui_screen.x, ui_screen.y]));
                        }
                        let ui_stats =
                            renderer.render_map_ui(gpu, &view, draw_cam.to_array(), *zoom, now_secs);
                        renderer.set_screen_override(None);
                        stats.instances += ui_stats.instances;
                        stats.draw_calls += ui_stats.draw_calls;
                        stats.uploaded_bytes += ui_stats.uploaded_bytes;
                    } else if is_front {
                        // `Main.PreDrawMenu`'s `UIScaleMatrix`: the menu's
                        // interface half renders at the logical grid and the
                        // viewport override stretches it to the backbuffer.
                        // `render` splits into the same two calls so only the
                        // UI range sees the override (the world range already
                        // rendered at the physical size).
                        stats = renderer.render_world_fx(
                            gpu,
                            &view,
                            draw_cam.to_array(),
                            world_zoom,
                            now.elapsed().as_secs_f32(),
                            wgpu::Color {
                                r: 0.045,
                                g: 0.055,
                                b: 0.085,
                                a: 1.0,
                            },
                        );
                        renderer.set_screen_override(Some([ui_screen.x, ui_screen.y]));
                        let ui_stats = renderer.render_map_ui(
                            gpu,
                            &view,
                            draw_cam.to_array(),
                            *zoom,
                            now.elapsed().as_secs_f32(),
                        );
                        renderer.set_screen_override(None);
                        stats.instances += ui_stats.instances;
                        stats.draw_calls += ui_stats.draw_calls;
                        stats.uploaded_bytes += ui_stats.uploaded_bytes;
                    } else {
                        stats = renderer.render(
                            gpu,
                            &view,
                            draw_cam.to_array(),
                            world_zoom,
                            now.elapsed().as_secs_f32(),
                            wgpu::Color {
                                r: 0.045,
                                g: 0.055,
                                b: 0.085,
                                a: 1.0,
                            },
                        );
                    }
                    if let Some(path) = shot_path.as_ref() {
                        if *frame_count >= *shot_at {
                            log::info!(
                                "shot camera px {:.2},{:.2} (tile {:.3},{:.3}) zoom {:.3}",
                                camera.x,
                                camera.y,
                                camera.x / TILE_PX,
                                camera.y / TILE_PX,
                                *zoom
                            );
                            capture_frame(gpu, &frame.texture, path);
                            gpu.queue.present(frame);
                            std::process::exit(0);
                        }
                    }
                    gpu.queue.present(frame);
                    }
                    // Publish this frame's waterfall `AddLight` list for the
                    // NEXT frame's light compute (`c0128`/a13-051) — empty when
                    // `DoDraw_Waterfalls` was skipped (`hideWater`,
                    // `Main.cs:65030`, or no waterfall).
                    // A07-0020 / `LightingEngine.cs:211-237`: while
                    // `Main.gamePaused` the frozen `Main.GameUpdateCount` keeps
                    // the engine on the `_oldPerFrameLights` arm, so a paused
                    // frame keeps the previous waterfall rows instead of
                    // replacing them with the empty pause-gated list (`c1585`).
                    if !self.game_paused {
                        scratch.waterfall_lights = waterfall_lights_next;
                    }
                }
            }
            // S1-G-13 consumers: put the parked family + compositor back.
            self.targets = targets_parked;
            self.target_compositor = compositor_parked;
        // The popup click's `OpenAchievementsAndGoto` (S1-E-26 wave A) —
        // the field borrows are released, so the overlay open + scroll lands
        // for the next frame's draw.
        if let Some(name) = popup_goto {
            self.open_achievements_and_goto(name);
        }
        // The fullscreen pylon marker click (`TeleportPylonsMapLayer.cs:
        // 90-109`) — drained here, the field borrows released.
        if let Some(click) = pylon_click {
            self.handle_pylon_map_click(click);
        }
        // A07-0036 / `Main.cs:57530-57537`: the fullscreen Unity Potion warp
        // (close the map, UnityTeleport, TakeUnityPotion) — drained here, the
        // field borrows released (the pylon-click convention).
        if let Some((x, y)) = unity_warp {
            self.unity_map_warp(x, y);
        }
        // `Main.cs:56006`: the fullscreen tail clears `cancelWormHole` every
        // frame (the pylon hover re-arms it on the next draw).
        if self.map.as_ref().is_some_and(|m| m.open) {
            if let Some(m) = self.map.as_mut() {
                m.cancel_wormhole = false;
            }
        } else {
            // `Main.cs:63888`: `unityMouseOver = false` outside the fullscreen
            // map.
            self.unity_mouse_over = false;
        }
        // W4-g56 — `Main.cs:61811-61812`: `lastMouseInterface =
        // mouseInterface; mouseInterface = false` at the update tail. The
        // port recomputes the hover surfaces here (the draw tail — the
        // button state cannot change mid-frame, the buff-latch precedent);
        // the next draw's `TryInteractingWithVoidLens` reads it. The
        // builder-accessory column's hover (`DrawBuilderAccToggles`'s
        // `player.mouseInterface = true`, `Main.cs:47353-47590`) is folded in
        // rather than clobbered (a13-draw-06-1/a13-draw-07-2) and the column's
        // hit test now lives in `mouse_interface_now()` itself
        // (`ui::builder_toggles::builder_toggle_hit`), so the live world-use
        // gates see it too.
        self.last_mouse_interface = builder_toggle_hover || self.mouse_interface_now();
        if frame_acquired {
            Some((stats, tile_stats))
        } else {
            None
        }
    }

    /// The `UIWorldGenDebug` driver's per-frame feed (W4-f23 closeout item 1):
    /// the live job's per-step snapshot + the executed pipeline's descriptors.
    /// `None` when no generation job runs (the `TR_UI=worldload` preset parks a
    /// fixed snapshot with no worker — the debug overlay has nothing to feed).
    pub(crate) fn worldgen_debug_feed(&self) -> Option<ui::worldgen_debug::DebugFeed> {
        let job = self.world_gen_job.as_ref()?;
        let snap = job.snapshot();
        Some(ui::worldgen_debug::DebugFeed {
            steps: tr_core::worldgen::pipeline::executed_steps(job.micro_flags),
            current_step: snap.current_step,
            completed_steps: snap.completed_steps,
            micro_flags: job.micro_flags,
            classic_flags: job.seed_flags,
            // A08-0020: the row-click `Pass.Enable()`/`Disable()` overrides.
            enabled_overrides: job.pass_overrides(),
        })
    }

    /// `Recipe.UpdateRecipeList`'s raw availableRecipe list
    /// (`Recipe.cs:230-259`): the owned counts fold the inventory and the
    /// in-range chests; the environment reads the adjacency scan and the
    /// zone flags. `Main.focusRecipe` indexes THIS list
    /// (`NewCraftingUI.cs:610`, `:622`, `:904`), not the filter-narrowed
    /// grid. Extracted from the draw region (W4-f23 closeout item 2) so the
    /// rebuild reads the same inputs from either C# draw site — the modern
    /// grid (`:585`) and the classic pip-list arm (`Main.cs:42806`).
    pub(super) fn craft_raw_list(&self) -> Vec<usize> {
        self.craft_raw_and_owned().0
    }

    /// `Recipe.UpdateRecipeList`'s refocus tail (`Recipe.cs:232-233`,
    /// `:238`/`:257`, `TryRefocusingRecipe` `:477-495`): capture
    /// `oldRecipe` from the previous `availableRecipe` snapshot at
    /// `focusRecipe`, rebuild/follow it into the new list, then store the
    /// new snapshot. Extracted from the draw region so the headless test
    /// drives the real wiring instead of scanning `draw.rs` source text
    /// (audit-4 c0981).
    pub(crate) fn craft_refocus_tail(&mut self, craft_available: &[usize]) {
        if !self.inventory_open {
            return;
        }
        let old_recipe = self
            .craft_last_available
            .get(self.focus_recipe.max(0) as usize)
            .copied()
            .unwrap_or(0);
        self.focus_recipe =
            craft::try_refocusing_recipe(craft_available, old_recipe, self.focus_recipe);
        if self.craft_last_available.as_slice() != craft_available {
            self.craft_last_available.clear();
            self.craft_last_available.extend_from_slice(craft_available);
        }
    }

    /// [`Self::craft_raw_list`] plus the folded `Recipe._ownedItems` map
    /// (`Recipe.cs:313-320`, `CollectItemsToCraftWithFrom` `:366-373`): the
    /// modern crafting detail's material row reads it for the owned number and
    /// `enough` flag (`NewCraftingUI.cs:469-480`, K2-1). Computed once per
    /// frame next to the available list so both see the same inventory.
    pub(super) fn craft_raw_and_owned(
        &self,
    ) -> (
        Vec<usize>,
        std::collections::HashMap<u16, u32>,
        Option<crate::craft::CraftEnv>,
    ) {
        // The reach (`Player.tileRangeX/Y` + `TileReachCheckSettings.Simple`):
        // the Extendo Grip / the Architect's Gizmo Pack / the Hand of Creation
        // (5126), the equipped Toolbox, the Journey mode's Far Placement Range
        // power and the artisan loaf. The accessory scan is `UpdateEquips`'
        // 3..10 loop (`Player.cs:13040-13044`); the Toolbox's +1/+1 rides
        // `ApplyEquipFunctional` on the equipped accessory, not the cursor
        // item (`Player.cs:14954-14958`).
        let reach = self.player.as_ref().map_or((5, 3), |p| {
            // `Player.cs:13029-13035`: the accessory loop only runs
            // `ApplyEquipFunctional` on `IsItemSlotUnlockedAndUsable` slots
            // (slot 8 needs the Demon Heart + expert, slot 9 master).
            let range_acc = (3..10).any(|i| {
                p.is_item_slot_unlocked_and_usable(i)
                    && matches!(p.equipped[i], 2215 | 3061 | 5126)
            });
            let toolbox = (3..10)
                .any(|i| p.is_item_slot_unlocked_and_usable(i) && p.equipped[i] == 1923);
            craft::tile_reach(
                range_acc,
                toolbox,
                // `Main.IsJourneyMode` (`Main.cs:2833`): `Player.cs:18918`.
                self.creative_powers.far_placement_range() && self.world.game_mode == 3,
                p.ate_artisan_bread,
            )
        });
        let open_chests = self.open_chest_indices();
        let (adj, in_range) = self
            .player
            .as_ref()
            .map(|p| {
                (
                    craft::scan_adjacent(&self.world, p, reach),
                    craft::chests_in_range_with_projectiles_open(
                        &self.world,
                        p,
                        &self.world_chests,
                        self.projectiles.slots(),
                        self.settings.craft_from_nearby_chests,
                        crate::chest::use_void_bag(self),
                        &open_chests,
                    ),
                )
            })
            .unwrap_or_else(|| {
                (
                    craft::Adjacent {
                        tiles: Vec::new(),
                        water: false,
                        honey: false,
                        lava: false,
                        alchemy_table: false,
                    },
                    Vec::new(),
                )
            });
        let zones = craft::Zones {
            snow: self.scene_metrics.zone_snow,
            graveyard: self.scene_metrics.zone_graveyard,
        };
        // `Recipe.CanCraft`'s two gates (`Recipe.cs:349-356`).
        let gates = craft::Gates {
            unlocked_biome_torches: self
                .player
                .as_ref()
                .map_or(false, |p| p.unlocked_biome_torches),
            // `SpecialSeedFeatures.Mechdusa` (`SpecialSeedFeatures.cs:119-127`).
            mechdusa: self.world.seeds.contains(tr_core::seeds::SeedFlags::REMIX)
                && self
                    .world
                    .seeds
                    .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY),
        };
        let env = crate::craft::CraftEnv {
            adj,
            zones,
            gates,
            // `WorldGen.crimson` (`Recipe.GetRequiredTileStyle`, `Recipe.cs:16738-16749`).
            crimson: self.world.crimson,
        };
        let no_banks: [crate::bank::BankStore; 4] =
            std::array::from_fn(|_| std::array::from_fn(|_| crate::item::EMPTY_SLOT));
        let owned = craft::collect_owned(
            &self.inventory,
            &self.equip,
            &self.world_chests,
            self.player.as_ref().map_or(&no_banks, |p| &p.banks),
            &in_range,
        );
        // A5 C0181: reuse the `owned` map collected above for the available
        // filter instead of calling `craft::available_with_gates`, which ran a
        // second `collect_owned` scan over the same inventory/chests. The guide
        // arm (`Recipe.cs:235-241`) is the only branch that discards `owned`,
        // and `available_with_gates` returns `collect_guide_recipes` before
        // its own scan, so it stays delegated.
        let available = if self.guide_item.kind != 0 {
            craft::available_with_gates(
                &self.inventory,
                &self.equip,
                &self.world_chests,
                self.player.as_ref().map_or(&no_banks, |p| &p.banks),
                &in_range,
                &env.adj,
                &env.zones,
                None,
                // `Recipe.cs:235-241`: a non-air `Main.guideItem` replaces the
                // whole list (`collect_guide_recipes`); `Some(0)` is air and
                // falls through to the normal scan.
                Some(self.guide_item.kind),
                &env.gates,
            )
        } else {
            // `Recipe.cs:230-259`: `filter` is `None` here, so this mirrors
            // `available_with_gates`'s normal arm exactly (`craftable` then
            // the two world/player gates, `Recipe.cs:349-356`).
            craft::RECIPES
                .iter()
                .enumerate()
                .filter(|(_, r)| {
                    craft::craftable(r, &owned, &env.adj, &env.zones)
                        && !(r.need_mechdusa && !env.gates.mechdusa)
                        && !(r.need_torch_gods_favor && !env.gates.unlocked_biome_torches)
                })
                .map(|(i, _)| i)
                .collect()
        };
        (available, owned, Some(env))
    }
}

/// `Utils.PlotTileLine(start, end, width, DelegateMethods.CastLightOpen)`
/// (`Utils.cs:2445-2485`): the shared walk (`storm_lightning::plot_tile_line`,
/// the Bresenham centre line plus the half-width perpendicular band) with the
/// keep-one `CastLightOpen` delegate (`tile_lights::cast_light_open`,
/// `DelegateMethods.cs:726-741`). `rgb` is the C# `DelegateMethods.v3_1` the
/// caller sets before the walk; the delegate lights only OPEN tiles.
fn cast_light_line(
    world: &tr_core::World,
    rgb: [f32; 3],
    start: (f32, f32),
    end: (f32, f32),
    width: f32,
    out: &mut Vec<(i32, i32, [f32; 3])>,
) {
    let env = crate::tile_lights::CastLightEnv {
        rgb,
        origin: Vec2::ZERO,
        range: 0.0,
    };
    // The `Vector2` overload widens to the `Vector2D` one (`Utils.cs:2445`);
    // the f32 endpoints convert first, the walk itself runs in f64.
    crate::storm_lightning::plot_tile_line(
        (start.0 as f64, start.1 as f64),
        (end.0 as f64, end.1 as f64),
        width as f64,
        &mut |tx, ty| crate::tile_lights::cast_light_open(world, tx, ty, &env, out),
    );
}

/// c16145 — `AI_075`'s Laser Drill 445 beam flood (`Projectile.cs:67288-67305`):
/// when the owner hand (`RotatedRelativePoint(MountedCenter)`) sits `>= 30f`
/// from the beam centre the last `dist - 30f` px toward the hand are lit with
/// `PlotTileLine(Center - vector6, Center, 8f, CastLightOpen)` and
/// `v3_1 = vector5 * 0.8f`, where `vector5` is the `localAI[0]/60` triangle
/// wave `Lerp((0,1,0.7), (0,0.7,1), 1 - num12 * 2) * 0.5` (`:67290-67297`).
/// The `>= 5f` centre `AddLight` half stays in `proj_ai_lights`. RNG-free.
fn laser_drill_light_cast(
    world: &tr_core::World,
    p: &crate::projectile::Projectile,
    owner: &crate::player::Player,
) -> Vec<(i32, i32, [f32; 3])> {
    let mut out = Vec::new();
    let (mx, my) = owner.mounted_center();
    let hand = owner.rotated_relative_point(Vec2::new(mx, my), 0);
    let center = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
    let dist = hand.distance(center);
    if dist < 5.0 {
        return out;
    }
    let mut num12 = p.local_ai[0] / 60.0;
    if num12 > 0.5 {
        num12 = 1.0 - num12;
    }
    let t = 1.0 - num12 * 2.0;
    let lerp = |a: f32, b: f32| a + (b - a) * t;
    let vector5 = [
        lerp(0.0, 0.0) * 0.5,
        lerp(1.0, 0.7) * 0.5,
        lerp(0.7, 1.0) * 0.5,
    ];
    if dist >= 30.0 {
        let len = (center - hand).length();
        let v6 = (center - hand) * ((dist - 30.0) / len);
        let rgb = [vector5[0] * 0.8, vector5[1] * 0.8, vector5[2] * 0.8];
        cast_light_line(
            world,
            rgb,
            (center.x - v6.x, center.y - v6.y),
            (center.x, center.y),
            8.0,
            &mut out,
        );
    }
    out
}

/// `AI_124`'s light half (`Projectile.cs:35598-35634`): the four
/// `PlotTileLine(..., CastLightOpen)` walks the 650 Suspicious Looking
/// Tentacle and the 895 Fairy Queen / 896 Pumpking pets cast every tick — the
/// pet's `Center → Center + velocity * 6` pair (20 px band) and its
/// `Left → Right` pair (20 px), then the owner's same pair at 40 px.
/// 650 keeps one colour throughout (`:35600`, `(0.5,0.9,1) * 2`); 895/896
/// rewrite `v3_1` between the pet and owner walks (`:35609-35617`,
/// `:35623-35631`) and dim their base by `0.8` in the Retro/Trippy modes
/// (`:35612`/`:35626` — `Main.netMode != 2` is the single-player default).
/// Returns the lit cells; the caller feeds them into the frame's
/// `EntityLights` (one render frame late, the draw-side library convention).
fn pet_light_casts(
    world: &tr_core::World,
    p: &crate::projectile::Projectile,
    owner: &crate::player::Player,
    retro: bool,
) -> Vec<(i32, i32, [f32; 3])> {
    let mut out = Vec::new();
    // `Entity.Center`/`Left`/`Right` (`Entity.cs:50-84`): the centre point
    // and the horizontal band at `y + height / 2`.
    let center = (p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
    let pet_mid_y = p.pos.y + p.h * 0.5;
    let pet_lead = (center.0 + p.vel.x * 6.0, center.1 + p.vel.y * 6.0);
    let (ocx, ocy) = owner.center();
    let owner_mid_y = owner.y + owner.height * 0.5;
    let owner_lead = (ocx + owner.vx * 6.0, ocy + owner.vy * 6.0);
    match p.kind {
        crate::projectile::SUSPICIOUS_TENTACLE => {
            // `:35600-35605` — `(0.5, 0.9, 1) * 2` for all four walks.
            let rgb = [1.0, 1.8, 2.0];
            cast_light_line(world, rgb, center, pet_lead, 20.0, &mut out);
            cast_light_line(
                world,
                rgb,
                (p.pos.x, pet_mid_y),
                (p.pos.x + p.w, pet_mid_y),
                20.0,
                &mut out,
            );
            cast_light_line(world, rgb, (ocx, ocy), owner_lead, 40.0, &mut out);
            cast_light_line(
                world,
                rgb,
                (owner.x, owner_mid_y),
                (owner.x + owner.width, owner_mid_y),
                40.0,
                &mut out,
            );
        }
        crate::projectile::FAIRY_QUEEN_PET | crate::projectile::PUMPKING_PET => {
            // `:35609` `(1, 0.6, 1) * 1.5` / `:35623` `(1, 0.7, 0.05) * 1.5`,
            // then the retro dim (`:35612`/`:35626`), the pet pair at
            // `* 1.5` (`:35614`/`:35628`) and the owner pair at `* 0.75`
            // (`:35617`/`:35631`). Widths: 30 px on the lead line, 20 px on
            // the body pair, 40 px on both owner walks.
            let base = if p.kind == crate::projectile::FAIRY_QUEEN_PET {
                [1.0f32, 0.6, 1.0]
            } else {
                [1.0, 0.7, 0.05]
            };
            let dim = if retro { 0.8f32 } else { 1.0 };
            let pet_rgb = base.map(|c| c * 1.5 * dim * 1.5);
            let owner_rgb = base.map(|c| c * 1.5 * dim * 0.75);
            cast_light_line(world, pet_rgb, center, pet_lead, 30.0, &mut out);
            cast_light_line(
                world,
                pet_rgb,
                (p.pos.x, pet_mid_y),
                (p.pos.x + p.w, pet_mid_y),
                20.0,
                &mut out,
            );
            cast_light_line(world, owner_rgb, (ocx, ocy), owner_lead, 40.0, &mut out);
            cast_light_line(
                world,
                owner_rgb,
                (owner.x, owner_mid_y),
                (owner.x + owner.width, owner_mid_y),
                40.0,
                &mut out,
            );
        }
        _ => {}
    }
    out
}

/// `Main.DoUpdate_AnimateTileGlows`' martianLight half (`Main.cs:18531-
/// 18541`) rides the shared [`bounce_oscillator`] with `step = 0.015` at the
/// draw site (`draw.rs`, the `GLOBAL_ANIM_STEP` tick; a13-draw-08-2 deleted
/// the test-only copy so the witnesses exercise production).
#[cfg(test)]
mod w4_g12_martian_light_tests {
    // a13-draw-08-2: the tests drive the PRODUCTION stepper (the same
    // `bounce_oscillator` the draw calls with `0.015`) instead of the old
    // test-only `tick_martian_light` shadow copy.
    use super::bounce_oscillator;

    /// The bounce starts at (1, +1) (`Main.cs:1330-1332`): the first
    /// tick overshoots to 1.015, clamps back to 1 and flips the dir —
    /// the same first-tick shape as the demon torch.
    #[test]
    fn w4_g12_the_first_tick_clamps_and_flips_like_demon_torch() {
        let (mut l, mut d) = (1.0f32, 1.0f32);
        (l, d) = bounce_oscillator(l, d, 0.015);
        assert_eq!((l, d), (1.0, -1.0));
        (l, d) = bounce_oscillator(l, d, 0.015);
        assert!((l - 0.985).abs() < 1e-6, "the second tick descends: {l}");
        assert_eq!(d, -1.0);
    }

    /// The bottom clamp mirrors the top: below 0 snaps to 0 and flips
    /// to +1; both clamps are independent `if`s (no else).
    #[test]
    fn w4_g12_the_bottom_clamp_snaps_to_zero_and_flips_up() {
        let (mut l, mut d) = (0.01f32, -1.0f32);
        (l, d) = bounce_oscillator(l, d, 0.015);
        assert_eq!((l, d), (0.0, 1.0));
        (l, d) = bounce_oscillator(l, d, 0.015);
        assert!((l - 0.015).abs() < 1e-6);
    }

    /// The glow byte the value feeds (`TileDrawing.cs:503-504`):
    /// `b = (byte)(100 + 150 * martianLight)` truncates — 1 → 250,
    /// 0 → 100, 0.5 → 175. The full bounce spans [100, 250], never 0:
    /// the old constant-0 feed pinned the glow at 100 forever.
    #[test]
    fn w4_g12_the_glow_byte_spans_100_to_250_over_the_bounce() {
        let b = crate::drawdata_cases_a::martian_glow;
        assert_eq!(b(1.0), [250, 250, 250, 0]);
        assert_eq!(b(0.0), [100, 100, 100, 0]);
        assert_eq!(b(0.5), [175, 175, 175, 0]);
        // A full bounce cycle visits both ends.
        let (mut l, mut d) = (1.0f32, 1.0f32);
        let (mut saw_min, mut saw_max) = (false, false);
        for _ in 0..300 {
            (l, d) = bounce_oscillator(l, d, 0.015);
            saw_min |= l == 0.0;
            saw_max |= l == 1.0;
        }
        assert!(saw_min && saw_max, "the bounce reaches both clamps");
    }

    /// Audit-4 p01248 (c1597-c1608): the WindGrid draw area uses
    /// `Lighting.UpdateEveryFrame` = `!RenderTargetsRequired && !NotRetro`
    /// (Retro/Trippy at both zooms 1, so Color/White keeps the 192 px
    /// offscreen pad); a client scans remote peers; and the liquid clock
    /// only advances while `FocusHelper.GameplayActive`.
    #[test]
    fn audit4_p01248_wind_draw_area_scan_and_liquid_clock_gates() {
        let src = include_str!("draw.rs");
        // c1899: the counter tick + WindGrid chain live in the step-gated world
        // tail (`world.rs::tiles_renderer_phase`, `Main.cs:18092-18093`).
        let wind_src = include_str!("world.rs");
        let area = &wind_src[..wind_src.find("wind.wind_grid.set_size(").unwrap()];
        let expr = &area[area.rfind("let draw_to_screen = ").unwrap()..];
        assert!(
            expr.contains("matches!(")
                && expr.contains("LightMode::Retro")
                && expr.contains("LightMode::Trippy"),
            "WindGrid drawToScreen must include !NotRetro (Retro/Trippy only)"
        );
        let update_at = src.find("self.liquid_clock.update(").unwrap();
        let clock = &src[update_at.saturating_sub(256)..update_at];
        assert!(
            clock.contains("self.window_focused && !game_paused_for_specials"),
            "LiquidRenderer.Update skips while PauseLiquidRenderer"
        );
        let scan_at = wind_src
            .find("remote_players.values().filter(|rp| !rp.dead)")
            .unwrap();
        let sw = &wind_src[wind_src[..scan_at].rfind("if wind.sway_enabled").unwrap()..scan_at];
        assert!(
            sw.contains("crate::app::NetRole::Client(_)"),
            "client mode scans the remote peers (WindGrid.ScanPlayers)"
        );
    }
}

#[cfg(test)]
mod s1_p_i53_tests {
    use crate::app::flow::front_flow_tests::flow_app;

    /// S1-P-i53 — the buff cancel gate is `Main.mouseRight &&
    /// Main.mouseRightRelease` (`Main.cs:44478`) with the end-of-draw latch
    /// (`:64169-64176`): it fires on the PRESS frame after a released
    /// frame, never on held frames, and never on the release frame (the
    /// bare-edge port fired one frame late).
    #[test]
    fn s1_p_i53_the_cancel_gate_fires_on_press_not_on_release() {
        let mut app = flow_app(None, vec![], vec![]);
        // Released frames: no gate, latch stays true.
        app.place_down = false;
        assert!(!app.buff_cancel_gate());
        assert!(!app.buff_cancel_gate());
        // The press frame: mouseRight true + the latch still true → fire.
        app.place_down = true;
        assert!(app.buff_cancel_gate(), "the press-after-release frame");
        // Held frames: the latch went false — no repeat.
        assert!(!app.buff_cancel_gate());
        assert!(!app.buff_cancel_gate());
        // The release frame: mouseRight false → no gate (the old bare-edge
        // port fired HERE), and the latch re-arms.
        app.place_down = false;
        assert!(!app.buff_cancel_gate(), "the release frame never cancels");
        // The next press fires again.
        app.place_down = true;
        assert!(app.buff_cancel_gate());
    }

    /// W4-g68 final-phase census: the WindGrid scan call site carries the
    /// `WindGrid.cs:91` dead-player gate — `!player.active || player.dead`
    /// refuses the stamp (a drifting corpse must not push grass/vines).
    /// The `active` half is the `Option` itself; the `dead` half is the
    /// `.filter(|p| !p.dead)` on the scan's player borrow. Source pin (the
    /// `tiles.rs` include_str convention — the draw pass needs a GPU).
    #[test]
    fn w4_g68_the_wind_grid_scan_gates_the_dead_player() {
        // c1899: the scan moved to the step-gated world tail
        // (`world.rs::tiles_renderer_phase`).
        let src = include_str!("world.rs");
        let scan = &src[src.find("wind.scan_player(").unwrap()..];
        let head = &src[..src.find("wind.scan_player(").unwrap()];
        let borrow = &head[head.rfind("if let Some(p) = self.player.as_ref()").unwrap()..];
        assert!(
            borrow.contains(".filter(|p| !p.dead)"),
            "the scan's player borrow filters the dead (WindGrid.cs:91)"
        );
        // The gate sits INSIDE the sway-enabled arm (the C# ScanPlayers
        // runs under SettingsEnabled_TilesSwayInWind, WindGrid.cs:35-38).
        let sway = head.rfind("if wind.sway_enabled").unwrap();
        let filt = head.rfind(".filter(|p| !p.dead)").unwrap();
        assert!(sway < filt && filt < head.len(), "the gate order");
        assert!(scan.starts_with("wind.scan_player("));
    }
}

#[cfg(test)]
mod w4_f23_closeout_craft_list_tests {
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::craft;

    /// W4-f23 closeout item 2 — the classic pip-list arm's
    /// `Recipe.UpdateRecipeList` (`Main.cs:42806`) runs while the inventory
    /// is open and the modern grid is NOT visible. The port collapses both
    /// C# draw sites onto the one grid, so `craft_raw_list` (the extracted
    /// rebuild) must answer the SAME raw availableRecipe list whether the
    /// panel is open or closed-but-inventory-open: the closed-panel
    /// deviation is retired — the snapshot tracks every inventory change.
    #[test]
    fn the_raw_list_rebuilds_while_the_panel_is_closed_but_inventory_open() {
        let mut app = flow_app(None, vec![], vec![]);
        app.player = Some(crate::player::Player::spawn(&app.world));
        // Stock the torch ingredients (1 wood + 1 gel per craft, row 0).
        app.inventory[0] = crate::item::ItemSlot { kind: 9, name: "Wood", count: 30, prefix: 0 };
        app.inventory[1] = crate::item::ItemSlot { kind: 23, name: "Gel", count: 30, prefix: 0 };
        app.inventory_open = true;
        // The panel CLOSED (the classic pip-list arm's gate, `:42804`'s
        // `else if (!NewCraftingUI.Visible ...)`): the rebuild still runs.
        app.crafting_open = false;
        let closed = app.craft_raw_list();
        assert!(
            closed.iter().any(|&r| craft::RECIPES[r].create.0 == 8),
            "the torch recipe is available with the panel closed"
        );
        // The panel OPEN (the modern grid's `UpdateContents` `:585` site):
        // the same inputs, the same list.
        app.crafting_open = true;
        let open = app.craft_raw_list();
        assert_eq!(closed, open, "both C# draw sites rebuild the same raw list");
    }

    /// The refocus tail (`Recipe.cs:232-233`, `:257`) follows the recipe
    /// across the rebuild even while the panel is closed: after the
    /// ingredients drain, the focused recipe leaves the list and the focus
    /// pins to the last row — the `:42806` arm keeps `Main.focusRecipe`
    /// live, not frozen at the last open frame.
    #[test]
    fn the_focus_follows_the_recipe_across_a_closed_panel_rebuild() {
        let mut app = flow_app(None, vec![], vec![]);
        app.player = Some(crate::player::Player::spawn(&app.world));
        app.inventory[0] = crate::item::ItemSlot { kind: 9, name: "Wood", count: 30, prefix: 0 };
        app.inventory[1] = crate::item::ItemSlot { kind: 23, name: "Gel", count: 30, prefix: 0 };
        app.inventory_open = true;
        app.crafting_open = false;
        // First rebuild: Torch (row 0) + Wood Platform + the hand-held Work
        // Bench (recipe 1014, Wood 10, no station) are all craftable from
        // Wood 30 + Gel 30, so the focused row is NOT row 0 and the list
        // stays non-empty once the focused recipe leaves.
        let first = app.craft_raw_list();
        let torch_pos = first.iter().position(|&r| craft::RECIPES[r].create.0 == 8).unwrap();
        let bench_pos = first
            .iter()
            .position(|&r| craft::RECIPES[r].create.0 == 36)
            .expect("Wood 10 alone crafts the Work Bench");
        assert!(bench_pos > 0 && torch_pos < bench_pos, "the Work Bench row is not row 0");
        app.focus_recipe = bench_pos as i32;
        app.craft_last_available = first.clone();
        // Drain the gel — the Torch (row 0) leaves the available list; the
        // Work Bench stays and moves down one row.
        app.inventory[1].count = 0;
        let second = app.craft_raw_list();
        assert!(
            !second.iter().any(|&r| craft::RECIPES[r].create.0 == 8),
            "no gel, no torch"
        );
        // The refocus tail the draw region runs on the rebuilt list
        // (`Main.cs:42806` arm): the focus follows the Work Bench RECIPE to
        // its exact new row, not the stale row it was on.
        let old_recipe = app.craft_last_available[bench_pos];
        let new_focus = craft::try_refocusing_recipe(&second, old_recipe, app.focus_recipe);
        let bench_now = second
            .iter()
            .position(|&r| craft::RECIPES[r].create.0 == 36)
            .expect("the Work Bench is still craftable");
        assert!(bench_now < bench_pos, "the Work Bench moved up one row");
        assert_eq!(new_focus as usize, bench_now, "the focus follows the recipe");
        assert_ne!(new_focus, app.focus_recipe, "not frozen at the stale row");

        // The focused recipe leaves too (Wood 5: the Work Bench's 10 is gone,
        // the Torch and the Wood Platform stay): a stale focus past the new
        // end pins to the LAST row (`Recipe.cs:487-490`).
        app.inventory[0].count = 5;
        app.inventory[1].count = 30;
        let third = app.craft_raw_list();
        assert!(
            !third.iter().any(|&r| craft::RECIPES[r].create.0 == 36),
            "5 wood, no Work Bench"
        );
        assert!(third.len() >= 2, "the Torch + Wood Platform keep the list alive");
        let pinned = craft::try_refocusing_recipe(&third, old_recipe, app.focus_recipe);
        assert_eq!(
            pinned as usize,
            third.len() - 1,
            "the stale row pins to the last row of the rebuilt list"
        );

        // Nothing craftable at all: the empty list pins the focus to 0.
        app.inventory[0].count = 0;
        app.inventory[1].count = 0;
        let empty = app.craft_raw_list();
        assert!(empty.is_empty(), "no materials, no recipes");
        assert_eq!(
            craft::try_refocusing_recipe(&empty, old_recipe, app.focus_recipe),
            0,
            "an emptied list pins the focus to 0"
        );
    }

    /// Audit-4 c1797: `craft_raw_and_owned` feeds `App.guide_item` into
    /// `Recipe.UpdateRecipeList`'s guide branch (`Recipe.cs:235-241`); a
    /// non-air guide item replaces the list with `CollectGuideRecipes`, an
    /// air one (`kind == 0`) falls through to the normal list.
    #[test]
    fn audit4_c1797_the_guide_item_state_reaches_the_raw_list() {
        let mut app = flow_app(None, vec![], vec![]);
        app.player = Some(crate::player::Player::spawn(&app.world));
        app.inventory_open = true;
        let normal = app.craft_raw_list();
        assert!(!normal.iter().any(|&r| craft::RECIPES[r].create.0 == 2243));
        app.guide_item = crate::item::ItemSlot {
            kind: 170,
            name: "Guide",
            count: 1,
            prefix: 0,
        };
        let guided = app.craft_raw_list();
        assert!(
            guided.iter().any(|&r| craft::RECIPES[r].create.0 == 2243),
            "a non-air guide item replaces the available list"
        );
    }

    /// Audit-4 c5048: `GetNumRecipes` (`NewCraftingUI.cs:254-262`) answers 0
    /// rows to `UpdateContents` while the guide-craft menu is open with an
    /// air `guideItem`, so the grid sync appends nothing even though the raw
    /// `availableRecipe` list holds the normal rows.
    #[test]
    fn audit4_c5048_guide_menu_with_air_item_shows_zero_rows() {
        let mut app = flow_app(None, vec![], vec![]);
        app.player = Some(crate::player::Player::spawn(&app.world));
        app.inventory_open = true;
        app.inventory[0] = crate::item::ItemSlot { kind: 9, name: "Wood", count: 30, prefix: 0 };
        let raw = app.craft_raw_list();
        assert!(!raw.is_empty(), "the normal list is non-empty");
        app.in_guide_craft_menu = true;
        app.guide_item = crate::item::EMPTY_SLOT;
        app.craft_grid_sync(&raw);
        assert!(
            app.craft_grid_shown.is_empty() && app.craft_grid_entries.is_empty(),
            "an air guide item in the guide menu displays 0 rows"
        );
        app.in_guide_craft_menu = false;
        app.craft_grid_sync(&raw);
        assert!(
            !app.craft_grid_shown.is_empty(),
            "the normal menu shows the recipe rows"
        );
    }

    /// A08-0015 — the grid selection / detail fallback gets the persisted
    /// `selected_recipe` (`NewCraftingUI._selectedRecipeIndex`, kept while a
    /// lapsed recipe stays in `_recipeListLookup`, `:242-251`, `:618-629`),
    /// not `available[focus_recipe]`: the raw focus row shifts to another
    /// recipe once the selected one's ingredients run out.
    #[test]
    fn a08_0015_craft_selection_is_the_persisted_selected_recipe() {
        let src = include_str!("draw.rs");
        let sel = ["let craft_selected = ", "self.selected_recipe;"].concat();
        assert!(src.contains(&sel), "draw feeds the persisted selection");
        let stale = ["craft_available.get(self.", "focus_recipe as usize)"].concat();
        assert!(!src.contains(&stale), "not the shifted raw focus row");
    }
}

#[cfg(test)]
mod w4_g75_final_sweep_tests {
    /// W4-g75 final sweep (`d118f7ba`, folded) - the waterfall block feeds
    /// the manager the SAME `Main.DiscoR/G/B` the `LightParams` carry:
    /// the disco fall (tile 160 -> type 2) reads the shared statics
    /// (`StylizeColor` case 2, `WaterfallManager.cs:1010-1012`;
    /// `AddLight` case 2, `:1084`), and the cycle is
    /// `Main.DoUpdate_AnimateDiscoRGB` (`Main.cs:19871-19928`), stepped
    /// by `advance_disco` - the manager has no cycle of its own. Without
    /// this feed the fall tinted from a stale private copy.
    #[test]
    fn the_waterfall_block_latches_the_shared_disco_statics() {
        let src = include_str!("draw.rs");
        // a13-draw-08-1: assemble the needles at run time so this test does not
        // satisfy itself through its own string literals (the fix15 pattern).
        let disco = ["waterfall.set_disco_rgb", "(params.disco)"].concat();
        assert!(
            src.contains(&disco),
            "the waterfall block must latch the shared disco statics"
        );
        let invisible =
            ["waterfall.set_show_invisible", "(params.draw_invisible_walls)"].concat();
        assert!(
            src.contains(&invisible),
            "the invisible latch stays fed too"
        );
    }
}

#[cfg(test)]
mod w4_e7_global_flicker_tests {
    use super::bounce_oscillator;

    /// W4-e7 lane 23 — the masterColor pulse (`Main.cs:18505-18515`): +0.05
    /// per frame from the 1f init, flipping at the rails. WRITTEN NOT RUN.
    #[test]
    fn w4_e7_master_color_bounces_at_the_rails() {
        // Init 1f / dir 1 (Main.cs:1334-1336): the first step clamps to 1
        // and flips dir to -1.
        let (v, d) = bounce_oscillator(1.0, 1.0, 0.05);
        assert_eq!((v, d), (1.0, -1.0), "the top rail flips");
        // Then it descends by 0.05.
        let (v, d) = bounce_oscillator(v, d, 0.05);
        assert!((v - 0.95).abs() < 1e-6 && d == -1.0);
        // The bottom rail: 0.02 - 0.05 < 0 → clamp 0, flip +1.
        let (v, d) = bounce_oscillator(0.02, -1.0, 0.05);
        assert_eq!((v, d), (0.0, 1.0), "the bottom rail flips");
    }
    /// The martianLight pulse (`Main.cs:18531-18541`): +0.015 per frame.
    #[test]
    fn w4_e7_martian_light_bounces_at_the_rails() {
        let (v, d) = bounce_oscillator(1.0, 1.0, 0.015);
        assert_eq!((v, d), (1.0, -1.0));
        let (v, d) = bounce_oscillator(v, d, 0.015);
        assert!((v - 0.985).abs() < 1e-6 && d == -1.0);
        let (v, d) = bounce_oscillator(0.01, -1.0, 0.015);
        assert_eq!((v, d), (0.0, 1.0));
    }
    /// The oscillator stays bounded in [0, 1] and reverses at the rails (the
    /// demon_torch 0.01 shape): deterministic and RNG-free, so the flicker
    /// phase is a pure function of the frame count. The C# clamp holds one
    /// frame at each rail before descending (the `> 1` / `< 0` flip fires on
    /// the overshoot step), so the value never leaves the unit interval.
    #[test]
    fn w4_e7_the_oscillator_stays_bounded_and_rng_free() {
        let (mut v, mut d) = (1.0f32, 1.0f32);
        let mut saw_bottom = false;
        for _ in 0..200 {
            (v, d) = bounce_oscillator(v, d, 0.05);
            assert!((0.0..=1.0).contains(&v), "bounded: {v}");
            if v == 0.0 {
                saw_bottom = true;
            }
        }
        assert!(saw_bottom, "the pulse reaches the bottom rail");
        // After reaching 0 it climbs back toward 1 (the dir flipped +1).
        assert!(d == 1.0 || v > 0.0, "the reversal climbs back");
    }

}

#[cfg(test)]
mod w4_e18_fullmap_draw_head_tests {
    use crate::app::flow::front_flow_tests::flow_app;

    /// W4-e18 final sweep: the fullscreen map's draw head
    /// (`Main.cs:62150-62153`) calls `ToggleInv` when a dialog/inventory is up
    /// — and `ToggleInv`'s map arm (`Player.cs:4967-4976`) closes the MAP
    /// itself, leaving the dialog/inventory state alone. The capture-active
    /// arm gates the inventory term off (`!CaptureManager.Active`), so with
    /// no dialog the whole block is a no-op.
    #[test]
    fn w4_e18_the_fullmap_draw_head_closes_only_the_map() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = tr_core::World::new("drawhead".into(), 260, 200);
        app.map = Some(crate::map::WorldMap::new(&app.world));
        app.map.as_mut().unwrap().set_open(true);
        // A dialog + inventory opened while the map is up.
        app.talk_npc = Some(0);
        app.npc_chat_text = "hi".into();
        app.inventory_open = true;
        app.close_dialog_behind_fullmap();
        assert!(
            !app.map.as_ref().unwrap().open,
            "ToggleInv closes the map (`Player.cs:4967-4976`)"
        );
        assert_eq!(app.talk_npc, Some(0), "the dialog state is untouched");
        assert_eq!(app.npc_chat_text, "hi", "the text stays");
        assert!(app.inventory_open, "the inventory stays");
        // Capture active: the inventory arm is gated off (`!Active`), and
        // with no dialog the whole block is a no-op.
        app.map.as_mut().unwrap().set_open(true);
        app.talk_npc = None;
        app.inventory_open = true;
        app.capture.interface.active = true;
        app.close_dialog_behind_fullmap();
        assert!(
            app.map.as_ref().unwrap().open,
            "the capture gate keeps the map open"
        );
        assert!(app.inventory_open, "the capture gate keeps the inventory");
        // The map shut: nothing happens.
        app.capture.interface.active = false;
        app.map.as_mut().unwrap().set_open(false);
        app.talk_npc = Some(0);
        app.close_dialog_behind_fullmap();
        assert_eq!(app.talk_npc, Some(0), "the map-shut head is a no-op");
        assert!(!app.map.as_ref().unwrap().open);
        assert!(app.inventory_open);
    }
}

#[cfg(test)]
mod menu_background_tests {
    use super::*;

    fn title_world() -> tr_core::World {
        tr_core::World::new(String::new(), 4200, 1200)
    }

    /// `Main.cs:1276-1278` + `:20243-20273`: the first menu frame seeds the
    /// C# initializer clock (day, 13500) and then advances by the fast day
    /// rate; a night tick wraps to day and steps `moonPhase`.
    #[test]
    fn the_menu_clock_cycles_day_and_night_at_the_fast_rate() {
        let mut world = title_world();
        let mut cycle = MenuCycle::default();
        let mut rng = tr_core::UnifiedRandom::new(1);
        menu_clock_tick(&mut world, &mut cycle, &mut rng);
        assert!(world.day_time);
        assert!((world.time - (13500.0 + MENU_DAY_RATE)).abs() < 1e-9);

        // Day wraps to night at 54000 (`:20269-20273`).
        world.time = 53990.0;
        world.day_time = true;
        menu_clock_tick(&mut world, &mut cycle, &mut rng);
        assert!(!world.day_time);
        assert_eq!(world.time, 0.0);

        // Night wraps to day at 32400 (`:20251-20267`) and steps the moon
        // phase 0 -> 1.
        world.time = 32390.0;
        world.day_time = false;
        world.moon_phase = 0;
        menu_clock_tick(&mut world, &mut cycle, &mut rng);
        assert!(world.day_time);
        assert_eq!(world.time, 0.0);
        assert_eq!(world.moon_phase, 1);
        // The rate constants are the C# literals verbatim.
        assert_eq!(MENU_DAY_RATE, 33.88235294117647);
        assert_eq!(MENU_NIGHT_RATE, 30.857142857142858);
    }

    /// c1526/c1527 — `Main.cs:20258-20261`: the night→day wrap re-holds
    /// night while `Main.starGame` is active (the Everything/ZENITH seed,
    /// `WorldGen.cs:11238-11241`).
    #[test]
    fn the_night_wrap_holds_night_for_a_zenith_world() {
        let mut world = title_world();
        world.seeds.insert(tr_core::seeds::SeedFlags::ZENITH);
        world.day_time = false;
        world.time = 32390.0;
        world.moon_phase = 0;
        let mut cycle = MenuCycle::default();
        cycle.started = true;
        let mut rng = tr_core::UnifiedRandom::new(3);
        menu_clock_tick(&mut world, &mut cycle, &mut rng);
        assert!(!world.day_time, "starGame holds night at the wrap");
        assert_eq!(world.time, 0.0);
        assert_eq!(world.moon_phase, 1);
    }

    /// `Main.cs:20163-20182`: at night past 16200 the day-side background set
    /// rerolls and the live corrupt style is preserved (the C# caches
    /// `WorldGen.corruptBG` across `RandomizeBackgrounds` then restores it).
    #[test]
    fn the_day_reroll_keeps_the_corrupt_style() {
        let mut world = title_world();
        world.day_time = false;
        world.time = 17000.0;
        world.corrupt_bg_style = 5;
        let mut cycle = MenuCycle::default();
        cycle.started = true;
        let mut rng = tr_core::UnifiedRandom::new(7);
        menu_clock_tick(&mut world, &mut cycle, &mut rng);
        assert!(cycle.changed_day);
        assert_eq!(world.corrupt_bg_style, 5, "corrupt style restored");
        assert!(!world.day_time, "still night");
    }

    /// `Main.cs:20184-20195`: during the day past 27000 the night set rerolls
    /// (with the moon type) and the first forest set is restored.
    #[test]
    fn the_night_reroll_keeps_the_first_forest_set() {
        let mut world = title_world();
        world.day_time = true;
        world.time = 27500.0;
        world.forest_bg_styles = [3, 4, 5, 6];
        let mut cycle = MenuCycle::default();
        cycle.started = true;
        let mut rng = tr_core::UnifiedRandom::new(9);
        menu_clock_tick(&mut world, &mut cycle, &mut rng);
        assert!(cycle.changed_night);
        assert_eq!(world.forest_bg_styles[0], 3, "first forest set restored");
    }

    /// `Main.DrawMenu` + `PostDrawMenu`: the surface sits at the backbuffer
    /// bottom (`screenPosition.Y = worldSurface*16 - screenHeight`, so the
    /// centre is `- screenHeight/2`) and X scrolls 4 px per drawn frame.
    #[test]
    fn the_menu_camera_anchors_the_surface_to_the_backbuffer_bottom() {
        let mut camera = Vec2::new(100.0, 0.0);
        menu_camera_anchor(&mut camera, 300.0, Vec2::new(1600.0, 900.0));
        assert_eq!(camera.y, 300.0 * TILE_PX - 450.0);
        assert_eq!(camera.x, 104.0, "MenuXMovement = 4");
        menu_camera_anchor(&mut camera, 300.0, Vec2::new(2560.0, 1440.0));
        assert_eq!(camera.y, 300.0 * TILE_PX - 720.0);
    }

    /// a13-draw-01-1: a reroll tick must report itself so the draw re-seeds
    /// `App.forest_hills` from the new styles (`WorldGen.setBG` re-derives
    /// `Main.treeMntBGSetN`, `WorldGen.cs:7167-7182`); a plain tick in a dead
    /// reroll window reports `false` and leaves the animated ids alone.
    #[test]
    fn the_reroll_reports_itself_for_the_hill_reseed() {
        // The night-side window: day, past 27000, `changed_night` armed.
        let mut world = title_world();
        world.day_time = true;
        world.time = 27500.0;
        let mut cycle = MenuCycle::default();
        cycle.started = true;
        let mut rng = tr_core::UnifiedRandom::new(9);
        assert!(
            menu_clock_tick(&mut world, &mut cycle, &mut rng),
            "the night reroll reports true (the hills must re-seed)"
        );
        // A tick outside both windows reports false.
        let mut world = title_world();
        world.day_time = true;
        world.time = 100.0;
        let mut cycle = MenuCycle::default();
        cycle.started = true;
        assert!(
            !menu_clock_tick(&mut world, &mut cycle, &mut rng),
            "a quiet tick never re-seeds the hills"
        );
    }
}

#[cfg(test)]
mod fix15_order_tests {
    /// Bug 42: the F3 debug panel's UI quads must be emitted BEFORE
    /// `ui::draw_hud`, whose tail draws the game cursor — the cursor layer is
    /// last (`Main.cs:44939`), so the pointer sits over the panel. The panel
    /// must not be drawn after the HUD (its old site).
    #[test]
    fn the_f3_panel_draws_before_the_cursor() {
        let draw_src = include_str!("draw.rs");
        let panel = draw_src
            .find("crate::debug_panel::draw(")
            .expect("the debug panel call");
        let hud = draw_src.find("ui::draw_hud(").expect("the HUD call");
        assert!(panel < hud, "panel must be emitted before ui::draw_hud");
        // Exactly one real call site (the 28-space body indent; the test's
        // own string literal is shallower).
        assert_eq!(
            draw_src
                .matches("\n                            crate::debug_panel::draw(")
                .count(),
            1,
            "a single panel site"
        );
    }

    /// The cursor is drawn twice, like vanilla: layer 36 under the carried
    /// item (K10-2) and again at `DrawPendingMouseText`'s tail
    /// (`Main.cs:46190-46196`), after the pending mouse text. In C# that
    /// tail cursor runs only inside `if (instance._mouseTextCache.isValid)`
    /// and `if (!mapFullscreen)` (valid set by `MouseText`, `:20451-20454`,
    /// cleared every update by `MouseOversClear`, `:47742-47745`). The port
    /// gates the tail on its pending-mouse-text latch (`pending_text_queued ||
    /// cursor_icon_text_drawn`; A08-0149 — carried item/head `mouseText`-only
    /// claims stay out of `pending_text_queued`) and calls `draw_hud` only inside the
    /// `!fullscreen_map` branch. The F11 hide is not an arm here: `Main.cs:64039-64155`
    /// wraps the whole `DrawInterface` call in `if (!hideUI)` (and
    /// `DrawInterface_8_CheckF11UIHideToggle`, `:47408-47416`, returns
    /// false), so no cursor draws under `hideUI` (c2530, F296).
    #[test]
    fn the_hud_draws_the_cursor_at_layer_36_and_at_the_pending_tail() {
        let ui_src = include_str!("../../ui/mod.rs").replace("\r\n", "\n");
        let override_sites = ui_src.matches("if !cursor::draw_override(").count();
        assert_eq!(
            override_sites, 2,
            "expected the layer-36 cursor and the pending tail"
        );
        // A08-0149 — updated from `mouse_text_drawn || cursor_icon_text_drawn`:
        // the tail gate now reads the `_mouseTextCache.isValid`-equivalent
        // `pending_text_queued` (no carried item / housing head).
        let latch = ["let pending_mouse_text = ", "pending_text_queued || cursor_icon_text_drawn;"].concat();
        assert!(
            ui_src.contains(latch.as_str()),
            "the tail latch tracks this draw's pending mouse text"
        );
        let gate = ["if !suppress_cursor && ", "pending_mouse_text {"].concat();
        assert!(
            ui_src.contains(gate.as_str()),
            "the tail cursor is gated on the pending-mouse-text latch"
        );
        // The caller's branch is the `!mapFullscreen` half of
        // `DrawPendingMouseText` (`Main.cs:46193`).
        let draw_src = include_str!("draw.rs");
        let hud_call = draw_src.find("ui::draw_hud(").expect("the HUD call");
        let branch = draw_src[..hud_call]
            .rfind("if menu.is_none()")
            .expect("the HUD branch");
        assert!(
            draw_src[branch..hud_call].contains("!fullscreen_map"),
            "the HUD branch is gated on !fullscreen_map"
        );
        let ui_prod = &ui_src[..ui_src
            .find("\n#[cfg(test)]\nmod tests {")
            .unwrap_or(ui_src.len())];
        let layer36 = ui_prod
            .find("K10-2: the cursor is interface layer 36")
            .expect("the layer-36 cursor");
        let pending = ui_prod
            .rfind("Main.DrawPendingMouseText")
            .expect("the pending mouse text");
        let tail_cursor = ui_prod
            .rfind("cursor::draw_thick_cursor_smart(")
            .expect("the pending tail cursor");
        let tooltip = ui_prod
            .rfind("tooltip::draw_mouse_text(")
            .expect("the pending mouse text draw");
        assert!(pending > layer36, "the pending-text tail follows layer 36");
        assert!(
            tail_cursor > tooltip,
            "the tail cursor must follow the pending mouse text"
        );
    }

    /// K10-2: the cursor is layer 36, the carried mouse item layer 38
    /// (`Main.cs:44889`/`:44899`) — the cursor must be emitted first.
    #[test]
    fn the_cursor_is_drawn_before_the_carried_mouse_item() {
        let ui_src = include_str!("../../ui/mod.rs");
        let cursor = ui_src
            .find("K10-2: the cursor is interface layer 36")
            .expect("the cursor site");
        let mouse_item = ui_src
            .find("// `Main.mouseItem`: `DrawInterface_38_MouseCarriedObject`")
            .expect("the mouse-item site");
        assert!(cursor < mouse_item, "the cursor must precede the carried item");
    }

    /// K10-1: `DrawInterface_40_InteractItemIcon` is a single pass — the
    /// module draws the icon, the inline block only the `cursorItemIconText`
    /// (`Main.cs:46073-46077`, method `:46201`).
    #[test]
    fn the_interact_icon_is_drawn_once() {
        let ui_src = include_str!("../../ui/mod.rs");
        assert_eq!(
            ui_src.matches("interact_icon::draw_with_pulse(").count(),
            1,
            "the layer-40 icon pass is duplicated"
        );
        assert_eq!(
            ui_src.matches("lookups.item_icon(kind)").count(),
            0,
            "the dropped inline icon compose still paints"
        );
    }

    /// K10-3: the selected-item name is drawn once (`GUIHotbarDrawInner`,
    /// `Main.cs:44731`), not again after the journey block.
    #[test]
    fn the_selected_item_name_is_drawn_once() {
        let ui_src = include_str!("../../ui/mod.rs");
        assert_eq!(
            ui_src
                .matches("text::hud_text(r, lookups, 236.0 - tw * 0.5, 0.0, 1.0")
                .count(),
            1,
            "the selected-item name is drawn twice"
        );
    }

    /// K10-6: the in-world HUD lays out on `screen / Main.UIScale` and the
    /// renderer applies the same transform. The needles are assembled at run
    /// time because `include_str!("draw.rs")` also contains this test's own
    /// literals (review e1 P2: the old `contains` checks were tautological).
    #[test]
    fn the_hud_wires_main_ui_scale() {
        let draw_src = include_str!("draw.rs");
        let logical_screen =
            ["let ui_screen = ui_zoom_scaled(", "screen, ui_scale);"].concat();
        assert!(
            draw_src.contains(logical_screen.as_str()),
            "the HUD must lay out on the logical screen"
        );
        let set_scale = ["renderer.", "set_ui_scale("].concat();
        assert!(
            draw_src.contains(set_scale.as_str()),
            "the renderer must apply the UI scale"
        );
        let set_map_scale = ["renderer.", "set_map_ui_scale("].concat();
        assert!(
            draw_src.contains(set_map_scale.as_str()),
            "the minimap/overlay tile ranges follow the HUD scale"
        );
        // B12/B13/B15: the front end's logical clip rects must ride the same
        // stretch its `set_screen_override` target applies, or the scissor
        // cuts the wrong pixels (the hair grid / seed grids / card slices).
        let set_clip_scale = ["renderer.", "set_clip_scale("].concat();
        assert!(
            draw_src.contains(set_clip_scale.as_str()),
            "the front-end clip must follow the raster stretch"
        );
        let applied = ["self.settings.", "applied_ui_scale(screen.x, screen.y)"].concat();
        assert!(
            draw_src.contains(applied.as_str()),
            "the applied Main.UIScale value"
        );
        let frame_src = include_str!("../frame.rs");
        let mh = [
            "let hud_h = screen.y / self.settings.",
            "applied_ui_scale(screen.x, screen.y);",
        ]
        .concat();
        assert!(
            frame_src.contains(mh.as_str()),
            "mH must clamp against the logical screen height"
        );
    }

    /// c32255-c32258: the frame loop must forward `Main.drawToScreen`
    /// (`Lighting.UpdateEveryFrame` = `!RenderTargetsRequired && !NotRetro`,
    /// Retro/Trippy at both zooms 1) to the renderer, so `DefaultSamplerState`
    /// selects LinearClamp instead of a permanent PointClamp.
    #[test]
    fn the_frame_loop_wires_main_draw_to_screen() {
        let draw_src = include_str!("draw.rs");
        let set_dts = ["renderer.", "set_draw_to_screen("].concat();
        assert!(
            draw_src.contains(set_dts.as_str()),
            "the renderer must receive the frame's draw_to_screen flag"
        );
        let retro_mode = ["tr_core::lighting::", "LightMode::Retro"].concat();
        let trippy_mode = ["| tr_core::lighting::", "LightMode::Trippy"].concat();
        assert!(
            draw_src.contains(retro_mode.as_str()) && draw_src.contains(trippy_mode.as_str()),
            "draw_to_screen requires the Retro/Trippy lighting modes"
        );
    }

    /// K10-7: the fancy-UI states draw after the HUD, so the cursor is
    /// re-painted once after them (`IngameFancyUI.cs:220-223`); that tail is
    /// gated on a fancy overlay so normal play keeps the layer-36 cursor
    /// under the carried item (K10-2).
    #[test]
    fn the_cursor_is_repainted_after_the_fancy_ui() {
        let draw_src = include_str!("draw.rs");
        // Runtime-assembled needles: the test file itself is part of
        // `draw_src`, so plain literals would match this test's own source.
        let ach = ["ui::achievements::", "draw_screen("].concat();
        let dbg = ["ui::debug_commands::", "draw_screen("].concat();
        let pops = ["ui::notifications::", "draw("].concat();
        // The tail is vanilla's non-smart `DrawCursor(DrawThickCursor())` pair
        // (`IngameFancyUI.cs:227`, `Main.cs:63843`), which the port emits as
        // the combined `draw_thick_cursor` (the old plain `cursor::draw` call
        // grew the thick-border bonus in the same sweep).
        let cursor_needle = ["ui::cursor::", "draw_thick_cursor("].concat();
        let achievements = draw_src.find(ach.as_str()).expect("the achievements overlay");
        let debug = draw_src.find(dbg.as_str()).expect("the debug overlay");
        let popups = draw_src.find(pops.as_str()).expect("the popups");
        let cursor = draw_src
            .rfind(cursor_needle.as_str())
            .expect("the final cursor");
        assert!(cursor > achievements && cursor > debug && cursor > popups);
        // The overlay gate is wired both ways: `draw_hud` only skips its
        // layer-36 cursor when an overlay is open, and the tail pass only
        // runs then. Build the needles at run time so this test's own source
        // (which `include_str!` also sees) cannot satisfy them.
        let gate_let = ["let fancy_ui_open = self.", "achievements_open"].concat();
        assert!(
            draw_src.contains(gate_let.as_str()),
            "the fancy-overlay gate"
        );
        let gate_arg = ["fancy_ui_open", ","].concat();
        assert!(
            draw_src.contains(gate_arg.as_str()),
            "draw_hud must receive the fancy-overlay gate"
        );
        let gate_tail = ["if ", "fancy_ui_open"].concat();
        assert!(
            draw_src.contains(gate_tail.as_str()),
            "the tail cursor must run only with a fancy overlay"
        );
    }

    /// Final-confirm P3: the style-2 icon scale must be computed from the
    /// PHYSICAL `mapOverlayScale` (C# `Main.cs:57137-57142`), not from the
    /// divided `num5`.
    #[test]
    fn the_style2_icon_scale_reads_the_physical_overlay_scale() {
        let draw_src = include_str!("draw.rs");
        let needle = ["let num37 = map::overlay_icon_scale(", "m.overlay_scale);"].concat();
        assert!(draw_src.contains(needle.as_str()));
    }

    /// K10-4: the defence shield reads `Player.statDefense` (`Main.cs:43240-43281`),
    /// not the old literal 0.
    #[test]
    fn the_defense_shield_reads_stat_defense() {
        let ui_src = include_str!("../../ui/mod.rs");
        assert!(
            ui_src.contains("let defense = player.map_or(0, |p| p.stat_defense);"),
            "the shield must read Player.stat_defense"
        );
        assert!(
            !ui_src.contains("draw_defense_counter(r, lookups, dx, dy, 0,"),
            "the literal 0 is still passed"
        );
    }

    /// A07-0139 / `Main.cs:63923-63931`: `magmaBGFrameCounter++` is reached
    /// only for in-world draws — after the `gameMenu` (`:63822-63835`),
    /// `onlyDrawFancyUI` (`:63837-63847`) and `mapFullscreen` (`:63852-63886`)
    /// early returns. The tick lives in the gated world draw path before
    /// `draw_sky`, not at the unconditional capture/DrawTick head.
    #[test]
    fn a07_0139_magma_bg_tick_only_in_world_draw_path() {
        let draw_src = include_str!("draw.rs");
        let cap_src = include_str!("../capture_driver.rs");
        // Runtime-assembled needles: `draw_src` contains this test's own text.
        let call = ["crate::render::bg::", "tick_magma_bg_frame();"].concat();
        let gate = ["if !is_front && ", "!fullscreen_map_open {"].concat();
        let sky = ["draw_sky", "("].concat();
        assert!(
            !cap_src.contains(call.as_str()),
            "the capture DrawTick head must not tick the magma counter unconditionally"
        );
        let gate_at = draw_src.find(gate.as_str()).expect("the in-world gate");
        let call_at = draw_src.find(call.as_str()).expect("the gated magma tick");
        let sky_at = draw_src.find(sky.as_str()).expect("draw_sky");
        assert!(
            gate_at < call_at && call_at < sky_at,
            "magma tick sits behind the gameMenu/mapFullscreen gate, before draw_sky"
        );
        let between = &draw_src[gate_at + gate.len()..call_at];
        assert!(
            between.trim().is_empty(),
            "the tick must be the first statement inside the in-world gate"
        );
    }
}

#[cfg(test)]
mod audit3_f450_tests {
    use super::{
        atmo_input_y, cloud_bg_ramp_view_top, cloud_reset_logical_screen, minimap_icon_frame,
    };
    use glam::Vec2;

    /// c0125 — `Main.cs:63687` passes `screenPosition.Y + (float)(screenHeight / 2)`:
    /// the `(int)`-truncated view top-left (`Main.cs:64357-64358`) plus the
    /// INTEGER `screenHeight / 2`. No zoom term.
    #[test]
    fn c0125_atmo_input_is_the_unzoomed_view_centre() {
        // Even height: the half is exact, so the argument is the centre.
        assert_eq!(atmo_input_y(400.0, 720.0), 400.0);
        // Odd height: `screenHeight / 2` is integer division (floor 360.5 =
        // 360), so the argument sits 0.5 under the centre:
        // top-left 40 (truncated) + 721 / 2 = 40 + 360 = 400.
        assert_eq!(atmo_input_y(400.5, 721.0), 400.0);
        // A fractional top-left truncates toward zero:
        // 40.25.trunc() = 40 -> 40 + 360 = 400.
        assert_eq!(atmo_input_y(400.75, 721.0), 400.0);
        // Negative top-left: (260.0 - 360.5) = -100.5, and (int) truncates
        // toward zero: -100 + 360 = 260 (floor would give 259).
        assert_eq!(atmo_input_y(260.0, 721.0), 260.0);
        assert_eq!(atmo_input_y(260.5, 721.0), 260.0);
        // `atmosphere_transparency` consumes `y / 16` (`Main.cs:64905`):
        // `atmo = (y / 16 - (65 + 10 * (maxTilesX/4200)^2)) / (worldSurface/5)`
        // clamped to 0..1 (`:64906-64913`).
        // y=400 px is tile 25, above the 65+10 offset -> negative -> 0.
        assert_eq!(tr_core::sky::atmosphere_transparency(400.0, 300.0, 4200), 0.0);
        // y=5000 px is tile 312.5 -> (312.5 - 75) / (300/5) = 3.958 -> 1.
        assert_eq!(tr_core::sky::atmosphere_transparency(5000.0, 300.0, 4200), 1.0);
    }

    /// c0126 — `SetBackColor` (`Main.cs:63675`) and its `ModifyHorizonLight`
    /// tail run BEFORE `UpdateAtmosphereTransparencyToSkyColor` (`:63687`),
    /// so they read the previous draw's `Main.atmo`; the refresh sits after
    /// `apply_sky_to_tiles` and feeds the sky dim.
    #[test]
    fn c0126_set_back_color_reads_the_previous_atmo() {
        let src = include_str!("draw.rs");
        let prev = ["let atmo_prev = self.", "atmo;"].concat();
        let inputs = [
            "let mut back_inputs = tr_core::sky_color::",
            "inputs_from(",
        ]
        .concat();
        let back = ["let back = tr_core::sky_color::", "set_back_color("].concat();
        let apply = [
            "let tile_bytes = tr_core::sky_color::",
            "apply_sky_to_tiles(sky_bytes);",
        ]
        .concat();
        let update = ["self.atmo = tr_core::sky::", "atmosphere_transparency("].concat();
        let dim = ["atmo_dim_sky(sky_bytes, ", "self.atmo);"].concat();
        let p_prev = src.find(prev.as_str()).expect("the previous-frame snapshot");
        let p_inputs = src.find(inputs.as_str()).expect("SetBackColor inputs");
        let p_back = src.find(back.as_str()).expect("SetBackColor");
        let p_apply = src.find(apply.as_str()).expect("ApplyColorOfTheSkiesToTiles");
        let p_update = src.find(update.as_str()).expect("the atmo refresh");
        let p_dim = src.find(dim.as_str()).expect("the sky dim");
        assert!(p_prev < p_inputs, "the snapshot precedes SetBackColor's inputs");
        assert!(p_inputs < p_back, "the inputs feed SetBackColor");
        assert!(p_back < p_apply, "SetBackColor precedes the tile colour");
        assert!(p_apply < p_update, "UpdateAtmosphere runs after the tile colour");
        assert!(p_update < p_dim, "the sky dim consumes the new atmo");
        // Both C# readers of the static `Main.atmo` inside SetBackColor get
        // the previous-frame snapshot: the `inputs_from` call (the W4-g70
        // lane-8 `SetBackColor` chain) and the `ModifyHorizonLight` tail.
        let inputs_text = src[p_inputs..p_back]
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        assert!(
            inputs_text.contains("rain_alpha, atmo_prev, rain.flash(),"),
            "SetBackColor's input gets atmo_prev: {inputs_text}"
        );
        let between = src[p_back..p_apply]
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        assert!(
            between.contains("natural_time, atmo_prev, rain_alpha,"),
            "ModifyHorizonLight gets atmo_prev: {between}"
        );
        let stale = ["atmo_zoom", " = App::forced_minimum_zoom"].concat();
        assert!(!src.contains(stale.as_str()), "the zoomed input formula is gone");
    }

    /// c0142 — the minimap map-icon frame folds `Main.MapScale` and uses the
    /// tile-space top-left `(num12, num13)` and sub-tile offset `(num10, num11)`.
    #[test]
    fn c0142_minimap_icon_frame_folds_map_scale() {
        let origin = [1308.0, 90.0];
        // minimap_scale 1: window 240 tiles around (100.25, 50.5)
        // -> num12 = 100 - 120 = -20, num13 = 50 - 120 = -70;
        // num10 = -0.25 * 1, num11 = -0.5 * 1.
        let (top_left, offset, scale, panel) =
            minimap_icon_frame([100.25, 50.5], 1.0, 0.75, origin);
        assert_eq!(top_left, [-20.0, -70.0]);
        assert!((offset[0] - (1308.0 - 0.25) * 0.75).abs() < 1e-4);
        assert!((offset[1] - (90.0 - 0.5) * 0.75).abs() < 1e-4);
        assert!((scale - 0.75).abs() < 1e-6);
        assert!((panel[0] - 1308.0 * 0.75).abs() < 1e-3);
        assert!((panel[1] - 90.0 * 0.75).abs() < 1e-3);
        assert!((panel[2] - 180.0).abs() < 1e-3);
        assert!((panel[3] - 180.0).abs() < 1e-3);
        // `(position - mapPosition) * mapScale + mapOffset`: a marker at the
        // window top-left maps to mapOffset; one tile further is mapScale px.
        let marker = |tile: [f32; 2]| {
            [
                (tile[0] - top_left[0]) * scale + offset[0],
                (tile[1] - top_left[1]) * scale + offset[1],
            ]
        };
        let at_corner = marker(top_left);
        assert!((at_corner[0] - offset[0]).abs() < 1e-4);
        assert!((at_corner[1] - offset[1]).abs() < 1e-4);
        let one_right = marker([top_left[0] + 1.0, top_left[1]]);
        assert!((one_right[0] - at_corner[0] - scale).abs() < 1e-4);
        // Zooming the minimap to 2 halves the window to 120 tiles.
        let (top_left2, ..) = minimap_icon_frame([100.25, 50.5], 2.0, 1.0, origin);
        assert_eq!(top_left2, [40.0, -10.0]);
        // `Main.cs:57031-57038`: an out-of-range scale is clamped for the
        // window, the sub-tile offset and the returned scale alike.
        let (top_left_clamped, offset_clamped, scale_clamped, _) =
            minimap_icon_frame([100.25, 50.5], 9.0, 1.0, origin);
        assert_eq!(top_left_clamped, [60.0, 10.0]);
        assert!((offset_clamped[0] - (1308.0 - 0.25 * 3.0)).abs() < 1e-4);
        assert!((scale_clamped - 3.0).abs() < 1e-6);
    }

    /// c0132 — `Cloud.addCloud` reads the logical `Main.screenWidth/Height`
    /// (`SetZoom_Background` -> `SetZoom_Scaled(1 / bgZoom)`), not the
    /// physical backbuffer.
    #[test]
    fn c0132_cloud_reset_uses_the_logical_screen() {
        let screen = Vec2::new(2560.0, 1440.0);
        assert_eq!(cloud_reset_logical_screen(screen, 1.0), screen);
        assert_eq!(
            cloud_reset_logical_screen(screen, 2.0),
            Vec2::new(1280.0, 720.0)
        );
        // The int cast truncates, like `(int)((float)_originalScreenWidth * scale)`.
        assert_eq!(
            cloud_reset_logical_screen(screen, 1.5),
            Vec2::new(1706.0, 960.0)
        );
        assert!(cloud_reset_logical_screen(screen, 1.5).x < screen.x);
        // `RenderZoom` is quantized to 1/128 (`SpriteViewMatrix.cs:149`):
        // ForcedMinimumZoom 1.2 -> 154/128 = 1.203125, so 2560/1.203125 =
        // 2127.79 -> 2127 and 1440/1.203125 = 1196.88 -> 1196.
        assert_eq!(
            cloud_reset_logical_screen(screen, 1.2),
            Vec2::new(2127.0, 1196.0)
        );
    }

    /// c0133 — the `cloudBGAlpha` ramp gate reads the background-zoomed view
    /// top (`screenPosition += BackgroundViewMatrix.Translation`), not the
    /// unscaled top.
    #[test]
    fn c0133_cloud_bg_ramp_gate_uses_the_background_zoom() {
        assert_eq!(cloud_bg_ramp_view_top(4800.0, 720.0, 1.0), 4440.0);
        assert_eq!(cloud_bg_ramp_view_top(4800.0, 720.0, 2.0), 4620.0);
        // At 2x background zoom the gate moves 180 px closer to the surface.
        assert!(
            cloud_bg_ramp_view_top(4800.0, 720.0, 2.0)
                > cloud_bg_ramp_view_top(4800.0, 720.0, 1.0)
        );
    }

    /// c0147 — the wire radial's `right_press` is the frame-head
    /// `Main.mouseRight && Main.mouseRightRelease` snapshot (`buff_right_click`),
    /// no longer the dead `place_prev_down` comparison.
    #[test]
    fn c0147_wire_radial_right_press_reads_the_frame_head_snapshot() {
        let src = include_str!("draw.rs");
        let live = ["right_press: ", "buff_right_click,"].concat();
        assert!(src.contains(live.as_str()));
        let dead = ["right_press: self.place_down", " && !self.place_prev_down"].concat();
        assert!(!src.contains(dead.as_str()));
    }
}

#[cfg(test)]
mod audit3_f196_tests {
    use super::{
        draw_cam_for, minimap_scaled_pos, remote_player_health_bar, screen_draw_area_tiles,
        snap_view_zoom, ui_zoom_scaled,
    };
    use glam::Vec2;

    /// c0124 — `PlayerInput.SetZoom_Scaled` (`PlayerInput.cs:2581-2586`):
    /// the logical screen and pointer are `(int)`-truncated products
    /// `(int)((float)_original * (1f / UIScale))`.
    #[test]
    fn c0124_ui_zoom_scaled_truncates_screen_and_mouse() {
        let screen = Vec2::new(2560.0, 1440.0);
        // 2560 * (1 / 1.5) = 1706.67 -> 1706; 1440 * ... = 960.
        assert_eq!(ui_zoom_scaled(screen, 1.5), Vec2::new(1706.0, 960.0));
        assert_eq!(ui_zoom_scaled(screen, 1.0), screen);
        // Fractional physical values truncate toward zero.
        assert_eq!(
            ui_zoom_scaled(Vec2::new(100.9, 55.2), 1.0),
            Vec2::new(100.0, 55.0)
        );
        // Same transform for the pointer (`Main.mouseX/Y`, :2583-2584).
        assert_eq!(
            ui_zoom_scaled(Vec2::new(1920.5, 1080.5), 2.0),
            Vec2::new(960.0, 540.0)
        );
        let src = include_str!("draw.rs");
        let logical = ["let ui_screen = ui_zoom_scaled(", "screen, ui_scale);"].concat();
        assert!(src.contains(logical.as_str()));
        let close = ["let close_screen = ui_zoom_scaled(", "screen, close_scale);"].concat();
        assert!(src.contains(close.as_str()));
    }

    /// c0127 — `SpriteViewMatrix.Rebuild` (`SpriteViewMatrix.cs:149-151`)
    /// snaps the zoom to 1/128 with banker's rounding and rounds the
    /// zoom-frame `Translation` from the truncated `Main.screenPosition`.
    #[test]
    fn c0127_view_zoom_snaps_to_eighths_and_draw_cam_matches_translation() {
        // 1.2 * 128 = 153.6 -> 154 -> 154/128.
        assert_eq!(snap_view_zoom(1.2), 154.0 / 128.0);
        assert_eq!(snap_view_zoom(1.0), 1.0);
        assert_eq!(snap_view_zoom(2.0), 2.0);
        // Ties to even: 128.5 -> 128, 129.5 -> 130.
        assert_eq!(snap_view_zoom(1.0 + 0.5 / 128.0), 1.0);
        assert_eq!(snap_view_zoom(1.0 + 1.5 / 128.0), 130.0 / 128.0);

        let screen = Vec2::new(1280.0, 720.0);
        assert_eq!(draw_cam_for(Vec2::new(1600.0, 800.0), screen, 1.0), Vec2::new(1600.0, 800.0));
        // q = 2: translation (320, 180), screenPosition (960, 440),
        // half/q (320, 180) -> centre (1600, 800).
        assert_eq!(draw_cam_for(Vec2::new(1600.0, 800.0), screen, 2.0), Vec2::new(1600.0, 800.0));
        // `Main.cs:64357-64358` truncates the top-left before adding half:
        // (1600.25-640, 800.75-360) = (960.25, 440.75) -> (960, 440) + (640, 360).
        assert_eq!(
            draw_cam_for(Vec2::new(1600.25, 800.75), screen, 1.0),
            Vec2::new(1600.0, 800.0)
        );
        // Odd backbuffer: half is .5; trunc(959.5)=959, trunc(439.5)=439.
        assert_eq!(
            draw_cam_for(Vec2::new(1600.0, 800.0), Vec2::new(1281.0, 721.0), 1.0),
            Vec2::new(1599.5, 799.5)
        );
        let src = include_str!("draw.rs");
        let bg = ["let bg_zoom = snap_view_zoom(", "forced_minimum_zoom);"].concat();
        assert!(src.contains(bg.as_str()));
        let world = [
            "let world_zoom = snap_view_zoom(",
            "forced_minimum_zoom * *zoom);",
        ]
        .concat();
        assert!(src.contains(world.as_str()));
    }

    /// c0128 — `DoDraw_Waterfalls` (`Main.cs:65030`) gates the whole
    /// `waterfallManager.Draw()` walk on `!DebugOptions.hideWater`; its
    /// `AddLight` list lands in the NEXT frame's light pass (`Main.cs:63850`
    /// `LightTiles` runs before `:65034`, `LightingEngine.cs:211-236`).
    #[test]
    fn c0128_waterfall_draw_is_gated_on_hide_water() {
        let src = include_str!("draw.rs");
        let needle = [
            "if !crate::env::no_waterfall() && ",
            "!crate::debug_options::hide_water() {",
        ]
        .concat();
        assert!(src.contains(needle.as_str()));
        // a13-051: the current draw's lights are parked and published only at
        // the draw tail, after this frame's computes read the previous list.
        let defer = ["waterfall_lights_next = ", "lights;"].concat();
        assert!(src.contains(defer.as_str()));
        let publish = ["scratch.waterfall_lights = ", "waterfall_lights_next;"].concat();
        assert!(src.contains(publish.as_str()));
        let same_frame = ["scratch.waterfall_lights = ", "lights;"].concat();
        assert!(!src.contains(same_frame.as_str()));
    }

    /// c0130 — `TileDrawing.GetScreenDrawArea` (`TileDrawing.cs:6672-6696`):
    /// scaled position/size, `-1/+2/+5` padding, `4..maxTiles-4` clamps,
    /// `offScreenRange = 192` only when `useOffscreenRange` is true
    /// (`TileDrawing.GetScreenDrawArea(bool useOffscreenRange, ...)`).
    #[test]
    fn c0130_screen_draw_area_matches_get_screen_draw_area() {
        let screen = Vec2::new(1280.0, 720.0);
        // q = 1, camera (1600, 800): sp (960, 440), scaled size (1280, 720),
        // pad 192: firstX=(960-192)/16-1=47, lastX=(960+1280+192)/16+2=154,
        // firstY=(440-192)/16-1=14, lastY=(440+720+192)/16+5=89.
        assert_eq!(
            screen_draw_area_tiles(Vec2::new(1600.0, 800.0), screen, 1.0, true, 1920, 1080),
            (47, 154, 14, 89)
        );
        // q = 2: translation (320, 180), scaledPos (1280, 620),
        // scaledSize (640, 360), pad 192 -> (67, 134, 25, 78).
        assert_eq!(
            screen_draw_area_tiles(Vec2::new(1600.0, 800.0), screen, 2.0, true, 1920, 1080),
            (67, 134, 25, 78)
        );
        // useOffscreenRange false (no pad) at q = 1: (59, 142, 26, 77).
        assert_eq!(
            screen_draw_area_tiles(Vec2::new(1600.0, 800.0), screen, 1.0, false, 1920, 1080),
            (59, 142, 26, 77)
        );
        // World-edge clamps: camera at (0, 0) clamps firsts to 4.
        let (fx, lx, fy, ly) =
            screen_draw_area_tiles(Vec2::new(0.0, 0.0), screen, 1.0, true, 1920, 1080);
        assert_eq!((fx, lx, fy, ly), (4, 54, 4, 39));
    }

    /// c0131 — the draw-side cloud ramps read the folded `Main.dayRate`
    /// (`Main.cs:6482-6508`): `ModifyTimeRate` slider scales it, `FreezeTime`
    /// holds it at 0.
    #[test]
    fn c0131_folded_day_rate_covers_modify_time_rate_and_freeze_time() {
        use crate::creative::{PowerId, PowerState};
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        let rate = |app: &crate::app::App| crate::world_sim::weather::weather_day_rate(app);
        assert_eq!(rate(&app), 1);
        app.creative_powers
            .set(PowerId::TimeRate, PowerState::Slider(10.0));
        assert_eq!(rate(&app), 10);
        app.creative_powers
            .set(PowerId::FreezeTime, PowerState::Toggle(true));
        assert_eq!(rate(&app), 0);
        let src = include_str!("draw.rs");
        let needle = ["folded_", "day_rate"].concat();
        assert!(src.matches(needle.as_str()).count() >= 3, "folded rate wiring");
        let paused = [
            "rain.cloud_alpha_paused_step(",
            "folded_day_rate, is_front);",
        ]
        .concat();
        assert!(src.contains(paused.as_str()));
    }

    /// c0137 — already fixed by F028 (`c0582`) in `combat_text.rs`: the draw
    /// re-measures the text (`Main.cs:64058-64059`) and passes the
    /// `vector4` origin + `rotation` (`:64100`/`:64104`). Guard the wiring.
    #[test]
    fn c0137_combat_text_draw_keeps_the_measured_origin_and_rotation() {
        let ct = include_str!("../../combat_text.rs");
        let measure = ["measure_string(Some(font), ", "&t.text)"].concat();
        assert!(ct.contains(measure.as_str()));
        let rotated = ["push_rotated_font_text", "("].concat();
        assert!(ct.matches(rotated.as_str()).count() >= 2);
        let src = include_str!("draw.rs");
        let call = ["crate::combat_text::", "draw("].concat();
        assert!(src.contains(call.as_str()));
    }

    /// c0138 — `Main.cs:47342-47358`: the remote-player health bar is gated
    /// on `!dead`/`statLife != statLifeMax2` and placed at
    /// `Bottom + netOffset + gfxOffY + (10|-20)`.
    #[test]
    fn c0138_remote_player_health_bar_anchor_and_gates() {
        let mut rp = crate::net::PlayerNet::default();
        rp.x = 100.0;
        rp.y = 200.0;
        rp.off_x = 8.0;
        rp.off_y = -4.0;
        rp.hp = 50;
        rp.max_hp = 100;
        // Settings 1: Y = 200 - 4 + 42 + 10 = 248; X = 100 + 8 + 10 = 118.
        let (x, y, w) = remote_player_health_bar(&rp, 1).expect("damaged peer bar");
        assert_eq!((x, y), (118.0, 248.0));
        assert_eq!(w, 18, "36 * 0.5 truncated");
        // Settings 2: Y = 200 - 4 + 42 - 20 = 218.
        assert_eq!(remote_player_health_bar(&rp, 2).map(|b| b.1), Some(218.0));
        // `statLife != statLifeMax2` gate.
        rp.hp = rp.max_hp;
        assert!(remote_player_health_bar(&rp, 1).is_none());
        // `!player[k].dead` gate.
        rp.hp = 50;
        rp.dead = true;
        assert!(remote_player_health_bar(&rp, 1).is_none());
        // `HealthBarDrawSettings == 0` skips the whole layer 14 pass.
        rp.dead = false;
        assert!(remote_player_health_bar(&rp, 0).is_none());
        // `!player[k].ghost` gate (`MessageBuffer.cs:1041` bit 6).
        rp.control_flags_b.set(6, true);
        assert!(remote_player_health_bar(&rp, 1).is_none());
        rp.control_flags_b.set(6, false);
        // `!player[k].invis` gate (buff 10, `Player.cs:10064-10067`).
        rp.buffs.push(10);
        assert!(remote_player_health_bar(&rp, 1).is_none());
        rp.buffs.clear();
        assert!(remote_player_health_bar(&rp, 1).is_some());
    }

    /// c0140 — `DrawInterface_11_IngameOptionsMenu` (`Main.cs:47393-47406`)
    /// returns false while `ingameOptionsWindow`, stopping the layer loop
    /// before layers 13 (achievement popups), 14 (entity health bars) and 15
    /// (invasion/boss bars). c1674-c1682.
    #[test]
    fn c0140_layers_13_14_15_are_suppressed_by_the_ingame_options_window() {
        let src = include_str!("draw.rs");
        let needle = ["&& !self.", "ingame_options.open"].concat();
        assert!(src.matches(needle.as_str()).count() >= 3);
        // Layer 13 (notifications), 14 (entity health bars) and 15
        // (invasion/boss bars) each sit behind the options gate.
        for anchor in [
            "ui::notifications::draw(",
            "draw_npc_health_bars(",
            "ui::draw_invasion_progress(",
        ] {
            let at = src.find(anchor).expect("layer pass");
            let head = &src[..at];
            let gate = head.rfind("if !").expect("layer gate");
            assert!(head[gate..].contains("ingame_options.open"), "{anchor}");
        }
        // c1676: layer 16 minimap is drawn by layer 11 itself
        // (`Main.cs:47397`), so it must not carry the options gate.
        let map_scale = src
            .find("let map_scale = settings.map_scale;")
            .expect("minimap block");
        let mini = map_scale
            + src[map_scale..]
                .find("&& self.map_style == 1")
                .expect("minimap gate");
        assert!(!src[map_scale..mini].contains("ingame_options.open"));
    }

    /// c1683/c1684 — `Main.expertMode` (`Main.cs:2899`) reads `Difficulty`,
    /// which honours the Journey `_gameModeDifficultyOverride`
    /// (`Main.cs:2905-2923`); the boss-bar env must use `App::expert_mode()`.
    #[test]
    fn c1683_boss_bar_expert_uses_the_shared_difficulty_formula() {
        let src = include_str!("draw.rs");
        assert!(src.contains("let boss_expert = self.expert_mode();"));
        assert!(src.contains("expert: boss_expert,"));
    }

    /// c0141 — the pylon marker click (`TeleportPylonsMapLayer.cs:91-110`)
    /// runs on every `MapIcons.Draw` site: minimap and style-2 overlay wire
    /// `left_press` and drain the returned `PylonClick`.
    #[test]
    fn c0141_minimap_and_overlay_wire_the_pylon_click() {
        let src = include_str!("draw.rs");
        let press = ["left_press: self.", "map_left_press,"].concat();
        // minimap, overlay and fullscreen sites.
        assert!(src.matches(press.as_str()).count() >= 3);
        let drain = ["pylon_click = pylon_click.or(", "layer_click);"].concat();
        assert_eq!(src.matches(drain.as_str()).count(), 2);
        let old = ["left_press: false", ","].concat();
        // Only the unrelated fullscreen `left_press: false` comments may
        // remain; no live MapIconInputs field passes false.
        let map_inputs = ["&crate::map_layers::", "MapIconInputs {"].concat();
        assert!(src.contains(map_inputs.as_str()));
        assert!(!src.contains(old.as_str()), "overlay still passes left_press: false");
    }

    /// c0143 — `Main.cs:57238-57246`/`:57267-57274`: the minimap head/death
    /// `-6`/`-2` constants are raw-transform-space values, scaled by
    /// `Main.MapScale` only after the subtraction.
    #[test]
    fn c0143_minimap_pins_scale_the_whole_raw_position() {
        // Raw pin: ((160/16 - 10) * 1) + 100 - 6 + (-0.25) = 93.75;
        // Y: ((80/16 - 20) * 1) + 50 - 6 - (2 - 1/5*2) - 0.5 = 26.9.
        let raw = crate::map_player_icons::minimap_pin_pos(
            [160.0, 80.0],
            [10.0, 20.0],
            [100.0, 50.0],
            [-0.25, -0.5],
            1.0,
        );
        assert!((raw[0] - 93.75).abs() < 1e-4, "{raw:?}");
        assert!((raw[1] - 26.9).abs() < 1e-4, "{raw:?}");
        let scaled = minimap_scaled_pos(raw, 0.75);
        assert!((scaled[0] - 70.3125).abs() < 1e-4, "{scaled:?}");
        assert!((scaled[1] - 20.175).abs() < 1e-4, "{scaled:?}");
        // A 1 px raw offset stays `map_scale` px after the fold.
        assert_eq!(minimap_scaled_pos([1.0, 1.0], 0.5), [0.5, 0.5]);
        let src = include_str!("draw.rs");
        let pin_calls = ["crate::map_player_icons::", "minimap_pin_pos("].concat();
        assert_eq!(src.matches(pin_calls.as_str()).count(), 3);
    }

    /// c0144 — `Main.cs:57247`/`:57177`/`:57463-57485`: the remote map
    /// heads gate on `!dead` and pass the peer's `hostile`/`team` into
    /// `player_map_icon_can_be_seen` and `player_head_borders_color`.
    #[test]
    fn c0144_remote_heads_use_dead_team_and_hostile() {
        // Normalise CRLF so the source scan is line-ending agnostic.
        let raw = include_str!("draw.rs");
        let src = raw.replace("\r\n", "\n");
        let old_minimap = ["false, false, 0, ", "local_hostile, local_team,"].concat();
        let old_overlay = ["false, false, 0, ", "ov_local_hostile, ov_local_team,"].concat();
        assert!(!src.contains(old_minimap.as_str()));
        assert!(!src.contains(old_overlay.as_str()));
        let seen = ["rp.hostile, rp.team, ", "local_hostile, local_team,"].concat();
        // minimap loop, fullscreen pin loop, fullscreen death-marker loop (c1771/c1772).
        assert_eq!(src.matches(seen.as_str()).count(), 3);
        let seen_ov = ["rp.hostile, rp.team, ", "ov_local_hostile, ov_local_team,"].concat();
        assert_eq!(src.matches(seen_ov.as_str()).count(), 1);
        let borders = ["rp.dead, rp.team, rp.hostile, ", "false,"].concat();
        assert_eq!(src.matches(borders.as_str()).count(), 3);
        let dead_gate = ["if rp.dead", "\n"].concat();
        // The fullscreen pin loop keeps the `!dead` gate (the minimap/overlay
        // loops moved to `if !rp.dead {` in the c1771/c1772 sorted-slot rework).
        assert!(src.matches(dead_gate.as_str()).count() >= 1);
    }

    /// p00059 — the fullscreen-map tail is the `UIScaleMatrix` +
    /// `SetZoom_UI()` batch (`Main.cs:63862-63869`): the port pins the
    /// renderer's `ui_scale` to 1.0 inside the map, so the tail layers lay
    /// out on the logical `close_screen`/`close_mouse` and pre-scale by
    /// `close_scale` (DrawFPS `:63864`, chat `:63865`, `MouseTextInner`
    /// `:63866`/`:20482-20610`, the thick cursor `:63867`); the revenge
    /// `UseMouseOver` clears the shared hover text
    /// (`CoinLossRevengeSystem.cs:294`).
    #[test]
    fn p00059_fullmap_tail_scales_and_clears_hover_text() {
        let src = include_str!("draw.rs");
        let clear = "} else if revenge_hover.is_some() {";
        assert!(src.contains(clear), "revenge UseMouseOver clears the hover text");
        let layer_wins = ["let fs_text = hover.or(", "after_death);"].concat();
        assert!(src.contains(layer_wins.as_str()), "icon-layer hover beats the death text");
        let fps = ["let show_fps = self.show_frame_rate || ", "self.draw_diag > 0;"].concat();
        assert!(src.contains(fps.as_str()), "the map tail draws DrawFPS");
        let chat = ["ui::draw_chat", "("].concat();
        assert!(src.contains(chat.as_str()), "the map tail draws the chat");
        let mouse_text = ["crate::ui::tooltip::", "draw_mouse_text_scaled("].concat();
        assert!(src.contains(mouse_text.as_str()), "map hover text goes through MouseTextInner");
        let rainbow = ["ui::has_rainbow_cursor", "("].concat();
        assert!(src.contains(rainbow.as_str()), "map cursor rainbow uses the visible-accessory helper");
    }
}

#[cfg(test)]
mod audit3_f210_tests {
    use super::hud_difficulty;

    /// c0145 (and the F010-c0743 minimap half) — `Main.cs:57301` calls
    /// `revengeMarker?.UseMouseOver(spriteBatch, ref text)` with the default
    /// `drawScale = 1f` (`CoinLossRevengeSystem.cs:292-297`); the minimap
    /// branch already divided `mouseX/Y` by `MapScale` (`Main.cs:57028-57029`,
    /// `num16 = 1f / MapScale` at `:56815-56816`), and `num46` is the marker
    /// icon scale — it never enters `UseMouseOver`.
    #[test]
    fn c0145_minimap_revenge_mouse_over_uses_map_scale() {
        let src = include_str!("draw.rs");
        let call = ["crate::map_player_icons::draw_revenge_mouse_over", "("].concat();
        let at = src.find(call.as_str()).expect("minimap revenge UseMouseOver call");
        let end = at + src[at..].find(");").expect("call end");
        let minimap_call = &src[at..end];
        assert!(minimap_call.contains("ui_mouse,"), "minimap mouse stays logical");
        assert!(
            minimap_call.contains("map_scale,") && !minimap_call.contains("num46"),
            "drawScale must be map_scale, not num46 * map_scale: {minimap_call}"
        );
        assert_eq!(
            src.matches(call.as_str()).count(),
            3,
            "minimap, overlay and fullscreen call sites"
        );
    }

    /// c0148 — `Main.Difficulty` (`Main.cs:2905-2925`): the Journey
    /// difficulty-slider override `_gameModeDifficultyOverride`
    /// (`UpdateCreativeGameModeOverride`, `:17569-17580`) replaces the
    /// GameMode base as-is, then For the Worthy (`getGoodWorld`) adds +1.
    #[test]
    fn c0148_hud_difficulty_uses_the_journey_override_and_ftw() {
        assert_eq!(hud_difficulty(0, None, false), 1.0);
        assert_eq!(hud_difficulty(1, None, false), 2.0);
        assert_eq!(hud_difficulty(2, None, false), 3.0);
        assert_eq!(hud_difficulty(2, None, true), 4.0);
        // Journey slider: default 0.5, maximum 3.0.
        assert_eq!(hud_difficulty(0, Some(0.5), false), 0.5);
        assert_eq!(hud_difficulty(2, Some(3.0), false), 3.0);
        // The override replaces the GameMode base (`Main.cs:2908-2919`).
        assert_eq!(hud_difficulty(2, Some(1.25), false), 1.25);
        // For the Worthy still adds +1 after the override.
        assert_eq!(hud_difficulty(0, Some(1.25), true), 2.25);
        let src = include_str!("draw.rs");
        let call = ["let difficulty = hud_difficulty", "("].concat();
        let at = src.find(call.as_str()).expect("the HUD difficulty call");
        let call_src = &src[at..at + 320];
        assert!(call_src.contains("world.game_mode,"));
        assert!(call_src.contains("self.game_mode_difficulty_override,"));
    }

    /// c0151 — `Main.cs:64039-64155` wraps the whole `DrawInterface` call in
    /// `if (!hideUI)`: F11 skips the cursor, mouse text and the layer-1_1
    /// emote/NPC bubbles. The port's sole `ui::draw_hud` call lives in the
    /// branch gated on `!self.hide_ui`, and draw.rs draws no emotes or NPC
    /// bubbles outside it.
    #[test]
    fn c0151_hide_ui_stops_the_whole_interface_block() {
        let src = include_str!("draw.rs");
        let call = ["ui::draw_hud", "("].concat();
        let hud = src.find(call.as_str()).expect("the HUD call");
        let branch = src[..hud]
            .rfind("if menu.is_none()")
            .expect("the HUD branch");
        let hide = ["&& !self.", "hide_ui"].concat();
        assert!(
            src[branch..hud].contains(hide.as_str()),
            "the HUD branch is gated on !self.hide_ui"
        );
        let emotes = ["emotes::", "draw("].concat();
        assert!(!src.contains(emotes.as_str()), "no emote draw in draw.rs");
        let bubble = ["npc_chat::", "draw_bubble("].concat();
        assert!(!src.contains(bubble.as_str()), "no NPC bubble draw in draw.rs");
        assert!(
            src[hud..].contains("self.hide_ui,"),
            "draw_hud still receives the hide_ui seam argument"
        );
    }

    /// A08-0347 — `Main.cs:64039-64047`, `:64113`: inside `!hideUI`,
    /// `DrawPlayerChatBubbles` draws BEFORE the combat text and
    /// `PopupText.DrawItemTextPopups`; the HUD layers come after.
    #[test]
    fn a08_0347_chat_bubbles_draw_before_combat_and_popup_text() {
        let src = include_str!("draw.rs").replace("\r\n", "\n");
        let code = &src[..src.find("#[cfg(test)]").expect("test modules")];
        let bubbles = code
            .find("crate::ui::chat_overhead::draw(")
            .expect("overhead chat draw");
        let combat = code
            .find("crate::combat_text::draw(")
            .expect("combat text draw");
        let popup = code
            .find("crate::popup_text::draw(")
            .expect("popup text draw");
        let hud = code.find("ui::draw_hud(").expect("HUD call");
        assert!(
            bubbles < combat && combat < popup && popup < hud,
            "overhead chat bubbles precede combat text, popup text and the HUD"
        );
        let gate = code[..bubbles]
            .rfind("if !self.hide_ui {")
            .expect("the !hideUI gate");
        let between = &code[gate + "if !self.hide_ui {".len()..bubbles];
        assert!(
            between
                .lines()
                .all(|l| {
                    let t = l.trim();
                    t.is_empty() || t.starts_with("//")
                }),
            "the bubble draw sits directly inside the !hideUI block (Main.cs:64039)"
        );
        let ui_src = include_str!("../../ui/mod.rs");
        assert!(
            !ui_src.contains("chat_overhead::draw("),
            "the old HUD-head bubble draw is gone"
        );
    }
}

#[cfg(test)]
mod audit3_f500_tests {
    use super::{draw_fps_text, frame_rate_from_history, tile_wiring_key};

    /// c0134 — `Main.cs:63822-63835` returns on `gameMenu` BEFORE
    /// `ScreenDarkness.DrawBack` (`:63922`), so the wash must sit inside the
    /// `!is_front` world block, ahead of the world pass.
    #[test]
    fn c0134_screen_darkness_draw_back_is_inside_the_world_gate() {
        let src = include_str!("draw.rs");
        let worlds = src.find("draw_phase(\"world\")").expect("world phase");
        // A07-0023: the world gate also carries the fullscreen-map shut-off.
        let gate = src[..worlds]
            .rfind("if !is_front && !fullscreen_map_frame {")
            .expect("the !is_front world gate");
        let darkness = src
            .find("draw_darkness_back(")
            .expect("the ScreenDarkness.DrawBack call");
        assert!(
            gate < darkness && darkness < worlds,
            "ScreenDarkness.DrawBack must sit inside the !is_front block, before the world pass (Main.cs:63922)"
        );
    }

    /// c0135 — `draw_tiles` feeds `CaseEnv`'s wiring/party inputs into the
    /// cached pass: plates 428 (`PressurePlatesPressed`) and monolith 455
    /// (`PartyIsUp`) must change the gated key hash, and a view without any
    /// 428/455 cell must stay 0 (the pre-wiring key bit-for-bit).
    #[test]
    fn c0135_tile_wiring_key_tracks_plates_and_party_only_when_visible() {
        let mut w = tr_core::World::new("k".into(), 64, 64);
        let wiring = tr_core::wiring::Wiring::new();
        assert_eq!(tile_wiring_key(&w, 0, 63, 0, 63, &wiring, false), 0);
        assert_eq!(tile_wiring_key(&w, 0, 63, 0, 63, &wiring, true), 0);
        // A PartyMonolith (455): the party gate changes the hash.
        let i = w.index(10, 10);
        w.tiles[i] = tr_core::Tile {
            kind: 455,
            ..Default::default()
        };
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        let party_off = tile_wiring_key(&w, 0, 63, 0, 63, &wiring, false);
        let party_on = tile_wiring_key(&w, 0, 63, 0, 63, &wiring, true);
        assert_ne!(party_off, 0);
        assert_ne!(party_off, party_on);
        assert_eq!(tile_wiring_key(&w, 0, 5, 0, 5, &wiring, true), 0);
        // A WeightedPressurePlate (428): pressed vs released differ.
        let j = w.index(20, 10);
        w.tiles[j] = tr_core::Tile {
            kind: 428,
            ..Default::default()
        };
        w.tiles[j].flags |= tr_core::tile::FLAG_ACTIVE;
        let mut wiring = wiring;
        let released = tile_wiring_key(&w, 0, 63, 0, 63, &wiring, false);
        w.frame_important.resize(tr_core::tiledata::TILE_COUNT, false);
        wiring.press_plate(&mut w, 20, 10);
        let pressed = tile_wiring_key(&w, 0, 63, 0, 63, &wiring, false);
        assert_ne!(released, pressed);
        assert!(wiring.plate_is_pressed(20, 10));
    }

    /// c0136 — `Main.cs:66041-66086` is one ascending slot walk with the local
    /// player at its own slot: the port sorts the collected emitters by slot
    /// before the single `draw_inferno_rings_multi` call.
    #[test]
    fn c0136_inferno_walk_is_slot_sorted_with_local_at_its_slot() {
        let src = include_str!("draw.rs");
        let multi = src.find("draw_inferno_rings_multi(").expect("multi draw");
        let sort = ["entries.sort_by_key(|(slot, _, _)| ", "*slot);"].concat();
        let sort_at = src.find(sort.as_str()).expect("the slot sort");
        assert!(sort_at < multi, "the emitters are sorted before the draw");
        let local_slot = ["self.", "local_id,"].concat();
        let block_start = src[..sort_at]
            .rfind("let mut entries")
            .expect("the inferno emitter collection");
        let build = &src[block_start..sort_at];
        assert!(
            build.contains(local_slot.as_str()),
            "the local player is emitted at its own slot"
        );
    }

    /// c0139 — C# draws combat/popup text (`Main.cs:64045-64113`) before
    /// `DrawInterface` (`:64143`) whose house-banner layer (`:45929-45933`)
    /// is early in the list: the port moves the banner quads out of `fx` into
    /// `ui` after the popup text and before the layer-13/14 passes.
    #[test]
    fn c0139_house_banners_paint_over_combat_and_popup_text() {
        let src = include_str!("draw.rs");
        let popup = src.find("crate::popup_text::draw(").expect("popup text");
        let banners = src.find("draw_house_banners(").expect("house banners");
        let toasts = src
            .find("ui::notifications::draw(")
            .expect("layer-13 toasts");
        let health = src.find("draw_npc_health_bars(").expect("layer-14 bars");
        assert!(popup < banners && banners < toasts && banners < health);
        let drain = ["renderer.fx.drain(", "house_fx_start..)"].concat();
        let to_ui = ["renderer.ui.extend(", "moved);"].concat();
        assert!(src.contains(drain.as_str()), "the banner fx quads are drained");
        assert!(src.contains(to_ui.as_str()), "the banner quads join the ui range");
    }

    /// A07-0030 — `Main.cs:57578-57580`: the minimap hover label flushes via
    /// `MouseText(text, 0, 0)` → `MouseTextInner` (`Main.cs:20482-20610`):
    /// mouse + 14 (+6 ThickMouse, +34 held item, 40 px clamp), `mouseTextColor`
    /// tint, scale 1 and the four-way shadow — the same `draw_mouse_text`
    /// helper the style-2 overlay arm already uses. The old `hud_text` (+12,
    /// scale 0.85, plain white, no shadow) is gone.
    #[test]
    fn a07_0030_minimap_tooltip_uses_draw_mouse_text() {
        let src = include_str!("draw.rs");
        let src = &src[..src.find("#[cfg(test)]").expect("test modules")];
        let at = src
            .find("if let Some(t) = mm_text {")
            .expect("minimap hover text flush");
        let end = src[at..]
            .find("if !death_hovered")
            .expect("minimap hover text block end")
            + at;
        let block = &src[at..end];
        assert!(
            block.contains("crate::ui::tooltip::draw_mouse_text("),
            "the minimap hover text must flush through draw_mouse_text"
        );
        assert!(
            !block.contains("crate::ui::text::hud_text("),
            "the old hud_text (+12, scale 0.85, white, no shadow) is replaced"
        );
        assert!(block.contains("text: self.mouse_text_color as f32 / 255.0,"));
        assert!(block.contains("thick_mouse: ui::cursor::is_thick_mouse("));
        assert!(block.contains("holding_item: !self.mouse_item.is_air(),"));
        assert!(
            !src.contains("ui_mouse.x + 12.0"),
            "no minimap tooltip path keeps the +12/0.85 hud_text arm"
        );
    }

    /// c0146 — the style-2 overlay never converts `num19` to text
    /// (`Main.cs:57207-57215`) and `RevengeMarker.UseMouseOver` clears `text`
    /// (`CoinLossRevengeSystem.cs:294`), so the shared MouseText tail is the
    /// misc/layer hover fallback only when no revenge marker hovered.
    #[test]
    fn c0146_style2_overlay_has_no_death_hover_and_revenge_clears_text() {
        let src = include_str!("draw.rs");
        let dead = ["ov_death_", "hover"].concat();
        assert!(!src.contains(dead.as_str()), "style 2 never sets death-hover text");
        let gate = ["let ov_text = if ov_revenge_hover.", "is_some() {"].concat();
        assert!(src.contains(gate.as_str()), "UseMouseOver clears the text");
        let tail = ["ov_misc_hover.or(", "layer_hover)"].concat();
        assert!(src.contains(tail.as_str()));
    }

    /// c0149 — `Main.cs:21914-21920`: the fps line appends the liquid count
    /// (`Liquid.numLiquid + LiquidBuffer.numLiquidBuffer`), the truncated
    /// `(int)(gfxQuality * 100f)` percent suffix and, for a client
    /// (`netMode == 1`), the `Ping.CurrentPing` suffix (`c1529`).
    #[test]
    fn c0149_draw_fps_text_appends_liquid_and_quality_suffixes() {
        assert_eq!(draw_fps_text(60, 60, 12, 0.857, None, 0), "60fps 60ups (12) (85%)");
        assert_eq!(draw_fps_text(0, 60, 0, 1.0, None, 0), "0fps 60ups (0) (100%)");
        assert_eq!(draw_fps_text(59, 60, 3000, 0.0, None, 0), "59fps 60ups (3000) (0%)");
        assert_eq!(
            draw_fps_text(60, 60, 12, 0.857, Some(42), 0),
            "60fps 60ups (12) (85%) (42ms)"
        );
        assert_eq!(
            draw_fps_text(60, 60, 12, 0.857, Some(42), 120),
            "60fps 60ups (12) (85%) (42ms) target ~120ms"
        );
    }

    /// c0149 — `Main.frameRate` (`Main.cs:17264`) is a one-second count:
    /// 0 before the first full second, then the frame count crossing 1000 ms;
    /// C# never rescales a sub-second window (`:17238-17266`).
    #[test]
    fn c0149_frame_rate_is_the_one_second_window_count() {
        use std::collections::VecDeque;
        let mut h: VecDeque<f32> = VecDeque::new();
        for _ in 0..10 {
            h.push_back(16.0);
        }
        assert_eq!(frame_rate_from_history(&h), 0, "no full second yet");
        h.clear();
        for _ in 0..70 {
            h.push_back(1000.0 / 60.0);
        }
        assert_eq!(frame_rate_from_history(&h), 60);
        h.clear();
        for _ in 0..30 {
            h.push_back(100.0);
        }
        assert_eq!(frame_rate_from_history(&h), 10);
        h.clear();
        for _ in 0..240 {
            h.push_back(2.0);
        }
        // 240 * 2 ms = 480 ms: still before the first full second, so
        // `Main.frameRate` is 0 (no rescale, `Main.cs:17238-17266`).
        assert_eq!(
            frame_rate_from_history(&h),
            0,
            "480 ms is still before the first second"
        );
        h.clear();
        for _ in 0..500 {
            h.push_back(2.0);
        }
        // Once the window crosses 1000 ms the raw frame count is latched.
        assert_eq!(frame_rate_from_history(&h), 500, "1000 ms of 2 ms frames");
    }

    /// F493 follow-up (c2183/c2184) — `SpecialEnv` takes the animator's raw
    /// `Main.tileFrameCounter[597]`/`[491]` (`Main.cs:19564-19567`/
    /// `:19507-19510`), not the paused `game_update_count` wraps.
    #[test]
    fn f493_pylon_and_lens_counters_read_the_tile_animator() {
        let src = include_str!("draw.rs");
        let pylon = [
            "pylon_counter: self.tile_anim.tile_frame_counter[597]",
            ".max(0) as u32,",
        ]
        .concat();
        let lens = [
            "lens_counter: self.tile_anim.tile_frame_counter[491]",
            ".max(0) as u32,",
        ]
        .concat();
        assert!(src.contains(pylon.as_str()));
        assert!(src.contains(lens.as_str()));
        let old = ["self.game_update_count % ", "64"].concat();
        assert!(!src.contains(old.as_str()), "the update-count stand-in is gone");
    }

    /// F497 follow-up (c2382/c2383) + A08-0088/A08-0089/A08-0267 — the
    /// tracking rect uses the unzoomed `Main.screenPosition` helper with the
    /// `SetZoom_UI` logical size, the latch is a `BossBarLatch` re-validated
    /// through `bar_for_latch` (keeping `TryFindingAnother*Piece` on a vanished
    /// aimed uid), and hit `TryTracking` requests are replayed before it.
    #[test]
    fn f497_boss_bar_uses_main_screen_position_and_stable_uid_latch() {
        let src = include_str!("draw.rs");
        let helper = [
            "let screen_top_left = ui::bars::main_screen_position(",
            "*camera, screen);",
        ]
        .concat();
        assert!(src.contains(helper.as_str()));
        let zoom_half = ["screen.x / (2.0 * ", "*zoom)"].concat();
        assert!(!src.contains(zoom_half.as_str()), "no zoom-shrunk top-left");
        let ui_size = [
            "let screen_size = [ui_screen.x, ",
            "ui_screen.y];",
        ]
        .concat();
        assert!(src.contains(ui_size.as_str()), "A08-0267: UI-scaled size");
        let phys_size = ["let screen_size = [screen.x, ", "screen.y];"].concat();
        assert!(!src.contains(phys_size.as_str()), "physical size removed");
        let latch = ["ui::bars::bar_for_", "latch("].concat();
        assert!(src.contains(latch.as_str()), "A08-0089: latch re-validation");
        let select = ["ui::bars::select_boss_", "latch("].concat();
        assert!(src.contains(select.as_str()), "latch stored on selection");
        let requests = ["ui::bars::", "take_track_requests()"].concat();
        assert!(src.contains(requests.as_str()), "A08-0088: TryTracking requests");
        let notified = ["ui::bars::try_", "tracking("].concat();
        assert!(src.contains(notified.as_str()));
        let tracked = ["ui::bars::bar_for_npc_index_", "tracked("].concat();
        assert!(!src.contains(tracked.as_str()), "positional latch path removed");
        let old = ["ui::bars::", "bar_for_npc_index("].concat();
        assert!(!src.contains(old.as_str()), "positional latch path removed");
    }
}

#[cfg(test)]
mod audit3_f551_tests {
    /// c0152 — `CoinSlot.UpdateSlotAnims()` (`Main.cs:46100`) runs after the
    /// interface layer walk even when the layer walk stopped at layer 12
    /// (`Main.cs:47386-47389`): the HUD branch keeps its own tick (the bestiary
    /// now draws through that branch, c1728) and the post-branch arm covers
    /// only the frames that skip the HUD branch — the achievements/debug
    /// overlays (`c1724`) and an in-world keyboard whose
    /// `IngameFancyUI.Draw` returned false (`c1726`) — inside
    /// `DrawInterface`'s `!hideUI` (`:64039`) and `!mapFullscreen` (`:64139`)
    /// gates.
    #[test]
    fn c0152_coin_slot_anim_ticks_with_the_bestiary_open() {
        let src = include_str!("draw.rs");
        let call = ["self.coin_slot.", "update_slot_anims();"].concat();
        let menu_branch = ["} else if let Some(menu) = menu.as_mut() {"].concat();
        let menu_at = src.find(menu_branch.as_str()).expect("the menu branch");
        let first = src.find(call.as_str()).expect("the HUD-branch coin tick");
        assert!(first < menu_at, "the in-branch tick stays");
        let post = &src[menu_at..];
        let second_rel = post.find(call.as_str()).expect("the fancy-arm coin tick");
        assert_eq!(
            post.matches(call.as_str()).count(),
            1,
            "one post-branch coin tick (no double tick for the normal HUD arm)"
        );
        let post_arm = &src[menu_at..menu_at + second_rel];
        let gate_at = post_arm
            .rfind("if menu.is_none()")
            .expect("the post-arm gate");
        let gate = &post_arm[gate_at..];
        let fancy = ["fancy", "_ui_open"].concat();
        assert!(
            gate.contains(fancy.as_str()),
            "the post-branch tick covers the fancy overlays that skip draw_hud"
        );
        let stopped_keyboard = ["in_world_keyboard && !", "keyboard_keeps_layers"].concat();
        assert!(
            gate.contains(stopped_keyboard.as_str()),
            "the post-branch tick covers an in-world keyboard that stops layer 12"
        );
        let double_bestiary = ["front.is_none() && self.", "bestiary_open"].concat();
        assert!(
            !src.contains(double_bestiary.as_str()),
            "the bestiary ticks once inside the HUD branch (c1728)"
        );
    }

    /// c1726 — `IngameFancyUI.Draw` (`IngameFancyUI.cs:190-203`) returns true
    /// for the in-world keyboard when `Main.screenWidth >= 1705 ||
    /// !PlayerInput.UsingGamepad`, keeping the interface layer walk alive past
    /// layer 12 (the HUD layers 13+ still draw); the port has no gamepad, so
    /// `!UsingGamepad` holds and the keyboard never suppresses the HUD.
    #[test]
    fn c1726_keyboard_keeps_layers_per_screen_width_or_gamepad() {
        use super::fancy_keyboard_continues_layers;
        assert!(fancy_keyboard_continues_layers(1705.0, true));
        assert!(fancy_keyboard_continues_layers(2000.0, true));
        assert!(!fancy_keyboard_continues_layers(1704.0, true));
        assert!(
            fancy_keyboard_continues_layers(800.0, false),
            "no gamepad input keeps the HUD at any width"
        );
    }

    /// c0153 — the portrait counter's `int num = npcChatPortraitFrameCounter++;`
    /// (`Main.cs:41405`) lives INSIDE `chat_portrait::draw_portrait` after the
    /// Disabled/provider/texture gates, so `draw.rs` passes the counter `&mut`
    /// and carries no tick of its own (c22203-c22208).
    #[test]
    fn c0153_portrait_counter_skips_the_disabled_preference() {
        let src = include_str!("draw.rs");
        let arg = ["&mut self.npc_chat_portrait_", "frame_counter,"].concat();
        assert!(
            src.contains(arg.as_str()),
            "the hop counter is passed &mut into draw_hud"
        );
        let tick = [
            "if self.talk_npc.is_some() && settings.",
            "portrait_preference != 3 {",
        ]
        .concat();
        assert!(
            !src.contains(tick.as_str()),
            "the draw.rs tick is gone (the tick lives in draw_portrait)"
        );
        let old = ["if self.talk_npc.", "is_some() {"].concat();
        assert!(!src.contains(old.as_str()), "the unconditional tick is gone");
    }

    /// c0154 — the whole `DrawInterface` (layer 12 Fancy UI included) sits
    /// inside `if (!hideUI)` (`Main.cs:64039`) and is skipped for the
    /// fullscreen map (`Main.cs:64139`), so all three in-world overlays share
    /// both gates. A07-0034: the menu's achievements state (`menuMode == 888`,
    /// `Main.cs:52438-52444`) is NOT gated on `hideUI` in C#.
    #[test]
    fn c0154_fancy_overlays_respect_hide_ui_and_fullscreen_map() {
        let src = include_str!("draw.rs").replace("\r\n", "\n");
        let ach = [
            "if self.achievements_open\n",
            "                        && (menu.is_some() || !self.hide_ui)\n",
            "                        && !fullscreen_map\n",
            "                    {",
        ]
        .concat();
        let dbg = [
            "if self.debug_commands_open && !self.hide_ui && !",
            "fullscreen_map {",
        ]
        .concat();
        let load = [
            "if self.debug_loadouts_open && !self.hide_ui && !",
            "fullscreen_map {",
        ]
        .concat();
        assert!(src.contains(ach.as_str()), "achievements respects both gates");
        assert!(src.contains(dbg.as_str()), "debug commands respects both gates");
        assert!(src.contains(load.as_str()), "debug loadouts respects both gates");
        let bare = ["if self.debug_commands_open", " {"].concat();
        let bare2 = ["if self.debug_loadouts_open", " {"].concat();
        // The `over_overlay` hover chain (`IngameFancyUI.MouseOver`,
        // `IngameFancyUI.cs:232-238`) legitimately spells
        // `else if self.debug_commands_open {` inside the gated fancy branch;
        // only a bare statement-level `if self.xxx_open {` is the regression.
        for pat in [bare.as_str(), bare2.as_str()] {
            let hits = src
                .match_indices(pat)
                .filter(|(at, _)| !src[..*at].ends_with("else "))
                .count();
            assert_eq!(hits, 0, "ungated overlay `{pat}` is gone");
        }
    }

    /// c0155 — the fancy-UI tail follows C#'s cursor order
    /// (`IngameFancyUI.cs:224-227`, `Main.cs:46185-46198`): the
    /// `DrawMouseOver` world-hover text is computed first, the
    /// `IngameFancyUI.cs:227` cursor pass is always emitted, and the pending
    /// text + the second `DrawInterface_36_Cursor` run only when
    /// `_mouseTextCache.isValid` (the data-driven two-pass loop).
    #[test]
    fn c0155_fancy_tail_emits_the_conditional_second_cursor() {
        let src = include_str!("draw.rs");
        let marker = ["c01", "55: vanilla draws the cursor"].concat();
        assert!(src.contains(marker.as_str()), "c0155 comment present");
        let passes = ["let cursor_passes = if fancy_mouse_text.", "is_some() { 2 } else { 1 };"].concat();
        let at = src.find(passes.as_str()).expect("the conditional pass count");
        let gate = ["if pass == ", "1 {"].concat();
        let text_at = src[at..].find(gate.as_str()).expect("the pending text pass") + at;
        let hover_at = src[text_at..].find("draw_hover_text(").expect("the pending hover text") + text_at;
        let cursor_at = src[hover_at..]
            .find("ui::cursor::draw_thick_cursor(")
            .expect("the second cursor pass")
            + hover_at;
        assert!(at < text_at && text_at < hover_at && hover_at < cursor_at);
        let hover = ["ui::world_hover::", "hovered_drop(&items[..], lookups, mouse_world)"].concat();
        assert!(src.contains(hover.as_str()), "DrawMouseOver's drop hover fills the cache");
        let old = ["Deliberate ", "deviation: the port calls `ui::draw_hud`"].concat();
        assert!(!src.contains(old.as_str()), "the single-pass deviation claim is gone");
    }

    /// c0156 — `Main.cs:63567-63569` gates the map section sweep on
    /// `!loadMap && !gameMenu && !WorldGen.generatingWorld`, not on the
    /// in-world virtual keyboard: the port keeps the sweep running while an
    /// in-world keyboard front (`SignEdit`/`ChestRename`) is up.
    #[test]
    fn c0156_map_reveal_gate_keeps_the_in_world_keyboard() {
        let src = include_str!("draw.rs");
        let gate = [
            "if menu.is_none() && (front.is_none() || ",
            "in_world_keyboard) {",
        ]
        .concat();
        assert!(
            src.contains(gate.as_str()),
            "the in-world keyboard keeps map reveal"
        );
        let call = ["Self::map_reveal_draw", "("].concat();
        let at = src.find(call.as_str()).expect("the map reveal call");
        let gate_at = src[..at]
            .rfind(gate.as_str())
            .expect("gate before the map reveal call");
        assert!(at - gate_at < 2000, "the gate immediately precedes the call");
        let old = ["if menu.is_none() && ", "front.is_none() {"].concat();
        assert!(!src.contains(old.as_str()), "the front-gated sweep is gone");
        let kb_at = src
            .find(["let in_world_keyboard = ", "matches!("].concat().as_str())
            .expect("the in-world keyboard predicate");
        let kb_tail = &src[kb_at..];
        let kb_end = kb_tail
            .find("if let Some(front)")
            .expect("the front branch follows the predicate");
        let kb = &kb_tail[..kb_end];
        assert!(kb.contains("KeyboardTail::ChestRename"));
        assert!(kb.contains("KeyboardTail::SignEdit"));
    }

    /// F537 follow-up c2235/c2247 in `draw.rs`: the live adaptive gfx quality
    /// is on the shared scratch before both tile paths, and a G6-cached frame
    /// still advances `sunCircle` once (`Main.cs:63538-63542`).
    #[test]
    fn f537_followup_draw_threads_quality_and_ticks_cached_sun_circle() {
        let src = include_str!("draw.rs");
        let set = ["scratch.gfx_quality = self.", "gfx_quality.quality;"].concat();
        let split = ["if !reuse_world && ", "!layer_targets_on {"].concat();
        let set_at = src.find(set.as_str()).expect("live gfx quality set");
        let split_at = src.find(split.as_str()).expect("the fused tile branch");
        assert!(set_at < split_at, "set before the fused/split tile paths");
        let cached_gate = ["if reuse_world && ", "!layer_targets_on {"].concat();
        let cached_at = src
            .find(cached_gate.as_str())
            .expect("the cached-frame tick gate");
        let cached_tail = &src[cached_at..];
        let end = cached_tail.find('}').expect("the gate body");
        let cached = &cached_tail[..end];
        let tick = [
            "crate::render::tiles::",
            "advance_sun_circle(&mut scratch.sun_circle);",
        ]
        .concat();
        assert!(
            cached.contains(tick.as_str()),
            "cached frames tick sun_circle once"
        );
    }
}

#[cfg(test)]
mod a07_m293_tests {
    use super::*;

    /// A07-0152 — `Player.cs:37092-37173` (`UpdateVisibleAccessories`) +
    /// `UpdateDyes` (`:9674-9826`): the `player_key` slot of the G6 key must
    /// fold the visible accessory/vanity slot ids and the dye caches
    /// (`visible_accessory_slots(player)`, `c_head/c_body/c_legs/...`).
    #[test]
    fn a07_0152_player_key_covers_visible_accessories_and_dyes() {
        let src = include_str!("draw.rs").replace("\r\n", "\n");
        let code = &src[..src.find("#[cfg(test)]").expect("test modules")];
        let at = code.find("player_key: {").expect("player_key slot");
        let end = at + code[at..].find("npc_key,").expect("end of player_key slot");
        let body = &code[at..end];
        assert!(body.contains("visible_accessory_slots(p)"));
        for field in [
            "acc.back",
            "acc.backpack",
            "acc.tail",
            "acc.front",
            "acc.waist",
            "acc.shoe",
            "acc.balloon",
            "acc.balloon_front",
            "acc.hand_on",
            "acc.hand_off",
            "acc.face",
            "acc.face_head",
            "acc.face_flower",
            "acc.beard",
            "acc.face_mask",
            "acc.coat",
            "acc.shield",
            "acc.c_back",
            "acc.c_backpack",
            "acc.c_tail",
            "acc.c_front",
            "acc.c_waist",
            "acc.c_shoe",
            "acc.c_flame_waker",
            "acc.c_balloon",
            "acc.c_floating_tube",
            "acc.c_unicorn_horn",
            "acc.c_angel_halo",
            "acc.c_hand_on",
            "acc.c_hand_off",
            "acc.c_face",
            "acc.c_face_head",
            "acc.c_face_flower",
            "acc.c_beard",
            "acc.c_face_mask",
            "acc.c_coat",
            "acc.c_shield",
            "acc.c_carpet",
            "acc.c_portable_stool",
            "p.c_head",
            "p.c_body",
            "p.c_legs",
            "p.c_neck",
            "p.c_wings",
            "p.hair_dye",
        ] {
            assert!(body.contains(field), "player_key must fold {field}");
        }
        assert!(
            body.contains("AccessorySlots::default()"),
            "the accessory/dye term is gated on a non-default state"
        );
    }

    /// A07-0153 / AUDIT-5 C0013-C0014 — the G6 key no longer walks the
    /// viewport to arm animation gates: C# checks those inputs per cell inside
    /// the single `TileDrawing.Draw` pass on the `renderCount == 3` phase
    /// (`TileDrawing.cs:509-511`, `Main.cs:58892-58907`), and the world range
    /// now refreshes on that same phase (`!light_present` + post-compute
    /// `light_generation`).
    #[test]
    fn a07_0153_world_key_no_longer_scans_the_viewport() {
        let src = include_str!("draw.rs").replace("\r\n", "\n");
        let code = &src[..src.find("#[cfg(test)]").expect("test modules")];
        let key_at = code
            .find("let key = WorldFrameKey {")
            .expect("the WorldFrameKey literal");
        let key_end = key_at
            + code[key_at..]
                .find("\n                    };")
                .expect("the WorldFrameKey literal end");
        let key_src = &code[key_at..key_end];
        for banned in ["world.tile(", "key_gate_tile_rect(", "tile_wiring_key("] {
            assert!(
                !key_src.contains(banned),
                "WorldFrameKey construction must not scan tiles: {banned}"
            );
        }
        // The only viewport scan left is the rare temporary-animation gate:
        // its registry is empty in ordinary worlds (`anim_key() == 0`), so the
        // common path performs zero tile probes.
        assert_eq!(
            code.matches("(vy0..=vy1).any(").count(),
            1,
            "only the registered-temp-animation gate scans the viewport"
        );
        assert!(
            code.contains("if self.temporary_animations.anim_key() != 0 {"),
            "the single remaining scan is gated on a live temp animation"
        );
        assert_eq!(
            code.matches("key_gate_tile_rect(").count(),
            2,
            "helper definition + the one gated temporary-animation call"
        );
    }

    /// A07-0154 — `net_key` hashes the peer's full drawn snapshot
    /// (`render/tiles.rs::remote_draw_player`): armour, dyes, held item +
    /// prefix, looks, dead, hide flags, fixed slot order.
    #[test]
    fn a07_0154_net_key_covers_remote_peer_appearance() {
        use crate::net::{NetItem, PlayerNet, Rgb};
        fn hash(rp: &PlayerNet) -> u32 {
            let mut h = 0xcbf2_9ce4u32;
            mix_remote_player(&mut h, rp);
            h
        }
        let mut base = PlayerNet::default();
        base.id = 3;
        let h0 = hash(&base);
        let mut armor = base.clone();
        armor.inventory.insert(
            59,
            NetItem { kind: 7, stack: 1, prefix: 2, ..Default::default() },
        );
        assert_ne!(hash(&armor), h0, "armour kind/prefix must ride the key");
        let mut dye = base.clone();
        dye.inventory.insert(
            79,
            NetItem { kind: 1007, stack: 1, ..Default::default() },
        );
        assert_ne!(hash(&dye), h0, "dye kind must ride the key");
        let mut held = base.clone();
        held.selected = 3;
        held.inventory.insert(
            3,
            NetItem { kind: 42, stack: 1, ..Default::default() },
        );
        let h_held = hash(&held);
        assert_ne!(h_held, h0, "held item must ride the key");
        held.inventory.insert(
            3,
            NetItem { kind: 42, stack: 1, prefix: 5, ..Default::default() },
        );
        assert_ne!(hash(&held), h_held, "held prefix must ride the key");
        let mut look = base.clone();
        look.shirt_color = Rgb(1, 2, 3);
        assert_ne!(hash(&look), h0, "shirt colour must ride the key");
        let mut dead = base.clone();
        dead.dead = true;
        assert_ne!(hash(&dead), h0, "dead must ride the key");
        let mut hide = base.clone();
        hide.hide_visible_accessory = 1;
        assert_ne!(hash(&hide), h0, "hide flags must ride the key");
        // Slot-order independence: the same inventory inserted in reverse
        // order hashes identically (fixed slot walk, not HashMap order).
        let mut a = base.clone();
        let mut b = base.clone();
        a.inventory.insert(59, NetItem { kind: 7, stack: 1, ..Default::default() });
        a.inventory.insert(79, NetItem { kind: 1007, stack: 1, ..Default::default() });
        b.inventory.insert(79, NetItem { kind: 1007, stack: 1, ..Default::default() });
        b.inventory.insert(59, NetItem { kind: 7, stack: 1, ..Default::default() });
        assert_eq!(hash(&a), hash(&b));
    }

    /// A07-0155 — `Main.cs:64698-64699`: the `sunModY`/`moonModY` decay sits
    /// inside `DrawSunAndMoon`, under the call-site gates (`!mapFullscreen`,
    /// view top above the surface) and the remix-day early return.
    #[test]
    fn a07_0155_celestial_decay_gated_inside_draw_sky() {
        let draw = include_str!("draw.rs").replace("\r\n", "\n");
        let code = &draw[..draw.find("#[cfg(test)]").expect("test modules")];
        assert!(
            !code.contains("world.sun_mod_y = tr_core::sky::celestial_mod_y_decay("),
            "the unconditional draw.rs decay is gone"
        );
        let sky = include_str!("../../render/sky.rs").replace("\r\n", "\n");
        let sig = sky.find("pub(crate) fn draw_sky(").expect("draw_sky");
        let sig_tail = &sky[sig..];
        let sig_end = sig_tail.find(") {").expect("draw_sky signature end");
        assert!(
            sig_tail[..sig_end].contains("world: &mut World"),
            "draw_sky takes &mut World for the decay"
        );
        let gate = sky
            .find("if !map_fullscreen && view_top / TILE_PX < world.world_surface as f32 + 2.0 {")
            .expect("sun/moon call-site gate");
        // A07-0225: the decay gate also honours the generation-only
        // `WorldGen.remixWorldGen` early return (`Main.cs:64624`).
        let remix_gate = sky
            .find("if !(is_day && ((remix && !game_menu) || remix_world_gen)) {")
            .expect("remix-day early-return gate");
        let decay = sky
            .find("world.sun_mod_y = tr_core::sky::celestial_mod_y_decay(world.sun_mod_y);")
            .expect("sun decay");
        let decay_moon = sky
            .find("world.moon_mod_y = tr_core::sky::celestial_mod_y_decay(world.moon_mod_y);")
            .expect("moon decay");
        assert!(
            decay < decay_moon,
            "both decay lines sit under the gates"
        );
        assert!(decay_moon - gate < 40_000, "decay sits inside the sun/moon block");
        // A rough position check on the gate ordering: the gate precedes the
        // decay (the remix gate is defined right before the decay lines).
        let remix_line = sky[..decay]
            .rfind("if !(is_day && ((remix && !game_menu) || remix_world_gen)) {");
        assert!(remix_line.is_some(), "decay is guarded by the remix-day gate");
        assert!(gate < decay);
        assert!(remix_gate < decay);
        assert_eq!(tr_core::sky::celestial_mod_y_decay(0), 0);
        assert!(tr_core::sky::celestial_mod_y_decay(1000).abs() < 1000);
        assert!(tr_core::sky::celestial_mod_y_decay(-1000).abs() < 1000);
    }

    /// A07-0156 — witness of the refutation: on every G6-cached frame
    /// `WorldUpdateStepper.DrawnThisUpdate` is true (the `emit_effects` input
    /// is `!drawn_this_update`), so C# `_isActiveAndNotPaused` is false and
    /// the per-frame emissions would not run either; and the WoF clock tick
    /// advances the pre-tick index packed into `wof_key`, so the next frame's
    /// key differs whenever the C# tick would have advanced the clock.
    #[test]
    fn a07_0156_reuse_frame_emit_and_wof_invariants() {
        let draw = include_str!("draw.rs").replace("\r\n", "\n");
        let code = &draw[..draw.find("#[cfg(test)]").expect("test modules")];
        assert!(
            code.contains("!self.stepper.drawn_this_update && !crate::env::no_wind(),"),
            "the emit_effects input handed to draw_tiles"
        );
        let tiles = include_str!("../../render/tiles.rs").replace("\r\n", "\n");
        let tcode = &tiles[..tiles.find("\n#[cfg(test)]\nmod tests {").unwrap_or(tiles.len())];
        assert!(
            tcode.contains("crate::render::wof::tick_wof_frame_index("),
            "the tile pass ticks the WoF clock after the body draws"
        );
        let frame = include_str!("../frame.rs").replace("\r\n", "\n");
        let fcode = &frame[..frame.find("\n#[cfg(test)]\nmod tests {").unwrap_or(frame.len())];
        assert!(fcode.contains("self.stepper.drawn_this_update = true;"));
        assert!(fcode.contains("self.time_for_visuals += 1.0;"));
        assert_ne!(
            pack_wof_key(0, 100, 200, false),
            pack_wof_key(1, 100, 200, false),
            "an advanced WoF clock changes the packed key"
        );
    }
}

#[cfg(test)]
mod a07_p075_tests {
    use super::is_in_world_keyboard;
    use crate::app::flow::{FrontScreen, KeyboardSession, KeyboardTail};

    fn keyboard_front(tail: KeyboardTail, context: crate::ui::keyboard::Context) -> FrontScreen {
        let request = crate::ui::keyboard::Request {
            label: String::new(),
            initial: String::new(),
            allow_empty: false,
            max_length: 20,
            context,
        };
        let state = crate::ui::keyboard::KeyboardState::new(&request);
        FrontScreen::Keyboard(Box::new(KeyboardSession {
            request,
            state,
            back: None,
            tail,
            rename_index: None,
            text_tint: [1.0; 4],
        }))
    }

    /// A07-0003 — `Main.cs:17441-17443`, `:63822-63835` +
    /// `IngameFancyUI.OpenVirtualKeyboard` (`IngameFancyUI.cs:86-160`): the
    /// in-world virtual keyboard is a `Main.InGameUI` overlay and never sets
    /// `Main.gameMenu`; only the four in-game tails are excluded from
    /// `is_front` / `menu_background_update`, every front-end keyboard still
    /// counts as the menu.
    #[test]
    fn a07_0003_in_world_keyboard_is_not_game_menu() {
        use crate::ui::keyboard::Context;
        let in_world = [
            (KeyboardTail::ChestRename, Context::Chest),
            (KeyboardTail::SignEdit, Context::Sign),
            (KeyboardTail::DebugCommandSearch, Context::Text),
            (KeyboardTail::DebugLoadoutSearch, Context::Text),
        ];
        for (tail, ctx) in in_world {
            let front = keyboard_front(tail, ctx);
            assert!(
                is_in_world_keyboard(Some(&front)),
                "{tail:?} is a Main.InGameUI overlay, not gameMenu"
            );
        }
        let front_end = [
            KeyboardTail::Rename,
            KeyboardTail::WorldRename,
            KeyboardTail::Name,
            KeyboardTail::NameAndCreate,
            KeyboardTail::WorldName,
            KeyboardTail::WorldSeed,
            KeyboardTail::WorldNameAndCreate,
            KeyboardTail::WorldGenDebugSearch,
            KeyboardTail::WorldImport,
        ];
        for tail in front_end {
            let front = keyboard_front(tail, Context::Text);
            assert!(
                !is_in_world_keyboard(Some(&front)),
                "{tail:?} is a front-end screen (Main.gameMenu stays true)"
            );
        }
        assert!(!is_in_world_keyboard(Some(&FrontScreen::CharSelect)));
        assert!(!is_in_world_keyboard(None));

        // The draw head hoists the predicate ahead of `menu_background_update`
        // and `is_front`, and every `gameMenu` gate uses the corrected value.
        let src = include_str!("draw.rs").replace("\r\n", "\n");
        let hoist = [
            "let in_world_keyboard = ",
            "is_in_world_keyboard(self.front.as_ref());",
        ]
        .concat();
        let call = [
            "self.menu_background_update(screen, dt, ",
            "in_world_keyboard);",
        ]
        .concat();
        let is_front = [
            "let is_front = self.menu.is_some() || ",
            "(self.front.is_some() && !in_world_keyboard);",
        ]
        .concat();
        let hoist_at = src
            .find(hoist.as_str())
            .expect("hoisted in-world keyboard predicate");
        let call_at = src
            .find(call.as_str())
            .expect("menu_background_update passes the predicate");
        let front_at = src
            .find(is_front.as_str())
            .expect("is_front excludes the in-world keyboard");
        assert!(
            hoist_at < call_at && call_at < front_at,
            "predicate hoisted before both users"
        );
        let raw_is_front = ["let is_front = self.menu.is_some() || ", "self.front.is_some();"].concat();
        assert!(
            !src.contains(raw_is_front.as_str()),
            "the raw front-screen is_front predicate is gone"
        );
        let raw_sky = [
            "if self.menu.is_some() || ",
            "self.front.is_some() {",
        ]
        .concat();
        assert!(
            !src.contains(raw_sky.as_str()),
            "the raw sky-clear gameMenu predicate is gone"
        );
        let clear_at = src
            .find("self.lantern_sky.menu_clear();")
            .expect("lantern sky clear");
        let clear_gate = src[..clear_at]
            .rfind("if is_front {")
            .expect("is_front guards the sky clear");
        assert!(clear_at - clear_gate < 200, "sky clear is gated on is_front");
        let menu_gate = [
            "if self.menu.is_none() && ",
            "(self.front.is_none() || in_world_keyboard) {",
        ]
        .concat();
        assert!(
            src.contains(menu_gate.as_str()),
            "menu_background_update returns for the in-world keyboard"
        );
        let keyboard_overlay = ["let keyboard_overlay = ", "matches!("].concat();
        assert!(
            !src.contains(keyboard_overlay.as_str()),
            "the partial two-tail overlay list is gone"
        );
        let map_gate = ["&& (front.is_none() || ", "in_world_keyboard)"].concat();
        assert!(
            src.matches(map_gate.as_str()).count() >= 4,
            "minimap, style-2 overlay, wire radial and map reveal keep running under the keyboard"
        );
    }

    /// A07-0004 — `Main.cs:1391`: `Main.rand` is one persistent stream. The
    /// tile-draw orb-family rolls (`Dust.NewDust`, `KillTile_MakeTileDust`,
    /// `EmitTreeLeaves`, the bone-arm puffs) and the ore/leaf emissions all use
    /// the same `rngs.global()` stand-in; the render path never clones or
    /// writes back `world.frame_rng` (the worldgen framing stream).
    #[test]
    fn a07_0004_main_rand_is_one_persistent_stream() {
        let draw = include_str!("draw.rs");
        let clone = ["world.frame_", "rng.clone()"].concat();
        let write = ["world.frame_", "rng = "].concat();
        let orb_main = ["orb_main", "_rand"].concat();
        let orb_local = ["orb", "_rand"].concat();
        assert!(
            !draw.contains(clone.as_str()),
            "draw does not snapshot the world framing stream"
        );
        assert!(
            !draw.contains(write.as_str()),
            "draw does not write the world framing stream back"
        );
        assert!(
            !draw.contains(orb_main.as_str()),
            "no second orb stream parameter"
        );
        assert!(
            !draw.contains(orb_local.as_str()),
            "no orb local snapshot"
        );

        let tiles = include_str!("../../render/tiles.rs");
        assert!(
            !tiles.contains(orb_main.as_str()),
            "draw_tiles takes one Main.rand stream"
        );
        let framing = ["world.frame_", "rng"].concat();
        assert!(
            !tiles.contains(framing.as_str()),
            "tiles never touch the world framing stream"
        );
        let body = &tiles[tiles
            .find("pub(crate) fn draw_tiles(")
            .expect("draw_tiles")..];
        let shared = [
            "tr_core::worldgen_dust_tile::",
            "kill_tile_make_tile_dust_shared(",
        ]
        .concat();
        let at = body.find(shared.as_str()).expect("KillTile_MakeTileDust replay");
        let call = &body[at..at + body[at..].find(");").expect("call end")];
        assert!(
            call.contains("main_rand,"),
            "KillTile_MakeTileDust rolls on main_rand"
        );

        let capture = include_str!("../capture_driver.rs");
        let cap_frame = ["self.world.frame_", "rng"].concat();
        assert!(
            !capture.contains(cap_frame.as_str()),
            "capture does not snapshot the framing stream"
        );
        let cap_orb = ["capture_orb", "_rand"].concat();
        assert!(
            !capture.contains(cap_orb.as_str()),
            "capture has no orb snapshot"
        );
        assert!(
            capture.contains("main_rand: self.rngs.global(),"),
            "capture feeds the global Main.rand"
        );
        assert!(!include_str!("../capture_render.rs").contains(orb_main.as_str()));
        assert!(!include_str!("../layer_targets.rs").contains(orb_main.as_str()));
    }
}

#[cfg(test)]
mod a09_0226_tests {
    /// A09-0226 — `CaptureInterface.cs:1047-1049`: C# `Draw` runs
    /// `DrawBorderStringBig` -> `DrawCursorSingle` -> `DrawCameraLock`, so the
    /// CameraLock fade/readout paints OVER the world cursor. The port keeps
    /// `DrawCameraLock` in a separate `draw_camera_lock` pass called after
    /// `draw_thick_cursor` in the in-world capture block (and no longer inside
    /// `CaptureInterface::draw`).
    #[test]
    fn a09_0226_world_cursor_precedes_camera_lock() {
        let src = include_str!("draw.rs").replace("\r\n", "\n");
        let draw_call = ["self.capture.interface.", "draw("].concat();
        let world_at = src.find(draw_call.as_str()).expect("world capture draw");
        let block_end = src[world_at..]
            .find("&& !self.capture.interface.active")
            .expect("non-capture HUD gate")
            + world_at;
        let block = &src[world_at..block_end];
        let cursor_at = block
            .find("crate::ui::cursor::draw_thick_cursor(")
            .expect("world cursor pass");
        let lock_at = block
            .find("self.capture.interface.draw_camera_lock(")
            .expect("camera-lock pass after the cursor");
        assert!(
            cursor_at < lock_at,
            "a09-0226: the CameraLock fade must follow the cursor"
        );
        let capture = include_str!("../../capture.rs").replace("\r\n", "\n");
        let draw_fn = capture
            .find("pub(crate) fn draw(")
            .expect("CaptureInterface::draw");
        let lock_fn = capture
            .find("pub(crate) fn draw_camera_lock(")
            .expect("CaptureInterface::draw_camera_lock");
        assert!(draw_fn < lock_fn);
        assert!(
            !capture[draw_fn..lock_fn].contains("camera_lock_overlay("),
            "a09-0226: DrawCameraLock is split out of CaptureInterface::draw"
        );
    }
}

#[cfg(test)]
mod a04_0094_tests {
    /// A04-0094 — the 1092 book's single `Lighting.AddLight(Center, 0.3f,
    /// 0.25f, 0.1f)` (`Projectile.cs:25653`) has one owner: `proj_lights_a.rs`'s
    /// 1092 arm (fed both draw-side and per Update sub-step). The duplicate
    /// draw-side arm (stale `:25394` cite) is gone.
    #[test]
    fn a04_0094_kind_1092_light_has_one_owner() {
        let draw_src = include_str!("draw.rs");
        let dup = ["p.kind == crate::projectile::", "LIBRARIAN_BOOK"].concat();
        assert!(
            !draw_src.contains(&dup),
            "draw.rs must not duplicate the 1092 light arm"
        );
        let first = include_str!("../../proj_lights_a.rs");
        assert!(
            first.contains("p.kind == 1092"),
            "proj_lights_a owns the 1092 arm"
        );
    }
}

#[cfg(test)]
mod a06_0020_light_cycle_tests {
    use super::light_tiles_step;
    use tr_core::lighting::LightMap;
    use tr_core::tile_light::FastRandom;

    /// A06-0020 — one `Lighting.LightTiles` call is one
    /// `LightingEngine.ProcessArea` step (`LightingEngine.cs:79-116`): the
    /// 4-state cycle wraps mod 4, the Scan state (2) advances the tile
    /// scanner's FastRandom seed (`_tileScanner.Update()` -> `NextSeed`,
    /// `:124`), the other states do not, and only Blur (3) reports the
    /// presenting step.
    #[test]
    fn a06_0020_one_light_tiles_call_is_one_process_area_step() {
        let mut light = LightMap::new();
        let mut seed = 12345u64;
        let seed_before = seed;
        // MinimapUpdate (0) -> ExportMetrics (1): no Blur, no seed draw.
        assert!(!light_tiles_step(&mut light, &mut seed));
        assert_eq!(light.engine_state, 1);
        assert_eq!(seed, seed_before);
        assert!(!light_tiles_step(&mut light, &mut seed));
        assert_eq!(light.engine_state, 2);
        assert_eq!(seed, seed_before);
        // Scan (2): `_tileScanner.Update()` consumes one NextSeed draw.
        assert!(!light_tiles_step(&mut light, &mut seed));
        assert_eq!(light.engine_state, 3);
        let mut expected = FastRandom::new(seed_before);
        expected.next_seed_in_place();
        assert_eq!(seed, expected.seed);
        // Blur (3): the presenting step, no extra seed draw, wraps to 0.
        assert!(light_tiles_step(&mut light, &mut seed));
        assert_eq!(light.engine_state, 0);
        assert_eq!(seed, expected.seed);
        // A second lap advances the scanner seed exactly once more.
        for _ in 0..4 {
            light_tiles_step(&mut light, &mut seed);
        }
        expected.next_seed_in_place();
        assert_eq!(light.engine_state, 0);
        assert_eq!(seed, expected.seed);
    }

    /// A06-0020 — the draw wires the cycle per `LightTiles` call: the
    /// lightning queue and the renderNow pair feed the modern engine only in
    /// Color mode (the legacy modes freeze `NewEngine`), any Blur step this
    /// frame presents the drawn map, and a renderNow frame still takes the
    /// `renderNow || renderCount == 1` water pass (`Main.cs:58892`).
    #[test]
    fn a06_0020_draw_cycle_is_color_only_and_per_call() {
        let src = include_str!("draw.rs").replace("\r\n", "\n");
        let gate = [
            "let modern_light = ",
            "*light_mode == tr_core::lighting::LightMode::Color;",
        ]
        .concat();
        let at = src.find(gate.as_str()).expect("modern-light gate");
        let body = &src[at..at + 2600];
        let drain = ["rain.", "take_lightning_light_steps();"].concat();
        assert!(body.contains(drain.as_str()), "lightning steps drained");
        let rn_gate = ["if render_now_frame ", "&& modern_light {"].concat();
        assert!(body.contains(rn_gate.as_str()), "renderNow pair is Color-only");
        let main_gate = ["if !is_front ", "&& modern_light {"].concat();
        assert!(
            body.contains(main_gate.as_str()),
            "the :63850 step is Color-only"
        );
        let calls = body.matches("light_tiles_step(light").count();
        assert_eq!(
            calls, 4,
            "lightning loop + renderNow pair + main step call light_tiles_step: {calls}"
        );
        let present = ["let light_present = !is_front ", "&& light_steps_blur;"].concat();
        assert!(
            body.contains(present.as_str()),
            "any Blur step this frame presents the drawn map"
        );
        let waters = [
            "|| render_now_frame",
            "\n                            || if *light_mode == tr_core::lighting::LightMode::Color {",
        ]
        .concat();
        assert!(
            src.contains(waters.as_str()),
            "renderNow takes the water pass (Main.cs:58892)"
        );
    }
}

#[cfg(test)]
mod a02_0021_tests {
    /// A02-0021 — the Cultist Tablet 437's constant light (`NPC.cs:37320-
    /// 37323`) has ONE owner: the sim's style-83 `out.light` feed
    /// (`world_sim/npcs.rs` -> `npc_lights_a::cultist_tablet_light`). The
    /// stale draw.rs `cs_id() == 437` arm is gone (it double-fed every live
    /// tablet and fired on the early-return ticks the C# tail skips).
    #[test]
    fn a02_0021_tablet_light_is_not_also_fed_from_draw() {
        let draw_src = include_str!("draw.rs");
        // Runtime-assembled needles: the test file itself is part of
        // `draw_src`, so plain literals would match this test's own source.
        let dup_gate = ["if n.kind.cs_id() == ", "437 {"].concat();
        assert!(
            !draw_src.contains(dup_gate.as_str()),
            "draw.rs must not duplicate the 437 style-83 light arm"
        );
        let rgb = ["[0.8, 0.75, ", "0.55]"].concat();
        assert!(
            !draw_src.contains(rgb.as_str()),
            "the tablet's (0.8, 0.75, 0.55) light is sim-fed only"
        );
        let sim = include_str!("../../world_sim/npcs.rs");
        assert!(
            sim.contains("out.light.take().is_some()")
                && sim.contains("npc_lights_a::cultist_tablet_light("),
            "the sim style-83 step is the single tablet-light emitter"
        );
    }
}

/// M289 (audit-07, fix6) — A07-0023 / A07-0024 / A07-0027 source pins.
#[cfg(test)]
mod a07_m289_tests {
    fn src() -> String {
        include_str!("draw.rs").replace("\r\n", "\n")
    }

    /// A07-0023 — `Main.cs:63852-63886` (`if (mapFullscreen) { ... return; }`)
    /// and `flag3` (`:63727`, `!mapFullscreen`): a fullscreen-map frame skips
    /// the world/entity/water/wire passes and the filter capture.
    #[test]
    fn a07_0023_fullscreen_map_skips_world_and_filter_passes() {
        let s = src();
        let gate = [
            "let fullscreen_map_frame = !is_front\n",
            "                        && front.is_none()\n",
            "                        && settings.map_enabled\n",
            "                        && map.as_ref().is_some_and(|m| m.open);",
        ]
        .concat();
        let gate_at = s.find(gate.as_str()).expect("fullscreen-map frame predicate");
        let reuse = [
            "let reuse_world = !is_front\n",
            "                        && !fullscreen_map_frame\n",
        ]
        .concat();
        let reuse_at = s
            .find(reuse.as_str())
            .expect("cached world range off on map frames");
        assert!(gate_at < reuse_at, "predicate precedes reuse_world");

        let world_gate = "if !is_front && !fullscreen_map_frame {";
        let world_gate_at = s.find(world_gate).expect("world block gated on map shut");
        let sky_phase = s.find("draw_phase(\"sky\");").expect("sky phase");
        let world_phase = s.find("draw_phase(\"world\");").expect("world phase");
        assert!(
            sky_phase < world_gate_at && world_gate_at < world_phase,
            "the sky stays, the world block is gated on the fullscreen map"
        );
        // The world block's else arm drops the cached world key for map frames
        // so the next normal frame rebuilds the world range.
        let else_at = s[world_gate_at..]
            .find("if fullscreen_map_frame {\n")
            .expect("map-frame else arm")
            + world_gate_at;
        let else_tail = &s[else_at..];
        assert!(
            else_tail.starts_with("if fullscreen_map_frame {\n")
                && else_tail
                    .find("*world_key = None;")
                    .is_some_and(|at| at < 100),
            "the next normal frame rebuilds the world range"
        );
        // flag3 / post-filters off on map frames.
        let post_gate =
            "} else if let Some(post) = post.as_mut().filter(|_| !fullscreen_map_frame) {";
        let post_at = s.find(post_gate).expect("filter capture gated on map shut");
        assert!(post_at > world_phase);
        assert_eq!(
            s.matches("if fullscreen_map_frame {\n").count(),
            1,
            "a single map-frame world_key drop"
        );
        // `Main.cs:63864` → `DrawFPS` (`:21912`): the map FPS readout sits
        // before the `if (!hideUI)` block (`:64039`) and checks only
        // `showFrameRate`, so F11 must not gate it.
        let fps_needle =
            ["let show_fps = self.show_frame_rate || ", "self.draw_diag > 0;"].concat();
        let first_fps = s.find(fps_needle.as_str()).expect("menu DrawFPS gate");
        let fps_at = s[first_fps + 1..]
            .find(fps_needle.as_str())
            .expect("map DrawFPS gate")
            + first_fps
            + 1;
        let fps_end = s[fps_at..]
            .find("draw_fps_text(")
            .expect("map FPS draw")
            + fps_at;
        let fps_gate = &s[fps_at..fps_end];
        assert!(
            !fps_gate.contains("hide_ui"),
            "the map FPS readout is not suppressed by the F11 hideUI toggle"
        );
    }

    /// A07-0024 — `Main.cs:63956-64005`: `Main.rand` draw-call order is
    /// `DrawProjectiles` → `DrawItems` (item sparkle `:39677`) → `DrawRain` →
    /// `DrawGore` → `DrawDust` → `DrawWaters` (retro liquid feed `:59372`...).
    #[test]
    fn a07_0024_sparkle_and_fg_liquid_feeds_run_at_their_dodraw_slots() {
        let s = src();
        // Runtime-assembled needles: the test module is part of `draw.rs`
        // (`include_str!`), so plain literals would match this test's source.
        let sparkle_needle = ["crate::main_dust::", "item_sparkle_feed("].concat();
        let liquid_needle = ["retro_liquid_dust_feed_", "styled("].concat();
        assert_eq!(
            s.matches(sparkle_needle.as_str()).count(),
            1,
            "one item sparkle feed site"
        );
        assert_eq!(
            s.matches(liquid_needle.as_str()).count(),
            2,
            "bg + fg liquid feeds only"
        );
        let projectiles = s
            .find("draw_phase(\"projectiles\");")
            .expect("projectiles phase");
        let sparkle = s
            .find(sparkle_needle.as_str())
            .expect("sparkle feed");
        let items = s.find("draw_phase(\"items\");").expect("items phase");
        let rain = s.find("draw_phase(\"rain\");").expect("rain phase");
        let dust = s.find("draw_phase(\"dust\");").expect("dust phase");
        let fg_feed = s
            .find("false, allow_effects, water_style_now, &*liquid_alpha, &mut drew_lava_fg,")
            .expect("fg liquid feed");
        let water_draw = s
            .find("crate::render::tiles::draw_foreground_water(")
            .expect("fg water draw");
        assert!(
            projectiles < sparkle && sparkle < items,
            "item sparkle runs after DrawProjectiles and before DrawItems"
        );
        assert!(items < rain && rain < dust, "items before rain/dust");
        assert!(
            dust < fg_feed && fg_feed < water_draw,
            "fg retro liquid feed runs after the dust loop, before DrawWaters"
        );
        let feed_block = &s[sparkle..items];
        assert!(
            feed_block.contains("self.rngs.global()")
                && feed_block.contains("!self.stepper.drawn_this_update"),
            "sparkle feed uses the bare Main.rand slot and !DrawnThisUpdate"
        );
        let fg_block = &s[fg_feed..water_draw];
        assert!(
            fg_block.contains("self.rngs.global()"),
            "fg liquid feed uses the bare Main.rand slot"
        );
    }

    /// A07-0027 — `PopupText.cs:966-969`: the popup Y mirrors when
    /// `Main.player[Main.myPlayer].gravDir == -1f`; the Env must receive the
    /// local player's live `grav_dir`, not a hard-coded 1.0.
    #[test]
    fn a07_0027_popup_text_uses_the_local_player_grav_dir() {
        let s = src();
        let env_at = s.find("crate::popup_text::Env {").expect("popup Env");
        let env_end = s[env_at..]
            .find("                            },")
            .expect("popup Env close")
            + env_at;
        let env = &s[env_at..env_end];
        assert!(
            env.contains("grav_dir: player.as_ref().map_or(1.0, |p| p.grav_dir),"),
            "popup text reads the local player's grav_dir"
        );
        assert!(
            !env.contains("grav_dir: 1.0"),
            "the hard-coded grav_dir 1.0 is gone"
        );
        // Same source as the combat text (`Main.cs:64096`).
        let combat = s
            .find("player.as_ref().map_or(1.0, |p| p.grav_dir),")
            .expect("combat text grav_dir");
        assert!(combat < env_at, "combat text precedes the popup text");
    }
}

#[cfg(test)]
mod a07_m288_tests {
    use super::*;

    /// A07-0018 — `WorldGen.cs:11141-11149`, `:11123-11129`,
    /// `Main.cs:20110-20135`, `:20207-20242`: `Main.UpdateMenu` reads the
    /// `WorldGen` seed statics, which the running generation job owns while
    /// the loading screen is up; the port's sentinel menu world keeps default
    /// seeds, so the loading screen's flags must come from `FrontScreen::
    /// WorldLoad` + `world_gen_job`.
    #[test]
    fn a07_0018_menu_load_reads_running_generation_seed_flags() {
        use crate::ui::world_load::WorldLoadFlags;
        use tr_core::seeds::SeedFlags;

        let load = WorldLoadFlags {
            drunk_world_gen: true,
            ..Default::default()
        };
        let job = SeedFlags::from(SeedFlags::DRUNK | SeedFlags::REMIX);
        let flags = menu_worldgen_seed_flags(Some(&load), Some(job));
        assert!(flags.contains(SeedFlags::DRUNK) && flags.contains(SeedFlags::REMIX));
        assert_eq!(menu_worldgen_seed_flags(None, Some(job)), SeedFlags::default());
        let only_load = menu_worldgen_seed_flags(Some(&load), None);
        assert!(only_load.contains(SeedFlags::DRUNK));
        assert!(!only_load.contains(SeedFlags::REMIX));
        let only_job = menu_worldgen_seed_flags(
            Some(&WorldLoadFlags::default()),
            Some(SeedFlags::from(SeedFlags::DONT_STARVE)),
        );
        assert!(only_job.contains(SeedFlags::DONT_STARVE));

        // The closing clock: the sentinel world has no seeds; the job's DRUNK
        // flag runs the backwards crawl (`time -= 1000` by day, then `-= 6`,
        // `Main.cs:20207-20242`).
        let mut world = tr_core::World::new(String::new(), 4200, 1200);
        let mut cycle = MenuCycle::default();
        cycle.started = true;
        world.day_time = true;
        world.time = 20000.0;
        let mut rng = tr_core::UnifiedRandom::new(1);
        let seeds = world.seeds | SeedFlags::from(SeedFlags::DRUNK);
        menu_clock_tick_with_seeds(&mut world, &mut cycle, &mut rng, seeds);
        assert!(
            (world.time - 18994.0).abs() < 1e-9,
            "drunk day clock walks back 1000 + 6, got {}",
            world.time
        );
        // REMIX replaces the drunk crawl with the fast forward clock.
        world.time = 20000.0;
        let remix_seeds = seeds | SeedFlags::from(SeedFlags::REMIX);
        menu_clock_tick_with_seeds(&mut world, &mut cycle, &mut rng, remix_seeds);
        assert!(world.time > 20000.0, "remix keeps the forward title clock");

        // Wiring: menu_background_update derives the effective seed word from
        // the loading screen's generation flags before reading drunk/remix and
        // passes it to the clock.
        let src = include_str!("draw.rs").replace("\r\n", "\n");
        let start = src
            .find("fn menu_background_update(&mut self")
            .expect("menu_background_update");
        let end = start
            + src[start..]
                .find("fn bounce_oscillator(")
                .expect("end of menu_background_update");
        let body = &src[start..end];
        let derive = ["let seeds = self.world.seeds | ", "gen_flags;"].concat();
        let drunk = ["let drunk = seeds.contains(", "tr_core::seeds::SeedFlags::DRUNK);"].concat();
        let clock = [
            "menu_clock_tick_with_seeds(world, &mut cycle, ",
            "rngs.global(), seeds)",
        ]
        .concat();
        let derive_at = body.find(derive.as_str()).expect("effective seed word");
        let drunk_at = body.find(drunk.as_str()).expect("drunk from effective seeds");
        assert!(derive_at < drunk_at);
        assert!(body.contains(clock.as_str()), "clock reads effective seeds");
        assert!(
            !body.contains(["let drunk = self.world.seeds", ".contains("].concat().as_str()),
            "the sentinel-world drunk read is gone"
        );
    }

    /// A07-0019 — `Main.cs:63543-63545`, `:63822-63850`, `:64999-65034`:
    /// `gameMenu` returns before the waterfall walk, before `LightTiles` and
    /// before `DoDraw_Waterfalls`; `onlyDrawFancyUI` and `mapFullscreen` also
    /// skip the waterfall draw. The port's waterfall block and legacy
    /// `ProcessArea` must carry those gates.
    #[test]
    fn a07_0019_waterfall_and_legacy_draw_are_world_only() {
        let src = include_str!("draw.rs").replace("\r\n", "\n");
        let wf_gate = ["if !is_front && !fancy_ui_open && ", "!fullscreen_map_open {"].concat();
        let wf = src
            .find("waterfall.draw_with_rng(")
            .expect("waterfall walk");
        let gate_at = src[..wf]
            .rfind(wf_gate.as_str())
            .expect("waterfall walk sits under the world/fancy/map gate");
        assert_eq!(
            src.matches(wf_gate.as_str()).count(),
            1,
            "the waterfall world gate is unique"
        );
        assert!(
            wf - gate_at < 4000,
            "the waterfall walk is inside the gated block"
        );

        let legacy_gate = ["if legacy_active && !is_front && ", "!fancy_ui_open {"].concat();
        let legacy = src.find("engine.process_area(").expect("legacy ProcessArea");
        let lg = src[..legacy]
            .rfind(legacy_gate.as_str())
            .expect("legacy ProcessArea sits under the world/fancy gate");
        assert!(legacy - lg < 9000, "the legacy block is inside the gate");
        let old_legacy = ["if legacy_active {", "\n                        scratch.all_lights.clear();"].concat();
        assert!(
            !src.contains(old_legacy.as_str()),
            "the ungated legacy block is gone"
        );
        // Entities still swap only on the gated modern/legacy world frames.
        let swap = ["self.entity_lights.", "end_frame()"].concat();
        assert_eq!(src.matches(swap.as_str()).count(), 1);
    }

    /// A07-0020 — `LightingEngine.cs:211-237`: a paused frame keeps the
    /// previous waterfall `AddLight` rows (`_oldPerFrameLights` arm) instead of
    /// publishing the empty pause-gated list (`c1585`).
    #[test]
    fn a07_0020_paused_frame_keeps_previous_waterfall_lights() {
        let src = include_str!("draw.rs").replace("\r\n", "\n");
        let publish = ["scratch.waterfall_lights = ", "waterfall_lights_next;"].concat();
        let at = src.find(publish.as_str()).expect("waterfall lights publish");
        let before = &src[..at];
        let gate = before
            .rfind("if !self.game_paused {")
            .expect("paused frame must skip the publish");
        assert!(
            before[gate..].trim_end().ends_with("if !self.game_paused {"),
            "the publish is the direct body of the !game_paused gate"
        );
    }

    /// A07-0021 — `LightingEngine.cs:131-136`, `:211-238`: the entity light
    /// swap is `ApplyPerFrameLights`'s tail inside `ProcessBlur` (state 3), so
    /// frames 0..2 only accumulate `current` and Blur applies every source
    /// since the previous Blur.
    #[test]
    fn a07_0021_entity_lights_swap_on_blur_only() {
        use tr_core::lighting::LightMap;

        let mut light = LightMap::new(); // MinimapUpdate (0)
        let mut seed = 42u64;
        let mut lights = crate::entity_lights::EntityLights::default();
        for i in 0..3u32 {
            lights.set_frame(false, i + 1, false);
            lights.add(10 + i as i32, 20, [1.0, 0.0, 0.0]);
            assert!(
                !light_tiles_step(&mut light, &mut seed),
                "frames 0..2 are not Blur"
            );
            assert!(
                lights.visible().is_empty(),
                "no swap before Blur: sources only accumulate"
            );
        }
        lights.set_frame(false, 4, false);
        lights.add(13, 20, [1.0, 0.0, 0.0]);
        assert!(light_tiles_step(&mut light, &mut seed), "the 4th call is Blur");
        lights.end_frame();
        assert_eq!(
            lights.visible().len(),
            4,
            "Blur applies all sources since the previous Blur"
        );
        assert_eq!(light.engine_state, 0);
        // The next three frames accumulate without publishing: visible() stays
        // the presented batch until the next Blur.
        for i in 0..3u32 {
            lights.set_frame(false, 5 + i, false);
            lights.add(20 + i as i32, 20, [0.5, 0.0, 0.0]);
            assert!(!light_tiles_step(&mut light, &mut seed));
            assert_eq!(lights.visible().len(), 4);
        }
        lights.set_frame(false, 8, false);
        lights.add(23, 20, [0.5, 0.0, 0.0]);
        assert!(light_tiles_step(&mut light, &mut seed));
        lights.end_frame();
        assert_eq!(lights.visible().len(), 4);
        assert_eq!(
            lights.visible()[0].x,
            20,
            "the second Blur presents the new batch"
        );

        // Wiring: the swap site is the Blur/legacy world gate, not the
        // waterfall block.
        let src = include_str!("draw.rs").replace("\r\n", "\n");
        let gate = ["if (legacy_active && !is_front && !fancy_ui_open) ", "|| light_present {"].concat();
        assert!(src.contains(gate.as_str()), "swap gated on Blur/legacy world");
        let swap = ["self.entity_lights.", "end_frame()"].concat();
        assert_eq!(src.matches(swap.as_str()).count(), 1, "one swap site");
    }

    /// A07-0022 — `Main.cs:63543-63558`: `renderNow` runs two extra
    /// `LightTiles` passes (`renderCount = 99`) and is consumed only inside
    /// `!gameMenu && !onlyDrawFancyUI`; the legacy engine takes full
    /// `PreRenderPhase` passes for the pinned count
    /// (`LegacyLighting.cs:327-367`).
    #[test]
    fn a07_0022_render_now_world_gate_and_legacy_relight() {
        use tr_core::lighting::legacy::{LegacyInputs, LegacyLighting};
        use tr_core::lighting::LightMode;

        let mut w = tr_core::World::new("legacy".into(), 96, 96);
        w.world_surface = 70.0;
        let params = tr_core::lighting::LightParams::default();
        let inputs = LegacyInputs::default();
        let pos = [48.0 * 16.0 - 160.0, 48.0 * 16.0 - 120.0];
        let size = [320.0, 240.0];
        let mut engine = LegacyLighting::new(LightMode::Retro);
        engine.set_mode(LightMode::Retro);
        assert_eq!(engine.render_count(), 0);
        engine.set_render_count(99);
        assert_eq!(engine.render_count(), 99);
        // `renderCount = 99; LightTiles();` → count++ 100 > RenderPhases →
        // PreRenderPhase resets the count to 0 (`LegacyLighting.cs:327,364,847`).
        engine.process_area(&w, pos, size, &params, &inputs, &[], None);
        assert_eq!(
            engine.render_count(),
            0,
            "pinned 99 takes the full PreRenderPhase"
        );
        // The second extra pass is a plain DoColors/shift frame (count 1);
        // the regular `:63850` pass is pinned again before it.
        engine.process_area(&w, pos, size, &params, &inputs, &[], None);
        assert_eq!(engine.render_count(), 1);

        let src = include_str!("draw.rs").replace("\r\n", "\n");
        let gate = ["let render_now_frame = !is_front && ", "!fancy_ui_open && *render_now;"].concat();
        assert!(src.contains(gate.as_str()), "renderNow gate matches C#");
        let reset = ["*render_now = ", "false;"].concat();
        let reset_at = src.find(reset.as_str()).expect("render_now reset");
        let reset_gate = src[..reset_at]
            .rfind("if render_now_frame {")
            .expect("reset sits under render_now_frame");
        assert!(
            src[reset_gate..reset_at]
                .trim_end()
                .ends_with("if render_now_frame {"),
            "front screens keep the renderNow flag until the world draw"
        );
        let old = ["if *render_now {", "\n                        *render_now = false;"].concat();
        assert!(
            !src.contains(old.as_str()),
            "the unconditional renderNow reset is gone"
        );
        let code = &src[..src.find("#[cfg(test)]").expect("test modules")];
        let pin = ["engine.set_render_count(", "99);"].concat();
        assert_eq!(
            code.matches(pin.as_str()).count(),
            2,
            "legacy renderNow pins renderCount twice (before the extra pair and before :63850)"
        );
    }
}

#[cfg(test)]
mod a07_m292_draw_tests {
    /// A07-0148 — `Main.cs:49601-49646`, `:49738`, `:53259-53268`: `DrawMenu`
    /// reads the generation-only `WorldGen.remixWorldGen` / `drunkWorldGen` /
    /// `notTheBees` (cleared in `WorldGen.cs:11123-11130`), so the menu
    /// hand-off feeds `false` instead of the persisted world seed flags.
    #[test]
    fn a07_0148_menu_logo_flags_are_generation_only_false() {
        let src = include_str!("draw.rs").replace("\r\n", "\n");
        let code = &src[..src.find("#[cfg(test)]").expect("test modules")];
        let at = code
            .find("m.backdrop_r = tile_bytes[0];")
            .expect("the menu hand-off block");
        let close = "\n                    }";
        let end = at + code[at..].find(close).expect("end of the menu hand-off block");
        let block = &code[at..end];
        for (field, seed) in [
            ("m.remix_world", "REMIX"),
            ("m.drunk_world", "DRUNK"),
            ("m.not_the_bees", "NOT_THE_BEES"),
        ] {
            let false_arm = [field, " = false;"].concat();
            assert!(
                block.contains(false_arm.as_str()),
                "{field} must be the generation-only false (WorldGen.{seed} is cleared after GenerateWorld)"
            );
        }
        assert!(
            !block.contains("world.seeds"),
            "the persisted seed flags must not feed DrawMenu's generation-only flags"
        );
    }

    /// A07-0149 — `Main.cs:59084`: the tile pass draws liquids with the LIVE
    /// `CalculateWaterStyle()` (`render/tiles.rs::draw_tiles`), so
    /// `LightParams.water_style` (and the G6 key through `params.identity()`)
    /// must carry that same live style, not the stored `Main.waterStyle` that
    /// only advances on `DrawWaters` phases.
    #[test]
    fn a07_0149_light_params_water_style_is_the_live_tile_pass_style() {
        let src = include_str!("draw.rs").replace("\r\n", "\n");
        let code = &src[..src.find("#[cfg(test)]").expect("test modules")];
        let at = code
            .find("let params = LightParams {")
            .expect("the LightParams build");
        let end = at
            + code[at..]
                .find("self.capture_light_params = Some(params);")
                .expect("the LightParams build tail");
        let block = &code[at..end];
        let live = ["water_style: ", "water_style_now as u8,"].concat();
        let stored = ["water_style: ", "prev_water_style as u8,"].concat();
        assert!(
            block.contains(live.as_str()),
            "LightParams.water_style carries the live tile-pass style"
        );
        assert!(
            !block.contains(stored.as_str()),
            "the stored DrawWaters-phase style must not key the world range"
        );
        // The stored `Main.waterStyle` write itself stays (TeleportEffect/dust
        // consumers read it) and the legacy engine keeps its stored input.
        let stored_write = ["*water_style = ", "water_style_now as i32;"].concat();
        assert!(code.contains(stored_write.as_str()), "the DrawWaters write stays");
    }

    /// A07-0150 / AUDIT-5 C0001 — `Main.cs:3033` (`WindForVisuals =>
    /// windSpeedCurrent`) made the sway read the per-draw wind speed; keying it
    /// in the G6 `anim` slot forced a world-range rebuild on every windy draw.
    /// The world range now samples wind state on the C# `renderCount == 3`
    /// refresh phase (`Main.cs:58902-58907`), so the key carries no wind clock.
    #[test]
    fn a07_0150_wind_clock_is_sampled_on_the_render_phase_not_keyed() {
        let src = include_str!("draw.rs").replace("\r\n", "\n");
        let code = &src[..src.find("#[cfg(test)]").expect("test modules")];
        let at = code
            .find("anim: if style.perturb > 0.0 || legacy_active {")
            .expect("the WorldFrameKey anim slot");
        let end = at + code[at..].find("player_key: {").expect("the anim slot tail");
        let anim = &code[at..end];
        assert!(
            !anim.contains("wind."),
            "the per-draw wind clock must not ride the G6 anim slot"
        );
        assert!(
            anim.contains("anim_time.to_bits()"),
            "the legacy per-draw rebuild arm stays"
        );
    }

    /// A07-0151 / AUDIT-5 C0001 — `TileDrawing.cs:9746-9757`: `masterColor` is
    /// a per-tick pulse; keying it (and `LightParams::identity()`'s
    /// `mouse_text_color`/`disco`/etc.) made the G6 range impossible to hit.
    /// `world_key_light_params` keeps only the structural light inputs.
    #[test]
    fn a07_0151_per_draw_master_color_is_not_keyed() {
        use super::world_key_light_params;
        use tr_core::lighting::LightParams;
        let base = LightParams::default();
        let k0 = world_key_light_params(&base);
        let mut p = base;
        p.master_color = 0.0;
        assert_eq!(
            k0,
            world_key_light_params(&p),
            "master pulse must not invalidate G6"
        );
        let mut p = base;
        p.mouse_text_color = 190;
        p.disco = [1, 2, 3];
        p.global_time = 9.0;
        p.time_for_visuals = 1234.0;
        assert_eq!(
            k0,
            world_key_light_params(&p),
            "per-draw clocks must not invalidate G6"
        );
        let mut p = base;
        p.draw_invisible_walls = !base.draw_invisible_walls;
        assert_ne!(
            k0,
            world_key_light_params(&p),
            "structural light inputs still key"
        );
        let src = include_str!("draw.rs").replace("\r\n", "\n");
        let code = &src[..src.find("#[cfg(test)]").expect("test modules")];
        assert!(
            code.contains("light_params: world_key_light_params(&params),"),
            "the G6 key uses the structural identity"
        );
        assert!(
            !code.contains("light_params: params.identity(),"),
            "the full per-draw identity is gone from the key"
        );
    }

    /// A07-0205 / AUDIT-5 C0001 — `DebugOptions.hideWater` gates the liquid
    /// passes inside the tile target; the tile target now refreshes on the C#
    /// `renderCount == 3` phase, so the toggle is sampled there instead of
    /// riding the per-frame key. The consumers stay gated on the flag.
    #[test]
    fn a07_0205_hide_water_is_sampled_on_the_render_phase_not_keyed() {
        let src = include_str!("draw.rs").replace("\r\n", "\n");
        let code = &src[..src.find("#[cfg(test)]").expect("test modules")];
        let at = code
            .find("let key = WorldFrameKey {")
            .expect("the WorldFrameKey literal");
        let end = at + code[at..].find("\n                    };").expect("key end");
        assert!(
            !code[at..end].contains("hide_water()"),
            "the anim slot must not carry the per-frame hideWater toggle"
        );
        let liquids = include_str!("../../render/liquids.rs").replace("\r\n", "\n");
        assert!(liquids.contains("if crate::debug_options::hide_water() {"));
        assert!(liquids.contains(
            "crate::env::no_liqbehind() || crate::debug_options::hide_water()"
        ));
    }
}

#[cfg(test)]
mod a07_m295_tests {
    use super::{draw_cam_for, overlay_grav_cam};
    use glam::Vec2;

    /// A07-0162 — `Main.cs:64096-64100`, `Main.cs:22342-22346`: the
    /// `gravDir == -1` Y mirror is computed in the real world-zoom frame; the
    /// UI-overlay compensation (`overlay_cam`, `overlay_zoom`) must not change
    /// the final pixel. The callee mirror formulas (`combat_text::screen_base_y`,
    /// `popup_text::screen_origin`, `entities::health_bar_screen_y` and the
    /// remote-bar `screen.y - sy_raw`) all produce the same real mirror once
    /// the overlay camera goes through `overlay_grav_cam`.
    #[test]
    fn a07_0162_grav_mirror_uses_real_world_zoom_under_ui_overlay() {
        let screen = Vec2::new(1600.0, 900.0);
        let cam_center = Vec2::new(3200.5, 1700.25);
        for &world_zoom in &[1.0f32, 1.5, 0.8, 2.0] {
            for &ui_scale in &[1.0f32, 1.1, 1.464_843_8, 2.0] {
                let draw_cam = draw_cam_for(cam_center, screen, world_zoom);
                let overlay_zoom = world_zoom / ui_scale;
                let overlay_cam =
                    draw_cam + screen * ((ui_scale - 1.0) / (2.0 * world_zoom));
                let fixed =
                    overlay_grav_cam(overlay_cam, screen.y, world_zoom, overlay_zoom);
                let mirror = |cam_y: f32, zoom: f32, wy: f32| {
                    let raw = wy - cam_y;
                    let half = screen.y * 0.5 / zoom;
                    let trans = (screen.y * 0.5 - half).round_ties_even();
                    (screen.y - raw - 2.0 * trans - half) * zoom
                };
                let remote = |cam_y: f32, zoom: f32, wy: f32| {
                    // A07-0162: the remote bar now uses the same pre-zoom
                    // mirror as `health_bar_screen_y` (`DrawHealthBar`).
                    let raw_y = wy - cam_y;
                    let half_zoom_y = screen.y * 0.5 / zoom;
                    let translation_y = (screen.y * 0.5 - half_zoom_y).round_ties_even();
                    (screen.y - raw_y - 2.0 * translation_y - half_zoom_y) * zoom
                };
                for &dy in &[-137.0f32, 0.0, 400.0] {
                    let wy = draw_cam.y + dy;
                    let real = mirror(draw_cam.y, world_zoom, wy);
                    let got = mirror(fixed.y, overlay_zoom, wy) * ui_scale;
                    assert!(
                        (got - real).abs() < 0.05,
                        "world_zoom={world_zoom} ui_scale={ui_scale} wy={wy}: got {got}, want {real}"
                    );
                    let got_remote = remote(fixed.y, overlay_zoom, wy) * ui_scale;
                    assert!(
                        (got_remote - real).abs() < 0.05,
                        "remote bar world_zoom={world_zoom} ui_scale={ui_scale}: got {got_remote}, want {real}"
                    );
                    // The plain overlay camera (no grav compensation) is the bug.
                    if ui_scale != 1.0 {
                        let bug = mirror(overlay_cam.y, overlay_zoom, wy) * ui_scale;
                        assert!((bug - real).abs() > 1.0, "the old pair was wrong");
                    }
                }
            }
        }
    }

    /// A07-0163 — `BigProgressBarSystem.cs:82-92`: the boss latch stores the
    /// bar class + spawn params (`BossBarLatch`) and re-validates through
    /// `bar_for_latch` (TryFindingAnother*Piece on a vanished aimed NPC).
    /// Landed by A08-0088/A08-0089; this pins the draw.rs wiring.
    #[test]
    fn a07_0163_boss_latch_revalidates_through_bar_for_latch() {
        let src = include_str!("draw.rs").replace("\r\n", "\n");
        let code = &src[..src.find("#[cfg(test)]").expect("test modules")];
        assert!(code.contains("ui::bars::bar_for_latch("));
        assert!(code.contains("ui::bars::select_boss_latch("));
        assert!(code.contains("tracked_boss.set(next_track);"));
        let app = include_str!("../mod.rs");
        let cell = ["std::cell::Cell<Option<crate::ui::bars::", "BossBarLatch>>"].concat();
        assert!(app.contains(cell.as_str()), "latch type in App");
    }

    /// A07-0165 — `Main.cs:57578-57580`, `:46103`, `:46185-46198`: the style-2
    /// map hover label is held in `overlay_hover_text` and painted in the
    /// pending-mouse-text tail after the HUD layers, with the layer-36 cursor
    /// re-drawn after the text.
    #[test]
    fn a07_0165_style2_hover_text_defers_to_the_pending_tail() {
        let src = include_str!("draw.rs").replace("\r\n", "\n");
        let code = &src[..src.find("#[cfg(test)]").expect("test modules")];
        assert!(code.contains("let mut overlay_hover_text: Option<String> = None;"));
        let assign = code
            .find("overlay_hover_text = ov_text;")
            .expect("style-2 label is held");
        let hud = code.find("ui::draw_hud(").expect("the HUD call");
        assert!(assign < hud);
        assert!(
            !code[assign..hud].contains("crate::ui::tooltip::draw_mouse_text("),
            "no inline label draw between the overlay and the HUD"
        );
        let deferred = code[assign..]
            .find("if let Some(t) = overlay_hover_text.as_deref()")
            .map(|i| i + assign)
            .expect("the deferred pending-text tail");
        let draw = code[deferred..]
            .find("crate::ui::tooltip::draw_mouse_text(")
            .map(|i| i + deferred)
            .expect("deferred text draw");
        let cursor = code[draw..]
            .find("ui::cursor::draw_thick_cursor(")
            .map(|i| i + draw)
            .expect("cursor pass after the text");
        assert!(hud < deferred && deferred < draw && draw < cursor);
        // The fancy tail (fancy_mouse_text) precedes the pending tail.
        let fancy = code.find("let mut fancy_mouse_text").expect("fancy tail");
        assert!(fancy < deferred, "pending tail runs after the fancy tail");
        assert!(
            code[deferred..draw].contains("!fullscreen_map && !self.hide_ui"),
            "DrawPendingMouseText's !hideUI / !mapFullscreen gates"
        );
    }

    /// A07-0166 — `Main.cs:45940-45942`, `:47418-47427`: layer 10 (Capture
    /// Manager) runs before layer 12 (Fancy UI / keyboard) and returns false
    /// when capture is active: its gate uses layer 9's `in_world_keyboard`
    /// (not `keyboard_keeps_layers`), and the front keyboard layer is not drawn
    /// while the capture interface is active.
    #[test]
    fn a07_0166_capture_layer_precedes_the_in_world_keyboard_layer() {
        let src = include_str!("draw.rs").replace("\r\n", "\n");
        let code = &src[..src.find("#[cfg(test)]").expect("test modules")];
        let def = code
            .find("let capture_layer_active = menu.is_none()")
            .expect("layer-10 gate");
        let def_end = def + code[def..].find(';').expect("gate end");
        let gate = &code[def..def_end];
        assert!(gate.contains("(front.is_none() || in_world_keyboard)"));
        assert!(gate.contains("self.capture.interface.active"));
        assert!(!gate.contains("keyboard_keeps_layers"));
        let front_gate = code
            .find("if let Some(front) = front.as_mut().filter(|_| !capture_layer_active) {")
            .expect("front layer skipped under active capture");
        let capture = code[def..]
            .find("if capture_layer_active\n")
            .map(|i| i + def)
            .expect("layer-10 block uses the shared gate");
        assert!(def < front_gate && front_gate < capture);
        let old = [
            "&& (front.is_none() || keyboard_keeps_layers)",
            "&& !crate::env::no_hud()",
            "&& !fullscreen_map",
            "&& !self.hide_ui",
            "&& self.capture.interface.active",
        ]
        .join("\n                        ");
        assert!(
            !code.contains(old.as_str()),
            "layer 10 is no longer tied to layer 12's keyboard_keeps_layers"
        );
    }
}

#[cfg(test)]
mod a07_m294_tests {
    use super::noir_opacity_key;

    fn draw_code() -> String {
        let src = include_str!("draw.rs").replace("\r\n", "\n");
        let end = src.find("#[cfg(test)]").expect("test modules");
        src[..end].to_string()
    }

    fn tiles_code() -> String {
        let src = include_str!("../../render/tiles.rs").replace("\r\n", "\n");
        let end = src.find("\n#[cfg(test)]\nmod tests {").unwrap_or(src.len());
        src[..end].to_string()
    }

    /// A07-0157 / AUDIT-5 C0001/C0014 — `TileDrawing.cs:1297-1303`: the 725
    /// Noir monolith overlay inside the tile target tints by
    /// `Filters.Scene["Noir"].Opacity`. Keying it with a per-frame viewport
    /// scan made G6 impossible to hit while the filter faded; the tile target
    /// now refreshes on the C# `renderCount == 3` phase (`Main.cs:58902-58907`),
    /// which samples the live opacity without a key scan.
    #[test]
    fn a07_0157_noir_opacity_is_sampled_on_the_render_phase_not_keyed() {
        assert_eq!(noir_opacity_key(false, 0.75), 0, "no lit 725 → no key bits");
        assert_eq!(noir_opacity_key(true, 0.0), 0.0f32.to_bits());
        assert_ne!(
            noir_opacity_key(true, 0.5),
            noir_opacity_key(true, 1.0),
            "the fade value must change the key"
        );
        let code = draw_code();
        assert!(
            !code.contains("let noir = noir_opacity_key("),
            "the per-frame noir key scan is gone"
        );
        assert!(
            code.contains("noir_opacity: filter_driver"),
            "the tile pass keeps receiving the live filter opacity"
        );
        assert!(code.contains(".state_opacity(tr_core::scene::FilterId::Noir),"));
        assert!(!code.contains("^ noir"), "the opacity no longer rides the anim slot");
        let tiles = tiles_code();
        assert!(
            tiles.contains("noir_opacity,"),
            "the tile pass consumes the same opacity value"
        );
    }

    /// A07-0158 — `LegacyPlayerRenderer.cs:274-283` + `Main.cs:63961`: the
    /// hardcore ghost draws in the LocalPlayer slot of
    /// `DrawPlayers_AfterProjectiles` (after the projectiles, before the
    /// over-player NPCs), not in the post-tile slot.
    #[test]
    fn a07_0158_hardcore_ghost_draws_in_the_post_projectile_player_pass() {
        let draw = draw_code();
        assert!(
            !draw.contains("crate::render::entities::draw_ghost("),
            "the post-tile ghost call is gone from draw.rs"
        );
        let call = draw
            .find("crate::render::tiles::draw_post_projectile_players_and_npcs(")
            .expect("post-projectile player pass call");
        let call_end = call + draw[call..].find(");").expect("call end") + 2;
        let call_block = &draw[call..call_end];
        assert!(
            call_block.contains(".or_else(|| player.as_ref().filter(|p| p.ghost))")
                || call_block.contains("player.as_ref().filter(|p| p.ghost)"),
            "the ghost feeds the post-projectile player pass"
        );
        let tiles = tiles_code();
        let fn_at = tiles
            .find("pub(crate) fn draw_post_projectile_players_and_npcs(")
            .expect("player pass fn");
        let body = &tiles[fn_at..];
        let body = &body[..body.find("pub(crate) fn draw_foreground_water").expect("fn end")];
        let ghost_at = body
            .find("crate::render::entities::draw_ghost(")
            .expect("ghost drawn by the player pass");
        let ghost_arm = body[..ghost_at]
            .rfind("if p.ghost {")
            .expect("ghost arm");
        let remote_loop = body.find("for rp in remote {").expect("peer loop");
        let over_players = body[..body
            .find("NpcDrawPass::OverPlayers")
            .expect("over-player NPCs")]
            .rfind("draw_npcs(")
            .expect("over-player NPC call");
        assert!(
            remote_loop < ghost_arm && ghost_arm < ghost_at && ghost_at < over_players,
            "ghost draws after the peers and before the over-player NPCs"
        );
    }

    /// A07-0159 — `WorldGen.cs:66797-66805`: the smart-cursor tile outline's
    /// WeatherCtx carries the real `Main.remixWorld` seed bit like the fused
    /// tile pass.
    #[test]
    fn a07_0159_outline_weather_ctx_uses_remix_seed() {
        let code = draw_code();
        let at = code
            .find("let outline_wx = tr_core::growth::WeatherCtx {")
            .expect("outline WeatherCtx");
        let block = &code[at..at + code[at..].find("};").expect("block end")];
        assert!(
            block.contains("remix_world: world.seeds.contains(tr_core::seeds::SeedFlags::REMIX),"),
            "outline WeatherCtx uses the remix seed"
        );
        assert!(!block.contains("remix_world: false"), "no hard-coded false");
    }

    /// A07-0160 — `Main.cs:28618-28769`: a remote-owned projectile's string
    /// anchor reads the peer player state (MountedCenter/GetArmPosition, mount
    /// nudge, stringColor), not the hitbox centre with colour 0.
    #[test]
    fn a07_0160_remote_projectile_string_anchor_uses_owner_state() {
        let code = draw_code();
        assert!(
            !code.contains("rp.y + rp.off_y + crate::player::HEIGHT * 0.5"),
            "the hitbox-centre fallback is gone"
        );
        assert!(code.contains("remote_proj_owner_string_anchor(rp, p.kind, world)"));
        assert!(code.contains("crate::projectile::proj_data(p.kind)"));
        let remote_at = code
            .find("pub(crate) fn remote_proj_owner_string_anchor(")
            .expect("remote helper");
        let helper_end = code
            .find("pub(crate) fn is_moon_lord_kind(")
            .expect("helper end");
        let helper = &code[remote_at..helper_end];
        assert!(helper.contains("crate::render::tiles::remote_draw_player(rp, world)"));
        assert!(helper.contains("pl.set_mount(rp.mount_type as i32, false)"));
        assert!(helper.contains("pl.item_animation_active = rp.item_animation > 0;"));
        assert!(helper.contains("proj_owner_string_anchor(&pl, proj_kind)"));
        let local_at = code
            .find("pub(crate) fn proj_owner_string_anchor(")
            .expect("shared anchor helper");
        let local = &code[local_at..remote_at];
        for needle in [
            "crate::projectile_ai_kites::get_arm_position(",
            "crate::projectile::Projectile::yoyo_hand_anchor(pl)",
            "pl.mounted_center()",
            "crate::projectile::Projectile::player_string_color(pl)",
        ] {
            assert!(local.contains(needle), "anchor helper keeps {needle}");
        }
    }

    /// A07-0161 — `Main.cs:64039`/`:64124-64137`: the BlackFadeIn overlay
    /// draws (and decrements) inside `!hideUI`, after the combat/popup text
    /// and the FPS/stepper HUD, just before the interface pass.
    #[test]
    fn a07_0161_black_fade_is_hide_ui_gated_and_after_text_and_hud() {
        let code = draw_code();
        let calls: Vec<usize> = code.match_indices("draw_black_fade(").map(|(i, _)| i).collect();
        assert_eq!(calls.len(), 1, "one BlackFadeIn call site");
        let fade = calls[0];
        let gate = code[..fade]
            .rfind("if !self.hide_ui {")
            .expect("hide_ui gate");
        let fade_line = code[..fade].rfind('\n').expect("fade line start") + 1;
        let between = &code[gate + "if !self.hide_ui {".len()..fade_line];
        assert!(
            between
                .lines()
                .all(|l| {
                    let t = l.trim();
                    t.is_empty() || t.starts_with("//")
                }),
            "the fade call sits inside an explicit !self.hide_ui block"
        );
        let before = [
            "draw_phase(\"combat_text\")",
            "crate::combat_text::draw(",
            "crate::popup_text::draw(",
            "draw_fps_text(",
            "self.stepper.hud_text(",
        ];
        for needle in before {
            let at = code.find(needle).unwrap_or_else(|| panic!("{needle} present"));
            assert!(at < fade, "BlackFadeIn draws after {needle}");
        }
        let hud = code.find("ui::draw_hud(").expect("interface pass");
        assert!(fade < hud, "BlackFadeIn draws before the interface pass");
        let obsolete = code.find("draw_white(renderer, screen, scene_state);").expect("draw white");
        assert!(
            fade > obsolete + 500,
            "the world-pass BlackFadeIn site is gone"
        );
    }
}

/// M296 (audit-07, fix6) — A07-0167..A07-0171 source pins.
#[cfg(test)]
mod a07_m296_tests {
    fn draw_code() -> String {
        let src = include_str!("draw.rs").replace("\r\n", "\n");
        let end = src.find("#[cfg(test)]").expect("test modules");
        src[..end].to_string()
    }

    fn ui_code() -> String {
        let src = include_str!("../../ui/mod.rs").replace("\r\n", "\n");
        // ui/mod.rs has an early inline `#[cfg(test)] mod chat_portrait_tests;`
        // declaration; the production code ends at the trailing `mod tests`.
        let end = src
            .find("\n#[cfg(test)]\nmod tests {")
            .expect("ui tests module");
        src[..end].to_string()
    }

    /// UTF-8-safe slice ends (the source has multi-byte comment glyphs).
    fn floor_boundary(s: &str, mut i: usize) -> usize {
        i = i.min(s.len());
        while i > 0 && !s.is_char_boundary(i) {
            i -= 1;
        }
        i
    }

    fn ceil_boundary(s: &str, mut i: usize) -> usize {
        i = i.min(s.len());
        while i < s.len() && !s.is_char_boundary(i) {
            i += 1;
        }
        i
    }

    /// A07-0167 — `Main.cs:46023-46042`: `DrawInterface_31_BuilderAccToggles`
    /// sits between the hotbar (30) and the mouse text (33). The column call
    /// pushes its quads into `renderer.ui`; they are drained and handed to
    /// `ui::draw_hud`, which splices them at the layer-31 seam (after the
    /// inventory/hotbar/settings button, before chat/mouse text).
    #[test]
    fn a07_0167_builder_toggles_splice_after_hotbar_before_mouse_text() {
        let draw = draw_code();
        let call = draw
            .find("draw_builder_acc_toggles_with_latch(")
            .expect("layer-31 call");
        let start = draw
            .find("let builder_ui_start = renderer.ui.len();")
            .expect("capture start");
        let drain = draw
            .find("builder_acc_quads.extend(renderer.ui.drain(builder_ui_start..));")
            .expect("capture drain");
        let hud = draw.find("ui::draw_hud(").expect("draw_hud call");
        let arg = draw[hud..]
            .find("builder_acc_quads,")
            .expect("builder quads handed to draw_hud");
        assert!(
            start < call && call < drain && drain < hud && arg > 0,
            "builder quads are captured after the call and passed to draw_hud"
        );
        let ui = ui_code();
        let sig_start = ui.find("pub fn draw_hud(").expect("draw_hud signature");
        let body_rel = ui[sig_start..]
            .find(") {\n    let zoom = ")
            .expect("draw_hud body");
        let sig = &ui[sig_start..sig_start + body_rel];
        assert!(
            sig.contains("builder_acc_quads: Vec<tr_render::SpriteInstance>,"),
            "draw_hud takes the captured layer-31 quads"
        );
        let splice = ui
            .find("r.ui.extend(builder_acc_quads);")
            .expect("layer-31 splice");
        let hotbar = ui[..splice]
            .rfind("draw_closed_hotbar_slot_notify(")
            .expect("hotbar (30) above the splice");
        let settings = ui[..splice]
            .rfind("ingame_options::draw_settings_button(")
            .expect("settings button (29) above the splice");
        let chat = ui[splice..]
            .find("draw_chat(")
            .expect("chat (34) below the splice")
            + splice;
        let mouse_text = ui[splice..]
            .find("let pvp_cell = ")
            .expect("pending mouse text below the splice")
            + splice;
        assert!(
            hotbar < splice && settings < splice && splice < chat && splice < mouse_text,
            "layer 31 composites over hotbar (30), under mouse text (33) / chat (34)"
        );
    }

    /// A07-0168 — `Main.cs:45889-45893`, `:46960-46963`, `:64039`: MP Player
    /// Names is layer 1 — before the house banners (7), health bars (14),
    /// invasion (15) and minimap (16) — and inside the outer `!hideUI` gate.
    /// The overlay draws once, in the pre-HUD pass before the house banners.
    #[test]
    fn a07_0168_multiplayer_names_draw_before_layers_13_16() {
        let draw = draw_code();
        assert_eq!(
            draw.matches("draw_close_players_overlay(").count(),
            1,
            "one overlay call site"
        );
        let overlay = draw
            .find("draw_close_players_overlay(")
            .expect("MP player names call");
        let gate = &draw[floor_boundary(&draw, overlay.saturating_sub(400))..overlay];
        assert!(
            gate.contains("if !self.hide_ui && !crate::env::no_hud() {"),
            "the overlay stays inside the !hideUI interface gate"
        );
        for (needle, what) in [
            ("crate::house_banners::draw_house_banners(", "house banners (7)"),
            ("crate::render::entities::draw_npc_health_bars(", "entity health bars (14)"),
            ("ui::draw_invasion_progress(", "invasion (15)"),
            ("ui::draw_hud(", "HUD layers"),
        ] {
            let at = draw.find(needle).unwrap_or_else(|| panic!("{what} present"));
            assert!(overlay < at, "MP player names draw before {what}");
        }
    }

    /// A07-0169 — `Main.cs:46100-46103`, `:47418-47427`: `CoinSlot.
    /// UpdateSlotAnims()` runs after the layer walk even when the active
    /// capture check stops it at layer 10.
    #[test]
    fn a07_0169_capture_interface_still_ticks_coin_slot_anims() {
        let draw = draw_code();
        let call = ["self.coin_slot.", "update_slot_anims();"].concat();
        let menu_branch = "} else if let Some(menu) = menu.as_mut() {";
        let menu_at = draw.find(menu_branch).expect("menu branch");
        let post = &draw[menu_at..];
        let tick_rel = post.find(call.as_str()).expect("post-branch coin tick");
        let pre = &post[..tick_rel];
        let gate_at = pre.rfind("if menu.is_none()").expect("post-arm gate");
        let gate = &pre[gate_at..];
        assert!(
            gate.contains("|| self.capture.interface.active"),
            "the post-branch coin tick covers an active capture interface"
        );
        assert!(gate.contains("fancy_ui_open"));
        assert!(gate.contains("in_world_keyboard && !keyboard_keeps_layers"));
    }

    /// A07-0170 — `IngameFancyUI.cs:190-229`: layer 12's tail (GUIBarsDraw /
    /// DrawMouseOver / DrawCursor) runs in-world for the context-0 search
    /// keyboard behind the debug lists too (`result = false` stops the walk
    /// AFTER the tail). The fancy tail gate admits those keyboard fronts.
    #[test]
    fn a07_0170_search_keyboard_keeps_fancy_bars_and_hover_tail() {
        let draw = draw_code();
        let gate_at = draw.find("if fancy_ui_open\n").expect("fancy tail gate");
        let brace = draw[gate_at..].find("{\n").expect("gate body") + gate_at;
        let gate = &draw[gate_at..brace];
        assert!(gate.contains("&& menu.is_none()"));
        assert!(
            gate.contains("(front.is_none()")
                && gate.contains("|| (in_world_keyboard && !keyboard_keeps_layers))"),
            "the context-0 in-world keyboard fronts ride the fancy tail: {gate}"
        );
        let tail_end = ceil_boundary(&draw, brace + 16000);
        let tail = &draw[brace..tail_end];
        let bars = tail.find("ui::resources::draw(").expect("GUIBarsDraw tail");
        let hover = tail
            .find("ui::world_hover::hovered_drop(")
            .expect("DrawMouseOver tail");
        assert!(bars < hover, "bars then DrawMouseOver in the tail");
    }

    /// A07-0171 — `Main.cs:20955-20964`, `:44032-44042`: the fancy-overlay drop
    /// hover colour reads the live masterColor/Disco clocks through the same
    /// `TooltipWorld` the HUD call passes, not the stock constants.
    #[test]
    fn a07_0171_fancy_drop_hover_uses_live_tooltip_world() {
        let draw = draw_code();
        assert!(
            !draw.contains("&ui::tooltip_lines2::TooltipWorld::STOCK"),
            "the stock TooltipWorld is no longer passed to the hover text"
        );
        let world_at = draw
            .find("let fancy_tooltip_world = ui::tooltip_lines2::TooltipWorld {")
            .expect("live fancy TooltipWorld");
        let world_end = draw[world_at..].find("};").expect("world literal end") + world_at;
        let world = &draw[world_at..world_end];
        assert!(world.contains("master_color: self.master_color,"));
        assert!(world.contains("disco: self.disco,"));
        assert!(world.contains("downed_dd2_any: player"));
        let call = draw
            .find("ui::world_hover::drop_hover_text_with_world(")
            .expect("drop hover call");
        let call_block = &draw[call..ceil_boundary(&draw, call + 220)];
        assert!(call_block.contains("&fancy_tooltip_world,"));
        assert!(world_at < call);
    }
}

#[cfg(test)]
mod a07_m291_tests {
    use super::{has_unity_potion, take_unity_potion_from};
    use crate::item::{EMPTY_SLOT, ItemSlot};

    fn slot(kind: u16, count: u32) -> ItemSlot {
        ItemSlot { kind, name: "", count, prefix: 0 }
    }

    fn draw_code() -> String {
        let src = include_str!("draw.rs").replace("\r\n", "\n");
        src[..src.find("#[cfg(test)]").expect("test modules")].to_string()
    }

    /// A07-0033 — `Main.cs:47386-47389` (layer-12 `inFancyUI` stop: bestiary)
    /// and `:47395-47404` (layer-11 `ingameOptionsWindow` stop): the pre-HUD
    /// side effects of layers 27/31/35 stop with the walk, while layer 40's
    /// `ItemIconCacheVerification` is skipped for the bestiary only (the
    /// options arm calls `DrawInterface_40_InteractItemIcon` explicitly at
    /// `:47402`).
    #[test]
    fn a07_0033_hud_side_effects_stop_at_bestiary_and_options() {
        let code = draw_code();
        let decl = [
            "let layers_past_fancy_stop =\n",
            "                            !self.bestiary_open && !self.ingame_options.open && !self.emotes.menu_open;",
        ]
        .concat();
        assert!(code.contains(decl.as_str()), "the layer-stop predicate exists");
        let gate_at = code.find(decl.as_str()).unwrap();
        // Layer 31 builder toggles.
        let builder = "if let Some(p) = player.as_mut().filter(|_| layers_past_fancy_stop) {";
        let builder_at = code
            .find("ui::builder_toggles::draw_builder_acc_toggles_with_latch(")
            .expect("builder toggles call");
        let head = &code[gate_at..builder_at];
        assert!(
            head.contains(builder),
            "builder toggles gated on layers_past_fancy_stop"
        );
        // Layer 27 recipe refocus, scrollbar and nearby-toggle sound.
        assert!(code.contains("if layers_past_fancy_stop\n                            && (self.crafting_open"));
        assert!(code.contains("if layers_past_fancy_stop && self.crafting_open {"));
        assert!(code.contains("let inventory_toggles_visible = layers_past_fancy_stop"));
        // Layer 35 respawn-skip counter.
        let respawn = [
            "if layers_past_fancy_stop\n",
            "                            && player.as_ref().is_some_and(|p| p.hp <= 0 && !self.hide_ui)",
        ]
        .concat();
        assert!(code.contains(respawn.as_str()), "respawn-skip counter gated");
        // Layer 40: skipped under the bestiary, kept under the options window.
        let cache = ["if !self.bestiary_open {\n", "                            crate::app::item_icon_cache_verify("].concat();
        assert!(code.contains(cache.as_str()), "cache verify gated on the bestiary stop");
        let old_cache = ["// winit position (a13-mod-03-3).\n", "                        crate::app::item_icon_cache_verify("].concat();
        assert!(!code.contains(old_cache.as_str()), "unconditional cache verify is gone");
    }

    /// A07-0034 — `Main.cs:49597` + `:52438-52444` + `:64039`: `hideUI` gates
    /// only the in-world `DoDraw`/`DrawInterface` path; `DrawFPS` in `DrawMenu`
    /// (checks only `showFrameRate`) and the menu `MenuUI.Draw` achievements
    /// state ignore it.
    #[test]
    fn a07_0034_hide_ui_does_not_gate_menu_fps_or_achievements() {
        let code = draw_code();
        let fps_new = "(fps_game_menu || (!self.hide_ui && !fullscreen_map))";
        assert!(code.contains(fps_new), "menu fps ignores hide_ui");
        let fps_old = ["&& !self.hide_ui\n", "                        && (fps_game_menu || !fullscreen_map)"].concat();
        assert!(!code.contains(fps_old.as_str()), "old hide_ui-fps gate is gone");
        let ach_new = ["if self.achievements_open\n", "                        && (menu.is_some() || !self.hide_ui)\n", "                        && !fullscreen_map\n", "                    {"].concat();
        assert!(code.contains(ach_new.as_str()), "menu achievements ignore hide_ui");
        let ach_old = ["if self.achievements_open && !self.hide_ui && !", "fullscreen_map {"].concat();
        assert!(!code.contains(ach_old.as_str()), "old hide_ui-achievements gate is gone");
        // In-world overlays keep the hide_ui gate.
        assert!(code.contains("if self.debug_commands_open && !self.hide_ui && !fullscreen_map {"));
        assert!(code.contains("if self.debug_loadouts_open && !self.hide_ui && !fullscreen_map {"));
    }

    /// A07-0035 — `Main.cs:50242` (legacy rows only under `menuMode == 0`),
    /// `:52438-52444` (`menuMode == 888` → `MenuUI.Draw`) and `:53273`
    /// (`DrawCursor` at the `DrawMenu` tail, after `MenuUI.Draw`): the menu's
    /// achievements screen suppresses the legacy rows and paints the cursor
    /// after the overlay.
    #[test]
    fn a07_0035_menu_888_skips_legacy_rows_and_cursor_after_overlay() {
        let code = draw_code();
        let menu_branch = ["} else if let Some(menu) = menu.as_mut() {", "\n"].concat();
        let branch_at = code.find(menu_branch.as_str()).expect("menu branch");
        let branch_tail = &code[branch_at..];
        let branch_end = branch_tail.find("// c0152").unwrap_or(branch_tail.len());
        let branch = &branch_tail[..branch_end];
        assert!(
            branch.contains("!self.achievements_open,"),
            "menu.draw receives legacy_rows = !achievements_open"
        );
        assert!(
            !branch.contains("draw_thick_cursor"),
            "the cursor is no longer drawn inside the menu branch (before the overlays)"
        );
        // Runtime-assembled needle so this test's own source does not satisfy
        // the scan of other tests.
        let ach_needle = ["ui::achievements::", "draw_screen("].concat();
        let ach_at = code.find(ach_needle.as_str()).expect("achievements overlay");
        let tail = &code[ach_at..];
        let cursor_gate = tail.find("if menu.is_some() {").expect("menu cursor tail");
        let cursor_needle = ["ui::cursor::", "draw_thick_cursor("].concat();
        let cursor_draw = tail[cursor_gate..]
            .find(cursor_needle.as_str())
            .expect("cursor draw in the menu tail");
        assert!(
            tail[cursor_gate.saturating_sub(500)..cursor_gate].contains("Main.cs:53273"),
            "the menu cursor tail cites Main.cs:53273"
        );
        assert!(cursor_draw > 0);
        // menu/mod.rs skips the legacy rows when legacy_rows is false.
        let menu_src = include_str!("../../menu/mod.rs").replace("\r\n", "\n");
        assert!(menu_src.contains("legacy_rows: bool,"), "Menu::draw takes legacy_rows");
        assert!(menu_src.contains("if !legacy_rows {\n                break;"), "row loop breaks without legacy rows");
        let row_loop = menu_src
            .find("        self.boxes.clear();\n        let cx = screen.x * 0.5;")
            .expect("row loop head");
        let guard = menu_src[row_loop..].find("if !legacy_rows {").expect("legacy_rows guard");
        let guard_code = &menu_src[row_loop + guard..row_loop + guard + 60];
        assert!(
            guard_code.contains("break;"),
            "no legacy rows are pushed/measured when legacy_rows is false: {guard_code}"
        );
    }

    /// A07-0036 — `Main.cs:57491-57506` + `:57530-57537` + `Player.cs:42703-42755`:
    /// `HasUnityPotion`/`TakeUnityPotion` scan `inventory[0..58]` (grid + coin
    /// + ammo rows) then the void vault; the fullscreen map wires the
    /// same-team hover highlight, `Game.TeleportTo`, `unity_map_hover_tick`
    /// sound 12, click destination and `UnityTeleport`/`TakeUnityPotion`.
    #[test]
    fn a07_0036_fullscreen_map_unity_teleport_port() {
        let mut inv = [EMPTY_SLOT; 50];
        let mut coins = [EMPTY_SLOT; 4];
        let mut ammo = [EMPTY_SLOT; 4];
        let mut vault = [EMPTY_SLOT; 40];
        assert!(!has_unity_potion(&inv, &coins, &ammo, None));
        // A potion in the main grid.
        inv[7] = slot(2997, 2);
        assert!(has_unity_potion(&inv, &coins, &ammo, None));
        // A potion only in a coin/ammo row (inventory[50..58]).
        inv[7] = EMPTY_SLOT;
        assert!(!has_unity_potion(&inv, &coins, &ammo, None));
        ammo[3] = slot(2997, 1);
        assert!(has_unity_potion(&inv, &coins, &ammo, None));
        // A potion only in the void vault needs `useVoidBag` (Some).
        ammo[3] = EMPTY_SLOT;
        vault[5] = slot(2997, 1);
        assert!(!has_unity_potion(&inv, &coins, &ammo, None));
        assert!(has_unity_potion(&inv, &coins, &ammo, Some(&vault)));
        // `TakeUnityPotion`: inventory first, then bank4; an emptied stack
        // resets to the empty slot.
        inv[2] = slot(2997, 1);
        take_unity_potion_from(&mut inv, &mut coins, &mut ammo, Some(&mut vault));
        assert_eq!(inv[2], EMPTY_SLOT, "stack of 1 empties the slot");
        assert_eq!(vault[5].count, 1, "vault untouched while the inventory has one");
        inv[4] = slot(2997, 2);
        take_unity_potion_from(&mut inv, &mut coins, &mut ammo, Some(&mut vault));
        assert_eq!(inv[4].count, 1, "stack of 2 decrements");
        assert_eq!(inv[4].kind, 2997);
        take_unity_potion_from(&mut inv, &mut coins, &mut ammo, Some(&mut vault));
        assert_eq!(inv[4], EMPTY_SLOT);
        take_unity_potion_from(&mut inv, &mut coins, &mut ammo, Some(&mut vault));
        assert_eq!(vault[5], EMPTY_SLOT, "vault potion consumed once inventory is empty");
        // Without the void bag the vault potion neither reports nor is taken.
        vault[6] = slot(2997, 1);
        assert!(!has_unity_potion(&inv, &coins, &ammo, None));
        take_unity_potion_from(&mut inv, &mut coins, &mut ammo, None);
        assert_eq!(vault[6].count, 1, "no void bag → vault untouched");

        let code = draw_code();
        for needle in [
            "crate::map_player_icons::OUR_FAVORITE_COLOR",
            "\"Game.TeleportTo\"",
            "unity_map_hover_tick(",
            "self.unity_mouse_over,",
            "if map.cancel_wormhole {",
            "unity_warp = None;",
            "} else if unity_warp.is_some() {",
            "map.set_open(false);",
            "map.cancel_wormhole = false;",
            "self.unity_map_warp(x, y);",
            "p.teleport_style_with_extra(x, y, 3, 0);",
            "self.send_player_teleport_65(x, y, 3, 2, None);",
            "self.take_unity_potion();",
            "let unity_eligible = slot != fs_pin_local_slot",
            "&& net_mode != 0",
            "&& unity_potion_pre",
            "unity_map_hover_tick",
        ] {
            assert!(code.contains(needle), "missing A07-0036 wiring: {needle}");
        }
        let old = ["wormhole branch is MP-only and", " unported"].concat();
        assert!(!code.contains(old.as_str()), "the unported wormhole note is gone");
    }

    /// A07-0037 — `Main.cs:63436-63447` + `:63554-63557`: on the Retro/Trippy
    /// `drawToScreen` path (`Lighting.UpdateEveryFrame`) the target family is
    /// released and the direct-screen passes run; the gated layer-target path
    /// is the `RenderToTargets` arm and stands down when `draw_to_screen`.
    #[test]
    fn a07_0037_layer_targets_stand_down_for_draw_to_screen() {
        let code = draw_code();
        let gate = "let layer_targets_on = crate::env::layer_targets() && !draw_to_screen;";
        assert!(code.contains(gate), "layer path gated on !draw_to_screen");
        let old = "let layer_targets_on = crate::env::layer_targets();";
        assert!(!code.contains(old), "unconditional layer-target gate is gone");
        let dts_at = code.find("let draw_to_screen = matches!(").expect("draw_to_screen");
        let layer_at = code.find(gate).expect("layer gate");
        assert!(dts_at < layer_at, "draw_to_screen is in scope before the gate");
        // The fused direct-screen tile pass still runs when layer_targets_on is false.
        assert!(code.contains("if !reuse_world && !layer_targets_on {"));
    }
}

#[cfg(test)]
mod a07_m347_tests {
    use super::*;

    /// A07-0255 / AUDIT-5 C0001/C0013 — `Main.DoUpdate_AnimateWalls`
    /// (`Main.cs:19611-19823`) ticks the source rows of the 14 animated wall
    /// ids (`render/tiles.rs::wall_anim_frame`); the ticks were folded into
    /// the G6 key slot through a per-frame viewport scan. The tile target now
    /// refreshes on the C# `renderCount == 3` phase (`Main.cs:58902-58907`),
    /// which samples `DrawScratch::wall_anim_ticks`, so the key carries no
    /// wall-anim scan.
    #[test]
    fn a07_0255_wall_anim_ticks_are_sampled_on_the_render_phase() {
        let k0 = mix_wall_anim_key(0, 0);
        let k1 = mix_wall_anim_key(0, 1);
        assert_ne!(k0, k1, "a wall-animation tick must change the mix");
        assert_eq!(mix_wall_anim_key(k0, 5), mix_wall_anim_key(k0, 5));
        assert_ne!(mix_wall_anim_key(0, 0), mix_wall_anim_key(123, 0));
        for w in [136u16, 137, 144, 168, 169, 172, 225, 226, 227, 242, 243, 347, 357, 365] {
            assert!(crate::render::tiles::wall_is_animated(w), "wall {w} animates");
        }
        for w in [0u16, 1, 44, 346, 349, 350] {
            assert!(!crate::render::tiles::wall_is_animated(w), "wall {w} is static");
        }
        let src = include_str!("draw.rs").replace("\r\n", "\n");
        let code = &src[..src.find("#[cfg(test)]").expect("test modules")];
        assert!(
            !code.contains("any_wall_anim"),
            "the per-frame wall-anim viewport scan is gone"
        );
        assert!(
            !code.contains("tile_anim: {") && !code.contains("chest_frames: {"),
            "the key literal no longer builds scanned tile-anim slots"
        );
    }
}

#[cfg(test)]
mod a07_m361_tests {
    /// A07-0137 — `Main.InitTargets`' catch arm (`Main.cs:59830-59842`): the
    /// `EnsureRenderTargetContent` head call consumes `ensure`'s failure and
    /// degrades to Retro lighting + map off + `SaveSettings` (persisted
    /// `settings.light_mode` ordinal 2, guarded so it saves once). Source-scan:
    /// the targets-level behaviour is covered by the GPU tests in
    /// `tr-render::targets`.
    #[test]
    fn a07_0137_target_init_failure_falls_back_to_retro_map_off_save() {
        let src = include_str!("draw.rs").replace("\r\n", "\n");
        let code = &src[..src.find("#[cfg(test)]").expect("test modules")];
        let at = code
            .find("if !tr_render::RenderTargetFamily::ensure(")
            .expect("ensure call");
        let body = &code[at..(at + 3000).min(code.len())];
        for needle in [
            "let retro = tr_core::lighting::LightMode::Retro;",
            "if self.light_mode != retro || self.settings.map_enabled {",
            "self.light_mode = retro;",
            "self.settings.light_mode = 2;",
            "self.settings.map_enabled = false;",
            "engine.set_mode(retro);",
            "let _ = self.settings.save();",
        ] {
            assert!(body.contains(needle), "catch arm must carry {needle}");
        }
    }
}

/// AUDIT-5 ch-02 (fix7): G6 world-range refresh policy witnesses.
#[cfg(test)]
mod a5_ch02_tests {
    use super::world_key_light_params;
    use tr_core::lighting::LightParams;

    fn draw_code() -> String {
        let src = include_str!("draw.rs").replace("\r\n", "\n");
        let end = src.find("#[cfg(test)]").expect("test modules");
        src[..end].to_string()
    }

    /// C0001 — `Main.cs:58892-58907`: the G6 key must not carry the per-draw
    /// light clocks through `LightParams::identity()`; structural light inputs
    /// still distinguish the key, while the four-phase render refresh samples
    /// the clocks.
    #[test]
    fn a5_c0001_world_key_uses_structural_light_params_identity() {
        let base = LightParams::default();
        let k = world_key_light_params(&base);
        let mut clocks = base;
        clocks.mouse_text_color = 190;
        clocks.disco = [9, 8, 7];
        clocks.demon_torch = 0.25;
        clocks.global_time = 17.0;
        clocks.time_for_visuals = 4321.0;
        clocks.time = 1234.0;
        clocks.sky = [0.1, 0.2, 0.3];
        clocks.hell_glow = 0.5;
        clocks.shimmer_darken = 0.4;
        clocks.shimmer_alpha = 0.5;
        clocks.cage_mode = [[2; tr_core::tile_light::CAGE_FRAMES]; 3];
        clocks.rng_seed = 0xDEAD_BEEF;
        clocks.air_light_decay = 0.5;
        clocks.solid_light_decay = 0.25;
        clocks.sundial_cooldown = 3;
        clocks.moondial_cooldown = 4;
        assert_eq!(
            k,
            world_key_light_params(&clocks),
            "per-draw clocks must not invalidate the world-range cache"
        );
        let mut p = base;
        p.draw_invisible_walls = !p.draw_invisible_walls;
        assert_ne!(k, world_key_light_params(&p), "draw_invisible_walls keys");
        let mut p = base;
        p.water_style = p.water_style.wrapping_add(1);
        assert_ne!(k, world_key_light_params(&p), "water_style keys");
        let mut p = base;
        p.blind = !p.blind;
        assert_ne!(k, world_key_light_params(&p), "blind keys");
        let mut p = base;
        p.raining = !p.raining;
        assert_ne!(k, world_key_light_params(&p), "raining keys");
        let mut p = base;
        p.day_time = !p.day_time;
        assert_ne!(k, world_key_light_params(&p), "day_time keys");
        let mut p = base;
        p.net_mode = p.net_mode.wrapping_add(1);
        assert_ne!(k, world_key_light_params(&p), "net_mode keys");
        let code = draw_code();
        assert!(
            code.contains("light_params: world_key_light_params(&params),"),
            "WorldFrameKey must use the structural identity"
        );
        assert!(
            !code.contains("params.identity(),"),
            "the per-draw LightParams::identity() must not key G6"
        );
        assert!(
            code.contains("sky_light: [0; 3],") && code.contains("hell_glow: 0,"),
            "per-draw sky/hell clocks are sampled on the refresh phase"
        );
        assert!(
            code.contains("items_key: item::render_key(items, 0, anim_time),"),
            "the unconditional item bob phase must not key G6"
        );
    }

    /// C0013 — the WorldFrameKey literal performs no viewport tile walks and
    /// no animation-gate scans (the ~10 scans per frame are gone); the old
    /// `key_gate_tile_rect` scanner is retired.
    #[test]
    fn a5_c0013_world_key_never_scans_the_viewport() {
        let code = draw_code();
        let key_at = code
            .find("let key = WorldFrameKey {")
            .expect("WorldFrameKey literal");
        let key_end = key_at
            + code[key_at..]
                .find("\n                    };")
                .expect("WorldFrameKey literal end");
        let key = &code[key_at..key_end];
        for banned in [
            "world.tile(",
            "(vy0..=vy1).any(",
            "key_gate_tile_rect(",
            "tile_wiring_key(",
            "tile_anim.anim_key()",
            "cages.anim_key()",
            "temporary_animations.anim_key()",
            "chest_frame_key(",
            "mix_cage_anim_key(",
            "mix_wall_anim_key(",
            "herb_weather_key(",
            "noir_opacity_key(",
        ] {
            assert!(
                !key.contains(banned),
                "WorldFrameKey must not contain {banned}"
            );
        }
        assert_eq!(
            code.matches("key_gate_tile_rect(").count(),
            2,
            "helper definition + the single gated temp-animation call"
        );
        assert_eq!(
            code.matches("(vy0..=vy1).any(").count(),
            1,
            "only the rare temp-animation gate scans the viewport"
        );
        assert!(
            code.contains("if self.temporary_animations.anim_key() != 0 {"),
            "the one remaining scan is gated on a live temp animation"
        );
        assert!(
            code.contains("let temp = self.temporary_animations.anim_key();"),
            "the temp-animation key contribution stays wired"
        );
    }

    /// C0014 — the world range refreshes on the C# `RenderToTargets`
    /// `renderNow || renderCount == 3` cadence (`Main.cs:58902-58907`):
    /// `light_present` (the Blur step that recomputes the light map) blocks
    /// reuse, and the stored key takes the post-compute `light_generation` so
    /// the following non-Blur frames reuse it. That lets per-draw clocks live
    /// outside the key without freeing the world range.
    #[test]
    fn a5_c0014_light_present_refreshes_world_range_and_stores_post_compute_generation() {
        let code = draw_code();
        let reuse_at = code
            .find("let reuse_world = !is_front")
            .expect("reuse predicate");
        let reuse = &code[reuse_at..(reuse_at + 900).min(code.len())];
        assert!(
            reuse.contains("&& !light_present\n"),
            "Blur phase forces the rebuild"
        );
        assert!(
            reuse.contains("&& *world_key == Some(key);"),
            "static equality remains the other half of reuse"
        );
        let store_at = code
            .find("*world_key = Some(key);")
            .expect("world_key store (also the tile_outlines.rs source marker)");
        let before = store_at.saturating_sub(220);
        let store = &code[before..(store_at + 30).min(code.len())];
        assert!(
            store.contains("light_generation: light.generation(),")
                && store.contains("..key"),
            "stored key takes the post-compute generation"
        );
        assert_eq!(
            code.matches("*world_key = Some(key);").count(),
            1,
            "the single world_key store keeps the tile_outlines.rs marker"
        );
        assert!(
            code.contains("light_generation: light.generation(),"),
            "the key literal still carries the generation guard"
        );
    }
}

/// AUDIT-5 md-08 (fix7) — draw.rs findings C0177-C0189.
#[cfg(test)]
mod a5_md08_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::craft;

    fn code() -> String {
        let src = include_str!("draw.rs").replace("\r\n", "\n");
        let end = src.find("#[cfg(test)]").expect("test modules");
        src[..end].to_string()
    }

    /// C0177 — `Main.cs:57491-57505`: Host & Play is a C# `netMode == 1`
    /// client; the port's `NetRole::Host` maps to net_mode 2, so the Unity
    /// Potion map gate must exclude only single-player (`net_mode != 0`).
    #[test]
    fn a5_c0177_unity_potion_gate_includes_host_and_play() {
        let code = code();
        let at = code.find("let unity_eligible = ").expect("unity gate");
        let end = at + code[at..].find("if unity_eligible {").expect("unity arm");
        let block = &code[at..end];
        assert!(
            block.contains("&& net_mode != 0"),
            "Host & Play (net_mode 2) must pass the Unity Potion gate: {block}"
        );
        assert!(
            !block.contains("net_mode == 1"),
            "the old MP-client-only gate must be gone"
        );
        assert!(code.contains("crate::app::NetRole::Host(_) => 2,"));
    }

    /// C0178 — `Main.cs:47342-47358`: remote health bars key on
    /// `stat_life_max2` (floored at `max_hp`), both for the visibility gate
    /// and the fill ratio/colour.
    #[test]
    fn a5_c0178_remote_health_bar_uses_stat_life_max2() {
        let mut rp = crate::net::PlayerNet::default();
        rp.x = 100.0;
        rp.y = 200.0;
        rp.hp = 100;
        rp.max_hp = 100;
        rp.stat_life_max2 = 150;
        assert_eq!(remote_life_max(&rp), 150);
        let (_, _, w) = remote_player_health_bar(&rp, 1)
            .expect("hp 100 < stat_life_max2 150 draws a bar");
        assert_eq!(w, 24, "36 * 100/150");
        // A stale bonus below the base max floors at max_hp.
        rp.stat_life_max2 = 80;
        assert_eq!(remote_life_max(&rp), 100);
        // hp == max_hp == stat_life_max2 hides the bar.
        rp.stat_life_max2 = 100;
        assert!(remote_player_health_bar(&rp, 1).is_none());
        let code = code();
        assert!(code.contains(
            "let bar = crate::combat_text::health_bar_rect(hitbox, rp.hp, life_max)?;"
        ));
        assert!(code.contains("let ratio = rp.hp as f32 / remote_life_max(rp) as f32;"));
    }

    /// C0179 — the render pass borrows the live `Player` and writes the
    /// draw-only `selected_drawn_projectile` transient in place
    /// (`Main.cs:22725`, `LegacyPlayerRenderer.cs:34-40`), no deep clone.
    #[test]
    fn a5_c0179_live_player_render_uses_borrow_not_clone() {
        let code = code();
        assert!(code.contains("fn live_render_player("));
        assert!(code.contains("if let Some(p) = self.player.as_mut() {"));
        assert!(code.contains("p.selected_drawn_projectile = if !p.dead && p.held_proj >= 0 {"));
        assert!(!code.contains("let render_player ="), "render clone is retired");
        assert!(!code.contains("let mut p = p.clone();"), "no per-frame Player clone");
    }

    /// C0180 — same root cause as C0179 (`LegacyPlayerRenderer.cs:38`): no
    /// full `Player` copy per drawn frame; every world pass reads the borrow.
    #[test]
    fn a5_c0180_no_full_player_clone_per_drawn_frame() {
        let code = code();
        assert!(
            code.matches("live_render_player(player.as_ref())").count() >= 10,
            "draw passes consume the borrowed live player"
        );
        assert!(!code.contains("p.clone()"), "no deep Player::clone on the draw path");
    }

    /// C0181 — `Main.cs:42800-42806` + `NewCraftingUI.cs:585-617`: the raw
    /// list rebuild is gated like the C# (skips reforge / tile anchor /
    /// CreativeMenu) and `collect_owned` runs once, not twice.
    #[test]
    fn a5_c0181_craft_rebuild_gated_and_single_owned_scan() {
        let mut app = flow_app(None, vec![], vec![]);
        app.player = Some(crate::player::Player::spawn(&app.world));
        app.inventory[0] = crate::item::ItemSlot { kind: 9, name: "Wood", count: 30, prefix: 0 };
        app.inventory[1] = crate::item::ItemSlot { kind: 23, name: "Gel", count: 30, prefix: 0 };
        let (available, owned, env) = app.craft_raw_and_owned();
        assert!(available.iter().any(|&r| craft::RECIPES[r].create.0 == 8), "torch available");
        assert!(owned.get(&9).copied().unwrap_or(0) >= 30, "owned map folded the wood");
        assert!(env.is_some());

        let code = code();
        let gate_at = code.find("let craft_refresh_gate = self.inventory_open").expect("gate");
        let gate_end =
            gate_at + code[gate_at..].find("let (craft_raw_pre").expect("raw pre tuple");
        let gate = &code[gate_at..gate_end];
        for needle in [
            "self.crafting_open",
            "!self.in_reforge_menu",
            "!tile_entity_anchor_in_use_pre",
            "!journey_menu_enabled_pre",
        ] {
            assert!(gate.contains(needle), "craft refresh gate must carry {needle}");
        }
        let fn_at = code.find("pub(super) fn craft_raw_and_owned(").expect("craft_raw_and_owned");
        let end_rel = code[fn_at..].find("fn cast_light_line(").expect("next fn");
        let body = &code[fn_at..fn_at + end_rel];
        assert_eq!(
            body.matches("craft::collect_owned(").count(),
            1,
            "the owned map is collected once and reused for the available filter"
        );
        assert!(body.contains("craft::craftable(r, &owned, &env.adj, &env.zones)"));
    }

    /// C0182/C0183/C0184 — the dead G6 per-frame viewport scans and the six
    /// `key_gate_tile_rect` calls are gone (`TileDrawing.cs:6672-6696`,
    /// `Main.cs:63934`): only the rare registered temp-animation gate scans.
    #[test]
    fn a5_c0182_world_key_has_no_viewport_scans_per_frame() {
        let code = code();
        let key_at = code.find("let key = WorldFrameKey {").expect("WorldFrameKey literal");
        let key_end = key_at
            + code[key_at..].find("\n                    };").expect("WorldFrameKey end");
        let key_src = &code[key_at..key_end];
        for banned in [
            "world.tile(",
            "(vy0..=vy1).any(",
            "key_gate_tile_rect(",
            "tile_wiring_key(",
            "tile_anim.anim_key()",
            "cages.anim_key()",
            "temporary_animations.anim_key()",
            "chest_frame_key(",
            "mix_cage_anim_key(",
            "mix_wall_anim_key(",
            "herb_weather_key(",
            "noir_opacity_key(",
        ] {
            assert!(!key_src.contains(banned), "key must not build {banned}");
        }
    }

    #[test]
    fn a5_c0183_single_rect_helper_and_no_duplicate_cage_scan() {
        let code = code();
        assert_eq!(
            code.matches("key_gate_tile_rect(").count(),
            2,
            "helper definition + one gated temp-animation call"
        );
        assert_eq!(
            code.matches("(vy0..=vy1).any(").count(),
            1,
            "a single viewport walk remains, gated on live temp animations"
        );
        assert_eq!(
            code.matches("tile_wiring_key(").count(),
            1,
            "the wiring hash scan has no call sites (definition only)"
        );
        assert!(code.contains("if self.temporary_animations.anim_key() != 0 {"));
    }

    #[test]
    fn a5_c0184_world_key_anim_slots_sampled_on_refresh_phase() {
        let code = code();
        for slot in [
            "tile_anim: 0,",
            "chest_frames: 0,",
            "cage_anim: 0,",
            "herb_weather: 0,",
            "waterfall: 0,",
            "sky_light: [0; 3],",
            "hell_glow: 0,",
        ] {
            assert!(code.contains(slot), "WorldFrameKey carries {slot}");
        }
        let reuse_at = code.find("let reuse_world = !is_front").expect("reuse predicate");
        let reuse_end = reuse_at + code[reuse_at..].find("if reuse_world {").expect("reuse arm");
        let reuse = &code[reuse_at..reuse_end];
        assert!(reuse.contains("&& !light_present\n"), "Blur phase refreshes the range");
    }

    /// C0189 — `NewCraftingUI.cs:630-633`: the persistent filtered list is
    /// borrowed directly (no per-frame `craft_shown_pre.clone()`) and the
    /// available snapshot refills its buffer in place only when changed.
    #[test]
    fn a5_c0189_craft_shown_borrowed_and_last_available_reused() {
        let code = code();
        assert!(!code.contains("craft_shown_pre"), "the undefined per-frame clone source is gone");
        assert!(
            code.contains("let craft_shown: &[usize] = &self.craft_grid_shown;"),
            "the filtered grid list is borrowed from the persistent cache"
        );
        assert!(
            code.contains("if self.craft_last_available.as_slice() != craft_available.as_slice() {"),
            "the available snapshot only refills when changed"
        );
        assert!(
            !code.contains("self.craft_last_available = craft_available.to_vec();"),
            "no per-frame Vec allocation for the available snapshot"
        );
        let mut app = flow_app(None, vec![], vec![]);
        app.player = Some(crate::player::Player::spawn(&app.world));
        app.inventory_open = true;
        app.inventory[0] = crate::item::ItemSlot { kind: 9, name: "Wood", count: 30, prefix: 0 };
        app.inventory[1] = crate::item::ItemSlot { kind: 23, name: "Gel", count: 30, prefix: 0 };
        let raw = app.craft_raw_list();
        app.craft_last_available = raw.clone();
        app.focus_recipe = 0;
        app.craft_refocus_tail(&raw);
        assert_eq!(app.craft_last_available, raw);
    }

    /// C0186 — `Main.cs:22618, 63955-63962, 65104-65120`: `DrawProjectiles`
    /// only owns layer 0; 6→3→0 share the slot, layer 4 draws after the
    /// post-projectile players, and layers 7/8 stay the documented deviation.
    #[test]
    fn a5_c0186_projectile_layers_follow_csharp_slots() {
        let code = code();
        assert!(
            !code.contains("[1u8, 2, 6, 3, 0, 4, 7, 8]"),
            "the single all-layers DrawProjectiles loop is gone"
        );
        let main_call = "draw_proj_layers!([1u8, 2, 6, 3, 0, 7, 8]);";
        let main_at = code.find(main_call).expect("fused projectile slot call");
        assert!(
            main_at < code.find("crate::render::tiles::draw_post_projectile_players_and_npcs(")
                .expect("post-projectile players call"),
            "6/3/0 precede the post-projectile player pass"
        );
        assert_eq!(
            code.matches("draw_proj_layers!([4u8]);").count(),
            2,
            "layer 4 is split into its own pass (layer-path prefix + fused tail)"
        );
        let tail_at = code
            .find("crate::render::tiles::draw_post_projectile_players_and_npcs(")
            .expect("players pass");
        let over_at = code.rfind("draw_proj_layers!([4u8]);").expect("fused layer 4");
        assert!(tail_at < over_at, "the fused layer 4 draws after the players");
    }
}
