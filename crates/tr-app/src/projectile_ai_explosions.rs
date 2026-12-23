//! W4-d12 — the aiStyle-117 explosion family (`AI()`'s inline arm
//! `Projectile.cs:35036-35224`): the Solar Whip's explosion (612), the
//! Stardust Guardian's dash explosion (624), the Daybreak's explosion
//! (953) and the Mushroom Boi's explosion (1044). The Solar Counter (608)
//! shares the style's row but its spawn sites `Kill()` it immediately
//! (`Player.cs:21330-21331`/`:38670-38672`), so its burst rides the Kill path
//! (`:73463-73516`) — ported here as [`solar_counter_kill`].
//!
//! C# sources read WHOLE (the golden rule):
//! - the shared arm `Projectile.cs:35036-35224` (the `flag58`/`flag59`/
//!   `flag60` kind split, the scale/age/frame machine, the tick-1
//!   resized-box `Damage()`, the three dust families).
//! - the 608 Kill arm `Projectile.cs:73463-73516` (the 160×160 box
//!   `Damage()` + the dust/gore census).
//!
//! RNG contract (the `UpdateProjectiles` stream, `Main.cs:18055-18058`):
//! every EXPLICIT `Main.rand` draw at the call sites stays, in the C#'s
//! order, and every `Dust.NewDust` default block consumes its six draws
//! (`Dust.cs:177-182`/`:197`, the empty-pool assumption the sibling
//! `projectile_ai_empress.rs` and `npc_ai_other::new_dust_draws` use) plus
//! the per-type `Next(-10, 6)` redraw (`Dust.cs:221-226`) for dust types 6
//! and 135; the dust BODIES and the pool-pressure/ChildSafety gates go with
//! the dust layer (ANALYSIS "Dust & gore"). The `Gore.NewGore` internal kicks
//! DO stay - `Next(10, 31)` on Y first, then `Next(-20, 21)` on X
//! (`Gore.cs:1401-1402`, the LEAD-REVIEW G3 standard). Per family:
//! - 612/953/978 (`flag58`): the four dust loops' six `NewDust` internals
//!   each (+ the type-6 redraw), then the `RotatedByRandom` `NextDouble`
//!   pairs + the `NextDouble` radius draws (`:35082-35116`). The 978
//!   (Volcano) is named in `flag58` but its row is aiStyle 189
//!   (`:9307-9323`), so it never reaches this arm - the branch is kept
//!   verbatim for source fidelity (census F2).
//! - 624 (`flag59`): the two dust loops (six internals + the type-135
//!   redraw per dust) + the three-ring 200-particle burst's six `NextDouble`
//!   angle/radius draws, the per-particle `NextFloat` fadeIn + the `Next(4)`
//!   gate (`:35121-35214`).
//! - 1044 (`flag60`): ZERO draws - the `ParticleOrchestrator` request
//!   (`:35218-35222`) is the particle layer's documented skip.
//! - 608 (Kill): the four dust loops (six internals + the type-6 redraw per
//!   dust) + the two gores' position/type/velocity draws (`:73468-73515`).
//!
//! Skips (ANALYSIS): the dust/gore bodies (the six `NewDust` default-block
//! draws + the type-specific redraw above stay; only the slot-scan pressure
//! bands and the ChildSafety re-type - `Dust.cs:121-155`/`:201-220` - remain
//! with the pool, they depend on unmodelled `Main.dust` occupancy),
//! `Lighting.AddLight`
//! (`:35064`), `SoundEngine.PlaySound` (the cue rides the pool's
//! `wants_sound` intent), the `GameShaders.Armor` shader writes, the
//! `hide` flag (draw-only, no port field - census F4) and the
//! `ParticleOrchestrator` request. The tick-1 `Damage()` runs through the
//! pool's `damage_pve_boxed` seam (the resized box, the 644-burst
//! precedent); the `Main.myPlayer == owner` gate folds to the
//! simulated-slot set (the pool only updates local-owned slots).
//!
//! Code-only round (W4-d12): the witness tests below are WRITTEN NOT RUN.

use glam::Vec2;
use tr_core::loot::DropRng;

