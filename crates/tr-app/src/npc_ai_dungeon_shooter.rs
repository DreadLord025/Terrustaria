//! W4-d38 — the hardmode dungeon shooters' `AI_003_Fighters` shooter block
//! (`NPC.cs:59759-60483`) for the Paladin (290), the Skeleton Sniper (291),
//! the Tactical Skeleton (292) and the Skeleton Commando (293). The four are
//! EXCLUDED from the generic AI_003 walker by the `num107` default arm's
//! type chain (`:59001`) — this block IS their walk + fire.
//!
//! The stop-and-fire cycle (the martian-shooter seam's shape, extended with
//! the dungeon per-type rows):
//! * `ai[1]` counts down each tick (`:59776-59779`); a hit rests it at 30
//!   and clears the aim octant (`:59781-59787`, the one-tick `justHit`).
//! * `num162` the shot cooldown: 30 the Paladin, 200 the Sniper, 120 the
//!   Tactical, 90 the Commando (`:59837-59840`/`:59805-59816`); the fire
//!   lands at `ai[1] == num162 / 2` (`:59875`, `:59899`).
//! * the fire (`:59893-60310`): the aim from the body's centre (the Paladin
//!   10 px up, `:59979-59982`), the gravity lead `|dx| * 0.1` (0 for the
//!   Sniper/Tactical, `:60001-60005`), the per-type jitter, the speed
//!   `num164` (9 Paladin, 4 Commando, 11 default), the projectile + damage
//!   (`:60176-60205`), the spawn at centre + the scaled aim (`:60234-60235`),
//!   the Tactical's four-bolt volley (`:60251-60263`), then the aim octant
//!   on `ai[2]` (`:60287-60309`).
//! * the stop entry (`:60326-60406`): grounded + `ai[1] <= 0` + the player
//!   alive + CanHit + the jittered aim under 700 px → `vx *= 0.5`, the octant
//!   on `ai[2]`, `ai[1] = num162`.
//! * the sleep exit (`:60311-60315`) and the stop's X damp (`:60318`).
//!
//! RNG (the caller's `UpdateNPCs` stream, `Main.cs:17767`): the stop entry
//! draws two `Next(-40, 41)` (X then Y, `:60344-60345`); the fire draws the
//! per-type jitter — the Sniper two `Next(-40, 41) * 0.2` (`:60038-60039`),
//! the Paladin/Commando two `Next(-40, 41)` (`:60083-60087`), the Tactical
//! NONE in the aim but two per bolt ×4 in the volley (`:60259-60260`).
//!
//! The shared `AI_003_Fighters` phases around the shooter block are ported
//! here as well (the module was a stand-in that skipped them):
//! * the head (`:56498-56501` the `directionY` level-edge flip,
//!   `:57693-57702` the `flag6` sample, `:57797-57826` the idle/stuck
//!   `ai[3]` counter — 60 cap, 291-293 freeze while `ai[2] > 0`);
//! * the chase/despawn gate (`:58014-58080`);
//! * the `ai[2] <= 0` walk ladder (`:60407-60483`, 1f cap / 0.07 accel /
//!   0.8 grounded brake);
//! * the UNCONDITIONAL obstacle scan tail (`:60525-60992`: ground probe,
//!   step-up, `flag5` hop ladder), which runs every tick including while
//!   `ai[2] > 0` (`npc_ai_fighter_scan::fighter_obstacle_scan_g`, the
//!   shared fighter tail).
//!
//! Deliberate stand-ins (the `update_martian_shooter` precedent, recorded in
//! ANALYSIS): the ambient moan arms (`:58018`, `c1061`) ride the sim's
//! separate `fighter_walker_kind` pre-pass, which still excludes these four
//! (cross-file remainder); the expert-mode / type-586 hop
//! (`:60844-60897`) is the shared scan's documented skip; `confused`
//! (`:59888`) reads the buff engine's Confused (31).

use crate::npc::{Npc, NpcKind, GRAVITY, MAX_FALL};
use crate::player::Player;
use tr_core::{UnifiedRandom, World};

