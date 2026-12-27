//! S1-D-3 (aiStyle-49) — the Angry Nimbus' machine: `NPC.AI()`'s
//! `else if (this.aiStyle == 49)` arm (`NPC.cs:31858-31922`), the ONLY
//! user of the style in the C# (`SetDefaults` case 250, `NPC.cs:12261-12274`;
//! `NPCID.AngryNimbus = 250`, `NPCID.cs:11571`). The cloud hovers 200 px
//! ABOVE the player's centre (speed 4, accel 0.25 with the sign-reversal
//! double-add), and while it horizontally spans the player, floats
//! strictly above them and has a clear sight line, `ai[0]` counts up;
//! every 9th such tick (`ai[0] > 8f`) it drops a Rain projectile (264,
//! speed (0, 5), damage 20) from a random x inside its own body.
//!
//! **WIRED by S1-D-3-wire-smallkinds (2026-11-19).** `NpcKind::AngryNimbus`
//! (protocol id 250, vanilla type 250) now carries `ai_style() == 49`
//! (`NPC.cs:12261-12274`) and the kind-table rows landed in `npc/data.rs`. Live
//! call sites:
//! * [`nimbus_step`] — `update_rng`'s `match self.kind.ai_style()` axis
//!   (`npc.rs`), the `49 =>` arm: the AI plus the generic movement tail
//!   (`Collision_MoveNormal`, `NPC.cs:94006-94009` — type 250 is not in
//!   `ApplyTileCollision`'s special list `:93895-93910` — +
//!   `Collision_MoveWhileDry`, `:93874-93891`). The 250 defaults set
//!   `noGravity` ONLY — `noTileCollide` stays false, so the cloud DOES
//!   collide with tiles (it rests on ceilings; it never falls).
//! * [`angry_nimbus_ai`] — called by `nimbus_step` (the pure AI half).
//! * [`nimbus_find_frame`] — the kind's `find_frame` row (`npc.rs`):
//!   `FindFrame`'s `case 250` (`NPC.cs:73832-73846`, shared with 264/268),
//!   the frame advances every 6 ticks over the 4-frame sheet
//!   (`Main.npcFrameCount[250] = 4`, `Main.cs:2047`, row `:2074` index 250).
//! The rain shot rides `Npc::wants_hostile_shot`, drained by
//! `world_sim/npcs.rs` into the projectile pool.
//!
//! ## RNG order (by construction)
//!
//! The arm's ONLY `Main.rand` draw is the shot's x pick
//! (`Main.rand.Next(base.width - 20)`, `NPC.cs:31917`) — ONE `Next(14)`
//! per 9th qualifying tick, drawn AFTER `ai[0]` resets to 0 and BEFORE
//! the `Projectile.NewProjectile` call. `TargetClosest`
//! (`NPC.cs:78605-78737`) is a deterministic scan with no `Next`. So the
//! machine takes the caller's stream and consumes exactly one `next_max`
//! per shot — witnessed by
//! `s1_d_3_s49_the_stream_advances_once_per_shot`.
//!
//! Deliberate stand-ins (recorded in docs/ANALYSIS.md "The Angry Nimbus'
//! aiStyle-49 machine"):
//! * `Main.netMode != 1` (`NPC.cs:31911`) folds to the host path (the
//!   port is single-player/host) — the rain gate always passes.
//! * The shot rides the plain `Npc::wants_hostile_shot` request list
//!   (the C# call passes no `ai0`/`ai1`, `NPC.cs:31919`); the drain
//!   (`world_sim/npcs.rs`) spawns it with knockback 0. The 264
//!   `SetDefaults` row (`Projectile.cs:3491-3502`: 4×40, aiStyle 45,
//!   hostile, penetrate −1, timeLeft 120, scale 1.1, extraUpdates 1,
//!   ignoreWater) and the projectile aiStyle-45 arm are M4-PROJ work.
//! * The wet/slope/conveyor collision halves (`NPC.cs:94068-94088`,
//!   `:93851-93862`) are the shared collision layer; `nimbus_step` ports
//!   the dry/wet move and the slope pass. The platform fall-through decision
//!   (`Collision_DecideFallThroughPlatforms`, call `:93820`, method `:94200-94238`) DOES include the
//!   aiStyle-49 row (`:94235-94238` — `fall = true`): the cloud drops
//!   through platforms — `nimbus_step` passes it as BOTH `fallThrough`
//!   and `fall2` (`:93827`) into the shared `TileCollision` port.
//! * The thunder ambient roll (`NPC.cs:91375-91378`: `Next(700) == 0`
//!   then `Next(41, 44)`) is `UpdateNPC`'s sound layer — LANDED by W4-f2
//!   (`ambient_sound::idle_sounds` arm 9, wired pre-machine at `:91656`);
//!   it draws BEFORE the AI arm each tick (the wiring witness
//!   `w4_f2_the_nimbus_idle_roll_rides_the_stream_before_the_ai`). The
//!   `HitEffect` dust/gore rows (`:88959-88979`, cloud puff 54) are the
//!   dust-layer skip (the S1-D-3e/f precedent).
#![allow(dead_code)] // WIRED by S1-D-3-wire-smallkinds (axis 49 → nimbus_step); the defaults row + witnesses stay as the audit cross-check

