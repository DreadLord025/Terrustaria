//! W4-f20 slice E — `AI_001`'s per-type arms for the aiStyle-1 kinds the
//! round-b row branches ROWED but left on the generic `ai_arrow`
//! (`Projectile.cs:54002-57794`). The round-2 census
//! (`docs/research/26f`) re-scanned every pushed branch's `proj_data`:
//! exactly two kinds gained aiStyle-1 rows whose per-type C# state was
//! never ported — 435 MartianTurretBolt (W4-c11 `a9b22f05`) and 576
//! NebulaLaser (W4-d11). 709 MonkStaffT3AltShot (W4-d15 `79576fbf`) is
//! deliberately NOT here: `projectile_ai_dd2_shots` claims 709 with its
//! `covers()` gate ordered BEFORE this one (the `kind if
//! crate::projectile_ai_dd2_shots::covers(kind)` arm in
//! `projectile.rs::Projectiles::update_dust`), porting the same
//! `Projectile.cs:55642-55671` block with the live `direction` and a real
//! tracked cue — a 709 arm here would be dead code.
//! Kind set ([`SLICE_E_KINDS`]): 435, 576.
//!
//! ROWS ARE LIVE (a06-x118-6): the c11/d11/d15 row branches have merged —
//! `proj_data` yields aiStyle 1 for 435 (`data.rs`'s `MARTIAN_TURRET_BOLT`
//! arm), 576 (`data.rs`'s `NEBULA_LASER` arm) and 709 (`data.rs`'s
//! `SKY_DRAGONS_FURY_SHOT` arm), and this module is dispatched through
//! `covers()` (`crate::projectile_ai001_e::covers`, the `kind if` arm after
//! the dd2 one in `projectile.rs`), so the arms below run in the live sim
//! (they are NOT row-gated inert; the old header's "proj_data returns None
//! here" note is stale). 709 stays out of the kind set only because
//! `projectile_ai_dd2_shots` wins the gate order. The gate below is
//! kind-disjoint from every existing gate by construction (no merge-time
//! dedupe owed — the census verified no other branch ports these overlays).
//!
//! C# structure preserved (the per-kind hooks above the flight, the
//! `flag3` counter switch `:55947-56037`, the gravity else-if chain
//! `:56753-57580`, the rotation tail chain `:57582-57751`, the `flag8`
//! clamp `:57753-57768`):
//! - BOTH kinds are on the `flag3 = false` skip list (435 `:55992`,
//!   576 `:56008`) — the flight counter rests at 0, neither is named in
//!   any gravity-chain arm, so the generic `ai[0] >= 15f` tail
//!   (`:57568`) is unreachable: both slice-E kinds fly exactly straight
//!   (the slice-D STAKE argument).
//! - 435 takes the rotation arm `:57642-57648` (`ToRotation()`, +π when
//!   `direction == -1` — the 459/682 siblings' arm); 576 takes the
//!   default `:57750` (`Atan2(vy, vx) + 1.57f`).
//!
//! RNG: only the 576's 5-dust-242 trail (`:57262-57270`, the plain
//! `NewDust` overload; the dust citations here are re-pinned to the current
//! `decompiled/Terraria/Projectile.cs` — the W4-f20 cites elsewhere in this
//! header keep their older base) draws `Main.rand`. The bodies stay unspawned — the
//! a06-x118-2 cross-file gap: spawning needs the live `DustPool`/`SpawnCtx`
//! threaded into this module from the dispatch (the slice-A
//! `crate::projectile_ai001_a::ai001_slice_a_dust` precedent, whose dispatch
//! arm already has both values in scope) — but the stream is consumed: seven
//! draws per body (the six `NewDust` internals, `Dust.cs:177-198`, plus the
//! type-242 `Next(-10, 6)` at `:223`) — 5 × 7 = 35 draws per tick on the
//! `UpdateProjectiles` stream (`Main.cs:17775-17777`). Deviation vs C#: this
//! replay always spends 35 draws, while C# spends 0 per body culled
//! off-screen (`Dust.cs:102-108`, inside `NewDust`, which needs the screen
//! rect this module does not carry) and can spend one gate draw per body in
//! the `Main.maxDustToDraw` pressure bands (`:121-155`). No other slice-E
//! state path draws. The 435/576 `SoundID.Item12` cues ride `wants_sound`
//! (the S1-E-21h drain, no draws). The lights (`:54932`, `:57261`) are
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
//! witnesses hand-build the row slice (the c11/d11 rows are live in
//! `data.rs`, but the tests bypass `proj_data` to stay dispatch-free).

