//! The aiStyle-9 family — `NPC.AI()`'s `if (this.aiStyle == 9)` arm
//! (`NPC.cs:21472-21675`), S1-D-3 (aiStyle-9 round). The caster-sphere
//! family: the Burning Sphere 25 (`SetDefaults` `NPC.cs:9133-9147`), the
//! Water Sphere 33 (`:9175-9189`), the Chaos Ball 30 (`:15739-15753`) and
//! its Tim clone 665 (`:17447-17461`, folded into `NpcKind::ChaosBall` —
//! identical stats), the Vile Spits 112/666 (`:10366-10381`,
//! `:17462-17477`) and the Solar Flare 516 (`:15434-15448`).
//!
//! The ported kinds are the three spheres (25/30+665/33), the Solar Flare
//! 516 and the Vile Spits 112/666 (I2-1 wiring; the per-type branches are
//! the pure helpers `vile_spit_counter_tick` / `vile_spit_queue_cry`, the
//! `solar_flare_launch_velocity` / `solar_flare_steer` pair for 516).
//!
//! ## RNG order (by construction)
//!
//! The arm's `Main.rand` draws, in C# order:
//! 1. type 516's first launch (`:21490-21495`): `RotatedByRandom(π/2)`
//!    draws `NextDouble()` then `NextDouble()` (`Utils.cs:1777-1780`,
//!    `d1 * max - d2 * max`), then `NextFloat()` for the 6..10 speed.
//! 2. the 112/666 `ai[0] == 2` burst (`:21572-21585`): 20 × `Dust.NewDust`
//!    (each draws its own `Main.rand` rolls inside `Dust.cs`).
//! 3. the two-iteration dust loop (`:21615-21671`): per iteration, the
//!    per-type `NewDust` rolls; type 33 adds `Main.rand.Next(5)` AFTER its
//!    3 `NewDust` calls (`:21646`) and a conditional 4th `NewDust`.
//!
//! The dust emissions are WIRED (W4-d52, I2-1) through the live `DustPool`
//! on the caller's `UpdateNPCs` stream: the two-iteration dust loop emits for
//! the ported kinds (30/665 type 27, 33 type 172 + the Next(5) gate, 112/666
//! type 18 alpha 80, 25 the else group's type 6), and the 112/666
//! `ai[0] == 2` 20-dust type-18 burst (120 `Main.rand` draws) is wired
//! beside its sound cue; the 516 helper keeps the exact 3-draw launch order
//! (witnessed by `solar_flare_launch_draws_two_doubles_then_a_float`).
//! The `:21665` Burning Sphere `Lighting.AddLight` (1, 0.3, 0.1, twice per
//! tick inside the 2-iteration loop) is FED by the draw-side feed
//! `npc_lights_a::npc_light_a` (site 4, `npc_lights_a.rs:132-150`, emitted
//! `npc_light_a_emits == 2` times at `app/frame/draw.rs:1598-1604`); zero
//! RNG, so the stream stays exact.

use crate::npc::{Npc, NpcKind};
use crate::npc_target::target_closest;
use crate::player::Player;
use tr_core::{UnifiedRandom, World, TILE_PX};

/// The world flags the arm's `getGoodWorld` branches read
/// (`NPC.cs:21514-21532`, `:21545-21558`). `get_good_world` rides the
/// world seed (`SeedFlags::FOR_THE_WORTHY`, the `npc_scaling`/`npc_ai_bat`
/// convention — the family seam derives it, npc.rs); the sibling-pool flags
/// ride the sim's live-presence mirrors (the `npc_ai_bat` convention:
/// `world.skeletron_head_present` stands for `AnyNPCs(35)`,
/// `world.wof_present` for `AnyNPCs(113)`), so the boss rows are live.
#[derive(Clone, Copy, Debug, Default)]
pub struct Style9Flags {
    /// `Main.getGoodWorld`.
    pub get_good_world: bool,
    /// `NPC.AnyNPCs(35)` — a live Skeletron head (`:21516`, `:21547`).
    pub skeletron_head_alive: bool,
    /// `NPC.AnyNPCs(113)` — a live Wall of Flesh (`:21524`, `:21551`).
    pub wall_of_flesh_alive: bool,
    /// `this.RedHatSkeletronAdjustmentsEnabled()` (`:21474`'s `flag9`,
    /// read at `:21519`) — the caller passes the NPC's own predicate.
    pub red_hat: bool,
}

/// The launch speed `num120` (`NPC.cs:21505-21532`): 6 default, the
/// Burning Sphere 25 → 5, the Vile Spits 112/666 → 7; the `getGoodWorld`
/// overrides — 33 with a live Skeletron head → 10 (8 with the red hat),
/// 25 with a live Wall of Flesh → 14, 666 → 10.
pub fn launch_speed(npc_type: i32, flags: Style9Flags) -> i32 {
    // `:21505-21513`.
    let mut speed = 6;
    if npc_type == 25 {
        speed = 5;
    }
    if npc_type == 112 || npc_type == 666 {
        speed = 7;
    }
    // `:21514-21532` — the ftw overrides, in the C#'s order (the 666 row
    // runs last and overwrites the 112/666 base 7).
    if flags.get_good_world {
        if npc_type == 33 && flags.skeletron_head_alive {
            speed = 10;
            if flags.red_hat {
                speed = 8;
            }
        }
        if npc_type == 25 && flags.wall_of_flesh_alive {
            speed = 14;
        }
        if npc_type == 666 {
            speed = 10;
        }
    }
    speed
}

/// The `getGoodWorld` invulnerability block (`NPC.cs:21545-21558`): the
/// Water Sphere behind a live Skeletron head, the Burning Sphere behind a
/// live Wall of Flesh, and the Vile Spit EoW above the surface
/// (`Center.Y / 16 < Main.worldSurface`, a DOUBLE comparison — `:21555`).
/// Returns whether `dontTakeDamage` should latch true (the C# never
/// clears it here).
pub fn good_world_latches_invulnerability(
    npc_type: i32,
    center_y: f32,
    world_surface: f64,
    flags: Style9Flags,
) -> bool {
    if !flags.get_good_world {
        return false;
    }
    if npc_type == 33 && flags.skeletron_head_alive {
        return true;
    }
    if npc_type == 25 && flags.wall_of_flesh_alive {
        return true;
    }
    if npc_type == 666 && (center_y as f64 / 16.0) < world_surface {
        return true;
    }
    false
}

/// The Vile Spits' `ai[0]` counter (`NPC.cs:21567-21572`): increment,
/// clamp at 3, and the `ai[0] == 2` tick doubles the move
/// (`position += velocity` ahead of the generic integration) beside the
/// 20-dust burst (wired by the caller; `:21576-21584`). Returns the new
/// counter and whether the extra move fires. The damage rows
/// (`:21560-21566`) are written by the caller's `damage_override` (112
/// restores `defDamage`; 666 rides
/// `GetAttackDamage_CappedAtMaster(32f)` = 32/64/96 at classic/expert/
/// master, `NPC.cs:7075-7079`).
pub fn vile_spit_counter_tick(ai0: f32) -> (f32, bool) {
    let mut ai0 = ai0 + 1.0;
    if ai0 > 3.0 {
        ai0 = 3.0;
    }
    (ai0, ai0 == 2.0)
}

/// W4-f2 reconcile (e9 union, research/94 §3) — the Vile Spits'
/// `ai[0] == 2` tick sound (`NPC.cs:21575`): AFTER the double move
/// (`position += velocity`) the arm plays
/// `PlaySound(4, (int)position.X, (int)position.Y, 9)` — the int overload
/// (`SoundEngine.cs:102-108`, NO NextFloat), case 4's one pitch draw on
/// the `UpdateNPCs` stream. Rolls at the MOVED position
/// (the C# reads `base.position` after the `+=`); the 20-dust burst
/// (`:21576-21584`) is emitted by the caller after this cue. RNG-free (the
/// push draws nothing). The 112/666 kinds' SOLO seam calls this on the
/// counter's double-move tick ([`vile_spit_counter_tick`]'s `true`); the
/// live sim plays the cry in-step (`sphere_family_step_ctx`).
pub fn vile_spit_queue_cry(npc: &mut Npc) {
    let (sx, sy) = (npc.x, npc.y);
    npc.wants_sound.push(crate::npc::NpcSoundRequest {
        cue: crate::npc::NpcSoundCue::NpcDeath(9),
        x: sx,
        y: sy,
    });
}

/// `Utils.RotatedBy` (`Utils.cs:1744-1753`) about the origin: the f32
/// cos/sin of the f64 angle, the XNA rotation direction.
fn rotated_by(v: (f32, f32), radians: f64) -> (f32, f32) {
    let num = radians.cos() as f32;
    let num2 = radians.sin() as f32;
    (v.0 * num - v.1 * num2, v.0 * num2 + v.1 * num)
}

/// XNA `Vector2.Normalize()` — reciprocal-multiply:
/// `num = 1f / (float)Math.Sqrt(x*x + y*y); (x * num, y * num)` (the
/// style88 / `npc_ai_slime` convention; zero/NaN input yields NaN so the
/// callers' `HasNaNs` fallback fires).
fn normalize_xna(x: f32, y: f32) -> (f32, f32) {
    let num = 1.0f32 / ((x * x + y * y) as f64).sqrt() as f32;
    (x * num, y * num)
}

