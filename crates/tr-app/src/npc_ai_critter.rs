//! W4-d38 — the catchable critters' `AI_007_TownEntities` walk subset
//! (`NPC.cs:52965-55563`) for the Squirrel (299), the Mouse (300), the
//! BunnySlimed (303) and the BunnyXmas (337). All four are
//! `NPCID.Sets.TownCritter` (`NPCID.cs:10459`); the Squirrel is also
//! `CritterThatCanTurnOnPlayers` (`:10436`). The full town machine (housing,
//! doors, talking, sitting, the danger scan) is the town NPCs' system; the
//! critters ride its wander/hop core, ported here as the documented subset
//! (the `update_guide` walk-subset precedent, extended with the C#'s actual
//! idle/walk state machine + the TownCritter hop boost).
//!
//! The state axis (`ai[0]`): 0 idle (the X deadband decay, the `ai[1]`
//! countdown → the walk start), 1 walk (the per-type cap/accel ladder, the
//! ledge hop, the stuck-flip). The C#'s `ai[1]` idle/walk durations draw
//! `Main.rand` — the caller's `UpdateNPCs` stream (`Main.cs:17767`):
//! * idle → walk (`:53741-53760`): `Next(300)` for the 200+ walk duration,
//!   then (TownCritter) `Next(200, 400)` added; the avoid-falling branch
//!   instead draws `Next(120)` for the 60+ flip idle.
//! * the stuck-flip (`:54226-54242`): `Next(300)` + (TownCritter)
//!   `Next(200, 400)`, the direction + velocity flip.
//! * walk → idle (`:54289-54296`): `Next(60)` for the 60+ idle, `Next(60)`
//!   for the 30+ localAI[3].
//!
//! The per-type walk rows (`:53865-53906`): the Squirrel cap 1.5 / accel
//! 0.07 (`:53872-53875`); the Mouse (flag8, `:53451`) cap 2 / accel 1
//! (`:53902-53906`); the bunnies the default cap 1 / accel 0.07. The ledge
//! hop is `velocity.Y = -6f` (`:54091`), boosted ×1.2 on the takeoff tick for
//! any wet critter (`:54187-54190`) and again for the TownCritter
//! (`:54191-54194`, the Mouse excluded by `!flag8`; a wet TownCritter takes
//! both).
//!
//! I6-9: the danger scan (`flag16`/`flag17`, `:53461-53569`) IS wired —
//! the sim's slot pre-pass stamps [`crate::npc::Npc::critter_danger`] with
//! the nearer hostile side (the per-NPC `&mut self` step cannot see its
//! siblings), and [`critter_ai`] runs the `flag17`-and-not-talking arm
//! (`:53552-53618`): a scan hit sets the 120+Next(120) walk state and faces
//! AWAY from the nearer threat; a walking critter re-faces the same way.
//! `PrettySafe` is -1 for every ported critter, so the `:53577` override
//! never fires.
//!
//! Deliberate stand-ins (recorded in ANALYSIS): the housing/teleport-home,
//! door-bash, talk and sit states are the town system (not the critters'
//! wander); the `GetWalkPrediction` ledge probe folds to the port's
//! ahead-column tile scan (the `update_guide` convention); the C#
//! `flag17` obstacle tail (`:54103-54156`, which turns a blocked step/hop
//! into a stop-and-turn rather than the plain hop) rides the existing
//! simplified obstacle path — the walk ladder's rare-base fold; the
//! `CritterThatCanTurnOnPlayers` transform (`:53392-53413`, the Squirrel's
//! 1/3000 `RollOnlyBadLuckExtreme` + the dynamic `aiStyle = 3`) is not
//! modelled (the port's AI style is kind-static); `wet` reads the carried
//! Entity flag.

use crate::npc::{Npc, NpcKind, GRAVITY, MAX_FALL};
use crate::player::Player;
use tr_core::{UnifiedRandom, World, TILE_PX};

/// The per-type walk row: (cap `num21`, accel `num22`, the TownCritter hop
/// boost applies). Citations are the C# per-type writes (`:53865-53906`).
fn row(kind: NpcKind) -> (f32, f32, bool) {
    match kind {
        // `:53872-53875` — the Squirrel cap 1.5, accel 0.07 (the default).
        NpcKind::Squirrel => (1.5, 0.07, true),
        // `:53902-53906` - flag8 (the Mouse): cap 2, accel 1; NO hop boost.
        // W4-c9 merge: the GoldMouse 447 joins flag8 (`:53451`).
        NpcKind::Mouse | NpcKind::GoldMouse => (2.0, 1.0, false),
        // The bunnies: the default cap 1 / accel 0.07, the TownCritter boost.
        // W4-c9 merge: the GoldBunny 443 + the GoldFrog 445 (flag10's land
        // row is the default pair, `:53865-53866`). The GoldBunny row stays
        // spelled out (the c9 canonical arm) — same mechanics as the sibling
        // bunnies, no second implementation.
        NpcKind::GoldBunny => (1.0, 0.07, true),
        NpcKind::BunnySlimed | NpcKind::BunnyXmas | NpcKind::GoldFrog => (1.0, 0.07, true),
        _ => unreachable!("the catchable critters only"),
    }
}

