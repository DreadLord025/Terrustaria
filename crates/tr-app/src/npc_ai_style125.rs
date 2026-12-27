//! The aiStyle-125 family — the Clumsy Slime Balloon
//! (`NPC.AI_125_ClumsySlimeBalloon`, `NPC.cs:44182-44313`, dispatched
//! at `:41585-41588`). W4-d33, research/25 row 125, CODE-ONLY MODE (no
//! compiler invoked; the witness tests below are written, not run).
//!
//! ## Census
//!
//! The family has exactly ONE vanilla member: the BoundTownSlimePurple
//! 686 (`NPCID.BoundTownSlimePurple`, `ID/NPCID.cs:12443`; `SetDefaults`
//! row `NPC.cs:17668-17683`) — the balloon carrying the trapped town
//! slime. The census of `this.aiStyle = 125;` returns exactly that one
//! hit (`:17672`) — no projectile-space user. The port dispatches the
//! arm live (`npc.rs`, `125 => axis_style125`).
//!
//! ## The machine
//!
//! The wind-drifting balloon (the aiStyle-113 sibling WITHOUT the
//! slave): it pops on contact and frees the town slime.
//!
//! The first tick (`:44184-44189`, non-client): TargetClosest +
//! `localAI[0] = 1` + netUpdate. `spriteDirection = direction`,
//! `rotation = vx * 0.05` (`:44190-44191`).
//!
//! The target vector (`:44192-44208`): the Bottom-relative aim — the
//! above-target tile count `(int)dy / -16` (zeroed when the facing
//! disagrees with the sign), the distance.
//!
//! The pop gate (`:44209-44222`): `wet || collideX || (collideY &&
//! oldVy < 0)` — the `oldVx + direction*8` X-rewind, the no-face
//! retarget, the facing flip + `vx = direction*2`, `life = -1`,
//! `active = false`, netUpdate, the DeathSound — RETURN. The C# calls
//! HitEffect between `life = -1` and `active = false`
//! (`NPC.cs:44216-44218`); the port runs that ONE HitEffect inline in
//! [`style125_step`] (the 686 arm below), before `active = false`.
//!
//! The collideY snap (`:44223-44227`): `oldVy > 0 ? 1 : -1` + the
//! no-face retarget.
//!
//! The wind cruise (`:44228-44247`): the `3 + |windSpeedTarget|*2`
//! cap, the 0.04 accel, the against-sign 0.15/0.1 double-accel, the
//! clamp.
//!
//! The ground scan (`:44248-44268`): the `8 + num2`-deep
//! direction-shifted column (solid OR liquid), the `< row + 5 + num2`
//! near flag.
//!
//! The hover OR the ladder (`:44269-44311`): within 400 px AND sighted
//! — the INTEGER quarter-height compare, the ±0.035 accel with the
//! sign-crossing double; else the 0.05/-0.1/-0.2 ladder caps 2/-4.
//!
//! ## The HitEffect 686 arm
//!
//! `NPC.cs:82751-82784` (the `life <= 0` gate): THREE gores of type
//! `1143 + Next(3)` at `Bottom + (0,-50).RotatedBy(rotation) +
//! NextVector2Circular(15,15)`, velocity `NextVector2Circular(2,2)`
//! then `vy -= NextFloat()` then `×4`; ONE gore 1146 with the (5,5)
//! circle. The non-client release (`:82771-82783`): `position =
//! Bottom + (0, 48)`, `Transform(680)` (the TownSlimePurple — the
//! outcome seam), the `unlockedSlimePurpleSpawn` latch (the wiring's
//! world-state flag + the netMode-2 SendData 7).
//!
//! ONE execution: the C# calls `HitEffect()` exactly once from the pop
//! (`NPC.cs:44217`), and the `active = false` that follows (`:44218`)
//! means `checkDead` never reaches it again. The port runs it once too —
//! INLINE in [`style125_step`] via `npc_hit_effect_a::balloon_686_burst`
//! (the burst draws ride the same `RngKey::UpdateNpcs` stream at the
//! pop turn); the balloon carries `Npc::balloon_pop_rewind`, so the
//! canonical `death_hit_effect_dispatch` 686 arm skips its copy for a
//! popped balloon (a strike-kill still pays it there).
//!
//! ## The collision box
//!
//! `GetTileCollisionParameters` (`NPC.cs:94090-94164`, the 686 arm at
//! `:94104-94112`): the balloon's box extends DOWN 64 px and re-centres
//! to width 32, then the trailing re-anchor (`:94160-94163`) pulls Y
//! back by `height - cHeight` (net: the top stays at `y`, the bottom
//! drops 64 px). [`balloon_collision_box`] ports it.
//!
//! ## RNG order (by construction)
//!
//! [`style125_step`] draws NOTHING except on the pop: TargetClosest is
//! RNG-free, and the pop pays the 686 HitEffect burst's argument order
//! inline (the same `RngKey::UpdateNpcs` stream): per gore 5 argument
//! draws (Circular(15,15)/(5,5) = 2 NextFloat, Circular(2,2) = 2, the
//! type Next(3) for the three colour gores, the vy NextFloat) then the
//! pool internals.
//!
//! ## FindFrame
//!
//! No case 686 exists in `NPC.FindFrame`;
//! `Main.npcFrameCount[686] = 1` (`Main.cs:2117`). Nothing to port.

