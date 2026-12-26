//! The aiStyle-70 family — the Detonating Bubble (`NPC.AI()`'s
//! `else if (this.aiStyle == 70)` arm, `NPC.cs:35247-35320`). S1-D-3,
//! aiStyle-70 round, CODE-ONLY MODE (no compiler invoked; the witness
//! tests below are written, not run).
//!
//! ## Family identity (verified from the C#)
//!
//! Exactly ONE `SetDefaults` row sets `aiStyle = 70` in `NPC.cs`: the
//! Detonating Bubble 371 (`NPCID.DetonatingBubble`, `ID/NPCID.cs:11813`,
//! row `NPC.cs:13759-13773`). The arm has NO per-type branch — it is a
//! single-kind machine. (`Projectile.cs:4896`'s `aiStyle = 70` is the
//! Flairon Bubble PROJECTILE, a different system, ported as
//! `projectile.rs::ai_flairon_bubble` since S1-D-4b-1 — NOT touched
//! here.) The bubble is Duke Fishron's hazard: spawned from
//! `AI_069_DukeFishron`'s phase 3 (`NPC.cs:49825-49833`, target left 255) and
//! phase 7 (`:50050-50068`, target + velocity preset and `ai[3]` rolled
//! AT THE SPAWN SITE with `Next(80, 121)` — see the RNG section).
//!
//! The machine: a wind-blown homing bubble. On the first tick
//! (`target == 255`) it picks a target, rolls its scale `ai[3]` in
//! [0.80, 1.20] and its launch speed in [11, 17.66], and launches at the
//! player with a ±100-px jitter (`:35249-35256`). Every tick it blends
//! its velocity toward the target 40:20 (`:35257-35258`), copies
//! `ai[3]` to `scale`, pins `alpha` to 50 (the `-= 30` + `< 50` clamp
//! are DEAD — the unconditional `alpha = 50` follows, `:35260-35265`),
//! then blends in the wind and a per-axis jitter 50:1 (`:35266-35267`)
//! and dampens a fall by 0.04 (`:35268-35271`). The fuse: while
//! `ai[0] == 0` a 40-px-expanded box scan arms the detonation when any
//! live player intersects (`:35272-35291`), else `ai[1]` counts up to
//! 150 (`:35292-35300`); once `ai[0] == 1`, `ai[1]` counts down from 4
//! and at 0 the bubble dies — `life = 0`, `HitEffect()`,
//! `active = false`, EARLY RETURN (`:35301-35311`). While `justHit` or
//! detonating it becomes unhittable and grows to a 100×100 box placed at its
//! old top-left minus (50, 50), with `EncourageDespawn(3)` (`:35312-35319`).
//! A STRUCK bubble dies on the strike tick: `checkDead`'s 371 arm
//! (`:79002-79007`) re-arms `ai[0] = 1`/`ai[1] = 4` and
//! `PrepareForDeathAnimation` (`:78988-78994`) restores full life, but the
//! arm has NO `return`: the shared death tail (DeathSound NPCDeath3,
//! NPCLoot, `active = false`) runs and deactivates the slot in the same
//! call — no surviving 4-tick fuse after a strike.
//!
//! ## RNG order (by construction)
//!
//! [`ai_style70`] takes the `Main.rand` analogue and draws, in C#
//! order:
//! 1. ONLY when `target == 255` (`:35249`): `TargetClosest()` FIRST
//!    (RNG-free — `NPC.cs:78605-78619`, the `npc_target.rs` port), then
//!    `Next(80, 121)` (`:35252`, the scale), `Next(165, 265)` (`:35253`,
//!    the speed), `Next(-100, 101)` X then `Next(-100, 101)` Y
//!    (`:35254`, the jitter — C# evaluates the `Vector2` ctor arguments
//!    left to right). FOUR draws, then `netUpdate = true`.
//!    Short-circuit gate: the phase-7 Fishron spawn presets `target`
//!    and `ai[3]` (`:50062-50066`, its OWN `Next(80, 121)` at the spawn
//!    site), so those bubbles never run this block — the four draws
//!    never happen for them.
//! 2. EVERY tick, including the detonation tick (the draws precede the
//!    state machine and its early return): `Next(-10, 11)` for the wind
//!    X blend (`:35266`), then `Next(-10, 11)` for the Y blend
//!    (`:35267`). TWO draws.
//!
//! Everything else in the family's per-tick path is RNG-free:
//! `EncourageDespawn` (`NPC.cs:7283-7290`), the box scan, the fuse, the
//! grow arm, `checkDead`/`PrepareForDeathAnimation`
//! (`:78988-79007` — `SetStrikePhaseChange` `:91951-91957` is
//! `netMode == 1`-only, inert in single-player), and
//! `UpdateNPC_CastLights` has NO arm covering 371 (the light arms are
//! 160 / 254..261+634/635 / 209 / …, `:93610-93693`) — the bubble
//! lights nothing and draws nothing there.
//!
//! The detonation's `HitEffect()` (`:35307`, defaults hitDirection 0,
//! dmg 10.0) reaches the 371 arm (`NPC.cs:85340-85368`): the
//! unconditional sound cue `PlaySound(4, (int)position.X,
//! (int)position.Y, 3)` (`:85342` — `SoundID.NPCDeath3`; queued by
//! `Npc::capture_hit_dust` as `NpcSoundCue::NpcDeath(3)` on every
//! landed strike, and played by the death pass's `death_cue` on the
//! fuse detonation) and, only when `life <= 0`, a 60-dust type-212
//! burst. [`bubble_hit_effect_plan`] is the branch/sound plan seam
//! (no RNG parameter, no draws); the dust half is ported in
//! `npc_hit_effect_c.rs::detonating_bubble_death`, so the plan itself
//! leaves the `Main.rand` stream untouched. The arm's per-dust draw
//! order is: `NextDouble()`
//! then `Next(24, 41)` (`:85349` — the `vector18` pair is DEAD CODE,
//! computed and never read, but the draws HAPPEN), the `Dust.NewDust`
//! internals (`:85350`), `Next(45, 91)` only for dusts 30..59
//! (`:85354-85361`), and `NextDouble()` for the HSL hue (`:85362`).
//! The generic `HitEffect` prologue is inert for 371 (no townNPC, no
//! daybreak, none of the 686/690/594/661 types) and the final
//! else-chain returns at `:91073-91075` (`type != 156`) — no generic
//! dust either.
//!
//! ## Wiring seams (deferred — the BlazingWheel/spore precedent)
//!
//! `NpcKind::DetonatingBubble` exists (`npc.rs:1246`; `npc/data.rs:6671`
//! maps it to aiStyle 70) and the axis IS claimed: `update_style_axis`'s
//! `70 =>` arm (`npc.rs:9600`) routes to `ai_070_bubble`
//! (`npc.rs:14974`), with the direct-kind arm in `update_kind_ai`
//! (`npc.rs:18204`). What stays deferred is the seam list below; the
//! consts and the hit-effect plan remain read/test seams:
//! * `Npc` has no `justHit` field (the C# sets it in `StrikeNPC`
//!   `:82258` and clears it at the `UpdateNPC` tail `:91755`) — the
//!   wiring caller passes it as a parameter.
//! * `Main.windSpeedCurrent` rides `tr_core::wind::Wind::speed_current`;
//!   the caller passes the value (no `Wind` dependency here).
//! * The detonation sets `hp = 0` and returns
//!   [`Style70Outcome::detonated`]; the caller owes the `HitEffect()`
//!   death arm (the plan below) and the slot deactivation (the C#
//!   `active = false` + `return`, `:35308-35309` — no `checkDead` on
//!   this path). The grow/despawn tail did NOT run on that tick.
//! * A strike's death resolution goes through [`bubble_check_dead`]
//!   (the `checkDead` 371 arm + `PrepareForDeathAnimation` + the shared
//!   death tail): the arm has NO `return`, so the bubble is deactivated
//!   on the strike tick and never runs the 4-tick fuse afterwards.
//! * `FindFrame`'s case 371 (`NPC.cs:73084-73088`) pins `frame.Y` to
//!   row 1 every call; `Main.npcFrameCount[371] = 2` (`Main.cs:2086`,
//!   the 370-379 row `8, 2, 4, 4, 4, 4, 2, 2, 4, 12` of the `:2047`
//!   array). The consts pin both; the wiring caller sets `frame = 1`.
//! * The C# `alpha` is an `int` and `alpha -= 30` can go negative; the
//!   port's `u8` saturates — moot, the unconditional `alpha = 50`
//!   (`:35265`) overwrites both paths every tick.
//! * `Vector2.Normalize` on a zero vector is NaN in XNA; the port mirrors
//!   that with the unguarded `normalize_xna` (the style74 convention), so
//!   an exact centre overlap yields the same NaN velocity as the C#
//!   (`NPC.cs:35254`, `:35257`).
//! * Difficulty: 371 is in `NPCID.Sets.NeedsExpertScaling` AND
//!   `Sets.ProjectileNPC` (`ID/NPCID.cs:4803, 4805`), so `ScaleStats`
//!   runs but the `lifeMax < 6` bump is skipped (`:18204-18207` — the
//!   1-HP life survives) and the expert damage factor is 0.75 with
//!   lifeMax untouched (`:18461-18468`, the `type != 371` gate). The
//!   port is single-difficulty normal; the wiring wave carries the
//!   expert rows.
//!
//! See docs/ANALYSIS.md "The Detonating Bubble (S1-D-3 aiStyle-70,
//! code-only)".
// S1-D-3 W-9: WIRED — the aiStyle-70 axis arm (`npc.rs::ai_070_bubble`)
// + the strike re-arm (`strike_pooled`/`hurt`) claim the machine; the
// defaults/plan helpers stay test/read seams.
#![allow(dead_code)] // the defaults + HitEffect plan are the audit seams; the wiring reads a subset

