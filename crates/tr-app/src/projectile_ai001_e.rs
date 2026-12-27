//! W4-f20 slice E — `AI_001`'s per-type arms for the aiStyle-1 kinds the
//! round-b row branches ROWED but left on the generic `ai_arrow`
//! (`Projectile.cs:54933-58760`). The round-2 census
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
//! `flag3` counter switch `:56908-57005`, the gravity else-if chain
//! `:57716-58545`, the rotation tail chain `:58547-58717`, the `flag8`
//! clamp `:58718-58734`):
//! - BOTH kinds are on the `flag3 = false` skip list (435 `:56955`,
//!   576 `:56971`) — the flight counter rests at 0, neither is named in
//!   any gravity-chain arm, so the generic `ai[0] >= 15f` tail
//!   (`:58533`) is unreachable: both slice-E kinds fly exactly straight
//!   (the slice-D STAKE argument).
//! - 435 takes the rotation arm `:58607-58614` (`ToRotation()`, +π when
//!   `direction == -1` — the 459/682 siblings' arm); 576 takes the
//!   default `:58715` (`Atan2(vy, vx) + 1.57f`).
//!
//! RNG: only the 576's 5-dust-242 trail (`:57262-57270`, the plain
//! `NewDust` overload) draws `Main.rand`. The trail spawns on the live
//! `DustPool` (`Dust.NewDust`, `Dust.cs:77-108` culls off-screen with 0
//! draws, `:121-155` pressure bands can spend a gate draw and return
//! early); an acquired slot spends seven draws (the six `NewDust`
//! internals, `Dust.cs:177-198`, plus the type-242 `Next(-10, 6)` at
//! `:223`) and produces the five dust-242 bodies
//! (`position -= velocity / 5f * num153`, `velocity = Zero`, `noGravity`,
//! `scale = 0.8f`, `noLight`) on the `UpdateProjectiles` stream
//! (`Main.cs:17775-17777`). No other slice-E state path draws. The 435/576
//! `SoundID.Item12` cues ride `wants_sound` (the S1-E-21h drain, no
//! draws). The lights (`:55880`, `:57261`) are SKIPPED (the `proj_lights`
//! layer owns the per-kind light census).
//!
//! Movement is the port's documented kill-on-tile stand-in
//! (`HandleMovement`'s default arm `:19843-19848`), replicated verbatim
//! from `ai_style1_flight`'s tail as slices A/B/C/D do. The clamp is the
//! C#'s `flag8` tail EXACTLY (`:58718-58734`): only the +16 bound — the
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
/// (`Projectile.cs:5092-5099`). Module-private mirror of the `data.rs`
/// `MARTIAN_TURRET_BOLT` arm (aiStyle 1 — a06-x118-6).
const MARTIAN_TURRET_BOLT: u16 = 435;
/// `ProjectileID.NebulaLaser` (576) — the W4-d11 row's kind
/// (`Projectile.cs:6298-6309`). Module-private mirror of the `data.rs`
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

