//! W4-d10 — the projectile aiStyles 91-100 census port (the f19 F1 finding
//! included): the nine MISSING styles plus the aiStyle-99 counterweight
//! SUB-arm, ported verbatim from `Projectile.cs` behind the pool's
//! `match data.ai_style` dispatch (`projectile.rs::update`).
//!
//! Census at the task's base (`a725acb0`, in-flight probe: d9/g1/g2/g3 carry
//! no unique commits, f19 is census-only `049cc8e2`):
//!
//! | style | C# arm | kinds (SetDefaults) | port state at base |
//! |-------|--------|---------------------|--------------------|
//! | 91 | inline `AI()` `:33039-33084` | ShadowFlame 496 (`:5692-5704`) | MISSING → this module |
//! | 92 | inline `:33085-33366` | ToxicCloud 511/512/513 (`:5805-5840`), GasTrap 1007 (`:9612-9623`), ChlorophyteClaymoreSporeCloud 1128 (`:10621-10635`) | MISSING → `projectile_ai_91_100` (the 1128 row is d10's keep-one — g2's 229 Kill burst declines the rowless child until this lands, `81c4ab85`; the crosschecks doc) — d10 twin removed, canonical `projectile_ai_clouds::cloud_family_step` |
//! | 93 | inline `:33367-33429` | NailFriendly 514 (`:5841-5850`) | MISSING → this module |
//! | 94 | inline `:33430-33513` | CoinPortal 518 (`:5879-5888`) | MISSING → this module |
//! | 95 | inline `:33514-33553` | ToxicBubble 523 (`:5929-5938`) | MISSING → this module |
//! | 96 | inline `:33554-33581` | IchorSplash 524 (`:5979-5992`) | MISSING → this module |
//! | 97 | inline `:33582-33686` | FlyingPiggyBank 525 (`:5993-6001`) | MISSING → this module |
//! | 98 | inline `:33687-33708` | CultistBossParticle 526 (`:6002-6010`) | MISSING → this module |
//! | 99 | `AI_099_1_Counterweights` `:68423-68775` (gate `:33709-33712`) + `AI_099_2_Yoyos` `:68777+` (gate `:33713-33716`) | yoyos 534/541-555/562-564/603/999; counterweights 556-561/1079 (`:6124-6133`) | yoyo half LANDED (`projectile.rs::ai_yoyo`); counterweight sub-arm MISSING (f19 F1) → this module |
//! | 100 | `AI_100_Medusa` `:45265-45428` (gate `:33717-33720`) | MedusaHead 535 (`:6134-6146`) | MISSING → this module |
//!
//! Spawn-source censuses (the DOC-SWEEP, `docs/research/166-projectile-ai-
//! 91-100-docsweep.md`): the 94 CoinPortal 518 spawns from the POT break
//! (`WorldGen.SpawnThingsFromPot` `:57176-57182`, the luck-0 arm — NOT the
//! Coin Gun 905, which fires the coin shot 158); the 97 FlyingPiggyBank 525
//! spawns from the Money Trough 3213 (`Item.cs:28981` `shoot = 525`, the
//! generic `fire_non_ammo_shot` use-arm — NOT the Void Vault 4076); the 98
//! CultistBossParticle 526 spawns from the CultistTablet 437 (aiStyle 83,
//! `NPC.cs:36863/:36874/:36885` — NOT the boss 439/aiStyle 84 c1 ports).
//! The tablet arm is CLAIMED: W4-d31 (`task/W4-d31-npc-ai-styles-75-83`,
//! `a31ff86e`) ported it as unwired `npc_ai_style83.rs` (the 526 payloads
//! ride `Style83Out.shots` as `HostileShotAi`), and W4-d40
//! (`7fec14aa`) landed the 437/438 SetDefaults rows. The activation
//! contract (the 526 producer→consumer composition + the drain's
//! owner/friendly re-pin d10 owes at merge):
//! `docs/research/166-projectile-ai-91-100-docsweep.md` §98.
//!
//! RNG contract (the `UpdateProjectiles` stream, `Main.cs:17775-17777`):
//! every EXPLICIT `Main.rand` draw at the call sites stays, in the C#'s
//! order; the dust BODIES are skipped (no draw layer wired here) and the
//! `Dust.NewDust*` internal rolls go with the dust pool (ANALYSIS "Dust &
//! gore", the `projectile_ai_misc` precedent) — except the type-514 nail
//! `Kill()` arm, whose `Dust.NewDust` internals are replayed in `nail_kill`
//! (`:77998-78022`; c17860). `RotatedByRandom`
//! (`Utils.cs:1777-1780`) is TWO `NextDouble` draws — mapped onto
//! `next_float` (one Sample() per draw either way, the ai067_b convention),
//! except the aiStyle-94 angles (`Projectile.cs:33480`, `:33504`), which
//! keep the f64 draws (`next_double`) and the double cos/sin spin cast to
//! f32 (`Utils.cs:1744-1753`).
//! Per style:
//! - 91: ZERO draws — the dust loop (`:33068-33083`) rolls only NewDust
//!   internals.
//! - 92: the 1128 first-tick `Next(projFrames[type])` frame roll
//!   (`:33092`); the GasTrap particle broadcast (`:33101-33105`) is the
//!   particle-layer skip — `Spawn_GasTrap`'s internals
//!   (`ParticleOrchestrator.cs:2911-2953`) go with the unported particle
//!   pool, the `Dust.NewDust` body convention.
//! - 93: the NPC-death release's TWO `Next(-100, 101)` draws (`:33411`).
//!   The `Kill()` type-514 arm (`:77998-78035`) replays its `Dust.NewDust`
//!   internals in `nail_kill` (10× dust 31 = 6 draws each, then 6×: two
//!   dust 6 = 7 draws each [`Dust.cs:221-226`], the explicit `Next(2)`
//!   gate and the taken branch's third dust 6); the dust bodies stay the
//!   kill-dust skip (the Item14 cue queues via `wants_sound`).
//! - 94: the tick-40 `Next(3)` cadence pick (`:33452`); the coin drop's
//!   `RotatedByRandom(2π)` pair + the `NextFloat` speed (`:33480`) — the
//!   explicit velocity skips `Item.NewItem`'s scatter pair
//!   (`Item.cs:49738-49741`) and `prefix: 0` rolls nothing, so the drop
//!   request is stream-neutral at the drain; the tail dust gate's
//!   `Next(3)` (`:33500`) + the taken branch's `RotatedByRandom(2π)` pair
//!   (`:33504`).
//! - 95: ZERO draws in the AI; the `Kill()` burst (`:74640-74654`) is the
//!   pool-wide kill-dust skip.
//! - 96: the 2-iteration dust gate's `Next(3)` per iteration (`:33563`).
//! - 97: ZERO draws.
//! - 98: the 2-dust loop's `NextFloat` scale per dust (`:33706`).
//! - 99 counterweight: ZERO draws (the machine is pure maths; the
//!   magicString clone spawn `:68685` is a `NewProjectile` — stream-neutral
//!   like every spawn, the ghost twin's ai0 = −2 seeds no roll).
//! - 100: ZERO draws in the AI body; the fire window's per-scatter-ray
//!   `Next(4)` + `RotatedByRandom` pair + `NextFloat` (`:45399`) are rolled
//!   by the pool AFTER the top-3 strike rays' `Damage()` walks — the C#
//!   order (`:45373-45387` strikes, then `:45396-45401` scatter).
//! - shared (A04-0028): every `flag` blocked move of the movement wrappers
//!   (`shadowflame_move`, `nail_move`, `toxic_bubble_move`,
//!   `ichor_splash_move`, `counterweight_move`) runs
//!   `blocked_move_cut_prologue` (`Projectile.cs:17926-18001`): the 484
//!   walk, the unconditional `Next(3)` draw, then on 0 the CrackedBricks
//!   walk.
//!
//! Documented deviations (the module-wide folds, ANALYSIS "W4-d10"):
//! - `Lighting.AddLight` (`:33512`, `:45408`) — no per-tick AI light layer
//!   (the `proj_lights.rs` frame feed is the SetDefaults `light` slice).
//! - the yoyoString/magicString accessory grants are LIVE (W4-d10 — the
//!   M3-EQUIP-3 yoyo lane: `Player.yoyo_string`/`magic_string` ride
//!   `YoyoInputs`; the counterweight radius +25%+10 `:68451-68454` and the
//!   ghost split `:68679-68687` read them). The `counterWeight`/`yoyoGlove`
//!   equip-gate SPAWN lane is LIVE too (W4-d10 — `Player.Counterweight`
//!   `Player.cs:12356-12415` as `counterweight_spawn`, called from the
//!   PVE walk's `:13272` yoyo arm + the `:12826` 604-beam arm; the bag's
//!   kind roll `:14716-14726`/`:14740-14750` rides the `UpdatePlayers`
//!   stage stream in `player.rs::apply_equip_functional`, the ResetEffects
//!   clears re-roll it per tick — the spawn lane itself draws ZERO).
//! - `Main.player[owner].deadMansSweater` (`ApplyBuffTo` `:12337-12344`) is
//!   wired (F4-13): the gas trap's player buff time halves under the sweater.
//! - `CurrentFrameFlags.HadAnActiveInteractableProjectile` (`:33623`) and
//!   the piggy bank's container UI (`TryGetContainerIndex` `:80567`) have
//!   no port consumer.
//! - the 535's rays are the aiStyle-101 kind 536 — d11's claim (`6aca9b7f`
//!   landed the row + arm); until the merge the ray spawns decline
//!   (`spawn_with_data`'s no-row no-op) and the Medusa Head deals no damage.
//!   The composition is verified (the key link + the strike walk + the
//!   scatter rolls); the keep-one drop-hunk is EXECUTED (W4-d10): d10's
//!   duplicate `MEDUSA_HEAD_RAY` const is removed, the dispatch spawns
//!   through the LITERAL 536 and the s100 row witness is re-pinned to
//!   d11's landed shape (the post-merge pin, WRITTEN NOT RUN —
//!   `docs/research/165-projectile-ai-91-100-crosschecks.md` §2).
//! - `hide` (1007) / `drawLayer` / `usesOwnerLight` (535) have no port
//!   slot fields — draw-layer state, the module doc convention.
//!
//! CODE-ONLY MODE (W4-d10): the witness tests at the bottom are WRITTEN
//! NOT RUN.

use glam::Vec2;
use tr_core::World;
use tr_core::loot::DropRng;
use tr_core::particles::{DustPool, SpawnCtx};

use crate::npc::Npc;
// The later styles' scans share these helpers (93/99/100); the wave lands
// one style per commit, so the early commits carry the unused seams.
#[allow(unused_imports)]
use crate::projectile::{
    Projectile, can_hit, chaseable, npc_center, proj_frames, safe_normalize,
};

/// `AI()`'s aiStyle-91 arm (`Projectile.cs:33039-33084`) — the Shadowflame
/// Hex Doll's flame (496). The center-preserving scale shrink (the box is
/// `(int)(20·scale)` square), the localAI[0] fade ramp (0.01 below 0.1,
/// 0.025 above — the DOUBLE comparison `(double)localAI[0] < 0.1`), the
/// 0.95 kill, the ai-driven 1.5 accel with the 16 cap and the 1.05 ai
/// growth. The dust loop (`:33068-33083`) feeds only skipped NewDust
/// bodies — ZERO draws by construction.
pub(crate) fn ai_shadowflame(p: &mut Projectile) {
    // `:33041-33046` — the center latch, the scale, the int-truncated box,
    // the position re-anchor (`width / 2` is the C# INT division).
    let center = Vec2::from(p.center());
    p.scale = 1.0 - p.local_ai[0];
    p.w = (20.0 * p.scale) as i32 as f32;
    p.h = p.w;
    p.pos.x = center.x - (p.w as i32 / 2) as f32;
    p.pos.y = center.y - (p.h as i32 / 2) as f32;
    // `:33047-33054` — the fade ramp.
    if p.local_ai[0] < 0.1 {
        p.local_ai[0] += 0.01;
    } else {
        p.local_ai[0] += 0.025;
    }
    // `:33055-33058` — the 0.95 kill.
    if p.local_ai[0] >= 0.95 {
        p.kill_time_left = p.time_left;
        p.active = false;
        p.time_left = 0;
    }
    // `:33059-33065` — the ai accel + the 16 cap.
    p.vel.x += p.ai[0] * 1.5;
    p.vel.y += p.ai[1] * 1.5;
    if p.vel.length() > 16.0 {
        p.vel = p.vel.normalize() * 16.0;
    }
    // `:33066-33067` — the ai growth.
    p.ai[0] *= 1.05;
    p.ai[1] *= 1.05;
    // `:33068-33083` — the scale<1 dust loop: `(float)num < scale * 10f`
    // iterations of NewDust 27 — the bodies and their internal rolls are
    // the dust-layer skip; the loop writes no slot state.
}

/// The 496's `HandleMovement` blocked-move arm (`Projectile.cs:18727-18751`):
/// per axis, a blocked move with `|velocity| < 1` reverses off the
/// pre-collision velocity, a harder one KILLS. The free move and the
/// post-arm `UpdatePosition` integrate (`:20466` — the 496 is not on the
/// skip list); the collision box is the 10×10 `GetCollisionParams` slice
/// (`:19977-19981`), centered (`resizeAnchor` 0.5), and the collision core
/// is the shared [`handle_movement_slice`] (the hoik sub-step sweep + slope
/// pass, c17856).
pub(crate) fn shadowflame_move(
    p: &mut Projectile,
    world: &mut World,
    local_owner: u8,
    rng: &mut dyn DropRng,
) {
    let old_pos = p.pos; // A04-0005 — the `:17023` latch before HandleMovement
    if !p.tile_collide {
        // `:17490` gate closed — `UpdatePosition` integrates the wet
        // capture while wet, else the velocity.
        let free_disp = crate::projectile_wet::free_move_velocity(p);
        p.pos += free_disp;
        p.park_tail_switch(old_pos, false);
        p.direction = if p.vel.x < 0.0 { -1 } else { 1 };
        return;
    }
    let last = p.vel;
    // `:17601-17910` — the shared HandleMovement collision slice (hoik
    // sub-step sweep + slope pass).
    let (flag, wet_vel, hoik_ran) = handle_movement_slice(p, world, true);
    if flag {
        // A04-0028 — `:17926-18001` the blocked-move tile-cut prologue runs
        // before the 496 arm (`:18727-18751`).
        blocked_move_cut_prologue(p, world, local_owner, rng);
    }
    // `:18729-18739` — the X axis.
    if p.vel.x != last.x {
        if p.vel.x.abs() < 1.0 {
            p.vel.x = -last.x;
        } else {
            p.kill_time_left = p.time_left;
            p.active = false;
            p.time_left = 0;
        }
    }
    // `:18740-18750` — the Y axis (the C# runs it even after the X kill).
    if p.vel.y != last.y {
        if p.vel.y.abs() < 1.0 {
            p.vel.y = -last.y;
        } else {
            p.kill_time_left = p.time_left;
            p.active = false;
            p.time_left = 0;
        }
    }
    // `UpdatePosition` (`:20466`) + `AutomaticallyChangesDirection`
    // (`:17292-17299`, called at `:17026` — aiStyle 91 is not excluded).
    p.pos += if p.wet { wet_vel.unwrap_or(p.vel) } else { p.vel };
    p.park_tail_switch(old_pos, hoik_ran);
    p.direction = if p.vel.x < 0.0 { -1 } else { 1 };
}

/// `AI()`'s aiStyle-93 arm (`Projectile.cs:33367-33429`) — the Nail Gun's
/// nail (514). The alpha fade (−25, floor 0), the 18 fall cap, the free
/// state's 20-tick hover then the 0.1 gravity + 0.992 X decay with the
/// atan2+1.57 tilt; the stuck state (`ai[0] < 0`, the victim index
/// `-ai[0]-1`) re-anchors to the NPC's center every tick, releases on the
/// NPC's death (`:33406` — `!active || life < 0`) with TWO `Next(-100, 101)`
/// draws + the 6-speed normalize,
/// and the 90-tick stuck fuse kills. `ai[0] == 2` is the death-blast
/// state (`Kill()` `:78032`) — it rides the else arm's anchor read with
/// index −3 (the C#'s own out-of-range read; the port guards it to the
/// release, the documented fold — the blast's Damage() runs in the kill
/// hook before any AI tick sees the state).
pub(crate) fn ai_nail(p: &mut Projectile, npcs: &[Npc], rng: &mut dyn DropRng) {
    // `:33369-33376` — the alpha fade.
    if p.alpha > 0 {
        p.alpha -= 25;
        if p.alpha <= 0 {
            p.alpha = 0;
        }
    }
    // `:33377-33380` — the fall cap.
    if p.vel.y > 18.0 {
        p.vel.y = 18.0;
    }
    // `:33381-33390` — the free flight: the 20-tick hover, then gravity.
    if p.ai[0] == 0.0 {
        p.ai[1] += 1.0;
        if p.ai[1] > 20.0 {
            p.vel.y += 0.1;
            p.vel.x *= 0.992;
        }
        p.rot = p.vel.y.atan2(p.vel.x) + 1.57;
        return;
    }
    // `:33392` — every non-free state flies through tiles.
    p.tile_collide = false;
    if p.ai[0] == 1.0 {
        // `:33393-33397` — the wall-stuck brake.
        p.vel *= 0.6;
    } else {
        // `:33398-33419` — the NPC anchor. The C# reads
        // `Main.npc[(int)(0f - ai[0]) - 1]` and anchors FIRST, then tests
        // the death; the port guards the index (the ai[0]==2 blast
        // state's −3 read never reaches the AI — Kill() deactivates at
        // its tail — the documented fold).
        let idx = (0.0 - p.ai[0]) as i32 - 1;
        let anchor = npcs.get(idx.max(0) as usize).filter(|_| idx >= 0);
        if let Some(n) = anchor {
            // `:33403-33405` — the anchor write runs even for a dead NPC
            // (the C# order: position first, the death test after).
            let (ncx, ncy) = n.center();
            p.pos = Vec2::new(ncx, ncy) - p.vel;
            p.pos.x -= (p.w as i32 / 2) as f32;
            p.pos.y -= (p.h as i32 / 2) as f32;
        }
        // `:33406` — `!active || life < 0`. The port's Npc has no `active`
        // flag: the model is `active = hp > 0`, `life = hp`
        // (`world_sim/npcs.rs` `active: n.hp > 0`), so the C# predicate is
        // `hp <= 0 || hp < 0` ⇒ `hp <= 0` (c17858: the active-at-life-0
        // state is not representable in the hp-only model).
        let alive = anchor.is_some_and(|n| n.hp > 0);
        if !alive {
            // `:33406-33415` — the release: tileCollide back on, the
            // free state re-armed at the hover boundary, the random
            // 6-speed kick. TWO Next(-100, 101) draws, X then Y.
            p.tile_collide = true;
            p.ai[0] = 0.0;
            p.ai[1] = 20.0;
            let x = rng.next_range(-100, 101) as f32;
            let y = rng.next_range(-100, 101) as f32;
            let v = Vec2::new(x, y);
            p.vel = safe_normalize(v) * 6.0;
            p.net_update = true;
        } else if let Some(n) = anchor {
            // `:33416-33419` — the (width+height)/3 INT-division
            // speed cap's 0.99 decay.
            let (nw, nh) = n.size();
            if p.vel.length() > ((nw as i32 + nh as i32) / 3) as f32 {
                p.vel *= 0.99;
            }
        }
    }
    // `:33421-33428` — the stuck fuse (every non-free state).
    if p.ai[0] != 0.0 {
        p.ai[1] += 1.0;
        if p.ai[1] > 90.0 {
            p.kill_time_left = p.time_left;
            p.active = false;
            p.time_left = 0;
        }
    }
}

/// The nail's movement: `HandleMovement`'s blocked-move aiStyle-93 arm
/// (`Projectile.cs:18836-18849`) — a blocked move re-arms the wall-stuck
/// state (`ai[0]=1`, `ai[1]=0`, tileCollide off, the position steps once,
/// the velocity restores to the pre-collision direction at speed 3). The
/// collision box is the 4×4 `GetCollisionParams` slice (`:19982-19986`),
/// and the collision core is the shared [`handle_movement_slice`] (the hoik
/// sub-step sweep + slope pass, c17856).
/// `UpdatePosition` (`:20456`) SKIPS the integrate while stuck
/// (`aiStyle == 93 && ai[0] < 0`); the free/wall states integrate.
pub(crate) fn nail_move(
    p: &mut Projectile,
    world: &mut World,
    local_owner: u8,
    rng: &mut dyn DropRng,
) {
    let old_pos = p.pos; // A04-0005 — the `:17023` latch before HandleMovement
    let last = p.vel;
    let mut hoik_ran = false;
    let mut wet_disp: Option<Vec2> = if p.wet {
        Some(p.wet_capture.unwrap_or(p.vel))
    } else {
        None
    };
    if p.tile_collide {
        let (flag, wd, ran) = handle_movement_slice(p, world, true);
        hoik_ran = ran;
        wet_disp = wd;
        if flag {
            // A04-0028 — `:17926-18001` the blocked-move tile-cut prologue
            // runs before the aiStyle-93 arm (`:18836-18849`).
            blocked_move_cut_prologue(p, world, local_owner, rng);
        }
        if p.vel != last {
            // `:18838-18848` — the wall-stuck re-arm.
            p.ai[1] = 0.0;
            p.ai[0] = 1.0;
            p.net_update = true;
            p.tile_collide = false;
            p.pos += p.vel;
            p.vel = safe_normalize(last) * 3.0;
        }
    }
    // `UpdatePosition` (`:20456-20466`): the stuck nail holds position; the
    // integrate adds `wetVelocity` while wet, else the (arm-modified)
    // `velocity`.
    if !(p.ai[0] < 0.0) {
        let disp = wet_disp.unwrap_or(p.vel);
        p.pos += disp;
    }
    p.park_tail_switch(old_pos, hoik_ran);
    // `AutomaticallyChangesDirection` (`:17292-17299` — 93 not excluded).
    p.direction = if p.vel.x < 0.0 { -1 } else { 1 };
}