use glam::Vec2;

use crate::npc::Npc;
use crate::npc_target::{target_closest, TargetCandidate, NO_TARGET};
use tr_core::{UnifiedRandom, World};

/// XNA `Vector2.Normalize()` — UNGUARDED: a zero vector gives NaN,
/// exactly like the C# (the style74 `normalize_xna` precedent). The arm's
/// launch (`NPC.cs:35254`) and per-tick homing (`:35257`) reads are the
/// two sites.
fn normalize_xna(v: Vec2) -> Vec2 {
    let n = 1.0 / ((v.x * v.x + v.y * v.y) as f64).sqrt() as f32;
    Vec2::new(v.x * n, v.y * n)
}

/// The Detonating Bubble's `SetDefaults` row (`NPC.cs:13759-13773`),
/// verbatim. Fields the row does not write keep the `SetDefaults`
/// stock values (`npcSlots` 1f `:8550`, `value` 0f `:8584`, `scale` 1f
/// `:8576`, `alpha` starts 0 `:8565` then the row writes 255).
pub struct BubbleDefaults {
    pub width: i32,
    pub height: i32,
    pub ai_style: i32,
    pub damage: i32,
    pub defense: i32,
    pub life_max: i32,
    /// `(SoundType, Style)` — `SoundID.NPCHit3` (`ID/SoundID.cs:166`).
    pub hit_sound: (i32, i32),
    /// `(SoundType, Style)` — `SoundID.NPCDeath3` (`ID/SoundID.cs:282`).
    pub death_sound: (i32, i32),
    pub no_gravity: bool,
    pub no_tile_collide: bool,
    pub knock_back_resist: f32,
    pub alpha: u8,
}

