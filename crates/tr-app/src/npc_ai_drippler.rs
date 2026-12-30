//! S1-D-3z (zombie fighter audit) — the Drippler's (490) aiStyle-22
//! machine: `NPC.AI()`'s `else if (this.aiStyle == 22)` arm
//! (`NPC.cs:24818-25402`) with the type-490 branches. The Poltergeist
//! (330) rides the SAME arm through `npc_ai_poltergeist.rs` (S1-F-13b2
//! slice C) — that machine stays byte-identical; this module carries the
//! 490 rows:
//! - the DAY flee gate (`:24830-24833` — `type == 490 && Main.dayTime`),
//! - the dwell anchor / −200 dash (`:24874-24940` — the generic rows:
//!   `ai[2]++` and `ai[2] += 1` in the dash, NOT the 330's 0.1 creep),
//! - the distance-scaled floor probe (`:25125-25138` — `num294 = 4 +
//!   min(dist/70, 8)`),
//! - the 0.03 gravity / 0.75 cap (`:25217-25224`) and the −0.075 rise
//!   brake / −0.75 floor (`:25251-25261`),
//! - the X cap 1.5 (`:25312-25315`) and the Y cap 1 (`:25369`).
//!
//! `SetDefaults` (`NPC.cs:14658-14671`): noGravity, 28x30, aiStyle 22,
//! dmg 28, def 14, 50 HP, kb 0.6, NPCHit19/NPCDeath22, value 150. Unlike
//! the Poltergeist, 490 carries NO `noTileCollide` — the body integrates
//! WITH tile collision (the golem-body shape, `npc.rs:14302-14326`), and
//! the `collideX`/`collideY` bounces (`:25279-25302`) are live.
//!
//! RNG: the machine's only draw is the flee branch's
//! `Main.rand.Next(-1, 2) * 1.5f` when `velocity.X == 0f`
//! (`:24868-24872`) — the caller's `UpdateNPCs` stream
//! (`Main.cs:17767`), exactly once per such tick (the poltergeist
//! precedent). The dwell/dash/probe/approach tails draw nothing.
//!
//! Deliberate stand-ins (house pattern, recorded in ANALYSIS):
//! - `npcTypeNoAggro` (`:25165-25181`) is constant-false in the port —
//!   the directionY re-pick scan never runs (`npc_target.rs`).
//! - `flag30`'s setters are the 316 arm and the 169/268 roof scan; the
//!   `ai[2] >= 30 && num291 == 16` test (`:24895`) is dead C# (num291 is
//!   40 there). For 490 `flag30` is constant-false, so `:25198-25206`
//!   never fires and is not carried.
//! - `flag36` (`AI_GlobalFiringDistanceCheck`, `:24947`) feeds only the
//!   122/268 shot arms — a pure no-op for 490, dropped.
//! - The tile-collision tail rides `crate::collision::tile_collision` with
//!   `fallThrough`/`fall2` both TRUE: `Collision_DecideFallThroughPlatforms`
//!   returns true for this body twice over (`NPC.cs:94231-94234` aiStyle 22,
//!   `:94299-94302` type 490), and `Collision_MoveNormal` forwards it to BOTH
//!   arguments (`:94008`), so wood platforms are fallen through, not floors.
//!   The slope/stair passes ride the shared helpers in this tail:
//!   `walk_down_slope` (`:93807`, `:94625-94633`) and `slope_collision`
//!   plus the `gfx_off_y`/`step_speed` stair response (`:93855-93857`,
//!   `:93964-93984`). The conveyor test stays absent (`ConveyorBeltCollision`
//!   is false for 490 — `NPCID.cs:4793`).
//! - The target reads (`Main.player[this.target]`) ride the single
//!   session player (the `npc_ai_unicorn.rs:74` stand-in), except a
//!   still-255 target: the day flee branch never runs `TargetClosest`, so
//!   `target` stays 255 for the whole day and reads the blank
//!   `Main.player[255]` slot (`new Player()`: 20x42 at (0,0), Center
//!   (10,21), Top.Y 0 — `Main.cs:6986-6990`, `Player.cs:56763-56766`).

