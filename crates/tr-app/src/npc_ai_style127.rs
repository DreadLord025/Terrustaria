//! The aiStyle-127 family — the Pals (the Palworld crossover critters)
//! (`NPC.AI_127_Pal`, `NPC.cs:43412-43512`, dispatched at
//! `:41593-41595`). W4-d33, research/25 row 127, CODE-ONLY MODE (no
//! compiler invoked; the witness tests below are written, not run).
//!
//! ## Census
//!
//! The family has TWO vanilla members: the PalworldCattivaDistressed
//! 695 / PalworldFoxsparksDistressed 696 (`ID/NPCID.cs:12461-12463`;
//! `SetDefaults` rows `NPC.cs:17796-17823`). The census of
//! `this.aiStyle = 127;` returns exactly those two hits (`:17801`,
//! `:17815`) — no projectile-space user. The port's roster carries both
//! kinds (`NpcKind::PalworldCattivaDistressed` /
//! `NpcKind::PalworldFoxsparksDistressed`): the aiStyle axis dispatches
//! here (`npc.rs`'s `127 => axis_style127`) and the pooled
//! `world_sim/npcs.rs` `style == 127` arm is the live two-captor path.
//!
//! ## The machine
//!
//! The distressed pal: it spawns two GoblinArcher (111) captors on a
//! ritual floor, waits for them to die, then cheers when the player
//! approaches and drops a reward.
//!
//! The head (`:43414-43415`): TargetClosest; `spriteDirection =
//! -direction`.
//!
//! The non-client spawn (`:43418-43464`): the `localAI[0] == 0` latch
//! — `CultistRitual.CheckFloor2(Center)` finds the two captor spots;
//! failure → `life = 0`, HitEffect, `active = false`, RETURN. Success
//! → two `NewNPC(111)` at `spot.X*16+8, spot.Y*16-48`, the
//! `ai[1+i] = slot+1` back-references, the captors' `ai[3] =
//! -(whoAmI+1)` owner payload + netUpdate. The `ai[0] == 0` wait: both
//! captor slots unpacked ([`pal_try_unpack`]) — both gone → state 1;
//! else `timeLeft = activeTime` (750). The `ai[0] == 1 && Distance <
//! 100` cheer → state 2 (ai[1]/ai[2] zero).
//!
//! The pain cry (`:43466-43477`): state 0 with `soundDelay == 0` -
//! `soundDelay = Next(600, 1800)`, the per-type pain trackable.
//!
//! The cheer (`:43478-43502`): state 2 — the `soundDelay != -2` latch
//! plays the joy trackable; `++ai[1] >= 120` → the non-client
//! GiveRewerd (the item drop), `life = 0`, `active = false`, RETURN.
//!
//! The tail (`:43503-43511`): the 696 light `(0.5, 0.3, 0.1)`;
//! `vx *= 0.93`; the DOUBLE-compare `(-0.1, 0.1)` zero-snap.
//!
//! [`pal_give_reward`] (`AI_127_Pal_GiveRewerd`, `:43514-43522`): the
//! `Item.NewItem(Center, 5663/5664, 1, -1)` — the outcome seam (the
//! wiring's item-drop pass). [`pal_summon_attacker`]
//! (`AI_127_Pal_SummonAttacker`, `:43524-43527`) is the C#'s `return 0`
//! stub — documented, never called by the arm.
//!
//! ## RNG order (by construction)
//!
//! The pain cry: Next(600, 1800). The spawn, the unpack, the cheer and
//! the damps draw NOTHING; TargetClosest is RNG-free; CheckFloor2 is a
//! pure tile scan.
//!
//! ## FindFrame cases 695/696
//!
//! `NPC.cs:67578-67637`: 695 is a pure ai[0] → row map (1 → 2, 2 → 1,
//! else 0; frameCount 3). 696 is a raw-`frame.Y` band machine (the
//! ai[0]==1 0..8 cycle at 4 ticks, the ai[0]==2 45..53 cycle at 4, the
//! else 9..17 cycle at 10; frameCount 1 — the sheet is a single tall
//! strip, the bands are pixel offsets). [`pal_find_frame`] ports both
//! (the style73 convention, the raw-Y form for 696).
#![allow(dead_code)] // `pal_find_frame` is dispatched from `npc.rs::find_frame_inner`; the const tables stay test-only

use crate::npc::Npc;
use crate::npc_target::{NO_TARGET, TargetCandidate, target_closest};
use glam::Vec2;
use tr_core::tiledata::{SET_PLATFORMS, TILE_SOLID, TILE_SOLID_TOP};
use tr_core::{UnifiedRandom, World};

/// The shared type-695/696 `SetDefaults` rows
/// (`NPC.cs:17796-17823`), verbatim — only the sound names differ.
pub struct PalDefaults {
    pub width: i32,
    pub height: i32,
    pub ai_style: i32,
    pub damage: i32,
    pub defense: i32,
    pub life_max: i32,
    pub knock_back_resist: f32,
    pub rarity: i32,
    pub friendly: bool,
}

/// `NPC.cs:17796-17823` — the two rows (the stats are identical; both
/// rows set `defense = 0`, `:17803`/`:17817`).
pub const PAL: PalDefaults = PalDefaults {
    width: 18,
    height: 18,
    ai_style: 127,
    damage: 0,
    defense: 0,
    life_max: 250,
    knock_back_resist: 0.5,
    rarity: 1,
    friendly: true,
};

/// The per-type trackable sound names (`ID/SoundID.cs:1076-1090`).
pub const PAL_SOUNDS: [(&str, &str); 2] = [
    ("pal_cattiva_pain", "pal_cattiva_joy"),   // 695
    ("pal_foxparks_pain", "pal_foxparks_joy"), // 696
];

/// The per-type reward item (`:43516-43520`): 695 → 5663, 696 → 5664.
pub const PAL_REWARDS: [i32; 2] = [5663, 5664];

/// `Main.npcFrameCount[695]` = 3, `[696]` = 1 (`Main.cs:67153`).
pub const PAL_FRAME_COUNTS: [u32; 2] = [3, 1];