/// The nail's `Kill()` blast (`Projectile.cs:77998-78035`): the Item14
/// cue (`:78000`); the 10×dust-31 and 6×(two type-6 dusts + `Next(2)`
/// third) dust loops (`:78001-78022`) are owned by the death-dust lane's
/// `514` arm (`projectile_death_dust.rs`, the single dust + draw pass),
/// so this hook spends no rng. The local-owner arm resizes to
/// 112×112 centred, `penetrate = -1`, `ai[0] = 2` and runs `Damage()`
/// through the box (the pool's `damage_pve_boxed` seam — the caller runs it
/// when this returns true). Returns true when the resize fired.
pub(crate) fn nail_kill(p: &mut Projectile, _rng: &mut dyn DropRng, local_owner: u8) -> bool {
    if p.kind != 514 {
        return false;
    }
    // `:78000` — the Item14 cue at base.position.
    p.wants_sound = Some((2, 14, p.pos.x, p.pos.y, 0.0, 1.0));
    // `:78001-78022` — the dust loops are the death-dust lane's `514`
    // arm (`projectile_death_dust.rs`); this hook spends no rng.
    // `:78023-78034` — the owner-gated blast resize (the pool simulates
    // local-owned slots; the gate stays explicit for the 255 hostile case).
    if p.owner != local_owner {
        return false;
    }
    p.penetrate = -1;
    let cx = p.pos.x + (p.w as i32 / 2) as f32;
    let cy = p.pos.y + (p.h as i32 / 2) as f32;
    p.w = 112.0;
    p.h = 112.0;
    p.pos = Vec2::new(cx - 56.0, cy - 56.0);
    p.ai[0] = 2.0;
    true
}

/// `AI()`'s aiStyle-94 arm (`Projectile.cs:33430-33513`) — the Coin Gun's
/// portal (518). The 4-tick frame machine (wraps at `projFrames[518]` = 4,
/// `Main.cs:8772`), the five-phase age machine: 0-40 the fade-in (alpha
/// −5 floor 0, the 0.85 decay, the tick-40 `Next(3)` cadence pick
/// 10/15/30), 41-60 the hold (velocity zero), 61-210 the coin fountain
/// (every `ai[1]` ticks one gold coin 73 with the explicit
/// `RotatedByRandom(2π)` velocity — NewItem's two scatter ints then TWO
/// NextDouble + one NextFloat, the drop request rides `wants_coin_drop`),
/// 211+ the fade-out (scale
/// −1/30, alpha +15, the 240 kill). The tail dust gate (`Next(3)` +
/// the taken branch's `RotatedByRandom(2π)` pair + `Dust.NewDust`'s six
/// internal draws) runs every tick; the
/// `Lighting.AddLight` (`:33509-33512`) is the light-layer skip.
pub(crate) fn ai_coin_portal(
    p: &mut Projectile,
    rng: &mut dyn DropRng,
    world: &World,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
) {
    // `:33432-33439` — the frame machine.
    p.frame_counter += 1;
    if p.frame_counter >= 4 {
        p.frame_counter = 0;
        p.frame += 1;
        if p.frame >= proj_frames(p.kind) as i32 {
            p.frame = 0;
        }
    }
    // `:33440-33499` — the age machine.
    p.ai[0] += 1.0;
    if p.ai[0] <= 40.0 {
        p.alpha -= 5;
        if p.alpha < 0 {
            p.alpha = 0;
        }
        p.vel *= 0.85;
        if p.ai[0] == 40.0 {
            p.net_update = true;
            // `:33452-33463` — the cadence pick.
            match rng.next_range(0, 3) {
                0 => p.ai[1] = 10.0,
                1 => p.ai[1] = 15.0,
                2 => p.ai[1] = 30.0,
                _ => {}
            }
        }
    } else if p.ai[0] <= 60.0 {
        p.vel = Vec2::ZERO;
        if p.ai[0] == 60.0 {
            p.net_update = true;
        }
    } else if p.ai[0] <= 210.0 {
        // `:33476-33481` — the coin fountain (`netMode != 1` folds open).
        p.local_ai[0] += 1.0;
        if p.local_ai[0] >= p.ai[1] {
            p.local_ai[0] = 0.0;
            // `Item.NewItem(..., (int)Center.X, (int)Center.Y, 0, 0, 73)`
            // — the 0×0 box's centre is the truncated slot centre
            // (`Item.cs:49651`). The call passes NO velocity, so NewItem's
            // gravity arm draws the two scatter ints (`Item.cs:41941-41942`:
            // `Next(-30,31)` X then `Next(-40,-15)` Y) before the handoff;
            // they are discarded because `:33480` overwrites the velocity.
            let _ = rng.next_range(-30, 31);
            let _ = rng.next_range(-40, -15);
            // The explicit velocity (`Projectile.cs:33480`):
            // `UnitY.RotatedByRandom(6.2831854820251465) * (3,2)
            //  * (NextFloat*0.5+0.5) - UnitY` — TWO NextDouble scaled by
            // the f32 2π literal (`Utils.cs:1777-1780`), the double
            // cos/sin cast to f32 (`Utils.cs:1744-1753`), then ONE
            // NextFloat (the speed), the C#'s left-to-right operand order.
            let (cx, cy) = p.center();
            let a = rng.next_double() * 6.2831854820251465
                - rng.next_double() * 6.2831854820251465;
            let speed = rng.next_float() * 0.5 + 0.5;
            let v = crate::bow_launch::rotated_by(Vec2::Y, a)
                * Vec2::new(3.0, 2.0)
                * speed
                - Vec2::Y;
            p.wants_coin_drop = Some((cx as i32 as f32, cy as i32 as f32, v.x, v.y));
        }
        if p.ai[0] == 210.0 {
            p.net_update = true;
        }
    } else {
        // `:33487-33499` — the fade-out.
        p.scale -= 1.0 / 30.0;
        p.alpha += 15;
        if p.ai[0] == 239.0 {
            p.net_update = true;
        }
        if p.ai[0] == 240.0 {
            p.kill_time_left = p.time_left;
            p.active = false;
            p.time_left = 0;
        }
    }
    // `:33500-33508` — the tail dust gate: the Next(3) ALWAYS draws; the
    // taken branch's `UnitY.RotatedByRandom(6.2831854820251465)` pair
    // (`:33504`) and the `Dust.NewDust(..., 0, 0, 246)` six internal draws
    // (`:33505`) ride the live emitter (c19019).
    if p.alpha < 90 && rng.next_range(0, 3) == 0 {
        let mut d = crate::projectile_dust::ProjDust {
            pool: &mut *dust,
            ctx: dust_ctx,
            rng: &mut *rng,
        };
        crate::projectile_dust::style94_coin_portal_spark_518(p, world, &mut d);
    }
    // `:33509-33512` — Lighting.AddLight: the light-layer skip (module doc).
}

/// `Dust.NewDust`'s internal `Main.rand` draws are no longer replayed here
/// (the kill dust loops of 523/514 are owned by `projectile_death_dust.rs`,
/// which spawns the bodies with the same internals).

/// `AI()`'s aiStyle-95 arm (`Projectile.cs:33514-33553`) — the Toxic
/// Flask's bubble (523). The 3-tick fade-in (localAI[0] counts to 2, then
/// alpha −20 floors at 100), the 30-tick launch hold then the −0.05 rise
/// (cap −8) + 0.98 X decay, the vx·0.1 tilt, the wet arm's 0.98 fall decay
/// + −0.2 buoyancy + 0.94 X decay. ZERO draws — the arm is pure maths.
/// The `wet` read is the port's one-tick-lag snapshot (the bobber
/// precedent, ANALYSIS "Fishing rod").
pub(crate) fn ai_toxic_bubble(p: &mut Projectile) {
    // `:33516-33527` — the fade-in.
    if p.local_ai[0] > 2.0 {
        p.alpha -= 20;
        if p.alpha < 100 {
            p.alpha = 100;
        }
    } else {
        p.local_ai[0] += 1.0;
    }
    // `:33528-33539` — the launch hold then the rise.
    if p.ai[0] > 30.0 {
        if p.vel.y > -8.0 {
            p.vel.y -= 0.05;
        }
        p.vel.x *= 0.98;
    } else {
        p.ai[0] += 1.0;
    }
    // `:33540` — the tilt.
    p.rot = p.vel.x * 0.1;
    // `:33541-33552` — the wet arm.
    if p.wet {
        if p.vel.y > 0.0 {
            p.vel.y *= 0.98;
        }
        if p.vel.y > -8.0 {
            p.vel.y -= 0.2;
        }
        p.vel.x *= 0.94;
    }
}

/// A04-0028 — `HandleMovement`'s blocked-move tile-cut prologue
/// (`Projectile.cs:17926-18001`), the shared prelude of the `if (flag)`
/// block: the 484 rolling-cactus walk on every blocked move, then the
/// unconditional `Main.rand.Next(3)` draw (the first `&&` operand) and the
/// CrackedBricks (481-483) walk on a 0 roll. The
/// `owner == local_owner && CanCutTiles() && (friendly || hostile) &&
/// damage > 0` gate lives in `cut_tiles_in_flight_box` (`CanCutTiles` is
/// true for every served aiStyle 91-100 kind: 91/93/95/96/99 are not on
/// the `:15342` refusal list). `p.pos`/`p.vel` are the post-collision
/// values the C# box reads.
pub(crate) fn blocked_move_cut_prologue(
    p: &mut Projectile,
    world: &mut World,
    local_owner: u8,
    rng: &mut dyn DropRng,
) {
    crate::projectile_ai_falling::cut_tiles_in_flight_box(p, world, local_owner, rng, false);
    let cut_roll = rng.next_range(0, 3);
    if cut_roll == 0 {
        crate::projectile_ai_falling::cut_tiles_in_flight_box(p, world, local_owner, rng, true);
    }
}

/// `HandleMovement`'s collision slice (`Projectile.cs:17483-17915`) for the
/// non-pet, `!correctSlopeCollision` kinds here (523, 524, 556-561/1079):
/// the wet arm (`:17626-17713`) or the dry `TileCollision` + hoik sub-step
/// loop (`:17716-17862`) / single pass (`:17863-17910`), the slope passes
/// (`:17759-17801`, `:17819-17861`, `:17866-17909`), the `:17811-17818`
/// last-velocity snap and the `:17912-17915` `flag` (velocity change OR any
/// slope position/velocity shift). `p.vel` holds the post-collision
/// velocity, `p.pos` the slope-adjusted position; returns `(flag, wet_vel)`
/// for the caller's blocked-move arm and `UpdatePosition` integrate
/// (`wet ? wetVelocity : velocity`, `:20454-20467`).
pub(crate) fn handle_movement_slice(p: &mut Projectile, world: &World, flag6: bool) -> (bool, Option<Vec2>, bool) {
    // A04-0005 — `flag2` (`Projectile.cs:17802`): true once the hoik sub-step
    // loop runs; the caller passes it to `Projectile::park_tail_switch` after
    // the `UpdatePosition` integrate for the `:19879-19884` tail plate scan.
    let mut hoik_ran = false;
    let last = p.vel;
    let (w, h, ox, oy) = p.collision_params();
    let mut vector = Vec2::new(p.pos.x + ox, p.pos.y + oy);
    let mut velocity = p.vel;
    let mut flag = false;
    let mut wet_vel: Option<Vec2> = None;
    if p.wet {
        // `:17626-17713` — the wet arm: one full-velocity `TileCollision`
        // pass, the `wetVelocity` drag with the changed-axis restore, then
        // the `!correctSlopeCollision` slope pass (both axes; no aiStyle 137).
        let before = velocity;
        let tc = crate::collision::tile_collision(
            world,
            [vector.x, vector.y],
            [velocity.x, velocity.y],
            w,
            h,
            flag6,
            flag6,
        );
        velocity = Vec2::new(tc.vel[0], tc.vel[1]);
        let f = crate::projectile_wet::wet_factor(p).unwrap_or(0.5);
        let mut wv = velocity * f;
        if velocity.x != before.x {
            wv.x = velocity.x;
        }
        if velocity.y != before.y {
            wv.y = velocity.y;
        }
        wet_vel = Some(wv);
        let sc = crate::collision::slope_collision(
            world,
            [vector.x, vector.y],
            [velocity.x, velocity.y],
            w,
            h,
            true,
        );
        if vector.x != sc.pos[0]
            || vector.y != sc.pos[1]
            || velocity.x != sc.vel[0]
            || velocity.y != sc.vel[1]
        {
            flag = true;
        }
        let delta = p.pos - vector;
        vector = Vec2::new(sc.pos[0], sc.pos[1]);
        p.pos = vector + delta;
        velocity = Vec2::new(sc.vel[0], sc.vel[1]);
    } else {
        // `:17716-17724` — `num2 = Clamp(Min(colWidth, colHeight), 3, 16)`.
        let num2 = (w.min(h) as i32).clamp(3, 16) as f32;
        if velocity.length() > num2 {
            // `:17725-17862` — the hoik sub-step loop + per-step slope pass.
            let probe = crate::collision::tile_collision(
                world,
                [vector.x, vector.y],
                [velocity.x, velocity.y],
                w,
                h,
                flag6,
                flag6,
            );
            let mut num3 = velocity.length();
            let mut dir = crate::projectile::safe_normalize(velocity);
            if probe.vel[1] == 0.0 {
                dir.y = 0.0;
            }
            let mut zero = Vec2::ZERO;
            let mut steps = 0;
            while num3 > 0.0 {
                steps += 1;
                if steps > 300 {
                    break;
                }
                // A04-0005 — `:17748` `vector9 = vector` (the pre-step box).
                let vector9 = vector;
                let num6 = num3.min(num2);
                num3 -= num6;
                let chunk = dir * num6;
                let tc = crate::collision::tile_collision(
                    world,
                    [vector.x, vector.y],
                    [chunk.x, chunk.y],
                    w,
                    h,
                    flag6,
                    flag6,
                );
                let v11 = Vec2::new(tc.vel[0], tc.vel[1]);
                vector += v11;
                velocity = v11;
                let sc = crate::collision::slope_collision(
                    world,
                    [vector.x, vector.y],
                    [velocity.x, velocity.y],
                    w,
                    h,
                    true,
                );
                if vector.x != sc.pos[0]
                    || vector.y != sc.pos[1]
                    || velocity.x != sc.vel[0]
                    || velocity.y != sc.vel[1]
                {
                    flag = true;
                }
                let delta = p.pos - vector;
                vector = Vec2::new(sc.pos[0], sc.pos[1]);
                p.pos = vector + delta;
                velocity = Vec2::new(sc.vel[0], sc.vel[1]);
                // A04-0005 — `:17802-17806`: `flag2 = true`; the per-step
                // `Collision.SwitchTiles(..., 4)` for the local owner, a moved
                // box and `!flag4` (`ForcePlateDetection` not false). Parked
                // for the world-sim drain (the boulder/kite precedent).
                hoik_ran = true;
                if p.owner == p.local_owner
                    && vector != vector9
                    && !crate::projectile_ai_boulder::force_plate_detection_false(p.kind)
                {
                    p.wants_boulder_switches.push((
                        vector.x,
                        vector.y,
                        vector9.x,
                        vector9.y,
                        w as i32,
                        h as i32,
                        4,
                    ));
                }
                zero += velocity;
            }
            velocity = zero;
            // `:17811-17818` — the last-velocity snap.
            if (velocity.x - last.x).abs() < 0.0001 {
                velocity.x = last.x;
            }
            if (velocity.y - last.y).abs() < 0.0001 {
                velocity.y = last.y;
            }
            // `:17819-17861` — the post-loop slope pass.
            let sc = crate::collision::slope_collision(
                world,
                [vector.x, vector.y],
                [velocity.x, velocity.y],
                w,
                h,
                true,
            );
            if vector.x != sc.pos[0]
                || vector.y != sc.pos[1]
                || velocity.x != sc.vel[0]
                || velocity.y != sc.vel[1]
            {
                flag = true;
            }
            let delta = p.pos - vector;
            vector = Vec2::new(sc.pos[0], sc.pos[1]);
            p.pos = vector + delta;
            velocity = Vec2::new(sc.vel[0], sc.vel[1]);
        } else {
            // `:17863-17910` — the single collision + slope pass.
            let tc = crate::collision::tile_collision(
                world,
                [vector.x, vector.y],
                [velocity.x, velocity.y],
                w,
                h,
                flag6,
                flag6,
            );
            velocity = Vec2::new(tc.vel[0], tc.vel[1]);
            let sc = crate::collision::slope_collision(
                world,
                [vector.x, vector.y],
                [velocity.x, velocity.y],
                w,
                h,
                true,
            );
            if vector.x != sc.pos[0]
                || vector.y != sc.pos[1]
                || velocity.x != sc.vel[0]
                || velocity.y != sc.vel[1]
            {
                flag = true;
            }
            let delta = p.pos - vector;
            vector = Vec2::new(sc.pos[0], sc.pos[1]);
            p.pos = vector + delta;
            velocity = Vec2::new(sc.vel[0], sc.vel[1]);
        }
    }
    // `:17912-17915` — `lastVelocity != velocity` flags the move.
    if last != velocity {
        flag = true;
    }
    p.vel = velocity;
    (flag, wet_vel, hoik_ran)
}

/// The bubble's movement: no per-type `HandleMovement` arm exists for the
/// 523 — the generic blocked-move default (`Projectile.cs:19869-19873`:
/// `position += velocity; Kill()`) serves it, over the 10×10 centered
/// `GetCollisionParams` box (`:19977-19981`), with the swept `TileCollision`
/// + `SlopeCollision` movement slice above. The free move integrates
/// (`UpdatePosition` `:20454-20467` — the 523 is not on the skip list).
pub(crate) fn toxic_bubble_move(
    p: &mut Projectile,
    world: &mut World,
    local_owner: u8,
    rng: &mut dyn DropRng,
) {
    let old_pos = p.pos; // A04-0005 — the `:17023` latch before HandleMovement
    if !p.tile_collide {
        let free_disp = crate::projectile_wet::free_move_velocity(p);
        p.pos += free_disp;
        p.park_tail_switch(old_pos, false);
        return;
    }
    let (flag, wet_vel, hoik_ran) = handle_movement_slice(p, world, true);
    // `:19869-19873` — the blocked-move chain's default arm.
    if flag {
        // A04-0028 — `:17926-18001` the blocked-move tile-cut prologue runs
        // before the default kill arm.
        blocked_move_cut_prologue(p, world, local_owner, rng);
        p.pos += p.vel;
        p.kill_time_left = p.time_left;
        p.active = false;
        p.time_left = 0;
    }
    // `UpdatePosition` (`:20454-20467`) — wet integrates `wetVelocity`, dry
    // the post-arm `velocity`.
    p.pos += if p.wet { wet_vel.unwrap_or(p.vel) } else { p.vel };
    p.park_tail_switch(old_pos, hoik_ran);
    p.direction = if p.vel.x < 0.0 { -1 } else { 1 };
}

/// The bubble's `Kill()` arm (`Projectile.cs:74640-74654`): the Item54
/// cue only; the 25-dust burst (`:74643-74653`, dust bodies + the six
/// NewDust internals + `Next(-100,101)`×2 + `Next(1,30)` per dust) is
/// owned by the death-dust lane's `523` arm (`projectile_death_dust.rs`,
/// the single pass), so this hook spends no rng.
pub(crate) fn toxic_bubble_kill(p: &mut Projectile, _rng: &mut dyn DropRng) {
    if p.kind != 523 {
        return;
    }
    p.wants_sound = Some((2, 54, p.pos.x, p.pos.y, 0.0, 1.0));
}

/// `AI()`'s aiStyle-96 arm (`Projectile.cs:33554-33581`) — the Ichor
/// Flask's splash (524). The 0.6 age counter with the 500 kill, the
/// 2-iteration dust gate (each `Next(3) != 0` — the draw ALWAYS runs, the
/// taken branch's `Dust.NewDust(..., 170)` spends six internal draws, the
/// body skips), the 0.008 gravity. The dust's `(800 - ai[0]) / 800 + 0.1`
/// scale feeds only the skipped body.
pub(crate) fn ai_ichor_splash(
    p: &mut Projectile,
    rng: &mut dyn DropRng,
    world: &World,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
) {
    // `:33556-33560` — the age + kill.
    p.ai[0] += 0.6;
    if p.ai[0] > 500.0 {
        p.kill_time_left = p.time_left;
        p.active = false;
        p.time_left = 0;
    }
    // `:33561-33579` — the 2-iteration dust gate on the live pool (c19019).
    {
        let mut d = crate::projectile_dust::ProjDust {
            pool: &mut *dust,
            ctx: dust_ctx,
            rng: &mut *rng,
        };
        crate::projectile_dust::style96_ichor_puffs_524(p, world, &mut d);
    }
    // `:33580` — the gravity.
    p.vel.y += 0.008;
}

/// The splash's `HandleMovement` blocked-move arm
/// (`Projectile.cs:18824-18835`): a `flag` move ages `ai[0] += 100`
/// (including slope-only position/velocity adjustments) and reverses each
/// axis whose velocity changed off the pre-collision velocity. The free move
/// integrates; the collision box is the slot's own 10×10 (no
/// `GetCollisionParams` override for 524).
pub(crate) fn ichor_splash_move(
    p: &mut Projectile,
    world: &mut World,
    local_owner: u8,
    rng: &mut dyn DropRng,
) {
    let old_pos = p.pos; // A04-0005 — the `:17023` latch before HandleMovement
    if p.tile_collide {
        let last = p.vel;
        let (flag, wet_vel, hoik_ran) = handle_movement_slice(p, world, true);
        if flag {
            // A04-0028 — `:17926-18001` the blocked-move tile-cut prologue
            // runs before the 524 arm (`:18824-18835`).
            blocked_move_cut_prologue(p, world, local_owner, rng);
            p.ai[0] += 100.0;
            if p.vel.x != last.x {
                p.vel.x = -last.x;
            }
            if p.vel.y != last.y {
                p.vel.y = -last.y;
            }
        }
        p.pos += if p.wet { wet_vel.unwrap_or(p.vel) } else { p.vel };
        p.park_tail_switch(old_pos, hoik_ran);
    } else {
        let free_disp = crate::projectile_wet::free_move_velocity(p);
        p.pos += free_disp;
        p.park_tail_switch(old_pos, false);
    }
    p.direction = if p.vel.x < 0.0 { -1 } else { 1 };
}

