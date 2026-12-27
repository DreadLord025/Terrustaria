//! W4-d36 E4 item 4 — `AI_005_EaterOfSouls`' TAIL arms (`NPC.cs:51328-51416`):
//! the Moth (205) wet buoyancy (`:51328-51340`) and the Hornet family's
//! (42/176/231-235) wet buoyancy + stinger volley (`:51341-51416`, proj 55,
//! dmg `(int)(30f*scale)` for 176 / `(int)(10f*scale)` otherwise).
//!
//! Status: WIRED (the `ai_005_hover_family` rng thread landed with the E4
//! batch-2 walker completion — the live caller is `npc.rs::update_hover`
//! (reached through `ai_005_hover_family`'s `Style5Arm::Hover` arm, which
//! calls `npc.rs::hornet_stinger_ladder` for the base Hornet) — both hold the
//! live `UpdateNPCs` stream and call `style5_tail` inside `update_hover`, after `hover_dust_wet` and before the
//! flee tail (`hover_flee`), draining `out.shot` → `wants_hostile_shot` and
//! `out.sounds`/`out.sound_pitches` → `wants_sound`
//! (`NpcSoundCue::Item17Pitched`) → the sim drain).
//! The projectile-side data IS live: `projectile::STINGER` (55) carries its
//! `proj_data` row (`Projectile.cs:1405-1413`) and rides `AI_STYLE_1_RIDERS`
//! (the `flag3 = false` skip list, `Projectile.cs:56908-57000`, case 55 at
//! `:56917` — resting counter, straight flight). The sim's timed-shot list
//! (`world_sim/npcs.rs`) carries
//! the `|| kind == crate::projectile::STINGER` row for the C#'s
//! `timeLeft = 300` post-spawn override (`NPC.cs:51401`).
//!
//! ## Wiring (LANDED — `npc.rs::update_hover`, the E4 batch-2 pass)
//!
//! `update_hover` carries the `rng` parameter (the `ai_009_sphere_family`
//! signature precedent) and calls `style5_tail` inside its family kind arm
//! (the Moth + the MossHornet/231-235 variants; the base Hornet keeps the
//! landed `hornet_stinger_ladder`), after `hover_dust_wet` and before
//! `hover_flee` (the C# runs these arms at the END of `AI_005`, after the
//! collision/dust block `:51251-51315`); the frozen A/B twin
//! (`s1_d_2_the_style_axis_keeps_the_hover_behaviour`) calls the tail too,
//! so the axis-vs-kind-dispatch equivalence holds. The landed shape:
//!
//! ```ignore
//! let env = crate::npc_ai_style5::Style5TailEnv {
//!     world,
//!     players: &[crate::npc_target::session_candidate(player)],
//!     ticker: 0, // the EverLastingTicker stand-in (the zombie convention)
//!     get_good_world: world.seeds.contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY),
//!     target_is_player: true, // the port is single-player, slot 0 live
//!     target_center: player.center(),
//!     target_stealth: player.stealth,
//!     // The gate reads `players[0].item_animation` (the session
//!     // candidate's `swing_active as i32`); this field is the box-less
//!     // fallback only.
//!     target_item_animation: crate::npc_ai_style5::item_animation_ticks(
//!         player.frame_inputs.swing_anim,
//!     ),
//!     net_mode: 0, // the port is the host (the update_cave_bat convention)
//! };
//! let out = crate::npc_ai_style5::style5_tail(self, &env, rng);
//! if let Some(s) = out.shot {
//!     self.wants_hostile_shot.push((crate::projectile::STINGER, s.x, s.y, s.vx, s.vy, s.damage));
//! }
//! for ((_style, x, y), pitch) in out.sounds.into_iter().zip(out.sound_pitches) {
//!     self.wants_sound.push(NpcSoundRequest { cue: NpcSoundCue::Item17Pitched(pitch), x, y });
//! }
//! ```
//!
//! The sim's timed-shot list carries `|| kind == crate::projectile::STINGER`
//! (the QUEEN_BEE_STINGER row's shape, `world_sim/npcs.rs`'s drain) — the
//! batch-2 wiring commit's header claimed it but the hunk was missing;
//! the follow-up commit lands it (without the row the shot lives the
//! stock 3600, a 12× lifetime deviation).
//!
//! Recorded deviations (docs/research/110 §3):
//! * The port's `hover_step` integrates INSIDE the AI (the C# integrates in
//!   `UpdateCollision` AFTER the arm) — the tail's velocity writes land on
//!   the NEXT tick's integration (a one-tick lag on the wet buoyancy only;
//!   the volley reads pre-integration velocity either way, the same value).
//! * `Collision.CanHit(this, targetData)` is ported as the shared
//!   `projectile::can_hit` Manhattan walk (`Collision.cs:376-379` →
//!   `:386-478`) over the session candidate's full box, matching the
//!   base-Hornet path (`npc.rs`'s `hornet_stinger_ladder`); it is not the
//!   DDA `can_hit_line` and not a centre-point probe.
//! * The `Item17` cue's case-2 pitch roll (`Main.rand.Next(-6, 7)`,
//!   `LegacySoundPlayer.cs:632`) is consumed IN-STEP at the C# latch
//!   position (`:51358`, before the same tick's charge rolls) and returned
//!   on `Style5TailOut::sound_pitches`; the audio play itself still rides
//!   `wants_sound` → the sim's POST-TICK drain (the W-10 unicorn-tails
//!   placement). The gameplay RNG order therefore matches the C#; only the
//!   intra-tick audio emit position is deferred — the deliberate placement
//!   deviation, research/110 §3.
//!
//! ## RNG order (by construction, `Main.rand` on the UpdateNPCs stream)
//!
//! Per tick, for a 42/176/231-235 kind (the Moth's wet arm draws NOTHING):
//! 1. `:51358` — the `ai[1] == 101` latch ONLY: the Item17 case-2 pitch roll
//!    `Next(-6, 7)` (before the charge rolls, like the C#).
//! 2. `:51363` — `Next(5, 20)` (the ai[1] charge roll), ALWAYS (netMode 0).
//! 3. `:51366` — type 176 ONLY: a second `Next(5, 20)`.
//! 4. `:51370` — getGoodWorld ONLY: a third `Next(5, 20)`.
//! 5. `:51386-51387` — the fire tick ONLY (ai[1] >= 130, flag2, CanHit):
//!    `Next(-20, 21)` twice (the aim jitter, X then Y). The sign-mismatch
//!    else (`:51405-51408`) consumes NO further draw.
//! The `Item17` play (`:51358`) is the style-17 façade (`SoundID.Item17 =
//! LegacySoundStyle(2, 17)`, `SoundID.cs:448`); the drain replays its
//! pre-rolled pitch via `play_npc_item_cue_prepitched` (the style75
//! `sound_pitches` shape).
//! `TargetClosest` (the wet arms) is RNG-free (`npc_target.rs`).