/// `NPC.activeTime` (`NPC.cs:6195`) — the wait-state timeLeft reset.
pub const ACTIVE_TIME: i32 = 750;

/// The per-tick environment.
pub struct Style127Env<'a> {
    pub world: &'a World,
    pub rng: &'a mut UnifiedRandom,
    /// The `Main.player[]` slots as `TargetClosest` sees them.
    pub players: &'a [TargetCandidate],
    /// `Main.netMode`.
    pub net_mode: i32,
    /// The live captor uids (the [`pal_try_unpack`] view): a captor
    /// back-reference `(int)ai[1+i] - 1` is active iff that stable `uid`
    /// is in the set. `None` = unresolved view (the solo axis wiring has
    /// no pool; the wait then treats both captors as alive).
    ///
    /// The index is the spawned NPC's STABLE `uid`, not a pool `Vec`
    /// position: the C# stores the fixed `Main.npc` slot — `newNPC + 1`
    /// (`NPC.cs:43433-43434`), resolved by `(int)aiValue - 1` against the
    /// same immutable array (`:43529-43542`) — while the port's pool is a
    /// compacting `Vec` (`world_sim/npcs.rs` retains dead NPCs at its
    /// tail), so a raw position would go stale as soon as any other NPC
    /// dies. The caller writes `ai[1+i] = uid + 1` and passes the set of
    /// live uids. A02-0136 / `NPC.cs:43529-43542`: the old
    /// `Vec<Option<bool>>` of `max(uid) + 2` entries was reallocated per
    /// tick per Pal while uids grow monotonically; the set is sized to the
    /// live roster.
    pub captors: Option<&'a std::collections::HashSet<u32>>,
    /// `Main.EverLastingTicker` for the selection's `targetSetFrame`.
    pub ticker: u64,
}

/// A `NPC.NewNPC` request - the captor spawn (`:43433`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PalCaptorSpawn {
    /// The vanilla type — always 111 (the GoblinArcher).
    pub npc_type: i32,
    /// `spot.X * 16 + 8`.
    pub x: i32,
    /// `spot.Y * 16 - 48`.
    pub y: i32,
    /// The captor's `ai[3] = -(whoAmI + 1)` owner payload.
    pub ai3: f32,
}

/// The arm's per-tick side effects beyond the NPC state.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Style127Outcome {
    /// The two captor spawn requests in C# order (the first tick).
    pub spawns: Vec<PalCaptorSpawn>,
    /// The death flag (`:43424-43427` the floor failure / `:43498-43500`
    /// the cheer expiry): `life = 0` + `active = false`. The caller
    /// owes the pool removal (the HitEffect on the floor failure only).
    pub died: bool,
    /// The floor-failure `HitEffect()` (`:43425`). The 695/696 arm is
    /// `NPC.cs:89192-89222`: 25 × `Dust.NewDust(pos, w, h, 31, 0, 0, 100,
    /// default, 2)` with `velocity *= 1.4`, `noLight`/`noGravity`, then
    /// FOUR `Gore.NewGore(center-24, default, Main.rand.Next(61, 64))`
    /// calls with a `scale = 1` and a ∓X/±Y velocity kick after each;
    /// `NewGore` itself draws its two kicks (`Gore.cs:1401-1402`,
    /// `Next(10, 31)` then `Next(-20, 21)`; `ChildSafety` is off), so the
    /// arm owes 4 × 3 = 12 draws in that order.
    ///
    /// TRUE only for the floor-failure termination (`:43425`). The
    /// cheer-expiry termination (`:43498-43500`) never calls `HitEffect`
    /// in the C#, so it leaves this `false`; both callers set
    /// `Npc::suppress_death_hit_effect` for a `died && !hit_effect`
    /// outcome, and `world_sim/npcs.rs`'s death pre-pass skips `HitEffect`
    /// (`death_hit_effect_head`/`death_hit_effect_dispatch`, hence
    /// `npc_hit_effect_d::town_pet_smoke_death`'s 25 dust + 4 gores + RNG)
    /// when that flag is set. The floor failure still pays the burst.
    pub hit_effect: bool,
    /// The `SoundEngine.PlaySound` trackable cues — `(name, x, y)`.
    pub sounds: Vec<(&'static str, f32, f32)>,
    /// The GiveRewerd item drop (`:43521`) — `(item_type, x, y)`; the
    /// wiring's `Item.NewItem(Center, type, 1, -1)` pass.
    pub reward: Option<(i32, f32, f32)>,
    /// The 696 `Lighting.AddLight(Center, 0.5, 0.3, 0.1)` (`:43505`).
    pub light: Option<(f32, f32, [f32; 3])>,
}

/// XNA `Vector2.Distance` — the f32 sum widened to f64 for the root.
fn distance(a: Vec2, b: Vec2) -> f32 {
    let d = a - b;
    ((d.x * d.x + d.y * d.y) as f64).sqrt() as f32
}

/// The target slot's candidate — the style16 `target_of` fallback.
/// `Main.player[target]` (`NPC.cs:43456`) indexes the fixed 256-slot C#
/// array, so the read can never miss; the port's slice may be shorter (or
/// empty in a test / front-end tick). An unset or out-of-range slot reads
/// the inactive `npc_target::NO_TARGET` dummy (the fixed-array inactive
/// slot at (0,0)) instead of panicking or aliasing a live player.
fn target_of<'a>(npc: &Npc, players: &'a [TargetCandidate]) -> &'a TargetCandidate {
    if npc.target >= 0 {
        if let Some(p) = players.get(npc.target as usize) {
            return p;
        }
    }
    &NO_TARGET
}

/// `WorldGen.SolidTile(int, int)` (`WorldGen.cs:70872-70893`): the
/// strict test; null = solid, out-of-bounds = false (the catch).
fn solid_tile_ij(world: &World, x: i32, y: i32) -> bool {
    if x < 0 || x >= world.width || y < 0 || y >= world.height {
        return false;
    }
    let Some(t) = world.tile(x, y) else {
        return true;
    };
    t.active()
        && !t.inactive()
        && TILE_SOLID.has(t.kind)
        && !TILE_SOLID_TOP.has(t.kind)
        && !t.half_brick()
        && t.slope() == 0
}

