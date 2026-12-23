//! The aiStyle-32 arm — the Skeletron Prime head (`NPC.AI()`'s
//! `else if (this.aiStyle == 32)` inline block, `NPC.cs:27823-28141`).
//!
//! W4-d26: the faithful 1:1 port replacing the v1 `npc.rs::update_prime`
//! (the EoC-cycle stand-in: the `caster_counter`/`cast_windup` spawn
//! latch instead of `ai[0]`, the missing init/despawn/hover-reset
//! `TargetClosest`s, the missing `EncourageDespawn(500)`, the invented
//! per-tick facing write and world-bottom kill). The axis arm
//! `ai_032_prime_head_family` wires it; the v1 `update_prime` fn was
//! deleted once its last pin was retargeted to the live arm.
//!
//! The only type on this style is `NPCID.SkeletronPrime` (127); its
//! `SetDefaults` row (`NPC.cs:10596-10612`): 80×102, aiStyle 32,
//! damage 47, defense 24, lifeMax 28000, `NPCHit4`/`NPCDeath14`,
//! noGravity, noTileCollide, knockBackResist 0, boss, npcSlots 6.
//!
//! The machine (`ai[1]` is the phase):
//! * `:27825-27826` — damage/defense reset to the `defDamage`/
//!   `defDefense` rows every tick (the port's `*_override = None`),
//! * `:27827-27830` — `ai[3] != 0` marks the Mech Queen
//!   (`NPC.mechQueen = whoAmI`; the spawner writes it,
//!   `spawn_mech_queen`, `NPC.cs:19800`/`:80672`). The port keeps the
//!   registration on `Npc::mech_queen_latch` (set by the spawner, the
//!   wrapper `ai_032_prime_head_family`, and re-armed here on
//!   `ai[3] != 0`); the `FindFrame` rows already branch on it
//!   (`npc.rs:19758`). `IsMechQueenUp` (`:6899-6914`) is "the registered
//!   127 is alive" — the head itself — so the step reads `let queen =
//!   npc.mech_queen_latch` and runs its arms, which also stays true on
//!   the slot-0 edge where the spawner writes `ai[3] = 0.0`,
//! * `:27831` — `reflectsProjectiles = false`, cleared every tick
//!   (`npc.reflects_projectiles = false`),
//! * `:27832-27858` — the one-shot init: `ai[0] == 0 && netMode != 1`
//!   → `TargetClosest`, `ai[0] = 1`, the four `NewNPC` limbs at
//!   `((int)(x + width/2), (int)y + height/2)` — the cannon 128 seat
//!   −1, the saw 129 seat +1, the vice 130 seat −1 with `ai[3] = 150`,
//!   the laser 131 seat +1 with `ai[3] = 150`; each inherits
//!   `ai[1] = whoAmI`, `target`, `netUpdate`. The port's seam is the
//!   `wants_limbs` flag + the sim's drain (`world_sim/npcs.rs`).
//! * `:27859-27868` — the despawn check: dead player OR |ΔX| > 6000
//!   OR |ΔY| > 6000 (TOP edges) → re-target and re-check; still gone
//!   → `ai[1] = 3`,
//! * `:27869-27873` — `IsItDay()` and not already 2/3 → the rage
//!   (`ai[1] = 2`, and the `SoundEngine.PlaySound(15)` queues the
//!   `Roar(0)` cue),
//! * phase 0 (`:27874-27961`) — the hover: `ai[2]++`, at ≥ 600 reset
//!   + phase 1 + `TargetClosest` + `netUpdate`; the rotation is the
//!   queen's `AngleLerp(vx/15·0.5, 0.75)` or the plain `velocity.X /
//!   15f`; the 0.1/2/0.1/8 classic bands (expert 0.03/4/0.07/9.5), the
//!   queen's `−450·side` X offset + 300/350 Y bands, the Y band
//!   compares TOP edges against `player.Y − 200/− 500`, the X band
//!   CENTRES ±100 (+ the offset); both damp 0.98 against the motion
//!   only,
//! * phase 1 (`:27962-28057`) — the charge: defense/damage ×2,
//!   `ai[2]++`, the `ai[2] == 2` `Roar(0)` cue, at ≥ 400 back to hover; the queen's `AngleLerp` or
//!   `rotation += direction·0.3`; the straight-at-the-player speed 2
//!   classic / 6 expert with the > 150 ×1.05 then nine > 200..600 ×1.1
//!   ramps, the queen's ×0.6/0.75 + the near-player `SafeNormalize`
//!   clamp; the distance floors at 1 (`num485 <= 0`),
//! * phase 2 (`:28058-28091`) — the day rage: 9999/9999, the queen's
//!   `AngleLerp` or the same spin, the `10 + d/100` speed clamped
//!   8..32,
//! * phase 3 (`:28098-28139`) — the queen's
//!   `EncourageDespawn(5)` hand-off (the 125/126/134 sibling scan rides
//!   the sim-stamped carriers below) or `EncourageDespawn(500)`,
//!   `vy += 0.1`, the negative-vy ×0.95 and the vx ×0.95, plus the
//!   queen's `vy` 13 cap,
//! * any other phase (`:28092-28097`) — the early `return`.
//!
//! RNG by construction: the C# block (`NPC.cs:27823-28141`) draws NO
//! `Main.rand` (the two `PlaySound(15)` calls are queued sound cues and
//! `NewNPC`'s getGood-gated draw is a constant-off skip), so the step
//! takes no stream parameter — the witness pins the caller's stream
//! untouched.
//!
//! Deliberate stand-ins (two sibling reads the pure fn cannot make):
//! * `NPC.npcsFoundForCheckActive[135]` (`:28039` — the charge speed's
//!   ×0.6/0.75 pick): the step reads the `Npc::destroyer_body_active`
//!   carrier; the sim stamps it from any live 135 body
//!   (`TheDestroyerBody`) for the eyes AND the 127 head at the owner's
//!   slot turn. False (the 0.75 row) outside the sim.
//! * the queen phase-3 hand-off (`:28100-28118`): the step reads the
//!   `Npc::queen_handoff_scan` carrier (first live 125/126/134 slots,
//!   stamped at the 127's slot turn), runs the self `EncourageDespawn(5)`
//!   when neither 125/126 lives and queues the sibling writes on
//!   `Npc::wants_queen_handoff`; `world_sim/npcs.rs` applies the
//!   125/126 `EncourageDespawn(5)` and the 134 `Transform(136)` at the
//!   Prime's own slot turn (the C# position).
//!
//! The arm does NOT integrate: the head is noGravity/noTileCollide
//! (`SetDefaults :10606-10607`), so `UpdateNPC` owns the raw
//! `position += velocity` (`NPC.cs:91737`) — the caller's tail. The
//! C# writes neither `direction` nor `spriteDirection` here (the
//! `TargetClosest` face writes stand); the v1's per-tick velocity-
//! facing write and the world-bottom `hp = 0` kill are NOT in the
//! C# arm and are dropped (the generic despawn pass owns the kill).

