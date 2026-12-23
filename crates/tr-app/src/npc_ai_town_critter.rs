//! W4-f18 (aiStyle-7, the town-CRITTER path) — the Frog 361, the Duck 362,
//! the DuckWhite 364, the Scorpion pair 366/367 and the gold pair 443/445.
//! `NPC.AI`'s `if (this.aiStyle == 7)` dispatch into
//! `AI_007_TownEntities` (`NPC.cs:53578-56198`), the `NPCID.Sets.TownCritter`
//! subset (`ID/NPCID.cs:4827`), ported 1:1 as a PURE velocity machine
//! (code-only mode: no compiler/tests were run on this branch; the witness
//! tests below are written, not executed).
//!
//! The full town machine lives in `npc_ai_town.rs` (UNWIRED — it needs the
//! door-ops / partner-write / shot seams the town NPCs carry). The
//! critters never talk, attack, open doors or teleport home, so this
//! module ports ONLY the branches a `TownCritter` reaches, reusing the
//! town module's shared tile/collision helpers (`get_walk_prediction`,
//! `find_good_resting_spot`, `town_step_up`, `step_down`, `solid_tiles*`,
//! `drown_collision`). The kinds route here through the style-axis 7 arm
//! (`npc.rs`); the town NPCs keep their live `update_guide` stand-in until
//! the full town wiring lands.
//!
//! ## The critter path (every cited branch a TownCritter reaches)
//!
//! * The takeoff first (`:53793-53797`): a Duck 362 / DuckWhite 364 that is
//!   wet or moving more than 4 px/tick vertically becomes its swimming form
//!   (`Transform(type + 1)`, aiStyle 68) and returns BEFORE the state
//!   machine — the port queues the swap on `wants_transform` (the sim drain
//!   resolves 363/365), the style-75 pattern.
//! * The head (`:53891-53908`): a critter with no target (`target == 255`)
//!   selects one and faces it; the home tile stamps on the first grounded
//!   tick (`homeTileX == -1`) forwarding the `homeTileY` FIELD — the `-1`
//!   declaration default — so the ideal rest pair is `(homeX, -1)` for life
//!   and the night/rain home-band block never runs (`:54387`).
//!   `directionY = -1` (`:53921`), a zero direction latches +1 (`:53922-53925`).
//! * `flag` (`:53595-53611`) = raining OR night OR eclipse OR slimeRain OR
//!   (storming above the surface) — the "go home" weather gate.
//! * The flag census for the ported critters (`:54064-54072`): flag8
//!   (300/447/610) false, flag9 (616/617/625) false, flag10 (361/445/687)
//!   TRUE for the Frog only, flag11 (IsTownSlime) false, flag12 =
//!   flag9|flag10 (the Frog breathes underwater), flag14/flag15 (flag11)
//!   false. flag5 (a player talks to it) false — critters are not talkable.
//!   flag16/flag17 (the danger scan, `:54092-54173`, reaching
//!   `NPCID.Sets.DangerDetectRange` `ID/NPCID.cs:4841`) read the sibling NPC
//!   pool; the sim's slot pre-pass (`npc_ai_critter::danger_scan`) stamps
//!   `Npc::critter_danger`, and the response arm (`danger_flee`) runs here
//!   at the C#'s pre-state-machine position (a04-s145-2).
//! * State 0 idle (`:54238-54411`): the localAI[3] countdown; the Frog's
//!   wet flee (`flag10 && wet`, `:54257-54264`); the else-branch's 0.1
//!   vx decay (`:54313-54328`), the ai[1] countdown, the drown check
//!   (`:54344-54355`, skipped for the Frog — flag12), the avoidFalling
//!   walk-start (`:54364-54384`), and the home-band direction flip /
//!   `Next(80)` 200-tick turn (`:54387-54411`).
//! * State 1 walk (`:54413-54870`): the resting-spot return is
//!   `!TownCritter`-gated (`:54415`, skipped); the home-band ai[1] drain
//!   (`:54427-54438`), the walk-end idle arm (`:54440-54455`, the critter
//!   `-= Next(100)`), the cap-1 / accel-0.07 walk (`:54488-54575`, the
//!   Frog's wet swim `:54542-54552`), the StepDown/StepUp (`:54576-54591`),
//!   the obstacle jump ladder -6/-5/-4.4 (`:54709-54821`), the
//!   keepwalking/avoidFalling flips, the critter jump boost ×1.2
//!   (`:54817-54820`), and the 30-tick stuck detector (`:54852-54868`).
//!
//! ## Documented folds / remainders (all cited)
//!
//! * `Main.netMode != 1` → true (single-player) — every host gate runs.
//! * The door open/close (`:54456-54487` / `:54669-54706`) is
//!   `townNPC`-gated — critters are not townNPCs, so it never runs.
//! * The teleport-home (`:54036-54063`) is `!homeless && townNPC`-gated —
//!   skipped. The pet idle animations (`:54288-54291` / `:54331-54334`)
//!   are `IsTownPet`-gated — skipped. The sitting (`AI_007_TryForcingSitting`)
//!   is `!TownCritter`-gated (`:54265`) — skipped.
//! * The danger scan runs in the sim pre-pass (above); the state 3/4/16/17
//!   partner write, the flee hand-off (`TownPartnerWrite::Flee`) and the
//!   stinky / attack-type branches are town-NPC-only.
//! * `Main.IsItStorming` — stamped by the sim as `Npc::town_storming`
//!   (`world_sim/npcs.rs`), gated on `y / 16 < worldSurface` in `flag`.
//! * The integration tail is `UpdateNPC`'s post-AI gravity + the port's
//!   flyer-collision stand-in (`npc.rs::integrate_flyer_collision`), the
//!   `ai_066_crawler_family` shape — the C#'s `UpdateCollision` slope pass
//!   granularity is the established bat/fish reconcile deviation.
//!
//! ## RNG by construction
//!
//! The arm's `Main.rand` draws, in per-tick C# order (all on the caller's
//! `UnifiedRandom`): the danger response at the head (`:54182`'s
//! `Next(300)` / `:54216`'s `Next(120)`) before the state machine; the idle
//! walk-start `Next(300)` + the critter
//! `Next(200, 400)` (`:54369-54373`) OR the avoidFalling turn `Next(120)`
//! (`:54381`); the idle `Next(80)` turn (`:54405`); the walk-end
//! `Next(300)` + the critter `Next(100)` (`:54443-54447`); the
//! avoidFalling walk-stop `Next(50)` (`:54639`); the state-8 standoff exit
//! `Next(60)` ×2 (`:54918`/`:54920`); the stuck-detector
//! `Next(300)` + the critter `Next(200, 400)` (`:54858-54862`). The Frog's
//! wet flee `Next(500, 700)` (`:54260`). `TargetClosest` and the tile
//! probes draw NOTHING.
#![allow(dead_code)] // the shared town helper re-export + test surface

