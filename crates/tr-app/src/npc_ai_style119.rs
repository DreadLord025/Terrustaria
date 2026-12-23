//! The aiStyle-119 family — the Dandelion
//! (`NPC.AI_119_Dandelion`, `NPC.cs:47559-47645`, dispatched at
//! `:41561-41564`). W4-d33, research/25 row 119, CODE-ONLY MODE (no
//! compiler invoked; the witness tests below are written, not run).
//!
//! ## Census
//!
//! The family has exactly ONE vanilla member: the Dandelion 628
//! (`NPCID.Dandelion`, `ID/NPCID.cs:12327`; `SetDefaults` row
//! `NPC.cs:17116-17128`). The census of `this.aiStyle = 119;` returns
//! exactly that one hit (`:17120`) — no projectile-space user. The
//! port's roster has `NpcKind::Dandelion` (`npc.rs`, `npc/data.rs`
//! `aiStyle 119`, render row `render/entities.rs`): the AI and the
//! FindFrame case 628 ([`dandelion_find_frame`] via
//! `Npc::find_frame_inner`) are WIRED.
//!
//! ## The machine
//!
//! The ROOTED wind-turret: it never moves (no velocity write anywhere
//! in the arm). It only fires seeds downwind at a nearby player.
//!
//! The despawn clamp (`:47561-47564`): a non-happy-windy day caps
//! `timeLeft` at 10 (the port's `despawn_timer`).
//!
//! The downwind pick (`:47568-47577`):
//! `NPCUtils.TargetClosestDownwindFromNPC(this, 600)` — the
//! player-only search with the `DownwindFromNPC` filter (active,
//! !dead, `|dy| < 100`, `|dx| < 600`, `sign(dx) == sign(wind)`); the
//! `flag` re-checks the SAME conditions against the picked target's
//! INTEGER hitbox centre (`num = dx`, `num2 = |dx|`).
//!
//! State 1 (`:47578-47633`, the armed turret): `localAI[0] = 0`, then
//! `num2 < 500` sets it 1 (the close-range lock). The client RETURNS.
//! `!flag` disarms to 0. Else the `localAI[0] != 1` RETURNS (the
//! far-but-downwind hold); `localAI[1]++`; past 80 disarms to 0; at
//! exactly 40 fires the seed burst — its C# loop test
//! `i < 1 + Next(3)` re-draws the bound EVERY iteration (N emitted
//! seeds advance the stream N+1 `Next(3)` draws) — each
//! `num3 = sign(num)` (the -1 default when num == 0), the offset
//! `(num3 * Next(-2, 10), 10 + Next(-6, 6))`, the velocity
//! `(2*num3, -2) + offset*0.25` with the `vy > -3` floor, the spawn at
//! `Center + offset + (num3*6, 0)` — type 836 DandelionSeed, damage 7,
//! knockback 1, `ai1 = target`. netUpdate.
//!
//! State 0 (`:47635-47644`, the idle): both localAI zero; the
//! non-client `& flag` (the NON-short-circuit `&`) arms to 1.
//!
//! ## RNG order (by construction)
//!
//! The seed burst: `1 + Next(3)` re-drawn on every loop test (one
//! draw before each body and one final failing test), then per seed
//! Next(-2, 10) and Next(-6, 6). The downwind search and the state
//! flips draw NOTHING.
//!
//! ## FindFrame case 628
//!
//! `NPC.cs:78055-78154`: the `spriteDirection = !(WindForVisuals > 0)
//! ? 1 : -1` write (`:78056`); the bestiary-dummy 6-frame arm
//! (`:78057-78073`); the three LIVE arms — ai[0]==0 the 6-frame sway
//! (the row-6 hold, the `1 + 0.5*|wind|` counter over 8), localAI[0]==0
//! the 4-tick 6↔7..10 cycle, localAI[0]==1 the `Lerp(7, 20, counter/80)`
//! charge strip (the >19 cap, the >16 subtract-9 fold, the 80 wrap).
//! `Main.npcFrameCount[628] = 17` (`Main.cs:2047`/`:2111`).
//! [`dandelion_find_frame`] ports the machine and is wired through
//! `Npc::find_frame_inner`'s `NpcKind::Dandelion` arm.
#![allow(dead_code)] // DANDELION / DANDELION_FRAME_COUNT are asserted by the witness tests

