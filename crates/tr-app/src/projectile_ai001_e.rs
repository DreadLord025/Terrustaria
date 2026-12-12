//! W4-f20 slice E — `AI_001`'s per-type arms for the aiStyle-1 kinds the
//! round-b row branches ROWED but left on the generic `ai_arrow`
//! (`Projectile.cs:54002-57794`). The round-2 census
//! (`docs/research/26f`) re-scanned every pushed branch's `proj_data`:
//! exactly three kinds gained aiStyle-1 rows whose per-type C# state was
//! never ported — 435 MartianTurretBolt (W4-c11 `a9b22f05`), 576
//! NebulaLaser (W4-d11), 709 MonkStaffT3AltShot (W4-d15 `79576fbf`).
//! Kind set ([`SLICE_E_KINDS`]): 435, 576, 709.
//!
//! ROW-GATED INERTNESS (the d7 unwired precedent): the rows live on the
//! c11/d11/d15 branches, NOT on this one — `proj_data` returns `None`
//! here, so the dispatch's `else if let Some(data)` guard never routes
//! these kinds until the row branches merge. The gate below is
//! kind-disjoint from every existing gate by construction; when the rows
//! land the arm activates with NO further edit (no merge-time dedupe
//! owed — the census verified no other branch ports these overlays).
//!
//! C# structure preserved (the per-kind hooks above the flight, the
//! `flag3` counter switch `:55947-56037`, the gravity else-if chain
//! `:56753-57580`, the rotation tail chain `:57582-57751`, the `flag8`
//! clamp `:57753-57768`):
//! - ALL THREE kinds are on the `flag3 = false` skip list (435 `:55992`,
//!   576 `:56008`, 709 `:56025`) — the flight counter rests at 0, none is
//!   named in any gravity-chain arm, so the generic `ai[0] >= 15f` tail
//!   (`:57568`) is unreachable: every slice-E kind flies exactly straight
//!   (the slice-D STAKE argument).
//! - 435/709 share the rotation arm `:57642-57648` (`ToRotation()`, +π
//!   when `direction == -1` — the 459/682 siblings' arm); 576 takes the
//!   default `:57750` (`Atan2(vy, vx) + 1.57f`).
//! - 709's `ai[1]` is its AGE counter (the d15 spawn carries `ai1: None`):
//!   `ai[1]++` then `>= 30f` → `Kill(); return` (`:54719-54724`) — the
//!   kill fires BEFORE the flight/rotation tail, exactly as the C# orders.
//!
//! RNG: only the 576's 5-dust-242 trail (`:56299-56307`, the plain
//! `NewDust` overload) draws `Main.rand`. The bodies stay unspawned, but
//! the stream is consumed: seven draws per body (the six `NewDust`
//! internals, `Dust.cs:170-190`, plus the type-242 `Next(-10, 6)` at
//! `:216`) — 5 × 7 = 35 draws per tick on the `UpdateProjectiles` stream
//! (`Main.cs:17775-17777`). No other slice-E state path draws. The
//! 435/576 `SoundID.Item12` cues ride
//! `wants_sound` (the S1-E-21h drain, no draws); the 709's
//! `PlayTrackedSound(DD2_SkyDragonsFuryShot)` (`:54717`) folds to the
//! inert no-cue latch (the pool has no tracked-sound layer, S1-E-23 —
//! the d15 `projectile_ai_dd2` ghast/twister precedent); its `ai[1]`
//! state rides alone. The lights (`:54932`, `:54714`, `:56298`) are
//! SKIPPED (the `proj_lights` layer owns the per-kind light census).
//!
//! Movement is the port's documented kill-on-tile stand-in
//! (`HandleMovement`'s default arm `:19843-19848`), replicated verbatim
//! from `ai_style1_flight`'s tail as slices A/B/C/D do. The clamp is the
//! C#'s `flag8` tail EXACTLY (`:57753-57768`): only the +16 bound — the
//! −16 bound is `flag4`'s (kind 1006 only) and no slice-E kind sets it.
//!
//! CODE-ONLY MODE (W4-f20): the witness tests at the bottom are WRITTEN
//! NOT RUN (no compiler invoked on this branch); every expected value was
//! verified by re-reading the cited C# blocks and hand arithmetic. The
//! witnesses hand-build the row slice (the rows live on c11/d11/d15, the
//! d7 unwired-module precedent) — they never call `proj_data`.