/// The kinds this module's `row` table covers (`NPCID.Sets.TownCritter`
/// members the port ships with the AI_007 wander arm).
pub(crate) fn is_critter_kind(kind: NpcKind) -> bool {
    matches!(
        kind,
        NpcKind::Squirrel
            | NpcKind::Mouse
            | NpcKind::GoldMouse
            | NpcKind::GoldBunny
            | NpcKind::BunnySlimed
            | NpcKind::BunnyXmas
            | NpcKind::GoldFrog
    )
}

/// I6-9 — `AI_007_TownEntities`'s danger scan (`NPC.cs:53461-53569`),
/// folded to a pre-pass because the per-NPC update cannot see its
/// siblings. Returns the nearer hostile side (`-1` left / `+1` right /
/// `0` none) — the C# `num14`, which the flee arm negates.
///
/// `DangerDetectRange` (`NPCID.Sets.DangerDetectRange`, `NPCID.cs:10466`)
/// is -1 for every ported critter → the factory default 200; `flag5`
/// (a player talks to the NPC) is always false for critters, so the
/// `num11 = 250` attack-type boost never applies. `CritterThatCanTurnOn
/// Players` is the Squirrel (299) among the port's kinds; type 690 is
/// unported. The `stinky` NPC term folds false (no ported stinky NPC);
/// the stinky-player fallback (`:53530-53551`) is included.
pub(crate) fn danger_scan(pool: &[Npc], me: usize, world: &World, player: &Player) -> i8 {
    const DANGER: f32 = 200.0;
    let c = &pool[me];
    let (cx, cy) = c.center();
    let mut num12 = -1.0f32; // nearest threat to the LEFT (`:53474`)
    let mut num13 = -1.0f32; // nearest threat to the RIGHT (`:53475`)
    let mut flag17 = false;
    for (j, o) in pool.iter().enumerate() {
        if j == me || o.hp <= 0 {
            continue;
        }
        // `:53483` — `CritterThatCanTurnOnPlayers[type]` (the Squirrel)
        // and type 690 never count as threats.
        if o.kind == NpcKind::Squirrel {
            continue;
        }
        // `(friendly || damage <= 0) && !stinky`; the port has no stinky
        // NPC, so the `!stinky` exception is vacuous.
        let damage = o.damage_override.unwrap_or(o.kind.contact_damage());
        if o.friendly || damage <= 0 {
            continue;
        }
        let (ox, oy) = o.center();
        let dx = ox - cx;
        let dy = oy - cy;
        let dist = (dx * dx + dy * dy).sqrt();
        if dist >= DANGER {
            continue;
        }
        if !o.kind.no_tile_collide()
            && !crate::projectile::can_hit(world, cx, cy, 0.0, 0.0, ox, oy, 0.0, 0.0)
        {
            continue;
        }
        flag17 = true;
        if dx < 0.0 && (num12 == -1.0 || dx > num12) {
            num12 = dx;
        }
        if dx > 0.0 && (num13 == -1.0 || dx < num13) {
            num13 = dx;
        }
    }
    // `:53530-53551` — no NPC threat: a stinky player within range counts.
    if !flag17 {
        let (px, py) = player.center();
        let dx = px - cx;
        let dy = py - cy;
        if !player.dead
            && player.buffs.buff_type.contains(&120)
            && (dx * dx + dy * dy).sqrt() < DANGER
        {
            flag17 = true;
            if dx < 0.0 && (num12 == -1.0 || dx > num12) {
                num12 = dx;
            }
            if dx > 0.0 && (num13 == -1.0 || dx < num13) {
                num13 = dx;
            }
        }
    }
    if !flag17 {
        return 0;
    }
    // `:53554` — `num14`: the nearer threat's side (only-left → -1,
    // only-right → +1, both → the closer one).
    if num12 == -1.0 {
        1
    } else if num13 != -1.0 {
        if num13 < -num12 {
            1
        } else {
            -1
        }
    } else {
        -1
    }
}