use crate::npc::Npc;
use crate::npc_ai_town::{
    self as town, get_walk_prediction, find_good_resting_spot,
};
use crate::npc_target::{target_closest, TargetCandidate, NO_TARGET};
use tr_core::unified_random::UnifiedRandom;
use tr_core::World;

/// `NPCID.Sets.TownCritter` members this module ports (the census above).
pub fn is_ported_critter(net_id: i32) -> bool {
    // a04-s152-3 - the gold pair joins the subset: both are `TownCritter`
    // (`NPCID.cs:4827`) and the step's table gates already name 445 (the
    // Frog row at `:53669`).
    matches!(net_id, 361 | 362 | 364 | 366 | 367 | 443 | 445)
}

/// The per-tick context the arm reads besides the NPC and the world.
pub struct TownCritterCtx<'a> {
    /// The `Main.player` slots — feeds the head's `TargetClosest`
    /// (`:53894`). The port has one session player.
    pub players: &'a [TargetCandidate],
    /// `Main.EverLastingTicker` for the selection's `targetSetFrame`
    /// (`NPC.cs:78736`) — 0 until the ticker is plumbed (S1-D-3p).
    pub ticker: u64,
}

/// `NPC.UpdateHomeTileState` (`NPC.cs:53516-53527`) — the home-tile write.
/// The port's `Npc.home` folds homeless + the tiles (the town module's
/// seam); the message-60 send is the wiring's (RNG-free either way).
fn update_home_tile_state(npc: &mut Npc, x: i32, y: i32) {
    npc.home = Some((x, y));
}

