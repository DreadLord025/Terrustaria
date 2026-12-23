//! W4-g85 — the shadow orb / crimson heart draw slice: wired helper bodies
//! (`emit_entry_gate`, `spelunker_light_lift`, `orb_break_burst`) plus the
//! orb-family witnesses that are superseded by `tile_draw_particles.rs`.
//!
//! The orb family's draw-side behaviour splits across three C# sites, all
//! keyed on the SAME break-stage bit — `frameX >= 36` (the crimson heart
//! half of the sheet; `WorldGen.AddShadowOrb` writes `+36` for
//! `crimsonHeart`, `WorldGen.cs:32405-32426`):
//!
//! 1. **The glow pulse** — `TileLightScanner.cs:2985-3003`: the per-tile
//!    `FastRandom.Next(-5, 6) * 0.0025f` jitter, purple `(0.31+n, 0.1,
//!    0.44+2n)` for the orb stage, orange `(0.5+2n, 0.2+n, 0.1)` for the
//!    heart stage. ALREADY LANDED in `tr_core::tile_light::scanner`
//!    (`misc_lights`, the `26 | 31 | 695 | 696` arm); this slice adds the
//!    stage/draw-census witnesses there, NOT a second copy.
//! 2. **The ambient draw dust** — `TileDrawing.DrawTiles_EmitParticles`
//!    (`TileDrawing.cs:7478-7490`): the `(31 || 696) && _rand.Next(20) == 0`
//!    arm — heart stage spawns dust 5 with `velocity.Y = 0`,
//!    `velocity.X *= 0.3`; orb stage spawns dust 14; both alpha 100.
//!    [`orb_ambient_dust`] ports it verbatim.
//! 3. **The hammer-break stages** — `WorldGen.KillTile`'s dust loop
//!    (`WorldGen.cs:64328-64332`) → `KillTile_GetTileDustAmount`
//!    (`:67239-67244`, the default 3-fail / 10-break counts) →
//!    `KillTile_MakeTileDust`'s stage arm (`:69712-69715`): heart stage
//!    dust 5 (NO draw), orb stage `genRand.Next(2) != 0 ? 1 : 14` (one
//!    `Main.rand` draw — `genRand` IS `Main.rand`, `WorldGen.cs:4349`),
//!    then the plain `Dust.NewDust(pos, 16, 16, num)` tail (`:69922`,
//!    alpha 0, scale 1 — none of the special spawn arms match 31/696).
//!    [`orb_break_dust_type`] / [`orb_break_burst`] port the family slice.
//!
//! Plus the ore-shine sparkle colour rows the family owns in the same
//! `DrawTiles_EmitParticles` tail (`:7556-7673`): the Heart 12 red and the
//! ManaCrystal 639 blue ([`orb_shine_sparkle`]). Census pin: the C# colour
//! line `:7655` also lists 665 (LifeCrystalBoulder), but
//! `Main.tileShine[665]` is never written (only `[12] = 300`
//! `Main.cs:7804` and `[639] = 300` `Main.cs:9938`), so the `:7556` gate
//! `tileShine[type] > 0` never admits 665 — the colour row is dead code.
//!
//! **WIRING STATE (updated 2026-12-18, F557).**
//! * WIRED helpers:
//!   - [`emit_entry_gate`] — `render/tiles.rs::draw_tiles` calls it at the
//!     `DrawSingleTile` emit slot for every drawn tile (`tiles.rs:2131`),
//!     porting `_isActiveAndNotPaused && (!Lighting.UpdateEveryFrame ||
//!     new FastRandom(Main.TileFrameSeed).WithModifier(tileX, tileY)
//!     .Next(4) == 0)` (`TileDrawing.cs:974-977`). The whole
//!     `DrawTiles_EmitParticles` battery it gates is `tile_draw_particles.rs`.
//!   - [`spelunker_light_lift`] — `render/tiles.rs:1551` lifts the RAW cell
//!     light (R→200, G→170, B untouched; `TileDrawing.cs:930-937`) before
//!     the actuation ghost. The canonical gate is the full-set
//!     `tr_render::animated_tiles::is_tile_spelunkable` (`TileDrawing.cs:928`),
//!     not [`spelunker_family`].
//!   - [`orb_break_burst`] — the hammer FAIL-tick half IS wired:
//!     `world_sim/editing.rs::orb_hammer_fail_dust` (`editing.rs:1673`,
//!     called at `editing.rs:1884`) calls `orb_break_burst(..., fail: true)`
//!     for 31/696 (3 dusts, `KillTile_GetTileDustAmount` default fail arm,
//!     `WorldGen.cs:67239-67244`). The break-tick 10-dust half rides
//!     `world_dust_tile::tile_break_burst` (`editing.rs:10495` inside
//!     `break_tile_inner`, `fail: false`), whose
//!     `worldgen_dust_tile.rs:1397-1407` carries the same `25 | 31 | 696`
//!     stage arm (`WorldGen.cs:69712-69715`).
//!     The full `KillTile` dust loop is `WorldGen.cs:64328-64332`, the plain
//!     `Dust.NewDust` tail `WorldGen.cs:69922`. The `fail: false` branch of
//!     [`orb_break_burst`] is exercised only by the witnesses here.
//! * SUPERSEDED / TEST-ONLY witnesses (no non-test caller):
//!   - [`orb_ambient_dust`] and [`orb_shine_sparkle`] — the production
//!     `DrawTiles_EmitParticles` battery lives in `tile_draw_particles.rs`:
//!     `ambient_dust_tail` carries the `(31 || 696) && Next(20) == 0` arm
//!     (`tile_draw_particles.rs:1460-1468`, `TileDrawing.cs:7478-7490`), and
//!     `shine_arm` carries the `tileShine > 0` gate + the 12/639 colour rows
//!     (`TileDrawing.cs:7556-7673`). The copies here stay as the verbatim
//!     W4-g85 orb-family witnesses.
//!   - [`spelunker_family`] and [`spelunker_dust`] — superseded by the
//!     canonical `is_tile_spelunkable` and the `SPELUNKER_DUST_GATE` roll in
//!     `render/tiles.rs:2007`; the narrow 12/639 predicates survive only as
//!     witnesses.
//! * RNG: the production battery and the break seam ride `leaf_rng`
//!   (`FastRandom(sparkle_seed ^ golden)`, the documented `_rand` stand-in)
//!   and the client's `frame_rng` clone (the S1-E-1 `Main.rand` stand-in);
//!   the helper bodies here keep the `DustRng` seam for drop-in reuse.
//! * Keep-one boundaries (docs/research/W4-g85-orb-draw.md): the production
//!   bodies are `tile_draw_particles.rs` (emitters) and
//!   `world_dust_tile.rs` (break dust table); this module is the orb-family
//!   verbatim subset / witness layer.
//!
//! **RNG census (S1-A-10, two streams kept separate).** The ambient gate
//! `Next(20)` and the shine `Next(300)` ride `TileDrawing._rand` (a
//! `UnifiedRandom`, `TileDrawing.cs:191`); every `Dust.NewDust` internal
//! and the break arm's `Next(2)` ride `Main.rand`. The glow pulse's
//! `Next(-5, 6)` rides the scanner's per-tile `FastRandom` — a THIRD
//! stream, never mixed. Code-only mode: witnesses WRITTEN NOT RUN.
#![allow(dead_code)] // orb_ambient_dust/orb_shine_sparkle/spelunker_family/spelunker_dust are test-only witnesses (see module doc).