/// The Solar Flare's first-launch velocity (`NPC.cs:21481-21495`): the
/// normalized player delta (NaN → `-UnitY`), `RotatedByRandom(π/2)`
/// (`Utils.cs:1777-1780` — `NextDouble() * max - NextDouble() * max`, TWO
/// draws in that order), `RotatedBy(-π/4)`, the `Y > 0.2` clamp, then
/// `6f + NextFloat() * 4f` (the THIRD draw). `dir` is the already
/// normalized `player.Center - npc.Center`.
pub fn solar_flare_launch_velocity(dir: (f32, f32), rng: &mut UnifiedRandom) -> (f32, f32) {
    // `:21486-21489` — `Vector2.HasNaNs()` → `-Vector2.UnitY`.
    let mut v = if dir.0.is_nan() || dir.1.is_nan() {
        (0.0, -1.0)
    } else {
        dir
    };
    // `:21490` — RotatedByRandom(1.5707963705062866) then
    // RotatedBy(-0.7853981852531433). The two NextDouble draws happen
    // left-to-right inside the subtraction (C# operand order).
    let d1 = rng.next_double();
    let d2 = rng.next_double();
    let angle = d1 * 1.5707963705062866 - d2 * 1.5707963705062866;
    v = rotated_by(v, angle);
    v = rotated_by(v, -0.7853981852531433);
    // `:21491-21494`.
    if v.1 > 0.2 {
        v.1 = 0.2;
    }
    // `:21495` — the speed draw comes AFTER both rotation draws.
    let speed = 6.0 + rng.next_float() * 4.0;
    (v.0 * speed, v.1 * speed)
}

/// The Solar Flare's per-tick homing steer (`NPC.cs:21597-21611`): the
/// rotation `0.1 * direction`, then the velocity blend
/// `(velocity * 14 + aim * (|velocity| + 1/12)) / 15` with the NaN aim
/// falling back to `(direction, 0)`, and the `|velocity| < 6` → `×1.05`
/// boost. Returns the new (velocity, rotation delta). `aim` is the
/// normalized player delta.
pub fn solar_flare_steer(
    vel: (f32, f32),
    aim: (f32, f32),
    direction: i32,
    rotation: f32,
) -> ((f32, f32), f32) {
    // `:21596`.
    let rotation = rotation + 0.1 * direction as f32;
    // `:21603-21606` — the NaN fallback.
    let aim = if aim.0.is_nan() || aim.1.is_nan() {
        (direction as f32, 0.0)
    } else {
        aim
    };
    // `:21597-21607` — num126 = 15, num127 = 1/12.
    let len = (vel.0 * vel.0 + vel.1 * vel.1).sqrt();
    let mut out = (
        (vel.0 * (15.0 - 1.0) + aim.0 * (len + 1.0 / 12.0)) / 15.0,
        (vel.1 * (15.0 - 1.0) + aim.1 * (len + 1.0 / 12.0)) / 15.0,
    );
    // `:21608-21611` — the length test reads the BLEND's length.
    if (out.0 * out.0 + out.1 * out.1).sqrt() < 6.0 {
        out.0 *= 1.05;
        out.1 *= 1.05;
    }
    (out, rotation)
}

/// One fixed step of the aiStyle-9 arm — `NPC.cs:21472-21675`. The ported
/// kinds are the spheres (25/30+665/33), the Vile Spits (112/666) and the
/// Solar Flare (516). The dust emissions are wired through the live pool
/// (see the module header for the exact rand order); the 516 launch's three
/// draws and the 33 `Next(5)` dust gate are the only rand sites (the latter
/// stays skipped with its dust). The `:21665` Burning Sphere light is fed
/// by `npc_lights_a::npc_light_a` (site 4, twice per tick).
/// W4-d41 — the Solar Flare's aiStyle-9 arm (`NPC.cs:21475-21501` +
/// `:21594-21613`). The alpha ramp (`:21477-21480`, +40 to 220), the
/// one-shot RotatedByRandom launch (`:21481-21496`, the
/// `solar_flare_launch_velocity` helper's exact 3-draw order), the
/// collide/proximity self-strike (`:21497-21500`), the shared
/// `EncourageDespawn(100)` (`:21593`) and the 15-blend homing steer
/// (`:21594-21612`, the `solar_flare_steer` helper). The
/// `noTileCollide = false` row (`:15445`) means the flare collides:
/// `UpdateNPC` calls `UpdateCollision()` (`:91729-91731`), whose
/// `Collision_MoveNormal` is `Collision.TileCollision(cPosition, velocity,
/// cWidth, cHeight, fall, fall)` (`:94008`) followed by
/// `Collision_MoveWhileWet` (`:94068-94088`) when the fresh water probe
/// hits or `Collision_MoveWhileDry` (`:93874-93891`) otherwise, after
/// `Collision_WalkDownSlopes` (`:93807`); the tail runs
/// `Collision_MoveSlopesAndStairFall` (`:93855-93857`). The port mirrors
/// the whole `UpdateCollision` tail for 516 (`fall = false`: no
/// `Collision_DecideFallThroughPlatforms` rule matches 516;
/// `ConveyorBeltCollision` is false for 516) using the shared
/// `collision::tile_collision` / `walk_down_slope` / `slope_collision`
/// ports (c1134, c11455/c11459/c11460/c11461/c11462/c11463).
fn solar_flare_step(
    npc: &mut Npc,
    world: &World,
    player: &Player,
    flags: Style9Flags,
    rng: &mut UnifiedRandom,
    ticker: u64,
) {
    // `:21477-21480` — the alpha ramp.
    if npc.alpha < 220 {
        npc.alpha = (npc.alpha as u16 + 40).min(255) as u8;
    }
    let (cx, cy) = npc.center();
    let (pcx, pcy) = player.center();
    // `:21481-21496` — the one-shot launch.
    if npc.ai[0] == 0.0 {
        npc.ai[0] = 1.0;
        let (dx, dy) = (pcx - cx, pcy - cy);
        // `:21484-21489` — `Vector2.Normalize()` (reciprocal-multiply) then
        // the `HasNaNs` → `-Vector2.UnitY` fallback (zero delta → NaN).
        let n = normalize_xna(dx, dy);
        let dir = if n.0.is_nan() || n.1.is_nan() {
            (0.0, -1.0)
        } else {
            n
        };
        let (vx, vy) = solar_flare_launch_velocity(dir, rng);
        npc.vx = vx;
        npc.vy = vy;
    }
    // `:21497-21500` — the collide/proximity self-strike
    // (`StrikeNPCNoInteraction(9999)` — the port's hp = 0). The C# does NOT
    // return here, so the retarget / `EncourageDespawn` / homing steer /
    // integration still run on this same tick.
    let dist = ((pcx - cx) * (pcx - cx) + (pcy - cy) * (pcy - cy)).sqrt();
    if npc.collide_x || npc.collide_y || dist < 20.0 {
        npc.hp = 0;
    }
    // `:21502-21544` — the shared one-shot retarget + straight-aim velocity
    // (the flare's target is the spawner's, but the 255 sentinel re-picks and
    // C# then overwrites `velocity = normalized_delta * num120`, `:21533-21543`).
    if npc.target == 255 {
        let cand = crate::npc_target::session_candidate_for(player, npc.kind);
        target_closest(npc, world, &[cand], true, 9, ticker);
        // `:21533-21543` — `num120 / dist` FIRST, then the per-axis multiply,
        // with the `dist <= 0 → 1` guard (`num120` is 6 for 516).
        let speed = launch_speed(npc.kind.cs_id() as i32, flags) as f32;
        let (rcx, rcy) = npc.center();
        let (rpx, rpy) = player.center();
        let rdx = rpx - rcx;
        let rdy = rpy - rcy;
        let mut rdist = (rdx * rdx + rdy * rdy).sqrt();
        if rdist <= 0.0 {
            rdist = 1.0;
        }
        let scale = speed / rdist;
        npc.vx = rdx * scale;
        npc.vy = rdy * scale;
    }
    // `:21593` — the shared despawn encouragement.
    npc.encourage_despawn(100);
    // `:21594-21612` — the homing steer.
    let (dx, dy) = (pcx - cx, pcy - cy);
    // `:21601-21606` — `Vector2.Normalize()` (reciprocal-multiply) then the
    // `HasNaNs` → `(direction, 0)` fallback.
    let n = normalize_xna(dx, dy);
    let aim = if n.0.is_nan() || n.1.is_nan() {
        (npc.facing as f32, 0.0)
    } else {
        n
    };
    let ((vx, vy), rotation) = solar_flare_steer((npc.vx, npc.vy), aim, npc.facing, npc.rotation);
    npc.vx = vx;
    npc.vy = vy;
    npc.rotation = rotation;
    // `NPC.UpdateNPC` `:91712-91715` — the X dead-band (double compare)
    // runs after AI() and before the collision branch.
    if (npc.vx as f64) < 0.005 && (npc.vx as f64) > -0.005 {
        npc.vx = 0.0;
    }
    // `NPC.UpdateNPC` `:91729-91731` (`noTileCollide = false`, `:15445`;
    // `noGravity = true` `:15444` skips only the `:91704-91711` gravity
    // add — the `gravity` field stays the stock 0.3f) -> `UpdateCollision`
    // `:93805-93863`:
    let (w, h) = npc.size();
    // `:93807` — `Collision_WalkDownSlopes` (`:94625-94633`): velocity-only
    // slope snap (`walk_down_slope` gates on `velocity.Y == gravity`).
    let slope_v =
        crate::collision::walk_down_slope(world, [npc.x, npc.y], [npc.vx, npc.vy], w, h, 0.3);
    npc.vx = slope_v[0];
    npc.vy = slope_v[1];
    // `:93808-93809` + `:94335-94463` — `Collision_LavaCollision` /
    // `Collision_WaterCollision`: type 516 is not in the never-wet list
    // (`:94338`), so the wet probe runs fresh at the current position;
    // honey/shimmer latch while wet and clear when dry (`:93810-93815`).
    // Water/lava movement speed is 0.5, shimmer 0.375, honey 0.25
    // (`:6029-6035`), so the wet move below only needs the shimmer/honey
    // distinction.
    let (wet, honey, shimmer) = crate::npc_ai_slime::wet_collision(
        world,
        npc.x,
        npc.y,
        w as i32,
        h as i32,
    );
    npc.wet = wet;
    if wet {
        npc.honey_wet |= honey;
        npc.shimmer_wet |= shimmer;
    } else {
        npc.honey_wet = false;
        npc.shimmer_wet = false;
    }
    // `:93820-93827` — `fall = Collision_DecideFallThroughPlatforms()` is
    // false for type 516 / aiStyle 9 (no arm in `:94200-94333`),
    // `oldVelocity` is captured, the collide flags reset and
    // `Collision_MoveNormal` (`:94006-94009`) runs `Collision.TileCollision`
    // with `fall` as BOTH flags (`:94008`).
    npc.old_vx = npc.vx;
    npc.old_vy = npc.vy;
    npc.collide_x = false;
    npc.collide_y = false;
    let tc = crate::collision::tile_collision(
        world,
        [npc.x, npc.y],
        [npc.vx, npc.vy],
        w,
        h,
        false,
        false,
    );
    npc.vx = tc.vel[0];
    npc.vy = tc.vel[1];
    // `:93828-93850` — `Collision_MoveWhileWet` (`:94068-94088`: the
    // `Collision.up` 0.01 Y snap, free axes scaled by the per-liquid
    // movement speed, a clipped axis kept at its full clipped speed and
    // its collide flag latched against `oldDryVelocity`) vs
    // `Collision_MoveWhileDry` (`:93874-93891`: the 0.01 Y snap, the
    // oldVelocity collide latches, `position += velocity`). The produced
    // collideX/collideY latch for the NEXT tick's self-strike (`:21497`),
    // as in the C# (AI runs before UpdateCollision). c1134.
    let (mut mx, mut my) = (npc.vx, npc.vy);
    if npc.wet {
        if tc.up {
            npc.vy = 0.01;
        }
        let slow = if npc.shimmer_wet {
            0.375
        } else if npc.honey_wet {
            0.25
        } else {
            0.5
        };
        mx = npc.vx * slow;
        my = npc.vy * slow;
        if npc.vx != npc.old_vx {
            mx = npc.vx;
            npc.collide_x = true;
        }
        if npc.vy != npc.old_vy {
            my = npc.vy;
            npc.collide_y = true;
        }
    } else {
        if tc.up {
            npc.vy = 0.01;
        }
        // `:93888-93890` — `position += velocity` uses the post-snap
        // velocity (my was captured before the 0.01 ceiling snap).
        mx = npc.vx;
        my = npc.vy;
        npc.collide_x = npc.old_vx != npc.vx;
        npc.collide_y = npc.old_vy != npc.vy;
    }
    // `:94085-94087` / `:93888-93890` — the oldPosition/oldDirection
    // stamps and the integration.
    npc.old_x = npc.x;
    npc.old_y = npc.y;
    npc.old_direction = npc.facing;
    npc.x += mx;
    npc.y += my;
    // `:93855-93857` + `:93964-93984` — `Collision_MoveSlopesAndStairFall`
    // (`fall = false`; 516 is not in the `:93855` exclusion list):
    // `Collision.SlopeCollision` rewrites the position/velocity on ramps
    // and the > 8 px stair step feeds `gfxOffY` / `stepSpeed`.
    // `ConveyorBeltCollision` (`:93865-93872`) is false for 516 (not a
    // town NPC, lifeMax 1 / damage 100, not in
    // `NPCID.Sets.ConveyorBeltCollision`).
    let sc = crate::collision::slope_collision(
        world,
        [npc.x, npc.y],
        [npc.vx, npc.vy],
        w,
        h,
        false,
    );
    if sc.stair && (sc.pos[1] - npc.y).abs() > 8.0 {
        npc.gfx_off_y -= sc.pos[1] - npc.y;
        npc.step_speed = 2.0;
    }
    npc.x = sc.pos[0];
    npc.y = sc.pos[1];
    npc.vx = sc.vel[0];
    npc.vy = sc.vel[1];
    // The port's world-edge stop.
    if npc.y > world.height as f32 * TILE_PX + 200.0 {
        npc.hp = 0;
    }
}