use crate::npc::Npc;
use crate::npc_target::{target_closest, TargetCandidate, NO_TARGET};
use glam::Vec2;
use tr_core::gore::GorePool;
use tr_core::tiledata::TILE_SOLID;
use tr_core::{UnifiedRandom, World};

/// The type-686 `SetDefaults` row (`NPC.cs:17668-17683`), verbatim.
/// The row writes NO HitSound (null — the balloon only pops).
#[allow(dead_code)] // the wired step does not read the defaults row yet
pub struct ClumsyBalloonDefaults {
    pub width: i32,
    pub height: i32,
    pub ai_style: i32,
    pub damage: i32,
    pub defense: i32,
    pub life_max: i32,
    /// `(SoundType, Style)` — `SoundID.NPCDeath63` (`SoundID.cs:402`).
    pub death_sound: (i32, i32),
    pub knock_back_resist: f32,
    pub value: f32,
    pub rarity: i32,
    pub no_gravity: bool,
    pub no_tile_collide: bool,
    pub dont_take_damage_from_hostiles: bool,
}

/// `NPC.cs:17668-17683` — `else if (this.type == 686)`.
#[allow(dead_code)] // the wired step does not read the defaults row yet
pub const CLUMSY_BALLOON: ClumsyBalloonDefaults = ClumsyBalloonDefaults {
    width: 20,
    height: 20,
    ai_style: 125,
    damage: 0,
    defense: 0,
    life_max: 1,
    death_sound: (4, 63),
    knock_back_resist: 0.3,
    value: 0.0,
    rarity: 2,
    no_gravity: true,
    no_tile_collide: true,
    dont_take_damage_from_hostiles: true,
};

/// `Main.npcFrameCount[686]` = 1 (`Main.cs:2117`, the 680-689 row).
#[allow(dead_code)] // the wired step does not read the frame count yet
pub const CLUMSY_BALLOON_FRAME_COUNT: u32 = 1;

/// The per-tick environment.
pub struct Style125Env<'a> {
    pub world: &'a World,
    pub gore: &'a mut GorePool,
    pub rng: &'a mut UnifiedRandom,
    /// The `Main.player[]` slots as `TargetClosest` sees them.
    pub players: &'a [TargetCandidate],
    /// `Main.windSpeedTarget` — the cruise cap.
    pub wind_speed_target: f32,
    /// `Main.netMode`.
    pub net_mode: i32,
    /// `Main.EverLastingTicker` for the selection's `targetSetFrame`.
    pub ticker: u64,
}