use crate::npc::{Npc, NpcKind};
use crate::player::Player;
use tr_core::{UnifiedRandom, World};

/// `SetDefaults` case 250 (`NPC.cs:12261-12274`): 34×26, aiStyle 49,
/// dmg 50, def 24, 300 HP, kb 0.3, value 300 copper (3 silver —
/// `this.value = 300f`, `:12272`); HitSound NPCHit30 / DeathSound
/// NPCDeath33 (`:12269-12270`). `noGravity` is set by the AI arm every
/// tick (`:31860`), NOT by the defaults row.
pub const ANGRY_NIMBUS: NimbusDefaults = NimbusDefaults {
    width: 34.0,
    height: 26.0,
    ai_style: 49,
    damage: 50,
    defense: 24,
    life_max: 300,
    knock_back_resist: 0.3,
    value: 300.0,
};

/// The cited defaults row's fields (the wiring step folds them into
/// `npc/data.rs`'s kind tables — the `npc_ai_style42.rs` `KindDefaults`
/// convention).
#[derive(Clone, Copy, Debug)]
pub struct NimbusDefaults {
    pub width: f32,
    pub height: f32,
    pub ai_style: i32,
    pub damage: i32,
    pub defense: i32,
    pub life_max: i32,
    pub knock_back_resist: f32,
    /// `NPC.value` in copper — the literal `300f` (`NPC.cs:12272`).
    pub value: f32,
}

/// `Main.npcFrameCount[250] = 4` — the initializer `Main.cs:2047`:
/// ten entries per row starting at `:2049` (ids 0-9), so `:2074`
/// covers ids 250-259 (`4, 3, 5, 3, 3, 3, 4, 5, 6, 4`) — index 250 is
/// its first entry, 4.
pub const NIMBUS_FRAME_COUNT: u32 = 4;

/// `NPC.TargetClosest()` (`NPC.cs:31861`) through the shared selection
/// (`npc_target.rs`, `NPC.cs:78605-78737`) — the single session player
/// as slot 0, the live aggro/no-aggro/tank candidate (the S1-D-3p
/// convention, `npc_target.rs::session_candidate_for`).
/// RNG-free (`:78605-78737` has no `Next`).
fn target_closest(npc: &mut Npc, world: &World, player: &Player) {
    // The shared wiring convention (`npc_target.rs::session_candidate_for`):
    // live `Player.aggro`, `FrameInputs::swing_active` (`itemAnimation > 0`)
    // and `npcTypeNoAggro[250]` (`NPC.cs:78694`, `:78703`).
    let cand = crate::npc_target::session_candidate_for(player, NpcKind::AngryNimbus);
    // The `EverLastingTicker` stamp's only reader is the unported
    // target-line fade — 0 until the caller migration (S1-D-3p).
    crate::npc_target::target_closest(npc, world, &[cand], true, 49, 0);
}

/// One fixed step of the aiStyle-49 arm (`NPC.cs:31858-31922`). The
/// caller's stream is `Main.rand`: exactly one `Next(width - 20)` draw
/// per fired shot (`:31917`), zero otherwise. The shot is pushed onto
/// `Npc::wants_hostile_shot` as `(264, x, y, 0f, 5f, 20)` — the C#'s
/// `Projectile.NewProjectile` int-truncated spawn point (`:31917-31919`).
pub fn angry_nimbus_ai(npc: &mut Npc, world: &World, player: &Player, rng: &mut UnifiedRandom) {
    // `:31860` — noGravity is latched EVERY tick inside the arm. The
    // port carries no noGravity field (the integration choice is the
    // wiring's `nimbus_step`); nothing to write here.
    // `:31861` — TargetClosest every tick, before the aim.
    target_closest(npc, world, player);
    // `:31862-31863` — num735 (the speed) 4f, num736 (the accel) 0.25f.
    let num735 = 4.0f32;
    let num736 = 0.25f32;
    // `:31864-31866` — the aim: the player's CENTRE x, the player's
    // centre y MINUS 200f (the cloud hovers above, `vector88` = own
    // centre).
    let (cx, cy) = npc.center();
    let (pcx, pcy) = player.center();
    let mut num737 = pcx - cx;
    let mut num738 = pcy - cy - 200.0;
    // `:31867-31878` — normalize to the speed; a distance under 20f
    // keeps the CURRENT velocity as the aim (the strict `<`).
    let num739 = (num737 * num737 + num738 * num738).sqrt();
    if num739 < 20.0 {
        num737 = npc.vx;
        num738 = npc.vy;
    } else {
        let scale = num735 / num739;
        num737 *= scale;
        num738 *= scale;
    }
    // `:31879-31894` — the x approach: ±0.25 toward the aim, plus the
    // extra ±0.5 while the velocity still points the OTHER way (the
    // sign-reversal double-add — the comparisons are strict).
    if npc.vx < num737 {
        npc.vx += num736;
        if npc.vx < 0.0 && num737 > 0.0 {
            npc.vx += num736 * 2.0;
        }
    } else if npc.vx > num737 {
        npc.vx -= num736;
        if npc.vx > 0.0 && num737 < 0.0 {
            npc.vx -= num736 * 2.0;
        }
    }
    // `:31895-31910` — the same approach on y.
    if npc.vy < num738 {
        npc.vy += num736;
        if npc.vy < 0.0 && num738 > 0.0 {
            npc.vy += num736 * 2.0;
        }
    } else if npc.vy > num738 {
        npc.vy -= num736;
        if npc.vy > 0.0 && num738 < 0.0 {
            npc.vy -= num736 * 2.0;
        }
    }
    // `:31911-31921` — the rain window: the cloud's box horizontally
    // spans the player's box (`x + width > player.x && x < player.x +
    // player.width`), its BOTTOM edge is strictly ABOVE the player's
    // top (`y + height < player.y`), a clear sight line, and the host
    // role (`Main.netMode != 1`, A02-0027: the live synced
    // `npc.buffs.net_mode`).
    let (w, h) = npc.size();
    if npc.x + w > player.x
        && npc.x < player.x + player.width
        && npc.y + h < player.y
        && npc.buffs.net_mode != 1
        && crate::projectile::can_hit(
            world,
            npc.x,
            npc.y,
            w,
            h,
            player.x,
            player.y,
            player.width,
            player.height,
        )
    {
        npc.ai[0] += 1.0;
        // `:31914-31919` — every 9th qualifying tick (1..8 count, 9
        // fires: `> 8f` strict), reset then the ONE rand draw.
        if npc.ai[0] > 8.0 {
            npc.ai[0] = 0.0;
            // `:31917` — `(int)(position.X + 10f + (float)Next(width - 20))`.
            // width 34 → Next(14), 0..=13. C# `(int)` truncates toward
            // zero; the port's positions are non-negative world pixels,
            // so `as i32` matches.
            let num740 = (npc.x + 10.0 + rng.next_max(w as i32 - 20) as f32) as i32;
            // `:31918-31919` — Y: `(int)(position.Y + height + 4f)`, SpeedX 0,
            // SpeedY 5, Type 264, Damage 20, KnockBack 0.
            let y = (npc.y + h + 4.0) as i32;
            npc.wants_hostile_shot.push((264, num740 as f32, y as f32, 0.0, 5.0, 20));
        }
    }
}