/// `NPC.cs:13759-13773` — `else if (this.type == 371)`.
pub const DETONATING_BUBBLE: BubbleDefaults = BubbleDefaults {
    width: 36,
    height: 36,
    ai_style: 70,
    damage: 100,
    defense: 0,
    life_max: 1,
    hit_sound: (3, 3),
    death_sound: (4, 3),
    no_gravity: true,
    no_tile_collide: true,
    knock_back_resist: 0.0,
    alpha: 255,
};

/// `Main.npcFrameCount[371]` = 2 (`Main.cs:2086`, the 370-379 row of
/// the `:2047` array).
pub const DETONATING_BUBBLE_FRAME_COUNT: u32 = 2;

/// `FindFrame`'s case 371 (`NPC.cs:73084-73088`): `frame.Y = num` —
/// always row 1, never animated.
pub const DETONATING_BUBBLE_FRAME_ROW: u32 = 1;

/// The arm's per-tick side effects beyond the NPC state — the wiring
/// seams (module docs).
pub struct Style70Outcome {
    /// The fuse ran out (`:35304-35309`): `hp` is already 0; the caller
    /// owes the `HitEffect()` death arm ([`bubble_hit_effect_plan`])
    /// and the slot deactivation. The grow/despawn tail did NOT run
    /// this tick (the C# `return`s before it).
    pub detonated: bool,
}

/// One fixed step of the aiStyle-70 arm (`NPC.cs:35247-35320`), in C#
/// order. Draws the `Main.rand` stream exactly as the module docs
/// enumerate: four draws on the `target == 255` init tick, two every
/// tick.
///
/// `players` feeds `TargetClosest()` (`:35251`, faceTarget true)
/// through the shared `npc_target.rs` port (`NPC.cs:78605-78619`) and
/// the proximity scan (`:35280-35290` — the C# walks all 255
/// `Main.player` slots; the port walks the live candidate list).
/// `wind_speed_current` is `Main.windSpeedCurrent`; `just_hit` is the
/// C# `this.justHit` (the `Npc` field seam); `ticker` is
/// `Main.EverLastingTicker` for the `targetSetFrame` stamp.
pub fn ai_style70(
    npc: &mut Npc,
    world: &World,
    players: &[TargetCandidate],
    wind_speed_current: f32,
    just_hit: bool,
    ticker: u64,
    rng: &mut UnifiedRandom,
) -> Style70Outcome {
    // `:35249-35256` — the one-shot init, gated on the unset target.
    if npc.target == 255 {
        // `:35251` — TargetClosest() FIRST (RNG-free).
        target_closest(npc, world, players, true, 70, ticker);
        // `:35252` — ai[3] = Next(80, 121) / 100f.
        npc.ai[3] = rng.next_range(80, 121) as f32 / 100.0;
        // `:35253` — num1009 = Next(165, 265) / 15f.
        let speed = rng.next_range(165, 265) as f32 / 15.0;
        // `:35254` — Normalize(playerCenter - ourCenter + jitter) *
        // speed; the jitter draws X then Y (ctor argument order).
        let (cx, cy) = npc.center();
        let p = players.get(npc.target as usize).unwrap_or(&NO_TARGET);
        let pc = Vec2::new(
            p.x + p.width as f32 / 2.0,
            p.y + p.height as f32 / 2.0,
        );
        let jitter = Vec2::new(
            rng.next_range(-100, 101) as f32,
            rng.next_range(-100, 101) as f32,
        );
        let launch = normalize_xna(pc - Vec2::new(cx, cy) + jitter) * speed;
        npc.vx = launch.x;
        npc.vy = launch.y;
        // `:35255`.
        npc.net_update = true;
    }
    // `:35257-35258` — the 40:20 homing blend toward the target.
    let (cx, cy) = npc.center();
    let p = players.get(npc.target as usize).unwrap_or(&NO_TARGET);
    let aim = normalize_xna(Vec2::new(
        p.x + p.width as f32 / 2.0 - cx,
        p.y + p.height as f32 / 2.0 - cy,
    ));
    let blended = (Vec2::new(npc.vx, npc.vy) * 40.0 + aim * 20.0) / 41.0;
    npc.vx = blended.x;
    npc.vy = blended.y;
    // `:35259` — scale rides the rolled ai[3].
    npc.scale = npc.ai[3];
    // `:35260-35264` — the fade + clamp (DEAD: overwritten below; the
    // u8 saturates where the C# int could go negative — module docs).
    npc.alpha = npc.alpha.saturating_sub(30);
    if npc.alpha < 50 {
        npc.alpha = 50;
    }
    // `:35265` — the unconditional pin.
    npc.alpha = 50;
    // `:35266` — the wind X blend, 50:1, with the jitter draw.
    npc.vx = (npc.vx * 50.0
        + wind_speed_current * 2.0
        + rng.next_range(-10, 11) as f32 * 0.1)
        / 51.0;
    // `:35267` — the Y blend against the -0.25 buoyancy, 50:1.
    npc.vy = (npc.vy * 50.0 + -0.25 + rng.next_range(-10, 11) as f32 * 0.2) / 51.0;
    // `:35268-35271` — a falling bubble dampens (strict > 0).
    if npc.vy > 0.0 {
        npc.vy -= 0.04;
    }
    // `:35272-35291` — the proximity fuse: the 40-px-expanded box.
    if npc.ai[0] == 0.0 {
        let (w, h) = npc.size();
        let (wi, hi) = (w as i32, h as i32);
        // `:35275-35279` — getRect() truncates the position
        // (`NPC.cs:91289-91292`); the halves are INT division.
        let rx = npc.x as i32 - (40 + wi / 2);
        let ry = npc.y as i32 - (40 + hi / 2);
        let rw = wi + 40 * 2;
        let rh = hi + 40 * 2;
        // `:35280-35290` — the 255-slot walk; active && !dead only
        // (NO ghost check here), first intersecting slot wins.
        for p in players.iter() {
            if p.active && !p.dead {
                let (px, py) = (p.x as i32, p.y as i32);
                // XNA Rectangle.Intersects — strict overlap.
                if rx < px + p.width
                    && px < rx + rw
                    && ry < py + p.height
                    && py < ry + rh
                {
                    npc.ai[0] = 1.0;
                    npc.ai[1] = 4.0;
                    npc.net_update = true;
                    break;
                }
            }
        }
    }
    // `:35292-35300` — the 150-tick natural fuse (no netUpdate here).
    if npc.ai[0] == 0.0 {
        npc.ai[1] += 1.0;
        if npc.ai[1] >= 150.0 {
            npc.ai[0] = 1.0;
            npc.ai[1] = 4.0;
        }
    }
    // `:35301-35311` — the countdown; at zero the bubble dies and
    // RETURNS (the grow tail below never runs on this tick).
    if npc.ai[0] == 1.0 {
        npc.ai[1] -= 1.0;
        if npc.ai[1] <= 0.0 {
            npc.hp = 0; // `:35306` — this.life = 0.
            // `:35307-35309` — HitEffect() + active = false + return:
            // the caller's seam (the dust plan below; NO checkDead on
            // this path).
            return Style70Outcome { detonated: true };
        }
    }
    // `:35312-35319` — struck or detonating: unhittable, grown to
    // 100×100 from the OLD top-left, despawn window 3.
    if just_hit || npc.ai[0] == 1.0 {
        npc.dont_take_damage = true;
        // `:35315` — `position = Center` runs while width/height are
        // still the OLD 36: getter + setter round-trip to the OLD
        // top-left (a no-op), so capture the old position first.
        let (old_x, old_y) = (npc.x, npc.y);
        // `:35316` — base.width = (base.height = 100).
        npc.size_override = Some((100.0, 100.0));
        // `:35317` — position = old position - (width/2, height/2).
        npc.x = old_x - 50.0;
        npc.y = old_y - 50.0;
        // `:35318` — EncourageDespawn(3) (RNG-free, only lowers).
        npc.encourage_despawn(3);
    }
    Style70Outcome { detonated: false }
}