use glam::Vec2;
use tr_core::World;
use tr_core::particles::{Color, DustPool, DustRng, SpawnCtx};

/// The `DrawTiles_EmitParticles` entry gate (`TileDrawing.cs:974-977`):
/// `_isActiveAndNotPaused && (!Lighting.UpdateEveryFrame ||
/// new FastRandom(Main.TileFrameSeed).WithModifier(tileX, tileY)
/// .Next(4) == 0)`. `update_every_frame` is `Lighting.UpdateEveryFrame`
/// (`Lighting.cs:77-87`: `!RenderTargetsRequired && !NotRetro` — true only
/// in Retro/Trippy at zoom 1); the quarter-roll is a FRESH per-tile
/// `FastRandom` derivation (no stream advance — the modifier XORs into a
/// copy, `FastRandom.cs:27-32`), so a miss costs nothing on any stream.
/// `tile_frame_seed` is `Main.TileFrameSeed` (the port's
/// `flame::tile_frame_seed_at(anim_time)`).
pub(crate) fn emit_entry_gate(
    active_and_not_paused: bool,
    update_every_frame: bool,
    tile_frame_seed: u64,
    x: i32,
    y: i32,
) -> bool {
    active_and_not_paused
        && (!update_every_frame
            || tr_core::tile_light::FastRandom::new(tile_frame_seed)
                .with_modifier(x, y)
                .next(4)
                == 0)
}

/// The `_rand` gate adapter: the port's per-rebuild `leaf_rng`
/// (`FastRandom`, the documented `TileDrawing._rand` stand-in —
/// `render/tiles.rs:330-334`) fed to the slice's `DustRng` seam. One
/// `Next` conversion per draw, no new stream instance (S1-E-1).
pub(crate) struct GateRand<'a>(pub &'a mut tr_core::tile_light::FastRandom);

impl DustRng for GateRand<'_> {
    fn next_max(&mut self, max: i32) -> i32 {
        self.0.next(max)
    }
    fn next_range(&mut self, min: i32, max: i32) -> i32 {
        self.0.next_range(min, max)
    }
    fn next_float(&mut self) -> f32 {
        self.0.next_float()
    }
}

