//! W4-d11 — the aiStyle 101-110 census slice (`Projectile.cs`'s `AI()`
//! if/else chain, `:33721-34677`). Census on this branch's base (a725acb0):
//! - **101** (`:33721-33777`, the 536 MedusaHeadRay + the 591
//!   MinecartMechLaser) — MISSING (no rows, no arm). Ported here.
//! - **102** (`:33778-34009`, the 539/573/574 tower orbs) — the 574-only
//!   `ai_nebula_eye` stand-in is replaced by the verbatim three-kind
//!   machine (the release volley, the dust-gate census, the frames).
//! - **103** (`:34010-34039`, the 540 mark) — already armed
//!   (`ai_stardust_mark`); the row's alpha + the spawn anchor are fixed
//!   to the C# in projectile.rs / data.rs (a separate commit).
//! - **104** (`:34040-34073`, the 565 BrainOfConfusion) — MISSING.
//! - **105** (`:34074-34077` -> `AI_105_SporeSac` `:40717-40867`, the
//!   567/568 spore traps) — MISSING.
//! - **106** (`:34078-34114`, the 569-571 spore gas) — MISSING.
//! - **107** (`:34115-34240`, the 575 NebulaSphere + the 596
//!   DesertDjinnCurse) — MISSING.
//! - **108** (`:34241-34592`, the 578/579/813 ritual markers) — the
//!   578/579 core is armed (`ai_vortex_ritual`); the 813 arm + the
//!   dust-gate census + the cues land in projectile.rs (a separate
//!   commit).
//! - **109** (`:34593-34632`, the 582 MechanicWrench) — MISSING.
//! - **110** (`:34633-34677`, the 584 NurseSyringeHeal) — MISSING.
//!
//! RNG contract (the `UpdateProjectiles` stream, `Main.cs:18055`):
//! every EXPLICIT `Main.rand` draw at the call sites stays, in the C#'s
//! order; the dust BODIES are skipped (no draw layer wired here) but the
//! `Dust.NewDust*` internal rolls stay on the stream via
//! `new_dust_direct_draws` (`Dust.cs:177-226`, the `projectile_ai_201_210`
//! helper). The `Lighting.AddLight`
//! calls feed the render light layer only — skipped (the misc precedent).
//!
//! Movement is the dispatch's `kill_step` (the `HandleMovement` default
//! arm's stand-in) run AFTER the AI, exactly as the C# runs
//! `HandleMovement` after `AI()` (`:17025`) — EXCEPT the 582 wrench,
//! whose aiStyle-109 `HandleMovement` arm (`:19531-19592`) bounces off
//! tiles instead of dying: that arm integrates its own movement (the
//! `ai_boomerang` precedent).
//!
//! CODE-ONLY MODE (W4-d11): the witness tests at the bottom are WRITTEN
//! NOT RUN (no compiler invoked on this branch); they were verified by
//! re-reading the cited C# blocks and hand arithmetic.

use glam::Vec2;
use tr_core::World;
use tr_core::loot::DropRng;

use crate::npc::Npc;
use crate::projectile::{Projectile, csign, proj_data};

/// The port's `Kill()` stand-in for the AI early-kill paths (the
/// `projectile_ai_darts::kill` convention — the death hooks run on the
/// pool's `!active` transition).
fn kill(p: &mut Projectile) {
    p.kill_time_left = p.time_left;
    p.active = false;
    p.time_left = 0;
}

/// `AI()`'s aiStyle-101 block (`Projectile.cs:33721-33777`) — the
/// owner-anchored rays: the 536 MedusaHeadRay hangs off its 535 head
/// (the `ProjectileKey` lookup), the 591 MinecartMechLaser rides the
/// owning player's per-tick position delta. Both fade in over 20 ticks
/// (`alpha = (int)Lerp(0, 255, localAI[0] / 20)`) and die at the cap.
///
/// `parent` is the pool-resolved 535 head centre (the 536 only — the
/// dispatch probes `key_parent(ai[0], 535)`; the 535 row is aiStyle 100,
/// another worker's claim, so the probe reads None until it lands and
/// the ray dies exactly as the C#'s failed `TryGetActive` does).
/// `player` is the local player (the 591's `Main.player[ai[0]]` /
/// `Main.player[owner]` reads fold to it — the single-player port).
///
/// Movement: the arm pins `Center = anchor - velocity`, then the
/// dispatch's `kill_step` adds the velocity back (the generic
/// `UpdatePosition` add, `:20466` — 101 is not on the skip list), so the
/// net position is the anchor. ZERO `Main.rand` draws by construction.
pub(crate) fn ai_medusa_ray(
    p: &mut Projectile,
    parent: Option<Vec2>,
    player: Option<&crate::player::Player>,
    local_owner: u8,
) {
    // `:33723-33725` — the 20-tick fade-in.
    let num782 = 20.0f32;
    p.local_ai[0] += 1.0;
    p.alpha = (255.0 * (p.local_ai[0] / num782)) as i32;
    // `:33726-33737` — the per-type anchor selector.
    let (expected_type, num783) = match p.kind {
        536 => (535u16, 0i32),
        591 => (0, 1),
        _ => (0, -1),
    };
    match num783 {
        1 => {
            // `:33740-33763` — the 591's player-index anchor.
            let num784 = p.ai[0] as i32;
            let pl = player.filter(|_| num784 == local_owner as i32);
            let valid = pl.is_some_and(|pl| !pl.dead);
            if p.local_ai[0] >= num782 || !valid {
                kill(p);
                return;
            }
            let pl = pl.unwrap();
            if p.kind == 591 {
                // `:33749-33757` — ride the owner's position delta, then
                // die when the flight opposes the player's travel.
                p.pos -= p.vel;
                p.pos += Vec2::new(pl.x - pl.old_x, pl.y - pl.old_y);
                p.rot = p.vel.y.atan2(p.vel.x) + std::f32::consts::FRAC_PI_2;
                if csign(p.vel.x) != csign(pl.vx) && pl.vx != 0.0 {
                    kill(p);
                    return;
                }
            } else {
                // `:33761` — the non-591 case-1 anchor (no rowed kind
                // reaches it today; kept verbatim).
                let (cx, cy) = pl.center();
                let c = Vec2::new(cx, cy) - p.vel;
                p.pos = c - Vec2::new(p.w * 0.5, p.h * 0.5);
            }
        }
        0 => {
            // `:33765-33773` — the 536's key-linked head anchor.
            let Some(center) = parent else {
                kill(p);
                return;
            };
            if p.local_ai[0] >= num782 {
                kill(p);
                return;
            }
            let c = center - p.vel;
            p.pos = c - Vec2::new(p.w * 0.5, p.h * 0.5);
        }
        _ => {}
    }
    // `:33776` — the shared rotation tail.
    p.rot = p.vel.y.atan2(p.vel.x) + std::f32::consts::FRAC_PI_2;
    let _ = expected_type;
}

/// `Entity.Center` for a slot (the free-fn shape — a closure would hold
/// an immutable borrow across the arm's mutations).
fn slot_center(p: &Projectile) -> Vec2 {
    Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5)
}

/// `AI()`'s aiStyle-102 block (`Projectile.cs:33778-34009`) — the three
/// tower orbs: the 539 StardustJellyfishSmall (the 407 host), the 573
/// NebulaBolt (the 424 host) and the 574 NebulaEye (the 420 host, the
/// 576 laser volley). The machine: the host drag, the sign-homing accel
/// under the 6-px clamp, the per-kind dust gates + frames, and the
/// release tick's jittered volley (the 574 fires a 576 laser instead of
/// turning itself).
///
/// `host` is the pool-resolved `ai[1]` NPC slot (the C# indexes
/// `Main.npc[(int)ai[1]]` directly — the dispatch passes `npcs.get(idx)`
/// plus its index; the port's towers spawn the orbs with the host index
/// in `ai[1]`, the `ai_tower_damage_bolt` convention). `target_player`
/// is the host's `target` player centre (the single-player port folds
/// every `Main.player[target]` to the local player).
///
/// RNG census (the hold/flight dust gate + per-type internals): every gate
/// and the `Dust.NewDust` internal draws stay — `new_dust_direct_draws`
/// (`Dust.cs:177-197`) in the draw-only [`ai_tower_orb`], or the real
/// bodies through `proj_trail_dust::trail_539_host/flight`,
/// `trail_573_host/flight`, `trail_574_host` in the dust-wired
/// [`ai_tower_orb_dust`] (A05 C0403: the pool then applies the C#
/// off-screen cull / pressure bands to the internals):
/// - 539 hold: `Next(12)` (`:33859`) + on the taken arm the six
///   `Dust.NewDust(Center, 8, 8, 180)` internals (`:33861`); release:
///   `Next(2)` (`:33975`) + the 180 internals (`:33977`) + `Next(50)`
///   scale (`:33979`) + `NextFloat` fadeIn (`:33983`) when taken, then
///   `Next(3)` (`:33985`) + the 176 internals (`:33987`) + `Next(50)`
///   (`:33989`) + `NextFloat` (`:33993`) when taken.
/// - 573 hold: `Next(2)` (`:33879`) + the type-242 internals (`:33881`,
///   7 draws: the six + the per-type `Next(-10,6)`, `Dust.cs:223`);
///   release: `Next(4)` (`:33998`) + type-242 internals (`:34000`).
/// - 574 hold: `Next(10)` (`:33891`) + type-242 internals (`:33893`).
/// - ALL kinds, the release tick: `Next(-50,51)` ×2 then
///   `Next(80,121)` ×2 (`:33937-33940`).
pub(crate) fn ai_tower_orb(
    p: &mut Projectile,
    world: &World,
    host: Option<(usize, &Npc)>,
    target_player: Option<(f32, f32)>,
    expert: bool,
    local_owner: u8,
    rng: &mut dyn DropRng,
) {
    ai_tower_orb_core(p, world, host, target_player, expert, local_owner, rng, None);
}

/// A05 C0403 — the dust-wired entry: the tick's live pool/ctx let the
/// 539/573/574 hold + flight trails spawn REAL dust bodies (types 180/176/
/// 242) through `proj_trail_dust::trail_*`, so the pool applies the C#
/// `Dust.NewDust` off-screen cull and pressure-band draws
/// (`Dust.cs:102-155`) instead of the unconditional `new_dust_direct_draws`
/// fallback. The `UpdateProjectiles` aiStyle-102 dispatch in `projectile.rs`
/// should call this passing `dust` / `dust_ctx` (cross-file call-site).
#[allow(clippy::too_many_arguments)]
pub(crate) fn ai_tower_orb_dust(
    p: &mut Projectile,
    world: &World,
    host: Option<(usize, &Npc)>,
    target_player: Option<(f32, f32)>,
    expert: bool,
    local_owner: u8,
    rng: &mut dyn DropRng,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
) {
    ai_tower_orb_core(
        p,
        world,
        host,
        target_player,
        expert,
        local_owner,
        rng,
        Some((dust, dust_ctx)),
    );
}