use crate::npc::Npc;
use crate::npc_target::TargetCandidate;
use glam::Vec2;
use tr_core::{UnifiedRandom, World};

/// The type-628 `SetDefaults` row (`NPC.cs:17116-17128`), verbatim.
pub struct DandelionDefaults {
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
    pub knock_back_resist: f32,
    pub value: f32,
}

/// `NPC.cs:17116-17128` — `else if (type == 628)`.
pub const DANDELION: DandelionDefaults = DandelionDefaults {
    width: 22,
    height: 40,
    ai_style: 119,
    damage: 15,
    defense: 0,
    life_max: 50,
    hit_sound: (3, 1),
    death_sound: (4, 1),
    knock_back_resist: 0.0,
    value: 50.0,
};

/// `Main.npcFrameCount[628]` = 17 (`Main.cs:2111`, the 620-629 row of
/// the array declared at `Main.cs:2047`: `21, 1, 1, 1, 11, 12, 6, 6,
/// 17, 6` — index 628 is the 9th entry).
pub const DANDELION_FRAME_COUNT: u32 = 17;

/// The per-tick environment.
pub struct Style119Env<'a> {
    pub world: &'a World,
    pub rng: &'a mut UnifiedRandom,
    /// The `Main.player[]` slots as the downwind search sees them.
    pub players: &'a [TargetCandidate],
    /// `Main.windSpeedCurrent` — the downwind sign gate (also
    /// `WindForVisuals`, `Main.cs:1362`/`:3033`).
    pub wind_speed_current: f32,
    /// `Main.IsItAHappyWindyDay` (`Main.cs:3115`,
    /// `_shouldUseWindyDayMusic`) — the despawn clamp.
    pub happy_windy_day: bool,
    /// `Main.netMode`.
    pub net_mode: i32,
}

/// A `Projectile.NewProjectile` request — the DandelionSeed (836).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DandelionSeed {
    /// `ProjectileID.DandelionSeed` = 836.
    pub projectile_type: i32,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub damage: i32,
    pub knock_back: f32,
    /// The `ai1 = this.target` spawn argument (`:47629`).
    pub ai1: f32,
}

/// The arm's per-tick side effects beyond the NPC state.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Style119Outcome {
    /// The seed volley in C# order (empty on every other tick).
    pub shots: Vec<DandelionSeed>,
}