/// `AI()`'s aiStyle-97 arm (`Projectile.cs:33582-33686`) — the Money
/// Trough's flying piggy bank (525). The 4-tick frame ladder
/// (0,1,2,3,4,3,2,1 then the reset), the local-owner same-type dedup
/// (the higher-timeLeft twin kills the other — the C# `>=` keeps the
/// NEWER on a tie), the throw decay (0.94, the velocity-sign facing) then
/// the rest state's owner-facing hover with the ±0.005 bob and the 90
/// flip. `CurrentFrameFlags.HadAnActiveInteractableProjectile` (`:33623`)
/// and the container UI (`TryGetContainerIndex` `:80567`) have no port
/// consumer. ZERO draws. Pool-side: the dedup kills sibling slots.
pub(crate) fn ai_flying_piggy(
    slots: &mut [Projectile],
    i: usize,
    owner_center: Option<(f32, f32)>,
    local_owner: u8,
) {
    let p = &mut slots[i];
    // `:33584-33622` — the frame ladder.
    p.frame_counter += 1;
    let fc = p.frame_counter as f32;
    let num777 = 4.0f32;
    if fc < num777 {
        p.frame = 0;
    } else if fc < num777 * 2.0 {
        p.frame = 1;
    } else if fc < num777 * 3.0 {
        p.frame = 2;
    } else if fc < num777 * 4.0 {
        p.frame = 3;
    } else if fc < num777 * 5.0 {
        p.frame = 4;
    } else if fc < num777 * 6.0 {
        p.frame = 3;
    } else if fc < num777 * 7.0 {
        p.frame = 2;
    } else if fc < num777 * 8.0 {
        p.frame = 1;
    } else {
        p.frame_counter = 0;
        p.frame = 0;
    }
    // `:33624-33640` — the local-owner same-type dedup. The C# kills
    // INLINE mid-scan: a self-kill zeroes `this.timeLeft`, so every later
    // comparison reads 0 (no further sibling dies — the `>=` fails
    // against a live sibling's positive timeLeft). The port keeps that
    // order with the index loop.
    if slots[i].owner == local_owner {
        let (owner, kind) = (slots[i].owner, slots[i].kind);
        for j in 0..slots.len() {
            if j == i {
                continue;
            }
            let (active, o_owner, o_kind, o_tl) = {
                let o = &slots[j];
                (o.active, o.owner, o.kind, o.time_left)
            };
            if active && o_owner == owner && o_kind == kind {
                if slots[i].time_left >= o_tl {
                    slots[j].kill_time_left = slots[j].time_left;
                    slots[j].active = false;
                    slots[j].time_left = 0;
                } else if slots[i].active {
                    // `Kill()`'s `!active` head (`:71769-71772`): a second
                    // self-kill is a no-op (the first zeroed timeLeft).
                    let p = &mut slots[i];
                    p.kill_time_left = p.time_left;
                    p.active = false;
                    p.time_left = 0;
                }
            }
        }
    }
    let p = &mut slots[i];
    // `:33641-33662` — the throw state: the 0.94 decay until the velocity
    // dies below 0.1, then the rest latch (ai[0]=1, ai[1]=45).
    if p.ai[0] == 0.0 {
        if p.vel.length() < 0.1 {
            p.vel = Vec2::ZERO;
            p.ai[0] = 1.0;
            p.ai[1] = 45.0;
            return;
        }
        p.vel *= 0.94;
        p.direction = if p.vel.x < 0.0 { -1 } else { 1 };
        p.sprite_direction = p.direction;
        return;
    }
    // `:33663-33671` — the rest state faces the owner.
    let (bcx, _) = p.center();
    if let Some((ox, _)) = owner_center {
        p.direction = if ox < bcx { -1 } else { 1 };
    }
    p.sprite_direction = p.direction;
    // `:33672-33685` — the bob: ai[1] counts up, the sign picks the
    // ±0.005 drift, the 90 boundary flips the counter negative.
    p.ai[1] += 1.0;
    if p.ai[1] > 0.0 {
        p.vel.y -= 0.005;
    } else {
        p.vel.y += 0.005;
    }
    if p.ai[1] >= 90.0 {
        p.ai[1] *= -1.0;
    }
}

/// `AI()`'s aiStyle-98 arm (`Projectile.cs:33687-33708`) — the Lunatic
/// Cultist's homing particle (526). The `(ai[0], ai[1])` target point: if
/// the distance is shorter than the current speed the particle KILLS
/// (the arrival), else the velocity lerps 10% toward the 15-speed seek.
/// The 2-dust trail: each dust's `Dust.NewDust(Center, 0, 0, 228)` spends
/// six internals + the type-228 `Next(-10,6)` tweak (`Dust.cs:221-223`),
/// then each dust's scale draws ONE `NextFloat` (`:33706`) — the bodies
/// skip. The spawner (`NPC.cs:36863`/`:36874`/`:36885`) packs the target
/// into ai0/ai1.
pub(crate) fn ai_cultist_particle(
    p: &mut Projectile,
    rng: &mut dyn DropRng,
    world: &World,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
) {
    // `:33689-33694` — the arrival kill.
    let center = Vec2::from(p.center());
    let mut value7 = Vec2::new(p.ai[0], p.ai[1]) - center;
    if value7.length() < p.vel.length() {
        p.kill_time_left = p.time_left;
        p.active = false;
        p.time_left = 0;
        return;
    }
    // `:33696-33698` — the 15-speed seek, the 0.1 lerp.
    value7 = safe_normalize(value7) * 15.0;
    p.vel = p.vel.lerp(value7, 0.1);
    // `:33699-33707` — the 2-dust trail on the live pool (c19019).
    {
        let mut d = crate::projectile_dust::ProjDust {
            pool: &mut *dust,
            ctx: dust_ctx,
            rng: &mut *rng,
        };
        crate::projectile_dust::style98_cultist_particle_pair_526(p, world, &mut d);
    }
}

/// The counterweight tick's pool-side effect: the magicString ghost
/// split's dropped twin (`Projectile.cs:68685`, W4-d10) — the same
/// `NewProjectile` shape as the yoyo arm's `:68029` (the shared
/// [`crate::projectile::GhostTwinRequest`]). The local-owner gate + the
/// `netUpdate` ride the dispatch.
#[derive(Default)]
pub(crate) struct CounterweightTick {
    pub ghost: Option<crate::projectile::GhostTwinRequest>,
}

/// `AI_099_1_Counterweights` (`Projectile.cs:68423-68775`) — the yoyo
/// accessory counterweights (556-561/1079), the aiStyle-99 SUB-arm the
/// C# `AI()` chain gates AHEAD of the yoyo arm (`:33709-33712`). The f19
/// F1 census finding: the port had only the yoyo half.
///
/// The machine: the `timeLeft = 6` refresh, the 250→125 string radius
/// (the yoyoString +25%+10 grant is LIVE — W4-d10, `inputs.yoyo_string`),
/// the 0.5 spin, the owner-death kill, the local-owner no-yoyo sweep (the
/// sibling scan over the pool's style-99 NON-counterweight kinds with
/// `ai[0] >= -1`), the flight states 0/1's string-cap orbit (the
/// perpendicular tangent blend), the channel mouse-delta push (the
/// `mouse_delta` input — the C# `Main.mouseX - Main.lastMouseX`, wired
/// W4-d10: the frame-head `UpdateMainMouse` snapshot rides
/// `YoyoInputs.mouse_delta` in the `SetZoom_MouseInWorld` basis), the
/// NPC chase (the 800-Manhattan acquire, the per-type blends), the
/// 12/9 speed floor/cap pair, the magicString ghost split (LIVE — W4-d10:
/// the −1 → −3 transition + the 0.75-damage dropped twin ride the
/// returned [`CounterweightTick`]), the −3 ghost's alpha/damage pins, the
/// dropped state −2's gravity fall + the owner-side drift, and the
/// return state's 18-speed owner seek with the 40/2000 kill gates.
///
/// `flag` is the C# `:68426` constant `true` — the `!flag` held-item
/// pose block (`:68461-68475`) is DEAD CODE in the source, kept as a
/// comment. ZERO draws — the machine is pure maths.
#[allow(clippy::too_many_arguments)]
pub(crate) fn ai_counterweight(
    slots: &mut [Projectile],
    i: usize,
    world: &World,
    npcs: &[Npc],
    owner_center: Option<(f32, f32)>,
    player_dead: bool,
    channel: bool,
    mouse_delta: (f32, f32),
    local_owner: u8,
    inputs: crate::projectile::YoyoInputs,
) -> CounterweightTick {
    let mut tick = CounterweightTick::default();
    // `:67382` — the lifetime refresh.
    slots[i].time_left = 6;
    // `:68426-68434` — the constants (flag = true, the C# literal).
    let mut num = 250.0f32;
    let num2 = 0.1f32;
    let mut num3 = 15.0f32;
    let mut num4 = 12.0f32;
    num *= 0.5;
    num3 *= 0.8;
    num4 *= 1.5;
    let mut num5 = num3;
    // `:67392-67407` — the local-owner no-yoyo sweep: no active
    // same-owner style-99 NON-counterweight slot with `ai[0] >= -1`
    // means the string is gone — the counterweight returns.
    if slots[i].owner == local_owner && slots[i].ai[0] >= 0.0 {
        let owner = slots[i].owner;
        let mut flag2 = false;
        for o in slots.iter() {
            if o.active
                && o.owner == owner
                && crate::projectile::proj_data(o.kind).is_some_and(|d| d.ai_style == 99)
                && o.ai[0] >= -1.0
                && !crate::projectile::is_counterweight(o.kind)
            {
                flag2 = true;
            }
        }
        if !flag2 {
            slots[i].ai[0] = -1.0;
            slots[i].net_update = true;
        }
    }
    // `:67408-67411` — the yoyoString grant (W4-d10: live — the radius
    // grows +25%+10 BEFORE the flight states' 0.75 shrink).
    if inputs.yoyo_string {
        num += num * 0.25 + 10.0;
    }
    // `:67412` — the spin.
    slots[i].rot += 0.5;
    // `:67413-67417` — the owner-death kill.
    if player_dead {
        let p = &mut slots[i];
        p.kill_time_left = p.time_left;
        p.active = false;
        p.time_left = 0;
        return tick;
    }
    // `:68461-68475` — the `!flag` pose block: DEAD CODE (flag is the
    // `:68426` literal true).
    let center = owner_center.map(|(x, y)| Vec2::new(x, y));
    // `:67433-67634` — the flight states.
    if slots[i].ai[0] == 0.0 || slots[i].ai[0] == 1.0 {
        if slots[i].ai[0] == 1.0 {
            num *= 0.75;
        }
        num4 *= 0.5;
        let mut flag3 = false;
        let Some(pc) = center else { return tick };
        let mut vector = pc - Vec2::from(slots[i].center());
        if vector.length() > num * 0.9 && slots[i].ai[0] != -2.0 {
            flag3 = true;
        }
        if vector.length() > num {
            // `:67446-67516` — the string cap: the position snaps to the
            // radius, the velocity sheds the overshoot (capped at
            // len−1), the perpendicular tangent blends in.
            let mut num6 = vector.length() - num;
            let mut vector2 = Vec2::new(vector.y, vector.x);
            // `:67452` — the bare `vector.Normalize()` (XNA NaNs a zero
            // vector; the length > num gate makes zero unreachable here,
            // the safe form is identical on every reachable input).
            vector = safe_normalize(vector) * num;
            let p = &mut slots[i];
            p.pos = pc - vector;
            p.pos.x -= (p.w as i32 / 2) as f32;
            p.pos.y -= (p.h as i32 / 2) as f32;
            let mut num7 = p.vel.length();
            p.vel = safe_normalize(p.vel);
            if num6 > num7 - 1.0 {
                num6 = num7 - 1.0;
            }
            p.vel *= num7 - num6;
            num7 = p.vel.length();
            let vector3 = Vec2::from(p.center());
            let vector4 = pc;
            if vector3.y < vector4.y {
                vector2.y = vector2.y.abs();
            } else if vector3.y > vector4.y {
                vector2.y = -vector2.y.abs();
            }
            if vector3.x < vector4.x {
                vector2.x = vector2.x.abs();
            } else if vector3.x > vector4.x {
                vector2.x = -vector2.x.abs();
            }
            vector2 = safe_normalize(vector2) * p.vel.length();
            // `:67485` — the C#'s discarded `new Vector2(...)` (no write).
            let _ = num7;
            if p.vel.x.abs() > p.vel.y.abs() {
                let mut v = p.vel;
                v.y += vector2.y;
                v = safe_normalize(v) * p.vel.length();
                if vector2.x.abs() < 0.1 || vector2.y.abs() < 0.1 {
                    p.vel = v;
                } else {
                    p.vel = (v + p.vel * 2.0) / 3.0;
                }
            } else {
                let mut v2 = p.vel;
                v2.x += vector2.x;
                v2 = safe_normalize(v2) * p.vel.length();
                if vector2.x.abs() < 0.2 || vector2.y.abs() < 0.2 {
                    p.vel = v2;
                } else {
                    p.vel = (v2 + p.vel * 2.0) / 3.0;
                }
            }
        }
        // `:67517-67556` — the local-owner channel push / release.
        if slots[i].owner == local_owner {
            if channel {
                let mut vector5 = Vec2::new(mouse_delta.0, mouse_delta.1);
                if slots[i].vel != Vec2::ZERO {
                    // `:67524-67527` — flag is true: the delta INVERTS.
                    vector5 *= -1.0;
                    if flag3 {
                        let c = Vec2::from(slots[i].center());
                        if c.x < pc.x && vector5.x < 0.0 {
                            vector5.x = 0.0;
                        }
                        if c.x > pc.x && vector5.x > 0.0 {
                            vector5.x = 0.0;
                        }
                        if c.y < pc.y && vector5.y < 0.0 {
                            vector5.y = 0.0;
                        }
                        if c.y > pc.y && vector5.y > 0.0 {
                            vector5.y = 0.0;
                        }
                    }
                    slots[i].vel += vector5 * num2;
                    slots[i].net_update = true;
                }
            } else {
                slots[i].ai[0] = -1.0;
                slots[i].net_update = true;
            }
        }
        // `:67557-67623` — the NPC chase (flag true → always for the
        // counterweights; the per-type list is the yoyo kinds, none of
        // which is a counterweight — the 800 default radius stands).
        {
            let mut num8 = 800.0f32;
            let mut vector6 = Vec2::ZERO;
            let mut flag4 = false;
            let p = &slots[i];
            let (bcx, bcy) = p.center();
            for n in npcs {
                if !chaseable(n) {
                    continue;
                }
                let (nw, nh) = n.size();
                // `:67582-67583` — the C# INT half-box center.
                let num9 = n.x + (nw as i32 / 2) as f32;
                let num10 = n.y + (nh as i32 / 2) as f32;
                let num11 = (bcx - num9).abs() + (bcy - num10).abs();
                // `:67585` — the 563-only <200 exclusion never fires for
                // a counterweight kind (the `this.type != 563` operand).
                if num11 < num8
                    && can_hit(world, p.pos.x, p.pos.y, p.w, p.h, n.x, n.y, nw, nh)
                    && (npc_center(n) - pc).length() < num * 0.9
                {
                    num8 = num11;
                    vector6 = Vec2::new(num9, num10);
                    flag4 = true;
                }
            }
            if flag4 {
                let p = &mut slots[i];
                vector6 = safe_normalize(vector6 - Vec2::from(p.center()));
                // `:67617-67621` — the default blend (the counterweight
                // kinds match none of the per-type arms).
                vector6 *= 6.0;
                p.vel = (p.vel * 7.0 + vector6) / 8.0;
            }
        }
        // `:67624-67633` — the speed cap/floor pair.
        let p = &mut slots[i];
        if p.vel.length() > num3 {
            p.vel = p.vel.normalize() * num3;
        }
        if p.vel.length() < num4 {
            p.vel = safe_normalize(p.vel) * num4;
        }
    }
    // `:67635-67643` — the magicString ghost split (W4-d10: live): the
    // −1 → −3 transition + the 0.75-damage dropped twin (the same
    // `NewProjectile` shape as the yoyo arm's `:68029` — the request rides
    // the tick out; the local-owner gate + netUpdate ride the dispatch).
    if slots[i].ai[0] == -1.0 && inputs.magic_string {
        slots[i].ai[0] = -3.0;
        let p = &slots[i];
        let (cx, cy) = p.center();
        tick.ghost = Some(crate::projectile::GhostTwinRequest {
            kind: p.kind,
            x: cx,
            y: cy,
            vx: p.vel.x,
            vy: p.vel.y,
            damage: (p.damage as f64 * 0.75) as i32,
            // `:68685` — `(int)((double)knockBack * 0.75)`: the C# passes an
            // INT (truncated) into NewProjectile's float knockBack, so the
            // fractional part is dropped (W5-PROJ-DEEP COUNTERWEIGHT_GHOST_KB).
            knock_back: ((p.knock_back as f64 * 0.75) as i32) as f32,
        });
    }
    // `:67644-67648` — the ghost state: invisible, harmless.
    if slots[i].ai[0] == -3.0 {
        slots[i].alpha = 255;
        slots[i].damage = 0;
    }
    // `:67649-67730` — the dropped / return states.
    if slots[i].ai[0] == -2.0 {
        // `:67651-67693` — the dropped twin: the gravity fall, the 16
        // cap, the slow-drift owner-side nudge.
        let p = &mut slots[i];
        p.extra_updates = 0;
        if p.penetrate < 0 {
            p.penetrate = 1;
        }
        p.vel.y += 0.3;
        if p.vel.length() > 16.0 {
            p.vel = p.vel.normalize() * 16.0;
        } else if p.vel.y <= 3.0 {
            if num5 > 16.0 {
                num5 = 16.0;
            }
            if let Some(pc) = center {
                let c = Vec2::from(p.center());
                if p.vel.x.abs() < 0.1 {
                    if c.x < pc.x {
                        p.vel.x -= 0.1;
                        p.direction = -1;
                    } else {
                        p.vel.x += 0.1;
                        p.direction = 1;
                    }
                } else if p.vel.x > 0.0 && p.vel.x < num5 {
                    p.vel.x += 0.1;
                } else if p.vel.x < 0.0 && p.vel.x > -num5 {
                    p.vel.x -= 0.1;
                }
            }
        }
    } else {
        // `:67695-67730` — the return: only the negative states seek;
        // the 40/2000/NaN gates kill, the 18-speed owner blend steers.
        if slots[i].ai[0] >= 0.0 {
            return tick;
        }
        slots[i].tile_collide = false;
        let Some(pc) = center else { return tick };
        let mut vector7 = pc - Vec2::from(slots[i].center());
        let num12 = vector7.length();
        if num12 < 40.0 || vector7.is_nan() || num12 > 2000.0 {
            let p = &mut slots[i];
            p.kill_time_left = p.time_left;
            p.active = false;
            p.time_left = 0;
            return tick;
        }
        // `:67709-67725` — the per-type speed multipliers (the
        // counterweight kinds match none — 18 stands).
        let num13 = num3 * 1.5;
        let num14 = 12.0f32;
        vector7 = safe_normalize(vector7) * num13;
        let p = &mut slots[i];
        p.vel = (p.vel * (num14 - 1.0) + vector7) / num14;
    }
    tick
}

/// The counterweight's `HandleMovement` blocked-move arm
/// (`Projectile.cs:18416-18456`, aiStyle 99): a `flag` move reverses the
/// blocked axes off the pre-collision velocity, then blends 25% of the
/// owner-direction (SafeNormalize(UnitY)) at the current speed; over 6
/// the whole velocity halves. The collision slice is the shared swept
/// `TileCollision` + hoik sub-step + `SlopeCollision` path above; the
/// dropped magic-string twin (`ai[0] == -2`) is the `:18418-18430` arm and
/// passes `flag6 = false` (`:17566-17569`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn counterweight_move(
    p: &mut Projectile,
    world: &mut World,
    owner_center: Option<(f32, f32)>,
    local_owner: u8,
    rng: &mut dyn DropRng,
    gen_rng: &mut tr_core::UnifiedRandom,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
) {
    let old_pos = p.pos; // A04-0005 — the `:17023` latch before HandleMovement
    let mut hoik_ran = false;
    if p.tile_collide {
        let last = p.vel;
        // `:17566-17569` — `if (aiStyle == 99 && ai[0] == -2f) { flag6 = false; }`:
        // the dropped twin's TileCollision calls pass `flag6, flag6`, so
        // solid-top tiles (platforms) collide for the twin only.
        let fall_through = p.ai[0] != -2.0;
        let (flag, wet_vel, hoik) = handle_movement_slice(p, world, fall_through);
        hoik_ran = hoik;
        if flag {
            // A04-0028 — `:17926-18001` the blocked-move tile-cut prologue
            // runs before the aiStyle-99 arms (`:18416-18456`), for the live
            // weight and the dropped `ai[0] == -2` twin (damage 0.75x > 0).
            blocked_move_cut_prologue(p, world, local_owner, rng);
        }
        let tail = if p.wet { wet_vel.unwrap_or(p.vel) } else { p.vel };
        // `:18418-18430` — the magic-string dropped twin (`ai[0] == -2`):
        // a fast downward bounce keeps 60% of its pre-collision Y; an X block
        // runs `Collision.HitTiles`, plays the Dig thud and kills instead of
        // the orbit steer.
        if p.ai[0] == -2.0 {
            if flag {
                if p.vel.y != last.y && last.y > 4.0 {
                    p.vel.y = -last.y * 0.6;
                }
                if p.vel.x != last.x {
                    // `Projectile.cs:18424-18429` — `Collision.HitTiles(position,
                    // velocity, width, height)` BEFORE the thud and Kill().
                    crate::projectile_ai_boulder::hit_tiles_dust(
                        world,
                        p.pos,
                        p.vel,
                        p.w as i32,
                        p.h as i32,
                        rng,
                        gen_rng,
                        dust,
                        dust_ctx,
                    );
                    p.wants_sound = Some((0, 0, p.pos.x, p.pos.y, 0.0, 1.0));
                    p.kill_now();
                }
            }
            p.pos += if p.wet { tail } else { p.vel };
            p.park_tail_switch(old_pos, hoik_ran);
            return;
        }
        // `:18431-18456` — the live counterweight's bounce arm (inside the
        // `if (flag)` chain).
        if flag {
            let mut flag12 = false;
            if p.vel.x != last.x {
                flag12 = true;
                p.vel.x = -last.x;
            }
            if p.vel.y != last.y {
                flag12 = true;
                p.vel.y = -last.y;
            }
            if flag12 {
                if let Some((ox, oy)) = owner_center {
                    let mut vector18 = crate::projectile::safe_normalize_or(
                        Vec2::new(ox, oy) - Vec2::from(p.center()),
                        Vec2::Y,
                    );
                    vector18 *= p.vel.length();
                    vector18 *= 0.25;
                    p.vel *= 0.75;
                    p.vel += vector18;
                    if p.vel.length() > 6.0 {
                        p.vel *= 0.5;
                    }
                }
            }
        }
        p.pos += if p.wet { wet_vel.unwrap_or(p.vel) } else { p.vel };
    } else {
        p.pos += crate::projectile_wet::free_move_velocity(p);
    }
    p.park_tail_switch(old_pos, hoik_ran);
}

/// One `Player.Counterweight` spawn request (`Player.cs:12391`/`:12408`/
/// `:12412`) — the glove's second yoyo or the accessory counterweight.
/// `x`/`y` is the owner's Centre (`NewProjectile` re-centres the child's
/// box, `Projectile.cs:10876-10877` — the `GhostTwinRequest` convention);
/// `ai0` is the C# trailing argument (1f for the second yoyo / the
/// follow-up counterweight, the 0f default for the first counterweight).
#[derive(Clone, Copy, Debug)]
pub(crate) struct CounterweightSpawnRequest {
    pub kind: u16,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub damage: i32,
    pub knock_back: f32,
    pub ai0: f32,
}