/// The spelunker pre-entry arm's FAMILY gate — the orb-family slice of
/// `Main.IsTileSpelunkable` (`Main.cs:22202-22217`): the `tileSpelunker`
/// bitset carries 12 (`Main.cs:9710`) and 639 (`:9937`) but NOT 31/696
/// (the orbs themselves are not treasure-highlighted), and the 185/186
/// frame exceptions (`:22208-22215`) are outside the family.
///
/// SUPERSEDED / TEST-ONLY: the `draw_tiles` pass now uses the canonical
/// full-set `tr_render::animated_tiles::is_tile_spelunkable` (c1-tile-glow
/// J1-4) for both the lift and the `Next(60)` roll; this narrow predicate
/// survives only as the W4-g85 witness/reference (its tests pin 12/639).
#[allow(dead_code)]
pub(crate) fn spelunker_family(kind: u16) -> bool {
    matches!(kind, 12 | 639)
}

/// The spelunker light lift (`TileDrawing.cs:928-937`): the buff-active
/// cell's `tileLight.R` floors at 200 and `.G` at 170 — `.B` is NOT
/// touched (the C# has no B clause, unlike the dangerSense arm's 50).
/// Runs BEFORE the emit battery and the actuation ghost (`GetFinalLight`
/// `:4394-4420` applies `actColor` AFTER the lift), on the RAW cell light.
/// The port's f32 light is the byte/255 scale; values already above the
/// floor pass through unchanged (the C# `<` compare).
// c20886: `draw_tiles` now feeds the brightness-applied bytes to the shared
// `vision_changer_light` byte floor, so this raw-space f32 lift is test-only.
#[allow(dead_code)]
pub(crate) fn spelunker_light_lift(light: [f32; 3]) -> [f32; 3] {
    [
        light[0].max(200.0 / 255.0),
        light[1].max(170.0 / 255.0),
        light[2],
    ]
}

/// The spelunker sparkle (`TileDrawing.cs:938-944`), the family slice:
/// `_isActiveAndNotPaused && _rand.Next(60) == 0` → dust 204 at the cell,
/// alpha 150, scale 0.3, then `fadeIn = 1`, `velocity *= 0.1`,
/// `noLight = true`. NO `noGravity` (the dangerSense arm `:925` sets it;
/// this one does not). The `Next(60)` rides `TileDrawing._rand` and is
/// drawn once per spelunkable cell per frame while the buff stands —
/// OUTSIDE the `:974` emit entry gate (the arm precedes it in
/// `DrawSingleTile`), so a paused frame draws nothing but an unpaused
/// miss still consumes the draw. The caller gates on
/// `findTreasure && is_tile_spelunkable(kind, frame_x, frame_y)` BEFORE
/// calling (the C# `:920` test order: the flag first, the type test second —
/// neither draws).
///
/// SUPERSEDED / TEST-ONLY: the `draw_tiles` pass now rolls the same
/// `_rand.Next(60)` inside the shared `vision_changer_light` chain on the
/// canonical full set (c1-tile-glow J1-4); this helper survives as the
/// W4-g85 witness/reference.
#[allow(dead_code)]
pub(crate) fn spelunker_dust(
    rand: &mut impl DustRng,
    main_rand: &mut impl DustRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
    i: i32,
    j: i32,
) -> bool {
    // `:938` — the gate draws exactly once per admitted cell.
    if rand.next_max(60) != 0 {
        return false;
    }
    // `:940-943` — dust 204, alpha 150, scale 0.3, then the three tweaks.
    let pos = Vec2::new((i * 16) as f32, (j * 16) as f32);
    let n = dust.new_dust(
        main_rand, ctx, world, pos, 16, 16, 204, 0.0, 0.0, 150, Color::default(), 0.3,
    );
    let d = dust.slot_mut(n);
    d.fade_in = 1.0;
    d.velocity *= 0.1;
    d.no_light = true;
    true
}

/// The break-stage bit shared by all three sites: `Some(true)` = the
/// crimson heart half (`frameX >= 36`), `Some(false)` = the shadow orb
/// half, `None` = not the orb family. `TileDrawing.cs:7480`,
/// `TileLightScanner.cs:2989`, `WorldGen.cs:69714`; the sheet layout is
/// `AddShadowOrb`'s `num += 36` (`WorldGen.cs:32405-32426`). The replica
/// 696 shares the 31 sheet (`Main.tileFrame[696] = Main.tileFrame[31]`,
/// `Main.cs:18868`). The altar pair 26/695 uses the SAME shape with a
/// `>= 54` threshold — that is the g86 lane, NOT this one.
pub(crate) fn orb_break_stage(kind: u16, frame_x: i16) -> Option<bool> {
    match kind {
        31 | 696 => Some(frame_x >= 36),
        _ => None,
    }
}