/// `NPCUtils.TargetClosestDownwindFromNPC`
/// (`Utilities/NPCUtils.cs:298-310`) over the env slice: the player-only
/// `DownwindFromNPC` filter (`:38-47` — active, !dead, `|dy| < 100`,
/// `|dx| < 600`, the wind-sign match), the Distance − aggro pick (the
/// direction-0 no-aggro +1000 penalty), the tank-pet arm (`:244-256` —
/// Distance − 200, both `< best` and `< 200`, plus the 1×1
/// `Collision.CanHit` centre walk), then `ShouldFaceTarget` +
/// `FaceTarget` (NPC/TankPet face unconditionally, `NPC.cs:78569-78571`,
/// `FaceTarget` `:78599-78603`).
/// RNG-free.
fn target_closest_downwind(npc: &mut Npc, env: &Style119Env<'_>) {
    let (w, h) = npc.size();
    let center = Vec2::new(npc.x + w / 2.0, npc.y + h / 2.0);
    let mut best_adj = f32::MAX;
    let mut best_dist = f32::MAX;
    let mut best: i32 = -1;
    // The winning tank projectile's box (`SearchForTarget`'s
    // `TargetType.TankPet`), `None` while the owner's own hitbox leads.
    let mut pet_rect: Option<(i32, i32, i32, i32)> = None;
    for (j, p) in env.players.iter().enumerate() {
        if !p.active || p.dead || p.ghost {
            continue;
        }
        // `NPCUtils.DownwindFromNPC` uses `player.Center`
        // (`Entity.cs:50-55`: `position + (width/2f, height/2f)`, FLOAT
        // halves), not an integer half. The box-centre search below
        // (targetData.Hitbox.Center) is genuinely integer.
        let pcx = p.x + p.width as f32 / 2.0;
        let pcy = p.y + p.height as f32 / 2.0;
        let dx = pcx - center.x;
        let dy = (pcy - center.y).abs();
        let adx = dx.abs();
        // The DownwindFromNPC filter (Utilities/NPCUtils.cs:42-46).
        if !(dy < 100.0
            && adx < 600.0
            && ((dx > 0.0 && env.wind_speed_current > 0.0)
                || (dx < 0.0 && env.wind_speed_current < 0.0)))
        {
            continue;
        }
        let d = ((dx * dx + (pcy - center.y) * (pcy - center.y)) as f64).sqrt() as f32;
        let mut adj = d - p.aggro as f32;
        if p.npc_type_no_aggro && npc.facing == 0 {
            adj += 1000.0;
        }
        if adj < best_adj {
            best = j as i32;
            best_adj = adj;
            best_dist = d;
            pet_rect = None; // the owner's hitbox leads again
        }
        // `:244-256` — the tank-pet arm. `!flag` is the plain
        // `npcTypeNoAggro` read (NOT the `direction != 0` gate of the
        // player arm's +1000 penalty).
        if let Some(pet) = p.tank_pet {
            if !p.npc_type_no_aggro {
                let pet_cx = pet.x + pet.width as f32 / 2.0;
                let pet_cy = pet.y + pet.height as f32 / 2.0;
                let d_pet = (((pet_cx - center.x) * (pet_cx - center.x)
                    + (pet_cy - center.y) * (pet_cy - center.y)) as f64)
                    .sqrt() as f32;
                let adj_pet = d_pet - 200.0;
                if adj_pet < best_adj
                    && adj_pet < 200.0
                    && crate::projectile::can_hit(
                        env.world,
                        center.x,
                        center.y,
                        1.0,
                        1.0,
                        pet_cx,
                        pet_cy,
                        1.0,
                        1.0,
                    )
                {
                    best = j as i32;
                    best_adj = adj_pet;
                    best_dist = d_pet;
                    pet_rect = Some((pet.x as i32, pet.y as i32, pet.width, pet.height));
                }
            }
        }
    }
    if best == -1 {
        return; // FoundTarget false — nothing writes.
    }
    let p = &env.players[best as usize];
    npc.target = best;
    // `NearestTargetHitbox` (`:92-98`): the pet's box on a TankPet pick.
    npc.target_rect = pet_rect.unwrap_or((p.x as i32, p.y as i32, p.width, p.height));
    // ShouldFaceTarget (`NPC.cs:78560-78597`) — the NPC/TankPet arms are
    // an unconditional true; the Player arm is the gate below.
    let face = if pet_rect.is_some() {
        true
    } else if p.dead || (p.npc_type_no_aggro && npc.facing != 0) {
        false
    } else {
        let stealth_band = (p.width + p.height + w as i32 + h as i32) as f32 / 4.0 + 800.0;
        if p.item_animation == 0 && p.aggro < 0 && best_dist > stealth_band {
            if npc.old_target >= 0 {
                npc.old_target >= 255
            } else {
                true
            }
        } else {
            true
        }
    };
    if face {
        // FaceTarget (NPC.cs:78599-78603) — the INTEGER rect centre.
        let r = npc.target_rect;
        let rcx = (r.0 + r.2 / 2) as f32;
        let rcy = (r.1 + r.3 / 2) as f32;
        npc.facing = if rcx < center.x { -1 } else { 1 };
        npc.direction_y = if rcy < center.y { -1 } else { 1 };
    }
}