#![allow(dead_code)] // the env/out fields the wiring reads; the module is live

use crate::npc::Npc;
use crate::npc_target::{target_closest, TargetCandidate};
use tr_core::{UnifiedRandom, World};

/// The tail arms' environment seam (the `Style14Env` shape): the session
/// player slice for the wet arms' `TargetClosest` and the volley's
/// `Collision.CanHit` box, the target reads for the volley's gates.
/// `target_*` mirror `GetTargetData()`'s Player arm
/// (`NPC.cs:50893-50901`, `GetTargetData` at `:6932-6943`); `target_is_player`
/// false models `NPCTargetType.None` (flag2 stays true, the stealth gate
/// skips, the fire gate's `Type != None` term fails).
pub struct Style5TailEnv<'a> {
    pub world: &'a World,
    pub players: &'a [TargetCandidate],
    /// `Main.EverLastingTicker` — 0 until the plumb (the zombie convention).
    pub ticker: u64,
    /// `Main.getGoodWorld` (`:51368`) — the FOR_THE_WORTHY seed flag.
    pub get_good_world: bool,
    /// `targetData.Type == NPCTargetType.Player` (`:50896`/`:51372`).
    pub target_is_player: bool,
    /// `targetData.Center` (`:51386-51387`).
    pub target_center: (f32, f32),
    /// `player2.stealth` (`:51375`).
    pub target_stealth: f32,
    /// `player2.itemAnimation` (`:51375`) — a TICK countdown (`:51375`), 0 =
    /// idle. **FALLBACK ONLY**: for a `target_is_player` env the tail reads
    /// `players[0].item_animation` instead — the session candidate's
    /// `swing_active as i32`, i.e. exactly `itemAnimation > 0`
    /// (`npc_target.rs:114`, `player.rs:834`) — because the C#'s `player2` and
    /// `targetData` are the same `Main.player[target]` (`:51374-51375`), and
    /// the candidate slice IS that snapshot (it also supplies the volley's
    /// `CanHit` box). This field is read only when no candidate box is
    /// carried. Feed it TICKS if you do: [`item_animation_ticks`] over the
    /// seconds seam; `frame_inputs.swing_anim` is `itemAnimation / 60`
    /// (`player.rs`), so a bare `swing_anim as i32` truncates every swing
    /// shorter than 60 ticks to 0 — the still-player read.
    pub target_item_animation: i32,
    /// `Main.netMode` (`:51361`) — the port is the host (0).
    pub net_mode: i32,
    /// A03-0061 — the live audio listener the hoisted style-17 case-2 pitch
    /// roll re-runs the `LegacySoundPlayer.cs:369-436` attenuation gate
    /// against (`crate::sound::sound_pitch_gate`); `None` = headless caller
    /// (unit tests, solo paths): the gate passes unconditionally.
    pub listener: Option<crate::sound::Listener>,
}

/// The C#'s `Player.itemAnimation` tick count from the port's SECONDS seam:
/// `frame_inputs.swing_anim` is `itemAnimation / 60` (`player.rs`), so a tick
/// count is `swing_anim * 60` (the `world_sim/projectiles.rs:428` rounding
/// convention). `i32::from(frame_inputs.swing_active)` (`player.rs:834`) is
/// the equivalent boolean form of the C# gate
/// `player2.itemAnimation == 0` (`NPC.cs:51375`); `swing_anim as i32` is NOT
/// — it truncates every swing under 60 ticks (every vanilla `useAnimation`
/// row) to 0.
///
/// The live gate does not depend on this seam any more: [`style5_tail`]
/// reads the target candidate's `item_animation` (the `swing_active` bool)
/// and only falls back to this value when the env carries no player box.
pub fn item_animation_ticks(swing_anim: f32) -> i32 {
    (swing_anim * 60.0).round() as i32
}

/// The stinger request (`NPC.cs:51399-51401`): proj 55 from `vector4` with
/// the jittered, normalized ×8 velocity, damage `(int)(30f*scale)` for 176
/// / `(int)(10f*scale)` otherwise, knockback 0, and the post-spawn
/// `timeLeft = 300` (the sim's timed-shot list owns the override —
/// `world_sim/npcs.rs`'s `STINGER` row, landed with the wiring).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StingerShot {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub damage: i32,
}