/// The generic movement tail the arm rides in `UpdateNPC` — the dry/wet
/// move for type 250: `Collision_MoveNormal` (`NPC.cs:94006-94009` — plain
/// `Collision.TileCollision`, 250 has no special arm in
/// `ApplyTileCollision` `:93895-93910`) + `Collision_MoveWhileDry`
/// (`:93874-93891`: the `Collision.up` 0.01f nudge, the
/// `collideX`/`collideY` latches off `oldVelocity`, the `oldPosition`
/// stamp, `position += velocity`). The C#'s `fall` is the
/// `Collision_DecideFallThroughPlatforms` result — TRUE for aiStyle 49
/// (`:94235-94238`) and passed to `TileCollision` as BOTH `fallThrough`
/// and `fall2` (`:93827`) — so the cloud drops through platforms; the
/// shared [`crate::collision::tile_collision`] port models that here.
///
/// The wet layer (`Collision_MoveWhileWet`, `:94068-94088`) and the
/// slope/stair passes (`Collision_WalkDownSlopes` `:93807` +
/// `Collision_MoveSlopesAndStairFall(true)` `:93857`) are ported here; the
/// conveyor pass never runs for the 250 (`ConveyorBeltCollision`
/// `:93865-93872` is false for it).
pub fn nimbus_step(npc: &mut Npc, world: &World, player: &Player, rng: &mut UnifiedRandom) {
    angry_nimbus_ai(npc, world, player, rng);
    let (w, h) = npc.size();
    // `:91712-91715` — the shared post-AI X dead-band (double f64
    // compare): a sub-0.005 vx snaps to an exact stop.
    if (npc.vx as f64) < 0.005 && (npc.vx as f64) > -0.005 {
        npc.vx = 0.0;
    }
    // `Collision_WalkDownSlopes` (`:93807`, `:94625-94633`) — the
    // velocity-only slope snap BEFORE the clip. The gravity is the
    // `UpdateNPC_UpdateGravity` field (`NPC.cs:92134-92212`: depth-scaled
    // `0.3f`, wet-overridden to 0.2/0.1/0.15), NOT the bare stock `0.3f`;
    // the helper's `vel.Y == gravity` gate matches `Collision.cs:1688`.
    let gravity = npc.depth_gravity(world);
    let v = crate::collision::walk_down_slope(world, [npc.x, npc.y], [npc.vx, npc.vy], w, h, gravity);
    npc.vx = v[0];
    npc.vy = v[1];
    // `UpdateCollision` `:93808-93819` — `Collision_LavaCollision`
    // (`:94598-94623`) then `Collision_WaterCollision` (`:94335-94558`),
    // BOTH at the CURRENT (pre-move) position, BEFORE `oldVelocity` is
    // captured (`:93821`) and BEFORE `ApplyTileCollision` (`:93827`).
    let npc_type = npc.kind.cs_id() as i32;
    let ai_style = npc.kind.ai_style() as i32;
    // `:94600-94604` — `Collision.LavaCollision`, with the type-441 refusal.
    let mut lava = crate::player::lava_collision(world, npc.x, npc.y, w, h)
        && npc_type != 441;
    let (wet, honey_probe, shimmer_probe) = if crate::ambient_sound::never_wet(
        npc_type,
        ai_style,
        npc.ai[0],
    ) {
        // `:94338-94343` — the never-wet head gate (`flag = false;
        // wetCount = 0; lava = false`).
        npc.wet_count = 0;
        lava = false;
        (false, false, false)
    } else {
        // `:94346` — `Collision.WetCollision` -> `(wet, honey, shimmer)`.
        crate::npc_ai_slime::wet_collision(world, npc.x, npc.y, w as i32, h as i32)
    };
    let was_wet = npc.wet;
    // `:94347-94358` — `honeyWet`/`shimmerWet` are SET-ONLY latches while
    // wet (cleared only by the dry `if (!wet)` arm `:93810-93814`, which
    // the shared water pass mirrors after the splash arms).
    npc.wet = wet;
    if wet {
        npc.honey_wet |= honey_probe;
        npc.shimmer_wet |= shimmer_probe;
    } else {
        npc.lava_wet = false;
        npc.honey_wet = false;
        npc.shimmer_wet = false;
    }
    // `:94605-94607` — `lavaWet = true` on a lava overlap. The combat
    // half (`:94608-94619`: the `lavaImmune`/`dontTakeDamage`/i-frame gate,
    // `immune[255] = 30`, `AddBuff(24, 420)` and `StrikeNPCNoInteraction(50,
    // 0f, 0)`) stays on the shared per-slot `Collision_LavaCollision` pass
    // (`world_sim/npcs.rs`), which owns the NPC pool the strike needs.
    if lava {
        npc.lava_wet = true;
    }
    // `:94460-94463` — leaving the liquid halves velocity.X FIRST, before
    // the `oldVelocity` capture (`:93821`) and the `MoveWhileDry` move.
    if !wet && was_wet {
        npc.vx *= 0.5;
    }
    // `:93821` — oldVelocity, captured after the dead-band, the slope snap
    // and the water-collision exit halving (persisted on the Npc like the
    // C# field).
    npc.old_vx = npc.vx;
    npc.old_vy = npc.vy;
    let old_vx = npc.vx;
    let old_vy = npc.vy;
    // `Collision_MoveNormal` (`:94006-94009`) — the shared
    // `Collision.TileCollision` port with `fall = true` (aiStyle 49,
    // `:94235-94238`) passed as BOTH `fallThrough` and `fall2`
    // (`:93827`): solid-top/platform tiles do not stop the descent, and
    // `up` is set only when an UPWARD move is blocked.
    let tc =
        crate::collision::tile_collision(world, [npc.x, npc.y], [npc.vx, npc.vy], w, h, true, true);
    npc.vx = tc.vel[0];
    npc.vy = tc.vel[1];
    // `:93828-93849` — `Collision_MoveWhileWet(oldDryVelocity, speed)` for
    // a wet cloud, `Collision_MoveWhileDry()` otherwise.
    let (mut mx, mut my) = (npc.vx, npc.vy);
    if npc.wet {
        // `:94068-94088` — the ceiling 0.01 nudge, the FREE axes scaled
        // by the per-liquid speed (shimmer 0.375 / honey 0.25 / water
        // 0.5, `NPC.cs:6015-6021`), a CLIPPED axis at its full clipped
        // speed, and the collide latch on any velocity change.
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
        if npc.vx != old_vx {
            mx = npc.vx;
        }
        if npc.vy != old_vy {
            my = npc.vy;
        }
        npc.collide_x = npc.vx != old_vx;
        npc.collide_y = npc.vy != old_vy;
    } else {
        // `Collision_MoveWhileDry` (`:92591-92607`) — the ceiling nudge
        // (the 0.01f keeps the cloud pressed to the ceiling instead of
        // stalling at vy 0) and the full-speed integration.
        if tc.up {
            npc.vy = 0.01;
        }
        npc.collide_x = npc.vx != old_vx;
        npc.collide_y = npc.vy != old_vy;
        mx = npc.vx;
        my = npc.vy;
    }
    // `:93888-93890`/`:94085-94087` — the stamps + the integration.
    npc.old_x = npc.x;
    npc.old_y = npc.y;
    npc.old_direction = npc.facing;
    npc.x += mx;
    npc.y += my;
    // `:93917-93985` — `Collision_MoveSlopesAndStairFall`
    // (`Collision_DecideFallThroughPlatforms` is TRUE for aiStyle 49,
    // `:94235-94238`, and `stairFall` is latched true before the call).
    // `GetTileCollisionParameters` is the identity box for the 250.
    let sc =
        crate::collision::slope_collision(world, [npc.x, npc.y], [npc.vx, npc.vy], w, h, true);
    if sc.stair && (sc.pos[1] - npc.y).abs() > 8.0 {
        npc.gfx_off_y -= sc.pos[1] - npc.y;
        npc.step_speed = 2.0;
    }
    npc.x = sc.pos[0];
    npc.y = sc.pos[1];
    npc.vx = sc.vel[0];
    npc.vy = sc.vel[1];
}