#[allow(clippy::too_many_arguments)]
fn ai_tower_orb_core(
    p: &mut Projectile,
    world: &World,
    host: Option<(usize, &Npc)>,
    target_player: Option<(f32, f32)>,
    expert: bool,
    local_owner: u8,
    rng: &mut dyn DropRng,
    mut dust: Option<(&mut tr_core::particles::DustPool, &tr_core::particles::SpawnCtx)>,
) {
    // `:33790-33821` — the per-kind parameter table.
    // (host type, release tick, accel x/y, speed, !flag49 drag+accel,
    // spawn kind, spawn damage, host-lock flag50)
    let (host_type, release, ax, ay, speed, drag, spawn_kind, spawn_dmg, host_lock) = match p.kind
    {
        539 => (407u16, 210.0f32, 0.15f32, 0.075f32, 16.0f32, true, 0u16, 0i32, false),
        573 => (424, 90.0, 0.0, 0.0, 20.0, false, 0, 0, false),
        574 => (420, 180.0, 0.15, 0.075, 8.0, true, 576, if expert { 50 } else { 65 }, true),
        _ => return,
    };
        // `:33822-33831` — the 574's host lock: die when the host is gone,
    // else pin timeLeft = 2.
    if host_lock {
        let ok = host.is_some_and(|(_, h)| h.kind.net_id() == host_type as i32 && h.hp > 0);
        if !ok {
            kill(p);
            return;
        }
        p.time_left = 2;
    }
    // `:33832-33856` — the counter, the host drag and the homing accel.
    p.ai[0] += 1.0;
    let mut flag51 = true;
    if p.ai[0] < release {
        let host_ok = host.is_some_and(|(_, h)| h.kind.net_id() == host_type as i32 && h.hp > 0);
        if host_ok {
            let (_, h) = host.unwrap();
            // `:33839-33842` — the drag rides `oldPos[1]` (the two-tick-old
            // ring slot; the `update_trails` mode 6 for 407/420, and 424 has
            // no trail so `oldPos[1]` stays zero and the drag is skipped,
            // exactly as the C# `oldPos[1] != Vector2.Zero` gate does).
            let op1 = h.old_pos[1];
            if drag && op1 != Vec2::ZERO {
                p.pos += Vec2::new(h.x - op1.x, h.y - op1.y);
            }
        } else {
            p.ai[0] = release;
            flag51 = false;
        }
        if flag51 && drag {
            let (_, h) = host.unwrap();
            let (hx, hy) = h.center();
            let c = slot_center(p);
            p.vel += Vec2::new(csign(hx - c.x), csign(hy - c.y)) * Vec2::new(ax, ay);
            let l = p.vel.length();
            if l > 6.0 {
                p.vel *= 6.0 / l;
            }
        }
        // `:33857-33910` — the per-kind hold-state dust + frames.
        match p.kind {
            539 => {
                if let Some((dust, ctx)) = dust.as_mut() {
                    crate::proj_trail_dust::trail_539_host(
                        slot_center(p),
                        rng,
                        &mut **dust,
                        &**ctx,
                        world,
                    );
                } else if rng.next_range(0, 12) == 0 {
                    // `:33861` — Dust.NewDust(Center, 8, 8, 180): the six
                    // internal draws (body skipped).
                    crate::projectile_ai_201_210::new_dust_direct_draws(rng, 180, 8, 8);
                }
                p.frame_counter += 1;
                if p.frame_counter >= 4 {
                    p.frame_counter = 0;
                    p.frame += 1;
                    if p.frame >= crate::projectile::proj_frames(p.kind) as i32 {
                        p.frame = 0;
                    }
                }
                p.rot = p.vel.x * 0.1;
            }
            573 => {
                if let Some((dust, ctx)) = dust.as_mut() {
                    let center = slot_center(p);
                    crate::proj_trail_dust::trail_573_host(
                        center,
                        p.vel,
                        rng,
                        &mut **dust,
                        &**ctx,
                        world,
                    );
                } else if rng.next_range(0, 2) == 0 {
                    // `:33881` — Dust.NewDust(Center, 8, 8, 242): six
                    // internals + the per-type Next(-10,6) (body skipped).
                    crate::projectile_ai_201_210::new_dust_direct_draws(rng, 242, 8, 8);
                }
                p.alpha = 255;
            }
            574 => {
                if let Some((dust, ctx)) = dust.as_mut() {
                    let center = slot_center(p);
                    crate::proj_trail_dust::trail_574_host(
                        center,
                        p.vel,
                        rng,
                        &mut **dust,
                        &**ctx,
                        world,
                    );
                } else if rng.next_range(0, 10) == 0 {
                    // `:33893` — Dust.NewDust(Center, 8, 8, 242): six
                    // internals + the per-type Next(-10,6) (body skipped).
                    crate::projectile_ai_201_210::new_dust_direct_draws(rng, 242, 8, 8);
                }
                if flag51 {
                    // `:33901-33907` — the aim lerp: the host's target
                    // player when the LOS holds, else the velocity.
                    let mut num795 = p.vel.y.atan2(p.vel.x);
                    if let (Some((px, py)), Some((_, h))) = (target_player, host) {
                        let c = slot_center(p);
                        if crate::projectile::can_hit_line(
                            world, c.x, c.y, 0.0, 0.0, px, py, 0.0, 0.0,
                        ) {
                            let d = Vec2::new(px, py) - c;
                            num795 = d.y.atan2(d.x);
                        }
                        let _ = h;
                    }
                    p.rot = crate::npc::angle_lerp(
                        p.rot,
                        num795 + std::f32::consts::FRAC_PI_2,
                        0.2,
                    );
                }
                p.frame = 1;
            }
            _ => {}
        }
    }
    // `:33912-33959` — the release tick: the jittered volley.
    if p.ai[0] == release {
        // `:33914-33935` — the target: the host's target player when the
        // host lives (flag48 false), else FindClosest (the single-player
        // fold: the local player either way).
        let target = target_player.unwrap_or((0.0, 0.0));
        let c = slot_center(p);
        let mut value8 = Vec2::new(target.0, target.1) - c;
        // `:33937-33940` — the four jitter draws, in order.
        value8.x += rng.next_range(-50, 51) as f32;
        value8.y += rng.next_range(-50, 51) as f32;
        value8.x *= rng.next_range(80, 121) as f32 * 0.01;
        value8.y *= rng.next_range(80, 121) as f32 * 0.01;
        let mut vector113 = crate::bow_launch::safe_normalize(value8, Vec2::ZERO);
        if vector113.is_nan() || vector113 == Vec2::ZERO {
            vector113 = Vec2::Y;
        }
        if spawn_kind == 0 {
            // `:33946-33949` — the 539/573 turn themselves into the shot.
            p.vel = vector113 * speed;
            p.net_update = true;
        } else {
            // `:33953-33957` (1.4.6.2) — the 574 fires the 576 laser (the LOS
            // gate; netMode != 1 is always true single-player) and resets.
            if crate::projectile::can_hit_line(
                world, c.x, c.y, 0.0, 0.0, target.0, target.1, 0.0, 0.0,
            ) {
                // `Projectile.cs:33955`'s `NewProjectile(Center.X, Center.Y,
                // ..., 576)` stores the TOP-LEFT (`:10943-10944`:
                // `position = Center - (width, height) * 0.5`); the 576 row
                // is 4x4 post-scale (`:6300-6301`, `:10727-10728`), so the
                // spawn sits at `Center - (2, 2)` (c1895).
                let (sw, sh) = proj_data(spawn_kind).map_or((4.0, 4.0), |d| (d.w, d.h));
                p.wants_dart_spawns.push((
                    spawn_kind,
                    c.x - sw * 0.5,
                    c.y - sh * 0.5,
                    vector113.x * speed,
                    vector113.y * speed,
                    spawn_dmg,
                    1.0,
                    0.0,
                    0.0,
                    0,
                    0.0,
                ));
            }
            p.ai[0] = 0.0;
        }
    }
    // `:33960-33963` — the pre-release early return.
    if p.ai[0] < release {
        return;
    }
    // `:33964` — the flight-state aim lerp.
    p.rot = crate::npc::angle_lerp(
        p.rot,
        p.vel.y.atan2(p.vel.x) + std::f32::consts::FRAC_PI_2,
        0.4,
    );
    // `:33965-34008` — the flight-state dust + frames.
    match p.kind {
        539 => {
            p.frame_counter += 1;
            if p.frame_counter >= 2 {
                p.frame_counter = 0;
                p.frame += 1;
                if p.frame >= crate::projectile::proj_frames(p.kind) as i32 {
                    p.frame = 0;
                }
            }
            if let Some((dust, ctx)) = dust.as_mut() {
                crate::proj_trail_dust::trail_539_flight(
                    p.pos,
                    p.w as i32,
                    p.h as i32,
                    rng,
                    &mut **dust,
                    &**ctx,
                    world,
                );
            } else {
                if rng.next_range(0, 2) == 0 {
                    // `:33977` — Dust.NewDust(base.position, width, height, 180)
                    crate::projectile_ai_201_210::new_dust_direct_draws(
                        rng,
                        180,
                        p.w as i32,
                        p.h as i32,
                    );
                    let _ = rng.next_range(0, 50); // `:33979` scale bump
                    let _ = rng.next_float(); // `:33983` fadeIn
                }
                if rng.next_range(0, 3) == 0 {
                    // `:33987` — Dust.NewDust(base.position, width, height, 176)
                    crate::projectile_ai_201_210::new_dust_direct_draws(
                        rng,
                        176,
                        p.w as i32,
                        p.h as i32,
                    );
                    let _ = rng.next_range(0, 50); // `:33989` scale bump
                    let _ = rng.next_float(); // `:33993` fadeIn
                }
            }
        }
        573 => {
            if let Some((dust, ctx)) = dust.as_mut() {
                crate::proj_trail_dust::trail_573_flight(
                    slot_center(p),
                    rng,
                    &mut **dust,
                    &**ctx,
                    world,
                );
            } else if rng.next_range(0, 4) == 0 {
                // `:34000` — Dust.NewDust(Center, 8, 8, 242) (body skipped).
                crate::projectile_ai_201_210::new_dust_direct_draws(rng, 242, 8, 8);
            }
            p.alpha = 0;
        }
        _ => {}
    }
    let _ = local_owner;
}

/// `AI()`'s aiStyle-104 block (`Projectile.cs:34040-34073`) — the 565
/// BrainOfConfusion's confusion burst: the grow/fade-in leg
/// (`scale *= 1.01`, `alpha -= 7`) until alpha crosses 0, then the
/// shrink/fade-out leg (`scale *= 0.995`, `alpha += 3`) to the 250 kill;
/// the 7-tick 4-frame cycle and the upward drift (`velocity.Y -= 0.03`,
/// `velocity.X *= 0.97`). ZERO `Main.rand` draws by construction.
///
/// Movement: 104 is not on `UpdatePosition`'s skip list (`:20456`), so
/// the dispatch's `kill_step` integrates the drifted velocity.
pub(crate) fn ai_brain_of_confusion(p: &mut Projectile) {
    // `:34042-34060` — the two legs.
    if p.ai[0] == 1.0 {
        p.scale *= 0.995;
        p.alpha += 3;
        if p.alpha >= 250 {
            kill(p);
            // The C# does NOT return here — the frame + drift tail
            // still runs on the kill tick (`:34061-34072`).
        }
    } else {
        p.scale *= 1.01;
        p.alpha -= 7;
        if p.alpha < 0 {
            p.alpha = 0;
            p.ai[0] = 1.0;
        }
    }
    // `:34061-34070` — the 7-tick frame cycle (4 rows, `Main.cs:8764`).
    p.frame_counter += 1;
    if p.frame_counter > 6 {
        p.frame_counter = 0;
        p.frame += 1;
        if p.frame > 3 {
            p.frame = 0;
        }
    }
    // `:34071-34072` — the drift.
    p.vel.y -= 0.03;
    p.vel.x *= 0.97;
}

/// `AI()`'s aiStyle-105 block (`Projectile.cs:34074-34077`) ->
/// `AI_105_SporeSac` (`:40717-40867`) — the 567/568 Spore Sac traps: the
/// breathing scale (the ±90-tick `localAI[0]` flip, ±0.003/tick), the
/// `IndexForVisuals % 6` drift-direction table, the 240-tick drift cycle
/// (`localAI[1]`: -180..60, the sign flips at -60), the 5400-tick age
/// with the owner-distance penalty ladder (the unequipped-sac +100),
/// and the 340-Manhattan nearest-chaseable homing (the 4/41 blend) or
/// the 0.98 drag above 0.2 speed.
///
/// `index_for_visuals` is the slot index (the C# `key.Index`,
/// `Projectile.cs:552` — the port's slots ARE the identity). `owner` is
/// the owner player's centre; `spore_sac` the equipped flag
/// (`Player.cs:1974`). The `Lighting.AddLight` (`:40721`) feeds the
/// render light layer only — skipped. ZERO `Main.rand` draws.
pub(crate) fn ai_spore_sac(
    p: &mut Projectile,
    npcs: &[Npc],
    owner: Option<(f32, f32)>,
    spore_sac: bool,
    index_for_visuals: usize,
    local_owner: u8,
) {
    let center = slot_center(p);
    // `:40722` — the sac-trap flag (both rowed kinds are traps).
    let flag = p.kind == 567 || p.kind == 568;
    // `:40723-40736` — the breathing scale.
    p.local_ai[0] += 1.0;
    if p.local_ai[0] >= 90.0 {
        p.local_ai[0] *= -1.0;
    }
    if p.local_ai[0] >= 0.0 {
        p.scale += 0.003;
    } else {
        p.scale -= 0.003;
    }
    // `:40736` — the slow spin.
    p.rot += 0.0025 * p.scale;
    // `:40737-40759` — the drift-direction table.
    let mut num2 = 1.0f32;
    let mut num3 = 1.0f32;
    match index_for_visuals % 6 {
        0 => num3 *= -1.0,
        1 => num2 *= -1.0,
        2 => {
            num3 *= -1.0;
            num2 *= -1.0;
        }
        3 => num3 = 0.0,
        4 => num2 = 0.0,
        _ => {}
    }
    // `:40760-40774` — the 240-tick drift cycle.
    p.local_ai[1] += 1.0;
    if p.local_ai[1] > 60.0 {
        p.local_ai[1] = -180.0;
    }
    if p.local_ai[1] >= -60.0 {
        p.vel.x += 0.002 * num3;
        p.vel.y += 0.002 * num2;
    } else {
        p.vel.x -= 0.002 * num3;
        p.vel.y -= 0.002 * num2;
    }
    // `:40775-40837` — the age + the fade legs.
    p.ai[0] += 1.0;
    if p.ai[0] > 5400.0 {
        p.damage = 0;
        p.ai[1] = 1.0;
        if p.alpha < 255 {
            p.alpha += 5;
            if p.alpha > 255 {
                p.alpha = 255;
            }
        } else if p.owner == local_owner {
            // `:40788-40791` — the C# kills but does NOT return: the
            // chase-scan below still runs on this (now inactive) tick.
            kill(p);
        }
    } else {
        // `:40794-40828` — the owner-distance penalty ladder.
        let (ox, oy) = owner.unwrap_or((center.x, center.y));
        let mut num4 = (center - Vec2::new(ox, oy)).length() / 100.0;
        if num4 > 4.0 {
            num4 *= 1.1;
        }
        if num4 > 5.0 {
            num4 *= 1.2;
        }
        if num4 > 6.0 {
            num4 *= 1.3;
        }
        if num4 > 7.0 {
            num4 *= 1.4;
        }
        if num4 > 8.0 {
            num4 *= 1.5;
        }
        if num4 > 9.0 {
            num4 *= 1.6;
        }
        if num4 > 10.0 {
            num4 *= 1.7;
        }
        if flag && !spore_sac {
            num4 += 100.0;
        }
        p.ai[0] += num4;
        // `:40829-40836` — the fade-in to 50.
        if p.alpha > 50 {
            p.alpha -= 10;
            if p.alpha < 50 {
                p.alpha = 50;
            }
        }
    }
    // `:40838-40866` — the nearest-chaseable homing (the Manhattan 340
    // scan, the `CanBeChasedBy` gate) or the drag.
    let mut flag2 = false;
    let mut vector = Vec2::ZERO;
    let mut num5 = 340.0f32;
    for n in npcs {
        if !crate::projectile::chaseable(n) {
            continue;
        }
        let (nw, nh) = n.size();
        let num6 = n.x + (nw as i32 / 2) as f32;
        let num7 = n.y + (nh as i32 / 2) as f32;
        let num8 = (p.pos.x + (p.w as i32 / 2) as f32 - num6).abs()
            + (p.pos.y + (p.h as i32 / 2) as f32 - num7).abs();
        if num8 < num5 {
            num5 = num8;
            vector = crate::projectile::npc_center(n);
            flag2 = true;
        }
    }
    if flag2 {
        let mut vector2 = vector - center;
        vector2 = crate::bow_launch::safe_normalize(vector2, Vec2::ZERO);
        vector2 *= 4.0;
        p.vel = (p.vel * 40.0 + vector2) / 41.0;
    } else if p.vel.length() > 0.2 {
        p.vel *= 0.98;
    }
}

/// `AI()`'s aiStyle-106 block (`Projectile.cs:34078-34114`) — the
/// 569-571 SporeGas clouds (the Spore Sac's released gas): the
/// velocity-driven spin (`rot += vel.X * 0.02`, then ±|vel.Y| * 0.02 by
/// the X sign), the 0.98 drag, and the 60-tick age gate — before it the
/// alpha fades down to 80 (-30/tick), after it up to 255 (+5/tick) then
/// the owner-gated kill. ZERO `Main.rand` draws by construction.
///
/// Movement: 106 is not on `UpdatePosition`'s skip list (`:20456`), so
/// the dispatch's `kill_step` integrates the dragged velocity.
pub(crate) fn ai_spore_gas(p: &mut Projectile, local_owner: u8) {
    // `:34080-34088` — the spin.
    p.rot += p.vel.x * 0.02;
    if p.vel.x < 0.0 {
        p.rot -= p.vel.y.abs() * 0.02;
    } else {
        p.rot += p.vel.y.abs() * 0.02;
    }
    // `:34089` — the drag.
    p.vel *= 0.98;
    // `:34090-34113` — the age gate + the alpha legs.
    p.ai[0] += 1.0;
    if p.ai[0] >= 60.0 {
        if p.alpha < 255 {
            p.alpha += 5;
            if p.alpha > 255 {
                p.alpha = 255;
            }
        } else if p.owner == local_owner {
            kill(p);
        }
    } else if p.alpha > 80 {
        p.alpha -= 30;
        if p.alpha < 80 {
            p.alpha = 80;
        }
    }
}