use crate::npc::Npc;
use crate::npc_target::{target_closest, TargetCandidate, NO_TARGET};
use tr_core::World;

/// The env seam — the style30/31 convention.
#[derive(Clone, Copy, Debug)]
pub struct Style32Env {
    /// `Main.expertMode` (`:27906-27912`, `:27993-28036`) — the port's
    /// `player.buffs.expert_mode` mirror (the style30 wiring reads it
    /// live).
    pub expert: bool,
    /// `Main.netMode` (`:27832`) — 0 single-player: the init gate
    /// (`!= 1`) passes.
    pub net_mode: i32,
    /// `Main.EverLastingTicker` for `TargetClosest`'s stamp — not
    /// plumbed into `Npc::update` yet (the `update_zombie` stand-in).
    pub ticker: u64,
}

/// `NPC.AI()`'s aiStyle-32 arm (`NPC.cs:27823-28141`), one tick.
/// `players` is the target-scan slice (the port's session player is
/// slot 0). No shot is fired — the head is a contact weapon; the
/// limbs (styles 33-36) carry the attacks.
pub fn style32_step(npc: &mut Npc, world: &World, players: &[TargetCandidate], env: &Style32Env) {
    // `:27825-27826` — `damage = defDamage; defense = defDefense`.
    npc.damage_override = None;
    npc.defense_override = None;
    // `:27823-27831` — the Mech Queen registration (`ai[3] != 0` →
    // `mechQueen = whoAmI`; the spawner writes it, `spawn_mech_queen`)
    // and the `reflectsProjectiles = false` write (`:27831`).
    // `IsMechQueenUp` (`:6899-6914`) reads the registration, not `ai[3]`:
    // the slot-0 head writes `ai[3] = 0.0` yet is the live registered 127
    // (`mechQueen == 0`), so the port reads `Npc::mech_queen_latch` and
    // re-arms it on the C#'s own `ai[3] != 0` write.
    if npc.ai[3] != 0.0 {
        npc.mech_queen_latch = true;
    }
    npc.reflects_projectiles = false;
    let queen = npc.mech_queen_latch;
    // `:27832-27858` — the one-shot limb-spawn init.
    if npc.ai[0] == 0.0 && env.net_mode != 1 {
        target_closest(npc, world, players, true, 32, env.ticker);
        npc.ai[0] = 1.0;
        // The four `NewNPC`s ride the sim's drain (`wants_limbs`,
        // `world_sim/npcs.rs`'s seat table — the C#'s order cannon,
        // saw, vice, laser with the seats and the two 150 counters).
        npc.wants_limbs = true;
    }
    // `:27859-27868` — the despawn check with the re-target re-check.
    // The C# reads `Main.player[this.target]` over its fixed 256-slot
    // array (`Main.cs:6700-6704`); an unacquired target (255) is the
    // INACTIVE dummy (position Zero, `dead` false). The port's slice may
    // be shorter, so a sentinel/stale slot falls back to
    // `npc_target::NO_TARGET` — the same inactive shape — instead of
    // indexing (the style64/70 seam).
    let gone = |n: &Npc| -> bool {
        let p = players.get(n.target as usize).unwrap_or(&NO_TARGET);
        p.dead || (n.x - p.x).abs() > 6000.0 || (n.y - p.y).abs() > 6000.0
    };
    if gone(npc) {
        target_closest(npc, world, players, true, 32, env.ticker);
        if gone(npc) {
            npc.ai[1] = 3.0;
        }
    }
    // `:27869-27873` — the day-time rage (`Roar(0)` at `:27872`).
    // The gate is `Main.IsItDay()` (`Main.cs:64539-64546`): a Remix
    // world always reports night (`if (remixWorld) return false;`
    // before `return dayTime;`) — the style30 seam's same fold.
    let is_day = !world.seeds.contains(tr_core::seeds::SeedFlags::REMIX) && world.day_time;
    if is_day && npc.ai[1] != 3.0 && npc.ai[1] != 2.0 {
        npc.ai[1] = 2.0;
        npc.wants_sound.push(crate::npc::NpcSoundRequest {
            cue: crate::npc::NpcSoundCue::Roar(0),
            x: npc.x,
            y: npc.y,
        });
    }
    // The phase reads all use the same inactive-dummy fallback: the
    // re-target above may leave a sentinel/stale `target` (255), and the
    // C# reads the fixed 256-slot `Main.player[this.target]` there.
    let p = players.get(npc.target as usize).unwrap_or(&NO_TARGET);
    let (w, h) = npc.size();
    let cx = npc.x + w * 0.5;
    let cy = npc.y + h * 0.5;
    let pcx = p.x + p.width as f32 / 2.0;
    let pcy = p.y + p.height as f32 / 2.0;
    if npc.ai[1] == 0.0 {
        // `:27874-27883` — the 600-tick hover → the charge.
        npc.ai[2] += 1.0;
        if npc.ai[2] >= 600.0 {
            npc.ai[2] = 0.0;
            npc.ai[1] = 1.0;
            target_closest(npc, world, players, true, 32, env.ticker);
            npc.net_update = true;
        }
        // `:27884-27891` — the rotation: the queen eases into half its
        // drift through `AngleLerp`, the plain arm holds `vx/15`.
        if queen {
            npc.rotation = crate::npc::angle_lerp(npc.rotation, npc.vx / 15.0 * 0.5, 0.75);
        } else {
            npc.rotation = npc.vx / 15.0;
        }
        // `:27892-27912` — the band constants; the queen adds the `num515`
        // X offset and the 300/350 Y bands.
        let (mut num475, mut num476, mut num477, mut num478) = (0.1f32, 2.0f32, 0.1f32, 8.0f32);
        let (mut num479, mut num480) = (200.0f32, 500.0f32);
        let mut num515 = 0.0f32;
        let num516 = if pcx < cx { -1.0f32 } else { 1.0f32 };
        if queen {
            num515 = -450.0 * num516;
            num479 = 300.0;
            num480 = 350.0;
        }
        if env.expert {
            num475 = 0.03;
            num476 = 4.0;
            num477 = 0.07;
            num478 = 9.5;
        }
        // `:27913-27936` — the Y band: TOP edges, the 0.98 damp only
        // against the motion, the one-sided caps.
        if npc.y > p.y - num479 {
            if npc.vy > 0.0 {
                npc.vy *= 0.98;
            }
            npc.vy -= num475;
            if npc.vy > num476 {
                npc.vy = num476;
            }
        } else if npc.y < p.y - num480 {
            if npc.vy < 0.0 {
                npc.vy *= 0.98;
            }
            npc.vy += num475;
            if npc.vy < -num476 {
                npc.vy = -num476;
            }
        }
        // `:27937-27960` — the X band: CENTRES ±100 plus the queen's
        // `num515` offset (0 without it).
        if cx > pcx + 100.0 + num515 {
            if npc.vx > 0.0 {
                npc.vx *= 0.98;
            }
            npc.vx -= num477;
            if npc.vx > num478 {
                npc.vx = num478;
            }
        }
        if cx < pcx - 100.0 + num515 {
            if npc.vx < 0.0 {
                npc.vx *= 0.98;
            }
            npc.vx += num477;
            if npc.vx < -num478 {
                npc.vx = -num478;
            }
        }
    } else if npc.ai[1] == 1.0 {
        // `:27964-27965` — the charge doubles the rows.
        npc.defense_override = Some(npc.defense() * 2);
        let def_damage = npc
            .difficulty_damage
            .unwrap_or_else(|| npc.kind.contact_damage());
        npc.damage_override = Some(def_damage * 2);
        // `:27966-27970` — the 400-tick cycle and the `ai[2] == 2`
        // `Roar(0)` cue.
        npc.ai[2] += 1.0;
        if npc.ai[2] == 2.0 {
            npc.wants_sound.push(crate::npc::NpcSoundRequest {
                cue: crate::npc::NpcSoundCue::Roar(0),
                x: npc.x,
                y: npc.y,
            });
        }
        if npc.ai[2] >= 400.0 {
            npc.ai[2] = 0.0;
            npc.ai[1] = 0.0;
        }
        // `:27976-27983` — the roll: the queen's AngleLerp or the plain
        // `direction·0.3` spin.
        if queen {
            npc.rotation = crate::npc::angle_lerp(npc.rotation, npc.vx / 15.0 * 0.5, 0.75);
        } else {
            npc.rotation += npc.facing as f32 * 0.3;
        }
        // `:27984-27991` — the aim with the <= 0 distance floor.
        let num483 = pcx - cx;
        let num484 = pcy - cy;
        let mut num485 = (num483 * num483 + num484 * num484).sqrt();
        if num485 <= 0.0 {
            num485 = 1.0;
        }
        // `:27992-28036` — the speed: 2 classic; 6 expert with the
        // > 150 ×1.05 and the nine > 200..600 ×1.1 ramps (each
        // threshold is its own `if`, all kept in order).
        let mut num486 = 2.0f32;
        if env.expert {
            num486 = 6.0;
            if num485 > 150.0 {
                num486 *= 1.05;
            }
            for threshold in [200.0, 250.0, 300.0, 350.0, 400.0, 450.0, 500.0, 550.0, 600.0] {
                if num485 > threshold {
                    num486 *= 1.1;
                }
            }
        }
        // `:28037-28041` — the queen's ×0.6/0.75 charge pick: a live
        // Destroyer body (`npcsFoundForCheckActive[135]`, any active 135
        // body) scales ×0.6, else ×0.75. The flag rides
        // `Npc::destroyer_body_active`, stamped by the sim for the Prime
        // as well as the eyes at the owner's own slot turn.
        if queen {
            num486 *= if npc.destroyer_body_active { 0.6 } else { 0.75 };
        }
        let k = num486 / num485;
        npc.vx = num483 * k;
        npc.vy = num484 * k;
        if queen {
            // `:28047-28055` — `num522 = Distance(Center, player.Center)`
            // (the `< 0.1` zero floor), then the clamp when it is under
            // the speed: `velocity = SafeNormalize(velocity) * num522`.
            let mut num522 = (num483 * num483 + num484 * num484).sqrt();
            if num522 < 0.1 {
                num522 = 0.0;
            }
            if num522 < num486 {
                let len = (npc.vx * npc.vx + npc.vy * npc.vy).sqrt();
                if len > 0.0 {
                    npc.vx = npc.vx / len * num522;
                    npc.vy = npc.vy / len * num522;
                } else {
                    npc.vx = 0.0;
                    npc.vy = 0.0;
                }
            }
        }
    } else if npc.ai[1] == 2.0 {
        // `:28060-28061` — the rage rows.
        npc.damage_override = Some(9999);
        npc.defense_override = Some(9999);
        // `:28062-28069` — the same roll (queen AngleLerp / plain spin).
        if queen {
            npc.rotation = crate::npc::angle_lerp(npc.rotation, npc.vx / 15.0 * 0.5, 0.75);
        } else {
            npc.rotation += npc.facing as f32 * 0.3;
        }
        // `:28070-28090` — the 8..32 distance-ramped chase.
        let num488 = pcx - cx;
        let num489 = pcy - cy;
        let mut num490 = (num488 * num488 + num489 * num489).sqrt();
        if num490 <= 0.0 {
            num490 = 1.0;
        }
        let mut num491 = 10.0 + num490 / 100.0;
        if num491 < 8.0 {
            num491 = 8.0;
        }
        if num491 > 32.0 {
            num491 = 32.0;
        }
        let k = num491 / num490;
        npc.vx = num488 * k;
        npc.vy = num489 * k;
    } else if npc.ai[1] == 3.0 {
        // `:28098-28139` — the despawn drift: the queen's hand-off or the
        // plain `EncourageDespawn(500)`.
        if queen {
            // `:28100-28118` — the queen's hand-off: `EncourageDespawn(5)`
            // on the first live 125/126; once neither lives,
            // `FindFirstNPC(134).Transform(136)` and `EncourageDespawn(5)`
            // on self. The sibling scan rides `Npc::queen_handoff_scan`
            // (stamped by the sim at the Prime's slot turn); the sibling
            // writes queue on `Npc::wants_queen_handoff` for the sim (this
            // fn holds only self), and the self call runs here at the C#
            // position, before the drift.
            let scan = npc.queen_handoff_scan;
            let no_twins = scan.first_125.is_none() && scan.first_126.is_none();
            npc.wants_queen_handoff = Some(QueenHandoff {
                first_125: scan.first_125,
                first_126: scan.first_126,
                // `:28110-28116` — the 134 only transforms once neither
                // 125 nor 126 lives.
                first_134: if no_twins { scan.first_134 } else { None },
            });
            if no_twins {
                npc.encourage_despawn(5);
            }
            npc.vy += 0.1;
            if npc.vy < 0.0 {
                npc.vy *= 0.95;
            }
            npc.vx *= 0.95;
            // `:28125-28128` — the queen's fall cap.
            if npc.vy > 13.0 {
                npc.vy = 13.0;
            }
        } else {
            npc.encourage_despawn(500);
            npc.vy += 0.1;
            if npc.vy < 0.0 {
                npc.vy *= 0.95;
            }
            npc.vx *= 0.95;
        }
    } else {
        // `:28092-28097` — `if (this.ai[1] != 3f) return;` — no other
        // phase writes anything (the integration is the caller's).
        return;
    }
    // No `position += velocity` here — `UpdateNPC` integrates after
    // `AI()` (`NPC.cs:91737`, noGravity/noTileCollide).
}