use glam::Vec2;
use tr_core::World;
use tr_core::loot::DropRng;

use crate::npc::Npc;
use crate::projectile::Projectile;

/// `ProjectileID.MartianTurretBolt` (435) — the W4-c11 row's kind
/// (`Projectile.cs:5056-5063`). Module-private: the `data.rs` const lands
/// with the c11 merge (no import until then — the row-gated inertness).
const MARTIAN_TURRET_BOLT: u16 = 435;
/// `ProjectileID.NebulaLaser` (576) — the W4-d11 row's kind
/// (`Projectile.cs:6258-6269`). Module-private: the `data.rs` const lands
/// with the d11 merge (no import until then — the row-gated inertness).
const NEBULA_LASER: u16 = 576;
/// `ProjectileID.MonkStaffT3AltShot` (709) — the W4-d15 row's kind
/// (`Projectile.cs:7508-7520`). Module-private: the `data.rs` const lands
/// with the d15 merge (no import until then — the row-gated inertness).
const MONK_STAFF_T3_ALT_SHOT: u16 = 709;

/// The slice-E kind set — kind-disjoint from `projectile_ai001_a/b/c/d`,
/// the riders, the frostmoon/moonlord/darts/special-arrow/special-bullet
/// gates, the javelin and the Book of Skulls (the seam chains E after D).
pub(crate) const SLICE_E_KINDS: [u16; 3] = [
    MARTIAN_TURRET_BOLT,  // 435
    NEBULA_LASER,         // 576
    MONK_STAFF_T3_ALT_SHOT, // 709
];

/// Whether this module owns the kind's aiStyle-1 arm.
pub(crate) fn covers(kind: u16) -> bool {
    SLICE_E_KINDS.contains(&kind)
}

/// Consume the seven `Main.rand` draws one `Dust.NewDust` body spends for
/// the 576's dust type 242 (`Dust.cs:170-190` plus the type-242 velocity
/// roll at `:214-216`): the two `Next(1)` box offsets (width/height < 5
/// clamp to 5), the two `Next(-20, 21)` velocity rolls, the `Next(3)`
/// frame-Y pick, the `Next(-20, 21)` scale roll, and the type-242
/// `Next(-10, 6)`. The pressure-band gates (`Dust.cs:114-152`) depend on
/// the live pool slot this module does not model (the slice-B B483-3/4/5
/// convention); `ChildSafety.Disabled` is TRUE by default
/// (`GameContent/ChildSafety.cs:33`), so the `:194-213` re-roll never
/// runs. The dust bodies stay unspawned — only the stream step is
/// reproduced.
fn consume_dust_242_draws(rng: &mut dyn DropRng) {
    let _ = rng.next_max(1); // position.X (`num2 - 4`, `:170`)
    let _ = rng.next_max(1); // position.Y (`num3 - 4`, `:171`)
    let _ = rng.next_range(-20, 21); // velocity.X (`:172`)
    let _ = rng.next_range(-20, 21); // velocity.Y (`:173`)
    let _ = rng.next_max(3); // frame.Y (`:175`)
    let _ = rng.next_range(-20, 21); // scale (`:190`)
    let _ = rng.next_range(-10, 6); // the type-242 velocity.Y overwrite (`:216`)
}