/// One fixed step of the critter wander/hop core. The caller's `rng` is the
/// `UpdateNPCs` stream; the idle/walk durations draw from it (module docs).
pub fn critter_ai(npc: &mut Npc, world: &World, _player: &Player, rng: &mut UnifiedRandom) {
    let (cap, accel, hop_boost) = row(npc.kind);
    let (w, h) = npc.size();
    // `:52982-52998` — flag, the go-home weather gate: rain, night,
    // eclipse or slime rain. The `IsItStorming`-above-surface term folds
    // false (the port's `World` carries no storm flag — the
    // `npc_ai_town_critter` fold).
    let flag = world.raining || !world.day_time || world.eclipse || world.slime_rain;
    // `:53291-53294` — the TownCritter home stamp on the head tick:
    // `UpdateHomeTileState(homeless, center/16, homeTileY)` with the
    // default `homeTileY == -1`.
    if npc.home.is_none() {
        npc.home = Some(((npc.x + w / 2.0) as i32 / 16, -1));
    }
    // `:53300-53303` — the tile probes + the resting spot.
    let num6 = (npc.x + w / 2.0) as i32 / 16;
    let num7 = (npc.y + h + 1.0) as i32 / 16;
    let (floor_x, floor_y) =
        crate::npc_ai_town::find_good_resting_spot(world, npc, &[], num6, num7, world.day_time);
    // I6-9 — `:53552-53618`: `flag17 && !flag5`. A scan hit escalates a
    // non-walking critter to the 120+Next(120) walk (unless the ledge
    // probe says it would fall, the `:53583` `avoidFalling` gate) facing
    // AWAY from the nearer threat; a walking one re-faces the same way.
    // `PrettySafe` is -1 for every ported critter, so `:53577` never
    // cancels `flag17`.
    if npc.critter_danger != 0 {
        let away = -(npc.critter_danger as i32);
        if npc.ai[0] != 1.0 {
            if !ledge_ahead(world, npc, w, h) {
                npc.ai[0] = 1.0;
                npc.ai[1] = 120.0 + rng.next_max(120) as f32;
                npc.ai[2] = 0.0;
                npc.local_ai[3] = 0.0;
                npc.facing = away;
                npc.sprite_dir = away;
                npc.net_update = true;
            }
        } else if npc.facing != away {
            npc.facing = away;
            npc.sprite_dir = away;
            npc.net_update = true;
        }
    }
    if npc.ai[0] == 0.0 {
        // `:53632-53635` - the idle localAI[3] countdown (W4-c9 merge).
        if npc.local_ai[3] > 0.0 {
            npc.local_ai[3] -= 1.0;
        }
        // `:53641-53648` — flag10 (the GoldFrog; 361/687 unported) WET in
        // the idle arm queues the walk immediately: 200 + Next(500,700).
        if npc.kind == NpcKind::GoldFrog && npc.wet {
            npc.ai[0] = 1.0;
            npc.ai[1] = 200.0 + rng.next_range(500, 700) as f32;
            npc.ai[2] = 0.0;
            npc.local_ai[3] = 0.0;
            npc.net_update = true;
        } else {
        // `:53697-53700` - flag8 (the GoldMouse) halves the idle X first
        // (W4-c9 merge).
        if npc.kind == NpcKind::GoldMouse {
            npc.vx *= 0.5;
        }
        // `:53695-53712` - the idle X deadband decay (±0.1 → 0).
        if npc.vx > 0.1 {
            npc.vx -= 0.1;
        } else if npc.vx < -0.1 {
            npc.vx += 0.1;
        } else {
            npc.vx = 0.0;
        }
        // `:53719-53722` — the idle countdown.
        if npc.ai[1] > 0.0 {
            npc.ai[1] -= 1.0;
        }
        // `:53741-53760` — idle → walk (the ledge probe folds to the ahead
        // scan; the critters have no home, so avoidFalling reads the ledge).
        if npc.ai[1] <= 0.0 {
            if !ledge_ahead(world, npc, w, h) {
                // `:53745-53753` — the walk start: 200 + Next(300), then
                // (TownCritter) + Next(200, 400).
                npc.ai[0] = 1.0;
                npc.ai[1] = 200.0 + rng.next_max(300) as f32;
                npc.ai[1] += rng.next_range(200, 400) as f32;
                npc.ai[2] = 0.0;
                npc.local_ai[3] = 0.0;
                npc.net_update = true;
            } else {
                // `:53757-53759` — the flip idle: 60 + Next(120).
                npc.facing *= -1;
                npc.ai[1] = 60.0 + rng.next_max(120) as f32;
                npc.net_update = true;
            }
        }
        }
        // `:53764-53788` — the wander bounds, OUTSIDE the dry/wet chain and
        // behind the vanilla weather gate: at night/rain/eclipse/slime rain
        // the block runs only when the critter rests on its home tile
        // (`is_in_a_good_resting_spot`). The `Next(80)` roll lives inside
        // the ±25-tile home window, exactly as `NPC.cs:53782` (drawn before
        // the `localAI[3]` test — the flag gates only the flip).
        if !flag
            || crate::npc_ai_town::is_in_a_good_resting_spot(
                npc.kind.net_id(),
                npc.ai[0],
                npc.wet,
                world.day_time,
                num6,
                num7,
                floor_x,
                floor_y,
            )
        {
            if num6 < floor_x - 25 || num6 > floor_x + 25 {
                if npc.local_ai[3] == 0.0 {
                    if num6 < floor_x - 50 && npc.facing == -1 {
                        npc.facing = 1;
                        npc.net_update = true;
                    } else if num6 > floor_x + 50 && npc.facing == 1 {
                        npc.facing = -1;
                        npc.net_update = true;
                    }
                }
            } else if rng.next_max(80) == 0 && npc.local_ai[3] == 0.0 {
                npc.local_ai[3] = 200.0;
                npc.facing *= -1;
                npc.net_update = true;
            }
        }
    } else if npc.ai[0] == 1.0 {
        // `:53815` - the walk countdown (W4-c9 merge: the C#'s own order -
        // the countdown + the exit run BEFORE the ladder/hop/stuck-flip;
        // the drowning/homing skips are the stand-ins, the homeless
        // critter always decrements).
        npc.ai[1] -= 1.0;
        // `:53817-53831` - walk -> idle: 300 + Next(300), then
        // (TownCritter) - Next(100); localAI[3] = 60 (the c9 faithful
        // draw order - the :53824 subtraction; the d38 module's :54289
        // 60+Next(60) was the sit/talk-state exit, a DIFFERENT AI_007 arm).
        if npc.ai[1] <= 0.0 {
            npc.ai[0] = 0.0;
            npc.ai[1] = 300.0 + rng.next_max(300) as f32;
            npc.ai[1] -= rng.next_max(100) as f32;
            npc.ai[2] = 0.0;
            npc.local_ai[3] = 60.0;
            npc.net_update = true;
        }
        // W4-c10 — `:53917-53927`: flag10 (the frogs 361/445/687) wet REPLACES
        // the walk ladder: still (|vx| < 0.05 && |vy| < 0.05) kicks
        // `vx += cap * 10 * direction`, else brakes ×0.9.
        if npc.kind == NpcKind::GoldFrog && npc.wet {
            if npc.vx.abs() < 0.05 && npc.vy.abs() < 0.05 {
                npc.vx += cap * 10.0 * npc.facing as f32;
            } else {
                npc.vx *= 0.9;
            }
        }
        // `:53928-53950` — the walk ladder: over-cap the grounded brake
        // (×0.8 both axes), under-cap accelerate toward direction, clamped.
        else if npc.vx < -cap || npc.vx > cap {
            if npc.vy == 0.0 {
                npc.vx *= 0.8;
                npc.vy *= 0.8;
            }
        } else if npc.vx < cap && npc.facing == 1 {
            npc.vx += accel;
            if npc.vx > cap {
                npc.vx = cap;
            }
        } else if npc.vx > -cap && npc.facing == -1 {
            npc.vx -= accel;
            // `:53945-53948` — the C#'s clamp is `if (velocity.X > num21)`,
            // the positive-side typo, so it never fires in this decrement
            // path; the over-cap `×0.8` brake above catches the overshoot.
            if npc.vx > cap {
                npc.vx = cap;
            }
        }
        npc.sprite_dir = npc.facing;
        // `:54083-54093` — the probe hop (tileSafely5/4/3 → -6f/-5f/-4.4f,
        // five tiers in the source; the flag turn arms are folded). The two
        // ×1.2 boosts (`:54187-54194`) run only on the TAKEOFF tick, inside
        // the grounded gate — not on every rising tick: the wet boost first
        // (`:54187-54190`, any wet critter), then the TownCritter boost
        // (`:54191-54194`, the Mouse excluded by `!flag8`; a wet TownCritter
        // takes both, ×1.44 total).
        if npc.vy == 0.0 && npc.vx != 0.0 {
            if let Some(takeoff) = hop_velocity(world, npc, w, h) {
                npc.vy = takeoff;
                if npc.vy < 0.0 && npc.wet {
                    npc.vy *= 1.2;
                }
                if npc.vy < 0.0 && hop_boost {
                    npc.vy *= 1.2;
                }
                npc.net_update = true;
            }
        }
        // `:54226-54242` — the stuck-flip: `oldPosition == position &&
        // oldVelocity == velocity + gravity && !flag17 && localAI[2]++ >= 30`.
        // `flag17` folds to `critter_danger != 0`. The counter has NO reset in
        // the C# (it advances only on frozen ticks and is cleared only when
        // the flip fires); the compare is post-increment, so the flip lands on
        // the 31st frozen tick.
        let frozen = npc.old_x == npc.x
            && npc.old_y == npc.y
            && npc.old_vx == npc.vx
            && npc.old_vy == npc.vy + GRAVITY
            && npc.critter_danger == 0;
        if frozen {
            let reached = npc.local_ai[2] >= 30.0;
            npc.local_ai[2] += 1.0;
            if reached {
                npc.local_ai[2] = 0.0;
                npc.ai[0] = 1.0;
                npc.ai[1] = 200.0 + rng.next_max(300) as f32;
                npc.ai[1] += rng.next_range(200, 400) as f32;
                npc.ai[2] = 0.0;
                npc.facing *= -1;
                npc.vx *= -1.0;
                npc.net_update = true;
            }
        }
        // W4-c9 merge: the old :54257 tail countdown dropped - the
        // faithful :53815-53831 countdown + exit moved to the block head
        // above (the C#'s own order).
    }
    // W4-c10 — `:55158-55197`: flag13 (the turtles + the frogs) wet tail —
    // the GoldFrog 445 is the port's only member. The ai[1] = 50 pin, the
    // wall/world-edge bounce (×−0.25), the waterline hover (−0.8 with the
    // −4 cap + the line-crossing clamp; above the line the vy min-clamp)
    // and the no-water −0.2 drift.
    if npc.kind == NpcKind::GoldFrog && npc.wet {
        npc.ai[1] = 50.0; // `:55160-55163` — flag10's pin.
        let (cx, cy) = npc.center();
        let col = (cx / 16.0) as i32;
        // `:55166-55172` — collideX or the 5-tile world margins.
        if npc.collide_x
            || (col < 5 && npc.facing == -1)
            || (col > world.width - 5 && npc.facing == 1)
        {
            npc.facing *= -1;
            npc.vx *= -0.25;
            npc.net_update = true;
        }
        // `:55173-55196` — GetWaterLine at the truncated centre tile
        // (`Center.ToTileCoordinates()`, the >>4 floor — the port's
        // positive-coordinate world folds it onto the /16 truncation).
        if let Some(line) = crate::collision::get_water_line(world, col, (cy as i32) >> 4) {
            let num90 = cy + 1.0;
            if cy > line {
                npc.vy -= 0.8;
                if npc.vy < -4.0 {
                    npc.vy = -4.0;
                }
                if num90 + npc.vy < line {
                    npc.vy = line - num90;
                }
            } else {
                npc.vy = npc.vy.min(line - num90);
            }
        } else {
            npc.vy -= 0.2;
        }
    }
    // The generic gravity + tile-collision integration (`NPC.UpdateNPC`'s
    // tail, `:90465-90493` — the critters have no noTileCollide/noGravity).
    npc.vy = (npc.vy + GRAVITY).min(MAX_FALL);
    // `:92538`/`:92605` — the pre-move oldVelocity/oldPosition stamps the
    // next tick's stuck-flip test reads (the critter path owns its own
    // integration, so it must latch them here).
    npc.old_vx = npc.vx;
    npc.old_vy = npc.vy;
    npc.old_x = npc.x;
    npc.old_y = npc.y;
    let nx = npc.x + npc.vx;
    if !crate::player::collides_rect(world, nx, npc.y, w, h) {
        npc.x = nx;
    } else {
        npc.vx = 0.0;
    }
    let ny = npc.y + npc.vy;
    if !crate::player::collides_rect(world, npc.x, ny, w, h) {
        npc.y = ny;
        npc.on_ground = false;
    } else if npc.vy > 0.0 {
        let ty = ((ny + h) / TILE_PX).floor() as i32;
        npc.y = ty as f32 * TILE_PX - h;
        npc.vy = 0.0;
        npc.on_ground = true;
    } else {
        npc.vy = 0.0;
    }
}