use crate::projectile::{
    Projectile, rotate, DAYBREAK_EXPLOSION, DEAD_CELLS_MUSHROOM_BOI_EXPLOSION,
    SOLAR_WHIP_SWORD_EXPLOSION, STARDUST_GUARDIAN_EXPLOSION, proj_frames,
};

/// `Utils.RotatedByRandom(maxRadians)` (`Utils.cs:1777-1780`):
/// `RotatedBy(NextDouble() * max - NextDouble() * max)` — TWO draws, left
/// operand first, the double subtraction, then the float-cos/sin spin
/// (the `bow_launch::rotated_by_random` precedent). The dust POSITION
/// feeds only the skipped body, but the two draws stay on the stream.
fn rotated_by_random_draws(rng: &mut dyn DropRng, max_radians: f64) -> f32 {
    let angle = rng.next_double() * max_radians - rng.next_double() * max_radians;
    angle as f32
}

/// `Dust.NewDust`'s six default-block draws (`Dust.cs:177-182`, `:197`)
/// under the empty-pool assumption: the two box `Next(w-4)`/`Next(h-4)`
/// (dimensions clamped to 5, `:160-169`), the velocity `Next(-20, 21)`
/// pair, the frame `Next(3)`, then the scale `Next(-20, 21)`, followed by
/// the per-type velocity.Y redraw `Next(-10, 6)` (`Dust.cs:221-226`) for
/// the listed dust types (6 and 135 in this module's bursts). The visuals
/// are skipped. The slot-scan pressure bands / early-out (`:121-155`) and
/// the ChildSafety re-type (`:201-220`) depend on unmodelled `Main.dust`
/// occupancy and stay with the dust layer.
fn new_dust_draws(rng: &mut dyn DropRng, width: i32, height: i32, dust_type: i32) {
    let w = width.max(5);
    let h = height.max(5);
    let _ = rng.next_max(w - 4); // `:177` position.X
    let _ = rng.next_max(h - 4); // `:178` position.Y
    let _ = rng.next_range(-20, 21); // `:179` velocity.X
    let _ = rng.next_range(-20, 21); // `:180` velocity.Y
    let _ = rng.next_max(3); // `:182` frame.Y
    let _ = rng.next_range(-20, 21); // `:197` scale
    if matches!(
        dust_type,
        228 | 279 | 269 | 135 | 6 | 242 | 75 | 169 | 29 | 59..=65 | 158 | 293..=298 | 302 | 307
            | 310
    ) {
        let _ = rng.next_range(-10, 6); // `:223` the per-type velocity.Y redraw
    }
}

/// `AI()`'s aiStyle-117 arm (`Projectile.cs:35036-35224`) — the shared
/// explosion machine. Returns `true` when the tick-1 resized-box
/// `Damage()` should run (the dispatch resolves it through the pool's
/// `damage_pve_boxed` seam AFTER this call, the 644-burst shape); the
/// resize itself lands here so the box is ready for the walk.
///
/// The C# order: the kind flags, the `ai[1] += 0.01` scale ramp, the
/// `ai[0]++` age, the `3 * projFrames` life cap (kill + return), the
/// 3-tick frame machine (the wrap sets `hide`, the draw-only skip), the
/// `alpha -= 63` fade, the `flag58` light (skip), the `ai[0] != 1` return,
/// then the tick-1 resize + `Damage()` + the per-family dust census.
pub(crate) fn ai_explosion(p: &mut Projectile) -> bool {
    // `:35041-35042` — the scale ramp.
    p.ai[1] += 0.01;
    p.scale = p.ai[1];
    // `:35043-35048` — the age + the `3 * projFrames` life cap. The C#
    // `Kill()` zeroes timeLeft and latches kill_time_left (the private
    // `Projectile::kill` shape, inlined — the module cannot reach it).
    p.ai[0] += 1.0;
    let frames = proj_frames(p.kind) as f32;
    if p.ai[0] >= 3.0 * frames {
        p.kill_time_left = p.time_left;
        p.active = false;
        p.time_left = 0;
        return false;
    }
    // `:35049-35056` — the 3-tick frame machine; the wrap sets `hide =
    // true` (draw-only, no port field - census F4, the skip).
    p.frame_counter += 1;
    if p.frame_counter >= 3 {
        p.frame_counter = 0;
        p.frame += 1;
        if p.frame >= proj_frames(p.kind) as i32 {
            // `hide = true` — SKIPPED (draw layer).
        }
    }
    // `:35057-35061` — the alpha fade.
    p.alpha -= 63;
    if p.alpha < 0 {
        p.alpha = 0;
    }
    // `:35062-35065` — the flag58 light cast: SKIPPED (no light layer).
    // `:35066-35069` — the tick-1 gate: every other tick returns here.
    if p.ai[0] != 1.0 {
        return false;
    }
    // `:35070-35077` — the tick-1 resize: the box grows to
    // `(int)(52 * scale)` recentred on the old centre. `num878` is 52 for
    // every kind (the `flag60` arm re-assigns 52, `:35071-35074`). The C#
    // does NOT restore the box afterwards (unlike the 644 burst), so the
    // resized box persists for the contact pass too.
    let num843 = 52.0f32;
    let center = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
    let side = (num843 * p.scale) as i32 as f32;
    p.pos = center;
    p.w = side;
    p.h = side;
    p.pos = center - Vec2::new(p.w * 0.5, p.h * 0.5);
    // `:35078` — `this.Damage()`: the dispatch runs the boxed walk AFTER
    // this call (the resized box is ready), THEN [`explosion_tick1_draws`]
    // for the dust census — the C# order (Damage `:35078` precedes the
    // dust loops `:35079+`), the `celeb2_death` resize→walk→draws shape.
    true
}

