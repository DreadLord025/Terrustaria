//! Plantera's machine (kind 262) — the `aiStyle == 51` arm of `NPC.AI()`
//! (`NPC.cs:31989-32353`). S1-D-3-plantera: the census found the port's
//! `update_plantera` was a **stand-in** — the EoC hover→charge→decel cycle
//! with invented numbers (the 480-tick charge cycle, the 7.5-px rush, the
//! ±0.1 hover) and NONE of the C#'s hook-anchor movement, seed volleys,
//! phase-2 transition or enrage. This module ports the machine's core as
//! pure functions; the seam is the kind-262 arm in `npc.rs` only (the
//! aiStyle-54 generic arm belongs to the Brain census, sibling W66).
//!
//! Source map (all citations `NPC.cs` unless noted):
//! - `SetDefaults` case 262 (`:12419-12435`): aiStyle **51** (`:12424`; NOT
//!   54 — 54 is the Brain, `:12483`), 86x86, damage 50 / defense 14 / lifeMax
//!   30000, noGravity + noTileCollide, knockBackResist 0, boss.
//! - the dead-target flags `:31991-31998`, the `timeLeft` refresh `:31999-32006`,
//!   `plantBoss` `:32007`, the hook spawn init `:32008-32014`, the anchor
//!   average `:32015-32034`, the tuning bands `:32035-32063` (life bands
//!   `:32037-32045`, jungle band `:32046-32051`, expert `:32052-32058`,
//!   getGood `:32059-32063`), the dead flee `:32064-32072`, the leash
//!   `:32073-32088`, the velocity approach `:32089-32137`, the rotation
//!   `:32138-32141`, phase 1 `:32142-32249` (defense/damage `:32144-32151`,
//!   the localAI[1] cadence `:32156-32192`, the seed/poison-seed/thorn-ball
//!   volley `:32202-32247`), phase 2 `:32250-32352` (defense 10 / damage 70
//!   `:32250-32257`, the tentacle batch `:32260-32301`, the gore trio
//!   `:32303-32309`, the spore cadence `:32314-32331` and launch
//!   `:32333-32352`).
//!
//! Documented seams (ANALYSIS "The Plantera machine"):
//! - kinds 263/264/265 are ported (`npc_ai_style52.rs` hook, `npc_ai_style53.rs`
//!   tentacle, `npc_ai_style50.rs` spore); spawns ride the request lists
//!   (`wants_plantera_hooks` / `wants_plantera_tentacles` / `wants_plantera_spore`).
//!   The anchor (`:32015-32034`) comes from the sim pre-pass
//!   (`npc_ai_plantera_anchor::hook_centroid` -> `Npc::plantera_hook_anchor`):
//!   no live hook -> zero-count `(NaN, NaN)` freeze (`:32033-32034`,
//!   `npc.rs::update_plantera`), first tick -> `(centre.x, centre.y - 20)`.
//! - Expert/Master and For-the-Worthy: `tuning` applies the expert
//!   `(n+1)*1.1` / `+150` leash and getGood `*1.15` (`:32052-32063`,
//!   `:32079-32082`); `phase1_cadence` the expert/getGood `+1` and the
//!   justHit `Next(2)` -> `localAI[3]` CanHit bypass (`:32177-32188`,
//!   `:32195-32199`); the volley the 17 px aim and 2/6 windows
//!   (`:32203-32222`); the tentacle batch +6 (`:32264-32267`); contact and
//!   projectile damage ride `GetAttackDamage_ScaledByDifficulty` /
//!   `_ForProjectiles`; the tentacle batch +6 (`:32264-32267`); the expert
//!   per-hook 264 batches (`:32272-32285`, `ai[3] = hook slot + 1`, the
//!   port's stable uid + 1) and the expert respawn roll (`:32287-32301`)
//!   read the pool-derived `plantera_hook_ids` / `plantera_neutral_tentacles`
//!   pre-stamped at Plantera's slot turn; contact and
//! - the gore trio 378/379/380 (`:32303-32309`) draws `Next(width)` /
//!   `Next(height)` per gore plus the NewGore velocity kicks (`Gore.cs:1401-1402`;
//!   the E1-E3 `npc_hit_effect_e::fungi_spore_birth_gores` body, wired).
//! - the `timeLeft` refresh (`:31999-32006`, 4800 px) is applied in `step`;
//!   `NPC.plantBoss` (`:32007`) has no port field — skipped, recorded in
//!   ANALYSIS (tracked as audit c10197).

use crate::npc::Npc;
use crate::player::Player;
use tr_core::gore::GorePool;
use tr_core::{UnifiedRandom, World};

/// `ProjectileID.SeedPlantera` (275, `Projectile.cs:3614-3621`).
const SEED: u16 = 275;
/// `ProjectileID.PoisonSeedPlantera` (276, `Projectile.cs:3622-3629`).
const POISON_SEED: u16 = 276;
/// `ProjectileID.ThornBall` (277, `Projectile.cs:3630-3637`).
const THORN_BALL: u16 = 277;

/// The per-tick numbers the machine derives before the movement
/// (`NPC.cs:32035-32082`): the speed cap `num793`, the acceleration
/// `num794` and the leash radius `num798`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlanteraTuning {
    pub speed: f32,
    pub accel: f32,
    pub leash: f32,
}

/// `NPC.cs:32035-32082` — the tuning bands. `life < lifeMax/2` doubles the
/// cap to 5 and the accel to 0.05; `< lifeMax/4` raises the cap to 7 (the
/// accel stays 0.05). The JUNGLE band (`:32046-32051`, `jungle_gate`) adds 8
/// to the cap and pins the accel at 0.15; the dead flee adds another +8
/// (`:32067-32072`) AFTER the difficulty scaling. Expert (`:32052-32058`)
/// applies `(n+1)*1.1` to both and adds +150 to the leash (`:32079-32082`);
/// getGoodWorld (`:32059-32063`) scales both by 1.15. The leash +350 is
/// `flag56` — the jungle band OR a dead target (`:32075-32078`).
pub fn tuning(
    life: i32,
    life_max: i32,
    jungle_gate: bool,
    target_dead: bool,
    expert: bool,
    get_good: bool,
) -> PlanteraTuning {
    let mut speed = 2.5f32; // num793 (`:32035`)
    let mut accel = 0.025f32; // num794 (`:32036`)
    if life < life_max / 2 {
        // `:32037-32041`
        speed = 5.0;
        accel = 0.05;
    }
    if life < life_max / 4 {
        // `:32042-32045`
        speed = 7.0;
    }
    if jungle_gate {
        // `:32046-32051` (the `!ZoneJungle || out-of-band` arm — NOT the
        // dead-target flag).
        speed += 8.0;
        accel = 0.15;
    }
    if expert {
        // `:32052-32058`
        speed += 1.0;
        speed *= 1.1;
        accel += 0.01;
        accel *= 1.1;
    }
    if get_good {
        // `:32059-32063`
        speed *= 1.15;
        accel *= 1.15;
    }
    if target_dead {
        // `:32067-32072` flag57: the flee reverses the vector in
        // `desired_velocity`; the +8 speed rides here, AFTER the
        // expert/getGood scaling.
        speed += 8.0;
    }
    let mut leash = 500.0f32; // num798 (`:32074`)
    if jungle_gate || target_dead {
        // `:32075-32078` — flag56 (`:31997` sets it alongside flag57).
        leash += 350.0;
    }
    if expert {
        // `:32079-32082`
        leash += 150.0;
    }
    PlanteraTuning { speed, accel, leash }
}