/// The arm's side effects the caller drains: the shot (at most one per
/// tick) and the legacy sound plays `(style, x, y)` in the C#'s intra-tick
/// order (the style75 `out.sounds` shape — only Item17 today: `SoundID.Item17
/// = LegacySoundStyle(2, 17)`, `SoundID.cs:448`, so the first slot is 17).
/// The case-2 pitch roll (`Main.rand.Next(-6, 7)`, `LegacySoundPlayer.cs:632`)
/// is consumed IN-STEP at the play site and rides [`Self::sound_pitches`].
#[derive(Clone, Debug, Default)]
pub struct Style5TailOut {
    pub shot: Option<StingerShot>,
    pub sounds: Vec<(i32, f32, f32)>,
    /// The case-2 pitch rolls aligned with [`Self::sounds`] (the style75
    /// `sound_pitches` shape): the caller replays each roll through
    /// `Audio::play_npc_item_cue_prepitched` instead of drawing a second
    /// `Main.rand` value in the post-tick drain.
    pub sound_pitches: Vec<i32>,
}

/// `AI_005_EaterOfSouls`' tail (`NPC.cs:51328-51416`) — one tick, for the
/// kinds the arms name (205 / 42 / 176 / 231-235; every other style-5 kind
/// is a no-op, the C#'s type gates). Refreshes `NPC.wet` first (the
/// `update_cave_bat` wrapper's `is_wet` seam, `npc.rs:22` — the C#'s
/// `Entity.wet` is the same-tick liquid overlap).
pub fn style5_tail(npc: &mut Npc, env: &Style5TailEnv<'_>, rng: &mut UnifiedRandom) -> Style5TailOut {
    let mut out = Style5TailOut::default();
    let t = npc.kind.cs_id() as i32;
    let (w, h) = npc.size();
    npc.wet = crate::npc::is_wet(env.world, npc.x, npc.y, w, h);
    // `:51328-51340` — the Moth's own wet arm (205 is NOT in the 42/176
    // group below; the two blocks are independent `if`s in the C#).
    if t == 205 && npc.wet {
        wet_buoyancy(npc);
        target_closest(npc, env.world, env.players, true, 5, env.ticker);
    }
    // `:51341` — the Hornet family's group gate.
    if !(t == 42 || t == 176 || (231..=235).contains(&t)) {
        return out;
    }
    // `:51343-51355` — the group's wet arm (the Moth's shape verbatim).
    // Type 42 is owned by the live caller `npc.rs::update_hover`:
    // `hover_dust_wet` runs `HoverParams::HORNET`'s `HoverWet::Hornet`
    // buoyancy (`npc_ai.rs:1558-1567`) and the wrapper's own
    // `if self.wet { target_closest(..) }` re-pick before calling
    // `hornet_stinger_ladder` -> `style5_tail`. Skipping the arm here keeps
    // the C# single application (`NPC.cs:51343-51355`) instead of applying
    // the buoyancy twice (vy=2: C# 1.4, double 0.83). Types 176/231-235
    // keep the arm: their caller `HoverParams` carry `HoverWet::None`.
    if npc.wet && t != 42 {
        wet_buoyancy(npc);
        target_closest(npc, env.world, env.players, true, 5, env.ticker);
    }
    // `:51356-51360` — the fire latch: the PREVIOUS tick's shot plays
    // Item17 (`SoundEngine.PlaySound(SoundID.Item17, position)`, `:51358`)
    // at the CURRENT position, then clears the sentinel. The play's case-2
    // pitch roll `Main.rand.Next(-6, 7)` (`LegacySoundPlayer.cs:632`) is
    // consumed HERE, before the same tick's charge rolls (`:51363-51371`),
    // and returned on `sound_pitches` for the drain's prepitched replay
    // (the style75 `sound_pitches` shape).
    if npc.ai[1] == 101.0 {
        // A03-0061 / `LegacySoundPlayer.cs:369-436` + `:632`: the
        // attenuation gate runs BEFORE the case-2 pitch draw — a refused
        // play consumes no `Main.rand` value and queues no cue.
        if crate::sound::sound_pitch_gate(2, npc.x, npc.y, env.listener) {
            out.sounds.push((17, npc.x, npc.y));
            out.sound_pitches.push(rng.next_range(-6, 7));
        }
        npc.ai[1] = 0.0;
    }
    // `:51361` — the dedicated server never charges (the port is host).
    if env.net_mode == 1 {
        return out;
    }
    // `:51363-51371` — the charge rolls, in the C#'s order: one for the
    // family, a SECOND for 176, a THIRD for getGoodWorld. Each is
    // `Next(5, 20) * 0.1f * scale` (0.5..1.9 at the 1f default scale).
    npc.ai[1] += rng.next_range(5, 20) as f32 * 0.1 * npc.scale;
    if t == 176 {
        npc.ai[1] += rng.next_range(5, 20) as f32 * 0.1 * npc.scale;
    }
    if env.get_good_world {
        npc.ai[1] += rng.next_range(5, 20) as f32 * 0.1 * npc.scale;
    }
    // `:51372-51379` — a still, unstealthed player suppresses the charge.
    // The C# reads `player2 = Main.player[target]` (`:51374`) and its
    // `itemAnimation` (`:51375`); the env's `players` slice is that same
    // `Main.player[target]` snapshot (it supplies the volley's `CanHit` box
    // below), and its `item_animation` field is already the TICK/boolean
    // form (`swing_active as i32`, `npc_target.rs`). Reading the candidate
    // FIRST keeps the gate on the C# semantics even when a caller hands the
    // seconds seam (the live `npc.rs` caller's `swing_anim as i32`, which
    // truncates every sub-60-tick swing to 0 — a swinging player would read
    // as idle and the family would never charge). `target_item_animation`
    // stays the fallback for an env with no candidate box.
    let target_item_animation = env
        .players
        .first()
        .map_or(env.target_item_animation, |p| p.item_animation);
    if env.target_is_player && env.target_stealth == 0.0 && target_item_animation == 0 {
        npc.ai[1] = 0.0;
    }
    if npc.ai[1] < 130.0 {
        return out;
    }
    // `:51380-51382` — `((targetData.Type != None) & flag2) && CanHit`.
    // flag2 is `AI_GlobalFiringDistanceCheck(Center, player.Center)` for a
    // Player target (`:50897`), the init `true` otherwise (`:50895`).
    let flag2 = if env.target_is_player {
        crate::npc_ai_bat::global_firing_distance_check(npc.center(), env.target_center)
    } else {
        true
    };
    let (tcx, tcy) = env.target_center;
    // `Collision.CanHit(this, targetData)` (`Collision.cs:376-379`) forwards to
    // the Manhattan `CanHit(Point…)` walk (`:386-478`), over the target's full
    // `Position`/`Width`/`Height` box (`NPCAimedTarget`'s Player arm) — NOT the
    // DDA `CanHitLine` and not a centre-point probe. The session candidate is
    // the env's `target_center` source (single-player: slot 0 is the live
    // player), so its box is the `targetData` box.
    let can_hit = if env.target_is_player {
        match env.players.first() {
            Some(p) => crate::projectile::can_hit(
                env.world,
                npc.x,
                npc.y,
                w,
                h,
                p.x,
                p.y,
                p.width as f32,
                p.height as f32,
            ),
            // No box carried: `Center = Position + Size/2`, so the full-box
            // start cell is the same tile the centre point lands on.
            None => crate::projectile::can_hit(env.world, npc.x, npc.y, w, h, tcx, tcy, 0.0, 0.0),
        }
    } else {
        // `targetData.Type == None`: the gate's `Type != None` term already
        // fails, and there is no target box to probe.
        false
    };
    if !(env.target_is_player && flag2 && can_hit) {
        npc.ai[1] = 0.0;
        return out;
    }
    // `:51384-51387` — vector4: the centre-X, the INTEGER half-height Y
    // (`(float)(base.height / 2)` — Entity.height is int, the 155/329
    // hop-over's integer-half convention, `NPC.cs:62560`).
    let num19 = 8.0f32;
    let sx = npc.x + w * 0.5;
    let sy = npc.y + (h as i32 / 2) as f32;
    let mut num20 = tcx - sx + rng.next_range(-20, 21) as f32;
    let mut num21 = tcy - sy + rng.next_range(-20, 21) as f32;
    // `:51388-51408` — the shot only leaves on the side the NPC is already
    // rolling toward; the mismatch else (`:51405-51408`) resets the charge
    // (no further draw).
    if !((num20 < 0.0 && npc.vx < 0.0) || (num20 > 0.0 && npc.vx > 0.0)) {
        npc.ai[1] = 0.0;
        return out;
    }
    let num22 = num19 / (num20 * num20 + num21 * num21).sqrt();
    num20 *= num22;
    num21 *= num22;
    // `:51394-51398` — `(int)(10f * scale)`, the 176 row `(int)(30f*scale)`.
    let damage = if t == 176 {
        (30.0 * npc.scale) as i32
    } else {
        (10.0 * npc.scale) as i32
    };
    // `:51399-51403` — NewProjectile(55, dmg, 0f, Main.myPlayer) +
    // timeLeft = 300 (the sim's timed list) + the 101 latch + netUpdate.
    out.shot = Some(StingerShot { x: sx, y: sy, vx: num20, vy: num21, damage });
    npc.ai[1] = 101.0;
    npc.net_update = true;
    out
}