/// `AI()`'s aiStyle-107 block (`Projectile.cs:34115-34240`) — the 575
/// NebulaSphere (the nebula pillar's seeking sphere) and the 596
/// DesertDjinnCurse (the djinn's curse flame): the player-index homing
/// (`ai[0]` = the target player; the (v*(num-1) + dir*accel)/num blend
/// past the 40-px radius), the orphan cap (timeLeft 30 + ai[0] = -1 +
/// netUpdate), and the per-kind visual legs.
///
/// RNG census (the dust bodies are WIRED — B2 review P2):
/// - 596: three `Next(3)` gates per tick (`:34181` — the C# RETURNS on
///   the first non-zero, so the later gates do not roll), each taken gate
///   emitting its six `Dust.NewDust` internals (`:34185`); at timeLeft < 4
///   ten `SelectRandom(27, 6)` picks = ten `Next(2)` (`:34206`,
///   `Utils.cs:2620`) PLUS each picked dust's six internals
///   (`:34206-34212`) — 3 + 3×6 + 10×(1+6) = **91** on the flash tick
///   when every pick is type 27. A type-6 pick adds the per-type
///   `Next(-10, 6)` (`Dust.cs:214-218`, `particles.rs:617-625`), so the
///   flash tick costs **91..101** on the live stream (the port's witnesses
///   use a min-stream → all-27 → 91).
/// - 575: ZERO draws (the AddLight feeds the render layer only).
///
/// This is the ONE aiStyle-107 machine: [`Projectile::ai_djinn_curse`]
/// and `projectile_ai_djinn::curse_ai` both delegate here (B2 review P2 —
/// the duplicated bodies are gone).
///
/// `player` is the local player CENTRE (the single-player fold of
/// `Main.player[ai[0]]`); `target_active` gates the homing leg;
/// `dust`/`dust_ctx` are the tick's live pool (the 596 ring + flash).
pub(crate) fn ai_nebula_sphere(
    p: &mut Projectile,
    world: &World,
    player: Option<(f32, f32)>,
    target_active: bool,
    expert: bool,
    rng: &mut dyn DropRng,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
) {
    // `:34117-34119` — the homing parameters.
    let mut num801 = 10.0f32;
    let mut num802 = 5.0f32;
    let num803 = 40.0f32;
    // `:34215` — `base.Center` captured before the type branch; the 596
    // flash's `pos = center - 30` keeps the value invariant.
    let center = slot_center(p);
        match p.kind {
        575 => {
            // `:34120-34143` — the sphere's fade + frame + light.
            if p.time_left > 30 && p.alpha > 0 {
                p.alpha -= 25;
            }
            if p.time_left > 30
                && p.alpha < 128
                && crate::projectile::solid_collision(world, p.pos, p.w, p.h)
            {
                p.alpha = 128;
            }
            if p.alpha < 0 {
                p.alpha = 0;
            }
            p.frame_counter += 1;
            if p.frame_counter > 4 {
                p.frame_counter = 0;
                p.frame += 1;
                if p.frame >= 4 {
                    p.frame = 0;
                }
            }
            // `:34142` — Lighting.AddLight(0.5, 0.1, 0.3): render-only.
        }
        596 => {
            // `:34144-34214` — the curse flame.
            num801 = 10.0;
            num802 = 7.5;
            if p.time_left > 30 && p.alpha > 0 {
                p.alpha -= 25;
            }
            if p.time_left > 30
                && p.alpha < 128
                && crate::projectile::solid_collision(world, p.pos, p.w, p.h)
            {
                p.alpha = 128;
            }
            if p.alpha < 0 {
                p.alpha = 0;
            }
            p.frame_counter += 1;
            if p.frame_counter > 4 {
                p.frame_counter = 0;
                p.frame += 1;
                if p.frame >= 4 {
                    p.frame = 0;
                }
            }
            // `:34168-34176` — the dust scale ladder (the dust bodies
            // skip; the scale feeds only them).
            p.ai[1] += 1.0;
            // `:34178` — num840 = ai[1]/180 * 2pi: dust-only, skipped.
            // `:34179-34192` — the three dust gates; the C# RETURNS from
            // the whole AI on the first non-zero roll (the homing tail
            // below does not run that tick). Each taken gate emits its
            // type-27 ring body (`trail_596` carries the six internals).
            if !crate::proj_trail_dust::trail_596(
                center,
                p.ai[1],
                p.time_left,
                rng,
                dust,
                dust_ctx,
                world,
            ) {
                return; // `:34183` — the C# returns from the whole AI().
            }
            // `:34193-34213` — the final flash: the box grows to 60x60
            // around the centre, the damage re-arms (30 / expert 22), and
            // each of the ten iterations draws SelectRandom(27,6) THEN its
            // `Dust.NewDust` six internals (`:34204-34212`) — 70 draws.
            if p.time_left < 4 {
                let num807 = if expert { 22 } else { 30 };
                p.w = 60.0;
                p.h = 60.0;
                p.pos = center - Vec2::new(p.w * 0.5, p.h * 0.5);
                p.damage = num807;
                let mut d = crate::projectile_dust::ProjDust {
                    pool: &mut *dust,
                    ctx: dust_ctx,
                    rng: &mut *rng,
                };
                for _ in 0..10 {
                    let pick = d.rng.next_range(0, 2); // SelectRandom(27, 6)
                    let ty = if pick == 0 { 27 } else { 6 };
                    let idx = d.new_dust(
                        world,
                        p.pos,
                        p.w as i32,
                        p.h as i32,
                        ty,
                        0.0,
                        -2.0,
                        0,
                        tr_core::particles::Color::default(),
                        1.0,
                    );
                    let dd = d.pool.slot_mut(idx);
                    dd.no_gravity = true;
                    if dd.position != center {
                        dd.velocity = crate::bow_launch::safe_normalize(dd.position - center, Vec2::ZERO) * 3.0;
                    }
                }
            }
        }
        _ => {}
    }
    // `:34215-34239` — the player-index homing / the orphan cap. The
    // single-player port has one player (index 0): the C# valid-index
    // `Main.player[(int)ai[0]]` arm folds to `ai[0] == 0`.
    let num809 = p.ai[0] as i32;
    if num809 == 0 && target_active {
        if let Some((px, py)) = player {
            let c = slot_center(p);
            let target = Vec2::new(px, py);
            if (c - target).length() > num803 {
                let mut vector114 = crate::bow_launch::safe_normalize(target - c, Vec2::ZERO);
                if vector114.is_nan() || vector114 == Vec2::ZERO {
                    vector114 = Vec2::Y;
                }
                p.vel = (p.vel * (num801 - 1.0) + vector114 * num802) / num801;
            }
        }
    } else {
        if p.time_left > 30 {
            p.time_left = 30;
        }
        if p.ai[0] != -1.0 {
            p.ai[0] = -1.0;
            p.net_update = true;
        }
    }
}

/// `AI()`'s aiStyle-109 block (`Projectile.cs:34593-34632`) — the 582
/// MechanicWrench: the first-tick speed latch (`localAI[1] =
/// velocity.Length()`), the 30-tick outbound wait (`ai[0] == 0`,
/// `localAI[0]++`), then the return leg (`ai[0] == 1`): the Mechanic
/// (124) host validity (die when gone), the `tileCollide = false` drop,
/// the kill inside the latch radius, and the 0.04 lerp toward the host
/// at the latched speed; the shared `rotation += pi/10` spin.
///
/// `host` is the pool-resolved `ai[1]` NPC slot (the C#
/// `Main.npc[(int)ai[1]]`). W4-d11 DOC-SWEEP: the
/// `lazyNPCOwnedProjectileSearchArray` write (`:34617`) rides the
/// `wants_owned_latch` intent (the pool cannot borrow the array from a
/// slot arm) — the dispatch writes `[ai[1]] = who_am_i` after the call
/// when the return leg ran (`ai[0] == 1` and the slot still active, the
/// C# write's position between the host gate and the catch kill).
/// RNG: the outbound wait / homing / latch draws nothing; the blocked-move
/// arm draws, through the dust-wired [`ai_mechanic_wrench_dust`] entry, the
/// cut prologue's unconditional `Next(3)` (`:17964`) plus `HitTiles`' dust
/// (`:19568`). The draw-only [`ai_mechanic_wrench`] wrapper keeps the old
/// signature for callers without a tick stream (no prologue/HitTiles).
///
/// Movement: the 582 rides `HandleMovement`'s aiStyle-109 arm
/// (`:19531-19592`) — the tile bounce (reverse BOTH axes + `ai[0] = 1` +
/// netUpdate + the Dig thud), NOT the generic kill. This fn integrates
/// its own movement (the `ai_boomerang` precedent); the dispatch must
/// NOT call `kill_step` for it.
pub(crate) fn ai_mechanic_wrench(
    p: &mut Projectile,
    world: &mut World,
    host: Option<&Npc>,
) {
    ai_mechanic_wrench_core(p, world, host, None);
}

/// A05 C0404 — the stream/dust-wired entry. When the blocked-move `flag`
/// fires, `HandleMovement` runs the shared cut prologue (`:17926-18001`: the
/// 484 walk, the unconditional `Next(3)`, the CrackedBricks walk on a 0
/// roll) and the aiStyle-109 `Collision.HitTiles(position, velocity, width,
/// height)` dust (`:19568`) BEFORE the `:19583-19591` bounce/latch/sound.
/// The `UpdateProjectiles` aiStyle-109 dispatch in `projectile.rs` should
/// call this passing the tick's `local_owner`/`rng`/`dust`/`dust_ctx`
/// (cross-file call-site).
#[allow(clippy::too_many_arguments)]
pub(crate) fn ai_mechanic_wrench_dust(
    p: &mut Projectile,
    world: &mut World,
    host: Option<&Npc>,
    local_owner: u8,
    rng: &mut dyn DropRng,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
) {
    let mut gen_rng = world.frame_rng.clone();
    ai_mechanic_wrench_core(
        p,
        world,
        host,
        Some((local_owner, rng, &mut gen_rng, dust, dust_ctx)),
    );
    world.frame_rng = gen_rng;
}

type WrenchMove<'a> = (
    u8,
    &'a mut dyn DropRng,
    &'a mut tr_core::UnifiedRandom,
    &'a mut tr_core::particles::DustPool,
    &'a tr_core::particles::SpawnCtx,
);

fn ai_mechanic_wrench_core(
    p: &mut Projectile,
    world: &mut World,
    host: Option<&Npc>,
    mut extra: Option<WrenchMove<'_>>,
) {
    // `:34595-34598` — the speed latch.
    if p.local_ai[1] == 0.0 {
        p.local_ai[1] = p.vel.length();
    }
    // `:34599-34630` — the two legs.
    if p.ai[0] == 0.0 {
        p.local_ai[0] += 1.0;
        if p.local_ai[0] > 30.0 {
            p.ai[0] = 1.0;
            p.local_ai[0] = 0.0;
            // `:34606`'s return: the spin does NOT run this tick.
            wrench_movement(p, world, extra.as_mut());
            return;
        }
    } else if p.ai[0] == 1.0 {
        // `:34612-34616` — the host validity (type 124, the Mechanic).
        let ok = host.is_some_and(|h| h.kind.net_id() == 124 && h.hp > 0);
        if !ok {
            // `:34614`'s `Kill(); return;` — the C# still runs
            // `HandleMovement` after `AI()` (`:17025`), so integrate the
            // movement this tick too.
            kill(p);
            wrench_movement(p, world, extra.as_mut());
            return;
        }
        let h = host.unwrap();
        // `:34617` — the lazyNPCOwnedProjectileSearchArray write: the
        // dispatch applies it after this call (the `wants_owned_latch`
        // seam — the C# writes `[ai[1]] = whoAmI` HERE, between the host
        // gate and the catch kill; the port's post-call gate
        // `active && ai[0] == 1` reproduces it exactly: every path that
        // passes this line either kills (inactive) or keeps ai[0] == 1).
        let zero3 = crate::projectile::npc_center(h);
        p.tile_collide = false;
        let num820 = p.local_ai[1];
        let center = slot_center(p);
        let mut value9 = zero3 - center;
        if value9.length() < num820 {
            // `:34624`'s `Kill(); return;` — `HandleMovement` still runs
            // after `AI()` (`:17025`), so integrate the movement too.
            kill(p);
            wrench_movement(p, world, extra.as_mut());
            return;
        }
        value9 = crate::bow_launch::safe_normalize(value9, Vec2::ZERO);
        value9 *= num820;
        p.vel = Vec2::lerp(p.vel, value9, 0.04);
    }
    // `:34631` — the shared spin.
    p.rot += std::f32::consts::PI / 10.0;
    wrench_movement(p, world, extra.as_mut());
}

/// `HandleMovement`'s aiStyle-109 arm (`Projectile.cs:19531-19592`) for
/// the 582: the tile probe reverses BOTH axes from `lastVelocity` and
/// arms the return (`ai[0] = 1`, `:19583-19588`), plays the Dig thud
/// (`PlaySound(0, …)`, `:19591`) and sets netUpdate; the post-bounce
/// velocity integrates (`UpdatePosition`, `:20466`). The blocked-move box
/// uses the C# `GetCollisionParams` 582 probe (`:20017-20021`): a centred
/// 8x8 rect at `pos + (6, 6)` (`Center - (8, 8) * 0.5`, `:17602-17603`),
/// NOT the 20x20 row box.
/// No world-bound term: `HandleMovement`'s `:17916` bounds flag is
/// `aiStyle == 3` only — the out-of-world guard (`:16718`) despawns the
/// 582 instead of bouncing it.
fn wrench_movement(
    p: &mut Projectile,
    world: &mut World,
    cut: Option<&mut WrenchMove<'_>>,
) {
    if p.tile_collide {
        let last = p.vel;
        let (cw, ch, ox, oy) = p.collision_params();
        let cx0 = p.pos.x + ox;
        let cy0 = p.pos.y + oy;
        let hit_x = crate::player::collides_rect(world, cx0 + last.x, cy0, cw, ch);
        let hit_y = crate::player::collides_rect(world, cx0, cy0 + last.y, cw, ch);
        if hit_x || hit_y {
            // A05 C0404 — `:17865` `TileCollision` clips the velocity before
            // the blocked arm; the cut prologue (`:17926-18001`) and
            // `HitTiles` (`:19568`) read that clipped velocity.
            let tc = crate::collision::tile_collision(
                world,
                [cx0, cy0],
                [last.x, last.y],
                cw,
                ch,
                true,
                true,
            );
            p.vel = Vec2::new(tc.vel[0], tc.vel[1]);
            if let Some((local_owner, rng, gen_rng, dust, dust_ctx)) = cut {
                // `:17926-18001` — the 484 walk, the unconditional `Next(3)`
                // (short-circuit head) and the CrackedBricks walk on a 0 roll.
                crate::projectile_ai_91_100::blocked_move_cut_prologue(
                    p,
                    world,
                    *local_owner,
                    &mut **rng,
                );
                // `:19568` — the aiStyle-109 group's `Collision.HitTiles
                // (position, velocity, width, height)`.
                crate::projectile_ai_boulder::hit_tiles_dust(
                    world,
                    p.pos,
                    p.vel,
                    p.w as i32,
                    p.h as i32,
                    &mut **rng,
                    &mut **gen_rng,
                    &mut **dust,
                    &**dust_ctx,
                );
            }
            // `:19583-19588` — reverse both axes, arm the return.
            p.vel = -last;
            p.ai[0] = 1.0;
            p.net_update = true;
            // `:19591` — the Dig thud (the int-id 0 cue).
            if p.wants_sound.is_none() {
                p.wants_sound = Some((0, 0, p.pos.x, p.pos.y, 0.0, 1.0));
            }
        }
    }
    p.pos += p.vel;
}