/// The ledge probe (the `GetWalkPrediction` fold): the ahead column at the
/// feet row has no floor within two tiles → the critter avoids walking off.
fn ledge_ahead(world: &World, npc: &Npc, w: f32, h: f32) -> bool {
    let col = ((npc.x + w * 0.5 + 15.0 * npc.facing as f32) / 16.0) as i32;
    let row = ((npc.y + h - 16.0) / 16.0) as i32;
    for dy in 1..=2 {
        if world
            .tile(col, row + dy)
            .is_some_and(|t| t.active() && tr_core::tiledata::TILE_SOLID.has(t.kind))
        {
            return false;
        }
    }
    true
}

/// `Collision.SolidTiles` (`Collision.cs:3455-3488`): any `nactive` solid,
/// non-solid-top tile in the inclusive rect. Out-of-world → true; a missing
/// cell → false (the C#'s null quirk).
fn solid_tiles(world: &World, x0: i32, x1: i32, y0: i32, y1: i32) -> bool {
    let (x0, x1) = (x0.min(x1), x0.max(x1));
    let (y0, y1) = (y0.min(y1), y0.max(y1));
    if x0 < 0 || x1 >= world.width || y0 < 0 || y1 >= world.height - 40 {
        return true;
    }
    for x in x0..=x1 {
        for y in y0..=y1 {
            match world.tile(x, y) {
                None => return false,
                Some(t)
                    if t.active()
                        && !t.inactive()
                        && tr_core::tiledata::TILE_SOLID.has(t.kind)
                        && !tr_core::tiledata::TILE_SOLID_TOP.has(t.kind) =>
                {
                    return true
                }
                _ => {}
            }
        }
    }
    false
}