/// One fixed step of the aiStyle-119 arm (`NPC.cs:47559-47645`), in C#
/// order. The dandelion is ROOTED — the arm never writes velocity; the
/// caller drains [`Style119Outcome`] only.
pub fn style119_step(npc: &mut Npc, env: &mut Style119Env<'_>) -> Style119Outcome {
    let mut out = Style119Outcome::default();
    // `:47561-47564` — the despawn clamp.
    if !env.happy_windy_day && npc.despawn_timer > 10 {
        npc.despawn_timer = 10;
    }
    let (w, h) = npc.size();
    let center = Vec2::new(npc.x + w / 2.0, npc.y + h / 2.0);
    // `:47568-47577` — the downwind pick + the flag re-check.
    target_closest_downwind(npc, env);
    let mut flag = false;
    let mut num = 0.0f32; // dx
    let mut num2 = 0.0f32; // |dx|
    if npc.target >= 0 && (npc.target as usize) < env.players.len() {
        let p = &env.players[npc.target as usize];
        if p.active && !p.dead && !p.ghost {
            // The INTEGER hitbox centre (targetData.Hitbox.Center).
            let rcx = (p.x as i32 + p.width / 2) as f32;
            let rcy = (p.y as i32 + p.height / 2) as f32;
            num = rcx - center.x;
            num2 = num.abs();
            flag = (rcy - center.y).abs() < 100.0
                && num2 < 600.0
                && ((num > 0.0 && env.wind_speed_current > 0.0)
                    || (num < 0.0 && env.wind_speed_current < 0.0));
        }
    }
    if npc.ai[0] == 1.0 {
        // `:47578-47633` — the armed turret.
        npc.local_ai[0] = 0.0;
        if num2 < 500.0 {
            npc.local_ai[0] = 1.0;
        }
        if env.net_mode == 1 {
            return out;
        }
        if !flag {
            npc.ai[0] = 0.0;
            npc.net_update = true;
        } else {
            if npc.local_ai[0] != 1.0 {
                return out;
            }
            npc.local_ai[1] += 1.0;
            if npc.local_ai[1] > 80.0 {
                npc.ai[0] = 0.0;
                npc.net_update = true;
            } else {
                if npc.local_ai[1] != 40.0 {
                    return out;
                }
                // `:47612-47631` — the seed burst. The C# loop test is
                // `i < 1 + Main.rand.Next(3)`, i.e. the bound is a
                // side-effecting expression re-drawn on EVERY iteration
                // (one extra `Next(3)` at the terminating test).
                let mut i: i32 = 0;
                while i < 1 + env.rng.next_max(3) {
                    let mut num3 = -1;
                    if num > 0.0 {
                        num3 = 1;
                    }
                    let offset = Vec2::new(
                        num3 as f32 * env.rng.next_range(-2, 10) as f32,
                        10.0 + env.rng.next_range(-6, 6) as f32,
                    );
                    let mut vel = Vec2::new(2.0 * num3 as f32, -2.0);
                    vel += offset * 0.25;
                    if vel.y > -3.0 {
                        vel.y = -3.0;
                    }
                    let mut spawn = center + offset;
                    spawn.x += num3 as f32 * 6.0;
                    out.shots.push(DandelionSeed {
                        projectile_type: 836,
                        x: spawn.x,
                        y: spawn.y,
                        vx: vel.x,
                        vy: vel.y,
                        damage: 7,
                        knock_back: 1.0,
                        ai1: npc.target as f32,
                    });
                    i += 1;
                }
                npc.net_update = true;
            }
        }
    } else if npc.ai[0] == 0.0 {
        // `:47635-47644` — the idle.
        npc.local_ai[0] = 0.0;
        npc.local_ai[1] = 0.0;
        if (env.net_mode != 1) & flag {
            npc.ai[0] = 1.0;
            npc.net_update = true;
        }
    }
    out
}

