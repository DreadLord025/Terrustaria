//! The aiStyle-115 family — the ladybugs (`NPC.AI()`'s
//! `else if (this.aiStyle == 115) { this.AI_115_LadyBugs(); }` arm,
//! `NPC.cs:41545-41548`; the machine `AI_115_LadyBugs`,
//! `NPC.cs:48159-48293`). W4-e26, CODE-ONLY MODE (no compiler invoked;
//! the witness tests below are written, not run). All `NPC.cs` line
//! numbers are the 1.4.6.2 decompile; the 1.4.5.8 anchors this doc was
//! first written against sit +579 in the machine body and +41/+44 in the
//! SetDefaults rows.
//!
//! NOT the projectile aiStyle 115 — that is a different system
//! (`Projectile.cs`); this module owns the NPC style.
//!
//! The aiStyle-115 family — the Lady Bugs and the Stinkbug
//! (`NPC.AI_115_LadyBugs`, `NPC.cs:48159-48293`, dispatched at
//! `:41545-41548`). W4-d33, research/25 row 115, CODE-ONLY MODE (no
//! compiler invoked; the witness tests below are written, not run).
//!
//! ## Census
//!
//! The family has THREE vanilla members: the LadyBug 604 / GoldLadyBug
//! 605 (`ID/NPCID.cs:12279-12281`; the shared `SetDefaults` row
//! `NPC.cs:16804-16822`) and the Stinkbug 669 (`:12409`; row
//! `:17511-17524`). The census of `this.aiStyle = 115;` returns exactly
//! those two `SetDefaults` rows (`:16808`, `:17515`) — no projectile-space
//! user. The
//! port's roster carries the three kinds (LadyBug 604 / GoldLadyBug 605 /
//! Stinkbug 669) and `npc.rs` dispatches `115 => axis_style115` (its axis
//! match, `Npc::axis_style115`); the `FindFrame` case for 604/605/669 rides
//! `ladybug_find_frame` (`npc.rs`'s find-frame dispatch, a04-s057-9).
//!
//! ## The machine
//!
//! The wind-drifting critter with a walk mode: `ai[0]` is the flight
//! ANGLE, `ai[1]` the scale seed (0.7-0.9), `ai[2]` the mode (0 fly,
//! 1 walk).
//!
//! The non-client head (`:48161-48199`): the `ai[1] == 0` scale seed
//! `NextFloat()*0.2 + 0.7`; the `--localAI[0] <= 0` re-roll (reset
//! `Next(60,181)`): the `Next(5) == 0` mode flip — fly→walk zeroes
//! `ai[0]`; walk→fly runs TargetClosest + the random-angle pick
//! (`NextFloat()*2π`, the >700-px `AngleTo + NextFloatDirection()*0.3`
//! override) — then the UNCONDITIONAL second TargetClosest + angle
//! pick (the C# runs BOTH — the walk→fly pick is overwritten the same
//! tick, but its DRAWS stay; verbatim).
//!
//! `scale = ai[1]` (`NPC.cs:48200`; the 1.4.5.8 anchor sits 579 lines up).
//!
//! Fly mode (`:48201-48250`): the desired velocity
//! `ai[0].ToRotationVector2() + (windSpeedTarget*0.8, 0)`, the 0.0125
//! Lerp. A falling vy probes the 4-row centre column (solid OR liquid)
//! — each hit NEGATES the angle and damps vy ×0.9 (the per-row loop,
//! no break). A rising vy scans the 30-row column (NO break — the flag
//! ORs every row); no hit negates the angle + damps. The collideX
//! reflect: `ai[0] = -ai[0] + π`, `vx *= -0.2`.
//!
//! Walk mode (`:48251-48291`): a falling vy probes the 4-row
//! direction-shifted column for LIQUID only — a hit runs TargetClosest,
//! `vy = -1`, mode 0, the `-π/2 + NextFloat()*π/4` upward angle (the
//! >700 override), netUpdate + RETURN. A non-zero vy damps vx ×0.98 and
//! Lerps vy toward 2 at 0.005; a zero vy Lerps toward
//! `(direction, 0)` at 0.05, adds 0.2 gravity, and the collideX flips
//! the facing + `vx *= -0.2` + netUpdate.
//!
//! The tail (`:48292`): `direction = vx > 0 ? 1 : -1` — the 0-on-tie
//! folds to -1 (NOT Math.Sign).
//!
//! ## RNG order (by construction)
//!
//! The scale seed: ONE NextFloat. The re-roll: Next(60,181), Next(5);
//! the mode-flip pick (walk→fly only): NextFloat (+ NextFloatDirection
//! when >700); then the unconditional pick: NextFloat (+ the
//! direction). The walk-mode liquid escape: NextFloat (+ the
//! direction). TargetClosest is RNG-free; the probes draw nothing.
//!
//! ## FindFrame cases 604/605/669
//!
//! `NPC.cs:67836-67874` (the two cases are identical): the counter
//! advances ONLY while moving (`velocity != Zero`), wrapping at 8;
//! `vy == 0` picks the walk rows 0-3 (`counter/2`), else the fly rows
//! 4-7. `Main.npcFrameCount[604/605/669] = 8`. [`ladybug_find_frame`]
//! ports the pair.

// ---- The module keeps ONE body of the aiStyle-115 machine: `ai_115_step`
// below (wired at `Npc::axis_style115`, `npc.rs`'s `115 =>` arm). The W4-d33
// `style115_step` copy is folded into it (a04-s057-5) — no second
// translation survives. It reads the runtime tileSolid table (192 solid);
// the FindFrame arm is still separate. ----

use crate::npc::Npc;
use crate::npc_target::{target_closest, TargetCandidate, NO_TARGET};
use tr_core::tiledata::TILE_SOLID;
use tr_core::{UnifiedRandom, World};


/// The type-604/605/669 `SetDefaults` rows (`NPC.cs:16804-16822`: width/
/// height 16806/16807, aiStyle 16808, noGravity 16815). The C# row is
/// SHARED but
/// `rarity`/`catchItem` are kind-specific (`:16817-16821`), so each kind
/// gets its own const rather than one merged row.
#[allow(dead_code)] // the const data rows are pinned by the unit tests only
pub struct LadyBugDefaults {
    pub width: i32,
    pub height: i32,
    pub ai_style: i32,
    pub damage: i32,
    pub defense: i32,
    pub life_max: i32,
    /// `(SoundType, Style)` — `SoundID.NPCHit1`.
    pub hit_sound: (i32, i32),
    /// `(SoundType, Style)` — `SoundID.NPCDeath1`.
    pub death_sound: (i32, i32),
    pub npc_slots: f32,
    pub no_gravity: bool,
    /// `catchItem = type - 604 + 4361` (4361/4362).
    pub catch_item_base: i32,
    /// The Gold 605's rarity 3.
    pub gold_rarity: i32,
}