/// `AI()`'s aiStyle-110 block (`Projectile.cs:34633-34677`) — the 584
/// NurseSyringeHeal: the first-tick speed latch, the raw-`townNPC` host
/// (`ai[0]` index) seek — die when the host is gone or not town, kill +
/// heal on the latch-radius catch or the int-`Hitbox` overlap (the heal is
/// `min(lifeMax - life, 20)`, positive only), else the 0.04 lerp toward
/// the host at the latched speed with the Y floor (`value.Y =
/// max(value.Y, vel.Y)` then `++`) and the `vel.X * 0.05` spin.
///
/// `host` is the pool-resolved `ai[0]` NPC slot (the C#
/// `Main.npc[(int)ai[0]]`). The catch's `HealEffect` (`Projectile.cs:34657`
/// -> `NPC.HealEffect(int)`, `NPC.cs:78386-78401`) builds
/// `new Rectangle((int)position.X, (int)position.Y, width, height)`
/// (`NPC.cs:78388`) and calls `CombatText.NewText(r, HealLife, amount)`
/// (`NPC.cs:78399`) INLINE, whose two placement `Main.rand` draws
/// (`CombatText.cs:88-89`) run in this slot's turn. The port rolls those
/// two jitter draws right here on `rng` (a07-060) and the
/// `wants_heal_text` intent carries the int-truncated hitbox rect (a07-061)
/// + the pre-rolled jitter; the world-sim drain spawns the text DRAW-FREE.
///
/// A04-0147 — `Kill()` on the host gate (`:34675`) and on the catch
/// (`:34647`) runs `Kill_Inner`'s type-584 ten-dust-4 burst
/// (`:77917-77924`) synchronously, i.e. BEFORE the catch's `HealEffect`
/// jitters. `emit_nurse_death_dust` emits it inline on `dust`/`rng` and
/// sets `kill_dust_emitted`, so the death hook does not queue/drain the
/// deferred 584 death-dust arm a second time.
///
/// Movement: 584 keeps `tileCollide = true` and is not on `UpdatePosition`'s
/// skip list (`:20456` in 1.4.6.2); the dispatch's `syringe_move` mirrors
/// `HandleMovement`'s type-584 arm (`:18140-18163` — a -0.75x bounce that
/// spends `penetrate` instead of `Kill()`).
pub(crate) fn ai_nurse_syringe(
    p: &mut Projectile,
    host: Option<&mut Npc>,
    rng: &mut dyn DropRng,
    world: &World,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
) {
    // `:34635-34638` — the speed latch.
    if p.local_ai[1] == 0.0 {
        p.local_ai[1] = p.vel.length();
    }
    // `:34640` — the host gate reads the raw `NPC.townNPC` field:
    // `is_town_npc_flag` is `is_town_npc_like` MINUS the Skeleton
    // Merchant (453), which the C# kills the syringe on.
    let Some(h) = host.filter(|h| h.hp > 0 && h.kind.is_town_npc_flag()) else {
        // A04-0147 / `:34675` — `Kill()` emits the 584 dust burst inline.
        kill(p);
        emit_nurse_death_dust(p, rng, world, dust, dust_ctx);
        return;
    };
    let zero4 = crate::projectile::npc_center(h);
    let num821 = p.local_ai[1];
    let center = slot_center(p);
    let mut value10 = zero4 - center;
    // `:34645-34658` — the catch: the latch radius OR the hitbox overlap.
    // The C# compares `Entity.Hitbox` (`Rectangle((int)position.X, …)`,
    // `Entity.cs:171-176`), so both boxes are truncated to int pixels.
    let (hw, hh) = h.size();
    let px = p.pos.x as i32;
    let py = p.pos.y as i32;
    let hx = h.x as i32;
    let hy = h.y as i32;
    let overlap =
        hx < px + p.w as i32 && px < hx + hw as i32 && hy < py + p.h as i32 && py < hy + hh as i32;
    if value10.length() < num821 || overlap {
        // A04-0147 / `:34647` -> `Kill_Inner` `:77917-77924`: `Kill()`'s
        // ten-dust-4 burst (60 draws) runs BEFORE `HealEffect`'s two
        // placement jitters at `:34657`.
        kill(p);
        emit_nurse_death_dust(p, rng, world, dust, dust_ctx);
        let mut num822 = h.max_hp - h.hp;
        if num822 > 20 {
            num822 = 20;
        }
        if num822 > 0 {
            h.hp += num822;
            // `Projectile.cs:34657`'s `HealEffect(num822)` -> `NPC.HealEffect(int)`
            // (`NPC.cs:78386-78401`): the rect is
            // `new Rectangle((int)position.X, (int)position.Y, width, height)`
            // (`NPC.cs:78388`) — the float NPC `position` is truncated to int
            // pixels before the HealLife text placement (a07-061).
            // `CombatText.NewText(r, HealLife, num822)` (`NPC.cs:78399`)
            // (`CombatText.cs:88-89`) draws the two placement jitters INLINE
            // on the `UpdateProjectiles` stream at their C# position (a07-060);
            // the drain spawn stays draw-free.
            let jx = rng.next_range(-((hw * 0.5) as i32), (hw * 0.5) as i32 + 1);
            let jy = rng.next_range(-((hh * 0.5) as i32), (hh * 0.5) as i32 + 1);
            p.wants_heal_text = Some(((h.x as i32) as f32, (h.y as i32) as f32, hw, hh, num822, jx, jy));
        }
    } else {
        // `:34662-34670` — the seek: normalize to the latched speed, the
        // Y floor + the ++, the 0.04 lerp, the spin.
        value10 = crate::bow_launch::safe_normalize(value10, Vec2::ZERO);
        value10 *= num821;
        if value10.y < p.vel.y {
            value10.y = p.vel.y;
        }
        value10.y += 1.0;
        p.vel = Vec2::lerp(p.vel, value10, 0.04);
        p.rot += p.vel.x * 0.05;
    }
}

/// A04-0147 — `Kill_Inner`'s type-584 arm (`Projectile.cs:77917-77924`):
/// ten dust-4, alpha 100, scale 0.8, colour (250, 20, 120, 240); each
/// `new_dust` spends the six `Dust.cs:177-197` internals on `rng`. Emitted
/// inline at the AI's `Kill()` call so it precedes the catch's `HealEffect`
/// placement jitters (`CombatText.cs:88-89`); `kill_dust_emitted` keeps the
/// death hook's deferred snapshot lane off the slot (no second drain).
fn emit_nurse_death_dust(
    p: &mut Projectile,
    rng: &mut dyn DropRng,
    world: &World,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
) {
    p.kill_dust_emitted = true;
    let mut d = crate::projectile_dust::ProjDust { pool: dust, ctx: dust_ctx, rng: &mut *rng };
    for _ in 0..10 {
        d.new_dust(
            world,
            p.pos,
            p.w as i32,
            p.h as i32,
            4,
            0.0,
            0.0,
            100,
            tr_core::particles::Color::new(250, 20, 120, 240),
            0.8,
        );
    }
}