/// The arm's per-tick side effects beyond the NPC state.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Style125Outcome {
    /// The pop (`:44209-44222`): `life = -1` + the inline 686 HitEffect
    /// + `active = false`. The caller owes the silent pool removal and
    /// the `Transform(680)` / unlock latch.
    pub died: bool,
    /// The pop's `SoundEngine.PlaySound(this.DeathSound, position)`
    /// — `(type, style, x, y)` = NPCDeath63 `(4, 63)` (re-anchored
    /// position at non-client).
    pub sounds: Vec<(i32, i32, f32, f32)>,
    /// The HitEffect release (`:82774`): `Transform(680)` — the
    /// TownSlimePurple. Produced on the pop when `net_mode != 1`.
    pub transform: Option<i32>,
    /// The `unlockedSlimePurpleSpawn` latch (`:82775-82782`) — produced
    /// on the pop when `net_mode != 1` and the World flag is still down.
    pub unlock_purple_slime: bool,
    /// The X-rewind amount (`oldVx + direction*8`) applied on the pop.
    pub pop_rewind: Option<f32>,
}

/// XNA `Vector2.Length()` — the f32 sum widened to f64 for the root.
fn length(v: Vec2) -> f32 {
    ((v.x * v.x + v.y * v.y) as f64).sqrt() as f32
}

/// `Math.Sign(float)` — -1/0/+1.
fn math_sign(v: f32) -> i32 {
    if v > 0.0 {
        1
    } else if v < 0.0 {
        -1
    } else {
        0
    }
}

/// The target slot's candidate — the style16 `target_of` fallback.
fn target_of<'a>(npc: &Npc, players: &'a [TargetCandidate]) -> &'a TargetCandidate {
    // `Main.player[this.target]` (`NPC.cs:44269`) indexes the fixed 256-slot
    // C# array, so the read can never miss; the port's slot-indexed slice may
    // be shorter (or empty in a test / front-end tick), so a stale slot
    // falls back to 0 and a missing slot to the inactive C# dummy
    // (`npc_target::NO_TARGET`) instead of panicking.
    let i = if npc.target >= 0 && (npc.target as usize) < players.len() {
        npc.target as usize
    } else {
        0
    };
    players.get(i).unwrap_or(&NO_TARGET)
}

/// `NPC.GetTileCollisionParameters`'s 686 arm
/// (`NPC.cs:94104-94112`, trailing re-anchor `:94160-94163`): the
/// string-extended collision box (the fixed 64-px down-extension, the
/// width-32 re-centre, then the `height - cHeight` Y re-anchor that
/// restores the top to `y`).
#[allow(dead_code)] // the wired step does not pass the box to the integrator yet
pub fn balloon_collision_box(x: f32, y: f32, w: i32, h: i32) -> (f32, f32, i32, i32) {
    let num = 64;
    let mut cy = y + num as f32;
    let ch = h + num;
    let cw = 32;
    // `cPosition.X += cWidth / 2` reads the OLD width (the C# order).
    let cx = x + (w / 2) as f32 - (cw / 2) as f32;
    // `if (cHeight != height) cPosition.Y += height - cHeight;` (`:94160-94163`).
    if ch != h {
        cy += h as f32 - ch as f32;
    }
    (cx, cy, cw, ch)
}