/// One fixed step of the aiStyle-7 town-critter path
/// (`NPC.cs:53578-56198`, the TownCritter subset), in C# order. `npc`
/// must carry the kind's `SetDefaults` box (`kind.size()`). The machine
/// writes velocity / ai / localAI / direction / home; it does NOT
/// integrate position (the caller runs the gravity + collision tail).
pub fn town_critter_step(
    npc: &mut Npc,
    world: &World,
    ctx: &TownCritterCtx,
    rng: &mut UnifiedRandom,
) {
    let net_id = npc.kind.net_id();
    debug_assert!(is_ported_critter(net_id), "the ported TownCritter subset");
    // `NPC.cs:53793-53797` — the waterfowl takeoff, BEFORE the state machine:
    // `if ((type == 362 || type == 364 || ...) && Main.netMode != 1 &&
    // (velocity.Y > 4f || velocity.Y < -4f || wet)) { Transform(type + 1);
    // return; }` (the 602/608 pair routes to `waterfowl_walker_step`). The
    // port queues `NPC.Transform` on the `wants_transform` seam — the sim
    // drain resolves 363/365 (`world_sim/npcs.rs:13639-13672`) — and returns
    // before the head, so the duck never runs one tick of the walk state.
    // `wet` is stamped by the caller (`npc.rs::ai_007_town_critter`).
    if matches!(net_id, 362 | 364) && (npc.vy > 4.0 || npc.vy < -4.0 || npc.wet) {
        npc.wants_transform = Some(net_id + 1);
        return;
    }
    let (w, h) = npc.size();

    // `:53595-53611` — flag, the go-home weather gate.
    let flag = world.raining
        || !world.day_time
        || world.eclipse
        || world.slime_rain
        || (npc.town_storming && npc.y / 16.0 < world.world_surface as f32);
    // `Main.IsItStorming && position.Y / 16 < worldSurface` — the sim stamps
    // `Main.IsItStorming` as `Npc::town_storming` every slot turn.

    // `:53891-53908` — the critter head: select + face the target, stamp
    // the home tile on the first grounded tick.
    if town::town_critter(net_id) && npc.target == 255 {
        target_closest(npc, world, ctx.players, true, 7, ctx.ticker);
        // `NPC.cs:53894-53898` reads `Main.player[this.target]`; the fixed
        // 256-slot array always has that entry (`TargetClosest` normally
        // clamps the 255 sentinel to slot 0, `:78685-78688`), but the port's
        // `players` is a slot-indexed slice that can be shorter than 256. Use
        // the C# inactive dummy shape for a sentinel/stale target instead of
        // indexing past the slice.
        let p = ctx.players.get(npc.target as usize).unwrap_or(&NO_TARGET);
        if npc.x < p.x {
            npc.facing = 1;
            npc.sprite_dir = npc.facing;
        }
        if npc.x > p.x {
            npc.facing = -1;
            npc.sprite_dir = npc.facing;
        }
        if npc.home.is_none() {
            // `:53904-53907` — UpdateHomeTileState(homeless, (int)((X + width/2)
            // / 16), homeTileY). The C# forwards the homeTileY FIELD — the
            // `-1` declaration default (`:6567`), never re-assigned on this
            // path — so a critter's ideal rest pair is (homeX, -1) for life.
            // The port folds homeless into home.
            let hx = ((npc.x + w / 2.0) / 16.0) as i32;
            update_home_tile_state(npc, hx, -1);
        }
    } else if npc.home.is_none() && npc.vy == 0.0 {
        // `:53909-53912` — the non-critter home stamp (the shimmering gate
        // folds false — the port has no shimmering critters).
        let hx = (npc.x + w * 0.5) as i32 / 16;
        let hy = ((npc.y + h + 4.0) / 16.0) as i32;
        update_home_tile_state(npc, hx, hy);
    }

    // `:53913-53916` — the tile coords + the resting-spot floor.
    // `:53407-53414` — AI_007_FindGoodRestingSpot opens with
    // `floorX = homeTileX; floorY = homeTileY;` and returns UNCHANGED when
    // either is -1. The critter stamp above leaves homeTileY at -1, so the
    // floor keeps the pair it wrote — (homeX, -1) — and
    // `IsInAGoodRestingSpot`'s `tileX == idealRestX && tileY == idealRestY`
    // never holds (the shared helper's own early-return is mirrored here so
    // `npc_ai_town.rs` stays untouched; the sibling aiStyle-3 critter module
    // reads the pair the same way).
    let num6 = (npc.x + w / 2.0) as i32 / 16;
    let num7 = ((npc.y + h + 1.0) / 16.0) as i32;
    let (floor_x, floor_y) = match npc.home {
        Some((x, y)) if x != -1 && y != -1 => {
            find_good_resting_spot(world, npc, &[], num6, num7, world.day_time)
        }
        Some(home) => home,
        None => (-1, -1),
    };

    // `:54032-54035` — the PoopBlock (tile 666) stink: not gated by townNPC
    // or TownCritter, so every aiStyle-7 NPC standing on it gets the repeated
    // buff 120 (`Main.netMode != 1` folds true single-player).
    if town::tile_at(world, num6, num7).is_some_and(|t| t.kind == 666) {
        npc.buffs.try_adding_repeated_buff(120, 180, 10);
    }

    // `:53921-53925` — directionY = -1, a zero direction latches +1.
    npc.direction_y = -1;
    if npc.facing == 0 {
        npc.facing = 1;
    }

    // `:54064-54072` — the flag census for the ported critters.
    let flag8 = matches!(net_id, 300 | 447 | 610); // false for the batch
    let flag10 = matches!(net_id, 361 | 445 | 687); // the Frog
    let flag12 = flag10; // flag9 false → flag12 = flag10
    // flag5 (talk) is always false for a critter.
    let flag5 = false;
    // `:54092-54236` — the danger response. The sibling scan runs in the
    // sim's slot pre-pass (`npc_ai_critter::danger_scan`, stamped on
    // `Npc::critter_danger`; `Main.netMode != 1` is the single-player fold),
    // so only the response arm runs here, at the C#'s pre-state-machine
    // position. `PrettySafe` is -1 for every ported critter.
    let flag17 = npc.critter_danger != 0;
    if flag17 {
        let currently_drowning = npc.wet && !flag12;
        crate::npc_ai_critter::danger_flee(
            npc, world, num6, floor_x, flag12, currently_drowning, rng,
        );
    }

    // `:54238` — the state machine.
    if npc.ai[0] == 0.0 {
        // `:54244-54247` — the stinky latch (buff 120, `:93323-93326`): not
        // gated by townNPC/TownCritter, so a stinky critter also switches to
        // the walk state.
        if npc.buffs.find_buff_index(120).is_some() {
            npc.ai[0] = 1.0;
        }
        // `:54248-54251` — the localAI[3] countdown.
        if npc.local_ai[3] > 0.0 {
            npc.local_ai[3] -= 1.0;
        }
        // `:54257-54264` — the Frog's wet flee (flag10 | flag11, wet).
        if flag10 && npc.wet {
            npc.ai[0] = 1.0;
            npc.ai[1] = 200.0 + rng.next_range(500, 700) as f32;
            npc.ai[2] = 0.0;
            npc.local_ai[3] = 0.0;
            npc.net_update = true;
        } else {
            // `:54311-54386` — the critter else-branch (the !TownCritter
            // home-return at :54265 is skipped).
            // `:54313-54316` — flag8's 0.5 vx damp (false for the batch).
            if flag8 {
                npc.vx *= 0.5;
            }
            // `:54317-54328` — the 0.1 vx decay toward 0.
            if npc.vx > 0.1 {
                npc.vx -= 0.1;
            } else if npc.vx < -0.1 {
                npc.vx += 0.1;
            } else {
                npc.vx = 0.0;
            }
            // `:54335-54338` — the ai[1] countdown.
            if npc.ai[1] > 0.0 {
                npc.ai[1] -= 1.0;
            }
            // `:54339-54343` — the idle walk prediction.
            let mut flag21 = true;
            let probe_x = ((npc.x + w / 2.0 + 15.0 * npc.facing as f32) / 16.0) as i32;
            let probe_y = ((npc.y + h - 16.0) / 16.0) as i32;
            let currently_drowning = npc.wet && !flag12;
            let (_keep, avoid_falling2) = get_walk_prediction(
                world, npc, &[], num6, floor_x, flag12, currently_drowning, probe_x, probe_y,
            );
            // `:54344-54355` — the drown walk-start (the Frog skips it —
            // flag12 true; the duck's wet && !flag12 path).
            if npc.wet
                && !flag12
                && town::check_if_will_drown(town::drown_collision(world, npc.x, npc.y, w, h, true))
            {
                npc.ai[0] = 1.0;
                npc.ai[1] = 200.0 + rng.next_max(300) as f32;
                npc.ai[2] = 0.0;
                if town::town_critter(net_id) {
                    npc.ai[1] += rng.next_range(200, 400) as f32;
                }
                npc.local_ai[3] = 0.0;
                npc.net_update = true;
            }
            // `:54360-54363` — avoidFalling refuses the walk-start.
            if avoid_falling2 {
                flag21 = false;
            }
            // `:54364-54384` — the timer-expiry walk-start / turn.
            if npc.ai[1] <= 0.0 {
                if flag21 && !avoid_falling2 {
                    npc.ai[0] = 1.0;
                    npc.ai[1] = 200.0 + rng.next_max(300) as f32;
                    npc.ai[2] = 0.0;
                    if town::town_critter(net_id) {
                        npc.ai[1] += rng.next_range(200, 400) as f32;
                    }
                    npc.local_ai[3] = 0.0;
                    npc.net_update = true;
                } else {
                    npc.facing *= -1;
                    npc.ai[1] = 60.0 + rng.next_max(120) as f32;
                    npc.net_update = true;
                }
            }
        }
        // `:54387-54411` — the home-band direction flip / the Next(80)
        // 200-tick turn (the !flag || good-resting-spot gate).
        let good_rest = town::is_in_a_good_resting_spot(
            net_id, npc.ai[0], npc.wet, world.day_time, num6, num7, floor_x, floor_y,
        );
        if !flag || good_rest {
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
        // `:54413-54421` — the resting-spot return is !TownCritter-gated
        // (skipped for every ported critter).
        // `:54424` — flag22, the drown gate (the Frog's flag12 clears it).
        let flag22 = !flag12 && town::drown_collision(world, npc.x, npc.y, w, h, true);
        // `:54425-54439` — the home-band ai[1] drain + the countdown.
        if !flag22 {
            // `:54427-54437` — the !homeless && !tileDungeon home-band
            // drain (the port's home folds homeless; a critter with a home
            // outside the ±35 band drains 5 off the timer while walking
            // away, unless it stands on a dungeon tile).
            if npc.home.is_some()
                && !town::tile_at(world, num6, num7).is_some_and(|t| town::tile_dungeon(t.kind))
                && (num6 < floor_x - 35 || num6 > floor_x + 35)
            {
                if npc.x < (floor_x * 16) as f32 && npc.facing == -1 {
                    npc.ai[1] -= 5.0;
                } else if npc.x > (floor_x * 16) as f32 && npc.facing == 1 {
                    npc.ai[1] -= 5.0;
                }
            }
            npc.ai[1] -= 1.0;
        }
        // `:54440-54455` — the walk-end idle arm.
        if npc.ai[1] <= 0.0 {
            npc.ai[0] = 0.0;
            npc.ai[1] = 300.0 + rng.next_max(300) as f32;
            npc.ai[2] = 0.0;
            if town::town_critter(net_id) {
                npc.ai[1] -= rng.next_max(100) as f32;
            } else {
                npc.ai[1] += rng.next_max(900) as f32;
            }
            npc.local_ai[3] = 60.0;
            npc.net_update = true;
        }
        // `:54488-54575` — the walk velocity. num21 = 1, num22 = 0.07 for
        // the batch (the 614/299/539/538/639-645/flag9/625/flag8 overrides
        // are all false; the friendly-flee :54530 needs flag17|flag22).
        let mut num21 = 1.0f32;
        let mut num22 = 0.07f32;
        if npc.friendly && (flag17 || flag22) {
            num21 = 1.5 + (1.0 - npc.hp as f32 / npc.max_hp as f32) * 0.9;
            num22 = 0.1;
        }
        // `:54542-54552` — the Frog's wet swim (flag10 && wet).
        if flag10 && npc.wet {
            if npc.vx.abs() < 0.05 && npc.vy.abs() < 0.05 {
                npc.vx += num21 * 10.0 * npc.facing as f32;
            } else {
                npc.vx *= 0.9;
            }
        } else if npc.vx < -num21 || npc.vx > num21 {
            // `:54553-54558` — the over-cap grounded brake.
            if npc.vy == 0.0 {
                npc.vx *= 0.8;
                npc.vy *= 0.8;
            }
        } else if npc.vx < num21 && npc.facing == 1 {
            // `:54560-54566`.
            npc.vx += num22;
            if npc.vx > num21 {
                npc.vx = num21;
            }
        } else if npc.vx > -num21 && npc.facing == -1 {
            // `:54568-54575` — the C#'s `> num21` clamp is a vanilla quirk
            // (it never fires on the negative accel); kept 1:1.
            npc.vx -= num22;
            if npc.vx > num21 {
                npc.vx = num21;
            }
        }
        // `:54576-54591` — the StepDown / StepUp.
        let home_y = npc.home.map(|(_, y)| y).unwrap_or(-1);
        let mut flag23 = true;
        if (home_y * 16 - 32) as f32 > npc.y {
            flag23 = false;
        }
        if !flag23 && npc.vy == 0.0 {
            town::step_down(world, npc);
        }
        if npc.vy >= 0.0 {
            town::town_step_up(world, npc, flag23);
        }
        // `:54592-54821` — the grounded obstacle / jump block.
        if npc.vy == 0.0 {
            let num23 = ((npc.x + w / 2.0 + 15.0 * npc.facing as f32) / 16.0) as i32;
            let num24 = ((npc.y + h - 16.0) / 16.0) as i32;
            let num25 = 180.0f32;
            let (mut keepwalking3, mut avoid_falling3) = get_walk_prediction(
                world, npc, &[], num6, floor_x, flag12, flag22, num23, num24,
            );
            let mut flag24 = false;
            // `:54600-54618` — the drown jump is isLikeATownNPC-gated
            // (false for the critters) — skipped, flag25 stays false.
            let flag25 = false;
            // `:54619-54643` — the avoidFalling walk-stop.
            if avoid_falling3 && !flag24 {
                let num29 = ((npc.x + w / 2.0) / 16.0) as i32;
                let mut num30 = 0;
                for num31 in -1..=1 {
                    if town::tile_at(world, num29 + num31, num24 + 1)
                        .is_some_and(|t| town::nactive(t) && town::raw_solid(t.kind))
                    {
                        num30 += 1;
                    }
                }
                if num30 <= 2 {
                    if npc.vx != 0.0 {
                        npc.net_update = true;
                    }
                    keepwalking3 = false;
                    avoid_falling3 = false;
                    npc.ai[0] = 0.0;
                    npc.ai[1] = 50.0 + rng.next_max(50) as f32;
                    npc.ai[2] = 0.0;
                    npc.local_ai[3] = 40.0;
                }
            }
            // `:54644-54649` — the stuck-at-X direction flip.
            if npc.x == npc.local_ai[3] && !flag24 {
                npc.facing *= -1;
                npc.net_update = true;
                npc.local_ai[3] = num25;
            }
            // `:54650-54664` — the drown countdown / the -1 latch.
            if flag22 && !flag24 {
                if npc.local_ai[3] > num25 {
                    npc.local_ai[3] = num25;
                }
                if npc.local_ai[3] > 0.0 {
                    npc.local_ai[3] -= 1.0;
                }
            } else {
                npc.local_ai[3] = -1.0;
            }
            // `:54665-54668` — the three probe tiles + the short flag.
            let tile5 = town::tile_at(world, num23, num24 - 2);
            let tile4 = town::tile_at(world, num23, num24 - 1);
            let tile3 = town::tile_at(world, num23, num24);
            let flag26 = (h as i32) / 16 < 3;
            // `:54669-54706` — the door open is townNPC-gated (skipped).
            // `:54709-54821` — the obstacle jump ladder.
            let moving_forward = (npc.vx < 0.0 && npc.facing == -1)
                || (npc.vx > 0.0 && npc.facing == 1);
            if moving_forward {
                let mut flag27 = false;
                let mut flag28 = false;
                let solid5 = tile5.is_some_and(|t| {
                    town::nactive(t) && town::raw_solid(t.kind) && !town::raw_solid_top(t.kind)
                });
                let solid4 = tile4.is_some_and(|t| {
                    town::nactive(t) && town::raw_solid(t.kind) && !town::raw_solid_top(t.kind)
                });
                let solid3 = tile3.is_some_and(|t| {
                    town::nactive(t) && town::raw_solid(t.kind) && !town::top_slope(t)
                });
                // `:54713-54738` — the 3-tile wall (the -6 jump).
                if solid5 && (!flag26 || solid4) {
                    if !town::solid_tiles_versatile(world, num23 - npc.facing * 2, num23 - npc.facing, num24 - 5, num24 - 1)
                        && !town::solid_tiles(world, num23, num23, num24 - 5, num24 - 3)
                    {
                        npc.vy = -6.0;
                        npc.net_update = true;
                    } else if flag17 {
                        // `:54729-54732` — fleeing into the wall: the standoff
                        // (flag28) + the turn.
                        flag28 = true;
                        flag27 = true;
                    } else if !flag25 {
                        flag27 = true;
                    }
                } else if solid4 {
                    // `:54739-54755` — the 2-tile wall (the -5 jump).
                    if !town::solid_tiles_versatile(world, num23 - npc.facing * 2, num23 - npc.facing, num24 - 4, num24 - 1)
                        && !town::solid_tiles(world, num23, num23, num24 - 4, num24 - 2)
                    {
                        npc.vy = -5.0;
                        npc.net_update = true;
                    } else if flag17 {
                        // `:54746-54749` — the fleeing standoff.
                        flag28 = true;
                        flag27 = true;
                    } else {
                        flag27 = true;
                    }
                } else if npc.y + h - (num24 * 16) as f32 > 20.0 && solid3 {
                    // `:54756-54772` — the step-up (the -4.4 jump).
                    if !town::solid_tiles_versatile(world, num23 - npc.facing * 2, num23, num24 - 3, num24 - 1)
                    {
                        npc.vy = -4.4;
                        npc.net_update = true;
                    } else if flag17 {
                        // `:54763-54766` — the fleeing standoff.
                        flag28 = true;
                        flag27 = true;
                    } else {
                        flag27 = true;
                    }
                } else if avoid_falling3 {
                    // `:54773-54788` — the ledge turn.
                    if !flag25 {
                        flag27 = true;
                    }
                    if flag17 {
                        // `:54779-54782` — the fleeing standoff, no turn.
                        flag28 = true;
                    }
                }
                // `:54789-54796` — the fleeing standoff: park and enter
                // state 8 (240 ticks).
                if flag28 {
                    keepwalking3 = false;
                    npc.vx = 0.0;
                    npc.ai[0] = 8.0;
                    npc.ai[1] = 240.0;
                    npc.net_update = true;
                }
                // `:54797-54802` — the obstacle direction + velocity flip.
                if flag27 {
                    npc.facing *= -1;
                    npc.vx *= -1.0;
                    npc.net_update = true;
                }
                // `:54803-54807` — keepwalking refreshes the timer.
                if keepwalking3 {
                    npc.ai[1] = 90.0;
                    npc.net_update = true;
                }
                // `:54808-54811` — a jump latches the stuck-X.
                if npc.vy < 0.0 {
                    npc.local_ai[3] = npc.x;
                }
            }
            // `:54813-54816` — the wet jump boost.
            if npc.vy < 0.0 && npc.wet {
                npc.vy *= 1.2;
            }
            // `:54817-54820` — the critter jump boost (×1.2, !flag8).
            if npc.vy < 0.0 && town::town_critter(net_id) && !flag8 {
                npc.vy *= 1.2;
            }
            // `:54823-54850` — the flag15 (IsTownSlime) airborne ledge
            // brake — false for every ported critter (the module doc).
        }
        // `:54852-54868` — the 30-tick stuck detector. `localAI[2]++ >= 30f`
        // is a POST-increment (the comparison reads the OLD value: the body
        // fires on the 31st stuck tick), and the gravity probe reads the
        // LIVE `NPC.gravity` (`velocity + new Vector2(0f, gravity)`), i.e.
        // the tick's depth/wet-scaled `depth_gravity`, not a fixed 0.3.
        let stuck_shape = npc.old_x == npc.x
            && npc.old_y == npc.y
            && npc.old_vx == npc.vx
            && npc.old_vy == npc.vy + npc.depth_gravity(world)
            && !flag17;
        let stuck_count = npc.local_ai[2];
        if stuck_shape && stuck_count >= 30.0 {
            npc.local_ai[2] = 0.0;
            npc.ai[0] = 1.0;
            npc.ai[1] = 200.0 + rng.next_max(300) as f32;
            npc.ai[2] = 0.0;
            if town::town_critter(net_id) {
                npc.ai[1] += rng.next_range(200, 400) as f32;
            }
            npc.facing *= -1;
            npc.vx *= -1.0;
            npc.net_update = true;
        } else if stuck_shape {
            npc.local_ai[2] += 1.0;
        }
    } else if npc.ai[0] == 8.0 {
        // `:54893-54922` — the standoff hold (state 8) is its own TOP-LEVEL
        // state-machine arm (sibling of state 0/1, NOT gated on velocity.Y):
        // the parked critter decays vx and counts ai[1] down; the timer
        // refreshes while a threat is still stamped (`:54897-54901`), and
        // expiry draws `Next(60)` twice (`:54918`/`:54920`).
        npc.vx *= 0.8;
        npc.ai[1] -= 1.0;
        if npc.ai[1] < 60.0 && flag17 {
            npc.ai[1] = 180.0;
            npc.net_update = true;
        }
        if npc.ai[1] <= 0.0 {
            npc.ai[0] = 0.0;
            npc.ai[1] = 60.0 + rng.next_max(60) as f32;
            npc.ai[2] = 0.0;
            npc.local_ai[3] = 30.0 + rng.next_max(60) as f32;
            npc.net_update = true;
        }
    }

    // `:55792-55830` — the flag13 (== flag10 here) wet tail: the Frog's
    // swim-timer pin, the wall/world-edge bounce, the waterline hover and
    // the no-water drift.
    if flag12 && npc.wet {
        if flag10 {
            npc.ai[1] = 50.0; // `:55794-55797`
        }
        let (cx, cy) = npc.center();
        let col = (cx / 16.0) as i32;
        // `:55800-55805` — collideX or the 5-tile world margins.
        if npc.collide_x
            || (col < 5 && npc.facing == -1)
            || (col > world.width - 5 && npc.facing == 1)
        {
            npc.facing *= -1;
            npc.vx *= -0.25;
            npc.net_update = true;
        }
        // `:55806-55825` — GetWaterLine at the truncated centre tile.
        if let Some(line) = crate::collision::get_water_line(world, col, (cy as i32) >> 4) {
            let cy1 = cy + 1.0;
            if cy > line {
                npc.vy -= 0.8;
                if npc.vy < -4.0 {
                    npc.vy = -4.0;
                }
                if cy1 + npc.vy < line {
                    npc.vy = line - cy1;
                }
            } else {
                npc.vy = npc.vy.min(line - cy1);
            }
        } else {
            npc.vy -= 0.2; // `:55826-55829`
        }
    }
}

#[cfg(test)]
mod tests {
    //! Witness tests — WRITTEN, NOT RUN (code-only mode). Each pins one
    //! C# branch against its citation; the RNG witnesses mirror the cited
    //! `Next` calls on a cloned `UnifiedRandom` and compare the stream
    //! state so a drifted draw order fails by construction.
    use super::*;
    use crate::npc::NpcKind;

    fn ground() -> World {
        let mut w = World::new("t".into(), 200, 120);
        w.world_surface = 30.0;
        w.day_time = true;
        // A flat floor at row 60.
        for x in 0..w.width {
            if let Some(t) = w.tile_mut(x, 60) {
                t.kind = 1; // dirt
                t.flags |= tr_core::tile::FLAG_ACTIVE;
            }
        }
        w
    }

    fn cand(x: f32, y: f32) -> TargetCandidate {
        TargetCandidate {
            active: true,
            dead: false,
            ghost: false,
            x,
            y,
            width: 20,
            height: 42,
            aggro: 0,
            item_animation: 0,
            npc_type_no_aggro: false,
            tank_pet: None,
        }
    }

    fn duck(x: f32, y: f32) -> Npc {
        Npc::new(NpcKind::Duck, x, y, 1, 0.0)
    }

    fn ctx<'a>(players: &'a [TargetCandidate]) -> TownCritterCtx<'a> {
        TownCritterCtx { players, ticker: 0 }
    }

    #[test]
    fn the_head_faces_the_target_and_stamps_the_home_tile() {
        // `:53891-53908` — a targetless critter faces the player and
        // stamps home on the first tick.
        let w = ground();
        let players = [cand(1200.0, 900.0)];
        let mut n = duck(1000.0, 944.0); // feet on row 60 (944 + 26 = 970)
        n.target = 255;
        n.vy = 0.0;
        let mut rng = UnifiedRandom::new(0);
        town_critter_step(&mut n, &w, &ctx(&players), &mut rng);
        assert_eq!(n.facing, 1, "the player is to the right");
        assert_eq!(n.sprite_dir, 1);
        assert!(n.home.is_some(), "the home tile stamps");
        assert_eq!(n.direction_y, -1, ":53921");
    }

    #[test]
    fn the_idle_decay_zeroes_a_small_velocity() {
        // `:54317-54328` — the 0.1 decay; a vx inside [-0.1, 0.1] zeroes.
        let w = ground();
        let players = [cand(1000.0, 900.0)];
        let mut n = duck(1000.0, 944.0);
        n.target = 0;
        n.home = Some((62, 60));
        n.ai[0] = 0.0;
        n.ai[1] = 500.0; // no walk-start this tick
        n.vx = 0.05;
        n.local_ai[3] = 100.0; // no Next(80) turn
        let mut rng = UnifiedRandom::new(0);
        let mut mirror = rng.clone();
        town_critter_step(&mut n, &w, &ctx(&players), &mut rng);
        assert_eq!(n.vx, 0.0, "the dead-band zeroes");
        // `:54405` — `Main.rand.Next(80) == 0 && localAI[3] == 0f`: the
        // draw is FIRST and fires every in-band idle tick; only the
        // LATCH is gated by localAI[3] (here it stays > 0, no turn).
        let _ = mirror.next_max(80);
        assert_eq!(rng, mirror, "the Next(80) turn roll always draws");
        assert_eq!(n.local_ai[3], 99.0, "no 200 latch: localAI[3] stays set");
    }

    #[test]
    fn the_walk_accelerates_toward_the_cap_one() {
        // `:54560-54566` — vx < 1 && direction 1 → += 0.07, clamp 1.
        let w = ground();
        let players = [cand(1000.0, 900.0)];
        let mut n = duck(1000.0, 944.0);
        n.target = 0;
        n.home = Some((62, 60));
        n.ai[0] = 1.0;
        n.ai[1] = 500.0;
        n.vx = 0.0;
        n.vy = 0.0;
        n.facing = 1;
        let mut rng = UnifiedRandom::new(0);
        town_critter_step(&mut n, &w, &ctx(&players), &mut rng);
        assert_eq!(n.vx, 0.07, "one accel step");
    }

    #[test]
    fn the_walk_end_arms_the_critter_idle_timer() {
        // `:54440-54455` — ai[1] <= 0 → ai[0] 0, ai[1] = 300 + Next(300)
        // - Next(100) (the critter arm), localAI[3] = 60.
        let w = ground();
        let players = [cand(1000.0, 900.0)];
        let mut n = duck(1000.0, 944.0);
        n.target = 0;
        n.home = Some((62, 60));
        n.ai[0] = 1.0;
        n.ai[1] = 0.0; // expires this tick (the :54438 decrement → -1)
        n.vx = 0.0;
        n.vy = 0.0;
        let mut rng = UnifiedRandom::new(5);
        let mut mirror = rng.clone();
        town_critter_step(&mut n, &w, &ctx(&players), &mut rng);
        assert_eq!(n.ai[0], 0.0);
        let base = mirror.next_max(300);
        let crit = mirror.next_max(100);
        assert_eq!(n.ai[1], 300.0 + base as f32 - crit as f32);
        // `:54661` — the walk tail's drown `else` overwrites the arm's 60
        // with -1 in the SAME tick when flag22 is false.
        assert_eq!(n.local_ai[3], -1.0);
    }

    #[test]
    fn the_frog_wet_flee_arms_the_swim_timer() {
        // `:54257-54264` — the Frog (flag10) wet → ai[0] 1, ai[1] =
        // 200 + Next(500, 700).
        let w = ground();
        let players = [cand(1000.0, 900.0)];
        let mut n = Npc::new(NpcKind::Frog, 1000.0, 950.0, 1, 0.0);
        n.target = 0;
        n.home = Some((62, 60));
        n.ai[0] = 0.0;
        n.wet = true;
        let mut rng = UnifiedRandom::new(9);
        let mut mirror = rng.clone();
        town_critter_step(&mut n, &w, &ctx(&players), &mut rng);
        assert_eq!(n.ai[0], 1.0);
        let draw = mirror.next_range(500, 700);
        let _ = draw; // the flee arm's draw still fires (`:54260`)
        // `:55794-55797` — the wet tail overwrites the swim timer to 50 on
        // the same tick (flag10 && wet).
        assert_eq!(n.ai[1], 50.0, "the flag13 wet tail pins ai[1] to 50");
        assert_eq!(n.local_ai[3], 0.0);
    }

    #[test]
    fn a_wet_duck_queues_the_takeoff_transform() {
        // `:53793-53797` — a wet (or |vy| > 4) Duck 362 queues
        // Transform(363) and RETURNS before the state machine.
        let w = ground();
        let players = [cand(1200.0, 900.0)];
        let mut n = duck(1000.0, 944.0);
        n.target = 0;
        n.home = Some((62, -1));
        n.ai[0] = 0.0;
        n.wet = true;
        let mut rng = UnifiedRandom::new(0);
        let mirror = rng.clone();
        town_critter_step(&mut n, &w, &ctx(&players), &mut rng);
        assert_eq!(n.wants_transform, Some(363), "the Duck2 request");
        assert_eq!(n.kind, NpcKind::Duck, "the drain is the sim's job");
        assert_eq!(rng, mirror, "the takeoff draws nothing");
        assert_eq!(n.ai[0], 0.0, "no state machine this tick");
    }

    #[test]
    fn the_night_home_band_block_skips_a_sentinel_floor() {
        // `:54387` — at night `!flag` is false and the critter's floor is
        // (homeX, -1) (`:53411-53414`), so IsInAGoodRestingSpot never holds:
        // the ±25 band / Next(80) latch block is skipped, drawing nothing.
        let mut w = ground();
        w.day_time = false;
        let players = [cand(1000.0, 900.0)];
        let mut n = duck(1000.0, 944.0);
        n.target = 0;
        n.home = Some((62, -1));
        n.ai[0] = 0.0;
        n.ai[1] = 500.0;
        n.local_ai[3] = 0.0;
        n.facing = 1;
        let mut rng = UnifiedRandom::new(0);
        let mirror = rng.clone();
        town_critter_step(&mut n, &w, &ctx(&players), &mut rng);
        assert_eq!(rng, mirror, "no Next(80) draw at night");
        assert_eq!(n.facing, 1, "no home-band flip");
    }

    #[test]
    fn the_storm_above_the_surface_skips_the_home_band_block() {
        // `:53608-53611` — `Main.IsItStorming && position.Y / 16 <
        // worldSurface` sets `flag` true, so the `:54387` home-band block
        // (and its Next(80) draw) is skipped, as in the sibling critter core.
        let mut w = ground();
        w.world_surface = 100.0; // y = 944 → 944 / 16 = 59 < 100 (above surface)
        let players = [cand(1000.0, 900.0)];
        let mut n = duck(1000.0, 944.0);
        n.target = 0;
        n.home = Some((62, -1));
        n.ai[0] = 0.0;
        n.ai[1] = 500.0;
        n.local_ai[3] = 0.0;
        n.facing = 1;
        n.town_storming = true;
        let mut rng = UnifiedRandom::new(0);
        let mirror = rng.clone();
        town_critter_step(&mut n, &w, &ctx(&players), &mut rng);
        assert_eq!(rng, mirror, "no Next(80) draw during a storm above the surface");
        assert_eq!(n.facing, 1, "no home-band flip");
    }

    #[test]
    fn the_flee_standoff_state_eight_is_reachable() {
        // `:54893-54922` — `ai[0] == 8f` is its own top-level state-machine
        // arm (a sibling of state 1, NOT gated on velocity.Y): the parked
        // critter decays vx ×0.8 and counts ai[1] down; expiry returns to
        // state 0 with `Next(60)` twice (`:54918`/`:54920`).
        let w = ground();
        let players = [cand(1000.0, 900.0)];
        let mut n = duck(1000.0, 944.0);
        n.target = 0;
        n.home = Some((62, 60));
        n.ai[0] = 8.0;
        n.ai[1] = 5.0;
        n.vx = 1.0;
        n.facing = -1;
        n.critter_danger = 0; // flag17 false
        let mut rng = UnifiedRandom::new(11);
        let mut mirror = rng.clone();
        town_critter_step(&mut n, &w, &ctx(&players), &mut rng);
        assert_eq!(n.ai[0], 8.0, "the standoff arm runs while ai[0] == 8");
        assert_eq!(n.vx, 0.8, "velocity.X *= 0.8f");
        assert_eq!(n.ai[1], 4.0, "ai[1]--");
        assert_eq!(rng, mirror, "a hold tick draws nothing");
        // Expiry: ai[1] = 0 → -1 <= 0 → state 0, two Next(60) draws.
        n.ai[1] = 0.0;
        town_critter_step(&mut n, &w, &ctx(&players), &mut rng);
        assert_eq!(n.ai[0], 0.0);
        assert_eq!(n.ai[1], 60.0 + mirror.next_max(60) as f32);
        assert_eq!(n.ai[2], 0.0);
        assert_eq!(n.local_ai[3], 30.0 + mirror.next_max(60) as f32);
        assert_eq!(rng, mirror, "the state-8 exit census");
    }

    #[test]
    fn the_stuck_detector_fires_on_the_thirty_first_tick() {
        // `:54852` — `oldPosition == position && oldVelocity == velocity +
        // new Vector2(0f, gravity) && !flag17 && localAI[2]++ >= 30f`: the
        // post-increment compares the OLD counter (the body fires on the
        // 31st stuck tick), and the gravity probe reads the live
        // `NPC.gravity` (`:92137-92211`) — the depth-clamped 0.3 × 0.25.
        let w = ground();
        let players = [cand(1000.0, 900.0)];
        let mut n = duck(1000.0, 944.0);
        let (_, h) = n.size();
        n.y = 60.0 * 16.0 - h; // feet exactly on the row-60 floor top
        n.target = 0;
        n.home = Some((62, 60));
        n.ai[0] = 1.0;
        n.ai[1] = 500.0;
        n.vx = 1.0;
        n.vy = 0.0;
        n.facing = 1;
        n.critter_danger = 0;
        n.local_ai[2] = 29.0;
        let g = n.depth_gravity(&w);
        assert!((g - 0.075).abs() < 1e-5, "the live depth-clamped gravity");
        n.old_x = n.x;
        n.old_y = n.y;
        n.old_vx = n.vx;
        n.old_vy = n.vy + g;
        let mut rng = UnifiedRandom::new(7);
        let mut mirror = rng.clone();
        town_critter_step(&mut n, &w, &ctx(&players), &mut rng);
        assert_eq!(n.local_ai[2], 30.0, "post-increment: 29 → 30, no fire yet");
        assert_eq!(n.ai[0], 1.0, "no stick detected on the 30th tick");
        assert_eq!(rng, mirror, "the 30th stuck tick draws nothing");
        // The 31st stuck tick: old value 30 >= 30 → reset and flee.
        n.old_x = n.x;
        n.old_y = n.y;
        n.old_vx = n.vx;
        n.old_vy = n.vy + g;
        n.ai[1] = 500.0;
        town_critter_step(&mut n, &w, &ctx(&players), &mut rng);
        assert_eq!(n.local_ai[2], 0.0, "the trigger resets the counter");
        assert_eq!(n.ai[0], 1.0);
        let next = mirror.next_max(300);
        let crit = mirror.next_range(200, 400);
        assert_eq!(n.ai[1], 200.0 + next as f32 + crit as f32);
        assert_eq!(n.ai[2], 0.0);
        assert_eq!(n.facing, -1, "direction *= -1");
        assert_eq!(n.vx, -1.0, "velocity.X *= -1f");
        assert_eq!(rng, mirror, "the stuck-flip RNG census");
    }

    #[test]
    fn a_moving_critter_does_not_trip_the_stuck_detector() {
        // `:54852` — `oldPosition == position` is FALSE while walking: the
        // previous tick's pre-move latch (`integrate_town_collision`) is the
        // old position, one step behind the live position.
        let w = ground();
        let players = [cand(1000.0, 900.0)];
        let mut n = duck(1000.0, 944.0);
        let (_, h) = n.size();
        n.y = 60.0 * 16.0 - h;
        n.target = 0;
        n.home = Some((62, 60));
        n.ai[0] = 1.0;
        n.ai[1] = 500.0;
        n.vx = 1.0;
        n.vy = 0.0;
        n.facing = 1;
        n.critter_danger = 0;
        n.local_ai[2] = 30.0;
        let g = n.depth_gravity(&w);
        n.old_x = n.x - 1.0; // the previous tick's pre-move position
        n.old_y = n.y;
        n.old_vx = n.vx;
        n.old_vy = n.vy + g;
        let mut rng = UnifiedRandom::new(7);
        let mirror = rng.clone();
        town_critter_step(&mut n, &w, &ctx(&players), &mut rng);
        assert_eq!(n.local_ai[2], 30.0, "a moving critter is not stuck");
        assert_eq!(n.facing, 1, "no stuck flip");
        assert_eq!(rng, mirror, "no stuck flip RNG draw");
    }

    #[test]
    fn a_critter_on_a_poop_block_gets_the_stink_buff() {
        // `:54032-54035` — tile 666 → TryAddingRepeatedBuff(120, 180) for any
        // aiStyle-7 NPC, critters included.
        let mut w = ground();
        let players = [cand(1000.0, 900.0)];
        let mut n = duck(1000.0, 944.0);
        let (w0, h0) = n.size();
        let col = ((n.x + w0 / 2.0) as i32) / 16;
        let row = ((n.y + h0 + 1.0) / 16.0) as i32;
        w.tile_mut(col, row).unwrap().kind = 666;
        n.target = 0;
        n.home = Some((62, 60));
        n.ai[0] = 0.0;
        n.ai[1] = 500.0;
        let mut rng = UnifiedRandom::new(3);
        town_critter_step(&mut n, &w, &ctx(&players), &mut rng);
        assert!(
            n.buffs.find_buff_index(120).is_some(),
            "the PoopBlock adds the repeated stink buff"
        );
        assert_eq!(n.ai[0], 1.0, "the stink latch switches to the walk state");
    }

    #[test]
    fn a_stinky_critter_switches_to_the_walk_state() {
        // `:54244-54247` — `if (stinky) ai[0] = 1f;` is not TownCritter-gated.
        let w = ground();
        let players = [cand(1000.0, 900.0)];
        let mut n = duck(1000.0, 944.0);
        n.target = 0;
        n.home = Some((62, 60));
        n.ai[0] = 0.0;
        n.ai[1] = 500.0;
        n.local_ai[3] = 100.0;
        n.buffs.add_buff(120, 180);
        let mut rng = UnifiedRandom::new(0);
        town_critter_step(&mut n, &w, &ctx(&players), &mut rng);
        assert_eq!(n.ai[0], 1.0, "buff 120 forces the walk state");
        assert_eq!(n.local_ai[3], 99.0, "the countdown still runs");
    }

    #[test]
    fn a_dungeon_tile_suppresses_the_home_band_drain() {
        // `:54427` — `!Main.tileDungeon[tile[num6, num7].type]` guards the
        // -5 ai[1] drain outside the ±35 band.
        let players = [cand(1000.0, 900.0)];
        let make = |tile_kind: u16| {
            let mut w = ground();
            let mut n = duck(1000.0, 944.0);
            let (w0, h0) = n.size();
            let col = ((n.x + w0 / 2.0) as i32) / 16;
            let row = ((n.y + h0 + 1.0) / 16.0) as i32;
            let t = w.tile_mut(col, row).unwrap();
            t.kind = tile_kind;
            t.flags |= tr_core::tile::FLAG_ACTIVE;
            n.target = 0;
            n.home = Some((10, -1)); // floor (10, -1): outside the ±35 band
            n.ai[0] = 1.0;
            n.ai[1] = 500.0;
            n.vx = 0.0;
            n.vy = 0.0;
            n.facing = 1;
            (w, n)
        };
        let (w_dun, mut n_dun) = make(41);
        let mut rng = UnifiedRandom::new(0);
        town_critter_step(&mut n_dun, &w_dun, &ctx(&players), &mut rng);
        assert_eq!(n_dun.ai[1], 499.0, "dungeon tile: only the -1 countdown");
        let (w_dirt, mut n_dirt) = make(1);
        let mut rng2 = UnifiedRandom::new(0);
        town_critter_step(&mut n_dirt, &w_dirt, &ctx(&players), &mut rng2);
        assert_eq!(n_dirt.ai[1], 494.0, "dirt tile: the -5 home-band drain fires");
    }

    #[test]
    fn a_wet_frog_bounces_off_a_wall_and_pins_the_swim_timer() {
        // `:55792-55805` — flag13 && wet: ai[1] = 50, collideX flips the
        // direction and multiplies vx by -0.25.
        let mut w = ground();
        w.day_time = false; // flag true: the :54387 home-band block is skipped
        let players = [cand(1000.0, 900.0)];
        let mut n = Npc::new(NpcKind::Frog, 1000.0, 950.0, 1, 0.0);
        n.target = 0;
        n.home = Some((62, 60));
        n.ai[0] = 0.0;
        n.ai[1] = 500.0;
        n.vx = 1.0;
        n.facing = 1;
        n.wet = true;
        n.collide_x = true;
        let mut rng = UnifiedRandom::new(9);
        town_critter_step(&mut n, &w, &ctx(&players), &mut rng);
        assert_eq!(n.ai[1], 50.0, "the wet tail pins the swim timer");
        assert_eq!(n.facing, -1, "collideX flips the direction");
        assert_eq!(n.vx, -0.25, "collideX multiplies vx by -0.25");
        assert!(n.net_update);
    }
}