/// `NPC.cs:16804-16822` — the type-604 row of the shared
/// `else if (type == 604 || type == 605)`: `rarity` keeps the head
/// default 0 (`if (num2 == 605)` guards the 3), `catchItem = 604 - 604
/// + 4361`.
#[allow(dead_code)] // pinned by the unit tests only
pub const LADY_BUG: LadyBugDefaults = LadyBugDefaults {
    width: 10,
    height: 10,
    ai_style: 115,
    damage: 0,
    defense: 0,
    life_max: 5,
    hit_sound: (3, 1),
    death_sound: (4, 1),
    npc_slots: 0.25,
    no_gravity: true,
    catch_item_base: 4361,
    gold_rarity: 0,
};

/// The Gold 605 twin of the same row (`NPC.cs:16817-16821`):
/// `if (num2 == 605) rarity = 3;` plus `catchItem = 605 - 604 + 4361`.
#[allow(dead_code)] // pinned by the unit tests only
pub const GOLD_LADY_BUG: LadyBugDefaults = LadyBugDefaults {
    width: 10,
    height: 10,
    ai_style: 115,
    damage: 0,
    defense: 0,
    life_max: 5,
    hit_sound: (3, 1),
    death_sound: (4, 1),
    npc_slots: 0.25,
    no_gravity: true,
    catch_item_base: 4362,
    gold_rarity: 3,
};

/// The type-669 Stinkbug row (`NPC.cs:17511-17524`), verbatim - the
/// same stats, `catchItem = 5132`, no rarity write.
#[allow(dead_code)] // pinned by the unit tests only
pub const STINKBUG: LadyBugDefaults = LadyBugDefaults {
    width: 10,
    height: 10,
    ai_style: 115,
    damage: 0,
    defense: 0,
    life_max: 5,
    hit_sound: (3, 1),
    death_sound: (4, 1),
    npc_slots: 0.25,
    no_gravity: true,
    catch_item_base: 5132,
    gold_rarity: 0, // no rarity write — the head default stands
};

/// `Main.npcFrameCount[604/605/669]` = 8 (`Main.cs:2109`, the
/// `npcFrameCount` table initializer at entries 604/605/669).
#[allow(dead_code)] // pinned by the unit tests only
pub const LADY_BUG_FRAME_COUNT: u32 = 8;

/// The target slot's candidate — the style16 `target_of` fallback. A
/// stale/sentinel `target` clamps to slot 0; an EMPTY slice (a test or
/// front-end tick with no player) falls back to the C# inactive dummy
/// slot instead of indexing (`npc_target::target_closest`'s convention,
/// `npc_target.rs:282`).
fn target_of<'a>(npc: &Npc, players: &'a [TargetCandidate]) -> &'a TargetCandidate {
    let i = if npc.target >= 0 && (npc.target as usize) < players.len() {
        npc.target as usize
    } else {
        0
    };
    players.get(i).unwrap_or(&NO_TARGET)
}

/// `NPC.FindFrame` cases 604/605/669 (`NPC.cs:67836-67874`) — the counter
/// pair (the style73 convention): the counter advances ONLY while moving,
/// wrapping at 8; `vy == 0` picks the walk rows (`counter/2`), else the fly
/// rows (`4 + counter/2`). Returns `(frame.Y, frameCounter)` with the row
/// already scaled by `frame_height` — the C# `frame.Y = num * row`
/// (`:67848`/`:67852`). The `spriteDirection = direction` write is the
/// caller's.
pub fn ladybug_find_frame(frame_height: u32, frame_counter: f32, vx: f32, vy: f32) -> (u32, f32) {
    let mut counter = frame_counter;
    if vx != 0.0 || vy != 0.0 {
        counter += 1.0;
        if counter >= 8.0 {
            counter = 0.0;
        }
    }
    let row = if vy == 0.0 {
        (counter as i32 / 2) as u32
    } else {
        (4 + counter as i32 / 2) as u32
    };
    (frame_height * row, counter)
}



/// `Utils.ToRotationVector2` (`Utils.cs:1733-1736`): `((float)cos(f),
/// (float)sin(f))` — the f64 trig over the f32 angle.
fn to_rotation_vector2(f: f32) -> (f32, f32) {
    ((f as f64).cos() as f32, (f as f64).sin() as f32)
}

/// `MathHelper.Lerp(a, b, t)` — `a + (b - a) * t` (the XNA scalar form;
/// `Vector2.Lerp` applies it per component).
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// `Vector2.Distance` — `sqrt(DistanceSquared)`, f32 sum, f64 sqrt cast
/// back (the `npc_ai_style64.rs` convention).
fn vector_distance(ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let dx = ax - bx;
    let dy = ay - by;
    ((dx * dx + dy * dy) as f64).sqrt() as f32
}

/// `Entity.AngleTo` (`Entity.cs:185-188`): `(float)Math.Atan2(dest.Y -
/// Center.Y, dest.X - Center.X)` — the f64 atan2 over the f32 deltas.
fn angle_to(cx: f32, cy: f32, dx: f32, dy: f32) -> f32 {
    ((dy - cy) as f64).atan2((dx - cx) as f64) as f32
}

/// The arm's `Main.tileSolid[type]` read — the RUNTIME table: the
/// generated `TILE_SOLID` verbatim. `WorldGen.cs:15800`/`:16708` clear the
/// living-tree leaves (`tileSolid[192] = false`), but the later Piles pass
/// restores them (`WorldGen.cs:19609`, `tileSolid[192] = true`), so 192 IS
/// solid at runtime (the `npc_ai_style64.rs`/`npc_ai_style65.rs`
/// `tile_solid_runtime` precedent). `tileSolidTop` (platforms) is NOT in
/// this set.
fn tile_solid_runtime(kind: u16) -> bool {
    TILE_SOLID.has(kind)
}

/// `Tile.nactive()` (`Tile.cs:240-247`): active AND not actuated-off.
fn nactive(t: &tr_core::tile::Tile) -> bool {
    t.active() && !t.inactive()
}


/// `Entity.Center` (`Entity.cs:50-55`) for a player candidate.
fn candidate_center(p: &TargetCandidate) -> (f32, f32) {
    (p.x + p.width as f32 / 2.0, p.y + p.height as f32 / 2.0)
}