use crate::npc::{Npc, NpcKind};
use crate::player::Player;
use tr_core::{UnifiedRandom, World, TILE_PX};

/// `NPC.TargetClosest()` (`NPC.cs:78605-78619`) through the shared
/// selection (`npc_target.rs`) — the single session player as slot 0,
/// the stock aggro/no-aggro/tank values (the S1-D-3p convention, the
/// poltergeist module's twin).
fn target_closest(npc: &mut Npc, world: &World, player: &Player) {
    let cand = crate::npc_target::session_candidate_for(player, npc.kind);
    // The `EverLastingTicker` stamp's only reader is the unported
    // target-line fade — 0 until the caller migration (S1-D-3p).
    crate::npc_target::target_closest(npc, world, &[cand], true, 22, 0);
}

/// One fixed step of the Drippler (type 490) through the aiStyle-22 arm
/// (`NPC.cs:24818-25402`), ending with the tile-collision integration
/// (`UpdateCollision`, `:93805-93863` — 490 has no `noTileCollide`). The
/// caller's `rng` is the `UpdateNPCs` stream; the machine draws from it
/// only on a flee tick with `velocity.X == 0f` (`:24870`).
pub fn drippler_ai(npc: &mut Npc, world: &World, player: &Player, rng: &mut UnifiedRandom) {
    debug_assert_eq!(npc.kind, NpcKind::Drippler);
    let (w, h) = npc.size();
    // `:24830-24833` — flag31: the Drippler flees by day. (flag30 is
    // constant-false for 490 — see the module note.)
    let flee = world.day_time;
    // `:24834-24837` — `justHit` resets the dwell/dash counter. The
    // one-tick `Npc::just_hit` is the exact primitive (`NPC.cs:82258` arms
    // it, the `:91624` tail clears it) — not the ~11-tick `hurt_cd`.
    if npc.just_hit {
        npc.ai[2] = 0.0;
    }
    if flee {
        // `:24866-24873` — the flee drift: one `Next(-1, 2)` draw ONLY
        // while the body is parked; the C# arms `netUpdate` with it.
        if npc.vx == 0.0 {
            npc.vx = rng.next_range(-1, 2) as f32 * 1.5;
            npc.net_update = true;
        }
    } else if npc.ai[2] >= 0.0 {
        // `:24874-24916` — the dwell anchor: while the body holds the
        // ±16 px X / ±40 px Y window around `ai[0..1]` (or drifts back
        // against its facing), `ai[2]` counts up; at 60 the ghost flips
        // into the −200 dash. Outside the window the anchor re-latches.
        let mut num291 = 16.0;
        let mut near_x = false;
        let mut near_y = false;
        if npc.x > npc.ai[0] - num291 && npc.x < npc.ai[0] + num291 {
            near_x = true;
        } else if (npc.vx < 0.0 && npc.facing > 0) || (npc.vx > 0.0 && npc.facing < 0) {
            near_x = true;
        }
        num291 += 24.0;
        if npc.y > npc.ai[1] - num291 && npc.y < npc.ai[1] + num291 {
            near_y = true;
        }
        if near_x && near_y {
            npc.ai[2] += 1.0;
            // `:24895-24898`'s `ai[2] >= 30 && num291 == 16` is dead C#
            // (num291 is 40 here) — not carried.
            if npc.ai[2] >= 60.0 {
                // `:24899-24906`.
                npc.ai[2] = -200.0;
                npc.facing *= -1;
                npc.vx *= -1.0;
                npc.collide_x = false;
                npc.net_update = true;
            }
        } else {
            // `:24908-24914`.
            npc.ai[0] = npc.x;
            npc.ai[1] = npc.y;
            npc.ai[2] = 0.0;
            npc.net_update = true;
        }
        // `:24915`.
        target_closest(npc, world, player);
    } else {
        // `:24922-24940` — the dash: the GENERIC row creeps `ai[2]` at 1
        // (the 0.1 is the 330's, `:24924-24927`), and the facing points
        // AWAY from the player (`:24932-24939`).
        npc.ai[2] += 1.0;
        let (pcx, _) = player.center();
        let (cx, _) = npc.center();
        npc.facing = if pcx > cx { -1 } else { 1 };
    }
    // `:24941-24942` — the floor-probe coords: two tiles ahead of the
    // centre, at the body's bottom row.
    let num292 = ((npc.x + w * 0.5) / TILE_PX) as i32 + npc.facing * 2;
    let num293 = ((npc.y + h) / TILE_PX) as i32;
    let mut fall = true; // flag34
    let mut near_floor = false; // flag35
    // `:24945` + `:25125-25138` — num294: the 490 row is 4 plus the
    // distance-scaled reach (dist/70 capped at 8, truncated to int).
    let mut num294 = 4;
    // `:25125-25138` — `Main.player[target]`. A still-255 target (the day
    // flee branch never runs `TargetClosest`) reads the blank slot: Center
    // (10,21), Top.Y 0.
    let (tgt_cx, tgt_cy, tgt_top) = if npc.target == 255 {
        (10.0f32, 21.0f32, 0.0f32)
    } else {
        let (pcx, pcy) = player.center();
        (pcx, pcy, player.y)
    };
    if npc.target >= 0 {
        let (cx, cy) = npc.center();
        let mut num316 =
            ((tgt_cx - cx) * (tgt_cx - cx) + (tgt_cy - cy) * (tgt_cy - cy)).sqrt() / 70.0;
        if num316 > 8.0 {
            num316 = 8.0;
        }
        num294 += num316 as i32;
    }
    // `:25139-25164` — the floor scan: at or below the player's top edge,
    // probe num294 rows down the ahead column; a solid/liquid cell kills
    // the fall, and one within the first two rows arms the rise brake.
    // (The 330 skip-floor branch `:25141-25144` is the poltergeist's.)
    if npc.y + h > tgt_top {
        for num317 in num293..num293 + num294 {
            let t = world.tile(num292, num317);
            let blocked = t.is_some_and(|t| {
                (t.active()
                    && t.flags & tr_core::tile::FLAG_INACTIVE == 0
                    && tr_core::tiledata::TILE_SOLID.has(t.kind))
                    || t.liquid > 0
            });
            if blocked {
                if num317 <= num293 + 1 {
                    near_floor = true;
                }
                fall = false;
                break;
            }
        }
    }
    // `:25165-25181` — the npcTypeNoAggro directionY re-pick: constant-
    // false in the port (module docs), never runs.
    // `:25182-25197` — the 169/268 roof scan: not 490.
    // `:25198-25206` — flag30: constant-false for 490 (module docs).
    // `:25207-25240` — the gravity arm: the 490 row (+0.03, cap 0.75).
    if fall {
        npc.vy += 0.03;
        if npc.vy > 0.75 {
            npc.vy = 0.75;
        }
    } else {
        // `:25251-25261` — the 490 rise brake: −0.075 while rising
        // against the vertical facing OR near the floor, the −0.75 cap.
        if (npc.direction_y < 0 && npc.vy > 0.0) || near_floor {
            npc.vy -= 0.075;
        }
        if npc.vy < -0.75 {
            npc.vy = -0.75;
        }
        // `:25266-25269` — the shared −4 floor (unreachable under the
        // 490 cap, kept verbatim).
        if npc.vy < -4.0 {
            npc.vy = -4.0;
        }
    }
    // `:25279-25302` — the collision bounces. 490 HAS tile collision (no
    // `noTileCollide`), so these are live: the previous tick's integration
    // set the flags (the tail below).
    if npc.collide_x {
        npc.vx = npc.old_vx * -0.4;
        if npc.facing == -1 && npc.vx > 0.0 && npc.vx < 1.0 {
            npc.vx = 1.0;
        }
        if npc.facing == 1 && npc.vx < 0.0 && npc.vx > -1.0 {
            npc.vx = -1.0;
        }
    }
    if npc.collide_y {
        npc.vy = npc.old_vy * -0.25;
        if npc.vy > 0.0 && npc.vy < 1.0 {
            npc.vy = 1.0;
        }
        if npc.vy < 0.0 && npc.vy > -1.0 {
            npc.vy = -1.0;
        }
    }
    // `:25303-25315` — num320: the 490 X cap is 1.5. (The 330 block
    // `:25316-25336` — alpha 0, cap 4, TargetClosest/EncourageDespawn,
    // the 0.9 damping — is the poltergeist's, not carried.)
    let max_x = 1.5;
    // `:25337-25368` — the X approach (0.1 accel, the 0.1 double-add
    // past the far cap, the 0.05 near-zero brake, the ±1.5 clamp).
    if npc.facing == -1 && npc.vx > 0.0 - max_x {
        npc.vx -= 0.1;
        if npc.vx > max_x {
            npc.vx -= 0.1;
        } else if npc.vx > 0.0 {
            npc.vx += 0.05;
        }
        if npc.vx < 0.0 - max_x {
            npc.vx = 0.0 - max_x;
        }
    } else if npc.facing == 1 && npc.vx < max_x {
        npc.vx += 0.1;
        if npc.vx < 0.0 - max_x {
            npc.vx += 0.1;
        } else if npc.vx < 0.0 {
            npc.vx -= 0.05;
        }
        if npc.vx > max_x {
            npc.vx = max_x;
        }
    }
    // `:25369-25401` — the Y approach (num320 = 1 for 490: 0.04 accel,
    // 0.05 double-add, 0.03 brake, the ±1 clamp).
    let max_y = 1.0;
    if npc.direction_y == -1 && npc.vy > 0.0 - max_y {
        npc.vy -= 0.04;
        if npc.vy > max_y {
            npc.vy -= 0.05;
        } else if npc.vy > 0.0 {
            npc.vy += 0.03;
        }
        if npc.vy < 0.0 - max_y {
            npc.vy = 0.0 - max_y;
        }
    } else if npc.direction_y == 1 && npc.vy < max_y {
        npc.vy += 0.04;
        if npc.vy < 0.0 - max_y {
            npc.vy += 0.05;
        } else if npc.vy < 0.0 {
            npc.vy -= 0.03;
        }
        if npc.vy > max_y {
            npc.vy = max_y;
        }
    }
    // `UpdateCollision` (`:93820-93827`): `fall` is
    // `Collision_DecideFallThroughPlatforms()`, TRUE for this body twice over
    // (`:94231-94234` aiStyle 22 and `:94299-94302` type 490), and
    // `Collision_MoveNormal` (`:94006-94009`) forwards it as BOTH
    // `fallThrough` and `fall2` — platform rows are fallen through. The
    // shared `TileCollision` port also carries the slope-triangle branches.
    // `NPC.cs:91712-91715` — the shared post-AI X dead-band (double f64
    // compare, before UpdateCollision): a sub-0.005 vx snaps to an exact stop.
    if (npc.vx as f64) < 0.005 && (npc.vx as f64) > -0.005 {
        npc.vx = 0.0;
    }
    // `Collision_WalkDownSlopes` (`:93807`, `:94625-94633`) — the
    // velocity-only slope snap BEFORE the oldVelocity capture. `gravity` is
    // the depth-scaled / wet-merged `NPC.gravity` of `UpdateNPC_UpdateGravity`
    // (`:92137`, `:92182-92211`, latched pre-AI), NOT the bare 0.3f (C0308).
    let v = crate::collision::walk_down_slope(
        world,
        [npc.x, npc.y],
        [npc.vx, npc.vy],
        w,
        h,
        npc.depth_gravity(world),
    );
    npc.vx = v[0];
    npc.vy = v[1];
    // `:93821-93823` — `oldVelocity` captured, the collide flags reset.
    npc.old_vx = npc.vx;
    npc.old_vy = npc.vy;
    npc.collide_x = false;
    npc.collide_y = false;
    let tc = crate::collision::tile_collision(
        world, [npc.x, npc.y], [npc.vx, npc.vy], w, h, true, true,
    );
    npc.vx = tc.vel[0];
    npc.vy = tc.vel[1];
    if npc.wet {
        // `:94068-94088` — `Collision_MoveWhileWet` (shimmer 0.375 / honey
        // 0.25 / water 0.5): the ceiling bump's 0.01, a CLIPPED axis moves at
        // its full clipped speed and raises its collide flag, then the move.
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
        let mut mx = npc.vx * slow;
        let mut my = npc.vy * slow;
        if npc.vx != npc.old_vx {
            mx = npc.vx;
            npc.collide_x = true;
        }
        if npc.vy != npc.old_vy {
            my = npc.vy;
            npc.collide_y = true;
        }
        npc.old_x = npc.x;
        npc.old_y = npc.y;
        npc.old_direction = npc.facing;
        npc.x += mx;
        npc.y += my;
    } else {
        // `:93874-93891` — `Collision_MoveWhileDry`: the ceiling bump, the
        // `oldVelocity` latches, the `oldPosition`/`oldDirection` stamps, the
        // move.
        if tc.up {
            npc.vy = 0.01;
        }
        if npc.old_vx != npc.vx {
            npc.collide_x = true;
        }
        if npc.old_vy != npc.vy {
            npc.collide_y = true;
        }
        npc.old_x = npc.x;
        npc.old_y = npc.y;
        npc.old_direction = npc.facing;
        npc.x += npc.vx;
        npc.y += npc.vy;
    }
    // `:93855-93857` + `:93964-93984` — `Collision_MoveSlopesAndStairFall(fall)`:
    // 490 is not in the `:93855` exclusion list and `fall` is TRUE for it
    // (`DecideFallThroughPlatforms`, `:94231-94234` and `:94299-94302`), so
    // `Collision.SlopeCollision` runs with `stairFall` latched true.
    let sc = crate::collision::slope_collision(world, [npc.x, npc.y], [npc.vx, npc.vy], w, h, true);
    if sc.stair && (sc.pos[1] - npc.y).abs() > 8.0 {
        npc.gfx_off_y -= sc.pos[1] - npc.y;
        npc.step_speed = 2.0;
    }
    npc.x = sc.pos[0];
    npc.y = sc.pos[1];
    npc.vx = sc.vel[0];
    npc.vy = sc.vel[1];
    npc.on_ground = npc.collide_y && npc.vy >= 0.0;
}

