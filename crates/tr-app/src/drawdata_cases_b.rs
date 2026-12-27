//! S1-F-9 slice B — the SPECIAL-TILE `GetTileDrawData` cases whose C# bodies
//! need engine state the static table (`tr_core::drawdata::draw_data`) cannot
//! see: liquids, biome influence, wind, the local player, the party, pressed
//! plates, the invisible-block setting and the global animation clock.
//!
//! The static layer in `drawdata.rs` already carries every case's
//! unconditional part; this module completes the engine-driven remainder for
//! 18 case ids (disjoint from slice A `drawdata_cases_a.rs` — the merge
//! dedupe: A owns 518/529/530's first-switch world probes and 441/468's
//! SECOND-switch glow rows; B owns 441/468's FIRST-switch temp-frame probe
//! (W4-g34) — and from wave B's animator `drawdata_anim.rs` and wave C's
//! cages/chests `drawdata_furniture.rs`):
//!
//! - `719` RainbowCloud      — `Main.GlobalTimeWrappedHourly` (TileDrawing.cs:4608-4616)
//! - `579` RockGolemHead     — `Main.LocalPlayer.Center.X` (TileDrawing.cs:5189-5215)
//! - `453` SillyBalloonTile / `456` PartyBundleOfBalloonTile —
//!   `Main.tileFrameCounter` hard cycles (TileDrawing.cs:5504-5524)
//! - `507|508` StarryGlassBlocks — `Main.tileFrameCounter` (TileDrawing.cs:6117-6124)
//! - `541` EchoBlock         — `_shouldShowInvisibleBlocks` (TileDrawing.cs:6114-6116)
//! - `485` AntlionLarva      — `Main.tileFrameCounter` (TileDrawing.cs:4785-4796)
//! - `489` PinWheel          — `InAPlaceWithWind` + counter (TileDrawing.cs:4797-4811)
//! - `490` WeatherVane       — wind + `Main.weatherVaneBobframe` (TileDrawing.cs:4812-4891)
//! - `493` GolfCupFlag       — wind tiers + counter (TileDrawing.cs:5316-5348)
//! - `428` WeightedPressurePlate — `PressurePlateHelper.PressurePlatesPressed`
//!   (TileDrawing.cs:5713-5719)
//! - `455` PartyMonolith     — `BirthdayParty.PartyIsUp` (TileDrawing.cs:5489-5500)
//! - `349` MushroomStatue, `593|594` Volcanoes, `441|468` FakeContainers —
//!   the `Animation.GetTemporaryFrame` probe (TileDrawing.cs:5423-5448,
//!   5552-5595; Animation.cs:186-196). The probe reads the
//!   [`TemporaryAnimations`] registry (`Animation._temporaryAnimations`)
//!   threaded into [`case_draw_data_with_temporary_animations`]; the plain
//!   [`case_draw_data`] passes `None` (the empty-registry `false` path).
//!   Wired live via `App.temporary_animations` (deviation note below);
//!   slice A owns 441/468's second-switch glow rows.
//!
//! Seam: [`case_draw_data`] takes the static table's output as `base` and
//! returns `Some` only for the kinds above — the renderer
//! (`render/tiles.rs`) applies it right after `draw_data` +
//! `apply_world_corrections`. Every rewrite is the C# case body verbatim;
//! where the static arm already applied an idempotent absolute assignment
//! (`tileTop = 2`, the 529 sizes, the 593/594 fallbacks) the body re-states it
//! exactly once, and additive C# parts (`addFrY += ...`) add onto the same
//! `tile_frame * 38` starting value the static table carries.
//!
//! Deliberate deviations (docs/ANALYSIS.md "S1-F-9e slice B"):
//! - `tile_frame` / `counter` (`Main.tileFrame[kind]` /
//!   `Main.tileFrameCounter[kind]`) ride in as function parameters and
//!   `weather_vane_bobframe` as an input; WIRED since S1-G-1f — the
//!   production caller (`render/tiles.rs::draw_tiles`) feeds the
//!   `TileAnimator` state (`drawdata_anim.rs`), ticked by
//!   `App::animate_tiles_phase` (`Main.cs:18796`).
//! - `Animation.GetTemporaryFrame` reads `Animation._temporaryAnimations`
//!   (Animation.cs:186-196). The registry itself is ported below as
//!   [`TemporaryAnimations`] (`Animation.cs` `SetDefaults`/`NewTemporaryAnimation`/
//!   `UpdateAll`/`GetTemporaryFrame`) and the 349/593/594 and 441/468 arms
//!   apply the C# `36 * f`, `38 * f`, `18 * f` and `36 * f` rewrites whenever
//!   the registry is passed. The registry is WIRED: `App.temporary_animations`
//!   (`app/mod.rs`), registrations from the wiring flood
//!   (`Wiring.cs:1707/1741/2444/2583`) and the 441/468 tile use
//!   (`Player.cs:32524`), the `Main.cs:17328` tick in
//!   `App::animate_tiles_phase`, and the `render/tiles.rs` +
//!   `render/tile_outlines.rs` callers passing the live registry.
//!   Slice A owns 441/468's second-switch glow rows.
//! - `579` with no local player (`player_center_x = None`, menu frames)
//!   takes `flag2 = false`; in-game the caller always passes the player's
//!   center (`Main.LocalPlayer` always exists in C#).

use std::collections::BTreeMap;

use tr_core::drawdata::TileDrawData;
use tr_core::wind::Wind;
use tr_core::wiring::Wiring;
use tr_core::world::World;

// The 518/529/530 probes (`WorldGen.SolidTile`, `Tile.blockType`,
// `WorldGen.GetBiomeInfluence`, `WorldGen.beachDistance`) moved to slice A
// (`drawdata_cases_a.rs`) in the merge dedupe — A owns those ids.

/// The per-frame scalar engine inputs (everything that is not a world/wind/
/// wiring reference). `Default` is the neutral vanilla t=0 state.
#[derive(Clone, Copy, Debug, Default)]
pub struct CaseInputs {
    /// `Main.weatherVaneBobframe` (Main.cs:2419; fed from the wired
    /// `TileAnimator` since S1-G-1f).
    pub weather_vane_bobframe: i32,
    /// `Main.LocalPlayer.Center.X` (`player.x + width/2`); `None` = no
    /// local player (menu frames — the 579 deviation above).
    pub player_center_x: Option<f32>,
    /// `TileDrawing._shouldShowInvisibleBlocks`
    /// (`Main.ShouldShowInvisibleBlocksAndWalls`, TileDrawing.cs:384).
    pub show_invisible_blocks: bool,
    /// `BirthdayParty.PartyIsUp` (BirthdayParty.cs:25-32).
    pub party_is_up: bool,
    /// `Main.GlobalTimeWrappedHourly` — `TotalGameTime.TotalSeconds % 3600`
    /// (Main.cs:17111).
    pub global_time_wrapped_hourly: f32,
}