use glam::Vec2;
use tr_core::World;
use tr_core::loot::DropRng;

use crate::npc::Npc;
use crate::projectile::Projectile;

/// `ProjectileID.MartianTurretBolt` (435) — the W4-c11 row's kind
/// (`Projectile.cs:5056-5063`). Module-private mirror of the `data.rs`
/// `MARTIAN_TURRET_BOLT` arm (aiStyle 1 — a06-x118-6).
const MARTIAN_TURRET_BOLT: u16 = 435;
/// `ProjectileID.NebulaLaser` (576) — the W4-d11 row's kind
/// (`Projectile.cs:6258-6269`). Module-private mirror of the `data.rs`
/// `NEBULA_LASER` arm (aiStyle 1 — a06-x118-6).
const NEBULA_LASER: u16 = 576;

/// The slice-E kind set — kind-disjoint from `projectile_ai001_a/b/c/d`,
/// the riders, the frostmoon/moonlord/darts/special-arrow/special-bullet
/// gates, the javelin and the Book of Skulls (the seam chains E after D),
/// and from `projectile_ai_dd2_shots` (which claims 709 first).
pub(crate) const SLICE_E_KINDS: [u16; 2] = [
    MARTIAN_TURRET_BOLT, // 435
    NEBULA_LASER,        // 576
];

/// Whether this module owns the kind's aiStyle-1 arm.
pub(crate) fn covers(kind: u16) -> bool {
    SLICE_E_KINDS.contains(&kind)
}

/// Consume the seven `Main.rand` draws one `Dust.NewDust` body spends for
/// the 576's dust type 242 (`Dust.cs:177-198` plus the type-242 velocity
/// roll at `:221-226`): the two `Next(1)` box offsets (width/height < 5
/// clamp to 5), the two `Next(-20, 21)` velocity rolls, the `Next(3)`
/// frame-Y pick, the `Next(-20, 21)` scale roll, and the type-242
/// `Next(-10, 6)`. The pressure-band gates (`Dust.cs:110-159`) depend on
/// the live pool slot this module does not model (the slice-B B483-3/4/5
/// convention); `ChildSafety.Disabled` is TRUE by default
/// (`GameContent/ChildSafety.cs:33`), so the `:201-220` re-roll never
/// runs. The dust bodies stay unspawned (a06-x118-2, the cross-file
/// `DustPool` gap — module doc) — only the stream step is reproduced.
fn consume_dust_242_draws(rng: &mut dyn DropRng) {
    let _ = rng.next_max(1); // position.X (`num2 - 4`, `:177`)
    let _ = rng.next_max(1); // position.Y (`num3 - 4`, `:178`)
    let _ = rng.next_range(-20, 21); // velocity.X (`:179`)
    let _ = rng.next_range(-20, 21); // velocity.Y (`:180`)
    let _ = rng.next_max(3); // frame.Y (`:182`)
    let _ = rng.next_range(-20, 21); // scale (`:197`)
    let _ = rng.next_range(-10, 6); // the type-242 velocity.Y overwrite (`:223`)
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
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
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
            // `:57259-57271` — the light (0.4, 0.2, 0.4) at `:57261` SKIPPED
            // (the proj_lights layer's census); the 5-dust-242 trail
            // (`:57262-57270`): five `Dust.NewDust(position, width, height,
            // 242, velocity.X, velocity.Y, 100)` calls on the live pool, so
            // `NewDust`'s own guards/cull (`Dust.cs:77-108`, 0 draws off-screen)
            // and pressure bands (`:121-155`) run first, then the post-spawn
            // writes (`velocity = Zero`, `position -= velocity / 5f * num153`,
            // `noGravity`, `scale = 0.8f`, `noLight`).
            for num153 in 0..5 {
                let idx = dust.new_dust(
                    &mut crate::projectile_trail_dust::DustDraw(rng),
                    dust_ctx,
                    world,
                    p.pos,
                    p.w as i32,
                    p.h as i32,
                    242,
                    p.vel.x,
                    p.vel.y,
                    100,
                    tr_core::particles::Color::default(),
                    1.0,
                );
                if let Some(d) = dust.slots_mut().get_mut(idx) {
                    d.velocity = Vec2::ZERO;
                    d.position -= p.vel / 5.0 * num153 as f32;
                    d.no_gravity = true;
                    d.scale = 0.8;
                    d.no_light = true;
                }
            }
            // `flag3 = false` (`:56008`): the counter rests, the generic
            // gravity never fires — a straight laser. The rotation tail
            // is the DEFAULT (`:57750` — 576 is not in the :57642 arm).
            finish(p, world, false, npcs, immune);
        }
        _ => unreachable!("the dispatch gates on SLICE_E_KINDS"),
    }
}