/// `DrawTiles_EmitParticles`' orb arm (`TileDrawing.cs:7478-7490`),
/// verbatim. `rand` is `TileDrawing._rand` (the gate stream),
/// `main_rand` is `Main.rand` (the `NewDust` internals). Returns whether
/// the gate hit (a spawn was attempted — a pool refusal still returns
/// true, the C# writes the sentinel slot either way).
///
/// The caller runs this at the arm's else-if chain position; for orb
/// kinds the preceding 22/23/24/32/25/112 arms draw NOTHING (their type
/// tests fail before the `&&` gate, `:7462-7477`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn orb_ambient_dust(
    rand: &mut impl DustRng,
    main_rand: &mut impl DustRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
    i: i32,
    j: i32,
    kind: u16,
    frame_x: i16,
) -> bool {
    let Some(heart) = orb_break_stage(kind, frame_x) else {
        return false;
    };
    // `:7478` — the gate draws exactly once per orb cell per emit tick.
    if rand.next_max(20) != 0 {
        return false;
    }
    let pos = Vec2::new((i * 16) as f32, (j * 16) as f32);
    if heart {
        // `:7482-7484` — dust 5, alpha 100, then the velocity clamp.
        let n = dust.new_dust(
            main_rand, ctx, world, pos, 16, 16, 5, 0.0, 0.0, 100, Color::default(), 1.0,
        );
        let d = dust.slot_mut(n);
        d.velocity.y = 0.0;
        d.velocity.x *= 0.3;
    } else {
        // `:7488` — dust 14, alpha 100, no tweak.
        dust.new_dust(
            main_rand, ctx, world, pos, 16, 16, 14, 0.0, 0.0, 100, Color::default(), 1.0,
        );
    }
    true
}

/// The shine-arm slice for the Heart 12 / ManaCrystal 639
/// (`TileDrawing.cs:7556-7575` gate + `:7655-7662` colours + `:7671-7672`
/// spawn). `light` is the cell's `tileLight` BYTES (the C# compares
/// `<= 20` per channel). Both kinds carry `Main.tileShine = 300`
/// (`Main.cs:7804` / `:9938`); 665's colour row is dead (see the module
/// doc census pin) and every other kind is out of this slice.
///
/// Draw order: the dark-light early return draws NOTHING (`:7558-7561`);
/// `num42 = max(R,G,B) / 30` is integer arithmetic (`:7562-7571`); the
/// `Next(300)` is drawn BEFORE the `>= num42` miss test (`:7572` — a miss
/// still consumes the draw); 12/639 have no frame-window terms.
#[allow(clippy::too_many_arguments)]
pub(crate) fn orb_shine_sparkle(
    rand: &mut impl DustRng,
    main_rand: &mut impl DustRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
    i: i32,
    j: i32,
    kind: u16,
    light: Color,
) -> bool {
    // `:7556` — `Main.tileShine[typeCache] > 0`; the family's live rows.
    let shine = match kind {
        12 | 639 => 300,
        _ => return false,
    };
    // `:7558-7561` — the dark early return, zero draws.
    if light.r <= 20 && light.b <= 20 && light.g <= 20 {
        return false;
    }
    // `:7562-7571` — the byte max, then the INTEGER /30.
    let num42 = light.r.max(light.g).max(light.b) as i32 / 30;
    // `:7572` — the roll FIRST; `>=` misses (strict spawn below).
    if rand.next_max(shine) >= num42 {
        return false;
    }
    // `:7655-7662` — Heart red, ManaCrystal blue (alpha 255).
    let color = if kind == 12 {
        Color::new(255, 0, 0, 255)
    } else {
        Color::new(0, 0, 255, 255)
    };
    // `:7671-7672` — dust 43, alpha 254, scale 0.5, velocity zeroed.
    let pos = Vec2::new((i * 16) as f32, (j * 16) as f32);
    let n = dust.new_dust(
        main_rand, ctx, world, pos, 16, 16, 43, 0.0, 0.0, 254, color, 0.5,
    );
    dust.slot_mut(n).velocity *= 0.0;
    true
}

/// `KillTile_MakeTileDust`'s orb stage arm (`WorldGen.cs:69712-69715`,
/// the 31/696 half — the shared type-25 ebonstone clause is d54's):
/// heart stage → dust 5 with NO RNG draw; orb stage → one
/// `genRand.Next(2)` (`Main.rand`, `WorldGen.cs:4349`), non-zero → 1,
/// zero → 14. No earlier/later arm in the `:67327-69922` table rewrites
/// 31/696 (census: the only mentions are `:69712`/`:69714`).
pub(crate) fn orb_break_dust_type(
    kind: u16,
    frame_x: i16,
    main_rand: &mut impl DustRng,
) -> Option<i32> {
    let heart = orb_break_stage(kind, frame_x)?;
    Some(if heart {
        5
    } else if main_rand.next_max(2) != 0 {
        1
    } else {
        14
    })
}