/// The tick-1 dust census (`Projectile.cs:35079-35223`), run AFTER the
/// dispatch's boxed `Damage()` walk (the C# order: `Damage()` `:35078`
/// precedes the dust loops). The three families are kind-disjoint.
pub(crate) fn explosion_tick1_draws(p: &Projectile, rng: &mut dyn DropRng) {
    let flag58 = p.kind == SOLAR_WHIP_SWORD_EXPLOSION
        || p.kind == DAYBREAK_EXPLOSION
        || p.kind == 978;
    let flag59 = p.kind == STARDUST_GUARDIAN_EXPLOSION;
    let flag60 = p.kind == DEAD_CELLS_MUSHROOM_BOI_EXPLOSION;
    // The velocity heading the UnitX loops rotate by (`:35104`/`:35112`/
    // `:35134`): `base.velocity.ToRotation()`.
    let vel_rot = (p.vel.y as f64).atan2(p.vel.x as f64) as f32;
    let half_w = p.w * 0.5;
    // The resized tick-1 box the `Dust.NewDust` calls pass as w/h; the
    // internals clamp both to 5 for the position jitter (`Dust.cs:160-169`).
    let box_w = p.w as i32;
    let box_h = p.h as i32;
    if flag58 {
        // `:35081` — the Item14 cue: the pool's sound intent (the dispatch
        // forwards `wants_sound`; the arm parks it here).
        // `:35082-35086` — 4× dust-31: the NewDust internals, one
        // RotatedByRandom pair + one NextDouble radius each.
        for _ in 0..4 {
            new_dust_draws(rng, box_w, box_h, 31);
            let _ = rotated_by_random_draws(rng, std::f64::consts::PI);
            let _ = rng.next_double();
        }
        // `:35087-35100` — 10× dust-6 pairs: each dust takes the internals
        // (+ the type-6 redraw, `Dust.cs:221-226`) first, then the call-site
        // draws; the first (scale 2.7) takes a RotatedByRandom pair + a
        // NextDouble radius, the second (scale 1.5) the same.
        for _ in 0..10 {
            new_dust_draws(rng, box_w, box_h, 6);
            let _ = rotated_by_random_draws(rng, std::f64::consts::PI);
            let _ = rng.next_double();
            new_dust_draws(rng, box_w, box_h, 6);
            let _ = rotated_by_random_draws(rng, std::f64::consts::PI);
            let _ = rng.next_double();
        }
        // `:35101-35108` — 5× dust-6 (scale 2.7): the UnitX form rotates
        // the random spin by the velocity heading — the internals, then
        // the same two call-site draws (no radius).
        for _ in 0..5 {
            new_dust_draws(rng, box_w, box_h, 6);
            let _ = rotated_by_random_draws(rng, std::f64::consts::PI);
            let _ = rotate(Vec2::X, vel_rot); // the heading spin (no draw)
        }
        // `:35109-35116` — 10× dust-31 (scale 1.5): the UnitX form again.
        for _ in 0..10 {
            new_dust_draws(rng, box_w, box_h, 31);
            let _ = rotated_by_random_draws(rng, std::f64::consts::PI);
        }
    }
    if flag59 {
        // `:35120` — the Item14 cue (the sound intent).
        // `:35121-35130` — 20× dust-135 (scale 1.5): the internals (+ the
        // type-135 redraw), then one RotatedByRandom pair + one NextDouble
        // radius each.
        for _ in 0..20 {
            new_dust_draws(rng, box_w, box_h, 135);
            let _ = rotated_by_random_draws(rng, std::f64::consts::PI);
            let _ = rng.next_double();
        }
        // `:35131-35139` — 15× dust-135 (scale 2.7): the UnitX form, the
        // internals + one RotatedByRandom pair each (no radius draw).
        for _ in 0..15 {
            new_dust_draws(rng, box_w, box_h, 135);
            let _ = rotated_by_random_draws(rng, std::f64::consts::PI);
        }
        // `:35140-35145` — the three-ring burst's six NextDouble draws:
        // three angles (num891/892/893) then three radii (num894/895/896,
        // each `7 + NextDouble * 7`).
        let num856 = rng.next_double() as f32 * (std::f32::consts::PI * 2.0);
        let num857 = rng.next_double() as f32 * (std::f32::consts::PI * 2.0);
        let num858 = rng.next_double() as f32 * (std::f32::consts::PI * 2.0);
        let num859 = 7.0 + rng.next_double() as f32 * 7.0;
        let num860 = 7.0 + rng.next_double() as f32 * 7.0;
        let num861 = 7.0 + rng.next_double() as f32 * 7.0;
        let _ = (num856, num857, num858, num859, num860, num861, half_w);
        // `:35155-35214` — the 200-particle ring: each particle's NewDust
        // is a 6×6 box (`Next(2)` jitter pair) of type 135 (`num899`, so it
        // takes the type-135 redraw) followed by the `NextFloat` fadeIn
        // (`:35200`) + the `Next(4)` gate (`:35201`). The `num898 <= 200`
        // gate is always true (the loop bound), so every particle draws all
        // of it.
        for _ in 0..200 {
            new_dust_draws(rng, 6, 6, 135);
            let _ = rng.next_float(); // fadeIn (`:35200`)
            let _ = rng.next_range(0, 4); // the 2.5-fadeIn gate (`:35201`)
        }
    }
    if flag60 {
        // `:35216-35223` — `RequestParticleSpawn(clientOnly: true,
        // DeadCellsMushroomBoiExplosion, .., owner)`: `clientOnly` only skips
        // the net send (`ParticleOrchestrator.cs:52-64`), `SpawnParticlesDirect`
        // → `Spawn_DeadCellsMushroomBoiExplosion` (`:2426-2517`) still runs
        // on the world stream. The particle bodies/sounds stay the documented
        // skip; the draws stay in the C#'s order: `Next(2)` (`:2431`), on 0
        // `Next(3)` (`:2433`, `_mushBoiExplosionSounds.Length == 3`), the
        // `NextFloat` rotation (`:2462`), the `NextFloatDirection` spin
        // (`:2463`), then the 6-iteration loop (`:2501`, `1f/6f` steps)
        // with three `NextFloat` each (`:2506` twice, `:2514`).
        if rng.next_range(0, 2) == 0 {
            let _ = rng.next_range(0, 3);
        }
        let _ = rng.next_float(); // `:2462`
        let _ = rng.next_float_direction(); // `:2463`
        for _ in 0..6 {
            let _ = rng.next_float(); // `:2506` velocity
            let _ = rng.next_float(); // `:2506` local position
            let _ = rng.next_float(); // `:2514` scale
        }
    }
}