/// The per-type shooter row: (cooldown `num162`, speed `num164`, projectile
/// `num170`, damage `num169`, the centre-Y offset, the gravity-lead factor).
/// Citations are the C# per-type writes inside the block.
fn row(kind: NpcKind) -> (u32, f32, u16, i32, f32, f32) {
    match kind {
        // `:59837-59840` cd 30, `:59914-59917` speed 9, `:60181-60185`
        // proj 300 dmg 60, `:59979-59982` centre −10, `:60001-60002` lead 0.1.
        NpcKind::Paladin => (30, 9.0, 300, 60, -10.0, 0.1),
        // `:59805-59808` cd 200, speed 11 (default), `:60176-60180` proj 302
        // dmg 100, centre 0, `:60002-60005` lead 0.
        NpcKind::SkeletonSniper => (200, 11.0, 302, 100, 0.0, 0.0),
        // `:59809-59812` cd 120, speed 11, `:60201-60205` proj 180 dmg 50,
        // centre 0, lead 0.
        NpcKind::TacticalSkeleton => (120, 11.0, 180, 50, 0.0, 0.0),
        // `:59813-59816` cd 90, `:59918-59921` speed 4, `:60186-60190`
        // proj 303 dmg 60, centre 0, lead 0.1.
        NpcKind::SkeletonCommando => (90, 4.0, 303, 60, 0.0, 0.1),
        _ => unreachable!("the dungeon shooters only"),
    }
}

/// The aim octant the C# writes on `ai[2]` (`:60287-60309` / `:60381-60403`).
fn octant(ax: f32, ay: f32) -> f32 {
    if ay.abs() > ax.abs() * 2.0 {
        if ay > 0.0 { 1.0 } else { 5.0 }
    } else if ax.abs() > ay.abs() * 2.0 {
        3.0
    } else if ay > 0.0 {
        2.0
    } else {
        4.0
    }
}

