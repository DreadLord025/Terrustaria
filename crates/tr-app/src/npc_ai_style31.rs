//! The Spazmatism's aiStyle-31 machine (S1-D-3 aiStyle-31) — `NPC.AI()`'s
//! `else if (this.aiStyle == 31)` arm (`NPC.cs:27203-27822`). Type 126
//! (Spazmatism) is the style's ONLY user (`SetDefaults` case 126,
//! `NPC.cs:10579-10595`: 100x110, aiStyle 31, def 10, dmg 50, 23000 HP,
//! kb 0, noGravity + noTileCollide, boss, value 120000).
//!
//! Citations are 1.4.6.2 (`decompiled/Terraria/NPC.cs`) throughout.
//! The machine: the invalid-target retarget (`:27205-27208`), the
//! bottom-anchored aim `num438` with the ±6.283 wrap and the 0.15
//! shortest-path turn with the twice-applied snap band (`:27210-27263`),
//! the every-tick `Next(5)` dust gate (`:27264`), the twin-alive despawn
//! discouragement (`:27270-27279`), the day/dead flee (`:27292-27297`),
//! phase 0's hover/shot → dash → decay cycle (`:27298-27519`), the 40%
//! hp hand-off into the spin-up/spin-down (`:27510-27517`,
//! `:27520-27579`) and phase 3's approach/flamethrower/dash cycle with
//! the 1.5x damage / +18 defense writes (`:27581-27583`).
//!
//! RNG order on the caller's `UpdateNPCs` stream (`Main.cs:18047`), all
//! draws preserved even where the visual is a documented skip:
//! 1. `Next(5)` dust gate — EVERY tick, before the day gate (`:27264`);
//! 2. phase-0 shot jitter: `Next(-40, 41) * 0.05` X then Y
//!    (`:27424-27425`);
//! 3. spin transition burst, only when NOT entering `ai[0] == 3`:
//!    `PlaySound(3)`'s case-3 pitch roll `Next(-10, 11)`
//!    (`LegacySoundPlayer.cs:670`) FIRST (`:27554`), then
//!    2 x (3 gores x 4 draws: `Next(-30, 31) * 0.2` pair `:27557-27559`
//!    plus the two `Gore.NewGore` velocity kicks `Gore.cs:1401-1402`)
//!    = 24 gore draws, then 20 dusts x 2 argument draws (`:27563`) = 40
//!    — 65 call-site draws (185 with the 6 `Dust.NewDust` internals per
//!    dust);
//! 4. per-tick spin dust: 2 draws `Next(-30, 31) * 0.2` (`:27568`),
//!    also on the transition tick, AFTER the burst;
//! 5. phase-3 laser jitter: `Next(-40, 41) * 0.01` — Y FIRST (`:27721`)
//!    then X (`:27722`), reversed vs the phase-0 shot.
//!
//! Deliberate stand-ins (house pattern, recorded in ANALYSIS):
//! - `Main.expertMode` / `Main.getGoodWorld` ride [`Style31Env`]; the
//!   live style-31 dispatch (`npc.rs`) passes `expert:
//!   player.buffs.expert_mode` and `get_good: world.seeds.contains(FOR_THE_WORTHY)`,
//!   so the expert/getGood branches are LIVE. `CLASSIC_SOLO` is only the
//!   kind-fallback / test env (classic, false/false).
//! - `NPC.IsMechQueenUp` (`NPC.cs:6899-6914`) reads `mechQueen`, the
//!   latch the type-127 head writes at `:27829`. The port carries the latch
//!   as `Npc::mech_queen_latch` (set by `spawn_mech_queen` and re-armed by
//!   the head's own style-32 arm) and the sim stamps the queen's
//!   [`MechQueenAnchor`] at this NPC's slot turn (`world_sim/npcs.rs`), so
//!   the orbit-anchor / 14-speed / 1200-tick branches are LIVE (a04-s092-1).
//!   The arm writes `Npc::reflects_projectiles`: `false` every tick
//!   (`NPC.cs:27291`) and `true` while the Mech Queen is up in the spin
//!   (`:27524`).
//! - The twin-alive loop (`:27272-27278`) scans the other active
//!   125/126 slots; the pure fn takes their `timeLeft`s in slot order
//!   ([`Style31Env::twin_time_lefts`]). The live style-31 dispatch
//!   (`npc.rs`) passes the sim-stamped `self.twin_time_lefts.clone()`;
//!   `CLASSIC_SOLO` (empty list) is only the kind-fallback / test env.
//! - `DiscourageDespawn` (`NPC.cs:7292-7299`) raises `timeLeft`; the
//!   port's `despawn_timer` carries a -1 "no timer" sentinel
//!   (`npc.rs`'s `encourage_despawn` convention), so the gate and the
//!   raise only run on an ACTIVE timer (>= 0).
//! - `Main.netMode != 1` is constant-true (the port is single-player,
//!   netMode 0): the shot blocks and the discourage loop always run.
//! - The dust VISUALS are W4-e2's second batch (sites 27266/27563/
//!   27568): the gate drip, the 20-dust hand-off burst and the per-tick
//!   spin dust spawn through the live `DustPool` (`npc_dust.rs`'s
//!   shared twins' emitters) on the same stream, argument draws first.
//!   The gore bodies (144/7/6) spawn through `GorePool::new_gore`; their
//!   argument pairs plus the `Gore.cs:1401-1402` velocity kicks are
//!   consumed here in order. The spin hand-off's sounds are queued
//!   (`NpcHitPitched(next_range(-10, 11))` at `:27554`, the pitch
//!   pre-rolled at the call site, `Roar(0)` at `:27565`) and so is the
//!   phase-3 dash's `Roar(0)` (`:27761`); the flamethrower's Item34 loop
//!   (`:27687`) queues its play (S1-E-21g).
//! - `reflectsProjectiles = false` (`:27291`) / `= true` under the
//!   Mech Queen (`:27524`): the port writes `Npc::reflects_projectiles`
//!   every tick (the reset before the day gate, the arming inside the
//!   spin under the queen).
//! - `HitSound = SoundID.NPCHit4` (`:27581`, re-written every phase-3
//!   tick): the static per-kind table has
//!   `Spazmatism => "NPC_Hit_1"` (the `SetDefaults` row, `NPC.cs:10587`);
//!   `Npc::strike_hit_cue` (`npc.rs`) overrides to `"NPC_Hit_4"`
//!   while the Spazmatism sits in the terminal phase 3 (`ai[0] == 3`,
//!   the same window the C# rewrite covers; a04-s092-5(c)).
//! - `GetAttackDamage_ForProjectiles(25, 22)` / `(30, 27)`
//!   (`NPC.cs:7086-7089`, `Utils.Remap` over the difficulty): classic
//!   25 / 30, expert 22 / 27 — the env's `expert` bool picks the
//!   endpoint (no master difficulty in the port).
//! - `num482 = num481` (`:27327`) and the queen tail's first
//!   `num496`/`num497` pair (`:27741-27742`, overwritten at
//!   `:27743-27744`) are dead C# stores — dropped, no behaviour.

use crate::npc::{Npc, NpcKind};
use crate::player::Player;
use tr_core::{UnifiedRandom, World};

/// The Mech Queen anchor the `IsMechQueenUp` branches read: the type-127
/// body's `GetMechQueenCenter()` (`NPC.cs:51560-51567` — `Center +
/// (0, -14)`, the caller applies the offset) and its `velocity.X`
/// (`:27287`'s `nPC2.velocity.X * 0.025f` orbit tilt).
#[derive(Clone, Copy, Debug)]
pub struct MechQueenAnchor {
    pub center_x: f32,
    pub center_y: f32,
    pub vx: f32,
}

/// The world/difficulty inputs the pure machine cannot read itself.
pub struct Style31Env<'a> {
    /// The OTHER active type-125/126 NPCs' `timeLeft`s in slot order
    /// (`:27272-27278`'s `num474 != whoAmI` scan). Empty = no twin.
    pub twin_time_lefts: &'a [i32],
    /// `NPC.IsMechQueenUp` (`:6899-6914`) — None = no Mech Queen.
    pub mech_queen: Option<MechQueenAnchor>,
    /// `Main.expertMode` — the live dispatch passes `player.buffs.expert_mode`.
    pub expert: bool,
    /// `Main.getGoodWorld` — the live dispatch passes the FOR_THE_WORTHY seed flag.
    pub get_good: bool,
}

impl Style31Env<'static> {
    /// The fallback/test env: classic single-player, no twin list,
    /// no Mech Queen (the live style-31 dispatch builds its env from sim
    /// state; the kind-match fallback still uses this constant).
    pub const CLASSIC_SOLO: Style31Env<'static> = Style31Env {
        twin_time_lefts: &[],
        mech_queen: None,
        expert: false,
        get_good: false,
    };
}

/// `NPC.TargetClosest()` (`NPC.cs:78605-78619`) through the shared
/// selection (`npc_target.rs`) — the single session player as slot 0,
/// the stock aggro/no-aggro/tank values (the S1-D-3p convention).
fn target_closest(npc: &mut Npc, world: &World, player: &Player) {
    // Audit 4 c12732 — the per-kind `npcTypeNoAggro` flag and the tank-pet
    // box ride `session_candidate_for` (`NPC.cs:78642`/`:78654`).
    let cand = crate::npc_target::session_candidate_for(player, npc.kind);
    // The `EverLastingTicker` stamp's only reader is the unported
    // target-line fade — 0 until the caller migration (S1-D-3p).
    crate::npc_target::target_closest(npc, world, &[cand], true, 31, 0);
}