/// `AI_001`'s slice-E body for one slot, in the C#'s own block order.
/// W4-f20 F7: `npcs`/`immune` feed the Harpy-charm tail (`:57769-57793`)
/// in `finish` — the slice-E kinds are not arrows (the producer's `arrow`
/// gate never charms them), so the tail is the two-bit no-op for them.
/// `rng` threads the `UpdateProjectiles` stream (`Main.cs:17775-17777`):
/// the 576's dust-242 trail consumes 35 draws per tick (module doc), and
/// every other arm draws nothing.
pub(crate) fn step(
    p: &mut Projectile,
    world: &World,
    npcs: &[Npc],
    immune: &[i32],
    rng: &mut dyn DropRng,
) {
    match p.kind {
        MARTIAN_TURRET_BOLT => {
            // `:54909-54933` — the head block. `:54911-54915`: the
            // `ai[1] == 0f` one-shot latch — the C# sets `ai[1] = 1f`
            // THEN plays `SoundID.Item12` at `base.position`; the cue
            // rides `wants_sound` (the S1-E-21h drain — the payload is
            // identical either order, the slice-A `latch_ai1` note).
            if p.ai[1] == 0.0 {
                p.ai[1] = 1.0;
                p.wants_sound = Some((2, 12, p.pos.x, p.pos.y, 0.0, 1.0));
            }
            // `:54916-54920` — `alpha -= 40`, clamp 0. The c11 row seeds
            // alpha 0 (the C# arm `:5056-5063` writes NO alpha — the
            // stock `:779`), so the fade is a no-op on the rowed kind;
            // ported verbatim for its shape (a hostile spawn carrying a
            // nonzero alpha fades, as in vanilla).
            p.alpha -= 40;
            if p.alpha < 0 {
                p.alpha = 0;
            }
            // `:54921` — `spriteDirection = base.direction` (the
            // velocity-sign stand-in, the slices A/B/C/D convention:
            // the C# updates `direction` from `velocity.X`'s sign after
            // each sub-step's movement, `:17016-17026`).
            p.sprite_direction = if p.vel.x < 0.0 { -1 } else { 1 };
            // `:54922-54931` — `frameCounter++`, at 3: `frame++`,
            // `frameCounter = 0`, wrap at 4 (`Main.projFrames[435] = 4`,
            // `Main.cs:8532`, the c11 row's `proj_frames`).
            p.frame_counter += 1;
            if p.frame_counter >= 3 {
                p.frame += 1;
                p.frame_counter = 0;
                if p.frame >= 4 {
                    p.frame = 0;
                }
            }
            // `:54932` — the light (0.3, 0.8, 1.1) SKIPPED (the
            // proj_lights layer's census).
            // `flag3 = false` (`:55992`): the counter rests, the generic
            // gravity never fires — a straight bolt. The rotation tail
            // is the 435/459/682/709 arm (`:57642-57648`).
            finish(p, world, true, npcs, immune);
        }
        NEBULA_LASER => {
            // `:55361-55365` — the `ai[1] == 0f` one-shot latch: the C#
            // sets `ai[1] = 1f` THEN plays `SoundID.Item12` at
            // `base.position`; the cue rides `wants_sound` (the S1-E-21h
            // drain — the slice-A `latch_ai1` convention).
            if p.ai[1] == 0.0 {
                p.ai[1] = 1.0;
                p.wants_sound = Some((2, 12, p.pos.x, p.pos.y, 0.0, 1.0));
            }
            // `:55635-55649` — the per-type alpha switch's case 576/577:
            // `localAI[1]++`; while `> 2f`, `alpha -= 15` clamp 0. The
            // d11 row seeds alpha 255 (`:6265`): ticks 1-2 count only,
            // the fade fires from tick 3 (255 − 15×17 → 0 at tick 19).
            p.local_ai[1] += 1.0;
            if p.local_ai[1] > 2.0 {
                if p.alpha > 0 {
                    p.alpha -= 15;
                }
                if p.alpha < 0 {
                    p.alpha = 0;
                }
            }
            // `:56296-56308` — the light (0.4, 0.2, 0.4) SKIPPED (the
            // proj_lights layer's census); the 5-dust-242 trail
            // (`:56299-56307`) keeps its bodies unspawned but consumes
            // their draws so the stream stays aligned: 5 × 7 = 35 per
            // tick (`consume_dust_242_draws` — the six `NewDust`
            // internals plus the type-242 `Next(-10, 6)`). The C# loop is
            // unconditional at the call site; the `Dust.cs:98-101`
            // on-screen cull lives INSIDE `NewDust` and would zero them
            // off-camera, but this module carries no screen state (the
            // slice-B arms skip the same cull).
            for _ in 0..5 {
                consume_dust_242_draws(rng);
            }
            // `flag3 = false` (`:56008`): the counter rests, the generic
            // gravity never fires — a straight laser. The rotation tail
            // is the DEFAULT (`:57750` — 576 is not in the :57642 arm).
            finish(p, world, false, npcs, immune);
        }
        MONK_STAFF_T3_ALT_SHOT => {
            // `:54696-54725` — the head block. `:54698-54702`:
            // `alpha -= 30`, clamp 0 (the d15 row seeds alpha 255,
            // `:7513`).
            p.alpha -= 30;
            if p.alpha < 0 {
                p.alpha = 0;
            }
            // `:54703` — `spriteDirection = base.direction` (the
            // velocity-sign stand-in, module doc).
            p.sprite_direction = if p.vel.x < 0.0 { -1 } else { 1 };
            // `:54704-54713` — `frameCounter++`, at 3: `frame++`,
            // `frameCounter = 0`, wrap at 3 (`Main.projFrames[709] = 3`,
            // `Main.cs:8554`, the d15 row's `proj_frames`).
            p.frame_counter += 1;
            if p.frame_counter >= 3 {
                p.frame += 1;
                p.frame_counter = 0;
                if p.frame >= 3 {
                    p.frame = 0;
                }
            }
            // `:54714` — the light (0.4, 0.85, 0.9) SKIPPED (the
            // proj_lights layer's census).
            // `:54715-54718` — the `ai[1] == 0f` first-tick
            // `PlayTrackedSound(DD2_SkyDragonsFuryShot)` cue FOLDS to the
            // inert no-cue latch (the pool has no tracked-sound layer,
            // S1-E-23 — the d15 `projectile_ai_dd2` ghast/twister
            // precedent). The `ai[1]` AGE state rides alone below; the
            // C#'s gate reads `ai[1]` BEFORE the increment, so the cue
            // would fire on tick 1 only — the fold keeps no state.
            // `:54719-54724` — `ai[1]++`; at `>= 30f`: `Kill(); return`.
            // The d15 spawn carries `ai1: None` (the age starts at 0), so
            // the kill fires on tick 30 — BEFORE the flight/rotation tail
            // (the C# `return` exits AI_001, skipping the counter, the
            // gravity chain, the rotation and the clamp). The port's
            // death convention (`active = false`, `time_left = 0`) plus
            // the `kill_time_left` capture (`Kill()`'s `num`, `:70649`)
            // the pool's death hooks read. The Kill-hook half
            // (`:73372-73388`, the 1110 circle spawn + the sibling pull)
            // is the g1 Kill-hook lane's deferred set — census 26f F3.
            p.ai[1] += 1.0;
            if p.ai[1] >= 30.0 {
                p.kill_time_left = p.time_left;
                p.active = false;
                p.time_left = 0;
                return;
            }
            // `flag3 = false` (`:56025`): the counter rests, the generic
            // gravity never fires — a straight shot. The rotation tail
            // is the 435/459/682/709 arm (`:57642-57648`).
            finish(p, world, true, npcs, immune);
        }
        _ => unreachable!("the dispatch gates on SLICE_E_KINDS"),
    }
}