#[cfg(test)]
mod tests {
    //! S1-D-3z (zombie fighter audit) — tests-as-code, WRITTEN NOT RUN
    //! (code-only mode — no compiler invoked). Every assertion pins a
    //! constant to its C# literal (`NPC.cs:24818-25402`, the 490 rows).
    use super::*;
    use tr_core::tile::{Tile, FLAG_ACTIVE};

    /// A 64x64 world, dirt ground at row 30.
    fn ground() -> World {
        let mut w = World::new("t".into(), 64, 64);
        for x in 0..64 {
            for y in 30..64 {
                let i = w.index(x, y);
                w.tiles[i] = Tile { kind: 1, ..Default::default() };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w.compute_column_surface();
        w
    }

    fn player(w: &World) -> Player {
        let mut p = Player::spawn(w);
        p.x = 40.0 * TILE_PX;
        p.y = 26.0 * TILE_PX;
        p
    }

    /// The day flee (`NPC.cs:24830-24833` + `:24866-24873`): by day the
    /// Drippler flees, and a parked body draws ONE `Next(-1, 2)` for the
    /// drift; a moving body draws nothing.
    #[test]
    fn the_day_flee_drifts_and_draws_only_when_parked() {
        let mut w = ground();
        w.day_time = true;
        let p = player(&w);
        let mut n = Npc::new(NpcKind::Drippler, 20.0 * TILE_PX, 20.0 * TILE_PX, 1, 0.0);
        n.vx = 0.0;
        let mut rng = UnifiedRandom::new(7);
        let before = rng.clone();
        drippler_ai(&mut n, &w, &p, &mut rng);
        assert_ne!(rng, before, "the parked flee drew one Next(-1, 2)");
        // The drift {-1.5, 0, 1.5} then rides the X-approach tail
        // (`NPC.cs:25337-25368`, facing = +1): -1.5 → -1.45 (the +0.1
        // accel then the -0.05 near-zero brake), 0 → 0.1, 1.5 stays
        // (the `vx < max_x` gate is strict).
        assert!(
            (n.vx - (-1.45)).abs() < 1e-5 || (n.vx - 0.1).abs() < 1e-5 || n.vx == 1.5,
            "the drift magnitude after the X approach: {}",
            n.vx
        );
        // A moving body draws nothing on the flee branch.
        let mut n2 = Npc::new(NpcKind::Drippler, 20.0 * TILE_PX, 20.0 * TILE_PX, 1, 0.0);
        n2.vx = 1.0;
        let mut rng2 = UnifiedRandom::new(7);
        let before2 = rng2.clone();
        drippler_ai(&mut n2, &w, &p, &mut rng2);
        assert_eq!(rng2, before2, "the moving flee draws nothing");
    }

    /// The night dwell (`NPC.cs:24874-24916`): at night the Drippler does
    /// NOT flee; the dwell anchor latches and `ai[2]` counts up, drawing
    /// nothing.
    #[test]
    fn the_night_dwell_counts_without_draws() {
        let mut w = ground();
        w.day_time = false;
        let p = player(&w);
        let mut n = Npc::new(NpcKind::Drippler, 20.0 * TILE_PX, 20.0 * TILE_PX, 1, 0.0);
        n.ai = [n.x, n.y, 0.0, 0.0]; // latched on its own position
        let mut rng = UnifiedRandom::new(7);
        let before = rng.clone();
        drippler_ai(&mut n, &w, &p, &mut rng);
        assert_eq!(rng, before, "the dwell draws nothing");
        assert_eq!(n.ai[2], 1.0, "the dwell counter ticks");
    }

    /// The gravity cap (`NPC.cs:25217-25224`): falling free, the 490 row
    /// adds 0.03 and caps at 0.75.
    #[test]
    fn the_fall_gravity_caps_at_three_quarters() {
        let mut w = ground();
        w.day_time = false;
        let p = player(&w);
        let mut n = Npc::new(NpcKind::Drippler, 20.0 * TILE_PX, 10.0 * TILE_PX, 1, 0.0);
        n.ai = [n.x, n.y, 0.0, 0.0];
        n.vy = 0.74;
        let mut rng = UnifiedRandom::new(7);
        drippler_ai(&mut n, &w, &p, &mut rng);
        // 0.74 + 0.03 = 0.77 → capped 0.75 (`:25219-25222`), then the
        // directionY == 1 Y approach (`:25369-25401`) adds 0.04: the tick
        // ends at exactly 0.79 (the old `<= 0.75 + 0.04` bound was 0.79).
        assert_eq!(n.vy, 0.75 + 0.04, "cap 0.75 then the +0.04 Y approach");
    }

    /// `NPC.cs:91712-91715`: the post-AI X dead-band snaps |vx| < 0.005 to
    /// an exact stop before the collision tail (`facing = 0` skips the X
    /// approach so the dead-band is the only vx write).
    #[test]
    fn the_x_dead_band_snaps_sub_005_to_zero() {
        let mut w = ground();
        w.day_time = true;
        let p = player(&w);
        let mut n = Npc::new(NpcKind::Drippler, 20.0 * TILE_PX, 20.0 * TILE_PX, 1, 0.0);
        n.facing = 0;
        n.vx = 0.0049;
        let mut rng = UnifiedRandom::new(7);
        drippler_ai(&mut n, &w, &p, &mut rng);
        assert_eq!(n.vx, 0.0, "0.0049 snaps to 0");
        let mut n2 = Npc::new(NpcKind::Drippler, 20.0 * TILE_PX, 20.0 * TILE_PX, 1, 0.0);
        n2.facing = 0;
        n2.vx = 0.0051;
        let mut rng2 = UnifiedRandom::new(7);
        drippler_ai(&mut n2, &w, &p, &mut rng2);
        assert_eq!(n2.vx, 0.0051, "0.0051 stays");
    }

    /// `NPC.cs:25125-25139`: a still-255 target reads the blank
    /// `Main.player[255]` (Center (10,21), Top.Y 0), not the session player.
    /// From (20*16, 20*16) the blank slot's distance gives num294 = 10, so
    /// the probe reaches the ground row 30 (fall = false → the rise-brake
    /// arm, no +0.03); the session-player read (num294 = 8) missed it.
    #[test]
    fn a_blank_255_target_probes_with_the_blank_slot() {
        let mut w = ground();
        w.day_time = true;
        let p = player(&w);
        let mut n = Npc::new(NpcKind::Drippler, 20.0 * TILE_PX, 20.0 * TILE_PX, 1, 0.0);
        n.target = 255;
        n.facing = 1;
        let mut rng = UnifiedRandom::new(7);
        drippler_ai(&mut n, &w, &p, &mut rng);
        // fall = false: no +0.03 gravity; direction_y = 1 → no rise brake;
        // the Y approach adds 0.04.
        assert_eq!(n.vy, 0.04, "the blank-slot probe hit the floor");
    }

    /// The X cap (`NPC.cs:25312-25315`): the 490 approach clamps at 1.5.
    #[test]
    fn the_x_approach_caps_at_one_and_a_half() {
        let mut w = ground();
        w.day_time = false;
        let p = player(&w);
        let mut n = Npc::new(NpcKind::Drippler, 20.0 * TILE_PX, 20.0 * TILE_PX, 1, 0.0);
        n.ai = [n.x, n.y, 0.0, 0.0];
        n.facing = 1;
        n.vx = 1.45;
        let mut rng = UnifiedRandom::new(7);
        drippler_ai(&mut n, &w, &p, &mut rng);
        assert!(n.vx <= 1.5, "the 1.5 X cap, got {}", n.vx);
    }

    /// C0308 / `NPC.cs:92137,92211,93807` — `WalkDownSlope` receives the
    /// depth-scaled / wet-merged gravity of `UpdateNPC_UpdateGravity`, not the
    /// stock 0.3 literal (which only holds at the deepest dry depth).
    #[test]
    fn a5_c0308_drippler_slope_uses_depth_wet_gravity() {
        let w = ground();
        let n = Npc::new(NpcKind::Drippler, 20.0 * TILE_PX, 20.0 * TILE_PX, 1, 0.0);
        // Shallow depth factor clamps to 0.25 -> 0.3 * 0.25 = 0.075.
        assert!(
            (n.depth_gravity(&w) - 0.075).abs() < 1e-6,
            "shallow gravity {}",
            n.depth_gravity(&w)
        );
        let mut wet = n.clone();
        wet.wet = true;
        assert_eq!(wet.depth_gravity(&w), 0.2, "water overrides the depth row");
        // The exact-gravity gate in walk_down_slope means a 0.3 literal would
        // skip the slope snap (vy 0.075 != 0.3) where the real gravity fires.
        let vel = [0.0, 0.075];
        assert_eq!(
            crate::collision::walk_down_slope(&w, [n.x, n.y], vel, 16.0, 30.0, 0.3),
            vel,
            "literal 0.3 fails the vy == gravity gate"
        );
        let src = include_str!("npc_ai_drippler.rs");
        assert!(src.contains("npc.depth_gravity(world)"));
        let literal = ["w, h, ", "0.3)"].concat();
        assert!(!src.contains(&literal));
    }
}