/// W4-d12 F1 — `StatusNPC`'s explosion debuffs (`Projectile.cs:11288-11303`):
/// the 611 Solar Whip Sword, the 612 Solar Whip explosion and the 953 Daybreak
/// explosion grant Daybroken (189) for 300 ticks, unconditional (all `if`s
/// independent). The 978 Volcano term (OnFire 24/180, `:11296-11299`) stays
/// verbatim — its row is aiStyle 189 (d19's decade), so it never reaches the
/// 117 walks on this branch.
pub(crate) fn explosion_status_npc(kind: u16, npc: &mut crate::npc::Npc) {
    if kind == 611 || kind == SOLAR_WHIP_SWORD_EXPLOSION || kind == DAYBREAK_EXPLOSION {
        npc.buffs.add_buff(189, 300);
    }
    if kind == 978 {
        npc.buffs.add_buff(24, 180);
    }
}

// The 608 Kill arm (`Projectile.cs:73463-73516`) is implemented once on the
// live path: `ProjectilePool::solar_flare_blast` (`projectile.rs`) →
// `projectile_ai_misc::solar_flare_blast_bodies`.

#[cfg(test)]
mod tests {
    //! W4-d12 — the aiStyle-117 explosion family. WRITTEN NOT RUN
    //! (code-only mode). Every expected value is hand-derived from the
    //! cited `Projectile.cs` lines; the RNG censuses pin the explicit
    //! draw order (the dust/gore bodies are the documented skip).
    use super::*;
    use crate::projectile::{ProjectilePool, SOLAR_COUNTER};
    use tr_core::World;