/// `NPC.checkDead`'s 371 arm (`NPC.cs:79002-79007`) +
/// `PrepareForDeathAnimation` (`:78988-78994`): the arm re-arms the
/// fuse and restores full life, then has NO `return` — execution
/// falls through the shared `checkDead` tail (`noSpawnCycle` `:79093`,
/// DeathSound `:79147-79150`, NPCLoot `:79179`, `active = false`
/// `:79181`), so a struck bubble is deactivated on the STRIKE TICK
/// (no surviving 4-tick fuse). Call when the strike resolved
/// `life <= 0` (the `checkDead` gate `:78998-79001`; `realLife` is -1
/// for the bubble, the `active` term is the caller's).
/// `SetStrikePhaseChange` (`:78993`, `:91951-91957`) is
/// `netMode == 1`-only — inert in single-player; the predicted client strike
/// latches `PendingDamage.phase_change` from this post-strike state in
/// `netglue.rs::send_npc_strike`. RNG-free.
pub fn bubble_check_dead(npc: &mut Npc) {
    // `:79004-79005` — ai[0] = 1, ai[1] = 4.
    npc.ai[0] = 1.0;
    npc.ai[1] = 4.0;
    // `:78990-78992` — PrepareForDeathAnimation: life = lifeMax,
    // dontTakeDamage = true, netUpdate = true (the life write is
    // superseded by the shared tail, `active = false`, `:79181`).
    npc.dont_take_damage = true;
    npc.net_update = true;
    // The port's `active = false` stand-in is `hp <= 0`: the sim's
    // death retain (`world_sim/npcs.rs`) drops the slot, plays the
    // kind's DeathSound (`NPCDeath3`) and finds value 0 (no drops).
    npc.hp = 0;
}

/// The `HitEffect` 371 arm's branch/sound plan (`NPC.cs:85340-85368`):
/// the `PlaySound(4, x, y, 3)` cue (`:85342`) is UNCONDITIONAL — see
/// [`BubbleHitEffect::sound`] — while the plan itself spawns no dust and
/// draws NO RNG (the dust half lives in
/// `npc_hit_effect_c.rs::detonating_bubble_death`).
pub enum BubbleHitEffect {
    /// `life > 0`: the sound cue only (`PlaySound(4, x, y, 3)`,
    /// `:85342`, see [`BubbleHitEffect::sound`]), no dust (`:85343` gate).
    Hit,
    /// `life <= 0`: the sound cue + the 60-dust type-212 burst
    /// (`:85345-85366`): each dust re-seeded on the 25-px ring × scale,
    /// dusts 0..29 keep their `NewDust` speed redirected outward,
    /// dusts 30..59 ride `Next(45, 91) / 10f`, HSL hue
    /// 0.4 + NextDouble()×0.2, sat 0.9, lum 0.5, lerped 0.3 to white,
    /// noGravity, scale 0.7. The per-dust draw order (incl. the DEAD
    /// `vector18` pair) is in the module docs for the wiring wave.
    Death { dust_count: u32 },
}

/// The plan for one `HitEffect(hitDirection, dmg)` call on the bubble.
/// `life` is the C# `this.life` AT THE CALL (the fuse death passes 0
/// after `life = 0`; a strike may pass a negative life).
pub fn bubble_hit_effect_plan(life: i32) -> BubbleHitEffect {
    // `:85343` — the dust gate; the sound plays either way.
    if life <= 0 {
        // `:85346` — the flat 60-iteration loop.
        BubbleHitEffect::Death { dust_count: 60 }
    } else {
        BubbleHitEffect::Hit
    }
}

impl BubbleHitEffect {
    /// `NPC.cs:85342` — `SoundEngine.PlaySound(4, (int)position.X,
    /// (int)position.Y, 3)`: the unconditional `(SoundType, Style)` cue
    /// (`4, 3` = `SoundID.NPCDeath3`) played on BOTH halves, ahead of the
    /// `life <= 0` dust gate (`:85343`).
    pub fn sound(&self) -> (i32, i32) {
        (4, 3)
    }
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