/// The shared tail: the `flag3` counter rests for every slice-E kind
/// (`:55992`/`:56008`/`:56025` — no `ai[0]++` at `:56038-56041`), no
/// gravity-chain arm names them (the generic `:57568` tail is unreachable
/// with the resting counter), then the rotation tail, the `flag8` clamp
/// (`:57753-57768` — the exact C# +16 bound, module doc), then the
/// movement stand-in. `dir_split_rot` selects the `:57642-57648` arm
/// (435/709) over the `:57750` default (576).
fn finish(p: &mut Projectile, world: &World, dir_split_rot: bool, npcs: &[Npc], immune: &[i32]) {
    if dir_split_rot {
        // `Projectile.cs:57642-57648` — `rotation =
        // velocity.ToRotation()`; `if (direction == -1) rotation += π`.
        // The velocity-sign stand-in for `base.direction` (module doc).
        p.rot = p.vel.y.atan2(p.vel.x);
        if p.vel.x < 0.0 {
            p.rot += std::f32::consts::PI;
        }
    } else {
        // `Projectile.cs:57750` — the default tail (the literal 1.57).
        p.rot = p.vel.y.atan2(p.vel.x) + 1.57;
    }
    // `Projectile.cs:57753-57768` — `flag8` is true for every slice-E
    // kind (only 577 opts out, unrowed); `flag4` is false, so just the
    // +16 bound.
    if p.vel.y > 16.0 {
        p.vel.y = 16.0;
    }
    // `Projectile.cs:57769-57793` — the Harpy-charm tail (W4-f20 F7).
    crate::projectile_harpy_charm::charm_tail(p, world, npcs, immune);
    move_only(p, world);
}