/// One fixed step of `AI_003_Fighters` for the four dungeon shooters: the
/// shared head (the `directionY` level-edge flip, the `flag6` sample, the
/// idle/stuck `ai[3]` counter), the chase/despawn gate, the shooter block,
/// the `ai[2] <= 0` walk ladder, the unconditional obstacle scan tail and
/// the integration. The caller's `rng` is the `UpdateNPCs` stream.
pub fn dungeon_shooter_ai(npc: &mut Npc, world: &World, player: &Player, rng: &mut UnifiedRandom) {
    let (w, h) = npc.size();
    // `:56498-56501` — `AI_003_Fighters`' head: the player's bottom edge
    // exactly level with the body flips `directionY` up.
    crate::npc_ai_fighter_scan::fighter_head_direction_y(npc, player.y + player.height);
    // `:57693-57702` — `flag6` (`vx == 0 && !justHit`) sampled at the AI
    // head, before the ladder / shooter block write `vx`.
    let flag6 = npc.vx == 0.0 && !npc.just_hit;
    // `:57797-57826` — the shared idle/stuck counter (60 cap; the
    // `:57759-57795` `flag10` switch freezes 291-293 while `ai[2] > 0`,
    // 290 ticks every tick). The port's preamble stamped `old_x = x` before
    // dispatch (`npc.rs:13139`), so the previous tick's pre-move x is
    // recovered as `x - vx`: `walker_integrate` leaves `x = prev + vx`
    // when it moved the body and zeroes `vx` with `x` untouched when the
    // X step collided.
    let player_intersects = npc.x < player.x + player.width
        && npc.x + w > player.x
        && npc.y < player.y + player.height
        && npc.y + h > player.y;
    npc.ai[3] = crate::ambient_sound::fighter_idle_counter(
        npc.kind.cs_id() as i32,
        npc.ai[2],
        npc.ai[3],
        npc.vx,
        npc.vy,
        npc.facing,
        npc.x,
        npc.x - npc.vx,
        npc.just_hit,
        player_intersects,
    );
    // `:58014-58080` — the chase gate / discouraged wander (the
    // `:58016-58046` moan arms are the sim's separate moan pre-pass).
    let id = npc.kind.cs_id();
    if npc.ai[3] < 60.0 && crate::npc_ai::fighters_not_discouraged(npc, world) {
        let cand = crate::npc_target::session_candidate_for(player, npc.kind);
        crate::npc_target::target_closest(npc, world, &[cand], true, 3, 0);
        // `:58048-58051` — the directionY re-check.
        if npc.direction_y > 0 && player.center().1 <= npc.y + h {
            npc.direction_y = -1;
        }
    } else if !(npc.ai[2] > 0.0) || !crate::npc_ai_style3::can_be_busy_with_action(id) {
        // `:58055-58058` — the daytime flee-despawn (`Main.IsItDay()` is
        // false on a remix world regardless of the clock).
        let is_it_day = world.day_time && !world.seeds.contains(tr_core::seeds::SeedFlags::REMIX);
        if is_it_day && ((npc.y / 16.0) as f64) < world.world_surface && id != 624 && id != 631 {
            npc.encourage_despawn(10);
        }
        // `:58059-58075` — the stationary wander-flip (two-tick cadence).
        if npc.vx == 0.0 {
            if npc.vy == 0.0 {
                npc.ai[0] += 1.0;
                if npc.ai[0] >= 2.0 {
                    npc.facing *= -1;
                    npc.sprite_dir = npc.facing;
                    npc.ai[0] = 0.0;
                }
            }
        } else {
            npc.ai[0] = 0.0;
        }
        // `:58076-58079` — a zero direction snaps to +1.
        if npc.facing == 0 {
            npc.facing = 1;
        }
    }
    let (cooldown, speed, proj, dmg, cy_off, lead) = row(npc.kind);
    // `:60241-60244` — the Paladin's projectile damage is difficulty-remapped
    // (Classic 60, Expert/Master 45); 291/292/293 stay flat.
    let dmg = if npc.kind == NpcKind::Paladin {
        crate::npc_ai_style37::attack_damage_for_projectiles(
            npc.difficulty,
            dmg as f32,
            dmg as f32 * 0.75,
        )
    } else {
        dmg
    };
    let (cx, cy) = (npc.x + w * 0.5, npc.y + h * 0.5);
    let (pcx, pcy) = player.center();
    // `:59776-59779` — the cooldown counts down.
    if npc.ai[1] > 0.0 {
        npc.ai[1] -= 1.0;
    }
    // `:59781-59787` — a hit rests the cycle at 30 and clears the octant
    // (the ONE-TICK `justHit`, not the whole hurt cooldown).
    if npc.just_hit {
        npc.ai[1] = 30.0;
        npc.ai[2] = 0.0;
        npc.net_update = true;
    }
    // `:59888-59892` — Confused (31) zeroes the cycle.
    if npc.buffs.find_buff_index(31).is_some() {
        npc.ai[1] = 0.0;
        npc.ai[2] = 0.0;
    }
    let num163 = (cooldown / 2) as f32;
    if npc.ai[2] > 0.0 {
        // `:59895` — `if (flag18) TargetClosest()`: `flag18 = type == 426`
        // (`:59762`) is false for these four; the facing update is the
        // chase gate's `:58047` TargetClosest above.
        // `:59899` — the fire at the half-cooldown.
        if npc.ai[1] == num163 {
            // `:59970` — the aim origin: the body's centre (the Paladin 10 up).
            let mut sx = cx;
            let mut sy = cy + cy_off;
            // `:60001-60002` — the raw aim + the gravity lead.
            let mut ax = pcx - sx;
            let lead_y = ax.abs() * lead;
            let mut ay = pcy - sy - lead_y;
            // `:60036-60087` — the per-type aim jitter.
            match npc.kind {
                NpcKind::SkeletonSniper => {
                    // `:60036-60039` — ±40 × 0.2 on each axis.
                    ax += rng.next_range(-40, 41) as f32 * 0.2;
                    ay += rng.next_range(-40, 41) as f32 * 0.2;
                }
                NpcKind::TacticalSkeleton => {
                    // `:60083` — the Tactical's aim carries NO jitter (the
                    // volley below jitters each bolt instead).
                }
                _ => {
                    // `:60083-60087` — the Paladin/Commando ±40 on each axis.
                    ax += rng.next_range(-40, 41) as f32;
                    ay += rng.next_range(-40, 41) as f32;
                }
            }
            // `:60088-60092` — the speed scale over the aim length.
            let inv = speed / (ax * ax + ay * ay).sqrt();
            ax *= inv;
            ay *= inv;
            // `:60234-60235` — the spawn point: the origin + the scaled aim.
            sx += ax;
            sy += ay;
            npc.net_update = true;
            // `:60249-60286` — the spawn. The Tactical fires four bolts, each
            // re-aimed from the (already shifted) spawn point with its own
            // ±40 jitter at speed 12 (`:60251-60263`); the others fire one.
            // The C# octant below reads `num166/num168` AFTER this block, so
            // for the Tactical it is the LAST bolt's jittered direction
            // (`:60255-60262` mutate them in place).
            let mut oct_ax = ax;
            let mut oct_ay = ay;
            if npc.kind == NpcKind::TacticalSkeleton {
                for _ in 0..4 {
                    let mut bx = pcx - sx;
                    let mut by = pcy - sy;
                    let b_inv = 12.0 / (bx * bx + by * by).sqrt();
                    bx += rng.next_range(-40, 41) as f32;
                    by += rng.next_range(-40, 41) as f32;
                    bx *= b_inv;
                    by *= b_inv;
                    oct_ax = bx;
                    oct_ay = by;
                    npc.wants_hostile_shot.push((proj, sx, sy, bx, by, dmg));
                }
            } else {
                npc.wants_hostile_shot.push((proj, sx, sy, ax, ay, dmg));
            }
            // `:60287-60309` — the aim octant on ai[2] (the last-written aim).
            npc.ai[2] = octant(oct_ax, oct_ay);
        }
        // `:60311-60315` — the sleep exit: airborne or the timer expired.
        if npc.vy != 0.0 || npc.ai[1] <= 0.0 {
            npc.ai[2] = 0.0;
            npc.ai[1] = 0.0;
        } else {
            // `:60318-60319` — the stop's X damp + the sprite lockstep.
            npc.vx *= 0.9;
            npc.sprite_dir = npc.facing;
        }
    }
    // `:60326-60406` — the stop entry: grounded, the timer idle, the player
    // alive, CanHit, the jittered aim under 700 px.
    if npc.ai[2] <= 0.0 && npc.vy == 0.0 && npc.ai[1] <= 0.0 && !player.dead {
        let mut can_hit = crate::projectile::can_hit(
            world, npc.x, npc.y, w, h, player.x, player.y,
            crate::player::WIDTH, crate::player::HEIGHT,
        );
        // `:60333-60336` — the target must be stealthed (`stealth != 0`) or
        // mid-item-use (`itemAnimation != 0`); otherwise CanHit is overridden.
        if player.stealth == 0.0 && !player.item_animation_active {
            can_hit = false;
        }
        if can_hit {
            let mut ax = pcx - cx;
            let lead_y = ax.abs() * 0.1;
            let mut ay = pcy - cy - lead_y;
            // `:60344-60345` — the two Next(-40, 41) draws (X then Y).
            ax += rng.next_range(-40, 41) as f32;
            ay += rng.next_range(-40, 41) as f32;
            let len = (ax * ax + ay * ay).sqrt();
            // `:60347` — num179 = 700 for these four.
            if len < 700.0 {
                npc.net_update = true;
                npc.vx *= 0.5;
                npc.ai[1] = cooldown as f32;
                npc.ai[2] = octant(ax, ay);
            }
        }
    }
    // `:60407-60483` — the `AI_003_Fighters` walk ladder (inside the
    // shooter block, gated only on `ai[2] <= 0`: `flag17` is false for
    // these four and no type row of the ladder names them). It runs every
    // tick including the discouraged arm; 1f cap, 0.07 accel, 0.8 grounded
    // brake.
    if npc.ai[2] <= 0.0 {
        if npc.vx < -1.0 || npc.vx > 1.0 {
            // `velocity *= 0.8f` while grounded (`velocity.Y == 0f`).
            if npc.vy == 0.0 {
                npc.vx *= 0.8;
            }
        } else if npc.vx < 1.0 && npc.facing == 1 {
            npc.vx += 0.07;
            if npc.vx > 1.0 {
                npc.vx = 1.0;
            }
        } else if npc.vx > -1.0 && npc.facing == -1 {
            npc.vx -= 0.07;
            if npc.vx < -1.0 {
                npc.vx = -1.0;
            }
        }
    }
    // `:60525-60992` — the UNCONDITIONAL `AI_003_Fighters` tail: the
    // `flag5` ground probe, the 1-tile step-up assist and the probe hop
    // ladder. It sits OUTSIDE the `ai[2]` gate and runs every tick,
    // including while the shooter is stopped/aiming: on the stop tick
    // `velocity.X *= 0.5` (`:60375`) with `spriteDirection == direction`
    // still enters the ladder (`:60790`) and can hop a wall.
    // `flag8` is false for 290-293 (`:57749-57752` lists all four); the
    // `flag` hop flag belongs to the scarecrow 305-309 arm only.
    let _ = crate::npc_ai_fighter_scan::fighter_obstacle_scan_g(
        npc,
        world,
        rng,
        crate::npc_ai_fighter_scan::fighter_flag8(id),
        false,
        flag6,
        60.0,
        player.center(),
    );
    // The post-`AI()` gravity + collision integration (`NPC.cs`'s
    // `UpdateNPC` tail). The scan owns the hop ladder, so the X clamp must
    // never hop: `on_ground = false` routes a blocked step through the
    // `vx = 0` clamp (`Collision_MoveWhileDry`, `NPC.cs:93874-93891`); the
    // Y move restores the ground contact in the same call.
    let params = crate::npc_ai::WalkerParams {
        speed: 1.0,
        jump: -6.0,
        aggro_x: 0.0,
        aggro_y: 0.0,
    };
    npc.on_ground = false;
    crate::npc_ai::walker_integrate(npc, world, params, GRAVITY, MAX_FALL);
}