    /// A bubble-shaped NPC: the fixture rides a placeholder kind with
    /// the C# box through `size_override`, the 1-HP life and the row's
    /// alpha 255 — the machine is kind-agnostic, and the kind wiring
    /// (`NpcKind::DetonatingBubble`, `npc.rs:9600`) is not what these
    /// tests exercise.
    fn bubble(x: f32, y: f32) -> Npc {
        let mut n = Npc::new(NpcKind::Zombie, x, y, 1, 0.0);
        n.size_override = Some((
            DETONATING_BUBBLE.width as f32,
            DETONATING_BUBBLE.height as f32,
        ));
        n.hp = DETONATING_BUBBLE.life_max;
        n.max_hp = DETONATING_BUBBLE.life_max;
        n.alpha = DETONATING_BUBBLE.alpha;
        n
    }

    fn air() -> World {
        World::new("t".into(), 64, 64)
    }

    /// `NPC.cs:13759-13773` — the SetDefaults row, field by field;
    /// `Main.cs:2086` the frame count; `:73084-73088` the pinned row.
    #[test]
    fn the_defaults_row_matches_the_csharp() {
        let d = &DETONATING_BUBBLE;
        assert_eq!((d.width, d.height), (36, 36));
        assert_eq!(d.ai_style, 70);
        assert_eq!(d.damage, 100);
        assert_eq!(d.defense, 0);
        assert_eq!(d.life_max, 1);
        assert_eq!(d.hit_sound, (3, 3), "SoundID.NPCHit3");
        assert_eq!(d.death_sound, (4, 3), "SoundID.NPCDeath3");
        assert!(d.no_gravity);
        assert!(d.no_tile_collide);
        assert_eq!(d.knock_back_resist, 0.0);
        assert_eq!(d.alpha, 255);
        assert_eq!(DETONATING_BUBBLE_FRAME_COUNT, 2);
        assert_eq!(DETONATING_BUBBLE_FRAME_ROW, 1);
    }

    /// `NPC.cs:35249-35256` — the init tick draws EXACTLY four, in
    /// order: Next(80,121), Next(165,265), Next(-100,101) X,
    /// Next(-100,101) Y — after the RNG-free TargetClosest. Witness:
    /// a twin stream replayed by hand must stay in lockstep.
    #[test]
    fn the_init_tick_draws_four_in_order() {
        let w = air();
        let players = [cand(2000.0, 1000.0)];
        let mut n = bubble(1000.0, 1000.0);
        let mut rng = UnifiedRandom::new(12345);
        let mut twin = UnifiedRandom::new(12345);
        let out = ai_style70(&mut n, &w, &players, 0.0, false, 7, &mut rng);
        assert!(!out.detonated);
        // The four init draws ...
        let scale_roll = twin.next_range(80, 121);
        let speed_roll = twin.next_range(165, 265);
        let jx = twin.next_range(-100, 101);
        let jy = twin.next_range(-100, 101);
        // ... then the two per-tick wind draws (:35266-35267).
        let wx = twin.next_range(-10, 11) as f32;
        let wy = twin.next_range(-10, 11) as f32;
        assert_eq!(rng.next(), twin.next(), "stream lockstep after the init tick");
        assert!((n.ai[3] - scale_roll as f32 / 100.0).abs() < 1e-6);
        assert!((0.80..=1.20).contains(&n.ai[3]));
        let speed = speed_roll as f32 / 15.0;
        assert!((11.0..=17.6).contains(&speed));
        // `:35254` — launch = Normalize(playerCenter - ownCenter + jitter)
        // * speed, then `:35257-35258` the 40:20 homing blend, the
        // `:35266-35267` wind blends (wind 0) and `:35268-35271` the fall
        // damp. Bubble centre (1018, 1018); player centre (2010, 1021).
        let own = Vec2::new(1018.0, 1018.0);
        let pc = Vec2::new(2010.0, 1021.0);
        let launch = normalize_xna(pc - own + Vec2::new(jx as f32, jy as f32)) * speed;
        let aim = normalize_xna(pc - own);
        let bx = (launch.x * 40.0 + aim.x * 20.0) / 41.0;
        let by = (launch.y * 40.0 + aim.y * 20.0) / 41.0;
        let ex = (bx * 50.0 + 0.0 * 2.0 + wx * 0.1) / 51.0;
        let mut ey = (by * 50.0 + -0.25 + wy * 0.2) / 51.0;
        if ey > 0.0 {
            ey -= 0.04;
        }
        assert!((n.vx - ex).abs() < 1e-5, "post-init vx {ex} vs {}", n.vx);
        assert!((n.vy - ey).abs() < 1e-5, "post-init vy {ey} vs {}", n.vy);
        assert!(n.net_update, ":35255");
        assert_eq!(n.target, 0, "TargetClosest picked the live slot");
        assert_eq!(n.target_set_frame, 7, "the ticker stamp");
    }

    /// `NPC.cs:35249` — the short-circuit gate: a preset target (the
    /// phase-7 Fishron spawn, `:50062-50066`) skips the whole init
    /// block — only the two wind draws happen.
    #[test]
    fn a_preset_target_skips_the_init_draws() {
        let w = air();
        let players = [cand(2000.0, 1000.0)];
        let mut n = bubble(1000.0, 1000.0);
        n.target = 0;
        n.ai[3] = 1.1; // the spawn site's own Next(80,121) roll
        n.vx = 5.0;
        n.vy = 0.0;
        let mut rng = UnifiedRandom::new(999);
        let mut twin = UnifiedRandom::new(999);
        let _ = ai_style70(&mut n, &w, &players, 0.0, false, 0, &mut rng);
        let _wx = twin.next_range(-10, 11);
        let _wy = twin.next_range(-10, 11);
        assert_eq!(rng.next(), twin.next(), "exactly two draws");
        assert_eq!(n.ai[3], 1.1, "the preset scale is untouched");
        assert_eq!(n.target_set_frame, 0, "TargetClosest never ran");
    }