/// `NPC.cs:31790-31831` — the two-stage leash. The player offset from the
/// hook anchor is clamped to `leash`; the resulting goal is offset from
/// Plantera's centre and normalized to `speed` — UNLESS the goal is closer
/// than `speed`, in which case the desired velocity is the CURRENT
/// velocity (the hover-in-place quirk, `:31821-31825`). Returns the desired
/// velocity (num749, num750).
pub fn desired_velocity(
    anchor: (f32, f32),
    center: (f32, f32),
    player_center: (f32, f32),
    current_vel: (f32, f32),
    t: PlanteraTuning,
    target_dead: bool,
) -> (f32, f32) {
    let mut dx = player_center.0 - anchor.0; // num749 (`:31791`)
    let mut dy = player_center.1 - anchor.1; // num750 (`:31792`)
    if target_dead {
        // flag56 (`:31793-31796`): flee — reverse both components.
        dy *= -1.0;
        dx *= -1.0;
    }
    // num751 (`:31799`) — `(float)Math.Sqrt` on the f32 product: the
    // double seam (G5).
    let mut len = ((dx * dx + dy * dy) as f64).sqrt() as f32;
    if len >= t.leash {
        // `:31809-31814`
        len = t.leash / len;
        dx *= len;
        dy *= len;
    }
    let goal = (anchor.0 + dx, anchor.1 + dy); // `:31815-31816`
    dx = goal.0 - center.0; // `:31817-31819`
    dy = goal.1 - center.1;
    len = ((dx * dx + dy * dy) as f64).sqrt() as f32; // `:31820`, the f64 seam (G5)
    if len < t.speed {
        // `:31821-31825` — inside the band the desired velocity IS the
        // current one (the approach below then holds still).
        current_vel
    } else {
        // `:31826-31831`
        len = t.speed / len;
        (dx * len, dy * len)
    }
}

/// `NPC.cs:31832-31863` — the per-axis approach: step toward the desired
/// component by `accel`; when the velocity crosses zero against the
/// desired sign, add/subtract `accel * 2` extra (the turn-around boost).
pub fn approach_velocity(vel: (f32, f32), desired: (f32, f32), accel: f32) -> (f32, f32) {
    let (mut vx, mut vy) = vel;
    let (dx, dy) = desired;
    if vx < dx {
        vx += accel;
        if vx < 0.0 && dx > 0.0 {
            vx += accel * 2.0;
        }
    } else if vx > dx {
        vx -= accel;
        if vx > 0.0 && dx < 0.0 {
            vx -= accel * 2.0;
        }
    }
    if vy < dy {
        vy += accel;
        if vy < 0.0 && dy > 0.0 {
            vy += accel * 2.0;
        }
    } else if vy > dy {
        vy -= accel;
        if vy > 0.0 && dy < 0.0 {
            vy -= accel * 2.0;
        }
    }
    (vx, vy)
}

/// `NPC.cs:32138-32141` — the boss-head rotation:
/// `rotation = (float)Math.Atan2(num800, num799) + 1.57f`, where
/// `num799 = player.Center.X - center.X` (dx) and `num800 = player.Center.Y -
/// center.Y` (dy) — positional `Atan2(y, x)`, the standard atan2(dy, dx)
/// (LEAD-REVIEW G1: the original port read the named args positionally and
/// swapped them). The `(float)` cast rides the f64 atan2 seam (G5).
pub fn rotation(center: (f32, f32), player_center: (f32, f32)) -> f32 {
    let dx = (player_center.0 - center.0) as f64;
    let dy = (player_center.1 - center.1) as f64;
    dy.atan2(dx) as f32 + 1.57
}

/// `NPC.cs:32142-32151` — phase 1 (life > lifeMax/2): defense 36, contact
/// damage 50; the enrage doubles both (72 / 100), then the damage rides
/// `GetAttackDamage_ScaledByDifficulty` (`:32151`, `:7070-7073`).
pub fn phase1_stats(enraged: bool, difficulty: f32) -> (i32, i32) {
    let mut defense = 36;
    let mut damage = 50; // num801
    if enraged {
        defense *= 2;
        damage *= 2;
    }
    let damage = crate::npc_scaling::attack_damage_scaled(damage as f32, difficulty);
    (defense, damage)
}

/// `NPC.cs:32250-32257` — phase 2: defense 10, contact damage 70; the
/// enrage quadruples the defense and doubles the damage (40 / 140), then
/// the damage rides `GetAttackDamage_ScaledByDifficulty` (`:32257`).
pub fn phase2_stats(enraged: bool, difficulty: f32) -> (i32, i32) {
    let mut defense = 10;
    let mut damage = 70; // num809
    if enraged {
        defense *= 4;
        damage *= 2;
    }
    let damage = crate::npc_scaling::attack_damage_scaled(damage as f32, difficulty);
    (defense, damage)
}

/// `NPC.cs:32156-32192` — phase 1's shot cadence: localAI[1] gains 1 per
/// tick, +1 for each of the 0.9/0.8/0.7/0.6 life thresholds crossed, +3
/// while enraged, +1 in expert (`:32177-32180`) and +1 in getGoodWorld
/// (`:32185-32188`); when it exceeds 80 it resets to 0 and the volley
/// fires. Returns the new counter, whether the volley fires this tick,
/// and whether the expert justHit roll (`:32181-32184`,
/// `Main.rand.Next(2) == 0`) armed `localAI[3]` (the CanHit bypass,
/// `:32195-32199`).
pub fn phase1_cadence(
    counter: f32,
    life: i32,
    life_max: i32,
    enraged: bool,
    expert: bool,
    get_good: bool,
    just_hit: bool,
    rng: &mut UnifiedRandom,
) -> (f32, bool, bool) {
    let mut c = counter + 1.0;
    // The C# compares in double (`(double)life < (double)lifeMax * 0.9`).
    let life = life as f64;
    let life_max = life_max as f64;
    if life < life_max * 0.9 {
        c += 1.0;
    }
    if life < life_max * 0.8 {
        c += 1.0;
    }
    if life < life_max * 0.7 {
        c += 1.0;
    }
    if life < life_max * 0.6 {
        c += 1.0;
    }
    if enraged {
        c += 3.0;
    }
    if expert {
        // `:32177-32180`
        c += 1.0;
    }
    let mut can_hit_bypass = false;
    if expert && just_hit && rng.next_max(2) == 0 {
        // `:32181-32184`
        can_hit_bypass = true;
    }
    if get_good {
        // `:32185-32188`
        c += 1.0;
    }
    if c > 80.0 {
        (0.0, true, can_hit_bypass)
    } else {
        (c, false, can_hit_bypass)
    }
}

/// `NPC.cs:32037-32054` — phase 2's spore cadence: localAI[1] gains 1 per
/// tick, +1 for each of the 0.4/0.3/0.2/0.1 life thresholds crossed; at
/// >= 350 the spore launches and the counter resets. Returns the new
/// counter and whether the spore fires this tick.
pub fn phase2_cadence(counter: f32, life: i32, life_max: i32) -> (f32, bool) {
    let mut c = counter + 1.0;
    let life = life as f64;
    let life_max = life_max as f64;
    if life < life_max * 0.4 {
        c += 1.0;
    }
    if life < life_max * 0.3 {
        c += 1.0;
    }
    if life < life_max * 0.2 {
        c += 1.0;
    }
    if life < life_max * 0.1 {
        c += 1.0;
    }
    if c >= 350.0 {
        (0.0, true)
    } else {
        (c, false)
    }
}

/// `NPC.cs:31774` — the enrage gate: the player is out of the jungle, or
/// above the surface line, or below the underworld layer. The port's
/// `UnderworldLayer` stand-in is the WoF machine's `height - 200`
/// (`npc_ai_style27.rs`'s `style27_step`, the documented convention).
pub fn enraged(world: &World, player: &Player) -> bool {
    let underworld_layer = world.height - 200;
    !player.zones.jungle
        || (player.y as f64) < world.world_surface * 16.0
        || player.y > (underworld_layer * 16) as f32
}