/// The `ai[0]` roll + the >700px redirect, shared by the rearm tail
/// (`:48192-48196`), the perch→fly toggle (`:48183-48187`) and the perch
/// water-launch (`:48265-48269`, which passes the π/4 - π/2 base). ONE
/// `NextFloat()`; the redirect adds ONE `NextFloatDirection()` only when
/// the target is > 700px away. `base_angle` is the roll's scale factor:
/// `2π` for the rearm/toggle, `π/4` (offset `-π/2`) for the launch.
fn roll_angle(
    npc: &Npc,
    players: &[TargetCandidate],
    rng: &mut UnifiedRandom,
    scale: f32,
    offset: f32,
) -> f32 {
    let mut a = rng.next_float() * scale + offset;
    let (cx, cy) = npc.center();
    let (px, py) = candidate_center(target_of(npc, players));
    if vector_distance(cx, cy, px, py) > 700.0 {
        a = angle_to(cx, cy, px, py) + rng.next_float_direction() * 0.3;
    }
    a
}

/// One fixed step of the aiStyle-115 arm (`NPC.cs:48159-48293`), in C#
/// order. `wind_speed_target` is `Main.windSpeedTarget` (the sim stamps
/// it; the solo path passes 0); `ticker` feeds `TargetClosest`'s
/// `targetSetFrame` (0 until plumbed — the S1-D-3p precedent); `rng` is
/// the caller's `Main.rand` (`UpdateNPCs`) stream. `net_mode` is the C#'s
/// `Main.netMode`: the whole rearm block is `if (Main.netMode != 1)`
/// (`:48161-48199`), so a net client passes 1 and consumes no rearm RNG.
pub fn ai_115_step(
    npc: &mut Npc,
    world: &World,
    players: &[TargetCandidate],
    wind_speed_target: f32,
    ticker: u64,
    net_mode: i32,
    rng: &mut UnifiedRandom,
) {
    // `:48161-48199` — the rearm block, gated on `Main.netMode != 1`.
    if net_mode != 1 {
        // `:48163-48167` — the one-time scale latch.
        if npc.ai[1] == 0.0 {
            npc.ai[1] = rng.next_float() * 0.2 + 0.7;
            npc.net_update = true;
        }
        // `:48168` — the decrement runs EVERY tick, BEFORE the expiry test.
        npc.local_ai[0] -= 1.0;
        if npc.local_ai[0] <= 0.0 {
            // `:48170` — the rearm timer.
            npc.local_ai[0] = rng.next_range(60, 181) as f32;
            // `:48171` — the 1/5 perch toggle.
            if rng.next_max(5) == 0 {
                if npc.ai[2] == 0.0 {
                    // `:48173-48178` — fly → perch.
                    npc.ai[2] = 1.0;
                    npc.ai[0] = 0.0;
                    npc.net_update = true;
                } else if npc.ai[2] == 1.0 {
                    // `:48179-48189` — perch → fly: TargetClosest, then the
                    // roll (OVERWRITTEN by the tail roll below — the C#
                    // draws both).
                    target_closest(npc, world, players, true, 115, ticker);
                    npc.ai[2] = 0.0;
                    npc.ai[0] = roll_angle(npc, players, rng, std::f32::consts::TAU, 0.0);
                    npc.net_update = true;
                }
            }
            // `:48191-48197` — the unconditional tail: TargetClosest + the
            // roll/redirect (the second roll wins).
            target_closest(npc, world, players, true, 115, ticker);
            npc.ai[0] = roll_angle(npc, players, rng, std::f32::consts::TAU, 0.0);
            npc.net_update = true;
        }
    }

    // `:48200` — scale rides the latched ai[1] every tick.
    npc.scale = npc.ai[1];

    if npc.ai[2] == 0.0 {
        // `:48201-48250` — the flight.
        // `:48203-48205` — the aim vector + the wind drift + the 1/80
        // blend (0.0125 = 1/80).
        let (mut ax, ay) = to_rotation_vector2(npc.ai[0]);
        ax += wind_speed_target * 0.8;
        npc.vx = lerp(npc.vx, ax, 0.0125);
        npc.vy = lerp(npc.vy, ay, 0.0125);
        // `:48206-48222` — falling: the 4-tile down-scan, solid OR
        // liquid → flip the aim + damp ×0.9 per blocking tile.
        if npc.vy > 0.0 {
            let (cx, cy) = npc.center();
            let tx = (cx as i32) / 16;
            let ty = (cy as i32) / 16;
            for row in ty..ty + 4 {
                if let Some(t) = world.tile(tx, row) {
                    if (nactive(t) && tile_solid_runtime(t.kind)) || t.liquid > 0 {
                        npc.ai[0] = 0.0 - npc.ai[0];
                        if npc.vy > 0.0 {
                            npc.vy *= 0.9;
                        }
                    }
                }
            }
        }
        // `:48223-48244` — rising: the 30-tile down-scan for ANY solid
        // OR liquid; none → flip the aim + damp ONCE.
        if npc.vy < 0.0 {
            let mut found = false;
            let (cx, cy) = npc.center();
            let tx = (cx as i32) / 16;
            let ty = (cy as i32) / 16;
            for row in ty..ty + 30 {
                if let Some(t) = world.tile(tx, row) {
                    if (nactive(t) && tile_solid_runtime(t.kind)) || t.liquid > 0 {
                        found = true;
                    }
                }
            }
            if !found {
                npc.ai[0] = 0.0 - npc.ai[0];
                if npc.vy < 0.0 {
                    npc.vy *= 0.9;
                }
            }
        }
        // `:48245-48249` — the wall bounce.
        if npc.collide_x {
            npc.ai[0] = 0.0 - npc.ai[0] + std::f32::consts::PI;
            npc.vx *= -0.2;
        }
    } else {
        // `:48251-48291` — the perch.
        // `:48253-48274` — falling: the 4-tile down-scan at
        // centerX/16 + direction for LIQUID only → the water launch.
        if npc.vy > 0.0 {
            let (cx, cy) = npc.center();
            let tx = (cx as i32) / 16 + npc.facing;
            let ty = (cy as i32) / 16;
            for row in ty..ty + 4 {
                if let Some(t) = world.tile(tx, row) {
                    if t.liquid > 0 {
                        target_closest(npc, world, players, true, 115, ticker);
                        npc.vy = -1.0;
                        npc.ai[2] = 0.0;
                        npc.ai[0] = roll_angle(
                            npc,
                            players,
                            rng,
                            std::f32::consts::FRAC_PI_4,
                            -std::f32::consts::FRAC_PI_2,
                        );
                        npc.net_update = true;
                        // `:48271` — the RETURN: the direction tail
                        // (`:48292`) does NOT run on the launch tick.
                        return;
                    }
                }
            }
        }
        // `:48275-48279` — airborne perch: the X damp + the Y sink blend.
        if npc.vy != 0.0 {
            npc.vx *= 0.98;
            npc.vy = lerp(npc.vy, 2.0, 0.005);
        } else {
            // `:48280-48290` — grounded perch: the walk blend + the
            // 0.2 gravity + the wall turn.
            npc.vx = lerp(npc.vx, npc.facing as f32, 0.05);
            npc.vy = lerp(npc.vy, 0.0, 0.05);
            npc.vy += 0.2;
            if npc.collide_x {
                npc.facing *= -1;
                npc.vx *= -0.2;
                npc.net_update = true;
            }
        }
    }
    // `:48292` — the direction tail (every tick but the launch return).
    npc.facing = if npc.vx > 0.0 { 1 } else { -1 };
}