/// The movement stand-in — a verbatim replication of `ai_style1_flight`'s
/// integration (the `HandleMovement` default arm `Projectile.cs:19843-
/// 19848`, slices A/B/C/D's `move_only`).
fn move_only(p: &mut Projectile, world: &World) {
    if p.tile_collide {
        let nx = p.pos.x + p.vel.x;
        let ny = p.pos.y + p.vel.y;
        let hit_x = crate::player::collides_rect(world, nx, p.pos.y, p.w, p.h);
        let hit_y = crate::player::collides_rect(world, p.pos.x, ny, p.w, p.h);
        if hit_x || hit_y {
            p.active = false;
            p.time_left = 0;
        } else {
            // S1-P-i57 / B484-6 — the `ai_style1_flight` swap rides here
            // too, as slices A/B/C/D do: `:20441`'s `wet ? wetVelocity :
            // velocity` via `wet_velocity` (the `:17612-17655` wet drag).
            p.pos += crate::projectile_wet::wet_velocity(p, world);
        }
    } else {
        p.pos += p.vel;
    }
}

// =====================================================================
// Witness tests — WRITTEN, NOT RUN (code-only mode: no cargo/rustc).
// Every expected value below is hand-derived from the cited C# lines;
// the RNG-order argument is by construction (`rng` reaches only the 576
// trail, whose 35-draw-per-tick count has its own witness below).
// The rows live on c11/d11/d15 — the witnesses hand-build the row slice
// (the d7 unwired-module precedent), never `proj_data`.
// =====================================================================
#[cfg(test)]
mod tests {
    use super::*;
    use tr_core::TILE_PX;

    /// A tile-free world: the flight witnesses run in open air.
    fn world() -> World {
        World::new("t".into(), 512, 64)
    }

    /// One witness tick through the slice-E arm. The state witnesses read
    /// no draw values (the only consumer, the 576 trail, discards them),
    /// so a fresh stream per tick leaves their expectations unchanged —
    /// the draw COUNT has its own witness below.
    fn tick(p: &mut Projectile, w: &World) {
        step(
            p,
            w,
            &[],
            &[],
            &mut tr_core::unified_random::UnifiedRandom::new(0),
        );
    }

    /// A slot carrying the 435 row slice BY HAND (`Projectile.cs:5056-
    /// 5063` — the c11 row `a9b22f05`): 10x10, hostile, ignoreWater, the
    /// stock penetrate 1 (`:774`) / tileCollide true (`:775`) / timeLeft
    /// 3600 (`:787`) / alpha 0 (`:779`) / scale 1 / extraUpdates 0.
    /// Field-by-field on `Default` — the struct has private bookkeeping
    /// fields (E0451 outside projectile.rs).
    fn bolt(vx: f32, vy: f32) -> Projectile {
        let mut p = Projectile::default();
        p.active = true;
        p.kind = MARTIAN_TURRET_BOLT;
        p.owner = 255; // the hostile shot (the c11 spawn seam)
        p.pos = Vec2::new(10.0 * TILE_PX, 10.0 * TILE_PX);
        p.vel = Vec2::new(vx, vy);
        p.w = 10.0;
        p.h = 10.0;
        p.tile_collide = true;
        p.alpha = 0;
        p.scale = 1.0;
        p.time_left = 3600;
        p.penetrate = 1;
        p.extra_updates = 0;
        p
    }

    /// A slot carrying the 576 row slice BY HAND (`Projectile.cs:6258-
    /// 6269` — the d11 row): 4x4, hostile, penetrate −1, alpha 255,
    /// extraUpdates 2, scale 1.2, timeLeft 600, the stock tileCollide
    /// true (`:775`).
    fn laser(vx: f32, vy: f32) -> Projectile {
        let mut p = Projectile::default();
        p.active = true;
        p.kind = NEBULA_LASER;
        p.owner = 255; // the hostile shot (the 574 eye's release)
        p.pos = Vec2::new(10.0 * TILE_PX, 10.0 * TILE_PX);
        p.vel = Vec2::new(vx, vy);
        p.w = 4.0;
        p.h = 4.0;
        p.tile_collide = true;
        p.alpha = 255;
        p.scale = 1.2;
        p.time_left = 600;
        p.penetrate = -1;
        p.extra_updates = 2;
        p
    }