/// The shared wet buoyancy (`NPC.cs:51330-51338` = `:51345-51353`): a
/// falling velocity damps ×0.95, then −0.5 lift, clamped at −4.
fn wet_buoyancy(npc: &mut Npc) {
    if npc.vy > 0.0 {
        npc.vy *= 0.95;
    }
    npc.vy -= 0.5;
    if npc.vy < -4.0 {
        npc.vy = -4.0;
    }
}

// =====================================================================
// Witness tests — WRITTEN, NOT RUN (code-only mode: no cargo/rustc).
// Every assertion pins a constant or an RNG position to its C# literal.
// =====================================================================
#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc::NpcKind;

    fn air() -> World {
        World::new("t".into(), 200, 120)
    }

    /// The session candidate mid-swing: `item_animation` is the
    /// `swing_active as i32` tick/boolean form (`npc_target.rs`), which the
    /// tail's still-player gate reads (`NPC.cs:51375`).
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
            item_animation: 1,
            npc_type_no_aggro: false,
            tank_pet: None,
        }
    }

    /// The same candidate with `itemAnimation == 0` (idle).
    fn cand_idle(x: f32, y: f32) -> TargetCandidate {
        TargetCandidate {
            item_animation: 0,
            ..cand(x, y)
        }
    }

    /// An env whose player is mid-swing (the stealth gate OFF — the charge
    /// accumulates) at the given centre, in range and in the open.
    fn env<'a>(w: &'a World, players: &'a [TargetCandidate], center: (f32, f32)) -> Style5TailEnv<'a> {
        Style5TailEnv {
            world: w,
            players,
            ticker: 0,
            get_good_world: false,
            target_is_player: true,
            target_center: center,
            target_stealth: 0.0,
            target_item_animation: 1,
            net_mode: 0,
            listener: None,
        }
    }

    /// A03-0061 — the Item17 latch cue's case-2 pitch roll (`Next(-6, 7)`,
    /// `LegacySoundPlayer.cs:632`) is paid only when the `:369-436`
    /// attenuation gate passes: a muted/far listener consumes NO draw and
    /// queues no sound (the reset `ai[1] = 0` still runs, `NPC.cs:51359`).
    #[test]
    fn a03_0061_style5_item17_pitch_respects_the_attenuation_gate() {
        let w = air();
        let players = [cand(1600.0, 1000.0)];
        let center = (1610.0, 1021.0);
        let base = crate::sound::Listener {
            camera_center: (800.0, 600.0),
            sound_volume: 1.0,
            ambient_volume: 1.0,
            quiet_ambient_sounds: false,
            game_menu: false,
            generating_or_loading: false,
            server: false,
        };
        // Far camera (>= 2500 px): the play is refused, no pitch draw.
        let mut far = env(&w, &players, center);
        // netMode 1 returns before the charge roll, so the whole stream is
        // untouched by the refused cue.
        far.net_mode = 1;
        far.listener = Some(crate::sound::Listener {
            camera_center: (100000.0, 100000.0),
            ..base
        });
        let mut rng = UnifiedRandom::new(5);
        let mirror = rng.clone();
        let mut n = Npc::new(NpcKind::MossHornet, 800.0, 600.0, 1, 0.0);
        n.ai[1] = 101.0;
        let out = style5_tail(&mut n, &far, &mut rng);
        assert!(out.sounds.is_empty(), "refused play queues no cue");
        assert!(out.sound_pitches.is_empty(), "refused play queues no pitch");
        assert_eq!(n.ai[1], 0.0, "the latch still clears (:51359)");
        assert_eq!(rng, mirror, "refused Item17 consumes no Main.rand draw");
        // Muted (soundVolume == 0): same refusal.
        let mut muted = env(&w, &players, center);
        muted.net_mode = 1;
        muted.listener = Some(crate::sound::Listener {
            sound_volume: 0.0,
            ..base
        });
        let mut rng2 = UnifiedRandom::new(5);
        let mirror2 = rng2.clone();
        let mut n2 = Npc::new(NpcKind::MossHornet, 800.0, 600.0, 1, 0.0);
        n2.ai[1] = 101.0;
        let out2 = style5_tail(&mut n2, &muted, &mut rng2);
        assert!(out2.sounds.is_empty() && out2.sound_pitches.is_empty());
        assert_eq!(rng2, mirror2, "muted Item17 consumes no draw");
        // In range + audible: the pitch roll is the first draw.
        let mut near = env(&w, &players, center);
        near.net_mode = 1;
        near.listener = Some(base);
        let mut rng3 = UnifiedRandom::new(5);
        let mut oracle = rng3.clone();
        let pitch = oracle.next_range(-6, 7);
        let mut n3 = Npc::new(NpcKind::MossHornet, 800.0, 600.0, 1, 0.0);
        n3.ai[1] = 101.0;
        let out3 = style5_tail(&mut n3, &near, &mut rng3);
        assert_eq!(out3.sounds, vec![(17, 800.0, 600.0)]);
        assert_eq!(out3.sound_pitches, vec![pitch]);
        assert_eq!(rng3, oracle);
    }

    /// The Moth wet arm (`NPC.cs:51328-51340`): ×0.95 on the fall, −0.5
    /// lift, the −4 clamp; the dry tick is a no-op; NO rand draw.
    #[test]
    fn w4_d36_the_moth_wet_arm_pins_the_buoyancy_constants() {
        let w = air();
        let players = [cand(1600.0, 1000.0)];
        let e = env(&w, &players, (1610.0, 1021.0));
        let mut rng = UnifiedRandom::new(7);
        let mirror = rng.clone();
        let mut m = Npc::new(NpcKind::Moth, 800.0, 600.0, 1, 0.0);
        // The dry tick: no velocity write (is_wet false on the air world).
        m.vy = 2.0;
        let out = style5_tail(&mut m, &e, &mut rng);
        assert_eq!(m.vy, 2.0, "the dry Moth keeps its velocity");
        assert!(out.shot.is_none() && out.sounds.is_empty());
        // The wet CONSTANTS pin (the C# arm's three writes) — the wrapper's
        // is_wet refresh is the cave-bat seam's shape, pinned there.
        let mut n = Npc::new(NpcKind::Moth, 800.0, 600.0, 1, 0.0);
        n.vy = 2.0;
        wet_buoyancy(&mut n);
        assert!((n.vy - 1.4).abs() < 1e-6, "2 × 0.95 − 0.5 = 1.4 (:51332-51334)");
        n.vy = -3.9;
        wet_buoyancy(&mut n);
        assert_eq!(n.vy, -4.0, "the −4 clamp (:51335-51338)");
        n.vy = -0.2;
        wet_buoyancy(&mut n);
        assert!((n.vy - (-0.7)).abs() < 1e-6, "a rise takes no ×0.95 (:51330)");
        assert_eq!(rng, mirror, "the Moth arm draws NOTHING");
    }

    /// The charge rolls' ORDER and COUNT (`NPC.cs:51363-51371`): 42 draws
    /// ONE Next(5,20), 176 draws TWO, getGoodWorld adds a THIRD — the
    /// mirrored-oracle stream-position method (the rng derives PartialEq).
    #[test]
    fn w4_d36_the_charge_rolls_match_the_csharp_order() {
        let w = air();
        let players = [cand(1600.0, 1000.0)];
        let center = (1610.0, 1021.0);
        for (kind, rolls, ftw) in [
            (NpcKind::Hornet, 1, false),
            (NpcKind::MossHornet, 2, false),
            (NpcKind::MossHornet, 3, true),
        ] {
            let mut e = env(&w, &players, center);
            e.get_good_world = ftw;
            let mut rng = UnifiedRandom::new(11);
            let mut oracle = rng.clone();
            let mut n = Npc::new(kind, 800.0, 600.0, 1, 0.0);
            n.vx = 1.0;
            let mut expected = 0.0f32;
            for _ in 0..rolls {
                expected += oracle.next_range(5, 20) as f32 * 0.1 * n.scale;
            }
            style5_tail(&mut n, &e, &mut rng);
            assert_eq!(rng, oracle, "{kind:?} ftw={ftw}: exactly {rolls} charge draws");
            assert!((n.ai[1] - expected).abs() < 1e-4, "{kind:?}: the ai[1] charge sum");
        }
    }

    /// The still-player suppression (`NPC.cs:51372-51379`): stealth 0 AND
    /// itemAnimation 0 zeroes the charge AFTER the rolls (the draws still
    /// run — the C#'s order). The gate reads the CANDIDATE's
    /// `item_animation` (the `Main.player[target]` snapshot, `:51374`), so a
    /// stale `target_item_animation` cannot keep a still player's charge
    /// alive.
    #[test]
    fn w4_d36_the_still_player_suppresses_the_charge() {
        let w = air();
        let players = [cand_idle(1600.0, 1000.0)];
        let mut e = env(&w, &players, (1610.0, 1021.0));
        // The fallback field says "mid-swing": the candidate still wins.
        e.target_item_animation = item_animation_ticks(0.9);
        let mut rng = UnifiedRandom::new(3);
        let mut oracle = rng.clone();
        let mut n = Npc::new(NpcKind::MossHornet, 800.0, 600.0, 1, 0.0);
        n.ai[1] = 120.0;
        style5_tail(&mut n, &e, &mut rng);
        assert_eq!(n.ai[1], 0.0, "the still player zeroes ai[1] (:51377)");
        oracle.next_range(5, 20);
        oracle.next_range(5, 20);
        assert_eq!(rng, oracle, "the suppression runs AFTER both rolls");
        // A stealthed player does NOT suppress.
        e.target_stealth = 1.0;
        let mut n2 = Npc::new(NpcKind::MossHornet, 800.0, 600.0, 1, 0.0);
        n2.ai[1] = 120.0;
        style5_tail(&mut n2, &e, &mut rng);
        assert!(n2.ai[1] > 120.0, "stealth keeps the charge (:51375)");
    }

    /// The tick seam (`NPC.cs:51372-51379`): the gate reads `itemAnimation`
    /// as a TICK countdown, so the port's SECONDS form must be converted —
    /// `swing_anim as i32` truncates every swing under 60 ticks to 0 and the
    /// family would read a swinging player as idle (never charging). The live
    /// path no longer depends on that conversion: the gate reads the session
    /// candidate's `item_animation` (`Main.player[target]`, `:51374`), and the
    /// env field is only the box-less fallback.
    #[test]
    fn w4_d36_the_item_animation_gate_reads_ticks_not_seconds() {
        assert_eq!(item_animation_ticks(0.0), 0, "idle = itemAnimation 0");
        assert_eq!(item_animation_ticks(0.2), 12, "a 12-tick swing (:51375)");
        assert_eq!(
            item_animation_ticks(1.0 / 60.0),
            1,
            "the shortest swing is 1 tick, not 0"
        );
        assert_eq!(0.2f32 as i32, 0, "the raw seconds cast reads as idle");
        // A mid-swing candidate keeps the charge even when the caller hands
        // the gate the truncated seconds value (`0.2 as i32 == 0`): the
        // candidate's own `itemAnimation` is the C#'s read.
        let w = air();
        let players = [cand(1600.0, 1000.0)];
        let mut e = env(&w, &players, (1610.0, 1021.0));
        e.target_item_animation = 0.2f32 as i32;
        let mut rng = UnifiedRandom::new(4);
        let mut n = Npc::new(NpcKind::Hornet, 800.0, 600.0, 1, 0.0);
        n.ai[1] = 120.0;
        style5_tail(&mut n, &e, &mut rng);
        assert!(
            n.ai[1] > 120.0,
            "the candidate's mid-swing beats the seconds cast (:51372)"
        );
        // An idle candidate suppresses, whatever the fallback field says.
        let idle = [cand_idle(1600.0, 1000.0)];
        let mut e_idle = env(&w, &idle, (1610.0, 1021.0));
        e_idle.target_item_animation = item_animation_ticks(0.2);
        let mut n_idle = Npc::new(NpcKind::Hornet, 800.0, 600.0, 1, 0.0);
        n_idle.ai[1] = 120.0;
        style5_tail(&mut n_idle, &e_idle, &mut rng);
        assert_eq!(n_idle.ai[1], 0.0, "an idle candidate suppresses (:51375)");
        // No candidate box (the fallback): the field is read as TICKS.
        let none: [TargetCandidate; 0] = [];
        let mut e_fb = env(&w, &none, (1610.0, 1021.0));
        e_fb.target_item_animation = item_animation_ticks(0.2);
        let mut n_fb = Npc::new(NpcKind::Hornet, 800.0, 600.0, 1, 0.0);
        n_fb.ai[1] = 120.0;
        style5_tail(&mut n_fb, &e_fb, &mut rng);
        assert!(
            n_fb.ai[1] > 120.0,
            "the box-less fallback reads the converted tick count"
        );
    }

    /// The fire tick (`NPC.cs:51380-51403`): at ai[1] >= 130 with the
    /// target in range, in the open and on the rolling side, the shot
    /// leaves at the normalized ×8 velocity, damage 30 (176) / 10 (42),
    /// from the INTEGER-half-height anchor; ai[1] latches 101 + netUpdate.
    /// The NEXT tick plays Item17 and clears the latch (`:51356-51360`).
    #[test]
    fn w4_d36_the_fire_tick_pins_the_shot_and_the_latch() {
        let w = air();
        let players = [cand(1600.0, 1000.0)];
        let center = (1610.0, 1021.0);
        let e = env(&w, &players, center);
        for (kind, dmg) in [(NpcKind::MossHornet, 30), (NpcKind::Hornet, 10)] {
            let mut rng = UnifiedRandom::new(5);
            let mut oracle = rng.clone();
            let mut n = Npc::new(kind, 800.0, 600.0, 1, 0.0);
            let (nw, nh) = n.size();
            n.vx = 2.0; // rolling right, the target is right
            n.ai[1] = 129.9;
            // The oracle: the charge roll(s), then the two aim jitters.
            let charge = oracle.next_range(5, 20) as f32 * 0.1;
            let charge2 = if kind == NpcKind::MossHornet {
                oracle.next_range(5, 20) as f32 * 0.1
            } else {
                0.0
            };
            assert!(129.9 + charge + charge2 >= 130.0, "the minimum roll fires");
            let jx = oracle.next_range(-20, 21) as f32;
            let jy = oracle.next_range(-20, 21) as f32;
            let out = style5_tail(&mut n, &e, &mut rng);
            assert_eq!(rng, oracle, "{kind:?}: charge + 2 jitter draws, in order");
            let s = out.shot.expect("the fire tick shoots");
            let sx = 800.0 + nw * 0.5;
            let sy = 600.0 + (nh as i32 / 2) as f32;
            assert_eq!((s.x, s.y), (sx, sy), "the integer-half anchor (:51385)");
            let (mut dx, mut dy) = (center.0 - sx + jx, center.1 - sy + jy);
            let f = 8.0 / (dx * dx + dy * dy).sqrt();
            dx *= f;
            dy *= f;
            assert!((s.vx - dx).abs() < 1e-4 && (s.vy - dy).abs() < 1e-4, "the ×8 normalize");
            assert_eq!(s.damage, dmg, "the (int)(30f/10f × scale) row (:51394-51398)");
            assert_eq!(n.ai[1], 101.0, "the fire latch (:51402)");
            assert!(n.net_update, "netUpdate (:51403)");
            // The next tick: Item17 at the position, the latch clears, the
            // charge rolls run again (the C#'s order: cue BEFORE the rolls).
            // The style-17 case-2 pitch roll (`Next(-6, 7)`) is the FIRST
            // draw of the tick, before the charge rolls.
            let mut pitch_oracle = rng.clone();
            let pitch = pitch_oracle.next_range(-6, 7);
            let out2 = style5_tail(&mut n, &e, &mut rng);
            assert_eq!(out2.sounds, vec![(17, n.x, n.y)], "the Item17 cue (:51358)");
            assert_eq!(out2.sound_pitches, vec![pitch], "the case-2 pitch roll rolls FIRST (:51358)");
            assert!(out2.shot.is_none(), "one shot per charge cycle");
            assert!(n.ai[1] < 130.0, "the latch cleared then re-charged (:51359)");
        }
    }

    /// The sign-mismatch else (`NPC.cs:51405-51408`): the aim jitter is
    /// drawn (both axes) but the shot aborts and the charge resets — NO
    /// further draw. The out-of-range gate (`:51380-51382`) resets WITHOUT the
    /// jitter draws.
    #[test]
    fn w4_d36_the_abort_gates_pin_their_draw_counts() {
        let w = air();
        let players = [cand(1600.0, 1000.0)];
        let e = env(&w, &players, (1610.0, 1021.0));
        // Rolling LEFT while the target is right: the mismatch aborts.
        let mut rng = UnifiedRandom::new(9);
        let mut oracle = rng.clone();
        let mut n = Npc::new(NpcKind::MossHornet, 800.0, 600.0, 1, 0.0);
        n.vx = -2.0;
        n.ai[1] = 131.0;
        let out = style5_tail(&mut n, &e, &mut rng);
        assert!(out.shot.is_none(), "the mismatch shoots nothing");
        assert_eq!(n.ai[1], 0.0, "the mismatch resets (:51407)");
        oracle.next_range(5, 20);
        oracle.next_range(5, 20);
        oracle.next_range(-20, 21);
        oracle.next_range(-20, 21);
        assert_eq!(rng, oracle, "the jitters ARE drawn before the abort");
        // The far target: flag2 false — the reset precedes the jitters.
        let far = env(&w, &players, (800.0 + 3000.0, 600.0));
        let mut rng2 = UnifiedRandom::new(9);
        let mut oracle2 = rng2.clone();
        let mut n2 = Npc::new(NpcKind::MossHornet, 800.0, 600.0, 1, 0.0);
        n2.vx = 2.0;
        n2.ai[1] = 131.0;
        let out2 = style5_tail(&mut n2, &far, &mut rng2);
        assert!(out2.shot.is_none() && n2.ai[1] == 0.0, "the range gate resets");
        oracle2.next_range(5, 20);
        oracle2.next_range(5, 20);
        assert_eq!(rng2, oracle2, "NO jitter draws on the range abort (:51382)");
    }

    /// The dedicated-server gate (`NPC.cs:51361`): netMode 1 returns after
    /// the latch cue, BEFORE any charge roll.
    #[test]
    fn w4_d36_the_server_gate_skips_the_charge() {
        let w = air();
        let players = [cand(1600.0, 1000.0)];
        let mut e = env(&w, &players, (1610.0, 1021.0));
        e.net_mode = 1;
        let mut rng = UnifiedRandom::new(2);
        let mut mirror = rng.clone();
        let pitch = mirror.next_range(-6, 7);
        let mut n = Npc::new(NpcKind::MossHornet, 800.0, 600.0, 1, 0.0);
        n.ai[1] = 101.0;
        let out = style5_tail(&mut n, &e, &mut rng);
        assert_eq!(out.sounds, vec![(17, 800.0, 600.0)], "the latch cue still plays");
        assert_eq!(out.sound_pitches, vec![pitch], "the latch pitch draws before the netMode gate (:51358)");
        assert_eq!(n.ai[1], 0.0);
        assert_eq!(rng, mirror, "netMode 1 draws ONLY the latch pitch (:51361)");
    }

    /// The projectile-side infrastructure pins: the 55 row
    /// (`Projectile.cs:1405-1413` — 10x10, aiStyle 1, penetrate −1,
    /// tileCollide, the stock 3600 life the sim's timed list overrides to
    /// 300, `NPC.cs:51401`) and the rider membership (the `flag3 = false`
    /// skip list, `Projectile.cs:56908-57000`, case 55 at `:56917`).
    #[test]
    fn w4_d36_the_stinger_row_matches_the_csharp_defaults() {
        let d = crate::projectile::proj_data(crate::projectile::STINGER)
            .expect("the Stinger row");
        assert_eq!((d.w, d.h), (10.0, 10.0), "the 10x10 box (:1377-1378)");
        assert_eq!(d.ai_style, 1, "aiStyle 1 (:1381)");
        assert_eq!(d.penetrate, -1, "penetrate −1 (:1380)");
        assert!(d.tile_collide, "tileCollide (:1382)");
        assert_eq!(crate::projectile::STINGER, 55, "ProjectileID.Stinger");
    }

    /// Audit 3 c1118 — type 42's wet buoyancy (and the wet TargetClosest
    /// re-pick) runs ONCE per tick. The live caller `npc.rs::update_hover`
    /// owns them for the Hornet (`hover_dust_wet` with `HoverParams::HORNET`
    /// -> `HoverWet::Hornet`, `npc_ai.rs:1558-1567`, plus the wrapper's
    /// `if self.wet { target_closest(..) }` before `hornet_stinger_ladder`),
    /// matching `NPC.cs:51343-51355`; `style5_tail` must not apply them a
    /// second time. Types 176/231-235 keep the arm here (their `HoverParams`
    /// have `HoverWet::None`).
    #[test]
    fn audit3_c1118_the_hornet_wet_buoyancy_runs_once_per_tick() {
        let mut w = air();
        // Fill the cells around (800, 600) with water so both boxes wet.
        for ty in 30..=45 {
            for tx in 40..=60 {
                let i = w.index(tx, ty);
                w.tiles[i].liquid = 255;
            }
        }
        let players = [cand(780.0, 580.0)];
        let e = env(&w, &players, (790.0, 601.0));
        // The Hornet: the caller already applied the buoyancy once
        // (2 -> 2*0.95 - 0.5 = 1.4); the tail must leave it alone (a
        // second application would give 1.4*0.95 - 0.5 = 0.83) and not
        // duplicate the re-pick (`target` stays 255).
        let mut h = Npc::new(NpcKind::Hornet, 800.0, 600.0, 1, 0.0);
        h.vy = 1.4;
        h.target = 255;
        let mut rng = UnifiedRandom::new(7);
        let out = style5_tail(&mut h, &e, &mut rng);
        assert!(h.wet, "the filled cells make the Hornet wet");
        assert!(
            (h.vy - 1.4).abs() < 1e-6,
            "the tail must not re-apply the Hornet buoyancy; got {}",
            h.vy
        );
        assert_eq!(h.target, 255, "the caller's wet re-pick is not duplicated");
        assert!(out.shot.is_none());
        // The Moss Hornet (176) has HoverWet::None in its caller params, so
        // the tail still owns its wet arm: 2 -> 1.4 and the re-pick commits.
        let mut m = Npc::new(NpcKind::MossHornet, 800.0, 600.0, 1, 0.0);
        m.vy = 2.0;
        m.target = 255;
        let mut rng2 = UnifiedRandom::new(7);
        let _ = style5_tail(&mut m, &e, &mut rng2);
        assert!(m.wet, "the filled cells make the Moss Hornet wet");
        assert!(
            (m.vy - 1.4).abs() < 1e-6,
            "176 keeps the tail wet arm (:51345-51353); got {}",
            m.vy
        );
        assert_eq!(m.target, 0, "176 re-picks in the tail (:51354)");
    }
}