// ---------------------------------------------------------------------------
// Witnesses (W4-d11 code-only round — WRITTEN NOT RUN).

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projectile::ProjectilePool;

    /// A slot carrying its `SetDefaults` row slice (the
    /// `projectile_ai_misc` fixture shape).
    fn proj(kind: u16) -> Projectile {
        let d = proj_data(kind).expect("the rowed kind");
        let mut p = Projectile::default();
        p.active = true;
        p.kind = kind;
        p.owner = 0;
        p.pos = Vec2::new(100.0 * 16.0, 50.0 * 16.0);
        p.w = d.w;
        p.h = d.h;
        p.tile_collide = d.tile_collide;
        p.alpha = d.alpha;
        p.scale = d.scale;
        p.time_left = d.time_left;
        p.penetrate = d.penetrate;
        p.max_penetrate = d.penetrate;
        p.extra_updates = d.extra_updates;
        p
    }

    fn world() -> World {
        World::new("t".into(), 300, 200)
    }

    /// The two rows keep their census styles + boxes (`Projectile.cs`
    /// 1.4.6.2 `:6147-6159` the 536, `:6438-6449` the 591).
    #[test]
    fn w4_d11_101_the_rows_carry_their_styles() {
        let d = proj_data(536).expect("the 536 row");
        assert_eq!(d.ai_style, 101);
        assert_eq!((d.w, d.h), (10.0, 10.0), ":6149-6150");
        assert!(!d.tile_collide, ":6154");
        let d = proj_data(591).expect("the 591 row");
        assert_eq!(d.ai_style, 101);
        assert_eq!((d.w, d.h), (8.0, 8.0), ":6440-6441");
        assert!(!d.tile_collide, ":6445");
    }

    /// `:33723-33725` — the alpha ramp is `(int)(255 * t / 20)`: tick 1
    /// reads 12, tick 10 reads 127, tick 20 reads 255 (then the cap kill).
    #[test]
    fn w4_d11_101_the_alpha_ramp_truncates_the_lerp() {
        let mut p = proj(536);
        p.vel = Vec2::new(4.0, 0.0);
        ai_medusa_ray(&mut p, Some(Vec2::new(800.0, 400.0)), None, 0);
        assert_eq!(p.alpha, 12, "tick 1: 255/20 = 12.75 -> 12");
        for _ in 0..9 {
            ai_medusa_ray(&mut p, Some(Vec2::new(800.0, 400.0)), None, 0);
        }
        assert_eq!(p.alpha, 127, "tick 10: 127.5 -> 127");
        assert!(p.active);
    }

    /// `:33767-33770` — the 536 dies when the key probe finds no live
    /// 535 head (the failed `TryGetActive`), and at the 20-tick cap.
    #[test]
    fn w4_d11_101_the_ray_dies_without_its_head() {
        let mut p = proj(536);
        ai_medusa_ray(&mut p, None, None, 0);
        assert!(!p.active, "no head -> Kill");
        let mut p = proj(536);
        for _ in 0..19 {
            ai_medusa_ray(&mut p, Some(Vec2::new(800.0, 400.0)), None, 0);
        }
        assert!(p.active, "tick 19 still flies");
        ai_medusa_ray(&mut p, Some(Vec2::new(800.0, 400.0)), None, 0);
        assert!(!p.active, "tick 20: localAI[0] >= 20 -> Kill");
    }

    /// `:33772` — the 536 pins `Center = head.Center - velocity`; the
    /// dispatch's `kill_step` adds the velocity back, so the net centre
    /// is the head's.
    #[test]
    fn w4_d11_101_the_ray_pins_to_the_head_minus_velocity() {
        let mut p = proj(536);
        p.vel = Vec2::new(4.0, -2.0);
        let head = Vec2::new(800.0, 400.0);
        ai_medusa_ray(&mut p, Some(head), None, 0);
        let want = head - p.vel - Vec2::new(p.w * 0.5, p.h * 0.5);
        assert_eq!(p.pos, want, "Center = head - velocity");
        // The rotation tail: velocity.ToRotation() + pi/2.
        let want_rot = (-2.0f32).atan2(4.0) + std::f32::consts::FRAC_PI_2;
        assert!((p.rot - want_rot).abs() < 1e-5);
    }

    /// `:33749-33757` — the 591 rides the owner's position delta and
    /// dies when its flight opposes the player's non-zero travel.
    #[test]
    fn w4_d11_101_the_mech_laser_rides_the_player_delta() {
        let w = world();
        let mut pl = crate::player::Player::spawn(&w);
        pl.x = 500.0;
        pl.old_x = 496.0; // a +4 px tick delta
        pl.y = 300.0;
        pl.old_y = 300.0;
        pl.vx = 4.0;
        let mut p = proj(591);
        p.ai[0] = 0.0; // the local player's index
        p.vel = Vec2::new(6.0, 0.0);
        let before = p.pos;
        ai_medusa_ray(&mut p, None, Some(&pl), 0);
        assert!(p.active);
        // pos -= vel, then += the player delta (the kill_step adds vel
        // back, netting the delta).
        assert_eq!(p.pos, before - p.vel + Vec2::new(4.0, 0.0));
        // Opposing flight against a moving player -> Kill.
        pl.vx = -4.0;
        ai_medusa_ray(&mut p, None, Some(&pl), 0);
        assert!(!p.active, "sign(vel.X) != sign(player.vx) -> Kill");
    }

    /// `:33743` — a dead player (or a foreign index) kills the 591.
    #[test]
    fn w4_d11_101_the_mech_laser_dies_with_its_player() {
        let w = world();
        let mut pl = crate::player::Player::spawn(&w);
        pl.dead = true;
        let mut p = proj(591);
        p.ai[0] = 0.0;
        ai_medusa_ray(&mut p, None, Some(&pl), 0);
        assert!(!p.active, "dead player -> Kill");
        let mut p = proj(591);
        p.ai[0] = 3.0; // not the local index
        ai_medusa_ray(&mut p, None, None, 0);
        assert!(!p.active, "no resolved player -> Kill");
        let _ = ProjectilePool::new();
    }

    /// A draw-recording `Main.rand` stand-in (the `projectile_ai_misc`
    /// CensusRng shape): `next_range` returns `min`, `next_float` 0.
    struct CensusRng {
        ranges: Vec<(i32, i32)>,
        floats: usize,
    }

    impl DropRng for CensusRng {
        fn next_range(&mut self, min: i32, max: i32) -> i32 {
            self.ranges.push((min, max));
            min
        }
        fn next_float(&mut self) -> f32 {
            self.floats += 1;
            0.0
        }
    }

    fn census() -> CensusRng {
        CensusRng { ranges: Vec::new(), floats: 0 }
    }

    /// The tick's `SpawnCtx` for the dust-wired 596 arms (the b2 witness
    /// shape in `projectile.rs`).
    fn dust_ctx(w: &World) -> tr_core::particles::SpawnCtx {
        tr_core::particles::SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(w.width as f32 * 16.0, w.height as f32 * 16.0),
            max_dust_to_draw: 6000,
        }
    }

    fn host_npc(kind: crate::npc::NpcKind, x: f32, y: f32) -> Npc {
        let mut n = Npc::new(kind, x, y, 1, 0.0);
        n.max_hp = 400;
        n.hp = 400;
        n
    }

    /// A04-0147 — run the 584 AI arm with a scratch live dust pool + ctx.
    fn nurse_tick(p: &mut Projectile, host: Option<&mut Npc>, rng: &mut dyn DropRng) {
        let w = world();
        let mut dust = tr_core::particles::DustPool::new();
        let c = dust_ctx(&w);
        ai_nurse_syringe(p, host, rng, &w, &mut dust, &c);
    }

    /// The three orb rows + the 576 laser row (`Projectile.cs:6182-6190`,
    /// `:6270-6278`, `:6279-6287`, `:6298-6309`).
    #[test]
    fn w4_d11_102_the_orb_rows_carry_their_styles() {
        let d = proj_data(539).unwrap();
        assert_eq!((d.ai_style, d.w, d.h, d.penetrate, d.time_left), (102, 18.0, 30.0, -1, 600));
        let d = proj_data(573).unwrap();
        assert_eq!((d.ai_style, d.w, d.h, d.penetrate, d.time_left), (102, 18.0, 30.0, -1, 600));
        let d = proj_data(574).unwrap();
        assert_eq!((d.ai_style, d.w, d.h, d.penetrate, d.time_left), (102, 18.0, 18.0, 1, 600));
        assert!(!d.tile_collide, ":6286");
        let d = proj_data(576).unwrap();
        assert_eq!(d.ai_style, 1);
        assert_eq!((d.w, d.h, d.extra_updates, d.alpha), (4.0, 4.0, 2, 255));
        assert_eq!(d.scale, 1.2, ":6307");
        assert_eq!(crate::projectile::proj_frames(539), 4, "Main.cs:8835");
        assert_eq!(crate::projectile::proj_frames(574), 2, "Main.cs:8837");
    }

    /// `:33822-33831` — the 574's host lock: no live 420 host -> Kill;
    /// a live host pins timeLeft = 2.
    #[test]
    fn w4_d11_102_the_eye_dies_without_its_host() {
        let w = world();
        let mut rng = census();
        let mut p = proj(574);
        ai_tower_orb(&mut p, &w, None, Some((900.0, 400.0)), false, 0, &mut rng);
        assert!(!p.active, "no host -> Kill");
        let h = host_npc(crate::npc::NpcKind::NebulaFloater, 800.0, 400.0);
        let mut p = proj(574);
        p.time_left = 600;
        ai_tower_orb(&mut p, &w, Some((0, &h)), Some((900.0, 400.0)), false, 0, &mut rng);
        assert!(p.active);
        assert_eq!(p.time_left, 2, ":33830");
        assert_eq!(p.ai[0], 1.0, ":33832");
    }

    /// `:33851-33855` — the 539's sign-homing accel (0.15, 0.075) under
    /// the 6-px clamp; the host drag rides oldPos (`:33841`).
    #[test]
    fn w4_d11_102_the_jellyfish_homes_with_the_sign_accel() {
        let w = world();
        let mut rng = census();
        let mut h = host_npc(crate::npc::NpcKind::StardustJellyfishBig, 800.0, 400.0);
        h.old_pos[1] = Vec2::new(796.0, 400.0); // a +4 px two-tick host delta (`:33839-33841`)
        let mut p = proj(539);
        p.pos = Vec2::new(600.0, 400.0);
        let before = p.pos;
        ai_tower_orb(&mut p, &w, Some((0, &h)), Some((900.0, 400.0)), false, 0, &mut rng);
        // The drag: pos += host delta (+4, 0).
        assert_eq!(p.pos, before + Vec2::new(4.0, 0.0));
        // The accel: sign(host - center) = (+1, ~0) -> (+0.15, +0.075)
        // (the y sign rides the centre delta, not zero).
        assert!(p.vel.x > 0.0 && p.vel.x <= 0.15 + 1e-5);
        assert!(p.vel.length() <= 6.0 + 1e-5, "the 6-px clamp");
        // The hold-state dust gate rolled Next(12); the taken gate spends
        // the type-180 dust's six `Dust.NewDust` internals (`Dust.cs:177-197`,
        // 8x8 box: Next(4) x2, Next(-20,21) x2, Next(3), Next(-20,21)).
        assert_eq!(
            rng.ranges,
            vec![
                (0, 12),
                (0, 4),
                (0, 4),
                (-20, 21),
                (-20, 21),
                (0, 3),
                (-20, 21)
            ],
            "the hold dust gate + the six NewDust internals"
        );
    }

    /// `:33912-33959` — the 574's release tick: the four jitter draws in
    /// order, the 576 laser spawn request (LOS open), the ai[0] reset.
    #[test]
    fn w4_d11_102_the_eye_fires_the_576_at_release() {
        let w = world();
        let mut rng = census();
        let h = host_npc(crate::npc::NpcKind::NebulaFloater, 800.0, 400.0);
        let mut p = proj(574);
        p.ai[0] = 179.0; // one tick under the release
        ai_tower_orb(&mut p, &w, Some((0, &h)), Some((900.0, 400.0)), false, 0, &mut rng);
        assert_eq!(p.ai[0], 0.0, ":33957's reset");
        assert_eq!(p.wants_dart_spawns.len(), 1, "the 576 fires");
        let (kind, x, y, _vx, _vy, dmg, kb, ..) = p.wants_dart_spawns[0];
        assert_eq!(kind, 576);
        // c1895 — `NewProjectile(Center.X, Center.Y, ..., 576)` stores the
        // TOP-LEFT `Center - (width, height) * 0.5` (`Projectile.cs:10943-10944`);
        // the 576 row is 4x4 (`:6300-6301`), so `Center - (2, 2)`.
        let c = slot_center(&p);
        assert_eq!((x, y), (c.x - 2.0, c.y - 2.0), "the 576 spawn is centred on Center");
        assert_eq!(dmg, 65, ":33814 (non-expert)");
        assert_eq!(kb, 1.0, ":33955");
        // The jitter census: the hold block is skipped (the counter
        // reaches the release tick), so only the four release draws.
        assert_eq!(
            rng.ranges,
            vec![(-50, 51), (-50, 51), (80, 121), (80, 121)],
            ":33937-33940"
        );
        // Expert damage 50.
        let mut rng = census();
        let mut p = proj(574);
        p.ai[0] = 179.0;
        ai_tower_orb(&mut p, &w, Some((0, &h)), Some((900.0, 400.0)), true, 0, &mut rng);
        assert_eq!(p.wants_dart_spawns[0].5, 50, ":33817");
    }

    /// `:33946-33949` — the 539/573 turn THEMSELVES into the shot at
    /// release (velocity = normalized jitter * speed, netUpdate).
    #[test]
    fn w4_d11_102_the_jellyfish_turns_itself_at_release() {
        let w = world();
        let mut rng = census();
        let h = host_npc(crate::npc::NpcKind::StardustJellyfishBig, 800.0, 400.0);
        let mut p = proj(539);
        p.ai[0] = 209.0;
        ai_tower_orb(&mut p, &w, Some((0, &h)), Some((900.0, 400.0)), false, 0, &mut rng);
        assert!(p.net_update, ":33949");
        assert!(p.wants_dart_spawns.is_empty(), "no child spawn");
        // CensusRng returns min: jitter (-50,-50) * 0.8 -> the shot
        // flies up-left at 16 px; the flight-state dust gates follow.
        assert!(p.vel.x < 0.0 && p.vel.y < 0.0);
        assert!((p.vel.length() - 16.0).abs() < 1e-3, ":33948 speed 16");
        assert_eq!(
            rng.ranges,
            vec![
                (-50, 51),
                (-50, 51),
                (80, 121),
                (80, 121),
                (0, 2),
                (0, 14),
                (0, 26),
                (-20, 21),
                (-20, 21),
                (0, 3),
                (-20, 21),
                (0, 50),
                (0, 3),
                (0, 14),
                (0, 26),
                (-20, 21),
                (-20, 21),
                (0, 3),
                (-20, 21),
                (0, 50),
            ],
            "the release jitter + the flight dust census (4 jitter + 2 x [gate + 6 NewDust internals (18x30) + Next(50)]; the hold block is skipped)"
        );
        assert_eq!(rng.floats, 2, "the two fadeIn draws");
    }

    /// `:33845-33846` — a dead host jumps ai[0] to the release tick (the
    /// orb fires immediately, no drag).
    #[test]
    fn w4_d11_102_a_dead_host_jumps_to_release() {
        let w = world();
        let mut rng = census();
        let mut p = proj(539);
        ai_tower_orb(&mut p, &w, None, Some((900.0, 400.0)), false, 0, &mut rng);
        assert!(p.active, "the 539 has no host lock");
        // ai[0] jumped to 210 then the release block ran (no reset for
        // the 539 — it keeps flying).
        assert_eq!(p.ai[0], 210.0);
        assert!(p.net_update, "the release fired");
    }

    /// The 565 row (`Projectile.cs:6201-6211` in 1.4.6.2) + the 4-frame
    /// sheet (`Main.cs:8764`). F455: the row stores the POST-SCALE box —
    /// `width = (int)((float)width * scale); height = (int)((float)height * scale);`
    /// (`:10727-10728`), so 28x28 pre-scale × 0.8 = 22x22.
    #[test]
    fn w4_d11_104_the_brain_row_carries_its_style() {
        let d = proj_data(565).unwrap();
        assert_eq!(d.ai_style, 104);
        assert_eq!(
            (d.w, d.h, d.penetrate),
            (22.0, 22.0, -1),
            "pre-scale 28x28 (:6203-6204), post-scale (int)(28*0.8)=22 (:10727-10728)"
        );
        assert!(!d.tile_collide, ":6207");
        assert_eq!((d.alpha, d.scale), (255, 0.8), ":6209-6210");
        assert_eq!(crate::projectile::proj_frames(565), 4);
    }

    /// `:34053-34058` — the fade-in leg: scale *= 1.01, alpha -= 7; at
    /// alpha < 0 the clamp arms ai[0] = 1. From 255: 37 ticks reach -4
    /// -> 0 (255 - 36*7 = 3 still positive; tick 37 crosses).
    #[test]
    fn w4_d11_104_the_fade_in_arms_the_shrink_leg() {
        let mut p = proj(565);
        for _ in 0..36 {
            ai_brain_of_confusion(&mut p);
        }
        assert_eq!(p.alpha, 3, "255 - 36*7");
        assert_eq!(p.ai[0], 0.0, "still fading in");
        let s36 = 0.8f32 * 1.01f32.powi(36);
        assert!((p.scale - s36).abs() < 1e-4, "the 1.01 growth");
        ai_brain_of_confusion(&mut p);
        assert_eq!(p.alpha, 0, "the clamp");
        assert_eq!(p.ai[0], 1.0, ":34058");
        // The drift ran every tick: vy = -0.03 * 37.
        assert!((p.vel.y + 0.03 * 37.0).abs() < 1e-4, ":34071");
    }

    /// `:34042-34049` — the shrink leg: scale *= 0.995, alpha += 3; the
    /// kill at alpha >= 250 (84 ticks from 0: 83*3 = 249, tick 84 = 252).
    /// The frame + drift tail runs on the kill tick too.
    #[test]
    fn w4_d11_104_the_shrink_leg_kills_at_250() {
        let mut p = proj(565);
        p.ai[0] = 1.0;
        p.alpha = 0;
        for _ in 0..83 {
            ai_brain_of_confusion(&mut p);
        }
        assert_eq!(p.alpha, 249);
        assert!(p.active);
        ai_brain_of_confusion(&mut p);
        assert_eq!(p.alpha, 252);
        assert!(!p.active, "alpha >= 250 -> Kill");
        // The tail ran on the kill tick: the drift accumulated 84 ticks.
        assert!((p.vel.y + 0.03 * 84.0).abs() < 1e-4);
    }

    /// `:34061-34070` — the frame cycle: frameCounter > 6 advances the
    /// frame, wrapping 3 -> 0 (the 7-tick cadence, NOT >= 6).
    #[test]
    fn w4_d11_104_the_frame_cycle_wraps_at_three() {
        let mut p = proj(565);
        for _ in 0..6 {
            ai_brain_of_confusion(&mut p);
        }
        assert_eq!(p.frame, 0, "six ticks: counter 6, no advance");
        ai_brain_of_confusion(&mut p);
        assert_eq!(p.frame, 1, "tick 7: counter 7 > 6 -> frame 1");
        assert_eq!(p.frame_counter, 0);
        for _ in 0..21 {
            ai_brain_of_confusion(&mut p);
        }
        assert_eq!(p.frame, 0, "three more cycles wrap 3 -> 0");
    }

    /// The 567/568 rows (`Projectile.cs:6225-6244`) + the shared 567
    /// immunity identity (`UseGroupStaticImmunity(567)`, `:6244`).
    #[test]
    fn w4_d11_105_the_trap_rows_carry_their_styles() {
        let d = proj_data(567).unwrap();
        assert_eq!((d.ai_style, d.w, d.h, d.penetrate), (105, 14.0, 14.0, 1));
        assert_eq!((d.alpha, d.time_left), (255, 3600));
        assert!(!d.tile_collide, ":6242");
        assert!(d.uses_id_static_immunity, ":6244");
        assert_eq!(d.id_static_hit_cooldown, 10, ":10735");
        assert_eq!(d.immunity_identity, 567, "the shared group");
        let d = proj_data(568).unwrap();
        assert_eq!((d.ai_style, d.w, d.h), (105, 16.0, 16.0));
        assert_eq!(d.immunity_identity, 567, "both traps share 567");
    }

    /// `:40723-40736` — the breathing scale: +0.003 while localAI[0] >= 0,
    /// the flip at 90 (localAI[0] = -90), then -0.003; the spin rides the
    /// CURRENT scale.
    #[test]
    fn w4_d11_105_the_scale_breathes_over_180_ticks() {
        let mut p = proj(567);
        let npcs: Vec<Npc> = Vec::new();
        for _ in 0..89 {
            let spore_pos = p.pos;
            ai_spore_sac(&mut p, &npcs, Some((spore_pos.x, spore_pos.y)), true, 5, 0);
        }
        assert_eq!(p.local_ai[0], 89.0);
        assert!((p.scale - (1.0 + 0.003 * 89.0)).abs() < 1e-4);
        let spore_pos = p.pos;
        ai_spore_sac(&mut p, &npcs, Some((spore_pos.x, spore_pos.y)), true, 5, 0);
        assert_eq!(p.local_ai[0], -90.0, "the 90-tick flip");
        assert!((p.scale - (1.0 + 0.003 * 89.0 - 0.003)).abs() < 1e-4, "the shrink leg");
    }

    /// `:40737-40774` — the IndexForVisuals % 6 drift table + the
    /// localAI[1] cycle: index 3 zeroes num3 (no X drift), index 4 zeroes
    /// num2 (no Y drift); the cycle wraps 61 -> -180.
    #[test]
    fn w4_d11_105_the_drift_table_and_cycle() {
        let npcs: Vec<Npc> = Vec::new();
        let mut p = proj(567);
        let spore_pos = p.pos;
        ai_spore_sac(&mut p, &npcs, Some((spore_pos.x, spore_pos.y)), true, 3, 0);
        assert_eq!(p.vel.x, 0.0, "index 3: num3 = 0");
        assert!((p.vel.y - 0.002).abs() < 1e-6, "num2 = 1");
        let mut p = proj(567);
        let spore_pos = p.pos;
        ai_spore_sac(&mut p, &npcs, Some((spore_pos.x, spore_pos.y)), true, 4, 0);
        assert!((p.vel.x - 0.002).abs() < 1e-6);
        assert_eq!(p.vel.y, 0.0, "index 4: num2 = 0");
        // The cycle: 60 ticks reach 60, tick 61 wraps to -180 (the
        // negative leg subtracts).
        let mut p = proj(567);
        for _ in 0..61 {
            let spore_pos = p.pos;
            ai_spore_sac(&mut p, &npcs, Some((spore_pos.x, spore_pos.y)), true, 5, 0);
        }
        assert_eq!(p.local_ai[1], -180.0, ":40763");
    }

    /// `:40824-40828` — the unequipped sac's +100 age penalty; the
    /// equipped sac ages by 1 + the distance ladder only.
    #[test]
    fn w4_d11_105_the_unequipped_sac_ages_100_per_tick() {
        let npcs: Vec<Npc> = Vec::new();
        let mut p = proj(567);
        let c = Vec2::new(p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5);
        ai_spore_sac(&mut p, &npcs, Some((c.x, c.y)), false, 5, 0);
        assert_eq!(p.ai[0], 101.0, "1 + 0 distance + 100 penalty");
        let mut p = proj(567);
        ai_spore_sac(&mut p, &npcs, Some((c.x, c.y)), true, 5, 0);
        assert_eq!(p.ai[0], 1.0, "equipped: no penalty");
        // The fade-in: alpha 255 -> 245 on the first tick.
        assert_eq!(p.alpha, 245, ":40831");
    }

    /// `:40776-40792` — past 5400 the trap zeroes damage, latches ai[1],
    /// fades +5/tick and dies at 255 (the owner gate).
    #[test]
    fn w4_d11_105_the_old_trap_fades_and_dies() {
        let npcs: Vec<Npc> = Vec::new();
        let mut p = proj(567);
        p.ai[0] = 5400.0;
        p.alpha = 250;
        p.damage = 30;
        let spore_pos = p.pos;
        ai_spore_sac(&mut p, &npcs, Some((spore_pos.x, spore_pos.y)), true, 5, 0);
        assert_eq!(p.ai[0], 5401.0);
        assert_eq!(p.damage, 0, ":40778");
        assert_eq!(p.ai[1], 1.0, ":40779");
        assert_eq!(p.alpha, 255, "the +5 clamp");
        assert!(p.active, "the fade leg does not kill");
        let spore_pos = p.pos;
        ai_spore_sac(&mut p, &npcs, Some((spore_pos.x, spore_pos.y)), true, 5, 0);
        assert!(!p.active, "alpha 255 + owner -> Kill");
    }

    /// `:40838-40866` — the nearest-chaseable homing: the Manhattan 340
    /// scan picks the closest, the velocity blends (v*40 + dir*4)/41;
    /// with no target the 0.98 drag runs above 0.2 speed.
    #[test]
    fn w4_d11_105_the_trap_homes_the_nearest_chaseable() {
        let mut p = proj(567);
        p.pos = Vec2::new(1000.0, 1000.0);
        p.vel = Vec2::ZERO;
        let mut n = host_npc(crate::npc::NpcKind::Zombie, 1100.0, 1000.0);
        n.max_hp = 40;
        n.hp = 40;
        let npcs = vec![n];
        // The expected direction: the zombie's centre minus the trap's
        // PRE-drift centre (the C# reads base.Center before the blend),
        // normalized to 4. The drift added (0.002, 0.002) first.
        let (nw, nh) = npcs[0].size();
        let npc_c = Vec2::new(1100.0 + nw * 0.5, 1000.0 + nh * 0.5);
        let trap_c = Vec2::new(1000.0 + 7.0, 1000.0 + 7.0);
        let dir = (npc_c - trap_c).normalize() * 4.0;
        ai_spore_sac(&mut p, &npcs, Some((1000.0, 1000.0)), true, 5, 0);
        let want = (Vec2::new(0.002, 0.002) * 40.0 + dir) / 41.0;
        assert!((p.vel - want).length() < 1e-4, "the 4/41 blend: {:?}", p.vel);
        // No chaseable: the drag.
        let mut p = proj(567);
        p.vel = Vec2::new(1.0, 0.0);
        let spore_pos = p.pos;
        ai_spore_sac(&mut p, &[], Some((spore_pos.x, spore_pos.y)), true, 5, 0);
        // The drift adds 0.002 then the 0.98 drag: (1.002)*0.98.
        assert!((p.vel.x - 1.002 * 0.98).abs() < 1e-5, ":40865");
    }

    /// The 569-571 rows (`Projectile.cs:6246-6258`) + the shared 569
    /// immunity identity (`UseGroupStaticImmunity(569)`, `:6257`).
    #[test]
    fn w4_d11_106_the_gas_rows_carry_their_styles() {
        for kind in [569u16, 570, 571] {
            let d = proj_data(kind).unwrap();
            assert_eq!((d.ai_style, d.w, d.h, d.penetrate), (106, 32.0, 32.0, -1));
            assert_eq!((d.alpha, d.time_left), (255, 3600));
            assert!(!d.tile_collide, ":6255");
            assert!(d.uses_id_static_immunity, ":6257");
            assert_eq!(d.immunity_identity, 569, "the shared group");
        }
    }

    /// `:34080-34089` — the spin: rot += vel.X*0.02 then ±|vel.Y|*0.02
    /// by the X sign; the 0.98 drag runs after.
    #[test]
    fn w4_d11_106_the_spin_reads_the_velocity_sign() {
        let mut p = proj(569);
        p.vel = Vec2::new(2.0, -3.0);
        ai_spore_gas(&mut p, 0);
        // +X: rot = 2*0.02 + 3*0.02 = 0.1.
        assert!((p.rot - 0.1).abs() < 1e-6);
        assert_eq!(p.vel, Vec2::new(2.0, -3.0) * 0.98, "the drag");
        let mut p = proj(569);
        p.vel = Vec2::new(-2.0, -3.0);
        ai_spore_gas(&mut p, 0);
        // -X: rot = -2*0.02 - 3*0.02 = -0.1.
        assert!((p.rot + 0.1).abs() < 1e-6);
    }

    /// `:34106-34113` — before 60 ticks the alpha fades -30/tick to the
    /// 80 floor (255 -> 225 -> 195 -> 165 -> 135 -> 105 -> 80 clamp).
    #[test]
    fn w4_d11_106_the_alpha_fades_to_eighty() {
        let mut p = proj(569);
        for _ in 0..5 {
            ai_spore_gas(&mut p, 0);
        }
        assert_eq!(p.alpha, 105, "255 - 5*30");
        ai_spore_gas(&mut p, 0);
        assert_eq!(p.alpha, 80, "the clamp (75 -> 80)");
        ai_spore_gas(&mut p, 0);
        assert_eq!(p.alpha, 80, "the floor holds");
    }

    /// `:34091-34105` — at 60 ticks the fade flips: +5/tick to 255, then
    /// the owner-gated kill (a foreign owner's cloud lingers at 255).
    #[test]
    fn w4_d11_106_the_old_cloud_fades_up_and_dies() {
        let mut p = proj(569);
        p.ai[0] = 59.0;
        p.alpha = 80;
        ai_spore_gas(&mut p, 0);
        assert_eq!(p.ai[0], 60.0);
        assert_eq!(p.alpha, 85, "the +5 leg");
        for _ in 0..34 {
            ai_spore_gas(&mut p, 0);
        }
        assert_eq!(p.alpha, 255, "85 + 34*5");
        assert!(p.active, "the fade leg does not kill");
        ai_spore_gas(&mut p, 0);
        assert!(!p.active, "alpha 255 + owner -> Kill");
        // A foreign owner's cloud never kills on the alpha gate.
        let mut p = proj(569);
        p.owner = 3;
        p.ai[0] = 60.0;
        p.alpha = 255;
        ai_spore_gas(&mut p, 0);
        assert!(p.active, ":34101's owner gate");
    }

    /// The 575/596 rows (`Projectile.cs:6259-6269`, `:6491-6501`) + the
    /// 4-frame sheets (`Main.cs:8836`/`:8777`).
    #[test]
    fn w4_d11_107_the_sphere_rows_carry_their_styles() {
        let d = proj_data(575).unwrap();
        assert_eq!((d.ai_style, d.w, d.h, d.penetrate, d.time_left), (107, 24.0, 24.0, -1, 420));
        assert_eq!(d.alpha, 255, ":6268");
        assert!(!d.tile_collide, ":6266");
        let d = proj_data(596).unwrap();
        assert_eq!((d.ai_style, d.w, d.h, d.penetrate, d.time_left), (107, 8.0, 8.0, 1, 180));
        assert_eq!(d.alpha, 255, ":6497");
        assert_eq!(crate::projectile::proj_frames(575), 4);
        assert_eq!(crate::projectile::proj_frames(596), 4);
    }

    /// `:34215-34227` — the homing blend: past the 40-px radius the
    /// velocity lerps (v*9 + dir*5)/10 toward the player; inside the
    /// radius it holds.
    #[test]
    fn w4_d11_107_the_sphere_homes_past_forty_pixels() {
        let w = world();
        let mut rng = census();
        let mut dust = tr_core::particles::DustPool::new();
        let c = dust_ctx(&w);
        let mut p = proj(575);
        // The C# homing reads `base.Center` (`:34218`): place the top-left
        // so the 24x24 box's centre IS (1000, 1000).
        p.pos = Vec2::new(1000.0 - p.w * 0.5, 1000.0 - p.h * 0.5);
        p.ai[0] = 0.0; // the local player's index
        p.vel = Vec2::ZERO;
        ai_nebula_sphere(
            &mut p,
            &w,
            Some((1200.0, 1000.0)),
            true,
            false,
            &mut rng,
            &mut dust,
            &c,
        );
        // dir = (1, 0); vel = (0*9 + (1,0)*5)/10 = (0.5, 0).
        assert!((p.vel - Vec2::new(0.5, 0.0)).length() < 1e-5);
        assert!(rng.ranges.is_empty(), "the 575 draws nothing");
        // Inside the radius: no blend.
        let mut p = proj(575);
        p.pos = Vec2::new(1000.0 - p.w * 0.5, 1000.0 - p.h * 0.5);
        p.ai[0] = 0.0;
        p.vel = Vec2::new(3.0, 0.0);
        ai_nebula_sphere(
            &mut p,
            &w,
            Some((1020.0, 1000.0)),
            true,
            false,
            &mut rng,
            &mut dust,
            &c,
        );
        assert_eq!(p.vel, Vec2::new(3.0, 0.0), "inside 40 px: no steer");
    }

    /// `:34228-34239` — the orphan cap: a dead/absent target caps
    /// timeLeft at 30 and latches ai[0] = -1 + netUpdate (once).
    #[test]
    fn w4_d11_107_the_orphan_caps_and_latches() {
        let w = world();
        let mut rng = census();
        let mut dust = tr_core::particles::DustPool::new();
        let c = dust_ctx(&w);
        let mut p = proj(575);
        p.time_left = 420;
        p.ai[0] = 0.0;
        ai_nebula_sphere(&mut p, &w, None, false, false, &mut rng, &mut dust, &c);
        assert_eq!(p.time_left, 30, ":34232");
        assert_eq!(p.ai[0], -1.0, ":34236");
        assert!(p.net_update, ":34237");
        p.net_update = false;
        ai_nebula_sphere(&mut p, &w, None, false, false, &mut rng, &mut dust, &c);
        assert!(!p.net_update, "the latch holds (ai[0] already -1)");
        assert_eq!(p.time_left, 30, "the cap does not re-raise");
    }

    /// `:34179-34192` — the 596's three Next(3) dust gates: the C#
    /// RETURNS on the first non-zero roll (the homing tail skips that
    /// tick). CensusRng returns min (0) so all three pass, each taking its
    /// type-27 ring body's six `Dust.NewDust` internals (`:34185`).
    #[test]
    fn w4_d11_107_the_curse_dust_gates_census() {
        let w = world();
        let mut rng = census();
        let mut dust = tr_core::particles::DustPool::new();
        let c = dust_ctx(&w);
        let mut p = proj(596);
        p.ai[0] = 0.0;
        ai_nebula_sphere(
            &mut p,
            &w,
            Some((1200.0, 1000.0)),
            true,
            false,
            &mut rng,
            &mut dust,
            &c,
        );
        // Three gates + three ring bodies × six internals = 21 draws.
        assert_eq!(rng.ranges.len(), 21, "3 gates + 3×6 ring internals");
        assert_eq!(
            rng.ranges[0..3],
            [(0, 3), (0, 1), (0, 1)],
            "gate then the position internals"
        );
        assert_eq!(p.ai[1], 1.0, ":34177");
        // A non-zero first gate returns early: no homing, no later gates.
        struct FirstNonZero;
        impl DropRng for FirstNonZero {
            fn next_range(&mut self, _min: i32, _max: i32) -> i32 {
                1
            }
            fn next_float(&mut self) -> f32 {
                0.0
            }
        }
        let mut p = proj(596);
        p.pos = Vec2::new(1000.0, 1000.0);
        p.ai[0] = 0.0;
        p.vel = Vec2::ZERO;
        ai_nebula_sphere(
            &mut p,
            &w,
            Some((1200.0, 1000.0)),
            true,
            false,
            &mut FirstNonZero,
            &mut dust,
            &c,
        );
        assert_eq!(p.vel, Vec2::ZERO, "the early return skips the homing");
    }

    /// `:34193-34213` — the final flash at timeLeft < 4: the box grows
    /// to 60x60 around the centre, the damage re-arms (30 / expert 22),
    /// ten SelectRandom(27,6) = Next(2) picks stay on the stream, each
    /// followed by its six `Dust.NewDust` internals (`:34204-34212`).
    /// The min-stream picks type 27 every time → 91; a live stream's
    /// type-6 picks add their per-type `Next(-10,6)` (91..101).
    #[test]
    fn w4_d11_107_the_curse_flashes_at_the_end() {
        let w = world();
        let mut rng = census();
        let mut dust = tr_core::particles::DustPool::new();
        let c = dust_ctx(&w);
        let mut p = proj(596);
        p.pos = Vec2::new(1000.0, 1000.0);
        p.time_left = 3;
        p.ai[0] = -1.0; // orphan: no homing interference
        ai_nebula_sphere(&mut p, &w, None, false, false, &mut rng, &mut dust, &c);
        assert_eq!((p.w, p.h), (60.0, 60.0), ":34201");
        // The centre is preserved: (1004, 1004) -> pos (974, 974).
        assert_eq!(p.pos, Vec2::new(974.0, 974.0));
        assert_eq!(p.damage, 30, ":34203 (non-expert)");
        // Three gates + 3×6 ring internals + 10×(1 pick + 6 internals).
        assert_eq!(rng.ranges.len(), 91);
        for k in 0..10 {
            assert_eq!(
                rng.ranges[21 + k * 7],
                (0, 2),
                "the flash pick of block {k} (each block is pick + 6 internals)"
            );
        }
        let mut rng = census();
        let mut p = proj(596);
        p.time_left = 3;
        p.ai[0] = -1.0;
        ai_nebula_sphere(&mut p, &w, None, false, true, &mut rng, &mut dust, &c);
        assert_eq!(p.damage, 22, ":34198 (expert)");
    }

    /// The 582 row (`Projectile.cs:6356-6364`).
    #[test]
    fn w4_d11_109_the_wrench_row_carries_its_style() {
        let d = proj_data(582).unwrap();
        assert_eq!((d.ai_style, d.w, d.h, d.penetrate), (109, 20.0, 20.0, -1));
        assert_eq!(d.extra_updates, 1, "MaxUpdates 2");
        assert!(d.tile_collide, "the stock true");
    }

    /// `:34595-34608` — the speed latch + the 30-tick outbound wait: the
    /// wrench flies straight, spinning pi/10/tick; at localAI[0] > 30 the
    /// return arms (ai[0] = 1) and the spin skips that tick.
    #[test]
    fn w4_d11_109_the_wrench_waits_then_arms_the_return() {
        let mut w = world();
        let mut p = proj(582);
        p.vel = Vec2::new(6.0, 0.0);
        ai_mechanic_wrench(&mut p, &mut w, None);
        assert_eq!(p.local_ai[1], 6.0, "the speed latch");
        assert_eq!(p.local_ai[0], 1.0);
        assert!((p.rot - std::f32::consts::PI / 10.0).abs() < 1e-6, "the spin");
        for _ in 0..29 {
            ai_mechanic_wrench(&mut p, &mut w, None);
        }
        assert_eq!(p.local_ai[0], 30.0);
        assert_eq!(p.ai[0], 0.0, "still outbound at 30");
        let rot_before = p.rot;
        ai_mechanic_wrench(&mut p, &mut w, None);
        assert_eq!(p.ai[0], 1.0, "localAI[0] > 30 arms the return");
        assert_eq!(p.local_ai[0], 0.0, "the counter reset");
        assert_eq!(p.rot, rot_before, ":34606's return skips the spin");
    }

    /// `:34609-34630` — the return leg: no live Mechanic (124) -> Kill;
    /// a live host drops tileCollide, lerps the velocity toward it at the
    /// latched speed (0.04), and kills inside the latch radius.
    #[test]
    fn w4_d11_109_the_return_homes_the_mechanic() {
        let mut w = world();
        let mut p = proj(582);
        p.ai[0] = 1.0;
        p.local_ai[1] = 6.0;
        ai_mechanic_wrench(&mut p, &mut w, None);
        assert!(!p.active, "no host -> Kill");
        let mut p = proj(582);
        p.pos = Vec2::new(1000.0, 1000.0);
        p.ai[0] = 1.0;
        p.local_ai[1] = 6.0;
        p.vel = Vec2::new(6.0, 0.0);
        // `:34621` homes from `base.Center`: give the host the same centre
        // Y so the direction is exactly +X (the box halves otherwise tilt
        // the lerp).
        let mut h = host_npc(crate::npc::NpcKind::Mechanic, 1200.0, 0.0);
        let (_, nh) = h.size();
        h.y = p.pos.y + p.h * 0.5 - nh * 0.5;
        ai_mechanic_wrench(&mut p, &mut w, Some(&h));
        assert!(p.active);
        assert!(!p.tile_collide, ":34619");
        // The lerp: vel = lerp((6,0), (6,0), 0.04) = (6,0) (already aimed).
        assert!((p.vel.x - 6.0).abs() < 1e-4);
        // Inside the latch radius -> Kill. The host CENTRE must sit within
        // the latched 6 px of the projectile centre (`:34622`), so derive
        // the top-left from the box halves.
        let mut p = proj(582);
        p.pos = Vec2::new(1000.0, 1000.0);
        p.ai[0] = 1.0;
        p.local_ai[1] = 6.0;
        let mut h = host_npc(crate::npc::NpcKind::Mechanic, 0.0, 0.0);
        let (nw, nh) = h.size();
        h.x = p.pos.x + p.w * 0.5 + 2.0 - nw * 0.5;
        h.y = p.pos.y + p.h * 0.5 - nh * 0.5;
        ai_mechanic_wrench(&mut p, &mut w, Some(&h));
        assert!(!p.active, "inside the latch radius -> Kill");
    }

    /// `HandleMovement` `:19583-19591` — the tile bounce reverses both
    /// axes, arms the return, sets netUpdate + the Dig thud; the probe is
    /// the `GetCollisionParams` 582 centred 8x8 box (`:20017-20021`), not
    /// the 20x20 row box, and has no world-bound bounce (`:17916` is
    /// aiStyle 3 only).
    #[test]
    fn w4_d11_109_the_wrench_bounces_off_tiles() {
        let mut w = world();
        // A solid wall at tile (110, 50).
        let i = w.index(110, 50);
        w.tiles[i] = tr_core::tile::Tile { kind: 1, ..Default::default() };
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        let mut p = proj(582);
        // The centred 8x8 probe box starts at pos + (6, 6) (`:17603`):
        // at pos.x = 1744 its next +6 move (1756..1764) overlaps the wall
        // at x = 1760.
        p.pos = Vec2::new(110.0 * 16.0 - 16.0, 50.0 * 16.0);
        p.vel = Vec2::new(6.0, 0.0);
        ai_mechanic_wrench(&mut p, &mut w, None);
        assert_eq!(p.vel, Vec2::new(-6.0, 0.0), "the X reversal");
        assert_eq!(p.ai[0], 1.0, "the return arms");
        assert!(p.net_update, ":19590");
        assert!(p.wants_sound.is_some(), "the Dig thud");
        // The 20x20 row box is NOT the probe: at pos.x = 1738 the old
        // full-box probe (1744..1764) would have hit, while the centred
        // 8x8 box (moved 1750..1758) clears the wall.
        let mut p = proj(582);
        p.pos = Vec2::new(1738.0, 50.0 * 16.0);
        p.vel = Vec2::new(6.0, 0.0);
        ai_mechanic_wrench(&mut p, &mut w, None);
        assert_eq!(p.vel, Vec2::new(6.0, 0.0), "the centred 8x8 probe clears the wall");
        assert_eq!(p.ai[0], 0.0, "no bounce, no return armed");
        assert_eq!(p.pos.x, 1744.0, "the velocity integrates");
        // No world-bound bounce: at the left edge the wrench keeps flying
        // (the out-of-world guard despawns it on the next tick).
        let mut p = proj(582);
        p.pos = Vec2::new(0.0, 0.0);
        p.vel = Vec2::new(-6.0, 0.0);
        ai_mechanic_wrench(&mut p, &mut w, None);
        assert_eq!(p.vel, Vec2::new(-6.0, 0.0), "no world-bounds reflection");
        assert_eq!(p.ai[0], 0.0, "no return armed at the world edge");
    }

    /// W4-d11 DOC-SWEEP — `:34617`'s latch + `NPC.cs:53779-53792`'s
    /// re-derivation: the dispatch writes `[ai[1]] = whoAmI` when the
    /// return leg ran and the slot survived; `mechanic_wrench_latched`
    /// reads 1 only while the cached slot is an ACTIVE 582 aimed back at
    /// the NPC. A dead wrench / a wrong host / a wrong kind all read 0.
    #[test]
    fn w4_d11_sweep_the_wrench_latch_gates_the_second_throw() {
        let mut pool = ProjectilePool::default();
        // Slot 3: a returning wrench aimed at NPC 7.
        let mut p = proj(582);
        p.ai[0] = 1.0;
        p.ai[1] = 7.0;
        pool.slots_mut()[3] = p;
        // The dispatch's write (the `:34617` seam): [7] = 3.
        pool.write_owned_latch(7, 3);
        assert!(pool.mechanic_wrench_latched(7), "the live returning wrench");
        assert!(!pool.mechanic_wrench_latched(8), "another NPC reads 0");
        // The catch kill: the slot dies -> the gate opens next tick.
        pool.slots_mut()[3].active = false;
        assert!(!pool.mechanic_wrench_latched(7), "a dead wrench reads 0");
        // A live slot of the WRONG kind reads 0 (`:53786`'s type == 582).
        let mut q = proj(584);
        q.ai[1] = 7.0;
        pool.slots_mut()[3] = q;
        assert!(!pool.mechanic_wrench_latched(7), "the type gate");
        // A live 582 aimed at ANOTHER NPC reads 0 (`:53786`'s ai[1] gate).
        let mut r = proj(582);
        r.ai[1] = 9.0;
        pool.slots_mut()[3] = r;
        assert!(!pool.mechanic_wrench_latched(7), "the host gate");
        // The absent entry reads 0 (the C# zero-init).
        assert_eq!(pool.lazy_npc_owned(200), 0);
        assert!(!pool.mechanic_wrench_latched(200));
    }

    /// The 584 row (`Projectile.cs:6380-6388`): 10x10 at scale 0.8, so the
    /// `SetDefaults` tail `width = (int)(width * scale)` (`:10727-10728`)
    /// stores the post-scale 8x8 box.
    #[test]
    fn w4_d11_110_the_syringe_row_carries_its_style() {
        let d = proj_data(584).unwrap();
        assert_eq!((d.ai_style, d.w, d.h, d.penetrate), (110, 8.0, 8.0, 3));
        assert_eq!(d.scale, 0.8, ":6386");
    }

    /// `:34633-34677` — a non-town / absent host kills the syringe; the
    /// speed latch holds the launch speed.
    #[test]
    fn w4_d11_110_the_syringe_dies_without_a_town_host() {
        let mut rng = census();
        let mut p = proj(584);
        p.vel = Vec2::new(5.0, 0.0);
        nurse_tick(&mut p, None, &mut rng);
        assert!(!p.active, "no host -> Kill");
        assert_eq!(p.local_ai[1], 5.0, "the speed latch ran first");
        let mut zombie = host_npc(crate::npc::NpcKind::Zombie, 1200.0, 1000.0);
        let mut p = proj(584);
        nurse_tick(&mut p, Some(&mut zombie), &mut rng);
        assert!(!p.active, "a non-town host -> Kill");
    }

    /// `:34645-34658` — the catch heals min(lifeMax - life, 20), positive
    /// only; a full-health host heals nothing. W4-d11 DOC-SWEEP: the
    /// heal queues the HealEffect intent (the host hitbox + the amount;
    /// `NPC.cs:78386-78401`).
    #[test]
    fn w4_d11_110_the_catch_heals_up_to_twenty() {
        let mut nurse = host_npc(crate::npc::NpcKind::Nurse, 1002.0, 1000.0);
        nurse.max_hp = 250;
        nurse.hp = 200; // 50 missing -> capped at 20
        let mut p = proj(584);
        p.pos = Vec2::new(1000.0, 1000.0);
        p.local_ai[1] = 6.0;
        let mut rng = census();
        nurse_tick(&mut p, Some(&mut nurse), &mut rng);
        assert!(!p.active, "the catch kills the syringe");
        assert_eq!(nurse.hp, 220, "min(50, 20) = 20");
        // The HealEffect intent: the host's hitbox + the healed amount +
        // the two placement jitters (`CombatText.cs:88-89`, drawn inline).
        let (hx, hy, hw, hh, amount, jx, jy) = p.wants_heal_text.expect("the heal text");
        assert_eq!(amount, 20);
        assert_eq!((hx, hy), (nurse.x, nurse.y), "the NPC rect, not the centre");
        let (nw, nh) = nurse.size();
        assert_eq!((hw, hh), (nw, nh));
        // A04-0147 — the 584 `Kill()` ten-dust-4 burst (10 × 6 draws) leads
        // the stream, and the two placement jitters follow at the catch
        // (CensusRng returns min).
        assert_eq!(rng.ranges.len(), 62, "60 Kill-burst draws then 2 jitters");
        assert_eq!(
            rng.ranges[60..].to_vec(),
            vec![
                (-((nw * 0.5) as i32), (nw * 0.5) as i32 + 1),
                (-((nh * 0.5) as i32), (nh * 0.5) as i32 + 1)
            ],
            "the two HealLife placement draws, inline at the catch after the Kill burst"
        );
        assert_eq!(jx, -((nw * 0.5) as i32));
        assert_eq!(jy, -((nh * 0.5) as i32));
        // A full-health host: no heal, no text; only the Kill burst draws.
        let mut nurse = host_npc(crate::npc::NpcKind::Nurse, 1002.0, 1000.0);
        nurse.max_hp = 250;
        nurse.hp = 250;
        let mut p = proj(584);
        p.pos = Vec2::new(1000.0, 1000.0);
        p.local_ai[1] = 6.0;
        let mut rng = census();
        nurse_tick(&mut p, Some(&mut nurse), &mut rng);
        assert_eq!(nurse.hp, 250, "no missing life -> no heal");
        assert!(p.wants_heal_text.is_none(), "no heal -> no text");
        assert_eq!(rng.ranges.len(), 60, "no heal -> only the Kill burst draws");
        // A small wound heals exactly the wound.
        let mut nurse = host_npc(crate::npc::NpcKind::Nurse, 1002.0, 1000.0);
        nurse.max_hp = 250;
        nurse.hp = 243; // 7 missing
        let mut p = proj(584);
        p.pos = Vec2::new(1000.0, 1000.0);
        p.local_ai[1] = 6.0;
        let mut rng = census();
        nurse_tick(&mut p, Some(&mut nurse), &mut rng);
        assert_eq!(nurse.hp, 250, "min(7, 20) = 7");
        assert_eq!(p.wants_heal_text.map(|r| r.4), Some(7));
        // c1897 a07-061 — `NPC.HealEffect(int)` truncates the float position
        // to int pixels: `new Rectangle((int)position.X, (int)position.Y,
        // width, height)` (`NPC.cs:78388`).
        let mut nurse = host_npc(crate::npc::NpcKind::Nurse, 1002.75, 1000.25);
        nurse.max_hp = 250;
        nurse.hp = 200;
        let mut p = proj(584);
        p.pos = Vec2::new(1000.0, 1000.0);
        p.local_ai[1] = 50.0; // wide latch: catch by distance
        let mut rng = census();
        nurse_tick(&mut p, Some(&mut nurse), &mut rng);
        assert_eq!(nurse.hp, 220);
        let (hx, hy, _, _, amount, _, _) = p.wants_heal_text.expect("the heal text");
        assert_eq!(amount, 20);
        assert_eq!(
            (hx, hy),
            (1002.0, 1000.0),
            "int-truncated NPC position (NPC.cs:78388), not the float 1002.75/1000.25"
        );
    }

    /// A04-0147 / `Projectile.cs:34647` -> `Kill_Inner` `:77917-77924`: the
    /// 584 catch's `Kill()` ten-dust-4 burst (10 x 6 `Dust.cs:177-197`
    /// internals) runs BEFORE `HealEffect`'s two CombatText placement
    /// jitters (`CombatText.cs:88-89`), and the slot is flagged so the death
    /// hook does not drain the deferred 584 arm a second time.
    #[test]
    fn a04_0147_nurse_syringe_kill_dust_precedes_heal_jitter() {
        let w = world();
        let mut dust = tr_core::particles::DustPool::new();
        let c = dust_ctx(&w);
        let mut nurse = host_npc(crate::npc::NpcKind::Nurse, 1002.0, 1000.0);
        nurse.max_hp = 250;
        nurse.hp = 200;
        let mut p = proj(584);
        p.pos = Vec2::new(1000.0, 1000.0);
        p.local_ai[1] = 6.0;
        let mut rng = census();
        ai_nurse_syringe(&mut p, Some(&mut nurse), &mut rng, &w, &mut dust, &c);
        assert!(!p.active, "the catch kills the syringe");
        assert!(p.kill_dust_emitted, "the AI Kill burst is emitted inline");
        let (nw, nh) = nurse.size();
        let mut want: Vec<(i32, i32)> = Vec::new();
        for _ in 0..10 {
            // 8x8 box -> Next(4), Next(4), Next(-20,21) x2, Next(3), scale Next(-20,21).
            want.extend_from_slice(&[(0, 4), (0, 4), (-20, 21), (-20, 21), (0, 3), (-20, 21)]);
        }
        want.push((-((nw * 0.5) as i32), (nw * 0.5) as i32 + 1));
        want.push((-((nh * 0.5) as i32), (nh * 0.5) as i32 + 1));
        assert_eq!(rng.ranges, want, "60 Kill-burst draws precede the 2 jitters");
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 10, "ten dust-4 bodies");
        for d in active {
            assert_eq!(d.dust_type, 4);
            assert_eq!(d.alpha, 100);
            assert_eq!(d.color, tr_core::particles::Color::new(250, 20, 120, 240));
            // CensusRng scale draw returns -20 -> 1 + (-0.20) = 0.8, times the 0.8 arg.
            assert!((d.scale - 0.64).abs() < 1e-6, "scale arg 0.8 (got {})", d.scale);
        }
        // The no-host Kill takes the same inline path.
        let mut p = proj(584);
        let mut rng = census();
        let mut dust = tr_core::particles::DustPool::new();
        ai_nurse_syringe(&mut p, None, &mut rng, &w, &mut dust, &c);
        assert!(p.kill_dust_emitted);
        assert_eq!(rng.ranges.len(), 60, "no-host Kill: the ten-dust burst only");
        assert_eq!(dust.slots().iter().filter(|d| d.active).count(), 10);
    }

    /// `:34661-34670` — the seek: the Y floor (value.Y = max(value.Y,
    /// vel.Y)) then ++, the 0.04 lerp, the vel.X*0.05 spin.
    #[test]
    fn w4_d11_110_the_seek_floors_y_and_spins() {
        let mut p = proj(584);
        p.pos = Vec2::new(1000.0, 1000.0);
        p.local_ai[1] = 6.0;
        p.vel = Vec2::new(6.0, 2.0); // a downward vel.Y floor
        // `:34644` homes from `base.Center`: give the Nurse the same centre
        // Y so the direction is exactly +X (the box halves otherwise tilt
        // the lerp).
        let mut nurse = host_npc(crate::npc::NpcKind::Nurse, 1200.0, 0.0);
        let (_, nh) = nurse.size();
        nurse.y = p.pos.y + p.h * 0.5 - nh * 0.5;
        let mut rng = census();
        nurse_tick(&mut p, Some(&mut nurse), &mut rng);
        assert!(p.active, "outside the latch radius");
        // dir = (1, 0) * 6 = (6, 0); Y floor: max(0, 2) = 2, then ++ = 3.
        // vel = lerp((6,2), (6,3), 0.04) = (6, 2.04).
        assert!((p.vel.x - 6.0).abs() < 1e-4);
        assert!((p.vel.y - 2.04).abs() < 1e-4, "the Y floor + ++ + lerp");
        assert!((p.rot - 6.0 * 0.05).abs() < 1e-5, "the spin");
        assert!(rng.ranges.is_empty(), "the seek (no catch) draws nothing");
    }

    /// `:18140-18163` — `HandleMovement`'s type-584 arm: a blocked move
    /// reflects the blocked axes at -0.75x `lastVelocity`, renormalises by
    /// `last.Length() / velocity.Length()` and spends one `penetrate`
    /// instead of `Kill()` (584 is `tileCollide = true`, `penetrate = 3`).
    #[test]
    fn w4_d11_110_the_syringe_bounces_off_tiles() {
        let mut w = world();
        let i = w.index(110, 50);
        w.tiles[i] = tr_core::tile::Tile { kind: 1, ..Default::default() };
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        // The centred 8x8 collision box (`GetCollisionParams` :20017-20021;
        // ox = (8 - 8) / 2 = 0) flush against the wall at x = 1760: the +8
        // move overlaps it.
        let mut p = proj(584);
        p.pos = Vec2::new(110.0 * 16.0 - p.w, 50.0 * 16.0);
        p.vel = Vec2::new(8.0, 0.0);
        p.penetrate = 3;
        p.syringe_move(&mut w, &mut census(), 0);
        assert!(p.active, "the wall hit does NOT kill the 584");
        // `num17 = last.Length() (8) / velocity.Length() (6)`; the -0.75x
        // reflected X is divided through: 6 / (8 / 6) = 4.5.
        assert!(
            (p.vel.x + 4.5).abs() < 1e-4,
            "the -0.75x renormalised X bounce: {:?}",
            p.vel
        );
        assert_eq!(p.vel.y, 0.0);
        assert_eq!(p.penetrate, 2, "one penetrate spent on the bounce");
        assert!(
            (p.pos.x - (110.0 * 16.0 - p.w - 4.5)).abs() < 1e-4,
            "the reflected step integrates"
        );
        // The `penetrate == 0` death (`:17217`): the fourth contact spends
        // the last penetrate -> the pool's post-update block kills it.
        p.penetrate = 1;
        p.vel = Vec2::new(8.0, 0.0);
        p.pos = Vec2::new(110.0 * 16.0 - p.w, 50.0 * 16.0);
        p.syringe_move(&mut w, &mut census(), 0);
        assert_eq!(p.penetrate, 0, "the fourth contact spends the last penetrate");
        // An unblocked move is the plain `position += velocity` integrate.
        let mut free = proj(584);
        free.pos = Vec2::new(100.0, 100.0);
        free.vel = Vec2::new(3.0, -2.0);
        free.syringe_move(&mut w, &mut census(), 0);
        assert_eq!(free.vel, Vec2::new(3.0, -2.0), "unblocked: velocity unchanged");
        assert_eq!(free.pos, Vec2::new(103.0, 98.0), "unblocked: pos += vel");
        assert_eq!(free.penetrate, 3, "unblocked: no penetrate spent");
    }

    /// A04-0047 — a blocked 584 move runs the `HandleMovement` prologue
    /// (`Projectile.cs:17926-18001`): the `Main.rand.Next(3)` draw, the 484
    /// rolling-cactus cut and (on roll 0) the CrackedBricks cut, then the
    /// 584 bounce (`:18140-18163`); a free move draws and cuts nothing.
    #[test]
    fn a04_0047_syringe_blocked_move_runs_cut_prologue_and_next3() {
        let mut w = world();
        let wall = w.index(110, 50);
        w.tiles[wall] = tr_core::tile::Tile { kind: 1, ..Default::default() };
        w.tiles[wall].flags |= tr_core::tile::FLAG_ACTIVE;
        // The blocked cut box (pos + pre-bounce velocity (6,0)) spans tiles
        // x 109..110, y 49..50: the 484 at (110,49), cracked 481 at (109,49)
        // (the starting box (109,50) stays empty so the wall at (110,50) is
        // the clean blocking face).
        let cactus = w.index(110, 49);
        w.tiles[cactus] = tr_core::tile::Tile { kind: 484, ..Default::default() };
        w.tiles[cactus].flags |= tr_core::tile::FLAG_ACTIVE;
        let cracked = w.index(109, 49);
        w.tiles[cracked] = tr_core::tile::Tile { kind: 481, ..Default::default() };
        w.tiles[cracked].flags |= tr_core::tile::FLAG_ACTIVE;
        let mut p = proj(584);
        p.owner = 0;
        p.friendly = true;
        p.damage = 10;
        p.pos = Vec2::new(110.0 * 16.0 - p.w, 50.0 * 16.0);
        p.vel = Vec2::new(8.0, 0.0);
        p.penetrate = 3;
        let mut rng = census();
        p.syringe_move(&mut w, &mut rng, 0);
        assert_eq!(rng.ranges, vec![(0, 3)], "the blocked move spends Next(3)");
        assert!(!w.tile(110, 49).unwrap().active(), "484 rolling cactus cut");
        assert!(!w.tile(109, 49).unwrap().active(), "cracked bricks cut on roll 0");
        assert!(
            (p.vel.x + 4.5).abs() < 1e-4,
            "the 584 bounce still runs after the prologue"
        );
        // Free move: no Next(3) draw.
        let mut free = proj(584);
        free.owner = 0;
        free.friendly = true;
        free.damage = 10;
        free.pos = Vec2::new(100.0, 100.0);
        free.vel = Vec2::new(3.0, -2.0);
        let mut free_rng = census();
        free.syringe_move(&mut w, &mut free_rng, 0);
        assert!(free_rng.ranges.is_empty(), "a free move draws nothing");
    }

    /// c17732/c17737 — the volley/seek normalisations use XNA's exact
    /// `Vector2.Normalize` sequence (`bow_launch::safe_normalize`: f32
    /// squared sum, f64 sqrt, f32 reciprocal) and the NaN/zero fallback is
    /// `Vector2.UnitY`.
    #[test]
    fn w4_d11_the_direction_normalise_matches_xna() {
        let unit = crate::bow_launch::safe_normalize(Vec2::new(3.0, 4.0), Vec2::ZERO);
        assert_eq!(unit, Vec2::new(0.6, 0.8));
        assert_eq!(
            crate::bow_launch::safe_normalize(Vec2::ZERO, Vec2::ZERO),
            Vec2::ZERO,
            "zero -> the default (the caller's UnitY fallback)"
        );
    }

    /// A05 C0403 — the dust-wired 102 entry spawns real trail bodies
    /// (`trail_539_host`: type 180 pinned to Center, noGravity) and the
    /// pool's off-screen cull (`Dust.cs:102-108`) suppresses the six
    /// NewDust internals on a taken gate; the 574 host gate spawns its
    /// type-242 body carrying the slot velocity at scale 1.5.
    #[test]
    fn a5_c0403_tower_orb_dust_spawns_bodies_and_pool_culls_offscreen() {
        let w = world();
        let ctx = dust_ctx(&w);
        let mut h = host_npc(crate::npc::NpcKind::StardustJellyfishBig, 800.0, 400.0);
        h.old_pos[1] = Vec2::new(800.0, 400.0); // no host drag
        let mut p = proj(539);
        p.pos = Vec2::new(600.0, 400.0);
        let center = slot_center(&p);
        let mut rng = census();
        let mut dust = tr_core::particles::DustPool::new();
        ai_tower_orb_dust(
            &mut p,
            &w,
            Some((0, &h)),
            Some((900.0, 400.0)),
            false,
            0,
            &mut rng,
            &mut dust,
            &ctx,
        );
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 1, "one type-180 body (`:33861`)");
        assert_eq!(active[0].dust_type, 180);
        assert_eq!(active[0].position, center, "pinned to Center");
        assert!(active[0].no_gravity);
        assert_eq!(rng.ranges.len(), 1 + 6, "Next(12) gate + six NewDust internals");

        // Off-screen ctx: the gate still draws Next(12); the culled NewDust
        // spends zero internals and spawns no body.
        let off_ctx = tr_core::particles::SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: Vec2::new(5000.0, 5000.0),
            screen_size: Vec2::new(1280.0, 720.0),
            max_dust_to_draw: 6000,
        };
        let mut p = proj(539);
        p.pos = Vec2::new(600.0, 400.0);
        let mut rng = census();
        let mut dust = tr_core::particles::DustPool::new();
        ai_tower_orb_dust(
            &mut p,
            &w,
            Some((0, &h)),
            Some((900.0, 400.0)),
            false,
            0,
            &mut rng,
            &mut dust,
            &off_ctx,
        );
        assert_eq!(rng.ranges, vec![(0, 12)], "the cull suppresses the internals");
        assert_eq!(dust.slots().iter().filter(|d| d.active).count(), 0);

        // 574 host phase: the Next(10) gate is taken (CensusRng returns min
        // 0) -> one type-242 body pinned to Center, slot velocity = post-
        // accel p.vel, scale 1.5; the host lock still pins timeLeft = 2.
        let hf = host_npc(crate::npc::NpcKind::NebulaFloater, 800.0, 400.0);
        let mut p = proj(574);
        p.pos = Vec2::new(600.0, 400.0);
        p.vel = Vec2::new(1.5, -0.5);
        let center = slot_center(&p);
        let mut rng = census();
        let mut dust = tr_core::particles::DustPool::new();
        ai_tower_orb_dust(
            &mut p,
            &w,
            Some((0, &hf)),
            Some((900.0, 400.0)),
            false,
            0,
            &mut rng,
            &mut dust,
            &ctx,
        );
        let active: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(active.len(), 1, "one type-242 body (`:33893`)");
        assert_eq!(active[0].dust_type, 242);
        assert_eq!(active[0].position, center);
        assert_eq!(active[0].velocity, p.vel, "carries the slot velocity");
        assert_eq!(active[0].scale, 1.5);
        assert!(active[0].no_gravity);
        assert_eq!(p.time_left, 2, "the 574 host lock still runs (`:33830`)");
    }

    /// A05 C0404 — the blocked 582 move runs the shared cut prologue
    /// (`:17926-18001`: 484 walk + unconditional Next(3) + CrackedBricks on
    /// roll 0) and `Collision.HitTiles` dust (`:19568`) before the bounce.
    #[test]
    fn a5_c0404_wrench_blocked_move_runs_cut_prologue_and_hit_tiles() {
        struct RollRng {
            roll: i32,
            ranges: Vec<(i32, i32)>,
            ur: tr_core::UnifiedRandom,
        }
        impl DropRng for RollRng {
            fn next_range(&mut self, min: i32, max: i32) -> i32 {
                self.ranges.push((min, max));
                self.roll.clamp(min, max - 1)
            }
            fn next_float(&mut self) -> f32 {
                0.0
            }
            fn as_unified_random(&mut self) -> Option<&mut tr_core::UnifiedRandom> {
                Some(&mut self.ur)
            }
        }
        fn put(w: &mut World, x: i32, y: i32, kind: u16) {
            let i = w.index(x, y);
            w.tiles[i] = tr_core::tile::Tile { kind, ..Default::default() };
            w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        let mut w = world();
        // Wall column at tile x=110 (px 1760); the 582 probe hits at pos
        // (1744, 800) with vel +6, clipping velocity.x to 2.
        for ty in 49..=52 {
            put(&mut w, 110, ty, 2);
        }
        // The cut box at pos (1744,800) + clipped vel (2,0) covers cols
        // 109..110, rows 49..51: place the 484 and a cracked brick there.
        put(&mut w, 109, 50, 484);
        put(&mut w, 109, 51, 481);
        let mut p = proj(582);
        p.pos = Vec2::new(1744.0, 800.0);
        p.vel = Vec2::new(6.0, 0.0);
        p.friendly = true;
        p.damage = 10;
        p.owner = 0;
        let ctx = dust_ctx(&w);
        let mut dust = tr_core::particles::DustPool::new();
        let mut rng = RollRng {
            roll: 1,
            ranges: Vec::new(),
            ur: tr_core::UnifiedRandom::new(1),
        };
        ai_mechanic_wrench_dust(&mut p, &mut w, None, 0, &mut rng, &mut dust, &ctx);
        assert_eq!(p.vel, Vec2::new(-6.0, 0.0), "the bounce reverses lastVelocity");
        assert_eq!(p.ai[0], 1.0, "the return arms");
        assert!(p.net_update, ":19590");
        assert!(p.wants_sound.is_some(), "the Dig thud");
        assert!(p.wants_cut_kill_drops.iter().any(|k| k.kind == 484), "484 cut");
        assert!(
            w.tile(109, 51).is_some_and(|t| t.active()),
            "roll 1 keeps the cracked brick"
        );
        assert_eq!(rng.ranges.first(), Some(&(0, 3)), "the unconditional Next(3)");
        // HitTiles' tile dust draws and bodies ride the concrete UnifiedRandom
        // stream (`DropRng::as_unified_random`), not the scripted range list.
        assert!(dust.slots().iter().any(|d| d.active), "HitTiles effect dust");

        // Roll 0 cuts the cracked brick too.
        let mut w2 = world();
        for ty in 49..=52 {
            put(&mut w2, 110, ty, 2);
        }
        put(&mut w2, 109, 50, 484);
        put(&mut w2, 109, 51, 481);
        let mut p = proj(582);
        p.pos = Vec2::new(1744.0, 800.0);
        p.vel = Vec2::new(6.0, 0.0);
        p.friendly = true;
        p.damage = 10;
        p.owner = 0;
        let ctx2 = dust_ctx(&w2);
        let mut dust2 = tr_core::particles::DustPool::new();
        let mut rng2 = RollRng {
            roll: 0,
            ranges: Vec::new(),
            ur: tr_core::UnifiedRandom::new(2),
        };
        ai_mechanic_wrench_dust(&mut p, &mut w2, None, 0, &mut rng2, &mut dust2, &ctx2);
        assert!(
            w2.tile(109, 51).is_some_and(|t| !t.active()),
            "roll 0 cuts the 481"
        );
    }
}