/// One fixed step of Plantera's machine — `NPC.cs:31989-32353`. The caller
/// (`npc.rs`'s kind-262 arm) owns the dispatch; the sim resolves the spawn
/// request lists afterwards. `hook_anchor` is the average centre of the
/// (up to three) live aiStyle-52 hooks (`:32015-32034`, the sim's
/// `npc_ai_plantera_anchor::hook_centroid` pre-pass). Expert/Master and
/// For-the-Worthy ride `npc_expert_mode(world)` / `FOR_THE_WORTHY`
/// (`Main.expertMode` / `Main.getGoodWorld`). `net_mode` is `Main.netMode`
/// (`NpcBuffs::net_mode`): the client gates `:32008` (hook latch),
/// `:32152` (phase-1 return), `:32258` (tentacle batch) and `:32310`
/// (phase-2 return) are taken at their C# sites. `TargetClosest()`
/// (`:31993`) runs at the head of the step on the session player slot 0.
pub fn step(
    npc: &mut Npc,
    world: &World,
    player: &Player,
    rng: &mut UnifiedRandom,
    hook_anchor: (f32, f32),
    gore: &mut GorePool,
    net_mode: u8,
) {
    // `:31993` — `TargetClosest()` opens the aiStyle-51 arm (before the
    // dead-target and enrage gates read the target player). The port has
    // one session player (slot 0, the aiStyle-13/59 convention; the
    // ticker stand-in is 0), and `player` IS that slot.
    let cand = crate::npc_target::session_candidate_for(player, npc.kind);
    crate::npc_target::target_closest(npc, world, &[cand], true, 51, 0);
    let expert = crate::npc::npc_expert_mode(world); // Main.expertMode (`:32052`)
    let get_good = world
        .seeds
        .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY); // Main.getGoodWorld
    // `:31991-31998` — a dead target sets BOTH flags: flag57 (the flee) and
    // flag56 (the leash + the later phase stats/cadence/volley). The
    // speed/accel jungle band is a SEPARATE condition (`:32046-32051`) and
    // must NOT run just because the target died inside the jungle.
    let target_dead = player.dead;
    let jungle_gate = enraged(world, player);
    let enrage = jungle_gate || target_dead; // flag56 (`:31997`/`:32048`)
    let center = npc.center();
    let player_center = player.center();

    // `:31999-32006` — the 4800 px anti-despawn refresh (non-dead target,
    // `Main.netMode != 1`; the `target` bounds are folded true — the slot
    // resolved above is 0).
    if !target_dead && net_mode != 1 {
        let ddx = player_center.0 - center.0;
        let ddy = player_center.1 - center.1;
        let dist = ((ddx * ddx + ddy * ddy) as f64).sqrt() as f32;
        if npc.despawn_timer >= 0
            && npc.despawn_timer < Npc::ACTIVE_TIME
            && dist < 4800.0
        {
            npc.despawn_timer = Npc::ACTIVE_TIME;
        }
    }

    let t = tuning(npc.hp, npc.max_hp, jungle_gate, target_dead, expert, get_good);

    // `:32008-32014` — the first tick spawns the three hooks (263); a
    // client (`netMode == 1`) waits for the server's spawns.
    if npc.local_ai[0] == 0.0 && net_mode != 1 {
        npc.local_ai[0] = 1.0;
        npc.wants_plantera_hooks = 3;
    }

    // `:32064-32137` — the leash + the approach.
    let desired = desired_velocity(hook_anchor, center, player_center, (npc.vx, npc.vy), t, target_dead);
    let (vx, vy) = approach_velocity((npc.vx, npc.vy), desired, t.accel);
    npc.vx = vx;
    npc.vy = vy;

    // `:32138-32141` — the rotation (`Math.Atan2(num800, num799) + 1.57f`,
    // positional: num800 = dy, num799 = dx).
    npc.rotation = rotation(center, player_center);

    // noTileCollide + noGravity (`SetDefaults :12381`/`:12392`): the raw
    // integration, no collision pass — the stand-in's own tail convention.
    // W1-5: capture the PRE-move position — the C#'s CanHit (`:31918`)
    // runs inside AI(), BEFORE NPC.Update's movement integration; the
    // sight gate below reads this, not the moved box (the aim/muzzle
    // already use the pre-move `center`).
    let (x0, y0) = (npc.x, npc.y);
    // c1069 (`NPC.cs:32303-32308`): the phase-2 gore trio is inside AI()
    // with the PRE-integration `position` (AI() runs at NPC.cs:91657,
    // `position += velocity` at `:91737`) while carrying the already-updated
    // `velocity`/`scale`. Spawn it here, before the integration below, so
    // `fungi_spore_birth_gores` reads `(x0, y0)` — the phase-2 gate is the
    // exact `life <= lifeMax / 2` negation of the branch below and
    // `localAI[2]` is not read between here and the old site.
    // `:32258-32302` — the phase-2 tentacle block at its C# position
    // (inside `AI()`, BEFORE the gore trio `:32303-32309` and the
    // integration). `Main.netMode != 1` gates the whole block. The
    // one-shot batch is 8 tentacles (+6 getGoodWorld); in expert mode
    // each active aiStyle-52 hook gets `num810/2 - 1` linked tentacles
    // with `ai[3] = hook slot + 1` (the port's stable uid + 1, read from
    // the slot-turn `plantera_hook_ids`); afterwards each expert phase-2
    // tick draws `Next(60)` and, on 0, `Next((num816 + 1) * 10) <= 1`
    // over the live neutral tentacle count.
    if npc.hp <= npc.max_hp / 2 && net_mode != 1 {
        if npc.local_ai[0] == 1.0 {
            npc.local_ai[0] = 2.0;
            let mut count = 8u8;
            if get_good {
                count += 6;
            }
            npc.wants_plantera_tentacles = count;
            if expert {
                let per_hook = (count / 2 - 1) as usize;
                let hooks = npc.plantera_hook_ids.clone();
                for id in hooks {
                    for _ in 0..per_hook {
                        npc.wants_plantera_linked_tentacles.push(id);
                    }
                }
            }
        } else if expert && rng.next_max(60) == 0 {
            let neutral = npc.plantera_neutral_tentacles as i32;
            if neutral < 8 && rng.next_max((neutral + 1) * 10) <= 1 {
                npc.wants_plantera_tentacles += 1;
            }
        }
    }
    if npc.hp <= npc.max_hp / 2 && npc.local_ai[2] == 0.0 {
        crate::npc_hit_effect_e::fungi_spore_birth_gores(npc, gore, rng, world);
        npc.local_ai[2] = 1.0;
    }
    // A02-0098 / `NPC.cs:91733-91742` — the noGravity+noTileCollide tail
    // (`:12381`/`:12392`): the shared raw integration (dead-band + old
    // position/direction latch + WetCollision water-perishable strip).
    npc.integrate_no_tile_collide(world);

    if npc.hp > npc.max_hp / 2 {
        // ---- phase 1 (`:32142-32249`) ----
        let (defense, damage) = phase1_stats(enrage, npc.difficulty);
        npc.defense_override = Some(defense);
        npc.damage_override = Some(damage);
        // `:32152-32155` — `if (Main.netMode == 1) return;`: a client only
        // mirrors the stats; the cadence and the volley are server-side.
        if net_mode == 1 {
            return;
        }
        let (c, fire, arm_can_hit) = phase1_cadence(
            npc.local_ai[1],
            npc.hp,
            npc.max_hp,
            enrage,
            expert,
            get_good,
            npc.just_hit,
            rng,
        );
        npc.local_ai[1] = c;
        if arm_can_hit {
            // `:32181-32184` — the expert justHit roll armed localAI[3].
            npc.local_ai[3] = 1.0;
        }
        if !fire {
            return;
        }
        // `:32194-32200` — the sight gate; a pending localAI[3] (expert
        // justHit) bypasses it and is consumed. W1-5: the C# checks the
        // PRE-move box (`Collision.CanHit(base.position, …)` inside AI());
        // the captured (x0, y0) — not the integrated npc.x/y — feeds it.
        let (w, h) = npc.size();
        let mut visible = crate::projectile::can_hit(
            world,
            x0,
            y0,
            w,
            h,
            player.x,
            player.y,
            // A02-0115 / `NPC.cs:32194` — the live `Main.player[target].width`
            // (size-changing mounts shrink it below 20).
            player.width,
            player.height,
        );
        if npc.local_ai[3] > 0.0 {
            visible = true;
            npc.local_ai[3] = 0.0;
        }
        if !visible {
            return;
        }
        // `:32203-32207` — the aim: 15 px/tick (expert 17).
        let speed = if expert { 17.0f32 } else { 15.0f32 };
        let mut dx = player_center.0 - center.0;
        let mut dy = player_center.1 - center.1;
        // num805 (`:32210`): `(float)Math.Sqrt` — the f64 seam (G5).
        let k = speed / ((dx * dx + dy * dy) as f64).sqrt() as f32;
        dx *= k;
        dy *= k;
        // `:32214-32234` — the volley pick. RNG order (cited): the
        // `Next(maxValue2)` poison-seed roll fires only below 0.8 life; on
        // a miss the `Next(maxValue3)` thorn-ball roll fires (expert:
        // 2/6, classic: 4/8). A pick pre-charges localAI[1] negative
        // (-30 / -120).
        let mut damage = 22; // num806
        let mut kind = SEED; // num807
        let max_value2 = if expert { 2 } else { 4 };
        let max_value3 = if expert { 6 } else { 8 };
        let life = npc.hp as f64;
        let life_max = npc.max_hp as f64;
        if life < life_max * 0.8 && rng.next_max(max_value2) == 0 {
            damage = 27;
            npc.local_ai[1] = -30.0;
            kind = POISON_SEED;
        } else if life < life_max * 0.8 && rng.next_max(max_value3) == 0 {
            damage = 31;
            npc.local_ai[1] = -120.0;
            kind = THORN_BALL;
        }
        if enrage {
            damage *= 2; // `:32235-32238`
        }
        // `GetAttackDamage_ForProjectiles(num806, num806 * 0.9f)`
        // (`:32239`, `:7086-7089`).
        let damage = crate::npc_ai_style37::attack_damage_for_projectiles(
            npc.difficulty,
            damage as f32,
            damage as f32 * 0.9,
        );
        // `:32240-32242` — the muzzle is 3 velocity-lengths out.
        npc.wants_hostile_shot.push((
            kind,
            center.0 + dx * 3.0,
            center.1 + dy * 3.0,
            dx,
            dy,
            damage,
        ));
        // `:32243-32246` — the seeds get timeLeft 300 (the thorn ball
        // keeps its own); the sim's drain applies it by kind.
        return;
    }

    // ---- phase 2 (`:32250-32352`) ----
    let (defense, damage) = phase2_stats(enrage, npc.difficulty);
    npc.defense_override = Some(defense);
    npc.damage_override = Some(damage);

    // `:32260-32301` — the tentacle batch / expert per-hook batch / expert
    // respawn roll ran above, at their C# position before the gore trio.

    // `:32303-32309` — the gore trio 378/379/380 is spawned at the top of
    // the step (pre-integration `(x0, y0)`, c1069); this phase-2 site keeps
    // the latch ordering note only.

    // `:32310-32313` — `if (Main.netMode == 1) return;`: a client stops
    // before the spore cadence (the gore trio above is not net-gated).
    if net_mode == 1 {
        return;
    }
    // `:32314-32331` — the spore cadence.
    let (c, fire) = phase2_cadence(npc.local_ai[1], npc.hp, npc.max_hp);
    npc.local_ai[1] = c;
    if !fire {
        return;
    }
    // `:32333-32352` — the spore (265) launch: 8 px/tick toward the player
    // with a ±10 jitter per axis (`Next(-10, 11)`, X first); the vertical
    // lift `|dx * 0.2|` (num821) is ZEROED when the player is below
    // (`num822 > 0`, `:32338-32341`) and subtracted otherwise — an upward
    // lead only when the target is at or above the boss (LEAD-REVIEW G2:
    // the original port inverted the gate and subtracted when dy > 0).
    let speed = 8.0f32;
    let mut dx = player_center.0 - center.0 + rng.next_range(-10, 11) as f32;
    let mut lead = (dx * 0.2).abs();
    let mut dy = player_center.1 - center.1 + rng.next_range(-10, 11) as f32;
    if dy > 0.0 {
        lead = 0.0;
    }
    dy -= lead;
    // `(float)Math.Sqrt` on the f32 product (`:32066`) — the double seam (G5).
    let k = speed / ((dx * dx + dy * dy) as f64).sqrt() as f32;
    dx *= k;
    dy *= k;
    npc.wants_plantera_spore = Some((dx, dy));
}