/// `Collision.SolidTiles(startX, endX, startY, endY)`
/// (`Collision.cs:3468-3501`): out of bounds = solid; a null tile
/// returns false for the whole call; active && !inactive && solid &&
/// !solidTop counts.
fn solid_tiles(world: &World, x0: i32, x1: i32, y0: i32, y1: i32) -> bool {
    if x0 < 0 || x1 >= world.width || y0 < 0 || y1 >= world.height - 40 {
        return true;
    }
    for i in x0..=x1 {
        for j in y0..=y1 {
            match world.tile(i, j) {
                None => return false,
                Some(t) => {
                    if t.active()
                        && !t.inactive()
                        && TILE_SOLID.has(t.kind)
                        && !TILE_SOLID_TOP.has(t.kind)
                    {
                        return true;
                    }
                }
            }
        }
    }
    false
}

/// `CultistRitual.CheckFloor2` (`GameContent/Events/CultistRitual.cs:133-162`): the two
/// captor spots at `Centre tile ± 6` columns (i = -3, +3 step 2, the
/// -1/+1 skip), each dropping j = -5..12 to the first
/// solid-or-platform cell with the headroom test. Returns the two
/// spots only when BOTH found. Draw-free.
fn check_floor2(world: &World, center: Vec2) -> Option<[(i32, i32); 2]> {
    let px = center.x as i32 >> 4;
    let py = center.y as i32 >> 4;
    let mut spots: [(i32, i32); 2] = [(0, 0); 2];
    let mut found = 0;
    let mut i = -3;
    while i <= 3 {
        if i == -1 || i == 1 {
            i += 2;
            continue;
        }
        for j in -5..12 {
            let x = px + i * 2;
            let y = py + j;
            let platform = world.tile(x, y).is_some_and(|t| SET_PLATFORMS.has(t.kind));
            let floor = solid_tile_ij(world, x, y) || platform;
            if floor {
                // The headroom: !SolidTiles(x-1..x+1, y-3..y-1) OR the
                // three-column carve.
                let full = solid_tiles(world, x - 1, x + 1, y - 3, y - 1);
                let carve = !solid_tiles(world, x, x, y - 3, y - 1)
                    && !solid_tiles(world, x + 1, x + 1, y - 3, y - 2)
                    && !solid_tiles(world, x - 1, x - 1, y - 3, y - 2);
                if !full || carve {
                    spots[found] = (x, y);
                    found += 1;
                    break;
                }
            }
        }
        i += 2;
    }
    if found != 2 {
        None
    } else {
        Some(spots)
    }
}

/// `AI_127_Pal_TryUnpackNPC` (`NPC.cs:43529-43542`): the `(int)ai-1`
/// slot must be in range AND active. The env's `captors` set carries the
/// live uids (the wiring resolves the index by stable uid, A02-0136).
fn pal_try_unpack(ai_value: f32, captors: Option<&std::collections::HashSet<u32>>) -> bool {
    let slot = ai_value as i32 - 1;
    if slot < 0 {
        return false;
    }
    matches!(captors, Some(alive) if alive.contains(&(slot as u32)))
}

