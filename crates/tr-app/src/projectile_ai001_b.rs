
//! S1-D-5 slice B — `AI_001`'s per-type arms for the higher-id rowed kinds
//! (`Projectile.cs:54933-58760`, the aiStyle-1 inline region). The port ran ONE generic flight
//! (`Projectile::ai_arrow` → `ai_style1_flight`, projectile.rs:12633-12715) for
//! every aiStyle-1 kind; the C# has ~142 per-type branches inside the one
//! method. This module ports the upper-half rowed kinds (slice A,
//! `task/S1-D-5-aistyle1-types-a`, takes the low-id arrow family); the kind
//! set is [`SLICE_B_KINDS`] and the dispatch seam in
//! `ProjectilePool::update_dust`'s aiStyle-1 arm (projectile.rs:49813) gates
//! on [`covers`] ONLY — every other kind keeps the generic flight BYTE-IDENTICAL.
//!
//! Kind set (10 after the merge-time dedupe): 449 SaucerLaser,
//! 462 PhantasmalBolt, 581 VortexDart, 601 CannonExplosive,
//! 606 ScutlixLaser (the mount's fired beam), 622 BlowupSmokeMoonlord,
//! 680 BallistaShot, 686 BetsyFireball, 962 DeerclopsIceChunk,
//! 980 TrapVenomDart. The six overlap kinds (259/270/325/389/436/438) are
//! owned by slice A (`projectile_ai001_a`, landed first); their arms below
//! are kept as citation-verified reference but [`covers`] never claims them,
//! so the dispatch never double-applies.
//!
//! Structure mirrors `AI_001`'s own order:
//! 1. the hook group above the counter (`:54944-56907`),
//! 2. the `flag3` counter switch (`:56908-57004`),
//! 3. the hook group below the counter (`:57005-57715`),
//! 4. the pre-rotation/gravity else-if chain (`:57716-58545`) — the 962 arm
//!    (`:57876`), the 680 arm (`:58436`), the 686 ladder (`:58487`) and the
//!    generic `ai[0] >= 15` arm (`:58533`) are mutually exclusive,
//! 5. the rotation tail (`:58547-58717`),
//! 6. the upper-bound clamp (`:58718-58734`) + movement.
//!
//! Movement is NOT in `AI_001` — it rides `HandleMovement`; the port's
//! established stand-in is `ai_style1_flight`'s tail (projectile.rs:12661-12714:
//! the upper-bound clamp, the default rotation, the kill-on-tile integration).
//! This module replicates that tail in [`finish_flight`] (rotation before the
//! `+16` clamp, as the C# orders it) so the 680/686/962 kinds can substitute
//! their OWN gravity arms (the shared flight's generic `ai[0] >= 15` gravity
//! would double-apply). The replication is cited at both ends; the generic
//! path in projectile.rs is untouched.
//!
//! CODE-ONLY MODE (S1-D-5 slice B): the witness tests at the bottom are
//! WRITTEN NOT RUN (no compiler invoked on this branch); they were verified
//! by re-reading the cited C# blocks and hand arithmetic.
//!
//! Deliberate skips (recorded in ANALYSIS "aiStyle-1 per-type arms, slice B"):
//! - DUST now rides the live `DustPool` (`DustPool::new_dust` ≡ `Dust.cs:75-256`):
//!   the guards, the off-screen cull (`Dust.cs:97-101`), the pressure bands
//!   (`:114-152`), the six default draws (`:153-193`) and the per-type tweaks
//!   (`:214-252`) run in C# order, and the dust BODIES are spawned +
//!   configured at every cited site: the 601 portal window's 4× dust 264
//!   (`:55016-55026`) and its alpha-0 dust 263 (`:55049-55059`), the 606
//!   Scutlix beam's first-ramp 4× dust-182 burst (`:55752-55761`), the 462
//!   Phantasmal Bolt's per-tick dust 229 (`:55808-55815`) and its
//!   `Next(5, 10)` latch burst (`:56229-56238`), the 622's `Next(3)` gate +
//!   dust 229 body (`:57130-57139`), the 581's 2× `SelectRandom` + dust
//!   229/161 bodies (`:57279-57288`), the 686 Betsy's two dust-55 gates
//!   (`:57482-57494`) and the 962 ice chunk's two 5× dust-16 bursts
//!   (`:57883-57895`). The scratch test entry ([`step`]) runs a throwaway
//!   pool; the live sim ([`step_dust`]) threads the real pool + `SpawnCtx`.
//!   The 462's state-bearing cue pick `Next(2)` Item124/125 choice
//!   (`:56221`) selects the played cue (the golf-strike precedent).
//! - Light (`Lighting.AddLight`/`PlotTileLine`) and `netUpdate` — no
//!   such layers in the pool. SOUND rides the `wants_sound` seam
//!   (S1-E-21h d76): the 601 portal pair, the 259/438/462/389/980 latch
//!   chain, the 270 skull and the 581 vortex dart (686's
//!   `DD2_BetsyFireballShot` rides `wants_tracked`, W4-d80).
//! - The Harpy-charm tail (`:58735-58759`, `AI_001_Features`) runs at the end
//!   of [`finish_flight`] (after the `+16` clamp, before the movement
//!   stand-in) via `projectile_harpy_charm::charm_tail`; the `npcs`/`immune`
//!   slices are threaded from the dispatch (projectile.rs:49813).
//! - The clamp is the C# 's upper bound only for non-1006 kinds
//!   (`:58726-58733`): no slice-B kind sets `flag4`, so `-16` never applies
//!   here. The rotation is computed before the clamp, matching `:58547` then
//!   `:58718`.

use glam::Vec2;
use tr_core::World;
use tr_core::loot::DropRng;
use tr_core::particles::{Color, DustPool, SpawnCtx};

use crate::npc::Npc;
use crate::projectile::{
    BALLISTA_SHOT, BETSY_FIREBALL, BLOWUP_SMOKE_MOONLORD, BRAIN_SCRAMBLER, CANNON_EXPLOSIVE,
    DEERCLOPS_ICE_CHUNK, FLAMING_WOOD, GOLEM_EYE_BEAM, MINI_RETINA_LASER, PHANTASMAL_BOLT,
    Projectile, RAY_GUNNER, SAUCER_LASER, SCUTLIX_LASER, SKULL, TRAP_VENOM_DART, VORTEX_DART,
    proj_frames,
};

/// The slice-B kind set — the higher-id rowed kinds this module owns.
/// Merge-time dedupe (P2): 259/270/325/389/436/438 were ported by BOTH
/// slices; slice A (`projectile_ai001_a::SLICE_A_KINDS`) landed first and
/// wins — the six are REMOVED here so [`covers`] is disjoint from A's
/// `handles`. Their per-kind arms below stay as reference (the witness
/// tests still exercise them directly) but the dispatch never routes
/// those kinds here. The M4-PROJ-6 riders (20/88/355/660), the Book of
/// Skulls (837) and every unrowed kind keep their existing arms untouched.
pub(crate) const SLICE_B_KINDS: [u16; 10] = [
    SAUCER_LASER,          // 449
    PHANTASMAL_BOLT,       // 462
    VORTEX_DART,           // 581
    CANNON_EXPLOSIVE,      // 601
    SCUTLIX_LASER,         // 606 (W4-d8 DOC-SWEEP (3): the mount's fired beam)
    BLOWUP_SMOKE_MOONLORD, // 622
    BALLISTA_SHOT,         // 680
    BETSY_FIREBALL,        // 686
    DEERCLOPS_ICE_CHUNK,   // 962
    TRAP_VENOM_DART,       // 980
];

/// Whether this module owns the kind's aiStyle-1 arm.
pub(crate) fn covers(kind: u16) -> bool {
    SLICE_B_KINDS.contains(&kind)
}

/// The `flag3` skip switch (`Projectile.cs:56908-57004`): the kinds whose
/// flight counter holds at rest (no `ai[0]++` at `:57001-57004`). The
/// slice-B members of the C# list: 259 (`:56935`), 270 (`:56937`), 325
/// (`:56947`), 389 (`:56954`), 436 (`:56956`), 438 (`:56957`), 449
/// (`:56960`), 462 (`:56962`), 601 (`:56976`), 606 (`:56977`, M2-MOUNT-4),
/// 980 (`:56992`). The other five (581/622/680/686/962) are NOT on the
/// list — they count like arrows. `flag4` (the inverted gravity) is
/// 1006-only (`:56997-56998`) — no slice-B kind sets it.
fn counts_flight(kind: u16) -> bool {
    !matches!(
        kind,
        GOLEM_EYE_BEAM
            | SKULL
            | FLAMING_WOOD
            | MINI_RETINA_LASER
            | BRAIN_SCRAMBLER
            | RAY_GUNNER
            | SAUCER_LASER
            | PHANTASMAL_BOLT
            | CANNON_EXPLOSIVE
            // W4-d8 DOC-SWEEP (3): the 606 is on the flag3 list (`:56977`).
            | SCUTLIX_LASER
            | TRAP_VENOM_DART
    )
}

/// `Dust.NewDust(pos, w, h, type, sx, sy, alpha, color, scale)` on the live
/// pool (`DustPool::new_dust` ≡ `Dust.cs:75-256`): the guards, the off-screen
/// cull (`Dust.cs:97-101`), the pressure bands (`:114-152`), the six default
/// draws (`:153-193`), ChildSafety (`:194-213`) and the per-type tweaks
/// (`:214-252`) all run in C# order on the caller's `UpdateProjectiles`
/// stream. Returns the slot index (the `6000` sentinel on a refusal).
#[allow(clippy::too_many_arguments)]
fn spawn_dust(
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    world: &World,
    rng: &mut dyn DropRng,
    pos: Vec2,
    w: i32,
    h: i32,
    dust_type: i32,
    speed_x: f32,
    speed_y: f32,
    alpha: i32,
    color: Color,
    scale: f32,
) -> usize {
    dust.new_dust(
        &mut crate::projectile_trail_dust::DustDraw(rng),
        dust_ctx,
        world,
        pos,
        w,
        h,
        dust_type,
        speed_x,
        speed_y,
        alpha,
        color,
        scale,
    )
}

/// `Dust.NewDustDirect` (`Dust.cs:65-73`): a NaN-velocity guard on top of
/// [`spawn_dust`].
#[allow(clippy::too_many_arguments)]
fn spawn_dust_direct(
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    world: &World,
    rng: &mut dyn DropRng,
    pos: Vec2,
    w: i32,
    h: i32,
    dust_type: i32,
    speed_x: f32,
    speed_y: f32,
    alpha: i32,
    color: Color,
    scale: f32,
) -> usize {
    dust.new_dust_direct(
        &mut crate::projectile_trail_dust::DustDraw(rng),
        dust_ctx,
        world,
        pos,
        w,
        h,
        dust_type,
        speed_x,
        speed_y,
        alpha,
        color,
        scale,
    )
}

/// `Dust.NewDustPerfect` (`Dust.cs:55-64`): a 0×0 `NewDust` whose position and
/// velocity are overwritten.
fn spawn_dust_perfect(
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    world: &World,
    rng: &mut dyn DropRng,
    pos: Vec2,
    dust_type: i32,
    velocity: Vec2,
) -> usize {
    dust.new_dust_perfect(
        &mut crate::projectile_trail_dust::DustDraw(rng),
        dust_ctx,
        world,
        pos,
        dust_type,
        Some(velocity),
        0,
        Color::default(),
        1.0,
    )
}