    /// A slot carrying the 709 row slice BY HAND (`Projectile.cs:7508-
    /// 7520` — the d15 row `79576fbf`): 12x12, friendly melee, alpha 255,
    /// ignoreWater, extraUpdates 1, scale 0.6, the stock penetrate 1
    /// (`:774`) / tileCollide true (`:775`) / timeLeft 3600 (`:787`).
    /// The d15 spawn carries `ai1: None` — the age starts at 0.
    fn shot(vx: f32, vy: f32) -> Projectile {
        let mut p = Projectile::default();
        p.active = true;
        p.kind = MONK_STAFF_T3_ALT_SHOT;
        p.owner = 0; // the local player's volley (the d15 spawn seam)
        p.pos = Vec2::new(10.0 * TILE_PX, 10.0 * TILE_PX);
        p.vel = Vec2::new(vx, vy);
        p.w = 12.0;
        p.h = 12.0;
        p.tile_collide = true;
        p.alpha = 255;
        p.scale = 0.6;
        p.time_left = 3600;
        p.penetrate = 1;
        p.extra_updates = 1;
        p
    }

    /// The gate is disjoint from A/B/C/D's kind lists and the generic
    /// arrows — `covers` is the seam's whole contract.
    #[test]
    fn w4_f20e_the_gate_is_disjoint_from_a_b_c_and_d() {
        for k in crate::projectile_ai001_a::SLICE_A_KINDS {
            assert!(!covers(k), "slice A owns {k}");
        }
        for k in crate::projectile_ai001_b::SLICE_B_KINDS {
            assert!(!covers(k), "slice B owns {k}");
        }
        for k in crate::projectile_ai001_c::SLICE_C_KINDS {
            assert!(!covers(k), "slice C owns {k}");
        }
        for k in crate::projectile_ai001_d::SLICE_D_KINDS {
            assert!(!covers(k), "slice D owns {k}");
        }
        assert!(!covers(1)); // the generic arrow
        assert!(!covers(2)); // the flame arrow
        assert!(!covers(436)); // the Scrambler keeps slice A
        assert!(!covers(459)); // the Charged Blaster keeps its rider
        assert!(!covers(577)); // the 577 sibling stays unrowed (d11)
        assert!(!covers(708)); // the T3-alt swing keeps the d15 142 arm
        for k in SLICE_E_KINDS {
            assert!(covers(k));
        }
    }

    /// 435 (`:54909-54933`, `:55992` flag3 = false): 30 ticks at (2, 0)
    /// → ai[1] = 1 (the tick-1 latch), the Item12 cue queued ONCE, alpha
    /// stays 0 (the row seeds 0; −40 clamps), ai[0] = 0 (rests), vel.y =
    /// 0 (no gravity), the 3-tick frame machine advances 10 times →
    /// frame 10 mod 4 = 2, spriteDirection 1, rot = atan2(0, 2) = 0.
    #[test]
    fn w4_f20e_the_turret_bolt_latches_frames_and_flies_straight() {
        let w = world();
        let mut p = bolt(2.0, 0.0);
        tick(&mut p, &w);
        assert_eq!(p.ai[1], 1.0, "the one-shot latch (`:54913`)");
        assert_eq!(
            p.wants_sound,
            Some((2, 12, 160.0, 160.0, 0.0, 1.0)),
            "the Item12 cue at base.position (`:54914`)"
        );
        p.wants_sound = None; // the drain consumed it (the pass tail)
        for _ in 0..29 {
            tick(&mut p, &w);
        }
        assert_eq!(p.ai[1], 1.0, "the latch never re-arms");
        assert_eq!(p.wants_sound, None, "one cue per life");
        assert_eq!(p.alpha, 0, "the row seeds 0; −40 clamps (`:54916`)");
        assert_eq!(p.ai[0], 0.0, "flag3 = false (`:55992`)");
        assert_eq!(p.vel.y, 0.0, "no gravity — the counter rests");
        assert_eq!(p.frame, 2, "30 ticks / 3 = 10 advances mod 4 (`:54927`)");
        assert_eq!(p.frame_counter, 0, "the 3-tick cadence (`:54923`)");
        assert_eq!(p.sprite_direction, 1, "vx > 0 (`:54921`)");
        assert!(p.rot.abs() < 1e-6, "atan2(0, 2) = 0 (`:57644`)");
        assert!((p.pos.x - (160.0 + 60.0)).abs() < 1e-4, "2 px/tick × 30");
    }

    /// 435's left-facing tail (`:57645-57647`): from (−2, 0) →
    /// spriteDirection −1, rot = atan2(0, −2) + π = 2π.
    #[test]
    fn w4_f20e_the_turret_bolt_adds_pi_when_left_facing() {
        let w = world();
        let mut p = bolt(-2.0, 0.0);
        tick(&mut p, &w);
        assert_eq!(p.sprite_direction, -1, "vx < 0 (`:54921`)");
        let want = p.vel.y.atan2(p.vel.x) + std::f32::consts::PI;
        assert!((p.rot - want).abs() < 1e-6, "(`:57646`)");
    }