/// The hammer-break dust burst: `KillTile`'s loop
/// (`WorldGen.cs:64328-64332`) over `KillTile_GetTileDustAmount`'s
/// default arm (`:67239-67244` — fail 3, break 10; 31/696 have no special
/// count row), each iteration the stage type above then the PLAIN
/// `Dust.NewDust(pos, 16, 16, num)` tail (`:69922` — alpha 0, scale 1,
/// default colour; none of the `:69840-69921` special arms match the
/// family). Every draw rides `Main.rand` in C# order: per dust the
/// stage `Next(2)` (orb only) THEN the `NewDust` internals. Returns the
/// dust count spawned (0 for non-family kinds).
#[allow(clippy::too_many_arguments)]
pub(crate) fn orb_break_burst(
    main_rand: &mut impl DustRng,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
    i: i32,
    j: i32,
    kind: u16,
    frame_x: i16,
    fail: bool,
) -> i32 {
    if orb_break_stage(kind, frame_x).is_none() {
        return 0;
    }
    let count = if fail { 3 } else { 10 };
    let pos = Vec2::new((i * 16) as f32, (j * 16) as f32);
    for _ in 0..count {
        let ty = orb_break_dust_type(kind, frame_x, main_rand).unwrap();
        dust.new_dust(
            main_rand, ctx, world, pos, 16, 16, ty, 0.0, 0.0, 0, Color::default(), 1.0,
        );
    }
    count
}