/// `NPC.ClearTarget()` (`NPC.cs:43407-43410`): `target = 255`.
fn clear_target(npc: &mut Npc) {
    npc.target = 255;
}

/// The aim `num438` (`NPC.cs:27210-27220`). The C# calls
/// `Math.Atan2(x: A, y: B)` with NAMED arguments — the value bound to
/// `y` (the NPC's bottom − 59 minus the player's centre Y) is the
/// atan2 numerator; the halves are INTEGER divisions (`width / 2`,
/// `height / 2`).
fn aim_rotation(npc: &Npc, player: &Player) -> f32 {
    let (w, h) = npc.size();
    let a = npc.x + (w as i32 / 2) as f32 - player.x - (player.width as i32 / 2) as f32;
    let b = npc.y + h - 59.0 - player.y - (player.height as i32 / 2) as f32;
    let mut num438 = (b as f64).atan2(a as f64) as f32 + 1.57;
    // `:27213-27220` — the ±6.283 wrap (the C#'s truncated 2π).
    if num438 < 0.0 {
        num438 += 6.283;
    } else if (num438 as f64) > 6.283 {
        num438 -= 6.283;
    }
    num438
}

/// One axis of the C#'s approach (`:27344-27375`, `:27634-27665` — the
/// two blocks are identical): step `accel` toward the normalized
/// target, with the unconditional double-add on a sign reversal.
fn approach_axis(v: &mut f32, target: f32, accel: f32) {
    if *v < target {
        *v += accel;
        if *v < 0.0 && target > 0.0 {
            *v += accel;
        }
    } else if *v > target {
        *v -= accel;
        if *v > 0.0 && target < 0.0 {
            *v -= accel;
        }
    }
}

/// The ±0.1 dead-band clamp (`:27480-27487`, `:27571-27578`,
/// `:27792-27799` — the C# compares in double).
fn clamp_dead_band(v: &mut f32) {
    if (*v as f64) > -0.1 && (*v as f64) < 0.1 {
        *v = 0.0;
    }
}

/// One fixed step of the Spazmatism (type 126) through the aiStyle-31
/// arm (`NPC.cs:27203-27822`), ending with the `noTileCollide`
/// integration (`NPC.cs:91729-91742`; the unconditional X dead-band
/// just above it is `:91712-91715`) — `oldPosition`/`oldDirection`,
/// `position += velocity` and the WetCollision strip;
/// `UpdateCollision` does not run, so `oldVelocity`
/// and the collide flags are left untouched).
/// The caller's `rng` is the `UpdateNPCs` stream; the draw order is the
/// module header's list.
pub fn spazmatism_ai(
    npc: &mut Npc,
    world: &World,
    player: &Player,
    rng: &mut UnifiedRandom,
    env: &Style31Env,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
    gore: &mut tr_core::gore::GorePool,
) {
    debug_assert_eq!(npc.kind, NpcKind::Spazmatism);
    ai_body(npc, world, player, rng, env, dust, dust_ctx, gore);
    // The C#'s `return`s leave `AI()` only — `NPC.Update`'s
    // `noTileCollide` tail (`NPC.cs:91729-91742`, preceded by the
    // unconditional |vx|<0.005 X dead-band at `:91712-91715`) still
    // runs: the `oldPosition`/
    // `oldDirection` capture, `position += velocity` and the WetCollision
    // buff strip, without touching `oldVelocity`/`collideX`/`collideY`.
    npc.integrate_no_tile_collide(world);
}