#[cfg(test)]
mod tests {
    //! W4-d38 — tests-as-code, WRITTEN NOT RUN (code-only mode). Every
    //! constant pins to its C# literal (`NPC.cs:59759-60483`).
    use super::*;
    use crate::npc::Npc;
    use tr_core::tile::{Tile, FLAG_ACTIVE};
    use tr_core::TILE_PX;

    fn ground() -> World {
        let mut w = World::new("t".into(), 200, 80);
        for x in 0..200 {
            for y in 40..80 {
                let i = w.index(x, y);
                w.tiles[i] = Tile { kind: 1, ..Default::default() };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w.compute_column_surface();
        w
    }

    /// The four shooters' per-type rows (cooldown, speed, projectile, damage).
    #[test]
    fn w4_d38_the_dungeon_shooter_rows() {
        assert_eq!(row(NpcKind::Paladin), (30, 9.0, 300, 60, -10.0, 0.1));
        assert_eq!(row(NpcKind::SkeletonSniper), (200, 11.0, 302, 100, 0.0, 0.0));
        assert_eq!(row(NpcKind::TacticalSkeleton), (120, 11.0, 180, 50, 0.0, 0.0));
        assert_eq!(row(NpcKind::SkeletonCommando), (90, 4.0, 303, 60, 0.0, 0.1));
    }

    /// The Tactical's fire draws EIGHT Next(-40, 41) (two per bolt ×4) and
    /// spawns four 180 bolts at 50 damage (`NPC.cs:60251-60263`).
    #[test]
    fn w4_d38_the_tactical_volley_draws_eight_jitters() {
        let w = ground();
        let mut player = Player::spawn(&w);
        for _ in 0..120 {
            player.update(&w, crate::player::PlayerInput::default());
        }
        let mut n = Npc::new(NpcKind::TacticalSkeleton, player.x - 200.0, 40.0 * TILE_PX - 40.0, 1, 0.0);
        n.on_ground = true;
        // Arm the fire: ai[2] > 0 and ai[1] one ABOVE the half-cooldown —
        // `:59776-59779` decrements FIRST, so ai[1] == num163 (60) on the
        // fire test (`:59899`) needs 61 before the tick.
        n.ai[2] = 3.0;
        n.ai[1] = 61.0;
        let mut rng = UnifiedRandom::new(11);
        let mut witness = UnifiedRandom::new(11);
        for _ in 0..8 {
            let _ = witness.next_range(-40, 41);
        }
        dungeon_shooter_ai(&mut n, &w, &player, &mut rng);
        assert_eq!(rng.peek(), witness.peek(), "the eight volley jitters");
        assert_eq!(n.wants_hostile_shot.len(), 4, "four bolts");
        for &(kind, _, _, _, _, dmg) in &n.wants_hostile_shot {
            assert_eq!(kind, 180);
            assert_eq!(dmg, 50);
        }
    }

    /// F102 c1062 — the `AI_003_Fighters` idle/stuck counter
    /// (`NPC.cs:57797-57826`) is ticked at the head for 290-293: 291-293
    /// freeze while `ai[2] > 0` (`flag10`, `:57768-57770`), the Paladin 290
    /// ticks every tick; an idle body (same X) increments, a moving one
    /// (`|vx| > 0.9`) decrements.
    #[test]
    fn c1062_idle_counter_ticks_and_freezes_per_type() {
        let w = ground();
        let mut player = Player::spawn(&w);
        for _ in 0..120 {
            player.update(&w, crate::player::PlayerInput::default());
        }
        player.x = 800.0;
        player.y = 40.0 * TILE_PX - crate::player::HEIGHT;
        player.stealth = 0.0;
        player.item_animation_active = false;
        let px = player.x;
        // 291 (`flag10`): ai[2] > 0 freezes the counter at the head read (the
        // sleep exit clears ai[2] later in the same tick).
        let mut sniper =
            Npc::new(NpcKind::SkeletonSniper, px - 200.0, 40.0 * TILE_PX - 40.0, 1, 0.0);
        sniper.on_ground = true;
        sniper.ai[2] = 3.0;
        sniper.ai[3] = 10.0;
        dungeon_shooter_ai(&mut sniper, &w, &player, &mut UnifiedRandom::new(1));
        assert_eq!(sniper.ai[3], 10.0, "291-293 freeze while ai[2] > 0");
        // 290 is not in the flag10 list: it ticks even with ai[2] > 0.
        let mut paladin =
            Npc::new(NpcKind::Paladin, px - 200.0, 40.0 * TILE_PX - 62.0, 1, 0.0);
        paladin.on_ground = true;
        paladin.ai[2] = 3.0;
        paladin.ai[3] = 10.0;
        dungeon_shooter_ai(&mut paladin, &w, &player, &mut UnifiedRandom::new(1));
        assert_eq!(paladin.ai[3], 11.0, "290 ticks every tick");
        // Idle (vx == 0): ai[3]++.
        let mut idle =
            Npc::new(NpcKind::SkeletonCommando, px - 200.0, 40.0 * TILE_PX - 40.0, 1, 0.0);
        idle.on_ground = true;
        idle.ai[3] = 10.0;
        dungeon_shooter_ai(&mut idle, &w, &player, &mut UnifiedRandom::new(1));
        assert_eq!(idle.ai[3], 11.0, "an idle body increments the counter");
        // Moving (|vx| > 0.9, with the facing): ai[3]--.
        let mut moving =
            Npc::new(NpcKind::SkeletonCommando, px - 200.0, 40.0 * TILE_PX - 40.0, 1, 0.0);
        moving.on_ground = true;
        moving.facing = 1;
        moving.sprite_dir = 1;
        moving.vx = 0.95;
        moving.ai[3] = 10.0;
        dungeon_shooter_ai(&mut moving, &w, &player, &mut UnifiedRandom::new(1));
        assert_eq!(moving.ai[3], 9.0, "a moving body decrements the counter");
    }

    /// F102 c1062 — the `AI_003_Fighters` walk ladder (`NPC.cs:60407-60483`):
    /// 290-293 accelerate 0.07/tick toward the 1f cap and brake ×0.8 when
    /// over the cap while grounded (no direct ±1 snap).
    #[test]
    fn c1062_walk_ladder_accelerates_and_brakes() {
        let w = ground();
        let mut player = Player::spawn(&w);
        for _ in 0..120 {
            player.update(&w, crate::player::PlayerInput::default());
        }
        player.stealth = 0.0;
        player.item_animation_active = false;
        player.x = 800.0;
        player.y = 40.0 * TILE_PX - crate::player::HEIGHT;
        let px = player.x;
        // One acceleration tick: 0 -> 0.07.
        let mut n =
            Npc::new(NpcKind::SkeletonCommando, px - 200.0, 40.0 * TILE_PX - 40.0, 1, 0.0);
        n.on_ground = true;
        dungeon_shooter_ai(&mut n, &w, &player, &mut UnifiedRandom::new(1));
        assert!((n.vx - 0.07).abs() < 1e-6, "vx 0 -> 0.07, got {}", n.vx);
        // Over the cap while grounded: velocity.X *= 0.8.
        let mut fast =
            Npc::new(NpcKind::SkeletonCommando, px - 200.0, 40.0 * TILE_PX - 40.0, 1, 0.0);
        fast.on_ground = true;
        fast.vx = 1.5;
        fast.vy = 0.0;
        dungeon_shooter_ai(&mut fast, &w, &player, &mut UnifiedRandom::new(1));
        assert!((fast.vx - 1.2).abs() < 1e-6, "1.5 * 0.8 = 1.2, got {}", fast.vx);
        // Near the cap: 0.95 + 0.07 clamps to 1.0.
        let mut near =
            Npc::new(NpcKind::SkeletonCommando, px - 200.0, 40.0 * TILE_PX - 40.0, 1, 0.0);
        near.on_ground = true;
        near.vx = 0.95;
        dungeon_shooter_ai(&mut near, &w, &player, &mut UnifiedRandom::new(1));
        assert_eq!(near.vx, 1.0, "the 1f cap");
    }

    /// F102 c1062 — the obstacle scan tail (`NPC.cs:60525-60992`) runs
    /// unconditionally, including while `ai[2] > 0` (stop/aim): a stopped
    /// shooter with residual velocity into a wall takes the `:60820` -6 hop.
    #[test]
    fn c1062_obstacle_tail_runs_during_the_stop_state() {
        let mut w = ground();
        let mut player = Player::spawn(&w);
        for _ in 0..120 {
            player.update(&w, crate::player::PlayerInput::default());
        }
        // The one-tile wall at the ahead-probe cell: the commando (18 wide)
        // at x = 346 probes centre 355 + 15 = 370 -> col 23; feet row
        // (640 - 15) / 16 = 39 -> the wall sits at row 38 (clear of the
        // body's right edge 364).
        let i = w.index(23, 38);
        w.tiles[i] = Tile { kind: 1, ..Default::default() };
        w.tiles[i].flags |= FLAG_ACTIVE;
        player.x = 1000.0;
        player.y = 40.0 * TILE_PX - crate::player::HEIGHT;
        let mut n = Npc::new(NpcKind::SkeletonCommando, 346.0, 40.0 * TILE_PX - 40.0, 1, 0.0);
        n.hp = n.max_hp;
        n.on_ground = true;
        n.facing = 1;
        n.sprite_dir = 1;
        n.vx = 0.8;
        n.vy = 0.0;
        n.ai[2] = 3.0; // aiming/stopped: the walk ladder is gated off
        n.ai[1] = 10.0;
        dungeon_shooter_ai(&mut n, &w, &player, &mut UnifiedRandom::new(1));
        assert!(n.vy < -1.0, "the -6 wall hop ran during the stop state: {}", n.vy);
        assert!(n.y < 40.0 * TILE_PX - 40.0, "the hop lifted the body");
        assert!(n.net_update);
    }
}