/// One `Animation` record (`Animation.cs:6-30`): the per-type frame table
/// (`SetDefaults`, `Animation.cs:40-100`) and the tick state. `_temporary` is
/// always `true` for entries held by [`TemporaryAnimations`] (the only
/// registry the game populates, `NewTemporaryAnimation` `Animation.cs:102-118`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct TemporaryAnimation {
    tile_type: u16,
    x: i32,
    y: i32,
    frame: i32,
    frame_max: i32,
    frame_counter: i32,
    frame_counter_max: i32,
    frame_data: [i32; 5],
}

impl TemporaryAnimation {
    /// `Animation.SetDefaults` (`Animation.cs:40-100`): the five temporary
    /// types 0..=4 (`_frameData` fixed-size here; `frame_max` bounds it).
    fn new(anim_type: i32, tile_type: u16, x: i32, y: i32) -> Self {
        let mut a = TemporaryAnimation {
            tile_type,
            x,
            y,
            frame: 0,
            frame_max: 0,
            frame_counter: 0,
            frame_counter_max: 0,
            frame_data: [0; 5],
        };
        match anim_type {
            0 => {
                a.frame_max = 5;
                a.frame_counter_max = 12;
                a.frame_data = [1, 2, 3, 4, 5];
            }
            1 => {
                a.frame_max = 5;
                a.frame_counter_max = 12;
                a.frame_data = [5, 4, 3, 2, 1];
            }
            2 => {
                a.frame_counter_max = 6;
                a.frame_data = [1, 2, 2, 2, 1];
                a.frame_max = 5;
            }
            3 => {
                a.frame_max = 5;
                a.frame_counter_max = 5;
                a.frame_data = [0, 1, 2, 3, 4];
            }
            4 => {
                a.frame_max = 3;
                a.frame_counter_max = 5;
                a.frame_data = [9, 10, 11, 0, 0];
            }
            _ => {}
        }
        a
    }

    /// `_frameData[_frame]` (`Animation.cs:194`), bounded by `_frameMax`.
    fn frame_data(&self) -> i32 {
        if self.frame >= 0 && self.frame < self.frame_max {
            self.frame_data[self.frame as usize]
        } else {
            0
        }
    }
}

/// The `Animation._temporaryAnimations` registry (`Animation.cs:10-12`,
/// `:102-196`) plus the two deferred lists. `Animation._animations` (the
/// non-temporary list) is never populated in C# (no `Add` call), so it needs
/// no port field. Ticked by `Animation.UpdateAll` (`Main.cs:17328`).
#[derive(Debug, Default)]
pub struct TemporaryAnimations {
    temporary: BTreeMap<(i32, i32), TemporaryAnimation>,
    awaiting_addition: Vec<TemporaryAnimation>,
    awaiting_removal: Vec<(i32, i32)>,
}

impl TemporaryAnimations {
    /// `Animation.Initialize` (`Animation.cs:32-38`).
    pub fn new() -> Self {
        Self::default()
    }

    /// `Animation.NewTemporaryAnimation` (`Animation.cs:102-118`): the bounds
    /// check `x >= 0 && x < Main.maxTilesX && y >= 0 && y < Main.maxTilesY`
    /// wraps both the local queue and the host relay (`netMode == 2`), so an
    /// out-of-world call is a no-op. `new_temporary_animation` is the
    /// app-side composition.
    pub fn new_temporary_animation(
        &mut self,
        anim_type: i32,
        tile_type: u16,
        x: i32,
        y: i32,
        world: &World,
    ) {
        if x >= 0 && x < world.width && y >= 0 && y < world.height {
            self.awaiting_addition
                .push(TemporaryAnimation::new(anim_type, tile_type, x, y));
        }
    }

    /// `Animation.RemoveTemporaryAnimation` (`Animation.cs:120-127`): queue
    /// the key only when it is in the dictionary.
    fn remove_temporary_animation(&mut self, x: i32, y: i32) {
        if self.temporary.contains_key(&(x, y)) {
            self.awaiting_removal.push((x, y));
        }
    }

    /// `Animation.UpdateAll` (`Animation.cs:129-156`): flush the additions
    /// into the dictionary, tick every temporary entry (`Animation.Update`,
    /// `Animation.cs:158-184`: the `tile.type != _tileType` removal and the
    /// frame counter), then apply the deferred removals.
    pub fn update_all(&mut self, world: &World) {
        let additions = std::mem::take(&mut self.awaiting_addition);
        for animation in additions {
            self.temporary.insert((animation.x, animation.y), animation);
        }
        let mut removals: Vec<(i32, i32)> = Vec::new();
        for (&(x, y), animation) in self.temporary.iter_mut() {
            // `if (_temporary) { Tile tile = Main.tile[...]; if (tile != null
            // && tile.type != _tileType) { RemoveTemporaryAnimation(...); return; } }`
            if let Some(tile) = world.tile(x, y) {
                if tile.kind != animation.tile_type {
                    removals.push((x, y));
                    continue;
                }
            }
            animation.frame_counter += 1;
            if animation.frame_counter < animation.frame_counter_max {
                continue;
            }
            animation.frame_counter = 0;
            animation.frame += 1;
            if animation.frame >= animation.frame_max {
                animation.frame = 0;
                removals.push((x, y));
            }
        }
        for (x, y) in removals {
            self.remove_temporary_animation(x, y);
        }
        let pending = std::mem::take(&mut self.awaiting_removal);
        for key in pending {
            self.temporary.remove(&key);
        }
    }

    /// `Animation.GetTemporaryFrame` (`Animation.cs:186-196`): `Some(frameData)`
    /// when the `(x, y)` tile has a temporary animation, `None` otherwise.
    pub fn get_temporary_frame(&self, x: i32, y: i32) -> Option<i32> {
        self.temporary.get(&(x, y)).map(|a| a.frame_data())
    }

    /// A07-0251 / `TileDrawing.cs:5428-5446`: the G6 cache key for the
    /// 349/441/468/593/594 temporary-animation frames (`GetTemporaryFrame`,
    /// ticked every world step by `update_all`). FNV-1a over every registry
    /// entry's `(tile_type, x, y, frame_max, frame, frame_data)` in BTreeMap
    /// order (deterministic); `frame_counter` is excluded because the draw
    /// only reads `frame_data`. Zero when no entry exists, so registry-free
    /// views keep the pre-wiring cache behaviour bit-for-bit.
    pub fn anim_key(&self) -> u64 {
        const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
        const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;
        let mut any = false;
        let mut h = FNV_OFFSET;
        let mut mix = |h: &mut u64, v: u64| {
            for b in v.to_le_bytes() {
                *h = (*h ^ b as u64).wrapping_mul(FNV_PRIME);
            }
        };
        for (&(x, y), a) in &self.temporary {
            if !matches!(a.tile_type, 349 | 441 | 468 | 593 | 594) {
                continue;
            }
            any = true;
            mix(&mut h, a.tile_type as u64);
            mix(&mut h, x as i64 as u64);
            mix(&mut h, y as i64 as u64);
            mix(&mut h, a.frame_max as i64 as u64);
            mix(&mut h, a.frame as i64 as u64);
            mix(&mut h, a.frame_data() as i64 as u64);
        }
        if any {
            h
        } else {
            0
        }
    }
}