/// The shared tail: the `flag3` counter rests for every slice-E kind
/// (`:55992`/`:56008` — no `ai[0]++` at `:56038-56041`), no
/// gravity-chain arm names them (the generic `:57568` tail is unreachable
/// with the resting counter), then the rotation tail, the `flag8` clamp
/// (`:57753-57768` — the exact C# +16 bound, module doc), then the
/// movement stand-in. `dir_split_rot` selects the `:57642-57648` arm
/// (435) over the `:57750` default (576).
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
            // `HandleMovement`'s default collision arm (`:19869-19873`):
            // `position += velocity; Kill();` — the `TileCollision` velocity
            // (blocked axis zeroed) is stored back and integrated once before
            // the deactivate.
            p.vel = Vec2::new(
                if hit_x { 0.0 } else { p.vel.x },
                if hit_y { 0.0 } else { p.vel.y },
            );
            p.pos += p.vel;
            p.active = false;
            p.time_left = 0;
        } else {
            // S1-P-i57 / B484-6 — the `ai_style1_flight` swap rides here
            // too, as slices A/B/C/D do: `:20441`'s `wet ? wetVelocity :
            // velocity` via `wet_velocity_mut` (the `:17612-17655` wet drag
            // + the `:17631`/`:17709-17710` velocity write-back).
            p.pos += crate::projectile_wet::wet_velocity_mut(p, world);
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
// The c11/d11 rows are live in `data.rs` (a06-x118-6) — the witnesses still
// hand-build the row slice so they stay dispatch-free (no `proj_data` call).
// =====================================================================
#[cfg(test)]
mod tests {
    use super::*;
    use tr_core::TILE_PX;

    /// A tile-free world: the flight witnesses run in open air.
    fn world() -> World {
        World::new("t".into(), 512, 64)
    }

    /// The scratch dust pool frame ctx (the slice-A witness shape): the
    /// screen covers the whole test world, so `NewDust`'s cull passes.
    fn ctx(w: &World) -> tr_core::particles::SpawnCtx {
        tr_core::particles::SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(
                w.width as f32 * tr_core::TILE_PX,
                w.height as f32 * tr_core::TILE_PX,
            ),
            max_dust_to_draw: 6000,
        }
    }

    /// One witness AI SUB-STEP through the slice-E arm (576 has
    /// extraUpdates = 2 — `Projectile.cs:6306` — so the live dispatcher runs
    /// 3 sub-steps per game tick, `projectile.rs:45342-45344`). The state
    /// witnesses read no draw values; the draw COUNT has its own witness.
    fn substep(p: &mut Projectile, w: &World) {
        let mut dust = tr_core::particles::DustPool::new();
        let c = ctx(w);
        step(
            p,
            w,
            &[],
            &[],
            &mut tr_core::unified_random::UnifiedRandom::new(0),
            &mut dust,
            &c,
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

    /// The gate is disjoint from A/B/C/D's kind lists and the generic
    /// arrows — `covers` is the seam's whole contract. 709 is NOT slice
    /// E's: `projectile_ai_dd2_shots` claims it first (its `covers()` gate
    /// is ordered before this one).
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
        assert!(!covers(709)); // `projectile_ai_dd2_shots` claims 709 first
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
        substep(&mut p, &w);
        assert_eq!(p.ai[1], 1.0, "the one-shot latch (`:54913`)");
        assert_eq!(
            p.wants_sound,
            Some((2, 12, 160.0, 160.0, 0.0, 1.0)),
            "the Item12 cue at base.position (`:54914`)"
        );
        p.wants_sound = None; // the drain consumed it (the pass tail)
        for _ in 0..29 {
            substep(&mut p, &w);
        }
        assert_eq!(p.ai[1], 1.0, "the latch never re-arms");
        assert_eq!(p.wants_sound, None, "one cue per life");
        assert_eq!(p.alpha, 0, "the row seeds 0; −40 clamps (`:54916`)");
        assert_eq!(p.ai[0], 0.0, "flag3 = false (`:55992`)");
        assert_eq!(p.vel.y, 0.0, "no gravity — the counter rests");
        assert_eq!(p.frame, 2, "30 sub-steps / 3 = 10 advances mod 4 (`:54927`)");
        assert_eq!(p.frame_counter, 0, "the 3-step cadence (`:54923`)");
        assert_eq!(p.sprite_direction, 1, "vx > 0 (`:54921`)");
        assert!(p.rot.abs() < 1e-6, "atan2(0, 2) = 0 (`:57644`)");
        assert!((p.pos.x - (160.0 + 60.0)).abs() < 1e-4, "2 px/sub-step × 30");
    }

    /// 435's left-facing tail (`:57645-57647`): from (−2, 0) →
    /// spriteDirection −1, rot = atan2(0, −2) + π = 2π.
    #[test]
    fn w4_f20e_the_turret_bolt_adds_pi_when_left_facing() {
        let w = world();
        let mut p = bolt(-2.0, 0.0);
        substep(&mut p, &w);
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
            substep(&mut p, &w);
        }
        assert_eq!(p.alpha, 0, "255 - 40×7 clamps at 0 (`:54918`)");
        substep(&mut p, &w);
        assert_eq!(p.alpha, 0, "the clamp holds");
    }

    /// 576 (`:55361-55365` latch, `:55635-55649` fade, `:56008` flag3 =
    /// false): the latch fires on sub-step 1 with ONE Item12 cue; localAI[1]
    /// counts every sub-step; the fade starts at sub-step 3 (localAI[1] > 2).
    /// After 2 sub-steps: alpha still 255, localAI[1] = 2. After 19
    /// sub-steps: 17 fade sub-steps × 15 = 255 → alpha 0, localAI[1] = 19.
    #[test]
    fn w4_f20e_the_nebula_laser_latches_and_fades_after_two() {
        let w = world();
        let mut p = laser(3.0, 0.0);
        substep(&mut p, &w);
        assert_eq!(p.ai[1], 1.0, "the one-shot latch (`:55363`)");
        assert_eq!(
            p.wants_sound,
            Some((2, 12, 160.0, 160.0, 0.0, 1.0)),
            "the Item12 cue at base.position (`:55364`)"
        );
        p.wants_sound = None; // the drain consumed it (the pass tail)
        substep(&mut p, &w);
        assert_eq!(p.local_ai[1], 2.0, "the counter (`:55637`)");
        assert_eq!(p.alpha, 255, "the fade gate is > 2 (`:55638`)");
        assert_eq!(p.wants_sound, None, "one cue per life");
        for _ in 0..17 {
            substep(&mut p, &w);
        }
        assert_eq!(p.local_ai[1], 19.0);
        assert_eq!(p.alpha, 0, "255 - 15×17 clamps at 0 (`:55642`)");
        assert_eq!(p.ai[0], 0.0, "flag3 = false (`:56008`)");
        assert_eq!(p.vel.y, 0.0, "no gravity — the counter rests");
        // The DEFAULT rotation tail (`:57750`): atan2(0, 3) + 1.57.
        assert!((p.rot - 1.57).abs() < 1e-6);
        assert!(
            (p.pos.x - (160.0 + 57.0)).abs() < 1e-4,
            "3 px/sub-step × 19 sub-steps"
        );
    }

    /// `c17629` — the live cadence: 576 has `extraUpdates = 2`
    /// (`Projectile.cs:6306`), so `Projectile.Update`'s `numUpdates` loop
    /// runs `extraUpdates + 1 = 3` AI sub-steps per game tick
    /// (`projectile.rs:45342-45344`). 19 game ticks = 57 sub-steps = 171 px
    /// at 3 px/sub-step, and alpha reaches 0 on game tick 7 (21 sub-steps:
    /// localAI[1] = 21 > 2 → 19 fades × 15 = 285 clamped to 0).
    #[test]
    fn w4_f20e_the_nebula_laser_live_cadence_is_three_substeps_per_tick() {
        let w = world();
        let mut p = laser(3.0, 0.0);
        // Game tick 6 = 18 sub-steps: 16 fades → 255 − 240 = 15.
        for _ in 0..6 {
            for _ in 0..3 {
                substep(&mut p, &w);
            }
        }
        assert_eq!(p.local_ai[1], 18.0, "3 sub-steps × 6 ticks");
        assert_eq!(p.alpha, 15, "255 − 15×16 (`:55642`)");
        for _ in 0..3 {
            substep(&mut p, &w);
        }
        assert_eq!(p.local_ai[1], 21.0, "game tick 7");
        assert_eq!(p.alpha, 0, "alpha reaches 0 on game tick 7");
        for _ in 0..12 {
            for _ in 0..3 {
                substep(&mut p, &w);
            }
        }
        assert_eq!(p.local_ai[1], 57.0, "19 ticks = 57 sub-steps");
        assert!(
            (p.pos.x - (160.0 + 171.0)).abs() < 1e-4,
            "3 px/sub-step × 57 sub-steps = 171 px over 19 ticks"
        );
    }

    /// 576's left-facing default tail (`:57750` — NOT the :57642 arm):
    /// from (−3, 0) → rot = atan2(0, −3) + 1.57 = π + 1.57, NO extra π.
    #[test]
    fn w4_f20e_the_nebula_laser_keeps_the_default_rotation() {
        let w = world();
        let mut p = laser(-3.0, 0.0);
        substep(&mut p, &w);
        let want = p.vel.y.atan2(p.vel.x) + 1.57;
        assert!((p.rot - want).abs() < 1e-6, "(`:57750`)");
    }

    /// `projectile_ai001_e_96` — the 576's 5-dust-242 trail (`:57262-57270`)
    /// consumes 5 bodies × 7 draws per tick (the six `Dust.NewDust`
    /// internals, `Dust.cs:177-198`, plus the type-242 `Next(-10, 6)` at
    /// `:223`); the 435 arm draws nothing.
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
        let c = ctx(&w);
        // 576 on-screen: 35 draws per sub-step (5 bodies × 7) and five real
        // type-242 bodies spawned on the pool.
        let mut p = laser(3.0, 0.0);
        let mut dust = tr_core::particles::DustPool::new();
        let mut count = Count(0);
        step(&mut p, &w, &[], &[], &mut count, &mut dust, &c);
        assert_eq!(count.0, 35, "5 × (6 NewDust internals + the :223 roll)");
        let d0 = dust.slots()[0];
        assert_eq!(d0.dust_type, 242, "the trail body is dust 242");
        assert!(d0.active && d0.no_gravity && d0.no_light);
        assert!((d0.scale - 0.8).abs() < 1e-6, "scale = 0.8 (`:57268`)");
        assert_eq!(d0.velocity, Vec2::ZERO, "velocity = Zero (`:57265`)");
        step(&mut p, &w, &[], &[], &mut count, &mut dust, &c);
        assert_eq!(count.0, 70, "35 per sub-step, not one-shot");
        assert_eq!(
            dust.slots().iter().filter(|d| d.active).count(),
            10,
            "5 bodies per sub-step"
        );
        // Off-screen: `Dust.NewDust` returns 6000 before any draw
        // (`Dust.cs:102-108`) — zero draws, zero bodies.
        let mut off = laser(3.0, 0.0);
        off.pos = Vec2::new(2000.0, 2000.0);
        let mut off_dust = tr_core::particles::DustPool::new();
        let mut off_count = Count(0);
        let cull_ctx = tr_core::particles::SpawnCtx {
            screen_size: Vec2::new(100.0, 100.0),
            ..c
        };
        step(&mut off, &w, &[], &[], &mut off_count, &mut off_dust, &cull_ctx);
        assert_eq!(off_count.0, 0, "off-screen cull: no draws");
        assert!(
            off_dust.slots().iter().all(|d| !d.active),
            "off-screen cull: no body spawned"
        );
        // 435: no dust in its block.
        let mut b = bolt(2.0, 0.0);
        let mut bolt_count = Count(0);
        let mut bolt_dust = tr_core::particles::DustPool::new();
        step(&mut b, &w, &[], &[], &mut bolt_count, &mut bolt_dust, &c);
        assert_eq!(bolt_count.0, 0, "the turret bolt draws nothing (`:54909-54933`)");
        assert_eq!(
            bolt_dust.slots().iter().filter(|d| d.active).count(),
            0,
            "the turret bolt spawns no dust"
        );
    }
}