/// One fixed step of the aiStyle-9 arm for the ported sphere kinds
/// (25/30+665/33) — `NPC.cs:21472-21675` minus the Solar Flare branch (516
/// dispatches to [`solar_flare_step`] above; the 112/666 counter/damage
/// `:21560-21592` is ported below); W4-d52 wires the dust loop through the
/// live pool and `npc_lights_a::npc_light_a` feeds the `:21665` centre
/// light (site 4, ×2 per tick, zero RNG — see the module header for the
/// exact rand order).
/// Solar Flare (516, W4-d23). W4-d52 wires the dust loop through the live
/// pool (`npc_lights_a::npc_light_a` feeds the `:21665` centre light, ×2
/// per tick, zero RNG — see the module header for the exact rand order);
/// the 516 launch's three draws ride the caller's stream.
///
/// The seam: `TargetClosest` rides `npc_target::target_closest` with the
/// simulation's `Main.EverLastingTicker` equivalent (`ticker`); the
/// position integration is the
/// generic `noGravity`/`noTileCollide` step (`NPC.cs:91704-91737`) the
/// port runs inside each family arm; the off-world guard is the port's
/// existing world-edge stop (the pre-axis `sphere_step`'s guard).
///
/// This 7-argument entry is the solo/test seam (ticker 0, no `Audio`
/// handle: the Vile Spit cry rolls its case-4 pitch ungated on `rng`).
/// The live sim calls [`sphere_family_step_ctx`] with the game-update
/// ticker and the `Audio` handle.
pub fn sphere_family_step(
    npc: &mut Npc,
    world: &World,
    player: &Player,
    flags: Style9Flags,
    rng: &mut UnifiedRandom,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
) {
    sphere_family_step_ctx(npc, world, player, flags, rng, dust, dust_ctx, 0, None);
}