/// `NPC.cs:28100-28118` — the Mech Queen phase-3 hand-off sibling scan:
/// the slots of the first live 125 (`Retinazer`), 126 (`Spazmatism`) and
/// 134 (`TheDestroyer`) in the sim's NPC list (`FindFirstNPC`,
/// `:91145-91155`: slot order, `active` = `hp > 0`). Stamped on the
/// Prime at its own slot turn by `world_sim/npcs.rs`; all `None` outside
/// the sim.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QueenHandoff {
    /// First live 125 → `EncourageDespawn(5)` (`:28100-28104`).
    pub first_125: Option<usize>,
    /// First live 126 → `EncourageDespawn(5)` (`:28105-28109`).
    pub first_126: Option<usize>,
    /// First live 134 → `Transform(136)` (`:28112-28116`); acted on only
    /// when neither 125 nor 126 lives (`:28110`).
    pub first_134: Option<usize>,
}

/// The `FindFirstNPC` scan behind [`QueenHandoff`] (slot order, `active`
/// = `hp > 0`; `NPC.cs:91145-91155` + `AnyNPCs` `:91133-91143`).
pub fn queen_handoff_scan(npcs: &[Npc]) -> QueenHandoff {
    use crate::npc::NpcKind;
    let first = |k: NpcKind| npcs.iter().position(|n| n.kind == k && n.hp > 0);
    QueenHandoff {
        first_125: first(NpcKind::Retinazer),
        first_126: first(NpcKind::Spazmatism),
        first_134: first(NpcKind::TheDestroyer),
    }
}