/// `AI_001`'s slice-E body for one slot, in the C#'s own block order.
/// W4-f20 F7: `npcs`/`immune` feed the Harpy-charm tail (`:58735-58759`)
/// in `finish` — the slice-E kinds are not arrows (the producer's `arrow`
/// gate never charms them), so the tail is the two-bit no-op for them.
/// `rng` threads the `UpdateProjectiles` stream (`Main.cs:17775-17777`):
/// only the 576's pooled dust-242 trail draws (per body: 0 off-screen, a
/// pressure-band gate under load, else the 7 `NewDust` internals); every
/// other arm draws nothing.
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
            // `:55857-55881` — the head block. `:55859-55863`: the
            // `ai[1] == 0f` one-shot latch — the C# sets `ai[1] = 1f`
            // THEN plays `SoundID.Item12` at `base.position`; the cue
            // rides `wants_sound` (the S1-E-21h drain — the payload is
            // identical either order, the slice-A `latch_ai1` note).
            if p.ai[1] == 0.0 {
                p.ai[1] = 1.0;
                // A04-0080 / `:55862` — the id-2 case-2 pitch roll
                // (`LegacySoundPlayer.cs:632`) draws inline at the play.
                p.wants_sound_prepitch = Some(rng.next_range(-6, 7));
                p.wants_sound = Some((2, 12, p.pos.x, p.pos.y, 0.0, 1.0));
            }
            // `:55864-55868` — `alpha -= 40`, clamp 0. The c11 row seeds
            // alpha 0 (the C# arm `:5092-5099` writes NO alpha — the
            // stock `:794`), so the fade is a no-op on the rowed kind;
            // ported verbatim for its shape (a hostile spawn carrying a
            // nonzero alpha fades, as in vanilla).
            p.alpha -= 40;
            if p.alpha < 0 {
                p.alpha = 0;
            }
            // `:55869` — `spriteDirection = base.direction`: the persistent
            // `direction` field (default 1, rewritten from `velocity.X`'s
            // sign after each sub-step's movement, `:17026-17036`), so on
            // the first sub-step it is still the spawn value.
            p.sprite_direction = p.direction;
            // `:55870-55880` — `frameCounter++`, at 3: `frame++`,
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
            // `:55880` — the light (0.3, 0.8, 1.1) SKIPPED (the
            // proj_lights layer's census).
            // `flag3 = false` (`:56955`): the counter rests, the generic
            // gravity never fires — a straight bolt. The rotation tail
            // is the 435/459/682/709 arm (`:58607-58614`).
            finish(p, world, true, npcs, immune);
        }
        NEBULA_LASER => {
            // `:56310-56314` — the `ai[1] == 0f` one-shot latch: the C#
            // sets `ai[1] = 1f` THEN plays `SoundID.Item12` at
            // `base.position`; the cue rides `wants_sound` (the S1-E-21h
            // drain — the slice-A `latch_ai1` convention).
            if p.ai[1] == 0.0 {
                p.ai[1] = 1.0;
                // A04-0080 / `:56313` — the id-2 case-2 pitch roll
                // (`LegacySoundPlayer.cs:632`) draws inline at the play,
                // BEFORE the 5-dust-242 trail (`:57262-57270`) below.
                p.wants_sound_prepitch = Some(rng.next_range(-6, 7));
                p.wants_sound = Some((2, 12, p.pos.x, p.pos.y, 0.0, 1.0));
            }
            // `:56584-56598` — the per-type alpha switch's case 576/577:
            // `localAI[1]++`; while `> 2f`, `alpha -= 15` clamp 0. The
            // d11 row seeds alpha 255 (`:6305`): ticks 1-2 count only,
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
            // `flag3 = false` (`:56971`): the counter rests, the generic
            // gravity never fires — a straight laser. The rotation tail
            // is the DEFAULT (`:58715` — 576 is not in the :58607 arm).
            finish(p, world, false, npcs, immune);
        }
        _ => unreachable!("the dispatch gates on SLICE_E_KINDS"),
    }
}

/// The shared tail: the `flag3` counter rests for every slice-E kind
/// (`:56955`/`:56971` — no `ai[0]++` at `:57001-57004`), no
/// gravity-chain arm names them (the generic `:58533` tail is unreachable
/// with the resting counter), then the rotation tail, the `flag8` clamp
/// (`:58718-58734` — the exact C# +16 bound, module doc), then the
/// movement stand-in. `dir_split_rot` selects the `:58607-58614` arm
/// (435) over the `:58715` default (576).
fn finish(p: &mut Projectile, world: &World, dir_split_rot: bool, npcs: &[Npc], immune: &[i32]) {
    if dir_split_rot {
        // `Projectile.cs:58607-58614` — `rotation =
        // velocity.ToRotation()`; `if (direction == -1) rotation += π`.
        p.rot = p.vel.y.atan2(p.vel.x);
        if p.direction == -1 {
            p.rot += std::f32::consts::PI;
        }
    } else {
        // `Projectile.cs:58715` — the default tail (the literal 1.57).
        p.rot = p.vel.y.atan2(p.vel.x) + 1.57;
    }
    // `Projectile.cs:58718-58734` — `flag8` is true for every slice-E
    // kind (only 577 opts out, unrowed); `flag4` is false, so just the
    // +16 bound.
    if p.vel.y > 16.0 {
        p.vel.y = 16.0;
    }
    // `Projectile.cs:58735-58759` — the Harpy-charm tail (W4-f20 F7).
    crate::projectile_harpy_charm::charm_tail(p, world, npcs, immune);
    move_only(p, world);
}