/// The live aiStyle-9 step: `ticker` is the simulation's
/// `Main.EverLastingTicker` equivalent (`App::game_update_count`, the
/// `NPC.targetSetFrame` stamp at `NPC.cs:78736`); `audio` is the live
/// `Audio` handle (the Vile Spit `PlaySound(4, x, y, 9)` at `:21575`
/// plays IN-STEP, so the case-4 pitch draw lands before the 20-dust
/// burst). `None` = the solo seam (pitch drawn ungated on `rng`).
#[allow(clippy::too_many_arguments)]
pub fn sphere_family_step_ctx(
    npc: &mut Npc,
    world: &World,
    player: &Player,
    flags: Style9Flags,
    rng: &mut UnifiedRandom,
    dust: &mut tr_core::particles::DustPool,
    dust_ctx: &tr_core::particles::SpawnCtx,
    ticker: u64,
    audio: Option<&mut crate::audio::Audio>,
) {
    // W4-d41 — the Solar Flare's 516 branches (`NPC.cs:21475-21501` +
    // `:21594-21613`): the alpha ramp, the RotatedByRandom launch, the
    // collide/proximity self-strike, the 15-blend homing steer. The
    // flare's `noTileCollide = false` (`NPC.cs:15445`) means it collides
    // — the integration is `Collision.TileCollision` + `MoveWhileDry`
    // (`solar_flare_step`), not the spheres' straight-through step.
    if npc.kind == NpcKind::SolarFlare {
        solar_flare_step(npc, world, player, flags, rng, ticker);
        return;
    }
    // The C# arm keys on the VANILLA type (`this.type`, NPCID: BurningSphere
    // 25 / ChaosBall 30 / WaterSphere 33). `cs_id()` carries it — the
    // Hide=true variants (VileSpit 112) FOLD onto their visible twin in the
    // bestiary, so `net_id()` would mis-read 94; `cs_id` keeps the real
    // `NPC.type` (the VileSpit hand row, `data.rs`'s "the AI/type gates read
    // `cs_id`" note). `to_u16` is the port's INTERNAL protocol space and
    // would mis-route the speed ladder too (MERGER-L7 first-run fix).
    let npc_type = npc.kind.cs_id() as i32;
    // `:21502-21544` — the ONE-SHOT launch: only while `target == 255`
    // (the SetDefaults sentinel). `TargetClosest()` (`:21504`,
    // `NPC.cs:78605-78619`) picks and faces the player first.
    if npc.target == 255 {
        // c11464 — the live session candidate (live `player.width/height`
        // for mounts, live `aggro`, `swing_active` → `itemAnimation > 0`,
        // and the per-kind `npcTypeNoAggro`), matching `NPC.cs:78605-78645`
        // and the 516 branch (`session_candidate`).
        let cand = crate::npc_target::session_candidate_for(player, npc.kind);
        target_closest(npc, world, &[cand], true, 9, ticker);
        let speed = launch_speed(npc_type, flags) as f32;
        // `:21533-21543` — the normalized delta × speed, with the C#'s
        // multiply order (`num123 = speed / dist` FIRST, then the
        // per-axis multiply) and the `dist <= 0 → 1` guard.
        let (cx, cy) = npc.center();
        let (pcx, pcy) = player.center();
        let dx = pcx - cx;
        let dy = pcy - cy;
        let mut dist = (dx * dx + dy * dy).sqrt();
        if dist <= 0.0 {
            dist = 1.0;
        }
        let scale = speed / dist;
        npc.vx = dx * scale;
        npc.vy = dy * scale;
    }
    // `:21545-21558` — the ftw invulnerability latch (never cleared).
    if !npc.dont_take_damage {
        let (_, cy) = npc.center();
        if good_world_latches_invulnerability(npc_type, cy, world.world_surface, flags) {
            npc.dont_take_damage = true;
        }
    }
    // `:21560-21586` — the Vile Spits' counter: the damage restore (112 →
    // `defDamage`; 666 → `GetAttackDamage_CappedAtMaster(32f)` =
    // `(int)(32f * EnemyDamageMultiplier.Sample(min(difficulty, Master)))`
    // — 32 / 64 / 96 classic / expert / master), the `ai[0]`
    // ++/clamp and the `ai[0] == 2` double-move (`position += velocity`
    // ahead of the generic integration) + the wired `PlaySound(4, x, y, 9)`
    // cry and the 20-dust type-18 burst (`:21576-21584`).
    if npc_type == 112 || npc_type == 666 {
        // `:21562-21566` — `damage = defDamage` (the `None` fallback
        // restores the kind's classic constant), then 666's capped-32
        // override, re-applied every tick through the override seam.
        npc.damage_override = if npc_type == 666 {
            Some(crate::npc_scaling::attack_damage_scaled(
                32.0,
                npc.difficulty.min(crate::npc_scaling::MASTER),
            ))
        } else {
            None
        };
        let (counter, extra_move) = vile_spit_counter_tick(npc.ai[0]);
        npc.ai[0] = counter;
        if extra_move {
            npc.x += npc.vx;
            npc.y += npc.vy;
            // `:21575` — the `ai[0] == 2` tick's
            // `PlaySound(4, (int)position.X, (int)position.Y, 9)` at the
            // MOVED position, BEFORE the 20-dust burst: the int overload
            // takes the attenuation gate (`LegacySoundPlayer.cs:360-438`)
            // and then case 4's ONE `Main.rand.Next(-10, 11)` pitch draw
            // (`:693`) on this stream, so the pitch lands ahead of the 120
            // burst draws. The solo seam (`audio == None`) rolls that one
            // pitch ungated on `rng` and queues the old request.
            match audio {
                Some(a) => {
                    a.play_npc_death_int(9, npc.x, npc.y, rng);
                }
                None => {
                    let _pitch = rng.next_range(-10, 11) as f32 * 0.01;
                    vile_spit_queue_cry(npc);
                }
            }
            // `:21576-21584` — the 20-dust type-18 burst at the MOVED
            // position (`position.X, position.Y + 2f` + `netOffset`). Each
            // `NewDust` takes the six
            // default-block rolls; type 18 has no per-type tweak draw
            // (`Dust.cs:221-259` excludes it), so the burst is exactly 120
            // `Main.rand` draws on this tick.
            let (bw, bh) = npc.size();
            let (bwi, bhi) = (bw as i32, bh as i32);
            let burst_pos = glam::Vec2::new(
                npc.x + npc.net_offset.x,
                npc.y + 2.0 + npc.net_offset.y,
            );
            let (bvx, bvy) = (npc.vx, npc.vy);
            for _ in 0..20 {
                let idx = dust.new_dust(
                    rng,
                    dust_ctx,
                    world,
                    burst_pos,
                    bwi,
                    bhi,
                    18,
                    0.0,
                    0.0,
                    100,
                    tr_core::particles::Color::default(),
                    1.8,
                );
                let d = dust.slot_mut(idx);
                d.velocity *= 1.3;
                d.velocity += glam::Vec2::new(bvx, bvy);
                d.no_gravity = true;
            }
        }
    }
    // `:21587-21592` — a Vile Spit inside a solid tile dies
    // (`StrikeNPCNoInteraction(9999)` → the hp-0 fold; the `_ = Main.netMode`
    // discard is dead code).
    if npc_type == 112 || npc_type == 666 {
        let (w, h) = npc.size();
        if crate::player::Player::solid_collision(world, npc.x, npc.y, w, h) {
            npc.hp = 0;
        }
    }
    // `:21593` — `EncourageDespawn(100)` (`NPC.cs:7283-7290`): the port's
    // `encourage_despawn` keeps the -1 sentinel semantics.
    npc.encourage_despawn(100);
    // `:21619-21621` — the Chaos Ball's `alpha = 255` (types 30/665 —
    // idempotent across the 2 iterations, so one write is exact).
    if npc.kind == NpcKind::ChaosBall || npc.kind == NpcKind::ChaosBallTim {
        npc.alpha = 255;
    }
    // `:21615-21671` — the dust loop. W4-d52 wires the ported kinds'
    // emissions through the live pool on the caller's stream: 30/665 the
    // alpha write + 2×2 type-27 dusts (`:21619-21629`, site 21622), 33 the
    // 2×(3 type-172 dusts + the Next(5) gate + the conditional 4th)
    // (`:21630-21655`, site 21637), 25 the else group's 2 type-6 dusts
    // (`:21663-21670`; the `:21665` centre AddLight(1, 0.3, 0.1) is fed by
    // `npc_lights_a::npc_light_a` site 4, emitted ×2 per tick via
    // `npc_light_a_emits` — `app/frame/draw.rs:1598-1604`; zero RNG).
    // `:21614` — `position += netOffset;` brackets the loop (the dust
    // spawn positions read the offset position; `:21673` restores it).
    npc.x += npc.net_offset.x;
    npc.y += npc.net_offset.y;
    sphere_dust_loop(npc, npc_type, rng, dust, dust_ctx, world);
    // `:21672` — the spin rides `base.direction` (the facing the
    // TargetClosest launch wrote; the C# never re-faces afterwards).
    npc.rotation += 0.4 * npc.facing as f32;
    // `:21673` — `position -= netOffset;`.
    npc.x -= npc.net_offset.x;
    npc.y -= npc.net_offset.y;
    // The generic integration (`NPC.cs:91704-91737`): noGravity +
    // noTileCollide — straight through everything. `:91712-91715` — the
    // unconditional X dead-band (double compare) runs after AI() and
    // before the noTileCollide branch.
    if (npc.vx as f64) < 0.005 && (npc.vx as f64) > -0.005 {
        npc.vx = 0.0;
    }
    // `:91735-91737` — `oldPosition = position; oldDirection = direction;
    // position += velocity`.
    npc.old_x = npc.x;
    npc.old_y = npc.y;
    npc.old_direction = npc.facing;
    npc.x += npc.vx;
    npc.y += npc.vy;
    // The port's world-edge stop (the pre-axis `sphere_step` guard).
    if npc.y > world.height as f32 * TILE_PX + 200.0 {
        npc.hp = 0;
    }
}