    /// `NPC.cs:35257-35258` — the homing blend is (v*40 + aim*20)/41,
    /// computed from the pre-wind velocity. With the target straight
    /// right and zero wind/jitter the maths is exact.
    #[test]
    fn the_homing_blend_is_forty_to_twenty() {
        let w = air();
        // Player centre exactly right of the bubble centre.
        let players = [cand(1982.0, 997.0)]; // centre (1992, 1018)
        let mut n = bubble(1000.0, 1000.0); // centre (1018, 1018)
        n.target = 0;
        n.ai[3] = 1.0;
        n.vx = 41.0;
        n.vy = 0.0;
        // Force the jitter draws to 0 by replaying: instead pin the
        // blend algebra with a twin — draw the two wind rolls first.
        let mut rng = UnifiedRandom::new(42);
        let mut twin = UnifiedRandom::new(42);
        let wx = twin.next_range(-10, 11) as f32;
        let wy = twin.next_range(-10, 11) as f32;
        let _ = ai_style70(&mut n, &w, &players, 0.0, false, 0, &mut rng);
        assert_eq!(rng.next(), twin.next());
        let bx = (41.0f32 * 40.0 + 1.0 * 20.0) / 41.0;
        let by = (0.0f32 * 40.0 + 0.0 * 20.0) / 41.0;
        let ex = (bx * 50.0 + 0.0 * 2.0 + wx * 0.1) / 51.0;
        let mut ey = (by * 50.0 + -0.25 + wy * 0.2) / 51.0;
        if ey > 0.0 {
            ey -= 0.04;
        }
        assert!((n.vx - ex).abs() < 1e-5, "vx {ex} vs {}", n.vx);
        assert!((n.vy - ey).abs() < 1e-5, "vy {ey} vs {}", n.vy);
    }

    /// `NPC.cs:35259-35265` — scale copies ai[3]; alpha pins to 50
    /// from ANY start (the -= 30 / clamp pair is dead).
    #[test]
    fn the_scale_copies_ai3_and_alpha_pins_to_fifty() {
        let w = air();
        let players = [cand(2000.0, 1000.0)];
        for start in [255u8, 50, 0, 79] {
            let mut n = bubble(1000.0, 1000.0);
            n.target = 0;
            n.ai[3] = 0.93;
            n.alpha = start;
            let mut rng = UnifiedRandom::new(1);
            let _ = ai_style70(&mut n, &w, &players, 0.0, false, 0, &mut rng);
            assert_eq!(n.alpha, 50, "start {start}");
            assert!((n.scale - 0.93).abs() < 1e-6);
        }
    }

    /// `NPC.cs:35266-35271` — the wind term is windSpeedCurrent*2 in
    /// the X blend only; a falling bubble loses 0.04 AFTER the blend,
    /// a rising one does not.
    #[test]
    fn the_wind_pushes_x_and_the_fall_damp_is_strict() {
        let w = air();
        // The bubble centre is (1018, 1018) (36x36 at 1000,1000). Put the
        // player centre at (1059, 1018), so the aim is a clean NON-zero +X
        // unit vector. (An exactly-zero aim divides by a zero length in
        // `Vector2.Normalize` → NaN, so the old (1008, 997) placement —
        // centre == bubble centre — was degenerate.)
        let players = [cand(1049.0, 997.0)];
        let aim = normalize_xna(Vec2::new(1059.0 - 1018.0, 1018.0 - 1018.0));
        let mut n = bubble(1000.0, 1000.0);
        n.target = 0;
        n.ai[3] = 1.0;
        n.vx = 0.0;
        n.vy = 51.0; // blend → (51*50 - 0.25 + wy*0.2)/51 ≈ 50
        let mut rng = UnifiedRandom::new(7);
        let mut twin = UnifiedRandom::new(7);
        let wx = twin.next_range(-10, 11) as f32;
        let wy = twin.next_range(-10, 11) as f32;
        let _ = ai_style70(&mut n, &w, &players, 0.5, false, 0, &mut rng);
        // GATE FIX (L-B): the hand arithmetic skipped the 40:20 homing
        // blend (`:35257-35258` divides by 41 — even a zero aim decays
        // the velocity 40/41); the machine is the faithful C# order.
        let bx = (0.0f32 * 40.0 + aim.x * 20.0) / 41.0;
        let by = (51.0f32 * 40.0 + aim.y * 20.0) / 41.0;
        let ex = (bx * 50.0 + 0.5 * 2.0 + wx * 0.1) / 51.0;
        let ey = (by * 50.0 + -0.25 + wy * 0.2) / 51.0 - 0.04;
        assert!((n.vx - ex).abs() < 1e-5);
        assert!((n.vy - ey).abs() < 1e-5);
        // Rising: no damp.
        let mut m = bubble(1000.0, 1000.0);
        m.target = 0;
        m.ai[3] = 1.0;
        m.vy = -51.0;
        let mut rng2 = UnifiedRandom::new(7);
        let mut twin2 = UnifiedRandom::new(7);
        let _wx2 = twin2.next_range(-10, 11);
        let wy2 = twin2.next_range(-10, 11) as f32;
        let _ = ai_style70(&mut m, &w, &players, 0.5, false, 0, &mut rng2);
        let by2 = (-51.0f32 * 40.0 + aim.y * 20.0) / 41.0;
        let ey2 = (by2 * 50.0 + -0.25 + wy2 * 0.2) / 51.0;
        assert!((m.vy - ey2).abs() < 1e-5, "no -0.04 on a rise");
    }

