//! W4-d23 (aiStyle-13) — the anchored man-eater family, `NPC.AI`'s
//! `if (this.aiStyle == 13)` block (`NPC.cs:22741-22979`), ported 1:1
//! as a PURE machine (code-only mode: no compiler/tests were run on
//! this branch; the witness tests below are written, not executed).
//!
//! ## Family census (`SetDefaults` `aiStyle = 13` rows, whole-file grep)
//!
//! SIX vanilla members, WIRED by W4-d23 (the axis' 13 arm rides this
//! step; the kinds ManEater/Snatcher/Clinger/AngryTrapper/FungiBulb/
//! GiantFungiBulb carry the SetDefaults rows in `npc/data.rs`); the step
//! is keyed on the C# type id (`npc_type`), the wiring passes
//! `kind.cs_id()`:
//!
//! | type | name (`ID/NPCID.cs`) | SetDefaults | box | dmg | def | HP | kb | value |
//! | --- | --- | --- | --- | --- | --- | --- | --- | --- |
//! | 43 | ManEater (`:10763`) | `NPC.cs:9333-9347` | 30×30 | 34 | 10 | 110 | 0 | 350 |
//! | 56 | Snatcher (`:10789`) | `:9514-9528` | 30×30 | 25 | 10 | 60 | 0 | 90 |
//! | 101 | Clinger (`:10879`) | `:10226-10241` | 30×30 | 70 | 30 | 320 | 0.2 | 600 |
//! | 175 | AngryTrapper (`:11027`) | `:11248-11262` | 30×30 | 100 | 30 | 300 | 0.25 | 650 |
//! | 259 | FungiBulb (`:11195`) | `:12372-12387` | 20×20 | 24 | 4 | 90 | 0 | 350 |
//! | 260 | GiantFungiBulb (`:11197`) | `:12388-12403` | 36×36 | 70 | 20 | 300 | 0 | 1250 |
//!
//! All six are noGravity + noTileCollide; the Clinger 101 alone is
//! behindTiles (`:10230`); the two fungi bulbs carry npcSlots 0.3.
//! HitSound NPCHit1 / DeathSound NPCDeath1 for all six.
//!
//! ## The machine — the tile-anchored leash
//!
//! * the anchor (`:22743-22759`): `ai[0]`/`ai[1]` are the TILE coords
//!   (int-truncated). `!WorldGen.InWorld(x, y, 5)` (`WorldGen.cs:9640-
//!   9647`, the 5-tile fluff) returns. The null-tile arm (`:22749-
//!   22752`) allocates an inactive tile — the port's `World.tile`
//!   `None` folds to the same inactive read. An INACTIVE anchor tile
//!   silently deactivates the NPC (`life = -1; HitEffect(); active = false`
//!   — the port's `hp = 0` + `moon_despawn_kill` bypass convention,
//!   the style29/style127 precedent).
//! * `FixExploitManEaters.ProtectSpot` (`:22760`,
//!   `GameContent/FixExploitManEaters.cs:14-21`) — a tile-protection
//!   registry against the man-eater wall exploit; the port has no
//!   counterpart (no RNG, no AI-visible state) — documented skip.
//! * `TargetClosest()` (`:22761`), then the per-type leash pair
//!   (`:22762-22785`): accel 0.035 / range 150 default; 43 → 250 (ftw
//!   350); 101 → 175; 259 → 100; 175 → 500 + 0.05; 260 → 350 + 0.15.
//! * the enrage ladder (`:22786-22794`): `ai[2]++`; `> 300` scales the
//!   range `(int)((double)range * 1.3)` (the DOUBLE multiply then int
//!   truncation is load-bearing); `> 450` resets `ai[2] = 0`.
//! * the aim (`:22795-22804`): the anchor centre `(x*16+8, y*16+8)`,
//!   the delta to `player.Center - (float)(width/2)` (INTEGER half —
//!   the W81 defect class), clamped to the range by the reciprocal
//!   `range/dist` multiply (only when `dist > range`).
//! * the steering (`:22805-22836`): per axis, accel toward
//!   `anchor + delta` with the 1.5× double-add on a sign flip; the
//!   equality case steers neither way (the if/else-if).
//! * the clamps (`:22837-22859`): 43 → ±3 (ftw ±3.5), 175 → ±4, else
//!   ±2 — `MathHelper.Clamp` on both axes.
//! * the facing (`:22860-22876`): 259/260 → `rotation = atan2(dy, dx)
//!   + 1.57f` (no spriteDirection write); the others face by the
//!   delta's X sign — `+atan2` right, `+3.14f` left (the two
//!   independent ifs; a zero delta keeps the old rotation).
//! * the bounce (`:22877-22902`): collideX/Y → `netUpdate = true`,
//!   `velocity = oldVelocity * -0.7f` with the strict ±2 floors.
//! * the client return (`:22903-22906`): `net_mode == 1` returns before
//!   the firing-distance flag and both shot/spawn arms; the single-player
//!   [`ai_style13`] entry folds it away, [`ai_style13_net`] threads the
//!   real `Main.netMode`.
//! * the Clinger 101's cursed-flame shot (`:22909-22939`): gated on a
//!   LIVE player; `justHit` zeroes `localAI[0]`, then `++`; at `>= 120`
//!   the `(!SolidCollision & flag23) && CanHit` gate fires the 10-speed
//!   aimed CursedFlame 96 (damage `GetAttackDamage_ForProjectiles(22f,
//!   17.6f)` — classic 22, the single-difficulty fold) with
//!   `timeLeft = 300` (the caller's write), else `localAI[0] = 100`.
//! * the GiantFungiBulb 260's spore spawn (`:22940-22978`): a dead
//!   player returns; `justHit` zeroes, `++`, at `>= 150` the same gate
//!   spawns a FungiSpore 261 at the INT centre with the 14-speed
//!   jittered aim — the `num221 = |aimX * 0.1|` lift is ZEROED when the
//!   STEERING `num216 > 0` (the C# reads the movement block's leftover
//!   delta, NOT the aim — verbatim quirk), else `localAI[0] = 130`.
//!
//! Seam: writes velocity, `ai[2]`, `localAI[0]`, rotation,
//! spriteDirection, `netUpdate`, hp + `moon_despawn_kill` (the silent
//! anchor deactivation). Does NOT
//! integrate: all six are noGravity + noTileCollide, so the caller's
//! `UpdateNPC` raw-integrates (`NPC.cs:91733-91742`, the
//! `integrate_no_tile_collide` seam). The shot/spawn leave as
//! [`Style13Out`] requests (the `wants_hostile_shot`/`wants_sphere`
//! shape); the spore's `NewNPC` Bottom semantics (`NPC.cs:81749`) are
//! the wiring's resolve. The 101/260 arms are host-side only: a client
//! (`net_mode == 1`) returns at `:22903-22906`, so its `Main.rand`
//! stream sees neither of the two jitters.
//!
//! ## RNG census
//!
//! The arm's ONLY `Main.rand` draws are the two shot/spawn aim jitters,
//! X BEFORE Y in both arms:
//! 1. the Clinger 101 shot (`:22922-22923`): `Next(-10, 11)` X then
//!    `Next(-10, 11)` Y — only on a qualifying shot tick (`localAI[0]
//!    >= 120` AND the gate passes). A blocked gate draws NOTHING.
//! 2. the 260 spore spawn (`:22957`/`:22963`): `Next(-10, 11)` X, then
//!    the `num221` lift (no draw), then `Next(-10, 11)` Y — only on a
//!    qualifying spawn tick (`localAI[0] >= 150` AND the gate passes).
//! Everything else — the anchor guards, TargetClosest
//! (`NPC.cs:78605-78619`), the steering, the bounce — draws NOTHING.
//! The witnesses mirror the rolls on a cloned stream and pin the
//! draw-free paths.
#![allow(dead_code)] // STYLE13_ROWS is the test fixture (`member()`); the live rows are the `NpcKind` accessors