/// `Utils.NextVector2Circular` (`Utils.cs:1293-1296`):
/// `NextVector2Unit() * (half_w, half_h) * NextFloat()` — two `NextFloat`
/// draws (the angle first, the radius after the half-extent scale).
fn next_vector2_circular(rng: &mut dyn DropRng, half_w: f32, half_h: f32) -> Vec2 {
    let angle = std::f32::consts::PI * 2.0 * rng.next_float();
    let unit = Vec2::new((angle as f64).cos() as f32, (angle as f64).sin() as f32);
    Vec2::new(unit.x * half_w, unit.y * half_h) * rng.next_float()
}

/// `Utils.RandomVector2` (`Utils.cs:2591-2594`): two `NextDouble` draws
/// widened to f32 with `(max - min) * d + min`.
fn random_vector2(rng: &mut dyn DropRng, min: f32, max: f32) -> Vec2 {
    let dx = (max - min) * rng.next_double() as f32 + min;
    let dy = (max - min) * rng.next_double() as f32 + min;
    Vec2::new(dx, dy)
}

/// `MathHelper.Lerp` (`a + (b - a) * t`, no clamping).
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Dormant reference-arm dust helper (the 259/270/325/389/436/438 arms are
/// owned by slice A — [`covers`] never dispatches them): the six `Main.rand`
/// draws `Dust.NewDust`'s default block spends after a successful allocation
/// (`Dust.cs:153-193`). Kept only so the dead reference arms compile; every
/// LIVE slice-B kind spawns through [`spawn_dust`] on the real `DustPool`
/// (off-screen cull + pressure bands + per-type tweaks included).
pub(crate) fn consume_new_dust_draws(rng: &mut dyn DropRng) {
    let _ = rng.next_max(1); // position.X (`num2 - 4`)
    let _ = rng.next_max(1); // position.Y (`num3 - 4`)
    let _ = rng.next_range(-20, 21); // velocity.X
    let _ = rng.next_range(-20, 21); // velocity.Y
    let _ = rng.next_max(3); // frame.Y
    let _ = rng.next_range(-20, 21); // scale
}

/// `PortalHelper.GetPortalColor(owner, (int)ai[0])` (`PortalHelper.cs:380-394`)
/// with the alpha forced to 255 (`Projectile.cs:55015`/`:55052`): the
/// single-player `netMode == 0` colour through the teleport-dust helper.
fn portal_dust_color(p: &Projectile) -> Color {
    let c = crate::teleport_dust::portal_color(p.owner as i32 * 2 + p.ai[0] as i32, 0);
    Color::new(c.r, c.g, c.b, 255)
}

/// The shared flight tail — a replication of
/// `Projectile::ai_style1_flight`'s body below the gravity
/// (projectile.rs:12661-12714): the default rotation (`AI_001`'s `:58715`
/// `atan2(vy, vx) + 1.57f`), the `:58718-58734` upper clamp, the Harpy-charm
/// tail (`:58735-58759`) and the movement's kill-on-tile integration (the
/// port's `HandleMovement` stand-in). The C# order is rotation
/// (`:58547-58717`) THEN clamp (`:58718-58734`) THEN the charm tail
/// (`:58735-58759`); no slice-B kind sets `flag4`/`flag8`, so only the
/// `+16` bound applies (`-16` is 1006-only). The per-kind rotation tails
/// overwrite `rot` AFTER this call, exactly as `ai_style1_rider` does
/// (projectile.rs:12728); they must read the pre-clamp velocity.
fn finish_flight(
    p: &mut Projectile,
    world: &World,
    npcs: &[Npc],
    immune: &[i32],
    _rng: &mut dyn DropRng,
) {
    // `:58547-58717` — the rotation tail runs first, before the clamp.
    p.rot = p.vel.y.atan2(p.vel.x) + 1.57;
    // `:58718-58734` — `flag8` is true and `flag4` false for every
    // slice-B kind, so the C# clamps the upper bound only.
    if p.vel.y > 16.0 {
        p.vel.y = 16.0;
    }
    // `:58735-58759` — the Harpy-charm tail (`AI_001_Features`): runs after
    // the clamp, before the movement stand-in (c17546).
    crate::projectile_harpy_charm::charm_tail(p, world, npcs, immune);
    // W4-d8 DOC-SWEEP (3) — `HandleMovement`'s Martian-laser arm
    // (`:18294-18301`): on the FIRST blocked move the 440/449/606 latch
    // `ai[1] = 1`, take one last step with the collision-clipped `velocity`
    // (`:17865` `TileCollision`, `:17904-17906` `SlopeCollision`) and
    // restore the pre-collision velocity (`velocity = lastVelocity`; the
    // beam sticks in the tile and the ramp counts down). While `ai[1] == 1`
    // the `:17604` gate skips TileCollision and `UpdatePosition`'s
    // `:20456-20459` skip holds the position — the beam never moves again
    // (the moonlord-trail stick precedent,
    // projectile_ai_moonlord.rs:226-250).
    if (p.kind == SAUCER_LASER || p.kind == SCUTLIX_LASER) && p.ai[1] == 1.0 {
        return;
    }
    if p.tile_collide {
        let nx = p.pos.x + p.vel.x;
        let ny = p.pos.y + p.vel.y;
        let hit_x = crate::player::collides_rect(world, nx, p.pos.y, p.w, p.h);
        let hit_y = crate::player::collides_rect(world, p.pos.x, ny, p.w, p.h);
        if hit_x || hit_y {
            // S1-E-21h d75 part 2 — `HandleMovement`'s 601 arm
            // (`Projectile.cs:18100-18119`): the portal bolt's impact cue,
            // gated on `alpha > 0` (the `netMode != 2` guard is the port's
            // single-player fold): `ai[1] != 0` → Item114 (the blue portal),
            // else Item115 (orange), at the PRE-move `base.position`.
            if p.kind == CANNON_EXPLOSIVE && p.alpha > 0 {
                let style = if p.ai[1] != 0.0 { 114 } else { 115 };
                p.wants_sound = Some((2, style, p.pos.x, p.pos.y, 0.0, 1.0));
            }
            if p.kind == SAUCER_LASER || p.kind == SCUTLIX_LASER {
                // `:18294-18301` — the latch + the last step + the restore.
                // The C# reaches this arm with `velocity` already clipped by
                // `Collision.TileCollision` (`:17865`) and `SlopeCollision`
                // (`:17904-17906`), then does `position += velocity;
                // velocity = lastVelocity;`. The probe above leaves `p.vel`
                // as `lastVelocity`, so the clipped delta is recomputed
                // here: the beam stops at the tile face, not one full step
                // inside it. The beam is NOT killed: `ai[1] == 1` makes the
                // next `HandleMovement` call take the
                // `:17604`/`:20456-20459` skip and hold the position while
                // the ramp counts down.
                p.ai[1] = 1.0;
                let tc = crate::collision::tile_collision(
                    world,
                    [p.pos.x, p.pos.y],
                    [p.vel.x, p.vel.y],
                    p.w,
                    p.h,
                    true,
                    true,
                );
                let sc = crate::collision::slope_collision(
                    world,
                    [p.pos.x, p.pos.y],
                    tc.vel,
                    p.w,
                    p.h,
                    true,
                );
                p.pos += Vec2::new(sc.vel[0], sc.vel[1]);
                // velocity = lastVelocity: p.vel is unchanged (the C# restore).
            } else {
                // `:17865`/`:17904-17906` — the collision-clipped last step
                // (`TileCollision(flag6=true, flag6=true)` then
                // `SlopeCollision(..., fall: true)`): the 601 portal bolt's
                // impact (`:18113-18119`: `TryPlacingPortal(this,
                // lastVelocity, velocity)` for the local owner, then
                // `position += velocity; Kill();`) and the aiStyle-1 fallback
                // (`:19871-19872`: `position += velocity; Kill();`) both
                // advance by the clipped delta before the kill, and the
                // trailing `UpdatePosition` (`:19878` → `:20466`) advances by
                // that same clipped velocity once more (no slice-B kind is in
                // its `:20456` skip list here — the 449/606 stick rides the
                // branch above with ai[1] == 1). The 601 placement intent is
                // parked for the pool (this arm has no slot pool; the pool
                // runs `portal_try_place` + `AddPortal` on the same sub-step).
                // The 601 `Kill()` dust census (`:73763-73779`) is owned by
                // the deferred death-dust lane (`projectile_death_dust.rs`),
                // which replays it once per death — no draws here.
                let tc = crate::collision::tile_collision(
                    world,
                    [p.pos.x, p.pos.y],
                    [p.vel.x, p.vel.y],
                    p.w,
                    p.h,
                    true,
                    true,
                );
                let sc = crate::collision::slope_collision(
                    world,
                    [p.pos.x, p.pos.y],
                    tc.vel,
                    p.w,
                    p.h,
                    true,
                );
                if p.kind == CANNON_EXPLOSIVE {
                    p.wants_portal_place = Some(([p.pos.x, p.pos.y], [p.vel.x, p.vel.y]));
                }
                let clipped = Vec2::new(sc.vel[0], sc.vel[1]);
                p.pos += clipped;
                p.active = false;
                p.time_left = 0;
                // `:19878`/`:20466` — the trailing `UpdatePosition` adds the
                // resolved velocity again on the death tick.
                p.pos += clipped;
            }
        } else {
            // S1-P-i57 — the `ai_style1_flight` swap rides here too (the
            // replica stays byte-identical): `:20441`'s `wet ? wetVelocity :
            // velocity` via `wet_velocity` (the `:17612-17655` drag wet).
            let wet_disp = crate::projectile_wet::wet_velocity_mut(p, world);
            p.pos += wet_disp;
        }
    } else {
        p.pos += p.vel;
    }
    // `:17025-17036` — `AutomaticallyChangesDirection()` is true for
    // aiStyle 1, so `direction` takes `velocity.X`'s sign AFTER the
    // movement (zero maps to +1, the C# `else`). The NEXT tick's AI reads
    // it: `Update` runs `AI()` before `HandleMovement` (a06-x113-6).
    p.direction = if p.vel.x < 0.0 { -1 } else { 1 };
}

/// `AI_001`'s slice-B body for one slot, in the C#'s own block order.
/// `owner` is the slot's owner centre (`Main.player[owner].Center`) — the
/// 270's `Player.FindClosest` (`:57022`) resolves to it in the single-player
/// port (the same stand-in the other owner-aware arms use); `None` means no
/// player resolved and the steering is skipped. Every early `Kill(); return`
/// is the port's death convention (`active = false`, `time_left = 0`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn step_dust(
    p: &mut Projectile,
    world: &World,
    owner: Option<(f32, f32)>,
    rng: &mut dyn DropRng,
    npcs: &[Npc],
    immune: &[i32],
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
) {
    // ---- 1. The hook group above the counter ------------------------------
    // `:55006-55060` — the Cannon Explosive (601): the portal light
    // (`:55008-55011`, skipped), the alpha-1..15 dust window (`:55012-55035`
    // — the 4× dust 264 bodies + the Item114/115 portal cues, ported below),
    // the alpha fade 15, the 2-frame cycle at 4 ticks/frame
    // (`Main.projFrames[601] = 2`) and the alpha-0 dust 263 (`:55049-55059`).
    if p.kind == CANNON_EXPLOSIVE {
        // `:55012-55035` — the alpha-1..15 window: the 4× dust 264 body
        // (`Dust.NewDust(Center, 0, 0, 264)`) is configured and the portal
        // cue plays — `ai[0] != 0` → Item114, else Item115 (`:55027-55034`,
        // S1-E-21h d76), at `base.position`, once per tick while the window
        // holds (the C# has no latch here — the alpha fade closes it).
        if p.alpha > 0 && p.alpha <= 15 {
            // `:55018-55026` — the 4× dust 264: `NewDust(Center, 0, 0, 264)`
            // then position = Center, velocity = velocity * 2f +
            // Utils.RandomVector2(Main.rand, -1f, 1f), the portal colour
            // (A = 255), scale 1.2, noLight, noGravity (`customData` is the
            // dropped player reference).
            let center = p.pos + Vec2::new(p.w * 0.5, p.h * 0.5);
            let color = portal_dust_color(p);
            for _ in 0..4 {
                let idx = spawn_dust(
                    dust, dust_ctx, world, rng, center, 0, 0, 264, 0.0, 0.0, 0,
                    Color::default(), 1.0,
                );
                let rv = random_vector2(rng, -1.0, 1.0);
                if let Some(d) = dust.slots_mut().get_mut(idx) {
                    d.position = center;
                    d.velocity = p.vel * 2.0 + rv;
                    d.color = color;
                    d.scale = 1.2;
                    d.no_light = true;
                    d.no_gravity = true;
                }
            }
            let style = if p.ai[0] != 0.0 { 114 } else { 115 };
            p.wants_sound = Some((2, style, p.pos.x, p.pos.y, 0.0, 1.0));
        }
        p.alpha -= 15;
        if p.alpha < 0 {
            p.alpha = 0;
        }
        p.frame_counter += 1;
        if p.frame_counter >= 4 {
            p.frame_counter = 0;
            p.frame += 1;
            if p.frame >= proj_frames(CANNON_EXPLOSIVE) as i32 {
                p.frame = 0;
            }
        }
        // `:55049-55059` — the alpha-0 dust 263: `NewDust(Center, 0, 0, 263)`,
        // position = Center, velocity = velocity / 4f, portal colour (A = 255),
        // noGravity, scale 0.6.
        if p.alpha == 0 {
            let center = p.pos + Vec2::new(p.w * 0.5, p.h * 0.5);
            let color = portal_dust_color(p);
            let idx = spawn_dust(
                dust, dust_ctx, world, rng, center, 0, 0, 263, 0.0, 0.0, 0,
                Color::default(), 1.0,
            );
            if let Some(d) = dust.slots_mut().get_mut(idx) {
                d.position = center;
                d.velocity = p.vel / 4.0;
                d.color = color;
                d.no_gravity = true;
                d.scale = 0.6;
            }
        }
    }
    // `:55090-55114` — the Brain Scrambler (436): the ai[1] sound latch
    // (Item12 skipped), the alpha fade 40, `spriteDirection = direction`,
    // the 4-frame cycle at 3 ticks/frame, the light (`:55113`, skipped).
    // `base.direction` is the persisted facing (updated after each
    // `HandleMovement`); the AI reads the PREVIOUS tick's value.
    if p.kind == BRAIN_SCRAMBLER {
        if p.ai[1] == 0.0 {
            p.ai[1] = 1.0;
            // SoundID.Item12 (`:55095`) — no sound layer, skipped.
        }
        p.alpha -= 40;
        if p.alpha < 0 {
            p.alpha = 0;
        }
        p.sprite_direction = if p.direction < 0 { -1 } else { 1 };
        p.frame_counter += 1;
        if p.frame_counter >= 3 {
            p.frame += 1;
            p.frame_counter = 0;
            if p.frame >= 4 {
                p.frame = 0;
            }
        }
    }
    // `:55720-55776` — the Martian laser group (440/449/606); 449 and 606
    // are the slice-B members (M2-MOUNT-4 adds the Scutlix mount's 606):
    // the alpha fade 25, the light (`:55732-55740`, skipped), the
    // localAI[0] flight-time ramp — +num57/tick while ai[1] == 0 (the cap
    // num56, `:55742-55748`: 449 → 100/3, 606 → 150/5), −num57/tick once
    // ai[1] != 0 with the `Kill(); return` at ≤ 0 (`:55770-55774`). The
    // 606's first-tick 4× dust-182 (`:55752-55761`, `localAI[0] == num57`)
    // spawns its four bodies through the dust pool (`Dust.NewDust(Center -
    // velocity / 2f, 0, 0, 182, ...)`, audit a06-x113-1). The `Kill()`
    // dust census (606: `:74970-74979` `Next(3, 7)` + dust-182 loop; 449:
    // `:74981-74990` `Next(3, 7)` + dust-228 loop) is owned by the
    // death-dust lane (`projectile_death_dust.rs`), which replays it once
    // per death at the pool's `!active` hook — no draws here.
    if p.kind == SAUCER_LASER || p.kind == SCUTLIX_LASER {
        if p.alpha > 0 {
            p.alpha -= 25;
        }
        if p.alpha < 0 {
            p.alpha = 0;
        }
        let (cap, step) = if p.kind == SCUTLIX_LASER {
            (150.0f32, 5.0f32) // `:55746-55747`
        } else {
            (100.0, 3.0) // `:55742-55743`
        };
        if p.ai[1] == 0.0 {
            p.local_ai[0] += step;
            // `:55752-55761` — the 606's first-ramp-tick dust burst: four
            // `Dust.NewDust(Center - velocity / 2f, 0, 0, 182, 0f, 0f, 100,
            // default, 1.4f)` bodies with `velocity *= 0.2f;
            // velocity += velocity / 10f; noGravity = true`, ONCE per life —
            // on the tick `localAI[0]` first reaches `num57` (5). RNG order:
            // after the ramp add, before the cap.
            if p.local_ai[0] == step && p.kind == SCUTLIX_LASER {
                let center = p.pos + Vec2::new(p.w * 0.5, p.h * 0.5);
                let origin = center - p.vel / 2.0;
                for _ in 0..4 {
                    let idx = spawn_dust(
                        dust, dust_ctx, world, rng, origin, 0, 0, 182, 0.0, 0.0, 100,
                        Color::default(), 1.4,
                    );
                    if let Some(d) = dust.slots_mut().get_mut(idx) {
                        d.velocity *= 0.2;
                        d.velocity += p.vel / 10.0;
                        d.no_gravity = true;
                    }
                }
            }

            if p.local_ai[0] > cap {
                p.local_ai[0] = cap;
            }
        } else {
            p.local_ai[0] -= step;
            if p.local_ai[0] <= 0.0 {
                p.active = false;
                p.time_left = 0;
                return;
            }
        }
    }
    // `:55777-55780` — the Ray Gunner (438): light only (skipped); the
    // kind's state rides the ai[1] latch + the speed fade below.
    // `:55808-55824` — the Phantasmal Bolt (462): the dust 229
    // (`:55810-55815`, `Dust.NewDust(Center, 0, 0, 229, 0f, 0f, 100)` +
    // noLight/noGravity/velocity/position −4/scale 0.8; it comes FIRST,
    // before the counter), the 5-frame cycle at 9 ticks/frame.
    if p.kind == PHANTASMAL_BOLT {
        let center = p.pos + Vec2::new(p.w * 0.5, p.h * 0.5);
        let idx = spawn_dust(
            dust, dust_ctx, world, rng, center, 0, 0, 229, 0.0, 0.0, 100,
            Color::default(), 1.0,
        );
        if let Some(d) = dust.slots_mut().get_mut(idx) {
            d.no_light = true;
            d.no_gravity = true;
            d.velocity = p.vel;
            d.position -= Vec2::ONE * 4.0;
            d.scale = 0.8;
        }
        p.frame_counter += 1;
        if p.frame_counter >= 9 {
            p.frame_counter = 0;
            p.frame += 1;
            if p.frame >= 5 {
                p.frame = 0;
            }
        }
    }
    // `:56113-56145` — the Flaming Wood (325): the alpha fade 100, the
    // light (`:56120`, skipped), the two dust rolls at alpha == 0
    // (`Main.rand.Next(3)` / `Next(4)` + their inner `Next(10)`/`Next(5)`
    // draws, `:56121-56139`: the dust-6/31 BODIES stay unspawned in the
    // reference arm, but the gate rolls and each taken body's six `NewDust`
    // internals + the extra scale/fadeIn roll are consumed),
    // the ai[1] sound latch (Item42 is played by slice A — F519 c1881;
    // this slice-B step is kind-disjoint for 325).
    if p.kind == FLAMING_WOOD {
        p.alpha -= 100;
        if p.alpha < 0 {
            p.alpha = 0;
        }
        if p.alpha == 0 {
            if rng.next_range(0, 3) != 0 {
                consume_new_dust_draws(rng);
                let _ = rng.next_range(0, 10); // `Main.rand.Next(10)` (`:56127`)
            }
            if rng.next_range(0, 4) == 0 {
                consume_new_dust_draws(rng);
                let _ = rng.next_range(0, 5); // `Main.rand.Next(5)` (`:56136`)
            }
        }
        if p.ai[1] == 0.0 {
            p.ai[1] = 1.0;
            // SoundID.Item42 (`:56143`, legacy id-2 style 42, SoundID.cs:498)
            // is queued by the live slice-A arm (projectile_ai001_a.rs).
        }
    }
    // `:56158-56279` — the ai[1] == 0 sound-latch else-if chain. The
    // slice-B members: 259 (`:56188-56192`, Item33), 438 (`:56203-56207`,
    // Item12), 462 (`:56218-56239`: its `Main.rand.Next(2)` cue pick
    // Item124/125 is PORTED, S1-E-21h d76; the `Next(5, 10)` dust-count
    // draw + the `num83` × `Dust.NewDust` bodies ride the pool, B483-3),
    // 389 (`:56245-56249`, Item12), 980 (`:56275-56279`, Item17). Each kind
    // appears once in the chain, so a per-kind match is exact. The cues
    // queue at `base.position` (the pre-movement position).
    if p.ai[1] == 0.0 {
        match p.kind {
            GOLEM_EYE_BEAM => {
                p.ai[1] = 1.0;
                p.wants_sound = Some((2, 33, p.pos.x, p.pos.y, 0.0, 1.0)); // :56191
            }
            RAY_GUNNER => {
                p.ai[1] = 1.0;
                p.wants_sound = Some((2, 12, p.pos.x, p.pos.y, 0.0, 1.0)); // :56206
            }
            PHANTASMAL_BOLT => {
                p.ai[1] = 1.0;
                // `:56221-56228` — the ONE Next(2) cue pick: 0 → Item124,
                // else Item125. The draw rides UpdateProjectiles.
                let style = if rng.next_range(0, 2) == 0 { 124 } else { 125 };
                p.wants_sound = Some((2, style, p.pos.x, p.pos.y, 0.0, 1.0));
                // `:56229-56238` — `vector20 = Vector2.Normalize(velocity)`,
                // the `Next(5, 10)` dust count and the `num83` ×
                // `Dust.NewDust(Center, 0, 0, 229, 0f, 0f, 100)` bodies
                // (velocity.Y--, += vector20 * 2f, position −4, noGravity).
                let center = p.pos + Vec2::new(p.w * 0.5, p.h * 0.5);
                let len = (p.vel.x * p.vel.x + p.vel.y * p.vel.y).sqrt();
                let vector20 = p.vel / len;
                let count = rng.next_range(5, 10);
                for _ in 0..count {
                    let idx = spawn_dust(
                        dust, dust_ctx, world, rng, center, 0, 0, 229, 0.0, 0.0, 100,
                        Color::default(), 1.0,
                    );
                    if let Some(d) = dust.slots_mut().get_mut(idx) {
                        d.velocity.y -= 1.0;
                        d.velocity += vector20 * 2.0;
                        d.position -= Vec2::ONE * 4.0;
                        d.no_gravity = true;
                    }
                }
            }
            MINI_RETINA_LASER => {
                p.ai[1] = 1.0;
                p.wants_sound = Some((2, 12, p.pos.x, p.pos.y, 0.0, 1.0)); // :56248
            }
            TRAP_VENOM_DART => {
                p.ai[1] = 1.0;
                p.wants_sound = Some((2, 17, p.pos.x, p.pos.y, 0.0, 1.0)); // :56278
            }
            _ => {}
        }
    }
    // `:56552-56599` — the switch's fade-15 cases: the slice-B member is
    // the Mini Retina Laser (389) — `if (alpha > 0) alpha -= 15;` then the
    // floor at 0 (`:56574-56583`). Reference arm: slice A owns 389.
    if p.kind == MINI_RETINA_LASER {
        if p.alpha > 0 {
            p.alpha -= 15;
        }
        if p.alpha < 0 {
            p.alpha = 0;
        }
    }
    // `:56609-56620` — the speed-scaled alpha fade group (242/302/438/
    // 462/592); the slice-B members are 438 + 462.
    // `alpha -= (byte)((double)speed * 0.9)` — the double product is
    // truncated toward zero then wrapped mod 256 by the byte cast; a
    // saturating float→u8 cast would only differ above speed 284.
    if p.kind == RAY_GUNNER || p.kind == PHANTASMAL_BOLT {
        let speed = (p.vel.x * p.vel.x + p.vel.y * p.vel.y).sqrt();
        if p.alpha > 0 {
            p.alpha -= ((speed as f64 * 0.9) as i64 & 0xff) as i32;
        }
        if p.alpha < 0 {
            p.alpha = 0;
        }
    }

    // ---- 2. The flight counter (`:56908-57004`) ---------------------------
    if counts_flight(p.kind) {
        p.ai[0] += 1.0;
    }

    // ---- 3. The hook group below the counter ------------------------------
    // `:57019-57052` — the Skull (270): `Player.FindClosest` (`:57022`,
    // the owner-centre stand-in), the ai[1] age, the 31..109 homing window
    // (the (vel×24 + dir×speed)/25 blend renormalised to the old speed),
    // the < 18 speed-up ×1.02, the localAI[0] one-shot (Item8 + the 10×
    // dust 5, `:57042-57050`, six draws each).
    if p.kind == SKULL {
        p.ai[1] += 1.0;
        if p.ai[1] < 110.0 && p.ai[1] > 30.0 {
            if let Some((px, py)) = owner {
                let speed = p.vel.length();
                let center = p.pos + Vec2::new(p.w * 0.5, p.h * 0.5);
                let mut to = Vec2::new(px, py) - center;
                to = to.normalize_or_zero();
                to *= speed;
                p.vel = (p.vel * 24.0 + to) / 25.0;
                p.vel = p.vel.normalize_or_zero();
                p.vel *= speed;
            }
        }
        if p.vel.length() < 18.0 {
            p.vel *= 1.02;
        }
        if p.local_ai[0] == 0.0 {
            p.local_ai[0] = 1.0;
            // `:57038-57051` — the localAI[0] one-shot: SoundID.Item8 at
            // base.position (S1-E-21h d76) then the 10× dust-5 burst
            // (`Dust.NewDust(position, width, height, 5, velocity.X,
            // velocity.Y, 0, default, 2f)`, `:57042-57050`): the bodies stay
            // unspawned (reference arm — slice A owns 270), but each
            // `NewDust`'s six default draws are consumed.
            p.wants_sound = Some((2, 8, p.pos.x, p.pos.y, 0.0, 1.0));
            for _ in 0..10 {
                consume_new_dust_draws(rng);
            }
        }
    }
    // `:57128-57146` — the Blowup Smoke (622): the dust 229 gate/body
    // (`Main.rand.Next(3)` then `Dust.NewDust(position + (4,4), width - 8,
    // height - 8, 229, velocity * 0.2f, 0, default, 1.2f)`, `:57130-57139`),
    // the ai[1] age and the `23 * MaxUpdates` kill (`MaxUpdates = 1 +
    // extraUpdates`, the port's `sub_steps` convention).
    if p.kind == BLOWUP_SMOKE_MOONLORD {
        // `:57131` — the `Next(3)` gate is rolled every tick; the body's six
        // internal draws follow only when the gate hits.
        if rng.next_range(0, 3) != 0 {
            let pos = Vec2::new(p.pos.x + 4.0, p.pos.y + 4.0);
            let w = p.w as i32 - 8;
            let h = p.h as i32 - 8;
            let sx = p.vel.x * 0.2;
            let sy = p.vel.y * 0.2;
            let idx = spawn_dust(
                dust, dust_ctx, world, rng, pos, w, h, 229, sx, sy, 0, Color::default(), 1.2,
            );
            if let Some(d) = dust.slots_mut().get_mut(idx) {
                d.position -= p.vel * 2.0;
                d.no_light = true;
                d.no_gravity = true;
                d.velocity.x *= 0.3;
                d.velocity.y *= 0.3;
            }
        }
        p.ai[1] += 1.0;
        if p.ai[1] > (23 * (1 + p.extra_updates)) as f32 {
            p.active = false;
            p.time_left = 0;
            return;
        }
    }
    // `:57272-57289` — the Vortex Dart (581): the localAI[0] sound latch
    // (Item17 at Center, `:57277`, S1-E-21h d76), the 2× dust
    // `Utils.SelectRandom(Main.rand, 229, 161, 161)` + `Dust.NewDust(position,
    // width, height, num155, velocity.X, velocity.Y, 100)` (`:57279-57288`).
    // No other state: the kind flies the counting generic flight.
    if p.kind == VORTEX_DART {
        if p.local_ai[0] == 0.0 {
            p.local_ai[0] = 1.0;
            let (cx, cy) = (p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
            p.wants_sound = Some((2, 17, cx, cy, 0.0, 1.0));
        }
        // `:57279-57288` — two iterations: `SelectRandom` rolls `Next(3)`
        // (0 → 229, else 161), then the `NewDust` body (position/width/height,
        // velocity args) with velocity = velocity / 4f + velocity / 2f,
        // noGravity, scale 1.2, position = Center, noLight.
        let center = p.pos + Vec2::new(p.w * 0.5, p.h * 0.5);
        let w = p.w as i32;
        let h = p.h as i32;
        let sx = p.vel.x;
        let sy = p.vel.y;
        for _ in 0..2 {
            let num155 = if rng.next_range(0, 3) == 0 { 229 } else { 161 };
            let idx = spawn_dust(
                dust, dust_ctx, world, rng, p.pos, w, h, num155, sx, sy, 100,
                Color::default(), 1.0,
            );
            if let Some(d) = dust.slots_mut().get_mut(idx) {
                d.velocity = d.velocity / 4.0 + p.vel / 2.0;
                d.no_gravity = true;
                d.scale = 1.2;
                d.position = center;
                d.no_light = true;
            }
        }
    }
    // `:57467-57495` — Betsy's fireball (686): the localAI[0] one-shot
    // plays ONLY the `DD2_BetsyFireballShot` tracked cue (`:57472`,
    // W4-d80). The `if (ai[1] != 2f) { Item20 ... }` block belongs to
    // type 1097 (`:57501-57505`), not 686 — do not emit Item20 here.
    // Then the alpha fade 25 from ai[0] >= 2 (BEFORE this tick's gravity —
    // the counter already rode above) and the two dust-55 gates
    // (`Main.rand.Next(4)` / `Next(3)` + the `oldPos[9]` gate,
    // `:57482-57494`).
    if p.kind == BETSY_FIREBALL {
        if p.local_ai[0] == 0.0 {
            p.local_ai[0] = 1.0;
            p.wants_tracked = Some(crate::projectile::ProjTrackedCue::OneShot("DD2_BetsyFireballShot"));
        }
        if p.ai[0] >= 2.0 {
            p.alpha -= 25;
            if p.alpha < 0 {
                p.alpha = 0;
            }
        }
        // `:57482-57494` — both gates roll unconditionally each tick
        // (`Next(4)`/`Next(3)` precede the `oldPos[9] != Vector2.Zero`
        // test); the FIRST arm has no oldPos gate, the SECOND's
        // `NewDustDirect(oldPos[9], ...)` only runs once the ring's 9-back
        // entry is filled (a06-x113-3: the C# `:57488` `&& oldPos[9] != Zero`).
        if rng.next_range(0, 4) == 0 {
            let idx = spawn_dust_direct(
                dust, dust_ctx, world, rng, p.pos, p.w as i32, p.h as i32, 55, 0.0, 0.0,
                200, Color::default(), 1.0,
            );
            if let Some(d) = dust.slots_mut().get_mut(idx) {
                d.scale *= 0.7;
                d.velocity += p.vel * 1.0;
            }
        }
        if rng.next_range(0, 3) == 0 && p.old_pos[9] != Vec2::ZERO {
            let old = p.old_pos[9];
            let idx = spawn_dust_direct(
                dust, dust_ctx, world, rng, old, p.w as i32, p.h as i32, 55, 0.0, 0.0,
                50, Color::default(), 1.0,
            );
            if let Some(d) = dust.slots_mut().get_mut(idx) {
                d.scale *= 0.85;
                d.velocity += p.vel * 0.85;
                // `Color.Purple` (XNA: 160, 32, 240).
                d.color = Color::new(160, 32, 240, 255);
            }
        }
    }
    // `:57620-57661` — the skull pair (270/837); the slice-B member is
    // 270: the forced alpha = 0 (`:57622-57625`), the fade/clamp (a no-op
    // after the force, kept for shape), the 3-frame cycle (`frame > 2`
    // wraps), the 2× dust 5 (`:57639-57649`: the bodies stay unspawned,
    // but each `Dust.NewDust(position + (4,4), width - 8, height - 8, 5,
    // ...)` spends its six default draws). 837 keeps its own
    // `ai_book_of_skulls` arm on main.
    if p.kind == SKULL {
        p.alpha = 0;
        if p.alpha > 0 {
            p.alpha -= 50;
        }
        if p.alpha < 0 {
            p.alpha = 0;
        }
        p.frame += 1;
        if p.frame > 2 {
            p.frame = 0;
        }
        for _ in 0..2 {
            consume_new_dust_draws(rng);
        }
    }
    // `:57662-57672` — the Golem Eye Beam (259): the alpha fade 10.
    if p.kind == GOLEM_EYE_BEAM {
        if p.alpha > 0 {
            p.alpha -= 10;
        }
        if p.alpha < 0 {
            p.alpha = 0;
        }
    }

    // ---- 4. The pre-rotation/gravity else-if chain ------------------------
    // The C#'s chain (`:57716` `if 357` … `else if` …) is mutually
    // exclusive: the 962 arm (`:57876-57901`) sits in it, so the 962 never
    // reaches the gravity tail (`:58151`/`:58485`); the 680 arm
    // (`:58436-58442`) and the 686 ladder (`:58487-58506`) sit in the
    // tail's inner chain and exclude the generic `:58533` arm.
    if p.kind == DEERCLOPS_ICE_CHUNK {
        // `:57876-57901`: the frame picks ai[1], the localAI[0] one-shot
        // pins the rotation to the spawn velocity and spawns the two 5×
        // dust 16 `NewDustPerfect` bursts (`Main.rand.NextVector2Circular` /
        // `NextFloat` / `Lerp` around each, `:57883-57895`): 6 explicit ×5 +
        // 8 explicit ×5 + the 10 `NewDustPerfect` bodies' six default draws =
        // 130 draws on the first tick. The +0.15 gravity from ai[0] >= 5
        // has NO counter pin (unlike the 605/920/921/926/937 arm at
        // `:57860-57875`). The rotation pin is overwritten by the default
        // rotation tail (`:58715`) later in the SAME C# tick — kept for
        // order fidelity.
        p.frame = p.ai[1] as i32;
        if p.local_ai[0] == 0.0 {
            p.local_ai[0] = 1.0;
            p.rot = p.vel.y.atan2(p.vel.x);
            let center = p.pos + Vec2::new(p.w * 0.5, p.h * 0.5);
            // `:57883-57888` — per body: `NextVector2Circular(24, 24)` (2),
            // the `Lerp`'s `NextFloat` (1), `NewDustPerfect`'s six,
            // `NextVector2Circular(0.5, 0.5)` (2) and the scale `NextFloat`
            // (1).
            for _ in 0..5 {
                let pos = center + next_vector2_circular(rng, 24.0, 24.0);
                let t = rng.next_float();
                let vel = p.vel * lerp(0.2, 0.7, t);
                let idx = spawn_dust_perfect(dust, dust_ctx, world, rng, pos, 16, vel);
                if let Some(d) = dust.slots_mut().get_mut(idx) {
                    d.velocity += next_vector2_circular(rng, 0.5, 0.5);
                    d.scale = 0.8 + rng.next_float() * 0.5;
                }
            }
            // `:57889-57895` — the second burst adds the
            // `NextVector2Circular(2, 2)` velocity term and `fadeIn = 1`
            // (no draw): 8 explicit + the six.
            for _ in 0..5 {
                let pos = center + next_vector2_circular(rng, 24.0, 24.0);
                let rand_vel = next_vector2_circular(rng, 2.0, 2.0);
                let t = rng.next_float();
                let vel = rand_vel + p.vel * lerp(0.2, 0.5, t);
                let idx = spawn_dust_perfect(dust, dust_ctx, world, rng, pos, 16, vel);
                if let Some(d) = dust.slots_mut().get_mut(idx) {
                    d.velocity += next_vector2_circular(rng, 0.5, 0.5);
                    d.scale = 0.8 + rng.next_float() * 0.5;
                    d.fade_in = 1.0;
                }
            }
        }
        if p.ai[0] >= 5.0 {
            p.vel.y += 0.15;
        }
    } else if p.kind == BALLISTA_SHOT {
        // `:58436-58442` (the 507/508/662/680/685 arm): from ai[0] > 60,
        // the X drag 0.98 and the +0.3 gravity. No counter pin.
        if p.ai[0] > 60.0 {
            p.vel.x *= 0.98;
            p.vel.y += 0.3;
        }
    } else if p.kind == BETSY_FIREBALL {
        // `:58487-58506` (the 686/711 arm): +0.1 from ai[0] >= 10, another
        // +0.1 from >= 20, the counter pinned at 20, the X drag 0.99 and
        // the Y cap 32 (the upper-bound clamp below still caps Y afterwards,
        // as in the C# `:58730-58733` — kept verbatim for order).
        if p.ai[0] >= 10.0 {
            p.vel.y += 0.1;
        }
        if p.ai[0] >= 20.0 {
            p.vel.y += 0.1;
        }
        if p.ai[0] > 20.0 {
            p.ai[0] = 20.0;
        }
        p.vel.x *= 0.99;
        if p.vel.y > 32.0 {
            p.vel.y = 32.0;
        }
    } else if p.ai[0] >= 15.0 {
        // The generic arm (`:58533-58544`): the counter pinned at 15, the
        // +0.1 gravity (flag4's −0.1 is the 1006-only reverse — no slice-B
        // kind sets it). The resting-counter kinds sit at ai[0] = 0 and
        // never reach this; 581/622 count into it. NOTE: the C# pins
        // ai[0] = 15 here; the port's generic `ai_style1_flight` omits the
        // pin (its own documented shape) — the slice-B kinds get the C#'s
        // pin, the generic path stays untouched for every other kind.
        p.ai[0] = 15.0;
        p.vel.y += 0.1;
    }

    // ---- 5/6. The shared tail + the per-kind rotation overwrite -----------
    // `:58547-58717` — the rotation tail reads the PRE-clamp velocity (the
    // `:58718` clamp follows it in the C#), so capture y here for the
    // per-kind overwrites below: `finish_flight` clamps it.
    let pre_clamp_y = p.vel.y;
    // `:17025-17036` — the C# `Update` runs `AI()` BEFORE `HandleMovement`,
    // so the rotation tails read the PREVIOUS tick's `direction`;
    // `finish_flight` writes this tick's sign at its tail, hence the
    // snapshot here (a06-x113-6).
    let pre_direction = p.direction;
    finish_flight(p, world, npcs, immune, rng);
    // `:58562-58573` — the 270/601 group: `spriteDirection = direction`,
    // the rotation faces the flight (the direction < 0 flip).
    if p.kind == SKULL || p.kind == CANNON_EXPLOSIVE {
        p.sprite_direction = if pre_direction < 0 { -1 } else { 1 };
        p.rot = if pre_direction < 0 {
            (0.0 - pre_clamp_y).atan2(0.0 - p.vel.x)
        } else {
            pre_clamp_y.atan2(p.vel.x)
        };
    } else if p.kind == BRAIN_SCRAMBLER {
        // `:58627-58635` — the velocity angle + π, plus another π when
        // direction == −1.
        p.rot = pre_clamp_y.atan2(p.vel.x) + std::f32::consts::PI;
        if pre_direction < 0 {
            p.rot += std::f32::consts::PI;
        }
    } else if p.kind == FLAMING_WOOD {
        // `:58709-58712` — the velocity angle − π/2.
        p.rot = pre_clamp_y.atan2(p.vel.x) - std::f32::consts::FRAC_PI_2;
    } else if p.kind == BETSY_FIREBALL || p.kind == BALLISTA_SHOT {
        // `:58623-58626` (the 680/684/686/711/712/1097 arm) — the velocity
        // angle + π/2.
        p.rot = pre_clamp_y.atan2(p.vel.x) + std::f32::consts::FRAC_PI_2;
    }
    // 259/389/438/449/462/581/606/622/962/980 keep the default rotation
    // (`:58715`) the shared tail already wrote.
}

/// TEST-ONLY scratch entry (the slice-A `ai001_slice_a` precedent): the
/// witness tests keep their one-call shape with a throwaway `DustPool`, a
/// world-sized on-screen `SpawnCtx` and empty `npcs`/`immune` slices. The
/// live sim (`ProjectilePool::update_dust`) calls [`step_dust`] with the real
/// pool + frame ctx; this wrapper must never be the dispatch target.
#[cfg(test)]
pub(crate) fn step(
    p: &mut Projectile,
    world: &World,
    owner: Option<(f32, f32)>,
    rng: &mut dyn DropRng,
) {
    let mut dust = DustPool::new();
    let ctx = SpawnCtx {
        game_menu: false,
        game_paused: false,
        generating: false,
        screen_position: Vec2::ZERO,
        screen_size: Vec2::new(
            world.width as f32 * tr_core::TILE_PX,
            world.height as f32 * tr_core::TILE_PX,
        ),
        max_dust_to_draw: 6000,
    };
    step_dust(p, world, owner, rng, &[], &[], &mut dust, &ctx);
}

// ---------------------------------------------------------------------------
// Witness tests-as-code — WRITTEN NOT RUN (code-only mode, S1-D-5 slice B).
// Verified by re-reading the cited C# and hand arithmetic; run them with
// `cargo test -p tr-app projectile_ai001_b` once a compiler is available.
// ---------------------------------------------------------------------------
#[cfg(test)]
mod tests {
    use super::*;
    use crate::projectile::proj_data;

    fn air() -> World {
        tr_core::World::new("t".into(), 200, 200)
    }

    /// A rowed slice-B shot at (1600, 800) — tile (100, 50), open air in
    /// the 200×200 test world — flying right at 10 px/tick.
    fn shot(kind: u16) -> Projectile {
        let d = proj_data(kind).expect("rowed kind");
        // Field-by-field on `Default` — the struct has private bookkeeping
        // fields (E0451 outside projectile.rs).
        let mut p = Projectile::default();
        p.active = true;
        p.kind = kind;
        p.owner = 0;
        p.pos = Vec2::new(1600.0, 800.0);
        p.vel = Vec2::new(10.0, 0.0);
        p.w = d.w;
        p.h = d.h;
        p.time_left = d.time_left;
        p.extra_updates = d.extra_updates;
        p.tile_collide = d.tile_collide;
        p.alpha = d.alpha;
        p.scale = d.scale;
        p
    }

    /// A/B: the gate never claims slice A's low-id arrow family, the
    /// M4-PROJ-6 riders or the Book of Skulls — `covers` is the seam's
    /// whole contract.
    #[test]
    fn the_gate_is_disjoint_from_the_other_arms() {
        assert!(!covers(1)); // the wooden arrow
        assert!(!covers(2)); // the flame arrow
        assert!(!covers(81)); // the hostile arrow
        assert!(!covers(117)); // slice A's band
        assert!(!covers(20)); // the riders stay on ai_style1_rider
        assert!(!covers(88));
        assert!(!covers(355));
        assert!(!covers(660));
        assert!(!covers(837)); // the book of skulls keeps its own arm
        assert!(!covers(687)); // Betsy's breath has NO AI_001 branch
        // The merge-time dedupe: slice A owns the six overlap kinds.
        assert!(!covers(259));
        assert!(!covers(270));
        assert!(!covers(325));
        assert!(!covers(389));
        assert!(!covers(436));
        assert!(!covers(438));
        for k in SLICE_B_KINDS {
            assert!(covers(k));
        }
    }

    /// The flag3 membership (`Projectile.cs:56908-57004`): the resting
    /// kinds hold ai[0]; the counting kinds increment once per tick.
    #[test]
    fn flag3_holds_the_listed_counters() {
        let w = air();
        for k in [
            GOLEM_EYE_BEAM,
            SKULL,
            FLAMING_WOOD,
            MINI_RETINA_LASER,
            BRAIN_SCRAMBLER,
            RAY_GUNNER,
            SAUCER_LASER,
            PHANTASMAL_BOLT,
            CANNON_EXPLOSIVE,
            SCUTLIX_LASER,
            TRAP_VENOM_DART,
        ] {
            let mut p = shot(k);
            step(&mut p, &w, Some((1600.0, 800.0)), &mut tr_core::unified_random::UnifiedRandom::new(0));
            assert_eq!(p.ai[0], 0.0, "kind {k} must rest");
        }
        for k in [
            VORTEX_DART,
            BLOWUP_SMOKE_MOONLORD,
            BALLISTA_SHOT,
            BETSY_FIREBALL,
            DEERCLOPS_ICE_CHUNK,
        ] {
            let mut p = shot(k);
            step(&mut p, &w, Some((1600.0, 800.0)), &mut tr_core::unified_random::UnifiedRandom::new(0));
            assert_eq!(p.ai[0], 1.0, "kind {k} must count");
        }
    }

    /// 259 (`:56188-56192` + `:57662-57672`): the ai[1] latch on tick 1,
    /// the alpha fade 10/tick from a 255 spawn, the resting counter.
    #[test]
    fn the_eye_beam_latches_and_fades_ten() {
        let w = air();
        let mut p = shot(GOLEM_EYE_BEAM);
        p.alpha = 255;
        step(&mut p, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0));
        assert_eq!(p.ai[1], 1.0);
        assert_eq!(p.alpha, 245);
        for _ in 0..25 {
            step(&mut p, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0));
        }
        assert_eq!(p.alpha, 0); // 255 − 26×10 clamps at 0
        assert_eq!(p.ai[0], 0.0); // flag3 rest
    }

    /// 325 (`:56113-56145` + `:58709-58712`): alpha 255 → 155 → 55 → 0
    /// (the fade 100 clamps), the ai[1] latch, the rotation = angle − π/2.
    #[test]
    fn the_flaming_wood_fades_hundred_and_faces_minus_pi2() {
        let w = air();
        let mut p = shot(FLAMING_WOOD); // the row's spawn alpha is 255
        step(&mut p, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0));
        assert_eq!(p.alpha, 155);
        assert_eq!(p.ai[1], 1.0);
        step(&mut p, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0));
        assert_eq!(p.alpha, 55);
        step(&mut p, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0));
        assert_eq!(p.alpha, 0);
        // vel (10, 0) → angle 0 → rot = −π/2.
        assert!((p.rot + std::f32::consts::FRAC_PI_2).abs() < 1e-6);
    }

    /// 436 (`:55090-55114` + `:58627-58635`): the 4-frame cycle at 3
    /// ticks/frame, the alpha fade 40, the rotation + π (a leftward shot
    /// adds the second π).
    #[test]
    fn the_scrambler_cycles_four_frames_at_three() {
        let w = air();
        let mut p = shot(BRAIN_SCRAMBLER);
        p.alpha = 255;
        for t in 1..=12 {
            step(&mut p, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0));
            assert_eq!(p.frame, (t / 3) % 4, "tick {t}");
        }
        assert_eq!(p.alpha, 0); // 255 − 12×40 clamps
        assert_eq!(p.ai[1], 1.0);
        // vel (10, 0): rot = 0 + π.
        assert!((p.rot - std::f32::consts::PI).abs() < 1e-5);
        let mut left = shot(BRAIN_SCRAMBLER);
        left.vel = Vec2::new(-10.0, 0.0);
        // `:17025-17036`: the AI reads the direction written by the
        // PREVIOUS tick's `HandleMovement` — a leftward-flying shot has
        // been flipped for at least one tick by the time AI_001 runs.
        left.direction = -1;
        step(&mut left, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0));
        // angle(−10, 0) = π; + π + π = 3π.
        assert!((left.rot - 3.0 * std::f32::consts::PI).abs() < 1e-5);
        assert_eq!(left.sprite_direction, -1);
    }

    /// 438/462 (`:56609-56620`): the byte-truncated speed fade — speed 10
    /// → `(byte)(10 × 0.9) = 9` per tick; speed 5 → `(byte)4.5 = 4`.
    #[test]
    fn the_speed_fade_truncates_like_the_byte_cast() {
        let w = air();
        let mut p = shot(RAY_GUNNER);
        p.alpha = 255;
        step(&mut p, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0));
        assert_eq!(p.alpha, 246); // 255 − 9
        assert_eq!(p.ai[1], 1.0); // the `:56203` latch
        let mut b = shot(PHANTASMAL_BOLT);
        b.alpha = 100;
        b.vel = Vec2::new(3.0, 4.0); // speed 5
        step(&mut b, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0));
        assert_eq!(b.alpha, 96);
    }

    /// 462 (`:55808-55824`): the 5-frame cycle at 9 ticks/frame.
    #[test]
    fn the_phantasmal_bolt_cycles_five_frames_at_nine() {
        let w = air();
        let mut p = shot(PHANTASMAL_BOLT);
        for t in 1..=45 {
            step(&mut p, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0));
            assert_eq!(p.frame, (t / 9) % 5, "tick {t}");
        }
        assert_eq!(p.ai[1], 1.0); // the `:56218` latch
    }

    /// 449 (`:55720-55776`): the +3 ramp caps at 100 (tick 34: 3×34 =
    /// 102 → 100); the ai[1] != 0 countdown kills at ≤ 0.
    #[test]
    fn the_saucer_laser_ramps_and_counts_down() {
        let w = air();
        let mut p = shot(SAUCER_LASER);
        p.alpha = 255;
        for _ in 0..34 {
            step(&mut p, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0));
        }
        assert_eq!(p.local_ai[0], 100.0);
        assert_eq!(p.alpha, 0); // 255 − 34×25 clamps
        p.ai[1] = 1.0;
        for _ in 0..33 {
            step(&mut p, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0));
            assert!(p.active);
        }
        assert_eq!(p.local_ai[0], 1.0); // 100 − 33×3
        step(&mut p, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0)); // 1 − 3 = −2 ≤ 0 → Kill
        assert!(!p.active);
        assert_eq!(p.time_left, 0);
    }

    /// W4-d8 DOC-SWEEP (3) — 606 (`:55720-55776` + `:6571-6582`): the
    /// Scutlix beam's +5 ramp caps at 150 (tick 30: 5×30 = 150), the fade
    /// 25, the resting counter (`:56977`), and the ai[1] != 0 countdown
    /// kills at ≤ 0 (tick 30 of the countdown: 150 − 30×5 = 0).
    #[test]
    fn the_scutlix_beam_ramps_five_to_150_and_counts_down() {
        let w = air();
        let mut p = shot(SCUTLIX_LASER);
        assert_eq!(p.extra_updates, 2, "the row (`:6578`)");
        assert_eq!(p.time_left, 600, "the row (`:6580`)");
        p.alpha = 255;
        for _ in 0..30 {
            step(&mut p, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0));
        }
        assert_eq!(p.local_ai[0], 150.0, "5×30 = 150, the cap (`:55746`)");
        assert_eq!(p.ai[0], 0.0, "the resting counter (`:56977`)");
        assert_eq!(p.alpha, 0); // 255 − 30×25 clamps
        // The countdown: ai[1] = 1 (the blocked-move latch), −5/tick
        // (`Projectile.cs:55767-55775`: `localAI[0] -= num57; if <= 0 Kill`).
        p.ai[1] = 1.0;
        for _ in 0..29 {
            step(&mut p, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0));
            assert!(p.active);
        }
        assert_eq!(p.local_ai[0], 5.0, "150 − 29×5");
        step(&mut p, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0)); // 5 − 5 = 0 ≤ 0 → Kill
        assert!(!p.active);
        assert_eq!(p.time_left, 0);
    }
    /// M2-MOUNT-4 — 606 (`:55720-55776`): the Scutlix laser rides the same
    /// group with the 150/5 constants (`:55744-55748`): the +5 ramp caps at
    /// 150 (tick 30: 5×30 = 150), the ai[1] != 0 countdown kills at ≤ 0.
    /// The resting counter (`:56977`) keeps the gravity off. The tile
    /// contact keeps the port's kill-on-tile stand-in (the 449 sibling's
    /// convention — the C# `:18294-18301` bounce latch + `:20456`
    /// UpdatePosition skip are the documented slice-B deviation, ANALYSIS).
    #[test]
    fn m4_the_scutlix_laser_ramps_150_by_5_and_counts_down() {
        let w = air();
        let mut p = shot(SCUTLIX_LASER);
        assert_eq!(p.alpha, 255, "the row's alpha");
        assert_eq!(p.extra_updates, 2, "the row's extraUpdates");
        p.alpha = 255;
        for _ in 0..30 {
            step(&mut p, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0));
        }
        assert_eq!(p.local_ai[0], 150.0, "5×30 caps at 150");
        assert_eq!(p.alpha, 0, "255 − 30×25 clamps");
        assert_eq!(p.ai[0], 0.0, "the resting counter");
        p.ai[1] = 1.0;
        for _ in 0..29 {
            step(&mut p, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0));
            assert!(p.active);
        }
        assert_eq!(p.local_ai[0], 5.0); // 150 − 29×5
        step(&mut p, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0)); // 5 − 5 = 0 ≤ 0 → Kill
        assert!(!p.active);
        assert_eq!(p.time_left, 0);
    }

    /// W4-d8 DOC-SWEEP (3) — the 606's blocked-move stick
    /// (`:18294-18301` + the `:17604`/`:20456-20459` skips): a beam flying
    /// into a tile latches ai[1] = 1, takes ONE last step with the
    /// collision-clipped `velocity` (`:17865`/`:17904-17906`) and keeps its
    /// full `velocity` (restored from `lastVelocity`); every later tick
    /// holds the position (the ramp counts down in place). The 449 shares
    /// the arm.
    #[test]
    fn the_scutlix_beam_sticks_in_the_tile_and_holds() {
        let mut w = air();
        // A solid tile at (103, 50) (x 1648..1664): the beam at (1600, 800)
        // = tile (100, 50), flying right at 10 with width 5, reaches it on
        // the 5th step — step 4 lands x = 1640 (probe right edge x + 5 =
        // 1645 < 1648); step 5 probes x = 1650 and crosses 1648 (x >= 1643).
        let i = w.index(103, 50);
        w.tiles[i] = tr_core::tile::Tile { kind: 1, ..Default::default() };
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        let mut p = shot(SCUTLIX_LASER);
        p.alpha = 255;
        // Step until the latch fires (the probe hits tile 103 at x ≥ 1643).
        let mut stuck_at = None;
        for t in 1..=10 {
            step(&mut p, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0));
            if p.ai[1] == 1.0 {
                stuck_at = Some(t);
                break;
            }
        }
        let t = stuck_at.expect("the beam hits the tile");
        assert!(p.active, "the stick does NOT kill (`:18296-18301`)");
        assert_eq!(p.vel, Vec2::new(10.0, 0.0), "velocity = lastVelocity");
        // `:17865`/`:17904-17906` clip the latch-step velocity to the tile
        // face 1648: `position += velocity` lands x = 1648 − width 5 = 1643.
        assert_eq!(p.pos.x, 1643.0, "the latch step is collision-clipped (`:18299`)");
        let stuck_pos = p.pos;
        // The next ticks hold the position (the `:20456-20459` skip) while
        // the ramp counts down.
        let ramp_at_stick = p.local_ai[0];
        step(&mut p, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0));
        assert_eq!(p.pos, stuck_pos, "the stuck beam never moves");
        assert_eq!(p.local_ai[0], ramp_at_stick - 5.0, "the countdown runs");
        assert_eq!(t, 5, "the tile is 3 tiles out");
    }

    /// c17565 — the shared aiStyle-1 kill-on-tile fallback (`:19871-19872`:
    /// `position += velocity; Kill();`) plus the trailing `UpdatePosition`
    /// (`:19878` → `:20466`): a non-601 slice-B kind (the 686 fireball,
    /// 30×30) blocked by a wall dies after advancing by the
    /// collision-clipped delta twice: 1500 → 1506 (flush at the wall face
    /// 1536) → 1512. (The 449/606 latch arm is the branch above, `:18299`.)
    #[test]
    fn the_generic_kill_on_tile_advances_by_the_clipped_step() {
        let mut w = air();
        // Tile (96, 50) spans x 1536..1552; the 30-wide fireball at x 1500
        // has its right edge at 1530 and probes x = 1509.9 → 1539.9.
        let i = w.index(96, 50);
        w.tiles[i].kind = 1;
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        let mut p = shot(BETSY_FIREBALL);
        p.pos = Vec2::new(1500.0, 800.0);
        p.vel = Vec2::new(10.0, 0.0);
        step(&mut p, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0));
        assert!(!p.active, "the blocked move kills (`:19872`)");
        assert_eq!(p.time_left, 0);
        assert_eq!(
            p.pos.x, 1512.0,
            "clipped step (`:19871`) + UpdatePosition (`:20466`)"
        );
    }

    /// 622 (`:57128-57146`): the kill at ai[1] > 23 × MaxUpdates — the
    /// row's extraUpdates 2 → MaxUpdates 3 → the 70th tick kills (69 =
    /// 23×3 survives, 70 > 69 dies).
    #[test]
    fn the_blowup_smoke_dies_at_23_max_updates() {
        let w = air();
        let mut p = shot(BLOWUP_SMOKE_MOONLORD);
        assert_eq!(p.extra_updates, 2);
        for _ in 0..69 {
            step(&mut p, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0));
            assert!(p.active);
        }
        assert_eq!(p.ai[1], 69.0);
        step(&mut p, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0));
        assert!(!p.active);
        assert_eq!(p.time_left, 0);
    }

    /// 601 (`:55006-55060` + `:58562-58573`): the alpha fade 15, the
    /// 2-frame cycle at 4 ticks/frame, the resting counter, the
    /// direction-facing rotation (no +1.57 offset).
    #[test]
    fn the_cannon_explosive_fades_and_faces() {
        let w = air();
        let mut p = shot(CANNON_EXPLOSIVE);
        p.alpha = 255;
        for t in 1..=8 {
            step(&mut p, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0));
            assert_eq!(p.frame, (t / 4) % 2, "tick {t}");
        }
        assert_eq!(p.alpha, 135); // 255 − 8×15
        assert_eq!(p.ai[0], 0.0); // flag3
        // vel (10, 0) → rot = atan2(0, 10) = 0.
        assert!(p.rot.abs() < 1e-6);
        assert_eq!(p.sprite_direction, 1);
    }

    /// S1-E-21h d75 part 2 — the portal bolt's impact cue
    /// (`HandleMovement` `:18100-18119`): on the blocked tick, `alpha > 0`
    /// plays Item114 (`ai[1] != 0`, the blue portal) or Item115 (orange)
    /// at the PRE-move position; the bolt then takes the collision-clipped
    /// `position += velocity` step (`:18117`, added again by the trailing
    /// `UpdatePosition` `:20466`) and parks `TryPlacingPortal(this,
    /// lastVelocity, velocity)`; a fully faded bolt (`alpha == 0`) dies
    /// cue-less.
    #[test]
    fn s1_e_21h_d75_p2_the_portal_bolt_impact_plays_its_pair() {
        let mut w = air();
        // The wall tile (101, 50) spans x 1616..1632; the bolt at x 1600
        // flying right at 10 probes x 1610..1620 — the blocked hit.
        let i = w.index(101, 50);
        w.tiles[i].kind = 1;
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        for (ai1, alpha, style) in [(0.0f32, 255, Some(115i32)), (1.0, 255, Some(114)), (0.0, 0, None)] {
            let mut p = shot(CANNON_EXPLOSIVE);
            p.ai[1] = ai1;
            p.alpha = alpha;
            step(&mut p, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0));
            assert!(!p.active, "the impact kills");
            assert_eq!(
                p.wants_sound,
                style.map(|s| (2, s, 1600.0, 800.0, 0.0, 1.0)),
                "ai1 {ai1} alpha {alpha}"
            );
            // `:18117` + `:19878`/`:20466` — the clipped last step: the
            // 10-wide bolt at x 1600 stops flush at the wall face 1616
            // (`velocity` = +6), `position += velocity; Kill();` advances it
            // once and the trailing `UpdatePosition` advances it by the same
            // clipped velocity again (1600 + 6 + 6); `TryPlacingPortal(this,
            // lastVelocity, velocity)` parks the PRE-move position +
            // lastVelocity for the pool.
            assert_eq!(
                p.pos.x, 1612.0,
                "the clipped last step `position += velocity` (`:18117`) + `UpdatePosition` (`:20466`)"
            );
            assert_eq!(
                p.wants_portal_place,
                Some(([1600.0, 800.0], [10.0, 0.0])),
                "the parked TryPlacingPortal intent (`:18115`)"
            );
        }
    }

    /// 270 (`:57019-57052` + `:57620-57661` + `:58562-58573`): the ai[1]
    /// age, the < 18 speed-up ×1.02, the forced alpha 0, the 3-frame
    /// cycle, the localAI[0] one-shot, the homing blend.
    #[test]
    fn the_skull_ages_speeds_and_cycles_three_frames() {
        let w = air();
        let mut p = shot(SKULL);
        step(&mut p, &w, Some((1600.0, 800.0)), &mut tr_core::unified_random::UnifiedRandom::new(0));
        assert_eq!(p.ai[1], 1.0); // age (the 31..109 window not yet open)
        assert_eq!(p.local_ai[0], 1.0);
        assert_eq!(p.alpha, 0);
        assert_eq!(p.frame, 1);
        assert!((p.vel.x - 10.2).abs() < 1e-4); // 10 × 1.02
        for t in 2..=6 {
            step(&mut p, &w, Some((1600.0, 800.0)), &mut tr_core::unified_random::UnifiedRandom::new(0));
            assert_eq!(p.frame, t % 3, "tick {t}");
        }
        // The homing window: ai[1] = 31..109 steers toward the owner.
        let mut h = shot(SKULL);
        h.ai[1] = 40.0;
        h.vel = Vec2::new(18.0, 0.0); // ≥ 18: no speed-up, pure steering
        step(&mut h, &w, Some((1600.0, 400.0)), &mut tr_core::unified_random::UnifiedRandom::new(0)); // the owner straight above
        assert_eq!(h.ai[1], 41.0);
        // The blend pulls Y negative (toward the owner above) and the
        // renormalisation keeps the speed at 18 — or, if the f32
        // renormalised length lands a hair under 18, the C#'s own < 18
        // arm multiplies by 1.02 (18.36); both are faithful outcomes.
        assert!(h.vel.y < 0.0);
        let len = h.vel.length();
        assert!((len - 18.0).abs() < 1e-3 || (len - 18.36).abs() < 1e-2);
    }

    /// 686 (`:57467-57495` + `:58487-58506` + `:58623-58626`): the alpha
    /// fade 25 opens on the tick the hook sees ai[0] >= 2 (tick 2 — the
    /// counter at `:57001` rides BEFORE the hook at `:57467`), the
    /// +0.1/+0.1 gravity ladder, the ai[0] pin at 20, the X drag 0.99,
    /// the rotation + π/2.
    #[test]
    fn the_betsy_fireball_ladders_gravity_and_drags() {
        let w = air();
        let mut p = shot(BETSY_FIREBALL);
        p.alpha = 255;
        // Tick 1: the counter → 1; the hook sees ai[0] = 1 → no fade; no
        // gravity; the drag rides every tick.
        step(&mut p, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0));
        assert_eq!(p.alpha, 255);
        assert_eq!(p.vel.y, 0.0);
        assert!((p.vel.x - 9.9).abs() < 1e-5);
        // Tick 2: the counter → 2; the hook sees 2 → the fade opens.
        step(&mut p, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0));
        assert_eq!(p.alpha, 230);
        // Tick 3: another 25.
        step(&mut p, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0));
        assert_eq!(p.alpha, 205);
        // The first +0.1 lands on the tick the counter reaches 10.
        let mut q = shot(BETSY_FIREBALL);
        q.vel = Vec2::ZERO;
        for _ in 0..9 {
            step(&mut q, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0));
        }
        assert_eq!(q.ai[0], 9.0);
        assert_eq!(q.vel.y, 0.0);
        step(&mut q, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0)); // ai[0] = 10 → +0.1
        assert!((q.vel.y - 0.1).abs() < 1e-6);
        // At ai[0] = 20 both +0.1s land (0.2/tick); the pin holds 20.
        let mut r = shot(BETSY_FIREBALL);
        r.ai[0] = 19.0;
        r.vel = Vec2::ZERO;
        step(&mut r, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0)); // 19→20: both gates true
        assert_eq!(r.ai[0], 20.0);
        assert!((r.vel.y - 0.2).abs() < 1e-6);
        step(&mut r, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0)); // 20→21→pinned 20: still 0.2
        assert_eq!(r.ai[0], 20.0);
        assert!((r.vel.y - 0.4).abs() < 1e-6);
        // The rotation: vel (0, +y) → angle π/2 → rot π.
        assert!((r.rot - std::f32::consts::PI).abs() < 1e-5);
    }

    /// 680 (`:58436-58442` + `:58623-58626`): from ai[0] > 60 the X drag
    /// 0.98 and the +0.3 gravity; NO counter pin; the rotation + π/2.
    #[test]
    fn the_ballista_shot_drags_and_drops_after_sixty() {
        let w = air();
        let mut p = shot(BALLISTA_SHOT);
        p.ai[0] = 59.0;
        step(&mut p, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0)); // 59→60: the > 60 gate still closed
        assert_eq!(p.ai[0], 60.0);
        assert_eq!(p.vel.x, 10.0);
        assert_eq!(p.vel.y, 0.0);
        step(&mut p, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0)); // 60→61: the gate opens
        assert_eq!(p.ai[0], 61.0); // NOT pinned
        assert!((p.vel.x - 9.8).abs() < 1e-5);
        assert!((p.vel.y - 0.3).abs() < 1e-6);
        let expected = (0.3f32).atan2(9.8) + std::f32::consts::FRAC_PI_2;
        assert!((p.rot - expected).abs() < 1e-5);
    }

    /// 962 (`:57876-57901`): the frame = ai[1] pick, the one-shot marker,
    /// the +0.15 gravity from ai[0] >= 5 with NO counter pin. The one-shot
    /// rotation pin is overwritten by the default rotation (`:58715`) in
    /// the same C# tick — the port matches.
    #[test]
    fn the_ice_chunk_falls_at_015_without_a_pin() {
        let w = air();
        let mut p = shot(DEERCLOPS_ICE_CHUNK);
        p.ai[1] = 2.0;
        p.vel = Vec2::new(6.0, -8.0);
        step(&mut p, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0));
        assert_eq!(p.frame, 2);
        assert_eq!(p.local_ai[0], 1.0);
        assert_eq!(p.ai[0], 1.0); // 1 < 5: no gravity yet
        assert_eq!(p.vel.y, -8.0);
        // The default rotation won over the one-shot pin.
        let expected = (-8.0f32).atan2(6.0) + 1.57;
        assert!((p.rot - expected).abs() < 1e-5);
        for _ in 0..4 {
            step(&mut p, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0));
        }
        assert_eq!(p.ai[0], 5.0); // NOT pinned — the C# arm has no write
        assert!((p.vel.y - (-8.0 + 0.15)).abs() < 1e-5);
        step(&mut p, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0));
        assert_eq!(p.ai[0], 6.0);
        assert!((p.vel.y - (-8.0 + 0.30)).abs() < 1e-5);
    }

    /// 581/980/389: the latch-only kinds — the state writes ride, the
    /// flight is the generic resting/counting flight with the default
    /// rotation.
    #[test]
    fn the_latch_kinds_keep_the_generic_flight() {
        let w = air();
        let mut d = shot(VORTEX_DART);
        step(&mut d, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0));
        assert_eq!(d.local_ai[0], 1.0); // the `:57274` latch
        assert_eq!(d.ai[0], 1.0); // 581 counts
        let mut v = shot(TRAP_VENOM_DART);
        step(&mut v, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0));
        assert_eq!(v.ai[1], 1.0); // the `:56275` latch
        assert_eq!(v.ai[0], 0.0); // 980 rests (flag3)
        let mut m = shot(MINI_RETINA_LASER);
        step(&mut m, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0));
        assert_eq!(m.ai[1], 1.0); // the `:56245` latch
        assert_eq!(m.alpha, 240); // 255 − 15 (the 389 fade, `:56574-56583`)
        assert_eq!(m.ai[0], 0.0);
        // The default rotation for all three: atan2(vy, vx) + 1.57.
        for p in [&d, &v, &m] {
            assert!((p.rot - 1.57).abs() < 1e-5);
        }
    }

    /// The generic arithmetic for a counting kind below the gravity gate:
    /// ai[0] = 1 < 15 → no gravity, the position integrates once, the
    /// default rotation — the same shape `ai_style1_flight` gives the
    /// unclaimed kinds (the A/B byte-identity argument: the seam never
    /// runs for them, and this module's tail replicates the same code).
    #[test]
    fn the_shared_flight_arithmetic_is_the_generic_one() {
        let w = air();
        let mut p = shot(VORTEX_DART);
        let x0 = p.pos.x;
        step(&mut p, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0));
        assert_eq!(p.vel.y, 0.0);
        assert_eq!(p.pos.x, x0 + 10.0);
        assert!((p.rot - 1.57).abs() < 1e-5);
    }

    /// The generic gravity arm's C# pin (`:58533-58544`): a counting kind
    /// at ai[0] = 14 increments to 15, pins and takes the +0.1; the next
    /// tick stays pinned at 15.
    #[test]
    fn the_counting_kinds_pin_at_fifteen_like_the_csharp() {
        let w = air();
        let mut p = shot(VORTEX_DART);
        p.ai[0] = 14.0;
        p.vel = Vec2::ZERO;
        step(&mut p, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0));
        assert_eq!(p.ai[0], 15.0);
        assert!((p.vel.y - 0.1).abs() < 1e-6);
        step(&mut p, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0));
        assert_eq!(p.ai[0], 15.0); // 15→16→pinned back
        assert!((p.vel.y - 0.2).abs() < 1e-6);
    }

    // ---- S1-E-21h d76: the slice-B cue witnesses (WRITTEN, NOT RUN) --------

    /// The ai[1] latch chain (`:56158-56279`): 259→Item33, 438→Item12,
    /// 389→Item12, 980→Item17, each once per life at the play-time position.
    #[test]
    fn s1_e_21h_d76_the_slice_b_latches_carry_their_cues() {
        let w = air();
        for (kind, style) in [
            (GOLEM_EYE_BEAM, 33), // :56191
            (RAY_GUNNER, 12),     // :56206
            (MINI_RETINA_LASER, 12), // :56248
            (TRAP_VENOM_DART, 17),   // :56278
        ] {
            let mut p = shot(kind);
            step(&mut p, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0));
            assert_eq!(p.ai[1], 1.0, "kind {kind}: the latch");
            assert_eq!(
                p.wants_sound,
                Some((2, style, 1600.0, 800.0, 0.0, 1.0)),
                "kind {kind}'s cue at base.position"
            );
            p.wants_sound = None;
            step(&mut p, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0));
            assert_eq!(p.wants_sound, None, "kind {kind}: one cue per life");
        }
    }

    /// 462 (`:55810` + `:56221-56238`): the per-tick dust 229 NewDust, then the
    /// `Next(2)` cue pick — 0 → Item124, else Item125 — then the
    /// `Next(5, 10)` dust count and each body's NewDust, all
    /// riding UpdateProjectiles.
    #[test]
    fn s1_e_21h_d76_the_phantasmal_bolt_picks_its_cue_on_one_draw() {
        let w = air();
        // The dust body's NewDust draws ride first (`:55810`); the cue roll
        // is the seventh `next_range` call and answers `first`. Every other
        // draw returns its `min` (so the count roll `Next(5, 10)` yields 5
        // bodies).
        struct Seq {
            first: i32,
            n: usize,
        }
        impl DropRng for Seq {
            fn next_range(&mut self, min: i32, _max: i32) -> i32 {
                self.n += 1;
                if self.n == 7 { self.first } else { min }
            }
            fn next_float(&mut self) -> f32 {
                0.5
            }
        }
        // Next(2) = 0 → Item124.
        let mut p = shot(PHANTASMAL_BOLT);
        let mut seq = Seq { first: 0, n: 0 };
        step(&mut p, &w, None, &mut seq);
        assert_eq!(p.wants_sound, Some((2, 124, 1600.0, 800.0, 0.0, 1.0)));
        // The per-tick dust 229 NewDust (`:55810`), 1 cue, 1 count and 5
        // bodies x 6 draws (`:56230-56238`).
        assert_eq!(
            seq.n, 38,
            "the per-tick dust, the cue, the count and five bodies"
        );
        // Next(2) = 1 → Item125.
        let mut q = shot(PHANTASMAL_BOLT);
        let mut seq2 = Seq { first: 1, n: 0 };
        step(&mut q, &w, None, &mut seq2);
        assert_eq!(q.wants_sound, Some((2, 125, 1600.0, 800.0, 0.0, 1.0)));
        assert_eq!(seq2.n, 38, "the same stream, the other cue");
        // The latch holds: no second cue; the per-tick dust six still rides.
        q.wants_sound = None;
        step(&mut q, &w, None, &mut seq2);
        assert_eq!(q.wants_sound, None);
        assert_eq!(seq2.n, 44, "the latch gates the cue, not the dust");
    }

    /// 601 (`:55012-55035`): the alpha-1..15 portal window plays Item115
    /// (ai[0] == 0) / Item114 (ai[0] != 0) once per tick while it holds.
    #[test]
    fn s1_e_21h_d76_the_cannon_portal_cue_tracks_ai0() {
        let w = air();
        let mut p = shot(CANNON_EXPLOSIVE);
        p.alpha = 10; // inside the 1..15 window
        step(&mut p, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0));
        assert_eq!(p.wants_sound, Some((2, 115, 1600.0, 800.0, 0.0, 1.0)), "ai[0]==0 → Item115");
        assert_eq!(p.alpha, 0); // 10 − 15 clamps
        // A second tick: alpha 0 is OUTSIDE the window — no cue.
        p.wants_sound = None;
        step(&mut p, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0));
        assert_eq!(p.wants_sound, None);
        // ai[0] != 0 → Item114.
        let mut q = shot(CANNON_EXPLOSIVE);
        q.alpha = 10;
        q.ai[0] = 3.0;
        step(&mut q, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0));
        assert_eq!(q.wants_sound, Some((2, 114, 1600.0, 800.0, 0.0, 1.0)));
    }

    /// 581 (`:57277`): the vortex dart's Item17 at base.Center; 686
    /// (`:57467-57473`): Betsy's tracked `DD2_BetsyFireballShot` one-shot
    /// (no Item20 — that block is 1097's, `:57503-57504`).
    #[test]
    fn s1_e_21h_d76_the_vortex_dart_and_betsy_cues() {
        let w = air();
        let mut d = shot(VORTEX_DART);
        step(&mut d, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0));
        let (cx, cy) = (1600.0 + d.w * 0.5, 800.0 + d.h * 0.5);
        assert_eq!(d.wants_sound, Some((2, 17, cx, cy, 0.0, 1.0)), "Item17 at Center");
        // Betsy: the Item20 seam belongs to 1097, not 686; the 686 cues the
        // tracked `DD2_BetsyFireballShot` one-shot instead (`:57472`).
        let mut b = shot(BETSY_FIREBALL);
        step(&mut b, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0));
        assert_eq!(b.wants_sound, None, "no Item20 on 686");
        assert_eq!(
            b.wants_tracked,
            Some(crate::projectile::ProjTrackedCue::OneShot("DD2_BetsyFireballShot")),
            ":57472 tracked cue"
        );
        // The latch is one-shot: a second tick queues nothing new.
        b.wants_tracked = None;
        step(&mut b, &w, None, &mut tr_core::unified_random::UnifiedRandom::new(0));
        assert_eq!(b.local_ai[0], 1.0);
        assert_eq!(b.wants_tracked, None, "the localAI[0] latch holds");
        assert_eq!(b.wants_sound, None, "still no Item20");
    }

    // ---- audit 4 c17546 / c17549-c17552: charmed tail + live dust ----------

    /// Counts every stream step (the `DropRng` defaults forward to
    /// `next_range`).
    struct Counter {
        n: usize,
    }
    impl DropRng for Counter {
        fn next_range(&mut self, min: i32, _max: i32) -> i32 {
            self.n += 1;
            min
        }
        fn next_float(&mut self) -> f32 {
            0.5
        }
    }

    /// c17549/c17550/c17551: `Dust.NewDust`'s off-screen early-out
    /// (`Dust.cs:97-101`) spends ZERO draws; on-screen the same tick spends
    /// the default block's six per body. c17552: the 462 dust-229 bodies are
    /// live pool slots.
    #[test]
    fn c17549_dust_cull_is_zero_draws_and_on_screen_bodies_spawn() {
        let w = air();
        let mut off = shot(PHANTASMAL_BOLT);
        let mut cnt = Counter { n: 0 };
        let mut pool = DustPool::new();
        let off_ctx = SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: Vec2::new(100000.0, 100000.0),
            screen_size: Vec2::new(1280.0, 720.0),
            max_dust_to_draw: 6000,
        };
        step_dust(&mut off, &w, None, &mut cnt, &[], &[], &mut pool, &off_ctx);
        // Off-screen: the per-tick dust 229 and the 5 latch bodies are culled;
        // only the cue Next(2) and the Next(5, 10) count roll draw.
        assert_eq!(cnt.n, 2, "off-screen NewDust spends zero draws (Dust.cs:105-108)");
        assert!(!pool.slots().iter().any(|d| d.active), "culled: no bodies");
        let mut on = shot(PHANTASMAL_BOLT);
        let mut cnt2 = Counter { n: 0 };
        let on_ctx = SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(1280.0, 720.0),
            max_dust_to_draw: 6000,
        };
        step_dust(&mut on, &w, None, &mut cnt2, &[], &[], &mut pool, &on_ctx);
        assert_eq!(cnt2.n, 38, "6 per-tick dust, 1 cue, 1 count, 5x6 bodies");
        assert_eq!(
            pool.slots()
                .iter()
                .filter(|d| d.active && d.dust_type == 229)
                .count(),
            6,
            "the per-tick dust 229 + five latch bodies are spawned (c17552)"
        );
    }

    /// c17546: the Harpy-charm tail (`:58735-58759`) runs for a slice-B kind:
    /// a charmed shot with no LOS target spends the charm (`ai[2]` bit 1,
    /// `net_update`); an uncharmed one is left untouched.
    #[test]
    fn c17546_the_harpy_charm_tail_runs_for_slice_b_kinds() {
        let w = air();
        let mut pool = DustPool::new();
        let ctx = SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(1280.0, 720.0),
            max_dust_to_draw: 6000,
        };
        let mut rng = tr_core::unified_random::UnifiedRandom::new(0);
        let mut p = shot(VORTEX_DART);
        p.ai[2] = f32::from_bits(crate::projectile_harpy_charm::HARPY_CHARMED);
        step_dust(&mut p, &w, None, &mut rng, &[], &[], &mut pool, &ctx);
        assert!(
            crate::projectile_harpy_charm::bits(&p)
                & crate::projectile_harpy_charm::HARPY_CHARM_CONSUMED
                != 0,
            "no target -> the charm latches Consumed (Projectile.cs:58754-58759)"
        );
        assert!(p.net_update);
        let mut q = shot(VORTEX_DART);
        step_dust(&mut q, &w, None, &mut rng, &[], &[], &mut pool, &ctx);
        assert_eq!(q.ai[2], 0.0, "uncharmed: the tail is a no-op");
    }
}