/// The arm body proper — every `return` mirrors the C#'s `return` out
/// of `AI_031`'s block (the integration tail above still runs).
fn ai_body(
    npc: &mut Npc,
    world: &World,
    player: &Player,
    rng: &mut UnifiedRandom,
    env: &Style31Env,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
    gore: &mut tr_core::gore::GorePool,
) {
    let (w, h) = npc.size();
    // `:27205-27208` — the invalid-target retarget.
    if npc.target < 0 || npc.target == 255 || player.dead {
        target_closest(npc, world, player);
    }
    // `:27209` — `dead3` (the port's single player is slot 0; the
    // `!active` half of the retarget gate is constant-false here).
    let dead3 = player.dead;
    // `Main.IsItDay()` (`Main.cs:64539-64546`): a Remix world always
    // reports night (`remixWorld` returns false before `dayTime`) — the
    // style-30 sibling's fold (`npc_ai_style30.rs:291`).
    let is_day = !world.seeds.contains(tr_core::seeds::SeedFlags::REMIX) && world.day_time;
    // `:27210-27220` — the aim.
    let num438 = aim_rotation(npc, player);
    // `:27221-27225` — the turn rate (the Mech Queen's phase-3 hover
    // quarters it).
    let mut num439 = 0.15f32;
    if env.mech_queen.is_some() && npc.ai[0] == 3.0 && npc.ai[1] == 0.0 {
        num439 *= 0.25;
    }
    // `:27226-27247` — the shortest-path turn (the 3.1415 half-turn).
    if npc.rotation < num438 {
        if ((num438 - npc.rotation) as f64) > 3.1415 {
            npc.rotation -= num439;
        } else {
            npc.rotation += num439;
        }
    } else if npc.rotation > num438 {
        if ((npc.rotation - num438) as f64) > 3.1415 {
            npc.rotation += num439;
        } else {
            npc.rotation -= num439;
        }
    }
    // `:27248-27251` — the first snap band.
    if npc.rotation > num438 - num439 && npc.rotation < num438 + num439 {
        npc.rotation = num438;
    }
    // `:27252-27259` — the rotation wrap.
    if npc.rotation < 0.0 {
        npc.rotation += 6.283;
    } else if (npc.rotation as f64) > 6.283 {
        npc.rotation -= 6.283;
    }
    // `:27260-27263` — the second snap band (after the wrap).
    if npc.rotation > num438 - num439 && npc.rotation < num438 + num439 {
        npc.rotation = num438;
    }
    // `:27264-27269` — the dust gate: the draw runs EVERY tick, before
    // the day gate. W4-e2 (site 27076): the passed gate spawns the
    // type-5 drip on the live pool — the shared twins' emitter.
    let dust_gate = rng.next_max(5) == 0;
    crate::npc_dust::twin_drip(
        dust_gate, npc.x, npc.y, w as i32, h, npc.vx, rng, dust, dust_ctx, world,
    );
    // `:27270-27279` — the twin-alive despawn discouragement: when it is
    // not day, alive, with the timer under 10, every other active 125/126's
    // `timeLeft - 1` raises ours (`DiscourageDespawn`, `:7292-7299`).
    // The port's -1 sentinel keeps the gate/raise on active timers
    // only (the module note). netMode != 1 is constant-true, and the
    // gate is `!Main.IsItDay()` (`:27270`).
    if !is_day && !dead3 && npc.despawn_timer >= 0 && npc.despawn_timer < 10 {
        for &twin_time_left in env.twin_time_lefts {
            let t = twin_time_left - 1;
            if npc.despawn_timer < t {
                npc.despawn_timer = t;
            }
        }
    }
    // `:27280-27290` — the Mech Queen orbit anchor `vector42`:
    // `Utils.RotatedBy(queen.vx * 0.025, queenCenter + (150, -250) *
    // 0.75, queenCenter)` (`Utils.cs:1744-1753` — float cos/sin of the
    // double radians, result = center + rotated offset).
    let mut vector42 = (0.0f32, 0.0f32);
    if let Some(q) = env.mech_queen {
        let radians = q.vx * 0.025;
        let c = (radians as f64).cos() as f32;
        let s = (radians as f64).sin() as f32;
        let ox = 150.0 * 0.75;
        let oy = -250.0 * 0.75;
        vector42 = (q.center_x + ox * c - oy * s, q.center_y + ox * s + oy * c);
    }
    // `:27291` — the unconditional every-tick
    // `reflectsProjectiles = false`; the spin arm re-arms it under the
    // Mech Queen (`:27522-27525`). A stale `true` never survives a tick.
    npc.reflects_projectiles = false;
    // `:27292-27297` — the day/dead flee: rise 0.04/tick, arm the
    // 10-tick despawn, leave the machine (the integration still runs).
    // The gate is `Main.IsItDay() | dead3` (`:27292`).
    if is_day || dead3 {
        npc.vy -= 0.04;
        npc.encourage_despawn(10);
        return;
    }
    if npc.ai[0] == 0.0 {
        if npc.ai[1] == 0.0 {
            // `:27302` — the hover re-picks its target every tick.
            target_closest(npc, world, player);
            // `:27303-27309` — the hover speed/accel (getGood x1.15).
            let mut num442 = 12.0f32;
            let mut num443 = 0.4f32;
            if env.get_good {
                num442 *= 1.15;
                num443 *= 1.15;
            }
            // `:27310-27314` — the side: the NPC's integer half-width
            // vs the player's FULL width edge.
            let mut num444 = 1;
            if npc.x + ((w as i32 / 2) as f32) < player.x + player.width {
                num444 = -1;
            }
            // `:27315-27317` — the ±400 side-offset hover point.
            let (mut cx, mut cy) = (npc.x + w * 0.5, npc.y + h * 0.5);
            let (pcx, pcy) = player.center();
            let mut num445 = pcx + (num444 * 400) as f32 - cx;
            let mut num446 = pcy - cy;
            // `:27318-27325` — the Mech Queen replaces the hover point
            // with the orbit anchor at speed 14.
            if env.mech_queen.is_some() {
                num442 = 14.0;
                num445 = vector42.0 - cx;
                num446 = vector42.1 - cy;
            }
            // `:27326` — the distance (`num448` at `:27327` is a dead
            // store, dropped).
            let mut num447 = (num445 * num445 + num446 * num446).sqrt();
            if env.mech_queen.is_some() {
                // `:27328-27338` — the queen's capped 4:1 blend.
                if num447 > num442 {
                    num447 = num442 / num447;
                    num445 *= num447;
                    num446 *= num447;
                }
                npc.vx = (npc.vx * 4.0 + num445) / 5.0;
                npc.vy = (npc.vy * 4.0 + num446) / 5.0;
            } else {
                // `:27339-27376` — the classic normalize + approach.
                num447 = num442 / num447;
                num445 *= num447;
                num446 *= num447;
                approach_axis(&mut npc.vx, num445, num443);
                approach_axis(&mut npc.vy, num446, num443);
            }
            // `:27377-27390` — the 600-tick hover (1200 under the
            // queen) flips into the dash.
            let num449 = if env.mech_queen.is_some() { 1200 } else { 600 };
            npc.ai[2] += 1.0;
            if npc.ai[2] >= num449 as f32 {
                npc.ai[1] = 1.0;
                npc.ai[2] = 0.0;
                npc.ai[3] = 0.0;
                clear_target(npc);
                npc.net_update = true;
            } else {
                // `:27392-27404` — the shot timer (the expert's <80%
                // hp +0.6, getGood's +0.4).
                if !player.dead {
                    npc.ai[3] += 1.0;
                    if env.expert && (npc.hp as f64) < (npc.max_hp as f64) * 0.8 {
                        npc.ai[3] += 0.6;
                    }
                    if env.get_good {
                        npc.ai[3] += 0.4;
                    }
                }
                // `:27405-27430` — the cursed flame (96) at 60.
                if npc.ai[3] >= 60.0 {
                    npc.ai[3] = 0.0;
                    cx = npc.x + w * 0.5;
                    cy = npc.y + h * 0.5;
                    num445 = pcx - cx;
                    num446 = pcy - cy;
                    // netMode != 1 is constant-true (single-player).
                    // `:27413-27419` — speed 12 (expert 14), the
                    // `GetAttackDamage_ForProjectiles(25, 22)` endpoint.
                    let num450 = if env.expert { 14.0 } else { 12.0 };
                    let dmg = if env.expert { 22 } else { 25 };
                    num447 = num450 / (num445 * num445 + num446 * num446).sqrt();
                    num445 *= num447;
                    num446 *= num447;
                    // `:27424-27425` — the jitter: X draw FIRST.
                    num445 += rng.next_range(-40, 41) as f32 * 0.05;
                    num446 += rng.next_range(-40, 41) as f32 * 0.05;
                    // `:27426-27428` — the spawn at center + vel * 4.
                    npc.wants_hostile_shot.push((
                        crate::projectile::CURSED_FLAME,
                        cx + num445 * 4.0,
                        cy + num446 * 4.0,
                        num445,
                        num446,
                        dmg,
                    ));
                }
            }
        } else if npc.ai[1] == 1.0 {
            // `:27433-27472` — the dash: snap the aim, the 13 speed
            // with the expert hp ladder and the getGood x1.2, then the
            // direct velocity set.
            npc.rotation = num438;
            let mut num453 = 13.0f32;
            if env.expert {
                if (npc.hp as f64) < (npc.max_hp as f64) * 0.9 {
                    num453 += 0.5;
                }
                if (npc.hp as f64) < (npc.max_hp as f64) * 0.8 {
                    num453 += 0.5;
                }
                if (npc.hp as f64) < (npc.max_hp as f64) * 0.7 {
                    num453 += 0.55;
                }
                if (npc.hp as f64) < (npc.max_hp as f64) * 0.6 {
                    num453 += 0.6;
                }
                if (npc.hp as f64) < (npc.max_hp as f64) * 0.5 {
                    num453 += 0.65;
                }
            }
            if env.get_good {
                num453 *= 1.2;
            }
            let (cx, cy) = (npc.x + w * 0.5, npc.y + h * 0.5);
            let (pcx, pcy) = player.center();
            let num454 = pcx - cx;
            let num455 = pcy - cy;
            let num456 = num453 / (num454 * num454 + num455 * num455).sqrt();
            npc.vx = num454 * num456;
            npc.vy = num455 * num456;
            npc.ai[1] = 2.0;
        } else if npc.ai[1] == 2.0 {
            // `:27473-27509` — the dash decay: 8 ticks of travel, then
            // the 0.9 damp with the ±0.1 dead-band; before that the
            // rotation rides the velocity.
            npc.ai[2] += 1.0;
            if npc.ai[2] >= 8.0 {
                npc.vx *= 0.9;
                npc.vy *= 0.9;
                clamp_dead_band(&mut npc.vx);
                clamp_dead_band(&mut npc.vy);
            } else {
                npc.rotation = (npc.vy as f64).atan2(npc.vx as f64) as f32 - 1.57;
            }
            // `:27493-27508` — the 42-tick cycle: ten dashes, then
            // back to the hover.
            if npc.ai[2] >= 42.0 {
                npc.ai[3] += 1.0;
                npc.ai[2] = 0.0;
                clear_target(npc);
                npc.rotation = num438;
                if npc.ai[3] >= 10.0 {
                    npc.ai[1] = 0.0;
                    npc.ai[3] = 0.0;
                } else {
                    npc.ai[1] = 1.0;
                }
            }
        }
        // `:27510-27517` — the 40% hp hand-off into the spin.
        if (npc.hp as f64) < (npc.max_hp as f64) * 0.4 {
            npc.ai[0] = 1.0;
            npc.ai[1] = 0.0;
            npc.ai[2] = 0.0;
            npc.ai[3] = 0.0;
            npc.net_update = true;
        }
        return;
    }
    if npc.ai[0] == 1.0 || npc.ai[0] == 2.0 {
        // `:27522-27525` — the queen's spin reflects projectiles.
        if env.mech_queen.is_some() {
            npc.reflects_projectiles = true;
        }
        // `:27526-27541` — the spin ramp: +0.005 up to 0.5 (phase 1),
        // -0.005 down to 0 (phase 2).
        if npc.ai[0] == 1.0 {
            npc.ai[2] += 0.005;
            if (npc.ai[2] as f64) > 0.5 {
                npc.ai[2] = 0.5;
            }
        } else {
            npc.ai[2] -= 0.005;
            if npc.ai[2] < 0.0 {
                npc.ai[2] = 0.0;
            }
        }
        // `:27542-27543`.
        npc.rotation += npc.ai[2];
        npc.ai[1] += 1.0;
        // `:27544-27567` — the 100-tick phase hand-off.
        if npc.ai[1] >= 100.0 {
            npc.ai[0] += 1.0;
            npc.ai[1] = 0.0;
            if npc.ai[0] == 3.0 {
                npc.ai[2] = 0.0;
            } else {
                // `:27554-27560` — the transition burst: the hit cue 3
                // (`:27554`) then the six gores (2 x {144, 7, 6}) into the
                // live pool, then the 20 dusts, then the roar 15
                // (`:27565`). Per gore the two argument draws THEN the two
                // `NewGore` velocity kicks (`Gore.cs:1401-1402`).
                // Audit-5 C0040 (`NPC.cs:27554`, `LegacySoundPlayer.cs:670`):
                // the int `PlaySound(3)` call is inline — its case-3 pitch
                // roll `Main.rand.Next(-10, 11)` is consumed HERE, BEFORE
                // the gore/dust draws; the cue carries it (`NpcHitPitched`)
                // so the deferred drain draws nothing more. The headless
                // path has no listener (`sound_pitch_gate` None = pass,
                // the solo `update_rng` convention).
                let pitch = rng.next_range(-10, 11);
                npc.wants_sound.push(crate::npc::NpcSoundRequest {
                    cue: crate::npc::NpcSoundCue::NpcHitPitched(pitch),
                    x: npc.x,
                    y: npc.y,
                });
                for _ in 0..2 {
                    for gore_type in [144, 7, 6] {
                        let gx = rng.next_range(-30, 31) as f32 * 0.2;
                        let gy = rng.next_range(-30, 31) as f32 * 0.2;
                        gore.new_gore(
                            rng,
                            world,
                            glam::Vec2::new(npc.x, npc.y),
                            glam::Vec2::new(gx, gy),
                            gore_type,
                            1.0,
                        );
                    }
                }
                // W4-e2 (site 27369): the 20 type-5 dusts spawn on the
                // live pool — argument pair then internals per dust.
                crate::npc_dust::twin_spin_burst(
                    npc.x, npc.y, w as i32, h as i32, rng, dust, dust_ctx, world,
                );
                npc.wants_sound.push(crate::npc::NpcSoundRequest {
                    cue: crate::npc::NpcSoundCue::Roar(0),
                    x: npc.x,
                    y: npc.y,
                });
            }
        }
        // `:27568` — the per-tick spin dust: 2 draws, also on the
        // transition tick, AFTER the burst. W4-e2 (site 27374): the
        // type-5 dust spawns on the live pool.
        crate::npc_dust::twin_spin_tick(
            npc.x, npc.y, w as i32, h as i32, rng, dust, dust_ctx, world,
        );
        // `:27569-27578` — the 0.98 damp with the ±0.1 dead-band.
        npc.vx *= 0.98;
        npc.vy *= 0.98;
        clamp_dead_band(&mut npc.vx);
        clamp_dead_band(&mut npc.vy);
        return;
    }
    // `:27581-27583` — phase 3: the HitSound write (`NPC_Hit_4`) is modelled
    // via `Npc::strike_hit_cue`; the damage/defense writes ride the
    // overrides. C# reads the LIVE difficulty-scaled `defDamage` and
    // `defDefense` 10 (`NPC.cs:10584-10585`): (int)(defDamage * 1.5),
    // 10 + 18 = 28.
    let def_damage = npc
        .difficulty_damage
        .unwrap_or_else(|| npc.kind.contact_damage());
    npc.damage_override = Some((def_damage as f64 * 1.5) as i32);
    npc.defense_override = Some(10 + 18);
    if npc.ai[1] == 0.0 {
        // `:27586-27595` — the approach: speed 4, accel 0.1, the ±180
        // side offset (the same full-width side test).
        let mut num459 = 4.0f32;
        let mut num460 = 0.1f32;
        let mut num461 = 1;
        if npc.x + ((w as i32 / 2) as f32) < player.x + player.width {
            num461 = -1;
        }
        let (mut cx, mut cy) = (npc.x + w * 0.5, npc.y + h * 0.5);
        let (pcx, pcy) = player.center();
        let mut num462 = pcx + (num461 * 180) as f32 - cx;
        let mut num463 = pcy - cy;
        let mut num464 = (num462 * num462 + num463 * num463).sqrt();
        if env.mech_queen.is_none() {
            // `:27597-27625` — the expert's distance ladder.
            if env.expert {
                if num464 > 300.0 {
                    num459 += 0.5;
                }
                if num464 > 400.0 {
                    num459 += 0.5;
                }
                if num464 > 500.0 {
                    num459 += 0.55;
                }
                if num464 > 600.0 {
                    num459 += 0.55;
                }
                if num464 > 700.0 {
                    num459 += 0.6;
                }
                if num464 > 800.0 {
                    num459 += 0.6;
                }
            }
            // `:27626-27630` — getGood x1.15 on both.
            if env.get_good {
                num459 *= 1.15;
                num460 *= 1.15;
            }
            // `:27631-27665` — the normalize + approach.
            num464 = num459 / num464;
            num462 *= num464;
            num463 *= num464;
            approach_axis(&mut npc.vx, num462, num460);
            approach_axis(&mut npc.vy, num463, num460);
        }
        // `:27667-27680` — the 400-tick approach (1200 under the queen)
        // flips into the dash. No `else`: the flamethrower below runs
        // on the flip tick too.
        let num465 = if env.mech_queen.is_some() { 1200 } else { 400 };
        npc.ai[2] += 1.0;
        if npc.ai[2] >= num465 as f32 {
            npc.ai[1] = 1.0;
            npc.ai[2] = 0.0;
            npc.ai[3] = 0.0;
            clear_target(npc);
            npc.net_update = true;
        }
        // `:27681-27757` — the flamethrower behind `Collision.CanHit`
        // (`Collision.cs:383-480`, the port's box walk).
        // A02-0060 (`NPC.cs:27678,27681,27715-27716`): on the flip tick
        // `ClearTarget()` leaves `target = 255`, and `Main.player[255]`
        // (`Main.cs:1834,6986-6990`) is the inactive dummy at the origin
        // (0,0, stock 20×42 box, centre 10,21) — not the live player.
        // Slot 0 is the port's tracked session player; any other slot
        // reads that dummy.
        let (tx, ty, tw, th, tcx, tcy) = if npc.target == 0 {
            (player.x, player.y, player.width, player.height, pcx, pcy)
        } else {
            (
                0.0f32,
                0.0f32,
                crate::player::WIDTH,
                crate::player::HEIGHT,
                crate::player::WIDTH * 0.5,
                crate::player::HEIGHT * 0.5,
            )
        };
        if crate::projectile::can_hit(world, npc.x, npc.y, w, h, tx, ty, tw, th) {
            // `:27683-27688` — the 23-tick flamethrower sound loop: the
            // counter wraps past 22 and the wrap plays Item34 (S1-E-21g
            // wires the cue; the queue rides the machine's stream).
            npc.local_ai[2] += 1.0;
            if npc.local_ai[2] > 22.0 {
                npc.local_ai[2] = 0.0;
                npc.wants_sound.push(crate::npc::NpcSoundRequest {
                    cue: crate::npc::NpcSoundCue::Item34,
                    x: npc.x,
                    y: npc.y,
                });
            }
            // netMode != 1 is constant-true.
            // `:27691-27707` — the shot timer with the hp ladder.
            npc.local_ai[1] += 1.0;
            if (npc.hp as f64) < (npc.max_hp as f64) * 0.75 {
                npc.local_ai[1] += 1.0;
            }
            if (npc.hp as f64) < (npc.max_hp as f64) * 0.5 {
                npc.local_ai[1] += 1.0;
            }
            if (npc.hp as f64) < (npc.max_hp as f64) * 0.25 {
                npc.local_ai[1] += 1.0;
            }
            if (npc.hp as f64) < (npc.max_hp as f64) * 0.1 {
                npc.local_ai[1] += 2.0;
            }
            // `:27708-27735` — the eye fire (101) past 8.
            if npc.local_ai[1] > 8.0 {
                npc.local_ai[1] = 0.0;
                let num466 = 6.0f32;
                // `GetAttackDamage_ForProjectiles(30, 27)`'s endpoint.
                let dmg = if env.expert { 27 } else { 30 };
                cx = npc.x + w * 0.5;
                cy = npc.y + h * 0.5;
                // `:27715-27716` — aim at the resolved target slot's centre
                // (the inactive dummy on the flip tick, A02-0060).
                num462 = tcx - cx;
                num463 = tcy - cy;
                num464 = num466 / ((num462 * num462 + num463 * num463) as f64).sqrt() as f32;
                num462 *= num464;
                // `:27721-27722` — the jitter: Y draw FIRST (reversed
                // vs the phase-0 shot), x0.01.
                num463 = num463 * num464 + rng.next_range(-40, 41) as f32 * 0.01;
                num462 += rng.next_range(-40, 41) as f32 * 0.01;
                // `:27723-27724` — half the body's velocity rides along.
                num463 += npc.vy * 0.5;
                num462 += npc.vx * 0.5;
                // `:27725-27726` — the spawn BEHIND the aim (center -
                // vel * 1).
                cx -= num462 * 1.0;
                cy -= num463 * 1.0;
                if env.mech_queen.is_some() {
                    // `:27727-27733` — the queen fires along the
                    // rotation: `(rotation + PI/2).ToRotationVector2()`
                    // (`Utils.cs:1733-1736`) x 6 + velocity * 0.5, the
                    // spawn at center - vel * 3.
                    let a = npc.rotation + std::f32::consts::PI / 2.0;
                    let qx = (a as f64).cos() as f32 * num466 + npc.vx * 0.5;
                    let qy = (a as f64).sin() as f32 * num466 + npc.vy * 0.5;
                    num462 = qx;
                    num463 = qy;
                    cx = npc.x + w * 0.5 - qx * 3.0;
                    cy = npc.y + h * 0.5 - qy * 3.0;
                }
                npc.wants_hostile_shot.push((
                    crate::projectile::EYE_FIRE,
                    cx,
                    cy,
                    num462,
                    num463,
                    dmg,
                ));
            }
        }
        if env.mech_queen.is_some() {
            // `:27738-27757` — the queen's 60:1 orbit blend toward
            // `vector42` at the capped 14 speed (the first
            // `num462`/`num463` pair at `:27741-27742` is overwritten
            // at `:27743-27744` — dead stores, dropped). `vector46`
            // here is the post-shot spawn point when the flamethrower
            // fired this tick, the centre otherwise (the C# reuses the
            // variable).
            let num459 = 14.0f32;
            num462 = vector42.0 - cx;
            num463 = vector42.1 - cy;
            num464 = ((num462 * num462 + num463 * num463) as f64).sqrt() as f32;
            if num464 > num459 {
                num464 = num459 / num464;
                num462 *= num464;
                num463 *= num464;
            }
            let num469 = 60.0;
            npc.vx = (npc.vx * (num469 - 1.0) + num462) / num469;
            npc.vy = (npc.vy * (num469 - 1.0) + num463) / num469;
        }
    } else if npc.ai[1] == 1.0 {
        // `:27759-27776` — the phase-3 dash: the roar 15 (`:27761`), the
        // aim snap, the 14 speed (+2.5 expert), the direct set.
        npc.wants_sound.push(crate::npc::NpcSoundRequest {
            cue: crate::npc::NpcSoundCue::Roar(0),
            x: npc.x,
            y: npc.y,
        });
        npc.rotation = num438;
        let mut num470 = 14.0f32;
        if env.expert {
            num470 += 2.5;
        }
        let (cx, cy) = (npc.x + w * 0.5, npc.y + h * 0.5);
        let (pcx, pcy) = player.center();
        let num471 = pcx - cx;
        let num472 = pcy - cy;
        let num473 = num470 / ((num471 * num471 + num472 * num472) as f64).sqrt() as f32;
        npc.vx = num471 * num473;
        npc.vy = num472 * num473;
        npc.ai[1] = 2.0;
    } else {
        // `:27777-27782` — any other state leaves the machine.
        if npc.ai[1] != 2.0 {
            return;
        }
        // `:27783-27804` — the decay: the expert counts 1.5/tick, the
        // 0.93 damp starts at 50; before that the rotation rides the
        // velocity.
        npc.ai[2] += 1.0;
        if env.expert {
            npc.ai[2] += 0.5;
        }
        if npc.ai[2] >= 50.0 {
            npc.vx *= 0.93;
            npc.vy *= 0.93;
            clamp_dead_band(&mut npc.vx);
            clamp_dead_band(&mut npc.vy);
        } else {
            npc.rotation = (npc.vy as f64).atan2(npc.vx as f64) as f32 - 1.57;
        }
        // `:27805-27821` — the 80-tick cycle: six dashes, then back to
        // the approach.
        if npc.ai[2] >= 80.0 {
            npc.ai[3] += 1.0;
            npc.ai[2] = 0.0;
            clear_target(npc);
            npc.rotation = num438;
            if npc.ai[3] >= 6.0 {
                npc.ai[1] = 0.0;
                npc.ai[3] = 0.0;
            } else {
                npc.ai[1] = 1.0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tr_core::TILE_PX;

    /// An open-air test world (no tiles — `can_hit`'s walk sees air
    /// everywhere), night by default so the machine runs its phases.
    fn world() -> World {
        let mut w = World::new("t".into(), 200, 120);
        w.day_time = false;
        w
    }

    fn player(w: &World) -> Player {
        let mut p = Player::spawn(w);
        p.x = 100.0 * TILE_PX;
        p.y = 60.0 * TILE_PX;
        p
    }

    fn spaz(x: f32, y: f32) -> Npc {
        let mut n = Npc::new(NpcKind::Spazmatism, x, y, 1, 0.0);
        n.hp = n.max_hp;
        n
    }

    fn env() -> Style31Env<'static> {
        Style31Env::CLASSIC_SOLO
    }

    /// The `Dust.NewDust` internals census (`Dust.cs:160-197`): position
    /// X then Y `Next(w-4)`/`Next(h-4)`, velocity X then Y
    /// `Next(-20,21)`, `frame.Y Next(3)`, `scale Next(-20,21)` — six draws.
    /// The dimensions pass through the C#'s own `max(_, 5)` clamp.
    fn witness_dust(rng: &mut UnifiedRandom, width: i32, height: i32) {
        let n2 = width.max(5);
        let n3 = height.max(5);
        let _ = rng.next_max(n2 - 4);
        let _ = rng.next_max(n3 - 4);
        let _ = rng.next_range(-20, 21);
        let _ = rng.next_range(-20, 21);
        let _ = rng.next_max(3);
        let _ = rng.next_range(-20, 21);
    }

    /// The per-tick ambient drip (`:27264-27269`): one `Next(5)` gate,
    /// then (on a hit) one type-5 box dust at `(w, (int)(h*0.5))`.
    fn witness_drip(rng: &mut UnifiedRandom, w: i32, h: f32) {
        if rng.next_max(5) == 0 {
            witness_dust(rng, w, (h * 0.5) as i32);
        }
    }

    /// The per-tick spin dust (`:27568`): the two `Next(-30, 31)` argument
    /// draws, then the NewDust internals — 8 draws per spin tick.
    fn witness_spin_tick(rng: &mut UnifiedRandom, width: i32, height: i32) {
        let _ = rng.next_range(-30, 31);
        let _ = rng.next_range(-30, 31);
        witness_dust(rng, width, height);
    }

    /// W4-e2: the tests' scratch dust seam (the `update_rng` permissive
    /// convention — whole world on-screen, full budget, no cull).
    fn dctx() -> tr_core::particles::SpawnCtx {
        tr_core::particles::SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: glam::Vec2::ZERO,
            screen_size: glam::Vec2::new(4000.0, 4000.0),
            max_dust_to_draw: 6000,
        }
    }

    /// The SetDefaults identity (`NPC.cs:10579-10595`) and the aim's
    /// named-argument atan2 (`:27212`): the bottom-59 anchor, the
    /// integer halves, the +1.57 offset.
    #[test]
    fn s1_d_3_a31_the_identity_and_the_bottom_anchored_aim() {
        let w = world();
        let p = player(&w);
        let n = spaz(60.0 * TILE_PX, 60.0 * TILE_PX);
        assert_eq!(n.size(), (100.0, 110.0));
        assert_eq!(n.max_hp, 23000);
        assert_eq!(n.kind.ai_style(), 31);
        // Re-derive `num438` independently: atan2(y: B, x: A).
        let a = n.x + 50.0 - p.x - 10.0;
        let b = n.y + 110.0 - 59.0 - p.y - 21.0;
        let mut expect = (b as f64).atan2(a as f64) as f32 + 1.57;
        if expect < 0.0 {
            expect += 6.283;
        } else if (expect as f64) > 6.283 {
            expect -= 6.283;
        }
        assert_eq!(aim_rotation(&n, &p), expect);
    }

    /// The turn (`:27226-27263`): a rotation far from the aim steps
    /// exactly 0.15 along the shortest path; inside the snap band it
    /// lands ON the aim.
    #[test]
    fn s1_d_3_a31_the_turn_steps_the_rate_and_snaps_the_band() {
        let w = world();
        let p = player(&w);
        let mut n = spaz(60.0 * TILE_PX, 60.0 * TILE_PX);
        let aim = aim_rotation(&n, &p);
        // Park well outside the band, on the short side.
        n.rotation = aim + 1.0;
        let mut rng = UnifiedRandom::new(7);
        spazmatism_ai(&mut n, &w, &p, &mut rng, &env(), &mut tr_core::particles::DustPool::new(), &dctx(), &mut tr_core::gore::GorePool::new());
        assert!(
            (n.rotation - (aim + 1.0 - 0.15)).abs() < 1e-5,
            "the turn steps 0.15 toward the aim: {}",
            n.rotation
        );
        // Inside the band after the step: the snap lands on the aim
        // exactly (aim + 0.05 - 0.15 = aim - 0.1, strictly inside).
        // Restore the pre-tick position/velocity so the aim is the
        // same value (the integration tail moved the body).
        n.x = 60.0 * TILE_PX;
        n.y = 60.0 * TILE_PX;
        n.vx = 0.0;
        n.vy = 0.0;
        n.rotation = aim + 0.05;
        spazmatism_ai(&mut n, &w, &p, &mut rng, &env(), &mut tr_core::particles::DustPool::new(), &dctx(), &mut tr_core::gore::GorePool::new());
        assert_eq!(n.rotation, aim, "the snap band lands on the aim");
    }

    /// RNG witness: the dust gate (`:27264`) draws exactly one
    /// `Next(5)` on a plain hover tick — the stream advances by that
    /// one draw and no other.
    #[test]
    fn s1_d_3_a31_the_dust_gate_draws_one_next_five_per_tick() {
        let w = world();
        let p = player(&w);
        let mut n = spaz(60.0 * TILE_PX, 60.0 * TILE_PX);
        let mut rng = UnifiedRandom::new(42);
        let mut witness = rng.clone();
        let _gate = witness.next_max(5);
        spazmatism_ai(&mut n, &w, &p, &mut rng, &env(), &mut tr_core::particles::DustPool::new(), &dctx(), &mut tr_core::gore::GorePool::new());
        assert_eq!(rng.peek(), witness.peek(), "exactly one draw, in order");
    }

    /// The day gate (`:27292-27297`): vy -0.04, the 10-tick despawn
    /// encouragement, no phase advance — and the integration tail
    /// still moves the body (the C# `return` leaves AI() only).
    #[test]
    fn s1_d_3_a31_the_day_flee_rises_and_arms_the_despawn() {
        let mut w = world();
        w.day_time = true;
        let p = player(&w);
        let mut n = spaz(60.0 * TILE_PX, 60.0 * TILE_PX);
        let (x0, y0) = (n.x, n.y);
        let mut rng = UnifiedRandom::new(7);
        spazmatism_ai(&mut n, &w, &p, &mut rng, &env(), &mut tr_core::particles::DustPool::new(), &dctx(), &mut tr_core::gore::GorePool::new());
        assert_eq!(n.vy, -0.04);
        assert_eq!(n.despawn_timer, 10);
        assert_eq!(n.ai, [0.0; 4], "the day gate precedes the phases");
        assert_eq!((n.x, n.y), (x0, y0 - 0.04), "the tail integrates");
        // The dust gate drew BEFORE the day return.
        let mut witness = UnifiedRandom::new(7);
        let _ = witness.next_max(5);
        assert_eq!(rng.peek(), witness.peek());
    }

    /// The hover approach (`:27339-27376`): the ±400 side offset, the
    /// 12-speed normalize, the 0.4 accel with the sign-reversal
    /// double-add.
    #[test]
    fn s1_d_3_a31_the_hover_approaches_the_side_offset_point() {
        let w = world();
        let p = player(&w);
        // The NPC LEFT of the player: side -1, the hover point 400 px
        // left of the player's centre.
        let mut n = spaz(20.0 * TILE_PX, 60.0 * TILE_PX);
        let mut rng = UnifiedRandom::new(7);
        spazmatism_ai(&mut n, &w, &p, &mut rng, &env(), &mut tr_core::particles::DustPool::new(), &dctx(), &mut tr_core::gore::GorePool::new());
        let (cx, cy) = (20.0 * TILE_PX + 50.0, 60.0 * TILE_PX + 55.0);
        let (pcx, pcy) = p.center();
        let dx = pcx - 400.0 - cx;
        let dy = pcy - cy;
        let k = 12.0 / (dx * dx + dy * dy).sqrt();
        // vx 0 < target, no reversal: a single 0.4 step.
        assert!((n.vx - 0.4).abs() < 1e-5, "vx {}", n.vx);
        assert!(dx * k > 0.4, "the target outruns the first step");
        // The reversal double-add: -0.5 + 0.4 is still negative while
        // the target is positive, so the accel lands twice.
        n.vx = -0.5;
        n.vy = 0.0;
        spazmatism_ai(&mut n, &w, &p, &mut rng, &env(), &mut tr_core::particles::DustPool::new(), &dctx(), &mut tr_core::gore::GorePool::new());
        assert!((n.vx - (-0.5 + 0.8)).abs() < 1e-4, "double-add: {}", n.vx);
    }

    /// The 600-tick flip (`:27382-27390`): ai[1]=1, the counters reset,
    /// ClearTarget (255), netUpdate.
    #[test]
    fn s1_d_3_a31_the_six_hundred_tick_hover_flips_into_the_dash() {
        let w = world();
        let p = player(&w);
        let mut n = spaz(60.0 * TILE_PX, 60.0 * TILE_PX);
        n.ai = [0.0, 0.0, 599.0, 30.0];
        n.target = 0;
        let mut rng = UnifiedRandom::new(7);
        spazmatism_ai(&mut n, &w, &p, &mut rng, &env(), &mut tr_core::particles::DustPool::new(), &dctx(), &mut tr_core::gore::GorePool::new());
        assert_eq!(n.ai[1], 1.0);
        assert_eq!(n.ai[2], 0.0);
        assert_eq!(n.ai[3], 0.0);
        assert_eq!(n.target, 255, "ClearTarget");
        assert!(n.net_update);
    }

    /// RNG witness + shot shape (`:27405-27430`): at ai[3] 59 the tick
    /// draws the gate then the X-then-Y jitter; the cursed flame (96)
    /// leaves at speed 12 + jitter, damage 25, from center + vel * 4.
    #[test]
    fn s1_d_3_a31_the_hover_shot_draws_x_then_y_and_fires_the_96() {
        let w = world();
        let p = player(&w);
        let mut n = spaz(60.0 * TILE_PX, 60.0 * TILE_PX);
        n.ai = [0.0, 0.0, 0.0, 59.0];
        let mut rng = UnifiedRandom::new(42);
        let mut witness = rng.clone();
        let _gate = witness.next_max(5);
        let jx = witness.next_range(-40, 41) as f32 * 0.05;
        let jy = witness.next_range(-40, 41) as f32 * 0.05;
        let (cx, cy) = (n.x + 50.0, n.y + 55.0);
        spazmatism_ai(&mut n, &w, &p, &mut rng, &env(), &mut tr_core::particles::DustPool::new(), &dctx(), &mut tr_core::gore::GorePool::new());
        assert_eq!(rng.peek(), witness.peek(), "gate + X + Y, in order");
        assert_eq!(n.ai[3], 0.0, "the shot resets the timer");
        assert_eq!(n.wants_hostile_shot.len(), 1);
        let (kind, sx, sy, vx, vy, dmg) = n.wants_hostile_shot[0];
        assert_eq!(kind, crate::projectile::CURSED_FLAME);
        assert_eq!(dmg, 25, "GetAttackDamage_ForProjectiles(25, 22) classic");
        let (pcx, pcy) = p.center();
        let k = 12.0 / ((pcx - cx) * (pcx - cx) + (pcy - cy) * (pcy - cy)).sqrt();
        let evx = (pcx - cx) * k + jx;
        let evy = (pcy - cy) * k + jy;
        assert_eq!((vx, vy), (evx, evy));
        assert_eq!((sx, sy), (cx + evx * 4.0, cy + evy * 4.0));
    }

    /// The dash (`:27433-27472`): the aim snap, the direct 13-speed
    /// set, ai[1]=2. The expert ladder at <50% hp adds the full 2.8.
    #[test]
    fn s1_d_3_a31_the_dash_sets_the_thirteen_speed() {
        let w = world();
        let p = player(&w);
        let mut n = spaz(60.0 * TILE_PX, 60.0 * TILE_PX);
        n.ai = [0.0, 1.0, 0.0, 0.0];
        let mut rng = UnifiedRandom::new(7);
        spazmatism_ai(&mut n, &w, &p, &mut rng, &env(), &mut tr_core::particles::DustPool::new(), &dctx(), &mut tr_core::gore::GorePool::new());
        let speed = (n.vx * n.vx + n.vy * n.vy).sqrt();
        assert!((speed - 13.0).abs() < 1e-3, "speed {speed}");
        assert_eq!(n.ai[1], 2.0);
        // The expert ladder: hp under every band sums 0.5+0.5+0.55+
        // 0.6+0.65 = 2.8 (:27437-27458).
        let mut e = spaz(60.0 * TILE_PX, 60.0 * TILE_PX);
        e.ai = [0.0, 1.0, 0.0, 0.0];
        e.hp = e.max_hp * 4 / 10; // 40% — under every band
        let expert = Style31Env { expert: true, ..env() };
        spazmatism_ai(&mut e, &w, &p, &mut rng, &expert, &mut tr_core::particles::DustPool::new(), &dctx(), &mut tr_core::gore::GorePool::new());
        let speed = (e.vx * e.vx + e.vy * e.vy).sqrt();
        assert!((speed - 15.8).abs() < 1e-3, "expert speed {speed}");
    }

    /// The dash decay (`:27473-27509`): the 0.9 damp only from the 8th
    /// tick, the velocity rotation before it, the 42-tick cycle's
    /// ten-dash wrap.
    #[test]
    fn s1_d_3_a31_the_dash_decays_and_the_cycle_wraps_at_ten() {
        let w = world();
        let p = player(&w);
        let mut n = spaz(60.0 * TILE_PX, 60.0 * TILE_PX);
        n.ai = [0.0, 2.0, 7.0, 0.0];
        n.vx = 10.0;
        n.vy = 0.0;
        let mut rng = UnifiedRandom::new(7);
        spazmatism_ai(&mut n, &w, &p, &mut rng, &env(), &mut tr_core::particles::DustPool::new(), &dctx(), &mut tr_core::gore::GorePool::new());
        assert_eq!(n.vx, 9.0, "the 8th tick damps 0.9");
        // Before the 8th: the rotation rides the velocity, no damp.
        n.ai = [0.0, 2.0, 0.0, 0.0];
        n.vx = 10.0;
        n.vy = 0.0;
        spazmatism_ai(&mut n, &w, &p, &mut rng, &env(), &mut tr_core::particles::DustPool::new(), &dctx(), &mut tr_core::gore::GorePool::new());
        assert_eq!(n.vx, 10.0);
        assert!((n.rotation - ((0.0f64).atan2(10.0) as f32 - 1.57)).abs() < 1e-5);
        // The 42-tick wrap: dash 10 returns to the hover.
        n.ai = [0.0, 2.0, 41.0, 9.0];
        spazmatism_ai(&mut n, &w, &p, &mut rng, &env(), &mut tr_core::particles::DustPool::new(), &dctx(), &mut tr_core::gore::GorePool::new());
        assert_eq!((n.ai[1], n.ai[2], n.ai[3]), (0.0, 0.0, 0.0));
        assert_eq!(n.target, 255, "ClearTarget on the cycle");
    }

    /// The 40% hand-off (`:27510-27517`): the phase resets to the spin
    /// with every counter zeroed and netUpdate armed.
    #[test]
    fn s1_d_3_a31_the_forty_percent_handoff_resets_into_the_spin() {
        let w = world();
        let p = player(&w);
        let mut n = spaz(60.0 * TILE_PX, 60.0 * TILE_PX);
        n.hp = n.max_hp * 39 / 100;
        n.ai = [0.0, 2.0, 12.0, 4.0];
        let mut rng = UnifiedRandom::new(7);
        spazmatism_ai(&mut n, &w, &p, &mut rng, &env(), &mut tr_core::particles::DustPool::new(), &dctx(), &mut tr_core::gore::GorePool::new());
        assert_eq!(n.ai, [1.0, 0.0, 0.0, 0.0]);
        assert!(n.net_update);
    }

    /// RNG witness, the spin (`:27542-27578`): a plain spin tick draws
    /// the gate + the 2 dust draws; the 100-tick transition into
    /// ai[0]==2 adds the `PlaySound(3)` pitch (`:27554`) + the 24-gore-draw
    /// + 20-dust burst (185 stream draws with the Dust.NewDust internals)
    /// BEFORE the per-tick pair; the
    /// transition into ai[0]==3 zeroes ai[2] and draws no burst.
    #[test]
    fn s1_d_3_a31_the_spin_burst_draws_184_then_the_pair() {
        let w = world();
        let p = player(&w);
        let mut n = spaz(60.0 * TILE_PX, 60.0 * TILE_PX);
        n.ai = [1.0, 0.0, 0.0, 0.0];
        let mut rng = UnifiedRandom::new(42);
        let (wpc, hpc) = n.size();
        let mut witness = rng.clone();
        witness_drip(&mut witness, wpc as i32, hpc);
        witness_spin_tick(&mut witness, wpc as i32, hpc as i32);
        spazmatism_ai(&mut n, &w, &p, &mut rng, &env(), &mut tr_core::particles::DustPool::new(), &dctx(), &mut tr_core::gore::GorePool::new());
        assert_eq!(rng.peek(), witness.peek(), "drip gate + spin pair");
        assert!((n.ai[2] - 0.005).abs() < 1e-6, "the ramp steps 0.005");
        // The transition into phase 2: the `PlaySound(3)` pitch roll
        // (`Next(-10, 11)`, audit-5 C0040), the 6 gores (2 × 3, each with
        // its two call-site draws plus the two NewGore velocity kicks),
        // then the 20-dust burst, then the per-tick pair.
        n.ai = [1.0, 99.0, 0.5, 0.0];
        let mut witness = rng.clone();
        witness_drip(&mut witness, wpc as i32, hpc);
        let _pitch = witness.next_range(-10, 11);
        for _ in 0..2 {
            for _ in 0..3 {
                let _ = witness.next_range(-30, 31);
                let _ = witness.next_range(-30, 31);
                // Gore.NewGore's own velocity kicks (`Gore.cs:1401-1402`):
                // Next(10, 31) then Next(-20, 21), per gore.
                let _ = witness.next_range(10, 31);
                let _ = witness.next_range(-20, 21);
            }
        }
        for _ in 0..20 {
            let _ = witness.next_range(-30, 31);
            let _ = witness.next_range(-30, 31);
            witness_dust(&mut witness, wpc as i32, hpc as i32);
        }
        witness_spin_tick(&mut witness, wpc as i32, hpc as i32);
        spazmatism_ai(&mut n, &w, &p, &mut rng, &env(), &mut tr_core::particles::DustPool::new(), &dctx(), &mut tr_core::gore::GorePool::new());
        assert_eq!(n.ai[0], 2.0);
        assert_eq!(n.ai[1], 0.0);
        assert_eq!(rng.peek(), witness.peek(), "burst + pair, in order");
        // The transition into phase 3: no burst, ai[2] zeroed.
        n.ai = [2.0, 99.0, 0.005, 0.0];
        let mut witness = rng.clone();
        witness_drip(&mut witness, wpc as i32, hpc);
        witness_spin_tick(&mut witness, wpc as i32, hpc as i32);
        spazmatism_ai(&mut n, &w, &p, &mut rng, &env(), &mut tr_core::particles::DustPool::new(), &dctx(), &mut tr_core::gore::GorePool::new());
        assert_eq!(n.ai[0], 3.0);
        assert_eq!(n.ai[2], 0.0, "the phase-3 entry zeroes the spin");
        assert_eq!(rng.peek(), witness.peek(), "no burst into phase 3");
    }

    /// Phase 3's stat writes (`:27581-27583`): (int)(defDamage * 1.5),
    /// defense 28, every tick of the phase. defDamage is the live
    /// difficulty-scaled value (`npc.difficulty_damage`, Classic 50).
    #[test]
    fn s1_d_3_a31_phase_three_writes_the_damage_and_defense() {
        let w = world();
        let p = player(&w);
        let mut n = spaz(60.0 * TILE_PX, 60.0 * TILE_PX);
        n.ai = [3.0, 0.0, 0.0, 0.0];
        let mut rng = UnifiedRandom::new(7);
        spazmatism_ai(&mut n, &w, &p, &mut rng, &env(), &mut tr_core::particles::DustPool::new(), &dctx(), &mut tr_core::gore::GorePool::new());
        assert_eq!(n.damage_override, Some(75), "(int)(50 * 1.5)");
        assert_eq!(n.defense_override, Some(28), "10 + 18");
        assert_eq!(n.defense(), 28);
        // Expert: the scaled defDamage (100) drives the override, not 50.
        let mut e = spaz(60.0 * TILE_PX, 60.0 * TILE_PX);
        e.ai = [3.0, 0.0, 0.0, 0.0];
        e.difficulty_damage = Some(100);
        let expert = Style31Env { expert: true, ..env() };
        spazmatism_ai(&mut e, &w, &p, &mut rng, &expert, &mut tr_core::particles::DustPool::new(), &dctx(), &mut tr_core::gore::GorePool::new());
        assert_eq!(e.damage_override, Some(150), "(int)(100 * 1.5)");
        assert_eq!(e.defense_override, Some(28), "defense is not scaled");
    }

    /// RNG witness + laser shape (`:27708-27735`): the eye fire (101)
    /// at speed 6 with the Y-FIRST jitter, half the body velocity, the
    /// spawn at center - vel; damage 30.
    #[test]
    fn s1_d_3_a31_the_laser_draws_y_then_x_and_fires_the_101() {
        let w = world();
        let p = player(&w);
        let mut n = spaz(60.0 * TILE_PX, 60.0 * TILE_PX);
        n.ai = [3.0, 0.0, 0.0, 0.0];
        n.local_ai = [0.0, 8.0, 0.0, 0.0];
        let (cx, cy) = (n.x + 50.0, n.y + 55.0);
        let mut rng = UnifiedRandom::new(42);
        let mut witness = rng.clone();
        let _gate = witness.next_max(5);
        let jy = witness.next_range(-40, 41) as f32 * 0.01;
        let jx = witness.next_range(-40, 41) as f32 * 0.01;
        spazmatism_ai(&mut n, &w, &p, &mut rng, &env(), &mut tr_core::particles::DustPool::new(), &dctx(), &mut tr_core::gore::GorePool::new());
        assert_eq!(rng.peek(), witness.peek(), "gate + Y + X, in order");
        assert_eq!(n.local_ai[1], 0.0, "the laser resets the timer");
        assert_eq!(n.wants_hostile_shot.len(), 1);
        let (kind, sx, sy, vx, vy, dmg) = n.wants_hostile_shot[0];
        assert_eq!(kind, crate::projectile::EYE_FIRE);
        assert_eq!(dmg, 30, "GetAttackDamage_ForProjectiles(30, 27) classic");
        // The approach ran FIRST (:27634-27665): from rest, one 0.1
        // step on each axis toward the ±180-offset point — the body
        // velocity the laser reads is (0.1, -0.1).
        assert_eq!((n.vx, n.vy), (0.1, -0.1));
        let (pcx, pcy) = p.center();
        let k = 6.0 / ((pcx - cx) * (pcx - cx) + (pcy - cy) * (pcy - cy)).sqrt();
        let evy = (pcy - cy) * k + jy + (-0.1) * 0.5;
        let evx = (pcx - cx) * k + jx + 0.1 * 0.5;
        assert!((vx - evx).abs() < 1e-4 && (vy - evy).abs() < 1e-4);
        assert!((sx - (cx - evx)).abs() < 1e-4 && (sy - (cy - evy)).abs() < 1e-4);
    }

    /// The CanHit gate (`:27681`): a solid wall between the boxes stops
    /// the flamethrower counters — no laser draws beyond the gate.
    #[test]
    fn s1_d_3_a31_the_wall_blocks_the_flamethrower() {
        let mut w = world();
        for y in 40..80 {
            let i = w.index(80, y);
            w.tiles[i] = tr_core::tile::Tile { kind: 1, ..Default::default() };
            w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        let p = player(&w);
        let mut n = spaz(60.0 * TILE_PX, 60.0 * TILE_PX);
        n.ai = [3.0, 0.0, 0.0, 0.0];
        n.local_ai = [0.0, 8.0, 0.0, 0.0];
        let mut rng = UnifiedRandom::new(42);
        let mut witness = rng.clone();
        let _gate = witness.next_max(5);
        spazmatism_ai(&mut n, &w, &p, &mut rng, &env(), &mut tr_core::particles::DustPool::new(), &dctx(), &mut tr_core::gore::GorePool::new());
        assert_eq!(rng.peek(), witness.peek(), "only the dust gate drew");
        assert_eq!(n.local_ai[1], 8.0, "the timer never advanced");
        assert!(n.wants_hostile_shot.is_empty());
    }

    /// A02-0060 (`NPC.cs:27678,27681,27715-27716`): on the 400-tick flip
    /// tick `ClearTarget()` leaves `target = 255`, so the flamethrower's
    /// `CanHit` and aim read `Main.player[255]` — the inactive dummy at
    /// the origin (0,0, stock 20×42 box, centre 10,21) — not the live
    /// player. In open air the dummy is in LOS, so the shot fires up-left
    /// toward (10,21) with the same gate + Y + X draw order.
    #[test]
    fn a02_0060_flip_tick_flamethrower_reads_the_dummy_slot() {
        let w = world();
        let p = player(&w);
        let mut n = spaz(60.0 * TILE_PX, 60.0 * TILE_PX);
        n.ai = [3.0, 0.0, 399.0, 0.0];
        n.local_ai = [0.0, 8.0, 0.0, 0.0];
        let (cx, cy) = (n.x + 50.0, n.y + 55.0);
        let mut rng = UnifiedRandom::new(42);
        let mut witness = rng.clone();
        let _gate = witness.next_max(5);
        let jy = witness.next_range(-40, 41) as f32 * 0.01;
        let jx = witness.next_range(-40, 41) as f32 * 0.01;
        spazmatism_ai(&mut n, &w, &p, &mut rng, &env(), &mut tr_core::particles::DustPool::new(), &dctx(), &mut tr_core::gore::GorePool::new());
        assert_eq!((n.ai[1], n.ai[2], n.target), (1.0, 0.0, 255), "the flip ran");
        assert_eq!(rng.peek(), witness.peek(), "gate + Y + X, in order");
        assert_eq!(n.wants_hostile_shot.len(), 1, "dummy at the origin is in open-air LOS");
        let (kind, sx, sy, vx, vy, dmg) = n.wants_hostile_shot[0];
        assert_eq!(kind, crate::projectile::EYE_FIRE);
        assert_eq!(dmg, 30);
        // The approach (live player, pre-flip) left (0.1, -0.1).
        assert_eq!((n.vx, n.vy), (0.1, -0.1));
        let (dcx, dcy) = (10.0f32, 21.0f32);
        let k = 6.0 / ((dcx - cx) * (dcx - cx) + (dcy - cy) * (dcy - cy)).sqrt();
        let evy = (dcy - cy) * k + jy + (-0.1) * 0.5;
        let evx = (dcx - cx) * k + jx + 0.1 * 0.5;
        assert!((vx - evx).abs() < 1e-4 && (vy - evy).abs() < 1e-4, "aimed at the dummy: ({vx},{vy}) vs ({evx},{evy})");
        assert!((sx - (cx - evx)).abs() < 1e-4 && (sy - (cy - evy)).abs() < 1e-4);
        assert!(vy < 0.0, "the dummy is up-left; the live player is down-right");
    }

    /// The phase-3 dash + decay (`:27759-27821`): the 14 speed (+2.5
    /// expert), the 1.5/tick expert counter, the 0.93 damp from 50,
    /// the six-dash wrap at 80.
    #[test]
    fn s1_d_3_a31_the_phase_three_dash_and_six_cycle() {
        let w = world();
        let p = player(&w);
        let mut n = spaz(60.0 * TILE_PX, 60.0 * TILE_PX);
        n.ai = [3.0, 1.0, 0.0, 0.0];
        let mut rng = UnifiedRandom::new(7);
        spazmatism_ai(&mut n, &w, &p, &mut rng, &env(), &mut tr_core::particles::DustPool::new(), &dctx(), &mut tr_core::gore::GorePool::new());
        let speed = (n.vx * n.vx + n.vy * n.vy).sqrt();
        assert!((speed - 14.0).abs() < 1e-3, "speed {speed}");
        assert_eq!(n.ai[1], 2.0);
        // The expert's 1.5/tick counter and the 0.93 damp at 50.
        let mut e = spaz(60.0 * TILE_PX, 60.0 * TILE_PX);
        e.ai = [3.0, 2.0, 49.0, 0.0];
        e.vx = 10.0;
        let expert = Style31Env { expert: true, ..env() };
        spazmatism_ai(&mut e, &w, &p, &mut rng, &expert, &mut tr_core::particles::DustPool::new(), &dctx(), &mut tr_core::gore::GorePool::new());
        assert_eq!(e.ai[2], 50.5, "49 + 1 + 0.5");
        assert!((e.vx - 9.3).abs() < 1e-4, "the 0.93 damp: {}", e.vx);
        // The six-dash wrap.
        n.ai = [3.0, 2.0, 79.0, 5.0];
        spazmatism_ai(&mut n, &w, &p, &mut rng, &env(), &mut tr_core::particles::DustPool::new(), &dctx(), &mut tr_core::gore::GorePool::new());
        assert_eq!((n.ai[1], n.ai[2], n.ai[3]), (0.0, 0.0, 0.0));
        assert_eq!(n.target, 255);
    }

    /// The twin discouragement (`:27270-27279`): at night with an
    /// active timer under 10, the sibling's timeLeft - 1 raises ours;
    /// day / no-timer / healthy-timer ticks leave it alone.
    #[test]
    fn s1_d_3_a31_the_twin_alive_loop_discourages_the_despawn() {
        let w = world();
        let p = player(&w);
        let mut n = spaz(60.0 * TILE_PX, 60.0 * TILE_PX);
        n.despawn_timer = 5;
        let twins = Style31Env { twin_time_lefts: &[300, 120], ..env() };
        let mut rng = UnifiedRandom::new(7);
        spazmatism_ai(&mut n, &w, &p, &mut rng, &twins, &mut tr_core::particles::DustPool::new(), &dctx(), &mut tr_core::gore::GorePool::new());
        // 300 - 1 = 299 raises 5; 120 - 1 = 119 cannot lower it.
        assert_eq!(n.despawn_timer, 299);
        // The -1 sentinel: no active timer, no raise.
        n.despawn_timer = -1;
        spazmatism_ai(&mut n, &w, &p, &mut rng, &twins, &mut tr_core::particles::DustPool::new(), &dctx(), &mut tr_core::gore::GorePool::new());
        assert_eq!(n.despawn_timer, -1);
        // A healthy timer (>= 10) skips the loop.
        n.despawn_timer = 50;
        spazmatism_ai(&mut n, &w, &p, &mut rng, &twins, &mut tr_core::particles::DustPool::new(), &dctx(), &mut tr_core::gore::GorePool::new());
        assert_eq!(n.despawn_timer, 50);
    }

    /// `reflectsProjectiles = false` (`:27291`; the queen's spin re-arm
    /// `:27522-27525`):
    /// the reset runs every tick before the day gate/phases, so a stale
    /// `true` clears outside the queen's spin arm; the spin arm re-arms
    /// it only under the queen.
    #[test]
    fn s1_d_3_a31_the_reflect_flag_resets_every_tick_and_rearms_only_under_the_queen() {
        let w = world();
        let p = player(&w);
        let mut rng = UnifiedRandom::new(7);
        let mut n = spaz(60.0 * TILE_PX, 60.0 * TILE_PX);
        n.reflects_projectiles = true;
        spazmatism_ai(&mut n, &w, &p, &mut rng, &env(), &mut tr_core::particles::DustPool::new(), &dctx(), &mut tr_core::gore::GorePool::new());
        assert!(!n.reflects_projectiles, "the every-tick reset clears a stale flag");
        let queen = Style31Env {
            mech_queen: Some(MechQueenAnchor { center_x: 1200.0, center_y: 900.0, vx: 4.0 }),
            ..env()
        };
        n.ai[0] = 1.0; // the spin-up arm
        spazmatism_ai(&mut n, &w, &p, &mut rng, &queen, &mut tr_core::particles::DustPool::new(), &dctx(), &mut tr_core::gore::GorePool::new());
        assert!(n.reflects_projectiles, "the spin arm re-arms under the queen");
        spazmatism_ai(&mut n, &w, &p, &mut rng, &env(), &mut tr_core::particles::DustPool::new(), &dctx(), &mut tr_core::gore::GorePool::new());
        assert!(!n.reflects_projectiles, "without the queen the spin arm leaves it false");
    }

    /// The spin hand-off (`:27555-27560`): six gores (2 x {144, 7, 6})
    /// land in the live pool at the NPC position.
    #[test]
    fn s1_d_3_a31_the_spin_handoff_spawns_six_gores() {
        let w = world();
        let p = player(&w);
        let mut n = spaz(60.0 * TILE_PX, 60.0 * TILE_PX);
        n.ai = [1.0, 99.0, 0.5, 0.0];
        let mut rng = UnifiedRandom::new(42);
        let mut gore = tr_core::gore::GorePool::new();
        spazmatism_ai(&mut n, &w, &p, &mut rng, &env(), &mut tr_core::particles::DustPool::new(), &dctx(), &mut gore);
        assert_eq!(n.ai[0], 2.0);
        let live: Vec<i32> = gore
            .slots()
            .iter()
            .filter(|g| g.active)
            .map(|g| g.gore_type)
            .collect();
        assert_eq!(live, vec![144, 7, 6, 144, 7, 6], "2 x {{144, 7, 6}}");
    }

    /// AUDIT-5 C0040 (`NPC.cs:27554`, `LegacySoundPlayer.cs:670`): the
    /// transition's int `PlaySound(3)` rolls its case-3 pitch
    /// `Next(-10, 11)` INLINE, before the six gores and twenty dusts. The
    /// queued cue carries that pre-rolled pitch (`NpcHitPitched`), so the
    /// deferred drain draws nothing more and the UpdateNPCs stream matches
    /// the C# order.
    #[test]
    fn a5_c0040_spazmatism_hit_pitch_pre_rolled_before_gore_dust() {
        use crate::npc::NpcSoundCue;
        let w = world();
        let p = player(&w);
        let mut n = spaz(60.0 * TILE_PX, 60.0 * TILE_PX);
        n.ai = [1.0, 99.0, 0.5, 0.0];
        let (wpc, hpc) = n.size();
        let mut rng = UnifiedRandom::new(42);
        let mut witness = rng.clone();
        witness_drip(&mut witness, wpc as i32, hpc);
        // The pitch draw sits immediately after the drip, BEFORE any gore.
        let pitch = witness.next_range(-10, 11);
        for _ in 0..2 {
            for _ in 0..3 {
                let _ = witness.next_range(-30, 31);
                let _ = witness.next_range(-30, 31);
                let _ = witness.next_range(10, 31);
                let _ = witness.next_range(-20, 21);
            }
        }
        for _ in 0..20 {
            let _ = witness.next_range(-30, 31);
            let _ = witness.next_range(-30, 31);
            witness_dust(&mut witness, wpc as i32, hpc as i32);
        }
        witness_spin_tick(&mut witness, wpc as i32, hpc as i32);
        spazmatism_ai(
            &mut n, &w, &p, &mut rng, &env(),
            &mut tr_core::particles::DustPool::new(), &dctx(),
            &mut tr_core::gore::GorePool::new(),
        );
        assert_eq!(n.ai[0], 2.0, "the burst ran");
        assert_eq!(n.wants_sound.len(), 2, "hit cue then roar");
        assert_eq!(
            n.wants_sound[0].cue,
            NpcSoundCue::NpcHitPitched(pitch),
            "pitch drawn at the PlaySound(3) call position and carried on the cue"
        );
        assert_eq!(n.wants_sound[1].cue, NpcSoundCue::Roar(0));
        assert_eq!(rng.peek(), witness.peek(), "drip + pitch + gore/dust burst + spin pair, in order");
    }
}