/// `FindFrame`'s `case 250` (`NPC.cs:73832-73846`, shared with the Rain
/// 264 / Sharknado 268): `frameCounter++`, at `>= 6.0` advance the frame
/// row and reset; wrap at `num * npcFrameCount[type]` (num = the frame
/// height 26 px + the sheet padding). The port's `frame` is the frame
/// INDEX (`npc.rs`'s convention), so the wrap is modulo the count.
/// Returns the new (frame index, counter); the wiring step drives
/// `Npc::frame` and the private `frame_counter` from `find_frame`
/// inside `npc.rs` — the pure twin here takes both by value.
pub fn nimbus_find_frame(frame: u32, frame_counter: f32) -> (u32, f32) {
    let mut counter = frame_counter + 1.0;
    let mut row = frame;
    if counter >= 6.0 {
        row += 1;
        counter = 0.0;
    }
    if row >= NIMBUS_FRAME_COUNT {
        row = 0;
    }
    (row, counter)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc::NpcKind;
    use tr_core::tile::{Tile, FLAG_ACTIVE};
    use tr_core::TILE_PX;

    // The kind-table rows are the wiring step; the tests ride a stand-in
    // kind with the Nimbus' 34x26 hitbox via size_override (the
    // npc_ai_style42 tests' convention).
    fn nimbus(x: f32, y: f32) -> Npc {
        let mut n = Npc::new(NpcKind::Zombie, x, y, 1, 0.0);
        n.size_override = Some((ANGRY_NIMBUS.width, ANGRY_NIMBUS.height));
        n.max_hp = ANGRY_NIMBUS.life_max;
        n.hp = n.max_hp;
        n
    }

    fn air() -> World {
        World::new("t".into(), 200, 120)
    }

    fn player_at(x: f32, y: f32) -> Player {
        let w = air();
        let mut p = Player::spawn(&w);
        p.x = x;
        p.y = y;
        p
    }

    /// `NPC.cs:31862-31878` — the aim is the player's centre minus 200f
    /// on y, normalized to the 4f speed: a cloud far right of and level
    /// with the player accelerates LEFT and UP toward the hover point.
    #[test]
    fn s1_d_3_s49_the_aim_hovers_200_above_the_player() {
        let w = air();
        let p = player_at(100.0 * TILE_PX, 60.0 * TILE_PX);
        let mut n = nimbus(100.0 * TILE_PX + 400.0, 60.0 * TILE_PX);
        let mut rng = UnifiedRandom::new(0);
        angry_nimbus_ai(&mut n, &w, &p, &mut rng);
        assert!(n.vx < 0.0, "the player is left: vx {}", n.vx);
        assert!(n.vy < 0.0, "the hover point is above: vy {}", n.vy);
        // One plain-accel tick from rest: |v| = 0.25 per axis (the aim
        // points left-up, no sign reversal from 0).
        assert_eq!(n.vx, -0.25);
        assert_eq!(n.vy, -0.25);
        assert_eq!(n.target, 0, "TargetClosest picked the session player");
    }

    /// `NPC.cs:31867-31872` — a distance under 20f keeps the CURRENT
    /// velocity as the aim: at the hover point with velocity (1, -1),
    /// the approach drives both components toward themselves (no
    /// change); the bound is STRICT (`< 20f`).
    #[test]
    fn s1_d_3_s49_the_close_aim_keeps_the_current_velocity() {
        let w = air();
        // The hover point: player centre (px + 10, py + 21); the
        // cloud's centre must sit within 20 of (pcx, pcy - 200).
        let px = 100.0 * TILE_PX;
        let py = 60.0 * TILE_PX;
        // Centre exactly ON the hover point: distance 0 < 20.
        let mut n = nimbus(px + 10.0 - 17.0, py + 21.0 - 200.0 - 13.0);
        n.vx = 1.0;
        n.vy = -1.0;
        let p = player_at(px, py);
        let mut rng = UnifiedRandom::new(0);
        angry_nimbus_ai(&mut n, &w, &p, &mut rng);
        // aim == velocity → neither `<` nor `>` fires: unchanged.
        assert_eq!((n.vx, n.vy), (1.0, -1.0));
        // Exactly 20 away (dx +20, dy 0 — the cloud LEFT of the hover
        // point) is NOT < 20: the normalized aim is (4, 0) — vx
        // approaches 4, vy approaches 0.
        let mut n2 = nimbus(px + 10.0 - 17.0 - 20.0, py + 21.0 - 200.0 - 13.0);
        n2.vx = 1.0;
        n2.vy = -1.0;
        angry_nimbus_ai(&mut n2, &w, &p, &mut rng);
        assert_eq!(n2.vx, 1.25, "the aim is +4: plain accel");
        assert_eq!(n2.vy, -0.75, "the aim y is 0: +0.25 toward it");
    }

    /// `NPC.cs:31879-31910` — the sign-reversal double-add: moving
    /// RIGHT (+2) while the aim points LEFT adds 0.25 + 0.5 = 0.75 per
    /// tick; once the velocity crosses zero the extra add stops.
    #[test]
    fn s1_d_3_s49_the_sign_reversal_double_adds() {
        let w = air();
        let px = 100.0 * TILE_PX;
        let py = 60.0 * TILE_PX;
        // Far LEFT of the hover point → the aim x is +4... use far
        // RIGHT so the aim x is negative while vx starts positive.
        let mut n = nimbus(px + 600.0, py - 200.0);
        n.vx = 2.0;
        n.vy = 0.0;
        let p = player_at(px, py);
        let mut rng = UnifiedRandom::new(0);
        angry_nimbus_ai(&mut n, &w, &p, &mut rng);
        assert_eq!(n.vx, 2.0 - 0.75, "0.25 + the 0.5 double-add");
        // From vx -0.1 with a negative aim: plain -0.25 (already
        // negative — the `vx > 0f` gate is false).
        let mut n2 = nimbus(px + 600.0, py - 200.0);
        n2.vx = -0.1;
        angry_nimbus_ai(&mut n2, &w, &p, &mut rng);
        assert_eq!(n2.vx, -0.35);
    }

    /// `NPC.cs:31911-31919` — the rain window: spanning + strictly
    /// above + sight → ai[0] counts; the 9th tick fires ONE shot with
    /// the cited payload and resets the counter.
    #[test]
    fn s1_d_3_s49_the_rain_fires_on_the_ninth_spanning_tick() {
        let w = air();
        let px = 100.0 * TILE_PX;
        let py = 60.0 * TILE_PX;
        // The cloud spans the player's x (both boxes overlap) and its
        // bottom (y + 26) is strictly above the player's top.
        let mut n = nimbus(px - 7.0, py - 100.0);
        let p = player_at(px, py);
        let mut rng = UnifiedRandom::new(0);
        for tick in 1..=8 {
            angry_nimbus_ai(&mut n, &w, &p, &mut rng);
            assert_eq!(n.ai[0], tick as f32);
            assert!(n.wants_hostile_shot.is_empty(), "tick {tick}: no shot yet");
        }
        angry_nimbus_ai(&mut n, &w, &p, &mut rng);
        assert_eq!(n.ai[0], 0.0, "the > 8f reset");
        assert_eq!(n.wants_hostile_shot.len(), 1);
        let (kind, sx, sy, svx, svy, dmg) = n.wants_hostile_shot[0];
        assert_eq!(kind, 264, "the Rain projectile");
        assert_eq!((svx, svy, dmg), (0.0, 5.0, 20));
        // The spawn x is (int)(x + 10 + Next(14)) — inside [x+10, x+23].
        assert!(sx >= n.x + 10.0 && sx <= n.x + 23.0, "spawn x {sx}");
        assert_eq!(sy, (n.y + 26.0 + 4.0).trunc(), "the bottom + 4f");
    }

    /// `NPC.cs:31911` — each window gate alone blocks the count: not
    /// spanning (left/right), NOT strictly above (bottom == player top
    /// is `<`-false), and a solid wall between the boxes (CanHit).
    #[test]
    fn s1_d_3_s49_the_window_gates_are_strict() {
        let px = 100.0 * TILE_PX;
        let py = 60.0 * TILE_PX;
        let p = player_at(px, py);
        let mut rng = UnifiedRandom::new(0);
        // Fully left: x + 34 == px → `>` false.
        let w = air();
        let mut n = nimbus(px - 34.0, py - 100.0);
        angry_nimbus_ai(&mut n, &w, &p, &mut rng);
        assert_eq!(n.ai[0], 0.0, "the touching left edge does not span");
        // Fully right: x == px + 20 → `<` false.
        let mut n2 = nimbus(px + 20.0, py - 100.0);
        angry_nimbus_ai(&mut n2, &w, &p, &mut rng);
        assert_eq!(n2.ai[0], 0.0, "the touching right edge does not span");
        // Bottom edge level with the player's top: y + 26 == py → `<`
        // false.
        let mut n3 = nimbus(px - 7.0, py - 26.0);
        angry_nimbus_ai(&mut n3, &w, &p, &mut rng);
        assert_eq!(n3.ai[0], 0.0, "level bottoms are not strictly above");
        // One pixel higher counts.
        let mut n4 = nimbus(px - 7.0, py - 27.0);
        angry_nimbus_ai(&mut n4, &w, &p, &mut rng);
        assert_eq!(n4.ai[0], 1.0);
        // A solid slab between the cloud and the player blocks the
        // sight walk: the boxes overlap in x, so the Manhattan walk
        // (`projectile::can_hit`, `Collision.cs:381-479`) steps
        // VERTICALLY and tests the left/right neighbours — a 3-wide
        // solid row between the two centre rows fails the walk.
        let mut w2 = air();
        let centre_x = ((px + 10.0) / TILE_PX) as i32; // both centre columns
        let slab_row = ((py - 50.0) / TILE_PX) as i32; // between the centres
        for x in centre_x - 1..=centre_x + 1 {
            let i = w2.index(x, slab_row);
            w2.tiles[i] = Tile { kind: 1, ..Default::default() };
            w2.tiles[i].flags |= FLAG_ACTIVE;
        }
        let mut n5 = nimbus(px - 7.0, py - 100.0);
        angry_nimbus_ai(&mut n5, &w2, &p, &mut rng);
        assert_eq!(n5.ai[0], 0.0, "the slab blocks the rain window");
    }

    /// RNG witness (written, NOT run — code-only mode): the ONLY draw
    /// is the shot's `Next(14)` (`NPC.cs:31917`). A run of 9 qualifying
    /// ticks consumes exactly ONE `next_max`; a control stream advanced
    /// once must match the carried stream draw-for-draw. The
    /// non-qualifying ticks consume ZERO.
    #[test]
    fn s1_d_3_s49_the_stream_advances_once_per_shot() {
        let w = air();
        let px = 100.0 * TILE_PX;
        let py = 60.0 * TILE_PX;
        let p = player_at(px, py);
        let mut carried = UnifiedRandom::new(123);
        let mut control = UnifiedRandom::new(123);
        let mut n = nimbus(px - 7.0, py - 100.0);
        // 8 non-firing ticks: the streams stay identical.
        for _ in 0..8 {
            angry_nimbus_ai(&mut n, &w, &p, &mut carried);
        }
        for _ in 0..8 {
            assert_eq!(carried.next_max(1000), control.next_max(1000));
        }
        // The 9th tick fires: exactly one Next(14) draw.
        let mut carried2 = UnifiedRandom::new(77);
        let mut control2 = UnifiedRandom::new(77);
        let mut n2 = nimbus(px - 7.0, py - 100.0);
        n2.ai[0] = 8.0;
        angry_nimbus_ai(&mut n2, &w, &p, &mut carried2);
        assert_eq!(n2.wants_hostile_shot.len(), 1);
        let expected_x = (n2.x + 10.0 + control2.next_max(14) as f32) as i32;
        assert_eq!(n2.wants_hostile_shot[0].1, expected_x as f32);
        for _ in 0..8 {
            assert_eq!(carried2.next_max(1000), control2.next_max(1000));
        }
    }

    /// `NPC.cs:94006-94009` + `:93874-93891` — the movement tail: free
    /// air integrates the velocity and stamps oldPosition; a blocked
    /// axis zeroes its velocity and latches the collide flag; the
    /// ceiling nudge writes vy 0.01.
    #[test]
    fn s1_d_3_s49_the_step_integrates_and_latches_collisions() {
        let w = air();
        let p = player_at(100.0 * TILE_PX, 60.0 * TILE_PX);
        let mut n = nimbus(100.0 * TILE_PX + 400.0, 40.0 * TILE_PX);
        n.vx = 1.5;
        n.vy = -0.5;
        let (x0, y0) = (n.x, n.y);
        let mut rng = UnifiedRandom::new(0);
        nimbus_step(&mut n, &w, &p, &mut rng);
        // The AI arm adjusts the velocity first (the aim is left-down
        // from up-right... vx 1.5 > aim < 0 → -0.75 double-add).
        assert_eq!(n.old_x, x0);
        assert_eq!(n.old_y, y0);
        assert!(!n.collide_x && !n.collide_y, "free air: no latches");
        // A ceiling directly above: the row above the head is solid →
        // the vy 0.01 nudge + the collideY latch (vy changed). The AI runs
        // FIRST and would re-aim a preset vy, so park the cloud ON the
        // hover point (distance < 20 keeps the CURRENT velocity, `:31868`):
        // player centre (1610, 981) → hover (1610, 781), cloud centre
        // (1610, 781) → top y = 768.
        let mut w2 = air();
        let head_row = ((768.0 - 1.0) / TILE_PX) as i32; // 47
        for x in 90..130 {
            let i = w2.index(x, head_row);
            w2.tiles[i] = Tile { kind: 1, ..Default::default() };
            w2.tiles[i].flags |= FLAG_ACTIVE;
        }
        let mut n2 = nimbus(1593.0, 768.0); // centre (1610, 781)
        n2.vy = -0.5;
        nimbus_step(&mut n2, &w2, &p, &mut rng);
        assert!(n2.collide_y, "the ceiling changed vy");
        assert_eq!(n2.vy, 0.01, "the Collision.up nudge (:93878)");
    }

    /// `NPC.cs:78694`/`:78703` — the target candidate reads the live
    /// `Player.aggro` and `itemAnimation > 0` (`swing_active`): a stealthed
    /// (aggro < 0), idle player that was already the target keeps the NPC's
    /// current facing; an active swing clears the gate and recomputes it.
    #[test]
    fn s1_d_3_s49_target_candidate_reads_live_aggro_and_swing() {
        let w = air();
        let px = 100.0 * TILE_PX;
        let py = 60.0 * TILE_PX;
        let mut p = player_at(px, py);
        // npc LEFT of the player: a recomputed facing would be +1.
        let mut n = nimbus(px - 400.0, py - 100.0);
        n.target = 0;
        n.old_target = 0;
        n.facing = -1;
        p.aggro = -400;
        p.frame_inputs.swing_active = false;
        let mut rng = UnifiedRandom::new(0);
        angry_nimbus_ai(&mut n, &w, &p, &mut rng);
        assert_eq!(n.target, 0);
        assert_eq!(n.facing, -1, "idle + aggro < 0 inherits the old facing");
        // A swing in progress (itemAnimation > 0) breaks the inheritance.
        let mut n2 = nimbus(px - 400.0, py - 100.0);
        n2.target = 0;
        n2.old_target = 0;
        n2.facing = -1;
        p.frame_inputs.swing_active = true;
        angry_nimbus_ai(&mut n2, &w, &p, &mut rng);
        assert_eq!(n2.facing, 1, "an active swing recomputes the facing");
    }

    /// `NPC.cs:73832-73846` — the frame clock: 6 ticks per frame, the
    /// wrap at the frame count (the `Main.npcFrameCount[250]` row).
    #[test]
    fn s1_d_3_s49_the_frame_advances_every_six_ticks_and_wraps() {
        let mut frame = 0u32;
        let mut counter = 0.0f32;
        for tick in 1..=6 * NIMBUS_FRAME_COUNT {
            (frame, counter) = nimbus_find_frame(frame, counter);
            if tick % 6 == 0 {
                assert_eq!(counter, 0.0);
                assert_eq!(frame, (tick / 6) % NIMBUS_FRAME_COUNT);
            } else {
                assert_eq!(counter, (tick % 6) as f32);
            }
        }
        assert_eq!(frame, 0, "the full cycle wraps to row 0");
    }

    /// The cited `SetDefaults` row (`NPC.cs:12261-12274`) — the wiring
    /// step's kind-table pin.
    #[test]
    fn s1_d_3_s49_the_defaults_row_matches_the_csharp_table() {
        assert_eq!((ANGRY_NIMBUS.width, ANGRY_NIMBUS.height), (34.0, 26.0));
        assert_eq!(ANGRY_NIMBUS.ai_style, 49);
        assert_eq!(ANGRY_NIMBUS.damage, 50);
        assert_eq!(ANGRY_NIMBUS.defense, 24);
        assert_eq!(ANGRY_NIMBUS.life_max, 300);
        assert_eq!(ANGRY_NIMBUS.knock_back_resist, 0.3);
        assert_eq!(ANGRY_NIMBUS.value, 300.0, "the literal 300f (:12272)");
    }

    /// p01616 (c11118/c11119/c11120/c11121) — `UpdateCollision`
    /// (`NPC.cs:93805-93850`) + `Collision_WaterCollision` (`:94335-94558`):
    /// the probe runs BEFORE `oldVelocity` (`:93821`) and the move; leaving
    /// the liquid halves `velocity.X` (`:94462`) before the capture, so the
    /// dry move carries HALF the velocity and the halving alone raises no
    /// `collide_x` latch; `honeyWet` is a set-only latch while wet
    /// (`:94347-94350`) and clears on the dry tick (`:93810-93814`);
    /// `oldDirection` is stamped before the integration (`:93888-93889`).
    #[test]
    fn p01616_nimbus_water_exit_halves_vx_before_move_and_latches_liquids() {
        use tr_core::tile::LiquidKind;
        let px = 100.0 * TILE_PX;
        let py = 60.0 * TILE_PX;
        let p = player_at(px, py);
        // Park the cloud ON the hover point (distance < 20 keeps the
        // current velocity, `:31868`): the AI is velocity-neutral.
        let mut rng = UnifiedRandom::new(0);
        // Exit tick: previously wet, now dry -> vx 4 -> 2 BEFORE the
        // oldVelocity capture and the MoveWhileDry integration (x +2, not +4).
        let w = air();
        let mut n = nimbus(1593.0, 768.0);
        n.wet = true;
        n.honey_wet = true;
        n.facing = -1;
        n.vx = 4.0;
        n.vy = 0.0;
        nimbus_step(&mut n, &w, &p, &mut rng);
        assert!(!n.wet, "the dry probe clears wet (:94460-94463)");
        assert_eq!(n.vx, 2.0, "exit halves velocity.X (:94462)");
        assert_eq!(n.old_vx, 2.0, "oldVelocity captured after the halving (:93821)");
        assert_eq!(n.old_x, 1593.0);
        assert_eq!(n.x, 1595.0, "MoveWhileDry moves at the halved speed");
        assert!(!n.collide_x, "the halving alone is not a tile clip");
        assert_eq!(n.old_direction, n.facing, "oldDirection stamped (:93888)");
        assert!(
            !n.honey_wet && !n.shimmer_wet && !n.lava_wet,
            "the dry tick clears the liquid latches (:93810-93814)"
        );
        // Wet tick in plain water: honey_wet stays latched (the probe says
        // water, the latch holds) so the honey slow 0.25 applies (:94347).
        let mut ww = air();
        for (tx, ty) in [(100, 48), (100, 49)] {
            let i = ww.index(tx, ty);
            ww.tiles[i].liquid = 255;
            ww.tiles[i].set_liquid_kind(LiquidKind::Water);
        }
        let mut m = nimbus(1593.0, 768.0);
        m.wet = true;
        m.honey_wet = true;
        m.vx = 2.0;
        m.vy = 0.0;
        nimbus_step(&mut m, &ww, &p, &mut rng);
        assert!(m.wet, "the pre-move probe hits the water cell");
        assert!(m.honey_wet, "honeyWet latches while wet (:94347-94350)");
        assert_eq!(m.old_x, 1593.0);
        assert_eq!(m.x, 1593.0 + 2.0 * 0.25, "honey slow 0.25 (:6033)");
    }
}