use crate::npc::Npc;
use crate::npc_target::{target_closest, TargetCandidate, NO_TARGET};
use tr_core::{UnifiedRandom, World};

/// One member's `SetDefaults` row (the census table above).
pub struct Style13Defaults {
    pub npc_type: i32,
    pub width: i32,
    pub height: i32,
    pub damage: i32,
    pub defense: i32,
    pub life_max: i32,
    pub knock_back_resist: f32,
    pub value: f32,
    pub behind_tiles: bool,
    pub npc_slots: f32,
}

/// The six `aiStyle = 13` rows, verbatim (`NPC.cs:9333-9347` /
/// `:9514-9528` / `:10226-10241` / `:11248-11262` / `:12372-12387` /
/// `:12388-12403`). Every row: aiStyle 13, noGravity + noTileCollide,
/// NPCHit1/NPCDeath1; npcSlots stock 1 except the two bulbs' 0.3.
///
/// This table is the TEST fixture only (the per-row box/hp the
/// `member()` helper stands in with); the values the arm actually
/// spawns from live in `npc/data.rs` (`NpcKind::size`/`max_hp`/
/// `contact_damage`/`behind_tiles`) and `npc.rs` (`defense`/`value`/
/// `knock_back_resist`) — the census witness below asserts those.
pub const STYLE13_ROWS: [Style13Defaults; 6] = [
    Style13Defaults { npc_type: 43, width: 30, height: 30, damage: 34, defense: 10, life_max: 110, knock_back_resist: 0.0, value: 350.0, behind_tiles: false, npc_slots: 1.0 },
    Style13Defaults { npc_type: 56, width: 30, height: 30, damage: 25, defense: 10, life_max: 60, knock_back_resist: 0.0, value: 90.0, behind_tiles: false, npc_slots: 1.0 },
    Style13Defaults { npc_type: 101, width: 30, height: 30, damage: 70, defense: 30, life_max: 320, knock_back_resist: 0.2, value: 600.0, behind_tiles: true, npc_slots: 1.0 },
    Style13Defaults { npc_type: 175, width: 30, height: 30, damage: 100, defense: 30, life_max: 300, knock_back_resist: 0.25, value: 650.0, behind_tiles: false, npc_slots: 1.0 },
    Style13Defaults { npc_type: 259, width: 20, height: 20, damage: 24, defense: 4, life_max: 90, knock_back_resist: 0.0, value: 350.0, behind_tiles: false, npc_slots: 0.3 },
    Style13Defaults { npc_type: 260, width: 36, height: 36, damage: 70, defense: 20, life_max: 300, knock_back_resist: 0.0, value: 1250.0, behind_tiles: false, npc_slots: 0.3 },
];

/// The Clinger's cursed-flame shot request — `Projectile.NewProjectile`
/// at `NPC.cs:22930-22931`: type 96 (`ProjectileID.CursedFlame`), damage
/// 22 (the classic `GetAttackDamage_ForProjectiles(22f, 17.6f)` fold),
/// knockback 0, owner `Main.myPlayer`, at the float centre; the caller
/// sets `timeLeft = 300` (`:22931`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CursedFlameShot {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
}

/// The GiantFungiBulb's spore request — `NPC.NewNPC(..., (int)Center.X,
/// (int)Center.Y, 261)` at `NPC.cs:22968`: the INT-truncated
/// centre (the `NewNPC` Bottom semantics, `:81749`, are the wiring's
/// resolve), the 14-speed jittered velocity, `netUpdate = true` on the
/// spawned slot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FungiSporeSpawn {
    pub x: i32,
    pub y: i32,
    pub vx: f32,
    pub vy: f32,
}

/// The arm's effect requests (the pure module never touches the pools).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Style13Out {
    pub cursed_flame: Option<CursedFlameShot>,
    pub fungi_spore: Option<FungiSporeSpawn>,
}