/// The full probe environment for one frame.
pub struct CaseEnv<'a> {
    pub world: &'a World,
    pub wind: &'a Wind,
    pub wiring: &'a Wiring,
    pub inputs: CaseInputs,
}

/// The slice-B dispatch arm: `Some` for the 18 owned kinds (the C# case body
/// applied onto the static table's `base`), `None` for everything else.
///
/// `tile_frame` is `Main.tileFrame[kind]`, `counter` is
/// `Main.tileFrameCounter[kind]` (fed from the wired `TileAnimator` since
/// S1-G-1f; zero state = the vanilla t=0 draw). This wrapper is the
/// empty-registry `false` path ([`case_draw_data_with_temporary_animations`]
/// with `None`); the live callers (`render/tiles.rs`, `render/tile_outlines.rs`)
/// pass `Some(&app.temporary_animations)` through
/// [`case_draw_data_with_temporary_animations`].
#[allow(dead_code)] // the None-registry wrapper: the tests' baseline path
pub fn case_draw_data(
    kind: u16,
    x: i32,
    y: i32,
    frame_x: i16,
    frame_y: i16,
    tile_frame: i32,
    counter: i32,
    base: TileDrawData,
    env: &CaseEnv<'_>,
) -> Option<TileDrawData> {
    case_draw_data_with_temporary_animations(
        kind, x, y, frame_x, frame_y, tile_frame, counter, base, env, None,
    )
}