// ---------------------------------------------------------------------------
// Witnesses (W4-g85 code-only round — WRITTEN NOT RUN).
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use tr_core::unified_random::UnifiedRandom;

    /// A scripted `_rand`: records every gate draw, replays fixed values.
    struct ScriptRand {
        values: std::collections::VecDeque<i32>,
        draws: Vec<i32>,
    }

    impl ScriptRand {
        fn new(values: &[i32]) -> Self {
            Self { values: values.iter().copied().collect(), draws: Vec::new() }
        }
    }

    impl DustRng for ScriptRand {
        fn next_max(&mut self, max: i32) -> i32 {
            self.draws.push(max);
            self.values.pop_front().expect("script exhausted")
        }
        fn next_range(&mut self, _min: i32, _max: i32) -> i32 {
            panic!("the gate stream never draws ranges in this slice")
        }
        fn next_float(&mut self) -> f32 {
            panic!("the gate stream never draws floats in this slice")
        }
    }

    fn ctx() -> SpawnCtx {
        SpawnCtx {
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(4000.0, 4000.0),
            max_dust_to_draw: 6000,
            ..Default::default()
        }
    }

    fn world() -> World {
        World::new("t".into(), 64, 64)
    }

    #[test]
    fn stage_bit_is_the_36px_sheet_half() {
        // WorldGen.cs:32405-32426 (+36 crimson at :32424), TileDrawing.cs:7480.
        assert_eq!(orb_break_stage(31, 0), Some(false));
        assert_eq!(orb_break_stage(31, 18), Some(false));
        assert_eq!(orb_break_stage(31, 36), Some(true));
        assert_eq!(orb_break_stage(31, 54), Some(true));
        assert_eq!(orb_break_stage(696, 0), Some(false));
        assert_eq!(orb_break_stage(696, 36), Some(true));
        // The altar pair (>= 54) is g86's lane; 12/639 are not stages.
        assert_eq!(orb_break_stage(26, 54), None);
        assert_eq!(orb_break_stage(695, 54), None);
        assert_eq!(orb_break_stage(12, 0), None);
        assert_eq!(orb_break_stage(639, 0), None);
    }

    #[test]
    fn ambient_gate_draws_once_and_a_miss_spawns_nothing() {
        let w = world();
        let mut pool = DustPool::new();
        let mut gate = ScriptRand::new(&[7]); // Next(20) != 0
        let mut main = UnifiedRandom::new(5);
        let mirror = main.clone();
        assert!(!orb_ambient_dust(
            &mut gate, &mut main, &mut pool, &ctx(), &w, 4, 4, 31, 0,
        ));
        assert_eq!(gate.draws, vec![20], "exactly one Next(20)");
        assert_eq!(main, mirror, "a gate miss draws zero Main.rand");
        assert!(!pool.slot(0).active);
        // A non-family kind draws NOTHING (the type test precedes the gate).
        let mut gate2 = ScriptRand::new(&[]);
        assert!(!orb_ambient_dust(
            &mut gate2, &mut main, &mut pool, &ctx(), &w, 4, 4, 26, 0,
        ));
        assert!(gate2.draws.is_empty());
    }

    #[test]
    fn ambient_heart_stage_clamps_the_dust5_velocity() {
        let w = world();
        let mut gate = ScriptRand::new(&[0]);
        let mut main = UnifiedRandom::new(5);
        // The mirror spawns the SAME plain dust 5 with a cloned stream.
        let mut mirror_pool = DustPool::new();
        let mut mirror_rand = main.clone();
        mirror_pool.new_dust(
            &mut mirror_rand, &ctx(), &w, Vec2::new(64.0, 64.0),
            16, 16, 5, 0.0, 0.0, 100, Color::default(), 1.0,
        );
        let mut pool = DustPool::new();
        assert!(orb_ambient_dust(
            &mut gate, &mut main, &mut pool, &ctx(), &w, 4, 4, 31, 36,
        ));
        let d = pool.slot(0);
        let m = mirror_pool.slot(0);
        assert_eq!(d.dust_type, 5);
        assert_eq!(d.alpha, 100);
        assert_eq!(d.velocity.y, 0.0, ":7483 velocity.Y = 0");
        assert_eq!(d.velocity.x, m.velocity.x * 0.3, ":7484 velocity.X *= 0.3");
        assert_eq!(main, mirror_rand, "the clamp adds no draws");
    }

    #[test]
    fn ambient_orb_stage_is_plain_dust14_alpha100() {
        let w = world();
        let mut gate = ScriptRand::new(&[0]);
        let mut main = UnifiedRandom::new(5);
        let mut mirror_pool = DustPool::new();
        let mut mirror_rand = main.clone();
        mirror_pool.new_dust(
            &mut mirror_rand, &ctx(), &w, Vec2::new(64.0, 64.0),
            16, 16, 14, 0.0, 0.0, 100, Color::default(), 1.0,
        );
        let mut pool = DustPool::new();
        assert!(orb_ambient_dust(
            &mut gate, &mut main, &mut pool, &ctx(), &w, 4, 4, 696, 18,
        ));
        let d = pool.slot(0);
        assert_eq!(d.dust_type, 14);
        assert_eq!(d.alpha, 100);
        assert_eq!(d.velocity, mirror_pool.slot(0).velocity, "no tweak (:7488)");
        assert_eq!(main, mirror_rand);
    }

    #[test]
    fn shine_dark_light_returns_before_any_draw() {
        let w = world();
        let mut pool = DustPool::new();
        let mut gate = ScriptRand::new(&[]);
        let mut main = UnifiedRandom::new(9);
        let mirror = main.clone();
        // :7558 — all channels <= 20 (the boundary itself is dark).
        assert!(!orb_shine_sparkle(
            &mut gate, &mut main, &mut pool, &ctx(), &w, 4, 4, 12,
            Color::new(20, 20, 20, 255),
        ));
        assert!(gate.draws.is_empty());
        assert_eq!(main, mirror);
        // One channel above 20 opens the gate; 200/30 = 6 > roll 0.
        let mut gate2 = ScriptRand::new(&[0]);
        assert!(orb_shine_sparkle(
            &mut gate2, &mut main, &mut pool, &ctx(), &w, 4, 4, 12,
            Color::new(200, 0, 0, 255),
        ));
        assert_eq!(gate2.draws, vec![300]);
    }

    #[test]
    fn shine_roll_is_drawn_before_the_miss_test() {
        let w = world();
        let mut pool = DustPool::new();
        let mut main = UnifiedRandom::new(9);
        // max 255 → num42 = 255/30 = 8; a roll of 8 MISSES (>=), but draws.
        let mut gate = ScriptRand::new(&[8]);
        let mirror = main.clone();
        assert!(!orb_shine_sparkle(
            &mut gate, &mut main, &mut pool, &ctx(), &w, 4, 4, 639,
            Color::new(255, 255, 255, 255),
        ));
        assert_eq!(gate.draws, vec![300], "the miss still consumes Next(300)");
        assert_eq!(main, mirror, "a miss spawns no dust");
        // A roll of 7 spawns.
        let mut gate2 = ScriptRand::new(&[7]);
        assert!(orb_shine_sparkle(
            &mut gate2, &mut main, &mut pool, &ctx(), &w, 4, 4, 639,
            Color::new(255, 255, 255, 255),
        ));
    }

    #[test]
    fn shine_colours_heart_red_mana_blue_dust43() {
        let w = world();
        for (kind, want) in [(12u16, Color::new(255, 0, 0, 255)), (639, Color::new(0, 0, 255, 255))] {
            let mut pool = DustPool::new();
            let mut gate = ScriptRand::new(&[0]);
            let mut main = UnifiedRandom::new(3);
            assert!(orb_shine_sparkle(
                &mut gate, &mut main, &mut pool, &ctx(), &w, 4, 4, kind,
                Color::new(200, 200, 200, 255),
            ));
            let d = pool.slot(0);
            assert_eq!(d.dust_type, 43);
            assert_eq!(d.alpha, 254);
            assert_eq!(d.color, want);
            assert_eq!(d.velocity, Vec2::ZERO, ":7672 velocity *= 0");
            // scale 0.5: the base roll is 1 + Next(-20,21)*0.01, times 0.5
            // (f32 rounding can land a hair past the exact endpoints).
            assert!(d.scale <= 0.61 && d.scale >= 0.39, "scale band ×0.5: {}", d.scale);
        }
    }

    #[test]
    fn shine_665_is_dead_code_tile_shine_never_written() {
        // Census pin: Main.tileShine[665] has no write (only [12]=300
        // Main.cs:7804, [639]=300 :9938) — the :7655 colour row for 665
        // is unreachable through the :7556 gate.
        let w = world();
        let mut pool = DustPool::new();
        let mut gate = ScriptRand::new(&[]);
        let mut main = UnifiedRandom::new(3);
        let mirror = main.clone();
        assert!(!orb_shine_sparkle(
            &mut gate, &mut main, &mut pool, &ctx(), &w, 4, 4, 665,
            Color::new(255, 255, 255, 255),
        ));
        assert!(gate.draws.is_empty());
        assert_eq!(main, mirror);
    }

    #[test]
    fn break_type_heart_draws_nothing_orb_draws_one_next2() {
        // WorldGen.cs:69714 — the ternary's heart branch skips the draw.
        let mut main = UnifiedRandom::new(11);
        let mirror = main.clone();
        assert_eq!(orb_break_dust_type(31, 36, &mut main), Some(5));
        assert_eq!(orb_break_dust_type(696, 54, &mut main), Some(5));
        assert_eq!(main, mirror, "the heart stage is draw-free");
        // Orb stage: one Next(2) on Main.rand (genRand alias, :4349).
        let mut gate = ScriptRand::new(&[1, 0]);
        assert_eq!(orb_break_dust_type(31, 0, &mut gate), Some(1));
        assert_eq!(orb_break_dust_type(31, 18, &mut gate), Some(14));
        assert_eq!(gate.draws, vec![2, 2]);
        assert_eq!(orb_break_dust_type(12, 0, &mut gate), None);
    }

    #[test]
    fn break_burst_counts_fail3_break10_and_stream_order() {
        let w = world();
        // Heart: 3 fail dusts, all type 5, ZERO stage draws — the pool
        // stream must equal a mirror replaying 3 plain NewDust calls.
        let mut pool = DustPool::new();
        let mut main = UnifiedRandom::new(7);
        assert_eq!(orb_break_burst(&mut main, &mut pool, &ctx(), &w, 4, 4, 31, 36, true), 3);
        let mut mirror_pool = DustPool::new();
        let mut mirror = UnifiedRandom::new(7);
        for _ in 0..3 {
            mirror_pool.new_dust(
                &mut mirror, &ctx(), &w, Vec2::new(64.0, 64.0),
                16, 16, 5, 0.0, 0.0, 0, Color::default(), 1.0,
            );
        }
        assert_eq!(main, mirror, "heart burst = 3 plain NewDust, no stage draws");
        for k in 0..3 {
            assert_eq!(pool.slot(k).dust_type, 5);
            assert_eq!(pool.slot(k).alpha, 0, ":69922 plain tail alpha 0");
            assert_eq!(pool.slot(k).position, mirror_pool.slot(k).position);
        }
        // Orb break: 10 dusts, each preceded by one Next(2) — the stream
        // diverges from the plain mirror by exactly 10 draws.
        let mut pool2 = DustPool::new();
        let mut main2 = UnifiedRandom::new(7);
        assert_eq!(orb_break_burst(&mut main2, &mut pool2, &ctx(), &w, 4, 4, 31, 0, false), 10);
        let active = pool2.slots().iter().filter(|d| d.active).count();
        assert_eq!(active, 10);
        for d in pool2.slots().iter().take(10) {
            assert!(d.dust_type == 1 || d.dust_type == 14, "orb stage types only");
        }
        // Non-family: nothing, no draws.
        let mut main3 = UnifiedRandom::new(7);
        let m3 = main3.clone();
        let mut pool3 = DustPool::new();
        assert_eq!(orb_break_burst(&mut main3, &mut pool3, &ctx(), &w, 4, 4, 26, 0, true), 0);
        assert_eq!(main3, m3);
    }

    #[test]
    fn entry_gate_pause_and_mode_arms() {
        // TileDrawing.cs:974 — `_isActiveAndNotPaused` gates the whole
        // thing; a paused/menu frame never emits.
        assert!(!emit_entry_gate(false, false, 0x1234, 10, 20));
        assert!(!emit_entry_gate(false, true, 0x1234, 10, 20));
        // `!Lighting.UpdateEveryFrame` — every frame emits, no roll.
        assert!(emit_entry_gate(true, false, 0x1234, 10, 20));
        assert!(emit_entry_gate(true, false, 0, 0, 0));
    }

    #[test]
    fn entry_gate_quarter_roll_is_the_per_tile_fast_random_recipe() {
        // The gate's roll is `FastRandom(TileFrameSeed).WithModifier(x,y)
        // .Next(4) == 0` — a fresh derivation per cell, no stream advance:
        // repeat calls agree, neighbours differ, ~1/4 of cells admit.
        let seed = tr_core::flame::tile_frame_seed_at(37.0);
        let mut admits = 0;
        for x in 0..64 {
            for y in 0..64 {
                let want = tr_core::tile_light::FastRandom::new(seed)
                    .with_modifier(x, y)
                    .next(4)
                    == 0;
                assert_eq!(emit_entry_gate(true, true, seed, x, y), want);
                // Deterministic: the derivation is pure (no stream state).
                assert_eq!(
                    emit_entry_gate(true, true, seed, x, y),
                    emit_entry_gate(true, true, seed, x, y),
                );
                admits += i32::from(want);
            }
        }
        // 4096 cells at 1/4: the band is wide, but a stuck gate (0 or
        // 4096) fails it.
        assert!(admits > 700 && admits < 1400, "quarter band: {admits}");
        // The seed matters (the frame-advance schedule changes the set).
        let other = tr_core::flame::tile_frame_seed_at(37.0 + 5.0 / 60.0);
        let differ = (0..32)
            .filter(|&x| {
                emit_entry_gate(true, true, seed, x, 7)
                    != emit_entry_gate(true, true, other, x, 7)
            })
            .count();
        assert!(differ > 0, "the TileFrameSeed advance re-rolls the set");
    }

    // ---- the spelunker :938 family slice (W4-g85 wiring round 2) ----

    #[test]
    fn w4_g85_spelunker_family_is_12_639_only_and_lift_floors_r_g_not_b() {
        // Main.cs:9710 (tileSpelunker[12]) + :9937 (tileSpelunker[639]);
        // 31/696 are NOT in the set (the orbs are not treasure-highlighted).
        assert!(spelunker_family(12));
        assert!(spelunker_family(639));
        assert!(!spelunker_family(31));
        assert!(!spelunker_family(696));
        assert!(!spelunker_family(26));
        assert!(!spelunker_family(695));
        // :930-937 — R floors at 200, G at 170, B UNTOUCHED (no B clause).
        let dark = spelunker_light_lift([0.0, 0.0, 0.0]);
        assert_eq!(dark, [200.0 / 255.0, 170.0 / 255.0, 0.0]);
        // Above the floor: pass-through (the C# `<` compare).
        let lit = [220.0 / 255.0, 180.0 / 255.0, 90.0 / 255.0];
        assert_eq!(spelunker_light_lift(lit), lit);
        // Mixed: only the below-floor channels lift.
        let mixed = spelunker_light_lift([100.0 / 255.0, 250.0 / 255.0, 30.0 / 255.0]);
        assert_eq!(mixed, [200.0 / 255.0, 250.0 / 255.0, 30.0 / 255.0]);
    }

    #[test]
    fn w4_g85_spelunker_dust_gate_miss_draws_once_hit_is_dust204_fadein_nolight() {
        let w = world();
        let mut pool = DustPool::new();
        // A miss consumes exactly one Next(60) and spawns nothing.
        let mut gate = ScriptRand::new(&[7]);
        let mut main = UnifiedRandom::new(13);
        let mirror = main.clone();
        assert!(!spelunker_dust(&mut gate, &mut main, &mut pool, &ctx(), &w, 4, 4));
        assert_eq!(gate.draws, vec![60], "exactly one Next(60)");
        assert_eq!(main, mirror, "a gate miss draws zero Main.rand");
        assert!(!pool.slot(0).active);
        // A hit spawns dust 204 alpha 150 scale 0.3 with the three tweaks.
        let mut gate2 = ScriptRand::new(&[0]);
        let mut main2 = UnifiedRandom::new(13);
        let mut mirror_pool = DustPool::new();
        let mut mirror_rand = main2.clone();
        mirror_pool.new_dust(
            &mut mirror_rand, &ctx(), &w, Vec2::new(64.0, 64.0),
            16, 16, 204, 0.0, 0.0, 150, Color::default(), 0.3,
        );
        let mut pool2 = DustPool::new();
        assert!(spelunker_dust(&mut gate2, &mut main2, &mut pool2, &ctx(), &w, 4, 4));
        assert_eq!(gate2.draws, vec![60]);
        let d = pool2.slot(0);
        let m = mirror_pool.slot(0);
        assert_eq!(d.dust_type, 204);
        assert_eq!(d.alpha, 150);
        assert_eq!(d.fade_in, 1.0, ":941 fadeIn = 1");
        assert_eq!(d.velocity, m.velocity * 0.1, ":942 velocity *= 0.1");
        assert!(d.no_light, ":943 noLight = true");
        assert!(!d.no_gravity, ":938-944 sets NO noGravity (unlike :925)");
        assert_eq!(main2, mirror_rand, "the tweaks add no draws");
        // scale 0.3: the base roll 1 + Next(-20,21)*0.01 times 0.3.
        assert!(d.scale <= 0.37 && d.scale >= 0.23, "scale band ×0.3: {}", d.scale);
    }
}