    /// `NPC.cs:35272-35291` — the proximity scan: the 36-box expanded
    /// by 40 + half-size (58 per side, 116 wide) arms ai[0]=1/ai[1]=4,
    /// and the countdown block decrements to 3 the SAME tick.
    #[test]
    fn the_proximity_scan_arms_and_decrements_same_tick() {
        let w = air();
        // Bubble at (1000,1000): rect x 942..1058+... w=116 → 942..1058?
        // rx = 1000 - 58 = 942, rw = 116 → right edge 1058.
        // Player at (1050, 1000): px 1050 < 1058 → intersects.
        let players = [cand(1050.0, 1000.0)];
        let mut n = bubble(1000.0, 1000.0);
        n.target = 0;
        n.ai[3] = 1.0;
        let mut rng = UnifiedRandom::new(3);
        let _ = ai_style70(&mut n, &w, &players, 0.0, false, 0, &mut rng);
        assert_eq!(n.ai[0], 1.0);
        assert_eq!(n.ai[1], 3.0, "4 then the same-tick -- (:35303)");
        assert!(n.net_update);
        // Far player: no arm, the natural fuse counts.
        let far = [cand(3000.0, 3000.0)];
        let mut m = bubble(1000.0, 1000.0);
        m.target = 0;
        m.ai[3] = 1.0;
        m.ai[1] = 10.0;
        let _ = ai_style70(&mut m, &w, &far, 0.0, false, 0, &mut rng);
        assert_eq!(m.ai[0], 0.0);
        assert_eq!(m.ai[1], 11.0);
        // A dead player never arms it (:35283 — active && !dead).
        let mut dead = cand(1050.0, 1000.0);
        dead.dead = true;
        let mut k = bubble(1000.0, 1000.0);
        k.target = 0;
        k.ai[3] = 1.0;
        let _ = ai_style70(&mut k, &w, &[dead], 0.0, false, 0, &mut rng);
        assert_eq!(k.ai[0], 0.0);
    }

    /// `NPC.cs:35292-35300` — the natural fuse: ai[1] 149 → 150 arms
    /// ai[0]=1/ai[1]=4 (then the same-tick decrement to 3); NO
    /// netUpdate on this path.
    #[test]
    fn the_natural_fuse_arms_at_one_fifty_without_net_update() {
        let w = air();
        let players = [cand(3000.0, 3000.0)];
        let mut n = bubble(1000.0, 1000.0);
        n.target = 0;
        n.ai[3] = 1.0;
        n.ai[1] = 149.0;
        n.net_update = false;
        let mut rng = UnifiedRandom::new(5);
        let _ = ai_style70(&mut n, &w, &players, 0.0, false, 0, &mut rng);
        assert_eq!(n.ai[0], 1.0);
        assert_eq!(n.ai[1], 3.0);
        assert!(!n.net_update, ":35297-35298 writes no netUpdate");
    }

    /// `NPC.cs:35301-35311` — the detonation: ai[1] 1 → 0 sets hp 0,
    /// flags the seam and RETURNS — the grow tail never runs.
    #[test]
    fn the_fuse_death_returns_before_the_grow_tail() {
        let w = air();
        let players = [cand(3000.0, 3000.0)];
        let mut n = bubble(1000.0, 1000.0);
        n.target = 0;
        n.ai[3] = 1.0;
        n.ai[0] = 1.0;
        n.ai[1] = 1.0;
        n.despawn_timer = 120;
        let mut rng = UnifiedRandom::new(11);
        let mut twin = UnifiedRandom::new(11);
        let out = ai_style70(&mut n, &w, &players, 0.0, false, 0, &mut rng);
        assert!(out.detonated);
        assert_eq!(n.hp, 0);
        assert_eq!(n.ai[1], 0.0);
        assert_eq!(n.size_override, Some((36.0, 36.0)), "no grow on the death tick");
        assert!(!n.dont_take_damage, "the grow tail (:35314) never ran");
        assert_eq!(n.despawn_timer, 120, "EncourageDespawn(3) never ran");
        // The two wind draws still happened BEFORE the state machine.
        let _wx = twin.next_range(-10, 11);
        let _wy = twin.next_range(-10, 11);
        assert_eq!(rng.next(), twin.next(), "the death tick draws two");
    }

    /// `NPC.cs:35312-35319` — justHit OR ai[0]==1 grows the box to
    /// 100×100 from the OLD top-left (position = old - (50, 50)) and
    /// encourages despawn 3.
    #[test]
    fn the_grow_arm_offsets_the_hundred_box_from_the_old_top_left_and_encourages_three() {
        let w = air();
        let players = [cand(3000.0, 3000.0)];
        for (just_hit, ai0) in [(true, 0.0f32), (false, 1.0), (true, 1.0)] {
            let mut n = bubble(1000.0, 1000.0);
            n.target = 0;
            n.ai[3] = 1.0;
            n.ai[0] = ai0;
            n.ai[1] = 3.0; // stay alive through the countdown
            n.despawn_timer = 120;
            let mut rng = UnifiedRandom::new(13);
            let out = ai_style70(&mut n, &w, &players, 0.0, just_hit, 0, &mut rng);
            assert!(!out.detonated);
            assert!(n.dont_take_damage, "({just_hit},{ai0})");
            assert_eq!(n.size_override, Some((100.0, 100.0)));
            // Old top-left (1000, 1000) → new position (950, 950):
            // box 950..1050, centred at the old top-left (1000, 1000).
            assert_eq!(n.x, 950.0);
            assert_eq!(n.y, 950.0);
            assert_eq!(n.despawn_timer, 3);
            // A tighter window is never extended.
            n.despawn_timer = 2;
            let _ = ai_style70(&mut n, &w, &players, 0.0, just_hit, 0, &mut rng);
            assert_eq!(n.despawn_timer, 2);
        }
        // Neither flag: no grow.
        let mut m = bubble(1000.0, 1000.0);
        m.target = 0;
        m.ai[3] = 1.0;
        let mut rng = UnifiedRandom::new(13);
        let _ = ai_style70(&mut m, &w, &players, 0.0, false, 0, &mut rng);
        assert!(!m.dont_take_damage);
        assert_eq!(m.size_override, Some((36.0, 36.0)));
    }