/// `Player.Counterweight` (`Player.cs:12432-12491`) — the yoyo-accessory
/// spawn lane, called from `Damage_PVE_Inner` on every landed yoyo hit
/// (`Projectile.cs:13272`, the non-dropped aiStyle-99 arm) and every
/// landed Terrarian-beam hit (`:12826`, type 604). The cadence is
/// PER-HIT, not per-tick: no roll lives in the yoyo AI itself.
///
/// The machine: the `!yoyoGlove && counterWeight <= 0` early return
/// (`:12358-12361`), the 1000-slot same-owner scan (`:12365-12383`) —
/// `num3` counts the live counterweights (`ai[0] != -2`, the dropped
/// twins excluded), `num2` the live NON-counterweight style-99 yoyos and
/// `num` keeps the LAST such slot — then the two arms:
/// - the glove's second yoyo (`:12384-12393`): `yoyoGlove && num2 < 2`
///   and a live yoyo exists → clone `Main.projectile[num]`'s
///   type/damage/knockBack at the owner's Centre, velocity
///   `(hitPos - Center).Normalize() * 16`, `ai0 = 1f` (the flight-state-1
///   doubled yoyo).
/// - the counterweight (`:12394-12414`): `counterWeight > 0 &&
///   num3 < num2` → the `counterWeight` kind (the `vanityCounterWeight`
///   override `:12402-12405`), the HIT's damage, `(kb + 6) / 2`
///   knockback, `ai0 = 1f` when a counterweight already orbits
///   (`num3 > 0`) else the 0f default.
///
/// ZERO draws — the machine is a scan + pure maths; both `NewProjectile`
/// calls are stream-neutral (the equip-pass kind roll
/// `Player.cs:14716-14726` lives on the `UpdatePlayers` stream in
/// `player.rs`, NOT here). The zero-length `Normalize` is the port's
/// safe no-op (the house `safe_normalize` convention — the C# XNA
/// instance method NaNs; the hit point on the owner's centre is
/// unreachable in game).
pub(crate) fn counterweight_spawn(
    slots: &[Projectile],
    who_am_i: u8,
    pl: &crate::player::Player,
    hit_pos: (f32, f32),
    dmg: i32,
    kb: f32,
) -> Option<CounterweightSpawnRequest> {
    // `:12358-12361` — the equip gate.
    if !pl.yoyo_glove && pl.counter_weight <= 0 {
        return None;
    }
    // `:12362-12383` — the scan. The C# `counterweight` flag is the
    // `SetDefaults` bit only the 556-561/1079 rows set (`:6092`) — the
    // port's `is_counterweight` kind test.
    let mut num: i32 = -1;
    let mut num2 = 0;
    let mut num3 = 0;
    for (i, p) in slots.iter().enumerate() {
        if !p.active || p.owner != who_am_i {
            continue;
        }
        if crate::projectile::is_counterweight(p.kind) {
            if p.ai[0] != -2.0 {
                num3 += 1;
            }
        } else if crate::projectile::proj_data(p.kind).is_some_and(|d| d.ai_style == 99)
            && p.ai[0] != -2.0
        {
            num2 += 1;
            num = i as i32;
        }
    }
    let (cx, cy) = pl.center();
    // `:12388-12390`/`:12396-12398` — the 16-speed aim at the hit point.
    let v = safe_normalize(Vec2::new(hit_pos.0 - cx, hit_pos.1 - cy)) * 16.0;
    if pl.yoyo_glove && num2 < 2 {
        // `:12384-12393` — the glove's second yoyo.
        if num >= 0 {
            let src = &slots[num as usize];
            return Some(CounterweightSpawnRequest {
                kind: src.kind,
                x: cx,
                y: cy,
                vx: v.x,
                vy: v.y,
                damage: src.damage,
                knock_back: src.knock_back,
                ai0: 1.0,
            });
        }
        None
    } else if pl.counter_weight > 0 && num3 < num2 {
        // `:12394-12414` — the accessory counterweight.
        let mut kind = pl.counter_weight;
        if pl.vanity_counter_weight != 0 {
            kind = pl.vanity_counter_weight;
        }
        Some(CounterweightSpawnRequest {
            kind: kind as u16,
            x: cx,
            y: cy,
            vx: v.x,
            vy: v.y,
            damage: dmg,
            knock_back: (kb + 6.0) / 2.0,
            ai0: if num3 > 0 { 1.0 } else { 0.0 },
        })
    } else {
        None
    }
}

/// `Main.OffsetsPlayerOnhand` (`Main.cs:66615-66637`) — the 20-row hand
/// offset table the aiStyle-100 anchor reads (`bodyFrame.Y / 56` — the
/// port's `body_frame` IS the row).
const OFFSETS_PLAYER_ONHAND: [(f32, f32); 20] = [
    (6.0, 19.0), (5.0, 10.0), (12.0, 10.0), (13.0, 17.0), (12.0, 19.0),
    (5.0, 10.0), (7.0, 17.0), (6.0, 16.0), (6.0, 16.0), (6.0, 16.0),
    (6.0, 17.0), (7.0, 17.0), (7.0, 17.0), (7.0, 17.0), (8.0, 17.0),
    (9.0, 16.0), (9.0, 12.0), (8.0, 17.0), (7.0, 17.0), (7.0, 17.0),
];

/// What one aiStyle-100 tick hands back to the pool: the top-3 strike
/// rays' instant `Damage()` walks (`Projectile.cs:45380-45385` — the ray
/// spawns at the head, jumps to the NPC centre, walks the box, zeroes
/// its damage and jumps back), the average rotation the 4 scatter rays
/// rotate by (`:45396-45401` — the caller rolls them AFTER the strike
/// `Damage()` walks, the C# order), and the tail's player writes
/// (`:45425-45427` — `ChangeDir` / `heldProj` / `SetDummyItemTime(2)`, the
/// `GolfEffect::PlayerWrites` precedent).
#[derive(Default)]
pub(crate) struct MedusaTick {
    /// `(npc index, npc centre x, npc centre y)` per strike ray, in the
    /// distance-sorted order (`NPCDistanceByIndexComparator`, `:189-195`
    /// — the Item2 distance compare). The strike ray's spawn position and
    /// seek-velocity origin is the PRE-tail Centre (`Projectile.cs:45359`
    /// `position = Center`), captured by the pool's aiStyle-100 arm before
    /// this call (`projectile.rs`, F151 c1733) — it is not carried here
    /// because the tail re-anchor (`:45424`) rewrites `p.pos` this tick.
    pub strikes: Vec<(usize, f32, f32)>,
    /// `num5` — the average strike rotation (facing 1 → 0, else π on an
    /// empty target set), `Some` only on a fire tick. The caller rolls the
    /// four `Next(4)`/`RotatedByRandom` pairs against it AFTER the strike
    /// rays' `Damage()` draws (`:45396-45401`).
    pub scatter_rotation: Option<f32>,
    /// `player.ChangeDir(base.direction)` (`:45425`).
    pub facing: Option<i32>,
    /// The tail ran — `heldProj = whoAmI` + `SetDummyItemTime(2)`
    /// (`:45426-45427`). The `!channel` Kill returns before the tail.
    pub held: bool,
}

/// `AI_100_Medusa` (`Projectile.cs:45265-45428`) — the Medusa Head's held
/// channel marker (535). The `(int)(60 × GetSlowMagicScalar) / 4` fire
/// cadence (15, or 37 under the mana-sickness slow), the `flag2` frame
/// machine with the DOUBLE `frameCounter++` quirk (`:45294-45295` — the
/// bare increment then the `++` in the test), the mouse-sign facing, the
/// `soundDelay` 4/0 latch + the NPCKilled-17 cue, the `!channel` Kill,
/// the 320-radius chaseable + line-of-sight target scans, the CheckMana
/// pay (`flag` is the `:45274` literal true, so `!flag || CheckMana`
/// DOES evaluate the pay), the top-3 distance-sorted strike rays (each
/// pins `ai[0] = 180` INSIDE the loop, verbatim), the average-rotation
/// fallback (facing 1 → 0, else π) and the common tail: the
/// rotation 0 (the gravDir=1 fold), `timeLeft = 2`, the
/// `OffsetsPlayerOnhand` hand anchor through `RotatedRelativePoint` with
/// the `.Floor()` int truncation (`Utils.cs:1782-1787`).
///
/// The 536 rays are d11's claim (aiStyle 101, `:33721-33777`): until the
/// row lands the pool-side spawns decline and the head deals no damage
/// (the module doc's recorded dependency). The four scatter rolls are NOT
/// drawn here: the pool runs them after the strike rays' `Damage()` walks
/// (the C# `:45373-45387` order); this function only hands back `num5`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn ai_medusa_head(
    p: &mut Projectile,
    world: &World,
    npcs: &[Npc],
    mut player: Option<&mut crate::player::Player>,
    aim: Option<Vec2>,
    local_owner: u8,
    _rng: &mut dyn DropRng,
) -> MedusaTick {
    let mut tick = MedusaTick::default();
    let player_dir = player.as_deref().map_or(1, |pl| pl.facing);
    // `:45271` — the cadence: `(int)(60f * GetSlowMagicScalar()) / 4`
    // (`Player.cs:47531-47544`: 1f, or 2.5f under slowMagicUse).
    let slow_scalar = if player.as_deref().is_some_and(|pl| pl.slow_magic_use) {
        2.5f32
    } else {
        1.0
    };
    let num = ((60.0 * slow_scalar) as i32 / 4) as f32;
    // `:45272-45273` — zero reads player.direction BEFORE the facing
    // recompute below (verbatim order); gravDir = 1 (the port fold).
    let zero = Vec2::new(player_dir as f32 * 6.0, -14.0);
    // `:45275` — flag2 latches the PRE-decrement state.
    let flag2 = p.ai[0] > 0.0;
    // `:45276-45279` — the dead player's marker keeps its life.
    if !player.as_deref().is_some_and(|pl| pl.dead) {
        p.time_left = 3;
    }
    // `:45280-45283`.
    if p.ai[0] > 0.0 {
        p.ai[0] -= 1.0;
    }
    // `:45284-45311` — the frame machine.
    if flag2 {
        if p.frame < 8 {
            p.frame = 8;
        }
        if p.frame >= 12 {
            p.frame = 8;
        }
        // `:45294-45295` — the DOUBLE increment quirk, verbatim.
        p.frame_counter += 1;
        p.frame_counter += 1;
        if p.frame_counter >= 5 {
            p.frame_counter = 0;
            p.frame += 1;
            if p.frame >= 12 {
                p.frame = 8;
            }
        }
    } else {
        p.frame_counter += 1;
        if p.frame_counter >= 5 {
            p.frame_counter = 0;
            p.frame += 1;
            if p.frame >= 8 {
                p.frame = 0;
            }
        }
    }
    // `:45312-45325` — the facing. The local owner reads the mouse sign
    // (`Main.screenPosition.X + Main.mouseX - center.X` — the port's
    // `aim` is that delta normalized, the sign preserved; a zero/absent
    // delta falls back to player.direction).
    if p.owner == local_owner {
        let num2 = aim.map_or(0.0, |a| a.x);
        p.direction = if num2 != 0.0 { num2.signum() as i32 } else { player_dir };
        if p.direction as f32 != p.vel.x {
            p.net_update = true;
        }
    } else {
        p.direction = if p.vel.x != 0.0 { p.vel.x.signum() as i32 } else { player_dir };
    }
    // `:45326-45327`.
    p.vel = Vec2::new(p.direction as f32, 0.0);
    // `:45328-45332` — the cue latch: NPCKilled (4) style 17.
    if flag2 && p.sound_delay == 0 {
        p.wants_sound = Some((4, 17, p.pos.x, p.pos.y, 0.0, 1.0));
    }
    p.sound_delay = if flag2 { 4 } else { 0 };
    // `:45333-45407` — the local-owner fire block.
    if p.owner == local_owner {
        if let Some(pl) = player.as_deref() {
            let (pcx, pcy) = pl.center();
            // `:45335` — gravDir = 1.
            let mut position = Vec2::new(pcx + pl.facing as f32 * 4.0, pcy + 2.0);
            // `:45336-45340` — the release Kill skips the tail.
            if !pl.channel {
                p.kill_time_left = p.time_left;
                p.active = false;
                p.time_left = 0;
                return tick;
            }
            // `:45341` — the fire gate.
            if !flag2 || p.ai[0] % num == 0.0 {
                let head = Vec2::from(p.center());
                // `:45343-45352` — flag3: any chaseable NPC within 320
                // with a clear line from the hand position.
                let mut flag3 = false;
                for n in npcs {
                    if chaseable(n)
                        && (npc_center(n) - head).length() < 320.0
                        && crate::projectile::can_hit_line(
                            world, n.x, n.y, n.size().0, n.size().1,
                            position.x, position.y, 0.0, 0.0,
                        )
                    {
                        flag3 = true;
                        break;
                    }
                }
                if flag3 {
                    // `:45356` — flag is the `:45274` literal true: the
                    // `!flag ||` short-circuit NEVER skips CheckMana.
                    // The held item's mana rides `channel_item` (the
                    // ai_last_prism precedent); a row-less kind pays 0.
                    let mana_amount = crate::registry::item(pl.channel_item)
                        .map_or(0, |item| item.mana);
                    let pl = player.as_deref_mut().unwrap();
                    // `Player.cs:53237-53270` — the shared manaFlower arm: a
                    // short pay owes the QuickMana drink. The raw item.mana
                    // is captured BEFORE the pool-side check (whose ManaV2
                    // empty arm zeroes the mana) and rides the pass-tail
                    // intent; the world sim re-runs the FULL CheckMana.
                    // The ai_last_prism lane's identical push.
                    let scaled = (mana_amount as f32 * pl.mana_cost) as i32;
                    let short = pl.mana < scaled;
                    let mana_ok = if short && pl.mana_flower {
                        // `Player.cs:53249-53262` — a short bar with the Mana
                        // Flower runs `QuickMana()` FIRST and pays out of the
                        // restored bar; the pool keeps the remaining mana and
                        // only parks the pass-tail drink intent (the world sim
                        // re-runs the full CheckMana on the un-zeroed bar, the
                        // ai_last_prism lane). Calling check_mana here would
                        // zero `pl.mana` (ManaV2) before QuickMana and arm
                        // `slow_magic_use` transiently.
                        pl.slow_magic_use = false; // `:53239`
                        p.wants_prism_flower_drink = Some(mana_amount);
                        true
                    } else {
                        crate::regen::check_mana(
                            &mut pl.mana,
                            &mut pl.slow_magic_use,
                            mana_amount,
                            pl.mana_cost,
                            true,
                        )
                    };
                    if mana_ok {
                        // `:45358-45359` — the damage snapshot + the
                        // scan origin moves to the head centre.
                        position = head;
                        let mut num4 = 0;
                        let mut num5 = 0.0f32;
                        // `:45362-45371` — the target list.
                        let mut targets: Vec<(usize, f32)> = Vec::new();
                        for (j, n) in npcs.iter().enumerate() {
                            let num6 = (npc_center(n) - head).length();
                            // The C#'s `nPC2.active` — the port's Npc
                            // liveness is `hp > 0` (no active field).
                            if n.hp > 0
                                && num6 < 320.0
                                && chaseable(n)
                                && crate::projectile::can_hit_line(
                                    world, n.x, n.y, n.size().0, n.size().1,
                                    position.x, position.y, 0.0, 0.0,
                                )
                            {
                                targets.push((j, num6));
                            }
                        }
                        // `:45372` — the distance sort
                        // (`NPCDistanceByIndexComparator`, `:191-194`).
                        targets.sort_by(|a, b| a.1.total_cmp(&b.1));
                        // `:45373-45387` — the top-3 strike rays.
                        for &(j, _) in targets.iter().take(3) {
                            let nc = npc_center(&npcs[j]);
                            let v = nc - position;
                            num5 += v.y.atan2(v.x);
                            num4 += 1;
                            tick.strikes.push((j, nc.x, nc.y));
                            // `:45386` — INSIDE the loop, verbatim.
                            p.ai[0] = 180.0;
                        }
                        // `:45396` — the average-rotation fallback.
                        num5 = if num4 == 0 {
                            if player_dir == 1 { 0.0 } else { std::f32::consts::PI }
                        } else {
                            num5 / num4 as f32
                        };
                        // `:45396-45401` — the 4 scatter rays are rolled by
                        // the pool AFTER the strike rays' `Damage()` walks
                        // (the C# order); the AI only hands back `num5`.
                        tick.scatter_rotation = Some(num5);
                        // `:45402-45403`.
                        p.ai[0] = 60.0;
                        p.net_update = true;
                    }
                }
            }
        }
    }
    // `:45408` — Lighting.AddLight: the no-light-layer skip (module doc).
    // `:45410-45413` — the common tail: gravDir = 1 → rotation 0.
    p.rot = 0.0;
    p.sprite_direction = p.direction;
    p.time_left = 2;
    // `:45414-45424` — the hand anchor.
    if let Some(pl) = player.as_deref() {
        let row = OFFSETS_PLAYER_ONHAND[(pl.body_frame as usize).min(19)];
        let mut vector = Vec2::new(row.0, row.1) * 2.0;
        // `:45414-45417` — bodyFrame.Width = 40 (`Player.cs:56768`). The C#
        // flips on `player.direction` (the player's facing, captured before the
        // projectile-direction recompute), not the projectile's direction.
        if player_dir != 1 {
            vector.x = 40.0 - vector.x;
        }
        // `:45419-45422` — the gravDir flip never fires (the fold).
        // `:45423` — bodyFrame 40×56 (`Player.cs:56768-56769`).
        vector -= Vec2::new(40.0 - pl.width, 56.0 - 42.0) / 2.0;
        let (mcx, mcy) = pl.mounted_center();
        // `:45424` — MountedCenter − (20,42)/2 + vector + zero, through
        // RotatedRelativePoint, minus the velocity, `.Floor()` = the
        // `(int)` truncation (`Utils.cs:1782-1787`).
        let anchor = pl.rotated_relative_point(
            Vec2::new(mcx, mcy) - Vec2::new(10.0, 21.0) + vector + zero,
            0,
        ) - p.vel;
        let anchor = Vec2::new(anchor.x as i32 as f32, anchor.y as i32 as f32);
        // The Center setter: position = value − width/2 (INT division).
        p.pos = anchor
            - Vec2::new((p.w as i32 / 2) as f32, (p.h as i32 / 2) as f32);
        // W5-PROJ-DEEP medusa UpdatePosition: `HandleMovement`'s tail
        // `UpdatePosition` (`:19878`, `:20454-20466`) adds `base.velocity`
        // AFTER the AI's `Center` pin. The `- base.velocity` in the anchor
        // above is the C# compensation for this add; aiStyle 100 is NOT on
        // the `UpdatePosition` skip list, so the +velocity is required.
        p.pos += p.vel;
    }
    // `:45425-45427` — the player writes ride the tick (the pool queues
    // them through GolfEffect::PlayerWrites).
    tick.facing = Some(p.direction);
    tick.held = true;
    tick
}