/// The movement stand-in — a verbatim replication of `ai_style1_flight`'s
/// integration (the `HandleMovement` default arm `Projectile.cs:19843-
/// 19848`, slices A/B/C/D's `move_only`).
fn move_only(p: &mut Projectile, world: &World) {
    if p.tile_collide {
        // A04-0079 / `:17602-17603` + `:17865` — the dry TileCollision probes
        // the GetCollisionParams box (slices A/B/C/D's probe shape).
        let (cw, ch, ox, oy) = p.collision_params();
        let bx = p.pos.x + ox;
        let by = p.pos.y + oy;
        let nx = bx + p.vel.x;
        let ny = by + p.vel.y;
        let hit_x = crate::player::collides_rect(world, nx, by, cw, ch);
        let hit_y = crate::player::collides_rect(world, bx, ny, cw, ch);
        if hit_x || hit_y {
            // A04-0079 / `:19869-19873` + `:19878` → `:20460-20467` — the
            // blocked move takes the chain default `position += velocity;
            // Kill();` with the collision-clipped velocity (`:17865`
            // `TileCollision` + `:17904-17906` `SlopeCollision`) and the
            // trailing `UpdatePosition` adds that clipped velocity again
            // (`if (!active) return;` at `:17037` is only after HandleMovement).
            // Mirror slice A/B.
            let tc = crate::collision::tile_collision(
                world,
                [bx, by],
                [p.vel.x, p.vel.y],
                cw,
                ch,
                true,
                true,
            );
            let sc = crate::collision::slope_collision(
                world,
                [bx, by],
                tc.vel,
                cw,
                ch,
                true,
            );
            let clipped = Vec2::new(sc.vel[0], sc.vel[1]);
            p.pos += clipped;
            p.active = false;
            p.time_left = 0;
            p.pos += clipped;
        } else {
            // S1-P-i57 / B484-6 — the `ai_style1_flight` swap rides here
            // too, as slices A/B/C/D do: `:20441`'s `wet ? wetVelocity :
            // velocity` via `wet_velocity_mut` (the `:17612-17655` wet drag
            // + the `:17631`/`:17709-17710` velocity write-back).
            let wet_vel = crate::projectile_wet::wet_velocity_mut(p, world);
            p.pos += wet_vel;
        }
    } else {
        p.pos += p.vel;
    }
}