    /// 435's fade shape (`:54916-54920`): a spawn carrying alpha 255
    /// (the hostile-seam override) fades −40/tick → 0 after 7 ticks
    /// (255→215→175→135→95→55→15→0), then stays 0.
    #[test]
    fn w4_f20e_the_turret_bolt_fades_a_nonzero_alpha_at_forty() {
        let w = world();
        let mut p = bolt(2.0, 0.0);
        p.alpha = 255;
        for _ in 0..7 {
            tick(&mut p, &w);
        }
        assert_eq!(p.alpha, 0, "255 - 40×7 clamps at 0 (`:54918`)");
        tick(&mut p, &w);
        assert_eq!(p.alpha, 0, "the clamp holds");
    }

    /// 576 (`:55361-55365` latch, `:55635-55649` fade, `:56008` flag3 =
    /// false): the latch fires on tick 1 with ONE Item12 cue; localAI[1]
    /// counts every tick; the fade starts at tick 3 (localAI[1] > 2).
    /// After 2 ticks: alpha still 255, localAI[1] = 2. After 19 ticks:
    /// 17 fade ticks × 15 = 255 → alpha 0, localAI[1] = 19.
    #[test]
    fn w4_f20e_the_nebula_laser_latches_and_fades_after_two() {
        let w = world();
        let mut p = laser(3.0, 0.0);
        tick(&mut p, &w);
        assert_eq!(p.ai[1], 1.0, "the one-shot latch (`:55363`)");
        assert_eq!(
            p.wants_sound,
            Some((2, 12, 160.0, 160.0, 0.0, 1.0)),
            "the Item12 cue at base.position (`:55364`)"
        );
        p.wants_sound = None; // the drain consumed it (the pass tail)
        tick(&mut p, &w);
        assert_eq!(p.local_ai[1], 2.0, "the counter (`:55637`)");
        assert_eq!(p.alpha, 255, "the fade gate is > 2 (`:55638`)");
        assert_eq!(p.wants_sound, None, "one cue per life");
        for _ in 0..17 {
            tick(&mut p, &w);
        }
        assert_eq!(p.local_ai[1], 19.0);
        assert_eq!(p.alpha, 0, "255 - 15×17 clamps at 0 (`:55642`)");
        assert_eq!(p.ai[0], 0.0, "flag3 = false (`:56008`)");
        assert_eq!(p.vel.y, 0.0, "no gravity — the counter rests");
        // The DEFAULT rotation tail (`:57750`): atan2(0, 3) + 1.57.
        assert!((p.rot - 1.57).abs() < 1e-6);
        assert!((p.pos.x - (160.0 + 57.0)).abs() < 1e-4, "3 px/tick × 19");
    }

    /// 576's left-facing default tail (`:57750` — NOT the :57642 arm):
    /// from (−3, 0) → rot = atan2(0, −3) + 1.57 = π + 1.57, NO extra π.
    #[test]
    fn w4_f20e_the_nebula_laser_keeps_the_default_rotation() {
        let w = world();
        let mut p = laser(-3.0, 0.0);
        tick(&mut p, &w);
        let want = p.vel.y.atan2(p.vel.x) + 1.57;
        assert!((p.rot - want).abs() < 1e-6, "(`:57750`)");
    }