    /// The scripted stream: records every draw (the i56 `CensusRng`
    /// shape). `next_range` returns `max - 1`; `next_float`/`next_double`
    /// return 0.5.
    struct CensusRng {
        draws: Vec<(i32, i32)>,
        floats: usize,
        doubles: usize,
    }
    impl DropRng for CensusRng {
        fn next_range(&mut self, min: i32, max: i32) -> i32 {
            self.draws.push((min, max));
            max - 1
        }
        fn next_float(&mut self) -> f32 {
            self.floats += 1;
            0.5
        }
        fn next_double(&mut self) -> f64 {
            self.doubles += 1;
            0.5
        }
    }

    fn explosion(kind: u16) -> Projectile {
        let d = crate::projectile::proj_data(kind).unwrap();
        Projectile {
            active: true,
            kind,
            owner: 0,
            pos: Vec2::new(400.0 - d.w * 0.5, 300.0 - d.h * 0.5),
            w: d.w,
            h: d.h,
            time_left: d.time_left,
            max_penetrate: d.penetrate,
            penetrate: d.penetrate,
            tile_collide: d.tile_collide,
            ignore_water: d.ignore_water,
            alpha: d.alpha,
            ai: [0.0, 0.85, 0.0, 0.0],
            ..Default::default()
        }
    }

    /// The rows pin (`Projectile.cs:6625-6638`/`:6758-6769`/`:9042-9055`/
    /// `:9929-9943`/`:6595-6607`).
    #[test]
    fn w4_d12_the_117_rows_match_set_defaults() {
        for (k, cd) in [
            (SOLAR_WHIP_SWORD_EXPLOSION, 6),
            (DAYBREAK_EXPLOSION, 80),
            (DEAD_CELLS_MUSHROOM_BOI_EXPLOSION, -1),
        ] {
            let d = crate::projectile::proj_data(k).unwrap();
            assert_eq!((d.w, d.h), (8.0, 8.0));
            assert_eq!(d.ai_style, 117);
            assert_eq!(d.alpha, 255);
            assert_eq!(d.time_left, 60);
            assert!(!d.tile_collide);
            assert!(d.ignore_water);
            assert_eq!(d.penetrate, -1);
            assert!(d.uses_local_immunity);
            assert_eq!(d.local_hit_cooldown, cd);
        }
        // The 624 has NO immunity pair (the stock reset).
        let g = crate::projectile::proj_data(STARDUST_GUARDIAN_EXPLOSION).unwrap();
        assert_eq!(g.ai_style, 117);
        assert!(!g.uses_local_immunity);
        assert_eq!(g.local_hit_cooldown, -2);
        // The 608: 160×160, timeLeft 3.
        let s = crate::projectile::proj_data(SOLAR_COUNTER).unwrap();
        assert_eq!((s.w, s.h), (160.0, 160.0), ":6597-6598");
        assert_eq!(s.time_left, 3, ":6602");
        assert_eq!(s.ai_style, 117);
        // The frame sheets: 612/953 = 5, the rest = 1.
        assert_eq!(proj_frames(SOLAR_WHIP_SWORD_EXPLOSION), 5, "Main.cs:8778");
        assert_eq!(proj_frames(DAYBREAK_EXPLOSION), 5, "Main.cs:8795");
        assert_eq!(proj_frames(STARDUST_GUARDIAN_EXPLOSION), 1);
        assert_eq!(proj_frames(DEAD_CELLS_MUSHROOM_BOI_EXPLOSION), 1);
        assert_eq!(proj_frames(SOLAR_COUNTER), 1);
    }