/// `NPC.FindFrame` case 628 (`NPC.cs:78055-78154`) — the LIVE machine.
/// `frame_row` is `frame.Y / num`; `wind` is `Main.WindForVisuals`
/// (`Main.cs:3033`); `is_bestiary_dummy` is `IsABestiaryIconDummy`.
/// Returns `(row, frameCounter, spriteDirection)`: C# writes
/// `spriteDirection = !(wind > 0) ? 1 : -1` first (`:78056`) and forces
/// it to 1 in the bestiary-dummy arm (`:78061`).
/// `NPC.frameCounter` is a DOUBLE (`NPC.cs:6499`): the sway increment is
/// computed in f32 (`1f + 0.5f * |wind|`, `:78080`) then added as f64.
pub fn dandelion_find_frame(
    frame_row: u32,
    frame_counter: f64,
    ai0: f32,
    local_ai0: f32,
    wind: f32,
    is_bestiary_dummy: bool,
) -> (u32, f64, i32) {
    let mut row = frame_row;
    let mut counter = frame_counter;
    let mut sprite_dir = if wind > 0.0 { -1 } else { 1 };
    if is_bestiary_dummy {
        // `:78057-78073` — the 6-frame bestiary-dummy arm.
        let mut n = row;
        let num22 = 5.0f64;
        sprite_dir = 1;
        counter += 1.0;
        if counter > num22 {
            counter -= num22;
            n += 1;
            if n > 5 {
                n = 0;
            }
            row = n;
        }
        return (row, counter, sprite_dir);
    }
    if ai0 == 0.0 {
        // `:78074-78107` — the 6-frame sway.
        let rate = 8.0f64; // num24
        if row == 6 {
            counter += (1.0f32 + 0.5 * wind.abs()) as f64;
            if counter > rate {
                counter -= rate;
                row = 0;
            }
            return (row, counter, sprite_dir);
        }
        if row > 5 {
            row = 6;
            counter = 0.0;
            return (row, counter, sprite_dir);
        }
        counter += (1.0f32 + 0.5 * wind.abs()) as f64;
        if counter > rate {
            counter -= rate;
            row += 1;
            if row > 5 {
                row = 0;
            }
        }
    } else if local_ai0 == 0.0 {
        // `:78108-78134` — the 4-tick 6↔7..10 cycle.
        counter += 1.0;
        if counter > 4.0 {
            counter = 0.0;
            if row == 6 {
                row = 7;
            } else if row < 7 {
                row = 6;
            } else {
                row += 1;
                if row > 10 {
                    row = 7;
                }
            }
        }
    } else if local_ai0 == 1.0 {
        // `:78135-78153` — the charge strip.
        // `:78138` — `(int)MathHelper.Lerp(7f, 20f, (float)frameCounter / 80f)`:
        // the cast to f32 happens BEFORE the divide, so the lerp argument
        // is f32 even though the counter accumulates in f64.
        let mut r = (7.0f32 + 13.0f32 * (counter as f32 / 80.0)) as i32;
        if r > 19 {
            r = 19;
        }
        if r > 16 {
            r -= 9;
        }
        row = r as u32;
        counter += 1.0;
        if counter > 80.0 {
            counter = 0.0;
        }
    }
    (row, counter, sprite_dir)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc::NpcKind;

    /// A 628-shaped NPC (the style73 placeholder convention).
    fn dandelion(x: f32, y: f32) -> Npc {
        let d = &DANDELION;
        let mut n = Npc::new(NpcKind::Zombie, x, y, 1, 0.0);
        n.size_override = Some((d.width as f32, d.height as f32));
        n.hp = d.life_max;
        n.max_hp = d.life_max;
        n.facing = 1;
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

    /// `NPC.cs:17116-17128` — the SetDefaults row, field by field.
    #[test]
    fn w4_d33_s119_the_defaults_row() {
        let d = &DANDELION;
        assert_eq!((d.width, d.height), (22, 40));
        assert_eq!(d.ai_style, 119);
        assert_eq!((d.damage, d.defense, d.life_max), (15, 0, 50));
        assert_eq!(d.hit_sound, (3, 1));
        assert_eq!(d.death_sound, (4, 1));
        assert_eq!(d.knock_back_resist, 0.0);
        assert_eq!(d.value, 50.0);
        assert_eq!(DANDELION_FRAME_COUNT, 17);
    }

    /// `:47561-47564` — the non-happy-windy despawn clamp.
    #[test]
    fn w4_d33_s119_the_despawn_clamp() {
        let w = air();
        let mut rng = UnifiedRandom::new(119);
        let mut n = dandelion(100.0, 100.0);
        n.despawn_timer = 750;
        let mut env = Style119Env {
            world: &w,
            rng: &mut rng,
            players: &[],
            wind_speed_current: 0.5,
            happy_windy_day: false,
            net_mode: 0,
        };
        let _ = style119_step(&mut n, &mut env);
        assert_eq!(n.despawn_timer, 10);
        let mut n = dandelion(100.0, 100.0);
        n.despawn_timer = 750;
        env.happy_windy_day = true;
        let _ = style119_step(&mut n, &mut env);
        assert_eq!(n.despawn_timer, 750, "the happy day keeps it");
    }

    /// `:47635-47644` — the idle arms only when the downwind flag
    /// holds (the player downwind, near, level).
    #[test]
    fn w4_d33_s119_the_idle_arms_downwind() {
        let w = air();
        let mut rng = UnifiedRandom::new(119);
        // The player 200 px RIGHT, level — the +wind matches.
        let players = [cand(300.0, 100.0)];
        let mut n = dandelion(100.0, 100.0);
        let mut env = Style119Env {
            world: &w,
            rng: &mut rng,
            players: &players,
            wind_speed_current: 0.5,
            happy_windy_day: true,
            net_mode: 0,
        };
        let _ = style119_step(&mut n, &mut env);
        assert_eq!(n.ai[0], 1.0, "arms downwind");
        assert!(n.net_update);
        // The wind against the player → no arm.
        let mut n = dandelion(100.0, 100.0);
        env.wind_speed_current = -0.5;
        let _ = style119_step(&mut n, &mut env);
        assert_eq!(n.ai[0], 0.0, "no arm against the wind");
    }

    /// `Utilities/NPCUtils.cs:244-256` — the downwind pick lets the owning player's
    /// tank pet win on `distance − 200` beating the player metric and
    /// being `< 200` itself, with a clear 1×1 centre walk; the target
    /// rect then comes from the projectile and the TankPet arm faces
    /// unconditionally (`NPC.cs:78569-78571`).
    #[test]
    fn w4_d33_s119_the_tank_pet_steals_the_downwind_pick() {
        let w = air();
        let mut rng = UnifiedRandom::new(119);
        // The dandelion centre is (1011, 1020); the player centre
        // (1310, 1000) is ~300 away, the pet centre (1105, 1015) ~94.
        let mut p = cand(1300.0, 979.0);
        p.tank_pet = Some(crate::npc_target::TankPet {
            index: 5,
            x: 1100.0,
            y: 1010.0,
            width: 10,
            height: 10,
        });
        let players = [p];
        let mut n = dandelion(1000.0, 1000.0);
        n.ai[0] = 1.0; // the armed turret — the pick runs every tick
        let mut env = Style119Env {
            world: &w,
            rng: &mut rng,
            players: &players,
            wind_speed_current: 0.5,
            happy_windy_day: true,
            net_mode: 0,
        };
        let _ = style119_step(&mut n, &mut env);
        assert_eq!(n.target, 0, "the owner slot stays the target index");
        assert_eq!(n.target_rect, (1100, 1010, 10, 10), "the pet rect wins");
        assert_eq!(n.facing, 1, "the pet centre is east of the NPC");
        assert_eq!(n.direction_y, -1, "the pet centre is above the NPC");
    }

    /// `:47612-47631` — the seed burst at localAI[1]==40: the
    /// 1+Next(3) count, the per-seed Next(-2,10)/Next(-6,6), the 836
    /// type, damage 7, knockback 1, the vy>-3 floor.
    #[test]
    fn w4_d33_s119_the_seed_burst() {
        let w = air();
        let mut rng = UnifiedRandom::new(119);
        let mut oracle = UnifiedRandom::new(119);
        let players = [cand(300.0, 100.0)]; // downwind, within 500
        let mut n = dandelion(100.0, 100.0);
        n.ai[0] = 1.0;
        n.local_ai[1] = 39.0; // ++ → 40, the fire tick
        let mut env = Style119Env {
            world: &w,
            rng: &mut rng,
            players: &players,
            wind_speed_current: 0.5,
            happy_windy_day: true,
            net_mode: 0,
        };
        let out = style119_step(&mut n, &mut env);
        // C# `for (int i = 0; i < 1 + Main.rand.Next(3); i++)`: the bound
        // is a side-effecting expression re-drawn on EVERY iteration
        // (including the terminating test), so mirror the `while` form.
        let mut fired = 0usize;
        while fired < 1 + oracle.next_max(3) as usize {
            oracle.next_range(-2, 10);
            oracle.next_range(-6, 6);
            fired += 1;
        }
        assert_eq!(env.rng.peek(), oracle.peek(), "the burst draw order");
        assert_eq!(out.shots.len(), fired);
        for s in &out.shots {
            assert_eq!(s.projectile_type, 836);
            assert_eq!(s.damage, 7);
            assert_eq!(s.knock_back, 1.0);
            assert!(s.vy <= -3.0, "the vy floor");
            assert!(s.vx > 0.0, "the downwind +X aim");
        }
        assert!(n.net_update);
        // The client never fires.
        let mut n = dandelion(100.0, 100.0);
        n.ai[0] = 1.0;
        n.local_ai[1] = 39.0;
        env.net_mode = 1;
        let out = style119_step(&mut n, &mut env);
        assert!(out.shots.is_empty());
    }

    /// `:47596-47605` — the far-but-downwind hold (localAI[0]!=1)
    /// returns without firing; past 80 disarms.
    #[test]
    fn w4_d33_s119_the_hold_and_disarm() {
        let w = air();
        let mut rng = UnifiedRandom::new(119);
        // The player 550 px right — downwind (<600) but NOT <500.
        let players = [cand(650.0, 100.0)];
        let mut n = dandelion(100.0, 100.0);
        n.ai[0] = 1.0;
        n.local_ai[1] = 39.0;
        let mut env = Style119Env {
            world: &w,
            rng: &mut rng,
            players: &players,
            wind_speed_current: 0.5,
            happy_windy_day: true,
            net_mode: 0,
        };
        let out = style119_step(&mut n, &mut env);
        assert!(out.shots.is_empty(), "the far hold");
        assert_eq!(n.local_ai[0], 0.0);
        assert_eq!(n.ai[0], 1.0, "still armed");
        // Past 80 → disarm.
        let mut n = dandelion(100.0, 100.0);
        n.ai[0] = 1.0;
        n.local_ai[1] = 80.0;
        let players = [cand(300.0, 100.0)];
        let mut env = Style119Env {
            world: &w,
            rng: &mut rng,
            players: &players,
            wind_speed_current: 0.5,
            happy_windy_day: true,
            net_mode: 0,
        };
        let _ = style119_step(&mut n, &mut env);
        assert_eq!(n.ai[0], 0.0, "the 80-tick disarm");
    }

    /// `NPC.cs:78055-78154` — the sway, the cycle, the charge strip,
    /// the bestiary-dummy arm and the wind-based spriteDirection.
    #[test]
    fn w4_d33_s119_the_find_frame_arms() {
        // The sway: row 0, wind 0 → counter +1; at >8 advances.
        assert_eq!(dandelion_find_frame(0, 0.0, 0.0, 0.0, 0.0, false), (0, 1.0, 1));
        assert_eq!(dandelion_find_frame(0, 8.0, 0.0, 0.0, 0.0, false), (1, 1.0, 1));
        // The row-6 hold resets to 0.
        assert_eq!(dandelion_find_frame(6, 8.0, 0.0, 0.0, 0.0, false), (0, 1.0, 1));
        // The cycle: row 6 → 7 at the 4-tick.
        assert_eq!(dandelion_find_frame(6, 4.0, 1.0, 0.0, 0.0, false), (7, 0.0, 1));
        // The charge strip: counter 0 → Lerp(7,20,0)=7.
        assert_eq!(dandelion_find_frame(0, 0.0, 1.0, 1.0, 0.0, false).0, 7);
        // counter 80 → Lerp=20 → cap 19 → >16 subtract 9 → 10.
        assert_eq!(dandelion_find_frame(0, 80.0, 1.0, 1.0, 0.0, false).0, 10);
        // `:78056`: spriteDirection = !(WindForVisuals > 0) ? 1 : -1.
        assert_eq!(dandelion_find_frame(0, 0.0, 0.0, 0.0, 0.5, false).2, -1);
        assert_eq!(dandelion_find_frame(0, 0.0, 0.0, 0.0, -0.5, false).2, 1);
        // `:78057-78073`: the bestiary-dummy 6-frame arm wraps past 5
        // and forces spriteDirection = 1.
        assert_eq!(dandelion_find_frame(5, 5.0, 0.0, 0.0, 0.5, true), (0, 1.0, 1));
        assert_eq!(dandelion_find_frame(0, 0.0, 0.0, 0.0, 0.5, true), (0, 1.0, 1));
    }

    /// The FindFrame dispatch: `Npc::find_frame` runs the case-628
    /// machine for the kind (the wind-based `spriteDirection` + the
    /// sway counter), `NPC.cs:78055-78107`.
    #[test]
    fn w4_d33_s119_the_find_frame_dispatch() {
        let mut n = Npc::new(NpcKind::Dandelion, 100.0, 100.0, 1, 0.0);
        n.wind_speed_current = 0.5;
        n.frame = 0;
        n.frame_counter = 0.0;
        n.frame_counter_f64 = 0.0;
        n.find_frame();
        assert_eq!((n.frame, n.frame_counter, n.sprite_dir), (0, 1.25, -1));
        n.wind_speed_current = -0.5;
        n.find_frame();
        assert_eq!(n.sprite_dir, 1, "wind < 0 flips the sprite");
        assert_eq!(n.frame_counter, 2.5, "the sway adds 1 + 0.5*|wind|");
    }

    /// The stream parity: 300 ticks match a cloned twin bit-for-bit.
    #[test]
    fn w4_d33_s119_the_run_is_twin_stable() {
        let w = air();
        let players = [cand(300.0, 100.0)];
        let mut a = dandelion(100.0, 100.0);
        let mut b = a.clone();
        let mut rng_a = UnifiedRandom::new(628);
        let mut rng_b = UnifiedRandom::new(628);
        for tick in 0..300 {
            let mut env_a = Style119Env {
                world: &w,
                rng: &mut rng_a,
                players: &players,
                wind_speed_current: 0.5,
                happy_windy_day: true,
                net_mode: 0,
            };
            let _ = style119_step(&mut a, &mut env_a);
            let mut env_b = Style119Env {
                world: &w,
                rng: &mut rng_b,
                players: &players,
                wind_speed_current: 0.5,
                happy_windy_day: true,
                net_mode: 0,
            };
            let _ = style119_step(&mut b, &mut env_b);
            assert_eq!(rng_a.peek(), rng_b.peek(), "stream @{tick}");
            assert_eq!(a.ai[0].to_bits(), b.ai[0].to_bits(), "state @{tick}");
            assert_eq!(
                a.local_ai[1].to_bits(),
                b.local_ai[1].to_bits(),
                "timer @{tick}"
            );
        }
    }
}