    /// `projectile_ai001_e_96` — the 576's 5-dust-242 trail (`:56299-56307`)
    /// consumes 5 bodies × 7 draws per tick (the six `Dust.NewDust`
    /// internals, `Dust.cs:170-190`, plus the type-242 `Next(-10, 6)` at
    /// `:216`); the 435 and 709 arms draw nothing.
    #[test]
    fn w4_f20e_only_the_nebula_laser_consumes_the_dust_stream() {
        /// A draw counter: every `Next`/`NextFloat` sample is one step.
        struct Count(usize);
        impl DropRng for Count {
            fn next_range(&mut self, _min: i32, _max: i32) -> i32 {
                self.0 += 1;
                0
            }
            fn next_float(&mut self) -> f32 {
                self.0 += 1;
                0.0
            }
        }
        let w = world();
        // 576: 35 draws on the first tick (the loop is unconditional) and
        // 35 more on the second.
        let mut p = laser(3.0, 0.0);
        let mut count = Count(0);
        step(&mut p, &w, &[], &[], &mut count);
        assert_eq!(count.0, 35, "5 × (6 NewDust internals + the :216 roll)");
        step(&mut p, &w, &[], &[], &mut count);
        assert_eq!(count.0, 70, "35 per tick, not one-shot");
        // 435 and 709: no dust in their blocks.
        let mut b = bolt(2.0, 0.0);
        let mut bolt_count = Count(0);
        step(&mut b, &w, &[], &[], &mut bolt_count);
        assert_eq!(bolt_count.0, 0, "the turret bolt draws nothing (`:54909-54933`)");
        let mut s = shot(4.0, 0.0);
        let mut shot_count = Count(0);
        step(&mut s, &w, &[], &[], &mut shot_count);
        assert_eq!(shot_count.0, 0, "the monk shot draws nothing (`:54696-54725`)");
    }

    /// 709 (`:54696-54725`, `:56025` flag3 = false): 29 ticks at (4, 0)
    /// → ai[1] = 29 (alive), alpha 255 − 30×9 → 0 (9 ticks: 255→225→…→
    /// 15→0 at the 9th), ai[0] = 0 (rests), vel.y = 0, the 3-tick frame
    /// machine advances 9 times → frame 9 mod 3 = 0, spriteDirection 1,
    /// rot = atan2(0, 4) = 0. NO tracked-sound state (the fold).
    #[test]
    fn w4_f20e_the_monk_shot_fades_frames_and_counts_to_twenty_nine() {
        let w = world();
        let mut p = shot(4.0, 0.0);
        for _ in 0..29 {
            tick(&mut p, &w);
        }
        assert!(p.active, "alive at ai[1] = 29 (`:54720`)");
        assert_eq!(p.ai[1], 29.0, "the age counter (`:54719`)");
        assert_eq!(p.alpha, 0, "255 - 30×9 clamps at 0 (`:54699`)");
        assert_eq!(p.ai[0], 0.0, "flag3 = false (`:56025`)");
        assert_eq!(p.vel.y, 0.0, "no gravity — the counter rests");
        assert_eq!(p.frame, 0, "29 ticks / 3 = 9 advances mod 3 (`:54709`)");
        assert_eq!(p.frame_counter, 2, "29 mod 3 = 2 (`:54705`)");
        assert_eq!(p.sprite_direction, 1, "vx > 0 (`:54703`)");
        assert!(p.rot.abs() < 1e-6, "atan2(0, 4) = 0 (`:57644`)");
        assert!((p.pos.x - (160.0 + 116.0)).abs() < 1e-4, "4 px/tick × 29");
    }

    /// 709's 30-tick kill (`:54720-54724`): the 30th tick increments
    /// ai[1] to 30 → `Kill(); return` BEFORE the flight tail — the slot
    /// dies, `kill_time_left` captures the pre-kill life, and the
    /// position does NOT advance on the kill tick (the C# return skips
    /// the movement; the port's `step` returns before `finish`).
    #[test]
    fn w4_f20e_the_monk_shot_kills_at_thirty_before_the_flight() {
        let w = world();
        let mut p = shot(4.0, 0.0);
        for _ in 0..29 {
            tick(&mut p, &w);
        }
        let x_before = p.pos.x;
        let life_before = p.time_left;
        tick(&mut p, &w);
        assert!(!p.active, "the 30-tick kill (`:54722`)");
        assert_eq!(p.time_left, 0, "the death convention");
        assert_eq!(p.ai[1], 30.0, "the increment precedes the kill");
        assert_eq!(p.kill_time_left, life_before, "Kill()'s num (`:70649`)");
        assert_eq!(p.pos.x, x_before, "the return skips the movement");
    }

    /// 709's left-facing tail (`:57645-57647`): from (−4, 0) →
    /// spriteDirection −1, rot = atan2(0, −4) + π.
    #[test]
    fn w4_f20e_the_monk_shot_adds_pi_when_left_facing() {
        let w = world();
        let mut p = shot(-4.0, 0.0);
        tick(&mut p, &w);
        assert_eq!(p.sprite_direction, -1, "vx < 0 (`:54703`)");
        let want = p.vel.y.atan2(p.vel.x) + std::f32::consts::PI;
        assert!((p.rot - want).abs() < 1e-6, "(`:57646`)");
    }
}