/// One fixed step of the aiStyle-127 arm (`NPC.cs:43412-43512`), in C#
/// order. `npc_type` is the vanilla id (695/696) until the roster
/// kinds land. The caller owns the movement integration and drains
/// [`Style127Outcome`].
pub fn style127_step(npc: &mut Npc, npc_type: i32, env: &mut Style127Env<'_>) -> Style127Outcome {
    let mut out = Style127Outcome::default();
    let (w, h) = npc.size();
    let center = Vec2::new(npc.x + w / 2.0, npc.y + h / 2.0);
    let idx = if npc_type == 696 { 1 } else { 0 };
    // `:43414-43415` - the head.
    if !env.players.is_empty() {
        target_closest(npc, env.world, env.players, true, 127, env.ticker);
    }
    npc.sprite_dir = -npc.facing;
    // `:43418-43464` - the non-client spawn + wait.
    let mut just_spawned = false;
    if env.net_mode != 1 {
        if npc.local_ai[0] == 0.0 {
            npc.local_ai[0] = 1.0;
            match check_floor2(env.world, center) {
                None => {
                    // `:43424-43427` — `life = 0; HitEffect(); active =
                    // false; return;`. The `moon_despawn_kill` bypass makes
                    // the death pass skip checkDead/NPCLoot (loot, coins,
                    // bestiary, banner, death cue) like `active = false`;
                    // only `spawn_no_cycle` still latches (the caller's
                    // unconditional write, the recorded residual).
                    npc.moon_despawn_kill = true;
                    npc.hp = 0;
                    out.hit_effect = true;
                    out.died = true;
                    return out;
                }
                Some(spots) => {
                    // `:43433` - the two `NPC.NewNPC(111)` requests, in
                    // C# order. `ai[1+i] = slot+1` (`:43434`) needs the
                    // slot `NewNPC` returns, which only the caller's
                    // spawn pass can resolve; [`Style127Outcome::spawns`]
                    // carries them in order and the sim writes
                    // `ai[1 + i]` back after appending
                    // (`world_sim/npcs.rs`'s `backref_slot` pass).
                    for &(sx, sy) in &spots {
                        out.spawns.push(PalCaptorSpawn {
                            npc_type: 111,
                            x: sx * 16 + 8,
                            y: sy * 16 - 48,
                            // Audit 4 c10596 — the owner is the pal's STABLE
                            // uid (`Main.npc[whoAmI]`, `NPC.cs:43435`), not the
                            // compacting pool slot (`npc.slot` is reassigned
                            // every tick); the pooled sim resolves it back from
                            // this payload (`update_archer`'s captor hold).
                            ai3: -((npc.uid as i32) + 1) as f32,
                        });
                    }
                    npc.net_update = true;
                    just_spawned = true;
                }
            }
        }
        if npc.ai[0] == 0.0 {
            // `:42956-42968` — the captor wait. On the spawn tick the two
            // captors were just created, so they are alive: C#'s
            // `NewNPC` is synchronous and has already written `ai[1+i]`
            // (`:42949-42956`), which makes the pair read non-null and
            // takes the `timeLeft = activeTime` branch. The port defers
            // the spawn to the caller's pass (above), so `ai[1]/ai[2]`
            // are still 0/0 here and the raw check would collapse the
            // state 0 -> 1 on the very first tick.
            let (c1, c2) = if just_spawned || env.captors.is_none() {
                // Audit 4 c10597: the solo `npc.rs::axis_style127` wiring has
                // no pool and passes `captors: None` — an unresolved view must
                // not read as "both captors dead" (C# holds `timeLeft =
                // activeTime` while either slot is active, `:43450-43452`).
                (true, true)
            } else {
                (
                    pal_try_unpack(npc.ai[1], env.captors),
                    pal_try_unpack(npc.ai[2], env.captors),
                )
            };
            if !c1 && !c2 {
                npc.ai[0] = 1.0;
                npc.net_update = true;
            } else {
                npc.despawn_timer = ACTIVE_TIME; // timeLeft = activeTime
            }
        }
        // Audit 4 c10598 — the head guard (`!env.players.is_empty()`): an
        // empty player slice must not index `players[0]` in `target_of`.
        if npc.ai[0] == 1.0 && !env.players.is_empty() {
            let p = target_of(npc, env.players);
            let pc = Vec2::new(p.x + p.width as f32 / 2.0, p.y + p.height as f32 / 2.0);
            if distance(center, pc) < 100.0 {
                npc.ai[0] = 2.0;
                npc.ai[1] = 0.0;
                npc.ai[2] = 0.0;
                npc.net_update = true;
            }
        }
    }
    // `:42978-42989` — the pain cry.
    if npc.ai[0] == 0.0 && npc.sound_delay == 0 {
        npc.sound_delay = env.rng.next_range(600, 1800);
        out.sounds.push((PAL_SOUNDS[idx].0, center.x, center.y));
    }
    // `:42990-43014` — the cheer.
    if npc.ai[0] == 2.0 {
        if npc.sound_delay != -2 {
            npc.sound_delay = -2;
            out.sounds.push((PAL_SOUNDS[idx].1, center.x, center.y));
        }
        npc.ai[1] += 1.0; // `++this.ai[1]`
        if npc.ai[1] >= 120.0 {
            if env.net_mode != 1 {
                // GiveRewerd — the item drop.
                out.reward = Some((PAL_REWARDS[idx], center.x, center.y));
            }
            // `NPC.cs:43498-43500` — `life = 0; active = false; return;`:
            // NO `HitEffect()` on this arm (only the floor failure `:43425`
            // calls it), so `out.hit_effect` stays false (audit 4
            // c10600-c10605): the callers stamp `suppress_death_hit_effect`
            // and the death pass skips the 695/696 smoke-death burst.
            npc.moon_despawn_kill = true; // `active = false` (`:43498-43500`)
            npc.hp = 0;
            out.died = true;
            return out;
        }
    }
    // `:43503-43506` - the 696 light.
    if npc_type == 696 {
        out.light = Some((center.x, center.y, [0.5, 0.3, 0.1]));
    }
    // `:43507-43511` - the X damp + the double-compare zero-snap.
    npc.vx *= 0.93;
    if (npc.vx as f64) > -0.1 && (npc.vx as f64) < 0.1 {
        npc.vx = 0.0;
    }
    out
}