/// `NPC.UpdateFoundActiveNPCs` (`NPC.cs:7263-7273`) slot `135`:
/// `npcsFoundForCheckActive[135]` — true when any active (life > 0)
/// `TheDestroyerBody` (135) exists. Stamped on the eyes and the Prime
/// as `Npc::destroyer_body_active` at the owner's slot turn.
pub fn destroyer_body_active(npcs: &[Npc]) -> bool {
    use crate::npc::NpcKind;
    npcs.iter()
        .any(|n| n.kind == NpcKind::TheDestroyerBody && n.hp > 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc::NpcKind;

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
        let mut w = World::new("t".into(), 400, 400);
        w.day_time = false; // night — the day gate stays off
        w
    }

    fn env() -> Style32Env {
        Style32Env { expert: false, net_mode: 0, ticker: 0 }
    }

    /// The head at (2000, 1000), 80×102, phase 0 past the init.
    fn head() -> Npc {
        let mut n = Npc::new(NpcKind::SkeletronPrime, 2000.0, 1000.0, 1, 0.0);
        n.hp = n.max_hp;
        n.ai[0] = 1.0; // the init already ran
        n.target = 0;
        n
    }

    /// `:27832-27858` — the init runs ONCE: `ai[0]` 0 → 1, the
    /// target acquired, the limb request armed; the second tick
    /// re-arms nothing.
    #[test]
    fn the_init_targets_and_arms_the_limbs_once() {
        let w = air();
        let p = [cand(1500.0, 1500.0)];
        let mut n = head();
        n.ai[0] = 0.0;
        n.target = 0;
        style32_step(&mut n, &w, &p, &env());
        assert_eq!(n.ai[0], 1.0, "the one-shot latch (:27835)");
        assert!(n.wants_limbs, "the NewNPC quartet rides the drain");
        assert_eq!(n.target, 0, "TargetClosest ran (:27834)");
        n.wants_limbs = false;
        style32_step(&mut n, &w, &p, &env());
        assert!(!n.wants_limbs, "ai[0] == 1 never re-arms");
    }

    /// `:27859-27868` — the despawn check re-targets and RE-CHECKS:
    /// a player 6001 px away arms phase 3; exactly 6000 holds.
    #[test]
    fn the_despawn_check_is_strict_6000_and_retargets() {
        let w = air();
        let mut n = head();
        // |ΔX| = 6000 exactly: holds phase 0.
        let p = [cand(2000.0 + 6000.0, 1000.0)];
        style32_step(&mut n, &w, &p, &env());
        assert_eq!(n.ai[1], 0.0, "6000 is not > 6000 (:27860)");
        // 6001: phase 3.
        let mut n2 = head();
        let p2 = [cand(2000.0 + 6001.0, 1000.0)];
        style32_step(&mut n2, &w, &p2, &env());
        assert_eq!(n2.ai[1], 3.0);
        // A dead player: phase 3.
        let mut n3 = head();
        let mut p3 = cand(1500.0, 1500.0);
        p3.dead = true;
        style32_step(&mut n3, &w, &[p3], &env());
        assert_eq!(n3.ai[1], 3.0);
    }

    /// `:27869-27873` — the day gate arms the rage only from 0/1.
    #[test]
    fn the_day_rage_arms_only_outside_2_and_3() {
        let mut w = air();
        w.day_time = true;
        let p = [cand(1500.0, 1500.0)];
        let mut n = head();
        style32_step(&mut n, &w, &p, &env());
        assert_eq!(n.ai[1], 2.0);
        assert!(
            n.wants_sound
                .iter()
                .any(|s| matches!(s.cue, crate::npc::NpcSoundCue::Roar(0))),
            "the day-rage PlaySound(15) cue (:27872)"
        );
        let mut n3 = head();
        n3.ai[1] = 3.0;
        style32_step(&mut n3, &w, &p, &env());
        assert_eq!(n3.ai[1], 3.0, "the despawn phase holds");
    }

    /// `Main.cs:64539-64546` — `Main.IsItDay()` returns false on a Remix
    /// world before it ever reads `dayTime`, so the `:27869` rage never
    /// fires there even at noon.
    #[test]
    fn a_remix_world_never_rages_at_day() {
        let mut w = air();
        w.day_time = true;
        w.seeds = tr_core::seeds::SeedFlags::from(tr_core::seeds::SeedFlags::REMIX);
        let p = [cand(1500.0, 1500.0)];
        let mut n = head();
        style32_step(&mut n, &w, &p, &env());
        assert_eq!(n.ai[1], 0.0, "remixWorld short-circuits IsItDay()");
    }

    /// `:27874-27883` — the 600th hover tick arms the charge, resets
    /// the counter, re-targets and stamps netUpdate.
    #[test]
    fn the_hover_rolls_into_the_charge_at_600() {
        let w = air();
        let p = [cand(1500.0, 1500.0)];
        let mut n = head();
        n.ai[2] = 599.0;
        style32_step(&mut n, &w, &p, &env());
        assert_eq!(n.ai[1], 1.0);
        assert_eq!(n.ai[2], 0.0);
        assert!(n.net_update);
        // 598 → 599 holds the hover.
        let mut n2 = head();
        n2.ai[2] = 598.0;
        style32_step(&mut n2, &w, &p, &env());
        assert_eq!(n2.ai[1], 0.0);
        assert_eq!(n2.ai[2], 599.0);
    }

    /// `:27892-27961` — the classic hover bands: TOP-edge Y against
    /// player.Y − 200/− 500, CENTRE X ±100, the 0.98 against-motion
    /// damp, the 0.1 steps and the one-sided 2/8 caps.
    #[test]
    fn the_hover_bands_damp_and_cap() {
        let w = air();
        // Player at (2030, 1300): the head's centre x 2040 is inside
        // ±100 of pcx 2040 — no X write; y 1000 > 1300 − 200 = 1100?
        // No: 1000 < 1100 and > 1300 − 500 = 800 → the Y dead band.
        let p = [cand(2030.0, 1300.0)];
        let mut n = head();
        n.vx = 0.75;
        n.vy = 1.25;
        style32_step(&mut n, &w, &p, &env());
        assert_eq!(n.vx, 0.75, "the X dead band holds");
        assert_eq!(n.vy, 1.25, "the Y dead band holds");
        assert_eq!(n.rotation, 0.75 / 15.0, "vx/15 (:27890)");
        // Below the band (y 1101 > 1100): rise; a falling vy damps.
        let mut n2 = head();
        n2.y = 1101.0;
        n2.vy = 2.0;
        style32_step(&mut n2, &w, &p, &env());
        assert!((n2.vy - (2.0 * 0.98 - 0.1)).abs() < 1e-5, "{}", n2.vy);
        // Above the band (y 799 < 800): sink, the −2 cap.
        let mut n3 = head();
        n3.y = 799.0;
        n3.vy = -4.0;
        style32_step(&mut n3, &w, &p, &env());
        assert_eq!(n3.vy, -2.0, "the one-sided −2 cap (:27934)");
        // Right of pcx + 100: pushed left at 0.1, the 8 cap.
        let mut n4 = head();
        n4.x = 2200.0; // centre 2240 > 2040 + 100
        n4.vx = 14.0;
        style32_step(&mut n4, &w, &p, &env());
        assert_eq!(n4.vx, 8.0, "the 8 cap (:27945-27948)");
    }

    /// `:27962-28057` — the charge: ×2 rows, the 400-tick reset, the
    /// direction roll, the classic speed 2 straight at the player.
    #[test]
    fn the_charge_doubles_the_rows_and_chases_at_two() {
        let w = air();
        let p = [cand(2300.0, 1000.0)]; // straight right of the head
        let mut n = head();
        n.ai[1] = 1.0;
        n.ai[2] = 399.0;
        let base_def = n.defense();
        style32_step(&mut n, &w, &p, &env());
        assert_eq!(n.ai[1], 0.0, "the 400th tick resets (:27974)");
        assert_eq!(n.ai[2], 0.0);
        assert_eq!(n.defense_override, Some(base_def * 2));
        assert_eq!(n.damage_override, Some(NpcKind::SkeletronPrime.contact_damage() * 2));
        // Expert/Master `defDamage` (80/120) doubles to 160/240 (`:27965`).
        for (scaled, want) in [(80, 160), (120, 240)] {
            let mut ne = head();
            ne.ai[1] = 1.0;
            ne.difficulty_damage = Some(scaled);
            style32_step(&mut ne, &w, &p, &env());
            assert_eq!(ne.damage_override, Some(want), "defDamage {scaled} × 2");
        }
        // The aim: player centre (2310, 1021), head centre (2040,
        // 1051) — delta (270, −30), speed 2 along it.
        let d = (270.0f32 * 270.0 + 30.0 * 30.0).sqrt();
        assert!((n.vx - 270.0 * 2.0 / d).abs() < 1e-4, "{}", n.vx);
        assert!((n.vy - (-30.0) * 2.0 / d).abs() < 1e-4, "{}", n.vy);
        assert_eq!(n.rotation, 0.3, "direction +1 rolls +0.3 (:27982)");
    }

    /// `:27992-28036` — the expert ramps: 6 base, > 150 ×1.05, then
    /// ×1.1 per crossed 200..600 threshold. At d 650 all ten fire.
    #[test]
    fn the_expert_charge_ramps_multiply_in_order() {
        let w = air();
        // Player centre exactly 650 right of the head's centre.
        let p = [cand(2040.0 + 650.0 - 10.0, 1051.0 - 21.0)];
        let mut n = head();
        n.ai[1] = 1.0;
        let e = Style32Env { expert: true, net_mode: 0, ticker: 0 };
        style32_step(&mut n, &w, &p, &e);
        let mut want = 6.0f32 * 1.05;
        for _ in 0..9 {
            want *= 1.1;
        }
        assert!((n.vx - want).abs() < 1e-2, "{} vs {}", n.vx, want);
        assert!(n.vy.abs() < 1e-3, "the horizontal aim");
    }

    /// `:28058-28091` — the rage: 9999 rows, the 10 + d/100 speed
    /// clamped 8..32.
    #[test]
    fn the_rage_chases_at_the_clamped_ramp() {
        let w = air();
        let p = [cand(2300.0, 1000.0)];
        let mut n = head();
        n.ai[1] = 2.0;
        style32_step(&mut n, &w, &p, &env());
        assert_eq!(n.damage_override, Some(9999));
        assert_eq!(n.defense_override, Some(9999));
        let d = (270.0f32 * 270.0 + 30.0 * 30.0).sqrt();
        let speed = (10.0 + d / 100.0).clamp(8.0, 32.0);
        let sp = (n.vx * n.vx + n.vy * n.vy).sqrt();
        assert!((sp - speed).abs() < 1e-3, "{sp} vs {speed}");
        // Far away: the 32 cap.
        let mut n2 = head();
        n2.ai[1] = 2.0;
        let p2 = [cand(5000.0, 1000.0)];
        style32_step(&mut n2, &w, &p2, &env());
        let sp2 = (n2.vx * n2.vx + n2.vy * n2.vy).sqrt();
        assert!((sp2 - 32.0).abs() < 1e-3, "the 32 cap ({sp2})");
    }

    /// `:28130-28139` — the despawn drift: EncourageDespawn(500),
    /// vy += 0.1 with the negative-only ×0.95, vx ×0.95, NO fall cap.
    #[test]
    fn the_despawn_drift_encourages_500_and_damps() {
        let w = air();
        let p = [cand(1500.0, 1500.0)];
        let mut n = head();
        n.ai[1] = 3.0;
        n.vx = 10.0;
        n.vy = -2.0;
        style32_step(&mut n, &w, &p, &env());
        assert_eq!(n.despawn_timer, 500, "EncourageDespawn(500) (:28132)");
        assert!((n.vx - 9.5).abs() < 1e-5, "the vx damp");
        assert!((n.vy - ((-2.0 + 0.1) * 0.95)).abs() < 1e-5, "the negative-vy damp");
        // A positive vy does NOT damp (and no 13 cap — the queen fold).
        let mut n2 = head();
        n2.ai[1] = 3.0;
        n2.vy = 20.0;
        style32_step(&mut n2, &w, &p, &env());
        assert_eq!(n2.vy, 20.1, "no cap outside the queen branch");
    }

    /// `:27884-27905` — the queen's hover arms: the `AngleLerp` rotation
    /// (`vx/15·0.5` eased 0.75) and the `−450·side` X offset (the band
    /// shifts to `pcx ± 100 − 450` for a right-side player).
    #[test]
    fn the_queen_hover_lerps_the_rotation_and_offsets_the_band() {
        let w = air();
        // Player centre 2440 (right of the head): side = +1 → the band is
        // [1890, 2090], so the 2040-centred head sits in the dead band.
        let p = [cand(2430.0, 1300.0)];
        let mut n = head();
        n.ai[3] = 1.0; // the mechQueen registration
        n.vx = 15.0;
        style32_step(&mut n, &w, &p, &env());
        // angle_lerp(0, 15/15*0.5, 0.75) = 0.5 * 0.75.
        assert!((n.rotation - 0.375).abs() < 1e-6, "{}", n.rotation);
        assert_eq!(n.vx, 15.0, "the offset band holds the head");
        // A player centre at 1890 (LEFT of the head) sets side = −1, so
        // the band moves to `pcx ± 100 + 450` = [2240, 2440]: the head at
        // 2040 is under it → pushed right, while the plain band
        // (`pcx ± 100`) pushes it LEFT.
        let p2 = [cand(1880.0, 1300.0)];
        let mut n2 = head();
        n2.ai[3] = 1.0;
        n2.vx = 0.0;
        style32_step(&mut n2, &w, &p2, &env());
        assert!((n2.vx - 0.1).abs() < 1e-6, "the +num477 step ({})", n2.vx);
        let mut n3 = head(); // no queen
        n3.vx = 0.0;
        style32_step(&mut n3, &w, &p2, &env());
        assert!((n3.vx + 0.1).abs() < 1e-6, "the plain band pushes left");
    }

    /// `:27827-27830` + `:6899-6914` — the queen mark is the registered
    /// latch (`mechQueen`), not `ai[3] != 0`: a Prime in slot 0 writes
    /// `ai[3] = 0.0` yet `IsMechQueenUp` is true; a non-zero `ai[3]`
    /// still re-arms the registration.
    #[test]
    fn the_slot_zero_queen_reads_the_registered_latch() {
        let w = air();
        let p = [cand(2430.0, 1300.0)];
        let mut n = head();
        n.ai[3] = 0.0; // the slot-0 spawner write
        n.mech_queen_latch = true;
        n.vx = 15.0;
        style32_step(&mut n, &w, &p, &env());
        assert!(
            (n.rotation - 0.375).abs() < 1e-6,
            "the latch keeps the queen AngleLerp ({})",
            n.rotation
        );
        let mut n2 = head();
        n2.ai[3] = 7.0; // any non-zero slot re-arms the registration
        style32_step(&mut n2, &w, &p, &env());
        assert!(n2.mech_queen_latch, "ai[3] != 0 → mechQueen = whoAmI (:27829)");
    }

    /// `:28037-28056`/`:28125-28128` — the queen's charge ×0.75 and the
    /// vy 13 cap in phase 3 (and the plain 500 drift stays outside it).
    #[test]
    fn the_queen_charge_scales_and_the_despawn_caps_13() {
        let w = air();
        let p = [cand(2300.0, 1000.0)]; // straight right of the head
        let mut n = head();
        n.ai[1] = 1.0;
        n.ai[3] = 1.0;
        style32_step(&mut n, &w, &p, &env());
        let d = (270.0f32 * 270.0 + 30.0 * 30.0).sqrt();
        assert!((n.vx - 270.0 * 1.5 / d).abs() < 1e-4, "{}", n.vx);
        // `:28037-28041` — a live Destroyer body (`npcsFoundForCheckActive
        // [135]`, the `destroyer_body_active` carrier) scales ×0.6:
        // 2 × 0.6 = 1.2.
        let mut n_body = head();
        n_body.ai[1] = 1.0;
        n_body.ai[3] = 1.0;
        n_body.destroyer_body_active = true;
        style32_step(&mut n_body, &w, &p, &env());
        assert!((n_body.vx - 270.0 * 1.2 / d).abs() < 1e-4, "{}", n_body.vx);
        assert!((n_body.vy - (-30.0) * 1.2 / d).abs() < 1e-4, "{}", n_body.vy);
        // Phase 3: the queen's cap; no EncourageDespawn(500) either.
        // The empty scan (no 125/126/134) runs the `:28110-28117` self
        // `EncourageDespawn(5)` at the C# position.
        let mut n2 = head();
        n2.ai[1] = 3.0;
        n2.ai[3] = 1.0;
        n2.vx = 10.0;
        n2.vy = 20.0;
        style32_step(&mut n2, &w, &p, &env());
        assert_eq!(n2.vy, 13.0, "the queen fall cap (:28125)");
        assert!((n2.vx - 9.5).abs() < 1e-5, "the vx damp");
        assert_eq!(n2.despawn_timer, 5, "self EncourageDespawn(5) (:28117)");
        assert_eq!(
            n2.wants_queen_handoff,
            Some(QueenHandoff::default()),
            "the empty scan still queues the hand-off for the sim"
        );
    }

    /// `:28100-28118` — the queen's phase-3 hand-off: the first live 125
    /// and 126 are queued for `EncourageDespawn(5)` and self is NOT
    /// despawned while either lives; once neither lives, the 134 slot is
    /// queued for `Transform(136)` and self takes `EncourageDespawn(5)`.
    #[test]
    fn the_queen_phase3_handoff_queues_the_sibling_writes() {
        let w = air();
        let p = [cand(1500.0, 1500.0)];
        let mut twins = head();
        twins.ai[1] = 3.0;
        twins.ai[3] = 1.0;
        twins.queen_handoff_scan = QueenHandoff {
            first_125: Some(2),
            first_126: Some(3),
            first_134: Some(4),
        };
        style32_step(&mut twins, &w, &p, &env());
        assert_eq!(
            twins.wants_queen_handoff,
            Some(QueenHandoff {
                first_125: Some(2),
                first_126: Some(3),
                first_134: None,
            }),
            "the 125/126 slots ride the request; the 134 waits (:28110)"
        );
        assert_eq!(twins.despawn_timer, -1, "self waits for the twins (:28110)");
        // Neither twin alive: the 134 is queued and self takes 5.
        let mut head_only = head();
        head_only.ai[1] = 3.0;
        head_only.ai[3] = 1.0;
        head_only.queen_handoff_scan = QueenHandoff {
            first_125: None,
            first_126: None,
            first_134: Some(4),
        };
        style32_step(&mut head_only, &w, &p, &env());
        assert_eq!(
            head_only.wants_queen_handoff,
            Some(QueenHandoff {
                first_125: None,
                first_126: None,
                first_134: Some(4),
            })
        );
        assert_eq!(head_only.despawn_timer, 5, "self EncourageDespawn(5) (:28117)");
        // The scan helper: slot order, `active` = hp > 0, per-type first.
        let mut dead = Npc::new(NpcKind::Retinazer, 0.0, 0.0, 1, 0.0);
        dead.hp = 0;
        let alive = Npc::new(NpcKind::Spazmatism, 0.0, 0.0, 1, 0.0);
        let body = Npc::new(NpcKind::TheDestroyerBody, 0.0, 0.0, 1, 0.0);
        let destroyer = Npc::new(NpcKind::TheDestroyer, 0.0, 0.0, 1, 0.0);
        let npcs = [dead, alive, body, destroyer];
        assert_eq!(
            queen_handoff_scan(&npcs),
            QueenHandoff { first_125: None, first_126: Some(1), first_134: Some(3) },
            "dead 125 skipped; a 135 body is not the 134 head"
        );
        // `npcsFoundForCheckActive[135]`: the live 135 body counts, the
        // 134 head does not.
        assert!(destroyer_body_active(&npcs), "the live 135 body counts");
        assert!(destroyer_body_active(&npcs[2..]), "body only");
        assert!(!destroyer_body_active(&npcs[3..]), "a 134 head is not 135");
        let mut dead_body = Npc::new(NpcKind::TheDestroyerBody, 0.0, 0.0, 1, 0.0);
        dead_body.hp = 0;
        assert!(!destroyer_body_active(&[dead_body]), "a dead 135 does not count");
    }

    /// `:28092-28097` — an unknown phase returns with no writes.
    #[test]
    fn an_unknown_phase_writes_nothing() {
        let w = air();
        let p = [cand(1500.0, 1500.0)];
        let mut n = head();
        n.ai[1] = 7.0;
        n.vx = 3.0;
        n.vy = 4.0;
        style32_step(&mut n, &w, &p, &env());
        assert_eq!(n.vx, 3.0);
        assert_eq!(n.vy, 4.0);
        assert_eq!(n.rotation, 0.0);
    }

    /// `:27831` — `reflectsProjectiles = false` is written every tick.
    #[test]
    fn the_tick_clears_the_reflect_flag() {
        let w = air();
        let p = [cand(1500.0, 1500.0)];
        let mut n = head();
        n.reflects_projectiles = true;
        style32_step(&mut n, &w, &p, &env());
        assert!(!n.reflects_projectiles, "reflectsProjectiles = false (:27831)");
    }

    /// `:27966-27970` — the charge tick where `ai[2]` reaches 2 queues the
    /// `Roar(0)` cue.
    #[test]
    fn the_charge_roars_when_ai2_hits_two() {
        let w = air();
        let p = [cand(2300.0, 1000.0)];
        let mut n = head();
        n.ai[1] = 1.0;
        n.ai[2] = 1.0;
        style32_step(&mut n, &w, &p, &env());
        assert_eq!(n.ai[2], 2.0);
        assert!(
            n.wants_sound
                .iter()
                .any(|s| matches!(s.cue, crate::npc::NpcSoundCue::Roar(0))),
            "the ai[2] == 2 PlaySound(15) cue (:27969)"
        );
        let mut n2 = head();
        n2.ai[1] = 1.0;
        n2.ai[2] = 2.0;
        style32_step(&mut n2, &w, &p, &env());
        assert!(n2.wants_sound.is_empty(), "no roar away from ai[2] == 2");
    }

    /// RNG by construction: the C# block has no `Main.rand` — the
    /// step takes no stream, so two identical inputs stay identical.
    #[test]
    fn the_arm_is_deterministic_without_an_rng() {
        let w = air();
        let p = [cand(1500.0, 1500.0)];
        let mut a = head();
        let mut b = head();
        for _ in 0..700 {
            style32_step(&mut a, &w, &p, &env());
            style32_step(&mut b, &w, &p, &env());
            a.x += a.vx;
            a.y += a.vy;
            b.x += b.vx;
            b.y += b.vy;
        }
        assert_eq!(a.ai, b.ai);
        assert_eq!(a.x, b.x);
        assert_eq!(a.y, b.y);
        assert_eq!(a.rotation, b.rotation);
        assert_eq!(a.wants_limbs, b.wants_limbs);
    }
}