/// One fixed step of the aiStyle-125 arm (`NPC.cs:44182-44313`), in C#
/// order. The caller owns the movement integration (through
/// [`balloon_collision_box`]) and drains [`Style125Outcome`].
pub fn style125_step(npc: &mut Npc, env: &mut Style125Env<'_>) -> Style125Outcome {
    let mut out = Style125Outcome::default();
    // `:44184-44189` — the first tick.
    if npc.local_ai[0] == 0.0 && env.net_mode != 1 {
        if !env.players.is_empty() {
            target_closest(npc, env.world, env.players, true, 125, env.ticker);
        }
        npc.local_ai[0] = 1.0;
        npc.net_update = true;
    }
    // `:44190-44191` — the facing + the tilt.
    npc.sprite_dir = npc.facing;
    npc.rotation = npc.vx * 0.05;
    let (w, h) = npc.size();
    let center = Vec2::new(npc.x + w / 2.0, npc.y + h / 2.0);
    let bottom = Vec2::new(npc.x + w / 2.0, npc.y + h);
    // `:44192-44208` — the target vector.
    let mut dist = f32::INFINITY; // num
    let mut extra_depth = 0i32; // num2
    if npc.target >= 0 && (npc.target as usize) < env.players.len() {
        let p = &env.players[npc.target as usize];
        if p.active && !p.dead && !p.ghost {
            // `A02-0119 / NPC.cs:44198`: `targetData.Center` is
            // `Position + (Width, Height) / 2f` (`NPCAimedTarget.cs:22-24`),
            // i.e. float halves — odd sizes (21x67 mount) differ by 0.5 px.
            let to_target =
                Vec2::new(p.x + p.width as f32 / 2.0, p.y + p.height as f32 / 2.0) - bottom;
            if to_target.y < 0.0 {
                extra_depth = to_target.y as i32 / -16;
            }
            dist = length(to_target);
            if npc.facing != math_sign(to_target.x) {
                extra_depth = 0;
            }
        }
    }
    // `:44209-44222` — the pop gate.
    if npc.wet || npc.collide_x || (npc.collide_y && npc.old_vy < 0.0) {
        let rewind = npc.old_vx + npc.facing as f32 * 8.0;
        npc.x -= rewind;
        out.pop_rewind = Some(rewind);
        if !env.players.is_empty() {
            target_closest(npc, env.world, env.players, false, 125, env.ticker);
        }
        npc.facing *= -1;
        npc.vx = npc.facing as f32 * 2.0;
        npc.hp = -1; // `this.life = -1`
        // `HitEffect()` (`NPC.cs:44217`) runs INLINE here, before `active =
        // false`: the 686 `life <= 0` arm (`NPC.cs:82751-82784`) — the 3+1
        // gore burst at `Bottom + (0,-50).RotatedBy(rotation)`; then, on
        // `netMode != 1`, `position = Bottom + (0,48)`, `Transform(680)`
        // and the `unlockedSlimePurpleSpawn` latch (`:82771-82783`).
        crate::npc_hit_effect_a::balloon_686_burst(npc, &mut *env.gore, &mut *env.rng, env.world);
        if env.net_mode != 1 {
            npc.x += w / 2.0;
            npc.y += h + 48.0;
            out.transform = Some(680);
            if !env.world.unlocked_slime_purple_spawn {
                out.unlock_purple_slime = true;
            }
        }
        out.died = true; // `active = false`
        npc.net_update = true;
        // `SoundEngine.PlaySound(DeathSound, position)` (`:44220`): AFTER
        // HitEffect, so the non-client plays at the re-anchored position.
        out.sounds.push((4, 63, npc.x, npc.y));
        return out;
    }
    // `:44223-44227` — the collideY snap.
    if npc.collide_y {
        npc.vy = if npc.old_vy > 0.0 { 1.0 } else { -1.0 };
        if !env.players.is_empty() {
            target_closest(npc, env.world, env.players, false, 125, env.ticker);
        }
    }
    // `:44228-44247` — the wind cruise.
    let cap = 3.0 + env.wind_speed_target.abs() * 2.0; // num4
    if math_sign(npc.vx) != npc.facing || npc.vx.abs() < cap {
        npc.vx += npc.facing as f32 * 0.04;
        if npc.vx * (npc.facing as f32) < 0.0 {
            if npc.vx.abs() > cap {
                npc.vx += npc.facing as f32 * 0.15;
            } else {
                npc.vx += npc.facing as f32 * 0.1;
            }
        } else if npc.vx.abs() > cap {
            npc.vx = npc.facing as f32 * cap;
        }
    }
    // `:44248-44268` — the ground scan (8 + num2 deep).
    let col = ((npc.x + (w as i32 / 2) as f32) / 16.0) as i32 + npc.facing;
    let row = ((npc.y + h) / 16.0) as i32;
    let mut no_ground = true; // flag
    let depth = 8 + extra_depth; // num7
    let mut ground_near = false; // flag2
    for i in row..row + depth {
        let blocked = env.world.tile(col, i).is_some_and(|t| {
            (t.active() && !t.inactive() && TILE_SOLID.has(t.kind)) || t.liquid > 0
        });
        if blocked {
            if i < row + 5 + extra_depth {
                ground_near = true;
            }
            no_ground = false;
            break;
        }
    }
    // `:44269-44311` — the hover OR the gravity ladder.
    let p = target_of(npc, env.players);
    let sighted = crate::projectile::can_hit(
        env.world,
        npc.x,
        npc.y,
        w,
        h,
        p.x,
        p.y,
        p.width as f32,
        p.height as f32,
    );
    if dist < 400.0 && sighted {
        let cap_y = 2.0f32; // num8
        let accel = 0.035f32; // num9
        let my_quarter = center.y + (h as i32 / 4) as f32;
        let their_quarter = p.y + (p.height / 4) as f32;
        if my_quarter > their_quarter && npc.vy > 0.0 - cap_y {
            npc.vy -= accel;
            if npc.vy > 0.0 {
                npc.vy -= accel;
            }
        } else if my_quarter < their_quarter && npc.vy < cap_y {
            npc.vy += accel;
            if npc.vy < 0.0 {
                npc.vy += accel;
            }
        }
    } else {
        if no_ground {
            npc.vy += 0.05;
        } else {
            npc.vy -= 0.1;
        }
        if ground_near {
            npc.vy -= 0.2;
        }
        if npc.vy > 2.0 {
            npc.vy = 2.0;
        }
        if npc.vy < -4.0 {
            npc.vy = -4.0;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc::NpcKind;

    /// A 686-shaped NPC (the style73 placeholder convention).
    fn balloon(x: f32, y: f32) -> Npc {
        let d = &CLUMSY_BALLOON;
        let mut n = Npc::new(NpcKind::Zombie, x, y, 1, 0.0);
        n.size_override = Some((d.width as f32, d.height as f32));
        n.hp = d.life_max;
        n.max_hp = d.life_max;
        n.facing = 1;
        n.local_ai[0] = 1.0; // skip the first tick by default
        n.target = 0;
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

    /// `NPC.cs:17668-17683` — the SetDefaults row, field by field.
    #[test]
    fn w4_d33_s125_the_defaults_row() {
        let d = &CLUMSY_BALLOON;
        assert_eq!((d.width, d.height), (20, 20));
        assert_eq!(d.ai_style, 125);
        assert_eq!((d.damage, d.defense, d.life_max), (0, 0, 1));
        assert_eq!(d.death_sound, (4, 63));
        assert_eq!(d.knock_back_resist, 0.3);
        assert_eq!(d.value, 0.0);
        assert_eq!(d.rarity, 2);
        assert!(d.no_gravity && d.no_tile_collide && d.dont_take_damage_from_hostiles);
        assert_eq!(CLUMSY_BALLOON_FRAME_COUNT, 1);
    }

    /// `:44184-44191` — the first tick + the facing/tilt writes.
    #[test]
    fn w4_d33_s125_the_first_tick() {
        let w = air();
        let mut gore = GorePool::new();
        let players = [cand(300.0, 100.0)];
        let mut rng = UnifiedRandom::new(125);
        let mut n = balloon(100.0, 100.0);
        n.local_ai[0] = 0.0;
        n.vx = 2.0;
        let mut env = Style125Env {
            world: &w,
            gore: &mut gore,
            rng: &mut rng,
            players: &players,
            wind_speed_target: 0.0,
            net_mode: 0,
            ticker: 7,
        };
        let _ = style125_step(&mut n, &mut env);
        assert_eq!(n.local_ai[0], 1.0);
        assert!(n.net_update);
        assert_eq!(n.sprite_dir, n.facing);
        assert_eq!(n.rotation, 0.1, "vx 2 * 0.05");
    }

    /// `:44209-44222` — the pop: the rewind, the facing flip, life -1,
    /// the INLINE 686 HitEffect (`:82751-82784`: 3+1 burst, re-anchor
    /// `Bottom + (0,48)`, `Transform(680)`, the unlock latch), the death
    /// flag, the DeathSound (at the re-anchored position).
    #[test]
    fn w4_d33_s125_the_pop_and_release() {
        let w = air();
        let mut gore = GorePool::new();
        let players = [cand(300.0, 100.0)];
        let mut rng = UnifiedRandom::new(125);
        let oracle = UnifiedRandom::new(125);
        let mut n = balloon(100.0, 100.0);
        n.wet = true;
        n.old_vx = 1.0;
        let mut env = Style125Env {
            world: &w,
            gore: &mut gore,
            rng: &mut rng,
            players: &players,
            wind_speed_target: 0.0,
            net_mode: 0,
            ticker: 7,
        };
        let out = style125_step(&mut n, &mut env);
        assert!(out.died);
        assert_eq!(n.hp, -1);
        assert_eq!(n.facing, -1);
        assert_eq!(n.vx, -2.0);
        assert_eq!(out.pop_rewind, Some(9.0));
        // The 686 HitEffect ran inline (`:82771-82783`): re-anchor to
        // Bottom + (0,48) = (91+10, 100+20+48), Transform(680), unlock.
        assert_eq!(out.transform, Some(680));
        assert!(out.unlock_purple_slime, "the latch is still down");
        assert_eq!((n.x, n.y), (101.0, 168.0), "Bottom + (0,48)");
        assert_eq!(
            out.sounds,
            vec![(4, 63, 101.0, 168.0)],
            "DeathSound at the re-anchored position"
        );
        // The 3 colour gores + the 1146 crystal (`:82753-82770`).
        let active = env.gore.slots()[..4].iter().filter(|g| g.active).count();
        assert_eq!(active, 4, "the 686 burst (3 colour + crystal)");
        for g in &env.gore.slots()[..3] {
            assert!((1143..=1145).contains(&g.gore_type), "type {}", g.gore_type);
        }
        assert_eq!(env.gore.slots()[3].gore_type, 1146);
        assert_ne!(env.rng.peek(), oracle.peek(), "the pop paid the burst draws");
        // The client mode skips the release (no re-anchor / Transform /
        // latch) but still pays the burst at the pre-reanchor position.
        let mut n = balloon(100.0, 100.0);
        n.wet = true;
        env.net_mode = 1;
        let out = style125_step(&mut n, &mut env);
        assert!(out.died);
        assert_eq!(out.transform, None);
        assert!(!out.unlock_purple_slime);
        assert_eq!((n.x, n.y), (92.0, 100.0), "client: no re-anchor");
        assert_eq!(out.sounds, vec![(4, 63, 92.0, 100.0)]);
        let active = env.gore.slots()[4..8].iter().filter(|g| g.active).count();
        assert_eq!(active, 4, "client still runs HitEffect's burst");
    }

    /// `:44228-44247` — the wind cruise: the 3 + |wind|*2 cap, the
    /// 0.04 accel, the against-sign 0.1 double-accel.
    #[test]
    fn w4_d33_s125_the_wind_cruise() {
        let w = air();
        let mut gore = GorePool::new();
        let players = [cand(100000.0, 100000.0)];
        let mut rng = UnifiedRandom::new(125);
        let mut env = Style125Env {
            world: &w,
            gore: &mut gore,
            rng: &mut rng,
            players: &players,
            wind_speed_target: 0.5,
            net_mode: 0,
            ticker: 7,
        };
        let mut n = balloon(100.0, 100.0);
        let _ = style125_step(&mut n, &mut env);
        assert!((n.vx - 0.04).abs() < 1e-6, "the 0.04 accel");
        let mut n = balloon(100.0, 100.0);
        n.vx = -1.0; // against the +1 facing, under the 4 cap
        let _ = style125_step(&mut n, &mut env);
        assert!(
            (n.vx - (-0.86)).abs() < 1e-6,
            "the 0.04 + 0.1 double, vx {}",
            n.vx
        );
    }

    /// `NPC.cs:94090-94164` — the string-extended collision box (686 arm
    /// + trailing Y re-anchor: the top returns to `y`).
    #[test]
    fn w4_d33_s125_the_collision_box() {
        let (x, y, w, h) = balloon_collision_box(100.0, 100.0, 20, 20);
        assert_eq!((y, h), (100.0, 84));
        assert_eq!(w, 32);
        assert_eq!(x, 100.0 + 10.0 - 16.0);
    }

    /// `:44223-44227` — the collideY snap (the oldVy sign).
    #[test]
    fn w4_d33_s125_the_collide_y_snap() {
        let w = air();
        let mut gore = GorePool::new();
        let players = [cand(100000.0, 100000.0)];
        let mut rng = UnifiedRandom::new(125);
        let mut n = balloon(100.0, 100.0);
        n.collide_y = true;
        n.old_vy = 2.0; // falling → snap +1
        let mut env = Style125Env {
            world: &w,
            gore: &mut gore,
            rng: &mut rng,
            players: &players,
            wind_speed_target: 0.0,
            net_mode: 0,
            ticker: 7,
        };
        let _ = style125_step(&mut n, &mut env);
        // The snap set vy 1; the ladder/hover may adjust it, but the
        // far unsighted target runs the ladder: no_ground → +0.05.
        assert!(n.vy > 0.0, "the falling snap");
    }

    /// The stream parity: 60 ticks match a cloned twin bit-for-bit.
    #[test]
    fn w4_d33_s125_the_run_is_twin_stable() {
        let w = air();
        let players = [cand(300.0, 100.0)];
        let mut a = balloon(280.0, 280.0);
        let mut b = a.clone();
        let mut gore_a = GorePool::new();
        let mut gore_b = GorePool::new();
        let mut rng_a = UnifiedRandom::new(686);
        let mut rng_b = UnifiedRandom::new(686);
        for tick in 0..60 {
            let mut env_a = Style125Env {
                world: &w,
                gore: &mut gore_a,
                rng: &mut rng_a,
                players: &players,
                wind_speed_target: 0.3,
                net_mode: 0,
                ticker: 7,
            };
            let _ = style125_step(&mut a, &mut env_a);
            let mut env_b = Style125Env {
                world: &w,
                gore: &mut gore_b,
                rng: &mut rng_b,
                players: &players,
                wind_speed_target: 0.3,
                net_mode: 0,
                ticker: 7,
            };
            let _ = style125_step(&mut b, &mut env_b);
            assert_eq!(rng_a.peek(), rng_b.peek(), "stream @{tick}");
            assert_eq!(a.vx.to_bits(), b.vx.to_bits(), "vx @{tick}");
            assert_eq!(a.vy.to_bits(), b.vy.to_bits(), "vy @{tick}");
        }
    }

    /// `A02-0119` (`NPC.cs:44198`, `NPCAimedTarget.cs:22-24`) — the target
    /// centre is `Position + (Width, Height) / 2f` (float halves). With an
    /// odd 21x67 target the float centre reads `dist` 399.5 (< 400 → hover,
    /// vy -0.035) while the integer `w/2, h/2` spell reads 400.0003
    /// (ladder, vy +0.05).
    #[test]
    fn a02_0119_target_center_uses_float_halves() {
        let w = air();
        let mut gore = GorePool::new();
        let players = [TargetCandidate {
            width: 21,
            height: 67,
            ..cand(99.5, -313.0)
        }];
        let mut rng = UnifiedRandom::new(125);
        let mut n = balloon(100.0, 100.0);
        n.vy = 0.0;
        let mut env = Style125Env {
            world: &w,
            gore: &mut gore,
            rng: &mut rng,
            players: &players,
            wind_speed_target: 0.0,
            net_mode: 0,
            ticker: 7,
        };
        let _ = style125_step(&mut n, &mut env);
        assert!(
            (n.vy - (-0.035)).abs() < 1e-6,
            "float centre -> dist 399.5 < 400 -> hover accel, vy {}",
            n.vy
        );
    }
}