/// W4-d52 — the sphere family's two-iteration dust loop (`NPC.cs:21615-
/// 21671`): per iteration, the Chaos Ball (30/665) writes alpha 255 and
/// spawns 2 type-27 dusts (`:21619-21629`, site 21622); the Water Sphere
/// (33) spawns 3 type-172 dusts with the velocity/3 × iteration position
/// offset, then the `Next(5)==0` gate opens a 4th (`:21630-21655`, site
/// 21637); the else group (25) spawns one type-6 dust (`:21663-21670`; the
/// `:21665` centre light is fed by `npc_lights_a::npc_light_a` site 4, ×2
/// per tick, zero RNG — see the module header);
/// the 112/666 arm (`:21656-21662`) spawns one type-18 dust (alpha 80,
/// scale 1.3, ×0.3, noGravity — no tweak draw). Dispatch is by the vanilla
/// `npc_type`, so the folded kinds (VileSpitEoW/EaterOfWorlds → 666,
/// ChaosBallTim → 665) hit their C# rows.
fn sphere_dust_loop(
    npc: &mut Npc,
    npc_type: i32,
    rng: &mut UnifiedRandom,
    dust: &mut tr_core::particles::DustPool,
    ctx: &tr_core::particles::SpawnCtx,
    world: &World,
) {
    use tr_core::particles::Color;
    let (w, h) = npc.size();
    let (wi, hi) = (w as i32, h as i32);
    let pos = glam::Vec2::new(npc.x, npc.y + 2.0);
    for num128 in 0..2 {
        if npc_type == 30 || npc_type == 665 {
            // `:21619-21621` — alpha = 255 (idempotent across iterations).
            npc.alpha = 255;
            // `:21622-21629` — the two type-27 dusts.
            for _ in 0..2 {
                let idx = dust.new_dust(
                    rng, ctx, world, pos, wi, hi, 27, npc.vx * 0.2, npc.vy * 0.2, 100,
                    Color::default(), 1.3,
                );
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 0.3;
                d.velocity.x -= npc.vx * 0.2;
                d.velocity.y -= npc.vy * 0.2;
            }
        } else if npc_type == 33 {
            // `:21632-21645` — the three type-172 dusts with the
            // velocity/3 × iteration position offset.
            for _num131 in 0..3 {
                let num132 = npc.vx / 3.0 * num128 as f32;
                let num133 = npc.vy / 3.0 * num128 as f32;
                let num134 = 2;
                let idx = dust.new_dust(
                    rng,
                    ctx,
                    world,
                    glam::Vec2::new(npc.x + num134 as f32, npc.y + num134 as f32),
                    wi - num134 * 2,
                    hi - num134 * 2,
                    172,
                    0.0,
                    0.0,
                    100,
                    Color::default(),
                    1.2,
                );
                let d = dust.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 0.1;
                d.velocity += glam::Vec2::new(npc.vx * 0.5, npc.vy * 0.5);
                d.position.x -= num132;
                d.position.y -= num133;
            }
            // `:21646-21654` — the Next(5) gate + the conditional 4th.
            if rng.next_max(5) == 0 {
                let num136 = 2;
                let idx = dust.new_dust(
                    rng,
                    ctx,
                    world,
                    glam::Vec2::new(npc.x + num136 as f32, npc.y + num136 as f32),
                    wi - num136 * 2,
                    hi - num136 * 2,
                    172,
                    0.0,
                    0.0,
                    100,
                    Color::default(),
                    0.6,
                );
                let d = dust.slot_mut(idx);
                d.velocity *= 0.25;
                d.velocity += glam::Vec2::new(npc.vx * 0.5, npc.vy * 0.5);
            }
        } else if npc_type == 112 || npc_type == 666 {
            // `:21656-21662` — the Vile Spits' type-18 dust: alpha 80,
            // scale 1.3, velocity *= 0.3, noGravity. Type 18 carries no
            // per-type tweak draw (`Dust.cs:221-259`'s chain excludes it;
            // the Rust chain is `particles.rs:617-625`), so the stream stays
            // exact (vs the else arm's type-6, which
            // adds `Next(-10, 6)`).
            let idx = dust.new_dust(
                rng,
                ctx,
                world,
                pos,
                wi,
                hi,
                18,
                npc.vx * 0.1,
                npc.vy * 0.1,
                80,
                Color::default(),
                1.3,
            );
            let d = dust.slot_mut(idx);
            d.velocity *= 0.3;
            d.no_gravity = true;
        } else {
            // `:21663-21670` — the else group (25): the type-6 dust rides the
            // pool; the `:21665` centre AddLight(1, 0.3, 0.1) is fed by
            // `npc_lights_a::npc_light_a` site 4 (twice per tick through
            // `npc_light_a_emits`, the C# loop count — zero RNG; c1135).
            let idx = dust.new_dust(
                rng, ctx, world, pos, wi, hi, 6, npc.vx * 0.2, npc.vy * 0.2, 100,
                Color::default(), 2.0,
            );
            let d = dust.slot_mut(idx);
            d.no_gravity = true;
            d.velocity.x *= 0.3;
            d.velocity.y *= 0.3;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tr_core::tile::{Tile, FLAG_ACTIVE};

    /// The sphere arena: air above a dirt floor at y = 120 (the npc.rs
    /// `ground_air` shape).
    fn arena() -> World {
        let mut w = World::new("t".into(), 200, 200);
        for x in 0..200 {
            for y in 120..200 {
                let i = w.index(x, y);
                w.tiles[i] = Tile {
                    kind: 1,
                    ..Default::default()
                };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w.compute_column_surface();
        w
    }

    fn player_at(w: &World, x: f32, y: f32) -> Player {
        let mut p = Player::spawn(w);
        p.x = x;
        p.y = y;
        p.dead = false;
        p
    }

    /// W4-d52 — the solo-test entry: a fresh scratch pool + the permissive
    /// whole-world ctx (the `update_rng` house pattern). The live sim
    /// threads the real pool through the 7-arg step.
    fn step_solo(npc: &mut Npc, w: &World, player: &Player, rng: &mut UnifiedRandom) {
        let mut dust = tr_core::particles::DustPool::new();
        let ctx = tr_core::particles::SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: glam::Vec2::ZERO,
            screen_size: glam::Vec2::new(w.width as f32 * TILE_PX, w.height as f32 * TILE_PX),
            max_dust_to_draw: 6000,
        };
        sphere_family_step(npc, w, player, Style9Flags::default(), rng, &mut dust, &ctx);
    }

    /// c11465 — the live `sphere_family_step_ctx` threads the simulation's
    /// `Main.EverLastingTicker` equivalent into `target_closest`, so the
    /// launch stamps `npc.target_set_frame` (`NPC.cs:78736`).
    #[test]
    fn c11465_sphere_launch_stamps_the_ever_lasting_ticker() {
        let w = arena();
        let player = player_at(&w, 100.0 * 16.0, 110.0 * 16.0);
        let mut ball = Npc::new(NpcKind::ChaosBall, 80.0 * 16.0, 100.0 * 16.0, 1, 0.0);
        assert_eq!(ball.target, 255);
        let mut rng = UnifiedRandom::new(3);
        let mut dust = tr_core::particles::DustPool::new();
        let ctx = tr_core::particles::SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: glam::Vec2::ZERO,
            screen_size: glam::Vec2::new(w.width as f32 * TILE_PX, w.height as f32 * TILE_PX),
            max_dust_to_draw: 6000,
        };
        sphere_family_step_ctx(
            &mut ball,
            &w,
            &player,
            Style9Flags::default(),
            &mut rng,
            &mut dust,
            &ctx,
            4242,
            None,
        );
        assert_eq!(ball.target, 0, "TargetClosest committed the slot");
        assert_eq!(ball.target_set_frame, 4242, "the ticker stamp (:78736)");
    }

    /// `NPC.cs:21505-21532` — the full speed table, classic and ftw.
    #[test]
    fn s1_d_3_s9_the_launch_speed_table_matches_the_csharp() {
        let classic = Style9Flags::default();
        assert_eq!(launch_speed(30, classic), 6); // Chaos Ball
        assert_eq!(launch_speed(665, classic), 6); // ChaosBallTim
        assert_eq!(launch_speed(33, classic), 6); // Water Sphere
        assert_eq!(launch_speed(25, classic), 5); // Burning Sphere
        assert_eq!(launch_speed(112, classic), 7); // Vile Spit
        assert_eq!(launch_speed(666, classic), 7); // Vile Spit EoW
        let ftw = Style9Flags {
            get_good_world: true,
            ..Default::default()
        };
        // No bosses alive: the base rows stand (666 → 10 regardless).
        assert_eq!(launch_speed(33, ftw), 6);
        assert_eq!(launch_speed(25, ftw), 5);
        assert_eq!(launch_speed(666, ftw), 10);
        let head = Style9Flags {
            skeletron_head_alive: true,
            ..ftw
        };
        assert_eq!(launch_speed(33, head), 10);
        let red_hat = Style9Flags { red_hat: true, ..head };
        assert_eq!(launch_speed(33, red_hat), 8);
        let wof = Style9Flags {
            wall_of_flesh_alive: true,
            ..ftw
        };
        assert_eq!(launch_speed(25, wof), 14);
        // The red hat alone (no head) never discounts.
        let hat_only = Style9Flags { red_hat: true, ..ftw };
        assert_eq!(launch_speed(33, hat_only), 6);
    }

    /// `NPC.cs:21545-21558` — the ftw invulnerability rows, incl. the
    /// 666 double-precision surface comparison.
    #[test]
    fn s1_d_3_s9_the_ftw_invulnerability_rows_match() {
        let classic = Style9Flags::default();
        assert!(!good_world_latches_invulnerability(33, 0.0, 100.0, classic));
        let ftw = Style9Flags {
            get_good_world: true,
            skeletron_head_alive: true,
            wall_of_flesh_alive: true,
            red_hat: false,
        };
        assert!(good_world_latches_invulnerability(33, 0.0, 100.0, ftw));
        assert!(good_world_latches_invulnerability(25, 0.0, 100.0, ftw));
        // 666 above the surface (Center.Y/16 < worldSurface) latches;
        // at/below it does not.
        assert!(good_world_latches_invulnerability(666, 99.0 * 16.0, 100.0, ftw));
        assert!(!good_world_latches_invulnerability(666, 100.0 * 16.0, 100.0, ftw));
        assert!(!good_world_latches_invulnerability(30, 0.0, 100.0, ftw));
    }

    /// `NPC.cs:21567-21575` — the Vile Spit counter: ++, clamp 3, the
    /// ==2 double-move tick.
    #[test]
    fn s1_d_3_s9_the_vile_spit_counter_clamps_and_double_moves() {
        assert_eq!(vile_spit_counter_tick(0.0), (1.0, false));
        assert_eq!(vile_spit_counter_tick(1.0), (2.0, true));
        assert_eq!(vile_spit_counter_tick(2.0), (3.0, false));
        assert_eq!(vile_spit_counter_tick(3.0), (3.0, false));
    }

    /// W4-f2 reconcile (e9 union, research/94 §5) — `NPC.cs:21574-21575`:
    /// the double-move tick queues ONE int-death style-9 cry at the MOVED
    /// position (`position += velocity` precedes the play), and the push
    /// draws nothing. The counter's other ticks queue nothing.
    #[test]
    fn w4_e9_the_vile_spit_cry_queues_at_the_moved_position() {
        let mut n = Npc::new(NpcKind::ChaosBall, 100.0, 200.0, 1, 0.0);
        n.vx = 7.0;
        n.vy = -3.0;
        let mut rng = UnifiedRandom::new(7);
        let peek = rng.peek();
        // The ai[0] 1 → 2 tick: the double move, then the cry.
        let (ai0, double_move) = vile_spit_counter_tick(1.0);
        assert!(double_move);
        n.ai[0] = ai0;
        n.x += n.vx;
        n.y += n.vy;
        vile_spit_queue_cry(&mut n);
        assert_eq!(n.wants_sound.len(), 1);
        let req = n.wants_sound[0];
        assert_eq!(req.cue, crate::npc::NpcSoundCue::NpcDeath(9));
        assert_eq!((req.x, req.y), (107.0, 197.0), "the post-move position");
        assert_eq!(rng.peek(), peek, "the queue push draws nothing");
        // The 2 → 3 tick: no double move, no cry queued by the wiring.
        let (_, double_move) = vile_spit_counter_tick(ai0);
        assert!(!double_move);
    }

    /// `NPC.cs:21490-21495` + `Utils.cs:1777-1780` — the launch consumes
    /// EXACTLY three draws in the order NextDouble, NextDouble,
    /// NextFloat: replaying the same seed manually must reproduce the
    /// velocity bit-for-bit, and the stream position must match.
    #[test]
    fn solar_flare_launch_draws_two_doubles_then_a_float() {
        let dir = (0.6f32, 0.8f32); // already normalized
        let mut rng = UnifiedRandom::new(42);
        let (vx, vy) = solar_flare_launch_velocity(dir, &mut rng);
        // The manual replay in the C#'s draw order.
        let mut replay = UnifiedRandom::new(42);
        let d1 = replay.next_double();
        let d2 = replay.next_double();
        let angle = d1 * 1.5707963705062866 - d2 * 1.5707963705062866;
        let v = rotated_by(dir, angle);
        let v = rotated_by(v, -0.7853981852531433);
        let y = if v.1 > 0.2 { 0.2 } else { v.1 };
        let speed = 6.0 + replay.next_float() * 4.0;
        assert_eq!(vx, v.0 * speed);
        assert_eq!(vy, y * speed);
        // The streams are at the same position: the next draw agrees.
        assert_eq!(rng.next_double(), replay.next_double());
    }

    /// `NPC.cs:21491-21494` — the Y clamp caps a downward launch.
    #[test]
    fn solar_flare_launch_clamps_y_to_02() {
        // Straight down: any rotation in ±π/2 - π/4 keeps Y >= cos(3π/4)
        // ... pick the unrotated case via a seed-independent check: the
        // clamp is on the FINAL vector, so run several seeds and assert.
        for seed in 0..16i32 {
            let mut rng = UnifiedRandom::new(seed);
            let (_, vy) = solar_flare_launch_velocity((0.0, 1.0), &mut rng);
            let speed = 10.0; // the max possible speed
            assert!(vy <= 0.2 * speed + 1e-4, "seed {seed}: vy {vy}");
        }
    }

    /// `NPC.cs:21597-21611` — the homing blend maths and the <6 boost.
    #[test]
    fn solar_flare_steer_blends_and_boosts() {
        // A fast velocity aimed straight at the player: the blend keeps
        // the direction, |out| = (14*|v| + |v| + 1/12)/15 > 6 → no boost.
        let ((vx, vy), rot) = solar_flare_steer((10.0, 0.0), (1.0, 0.0), 1, 0.0);
        let expect = (10.0 * 14.0 + (10.0 + 1.0 / 12.0)) / 15.0;
        assert_eq!(vx, expect);
        assert_eq!(vy, 0.0);
        assert_eq!(rot, 0.1);
        // A slow velocity gets the 1.05 boost.
        let ((sx, _), _) = solar_flare_steer((1.0, 0.0), (1.0, 0.0), 1, 0.0);
        let blended = (1.0 * 14.0 + (1.0 + 1.0 / 12.0)) / 15.0;
        assert_eq!(sx, blended * 1.05);
        // The NaN aim falls back to (direction, 0).
        let ((nx, ny), _) = solar_flare_steer((10.0, 0.0), (f32::NAN, 0.0), -1, 0.0);
        let expect = (10.0 * 14.0 + (-1.0) * (10.0 + 1.0 / 12.0)) / 15.0;
        assert_eq!(nx, expect);
        assert_eq!(ny, 0.0);
    }

    /// `NPC.cs:21502-21544` — the launch fires ONCE (the target == 255
    /// gate), aims at the player with the C#'s multiply order, and the
    /// velocity never re-aims.
    #[test]
    fn s1_d_3_s9_the_sphere_launches_once_via_target_closest() {
        let w = arena();
        let mut player = player_at(&w, 100.0 * 16.0, 110.0 * 16.0);
        let mut ball = Npc::new(NpcKind::ChaosBall, 80.0 * 16.0, 100.0 * 16.0, 1, 0.0);
        assert_eq!(ball.target, 255);
        let mut rng = UnifiedRandom::new(0);
        step_solo(&mut ball, &w, &player, &mut rng);
        assert_eq!(ball.target, 0, "TargetClosest committed the slot");
        let speed = (ball.vx * ball.vx + ball.vy * ball.vy).sqrt();
        assert!((speed - 6.0).abs() < 0.01, "speed {speed}");
        assert!(ball.vx > 0.0 && ball.vy > 0.0, "aims right/down");
        let v = (ball.vx, ball.vy);
        // Move the player: the launched ball never re-aims.
        player.x = 60.0 * 16.0;
        for _ in 0..50 {
            step_solo(&mut ball, &w, &player, &mut rng);
        }
        assert_eq!((ball.vx, ball.vy), v);
        // The Burning Sphere's 5 (`:21506-21509`).
        let mut sphere = Npc::new(NpcKind::BurningSphere, 80.0 * 16.0, 100.0 * 16.0, 1, 0.0);
        step_solo(&mut sphere, &w, &player, &mut rng);
        let speed = (sphere.vx * sphere.vx + sphere.vy * sphere.vy).sqrt();
        assert!((speed - 5.0).abs() < 0.01, "burning speed {speed}");
    }

    /// `NPC.cs:21537-21540` — the coincident-centre guard: dist <= 0 → 1,
    /// so the launch writes zero velocity instead of NaN.
    #[test]
    fn s1_d_3_s9_the_coincident_launch_guard() {
        let w = arena();
        // The player's centre exactly on the ball's centre.
        let ball_x = 80.0 * 16.0;
        let ball_y = 100.0 * 16.0;
        let mut player = player_at(
            &w,
            ball_x + 8.0 - crate::player::WIDTH as f32 / 2.0,
            ball_y + 8.0 - crate::player::HEIGHT as f32 / 2.0,
        );
        player.dead = false;
        let mut ball = Npc::new(NpcKind::ChaosBall, ball_x, ball_y, 1, 0.0);
        let mut rng = UnifiedRandom::new(0);
        step_solo(&mut ball, &w, &player, &mut rng);
        assert_eq!(ball.vx, 0.0);
        assert_eq!(ball.vy, 0.0);
    }

    /// `NPC.cs:21593` + `:21619-21621` + `:21672` — the per-tick state:
    /// EncourageDespawn(100), the Chaos Ball's alpha 255, the 0.4 spin.
    #[test]
    fn s1_d_3_s9_the_per_tick_state_writes() {
        let w = arena();
        let player = player_at(&w, 100.0 * 16.0, 110.0 * 16.0);
        let mut ball = Npc::new(NpcKind::ChaosBall, 80.0 * 16.0, 100.0 * 16.0, 1, 0.0);
        let mut rng = UnifiedRandom::new(0);
        step_solo(&mut ball, &w, &player, &mut rng);
        assert_eq!(ball.despawn_timer, 100, "EncourageDespawn(100)");
        assert_eq!(ball.alpha, 255, "the 30/665 dust-loop alpha write");
        let rot = ball.rotation;
        assert!((rot - 0.4 * ball.facing as f32).abs() < 1e-6);
        step_solo(&mut ball, &w, &player, &mut rng);
        assert!((ball.rotation - 2.0 * rot).abs() < 1e-6, "the spin accumulates");
        // The Burning Sphere keeps its SetDefaults alpha 100.
        let mut sphere = Npc::new(NpcKind::BurningSphere, 80.0 * 16.0, 100.0 * 16.0, 1, 0.0);
        let alpha0 = sphere.alpha;
        step_solo(&mut sphere, &w, &player, &mut rng);
        assert_eq!(sphere.alpha, alpha0);
    }

    /// The RNG-order witness (W4-d52 re-derivation): the dust-wired arm
    /// draws through the live pool. The oracle replays the EXACT draw
    /// sequence from the same seed: per tick, per dust, `NewDust`'s six
    /// default-block rolls (`Dust.cs:177-182,197` — the empty/low pool
    /// takes no pressure-band draws, ChildSafety is disabled), plus the
    /// type-6 tweak's one `Next(-10,6)` (`Dust.cs:221-226`) and the Water
    /// Sphere's `Next(5)` gate + conditional 4th dust. Any extra or
    /// reordered draw desynchronizes the probe.
    #[test]
    fn s1_d_3_s9_the_sphere_arm_draws_match_the_oracle() {
        let w = arena();
        let player = player_at(&w, 100.0 * 16.0, 110.0 * 16.0);
        let ctx = tr_core::particles::SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: glam::Vec2::ZERO,
            screen_size: glam::Vec2::new(w.width as f32 * TILE_PX, w.height as f32 * TILE_PX),
            max_dust_to_draw: 6000,
        };
        // One NewDust's six default-block draws (the pool stays under the
        // 50% pressure band for 100 ticks: <= 800 active slots). The
        // sphere boxes are 16x16 (`data.rs`); the Water Sphere's inset
        // dusts ride 12x12 (`:21637`'s width - 2*2).
        let new_dust_draws = |r: &mut UnifiedRandom, dust_type: i32, box_px: i32| {
            let n = box_px.max(5) - 4;
            r.next_max(n); // position X (`Dust.cs:177`)
            r.next_max(n); // position Y (`:178`)
            r.next_range(-20, 21);
            r.next_range(-20, 21);
            r.next_max(3);
            r.next_range(-20, 21);
            if dust_type == 6 {
                r.next_range(-10, 6); // the type-6 tweak (`Dust.cs:221-226`)
            }
        };
        for kind in [NpcKind::ChaosBall, NpcKind::BurningSphere, NpcKind::WaterSphere] {
            let mut rng = UnifiedRandom::new(123);
            let mut probe = UnifiedRandom::new(123);
            let mut dust = tr_core::particles::DustPool::new();
            let mut ball = Npc::new(kind, 80.0 * 16.0, 100.0 * 16.0, 1, 0.0);
            for tick in 0..100 {
                sphere_family_step(&mut ball, &w, &player, Style9Flags::default(), &mut rng, &mut dust, &ctx);
                // The oracle: the C#'s per-tick draw census.
                for _iter in 0..2 {
                    match kind {
                        NpcKind::ChaosBall => {
                            for _ in 0..2 {
                                new_dust_draws(&mut probe, 27, 16);
                            }
                        }
                        NpcKind::WaterSphere => {
                            for _ in 0..3 {
                                new_dust_draws(&mut probe, 172, 12);
                            }
                            if probe.next_max(5) == 0 {
                                new_dust_draws(&mut probe, 172, 12);
                            }
                        }
                        _ => new_dust_draws(&mut probe, 6, 16),
                    }
                }
                assert_eq!(rng.peek(), probe.peek(), "{kind:?} stream @{tick}");
            }
            assert_ne!(rng.peek(), UnifiedRandom::new(123).peek(), "{kind:?} the dust drew");
        }
    }

    /// W4-d52 — the post-spawn field mirror: replay the first tick's rolls
    /// from the same seed and assert slot 0's exact writes — the Chaos
    /// Ball's `:21623-21627` noGravity + *0.3 - v*0.2, the Water Sphere's
    /// `:21637-21642` inset box + *0.1 + v*0.5, the Burning Sphere's
    /// `:21667-21669` noGravity + per-axis *0.3 on top of the type-6
    /// tweak's Y overwrite (`Dust.cs:221-225`).
    #[test]
    fn w4_d52_sphere_dust_writes_the_post_fields() {
        let w = arena();
        let player = player_at(&w, 100.0 * 16.0, 110.0 * 16.0);
        let ctx = tr_core::particles::SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: glam::Vec2::ZERO,
            screen_size: glam::Vec2::new(w.width as f32 * TILE_PX, w.height as f32 * TILE_PX),
            max_dust_to_draw: 6000,
        };
        for kind in [NpcKind::ChaosBall, NpcKind::BurningSphere, NpcKind::WaterSphere] {
            let mut ball = Npc::new(kind, 80.0 * 16.0, 100.0 * 16.0, 1, 0.0);
            let mut rng = UnifiedRandom::new(7);
            let mut probe = UnifiedRandom::new(7);
            let mut dust = tr_core::particles::DustPool::new();
            // The spawn box reads the PRE-integration position.
            let (pre_x, pre_y) = (ball.x, ball.y);
            sphere_family_step(&mut ball, &w, &player, Style9Flags::default(), &mut rng, &mut dust, &ctx);
            // The launch velocity is dust-loop-constant (the integration
            // never re-aims).
            let (vx, vy) = (ball.vx, ball.vy);
            let (n, ty) = match kind {
                NpcKind::ChaosBall => (12, 27),
                NpcKind::WaterSphere => (8, 172),
                _ => (12, 6),
            };
            let px = probe.next_max(n);
            let py = probe.next_max(n);
            let rvx = probe.next_range(-20, 21) as f32;
            let rvy = probe.next_range(-20, 21) as f32;
            let _frame = probe.next_max(3);
            let rs = probe.next_range(-20, 21) as f32;
            let d = dust.slot(0);
            assert!(d.active, "{kind:?} slot 0 spawned");
            assert_eq!(d.dust_type, ty);
            match kind {
                NpcKind::ChaosBall => {
                    assert!(d.no_gravity);
                    assert_eq!(d.position.x, pre_x + px as f32 + 4.0);
                    assert_eq!(d.position.y, pre_y + 2.0 + py as f32 + 4.0);
                    assert_eq!(d.velocity.x, (rvx * 0.1 + vx * 0.2) * 0.3 - vx * 0.2);
                    assert_eq!(d.velocity.y, (rvy * 0.1 + vy * 0.2) * 0.3 - vy * 0.2);
                    assert_eq!(d.scale, (1.0 + rs * 0.01) * 1.3);
                }
                NpcKind::WaterSphere => {
                    assert!(d.no_gravity);
                    // Iteration 0: the num132/num133 offsets are zero.
                    assert_eq!(d.position.x, pre_x + 2.0 + px as f32 + 4.0);
                    assert_eq!(d.position.y, pre_y + 2.0 + py as f32 + 4.0);
                    assert_eq!(d.velocity.x, rvx * 0.1 * 0.1 + vx * 0.5);
                    assert_eq!(d.velocity.y, rvy * 0.1 * 0.1 + vy * 0.5);
                    assert_eq!(d.scale, (1.0 + rs * 0.01) * 1.2);
                }
                _ => {
                    let rt = probe.next_range(-10, 6) as f32;
                    assert!(d.no_gravity);
                    assert_eq!(d.velocity.x, (rvx * 0.1 + vx * 0.2) * 0.3 * 0.3);
                    assert_eq!(d.velocity.y, rt * 0.1 * 0.3, "the tweak's Y overwrite");
                    assert_eq!(d.scale, (1.0 + rs * 0.01) * 2.0 * 0.7);
                }
            }
        }
    }

    /// `NPC.cs:21576-21584` — the Vile Spits' `ai[0] == 2` 20-dust type-18
    /// burst: 20 `NewDust`s at the MOVED position (`y + 2`), each taking
    /// the six default-block rolls (type 18 has no per-type tweak), then
    /// `velocity *= 1.3`, `velocity += npc.velocity`, `noGravity = true`.
    /// 133 draws on the tick: the `:21575` case-4 pitch draw
    /// `Next(-10, 11)` first, then the 120 burst draws, plus the wired
    /// dust loop's 12.
    #[test]
    fn s9_the_vile_spit_burst_emits_twenty_type18_dusts() {
        let w = arena();
        let player = player_at(&w, 100.0 * 16.0, 110.0 * 16.0);
        let ctx = tr_core::particles::SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: glam::Vec2::ZERO,
            screen_size: glam::Vec2::new(w.width as f32 * TILE_PX, w.height as f32 * TILE_PX),
            max_dust_to_draw: 6000,
        };
        let mut rng = UnifiedRandom::new(5);
        let mut probe = UnifiedRandom::new(5);
        let mut dust = tr_core::particles::DustPool::new();
        let mut npc = Npc::new(NpcKind::VileSpit, 80.0 * 16.0, 100.0 * 16.0, 1, 0.0);
        npc.ai[0] = 1.0; // the next tick lands on == 2
        let (pre_x, pre_y) = (npc.x, npc.y);
        let (bw, _bh) = npc.size();
        let n = (bw as i32).max(5) - 4;
        let new_dust_draws = |r: &mut UnifiedRandom| {
            r.next_max(n);
            r.next_max(n);
            r.next_range(-20, 21);
            r.next_range(-20, 21);
            r.next_max(3);
            r.next_range(-20, 21);
        };
        sphere_family_step(
            &mut npc,
            &w,
            &player,
            Style9Flags::default(),
            &mut rng,
            &mut dust,
            &ctx,
        );
        // The 112/666 launch draws nothing (`:21502-21543` is Rand-free —
        // only 516's launch rolls); the `:21575` case-4 pitch draw follows
        // (after the double move, BEFORE the burst).
        let (vx, vy) = (npc.vx, npc.vy);
        let (mx, my) = (pre_x + vx, pre_y + vy); // the double move
        let _pitch = probe.next_range(-10, 11);
        let px = probe.next_max(n);
        let py = probe.next_max(n);
        let rvx = probe.next_range(-20, 21) as f32;
        let rvy = probe.next_range(-20, 21) as f32;
        let _frame = probe.next_max(3);
        let _rs = probe.next_range(-20, 21) as f32;
        let d = dust.slot(0);
        assert!(d.active, "the burst spawned slot 0");
        assert_eq!(d.dust_type, 18);
        assert!(d.no_gravity);
        assert_eq!(d.position.x, mx + px as f32 + 4.0);
        assert_eq!(d.position.y, my + 2.0 + py as f32 + 4.0);
        assert_eq!(d.velocity.x, rvx * 0.1 * 1.3 + vx);
        assert_eq!(d.velocity.y, rvy * 0.1 * 1.3 + vy);
        // The remaining 19 burst dusts, then the two-iteration dust loop.
        for _ in 0..19 {
            new_dust_draws(&mut probe);
        }
        for _iter in 0..2 {
            new_dust_draws(&mut probe);
        }
        assert_eq!(rng.peek(), probe.peek(), "133 draws on the burst tick");
        let type18 = dust
            .slots()
            .iter()
            .filter(|s| s.active && s.dust_type == 18)
            .count();
        assert_eq!(type18, 20 + 2, "20 burst + 2 loop dusts");
    }

    /// c1134 — `NPC.cs:94008` + `:93874-93891`: the Solar Flare's
    /// `noTileCollide = false` (`:15445`) movement is `UpdateCollision` →
    /// `Collision_MoveNormal` (`Collision.TileCollision(cPosition, velocity,
    /// cWidth, cHeight, fall, fall)`) → `Collision_MoveWhileDry`. A ceiling
    /// hit sets `Collision.up`, so `velocity.Y` snaps to `0.01f`
    /// (`:93876-93879`), the changed Y latches `collideY` (`:93884-93887`),
    /// and `position += velocity` moves by that 0.01 — not a 0-velocity
    /// row snap (the old axis-separated AABB stand-in). The latched
    /// collideY kills the flare on the next tick's self-strike
    /// (`:21497-21500`).
    #[test]
    fn c1134_solar_flare_ceiling_hit_uses_tile_collision_move_while_dry() {
        let mut w = arena(); // floor rows 120.., air above
        for x in 0..w.width {
            let i = w.index(x, 100);
            w.tiles[i] = Tile {
                kind: 1,
                ..Default::default()
            };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        w.compute_column_surface();
        // Player straight above the flare's centre x: the homing aim is (0, -1).
        let flare_x = 100.0 * 16.0;
        let player = player_at(
            &w,
            flare_x + 13.0 - crate::player::WIDTH as f32 / 2.0,
            10.0 * 16.0,
        );
        let mut npc = Npc::new(NpcKind::SolarFlare, flare_x, 101.0 * 16.0 + 2.0, 1, 0.0);
        assert_eq!(npc.size(), (26.0, 26.0));
        npc.target = 0; // not the 255 launch sentinel
        npc.ai[0] = 1.0; // skip the one-shot launch
        npc.vx = 0.0;
        npc.vy = -10.0;
        let mut rng = UnifiedRandom::new(0);
        step_solo(&mut npc, &w, &player, &mut rng);
        // Ceiling row 100 bottom = 101 * 16 = 1616; the body started at 1618.
        assert!(npc.collide_y, "the upward velocity clipped (old != 0.01)");
        assert!(!npc.collide_x);
        assert_eq!(
            npc.vy, 0.01,
            "Collision_MoveWhileDry's Collision.up snap (:93876-93879)"
        );
        assert!(
            (npc.y - (1618.0 + 0.01)).abs() < 1e-3,
            "position += velocity(0.01), not a row snap: y = {}",
            npc.y
        );
        // The latched collideY self-strikes on the next tick (:21497-21498).
        let mut rng2 = UnifiedRandom::new(0);
        step_solo(&mut npc, &w, &player, &mut rng2);
        assert_eq!(npc.hp, 0);
    }

    /// c1135 — `NPC.cs:21663-21666`: the else arm's `Lighting.AddLight(
    /// (int)((position.X + (float)(width / 2)) / 16f),
    /// (int)((position.Y + (float)(height / 2)) / 16f), 1f, 0.3f, 0.1f)`
    /// sits inside the 2-iteration dust loop. It is fed by the draw-side
    /// `npc_lights_a::npc_light_a` (site 4) and emitted TWICE per tick via
    /// `npc_light_a_emits`; the step itself draws no extra RNG for it.
    /// The C# AddLight runs inside `AI()` BEFORE the `position += velocity`
    /// integration (`NPC.cs:21665` vs `:91735-91737`), so the light tile is
    /// computed from the PRE-integration snapshot (`old_x`/`old_y`).
    #[test]
    fn c1135_burning_sphere_center_light_is_fed_twice() {
        let w = arena();
        let player = player_at(&w, 100.0 * 16.0, 110.0 * 16.0);
        let mut sphere = Npc::new(NpcKind::BurningSphere, 80.0 * 16.0, 100.0 * 16.0, 1, 0.0);
        let mut rng = UnifiedRandom::new(25);
        let before = rng.peek();
        let (pre_x, pre_y) = (sphere.x, sphere.y);
        step_solo(&mut sphere, &w, &player, &mut rng);
        assert_ne!(rng.peek(), before, "the dust loop drew");
        assert_ne!(
            (sphere.x, sphere.y),
            (pre_x, pre_y),
            "the post-AI integration moved the sphere"
        );
        let (sw, sh) = sphere.size();
        let expect: (i32, i32, [f32; 3]) = (
            ((pre_x + (sw as i32 / 2) as f32) / 16.0) as i32,
            ((pre_y + (sh as i32 / 2) as f32) / 16.0) as i32,
            [1.0, 0.3, 0.1],
        );
        assert_eq!(
            crate::npc_lights_a::npc_light_a(&sphere, &w, false),
            Some(expect),
            "the :21665 centre AddLight(1, 0.3, 0.1)"
        );
        assert_eq!(
            crate::npc_lights_a::npc_light_a_emits(NpcKind::BurningSphere),
            2,
            "the 2-iteration dust loop emits the light twice"
        );
        // The other style-9 kinds carry no light at this site.
        let ball = Npc::new(NpcKind::ChaosBall, 80.0 * 16.0, 100.0 * 16.0, 1, 0.0);
        assert_eq!(crate::npc_lights_a::npc_light_a(&ball, &w, false), None);
    }

    /// c11456/c11457 — the launch/homing directions use XNA's
    /// reciprocal-multiply normalize (`1f / (float)Math.Sqrt(x*x+y*y)`
    /// then multiply), not true division by the length.
    #[test]
    fn c11456_normalize_xna_is_reciprocal_multiply() {
        let (nx, ny) = normalize_xna(3.0, 4.0);
        let num = 1.0f32 / 5.0f32;
        assert_eq!((nx, ny), (3.0 * num, 4.0 * num));
        // Zero length → NaN (the callers' HasNaNs fallback handles it).
        let (zx, zy) = normalize_xna(0.0, 0.0);
        assert!(zx.is_nan() && zy.is_nan());
    }

    /// c11455/c11459/c11460/c11461/c11462/c11463 — type 516 is
    /// `noTileCollide = false` (`NPC.cs:15445`), so `UpdateCollision`
    /// re-probes `Collision_WaterCollision` and runs
    /// `Collision_MoveWhileWet` (`:93828-93845`, `:94068-94088`): in water
    /// the free axes move at `velocity * 0.5f` (`:6029`) while the collide
    /// latches stay clear; `Collision_MoveSlopesAndStairFall` and the
    /// `:91712-91715` X dead-band are part of the same tail.
    #[test]
    fn c11460_solar_flare_wet_uses_move_while_wet_and_slope_collision() {
        let mut w = arena();
        for x in 96..106 {
            for y in 99..104 {
                let i = w.index(x, y);
                w.tiles[i].liquid = 255;
            }
        }
        let flare_x = 100.0 * 16.0;
        let player = player_at(&w, 180.0 * 16.0, 100.0 * 16.0);
        let mut npc = Npc::new(NpcKind::SolarFlare, flare_x, 100.0 * 16.0, 1, 0.0);
        npc.target = 0; // not the 255 launch sentinel
        npc.ai[0] = 1.0; // skip the one-shot launch
        npc.vx = 4.0;
        npc.vy = 0.0;
        let mut rng = UnifiedRandom::new(0);
        step_solo(&mut npc, &w, &player, &mut rng);
        assert!(npc.wet, "the fresh water probe latched wet");
        assert!(!npc.collide_x && !npc.collide_y, "free axes are not clipped");
        let moved_x = npc.x - npc.old_x;
        let moved_y = npc.y - npc.old_y;
        assert!(
            (moved_x - npc.vx * 0.5).abs() < 1e-3,
            "MoveWhileWet halves the free X axis: moved {moved_x}, vx {}",
            npc.vx
        );
        assert!(
            (moved_y - npc.vy * 0.5).abs() < 1e-3,
            "MoveWhileWet halves the free Y axis: moved {moved_y}, vy {}",
            npc.vy
        );
        // The homing steer ran before the wet move.
        assert!(npc.vx > 4.0, "homing steer precedes the wet move");
    }
}