/// The `:54083-54162` probe-hop ladder: `tileSafely5` (two rows above the
/// feet, plus `tileSafely4` for a short body, `:54042`/`:54087`) → -6f,
/// `tileSafely4` → -5f, the sunken `tileSafely3` → -4.4f. Each tier also
/// requires the `SolidTilesVersatile`/`SolidTiles` clearance pair. The
/// `flag8` turn, the `flag15`/`avoidFalling3` and the `flag17`/`flag25`
/// turn arms (`:54094-54161`) name flags the port folds; the takeoff tiers
/// are the reachable movement. Returns the takeoff velocity.
fn hop_velocity(world: &World, npc: &Npc, w: f32, h: f32) -> Option<f32> {
    let dir = npc.facing;
    let col = ((npc.x + w * 0.5 + 15.0 * dir as f32) / 16.0) as i32;
    let row = ((npc.y + h - 16.0) / 16.0) as i32;
    let solid = |c: i32, r: i32| {
        world.tile(c, r).is_some_and(|t| {
            t.active()
                && !t.inactive()
                && tr_core::tiledata::TILE_SOLID.has(t.kind)
                && !tr_core::tiledata::TILE_SOLID_TOP.has(t.kind)
        })
    };
    // `:54042` — flag26: a short body (height/16 < 3) also needs tileSafely4.
    let short_body = (h as i32) / 16 < 3;
    if solid(col, row - 2) && (!short_body || solid(col, row - 1)) {
        // `:54089` — the clearance pair.
        if !solid_tiles(world, col - dir * 2, col - dir, row - 5, row - 1)
            && !solid_tiles(world, col, col, row - 5, row - 3)
        {
            return Some(-6.0);
        }
    } else if solid(col, row - 1) {
        // `:54113-54119` — the one-shorter wall: -5f.
        if !solid_tiles(world, col - dir * 2, col - dir, row - 4, row - 1)
            && !solid_tiles(world, col, col, row - 4, row - 2)
        {
            return Some(-5.0);
        }
    } else if npc.y + h - row as f32 * 16.0 > 20.0
        && solid(col, row)
        && !world
            .tile(col, row)
            .is_some_and(|t| matches!(t.slope(), 1 | 2))
    {
        // `:54130-54136` — the sunken-floor hop: -4.4f.
        if !solid_tiles(world, col - dir * 2, col, row - 3, row - 1) {
            return Some(-4.4);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    //! W4-d38 — tests-as-code, WRITTEN NOT RUN (code-only mode). Every
    //! constant pins to its C# literal (`NPC.cs:53865-54265`).
    use super::*;
    use crate::npc::Npc;
    use tr_core::tile::{Tile, FLAG_ACTIVE};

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

    /// I6-9 — the danger scan's nearer-side pick (`NPC.cs:53513-53554`):
    /// only-left → -1, only-right → +1, no threat → 0; a friendly town
    /// NPC and a damage-0 critter are not threats.
    #[test]
    fn i6_9_the_danger_scan_picks_the_nearer_side() {
        let w = ground();
        let player = Player::spawn(&w);
        let mut squirrel = Npc::new(NpcKind::Squirrel, 100.0 * TILE_PX, 30.0 * TILE_PX, 1, 0.0);
        squirrel.hp = squirrel.max_hp;
        let (cx, cy) = squirrel.center();
        let mut right = Npc::new(NpcKind::Zombie, cx + 50.0, cy, 1, 0.0);
        right.hp = right.max_hp;
        let mut left = Npc::new(NpcKind::Zombie, cx - 40.0, cy, 1, 0.0);
        left.hp = left.max_hp;
        let none = Npc::new(NpcKind::Guide, cx + 20.0, cy, 1, 0.0);
        // Slot 0 is the critter itself.
        let pool = [squirrel.clone(), right.clone()];
        assert_eq!(danger_scan(&pool, 0, &w, &player), 1, "threat on the right");
        let pool = [squirrel.clone(), left.clone()];
        assert_eq!(danger_scan(&pool, 0, &w, &player), -1, "threat on the left");
        let pool = [squirrel.clone(), none];
        assert_eq!(danger_scan(&pool, 0, &w, &player), 0, "a town NPC is no threat");
        // The Squirrel itself is `CritterThatCanTurnOnPlayers`, never a threat.
        let other = Npc::new(NpcKind::Squirrel, cx + 30.0, cy, 1, 0.0);
        let pool = [squirrel, other];
        assert_eq!(danger_scan(&pool, 0, &w, &player), 0, "squirrels ignore squirrels");
    }

    /// The per-type walk rows (cap, accel, hop boost).
    #[test]
    fn w4_d38_the_critter_walk_rows() {
        assert_eq!(row(NpcKind::Squirrel), (1.5, 0.07, true));
        assert_eq!(row(NpcKind::Mouse), (2.0, 1.0, false));
        assert_eq!(row(NpcKind::BunnySlimed), (1.0, 0.07, true));
        assert_eq!(row(NpcKind::BunnyXmas), (1.0, 0.07, true));
    }

    /// W4-c10 — the gold critters' rows: the GoldBunny/GoldFrog the default
    /// pair + boost (`NPC.cs:53865-53866`, TownCritter `NPCID.cs:10459`),
    /// the GoldMouse flag8's cap 2 / accel 1 / no boost (`:53451`,
    /// `:53902-53906`, `:54191`). WRITTEN NOT RUN (code-only).
    #[test]
    fn w4_c10_the_gold_critter_walk_rows() {
        assert_eq!(row(NpcKind::GoldBunny), (1.0, 0.07, true));
        assert_eq!(row(NpcKind::GoldFrog), (1.0, 0.07, true));
        assert_eq!(row(NpcKind::GoldMouse), (2.0, 1.0, false));
    }

    /// W4-c10 — the GoldFrog's wet swim (`NPC.cs:53917-53927` +
    /// `:55158-55197`): still kicks vx += cap*10*direction, moving brakes
    /// ×0.9; the tail pins ai[1] = 50, bounces off collideX (×−0.25 + the
    /// facing flip) and drifts −0.2 with no waterline. The walk-duration
    /// draws stay untouched on the swim tick (the countdown decrements).
    /// WRITTEN NOT RUN (code-only).
    #[test]
    fn w4_c10_the_gold_frog_swims_when_wet() {
        let w = ground();
        let player = Player::spawn(&w);
        let mut n = Npc::new(NpcKind::GoldFrog, 100.0 * TILE_PX, 30.0 * TILE_PX, 1, 0.0);
        n.ai[0] = 1.0;
        n.ai[1] = 500.0;
        n.wet = true;
        n.facing = 1;
        n.vx = 0.0;
        n.vy = 0.0;
        let mut rng = UnifiedRandom::new(3);
        let witness = rng.clone();
        critter_ai(&mut n, &w, &player, &mut rng);
        // The still kick: 1.0 * 10 * 1 = 10 (`:53920`), no wet-tail draws.
        assert!(n.vx > 0.0, "the still kick fired: {}", n.vx);
        assert_eq!(n.ai[1], 50.0, "the flag10 pin (:55162)");
        assert_eq!(rng, witness, "the swim tick draws nothing");
        // Moving: the ×0.9 brake (`:53925`).
        let vx0 = n.vx;
        n.vy = 0.0;
        critter_ai(&mut n, &w, &player, &mut rng);
        assert!((n.vx - vx0 * 0.9).abs() < 1e-4, "the wet brake");
        // The wall bounce (`:55166-55172`): collideX flips + ×−0.25.
        n.collide_x = true;
        let (f0, v0) = (n.facing, n.vx);
        critter_ai(&mut n, &w, &player, &mut rng);
        assert_eq!(n.facing, -f0, "the bounce flips");
        assert!((n.vx - v0 * 0.9 * -0.25).abs() < 1e-4, "brake then bounce");
        assert!(n.net_update);
    }

    /// The idle → walk start draws Next(300) then Next(200, 400) (the
    /// TownCritter duration), setting ai[0] = 1, and the same tick's
    /// home-window roll adds one Next(80) (`NPC.cs:53745-53753`/`:53782`).
    #[test]
    fn w4_d38_the_critter_walk_start_draws_two() {
        let w = ground();
        let player = Player::spawn(&w);
        let mut n = Npc::new(NpcKind::BunnySlimed, 100.0 * TILE_PX, 40.0 * TILE_PX - 20.0, 1, 0.0);
        n.on_ground = true;
        n.ai[0] = 0.0;
        n.ai[1] = 0.0;
        let mut rng = UnifiedRandom::new(5);
        let mut witness = UnifiedRandom::new(5);
        let d1 = witness.next_max(300);
        let d2 = witness.next_range(200, 400);
        // The idle tick also draws the home-window `Next(80)` AFTER the
        // walk-start pair (`NPC.cs:53782`): the head tick stamps the home at
        // this position, clear daytime opens the `!flag` gate and `num6` sits
        // in the ±25 window, so the else-if arm still draws.
        let _roll = witness.next_max(80);
        critter_ai(&mut n, &w, &player, &mut rng);
        assert_eq!(rng.peek(), witness.peek(), "the two duration draws");
        assert_eq!(n.ai[0], 1.0, "the walk starts");
        assert_eq!(n.ai[1], 200.0 + d1 as f32 + d2 as f32, "the walk duration");
    }

    /// W4-c9 merge (349 s6b keeper): the walk -> idle exit draws
    /// 300 + Next(300) then (TownCritter) - Next(100), localAI[3] = 60
    /// (`NPC.cs:53817-53831` - the :53824 subtraction; the d38 module's
    /// old :54289 60+Next(60) was the sit/talk-state exit, a DIFFERENT
    /// AI_007 arm). The GoldBunny rides the merged module. WRITTEN, NOT
    /// RUN (code-only mode).
    #[test]
    fn w4_c9_the_gold_critter_walk_to_idle_subtracts() {
        let w = ground();
        let player = Player::spawn(&w);
        let mut n = Npc::new(NpcKind::GoldBunny, 100.0 * TILE_PX, 40.0 * TILE_PX - 20.0, 1, 0.0);
        n.on_ground = true;
        n.ai[0] = 1.0;
        n.ai[1] = 1.0; // decrements to 0 -> the idle transition
        let mut rng = UnifiedRandom::new(9);
        let mut witness = UnifiedRandom::new(9);
        let d1 = witness.next_max(300);
        let d2 = witness.next_max(100);
        critter_ai(&mut n, &w, &player, &mut rng);
        assert_eq!(n.ai[0], 0.0, "the idle starts");
        assert_eq!(n.ai[1], 300.0 + d1 as f32 - d2 as f32, "the TownCritter idle");
        assert_eq!(n.local_ai[3], 60.0);
    }

    /// W2-critter (`npc_ai_critter_266`) — the idle `Next(80)` only rides the
    /// vanilla `else if (Main.rand.Next(80) == 0 && localAI[3] == 0f)`
    /// (`NPC.cs:53782`), inside the `!flag || IsInAGoodRestingSpot` weather
    /// gate and the ±25-tile home window (`:53764-53787`). A critter 90
    /// tiles from its home draws nothing in clear daytime, and a night tick
    /// closes the gate.
    #[test]
    fn w2_the_idle_roll_is_gated_off_window_and_at_night() {
        let w = ground();
        let player = Player::spawn(&w);
        let mut n = Npc::new(NpcKind::BunnySlimed, 100.0 * TILE_PX, 40.0 * TILE_PX - 20.0, 1, 0.0);
        n.home = Some((10, -1)); // 90 tiles from the probe column
        n.on_ground = true;
        n.ai[0] = 0.0;
        n.ai[1] = 100.0;
        n.local_ai[3] = 60.0;
        let mut rng = UnifiedRandom::new(11);
        let witness = rng.clone();
        critter_ai(&mut n, &w, &player, &mut rng);
        assert_eq!(rng, witness, "day, outside the ±25 window: no Next(80)");

        let mut night = w.clone();
        night.day_time = false;
        let mut n2 = n.clone();
        n2.ai[1] = 100.0;
        n2.local_ai[3] = 60.0;
        let mut rng2 = UnifiedRandom::new(11);
        let witness2 = rng2.clone();
        critter_ai(&mut n2, &night, &player, &mut rng2);
        assert_eq!(rng2, witness2, "night (flag), away from home: no Next(80)");
    }
}