/// The aiStyle-13 arm (`NPC.cs:22741-22979`), single-player fold. One
/// fixed step; the shot/spawn jitters ride the caller's stream on their
/// qualifying ticks. `npc_type` is the VANILLA type (the arm's
/// `this.type` branches); `get_good_world` is `Main.getGoodWorld` (the
/// 43 rows). This is [`ai_style13_net`] with `net_mode == 0` (the
/// `Main.netMode == 1` client return never fires here).
pub fn ai_style13(
    npc: &mut Npc,
    world: &World,
    players: &[TargetCandidate],
    ticker: u64,
    npc_type: i32,
    get_good_world: bool,
    rng: &mut UnifiedRandom,
) -> Style13Out {
    ai_style13_net(
        npc,
        world,
        players,
        ticker,
        npc_type,
        get_good_world,
        0,
        rng,
    )
}

/// The aiStyle-13 arm with `Main.netMode` threaded in. A client
/// (`net_mode == 1`) returns at `:22903-22906`, before the
/// firing-distance flag and the Clinger/GiantFungiBulb arms, so it
/// draws none of their `Main.rand` jitters and resolves no requests.
pub fn ai_style13_net(
    npc: &mut Npc,
    world: &World,
    players: &[TargetCandidate],
    ticker: u64,
    npc_type: i32,
    get_good_world: bool,
    net_mode: i32,
    rng: &mut UnifiedRandom,
) -> Style13Out {
    let mut out = Style13Out::default();
    // `:22743-22748` — the anchor tile + the 5-fluff InWorld guard.
    let num211 = npc.ai[0] as i32;
    let num212 = npc.ai[1] as i32;
    if num211 < 5
        || num211 >= world.width as i32 - 5
        || num212 < 5
        || num212 >= world.height as i32 - 5
    {
        return out;
    }
    // `:22749-22759` — the null-tile allocation folds to the inactive
    // read (the port's tiles always exist in range); an inactive
    // anchor silently deactivates the NPC (the `hp = 0` +
    // `moon_despawn_kill` bypass convention, the style29/style127
    // `active = false` idiom), so the death pass skips checkDead/NPCLoot.
    let active = world.tile(num211, num212).is_some_and(|t| t.active());
    if !active {
        npc.hp = 0;
        npc.moon_despawn_kill = true;
        return out;
    }
    // `:22760` — `FixExploitManEaters.ProtectSpot(num217, num218)`: the
    // live anchor tile joins the tick's protected-spot set (the port's
    // `tr_core::edit::protect_spot`; the `KillTile` guard at
    // `WorldGen.cs:64180` refuses a protected hit cell, the set clears
    // each tick at `Main.cs:18191`).
    tr_core::edit::protect_spot(num211, num212);
    // `:22761` — TargetClosest (faceTarget default true, aiStyle 13).
    target_closest(npc, world, players, true, 13, ticker);
    // `:22762-22785` — the per-type accel/range pair.
    let mut num213 = 0.035f32;
    let mut num214 = 150f32;
    if npc_type == 43 {
        num214 = if !get_good_world { 250.0 } else { 350.0 };
    }
    if npc_type == 101 {
        num214 = 175.0;
    }
    if npc_type == 259 {
        num214 = 100.0;
    }
    if npc_type == 175 {
        num214 = 500.0;
        num213 = 0.05;
    }
    if npc_type == 260 {
        num214 = 350.0;
        num213 = 0.15;
    }
    // `:22786-22794` — the enrage ladder (the DOUBLE ×1.3 then int).
    npc.ai[2] += 1.0;
    if npc.ai[2] > 300.0 {
        num214 = ((num214 as f64) * 1.3) as i32 as f32;
        if npc.ai[2] > 450.0 {
            npc.ai[2] = 0.0;
        }
    }
    // `:22795-22804` — the anchor centre + the INTEGER-half delta,
    // clamped to the range by the reciprocal-first multiply.
    let (w, h) = npc.size();
    let anchor_x = (num211 * 16 + 8) as f32;
    let anchor_y = (num212 * 16 + 8) as f32;
    // `Main.player` is a fixed 256-slot array in the C# (the target is
    // clamped to `0..254` by `SetTargetTrackingValues`, `NPC.cs:78685-78688`),
    // but the port's `players` is a slot-indexed slice that may be shorter
    // (or empty in a test/front-end tick) — fall back to the C# inactive
    // dummy slot instead of indexing, the `npc_target.rs` precedent.
    let p = players.get(npc.target as usize).unwrap_or(&NO_TARGET);
    let pcx = p.x + p.width as f32 / 2.0;
    let pcy = p.y + p.height as f32 / 2.0;
    let mut num215 = pcx - (w as i32 / 2) as f32 - anchor_x;
    let mut num216 = pcy - (h as i32 / 2) as f32 - anchor_y;
    // `:22798` — `(float)Math.Sqrt(num215 * num215 + num216 * num216)`:
    // the sum computes in f32, then widens for the double sqrt and
    // casts back (the port's widen-then-sqrt convention).
    let mut num217 = ((num215 * num215 + num216 * num216) as f64).sqrt() as f32;
    if num217 > num214 {
        num217 = num214 / num217;
        num215 *= num217;
        num216 *= num217;
    }
    // `:22805-22820` — the X steering (the 1.5× sign-flip double-add).
    if npc.x < anchor_x + num215 {
        npc.vx += num213;
        if npc.vx < 0.0 && num215 > 0.0 {
            npc.vx += num213 * 1.5;
        }
    } else if npc.x > anchor_x + num215 {
        npc.vx -= num213;
        if npc.vx > 0.0 && num215 < 0.0 {
            npc.vx -= num213 * 1.5;
        }
    }
    // `:22821-22836` — the Y steering.
    if npc.y < anchor_y + num216 {
        npc.vy += num213;
        if npc.vy < 0.0 && num216 > 0.0 {
            npc.vy += num213 * 1.5;
        }
    } else if npc.y > anchor_y + num216 {
        npc.vy -= num213;
        if npc.vy > 0.0 && num216 < 0.0 {
            npc.vy -= num213 * 1.5;
        }
    }
    // `:22837-22859` — the per-type velocity clamps.
    let cap = if npc_type == 43 {
        if get_good_world { 3.5 } else { 3.0 }
    } else if npc_type == 175 {
        4.0
    } else {
        2.0
    };
    npc.vx = npc.vx.clamp(-cap, cap);
    npc.vy = npc.vy.clamp(-cap, cap);
    // `:22860-22876` — the facing/rotation (`(float)Math.Atan2`, the
    // double widening then the f32 cast).
    if npc_type == 259 || npc_type == 260 {
        npc.rotation = (num216 as f64).atan2(num215 as f64) as f32 + 1.57;
    } else {
        if num215 > 0.0 {
            npc.sprite_dir = 1;
            npc.rotation = (num216 as f64).atan2(num215 as f64) as f32;
        }
        if num215 < 0.0 {
            npc.sprite_dir = -1;
            npc.rotation = (num216 as f64).atan2(num215 as f64) as f32 + 3.14;
        }
    }
    // `:22877-22889` — the collideX bounce (the strict ±2 floors).
    if npc.collide_x {
        npc.net_update = true;
        npc.vx = npc.old_vx * -0.7;
        if npc.vx > 0.0 && npc.vx < 2.0 {
            npc.vx = 2.0;
        }
        if npc.vx < 0.0 && npc.vx > -2.0 {
            npc.vx = -2.0;
        }
    }
    // `:22890-22902` — the collideY bounce.
    if npc.collide_y {
        npc.net_update = true;
        npc.vy = npc.old_vy * -0.7;
        if npc.vy > 0.0 && npc.vy < 2.0 {
            npc.vy = 2.0;
        }
        if npc.vy < 0.0 && npc.vy > -2.0 {
            npc.vy = -2.0;
        }
    }
    // `:22903-22906` — the client return: a client never runs the
    // firing-distance flag or the 101/260 shot/spawn arms.
    if net_mode == 1 {
        return out;
    }
    // `:22907-22908` — the firing-distance flag (targetPos = the player's
    // centre, shootPos = the NPC's centre — the C# named-arg order).
    let (cx, cy) = npc.center();
    let flag23 = crate::npc_ai_bat::global_firing_distance_check((cx, cy), (pcx, pcy));
    // `:22909-22939` — the Clinger's cursed-flame shot.
    if npc_type == 101 && !p.dead {
        if npc.just_hit {
            npc.local_ai[0] = 0.0;
        }
        npc.local_ai[0] += 1.0;
        if npc.local_ai[0] >= 120.0 {
            // `:22918` — `(!SolidCollision & flag23) && CanHit` (the &
            // is non-short-circuit but flag23 is already computed).
            let solid = crate::player::Player::solid_collision(world, npc.x, npc.y, w, h);
            if (!solid & flag23)
                && crate::projectile::can_hit(
                    world, npc.x, npc.y, w, h, p.x, p.y, p.width as f32, p.height as f32,
                )
            {
                // `:22920-22927` — the 10-speed jittered aim; the X
                // jitter draws BEFORE the Y jitter. The aim reads the
                // player's FLOAT half-width (`position + width * 0.5`).
                let num218 = 10f32;
                let sx = npc.x + w * 0.5;
                let sy = npc.y + h * 0.5;
                let mut ax = p.x + p.width as f32 * 0.5 - sx + rng.next_range(-10, 11) as f32;
                let mut ay = p.y + p.height as f32 * 0.5 - sy + rng.next_range(-10, 11) as f32;
                let k = num218 / ((ax * ax + ay * ay) as f64).sqrt() as f32;
                ax *= k;
                ay *= k;
                // `:22928-22930` — CursedFlame 96, classic damage 22
                // (`GetAttackDamage_ForProjectiles(22f, 17.6f)`, the
                // single-difficulty fold); timeLeft 300 is the
                // caller's write; the counter resets.
                out.cursed_flame = Some(CursedFlameShot { x: sx, y: sy, vx: ax, vy: ay });
                npc.local_ai[0] = 0.0;
            } else {
                // `:22936` — the blocked gate parks at 100.
                npc.local_ai[0] = 100.0;
            }
        }
    }
    // `:22940-22943` — only the 260 with a live player continues.
    if npc_type != 260 || p.dead {
        return out;
    }
    // `:22944-22952` — the spore timer.
    if npc.just_hit {
        npc.local_ai[0] = 0.0;
    }
    npc.local_ai[0] += 1.0;
    if npc.local_ai[0] < 150.0 {
        return out;
    }
    // `:22953-22971` — the spore spawn gate + aim.
    let solid = crate::player::Player::solid_collision(world, npc.x, npc.y, w, h);
    if (!solid & flag23)
        && crate::projectile::can_hit(
            world, npc.x, npc.y, w, h, p.x, p.y, p.width as f32, p.height as f32,
        )
    {
        // `:22955-22966` — the 14-speed aim. The X jitter draws first;
        // the `num221` lift reads the STEERING num216 (the movement
        // block's leftover delta — the verbatim quirk), zeroed when it
        // is positive; the Y jitter draws after.
        let num220 = 14f32;
        let sx = npc.x + w * 0.5;
        let sy = npc.y + h * 0.5;
        let mut ax = p.x + p.width as f32 * 0.5 - sx + rng.next_range(-10, 11) as f32;
        let mut num221 = (ax * 0.1).abs();
        if num216 > 0.0 {
            num221 = 0.0;
        }
        let mut ay = p.y + p.height as f32 * 0.5 - sy + rng.next_range(-10, 11) as f32 - num221;
        let k = num220 / ((ax * ax + ay * ay) as f64).sqrt() as f32;
        ax *= k;
        ay *= k;
        // `:22968-22971` — NewNPC(261) at the INT centre; the velocity
        // + netUpdate writes ride the request; the counter resets.
        out.fungi_spore = Some(FungiSporeSpawn {
            x: cx as i32,
            y: cy as i32,
            vx: ax,
            vy: ay,
        });
        npc.local_ai[0] = 0.0;
    } else {
        // `:22976` — the blocked gate parks at 130.
        npc.local_ai[0] = 130.0;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc::NpcKind;
    use crate::player::Player;
    use tr_core::tile::{Tile, FLAG_ACTIVE};

    /// An open-air world with ONE active anchor tile at (100, 100).
    fn anchor_world() -> World {
        let mut w = World::new("t".into(), 200, 200);
        let i = w.index(100, 100);
        w.tiles[i] = Tile { kind: 1, ..Default::default() };
        w.tiles[i].flags |= FLAG_ACTIVE;
        w
    }

    fn player_at(w: &World, x: f32, y: f32) -> Player {
        let mut p = Player::spawn(w);
        p.x = x;
        p.y = y;
        p.dead = false;
        p
    }

    fn cand(p: &Player) -> TargetCandidate {
        crate::npc_target::session_candidate(p)
    }

    /// A bare NPC standing in for an unported family member: the box
    /// rides `size_override` (the census row), the anchor rides ai[0/1].
    fn member(row: &Style13Defaults, x: f32, y: f32) -> Npc {
        let mut n = Npc::new(NpcKind::ChaosBall, x, y, 1, 0.0);
        n.size_override = Some((row.width as f32, row.height as f32));
        n.hp = row.life_max;
        n.max_hp = row.life_max;
        n.ai[0] = 100.0;
        n.ai[1] = 100.0;
        n
    }

    /// The census against the LIVE rows the arm spawns from: the six
    /// `SetDefaults aiStyle = 13` blocks (`NPC.cs:9333-9347` ManEater /
    /// `:9514-9528` Snatcher / `:10226-10241` Clinger / `:11248-11262`
    /// AngryTrapper / `:12372-12387` FungiBulb / `:12388-12403`
    /// GiantFungiBulb) through `NpcKind`/`Npc` — NOT a const-vs-const
    /// transcription of `STYLE13_ROWS`.
    #[test]
    fn w4_d23_s13_the_family_census_matches_setdefaults() {
        // (kind, vanilla type, w, h, dmg, def, lifeMax, kb, value, behindTiles)
        let rows = [
            (NpcKind::ManEater, 43u16, 30.0f32, 30.0f32, 34, 10, 110, Some(0.0f32), Some(350.0f32), false),
            (NpcKind::Snatcher, 56, 30.0, 30.0, 25, 10, 60, Some(0.0), Some(90.0), false),
            (NpcKind::Clinger, 101, 30.0, 30.0, 70, 30, 320, Some(0.2), Some(600.0), true),
            // `knockBackResist = 0.25f` (`NPC.cs:11259`) and `value = 650f`
            // (`:11261`): the live `npc.rs` rows carry both, so the census
            // pins them here.
            (NpcKind::AngryTrapper, 175, 30.0, 30.0, 100, 30, 300, Some(0.25), Some(650.0), false),
            (NpcKind::FungiBulb, 259, 20.0, 20.0, 24, 4, 90, Some(0.0), Some(350.0), false),
            (NpcKind::GiantFungiBulb, 260, 36.0, 36.0, 70, 20, 300, Some(0.0), Some(1250.0), false),
        ];
        for (kind, ty, w, h, dmg, def, life, kb, value, behind) in rows {
            let n = Npc::new(kind, 0.0, 0.0, 1, 0.0);
            assert_eq!(kind.cs_id(), ty, "{kind:?} vanilla type");
            assert_eq!(kind.ai_style(), 13, "{kind:?} aiStyle");
            assert_eq!(n.size(), (w, h), "{kind:?} box");
            assert_eq!(kind.contact_damage(), dmg, "{kind:?} damage");
            assert_eq!(n.defense(), def, "{kind:?} defense");
            assert_eq!(kind.max_hp(), life, "{kind:?} lifeMax");
            assert_eq!(n.max_hp, life, "{kind:?} spawn hp");
            if let Some(kb) = kb {
                assert_eq!(n.knock_back_resist(), kb, "{kind:?} kb");
            }
            if let Some(value) = value {
                assert_eq!(n.value(), value, "{kind:?} value");
            }
            assert_eq!(kind.behind_tiles(), behind, "{kind:?} behindTiles");
            assert!(
                kind.no_gravity() && kind.no_tile_collide(),
                "{kind:?} noGravity + noTileCollide"
            );
        }
    }

    /// `:22745-22748` — the 5-fluff InWorld guard returns untouched
    /// (no target pick, no timer, no draws).
    #[test]
    fn w4_d23_s13_the_out_of_world_anchor_returns_draw_free() {
        let w = anchor_world();
        let p = player_at(&w, 1700.0, 1600.0);
        let mut n = member(&STYLE13_ROWS[0], 1600.0, 1600.0);
        n.ai[0] = 4.0; // x < fluff 5
        let mut rng = UnifiedRandom::new(1);
        let out = ai_style13(&mut n, &w, &[cand(&p)], 0, 43, false, &mut rng);
        assert_eq!(out, Style13Out::default());
        assert_eq!(n.target, 255, "no TargetClosest ran");
        assert_eq!(n.ai[2], 0.0, "no timer tick");
        assert_eq!(rng, UnifiedRandom::new(1));
    }

    /// `:22753-22759` — an inactive anchor tile silently deactivates
    /// the NPC (`life = -1; HitEffect(); active = false`): the port's
    /// `hp = 0` + `moon_despawn_kill` bypass convention (no checkDead
    /// tail), draw-free.
    #[test]
    fn w4_d23_s13_the_inactive_anchor_kills_draw_free() {
        let mut w = anchor_world();
        let i = w.index(100, 100);
        w.tiles[i].flags &= !FLAG_ACTIVE;
        let p = player_at(&w, 1700.0, 1600.0);
        let mut n = member(&STYLE13_ROWS[1], 1600.0, 1600.0);
        let mut rng = UnifiedRandom::new(2);
        let out = ai_style13(&mut n, &w, &[cand(&p)], 0, 56, false, &mut rng);
        assert_eq!(out, Style13Out::default());
        assert_eq!(n.hp, 0, "the anchor deactivation");
        assert!(
            n.moon_despawn_kill,
            "the silent active=false bypass (no checkDead/NPCLoot)"
        );
        assert_eq!(n.target, 255, "the death returns before TargetClosest");
        assert_eq!(rng, UnifiedRandom::new(2));
    }

    /// `:22762-22876` — the ManEater steering: the 0.035 accel toward
    /// the anchor+delta on both axes, the ±3 clamp, the right-face
    /// atan2 rotation, the ai[2] tick. Draw-free (no shot arm).
    #[test]
    fn w4_d23_s13_the_maneater_steers_draw_free() {
        let w = anchor_world();
        // anchor centre (1608, 1608); player centre (1710, 1621).
        let p = player_at(&w, 1700.0, 1600.0);
        let mut n = member(&STYLE13_ROWS[0], 1600.0, 1600.0);
        let mut rng = UnifiedRandom::new(3);
        let out = ai_style13(&mut n, &w, &[cand(&p)], 0, 43, false, &mut rng);
        assert_eq!(out, Style13Out::default());
        assert_eq!(n.target, 0);
        assert_eq!(n.ai[2], 1.0, "the timer tick (:22786)");
        // num215 = 1710 - 15 - 1608 = 87; num216 = 1621 - 15 - 1608 = -2.
        assert!((n.vx - 0.035).abs() < 1e-6, "the X accel (:22807)");
        assert!((n.vy - 0.035).abs() < 1e-6, "the Y accel (:22823)");
        assert_eq!(n.sprite_dir, 1, "the right face (:22868)");
        assert!((n.rotation - (-2f32).atan2(87f32)).abs() < 1e-6, "the atan2 (:22869)");
        assert_eq!(rng, UnifiedRandom::new(3));
    }

    /// `:22808-22811` — the sign-flip double-add: a leftward velocity
    /// steering right gets 0.035 + 0.035*1.5 in one tick.
    #[test]
    fn w4_d23_s13_the_sign_flip_double_add() {
        let w = anchor_world();
        let p = player_at(&w, 1700.0, 1600.0);
        let mut n = member(&STYLE13_ROWS[0], 1600.0, 1600.0);
        n.vx = -1.0;
        let mut rng = UnifiedRandom::new(4);
        ai_style13(&mut n, &w, &[cand(&p)], 0, 43, false, &mut rng);
        let expect = -1.0 + 0.035 + 0.035 * 1.5;
        assert!((n.vx - expect).abs() < 1e-6, "the 1.5x double-add");
        assert_eq!(rng, UnifiedRandom::new(4));
    }

    /// `:22786-22794` — the enrage ladder: 300 -> 301 keeps the counter
    /// (the range scales ×1.3 int-truncated); 450 -> 451 resets to 0.
    #[test]
    fn w4_d23_s13_the_enrage_ladder_ticks_and_resets() {
        let w = anchor_world();
        let p = player_at(&w, 1700.0, 1600.0);
        let mut n = member(&STYLE13_ROWS[1], 1600.0, 1600.0);
        n.ai[2] = 300.0;
        let mut rng = UnifiedRandom::new(5);
        ai_style13(&mut n, &w, &[cand(&p)], 0, 56, false, &mut rng);
        assert_eq!(n.ai[2], 301.0, "past 300 the counter keeps climbing");
        n.ai[2] = 450.0;
        ai_style13(&mut n, &w, &[cand(&p)], 0, 56, false, &mut rng);
        assert_eq!(n.ai[2], 0.0, "past 450 the reset (:22792)");
        assert_eq!(rng, UnifiedRandom::new(5));
    }

    /// `:22877-22889` — the collideX bounce: oldVelocity × -0.7 with
    /// the strict ±2 floor, netUpdate. Draw-free.
    #[test]
    fn w4_d23_s13_the_collide_bounce_floors_at_two() {
        let w = anchor_world();
        let p = player_at(&w, 1700.0, 1600.0);
        let mut n = member(&STYLE13_ROWS[1], 1600.0, 1600.0);
        n.collide_x = true;
        n.old_vx = 1.0; // ×-0.7 = -0.7 -> the -2 floor
        let mut rng = UnifiedRandom::new(6);
        ai_style13(&mut n, &w, &[cand(&p)], 0, 56, false, &mut rng);
        assert_eq!(n.vx, -2.0, "the strict floor (:22885-22888)");
        assert!(n.net_update, "the bounce nets (:22879)");
        // A strong bounce keeps the ×-0.7 value (no floor).
        n.collide_x = true;
        n.old_vx = 10.0;
        ai_style13(&mut n, &w, &[cand(&p)], 0, 56, false, &mut rng);
        assert!((n.vx - (-7.0)).abs() < 1e-5, "the -0.7 bounce (:22880)");
        assert_eq!(rng, UnifiedRandom::new(6));
    }

    /// `:22860-22863` — the fungi bulbs rotate +1.57f and never write
    /// spriteDirection; `:22871-22875` — the others face left +3.14f.
    #[test]
    fn w4_d23_s13_the_bulb_rotation_and_the_left_face() {
        let w = anchor_world();
        // The player LEFT of the anchor: num215 < 0.
        let p = player_at(&w, 1400.0, 1600.0);
        let mut n = member(&STYLE13_ROWS[4], 1600.0, 1600.0);
        n.sprite_dir = 7; // a sentinel the bulb arm must not touch
        let mut rng = UnifiedRandom::new(7);
        ai_style13(&mut n, &w, &[cand(&p)], 0, 259, false, &mut rng);
        // num215 = 1410 - 10 - 1608 = -208; num216 = 1621 - 10 - 1608 = 3.
        // dist > 100 (the 259 range) -> the clamp scales both.
        let k = 100f32 / ((-208f32) * (-208.0) + 3.0 * 3.0).sqrt();
        let expect = (3.0 * k).atan2(-208.0 * k) + 1.57;
        assert!((n.rotation - expect).abs() < 1e-5, "the +1.57 bulb rotation");
        assert_eq!(n.sprite_dir, 7, "the bulb arm writes no spriteDirection");
        // The ManEater faces left with the +3.14 fold.
        let mut m = member(&STYLE13_ROWS[0], 1600.0, 1600.0);
        ai_style13(&mut m, &w, &[cand(&p)], 0, 43, false, &mut rng);
        assert_eq!(m.sprite_dir, -1, "the left face (:22873)");
        // num215 = 1410 - 15 - 1608 = -213; num216 = 1621 - 15 - 1608 = -2.
        let expect = (-2f32).atan2(-213f32) + 3.14;
        assert!((m.rotation - expect).abs() < 1e-5, "the +3.14 left rotation");
        assert_eq!(rng, UnifiedRandom::new(7));
    }

    /// `:22909-22939` — the Clinger shot RNG census: at localAI[0] 119
    /// the ++ reaches 120, the open-air gate passes, and EXACTLY two
    /// `Next(-10, 11)` draws fire (X then Y). The manual replay on a
    /// cloned stream reproduces the 10-speed aim bit-for-bit; the
    /// counter resets; the shot is CursedFlame at the float centre.
    #[test]
    fn w4_d23_s13_the_clinger_shot_draws_x_then_y() {
        let w = anchor_world();
        let p = player_at(&w, 1700.0, 1600.0);
        let mut n = member(&STYLE13_ROWS[2], 1650.0, 1600.0);
        n.local_ai[0] = 119.0;
        let mut rng = UnifiedRandom::new(42);
        let out = ai_style13(&mut n, &w, &[cand(&p)], 0, 101, false, &mut rng);
        let shot = out.cursed_flame.expect("the shot fired");
        assert_eq!(n.local_ai[0], 0.0, "the shot resets (:22932)");
        // The manual replay in the C#'s draw order.
        let mut replay = UnifiedRandom::new(42);
        let sx = 1650.0 + 30.0 * 0.5;
        let sy = 1600.0 + 30.0 * 0.5;
        let mut ax = 1700.0 + 20.0 * 0.5 - sx + replay.next_range(-10, 11) as f32;
        let mut ay = 1600.0 + 42.0 * 0.5 - sy + replay.next_range(-10, 11) as f32;
        let k = 10.0 / (ax * ax + ay * ay).sqrt();
        ax *= k;
        ay *= k;
        assert_eq!(shot, CursedFlameShot { x: sx, y: sy, vx: ax, vy: ay });
        assert_eq!(rng, replay, "exactly the two jitters, in C# order");
    }

    /// `:22918`/`:22936` — a solid-body Clinger parks at 100 and draws
    /// NOTHING; `:22911-22915` — justHit zeroes the counter first.
    #[test]
    fn w4_d23_s13_the_blocked_clinger_parks_at_100_draw_free() {
        let mut w = anchor_world();
        // A solid floor under the NPC body (the anchor tile stays live).
        for x in 95..115 {
            for y in 100..110 {
                let i = w.index(x, y);
                w.tiles[i] = Tile { kind: 1, ..Default::default() };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        let p = player_at(&w, 1700.0, 1600.0);
        let mut n = member(&STYLE13_ROWS[2], 1600.0, 1600.0);
        n.local_ai[0] = 119.0;
        n.just_hit = true;
        let mut rng = UnifiedRandom::new(8);
        let out = ai_style13(&mut n, &w, &[cand(&p)], 0, 101, false, &mut rng);
        assert_eq!(out.cursed_flame, None, "the solid gate blocks");
        // justHit zeroed, ++ -> 1 (< 120): the shot arm never runs.
        assert_eq!(n.local_ai[0], 1.0, "the justHit reset (:22913)");
        assert_eq!(rng, UnifiedRandom::new(8));
        // Without justHit the counter reaches 120 and parks at 100.
        n.local_ai[0] = 119.0;
        n.just_hit = false;
        let out = ai_style13(&mut n, &w, &[cand(&p)], 0, 101, false, &mut rng);
        assert_eq!(out.cursed_flame, None);
        assert_eq!(n.local_ai[0], 100.0, "the blocked park (:22936)");
        assert_eq!(rng, UnifiedRandom::new(8), "the blocked gate draws nothing");
    }

    /// `:22953-22972` — the 260 spore RNG census: at localAI[0] 149 the
    /// ++ reaches 150, the gate passes, the X jitter draws, the num221
    /// lift reads the STEERING delta (negative here -> the |aimX*0.1|
    /// lift stands), the Y jitter draws, the spore request carries the
    /// INT centre + the 14-speed aim. Exactly two draws.
    #[test]
    fn w4_d23_s13_the_bulb_spore_draws_x_then_y_with_the_lift() {
        let w = anchor_world();
        let p = player_at(&w, 1700.0, 1600.0);
        let mut n = member(&STYLE13_ROWS[5], 1650.0, 1600.0);
        n.local_ai[0] = 149.0;
        let mut rng = UnifiedRandom::new(43);
        let out = ai_style13(&mut n, &w, &[cand(&p)], 0, 260, false, &mut rng);
        let spore = out.fungi_spore.expect("the spore spawned");
        assert_eq!(n.local_ai[0], 0.0, "the spawn resets (:22972)");
        let mut replay = UnifiedRandom::new(43);
        let sx = 1650.0 + 36.0 * 0.5;
        let sy = 1600.0 + 36.0 * 0.5;
        let mut ax = 1700.0 + 20.0 * 0.5 - sx + replay.next_range(-10, 11) as f32;
        // The steering num216 = 1621 - 18 - 1608 = -5 (<= 0): the lift
        // stands at |aimX * 0.1| (:22958-22962).
        let lift = (ax * 0.1).abs();
        let mut ay = 1600.0 + 42.0 * 0.5 - sy + replay.next_range(-10, 11) as f32 - lift;
        let k = 14.0 / (ax * ax + ay * ay).sqrt();
        ax *= k;
        ay *= k;
        assert_eq!(spore, FungiSporeSpawn { x: sx as i32, y: sy as i32, vx: ax, vy: ay });
        assert_eq!(rng, replay, "exactly the two jitters, in C# order");
    }

    /// `:22959-22962` — the num221 quirk: a player BELOW the anchor
    /// makes the steering num216 positive, zeroing the lift; and
    /// `:22976` — the blocked gate parks at 130 draw-free.
    #[test]
    fn w4_d23_s13_the_positive_steering_zeroes_the_lift() {
        let w = anchor_world();
        // Player centre Y 1721 -> steering num216 = 1721-18-1608 = 95 > 0.
        let p = player_at(&w, 1700.0, 1700.0);
        let mut n = member(&STYLE13_ROWS[5], 1650.0, 1600.0);
        n.local_ai[0] = 149.0;
        let mut rng = UnifiedRandom::new(44);
        let out = ai_style13(&mut n, &w, &[cand(&p)], 0, 260, false, &mut rng);
        let spore = out.fungi_spore.expect("the spore spawned");
        let mut replay = UnifiedRandom::new(44);
        let sx = 1650.0 + 36.0 * 0.5;
        let sy = 1600.0 + 36.0 * 0.5;
        let mut ax = 1700.0 + 20.0 * 0.5 - sx + replay.next_range(-10, 11) as f32;
        // num216 > 0 -> num221 = 0 (no lift on the Y aim).
        let mut ay = 1700.0 + 42.0 * 0.5 - sy + replay.next_range(-10, 11) as f32;
        let k = 14.0 / (ax * ax + ay * ay).sqrt();
        ax *= k;
        ay *= k;
        assert_eq!(spore, FungiSporeSpawn { x: sx as i32, y: sy as i32, vx: ax, vy: ay });
        assert_eq!(rng, replay);
        // A dead player returns before the spore arm (:22940-22943).
        let mut dead = player_at(&w, 1700.0, 1700.0);
        dead.dead = true;
        n.local_ai[0] = 149.0;
        let out = ai_style13(&mut n, &w, &[cand(&dead)], 0, 260, false, &mut rng);
        assert_eq!(out.fungi_spore, None, "the dead-player return");
        assert_eq!(n.local_ai[0], 149.0, "no timer tick past the return");
        assert_eq!(rng, replay, "the dead return draws nothing");
    }

    /// The plain members (43/56/175/259) draw NOTHING on any tick —
    /// the shot/spawn arms are type-gated; 100 mixed ticks keep the
    /// stream byte-identical.
    #[test]
    fn w4_d23_s13_the_plain_members_are_draw_free() {
        let w = anchor_world();
        let p = player_at(&w, 1700.0, 1600.0);
        let mut rng = UnifiedRandom::new(123);
        for (row, ty) in [(0, 43), (1, 56), (3, 175), (4, 259)] {
            let mut n = member(&STYLE13_ROWS[row], 1600.0, 1600.0);
            for _ in 0..100 {
                let out = ai_style13(&mut n, &w, &[cand(&p)], 0, ty, false, &mut rng);
                assert_eq!(out, Style13Out::default());
            }
        }
        assert_eq!(rng, UnifiedRandom::new(123), "400 ticks, zero draws");
    }

    /// `NPC.cs:22760` — `FixExploitManEaters.ProtectSpot(num217, num218)`:
    /// a live anchor registers its tile in the tick's protected-spot set
    /// (`WorldGen.cs:64180`'s `KillTile` guard consults it; `Main.cs:18191`
    /// clears it per tick); the inactive-anchor arm returns before it.
    #[test]
    fn w4_d23_s13_the_active_anchor_protects_its_tile() {
        let w = anchor_world();
        let p = player_at(&w, 1700.0, 1600.0);
        tr_core::edit::clear_protected_spots();
        assert!(!tr_core::edit::spot_protected(100, 100), "fresh tick: unprotected");
        let mut n = member(&STYLE13_ROWS[0], 1600.0, 1600.0);
        let mut rng = UnifiedRandom::new(9);
        let _ = ai_style13(&mut n, &w, &[cand(&p)], 0, 43, false, &mut rng);
        assert!(
            tr_core::edit::spot_protected(100, 100),
            "the active anchor protects its tile (:22760)"
        );
        assert!(!tr_core::edit::spot_protected(101, 100), "only the anchor tile");
        // An inactive anchor returns before ProtectSpot (`:22753-22759`).
        tr_core::edit::clear_protected_spots();
        let mut w2 = anchor_world();
        let i = w2.index(100, 100);
        w2.tiles[i].flags &= !FLAG_ACTIVE;
        let mut dead = member(&STYLE13_ROWS[0], 1600.0, 1600.0);
        let _ = ai_style13(&mut dead, &w2, &[cand(&p)], 0, 43, false, &mut rng);
        assert!(
            !tr_core::edit::spot_protected(100, 100),
            "the inactive anchor registers nothing"
        );
        tr_core::edit::clear_protected_spots();
    }
}