/// [`case_draw_data`] with the `Animation._temporaryAnimations` registry
/// threaded in (`Animation.cs:186-196`). `None` is the C# empty-registry
/// `GetTemporaryFrame == false` path; the live callers
/// (`render/tiles.rs`, `render/tile_outlines.rs`) pass the shared
/// [`TemporaryAnimations`] (`App.temporary_animations`) here.
#[allow(clippy::too_many_arguments)]
pub fn case_draw_data_with_temporary_animations(
    kind: u16,
    x: i32,
    y: i32,
    frame_x: i16,
    frame_y: i16,
    tile_frame: i32,
    counter: i32,
    base: TileDrawData,
    env: &CaseEnv<'_>,
    temporary_animations: Option<&TemporaryAnimations>,
) -> Option<TileDrawData> {
    let fx = frame_x as i32;
    let fy = frame_y as i32;
    let mut data = base;
    match kind {
        // `case 719` — RainbowCloud: the 14-step clock cycle walks a 4x4
        // block grid, 288 px columns / 270 px rows (TileDrawing.cs:4608-4616).
        // C# `addFrX/addFrY +=` on top of the `tileFrame * 38` default.
        719 => {
            let n24 = (x + y + (env.inputs.global_time_wrapped_hourly * 15.0) as i32) % 14;
            let n25 = n24 / 4;
            let n26 = n24 % 4;
            data.add_fr_x = (data.add_fr_x as i32 + 288 * n25) as i16;
            data.add_fr_y = (data.add_fr_y as i32 + 270 * n26) as i16;
        }
        // `case 579` — RockGolemHead: 20x20, raised 2 px; the eye row flips
        // to face the player (TileDrawing.cs:5189-5215: `tileWidth = 20;
        // tileHeight = 20; tileTop -= 2`). `top = -2` re-states the C#
        // `tileTop -= 2` as its absolute 0 - 2 result so the later static
        // `drawdata.rs` 579 arm does not subtract 2 twice (c2975, cross-file).
        579 => {
            data.width = 20;
            data.height = 20;
            data.top = -2;
            let flag2 = env
                .inputs
                .player_center_x
                .is_some_and(|cx| (x * 16 + 8) as f32 > cx);
            if fx > 0 {
                data.add_fr_y = if flag2 { 22 } else { 0 };
            } else {
                data.add_fr_y = if flag2 { 0 } else { 22 };
            }
        }
        // `case 453` — SillyBalloonTile: 3-row hard cycle off the counter
        // plus the cell's sheet-relative position (TileDrawing.cs:5504-5513).
        453 => {
            data.add_fr_y = ((counter / 20 + (y - fy / 18 + x)) % 3 * 54) as i16;
        }
        // `case 456` — PartyBundleOfBalloonTile: 4-row cycle, both axes
        // sheet-relative (TileDrawing.cs:5514-5524).
        456 => {
            data.add_fr_y = ((counter / 20 + (y - fy / 18 + (x - fx / 18))) % 4 * 54) as i16;
        }
        // `case 507 / 508` — StarryGlassBlocks: the 8-step twinkle band,
        // `num = 20` (TileDrawing.cs:6117-6124).
        507 | 508 => {
            let num = 20;
            data.add_fr_y = (90 * ((counter + x * 11 + y * 27) % (num * 8) / num)) as i16;
        }
        // `case 541` — EchoBlock: the hidden row unless invisible blocks
        // are shown (TileDrawing.cs:6114-6116).
        541 => {
            data.add_fr_y = if !env.inputs.show_invisible_blocks { 90 } else { 0 };
        }
        // `case 485` — AntlionLarva: top 2 (static arm), the 4-row cycle
        // (TileDrawing.cs:4785-4796).
        485 => {
            data.top = 2;
            data.add_fr_y = ((counter / 5 + (y - fy / 18 + (x - fx / 18))) % 4 * 36) as i16;
        }
        // `case 489` — PinWheel: top 2; spins only in a wind-blown place
        // (TileDrawing.cs:4797-4811). Outside wind the C# leaves addFrY at
        // the `tileFrame * 38` default — `base` already carries it.
        489 => {
            data.top = 2;
            let n32 = y - fy / 18;
            let n33 = x - fx / 18;
            if env.wind.in_a_place_with_wind(env.world, n33, n32, 2, 3) {
                data.add_fr_y = ((counter / 5 + (n32 + n33)) % 16 * 54) as i16;
            }
        }
        // `case 490` — WeatherVane: top 2; the bob table by wind strength
        // (TileDrawing.cs:4812-4891). `num12 = flag ? tileFrame : 0`, the
        // bob adds, negative wraps +12, `% 12 * 36`.
        490 => {
            data.top = 2;
            let flag = env
                .wind
                .in_a_place_with_wind(env.world, x - fx / 18, y - fy / 18, 2, 2);
            let mut n12 = if flag { tile_frame } else { 0 };
            let mut n13 = 0;
            if flag {
                // The two `Main.weatherVaneBobframe` switch tables
                // (:4824-4850 strong wind, :4854-4880 calm); a bobframe
                // outside 0..=7 matches no arm (n13 stays 0).
                let strong = env.wind.speed_current.abs() > 0.5;
                n13 = match env.inputs.weather_vane_bobframe {
                    0 => 0,
                    1 => 1,
                    2 => {
                        if strong {
                            2
                        } else {
                            0
                        }
                    }
                    3 => {
                        if strong {
                            1
                        } else {
                            -1
                        }
                    }
                    4 => 0,
                    5 => {
                        if strong {
                            -1
                        } else {
                            1
                        }
                    }
                    6 => {
                        if strong {
                            -2
                        } else {
                            0
                        }
                    }
                    7 => -1,
                    _ => 0,
                };
            }
            n12 += n13;
            if n12 < 0 {
                n12 += 12;
            }
            data.add_fr_y = (n12 % 12 * 36) as i16;
        }
        // `case 493` — GolfCupFlag: the flag waves only on frame row 0 and
        // only in wind; two speed tiers, direction picks the row side
        // (TileDrawing.cs:5316-5348). Below 0.1 wind the C# leaves addFrY
        // at the default — `base` carries it.
        493 => {
            if fy == 0 {
                let mut n4 = counter;
                let mut n5 = env.wind.speed_current.abs();
                let n6 = y - fy / 18;
                let n7 = x - fx / 18;
                // C# probes `InAPlaceWithWind(x, num6, 1, 1)` — the RAW x,
                // not num7 (:5323).
                if !env.wind.in_a_place_with_wind(env.world, x, n6, 1, 1) {
                    n5 = 0.0;
                }
                if !(n5 < 0.1) {
                    if n5 < 0.5 {
                        n4 = (n4 / 20 + (n6 + n7)) % 6;
                        data.add_fr_y = ((if !(env.wind.speed_current < 0.0) {
                            n4 + 1
                        } else {
                            6 - n4
                        }) * 36) as i16;
                    } else {
                        n4 = (n4 / 10 + (n6 + n7)) % 6;
                        data.add_fr_y = ((if !(env.wind.speed_current < 0.0) {
                            n4 + 7
                        } else {
                            12 - n4
                        }) * 36) as i16;
                    }
                }
            }
            data.top = 2;
        }
        // `case 428` — WeightedPressurePlate: top += 4 is the static arm's;
        // a pressed plate shifts one 18 px column (TileDrawing.cs:5713-5719).
        428 => {
            if env.wiring.plate_is_pressed(x, y) {
                data.add_fr_x += 18;
            }
        }
        // `case 455` — PartyMonolith: the extra row only while the party is
        // up (TileDrawing.cs:5489-5500).
        455 => {
            data.top = 2;
            let mut n31 = 1 + tile_frame;
            if !env.inputs.party_is_up {
                n31 = 0;
            }
            data.add_fr_y = (n31 * 54) as i16;
        }
        // `case 349` — MushroomStatue: top 2; when `GetTemporaryFrame` hits,
        // `tileFrameX = 36 * frameData + tileFrameX % 36`
        // (TileDrawing.cs:5423-5433; Animation.cs:186-196).
        349 => {
            data.top = 2;
            let num62 = fx % 36;
            let num63 = fy % 54;
            if let Some(frame_data) = temporary_animations
                .and_then(|t| t.get_temporary_frame(x - num62 / 18, y - num63 / 18))
            {
                data.frame_x_override = Some((36 * frame_data + num62) as i16);
            }
        }
        // `case 441 / 468` — FakeContainers: the static half (height 18 on
        // `tileFrameY == 18`) rides `drawdata.rs`; the first-switch
        // `tileFrameY` rewrite (`TileDrawing.cs:5434-5448`) probes
        // `(x - tileFrameX % 36 / 18, y - tileFrameY % 38 / 18)` and writes
        // `tileFrameY = 38 * frameData + tileFrameY % 38`. Slice A still owns
        // these ids' SECOND-switch glow rows (:6417-6434).
        441 | 468 => {
            let num59 = fx % 36;
            let num60 = fy % 38;
            if let Some(frame_data) = temporary_animations
                .and_then(|t| t.get_temporary_frame(x - num59 / 18, y - num60 / 18))
            {
                data.frame_y_override = Some((38 * frame_data + num60) as i16);
            }
        }
        // `case 593` — VolcanoSmall (TileDrawing.cs:5552-5572): addFrX -18 on
        // later columns, top 2; `GetTemporaryFrame(x, y)` (RAW x/y — the C#
        // quirk) wins with `addFrY = 18 * frameData`, else the fx < 18
        // tileFrame row.
        593 => {
            if fx >= 18 {
                data.add_fr_x = -18;
            }
            data.top = 2;
            if let Some(frame_data) = temporary_animations
                .and_then(|t| t.get_temporary_frame(x, y))
            {
                data.add_fr_y = (18 * frame_data) as i16;
            } else if fx < 18 {
                data.add_fr_y = (tile_frame * 18) as i16;
            } else {
                data.add_fr_y = 0;
            }
        }
        // `case 594` — VolcanoLarge (TileDrawing.cs:5573-5595): addFrX -36 on
        // later columns, top 2; the temporary probe uses the sheet anchor
        // `(x - tileFrameX % 36 / 18, y - tileFrameY % 36 / 18)` and wins with
        // `addFrY = 36 * frameData`, else the fx < 36 tileFrame row.
        594 => {
            if fx >= 36 {
                data.add_fr_x = -36;
            }
            data.top = 2;
            let num28 = fx % 36;
            let num29 = fy % 36;
            if let Some(frame_data) = temporary_animations
                .and_then(|t| t.get_temporary_frame(x - num28 / 18, y - num29 / 18))
            {
                data.add_fr_y = (36 * frame_data) as i16;
            } else if fx < 36 {
                data.add_fr_y = (tile_frame * 36) as i16;
            } else {
                data.add_fr_y = 0;
            }
        }
        _ => return None,
    }
    Some(data)
}

/// The case ids slice B owns (the coverage test pins the dispatch). Kept
/// visible outside tests so the sibling slices can check disjointness.
/// The merge dedupe removed A's three first-switch world-probe ids
/// (518/529/530); 441/468's FIRST-switch temp-frame probe rides B (W4-g34),
/// their SECOND-switch glow rows stay A's.
#[allow(dead_code)]
pub const OWNED_KINDS: [u16; 18] = [
    349, 428, 441, 453, 455, 456, 468, 485, 489, 490, 493, 507, 508, 541, 579, 593, 594, 719,
];

#[cfg(test)]
mod tests {
    use super::*;
    use tr_core::tile::FLAG_ACTIVE;
    use tr_core::tiledata::TILE_COUNT;

    fn world() -> World {
        World::new("t".into(), 60, 60)
    }

    fn set_tile(w: &mut World, x: i32, y: i32, kind: u16, liquid: u8) {
        let i = w.index(x, y);
        w.tiles[i] = tr_core::tile::Tile {
            kind,
            liquid,
            flags: FLAG_ACTIVE,
            ..Default::default()
        };
    }