// =====================================================================
// Witness tests — WRITTEN, NOT RUN (code-only mode: no cargo/rustc).
// Every expected value below is hand-derived from the cited C# lines;
// the RNG-order argument is by construction (`rng` reaches only the 576
// trail, whose draw count has its own witness below).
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

    /// A slot carrying the 435 row slice BY HAND (`Projectile.cs:5092-
    /// 5099` — the c11 row `a9b22f05`): 10x10, hostile, ignoreWater, the
    /// stock penetrate 1 (`:789`) / tileCollide true (`:790`) / timeLeft
    /// 3600 (`:802`) / alpha 0 (`:794`) / scale 1 / extraUpdates 0.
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

    /// A slot carrying the 576 row slice BY HAND (`Projectile.cs:6298-
    /// 6309` — the d11 row): 4x4, hostile, penetrate −1, alpha 255
    /// (`:6305`), extraUpdates 2 (`:6306`), scale 1.2 (`:6307`), timeLeft
    /// 600 (`:6308`), the stock tileCollide true (`:790`).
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

    /// 435 (`:55857-55881`, `:56955` flag3 = false): 30 ticks at (2, 0)
    /// → ai[1] = 1 (the tick-1 latch), the Item12 cue queued ONCE, alpha
    /// stays 0 (the row seeds 0; −40 clamps), ai[0] = 0 (rests), vel.y =
    /// 0 (no gravity), the 3-tick frame machine advances 10 times →
    /// frame 10 mod 4 = 2, spriteDirection 1, rot = atan2(0, 2) = 0.
    #[test]
    fn w4_f20e_the_turret_bolt_latches_frames_and_flies_straight() {
        let w = world();
        let mut p = bolt(2.0, 0.0);
        substep(&mut p, &w);
        assert_eq!(p.ai[1], 1.0, "the one-shot latch (`:55861`)");
        assert_eq!(
            p.wants_sound,
            Some((2, 12, 160.0, 160.0, 0.0, 1.0)),
            "the Item12 cue at base.position (`:55862`)"
        );
        p.wants_sound = None; // the drain consumed it (the pass tail)
        for _ in 0..29 {
            substep(&mut p, &w);
        }
        assert_eq!(p.ai[1], 1.0, "the latch never re-arms");
        assert_eq!(p.wants_sound, None, "one cue per life");
        assert_eq!(p.alpha, 0, "the row seeds 0; −40 clamps (`:55864`)");
        assert_eq!(p.ai[0], 0.0, "flag3 = false (`:56955`)");
        assert_eq!(p.vel.y, 0.0, "no gravity — the counter rests");
        assert_eq!(p.frame, 2, "30 sub-steps / 3 = 10 advances mod 4 (`:55873`)");
        assert_eq!(p.frame_counter, 0, "the 3-step cadence (`:55871`)");
        assert_eq!(p.sprite_direction, 1, "direction 1 (`:55869`)");
        assert!(p.rot.abs() < 1e-6, "atan2(0, 2) = 0 (`:58609`)");
        assert!((p.pos.x - (160.0 + 60.0)).abs() < 1e-4, "2 px/sub-step × 30");
    }

    /// 435's left-facing tail (`:58610-58613`): once `direction` is −1 →
    /// spriteDirection −1, rot = atan2(0, −2) + π = 2π. On the first
    /// sub-step `direction` is still the spawn default 1 (`:55869`), so
    /// the bolt stays unflipped until the post-move direction write.
    #[test]
    fn w4_f20e_the_turret_bolt_adds_pi_when_left_facing() {
        let w = world();
        let mut p = bolt(-2.0, 0.0);
        substep(&mut p, &w);
        assert_eq!(p.sprite_direction, 1, "spawn direction 1 (`:55869`)");
        let want_first = p.vel.y.atan2(p.vel.x);
        assert!(
            (p.rot - want_first).abs() < 1e-6,
            "no +PI while direction == 1 (`:58610`)"
        );
        p.direction = -1;
        substep(&mut p, &w);
        assert_eq!(p.sprite_direction, -1, "direction == -1 (`:55869`)");
        let want = p.vel.y.atan2(p.vel.x) + std::f32::consts::PI;
        assert!((p.rot - want).abs() < 1e-6, "(`:58612`)");
    }

    /// 435's fade shape (`:55864-55868`): a spawn carrying alpha 255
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
        assert_eq!(p.alpha, 0, "255 - 40×7 clamps at 0 (`:55866`)");
        substep(&mut p, &w);
        assert_eq!(p.alpha, 0, "the clamp holds");
    }

    /// 576 (`:56310-56314` latch, `:56584-56598` fade, `:56971` flag3 =
    /// false): the latch fires on sub-step 1 with ONE Item12 cue; localAI[1]
    /// counts every sub-step; the fade starts at sub-step 3 (localAI[1] > 2).
    /// After 2 sub-steps: alpha still 255, localAI[1] = 2. After 19
    /// sub-steps: 17 fade sub-steps × 15 = 255 → alpha 0, localAI[1] = 19.
    #[test]
    fn w4_f20e_the_nebula_laser_latches_and_fades_after_two() {
        let w = world();
        let mut p = laser(3.0, 0.0);
        substep(&mut p, &w);
        assert_eq!(p.ai[1], 1.0, "the one-shot latch (`:56312`)");
        assert_eq!(
            p.wants_sound,
            Some((2, 12, 160.0, 160.0, 0.0, 1.0)),
            "the Item12 cue at base.position (`:56313`)"
        );
        p.wants_sound = None; // the drain consumed it (the pass tail)
        substep(&mut p, &w);
        assert_eq!(p.local_ai[1], 2.0, "the counter (`:56586`)");
        assert_eq!(p.alpha, 255, "the fade gate is > 2 (`:56587`)");
        assert_eq!(p.wants_sound, None, "one cue per life");
        for _ in 0..17 {
            substep(&mut p, &w);
        }
        assert_eq!(p.local_ai[1], 19.0);
        assert_eq!(p.alpha, 0, "255 - 15×17 clamps at 0 (`:56591`)");
        assert_eq!(p.ai[0], 0.0, "flag3 = false (`:56971`)");
        assert_eq!(p.vel.y, 0.0, "no gravity — the counter rests");
        // The DEFAULT rotation tail (`:58715`): atan2(0, 3) + 1.57.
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
        assert_eq!(p.alpha, 15, "255 − 15×16 (`:56591`)");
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

    /// 576's left-facing default tail (`:58715` — NOT the :58607 arm):
    /// from (−3, 0) → rot = atan2(0, −3) + 1.57 = π + 1.57, NO extra π.
    #[test]
    fn w4_f20e_the_nebula_laser_keeps_the_default_rotation() {
        let w = world();
        let mut p = laser(-3.0, 0.0);
        substep(&mut p, &w);
        let want = p.vel.y.atan2(p.vel.x) + 1.57;
        assert!((p.rot - want).abs() < 1e-6, "(`:58715`)");
    }

    /// `projectile_ai001_e_96` — the 576's 5-dust-242 trail (`:57262-57270`)
    /// consumes 5 bodies × 7 draws per tick (the six `Dust.NewDust`
    /// internals, `Dust.cs:177-198`, plus the type-242 `Next(-10, 6)` at
    /// `:223`); the latch sub-step adds the inline case-2 pitch draw
    /// (A04-0080), and the 435 arm draws only its latch pitch.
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
        // 576 on-screen: 1 inline pitch (A04-0080, `:56313`) + 35 draws per
        // sub-step (5 bodies × 7) and five real type-242 bodies.
        let mut p = laser(3.0, 0.0);
        let mut dust = tr_core::particles::DustPool::new();
        let mut count = Count(0);
        step(&mut p, &w, &[], &[], &mut count, &mut dust, &c);
        assert_eq!(count.0, 36, "1 pitch + 5 × (6 NewDust internals + the :223 roll)");
        let d0 = dust.slots()[0];
        assert_eq!(d0.dust_type, 242, "the trail body is dust 242");
        assert!(d0.active && d0.no_gravity && d0.no_light);
        assert!((d0.scale - 0.8).abs() < 1e-6, "scale = 0.8 (`:57268`)");
        assert_eq!(d0.velocity, Vec2::ZERO, "velocity = Zero (`:57265`)");
        step(&mut p, &w, &[], &[], &mut count, &mut dust, &c);
        assert_eq!(count.0, 71, "35 per sub-step, not one-shot; pitch only on the latch");
        assert_eq!(
            dust.slots().iter().filter(|d| d.active).count(),
            10,
            "5 bodies per sub-step"
        );
        // Off-screen: `Dust.NewDust` returns 6000 before any draw
        // (`Dust.cs:102-108`) — zero dust draws/bodies, but the latch play's
        // case-2 pitch roll still draws inline.
        let mut off = laser(3.0, 0.0);
        off.pos = Vec2::new(2000.0, 2000.0);
        let mut off_dust = tr_core::particles::DustPool::new();
        let mut off_count = Count(0);
        let cull_ctx = tr_core::particles::SpawnCtx {
            screen_size: Vec2::new(100.0, 100.0),
            ..c
        };
        step(&mut off, &w, &[], &[], &mut off_count, &mut off_dust, &cull_ctx);
        assert_eq!(off_count.0, 1, "off-screen: only the inline latch pitch draws");
        assert!(
            off_dust.slots().iter().all(|d| !d.active),
            "off-screen cull: no body spawned"
        );
        // 435: no dust in its block — only the latch pitch.
        let mut b = bolt(2.0, 0.0);
        let mut bolt_count = Count(0);
        let mut bolt_dust = tr_core::particles::DustPool::new();
        step(&mut b, &w, &[], &[], &mut bolt_count, &mut bolt_dust, &c);
        assert_eq!(bolt_count.0, 1, "the turret bolt draws only the latch pitch (`:55862`)");
        assert_eq!(
            bolt_dust.slots().iter().filter(|d| d.active).count(),
            0,
            "the turret bolt spawns no dust"
        );
    }

    /// A04-0080 — the slice-E id-2 cues draw the case-2 pitch `Next(-6, 7)`
    /// (`LegacySoundPlayer.cs:632`) INLINE at the play site: 435 at
    /// `:55862` and 576 at `:56313`, the latter before its 5-dust-242 trail
    /// (`:57262-57270`), parked in `wants_sound_prepitch`.
    #[test]
    fn a04_0080_slice_e_latches_roll_the_case2_pitch_inline() {
        struct Rec {
            r: tr_core::unified_random::UnifiedRandom,
            calls: Vec<(i32, i32, i32)>,
        }
        impl DropRng for Rec {
            fn next_range(&mut self, min: i32, max: i32) -> i32 {
                let v = self.r.next_range(min, max);
                self.calls.push((min, max, v));
                v
            }
            fn next_float(&mut self) -> f32 {
                self.r.next_float()
            }
            fn next_double(&mut self) -> f64 {
                self.r.next_double()
            }
        }
        let w = world();
        let c = ctx(&w);
        // 435 latch tick: the only draw is the pitch.
        let mut b = bolt(2.0, 0.0);
        let mut rec = Rec { r: tr_core::unified_random::UnifiedRandom::new(7), calls: Vec::new() };
        let mut dust = tr_core::particles::DustPool::new();
        step(&mut b, &w, &[], &[], &mut rec, &mut dust, &c);
        assert_eq!(b.wants_sound, Some((2, 12, 160.0, 160.0, 0.0, 1.0)));
        assert_eq!(rec.calls.len(), 1, "435 latch tick draws only the pitch");
        assert_eq!((rec.calls[0].0, rec.calls[0].1), (-6, 7), "Next(-6, 7)");
        assert_eq!(b.wants_sound_prepitch, Some(rec.calls[0].2));
        // 576 latch tick: the pitch precedes the 5-dust-242 trail.
        let mut p = laser(3.0, 0.0);
        let mut rec = Rec { r: tr_core::unified_random::UnifiedRandom::new(7), calls: Vec::new() };
        let mut dust = tr_core::particles::DustPool::new();
        step(&mut p, &w, &[], &[], &mut rec, &mut dust, &c);
        assert_eq!(p.wants_sound, Some((2, 12, 160.0, 160.0, 0.0, 1.0)));
        assert_eq!((rec.calls[0].0, rec.calls[0].1), (-6, 7), "576 play rolls first");
        assert_eq!(p.wants_sound_prepitch, Some(rec.calls[0].2));
        assert_eq!(rec.calls.len(), 36, "1 pitch + 35 trail draws");
        // One-shot: the second sub-step draws only the 35 trail draws.
        p.wants_sound = None;
        step(&mut p, &w, &[], &[], &mut rec, &mut dust, &c);
        assert_eq!(p.wants_sound, None, "one cue per life");
        assert_eq!(rec.calls.len(), 71, "35 per sub-step");
    }

    /// A04-0079 / `Projectile.cs:19869-19873` + `:19878` → `:20460-20467` —
    /// a slice-E tile-hit kill adds the collision-clipped delta twice (the
    /// HandleMovement default arm + the trailing UpdatePosition).
    #[test]
    fn a04_0079_slice_e_tile_hit_death_adds_the_clipped_step_twice() {
        let mut w = world();
        // Tile (11, 10) spans px 176..192 x 160..176.
        let i = w.index(11, 10);
        w.tiles[i] = tr_core::tile::Tile { kind: 1, ..Default::default() };
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        // 435 MartianTurretBolt: 10x10 full box at (160,160), vel 20 → the
        // probe lands at 180..190 (hit) and TileCollision clips X to
        // 176-170 = 6: 160 + 6 (`:19871`) + 6 (`:20466`) = 172.
        let mut b = bolt(20.0, 0.0);
        substep(&mut b, &w);
        assert!(!b.active, "the blocked move kills (`:19872`)");
        assert_eq!(b.time_left, 0);
        assert_eq!(
            b.pos,
            Vec2::new(172.0, 160.0),
            "clipped step (`:19871`) + UpdatePosition (`:20466`)"
        );
        // 576 NebulaLaser: 4x4 box at (160,160), vel 30 → probe 190..194
        // (hit), TileCollision clips X to 176-164 = 12: 160 + 12 + 12 = 184.
        let mut l = laser(30.0, 0.0);
        substep(&mut l, &w);
        assert!(!l.active, "the blocked move kills (`:19872`)");
        assert_eq!(l.time_left, 0);
        assert_eq!(
            l.pos,
            Vec2::new(184.0, 160.0),
            "clipped step (`:19871`) + UpdatePosition (`:20466`)"
        );
    }
}