// Witnesses (W4-d10 code-only round — WRITTEN NOT RUN).

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projectile::proj_data;

    /// A draw-recording stream (the `projectile_ai_misc` CensusRng shape).
    #[derive(Default)]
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

    /// The on-screen spawn ctx for the live dust emitters (c19019).
    fn on_ctx() -> tr_core::particles::SpawnCtx {
        tr_core::particles::SpawnCtx {
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(8192.0, 4096.0),
            max_dust_to_draw: 6000,
            ..tr_core::particles::SpawnCtx::default()
        }
    }

    fn proj(kind: u16) -> Projectile {
        let d = proj_data(kind).expect("the rowed kind");
        let mut p = Projectile::default();
        p.active = true;
        p.kind = kind;
        p.owner = 0;
        p.pos = Vec2::new(1600.0, 800.0);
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

    /// The 496 row (`Projectile.cs:5729-5741`): 40×40, aiStyle 91, magic,
    /// `MaxUpdates = 3` (extraUpdates 2), penetrate 3, the local-immunity
    /// −1 pair, alpha 255.
    #[test]
    fn w4_d10_s91_the_shadowflame_row_is_verbatim() {
        let d = proj_data(496).unwrap();
        assert_eq!((d.w, d.h), (40.0, 40.0));
        assert_eq!(d.ai_style, 91);
        assert_eq!(d.penetrate, 3);
        assert_eq!(d.extra_updates, 2, "MaxUpdates = 3 (`:5737`)");
        assert!(d.uses_local_immunity);
        assert_eq!(d.local_hit_cooldown, -1);
        assert_eq!(d.alpha, 255);
        assert!(d.magic);
        assert!(d.tile_collide, "the stock true (`:790`)");
    }

    /// The shrink keeps the center (`:33041-33046`): tick 1 scale 1 → box
    /// 20, the ramp 0.01; the box is int-truncated and re-anchored.
    #[test]
    fn w4_d10_s91_the_shrink_keeps_the_center_and_ramps() {
        let mut p = proj(496);
        let c0 = Vec2::from(p.center());
        ai_shadowflame(&mut p);
        assert_eq!(p.scale, 1.0);
        assert_eq!((p.w, p.h), (20.0, 20.0));
        assert_eq!(Vec2::from(p.center()), c0, "the center latch");
        assert_eq!(p.local_ai[0], 0.01);
        // The ramp switches at 0.1 (`:33047` — strict <).
        p.local_ai[0] = 0.1;
        ai_shadowflame(&mut p);
        assert_eq!(p.local_ai[0], 0.125, "0.1 is NOT < 0.1 — the 0.025 arm");
        assert!((p.scale - 0.9).abs() < 1e-6);
        assert_eq!(p.w, 18.0, "(int)(20 * 0.9)");
    }

    /// The 0.95 kill (`:33055-33058`) and the ai accel/cap/growth
    /// (`:33059-33067`). ZERO rand draws.
    #[test]
    fn w4_d10_s91_the_fade_kills_at_095_and_the_ai_grows() {
        let mut p = proj(496);
        p.local_ai[0] = 0.94;
        p.ai = [1.0, 0.0, 0.0];
        ai_shadowflame(&mut p);
        // 0.94 >= 0.1 → +0.025 → 0.965 >= 0.95 → dead.
        assert!(!p.active);
        assert_eq!(p.time_left, 0);
        assert!((p.vel.x - 1.5).abs() < 1e-6, "the 1.5 accel");
        assert!((p.ai[0] - 1.05).abs() < 1e-6, "the 1.05 growth");
        // The 16 cap normalizes.
        let mut q = proj(496);
        q.ai = [20.0, 0.0, 0.0];
        ai_shadowflame(&mut q);
        assert!((q.vel.length() - 16.0).abs() < 1e-4);
    }

    /// The blocked-move arm (`:18727-18751`): a soft block reverses, a
    /// hard block kills. Open air keeps the velocity.
    #[test]
    fn w4_d10_s91_the_bounce_reverses_soft_and_kills_hard() {
        let mut w = World::new("t".into(), 300, 200);
        let mut p = proj(496);
        p.vel = Vec2::new(4.0, 0.0);
        let before = p.pos;
        let mut rng = CensusRng::default();
        shadowflame_move(&mut p, &mut w, 0, &mut rng);
        assert_eq!(p.pos, before + Vec2::new(4.0, 0.0), "the free integrate");
        assert!(p.active);
        assert_eq!(p.direction, 1);
        // A wall one pixel ahead: the 10×10 box's right edge at 1620+...
        // place the solid so the move blocks with |v| >= 1 → the kill.
        let mut w2 = World::new("t".into(), 300, 200);
        let tx = ((p.pos.x + p.w * 0.5 + 5.0 + 4.0) / 16.0) as i32;
        let ty = (p.pos.y / 16.0) as i32;
        let i = w2.index(tx, ty);
        w2.tiles[i] = tr_core::tile::Tile { kind: 1, ..Default::default() };
        w2.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        let mut q = proj(496);
        q.pos = p.pos;
        q.vel = Vec2::new(4.0, 0.0);
        shadowflame_move(&mut q, &mut w2, 0, &mut rng);
        assert!(!q.active, "the hard block kills (`:18737`)");
        // A04-0028 — the blocked move draws the prologue's `Next(3)`.
        assert_eq!(rng.ranges, vec![(0, 3)]);
    }

    /// The style-92 rows (`Projectile.cs:5842-5877`, `:9612-9623`,
    /// `:10621-10635`): the POST-SCALE boxes (the literal ×1.1 fold at
    /// `Projectile.cs:10727-10728`: 35×35 / 44×41 / 33×30, 55×55, 33×33),
    /// the shared 511 identity, the gas trap's trap flag, the spore cloud's
    /// idStatic-30 + melee + tileCollide false.
    #[test]
    fn w4_d10_s92_the_five_rows_are_verbatim() {
        for (kind, w, h) in [(511u16, 35.0f32, 35.0f32), (512, 44.0, 41.0), (513, 33.0, 30.0)] {
            let d = proj_data(kind).unwrap();
            assert_eq!((d.w, d.h), (w, h), "kind {kind}");
            assert_eq!(d.ai_style, 92);
            assert_eq!(d.penetrate, -1);
            assert_eq!(d.scale, 1.1);
            assert_eq!(d.alpha, 255);
            assert!(d.magic);
            assert!(d.uses_id_static_immunity);
            assert_eq!(d.id_static_hit_cooldown, 10);
            assert_eq!(d.immunity_identity, 511, "UseGroupStaticImmunity(511)");
        }
        let g = proj_data(1007).unwrap();
        assert_eq!((g.w, g.h), (55.0, 55.0));
        assert_eq!(g.ai_style, 92);
        assert!(g.trap);
        assert_eq!(g.scale, 1.1);
        let s = proj_data(1128).unwrap();
        assert_eq!((s.w, s.h), (33.0, 33.0));
        assert!(!s.tile_collide);
        assert!(s.melee);
        assert!(s.uses_id_static_immunity);
        assert_eq!(s.id_static_hit_cooldown, 30);
        assert_eq!(crate::projectile::proj_frames(1128), 5, "Main.cs:9012");
    }

    /// The toxic cloud's age/opacity/decay (`:33107-33164`): tick 1 age 1,
    /// the opacity ramp, the 0.96 decay, the whoAmI-seeded rotation. The
    /// hit counter doubles the aging. ZERO draws. (c17853/c17854: the
    /// witnesses now drive the LIVE `projectile_ai_clouds::cloud_family_step`
    /// instead of the deleted `ai_clouds` twin.)
    #[test]
    fn w4_d10_s92_the_cloud_ages_and_fades() {
        let w = World::new("t".into(), 300, 200);
        let mut slots = vec![Projectile::default(); 4];
        slots[2] = proj(511);
        slots[2].vel = Vec2::new(2.0, 0.0);
        let mut rng = CensusRng::default();
        crate::projectile_ai_clouds::cloud_family_step(&mut slots, 2, &w, None, &mut [], &mut rng);
        let p = &slots[2];
        assert_eq!(p.ai[0], 1.0);
        assert!(!p.tile_collide, ":33094");
        assert!((p.vel.x - 2.0 * 0.96).abs() < 1e-6, "the 0.96 decay");
        // Opacity = remap(1/260, 0, .3, 0, 1) * remap(1/260, .3, 1, 1, 0)
        // * 0.7 ≈ 0.00897 → alpha = (int)((1-o)*255) = 252.
        assert_eq!(p.alpha, 252);
        assert!((p.rot - (2.0 * 0.4002029 + 1.0 * std::f32::consts::PI * 2.0 / 480.0)).abs() < 1e-5);
        assert!(rng.ranges.is_empty() && rng.floats == 0, "the clouds draw nothing");
        // The hit-armed cloud ages 3 per tick (`:33108-33111`).
        slots[2].ai[1] = 1.0;
        crate::projectile_ai_clouds::cloud_family_step(&mut slots, 2, &w, None, &mut [], &mut rng);
        assert_eq!(slots[2].ai[0], 4.0);
    }

    /// The gas trap (`:33112-33136`, `:33330-33365`): the 80-tick life, the
    /// 1→6 scale ramp with the center latch, the zero velocity, the Item16
    /// cue on the first tick, the 15-tick Poisoned cloud. The kill pins
    /// ai[0] AFTER the death (`:33123-33124`).
    #[test]
    fn w4_d10_s92_the_gas_trap_grows_and_poisons() {
        let w = World::new("t".into(), 300, 200);
        let mut slots = vec![Projectile::default(); 1];
        slots[0] = proj(1007);
        let c0 = Vec2::from(slots[0].center());
        let mut rng = CensusRng::default();
        let mut npcs = [crate::npc::Npc::new(crate::npc::NpcKind::Zombie, c0.x, c0.y, 1, 0.0)];
        // `NPC.Center` is `position + size/2`, so pin the CENTRE onto c0: the
        // 1/80-tick Poisoned radius is only 11.25 px (`:33336`), and a
        // corner-anchored zombie would sit outside it.
        let (nw, nh) = npcs[0].size();
        npcs[0].x = c0.x - nw * 0.5;
        npcs[0].y = c0.y - nh * 0.5;
        npcs[0].hp = 40;
        npcs[0].max_hp = 40;
        crate::projectile_ai_clouds::cloud_family_step(&mut slots, 0, &w, None, &mut npcs, &mut rng);
        let p = &slots[0];
        assert_eq!(p.wants_sound, Some((2, 16, c0.x, c0.y, 0.0, 1.0)), "the broadcast cue");
        assert_eq!(p.vel, Vec2::ZERO);
        assert!(p.scale > 1.0, "the 1→6 ramp");
        assert_eq!(p.local_ai[1], 15.0, "the cadence re-arm");
        assert!(npcs[0].buffs.buff_type.contains(&20), "the Poisoned cloud");
        // The 80-tick kill: ai[0] 81 > 80 → dead, ai[0] pinned to 80.
        slots[0].ai[0] = 80.0;
        slots[0].local_ai[1] = 5.0;
        crate::projectile_ai_clouds::cloud_family_step(&mut slots, 0, &w, None, &mut npcs, &mut rng);
        assert!(!slots[0].active);
        assert_eq!(slots[0].ai[0], 80.0);
    }

    /// The spore cloud's first-tick frame roll (`:33090-33093`) draws ONE
    /// Next(5); later ticks draw nothing. The 220/ai[1] lifetime split.
    #[test]
    fn w4_d10_s92_the_spore_cloud_rolls_its_frame_once() {
        let w = World::new("t".into(), 300, 200);
        let mut slots = vec![Projectile::default(); 1];
        slots[0] = proj(1128);
        let mut rng = CensusRng::default();
        crate::projectile_ai_clouds::cloud_family_step(&mut slots, 0, &w, None, &mut [], &mut rng);
        assert_eq!(rng.ranges, vec![(0, 5)], "Next(projFrames[1128])");
        assert_eq!(slots[0].frame, 0, "CensusRng returns min");
        // tick 1: fromValue 1/220 = 0.004545 < 0.1 → the linear ramp maps it
        // to 0.25 + (0.004545/0.1)*(1.1 - 0.25) = 0.2886364 (no clamp at the
        // low end — `Utils.Remap` is linear, `:33139-33144`), so the box is
        // (int)(30*0.2886364/1.1) = 7.
        assert!((slots[0].scale - 0.2886364).abs() < 1e-5, "the ramp's start");
        assert_eq!(slots[0].w, 7.0);
        // The hit-armed lifetime reads ai[1] (`:33119`).
        slots[0].ai[1] = 100.0;
        slots[0].ai[0] = 99.0;
        crate::projectile_ai_clouds::cloud_family_step(&mut slots, 0, &w, None, &mut [], &mut rng);
        // age 100 + 2 = 102 > 100 → the kill.
        assert!(!slots[0].active);
        assert_eq!(slots[0].ai[0], 100.0);
        assert_eq!(rng.ranges.len(), 1, "no second frame roll");
    }

    /// The separation scans (`:33165-33243`): two overlapping toxic clouds
    /// push apart symmetrically (the 0.6 Lerp on both); the zero-delta
    /// tie-break reads the index order.
    #[test]
    fn w4_d10_s92_the_clouds_separate() {
        let w = World::new("t".into(), 300, 200);
        let mut slots = vec![Projectile::default(); 2];
        slots[0] = proj(511);
        slots[1] = proj(511);
        slots[1].pos = slots[0].pos + Vec2::new(8.0, 0.0);
        let mut rng = CensusRng::default();
        crate::projectile_ai_clouds::cloud_family_step(&mut slots, 0, &w, None, &mut [], &mut rng);
        assert!(slots[0].vel.x < 0.0, "the left cloud pushes left");
        assert!(slots[1].vel.x > 0.0, "the sibling got the opposite push");
        // Exact overlap: the index tie-break (`:33184-33197`) sets the delta
        // to (1,-1) for j>i, and the BASE subtracts the 0.6-Lerped push, so
        // the scanning slot ends at (-,+) — the mirror of the sibling.
        slots[1].pos = slots[0].pos;
        slots[0].vel = Vec2::ZERO;
        slots[1].vel = Vec2::ZERO;
        crate::projectile_ai_clouds::cloud_family_step(&mut slots, 0, &w, None, &mut [], &mut rng);
        assert!(slots[0].vel.x < 0.0 && slots[0].vel.y > 0.0, "j>i → base -= (1,-1)");
    }

    /// The 514 row (`Projectile.cs:5878-5887`): 10×10, aiStyle 93,
    /// penetrate 3, alpha 255, ranged, the stock tileCollide/timeLeft.
    #[test]
    fn w4_d10_s93_the_nail_row_is_verbatim() {
        let d = proj_data(514).unwrap();
        assert_eq!((d.w, d.h), (10.0, 10.0));
        assert_eq!(d.ai_style, 93);
        assert_eq!(d.penetrate, 3);
        assert_eq!(d.alpha, 255);
        assert!(d.ranged);
        assert!(d.tile_collide);
        assert_eq!(d.time_left, 3600);
    }

    /// The free flight (`:33369-33390`): the alpha fade floors at 0, the
    /// 20-tick hover holds the velocity, tick 21 adds the 0.1 gravity +
    /// 0.992 X decay, the tilt is atan2+1.57. ZERO draws.
    #[test]
    fn w4_d10_s93_the_nail_hovers_then_falls() {
        let mut p = proj(514);
        p.vel = Vec2::new(5.0, 0.0);
        let mut rng = CensusRng::default();
        for _ in 0..20 {
            ai_nail(&mut p, &[], &mut rng);
        }
        assert_eq!(p.ai[1], 20.0);
        assert_eq!(p.vel, Vec2::new(5.0, 0.0), "the hover holds");
        assert_eq!(p.alpha, 0, "255 - 25*11 floors at 0");
        ai_nail(&mut p, &[], &mut rng);
        assert!((p.vel.y - 0.1).abs() < 1e-6);
        assert!((p.vel.x - 5.0 * 0.992).abs() < 1e-5);
        assert!((p.rot - (0.1f32.atan2(5.0 * 0.992) + 1.57)).abs() < 1e-5);
        assert!(rng.ranges.is_empty() && rng.floats == 0);
        // The 18 fall cap.
        p.vel.y = 20.0;
        ai_nail(&mut p, &[], &mut rng);
        assert!(p.vel.y <= 18.1, "the cap precedes the gravity add");
    }

    /// The NPC anchor + release (`:33398-33419`): the stuck nail rides the
    /// victim's center; the victim's death releases with TWO Next(-100,101)
    /// draws and the 6-speed normalize; the 90-tick fuse kills.
    #[test]
    fn w4_d10_s93_the_nail_sticks_releases_and_fuses() {
        let mut n = crate::npc::Npc::new(crate::npc::NpcKind::Zombie, 2000.0, 900.0, 1, 0.0);
        n.hp = 40;
        n.max_hp = 40;
        let mut p = proj(514);
        p.ai[0] = -1.0; // victim index 0
        p.vel = Vec2::new(2.0, 0.0);
        let mut rng = CensusRng::default();
        ai_nail(&mut p, &[n.clone()], &mut rng);
        let (ncx, ncy) = n.center();
        assert_eq!(p.pos.x, ncx - 2.0 - 5.0, "center - velocity - width/2");
        assert_eq!(p.pos.y, ncy - 5.0);
        assert!(!p.tile_collide);
        assert_eq!(p.ai[1], 1.0, "the fuse ticks");
        assert!(rng.ranges.is_empty(), "the live anchor draws nothing");
        // The death release: two draws, the 6-speed kick, the free re-arm.
        n.hp = 0;
        ai_nail(&mut p, &[n], &mut rng);
        assert_eq!(rng.ranges, vec![(-100, 101), (-100, 101)]);
        assert_eq!(p.ai[0], 0.0);
        assert_eq!(p.ai[1], 20.0);
        assert!(p.tile_collide);
        assert!(p.net_update);
        // CensusRng returns min: (-100,-100) normalized * 6.
        assert!((p.vel.length() - 6.0).abs() < 1e-4);
        // The 90-tick fuse: ai[1] 91 > 90 → dead.
        let mut q = proj(514);
        q.ai[0] = 1.0;
        q.ai[1] = 90.0;
        ai_nail(&mut q, &[], &mut rng);
        assert!(!q.active, "the wall-stuck fuse kills at 91");
    }

    /// The wall-stuck movement (`:18836-18849`): a blocked move re-arms
    /// ai[0]=1 with the 3-speed restore; the stuck nail's UpdatePosition
    /// skip (`:20456`) holds the position.
    #[test]
    fn w4_d10_s93_the_wall_block_sticks_the_nail() {
        let mut w = World::new("t".into(), 300, 200);
        let mut p = proj(514);
        p.pos = Vec2::new(1588.0, 800.0);
        p.vel = Vec2::new(8.0, 0.0);
        // A wall one step ahead of the 4×4 probe box (`:19982`): the box is
        // (pos.x+3, pos.y+3, 4, 4) → 1591..1595, the 8-px step lands it in
        // the solid tile at 1600 (`MovePosition`, `Collision.cs`).
        let tx = ((p.pos.x + p.w * 0.5 - 2.0 + 4.0 + 8.0) / 16.0) as i32;
        let ty = ((p.pos.y + p.h * 0.5) / 16.0) as i32;
        let i = w.index(tx, ty);
        w.tiles[i] = tr_core::tile::Tile { kind: 1, ..Default::default() };
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        let mut rng = CensusRng::default();
        nail_move(&mut p, &mut w, 0, &mut rng);
        assert_eq!(p.ai[0], 1.0, "the wall-stuck re-arm");
        assert_eq!(p.ai[1], 0.0);
        assert!(!p.tile_collide);
        assert!((p.vel.length() - 3.0).abs() < 1e-4, "the 3-speed restore");
        // A04-0028 — the blocked move draws the prologue's `Next(3)`.
        assert_eq!(rng.ranges, vec![(0, 3)]);
        // The NPC-stuck skip: ai[0] < 0 holds the position.
        let mut q = proj(514);
        q.ai[0] = -1.0;
        q.vel = Vec2::new(4.0, 0.0);
        let before = q.pos;
        nail_move(&mut q, &mut w, 0, &mut rng);
        assert_eq!(q.pos, before, ":20456 — the stuck nail holds");
    }

    /// The kill blast (`:77998-78035`): the Item14 cue + the 112×112
    /// resize + ai[0]=2 + penetrate −1 (local owner); the dust burst
    /// (`:78001-78022`) is the death-dust lane's `514` arm, so this hook
    /// spends no rng.
    #[test]
    fn w4_d10_s93_the_nail_blast_resizes_and_draws_six() {
        let mut p = proj(514);
        let mut rng = CensusRng::default();
        assert!(nail_kill(&mut p, &mut rng, 0));
        assert_eq!(p.wants_sound, Some((2, 14, 1600.0, 800.0, 0.0, 1.0)));
        assert!(rng.ranges.is_empty(), "514 dust is the death-dust lane's");
        assert_eq!((p.w, p.h), (112.0, 112.0));
        assert_eq!(p.ai[0], 2.0);
        assert_eq!(p.penetrate, -1);
        // The centre holds: 1600+5 → 1605, the new box 1605-56 = 1549.
        assert_eq!(p.pos, Vec2::new(1549.0, 749.0));
        // A foreign owner skips the resize.
        let mut q = proj(514);
        q.owner = 1;
        assert!(!nail_kill(&mut q, &mut rng, 0));
        assert_eq!(q.w, 10.0);
    }

    /// The 518 row (`Projectile.cs:5918-5927`): 32×32, aiStyle 94, alpha
    /// 255, tileCollide false, ignoreWater, the stock netImportant false and
    /// penetrate 1; the 4-frame sheet (`Main.cs:8772`).
    #[test]
    fn w4_d10_s94_the_portal_row_is_verbatim() {
        let d = proj_data(518).unwrap();
        assert_eq!((d.w, d.h), (32.0, 32.0));
        assert_eq!(d.ai_style, 94);
        assert_eq!(d.alpha, 255);
        assert!(!d.tile_collide);
        assert!(d.ignore_water);
        assert!(!d.net_important);
        assert_eq!(d.penetrate, 1);
        assert_eq!(crate::projectile::proj_frames(518), 4);
    }

    /// The five-phase machine (`:33440-33499`): the fade-in decays 0.85,
    /// the tail gate draws Next(3) every tick once alpha < 90 (`:33500`),
    /// tick 40 adds ONE cadence Next(3) (CensusRng min → 10), the hold
    /// zeroes the velocity, the fountain drops a coin every ai[1] ticks
    /// with NewItem's two gravity scatter ints (`Item.cs:41941-41942`) then
    /// the 3-float velocity, the 240 kill.
    #[test]
    fn w4_d10_s94_the_portal_phases_and_fountain() {
        let mut p = proj(518);
        p.vel = Vec2::new(4.0, 0.0);
        let w = World::new("t".into(), 300, 200);
        let ctx = on_ctx();
        let mut pool = tr_core::particles::DustPool::new();
        let mut rng = CensusRng::default();
        for _ in 0..40 {
            ai_coin_portal(&mut p, &mut rng, &w, &mut pool, &ctx);
        }
        assert_eq!(p.ai[0], 40.0);
        assert_eq!(p.alpha, 55, "255 - 5*40");
        assert!((p.vel.x - 4.0 * 0.85f32.powi(40)).abs() < 1e-4);
        // Ticks 34-40 already sit at alpha < 90 (255-5n), so the tail gate
        // (`:33500-33508`) draws Next(3) on each — CensusRng's min makes it
        // taken, adding the 2-float RotatedByRandom pair and the 6 internal
        // `Dust.NewDust(..., 0, 0, 246)` draws — plus the ONE tick-40
        // cadence pick (`:33452`): 50 ranges / 14 floats.
        assert_eq!(
            rng.ranges.len(),
            50,
            "7 tail gates x (1 gate + 6 NewDust internals) + the cadence"
        );
        assert_eq!(
            &rng.ranges[0..7],
            &[(0, 3), (0, 1), (0, 1), (-20, 21), (-20, 21), (0, 3), (-20, 21)],
            "one taken tail tick: gate then the 0x0->5x5 dust internals"
        );
        assert_eq!(rng.ranges[42], (0, 3), "the tick-40 cadence pick");
        assert_eq!(rng.floats, 14, "7 taken tail dusts x 2 rotation floats");
        assert_eq!(p.ai[1], 10.0, "CensusRng min → case 0");
        assert_eq!(p.frame, 2, "10 frameCounter wraps mod projFrames 4");
        // The hold: 41-60 zeroes the velocity. Alpha stays 55 and keeps the
        // tail gate armed, so pin it high to isolate the phase machine
        // (alpha feeds only the `:33500` gate).
        p.alpha = 200;
        for _ in 0..20 {
            ai_coin_portal(&mut p, &mut rng, &w, &mut pool, &ctx);
        }
        assert_eq!(p.ai[0], 60.0);
        assert_eq!(p.vel, Vec2::ZERO);
        // The fountain: 61-69 count localAI[0] 1..9; the 10th tick drops.
        for _ in 0..9 {
            ai_coin_portal(&mut p, &mut rng, &w, &mut pool, &ctx);
        }
        assert!(p.wants_coin_drop.is_none(), "9 ticks < the 10 cadence");
        ai_coin_portal(&mut p, &mut rng, &w, &mut pool, &ctx);
        let (x, y, vx, vy) = p.wants_coin_drop.expect("the 10th tick drops");
        assert_eq!((x, y), (1616.0, 816.0), "the truncated centre");
        // CensusRng floats are 0: angle 0, speed 0.5 → UnitY*(3,2)*0.5 - Y.
        assert!((vx - 0.0).abs() < 1e-6 && (vy - (1.0 - 1.0)).abs() < 1e-6);
        assert_eq!(rng.floats, 17, "14 tail + TWO rotation + ONE speed");
        // The 50 above + the drop tick's `Item.NewItem` gravity arm
        // (`Item.cs:41941-41942`: `Next(-30,31)` X then `Next(-40,-15)` Y),
        // discarded by the `:33480` velocity overwrite but still drawn.
        assert_eq!(
            rng.ranges.len(),
            52,
            "7 tail gates x 7 + the cadence + NewItem's two scatter ints"
        );
        // The 240 kill: the scale shrinks 1/30 per tick past 210.
        p.ai[0] = 239.0;
        p.wants_coin_drop = None;
        ai_coin_portal(&mut p, &mut rng, &w, &mut pool, &ctx);
        assert!(!p.active);
        assert_eq!(p.time_left, 0);
        assert!(p.scale < 1.0);
    }

    /// The tail dust gate (`:33500-33508`): alpha < 90 draws Next(3) every
    /// tick; the taken branch adds the RotatedByRandom pair. alpha >= 90
    /// draws nothing.
    #[test]
    fn w4_d10_s94_the_tail_dust_gate_draws_in_order() {
        let mut p = proj(518);
        p.ai[0] = 50.0; // the hold phase (41-60) — no coin draws
        p.alpha = 200;
        let w = World::new("t".into(), 300, 200);
        let ctx = on_ctx();
        let mut pool = tr_core::particles::DustPool::new();
        let mut rng = CensusRng::default();
        ai_coin_portal(&mut p, &mut rng, &w, &mut pool, &ctx);
        assert!(rng.ranges.is_empty() && rng.floats == 0, "alpha >= 90 skips");
        p.alpha = 80;
        ai_coin_portal(&mut p, &mut rng, &w, &mut pool, &ctx);
        // CensusRng: Next(3) → 0 (taken) + the 2-float rotation pair + the
        // six internal `Dust.NewDust(..., 0, 0, 246)` draws.
        assert_eq!(
            rng.ranges,
            vec![(0, 3), (0, 1), (0, 1), (-20, 21), (-20, 21), (0, 3), (-20, 21)]
        );
        assert_eq!(rng.floats, 2);
    }

    /// A stream with fixed `NextDouble` values (the `next_float` speed draw
    /// returns 0.0 → speed 0.5) that counts each draw kind (c1906).
    struct FixedDoubleRng {
        doubles: [f64; 2],
        next: usize,
        double_draws: usize,
        float_draws: usize,
    }
    impl DropRng for FixedDoubleRng {
        fn next_range(&mut self, min: i32, _max: i32) -> i32 {
            min
        }
        fn next_float(&mut self) -> f32 {
            self.float_draws += 1;
            0.0
        }
        fn next_double(&mut self) -> f64 {
            let v = self.doubles.get(self.next).copied().unwrap_or(0.0);
            self.next += 1;
            self.double_draws += 1;
            v
        }
    }

    /// c1906 — the coin velocity angle is `RotatedByRandom(6.2831854820251465)`
    /// (`Projectile.cs:33480`): TWO `NextDouble()` draws scaled by the f32 2π
    /// literal, then the double cos/sin cast to f32 (`Utils.cs:1777-1780`,
    /// `Utils.cs:1744-1753`), then ONE `NextFloat` speed. The old f32
    /// `next_float` angle had the same step count but different low-order
    /// digits; this stream makes the two paths disjoint (the old path would
    /// read `next_float` = 0.0 → angle 0 → velocity (0, 0)).
    #[test]
    fn w4_d10_s94_the_coin_velocity_uses_double_rotated_by_random() {
        let mut p = proj(518);
        p.ai[0] = 60.0; // this tick ages to 61 → the fountain arm
        p.ai[1] = 1.0; // localAI[0] hits the cadence at once
        let mut rng = FixedDoubleRng {
            doubles: [0.25, 0.0],
            next: 0,
            double_draws: 0,
            float_draws: 0,
        };
        let w = World::new("t".into(), 300, 200);
        let ctx = on_ctx();
        let mut pool = tr_core::particles::DustPool::new();
        ai_coin_portal(&mut p, &mut rng, &w, &mut pool, &ctx);
        let (_, _, vx, vy) = p.wants_coin_drop.expect("the coin drop");
        assert_eq!(rng.double_draws, 2, "TWO NextDouble for the rotation");
        assert_eq!(rng.float_draws, 1, "ONE NextFloat for the speed");
        // angle = 0.25 * 6.2831854820251465 (the f32 2π literal, NOT f64 TAU):
        // UnitY rotated by ~π/2 → (−sin, cos) → *(3,2)*0.5 − Y.
        let a: f32 = 0.25 * 6.2831854820251465;
        let want_rot = Vec2::new(-(a.sin() as f32), a.cos() as f32);
        let want = want_rot * Vec2::new(3.0, 2.0) * 0.5 - Vec2::Y;
        assert_eq!((vx, vy), (want.x, want.y));
        assert!((vx - (-1.5)).abs() < 1e-6, "the rotated UnitY X is pinned to -1.5");
    }

    /// The 523 row (`Projectile.cs:5969-5978`): 32×32, aiStyle 95, alpha
    /// 255, ranged, penetrate 1, the stock tileCollide.
    #[test]
    fn w4_d10_s95_the_bubble_row_is_verbatim() {
        let d = proj_data(523).unwrap();
        assert_eq!((d.w, d.h), (32.0, 32.0));
        assert_eq!(d.ai_style, 95);
        assert_eq!(d.alpha, 255);
        assert!(d.ranged);
        assert_eq!(d.penetrate, 1);
        assert!(d.tile_collide);
    }

    /// The fade/rise machine (`:33516-33540`): the 3-tick counter precedes
    /// the fade (alpha floors at 100), the 30-tick hold then the −0.05
    /// rise capped at −8 with the 0.98 X decay, the vx·0.1 tilt. ZERO
    /// draws.
    #[test]
    fn w4_d10_s95_the_bubble_fades_and_rises() {
        let mut p = proj(523);
        p.vel = Vec2::new(4.0, 2.0);
        for _ in 0..3 {
            ai_toxic_bubble(&mut p);
        }
        assert_eq!(p.local_ai[0], 3.0);
        assert_eq!(p.alpha, 255, "the counter ticks precede the fade");
        ai_toxic_bubble(&mut p);
        assert_eq!(p.alpha, 235);
        // The fade floor.
        p.local_ai[0] = 10.0;
        p.alpha = 110;
        ai_toxic_bubble(&mut p);
        assert_eq!(p.alpha, 100);
        // The launch hold: ai[0] counts to 31 before the rise.
        let mut q = proj(523);
        q.vel = Vec2::new(4.0, 0.0);
        for _ in 0..31 {
            ai_toxic_bubble(&mut q);
        }
        assert_eq!(q.ai[0], 31.0);
        assert_eq!(q.vel.y, 0.0, "the hold");
        ai_toxic_bubble(&mut q);
        assert!((q.vel.y - (-0.05)).abs() < 1e-6);
        assert!((q.vel.x - 4.0 * 0.98).abs() < 1e-5);
        assert!((q.rot - q.vel.x * 0.1).abs() < 1e-6);
        // The −8 guard is `> -8f` (`:33534-33536`), not a clamp: −7.99 takes
        // the 0.05 step to −8.04 and only then stops.
        q.vel.y = -7.99;
        ai_toxic_bubble(&mut q);
        assert!((q.vel.y - (-8.04)).abs() < 1e-5, "the > -8 gate overshoots by 0.04");
        // The wet arm: the 0.98 fall decay + the −0.2 buoyancy + 0.94 X.
        let mut r = proj(523);
        r.ai[0] = 40.0;
        r.wet = true;
        r.vel = Vec2::new(2.0, 4.0);
        ai_toxic_bubble(&mut r);
        // rise first: 4 - 0.05 = 3.95; wet: 3.95*0.98 - 0.2 = 3.671.
        assert!((r.vel.y - (3.95 * 0.98 - 0.2)).abs() < 1e-5);
        assert!((r.vel.x - 2.0 * 0.98 * 0.94).abs() < 1e-5);
    }

    /// The kill arm (`:74640-74654`): the Item54 cue only (the 25-dust
    /// burst is the death-dust lane's `523` arm); a foreign kind draws
    /// nothing.
    #[test]
    fn w4_d10_s95_the_bubble_death_draws_225() {
        let mut p = proj(523);
        let mut rng = CensusRng::default();
        toxic_bubble_kill(&mut p, &mut rng);
        assert_eq!(p.wants_sound, Some((2, 54, 1600.0, 800.0, 0.0, 1.0)));
        assert!(rng.ranges.is_empty(), "523 dust is the death-dust lane's");
        let mut q = proj(496);
        let mut rng2 = CensusRng::default();
        toxic_bubble_kill(&mut q, &mut rng2);
        assert!(rng2.ranges.is_empty());
    }

    /// The movement: open air integrates; a clean-face wall hit kills (the
    /// generic blocked-move default, `:19869-19873`).
    #[test]
    fn w4_d10_s95_the_bubble_dies_on_tiles() {
        let mut w = World::new("t".into(), 300, 200);
        let mut p = proj(523);
        p.vel = Vec2::new(3.0, -1.0);
        let before = p.pos;
        let mut rng = CensusRng::default();
        toxic_bubble_move(&mut p, &mut w, 0, &mut rng);
        assert_eq!(p.pos, before + Vec2::new(3.0, -1.0));
        assert!(p.active);
        // A04-0028 — the free move spends no prologue draw.
        assert!(rng.ranges.is_empty(), "free move has no tile-cut roll");
        // The centered 10x10 box at pos (1589, 800) is [1600..1610]x[811..821];
        // a solid tile at tx 101 (x 1616) / ty 51 (y 816..832) is hit cleanly
        // on the face by an 8-px X move (`pos.X + 10 = 1610 <= 1616`, the
        // TileCollision X-face predicate, `Collision.cs:2406-2419`).
        let mut w2 = World::new("t".into(), 300, 200);
        let i = w2.index(101, 51);
        w2.tiles[i] = tr_core::tile::Tile { kind: 1, ..Default::default() };
        w2.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        let mut q = proj(523);
        q.pos = Vec2::new(1589.0, 800.0);
        q.vel = Vec2::new(8.0, 0.0);
        toxic_bubble_move(&mut q, &mut w2, 0, &mut rng);
        assert!(!q.active, "the contact kill");
        // A04-0028 — the blocked move draws the prologue's `Next(3)` first
        // operand even with the damage-0 gate failing.
        assert_eq!(rng.ranges, vec![(0, 3)]);
    }

    /// c1907 — Living Wood Leaves (192) are solid: `Main.cs:10544` sets
    /// `tileSolid[192] = true` and `Collision.TileCollision`
    /// (`Collision.cs:2326-2334`) has no 192 exception. The bubble's swept
    /// 10×10 probe must see it and kill.
    #[test]
    fn w4_d10_s95_the_bubble_dies_on_living_wood_leaves_192() {
        let mut w = World::new("t".into(), 300, 200);
        let mut p = proj(523);
        p.pos = Vec2::new(1589.0, 800.0);
        p.vel = Vec2::new(8.0, 0.0);
        let i = w.index(101, 51);
        w.tiles[i] = tr_core::tile::Tile { kind: 192, ..Default::default() };
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        assert!(
            crate::collision::tile_collision(
                &w,
                [p.pos.x + p.w * 0.5 - 5.0, p.pos.y + p.h * 0.5 - 5.0],
                [p.vel.x, p.vel.y],
                10.0,
                10.0,
                true,
                true,
            )
            .vel[0]
                < p.vel.x,
            "the swept 10x10 probe sees tile 192 as solid"
        );
        let mut rng = CensusRng::default();
        toxic_bubble_move(&mut p, &mut w, 0, &mut rng);
        assert!(!p.active, "192 is solid: the contact kill");
        assert_eq!(rng.ranges, vec![(0, 3)], "A04-0028 blocked-move roll");
    }

    /// The 524 row (`Projectile.cs:5979-5992`): 10×10, aiStyle 96, alpha
    /// 255, penetrate 5, ignoreWater, melee, extraUpdates 5, idStatic-10.
    #[test]
    fn w4_d10_s96_the_splash_row_is_verbatim() {
        let d = proj_data(524).unwrap();
        assert_eq!((d.w, d.h), (10.0, 10.0));
        assert_eq!(d.ai_style, 96);
        assert_eq!(d.alpha, 255);
        assert_eq!(d.penetrate, 5);
        assert!(d.ignore_water);
        assert!(d.melee);
        assert_eq!(d.extra_updates, 5);
        assert!(d.uses_id_static_immunity);
        assert_eq!(d.id_static_hit_cooldown, 10);
    }

    /// The age/kill/dust machine (`:33556-33580`): +0.6 per sub-step, the
    /// 500 kill, TWO Next(3) draws per tick (always) plus the six NewDust
    /// internals on each taken gate, the 0.008 gravity.
    #[test]
    fn w4_d10_s96_the_splash_ages_and_draws() {
        /// Next(3) = 1 so both `!= 0` gates are taken; all other ranges
        /// return `min` (the dust internals do not feed control flow).
        struct TakenRng {
            ranges: Vec<(i32, i32)>,
        }
        impl DropRng for TakenRng {
            fn next_range(&mut self, min: i32, max: i32) -> i32 {
                self.ranges.push((min, max));
                if (min, max) == (0, 3) {
                    1
                } else {
                    min
                }
            }
            fn next_float(&mut self) -> f32 {
                0.0
            }
        }
        let mut p = proj(524);
        let w = World::new("t".into(), 300, 200);
        let ctx = on_ctx();
        let mut pool = tr_core::particles::DustPool::new();
        let mut rng = TakenRng { ranges: Vec::new() };
        ai_ichor_splash(&mut p, &mut rng, &w, &mut pool, &ctx);
        assert!((p.ai[0] - 0.6).abs() < 1e-6);
        assert!((p.vel.y - 0.008).abs() < 1e-6);
        assert_eq!(rng.ranges.len(), 14, "2 gates + 2 x 6 NewDust internals");
        assert_eq!(rng.ranges[0], (0, 3));
        assert_eq!(
            &rng.ranges[1..7],
            &[(0, 6), (0, 6), (-20, 21), (-20, 21), (0, 3), (-20, 21)]
        );
        assert_eq!(rng.ranges[7], (0, 3), "the second gate");
        // The 500 kill (the C# keeps running the dust + gravity after).
        p.ai[0] = 499.8;
        ai_ichor_splash(&mut p, &mut rng, &w, &mut pool, &ctx);
        assert!(!p.active);
        assert_eq!(rng.ranges.len(), 28, "the post-kill gates still draw");
    }

    /// The bounce (`:18824-18835`): a blocked move ages +100 and reverses
    /// both axes; open air integrates untouched.
    #[test]
    fn w4_d10_s96_the_splash_bounces_and_ages() {
        let mut w = World::new("t".into(), 300, 200);
        let mut p = proj(524);
        p.pos = Vec2::new(1588.0, 800.0);
        p.vel = Vec2::new(6.0, 2.0);
        // The 10×10 box [1588..1598] steps to [1594..1604], crossing the
        // solid tile at x=1600 (the 524 arm's full-box collision, `:18824`).
        let tx = ((p.pos.x + p.w + 6.0) / 16.0) as i32;
        let ty = ((p.pos.y + p.h * 0.5 + 2.0) / 16.0) as i32;
        let i = w.index(tx, ty);
        w.tiles[i] = tr_core::tile::Tile { kind: 1, ..Default::default() };
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        let mut rng = CensusRng::default();
        ichor_splash_move(&mut p, &mut w, 0, &mut rng);
        assert_eq!(p.ai[0], 100.0, "the +100 age");
        assert!(p.vel.x < 0.0, "the X reverse");
        assert_eq!(rng.ranges, vec![(0, 3)], "A04-0028 blocked-move roll");
        // Open air: no age, no reverse, no roll.
        let mut w2 = World::new("t".into(), 300, 200);
        let mut q = proj(524);
        q.vel = Vec2::new(6.0, 2.0);
        let before = q.pos;
        ichor_splash_move(&mut q, &mut w2, 0, &mut rng);
        assert_eq!(q.ai[0], 0.0);
        assert_eq!(q.pos, before + Vec2::new(6.0, 2.0));
        assert_eq!(rng.ranges, vec![(0, 3)], "the free move spent no draw");
    }

    /// The 525 row (`Projectile.cs:5993-6001`): 30×24, aiStyle 97,
    /// tileCollide false, timeLeft 10800, the stock penetrate 1; the
    /// 5-frame sheet (`Main.cs:8765`).
    #[test]
    fn w4_d10_s97_the_piggy_row_is_verbatim() {
        let d = proj_data(525).unwrap();
        assert_eq!((d.w, d.h), (30.0, 24.0));
        assert_eq!(d.ai_style, 97);
        assert!(!d.tile_collide);
        assert_eq!(d.time_left, 10800);
        assert_eq!(d.penetrate, 1);
        assert_eq!(crate::projectile::proj_frames(525), 5);
    }

    /// The frame ladder (`:33584-33622`): 4 ticks per frame, the
    /// 0-1-2-3-4-3-2-1 palindrome then the reset at 32.
    #[test]
    fn w4_d10_s97_the_piggy_flaps_in_a_palindrome() {
        let mut slots = vec![proj(525)];
        let mut frames = Vec::new();
        for _ in 0..32 {
            ai_flying_piggy(&mut slots, 0, Some((1600.0, 800.0)), 0);
            frames.push(slots[0].frame);
        }
        // `:33584-33622`: frameCounter increments FIRST, so each 4-tick
        // band is shifted by one (counter 4 → frame 1) and the 32nd tick
        // takes the reset arm.
        assert_eq!(&frames[0..4], &[0, 0, 0, 1]);
        assert_eq!(&frames[4..8], &[1, 1, 1, 2]);
        assert_eq!(&frames[16..20], &[4, 4, 4, 3]);
        assert_eq!(&frames[20..24], &[3, 3, 3, 2]);
        assert_eq!(&frames[28..32], &[1, 1, 1, 0], "the 32nd tick resets");
        assert_eq!(slots[0].frame_counter, 0);
    }

    /// The throw decay + rest latch (`:33641-33662`): the 0.94 decay with
    /// the velocity-sign facing; below 0.1 the velocity zeroes and the
    /// rest state arms (ai[0]=1, ai[1]=45). The bob (`:33672-33685`):
    /// ±0.005 with the 90 flip.
    #[test]
    fn w4_d10_s97_the_piggy_throws_then_hovers() {
        let mut slots = vec![proj(525)];
        slots[0].vel = Vec2::new(-4.0, 0.0);
        ai_flying_piggy(&mut slots, 0, Some((1600.0, 800.0)), 0);
        assert!((slots[0].vel.x - (-4.0 * 0.94)).abs() < 1e-5);
        assert_eq!(slots[0].direction, -1);
        assert_eq!(slots[0].sprite_direction, -1);
        // The rest latch.
        slots[0].vel = Vec2::new(0.05, 0.0);
        ai_flying_piggy(&mut slots, 0, Some((1600.0, 800.0)), 0);
        assert_eq!(slots[0].vel, Vec2::ZERO);
        assert_eq!(slots[0].ai[0], 1.0);
        assert_eq!(slots[0].ai[1], 45.0);
        // The bob: the owner left of the bank → facing -1; ai[1] 46 > 0
        // → the -0.005 rise.
        ai_flying_piggy(&mut slots, 0, Some((1000.0, 800.0)), 0);
        assert_eq!(slots[0].direction, -1);
        assert!((slots[0].vel.y - (-0.005)).abs() < 1e-6);
        assert_eq!(slots[0].ai[1], 46.0);
        // The 90 flip.
        slots[0].ai[1] = 89.0;
        ai_flying_piggy(&mut slots, 0, Some((1000.0, 800.0)), 0);
        assert_eq!(slots[0].ai[1], -90.0);
        // The negative counter drifts down: ai[1] -89 is not > 0, so this
        // tick ADDS 0.005 to the -0.010 the flip tick left (`:33672-33685`).
        ai_flying_piggy(&mut slots, 0, Some((1000.0, 800.0)), 0);
        assert_eq!(slots[0].ai[1], -89.0);
        assert!((slots[0].vel.y - (-0.005)).abs() < 1e-6);
    }

    /// The dedup (`:33624-33640`): the higher-timeLeft twin kills the
    /// older; a tie keeps the scanning slot (the C# `>=`); the lower
    /// twin kills ITSELF. Foreign owners never dedup.
    #[test]
    fn w4_d10_s97_the_piggy_dedups_by_time_left() {
        let mut slots = vec![proj(525), proj(525)];
        slots[0].time_left = 100;
        slots[1].time_left = 50;
        ai_flying_piggy(&mut slots, 0, None, 0);
        assert!(slots[0].active);
        assert!(!slots[1].active, "the older twin dies");
        // The reverse: the scanning slot is older → it dies.
        let mut s2 = vec![proj(525), proj(525)];
        s2[0].time_left = 50;
        s2[1].time_left = 100;
        ai_flying_piggy(&mut s2, 0, None, 0);
        assert!(!s2[0].active);
        assert!(s2[1].active);
        // The tie: >= keeps the scanner.
        let mut s3 = vec![proj(525), proj(525)];
        s3[0].time_left = 100;
        s3[1].time_left = 100;
        ai_flying_piggy(&mut s3, 0, None, 0);
        assert!(s3[0].active);
        assert!(!s3[1].active);
        // A foreign owner's bank never dedups.
        let mut s4 = vec![proj(525), proj(525)];
        s4[1].owner = 1;
        ai_flying_piggy(&mut s4, 0, None, 0);
        assert!(s4[0].active && s4[1].active);
    }

    /// The 526 row (`Projectile.cs:6002-6010`): 8×8, aiStyle 98,
    /// tileCollide false, timeLeft 120, alpha 255, the stock penetrate 1.
    #[test]
    fn w4_d10_s98_the_particle_row_is_verbatim() {
        let d = proj_data(526).unwrap();
        assert_eq!((d.w, d.h), (8.0, 8.0));
        assert_eq!(d.ai_style, 98);
        assert!(!d.tile_collide);
        assert_eq!(d.time_left, 120);
        assert_eq!(d.alpha, 255);
        assert_eq!(d.penetrate, 1);
    }

    /// The seek + arrival (`:33689-33698`): the velocity lerps 10% toward
    /// the 15-speed target direction; the arrival (dist < speed) kills
    /// with NO dust draws; the flight draws TWO NextFloat per tick.
    #[test]
    fn w4_d10_s98_the_particle_seeks_and_arrives() {
        let mut p = proj(526);
        // The target 100 px right of the centre (1604, 804).
        p.ai[0] = 1704.0;
        p.ai[1] = 804.0;
        p.vel = Vec2::new(5.0, 0.0);
        let w = World::new("t".into(), 300, 200);
        let ctx = on_ctx();
        let mut pool = tr_core::particles::DustPool::new();
        let mut rng = CensusRng::default();
        ai_cultist_particle(&mut p, &mut rng, &w, &mut pool, &ctx);
        // lerp(5, 15, 0.1) = 6.
        assert!((p.vel.x - 6.0).abs() < 1e-5);
        assert_eq!(rng.floats, 2, "the 2-dust trail");
        assert_eq!(
            rng.ranges.len(),
            14,
            "2 x (6 NewDust internals + the type-228 Next(-10,6) tweak)"
        );
        assert_eq!(
            &rng.ranges[0..7],
            &[
                (0, 1),
                (0, 1),
                (-20, 21),
                (-20, 21),
                (0, 3),
                (-20, 21),
                (-10, 6)
            ]
        );
        // The arrival: the target 1 px away, speed 6 → the kill, no draws.
        let mut q = proj(526);
        q.ai[0] = 1605.0;
        q.ai[1] = 804.0;
        q.vel = Vec2::new(6.0, 0.0);
        let mut rng2 = CensusRng::default();
        ai_cultist_particle(&mut q, &mut rng2, &w, &mut pool, &ctx);
        assert!(!q.active);
        assert_eq!(rng2.floats, 0, "the arrival precedes the trail");
        assert!(rng2.ranges.is_empty(), "no dust internals on arrival");
    }

    /// W4-d10 — the §98 ACTIVATION CONTRACT's composition witness
    /// (`docs/research/166-projectile-ai-91-100-docsweep.md`): a
    /// d31-shaped 526 payload (`Style83Out.shots`' `HostileShotAi`:
    /// damage 0, ai0/ai1 = the boss-centre target) spawned through the
    /// pool flies the d10 seek and arrives at the packed target. BOTH
    /// drain owner shapes — the stock `spawn_hostile_ai` (now folding its
    /// owner to `Main.myPlayer`, `Projectile.cs:10931-10945`) and the
    /// contract's explicit owner-0 re-pin (the same `Main.myPlayer`) —
    /// simulate identically in single-player (the trajectory pin); in SP
    /// both slots carry owner 0, the explicit re-pin being a no-op.
    #[test]
    fn w4_d10_s98_the_tablet_payload_composes() {
        let run = |owner_pin: bool| {
            let mut w = World::new("t".into(), 300, 200);
            let mut pool = crate::projectile::ProjectilePool::new();
            // The d31 ring_particle payload: centre + dir*30, velocity
            // dir*speed, the target on ai0/ai1 (here: 100 px right).
            let slot = if owner_pin {
                pool.spawn_with_data_ai_owned(526, 0, 1600.0, 800.0, 5.0, 0.0, 0, 0.0, 1704.0, 804.0)
            } else {
                pool.spawn_hostile_ai(526, Vec2::new(1600.0, 800.0), Vec2::new(5.0, 0.0), 0, 0.0, 1704.0, 804.0)
            }
            .expect("the 526 row is d10's, live");
            assert_eq!(pool.slots()[slot].ai, [1704.0, 804.0, 0.0], "the packed target");
            assert_eq!(pool.slots()[slot].damage, 0, "the visual marker");
            let mut rng = tr_core::tile_light::FastRandom::new(7);
            let mut path = Vec::new();
            for _ in 0..40 {
                pool.update(
                    &mut w,
                    &mut [],
                    None,
                    None,
                    None,
                    crate::projectile::YoyoInputs::default(),
                    crate::projectile::FlailInputs::default(),
                    &mut rng,
                    0,
                    true,
                );
                let p = &pool.slots()[slot];
                path.push((p.active, p.pos, p.vel));
                if !p.active {
                    break;
                }
            }
            (path, pool.slots()[slot].owner)
        };
        let (stock_path, stock_owner) = run(false);
        let (pinned_path, pinned_owner) = run(true);
        // `Projectile.cs:10931-10934` — `Owner == -1` folds to
        // `Main.myPlayer` (0 in single-player) and `:10945` writes it
        // verbatim, so the stock drain's hostile default is 0, not 255.
        assert_eq!(stock_owner, 0, "the stock drain folds to Main.myPlayer");
        assert_eq!(pinned_owner, 0, "the contract's Main.myPlayer re-pin");
        assert_eq!(stock_path, pinned_path, "identical single-player flight");
        // The first tick: lerp(5, 15, 0.1) = 6, integrated.
        let (active, pos, vel) = stock_path[0];
        assert!(active);
        assert!((vel.x - 6.0).abs() < 1e-5);
        assert!((pos.x - 1606.0).abs() < 1e-4);
        // The arrival kill: the flight ends AT the packed target (the
        // dist<speed gate), well inside the 120-tick stock lifetime.
        let (last_active, last_pos, _) = *stock_path.last().unwrap();
        assert!(!last_active, "the particle arrives and dies");
        assert!(stock_path.len() < 40, "the seek converges");
        assert!(
            (last_pos - Vec2::new(1704.0, 804.0)).length() < 16.0,
            "the arrival is at the target: {last_pos:?}"
        );
    }

    /// The seven counterweight rows (`Projectile.cs:6124-6133`): 10×10,
    /// aiStyle 99, extraUpdates 1, penetrate −1, melee (DefaultToYoyo),
    /// scale 1, the stock tileCollide/timeLeft. The f19 F1 census: the
    /// rows were ABSENT at the base.
    #[test]
    fn w4_d10_s99_the_counterweight_rows_are_verbatim() {
        for kind in crate::projectile::COUNTERWEIGHT_KINDS {
            let d = proj_data(kind).unwrap();
            assert_eq!((d.w, d.h), (10.0, 10.0), "kind {kind}");
            assert_eq!(d.ai_style, 99, "kind {kind}");
            assert_eq!(d.extra_updates, 1, "kind {kind}");
            assert_eq!(d.penetrate, -1, "kind {kind}");
            assert!(d.melee, "kind {kind} — DefaultToYoyo");
            assert_eq!(d.scale, 1.0, "kind {kind}");
            assert!(d.tile_collide, "kind {kind}");
            assert_eq!(d.time_left, 3600, "kind {kind}");
            assert!(crate::projectile::is_counterweight(kind));
        }
        // The yoyo kinds are NOT counterweights (the sub-arm gate).
        assert!(!crate::projectile::is_counterweight(541));
        assert!(!crate::projectile::is_counterweight(603));
    }

    /// The machine head (`:68423-68460`): the timeLeft 6 refresh, the
    /// 0.5 spin, the no-yoyo sweep (no style-99 sibling → ai[0] = −1),
    /// the owner-death kill. ZERO draws.
    #[test]
    fn w4_d10_s99_the_counterweight_refreshes_and_sweeps() {
        let w = World::new("t".into(), 300, 200);
        let mut slots = vec![proj(556)];
        slots[0].time_left = 100;
        // Keep the weight 100 px from the owner: the no-yoyo sweep flips
        // ai[0] to -1 and the return state's 40-px arrival kill
        // (`:68739-68774`) would otherwise fire on this same tick.
        slots[0].pos = Vec2::new(1695.0, 795.0); // centre (1700, 800)
        ai_counterweight(
            &mut slots, 0, &w, &[], Some((1600.0, 800.0)), false, true, (0.0, 0.0), 0, crate::projectile::YoyoInputs::default(),
        );
        assert_eq!(slots[0].time_left, 6, "the refresh");
        assert_eq!(slots[0].rot, 0.5, "the spin");
        assert_eq!(slots[0].ai[0], -1.0, "no yoyo sibling → the return");
        assert!(slots[0].net_update);
        // A live yoyo sibling keeps the flight state.
        let mut s2 = vec![proj(556), proj(541)];
        s2[1].ai[0] = 0.0;
        ai_counterweight(
            &mut s2, 0, &w, &[], Some((1600.0, 800.0)), false, true, (0.0, 0.0), 0, crate::projectile::YoyoInputs::default(),
        );
        assert_eq!(s2[0].ai[0], 0.0, "the yoyo holds the string");
        // The owner-death kill.
        let mut s3 = vec![proj(556)];
        ai_counterweight(
            &mut s3, 0, &w, &[], Some((1600.0, 800.0)), true, true, (0.0, 0.0), 0, crate::projectile::YoyoInputs::default(),
        );
        assert!(!s3[0].active);
    }

    /// The channel push (`:68560-68599`): the local owner's held channel
    /// adds the INVERTED mouse delta × 0.1 (flag is the `:68426` literal
    /// true), and the zero-velocity gate skips the add. The un-parked
    /// input (W4-d10): `YoyoInputs.mouse_delta` carries the frame-head
    /// snapshot; here it rides the fn argument directly.
    #[test]
    fn w4_d10_s99_the_channel_push_inverts_the_mouse_delta() {
        let w = World::new("t".into(), 300, 200);
        // The yoyo sibling holds the flight; the counterweight sits ON the
        // owner (no string cap, no flag3 clamps) flying right at 5.
        let mut slots = vec![proj(556), proj(541)];
        slots[1].ai[0] = 0.0;
        slots[0].pos = Vec2::new(1595.0, 795.0); // centre (1600, 800)
        slots[0].vel = Vec2::new(5.0, 0.0);
        ai_counterweight(
            &mut slots, 0, &w, &[], Some((1600.0, 800.0)), false, true, (20.0, 0.0), 0, crate::projectile::YoyoInputs::default(),
        );
        // (5,0) + (-20,0)*0.1 = (3,0); the 9 floor lifts it back to 9.
        assert!((slots[0].vel.x - 9.0).abs() < 1e-4, "the inverted push + the floor");
        assert!(slots[0].net_update, "`:68591`");
        // The zero-velocity gate (`:68565`): no add, no netUpdate.
        let mut s2 = vec![proj(556), proj(541)];
        s2[1].ai[0] = 0.0;
        s2[0].pos = Vec2::new(1595.0, 795.0);
        s2[0].vel = Vec2::ZERO;
        ai_counterweight(
            &mut s2, 0, &w, &[], Some((1600.0, 800.0)), false, true, (20.0, 0.0), 0, crate::projectile::YoyoInputs::default(),
        );
        // The floor still arms (the push skipped): SafeNormalize(0)*9 = 0.
        assert_eq!(s2[0].vel, Vec2::ZERO, "the zero-velocity gate");
        assert!(!s2[0].net_update, "the push never ran");
    }

    /// The flag3 quadrant clamps (`:68571-68589`): beyond 0.9× the string
    /// radius the inverted delta's outward components zero per axis. The
    /// counterweight right of the owner: a rightward mouse delta inverts
    /// leftward (inward, kept); a leftward delta inverts rightward
    /// (outward, clamped to 0).
    #[test]
    fn w4_d10_s99_the_flag3_clamps_zero_the_outward_push() {
        let w = World::new("t".into(), 300, 200);
        let mut slots = vec![proj(556), proj(541)];
        slots[1].ai[0] = 0.0;
        // 120 px right of the owner: > 0.9*125 = 112.5 (flag3), < 125 (no cap).
        slots[0].pos = Vec2::new(1715.0, 795.0); // centre (1720, 800)
        slots[0].vel = Vec2::new(12.0, 0.0);
        ai_counterweight(
            &mut slots, 0, &w, &[], Some((1600.0, 800.0)), false, true, (-30.0, 0.0), 0, crate::projectile::YoyoInputs::default(),
        );
        // Inverted (+30,0): c.x > pc.x && v5.x > 0 → clamped; the 12 cap
        // keeps the velocity (12 > 9 floor, 12 == 12 cap).
        assert!((slots[0].vel.x - 12.0).abs() < 1e-4, "the outward push clamped");
        // The inward direction survives: a rightward mouse delta.
        let mut s2 = vec![proj(556), proj(541)];
        s2[1].ai[0] = 0.0;
        s2[0].pos = Vec2::new(1715.0, 795.0);
        s2[0].vel = Vec2::new(12.0, 0.0);
        ai_counterweight(
            &mut s2, 0, &w, &[], Some((1600.0, 800.0)), false, true, (30.0, 0.0), 0, crate::projectile::YoyoInputs::default(),
        );
        // Inverted (-30,0)*0.1 = -3 → 12 - 3 = 9 (the floor boundary).
        assert!((s2[0].vel.x - 9.0).abs() < 1e-4, "the inward push lands");
    }

    /// The string cap (`:68483-68559`): a counterweight beyond the 125-px
    /// radius snaps back onto it (the center-relative position), the
    /// velocity sheds the overshoot capped at len−1.
    #[test]
    fn w4_d10_s99_the_string_caps_the_orbit() {
        let w = World::new("t".into(), 300, 200);
        let mut slots = vec![proj(556), proj(541)];
        slots[1].ai[0] = 0.0; // the yoyo sibling holds the flight
        // The counterweight 200 px right of the owner, flying right at 10.
        slots[0].pos = Vec2::new(1795.0, 795.0); // centre (1800, 800)
        slots[0].vel = Vec2::new(10.0, 0.0);
        ai_counterweight(
            &mut slots, 0, &w, &[], Some((1600.0, 800.0)), false, true, (0.0, 0.0), 0, crate::projectile::YoyoInputs::default(),
        );
        let c = Vec2::from(slots[0].center());
        assert!((c.distance(Vec2::new(1600.0, 800.0)) - 125.0).abs() < 1.0, "the 125 radius");
        // The overshoot 75 caps at len−1 = 9 → the speed sheds to 1.
        assert!(slots[0].vel.length() < 10.0);
    }

    /// The return state (`:68739-68774`): the 18-speed owner blend, the
    /// 40-px arrival kill, the 2000-px leash kill.
    #[test]
    fn w4_d10_s99_the_return_seeks_and_kills() {
        let w = World::new("t".into(), 300, 200);
        let mut slots = vec![proj(556)];
        slots[0].ai[0] = -1.0;
        slots[0].pos = Vec2::new(1795.0, 795.0);
        slots[0].vel = Vec2::ZERO;
        ai_counterweight(
            &mut slots, 0, &w, &[], Some((1600.0, 800.0)), false, false, (0.0, 0.0), 0, crate::projectile::YoyoInputs::default(),
        );
        assert!(!slots[0].tile_collide, "the return flies through tiles");
        // (0*11 + (-18,0))/12 = -1.5.
        assert!((slots[0].vel.x - (-1.5)).abs() < 1e-5);
        // The 40-px arrival kill.
        let mut s2 = vec![proj(556)];
        s2[0].ai[0] = -1.0;
        s2[0].pos = Vec2::new(1615.0, 795.0); // centre 20 px off
        ai_counterweight(
            &mut s2, 0, &w, &[], Some((1600.0, 800.0)), false, false, (0.0, 0.0), 0, crate::projectile::YoyoInputs::default(),
        );
        assert!(!s2[0].active, "the arrival kill");
        // The 2000-px leash kill.
        let mut s3 = vec![proj(556)];
        s3[0].ai[0] = -1.0;
        s3[0].pos = Vec2::new(4000.0, 795.0);
        ai_counterweight(
            &mut s3, 0, &w, &[], Some((1600.0, 800.0)), false, false, (0.0, 0.0), 0, crate::projectile::YoyoInputs::default(),
        );
        assert!(!s3[0].active, "the leash kill");
    }

    /// The dropped state (`:68693-68738`): extraUpdates 0, the negative
    /// penetrate lifts to 1, the 0.3 gravity, the 16 cap.
    #[test]
    fn w4_d10_s99_the_dropped_twin_falls() {
        let w = World::new("t".into(), 300, 200);
        let mut slots = vec![proj(556)];
        slots[0].ai[0] = -2.0;
        slots[0].extra_updates = 1;
        slots[0].penetrate = -1;
        ai_counterweight(
            &mut slots, 0, &w, &[], Some((1600.0, 800.0)), false, false, (0.0, 0.0), 0, crate::projectile::YoyoInputs::default(),
        );
        assert_eq!(slots[0].extra_updates, 0);
        assert_eq!(slots[0].penetrate, 1);
        assert!((slots[0].vel.y - 0.3).abs() < 1e-6);
        // The ghost state: alpha 255, damage 0.
        let mut s2 = vec![proj(556)];
        s2[0].ai[0] = -3.0;
        s2[0].damage = 20;
        s2[0].pos = Vec2::new(1795.0, 795.0);
        ai_counterweight(
            &mut s2, 0, &w, &[], Some((1600.0, 800.0)), false, false, (0.0, 0.0), 0, crate::projectile::YoyoInputs::default(),
        );
        assert_eq!(s2[0].alpha, 255);
        assert_eq!(s2[0].damage, 0);
    }

    /// The yoyoString radius grant (`:68451-68454`, W4-d10 live): the
    /// 125-px string grows +25%+10 → 166.25 BEFORE the flight states. A
    /// counterweight 150 px out caps to 125 without the grant and flies
    /// free (inside 166.25) with it.
    #[test]
    fn w4_d10_s99_the_yoyo_string_grows_the_radius() {
        let w = World::new("t".into(), 300, 200);
        let run = |yoyo_string: bool| {
            let mut slots = vec![proj(556), proj(541)];
            slots[1].ai[0] = 0.0;
            // 150 px right of the owner, flying right at 10.
            slots[0].pos = Vec2::new(1745.0, 795.0); // centre (1750, 800)
            slots[0].vel = Vec2::new(10.0, 0.0);
            let ins = crate::projectile::YoyoInputs {
                yoyo_string,
                ..crate::projectile::YoyoInputs::default()
            };
            ai_counterweight(
                &mut slots, 0, &w, &[], Some((1600.0, 800.0)), false, true, (0.0, 0.0), 0, ins,
            );
            Vec2::from(slots[0].center()).distance(Vec2::new(1600.0, 800.0))
        };
        let plain = run(false);
        let boosted = run(true);
        assert!((plain - 125.0).abs() < 1.0, "the plain 125 cap: {plain}");
        assert!(boosted > 140.0, "the grant frees the 150-px orbit: {boosted}");
    }

    /// The magicString ghost split (`:68679-68687`, W4-d10 live): the −1
    /// return state flips to −3 (the ghost: alpha 255, damage 0) and the
    /// 0.75-damage dropped twin rides the tick out — the parent's Centre
    /// anchor, the parent's velocity, `(int)(damage*0.75)` /
    /// `(int)(knockBack*0.75)`, ai0 = −2 at the dispatch.
    #[test]
    fn w4_d10_s99_the_magic_string_splits_the_ghost() {
        let w = World::new("t".into(), 300, 200);
        let mut slots = vec![proj(556)];
        slots[0].ai[0] = -1.0;
        slots[0].pos = Vec2::new(1795.0, 795.0); // centre (1800, 800)
        slots[0].vel = Vec2::new(4.0, -2.0);
        slots[0].damage = 20;
        slots[0].knock_back = 6.0;
        let ins = crate::projectile::YoyoInputs {
            magic_string: true,
            ..crate::projectile::YoyoInputs::default()
        };
        let tick = ai_counterweight(
            &mut slots, 0, &w, &[], Some((1600.0, 800.0)), false, false, (0.0, 0.0), 0, ins,
        );
        assert_eq!(slots[0].ai[0], -3.0, "the ghost transition");
        assert_eq!(slots[0].alpha, 255);
        assert_eq!(slots[0].damage, 0, "the ghost is harmless");
        let g = tick.ghost.expect("the dropped twin request");
        assert_eq!(g.kind, 556);
        assert_eq!((g.x, g.y), (1800.0, 800.0), "the Centre anchor");
        assert_eq!((g.vx, g.vy), (4.0, -2.0), "the parent's velocity");
        assert_eq!(g.damage, 15, "(int)(20*0.75)");
        assert_eq!(g.knock_back, 4.0, "(int)(6*0.75) as f32");
        // Without the grant the −1 state stays (the return seek runs).
        let mut s2 = vec![proj(556)];
        s2[0].ai[0] = -1.0;
        s2[0].pos = Vec2::new(1795.0, 795.0);
        let t2 = ai_counterweight(
            &mut s2, 0, &w, &[], Some((1600.0, 800.0)), false, false, (0.0, 0.0), 0,
            crate::projectile::YoyoInputs::default(),
        );
        assert_eq!(s2[0].ai[0], -1.0, "no grant, no split");
        assert!(t2.ghost.is_none());
    }

    /// The bounce (`:18431-18456`): a blocked move reverses the axis and
    /// blends 25% of the owner direction; over 6 the velocity halves.
    #[test]
    fn w4_d10_s99_the_counterweight_bounces_toward_the_owner() {
        let mut w = World::new("t".into(), 300, 200);
        let mut p = proj(556);
        p.vel = Vec2::new(8.0, 0.0);
        let tx = ((p.pos.x + p.w + 8.0) / 16.0) as i32;
        let ty = ((p.pos.y + p.h * 0.5) / 16.0) as i32;
        let i = w.index(tx, ty);
        w.tiles[i] = tr_core::tile::Tile { kind: 1, ..Default::default() };
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        let mut rng = CensusRng::default();
        let mut gen_rng = tr_core::UnifiedRandom::new(0);
        let mut dust = tr_core::particles::DustPool::new();
        let dust_ctx = tr_core::particles::SpawnCtx::default();
        counterweight_move(
            &mut p,
            &mut w,
            Some((1600.0, 800.0)),
            0,
            &mut rng,
            &mut gen_rng,
            &mut dust,
            &dust_ctx,
        );
        // The X reverse: -8; the owner direction (-5,-5) normalized blends
        // 25% at speed 8: vel (-8,0)*0.75 + (-1.41,-1.41) = (-7.41,-1.41),
        // len 7.55 > 6 → the whole velocity halves.
        assert!(p.vel.x < 0.0, "the reverse");
        assert!(p.vel.length() <= 6.0, "the over-6 halving");
        // A04-0028 — the blocked move draws the prologue's `Next(3)`.
        assert_eq!(rng.ranges, vec![(0, 3)]);
    }

    /// W4-d10 — `Player.Counterweight`'s equip gate + counterweight arm
    /// (`Player.cs:12434-12437`/`:12470-12490`): no grants → no request;
    /// `counterWeight > 0` with one live yoyo and no counterweight → the
    /// rolled kind at the owner's Centre, the 16-speed aim at the hit
    /// point, the HIT's damage, `(kb+6)/2` knockback, ai0 = 0 (the first).
    #[test]
    fn w4_d10_s99_the_counterweight_lane_spawns_the_first_weight() {
        let w = World::new("t".into(), 300, 200);
        let mut pl = crate::player::Player::spawn(&w);
        pl.x = 1600.0 - crate::player::WIDTH * 0.5;
        pl.y = 800.0 - pl.height * 0.5; // centre (1600, 800)
        let slots = vec![proj(541)]; // the Wood Yoyo, ai0 = 0 (flying)
        // The gate: no grants.
        assert!(counterweight_spawn(&slots, 0, &pl, (1700.0, 800.0), 20, 4.0).is_none());
        pl.counter_weight = 559;
        let req = counterweight_spawn(&slots, 0, &pl, (1700.0, 800.0), 20, 4.0)
            .expect("the counterweight arm");
        assert_eq!(req.kind, 559);
        assert_eq!((req.x, req.y), (1600.0, 800.0), "the owner Centre");
        assert_eq!((req.vx, req.vy), (16.0, 0.0), "the 16-speed aim");
        assert_eq!(req.damage, 20, "the HIT's damage");
        assert_eq!(req.knock_back, 5.0, "(4+6)/2");
        assert_eq!(req.ai0, 0.0, "the first counterweight's 0f default");
        // The vanity override (`:12478-12481`).
        pl.vanity_counter_weight = 557;
        let req2 = counterweight_spawn(&slots, 0, &pl, (1700.0, 800.0), 20, 4.0).unwrap();
        assert_eq!(req2.kind, 557, "the vanity kind wins");
    }

    /// W4-d10 — the scan's counts (`Player.cs:12441-12459`): the dropped
    /// twins (ai0 = −2) count for NEITHER side; a second live counterweight
    /// blocks the spawn (`num3 < num2` fails); the follow-up weight seeds
    /// ai0 = 1 (`num3 > 0`).
    #[test]
    fn w4_d10_s99_the_scan_counts_and_the_followup_seeds_one() {
        let w = World::new("t".into(), 300, 200);
        let mut pl = crate::player::Player::spawn(&w);
        pl.counter_weight = 559;
        // One yoyo + one dropped yoyo + one dropped weight: num2 = 1,
        // num3 = 0 → the spawn fires at ai0 = 0.
        let mut dropped_yoyo = proj(541);
        dropped_yoyo.ai[0] = -2.0;
        let mut dropped_cw = proj(556);
        dropped_cw.ai[0] = -2.0;
        let slots = vec![proj(541), dropped_yoyo, dropped_cw];
        let req = counterweight_spawn(&slots, 0, &pl, (1700.0, 800.0), 20, 4.0).unwrap();
        assert_eq!(req.ai0, 0.0, "the dropped slots count for neither side");
        // A LIVE weight: num3 = 1 = num2 → no spawn.
        let slots2 = vec![proj(541), proj(556)];
        assert!(counterweight_spawn(&slots2, 0, &pl, (1700.0, 800.0), 20, 4.0).is_none());
        // Two yoyos + one live weight: num3 = 1 < num2 = 2 → ai0 = 1.
        let slots3 = vec![proj(541), proj(541), proj(556)];
        let req3 = counterweight_spawn(&slots3, 0, &pl, (1700.0, 800.0), 20, 4.0).unwrap();
        assert_eq!(req3.ai0, 1.0, "the follow-up state");
        // A foreign owner's yoyo never counts.
        let mut foreign = proj(541);
        foreign.owner = 1;
        assert!(counterweight_spawn(&[foreign], 0, &pl, (1700.0, 800.0), 20, 4.0).is_none());
    }

    /// W4-d10 — the glove's second yoyo (`Player.cs:12460-12469`): with
    /// `yoyoGlove` and num2 < 2 the LAST live yoyo's type/damage/knockBack
    /// clone at the owner's Centre, ai0 = 1; two live yoyos block it (and
    /// without a counterweight grant nothing else fires).
    #[test]
    fn w4_d10_s99_the_glove_clones_the_last_yoyo() {
        let w = World::new("t".into(), 300, 200);
        let mut pl = crate::player::Player::spawn(&w);
        pl.yoyo_glove = true;
        let mut first = proj(541);
        first.damage = 9;
        first.knock_back = 2.5;
        // The scan skips `ai[0] == -2` (the dropped twin, `:12454`), so only
        // the 555 counts: num2 = 1 < 2 and `num` lands on the 555.
        first.ai[0] = -2.0;
        let mut last = proj(555); // The Eye of Cthulhu
        last.damage = 30;
        last.knock_back = 5.0;
        let slots = vec![first, last];
        let req = counterweight_spawn(&slots, 0, &pl, (1700.0, 800.0), 99, 9.0).unwrap();
        assert_eq!(req.kind, 555, "the LAST live yoyo (`num = i`)");
        assert_eq!(req.damage, 30, "the source slot's damage, not the hit's");
        assert_eq!(req.knock_back, 5.0);
        assert_eq!(req.ai0, 1.0, "the doubled-yoyo flight state");
        // num2 = 2 → the glove arm blocks; no counterWeight → nothing.
        let two = vec![proj(541), proj(541)];
        assert!(counterweight_spawn(&two, 0, &pl, (1700.0, 800.0), 20, 4.0).is_none());
        // The glove with NO live yoyo (`num < 0`) spawns nothing.
        assert!(counterweight_spawn(&[], 0, &pl, (1700.0, 800.0), 20, 4.0).is_none());
    }

    /// The 535 row (`Projectile.cs:6134-6146`): 18×18, aiStyle 100,
    /// friendly, penetrate −1, tileCollide false, magic, ignoreWater, the
    /// stock timeLeft. projFrames 535 = 12 (Main.cs:8834's table).
    #[test]
    fn w4_d10_s100_the_medusa_row_is_verbatim() {
        let d = proj_data(535).unwrap();
        assert_eq!((d.w, d.h), (18.0, 18.0));
        assert_eq!(d.ai_style, 100);
        assert_eq!(d.penetrate, -1);
        assert!(!d.tile_collide);
        assert!(d.magic);
        assert!(d.ignore_water);
        assert_eq!(proj_frames(535), 12);
        // The ray kind 536 — the LITERAL (d11's `MEDUSA_HEAD_RAY` const
        // is the one definition at merge; d10's duplicate is dropped,
        // the keep-one hunk executed). RE-PINNED to d11's landed row
        // shape (`6aca9b7f`, `Projectile.cs:6147-6159`): 10×10, aiStyle
        // 101, penetrate −1, tileCollide false, magic, ignoreWater, the
        // stock timeLeft. On THIS branch the row is absent (the spawn
        // declines) — the assertions below are the POST-MERGE pin
        // (code-only mode: WRITTEN NOT RUN until the d11 merge lands
        // the row; the crosschecks doc §2).
        let ray = proj_data(536).expect("d11's 536 row (the post-merge pin)");
        assert_eq!((ray.w, ray.h), (10.0, 10.0));
        assert_eq!(ray.ai_style, 101);
        assert_eq!(ray.penetrate, -1);
        assert!(!ray.tile_collide);
        assert!(ray.magic);
        assert!(ray.ignore_water);
        assert_eq!(ray.time_left, 3600);
    }

    /// The head ticks (`:45271-45332`): the cadence 15 (the slow-magic
    /// 2.5× → 37), the frame machine's DOUBLE frameCounter++ quirk, the
    /// mouse-sign facing + the direction-pinned velocity, the soundDelay
    /// 4/0 latch + the NPCKilled-17 cue.
    #[test]
    fn w4_d10_s100_the_frame_machine_and_cue_latch() {
        let w = World::new("t".into(), 300, 200);
        let mut pl = crate::player::Player::spawn(&w);
        pl.channel = true;
        let mut p = proj(535);
        // ai0 = 0 → flag2 false: the idle 0-7 frame ladder, ONE
        // frameCounter++ per tick; the soundDelay pins 0, no cue.
        let mut rng = CensusRng::default();
        let tick = ai_medusa_head(
            &mut p, &w, &[], Some(&mut pl), Some(Vec2::new(1.0, 0.0)), 0, &mut rng,
        );
        assert_eq!(p.frame_counter, 1, "the idle single increment");
        assert_eq!(p.sound_delay, 0);
        assert!(p.wants_sound.is_none());
        assert_eq!(p.direction, 1, "the mouse sign");
        assert_eq!(p.vel, Vec2::new(1.0, 0.0), "the pinned velocity");
        assert_eq!(p.time_left, 2, "the tail pin");
        assert!(tick.held, "the tail ran");
        assert_eq!(tick.facing, Some(1));
        // ai0 = 61 → flag2 true: the 8-11 ladder, the DOUBLE increment
        // (frame_counter += 2), the cue + soundDelay 4.
        let mut q = proj(535);
        q.ai[0] = 61.0;
        q.frame = 8;
        let mut rng2 = CensusRng::default();
        let tick2 = ai_medusa_head(
            &mut q, &w, &[], Some(&mut pl), Some(Vec2::new(-1.0, 0.0)), 0, &mut rng2,
        );
        assert_eq!(q.frame_counter, 2, "the DOUBLE quirk (:45294-45295)");
        assert_eq!(q.sound_delay, 4);
        assert_eq!(q.wants_sound.map(|s| (s.0, s.1)), Some((4, 17)));
        assert_eq!(q.direction, -1);
        assert!(tick2.held);
    }

    /// The release Kill (`:45336-45340`): `!channel` kills BEFORE the
    /// tail — no held write, no anchor.
    #[test]
    fn w4_d10_s100_the_release_kills_before_the_tail() {
        let w = World::new("t".into(), 300, 200);
        let mut pl = crate::player::Player::spawn(&w);
        pl.channel = false;
        let mut p = proj(535);
        let mut rng = CensusRng::default();
        let tick = ai_medusa_head(
            &mut p, &w, &[], Some(&mut pl), Some(Vec2::X), 0, &mut rng,
        );
        assert!(!p.active);
        assert!(!tick.held, "the Kill returns before the tail");
        assert!(tick.facing.is_none());
        assert_eq!(rng.floats, 0);
    }

    /// The fire window (`:45341-45406`): a chaseable NPC in range + line
    /// of sight triggers the CheckMana pay, the strike request, the
    /// ai0 = 60 pin and the `num5` average-rotation handback. The AI body
    /// itself draws ZERO — the four scatter rays (`:45396-45401`) are
    /// rolled by the pool AFTER the strike rays' `Damage()` walks (the C#
    /// order, `:45373-45387` then `:45396-45401`).
    #[test]
    fn w4_d10_s100_the_fire_window_pays_and_hands_back_the_rotation() {
        let w = World::new("t".into(), 300, 200);
        let mut pl = crate::player::Player::spawn(&w);
        pl.channel = true;
        pl.mana = 100;
        pl.mana_cost = 1.0;
        let mut p = proj(535);
        p.damage = 40;
        // The zombie 100 px right of the head — in the 320 radius, the
        // empty world gives the line of sight.
        let mut n = Npc::new(crate::npc::NpcKind::Zombie, p.pos.x + 100.0, p.pos.y, 1, 0.0);
        n.hp = 40;
        n.max_hp = 40;
        let mut rng = CensusRng::default();
        let tick = ai_medusa_head(
            &mut p, &w, &[n], Some(&mut pl), Some(Vec2::X), 0, &mut rng,
        );
        assert_eq!(tick.strikes.len(), 1, "the one target");
        assert_eq!(tick.strikes[0].0, 0);
        assert!(tick.scatter_rotation.is_some(), "the 4-ray rotation");
        assert_eq!(p.ai[0], 60.0, "the fire pin");
        assert!(p.net_update);
        assert!(rng.ranges.is_empty(), "the AI draws zero");
        assert_eq!(rng.floats, 0, "the scatter rolls moved to the pool");
        // The mana pay ran (the row-less channel_item pays 0 — the
        // CheckMana evaluation itself is the witness: slow_magic_use
        // cleared, the bar untouched at amount 0).
        assert_eq!(pl.mana, 100);
        assert!(!pl.slow_magic_use);
        // The next tick: ai0 = 60 → flag2 true, 59 % 15 != 0 → no fire.
        let mut rng2 = CensusRng::default();
        let tick2 = ai_medusa_head(
            &mut p, &w, &[], Some(&mut pl), Some(Vec2::X), 0, &mut rng2,
        );
        assert!(tick2.scatter_rotation.is_none());
        assert_eq!(rng2.floats, 0);
    }

    /// The hand anchor (`:45414-45424`): the OffsetsPlayerOnhand row 0
    /// (6,19)×2 = (12,38), minus the (40−20, 56−42)/2 = (10,7) correction
    /// → (2,31); MountedCenter − (10,21) + (2,31) + zero (6,−14) =
    /// center + (−2,−4); RotatedRelativePoint at rotation 0 is the
    /// identity (+ the gfxOffY pair), minus the pinned velocity (1,0),
    /// `.Floor()` truncates, the Center setter subtracts width/2 = 9.
    #[test]
    fn w4_d10_s100_the_hand_anchor_pins_the_marker() {
        let w = World::new("t".into(), 300, 200);
        let mut pl = crate::player::Player::spawn(&w);
        pl.channel = true;
        pl.x = 1600.0;
        pl.y = 800.0;
        pl.body_frame = 0;
        let mut p = proj(535);
        let mut rng = CensusRng::default();
        let tick = ai_medusa_head(
            &mut p, &w, &[], Some(&mut pl), Some(Vec2::X), 0, &mut rng,
        );
        assert!(tick.held);
        let (cx, cy) = pl.center(); // (1610, 821)
        // center + (−2,−4) − vel(1,0) = (cx−3, cy−4); Floor is exact on
        // the integers; the box anchors at −9. `UpdatePosition` then adds
        // vel(1,0) back (`:19878`), so the final position is (cx−2, cy−4).
        assert_eq!(p.pos, Vec2::new(cx - 2.0 - 9.0, cy - 4.0 - 9.0));
        assert_eq!(p.rot, 0.0, "the gravDir=1 rotation");
        assert_eq!(p.sprite_direction, p.direction);
    }

    /// c1910 — the fire origin is the PRE-tail Centre (`Projectile.cs:45359`
    /// `position = Center`): the average strike rotation is measured from
    /// the slot centre at the AI head, BEFORE the tail re-anchors `Center`
    /// to the hand (`:45424`). (The pool's 536 spawn positions/velocities
    /// read the same pre-tail centre — `projectile.rs` F151 c1733.)
    #[test]
    fn w4_d10_s100_the_fire_origin_is_the_pre_tail_centre() {
        let w = World::new("t".into(), 300, 200);
        let mut pl = crate::player::Player::spawn(&w);
        pl.channel = true;
        pl.mana = 100;
        pl.mana_cost = 1.0;
        pl.x = 1600.0;
        pl.y = 800.0;
        let mut p = proj(535);
        p.damage = 40;
        let head = Vec2::from(p.center());
        let mut n = Npc::new(crate::npc::NpcKind::Zombie, p.pos.x + 100.0, p.pos.y, 1, 0.0);
        n.hp = 40;
        n.max_hp = 40;
        let nc = npc_center(&n);
        let mut rng = CensusRng::default();
        let tick = ai_medusa_head(
            &mut p, &w, &[n], Some(&mut pl), Some(Vec2::X), 0, &mut rng,
        );
        let want = nc - head;
        let want_num5 = want.y.atan2(want.x);
        let got = tick.scatter_rotation.expect("the fire tick hands back num5");
        assert!(
            (got - want_num5).abs() < 1e-6,
            "num5 is measured from the pre-tail Centre: got {got}, want {want_num5}"
        );
        // The tail re-anchors Center to the hand (`:45424`): the post-call
        // centre differs, so a post-tail read could not yield `want_num5`.
        assert_ne!(Vec2::from(p.center()), head, "the tail moves Center (:45424)");
    }

    /// A04-0028 — `HandleMovement`'s blocked-move tile-cut prologue
    /// (`Projectile.cs:17926-18001`) for the aiStyle 91-100 movement wrappers:
    /// on every `flag` move the 484 rolling-cactus walk runs first, then the
    /// unconditional `Main.rand.Next(3)` draw (even when the owner / friendly
    /// / damage gate fails) and the CrackedBricks (481-483) walk on a 0 roll.
    /// The gate is `owner == local_owner && (friendly || hostile) && damage > 0`
    /// and lives in `cut_tiles_in_flight_box`.
    #[test]
    fn a04_0028_blocked_move_cut_prologue_rolls_and_cuts() {
        #[derive(Default)]
        struct RollRng {
            roll: i32,
            ranges: Vec<(i32, i32)>,
        }
        impl DropRng for RollRng {
            fn next_range(&mut self, min: i32, max: i32) -> i32 {
                self.ranges.push((min, max));
                self.roll.clamp(min, max - 1)
            }
            fn next_float(&mut self) -> f32 {
                0.0
            }
        }
        fn put(w: &mut World, x: i32, y: i32, kind: u16) {
            let i = w.index(x, y);
            w.tiles[i] = tr_core::tile::Tile { kind, ..Default::default() };
            w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        // The 523 fixture: 10×10 box at (326, 320), velocity +20 into the
        // wall column at tile x=22. Whether or not 481/484 are solid, the
        // post-collision `pos + vel` flight box covers (21,19) and (21,20).
        fn bubble_world() -> World {
            let mut w = World::new("t".into(), 300, 200);
            for y in 18..24 {
                let i = w.index(22, y);
                w.tiles[i] = tr_core::tile::Tile { kind: 1, ..Default::default() };
                w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
            }
            put(&mut w, 21, 19, 484);
            put(&mut w, 21, 20, 481);
            w
        }
        fn bubble() -> Projectile {
            let mut p = proj(523);
            p.pos = Vec2::new(326.0, 320.0);
            p.vel = Vec2::new(20.0, 0.0);
            p
        }

        // 1) The gate fails (damage 0, neither friendly nor hostile): the
        // blocked move still consumes exactly ONE Next(3), cuts nothing.
        let mut w = bubble_world();
        let mut p = bubble();
        let mut rng = RollRng::default();
        toxic_bubble_move(&mut p, &mut w, 0, &mut rng);
        assert!(!p.active, "the blocked bubble dies on the wall");
        assert_eq!(rng.ranges, vec![(0, 3)], "the unconditional Next(3)");
        assert!(w.tile(21, 19).is_some_and(|t| t.active()), "damage 0 cuts no 484");
        assert!(w.tile(21, 20).is_some_and(|t| t.active()), "damage 0 cuts no 481");

        // 2) The gate passes, roll 1: the 484 is cut, the cracked brick stays.
        let mut w = bubble_world();
        let mut p = bubble();
        p.friendly = true;
        p.damage = 10;
        let mut rng = RollRng { roll: 1, ranges: Vec::new() };
        toxic_bubble_move(&mut p, &mut w, 0, &mut rng);
        assert_eq!(rng.ranges, vec![(0, 3)]);
        assert!(w.tile(21, 19).is_some_and(|t| !t.active()), "484 cut on every blocked move");
        assert!(w.tile(21, 20).is_some_and(|t| t.active()), "roll 1 keeps the cracked brick");
        assert!(
            p.wants_cut_kill_drops.iter().any(|k| k.kind == 484),
            "the 484 KillTile record is forwarded"
        );

        // 3) The gate passes, roll 0: the cracked brick is cut too.
        let mut w = bubble_world();
        let mut p = bubble();
        p.friendly = true;
        p.damage = 10;
        let mut rng = RollRng::default();
        toxic_bubble_move(&mut p, &mut w, 0, &mut rng);
        assert_eq!(rng.ranges, vec![(0, 3)]);
        assert!(w.tile(21, 19).is_some_and(|t| !t.active()), "484 cut");
        assert!(w.tile(21, 20).is_some_and(|t| !t.active()), "roll 0 cuts the cracked brick");
        assert!(p.wants_cut_kill_drops.iter().any(|k| k.kind == 481), "the 481 record");

        // 4) A foreign owner fails the `owner == local_owner` gate: roll only.
        let mut w = bubble_world();
        let mut p = bubble();
        p.friendly = true;
        p.damage = 10;
        p.owner = 1;
        let mut rng = RollRng::default();
        toxic_bubble_move(&mut p, &mut w, 0, &mut rng);
        assert_eq!(rng.ranges, vec![(0, 3)]);
        assert!(w.tile(21, 19).is_some_and(|t| t.active()), "foreign owner cuts nothing");

        // 5) The other four wrappers consume the same Next(3) on a blocked
        // move (496 shadowflame, 514 nail, 524 ichor splash, 556 counterweight).
        let solid = |w: &mut World, x: i32, y: i32| {
            let i = w.index(x, y);
            w.tiles[i] = tr_core::tile::Tile { kind: 1, ..Default::default() };
            w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        };
        // 496: 40x40 projectile whose 10x10 centred box sits at (1604, 815)
        // moving +4 into tile (101, 50) at px 1616 (the pre-collision box
        // 1604..1614 is clear of the wall face, the target 1608..1618 overlaps
        // it; the clipped velocity is 2).
        let mut w = World::new("t".into(), 300, 200);
        solid(&mut w, 101, 50);
        let mut p = proj(496);
        p.pos = Vec2::new(1589.0, 800.0);
        p.vel = Vec2::new(4.0, 0.0);
        let mut rng = RollRng::default();
        shadowflame_move(&mut p, &mut w, 0, &mut rng);
        assert_eq!(rng.ranges, vec![(0, 3)], "496 blocked move");

        // 514: 4×4 centred box at (1591, 803) moving +8 into tile (100, 50).
        let mut w = World::new("t".into(), 300, 200);
        solid(&mut w, 100, 50);
        let mut p = proj(514);
        p.pos = Vec2::new(1588.0, 800.0);
        p.vel = Vec2::new(8.0, 0.0);
        let mut rng = RollRng::default();
        nail_move(&mut p, &mut w, 0, &mut rng);
        assert_eq!(rng.ranges, vec![(0, 3)], "514 blocked move");

        // 524: 10×10 box at (1588, 800) moving (6, 2) into tile (100, 50).
        let mut w = World::new("t".into(), 300, 200);
        solid(&mut w, 100, 50);
        let mut p = proj(524);
        p.pos = Vec2::new(1588.0, 800.0);
        p.vel = Vec2::new(6.0, 2.0);
        let mut rng = RollRng::default();
        ichor_splash_move(&mut p, &mut w, 0, &mut rng);
        assert_eq!(rng.ranges, vec![(0, 3)], "524 blocked move");

        // 556: 10×10 counterweight at (1600, 800) moving +8 into tile (101, 50).
        let mut w = World::new("t".into(), 300, 200);
        solid(&mut w, 101, 50);
        let mut p = proj(556);
        p.vel = Vec2::new(8.0, 0.0);
        let mut rng = RollRng::default();
        let mut gen_rng = tr_core::UnifiedRandom::new(0);
        let mut dust = tr_core::particles::DustPool::new();
        let dust_ctx = tr_core::particles::SpawnCtx::default();
        counterweight_move(
            &mut p,
            &mut w,
            Some((1600.0, 800.0)),
            0,
            &mut rng,
            &mut gen_rng,
            &mut dust,
            &dust_ctx,
        );
        assert_eq!(rng.ranges, vec![(0, 3)], "556 blocked move");

        // 1079's dropped twin (`ai[0] == -2`, damage 0.75x > 0) also rolls
        // the prologue FIRST, before its `HitTiles` dust draws.
        let mut w = World::new("t".into(), 300, 200);
        solid(&mut w, 101, 50);
        let mut p = proj(1079);
        p.ai[0] = -2.0;
        p.vel = Vec2::new(8.0, 0.0);
        let mut rng = RollRng::default();
        counterweight_move(
            &mut p,
            &mut w,
            Some((1600.0, 800.0)),
            0,
            &mut rng,
            &mut gen_rng,
            &mut dust,
            &dust_ctx,
        );
        assert_eq!(rng.ranges.first(), Some(&(0, 3)), "the dropped twin's blocked move");
        assert!(!p.active, "the X block kills the dropped twin");
    }
}