    fn wind() -> Wind {
        let mut wind = Wind::new(0);
        // `Wind::new` defaults world_surface to +inf (every height blows);
        // pin a finite surface so the altitude gate is exercisable.
        wind.world_surface = 30.0;
        // The seeded roll for seed 0 is -0.49 (Xorshift64::from_seed(0),
        // range(-800, 801)); pin calm so the tier tests state their wind
        // explicitly instead of leaning on the seed.
        wind.speed_current = 0.0;
        wind
    }

    fn env<'a>(
        w: &'a World,
        wind: &'a Wind,
        wiring: &'a Wiring,
        inputs: CaseInputs,
    ) -> CaseEnv<'a> {
        CaseEnv {
            world: w,
            wind,
            wiring,
            inputs,
        }
    }

    /// The static table's output — the same `base` the renderer passes.
    fn base(kind: u16, x: i32, y: i32, fx: i16, fy: i16, tf: i32) -> TileDrawData {
        tr_core::drawdata::draw_data(kind, x, y, fx, fy, tf, false)
    }

    fn dd(
        kind: u16,
        x: i32,
        y: i32,
        fx: i16,
        fy: i16,
        tf: i32,
        counter: i32,
        e: &CaseEnv<'_>,
    ) -> TileDrawData {
        case_draw_data(kind, x, y, fx, fy, tf, counter, base(kind, x, y, fx, fy, tf), e)
            .expect("owned kind")
    }

    /// The registry-threaded dispatch (`case_draw_data_with_temporary_animations`).
    fn dd_anim(
        kind: u16,
        x: i32,
        y: i32,
        fx: i16,
        fy: i16,
        tf: i32,
        counter: i32,
        e: &CaseEnv<'_>,
        anims: &TemporaryAnimations,
    ) -> TileDrawData {
        case_draw_data_with_temporary_animations(
            kind,
            x,
            y,
            fx,
            fy,
            tf,
            counter,
            base(kind, x, y, fx, fy, tf),
            e,
            Some(anims),
        )
        .expect("owned kind")
    }

    #[test]
    fn dispatch_covers_exactly_the_owned_kinds() {
        let w = world();
        let wind = wind();
        let wiring = Wiring::new();
        let e = env(&w, &wind, &wiring, CaseInputs::default());
        for kind in 0..TILE_COUNT as u16 {
            let got = case_draw_data(
                kind,
                3,
                7,
                18,
                36,
                0,
                0,
                base(kind, 3, 7, 18, 36, 0),
                &e,
            );
            assert_eq!(
                got.is_some(),
                OWNED_KINDS.contains(&kind),
                "kind {kind}"
            );
        }
    }

    #[test]
    fn case_719_rainbow_cloud_clock_grid() {
        // TileDrawing.cs:4608-4616: n24 = (x + y + (int)(time*15)) % 14.
        let w = world();
        let wind = wind();
        let wiring = Wiring::new();
        let mut inputs = CaseInputs::default();
        // time 0: (3+7)%14 = 10 -> col 2, row 2 -> +576 / +540.
        let e = env(&w, &wind, &wiring, inputs);
        let d = dd(719, 3, 7, 0, 0, 0, 0, &e);
        assert_eq!((d.add_fr_x, d.add_fr_y), (576, 540));
        // time 0.2s -> (int)(0.2*15)=3: (3+7+3)%14=13 -> col 3, row 1.
        inputs.global_time_wrapped_hourly = 0.2;
        let e = env(&w, &wind, &wiring, inputs);
        let d = dd(719, 3, 7, 0, 0, 0, 0, &e);
        assert_eq!((d.add_fr_x, d.add_fr_y), (864, 270));
        // The += rides the tileFrame*38 default: tf=2 -> 76 + 270*row.
        inputs.global_time_wrapped_hourly = 0.0;
        let e = env(&w, &wind, &wiring, inputs);
        let d = dd(719, 0, 0, 0, 0, 2, 0, &e);
        assert_eq!((d.add_fr_x, d.add_fr_y), (0, 76));
    }

    // case_518_lily_pad_liquid_and_ground moved to slice A's tests in the
    // merge dedupe (drawdata_cases_a.rs pins the same C# body).

    #[test]
    fn case_579_golem_head_faces_the_player() {
        // TileDrawing.cs:5189-5215: flag2 = (x*16+8) > Center.X; tileTop =
        // default 0 - 2 = -2, width/height 20.
        let w = world();
        let wind = wind();
        let wiring = Wiring::new();
        let mut inputs = CaseInputs::default();
        // Cell x=10 -> probe 168. Player right of it (center 200): flag2 false.
        inputs.player_center_x = Some(200.0);
        let e = env(&w, &wind, &wiring, inputs);
        let d = dd(579, 10, 5, 0, 0, 0, 0, &e);
        assert_eq!((d.width, d.height, d.top, d.add_fr_y), (20, 20, -2, 22));
        let d = dd(579, 10, 5, 18, 0, 0, 0, &e);
        assert_eq!(d.add_fr_y, 0);
        // Player left (center 100): flag2 true — the rows swap.
        inputs.player_center_x = Some(100.0);
        let e = env(&w, &wind, &wiring, inputs);
        assert_eq!(dd(579, 10, 5, 0, 0, 0, 0, &e).add_fr_y, 0);
        assert_eq!(dd(579, 10, 5, 18, 0, 0, 0, &e).add_fr_y, 22);
        // No player: flag2 false (documented deviation).
        inputs.player_center_x = None;
        let e = env(&w, &wind, &wiring, inputs);
        assert_eq!(dd(579, 10, 5, 0, 0, 0, 0, &e).add_fr_y, 22);
    }

    #[test]
    fn cases_453_456_balloon_counter_cycles() {
        // TileDrawing.cs:5504-5524.
        let w = world();
        let wind = wind();
        let wiring = Wiring::new();
        let e = env(&w, &wind, &wiring, CaseInputs::default());
        // 453: (counter/20 + (y - fy/18 + x)) % 3 * 54.
        assert_eq!(dd(453, 2, 4, 0, 0, 0, 0, &e).add_fr_y, (6 % 3) * 54);
        assert_eq!(dd(453, 2, 4, 0, 36, 0, 0, &e).add_fr_y, (4 % 3) * 54);
        assert_eq!(dd(453, 2, 4, 0, 0, 0, 40, &e).add_fr_y, ((2 + 6) % 3) * 54);
        // 456: (counter/20 + (y - fy/18 + (x - fx/18))) % 4 * 54.
        assert_eq!(dd(456, 5, 3, 36, 18, 0, 0, &e).add_fr_y, ((3 - 1 + 3) % 4) * 54);
        assert_eq!(dd(456, 5, 3, 36, 18, 0, 60, &e).add_fr_y, ((3 + 5) % 4) * 54);
    }

    #[test]
    fn cases_507_508_starry_glass_twinkle() {
        // TileDrawing.cs:6117-6124: 90 * ((counter + x*11 + y*27) % 160 / 20).
        let w = world();
        let wind = wind();
        let wiring = Wiring::new();
        let e = env(&w, &wind, &wiring, CaseInputs::default());
        for kind in [507u16, 508] {
            assert_eq!(dd(kind, 3, 2, 0, 0, 0, 0, &e).add_fr_y, 90 * ((33 + 54) % 160 / 20));
            assert_eq!(
                dd(kind, 3, 2, 0, 0, 0, 100, &e).add_fr_y,
                90 * ((100 + 33 + 54) % 160 / 20)
            );
            // The default tileFrame*38 row is REPLACED, not added.
            assert_eq!(dd(kind, 0, 0, 0, 0, 3, 0, &e).add_fr_y, 0);
        }
    }

    #[test]
    fn case_541_echo_block_invisible_row() {
        // TileDrawing.cs:6114-6116.
        let w = world();
        let wind = wind();
        let wiring = Wiring::new();
        let mut inputs = CaseInputs::default();
        let e = env(&w, &wind, &wiring, inputs);
        assert_eq!(dd(541, 1, 1, 0, 0, 0, 0, &e).add_fr_y, 90);
        inputs.show_invisible_blocks = true;
        let e = env(&w, &wind, &wiring, inputs);
        assert_eq!(dd(541, 1, 1, 0, 0, 0, 0, &e).add_fr_y, 0);
    }

    #[test]
    fn case_485_antlion_larva_cycle() {
        // TileDrawing.cs:4785-4796: (counter/5 + (y - fy/18 + (x - fx/18))) % 4 * 36.
        let w = world();
        let wind = wind();
        let wiring = Wiring::new();
        let e = env(&w, &wind, &wiring, CaseInputs::default());
        let d = dd(485, 6, 4, 18, 36, 0, 0, &e);
        assert_eq!((d.top, d.add_fr_y), (2, ((4 - 2 + 5) % 4) * 36));
        let d = dd(485, 6, 4, 18, 36, 0, 25, &e);
        assert_eq!(d.add_fr_y, ((5 + 7) % 4) * 36);
    }

    #[test]
    fn case_489_pinwheel_needs_wind_place() {
        // TileDrawing.cs:4797-4811.
        let mut w = world();
        let mut wind = wind();
        let wiring = Wiring::new();
        let e = env(&w, &wind, &wiring, CaseInputs::default());
        // Open air above the surface: spins. n32 = 4-2 = 2, n33 = 6-1 = 5.
        let d = dd(489, 6, 4, 18, 36, 0, 0, &e);
        assert_eq!((d.top, d.add_fr_y), (2, ((2 + 5) % 16) * 54));
        // Below the surface: no wind -> addFrY keeps tileFrame*38.
        let d = dd(489, 6, 40, 18, 36, 2, 0, &e);
        assert_eq!((d.top, d.add_fr_y), (2, 76));
        // Liquid in the 2x3 probe region blocks the wind. tileFrame 2 so a
        // spin would show (7*54 = 378) instead of the kept 2*38 = 76.
        set_tile(&mut w, 5, 2, 1, 10);
        let e = env(&w, &wind, &wiring, CaseInputs::default());
        assert_eq!(dd(489, 6, 4, 18, 36, 2, 0, &e).add_fr_y, 76);
        // The altitude gate alone: a fresh world (no liquid tile) with the
        // surface dropped below the anchored probe y=2 (c5266/c5267).
        let w2 = world();
        wind.world_surface = 1.0;
        let e = env(&w2, &wind, &wiring, CaseInputs::default());
        assert_eq!(dd(489, 6, 4, 18, 36, 2, 0, &e).add_fr_y, 76);
    }

    #[test]
    fn case_490_weather_vane_bob_tables() {
        // TileDrawing.cs:4812-4891.
        let w = world();
        let mut wind = wind();
        let wiring = Wiring::new();
        let mut inputs = CaseInputs::default();
        // No wind place (below surface): num12 = 0 -> addFrY 0 even at tf 5.
        let e = env(&w, &wind, &wiring, inputs);
        assert_eq!(dd(490, 2, 40, 0, 0, 5, 0, &e).add_fr_y, 0);
        // In wind, calm: bob 3 -> -1; tf 0 -> num12 = -1 -> +12 = 11 -> 396.
        inputs.weather_vane_bobframe = 3;
        let e = env(&w, &wind, &wiring, inputs);
        assert_eq!(dd(490, 2, 4, 0, 0, 0, 0, &e).add_fr_y, 11 * 36);
        // Strong wind (>0.5): bob 3 -> +1 -> 36.
        wind.speed_current = 0.8;
        let e = env(&w, &wind, &wiring, inputs);
        assert_eq!(dd(490, 2, 4, 0, 0, 0, 0, &e).add_fr_y, 36);
        // Strong wind bob 6 -> -2; tf 1 -> -1 -> 11 -> 396.
        inputs.weather_vane_bobframe = 6;
        let e = env(&w, &wind, &wiring, inputs);
        assert_eq!(dd(490, 2, 4, 0, 0, 1, 0, &e).add_fr_y, 11 * 36);
        // Calm bob 5 -> +1; tf 11 -> 12 % 12 = 0.
        wind.speed_current = 0.2;
        inputs.weather_vane_bobframe = 5;
        let e = env(&w, &wind, &wiring, inputs);
        assert_eq!(dd(490, 2, 4, 0, 0, 11, 0, &e).add_fr_y, 0);
        // The probe origin is sheet-relative: fx 36, fy 36 at (6,4) -> (4,2).
        // Strong wind bob 2 -> n13 = 2; tf 0 -> n12 = 2 -> 72. The surface
        // 3.0 passes the anchored y=2 but refuses the raw y=4, so a raw-origin
        // probe would return 0 instead of 72 (c5266).
        wind.speed_current = 0.8;
        wind.world_surface = 3.0;
        inputs.weather_vane_bobframe = 2;
        let e = env(&w, &wind, &wiring, inputs);
        assert_eq!(dd(490, 6, 4, 36, 36, 0, 0, &e).add_fr_y, 2 * 36);
        // Raw y=4 is not below the surface 3.0 -> no wind -> 0.
        assert_eq!(dd(490, 4, 4, 0, 0, 0, 0, &e).add_fr_y, 0);
    }

    #[test]
    fn case_493_golf_flag_wind_tiers() {
        // TileDrawing.cs:5316-5348.
        let w = world();
        let mut wind = wind();
        let wiring = Wiring::new();
        let e = env(&w, &wind, &wiring, CaseInputs::default());
        // Calm (<0.1): addFrY keeps the default; top 2.
        let d = dd(493, 3, 4, 18, 0, 2, 0, &e);
        assert_eq!((d.top, d.add_fr_y), (2, 76));
        // Row != 0: no animation at all.
        wind.speed_current = 0.3;
        let e = env(&w, &wind, &wiring, CaseInputs::default());
        assert_eq!(dd(493, 3, 4, 18, 18, 0, 0, &e).add_fr_y, 0);
        // Tier 1 (0.1..0.5), wind >= 0: n4 = (0/20 + (4 + 2)) % 6 = 0 -> (0+1)*36.
        let d = dd(493, 3, 4, 18, 0, 0, 0, &e);
        assert_eq!((d.top, d.add_fr_y), (2, 36));
        // Negative wind: (6 - n4) * 36.
        wind.speed_current = -0.3;
        let e = env(&w, &wind, &wiring, CaseInputs::default());
        assert_eq!(dd(493, 3, 4, 18, 0, 0, 0, &e).add_fr_y, 6 * 36);
        // Tier 2 (>=0.5): n4 = (counter/10 + 6) % 6; counter 30 -> 9%6=3 -> (3+7)*36.
        wind.speed_current = 0.9;
        let e = env(&w, &wind, &wiring, CaseInputs::default());
        assert_eq!(dd(493, 3, 4, 18, 0, 0, 30, &e).add_fr_y, 10 * 36);
        // Below the surface the wind probe fails -> num5 = 0 -> default row.
        assert_eq!(dd(493, 3, 40, 18, 0, 0, 30, &e).add_fr_y, 0);
    }

    // case_529_sea_oats_biome_and_beach / case_530_oasis_plant_biome_row
    // moved to slice A's tests in the merge dedupe (drawdata_cases_a.rs
    // pins the same C# bodies).

    #[test]
    fn case_428_pressed_plate_shifts_a_column() {
        // TileDrawing.cs:5713-5719.
        let mut w = world();
        let wind = wind();
        let mut wiring = Wiring::new();
        set_tile(&mut w, 5, 5, 428, 0);
        let e = env(&w, &wind, &wiring, CaseInputs::default());
        let d = dd(428, 5, 5, 0, 0, 0, 0, &e);
        assert_eq!((d.top, d.add_fr_x), (4, 0));
        wiring.press_plate(&mut w, 5, 5);
        let e = env(&w, &wind, &wiring, CaseInputs::default());
        assert_eq!(dd(428, 5, 5, 0, 0, 0, 0, &e).add_fr_x, 18);
        wiring.release_plate(&mut w, 5, 5);
        let e = env(&w, &wind, &wiring, CaseInputs::default());
        assert_eq!(dd(428, 5, 5, 0, 0, 0, 0, &e).add_fr_x, 0);
    }

    #[test]
    fn case_455_party_monolith_row() {
        // TileDrawing.cs:5489-5500.
        let w = world();
        let wind = wind();
        let wiring = Wiring::new();
        let mut inputs = CaseInputs::default();
        let e = env(&w, &wind, &wiring, inputs);
        let d = dd(455, 1, 1, 0, 0, 3, 0, &e);
        assert_eq!((d.top, d.add_fr_y), (2, 0));
        inputs.party_is_up = true;
        let e = env(&w, &wind, &wiring, inputs);
        assert_eq!(dd(455, 1, 1, 0, 0, 3, 0, &e).add_fr_y, 4 * 54);
        assert_eq!(dd(455, 1, 1, 0, 0, 0, 0, &e).add_fr_y, 54);
    }

    #[test]
    fn temp_animation_cases_match_the_static_fallback() {
        // 349/593/594 + 441/468: the plain `case_draw_data` passes
        // `temporary_animations = None` (the C# `GetTemporaryFrame == false`
        // path), so the arms reproduce the static arms byte-for-byte at any
        // tile_frame. Their second-switch glow rows stay slice A's.
        let w = world();
        let wind = wind();
        let wiring = Wiring::new();
        let e = env(&w, &wind, &wiring, CaseInputs::default());
        for kind in [349u16, 593, 594, 441, 468] {
            for (fx, fy) in [(0i16, 0i16), (18, 18), (36, 36), (54, 72)] {
                for tf in [0, 2, 7] {
                    assert_eq!(
                        dd(kind, 3, 7, fx, fy, tf, 0, &e),
                        base(kind, 3, 7, fx, fy, tf),
                        "kind {kind} fx {fx} fy {fy} tf {tf}"
                    );
                }
            }
        }
    }

    #[test]
    fn temp_animation_registry_drives_the_four_arms() {
        // Animation.cs:186-196 + TileDrawing.cs:5423-5448, 5552-5595:
        // 349 -> tileFrameX = 36*f + tileFrameX%36; 441/468 -> tileFrameY =
        // 38*f + tileFrameY%38; 593 -> addFrY = 18*f (raw x/y probe);
        // 594 -> addFrY = 36*f.
        let mut w = world(); // 60x60
        let wind = wind();
        let wiring = Wiring::new();
        // Tile kinds at the registry anchors (the Update tile-type check).
        set_tile(&mut w, 9, 10, 349, 0);
        set_tile(&mut w, 9, 12, 441, 0);
        set_tile(&mut w, 3, 7, 593, 0);
        set_tile(&mut w, 19, 20, 594, 0);
        let mut reg = TemporaryAnimations::new();
        // Bounds check (`Animation.cs:105`): out-of-world registrations drop.
        reg.new_temporary_animation(0, 349, -1, 10, &w);
        reg.new_temporary_animation(0, 349, 60, 10, &w);
        reg.new_temporary_animation(0, 349, 9, 10, &w); // type 0: [1,2,3,4,5]
        reg.new_temporary_animation(2, 441, 9, 12, &w); // type 2: [1,2,2,2,1]
        reg.new_temporary_animation(4, 593, 3, 7, &w); // type 4: [9,10,11]
        reg.new_temporary_animation(1, 594, 19, 20, &w); // type 1: [5,4,3,2,1]
        // Before UpdateAll the additions are still queued (`Animation.cs:135-143`).
        assert_eq!(reg.get_temporary_frame(9, 10), None);
        assert_eq!(reg.get_temporary_frame(-1, 10), None);
        reg.update_all(&w);
        let e = env(&w, &wind, &wiring, CaseInputs::default());

        // 349: cell (10, 10), fx 18 -> num62 18 -> probe (9, 10), f = 1 ->
        // frame_x_override = 36*1 + 18 = 54.
        let d = dd_anim(349, 10, 10, 18, 0, 0, 0, &e, &reg);
        assert_eq!((d.top, d.frame_x_override), (2, Some(54)));
        // No entry at the probe anchor -> the C# false path leaves the frame.
        let d = dd_anim(349, 11, 10, 18, 0, 0, 0, &e, &reg);
        assert_eq!((d.top, d.frame_x_override), (2, None));
        // 441/468: cell (10, 12), fx 18 -> num59 18 -> probe (9, 12), f = 1 ->
        // frame_y_override = 38*1 + 0 = 38.
        let d = dd_anim(441, 10, 12, 18, 0, 0, 0, &e, &reg);
        assert_eq!(d.frame_y_override, Some(38));
        let d = dd_anim(468, 10, 12, 18, 0, 0, 0, &e, &reg);
        assert_eq!(d.frame_y_override, Some(38));
        // 593: cell (3, 7) probed RAW, f = 9 -> addFrY = 18*9 = 162; fx 18
        // also takes addFrX -18 (`TileDrawing.cs:5554-5562`).
        let d = dd_anim(593, 3, 7, 18, 0, 0, 0, &e, &reg);
        assert_eq!((d.top, d.add_fr_x, d.add_fr_y), (2, -18, 162));
        // The false path at another cell keeps the fx < 18 / else rows.
        let d = dd_anim(593, 4, 8, 0, 0, 2, 0, &e, &reg);
        assert_eq!(d.add_fr_y, 2 * 18);
        let d = dd_anim(593, 4, 8, 18, 0, 2, 0, &e, &reg);
        assert_eq!((d.add_fr_x, d.add_fr_y), (-18, 0));
        // 594: cell (20, 20), fx 18 -> num28 18 -> probe (19, 20), f = 5 ->
        // addFrY = 36*5 = 180.
        let d = dd_anim(594, 20, 20, 18, 0, 0, 0, &e, &reg);
        assert_eq!((d.top, d.add_fr_x, d.add_fr_y), (2, 0, 180));

        // Type 0 has counterMax 12: updates 1..=11 keep frame 0 (f = 1 -> 54),
        // the 12th moves to frame 1 (f = 2 -> 36*2 + 18 = 90).
        for _ in 0..10 {
            reg.update_all(&w);
        }
        assert_eq!(
            dd_anim(349, 10, 10, 18, 0, 0, 0, &e, &reg).frame_x_override,
            Some(54)
        );
        reg.update_all(&w);
        assert_eq!(
            dd_anim(349, 10, 10, 18, 0, 0, 0, &e, &reg).frame_x_override,
            Some(90)
        );

        // `Animation.Update` (`Animation.cs:160-168`): a tile whose type no
        // longer matches removes the entry on the next UpdateAll.
        set_tile(&mut w, 9, 10, 0, 0);
        reg.update_all(&w);
        let e = env(&w, &wind, &wiring, CaseInputs::default());
        assert_eq!(reg.get_temporary_frame(9, 10), None);
        assert_eq!(
            dd_anim(349, 10, 10, 18, 0, 0, 0, &e, &reg).frame_x_override,
            None
        );
        assert!(reg.get_temporary_frame(9, 12).is_some(), "441 survives");
    }

    #[test]
    fn temp_animation_frame_cycle_and_removal() {
        // Animation.cs:40-100 + :158-184: type 4 (frameData [9,10,11],
        // counterMax 5, frameMax 3) advances every 5 ticks and removes itself
        // when the last frame wraps.
        let mut w = world();
        set_tile(&mut w, 4, 4, 593, 0);
        let mut reg = TemporaryAnimations::new();
        reg.new_temporary_animation(4, 593, 4, 4, &w);
        // The first update_all inserts AND ticks (`Animation.cs:144-147`).
        for _ in 0..4 {
            reg.update_all(&w);
        }
        assert_eq!(reg.get_temporary_frame(4, 4), Some(9));
        reg.update_all(&w);
        assert_eq!(reg.get_temporary_frame(4, 4), Some(10));
        for _ in 0..4 {
            reg.update_all(&w);
        }
        assert_eq!(reg.get_temporary_frame(4, 4), Some(10));
        reg.update_all(&w);
        assert_eq!(reg.get_temporary_frame(4, 4), Some(11));
        for _ in 0..4 {
            reg.update_all(&w);
        }
        assert_eq!(reg.get_temporary_frame(4, 4), Some(11));
        reg.update_all(&w);
        assert_eq!(reg.get_temporary_frame(4, 4), None, "frameMax wrap removes");
        // A following tick with the entry already gone is harmless.
        reg.update_all(&w);
        assert_eq!(reg.get_temporary_frame(4, 4), None);
    }

    /// A07-0251 / `TileDrawing.cs:5428-5446`: the 349/441/468/593/594 draw
    /// cases read `Animation.GetTemporaryFrame`, ticked every world step, so
    /// the registry frames ride the G6 `WorldFrameKey` via `anim_key()`.
    #[test]
    fn a07_0251_temporary_animations_anim_key_tracks_frame_data() {
        let mut w = world();
        set_tile(&mut w, 4, 4, 593, 0);
        let mut reg = TemporaryAnimations::new();
        assert_eq!(reg.anim_key(), 0, "empty registry contributes nothing");
        reg.new_temporary_animation(4, 593, 4, 4, &w);
        assert_eq!(reg.anim_key(), 0, "queued addition is not in the dictionary yet");
        // Type 4: counterMax 5, frameData [9,10,11]; 4 updates -> frame 0.
        for _ in 0..4 {
            reg.update_all(&w);
        }
        assert_eq!(reg.get_temporary_frame(4, 4), Some(9));
        let k0 = reg.anim_key();
        assert_ne!(k0, 0, "live entry contributes");
        assert_eq!(k0, reg.anim_key(), "same frame keeps the key");
        // Counters 5..8: the 5th update advances to frame 1 (data 10).
        for _ in 0..4 {
            reg.update_all(&w);
        }
        assert_eq!(reg.get_temporary_frame(4, 4), Some(10));
        let k1 = reg.anim_key();
        assert_ne!(k1, k0, "a frame_data change must change the key");
        // Run the cycle out: frameMax wrap removes the entry -> back to 0.
        for _ in 0..20 {
            reg.update_all(&w);
        }
        assert_eq!(reg.get_temporary_frame(4, 4), None);
        assert_eq!(reg.anim_key(), 0, "removed entry returns to zero");
        // The G6 key construction mixes this hash into the `tile_anim` slot
        // when a 349/441/468/593/594 cell is active in the view rect.
        let draw = include_str!("app/frame/draw.rs");
        assert!(
            draw.contains("let temp = self.temporary_animations.anim_key();")
                && draw.contains("matches!(t.kind, 349 | 441 | 468 | 593 | 594)"),
            "draw.rs folds temporary_animations.anim_key() into the frame key"
        );
    }

    #[test]
    fn neutral_inputs_reproduce_the_vanilla_t0_static_state() {
        // With counter 0, no wind, no party, no plates, time 0 and no
        // player, the wind/party/plate/temp-animation cases equal the
        // static table; the position-driven cycles (453/456/485/507/508/
        // 541/579/719) intentionally differ — they are the ported
        // engine parts (per-case tests above pin their exact values).
        let w = world();
        let mut wind = wind();
        wind.world_surface = 0.0; // nothing blows -> 489/490/493 take the calm path
        let wiring = Wiring::new();
        let e = env(&w, &wind, &wiring, CaseInputs::default());
        for kind in [489u16, 490, 493, 428, 455, 349, 593, 594] {
            assert_eq!(
                dd(kind, 3, 7, 18, 36, 0, 0, &e),
                base(kind, 3, 7, 18, 36, 0),
                "kind {kind}"
            );
        }
    }
}