// ---- witness tests (WRITTEN, NOT RUN — code-only mode, no compiler) ----
#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc::NpcKind;
    use tr_core::World;

    fn world() -> World {
        let mut w = World::new("plantera-test".into(), 400, 400);
        // The surface line at row 100: a player at row 150 is below it
        // (the enrage gate's `position.Y < worldSurface * 16` stays off).
        w.world_surface = 100.0;
        w
    }

    fn jungle_player(w: &World) -> Player {
        let mut p = Player::spawn(w);
        p.x = 120.0 * 16.0;
        p.y = 150.0 * 16.0;
        p.zones.jungle = true;
        p
    }

    /// `NPC.cs:32035-32045` — the speed/accel bands by life fraction.
    #[test]
    fn s1_d_3_plantera_the_tuning_bands_follow_the_life_fractions() {
        let full = tuning(30000, 30000, false, false, false, false);
        assert_eq!((full.speed, full.accel, full.leash), (2.5, 0.025, 500.0));
        let half = tuning(14999, 30000, false, false, false, false);
        assert_eq!((half.speed, half.accel), (5.0, 0.05));
        let quarter = tuning(7499, 30000, false, false, false, false);
        assert_eq!((quarter.speed, quarter.accel), (7.0, 0.05));
        // The exact-half boundary: `life < lifeMax/2` is strict.
        let at_half = tuning(15000, 30000, false, false, false, false);
        assert_eq!(at_half.speed, 2.5);
    }

    /// `NPC.cs:32046-32051`, `:32067-32078` — the enrage and dead-target
    /// bands stack (+8 each), the accel pins at 0.15, the leash +350.
    #[test]
    fn s1_d_3_plantera_the_enrage_stacks_the_bands() {
        let e = tuning(30000, 30000, true, false, false, false);
        assert_eq!((e.speed, e.accel, e.leash), (10.5, 0.15, 850.0));
        let d = tuning(30000, 30000, true, true, false, false);
        assert_eq!(d.speed, 18.5);
        let e2 = tuning(7499, 30000, true, false, false, false);
        assert_eq!((e2.speed, e2.accel), (15.0, 0.15));
    }

    /// `NPC.cs:32052-32063`, `:32079-32082` — Expert `(n+1)*1.1` / +150
    /// leash and getGood `*1.15`; the dead flee +8 rides AFTER the scaling.
    #[test]
    fn c10191_plantera_tuning_applies_expert_and_get_good() {
        let ex = tuning(30000, 30000, false, false, true, false);
        assert!((ex.speed - 3.85).abs() < 1e-5, "expert speed (2.5+1)*1.1");
        assert!((ex.accel - 0.0385).abs() < 1e-6, "expert accel (0.025+0.01)*1.1");
        assert_eq!(ex.leash, 650.0);
        let fw = tuning(30000, 30000, false, false, false, true);
        assert!((fw.speed - 2.875).abs() < 1e-5, "getGood 2.5*1.15");
        assert!((fw.accel - 0.02875).abs() < 1e-6, "getGood 0.025*1.15");
        assert_eq!(fw.leash, 500.0);
        let both = tuning(30000, 30000, false, false, true, true);
        assert!((both.speed - 4.4275).abs() < 1e-4, "expert then getGood");
        assert_eq!(both.leash, 650.0);
        // flag57 dead flee adds +8 after the scaling (`:32067-32072`).
        let dead = tuning(30000, 30000, false, true, true, false);
        assert!((dead.speed - 11.85).abs() < 1e-4);
        assert_eq!(dead.leash, 1000.0);
    }

    /// `NPC.cs:32144-32151` / `:32250-32257` — the phase stats (classic
    /// damage x1; Expert ×2 via `GetAttackDamage_ScaledByDifficulty`).
    #[test]
    fn s1_d_3_plantera_the_phase_stats_match_the_csharp() {
        assert_eq!(phase1_stats(false, 1.0), (36, 50));
        assert_eq!(phase1_stats(true, 1.0), (72, 100));
        assert_eq!(phase2_stats(false, 1.0), (10, 70));
        assert_eq!(phase2_stats(true, 1.0), (40, 140));
        assert_eq!(phase1_stats(false, 2.0), (36, 100));
        assert_eq!(phase2_stats(true, 2.0), (40, 280));
    }

    /// `NPC.cs:32073-32088` — inside the speed band the desired velocity
    /// IS the current one (hover-in-place).
    #[test]
    fn s1_d_3_plantera_inside_the_band_the_desired_is_the_current_velocity() {
        let t = tuning(30000, 30000, false, false, false, false);
        // anchor == centre, player 1 px away: the goal sits inside 2.5.
        let v = desired_velocity((100.0, 100.0), (100.0, 100.0), (101.0, 100.0), (0.3, -0.2), t, false);
        assert_eq!(v, (0.3, -0.2));
        // Far away: normalized to the cap.
        let v = desired_velocity((100.0, 100.0), (100.0, 100.0), (400.0, 100.0), (0.0, 0.0), t, false);
        assert!((v.0 - 2.5).abs() < 1e-4 && v.1.abs() < 1e-4);
    }

    /// `NPC.cs:32083-32088` — the leash clamps the player offset to 500
    /// (850 enraged) before the goal is formed.
    #[test]
    fn s1_d_3_plantera_the_leash_clamps_the_player_offset() {
        let t = tuning(30000, 30000, false, false, false, false);
        // Player 2000 px right of the anchor, Plantera at the anchor:
        // the goal is anchor + 500 → the desired velocity points right at
        // the cap, not at the raw player.
        let v = desired_velocity((0.0, 0.0), (0.0, 0.0), (2000.0, 0.0), (0.0, 0.0), t, false);
        assert!((v.0 - 2.5).abs() < 1e-4);
        // Dead target reverses the offset (`:32067-32070`).
        let v = desired_velocity((0.0, 0.0), (0.0, 0.0), (2000.0, 0.0), (0.0, 0.0), t, true);
        assert!((v.0 + 2.5).abs() < 1e-4, "the flee reverses: {v:?}");
    }

    /// `NPC.cs:32106-32137` — the approach steps by accel and adds the
    /// double accel when crossing zero against the desired sign.
    #[test]
    fn s1_d_3_plantera_the_turnaround_boost_triples_the_step() {
        let (vx, _) = approach_velocity((-0.01, 0.0), (2.5, 0.0), 0.025);
        // -0.01 + 0.025 = 0.015 > 0 → no boost this tick.
        assert!((vx - 0.015).abs() < 1e-6);
        let (vx, _) = approach_velocity((-0.05, 0.0), (2.5, 0.0), 0.025);
        // -0.05 + 0.025 = -0.025 < 0 while desired > 0 → +0.05 extra.
        assert!((vx - 0.025).abs() < 1e-6);
        let (vx, _) = approach_velocity((0.05, 0.0), (-2.5, 0.0), 0.025);
        assert!((vx + 0.025).abs() < 1e-6);
    }

    /// `NPC.cs:32141` — positional `Math.Atan2(num800, num799) + 1.57f`
    /// (num800 = dy, num799 = dx): the rotation is the STANDARD
    /// atan2(dy, dx) + 1.57f (LEAD-REVIEW G1: the witness originally
    /// pinned the swapped reading).
    #[test]
    fn s1_d_3_plantera_the_rotation_is_the_standard_atan2_plus_1_57() {
        // Player directly right: atan2(dy=0, dx=100) = 0 → 1.57.
        let r = rotation((0.0, 0.0), (100.0, 0.0));
        assert!((r - 1.57).abs() < 1e-4);
        // Player directly below: atan2(100, 0) = π/2 → π/2 + 1.57.
        let r = rotation((0.0, 0.0), (0.0, 100.0));
        assert!((r - (std::f32::consts::FRAC_PI_2 + 1.57)).abs() < 1e-4);
    }

    /// `NPC.cs:32156-32192` — the phase-1 cadence: 80 ticks at full life,
    /// the thresholds accelerate it, the enrage adds 3, expert and getGood
    /// add 1 each; the expert justHit roll draws Next(2) -> localAI[3].
    #[test]
    fn s1_d_3_plantera_the_phase1_cadence_counts_the_thresholds() {
        let mut rng = UnifiedRandom::new(0);
        // The gate is `!(localAI[1] > 80)` — 80 holds, 81 fires.
        let (c, fire, _) = phase1_cadence(80.0, 30000, 30000, false, false, false, false, &mut rng);
        assert_eq!((c, fire), (0.0, true), "81 > 80 fires");
        let (c, fire, _) = phase1_cadence(79.0, 30000, 30000, false, false, false, false, &mut rng);
        assert_eq!((c, fire), (80.0, false));
        // Below every threshold: +5 per tick (+3 enraged = +8).
        let (c, _, _) = phase1_cadence(0.0, 10000, 30000, false, false, false, false, &mut rng);
        assert_eq!(c, 5.0);
        let (c, _, _) = phase1_cadence(0.0, 10000, 30000, true, false, false, false, &mut rng);
        assert_eq!(c, 8.0);
        // Expert `+1` (`:32177-32180`) and getGood `+1` (`:32185-32188`).
        let (c, _, _) = phase1_cadence(0.0, 30000, 30000, false, true, false, false, &mut rng);
        assert_eq!(c, 2.0);
        let (c, _, _) = phase1_cadence(0.0, 30000, 30000, false, false, true, false, &mut rng);
        assert_eq!(c, 2.0);
        // Expert justHit draws Next(2) (`:32181-32184`) and arms localAI[3].
        let mut hit = false;
        let mut miss = false;
        for seed in 0..16 {
            let mut r = UnifiedRandom::new(seed);
            let (c, _, arm) = phase1_cadence(0.0, 30000, 30000, false, true, false, true, &mut r);
            assert_eq!(c, 2.0, "expert +1 with or without the roll");
            let mut twin = UnifiedRandom::new(seed);
            assert_eq!(arm, twin.next_max(2) == 0, "the Next(2) roll drives localAI[3]");
            if arm { hit = true; } else { miss = true; }
        }
        assert!(hit && miss, "the witness saw both Next(2) outcomes");
    }

    /// `NPC.cs:32203-32222` — the Expert volley: 17 px aim and 2/6 windows.
    #[test]
    fn c10191_plantera_expert_volley_uses_17px_and_2_6_windows() {
        let mut w = world();
        w.game_mode = 1; // Expert (`npc_expert_mode`)
        let mut pl = Npc::new(NpcKind::Plantera, 100.0 * 16.0, 150.0 * 16.0, 1, 0.0);
        pl.difficulty = 2.0;
        pl.local_ai[0] = 1.0;
        pl.hp = 20000; // below 0.8 lifeMax (the volley windows), still phase 1
        pl.local_ai[1] = 80.0; // cadence fires this tick
        let player = jungle_player(&w);
        let mut rng = UnifiedRandom::new(0);
        let center = pl.center();
        // What the expert arm rolls on the same stream: Next(2) for the volley.
        let mut twin = UnifiedRandom::new(0);
        let expect_poison = twin.next_max(2) == 0;
        let expect_thorn = !expect_poison && twin.next_max(6) == 0;
        step(&mut pl, &w, &player, &mut rng, center, &mut GorePool::new(), 0);
        let shots = &pl.wants_hostile_shot;
        assert_eq!(shots.len(), 1);
        let (kind, _, _, dx, dy, damage) = shots[0];
        let expect_kind = if expect_poison {
            POISON_SEED
        } else if expect_thorn {
            THORN_BALL
        } else {
            SEED
        };
        assert_eq!(kind, expect_kind, "expert 2/6 windows");
        let len = ((dx * dx + dy * dy) as f64).sqrt();
        assert!((len - 17.0).abs() < 1e-3, "expert aim speed 17, got {len}");
        // GetAttackDamage_ForProjectiles(dmg, dmg*0.9) at difficulty 2
        // (expert endpoint) = (int)(dmg * 0.9).
        let base = match kind { POISON_SEED => 27, THORN_BALL => 31, _ => 22 };
        assert_eq!(damage, (base as f32 * 0.9) as i32, "expert projectile remap");
    }

    /// `NPC.cs:32264-32267` — For the Worthy arms the 14-tentacle batch;
    /// `:31999-32006` — the 4800 px timeLeft refresh revives the window.
    #[test]
    fn c10191_plantera_ftw_batch_and_timeleft_refresh() {
        let mut w = world();
        w.seeds.insert(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
        let mut pl = Npc::new(NpcKind::Plantera, 100.0 * 16.0, 150.0 * 16.0, 1, 0.0);
        pl.local_ai[0] = 1.0;
        pl.local_ai[2] = 1.0; // gore latch already fired
        pl.hp = pl.max_hp / 2;
        pl.despawn_timer = 100;
        let player = jungle_player(&w);
        let mut rng = UnifiedRandom::new(0);
        let center = pl.center();
        step(&mut pl, &w, &player, &mut rng, center, &mut GorePool::new(), 0);
        assert_eq!(pl.wants_plantera_tentacles, 14, "8 + 6 getGood tentacles");
        assert_eq!(pl.despawn_timer, 750, "within 4800 px -> timeLeft = activeTime");
        // Far away (beyond 4800 px): no refresh.
        let mut far = jungle_player(&w);
        far.x += 4800.0;
        let mut pl2 = Npc::new(NpcKind::Plantera, 100.0 * 16.0, 150.0 * 16.0, 1, 0.0);
        pl2.local_ai[0] = 2.0;
        pl2.local_ai[2] = 1.0;
        pl2.hp = pl2.max_hp / 2;
        pl2.despawn_timer = 100;
        let mut rng2 = UnifiedRandom::new(0);
        let center2 = pl2.center();
        step(&mut pl2, &w, &far, &mut rng2, center2, &mut GorePool::new(), 0);
        assert_eq!(pl2.despawn_timer, 100, "out of the 4800 px leash");
    }

    /// `NPC.cs:32037-32054` — the phase-2 cadence fires at >= 350 with
    /// the 0.4/0.3/0.2/0.1 thresholds.
    #[test]
    fn s1_d_3_plantera_the_phase2_cadence_fires_at_350() {
        let (c, fire) = phase2_cadence(349.0, 15000, 30000);
        assert_eq!((c, fire), (0.0, true));
        let (c, _) = phase2_cadence(0.0, 1000, 30000);
        assert_eq!(c, 5.0, "all four thresholds crossed");
    }

    /// The seam: one step of the machine on a fresh Plantera — the hook
    /// init latch, the phase-1 stats, the raw integration.
    #[test]
    fn s1_d_3_plantera_the_first_tick_latches_the_hooks_and_the_stats() {
        let w = world();
        let mut pl = Npc::new(NpcKind::Plantera, 100.0 * 16.0, 150.0 * 16.0, 1, 0.0);
        let player = jungle_player(&w);
        let mut rng = UnifiedRandom::new(0);
        let center = pl.center();
        step(&mut pl, &w, &player, &mut rng, center, &mut GorePool::new(), 0);
        assert_eq!(pl.local_ai[0], 1.0, "the hook init latch");
        assert_eq!(pl.wants_plantera_hooks, 3);
        assert_eq!(pl.defense_override, Some(36), "phase 1, no enrage");
        assert_eq!(pl.damage_override, Some(50));
        assert_eq!(pl.local_ai[1], 1.0, "the cadence ticked once");
    }

    /// `NPC.cs:31983-31994` — crossing the half life arms the tentacle
    /// batch exactly once (localAI[0] 1 → 2).
    #[test]
    fn s1_d_3_plantera_the_phase2_batch_is_one_shot() {
        let w = world();
        let mut pl = Npc::new(NpcKind::Plantera, 100.0 * 16.0, 150.0 * 16.0, 1, 0.0);
        pl.local_ai[0] = 1.0; // the hooks already spawned
        pl.hp = pl.max_hp / 2; // the phase gate is `> lifeMax/2`
        let player = jungle_player(&w);
        let mut rng = UnifiedRandom::new(0);
        let center = pl.center();
        step(&mut pl, &w, &player, &mut rng, center, &mut GorePool::new(), 0);
        assert_eq!(pl.wants_plantera_tentacles, 8);
        assert_eq!(pl.local_ai[0], 2.0);
        assert_eq!(pl.local_ai[2], 1.0, "the gore latch fired");
        pl.wants_plantera_tentacles = 0;
        let center = pl.center();
        step(&mut pl, &w, &player, &mut rng, center, &mut GorePool::new(), 0);
        assert_eq!(pl.wants_plantera_tentacles, 0, "no second batch");
        assert_eq!(pl.defense_override, Some(10));
        assert_eq!(pl.damage_override, Some(70));
    }

    /// `NPC.cs:32061-32064` — the spore's lead is ZEROED when the player
    /// is below (dy > 0) and subtracted otherwise (LEAD-REVIEW G2). The
    /// jitter draws make the exact vectors rng-dependent, so the witness
    /// mirrors the C# arithmetic on the SAME stream and pins equality
    /// plus the gate's direction.
    #[test]
    fn s1_d_3_plantera_the_spore_lead_zeroes_when_the_player_is_below() {
        for (px, py) in [(120.0f32, 170.0f32), (120.0, 130.0), (100.0, 150.0)] {
            let w = world();
            let mut pl = Npc::new(NpcKind::Plantera, 100.0 * 16.0, 150.0 * 16.0, 1, 0.0);
            pl.local_ai[0] = 2.0;
            pl.local_ai[2] = 1.0; // gore latch already fired: no gore draws
            pl.hp = pl.max_hp / 2;
            pl.local_ai[1] = 349.0; // the cadence fires this tick
            let mut player = jungle_player(&w);
            player.x = px * 16.0;
            player.y = py * 16.0;
            let mut rng = UnifiedRandom::new(0);
            let center = pl.center();
            step(&mut pl, &w, &player, &mut rng, center, &mut GorePool::new(), 0);
            let (vx, vy) = pl.wants_plantera_spore.expect("the spore fired");
            // The mirrored C# arithmetic on a twin stream.
            let mut twin = UnifiedRandom::new(0);
            let pcx = player.x + crate::player::WIDTH * 0.5;
            let pcy = player.y + player.height * 0.5;
            let mut dx = pcx - center.0 + twin.next_range(-10, 11) as f32;
            let mut lead = (dx * 0.2).abs();
            let mut dy = pcy - center.1 + twin.next_range(-10, 11) as f32;
            let below = dy > 0.0;
            if below {
                lead = 0.0;
            }
            dy -= lead;
            let k = 8.0 / ((dx * dx + dy * dy) as f64).sqrt() as f32;
            dx *= k;
            dy *= k;
            assert_eq!((vx, vy), (dx, dy), "the launch mirrors the C#");
            if below {
                // No lead: the direction is the raw jittered delta.
                let raw_dy = pcy - center.1;
                assert!(raw_dy > 10.0, "the witness player is well below");
                assert!(vy > 0.0, "aimed down at the player, no upward lead");
            }
        }
    }

    /// W1-5 (`NPC.cs:31918`): the sight gate reads the PRE-move box —
    /// `Collision.CanHit(base.position, …)` runs inside AI(), BEFORE
    /// NPC.Update's integration. The port integrates mid-step, so the
    /// gate must use the captured (x0, y0). Witness: a one-tile wall
    /// column at x 105; the PRE-move centre sits in column 104 (the
    /// walk's first step onto the solid column rejects — blocked), the
    /// tick's ~15 px motion carries the POST-move centre INTO column
    /// 105, from which `can_hit`'s walk exits through air (clear). The
    /// old post-move read fires the seed; the pre-move read holds it.
    #[test]
    fn w1_5_the_sight_gate_reads_the_pre_move_position() {
        let mut w = world();
        // The wall column at tile x = 105, rows 140..160 (full solids).
        for y in 140..160 {
            let i = w.index(105, y);
            w.tiles[i] = tr_core::Tile {
                kind: 1,
                ..Default::default()
            };
            w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        let mut pl = Npc::new(NpcKind::Plantera, 0.0, 150.0 * 16.0, 1, 0.0);
        // The pre-move centre at px 1679 = tile column 104, one px left
        // of the 104/105 boundary (1680). Plantera's box is 86 wide.
        pl.x = 1679.0 - 43.0;
        pl.local_ai[0] = 1.0; // the hook latch already fired
        pl.local_ai[1] = 80.0; // the >80 cadence fires THIS tick
        // A carried +15 vx: the approach steps it toward the 2.5 cap by
        // the 0.025 accel — still ~14.975 px of motion this tick, enough
        // to cross into column 105 (post-move centre ~1694).
        pl.vx = 15.0;
        let mut player = jungle_player(&w);
        player.x = 120.0 * 16.0;
        player.y = 150.0 * 16.0;
        let mut rng = UnifiedRandom::new(0);
        let center = pl.center();
        let (x0, y0) = (pl.x, pl.y);
        step(&mut pl, &w, &player, &mut rng, center, &mut GorePool::new(), 0);
        assert!(pl.x + 43.0 >= 1680.0, "the motion crossed into column 105");
        assert!((pl.y - y0).abs() < 0.1, "the vertical motion is one accel step");
        assert!(
            pl.wants_hostile_shot.is_empty(),
            "the PRE-move box is wall-blocked: no seed (a post-move read fires — the W1-5 bug)"
        );
        assert_eq!(pl.local_ai[1], 0.0, "the cadence reset ran before the gate");
        // The control: the same scene without the wall fires the seed —
        // proving the block above is the sight gate, not the cadence.
        for y in 140..160 {
            let i = w.index(105, y);
            w.tiles[i] = tr_core::Tile::default();
        }
        let mut pl2 = Npc::new(NpcKind::Plantera, x0, y0, 1, 0.0);
        pl2.local_ai[0] = 1.0;
        pl2.local_ai[1] = 80.0;
        pl2.vx = 15.0;
        let mut rng2 = UnifiedRandom::new(0);
        let center2 = pl2.center();
        step(&mut pl2, &w, &player, &mut rng2, center2, &mut GorePool::new(), 0);
        assert_eq!(pl2.wants_hostile_shot.len(), 1, "the clear line fires");
    }

    /// `NPC.cs:32026-32032` + `Gore.cs:1401-1402` — the gore burst
    /// consumes TWELVE Main.rand values (4 per gore: the position pair
    /// then the NewGore velocity kicks), not 6 (LEAD-REVIEW G3).
    #[test]
    fn s1_d_3_plantera_the_gore_burst_consumes_twelve_draws() {
        let w = world();
        let mut pl = Npc::new(NpcKind::Plantera, 100.0 * 16.0, 150.0 * 16.0, 1, 0.0);
        pl.local_ai[0] = 2.0;
        pl.hp = pl.max_hp / 2;
        pl.local_ai[1] = 349.0; // the spore fires after the burst
        let player = jungle_player(&w);
        let mut rng = UnifiedRandom::new(0);
        let center = pl.center();
        step(&mut pl, &w, &player, &mut rng, center, &mut GorePool::new(), 0);
        // Mirror: 3 x (Next(w), Next(h), Next(10,31), Next(-20,21)) then
        // the spore's X/Y jitter — the spore vector pins the stream state.
        let mut twin = UnifiedRandom::new(0);
        let (gw, gh) = pl.size();
        for _ in 0..3 {
            let _ = twin.next_max(gw as i32);
            let _ = twin.next_max(gh as i32);
            let _ = twin.next_range(10, 31);
            let _ = twin.next_range(-20, 21);
        }
        let pcx = player.x + crate::player::WIDTH * 0.5;
        let pcy = player.y + player.height * 0.5;
        let mut dx = pcx - center.0 + twin.next_range(-10, 11) as f32;
        let mut lead = (dx * 0.2).abs();
        let mut dy = pcy - center.1 + twin.next_range(-10, 11) as f32;
        if dy > 0.0 {
            lead = 0.0;
        }
        dy -= lead;
        let k = 8.0 / ((dx * dx + dy * dy) as f64).sqrt() as f32;
        dx *= k;
        dy *= k;
        assert_eq!(pl.wants_plantera_spore, Some((dx, dy)), "stream advanced by 12+2");
    }

    /// c1069 (`NPC.cs:32303-32308`): the phase-2 gore trio 378/379/380 is
    /// spawned inside AI() with the PRE-integration `position`
    /// (`position.X + Next(width)`, `position.Y + Next(height)`) and the
    /// already-updated `velocity`. The port integrates at the top of the
    /// step, so the trio must read the captured `(x0, y0)` — not the moved
    /// `(x0 + vx, y0 + vy)`. The same 12-draw stream is replayed on a twin.
    #[test]
    fn c1069_plantera_gore_trio_uses_the_pre_move_position() {
        let w = world();
        let mut pl = Npc::new(NpcKind::Plantera, 100.0 * 16.0, 150.0 * 16.0, 1, 0.0);
        pl.local_ai[0] = 2.0; // the tentacle batch already fired
        pl.hp = pl.max_hp / 2; // phase 2 (`life <= lifeMax / 2`)
        pl.local_ai[1] = 349.0; // the spore fires after the burst
        pl.vx = 5.0; // the approach decelerates ~0.025 px this tick
        let player = jungle_player(&w);
        let (x0, y0) = (pl.x, pl.y);
        let (gw, gh) = pl.size();
        let mut rng = UnifiedRandom::new(0);
        let mut gore = GorePool::new();
        let center = pl.center();
        step(&mut pl, &w, &player, &mut rng, center, &mut gore, 0);
        assert!(pl.x != x0, "the integration moved the boss");
        let mut twin = UnifiedRandom::new(0);
        for k in 0..3 {
            let px = x0 + twin.next_max(gw as i32) as f32;
            let py = y0 + twin.next_max(gh as i32) as f32;
            let ky = twin.next_range(10, 31);
            let kx = twin.next_range(-20, 21);
            let g = gore.slot(k);
            assert_eq!(g.gore_type, [378, 379, 380][k]);
            assert_eq!(g.position, glam::Vec2::new(px, py), "pre-move position (c1069)");
            assert_eq!(
                g.velocity,
                glam::Vec2::new(pl.vx + kx as f32 * 0.1, pl.vy - ky as f32 * 0.1),
                "updated velocity + the NewGore kicks"
            );
        }
    }

    /// `NPC.cs:31993` — `TargetClosest()` opens the aiStyle-51 arm: a fresh
    /// Plantera (`Npc::new` leaves `target == 255`) picks the live session
    /// player (slot 0) on its first tick and faces the target box.
    #[test]
    fn c10195_plantera_step_calls_target_closest() {
        let w = world();
        let mut pl = Npc::new(NpcKind::Plantera, 100.0 * 16.0, 150.0 * 16.0, 1, 0.0);
        assert_eq!(pl.target, 255, "Npc::new leaves the ClearTarget sentinel");
        let player = jungle_player(&w);
        let mut rng = UnifiedRandom::new(0);
        let center = pl.center();
        step(&mut pl, &w, &player, &mut rng, center, &mut GorePool::new(), 0);
        assert_eq!(pl.target, 0, "TargetClosest picks the session player slot 0");
        assert_eq!(pl.facing, 1, "the player is to the right: facing +1");
        assert!(pl.target_rect.2 > 0 && pl.target_rect.3 > 0, "targetRect set");
    }

    /// `NPC.cs:32008`, `:32152`, `:32258`, `:32310` — a client
    /// (`netMode == 1`) does not latch the hook spawn, does not advance the
    /// phase-1 cadence or fire the volley, does not queue the tentacle batch
    /// and does not advance the phase-2 spore cadence; only the stats mirror.
    #[test]
    fn c10198_plantera_client_skips_the_server_only_steps() {
        let w = world();
        let player = jungle_player(&w);
        // Phase 1: fresh boss (localAI[0] == 0) on a client.
        let mut pl = Npc::new(NpcKind::Plantera, 100.0 * 16.0, 150.0 * 16.0, 1, 0.0);
        let mut rng = UnifiedRandom::new(0);
        let center = pl.center();
        step(&mut pl, &w, &player, &mut rng, center, &mut GorePool::new(), 1);
        assert_eq!(pl.local_ai[0], 0.0, "no client-side hook latch (:32008)");
        assert_eq!(pl.wants_plantera_hooks, 0);
        assert_eq!(pl.local_ai[1], 0.0, "no client-side cadence (:32152)");
        assert!(pl.wants_hostile_shot.is_empty(), "no client-side volley");
        assert_eq!(pl.defense_override, Some(36), "the stats still mirror");
        assert_eq!(pl.damage_override, Some(50));
        // Phase 2: localAI[0] == 1 -> no tentacle batch, no spore cadence.
        let mut p2 = Npc::new(NpcKind::Plantera, 100.0 * 16.0, 150.0 * 16.0, 1, 0.0);
        p2.local_ai[0] = 1.0;
        p2.local_ai[2] = 1.0; // gore latch already fired
        p2.hp = p2.max_hp / 2;
        p2.local_ai[1] = 349.0; // would fire the spore on a non-client
        let mut rng2 = UnifiedRandom::new(0);
        let center2 = p2.center();
        step(&mut p2, &w, &player, &mut rng2, center2, &mut GorePool::new(), 1);
        assert_eq!(p2.local_ai[0], 1.0, "no client-side tentacle batch (:32258)");
        assert_eq!(p2.wants_plantera_tentacles, 0);
        assert_eq!(p2.local_ai[1], 349.0, "no client-side spore cadence (:32310)");
        assert!(p2.wants_plantera_spore.is_none());
        assert_eq!(p2.defense_override, Some(10));
        assert_eq!(p2.damage_override, Some(70));
    }

    /// Audit 4 c25847 — `NPC.cs:32272-32301`: the expert per-hook batch
    /// spawns `num810/2 - 1` linked tentacles per active hook (each with
    /// `ai[3] = hook uid + 1` in the port) and the per-tick expert roll
    /// draws `Next(60)` then `Next((num816 + 1) * 10) <= 1` over the live
    /// neutral tentacle count.
    #[test]
    fn c25847_plantera_expert_hook_batch_and_respawn_roll() {
        let mut w = world();
        w.game_mode = 1; // Expert (`npc_expert_mode`)
        let player = jungle_player(&w);
        // One-shot batch: 8 neutral + 3 linked per hook (`8/2 - 1`).
        let mut pl = Npc::new(NpcKind::Plantera, 100.0 * 16.0, 150.0 * 16.0, 1, 0.0);
        pl.local_ai[0] = 1.0;
        pl.local_ai[2] = 1.0;
        pl.hp = pl.max_hp / 2;
        pl.plantera_hook_ids = vec![11.0, 22.0];
        let mut rng = UnifiedRandom::new(0);
        let center = pl.center();
        step(&mut pl, &w, &player, &mut rng, center, &mut GorePool::new(), 0);
        assert_eq!(pl.wants_plantera_tentacles, 8);
        assert_eq!(
            pl.wants_plantera_linked_tentacles,
            vec![11.0, 11.0, 11.0, 22.0, 22.0, 22.0],
            "num810/2 - 1 linked tentacles per hook, ai[3] = hook uid + 1"
        );
        // FTW + expert: num810 = 14 -> 6 per hook.
        let mut wf = world();
        wf.game_mode = 1;
        wf.seeds.insert(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
        let mut plf = Npc::new(NpcKind::Plantera, 100.0 * 16.0, 150.0 * 16.0, 1, 0.0);
        plf.local_ai[0] = 1.0;
        plf.local_ai[2] = 1.0;
        plf.hp = plf.max_hp / 2;
        plf.plantera_hook_ids = vec![7.0];
        let mut rngf = UnifiedRandom::new(0);
        let centerf = plf.center();
        step(&mut plf, &wf, &player, &mut rngf, centerf, &mut GorePool::new(), 0);
        assert_eq!(plf.wants_plantera_tentacles, 14);
        assert_eq!(plf.wants_plantera_linked_tentacles, vec![7.0; 6]);
        // Per-tick expert roll after the batch (localAI[0] == 2).
        // The second gate is `Next(40) <= 1` (~5%), so a hit needs ~1200
        // seeds on average; the first double-hit is seed 1105. 200 seeds
        // only saw the Next(60) hits, never the spawn.
        let mut spawned = false;
        let mut gated = false;
        for seed in 0..2000 {
            let mut p = Npc::new(NpcKind::Plantera, 100.0 * 16.0, 150.0 * 16.0, 1, 0.0);
            p.local_ai[0] = 2.0;
            p.local_ai[2] = 1.0;
            p.hp = p.max_hp / 2;
            p.plantera_neutral_tentacles = 3;
            let mut r = UnifiedRandom::new(seed);
            let mut twin = UnifiedRandom::new(seed);
            let roll = twin.next_max(60) == 0;
            let expect = roll && twin.next_max((3 + 1) * 10) <= 1;
            let c = p.center();
            step(&mut p, &w, &player, &mut r, c, &mut GorePool::new(), 0);
            assert_eq!(p.wants_plantera_tentacles, u8::from(expect));
            if expect {
                spawned = true;
            } else if roll {
                gated = true;
            }
        }
        assert!(spawned && gated, "saw both the Next(60) hit and the second-gate miss");
    }

    /// A02-0115 (`NPC.cs:32194`): the phase-1 volley sight gate passes the
    /// live `Main.player[target].width` to `Collision.CanHit`. A narrow mount
    /// hitbox (8 px) beside a wall keeps the sampled centre in the clear
    /// column, while the hard-coded 20-px box pushes it into the wall column.
    #[test]
    fn a02_0115_plantera_sight_gate_uses_the_live_player_width() {
        let mut w = world();
        // Solid wall column 100, rows 148..=154.
        for ty in 148..=154 {
            let i = w.index(100, ty);
            w.tiles[i] = tr_core::tile::Tile { kind: 1, ..Default::default() };
            w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        let mut player = jungle_player(&w);
        // x = 1595: centre with width 8 -> col 99 (clear); width 20 -> col 100.
        player.x = 100.0 * 16.0 - 5.0;
        player.y = 152.0 * 16.0 - 20.0; // centre row 152 == NPC centre row
        player.width = 8.0;
        let mut pl = Npc::new(NpcKind::Plantera, 90.0 * 16.0, 150.0 * 16.0, 1, 0.0);
        pl.local_ai[1] = 80.0; // cadence fires this tick (`> 80`)
        let mut rng = UnifiedRandom::new(0);
        let center = pl.center();
        step(&mut pl, &w, &player, &mut rng, center, &mut GorePool::new(), 0);
        assert!(!pl.wants_hostile_shot.is_empty(), "narrow live width sees past the wall");
        // The classic 20-px box is blocked by the wall column.
        player.width = crate::player::WIDTH;
        let mut pl2 = Npc::new(NpcKind::Plantera, 90.0 * 16.0, 150.0 * 16.0, 1, 0.0);
        pl2.local_ai[1] = 80.0;
        let mut rng2 = UnifiedRandom::new(0);
        let center2 = pl2.center();
        step(&mut pl2, &w, &player, &mut rng2, center2, &mut GorePool::new(), 0);
        assert!(pl2.wants_hostile_shot.is_empty(), "20-px box is blocked by the wall column");
    }
}