#[cfg(test)]
mod d33_tests {
    use super::*;
    use crate::npc::NpcKind;
    use tr_core::tile::{Tile, FLAG_ACTIVE};

    /// A 604-shaped NPC (the style73 placeholder convention).
    fn bug(x: f32, y: f32) -> Npc {
        let d = &LADY_BUG;
        let mut n = Npc::new(NpcKind::Zombie, x, y, 1, 0.0);
        n.size_override = Some((d.width as f32, d.height as f32));
        n.hp = d.life_max;
        n.max_hp = d.life_max;
        n.facing = 1;
        n.ai[1] = 0.8; // the scale seed already rolled
        n.local_ai[0] = 50.0; // no re-roll this tick
        n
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

    fn air() -> World {
        World::new("t".into(), 400, 300)
    }

    /// `NPC.cs:16804-16822` + `:17511-17524` - the two rows.
    #[test]
    fn w4_d33_s115_the_defaults_rows() {
        let d = &LADY_BUG;
        assert_eq!((d.width, d.height), (10, 10));
        assert_eq!(d.ai_style, 115);
        assert_eq!((d.damage, d.defense, d.life_max), (0, 0, 5));
        assert_eq!(d.hit_sound, (3, 1));
        assert_eq!(d.death_sound, (4, 1));
        assert_eq!(d.npc_slots, 0.25);
        assert!(d.no_gravity);
        assert_eq!(d.catch_item_base, 4361);
        assert_eq!(d.gold_rarity, 0, "604 keeps the head rarity 0 (:16816-16820)");
        let g = &GOLD_LADY_BUG;
        assert_eq!((g.width, g.height, g.ai_style), (10, 10, 115));
        assert_eq!(g.catch_item_base, 4362, "605 - 604 + 4361 (:16821)");
        assert_eq!(g.gold_rarity, 3, "the `if (num2 == 605) rarity = 3` (:16817-16819)");
        assert_eq!(STINKBUG.catch_item_base, 5132);
        assert_eq!(STINKBUG.gold_rarity, 0);
        assert_eq!(LADY_BUG_FRAME_COUNT, 8);
    }

    /// `:48163-48167` — the scale seed: ONE NextFloat, 0.7-0.9.
    #[test]
    fn w4_d33_s115_the_scale_seed() {
        let w = air();
        let players = [cand(100000.0, 100000.0)];
        let mut rng = UnifiedRandom::new(115);
        let mut oracle = UnifiedRandom::new(115);
        let mut n = bug(100.0, 100.0);
        n.ai[1] = 0.0;
        ai_115_step(&mut n, &w, &players, 0.0, 7, 0, &mut rng);
        let f = oracle.next_float();
        assert_eq!(n.ai[1], f * 0.2 + 0.7);
        assert_eq!(n.scale, n.ai[1]);
        assert_eq!(rng.peek(), oracle.peek(), "one draw only");
    }

    /// `:48168-48198` — the re-roll: Next(60,181), Next(5); the
    /// walk→fly flip draws TWO angle picks (the first overwritten,
    /// both consumed); the fly→walk flip draws only the tail pick.
    #[test]
    fn w4_d33_s115_the_reroll_double_pick() {
        let w = air();
        let players = [cand(200.0, 100.0)]; // within 700 — no direction draws
        // A seed whose Next(5) == 0 so the toggle actually fires.
        let mut seed = 0;
        loop {
            let mut probe = UnifiedRandom::new(seed);
            let _ = probe.next_range(60, 181);
            if probe.next_max(5) == 0 {
                break;
            }
            seed += 1;
        }
        let mut rng = UnifiedRandom::new(seed);
        let mut oracle = rng.clone();
        let mut n = bug(100.0, 100.0);
        n.local_ai[0] = 1.0; // -- → 0 → the re-roll
        n.ai[2] = 1.0; // walk → the flip arm
        ai_115_step(&mut n, &w, &players, 0.0, 7, 0, &mut rng);
        oracle.next_range(60, 181);
        let flip = oracle.next_max(5);
        assert_eq!(flip, 0, "the seed fires the toggle");
        oracle.next_float(); // the walk→fly pick (overwritten)
        oracle.next_float(); // the unconditional pick
        assert_eq!(rng, oracle, "the double-pick order");
        assert_eq!(n.ai[2], 0.0, "the flip landed");
        assert!(n.net_update);
        // Fly→walk arm (`:48173-48178`): Next(5) == 0 flips to walk and
        // draws only the unconditional tail pick.
        let mut rng2 = UnifiedRandom::new(seed);
        let mut oracle2 = rng2.clone();
        let mut n2 = bug(100.0, 100.0);
        n2.local_ai[0] = 1.0;
        n2.ai[2] = 0.0;
        ai_115_step(&mut n2, &w, &players, 0.0, 7, 0, &mut rng2);
        oracle2.next_range(60, 181);
        assert_eq!(oracle2.next_max(5), 0, "the seed fires the toggle");
        oracle2.next_float(); // the unconditional tail pick only
        assert_eq!(rng2, oracle2, "the single tail pick");
        assert_eq!(n2.ai[2], 1.0, "the fly→walk flip landed");
        assert!(n2.net_update);
    }

    /// `:48201-48205` - the fly Lerp: the angle vector + wind*0.8 at
    /// 0.0125.
    #[test]
    fn w4_d33_s115_the_fly_lerp() {
        let w = air();
        let players = [cand(100000.0, 100000.0)];
        let mut rng = UnifiedRandom::new(115);
        let mut n = bug(100.0, 100.0);
        n.ai[0] = 0.0; // due right
        n.vx = 0.0;
        n.vy = 0.0;
        ai_115_step(&mut n, &w, &players, 0.5, 7, 0, &mut rng);
        // value = (1 + 0.4, 0); v' = v + (value - v)*0.0125.
        assert!((n.vx - 1.4 * 0.0125).abs() < 1e-6, "vx {}", n.vx);
        assert_eq!(n.vy, 0.0);
    }

    /// `:48245-48249` — the collideX reflect: angle = -angle + π,
    /// vx ×-0.2.
    #[test]
    fn w4_d33_s115_the_collide_reflect() {
        let w = air();
        let players = [cand(100000.0, 100000.0)];
        let mut rng = UnifiedRandom::new(115);
        let mut n = bug(100.0, 100.0);
        n.ai[0] = 0.5;
        n.collide_x = true;
        n.vx = 1.0;
        ai_115_step(&mut n, &w, &players, 0.0, 7, 0, &mut rng);
        assert!((n.ai[0] - (-0.5 + std::f32::consts::PI)).abs() < 1e-5);
        // The Lerp ran first; the reflect then scales the blended vx.
        assert!(n.vx < 0.0, "the reflected vx");
    }

    /// `:48253-48274` — the walk-mode liquid escape: vy=-1, mode 0,
    /// the -π/2..-π/4 angle, the RETURN skips the tail facing.
    #[test]
    fn w4_d33_s115_the_liquid_escape() {
        let mut w = air();
        // Water in the direction-shifted column below the centre.
        let n0 = bug(100.0, 100.0);
        let col = (n0.x + 5.0) as i32 / 16 + 1;
        let row = (n0.y + 5.0) as i32 / 16;
        let i = w.index(col, row);
        w.tiles[i].liquid = 100;
        let players = [cand(200.0, 100.0)];
        let mut rng = UnifiedRandom::new(115);
        let mut oracle = UnifiedRandom::new(115);
        let mut n = bug(100.0, 100.0);
        n.ai[2] = 1.0; // walk
        n.vy = 1.0; // falling
        n.vx = 5.0; // the tail facing would flip to +1 — the return skips it
        n.facing = 1;
        ai_115_step(&mut n, &w, &players, 0.0, 7, 0, &mut rng);
        let f = oracle.next_float();
        assert_eq!(rng.peek(), oracle.peek(), "the escape pick");
        assert_eq!(n.vy, -1.0);
        assert_eq!(n.ai[2], 0.0);
        let want = f * (std::f32::consts::PI / 4.0) - std::f32::consts::FRAC_PI_2;
        assert!((n.ai[0] - want).abs() < 1e-6);
        assert!(n.net_update);
    }

    /// `:48280-48290` — the ground walk: the 0.05 Lerp toward
    /// (direction,0), the +0.2 gravity, the collideX flip.
    #[test]
    fn w4_d33_s115_the_ground_walk() {
        let w = air();
        let players = [cand(100000.0, 100000.0)];
        let mut rng = UnifiedRandom::new(115);
        let mut n = bug(100.0, 100.0);
        n.ai[2] = 1.0;
        n.vy = 0.0;
        n.vx = 0.0;
        ai_115_step(&mut n, &w, &players, 0.0, 7, 0, &mut rng);
        assert!((n.vx - 0.05).abs() < 1e-6, "the 0.05 Lerp");
        assert_eq!(n.vy, 0.2);
        assert_eq!(n.facing, 1);
        let mut n = bug(100.0, 100.0);
        n.ai[2] = 1.0;
        n.vy = 0.0;
        n.collide_x = true;
        ai_115_step(&mut n, &w, &players, 0.0, 7, 0, &mut rng);
        assert!(n.net_update);
        // The flip made facing -1, then the tail re-faces from vx
        // (0.05 * -0.2 = -0.01 < 0 → -1).
        assert_eq!(n.facing, -1);
    }

    /// `NPC.cs:67836-67874` — the moving-only counter, the walk/fly
    /// row split, and the `frame.Y = height * row` scaling.
    #[test]
    fn w4_d33_s115_the_find_frame_split() {
        // Still: the counter holds, the walk row 1 (height 10 → frame.Y 10).
        assert_eq!(ladybug_find_frame(10, 3.0, 0.0, 0.0), (10, 3.0));
        // Moving: the counter advances; vy != 0 → the fly row (4+2) * 10.
        assert_eq!(ladybug_find_frame(10, 3.0, 1.0, 0.0), (20, 4.0));
        assert_eq!(ladybug_find_frame(10, 3.0, 0.0, 1.0), (60, 4.0));
        // The 8 wrap: row 0, frame.Y 0.
        assert_eq!(ladybug_find_frame(10, 7.0, 1.0, 0.0), (0, 0.0));
    }

    /// `NPC.cs:48163-48198` — a scripted multi-tick witness: every tick
    /// forces `local_ai[0]` to expire and mirrors the C# rearm draws on a
    /// cloned `UnifiedRandom` (timer, toggle, the conditional toggle roll,
    /// the tail roll), asserting the stream, mode and angle per tick.
    #[test]
    fn w4_e26_s115_the_rearm_sequence_mirrors_csharp_draws() {
        let w = air();
        let players = [cand(300.0, 300.0)];
        let mut n = bug(280.0, 280.0);
        let mut rng = UnifiedRandom::new(604);
        let mut mirror = rng.clone();
        let (px, py) = candidate_center(&players[0]);
        let (cx, cy) = n.center();
        let far = vector_distance(cx, cy, px, py) > 700.0;
        for tick in 0..40 {
            n.local_ai[0] = 1.0; // force the rearm this tick
            let timer = mirror.next_range(60, 181) as f32;
            let toggle = mirror.next_max(5);
            let mode = n.ai[2];
            let next_mode = if toggle == 0 {
                if mode == 0.0 {
                    1.0
                } else if mode == 1.0 {
                    mirror.next_float(); // the overwritten walk→fly pick
                    0.0
                } else {
                    mode
                }
            } else {
                mode
            };
            let tail = if far {
                let _ = mirror.next_float(); // the overwritten roll
                angle_to(cx, cy, px, py) + mirror.next_float_direction() * 0.3
            } else {
                mirror.next_float() * std::f32::consts::TAU
            };
            let prev_vy = n.vy;
            ai_115_step(&mut n, &w, &players, 0.3, 7, 0, &mut rng);
            assert_eq!(n.local_ai[0], timer, "timer @{tick}");
            assert_eq!(n.ai[2], next_mode, "mode @{tick}");
            assert_eq!(rng, mirror, "stream @{tick}");
            let want = if next_mode == 0.0 {
                let vy = lerp(prev_vy, to_rotation_vector2(tail).1, 0.0125);
                if vy < 0.0 { -tail } else { tail }
            } else {
                tail
            };
            assert_eq!(n.ai[0], want, "angle @{tick}");
        }
    }
}

#[cfg(test)]
mod tests {
    //! Witness tests — WRITTEN, NOT RUN (code-only mode). Each pins one
    //! C# branch against its citation; the RNG witnesses mirror the
    //! cited draws on a cloned `UnifiedRandom` and compare the stream
    //! state (`PartialEq`) so a drifted draw order fails by construction.
    use super::*;
    use tr_core::tile::{Tile, FLAG_ACTIVE};