    /// A02-0011 (REFUTED): `Entity.Center`'s setter is
    /// `position = value - size / 2` (`Entity.cs:50-60`), so `position =
    /// Center` (`NPC.cs:35315`) is an identity, NOT a jump to the centre.
    /// `:35316-35317` then subtracts 50 from the CURRENT top-left on EVERY
    /// fuse tick (the setter still cancels at width/height 100), and the
    /// detonation tick returns at `:35309` before the tail.
    #[test]
    fn a02_0011_grow_tail_subtracts_fifty_per_fuse_tick_like_csharp() {
        let w = air();
        let players = [cand(3000.0, 3000.0)];
        let mut n = bubble(1000.0, 1000.0);
        n.target = 0;
        n.ai[3] = 1.0;
        n.ai[0] = 1.0;
        n.ai[1] = 4.0;
        n.vx = 0.0;
        n.vy = 0.0;
        let mut rng = UnifiedRandom::new(17);
        // Tick 1: 36x36 at (1000,1000) -> 100x100 at (950,950).
        let _ = ai_style70(&mut n, &w, &players, 0.0, true, 0, &mut rng);
        assert_eq!(n.ai[1], 3.0, "countdown 4 -> 3");
        assert_eq!(n.size_override, Some((100.0, 100.0)));
        assert_eq!((n.x, n.y), (950.0, 950.0));
        // Tick 2: already 100x100 — Center get/set still cancel, then
        // `:35317` subtracts 50 AGAIN (C# is NOT idempotent here).
        n.vx = 0.0;
        n.vy = 0.0;
        let _ = ai_style70(&mut n, &w, &players, 0.0, true, 0, &mut rng);
        assert_eq!(n.ai[1], 2.0, "countdown 3 -> 2");
        assert_eq!((n.x, n.y), (900.0, 900.0));
        // Tick 3: justHit cleared, ai[0]==1 keeps the tail running.
        n.vx = 0.0;
        n.vy = 0.0;
        let _ = ai_style70(&mut n, &w, &players, 0.0, false, 0, &mut rng);
        assert_eq!(n.ai[1], 1.0, "countdown 2 -> 1");
        assert_eq!((n.x, n.y), (850.0, 850.0));
        // Tick 4: ai[1] 1 -> 0 detonates and returns BEFORE the tail.
        let out = ai_style70(&mut n, &w, &players, 0.0, false, 0, &mut rng);
        assert!(out.detonated);
        assert_eq!(
            (n.x, n.y),
            (850.0, 850.0),
            "the death tick returns before :35312-35319"
        );
    }

    /// `NPC.cs:79002-79007` + `:78988-78994` — the `checkDead` 371 arm
    /// has NO `return`: after the re-arm + `PrepareForDeathAnimation`
    /// writes the shared tail deactivates the slot on the strike tick
    /// (`active = false`, `:79181`; the port's `hp <= 0` death retain
    /// drops it and plays `NPCDeath3`). No post-strike 4-tick fuse.
    #[test]
    fn a_struck_bubble_dies_on_the_strike_tick() {
        let mut n = bubble(1000.0, 1000.0);
        n.hp = 0;
        n.net_update = false;
        bubble_check_dead(&mut n);
        assert_eq!(n.ai[0], 1.0);
        assert_eq!(n.ai[1], 4.0);
        assert_eq!(n.hp, 0, "checkDead falls through to active = false (hp <= 0)");
        assert!(n.dont_take_damage);
        assert!(n.net_update);
    }

    /// `NPC.cs:85340-85368` — the HitEffect plan: the `(4, 3)` sound cue
    /// on BOTH halves (`:85342` unconditionally), the 60-dust burst only
    /// at life <= 0 (`:85343`); NO draws in the plan.
    #[test]
    fn the_hit_effect_plan_gates_the_dust_on_life() {
        let hit = bubble_hit_effect_plan(1);
        assert_eq!(hit.sound(), (4, 3), ":85342 life > 0 still plays");
        match hit {
            BubbleHitEffect::Hit => {}
            _ => panic!("life > 0 is the sound-only arm"),
        }
        for life in [0, -5] {
            let plan = bubble_hit_effect_plan(life);
            assert_eq!(plan.sound(), (4, 3), ":85342 life {life} <= 0 plays");
            match plan {
                BubbleHitEffect::Death { dust_count } => assert_eq!(dust_count, 60),
                _ => panic!("life {life} <= 0 is the death burst"),
            }
        }
    }

    /// The full stream witness: init tick (4+2 draws) → steady tick
    /// (2) → death tick (2), replayed by hand against a twin stream.
    #[test]
    fn the_stream_witness_replays_the_whole_life() {
        let w = air();
        let players = [cand(3000.0, 3000.0)];
        let mut n = bubble(1000.0, 1000.0);
        let mut rng = UnifiedRandom::new(2026);
        let mut twin = UnifiedRandom::new(2026);
        // Tick 1: the init gate fires (target 255).
        let _ = ai_style70(&mut n, &w, &players, 0.0, false, 1, &mut rng);
        for _ in 0..4 {
            let _ = twin.next();
        }
        for _ in 0..2 {
            let _ = twin.next();
        }
        assert_eq!(rng.next(), twin.next(), "after the init tick");
        // Force the countdown for a short life.
        n.ai[0] = 1.0;
        n.ai[1] = 2.0;
        // Tick 2: countdown 2 → 1, two draws.
        let out = ai_style70(&mut n, &w, &players, 0.0, false, 2, &mut rng);
        assert!(!out.detonated);
        let _ = twin.next();
        let _ = twin.next();
        assert_eq!(rng.next(), twin.next(), "after the steady tick");
        // Tick 3: countdown 1 → 0, death — still two draws.
        let out = ai_style70(&mut n, &w, &players, 0.0, false, 3, &mut rng);
        assert!(out.detonated);
        let _ = twin.next();
        let _ = twin.next();
        assert_eq!(rng.next(), twin.next(), "after the death tick");
    }
}