    /// The scale ramp + age + life cap (`:35041-35048`): ai[1] += 0.01
    /// feeds scale; ai[0]++ ages; the `3 * projFrames` cap kills.
    #[test]
    fn w4_d12_the_scale_ramp_and_life_cap() {
        let mut p = explosion(STARDUST_GUARDIAN_EXPLOSION); // 1 frame → cap 3
        // Tick 1: ai[1] 0.85 → 0.86, scale 0.86, ai[0] 1.
        let burst = ai_explosion(&mut p);
        assert!(burst, "tick 1 arms the resize");
        assert!((p.ai[1] - 0.86).abs() < 1e-5, ":35041");
        assert!((p.scale - 0.86).abs() < 1e-5, ":35042");
        assert_eq!(p.ai[0], 1.0, ":35043");
        // The resize: (int)(52 * 0.86) = (int)44.72 = 44.
        assert_eq!((p.w, p.h), (44.0, 44.0), ":35076");
        // Tick 2: no burst (ai[0] != 1).
        let burst2 = ai_explosion(&mut p);
        assert!(!burst2, ":35066-35068");
        assert_eq!(p.ai[0], 2.0);
        // Tick 3: ai[0] 3 >= 3 * 1 → kill.
        let burst3 = ai_explosion(&mut p);
        assert!(!burst3);
        assert!(!p.active, ":35044-35047");
    }

    /// The 5-frame life cap (`:35044`): the 612 lives 15 ticks (3 * 5).
    #[test]
    fn w4_d12_the_five_frame_life_cap() {
        let mut p = explosion(SOLAR_WHIP_SWORD_EXPLOSION);
        for _ in 0..14 {
            ai_explosion(&mut p);
        }
        assert!(p.active, "tick 14 < 15");
        assert_eq!(p.ai[0], 14.0);
        ai_explosion(&mut p);
        assert!(!p.active, "tick 15 >= 3 * 5 (:35044)");
    }

    /// The alpha fade + frame machine (`:35049-35061`): alpha −63/tick
    /// floored at 0; the 3-tick counter wraps the frame.
    #[test]
    fn w4_d12_the_alpha_fade_and_frame_machine() {
        let mut p = explosion(SOLAR_WHIP_SWORD_EXPLOSION);
        ai_explosion(&mut p);
        assert_eq!(p.alpha, 192, "255 − 63 (:35057)");
        assert_eq!(p.frame_counter, 1, ":35049");
        ai_explosion(&mut p);
        assert_eq!(p.alpha, 129);
        ai_explosion(&mut p);
        assert_eq!(p.alpha, 66);
        assert_eq!(p.frame_counter, 0, "the 3-tick wrap (:35049-35051)");
        assert_eq!(p.frame, 1, ":35052");
        ai_explosion(&mut p);
        assert_eq!(p.alpha, 3);
        ai_explosion(&mut p);
        assert_eq!(p.alpha, 0, "66 − 63 − 63 < 0 → 0 (:35058-35060)");
    }