/// `NPC.FindFrame` cases 695/696 (`NPC.cs:67578-67637`). 695 is the
/// pure ai[0] → row map (returns the row, the counter untouched). 696
/// is the raw-`frame.Y` band machine — `frame_y` is the RAW pixel
/// offset (the single-strip sheet), the counter advances per the
/// band's rate. Returns `(frame_y, counter)` for 696 and `(row, frame_counter)`
/// for 695: C#'s `num` is the FRAME height (`Height() / npcFrameCount`,
/// H/3 for these sheets), and the caller treats 695's value as a row
/// index (`npc_rows`, 3-row table), not a sheet-scaled pixel offset.
pub fn pal_find_frame(npc_type: i32, frame_y: i32, frame_counter: f32, ai0: f32) -> (i32, f32) {
    if npc_type == 695 {
        // `:67578-67591` - the pure row map.
        let row = if ai0 == 1.0 {
            2
        } else if ai0 == 2.0 {
            1
        } else {
            0
        };
        return (row, frame_counter);
    }
    // 696 — the raw-Y band machine.
    let mut y = frame_y;
    let mut counter = frame_counter;
    if ai0 == 1.0 {
        // `:67593-67607` - the 0..8 cycle at 4 ticks.
        if !(0..8).contains(&y) {
            y = 0;
        }
        counter += 1.0;
        if counter >= 4.0 {
            counter = 0.0;
            y += 1;
            if y >= 8 {
                y = 0;
            }
        }
    } else if ai0 == 2.0 {
        // `:67609-67623` - the 45..53 cycle at 4 ticks.
        if !(45..53).contains(&y) {
            y = 45;
        }
        counter += 1.0;
        if counter >= 4.0 {
            counter = 0.0;
            y += 1;
            if y >= 53 {
                y = 45;
            }
        }
    } else {
        // `:67625-67636` - the 9..17 cycle at 10 ticks.
        if !(9..17).contains(&y) {
            y = 9;
        }
        counter += 1.0;
        if counter >= 10.0 {
            counter = 0.0;
            y += 1;
            if y >= 17 {
                y = 9;
            }
        }
    }
    (y, counter)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc::NpcKind;
    use std::collections::HashSet;
    use tr_core::tile::{Tile, FLAG_ACTIVE};

    /// A 695-shaped NPC (the style73 placeholder convention).
    fn pal(x: f32, y: f32) -> Npc {
        let d = &PAL;
        let mut n = Npc::new(NpcKind::Zombie, x, y, 1, 0.0);
        n.size_override = Some((d.width as f32, d.height as f32));
        n.hp = d.life_max;
        n.max_hp = d.life_max;
        n.facing = 1;
        n.target = 0;
        n.slot = 3;
        n.local_ai[0] = 1.0; // skip the spawn by default
        n.ai[0] = 1.0; // the wait-done state by default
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

    /// `NPC.cs:17796-17823` — the shared row, field by field.
    #[test]
    fn w4_d33_s127_the_defaults_row() {
        let d = &PAL;
        assert_eq!((d.width, d.height), (18, 18));
        assert_eq!(d.ai_style, 127);
        assert_eq!((d.damage, d.defense, d.life_max), (0, 0, 250));
        assert_eq!(d.knock_back_resist, 0.5);
        assert_eq!(d.rarity, 1);
        assert!(d.friendly);
        assert_eq!(PAL_REWARDS, [5663, 5664]);
        assert_eq!(PAL_FRAME_COUNTS, [3, 1]);
        assert_eq!(ACTIVE_TIME, 750);
    }

    /// `:43414-43415` - the head: spriteDirection = -direction.
    #[test]
    fn w4_d33_s127_the_head_facing() {
        let w = air();
        let players = [cand(300.0, 100.0)];
        let mut rng = UnifiedRandom::new(127);
        let mut n = pal(100.0, 100.0);
        let mut env = Style127Env {
            world: &w,
            rng: &mut rng,
            players: &players,
            net_mode: 0,
            captors: None,
            ticker: 7,
        };
        let _ = style127_step(&mut n, 695, &mut env);
        assert_eq!(n.sprite_dir, -n.facing);
    }

    /// `:43440-43453` - the wait: both captors gone → state 1; else
    /// timeLeft = 750.
    #[test]
    fn w4_d33_s127_the_captor_wait() {
        let w = air();
        let players = [cand(100000.0, 100000.0)];
        let mut rng = UnifiedRandom::new(127);
        let mut n = pal(100.0, 100.0);
        n.ai[0] = 0.0;
        n.ai[1] = 1.0; // slot 0
        n.ai[2] = 2.0; // slot 1
        // Both captors active → the wait holds.
        let captors: HashSet<u32> = [0u32, 1].into_iter().collect();
        let mut env = Style127Env {
            world: &w,
            rng: &mut rng,
            players: &players,
            net_mode: 0,
            captors: Some(&captors),
            ticker: 7,
        };
        let _ = style127_step(&mut n, 695, &mut env);
        assert_eq!(n.ai[0], 0.0);
        assert_eq!(n.despawn_timer, 750);
        // Both gone (a resolved, EMPTY live set) → state 1.
        let captors: HashSet<u32> = HashSet::new();
        let mut n = pal(100.0, 100.0);
        n.ai[0] = 0.0;
        n.ai[1] = 1.0;
        n.ai[2] = 2.0;
        let mut env = Style127Env {
            world: &w,
            rng: &mut rng,
            players: &players,
            net_mode: 0,
            captors: Some(&captors),
            ticker: 7,
        };
        let _ = style127_step(&mut n, 695, &mut env);
        assert_eq!(n.ai[0], 1.0);
        assert!(n.net_update);
    }

    /// `:43454-43463` - the near-player cheer → state 2.
    #[test]
    fn w4_d33_s127_the_near_cheer() {
        let w = air();
        let players = [cand(150.0, 100.0)]; // ~50 px
        let mut rng = UnifiedRandom::new(127);
        let mut n = pal(100.0, 100.0);
        n.ai[0] = 1.0;
        let mut env = Style127Env {
            world: &w,
            rng: &mut rng,
            players: &players,
            net_mode: 0,
            captors: None,
            ticker: 7,
        };
        let _ = style127_step(&mut n, 695, &mut env);
        assert_eq!(n.ai[0], 2.0);
        // The cheer block runs in the same tick (`:43478`, right after the
        // `:43454` latch) and its `++ai[1]` leaves 1.
        assert_eq!(n.ai[1], 1.0);
        assert_eq!(n.ai[2], 0.0);
    }

    /// `:43466-43477` - the pain cry: Next(600,1800) + the per-type
    /// trackable.
    #[test]
    fn w4_d33_s127_the_pain_cry() {
        let w = air();
        let players = [cand(100000.0, 100000.0)];
        let mut rng = UnifiedRandom::new(127);
        let mut oracle = UnifiedRandom::new(127);
        // `:43440` - the wait must hold state 0 so the `:43466` pain block
        // runs: keep the slot-0 captor alive.
        let captors: HashSet<u32> = [0u32].into_iter().collect();
        let mut n = pal(100.0, 100.0);
        n.ai[0] = 0.0;
        n.ai[1] = 1.0; // captor slot 0
        n.sound_delay = 0;
        let mut env = Style127Env {
            world: &w,
            rng: &mut rng,
            players: &players,
            net_mode: 0,
            captors: Some(&captors),
            ticker: 7,
        };
        let out = style127_step(&mut n, 695, &mut env);
        let delay = oracle.next_range(600, 1800);
        assert_eq!(rng.peek(), oracle.peek(), "the pain draw");
        assert_eq!(n.sound_delay, delay);
        assert!(out.sounds.iter().any(|&(n, _, _)| n == "pal_cattiva_pain"));
        // 696 uses the foxparks name.
        let mut n = pal(100.0, 100.0);
        n.ai[0] = 0.0;
        n.ai[1] = 1.0; // captor slot 0
        n.sound_delay = 0;
        let mut env = Style127Env {
            world: &w,
            rng: &mut rng,
            players: &players,
            net_mode: 0,
            captors: Some(&captors),
            ticker: 7,
        };
        let out = style127_step(&mut n, 696, &mut env);
        assert!(out.sounds.iter().any(|&(n, _, _)| n == "pal_foxparks_pain"));
    }

    /// `:43478-43502` - the cheer expiry: the joy cue once, the 120
    /// tick → the reward + death.
    #[test]
    fn w4_d33_s127_the_cheer_reward() {
        let w = air();
        let players = [cand(100000.0, 100000.0)];
        let mut rng = UnifiedRandom::new(127);
        let mut n = pal(100.0, 100.0);
        n.ai[0] = 2.0;
        n.ai[1] = 119.0; // ++ → 120
        n.sound_delay = 5;
        let mut env = Style127Env {
            world: &w,
            rng: &mut rng,
            players: &players,
            net_mode: 0,
            captors: None,
            ticker: 7,
        };
        let out = style127_step(&mut n, 695, &mut env);
        assert!(out.died);
        assert!(
            !out.hit_effect,
            "the cheer expiry never calls HitEffect (NPC.cs:43498-43500)"
        );
        assert_eq!(n.hp, 0);
        assert!(
            n.moon_despawn_kill,
            "the `active = false` bypass (`:43498-43500`)"
        );
        assert_eq!(n.sound_delay, -2);
        assert!(out.sounds.iter().any(|&(n, _, _)| n == "pal_cattiva_joy"));
        assert_eq!(out.reward.map(|(t, _, _)| t), Some(5663));
        // 696 → 5664.
        let mut n = pal(100.0, 100.0);
        n.ai[0] = 2.0;
        n.ai[1] = 119.0;
        let mut env = Style127Env {
            world: &w,
            rng: &mut rng,
            players: &players,
            net_mode: 0,
            captors: None,
            ticker: 7,
        };
        let out = style127_step(&mut n, 696, &mut env);
        assert_eq!(out.reward.map(|(t, _, _)| t), Some(5664));
        // `:43492-43500` - the 120th cheer returns before the `:43503`
        // 696 light block, so no light is emitted on the reward tick.
        assert!(out.light.is_none(), "the 120 reward returns before the light");
    }

    /// `:43507-43511` - the X damp + the double-compare zero-snap.
    #[test]
    fn w4_d33_s127_the_x_damp() {
        let w = air();
        let players = [cand(100000.0, 100000.0)];
        let mut rng = UnifiedRandom::new(127);
        let mut n = pal(100.0, 100.0);
        n.vx = 0.1; // 0.1*0.93 = 0.093 < 0.1 → snap 0
        let mut env = Style127Env {
            world: &w,
            rng: &mut rng,
            players: &players,
            net_mode: 0,
            captors: None,
            ticker: 7,
        };
        let _ = style127_step(&mut n, 695, &mut env);
        assert_eq!(n.vx, 0.0);
        let mut n = pal(100.0, 100.0);
        n.vx = 2.0; // 2*0.93 = 1.86, no snap
        let mut env = Style127Env {
            world: &w,
            rng: &mut rng,
            players: &players,
            net_mode: 0,
            captors: None,
            ticker: 7,
        };
        let _ = style127_step(&mut n, 695, &mut env);
        assert!((n.vx - 1.86).abs() < 1e-6);
    }

    /// `NPC.cs:67578-67637` - the 695 row map + the 696 band cycles.
    #[test]
    fn w4_d33_s127_the_find_frame() {
        // 695: the pure row map.
        assert_eq!(pal_find_frame(695, 0, 0.0, 1.0).0, 2);
        assert_eq!(pal_find_frame(695, 0, 0.0, 2.0).0, 1);
        assert_eq!(pal_find_frame(695, 0, 0.0, 0.0).0, 0);
        // 696: the 0..8 cycle at 4 ticks.
        assert_eq!(pal_find_frame(696, 0, 3.0, 1.0), (1, 0.0));
        assert_eq!(pal_find_frame(696, 7, 3.0, 1.0), (0, 0.0), "the 8 wrap");
        // The out-of-band reset (40 → 0, then the counter ticks).
        assert_eq!(pal_find_frame(696, 40, 0.0, 1.0), (0, 1.0));
        // The 45..53 cycle.
        assert_eq!(pal_find_frame(696, 52, 3.0, 2.0), (45, 0.0), "the 53 wrap");
        // The 9..17 cycle at 10 ticks.
        assert_eq!(pal_find_frame(696, 16, 9.0, 0.0), (9, 0.0), "the 17 wrap");
    }

    /// `GameContent/Events/CultistRitual.cs:133-162` - CheckFloor2 finds two spots on a
    /// flat floor, none in the air.
    #[test]
    fn w4_d33_s127_the_floor_check() {
        let mut w = air();
        // A flat floor at row 150.
        for x in 0..w.width {
            for y in 150..w.height {
                let i = w.index(x, y);
                w.tiles[i] = Tile {
                    kind: 1,
                    ..Default::default()
                };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        // The centre at tile (100, 140) — the spots at ±6 columns.
        // The scan drops from j=-5 (row 135) down to the floor at 150
        // (j=10, within the -5..12 range).
        let center = Vec2::new(100.0 * 16.0 + 8.0, 140.0 * 16.0 + 8.0);
        let spots = check_floor2(&w, center);
        assert!(spots.is_some());
        let spots = spots.unwrap();
        assert_eq!(spots[0].0, 100 - 6);
        assert_eq!(spots[1].0, 100 + 6);
        assert_eq!(spots[0].1, 150, "the floor row");
        // The air world finds nothing.
        let w = air();
        assert!(check_floor2(&w, center).is_none());
    }

    /// `:43424-43427` — the floor failure: `life = 0; HitEffect();
    /// active = false; return;`. The port stamps `hp = 0`, arms the
    /// silent-removal bypass, and flags [`Style127Outcome::hit_effect`]
    /// for the caller (a04-s068-3).
    #[test]
    fn w4_d33_s127_the_floor_failure_flags_the_hit_effect() {
        let w = air();
        let players = [cand(300.0, 100.0)];
        let mut rng = UnifiedRandom::new(127);
        let mut n = pal(100.0, 100.0);
        n.local_ai[0] = 0.0; // the fresh spawn runs the floor check
        let mut env = Style127Env {
            world: &w,
            rng: &mut rng,
            players: &players,
            net_mode: 0,
            captors: None,
            ticker: 7,
        };
        let out = style127_step(&mut n, 695, &mut env);
        assert!(out.hit_effect, "the 695/696 HitEffect arm (:89192)");
        assert!(out.died);
        assert_eq!(n.hp, 0);
        assert!(n.moon_despawn_kill, "the `active = false` bypass");
    }

    /// Audit 4 c10587..c10593 — `target_of` must never index an empty or
    /// shorter slice: an unset/out-of-range target reads `NO_TARGET`.
    #[test]
    fn audit4_s127_target_of_reads_no_target_not_players_0() {
        let mut n = pal(100.0, 100.0);
        n.target = 255;
        let empty: [TargetCandidate; 0] = [];
        let p = target_of(&n, &empty);
        assert!(!p.active);
        assert_eq!((p.x, p.y), (NO_TARGET.x, NO_TARGET.y));
        let players = [cand(999.0, 999.0)];
        let p = target_of(&n, &players);
        assert_eq!(p.x, NO_TARGET.x, "out-of-range target is the inactive slot");
        n.target = 0;
        assert_eq!(target_of(&n, &players).x, 999.0);
    }

    /// Audit 4 c10587..c10593 — `style127_step` with an empty players slice
    /// and `ai[0] == 1` must not panic (C# reads the fixed 256-slot array).
    #[test]
    fn audit4_s127_step_empty_players_does_not_panic() {
        let w = air();
        let mut rng = UnifiedRandom::new(127);
        let mut n = pal(100.0, 100.0);
        n.ai[0] = 1.0;
        let mut env = Style127Env {
            world: &w,
            rng: &mut rng,
            players: &[],
            net_mode: 0,
            captors: None,
            ticker: 7,
        };
        let _ = style127_step(&mut n, 695, &mut env);
        assert_eq!(n.ai[0], 1.0, "no player in range: the latch stays open");
    }

    /// Audit 4 c10584 — the Palworld 695/696 `friendly = true` rows reach
    /// `Npc.friendly`, so `CanBeChasedBy` refuses them (NPC.cs:17798/17812).
    #[test]
    fn audit4_s127_pals_are_friendly() {
        for kind in [
            NpcKind::PalworldCattivaDistressed,
            NpcKind::PalworldFoxsparksDistressed,
        ] {
            let n = Npc::new(kind, 100.0, 100.0, 1, 0.0);
            assert!(n.friendly, "{kind:?} friendly");
            assert!(!n.can_be_chased_by(), "{kind:?} not chaseable");
        }
    }

    /// The stream parity: 60 ticks match a cloned twin bit-for-bit.
    #[test]
    fn w4_d33_s127_the_run_is_twin_stable() {
        let w = air();
        let players = [cand(300.0, 100.0)];
        let mut a = pal(100.0, 100.0);
        a.ai[0] = 0.0;
        let mut b = a.clone();
        let mut rng_a = UnifiedRandom::new(695);
        let mut rng_b = UnifiedRandom::new(695);
        for tick in 0..60 {
            let mut env_a = Style127Env {
                world: &w,
                rng: &mut rng_a,
                players: &players,
                net_mode: 0,
                captors: None,
                ticker: 7,
            };
            let _ = style127_step(&mut a, 695, &mut env_a);
            let mut env_b = Style127Env {
                world: &w,
                rng: &mut rng_b,
                players: &players,
                net_mode: 0,
                captors: None,
                ticker: 7,
            };
            let _ = style127_step(&mut b, 695, &mut env_b);
            assert_eq!(rng_a.peek(), rng_b.peek(), "stream @{tick}");
            assert_eq!(a.vx.to_bits(), b.vx.to_bits(), "vx @{tick}");
            assert_eq!(a.ai[0].to_bits(), b.ai[0].to_bits(), "state @{tick}");
        }
    }

    /// Audit 4 c10597 — an empty `captors` view (the solo wiring) must hold
    /// `timeLeft = activeTime` instead of reading as "both captors dead".
    #[test]
    fn audit4_s127_empty_captors_hold_the_wait() {
        let w = air();
        let players = [cand(100000.0, 100000.0)];
        let mut rng = UnifiedRandom::new(127);
        let mut n = pal(100.0, 100.0);
        n.ai[0] = 0.0;
        n.ai[1] = 0.0;
        n.ai[2] = 0.0;
        let mut env = Style127Env {
            world: &w,
            rng: &mut rng,
            players: &players,
            net_mode: 0,
            captors: None,
            ticker: 7,
        };
        let _ = style127_step(&mut n, 695, &mut env);
        assert_eq!(n.ai[0], 0.0, "the wait stays in state 0");
        assert_eq!(n.despawn_timer, 750, "timeLeft = activeTime");
    }

    /// Audit 4 c10598 — the state-1 latch must not panic on an empty
    /// `players` slice (the head guard already concedes it can be empty).
    #[test]
    fn audit4_s127_state1_latch_tolerates_empty_players() {
        let w = air();
        let mut rng = UnifiedRandom::new(127);
        let mut n = pal(100.0, 100.0);
        n.ai[0] = 1.0;
        let mut env = Style127Env {
            world: &w,
            rng: &mut rng,
            players: &[],
            net_mode: 0,
            captors: None,
            ticker: 7,
        };
        let _ = style127_step(&mut n, 695, &mut env);
        assert_eq!(n.ai[0], 1.0, "no transition without a player");
    }

    /// Audit 4 c10605 — the cheer expiry never calls HitEffect in the C#
    /// (`NPC.cs:43498-43500`), so `out.hit_effect` must stay false there
    /// and `captor ai[3]` must encode the stable uid (c10596).
    #[test]
    fn audit4_s127_cheer_expiry_is_silent_and_ai3_is_uid() {
        let w = air();
        let players = [cand(100000.0, 100000.0)];
        let mut rng = UnifiedRandom::new(127);
        let mut n = pal(100.0, 100.0);
        n.ai[0] = 2.0;
        n.ai[1] = 119.0;
        let mut env = Style127Env {
            world: &w,
            rng: &mut rng,
            players: &players,
            net_mode: 0,
            captors: None,
            ticker: 7,
        };
        let out = style127_step(&mut n, 695, &mut env);
        assert!(out.died);
        assert!(!out.hit_effect, "cheer expiry owes no HitEffect");
        // c10596 — the spawn payload encodes the stable uid, not the slot.
        // The floor fixture makes CheckFloor2 find the two spots.
        let mut w2 = air();
        for x in 0..w2.width {
            for y in 150..w2.height {
                let i = w2.index(x, y);
                w2.tiles[i] = Tile {
                    kind: 1,
                    ..Default::default()
                };
                w2.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        let mut n = pal(100.0 * 16.0 + 8.0, 140.0 * 16.0);
        n.uid = 42;
        n.slot = 3;
        n.local_ai[0] = 0.0;
        let mut env = Style127Env {
            world: &w2,
            rng: &mut rng,
            players: &players,
            net_mode: 0,
            captors: None,
            ticker: 7,
        };
        let out = style127_step(&mut n, 695, &mut env);
        assert_eq!(out.spawns.len(), 2);
        for sp in &out.spawns {
            assert_eq!(sp.ai3, -43.0, "-((uid) + 1)");
        }
    }

    /// Audit 4 c10596 — the GoblinArcher captor hold (`NPC.cs:57648-57692`):
    /// `ai[3] < 0` keeps the archer at its owner with the `ai[0]` 1000..1300
    /// cycle and no walk/shoot; `justHit` / player within 200 px releases.
    #[test]
    fn audit4_s127_goblin_archer_captor_holds_and_releases() {
        let w = air();
        let mut player = crate::player::Player::spawn(&w);
        player.x = 5000.0;
        player.y = 100.0;
        let mut rng = UnifiedRandom::new(127);
        let mut g = Npc::new(NpcKind::GoblinArcher, 100.0, 100.0, 1, 0.0);
        g.ai[0] = 0.0;
        g.ai[1] = 0.0;
        g.ai[3] = -3.0; // owner uid 2
        g.captor_owner_center_x = Some(200.0);
        g.facing = -1;
        g.vx = 2.0;
        g.update_rng(&w, &mut player, 1.0 / 60.0, &mut rng);
        assert_eq!(g.ai[0], 1001.0, "ai[0] set to 1000 then incremented");
        assert_eq!(g.facing, 1, "faces the owner (owner.Center.X > Center.X)");
        // NPC.cs:57671-57676 — the direction change zeroes velocity.X (after
        // the 0.93 damp), so a flip always ends at vx == 0.
        assert_eq!(g.vx, 0.0, "direction flip zeroes vx");
        assert!(g.wants_hostile_shot.is_empty(), "no shot while held");
        assert_eq!(g.direction_y, -1);
        // Already facing the owner: no flip, so the 0.93 damp survives.
        let mut g = Npc::new(NpcKind::GoblinArcher, 100.0, 100.0, 1, 0.0);
        g.ai[3] = -3.0;
        g.captor_owner_center_x = Some(200.0);
        g.facing = 1;
        g.vx = 2.0;
        g.update_rng(&w, &mut player, 1.0 / 60.0, &mut rng);
        assert_eq!(g.facing, 1, "no flip when already facing the owner");
        assert!((g.vx - 1.86).abs() < 1e-5, "vx *= 0.93");
        // The 1300 wrap.
        g.ai[0] = 1299.0;
        g.update_rng(&w, &mut player, 1.0 / 60.0, &mut rng);
        assert_eq!(g.ai[0], 1000.0, "++ai[0] >= 1300 wraps to 1000");
        // justHit releases: ai[3] = 0, ai[0] = 0.
        g.just_hit = true;
        g.update_rng(&w, &mut player, 1.0 / 60.0, &mut rng);
        assert_eq!(g.ai[3], 0.0, "justHit releases the hold");
        assert_eq!(g.ai[0], 0.0);
        // Proximity release: the player within 200 px.
        let mut g = Npc::new(NpcKind::GoblinArcher, 100.0, 100.0, 1, 0.0);
        g.ai[3] = -3.0;
        g.captor_owner_center_x = Some(200.0);
        player.x = 120.0;
        player.y = 100.0;
        g.update_rng(&w, &mut player, 1.0 / 60.0, &mut rng);
        assert_eq!(g.ai[3], 0.0, "player within 200 px releases the hold");
    }

    /// A02-0136 / `NPC.cs:43529-43542` — the captor lookup is keyed by the
    /// stable uid in a live-uid set (sized to the roster, not `max(uid)`):
    /// a high uid resolves without any `max(uid)`-sized buffer, a missing
    /// uid or a negative index reads inactive.
    #[test]
    fn a02_0136_captor_lookup_is_keyed_by_uid_not_uid_range() {
        let mut alive: HashSet<u32> = HashSet::new();
        alive.insert(4_000_000);
        assert!(
            pal_try_unpack(4_000_001.0, Some(&alive)),
            "uid 4_000_000 is alive"
        );
        assert!(
            !pal_try_unpack(4_000_002.0, Some(&alive)),
            "uid 4_000_001 is missing"
        );
        assert!(!pal_try_unpack(0.0, Some(&alive)), "slot -1 is out of range");
        assert!(!pal_try_unpack(-5.0, Some(&alive)), "negative slot");
        assert!(
            !pal_try_unpack(4_000_001.0, None),
            "an unresolved view reads inactive in pal_try_unpack"
        );
        assert_eq!(alive.len(), 1, "only the live uid is stored");
        // The wait holds while one high-uid captor is alive and collapses to
        // state 1 once the live set is empty.
        let w = air();
        let players = [cand(100000.0, 100000.0)];
        let mut rng = UnifiedRandom::new(127);
        let mut n = pal(100.0, 100.0);
        n.ai[0] = 0.0;
        n.ai[1] = 4_000_001.0;
        n.ai[2] = 4_000_002.0;
        let mut env = Style127Env {
            world: &w,
            rng: &mut rng,
            players: &players,
            net_mode: 0,
            captors: Some(&alive),
            ticker: 7,
        };
        let _ = style127_step(&mut n, 695, &mut env);
        assert_eq!(n.ai[0], 0.0, "one live captor holds the wait");
        assert_eq!(n.despawn_timer, 750);
        let none: HashSet<u32> = HashSet::new();
        let mut n = pal(100.0, 100.0);
        n.ai[0] = 0.0;
        n.ai[1] = 4_000_001.0;
        n.ai[2] = 4_000_002.0;
        let mut env = Style127Env {
            world: &w,
            rng: &mut rng,
            players: &players,
            net_mode: 0,
            captors: Some(&none),
            ticker: 7,
        };
        let _ = style127_step(&mut n, 695, &mut env);
        assert_eq!(n.ai[0], 1.0, "both captors dead → state 1");
    }
}