    fn air() -> World {
        World::new("t".into(), 400, 300)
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

    /// A ladybug body: the C#'s 10×10 box (`NPC.cs:16806-16807`), 5 HP,
    /// the scale latch pre-set so the one-time draw stays out of the way
    /// unless a test wants it; `local_ai[0]` high so no rearm fires.
    fn bug(x: f32, y: f32) -> Npc {
        let mut n = Npc::new(crate::npc::NpcKind::LadyBug, x, y, 1, 0.0);
        n.ai[1] = 1.0;
        n.local_ai[0] = 1000.0;
        n
    }

    fn solid(w: &mut World, x: i32, y: i32) {
        let i = w.index(x, y);
        w.tiles[i] = Tile { kind: 1, ..Default::default() };
        w.tiles[i].flags |= FLAG_ACTIVE;
    }

    /// `NPC.cs:48163-48167` — the one-time scale latch: ONE NextFloat,
    /// `* 0.2 + 0.7`, netUpdate; ai[1] != 0 never re-draws.
    #[test]
    fn w4_e26_s115_the_scale_latch_draws_once() {
        let w = air();
        let players = [cand(2000.0, 1500.0)];
        let mut n = bug(1600.0, 1500.0);
        n.ai[1] = 0.0;
        let mut rng = UnifiedRandom::new(7);
        let mut mirror = rng.clone();
        let want = mirror.next_float() * 0.2 + 0.7;
        ai_115_step(&mut n, &w, &players, 0.0, 0, 0, &mut rng);
        assert_eq!(n.ai[1], want, ":48165");
        assert_eq!(n.scale, want, ":48200");
        assert!(n.net_update, ":48166");
        assert_eq!(rng, mirror, "exactly one NextFloat");
        // A second tick with ai[1] set draws nothing for the latch.
        let mut rng2 = UnifiedRandom::new(7);
        let before = rng2.clone();
        n.local_ai[0] = 1000.0;
        ai_115_step(&mut n, &w, &players, 0.0, 0, 0, &mut rng2);
        assert_eq!(rng2, before, "no rearm, no latch — zero draws");
    }

    /// `NPC.cs:48203-48205` — the flight blend: aim = ToRotationVector2
    /// (ai[0]) + wind*0.8 on X, velocity = Lerp(v, aim, 0.0125).
    #[test]
    fn w4_e26_s115_the_flight_blends_toward_the_wind_drifted_aim() {
        let w = air();
        let players = [cand(2000.0, 1500.0)];
        let mut n = bug(1600.0, 1500.0);
        n.ai[0] = 0.0; // aim = (1, 0)
        n.vx = 0.0;
        n.vy = 0.0;
        let mut rng = UnifiedRandom::new(7);
        ai_115_step(&mut n, &w, &players, 0.5, 0, 0, &mut rng);
        // aim.X = cos(0) + 0.5*0.8 = 1.4; aim.Y = sin(0) = 0.
        assert_eq!(n.vx, lerp(0.0, 1.4, 0.0125), ":48204-48205");
        assert_eq!(n.vy, lerp(0.0, 0.0, 0.0125), ":48205");
    }

    /// `NPC.cs:48206-48222` — the falling down-scan: a solid 2 rows down
    /// flips the aim and damps ×0.9 (one blocking tile → one damp).
    #[test]
    fn w4_e26_s115_the_falling_scan_flips_and_damps_per_tile() {
        let mut w = air();
        let players = [cand(2000.0, 1500.0)];
        // centre at tile (100, 100); a solid at row 102 (inside the 4).
        solid(&mut w, 100, 102);
        let mut n = bug(1600.0 - 5.0, 1600.0 - 5.0);
        n.ai[0] = 1.0;
        n.vy = 2.0;
        let mut rng = UnifiedRandom::new(7);
        ai_115_step(&mut n, &w, &players, 0.0, 0, 0, &mut rng);
        // The blend runs first (vy stays > 0), then the scan flips+damps.
        assert_eq!(n.ai[0], -1.0, ":48215");
        let blended = lerp(2.0, (1.0f32 as f64).sin() as f32, 0.0125);
        assert_eq!(n.vy, blended * 0.9, ":48218 — one damp");
    }

    /// `NPC.cs:48211-48221` — the falling scan runs the flip + ×0.9 damp
    /// on EVERY blocking row: two blockers flip twice (ai[0] restored,
    /// vy ×0.81); a liquid-only row blocks too.
    #[test]
    fn w4_e26_s115_the_falling_scan_applies_per_blocking_row() {
        let mut w = air();
        let players = [cand(2000.0, 1500.0)];
        solid(&mut w, 100, 102);
        solid(&mut w, 100, 103);
        let mut n = bug(1595.0, 1595.0);
        n.ai[0] = 1.0;
        n.vy = 2.0;
        let mut rng = UnifiedRandom::new(7);
        ai_115_step(&mut n, &w, &players, 0.0, 0, 0, &mut rng);
        assert_eq!(n.ai[0], 1.0, "two flips restore the angle");
        let blended = lerp(2.0, (1.0f32 as f64).sin() as f32, 0.0125);
        assert!((n.vy - blended * 0.81).abs() < 1e-6, "two damps: {}", n.vy);
        // A liquid-only row blocks exactly like a solid row.
        let mut w2 = air();
        let i = w2.index(100, 102);
        w2.tiles[i].liquid = 255;
        let mut n2 = bug(1595.0, 1595.0);
        n2.ai[0] = 1.0;
        n2.vy = 2.0;
        let mut rng2 = UnifiedRandom::new(7);
        ai_115_step(&mut n2, &w2, &players, 0.0, 0, 0, &mut rng2);
        assert_eq!(n2.ai[0], -1.0, "the liquid row flips");
        assert_eq!(n2.vy, blended * 0.9, "one damp");
    }

    /// `NPC.cs:48223-48244` — the rising up-scan: 30 clear rows → ONE
    /// flip + ONE damp; a solid within the 30 keeps the rise.
    #[test]
    fn w4_e26_s115_the_rising_scan_flips_once_when_clear() {
        let w = air();
        let players = [cand(2000.0, 1500.0)];
        let mut n = bug(1600.0 - 5.0, 1600.0 - 5.0);
        n.ai[0] = 1.0;
        n.vy = -2.0;
        let mut rng = UnifiedRandom::new(7);
        ai_115_step(&mut n, &w, &players, 0.0, 0, 0, &mut rng);
        assert_eq!(n.ai[0], -1.0, ":48238");
        let blended = lerp(-2.0, (1.0f32 as f64).sin() as f32, 0.0125);
        assert_eq!(n.vy, blended * 0.9, ":48241 — one damp, not per-tile");
        // A solid 20 rows down (inside the 30): the rise stands.
        let mut w2 = air();
        solid(&mut w2, 100, 114);
        let mut n2 = bug(1600.0 - 5.0, 1600.0 - 5.0);
        n2.ai[0] = 1.0;
        n2.vy = -2.0;
        let mut rng2 = UnifiedRandom::new(7);
        ai_115_step(&mut n2, &w2, &players, 0.0, 0, 0, &mut rng2);
        assert_eq!(n2.ai[0], 1.0, "no flip — the floor was found");
        assert_eq!(n2.vy, blended, "no damp");
    }

    /// `NPC.cs:48245-48249` — the wall bounce: ai[0] = -ai[0] + π,
    /// vx *= -0.2.
    #[test]
    fn w4_e26_s115_the_wall_bounce_turns_the_aim() {
        let w = air();
        let players = [cand(2000.0, 1500.0)];
        let mut n = bug(1600.0, 1500.0);
        n.ai[0] = 0.5;
        n.vx = 1.0;
        n.collide_x = true;
        let mut rng = UnifiedRandom::new(7);
        ai_115_step(&mut n, &w, &players, 0.0, 0, 0, &mut rng);
        assert_eq!(n.ai[0], -0.5 + std::f32::consts::PI, ":48247");
        let blended = lerp(1.0, (0.5f32 as f64).cos() as f32, 0.0125);
        assert_eq!(n.vx, blended * -0.2, ":48248");
    }

    /// `NPC.cs:48275-48279` — the airborne perch: vx *= 0.98, vy =
    /// Lerp(vy, 2, 0.005); no aim/flight writes.
    #[test]
    fn w4_e26_s115_the_airborne_perch_damps_and_sinks() {
        let w = air();
        let players = [cand(2000.0, 1500.0)];
        let mut n = bug(1600.0, 1500.0);
        n.ai[2] = 1.0; // perch
        n.vx = 2.0;
        n.vy = 1.0;
        let mut rng = UnifiedRandom::new(7);
        ai_115_step(&mut n, &w, &players, 0.0, 0, 0, &mut rng);
        assert_eq!(n.vx, 2.0 * 0.98, ":48277");
        assert_eq!(n.vy, lerp(1.0, 2.0, 0.005), ":48278");
        assert_eq!(n.ai[2], 1.0, "still perched");
    }

    /// `NPC.cs:48280-48290` — the grounded perch: the walk blend toward
    /// UnitX*direction, vy += 0.2, the collideX turn.
    #[test]
    fn w4_e26_s115_the_grounded_perch_walks_and_turns() {
        let w = air();
        let players = [cand(2000.0, 1500.0)];
        let mut n = bug(1600.0, 1500.0);
        n.ai[2] = 1.0;
        n.facing = 1;
        n.vx = 0.0;
        n.vy = 0.0;
        let mut rng = UnifiedRandom::new(7);
        ai_115_step(&mut n, &w, &players, 0.0, 0, 0, &mut rng);
        assert_eq!(n.vx, lerp(0.0, 1.0, 0.05), ":48282");
        assert_eq!(n.vy, 0.2, ":48283 (Lerp(0,0,.05)=0, +0.2)");
        // The wall turn: direction flips, vx kicks back.
        let mut n2 = bug(1600.0, 1500.0);
        n2.ai[2] = 1.0;
        n2.facing = 1;
        n2.vx = 1.0;
        n2.vy = 0.0;
        n2.collide_x = true;
        let mut rng2 = UnifiedRandom::new(7);
        ai_115_step(&mut n2, &w, &players, 0.0, 0, 0, &mut rng2);
        assert_eq!(n2.facing, -1, ":48286 — but the tail re-derives it");
        // The tail (`:48292`) re-derives facing from vx's sign: the
        // blended vx (lerp(1,1,.05)=1) *-0.2 = -0.2 < 0 → facing -1.
        assert_eq!(n2.vx, lerp(1.0, 1.0, 0.05) * -0.2, ":48287");
        assert!(n2.net_update, ":48288");
    }

    /// `NPC.cs:48253-48274` — the perch water-launch: liquid in the
    /// direction-offset down-scan → vy = -1, ai[2] = 0, the π/4 - π/2
    /// roll, netUpdate, and the RETURN (the direction tail skips).
    #[test]
    fn w4_e26_s115_the_perch_water_launch_returns_early() {
        let mut w = air();
        let players = [cand(1600.0, 1500.0)]; // near: no redirect draw
        // centre tile (100,100); facing +1 → scan column 101; liquid at
        // row 102 (inside the 4).
        let i = w.index(101, 102);
        w.tiles[i].liquid = 255;
        let mut n = bug(1600.0 - 5.0, 1600.0 - 5.0);
        n.ai[2] = 1.0;
        n.facing = 1;
        n.vy = 1.0;
        let mut rng = UnifiedRandom::new(7);
        let mut mirror = rng.clone();
        let want = mirror.next_float() * std::f32::consts::FRAC_PI_4
            - std::f32::consts::FRAC_PI_2;
        ai_115_step(&mut n, &w, &players, 0.0, 0, 0, &mut rng);
        assert_eq!(n.vy, -1.0, ":48263");
        assert_eq!(n.ai[2], 0.0, ":48264");
        assert_eq!(n.ai[0], want, ":48265");
        assert!(n.net_update, ":48270");
        assert_eq!(rng, mirror, "one NextFloat, no redirect (near)");
        // The RETURN: facing keeps its pre-step value (the tail skipped).
        assert_eq!(n.facing, 1, ":48271 return — no direction tail");
    }

    /// `NPC.cs:48168-48197` — the rearm RNG order: Next(60,181), Next(5),
    /// then the tail NextFloat (+ conditional NextFloatDirection). With
    /// the toggle NOT firing (Next(5) != 0) only the tail roll draws.
    #[test]
    fn w4_e26_s115_the_rearm_draws_in_csharp_order() {
        let w = air();
        let players = [cand(1600.0, 1500.0)]; // near: no redirect
        let mut n = bug(1600.0, 1500.0);
        n.local_ai[0] = 1.0; // expires this tick (decrement → 0)
        // Find a seed whose Next(5) != 0 so the toggle stays out. The latch
        // is pre-set (`bug()` sets ai[1]), so the step's FIRST draws are the
        // rearm pair — the probe must not skip a float first.
        let mut seed = 0;
        loop {
            let mut probe = UnifiedRandom::new(seed);
            let _ = probe.next_range(60, 181);
            if probe.next_max(5) != 0 {
                break;
            }
            seed += 1;
        }
        let mut rng = UnifiedRandom::new(seed);
        let mut mirror = rng.clone();
        let timer = mirror.next_range(60, 181) as f32;
        let toggle = mirror.next_max(5);
        assert_ne!(toggle, 0, "the seed keeps the toggle off");
        let angle = mirror.next_float() * std::f32::consts::TAU;
        ai_115_step(&mut n, &w, &players, 0.0, 0, 0, &mut rng);
        assert_eq!(n.local_ai[0], timer, ":48170");
        assert_eq!(n.ai[2], 0.0, "the toggle stayed off (fly mode)");
        // `:48192` rolls `angle`; the same tick's flight eases vy toward
        // sin(angle) and, while rising with no ceiling in the 30-tile
        // scan, `:48223-48244` overwrites ai[0] with -ai[0] (the air
        // world has no tiles). Keep the exact conditional.
        let want = if angle.sin() < 0.0 { -angle } else { angle };
        assert_eq!(n.ai[0], want, ":48192 + the :48223-48244 no-ceiling flip");
        assert_eq!(rng, mirror, "Next(60,181) + Next(5) + NextFloat");
    }

    /// `NPC.cs:48191-48197` — the >700 px rearm redirect: the tail roll
    /// draws NextFloat() and then NextFloatDirection(), and ai[0] becomes
    /// AngleTo(player) + dir*0.3 (then the flight flip applies).
    #[test]
    fn w4_e26_s115_the_far_target_rearm_draws_direction() {
        let w = air();
        let players = [cand(2600.0, 1600.0)]; // centre (2610,1621): > 700 px
        let mut n = bug(1600.0, 1600.0);
        n.local_ai[0] = 1.0; // expires this tick
        // A seed whose Next(5) != 0 keeps the toggle out of the way.
        let mut seed = 0;
        loop {
            let mut probe = UnifiedRandom::new(seed);
            let _ = probe.next_range(60, 181);
            if probe.next_max(5) != 0 {
                break;
            }
            seed += 1;
        }
        let mut rng = UnifiedRandom::new(seed);
        let mut mirror = rng.clone();
        let timer = mirror.next_range(60, 181) as f32;
        assert_ne!(mirror.next_max(5), 0, "the seed keeps the toggle off");
        let _discarded = mirror.next_float(); // the roll the redirect overwrites
        let (cx, cy) = n.center();
        let (px, py) = candidate_center(&players[0]);
        assert!(vector_distance(cx, cy, px, py) > 700.0, "far target");
        let want = angle_to(cx, cy, px, py) + mirror.next_float_direction() * 0.3;
        ai_115_step(&mut n, &w, &players, 0.0, 0, 0, &mut rng);
        assert_eq!(n.local_ai[0], timer, ":48170");
        assert_eq!(n.ai[2], 0.0, "still flying");
        let vy = lerp(0.0, to_rotation_vector2(want).1, 0.0125);
        let want_final = if vy < 0.0 { -want } else { want };
        assert_eq!(n.ai[0], want_final, ":48195 + the :48223-48244 flip");
        assert_eq!(
            rng, mirror,
            "Next(60,181) + Next(5) + NextFloat + NextFloatDirection"
        );
    }

    /// `NPC.cs:48261-48269` — the >700 px perch water-launch redirect:
    /// NextFloat() then NextFloatDirection(); ai[0] = AngleTo + dir*0.3.
    #[test]
    fn w4_e26_s115_the_far_target_water_launch_draws_direction() {
        let mut w = air();
        let players = [cand(2600.0, 1600.0)]; // > 700 px away
        let i = w.index(101, 102);
        w.tiles[i].liquid = 255;
        let mut n = bug(1595.0, 1595.0);
        n.ai[2] = 1.0;
        n.facing = 1;
        n.vy = 1.0;
        let mut rng = UnifiedRandom::new(7);
        let mut mirror = rng.clone();
        let _discarded = mirror.next_float(); // the roll the redirect overwrites
        let (cx, cy) = n.center();
        let (px, py) = candidate_center(&players[0]);
        assert!(vector_distance(cx, cy, px, py) > 700.0, "far target");
        let want = angle_to(cx, cy, px, py) + mirror.next_float_direction() * 0.3;
        ai_115_step(&mut n, &w, &players, 0.0, 0, 0, &mut rng);
        assert_eq!(n.vy, -1.0, ":48263");
        assert_eq!(n.ai[2], 0.0, ":48264");
        assert_eq!(n.ai[0], want, ":48268");
        assert!(n.net_update, ":48270");
        assert_eq!(rng, mirror, "NextFloat + NextFloatDirection");
        assert_eq!(n.facing, 1, ":48271 return — no direction tail");
    }

    /// `NPC.cs:48213`/`:48231` read `Main.tileSolid` at runtime, where the
    /// Piles pass has restored 192 (`WorldGen.cs:19609`) — living-tree
    /// leaves are solid, so an active 192 tile blocks the scan.
    #[test]
    fn w4_e26_s115_tile_192_is_solid_at_runtime() {
        assert!(tile_solid_runtime(192), "192 is solid at runtime");
        assert!(tile_solid_runtime(0), "tile 0 (dirt) is solid");
        assert!(!tile_solid_runtime(3), "tile 3 (plants) is not solid");
        let mut w = air();
        let players = [cand(2000.0, 1500.0)];
        let i = w.index(100, 102);
        w.tiles[i] = Tile { kind: 192, ..Default::default() };
        w.tiles[i].flags |= FLAG_ACTIVE;
        let mut n = bug(1595.0, 1595.0);
        n.ai[0] = 1.0;
        n.vy = 2.0;
        let mut rng = UnifiedRandom::new(7);
        ai_115_step(&mut n, &w, &players, 0.0, 0, 0, &mut rng);
        assert_eq!(n.ai[0], -1.0, "the 192 leaf tile blocks the fall scan");
        let blended = lerp(2.0, (1.0f32 as f64).sin() as f32, 0.0125);
        assert_eq!(n.vy, blended * 0.9, "one damp on the 192 row");
    }

    /// `NPC.cs:48292` — the direction tail: vx > 0 → 1, else -1 (the
    /// vx == 0 case folds to -1, the C#'s ternary).
    #[test]
    fn w4_e26_s115_the_direction_tail_reads_the_velocity_sign() {
        let w = air();
        let players = [cand(2000.0, 1500.0)];
        let mut n = bug(1600.0, 1500.0);
        n.ai[0] = 0.0; // aim (1,0) → vx blends positive
        n.vx = 0.0;
        let mut rng = UnifiedRandom::new(7);
        ai_115_step(&mut n, &w, &players, 0.0, 0, 0, &mut rng);
        assert!(n.vx > 0.0);
        assert_eq!(n.facing, 1, ":48292");
    }
}