    /// The flag58 dust census (`:35082-35116`): each `Dust.NewDust` first
    /// burns the six default-block internals (`Dust.cs:177-182`, `:197`)
    /// plus the type-6 redraw (`Dust.cs:221-226`) for the 25 dust-6 calls,
    /// then the call-site `RotatedByRandom` pair + radius double. 39 dusts
    /// = 39*6 + 25 = 259 int draws; 39 pairs = 78 doubles + 24 radius
    /// doubles = 102.
    #[test]
    fn w4_d12_the_flag58_dust_census() {
        let p = explosion(SOLAR_WHIP_SWORD_EXPLOSION);
        let mut rng = CensusRng { draws: Vec::new(), floats: 0, doubles: 0 };
        explosion_tick1_draws(&p, &mut rng);
        // 39 dusts x 6 internals (`Dust.cs:177-182`, `:197`) = 234 ints
        // + the type-6 `Next(-10, 6)` (`Dust.cs:221-226`) on 10+10+5 = 25
        // dust-6 calls = 259 ints.
        assert_eq!(rng.draws.len(), 259, "the NewDust internals (:35082-35116)");
        // 4 (loop1) + 20 (loop2 pairs) + 5 (loop3) + 10 (loop4) = 39 pairs
        // = 78 doubles; the radius draws: 4 (loop1) + 20 (loop2) = 24.
        assert_eq!(rng.doubles, 78 + 24, ":35082-35116");
        assert_eq!(rng.floats, 0);
    }

    /// The flag59 dust census (`:35121-35214`): each `Dust.NewDust` burns
    /// the six default-block internals (`Dust.cs:177-182`, `:197`) plus the
    /// type-135 redraw (`Dust.cs:221-226`); the 200-particle ring adds the
    /// fadeIn float + the `Next(4)` gate.
    #[test]
    fn w4_d12_the_flag59_dust_census() {
        let p = explosion(STARDUST_GUARDIAN_EXPLOSION);
        let mut rng = CensusRng { draws: Vec::new(), floats: 0, doubles: 0 };
        explosion_tick1_draws(&p, &mut rng);
        // loop1: 20 pairs (40 doubles) + 20 radius = 60; loop2: 15 pairs
        // (30 doubles); the ring: 6 doubles. Total 96 doubles.
        assert_eq!(rng.doubles, 60 + 30 + 6, ":35121-35145");
        assert_eq!(rng.floats, 200, "the per-particle fadeIn (:35200)");
        // 235 dusts x 7 internals (6 + the type-135 redraw) = 1645 ints
        // + the ring's 200 Next(4) = 1845.
        assert_eq!(rng.draws.len(), 235 * 7 + 200, "the internals + the Next(4) (:35201)");
        assert_eq!(
            rng.draws.last(),
            Some(&(0, 4)),
            "the last ring particle's Next(4) gate (:35201)"
        );
    }

    /// The flag60 family reproduces `Spawn_DeadCellsMushroomBoiExplosion`'s
    /// draws (`:35216-35223` → `ParticleOrchestrator.cs:2426-2517`): the
    /// `Next(2)` sound gate (`:2431`), on 0 the `Next(3)` sound pick
    /// (`:2433`), `NextFloat` (`:2462`), `NextFloatDirection` (`:2463`),
    /// then the 6-iteration loop's three `NextFloat` each (`:2506`/`:2514`).
    #[test]
    fn w4_d12_the_flag60_family_draws_mushroom_boi_explosion() {
        // CensusRng's Next(2) returns 1 (max − 1): no Next(3) branch.
        let p = explosion(DEAD_CELLS_MUSHROOM_BOI_EXPLOSION);
        let mut rng = CensusRng { draws: Vec::new(), floats: 0, doubles: 0 };
        explosion_tick1_draws(&p, &mut rng);
        assert_eq!(rng.draws, vec![(0, 2)], "the Next(2) sound gate (:2431)");
        // NextFloat (:2462) + 6 × 3 loop NextFloat (:2506/:2514) = 19;
        // NextFloatDirection (:2463) rides next_double in CensusRng = 1.
        assert_eq!(rng.floats, 1 + 18, ":2462/:2506/:2514");
        assert_eq!(rng.doubles, 1, ":2463 NextFloatDirection");

        // Next(2) == 0 takes the Next(3) sound pick too (`:2433`).
        struct ZeroRng {
            draws: Vec<(i32, i32)>,
            floats: usize,
            doubles: usize,
        }
        impl DropRng for ZeroRng {
            fn next_range(&mut self, min: i32, max: i32) -> i32 {
                self.draws.push((min, max));
                min
            }
            fn next_float(&mut self) -> f32 {
                self.floats += 1;
                0.5
            }
            fn next_double(&mut self) -> f64 {
                self.doubles += 1;
                0.5
            }
        }
        let mut zero = ZeroRng { draws: Vec::new(), floats: 0, doubles: 0 };
        explosion_tick1_draws(&p, &mut zero);
        assert_eq!(zero.draws, vec![(0, 2), (0, 3)], "Next(2) == 0 → Next(3) (:2433)");
        assert_eq!(zero.floats, 1 + 18);
        assert_eq!(zero.doubles, 1);
    }

    /// W4-d12 F1 — the explosion StatusNPC terms (`:11288-11303`): the
    /// 611/612/953 grant Daybroken 189/300 unconditionally; the 978 term
    /// stays verbatim (OnFire 24/180) though its 189 row is d19's.
    #[test]
    fn w4_d12_f1_explosion_daybroken_grants() {
        for kind in [611, SOLAR_WHIP_SWORD_EXPLOSION, DAYBREAK_EXPLOSION] {
            let mut n = crate::npc::Npc::new(crate::npc::NpcKind::Zombie, 0.0, 0.0, 0, 0.0);
            explosion_status_npc(kind, &mut n);
            assert!(n.buffs.find_buff_index(189).is_some(), "kind {kind}: Daybroken");
        }
        // The other explosion kinds grant nothing (624/1044 have no
        // StatusNPC term; the 608 dies before any contact).
        for kind in [STARDUST_GUARDIAN_EXPLOSION, DEAD_CELLS_MUSHROOM_BOI_EXPLOSION, SOLAR_COUNTER] {
            let mut n = crate::npc::Npc::new(crate::npc::NpcKind::Zombie, 0.0, 0.0, 0, 0.0);
            explosion_status_npc(kind, &mut n);
            assert!(n.buffs.find_buff_index(189).is_none(), "kind {kind}: no grant");
        }
        let mut n = crate::npc::Npc::new(crate::npc::NpcKind::Zombie, 0.0, 0.0, 0, 0.0);
        explosion_status_npc(978, &mut n);
        assert!(n.buffs.find_buff_index(24).is_some(), "the 978 OnFire term (:11298)");
    }

    /// The dispatch integration: a spawned 612 runs the arm through the
    /// pool, the tick-1 resize lands and the boxed walk hits an NPC in
    /// the resized box.
    #[test]
    fn w4_d12_the_dispatch_resizes_and_damages() {
        let mut pool = ProjectilePool::new();
        let mut w = World::new("t".into(), 128, 128);
        let slot = pool
            .spawn_with_data_ai_owned(
                SOLAR_WHIP_SWORD_EXPLOSION, 0, 400.0, 300.0, 0.0, 0.0, 40, 0.0, 0.0, 0.85,
            )
            .unwrap();
        // An NPC inside the resized box (the 44×44 box centred on the
        // spawn corner + half the 8×8 row box = (404, 304)).
        let mut n = crate::npc::Npc::new(crate::npc::NpcKind::Zombie, 395.0, 295.0, 1, 0.0);
        n.hp = 100;
        n.max_hp = 100;
        let mut npcs = [n];
        let mut rng = CensusRng { draws: Vec::new(), floats: 0, doubles: 0 };
        pool.update(
            &mut w,
            &mut npcs,
            None,
            None,
            None,
            crate::projectile::YoyoInputs::default(),
            crate::projectile::FlailInputs::default(),
            &mut rng,
            0,
            false,
        );
        let p = &pool.slots()[slot];
        assert_eq!(p.ai[0], 1.0, "the age advanced");
        assert_eq!((p.w, p.h), (44.0, 44.0), "the tick-1 resize (:35076)");
        assert!(npcs[0].hp < 100, "the boxed walk hit the NPC");
    }
}
