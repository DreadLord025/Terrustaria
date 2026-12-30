//! The aiStyle-89 machine — the Mothron Egg (`NPC.AI()`'s
//! `else if (this.aiStyle == 89)` arm, `NPC.cs:38769-38811`). W4-d32,
//! research/25 row 89 (MISSING → ported), CODE-ONLY MODE (no compiler
//! invoked; the witness tests below are written, not run).
//!
//! ## Census
//!
//! The census of `this.aiStyle = 89;` across the decompiled tree
//! returns exactly ONE assignment: `NPC.cs:15660`, the
//! `else if (this.type == 478)` row (`:15656-15669`) — the MothronEgg
//! (`ID/NPCID.cs:12023`). No dynamic `aiStyle` reassignment to 89
//! exists (the egg's `Transform(479)` swaps the WHOLE defaults row —
//! the new type carries aiStyle 90). The kind is wired:
//! `NpcKind::MothronEgg` (cs_id 478, aiStyle 89, `npc/data.rs`), the
//! `89 =>` axis arm `npc.rs::axis_style89`, which resolves the
//! `Transform(479)` request INLINE before the hatch tick's integration
//! (the C# `AI()` order; 479 → `NpcKind::MothronSpawn`).
//!
//! ## The machine
//!
//! The roll damping (`:38771-38780`): grounded (vy == 0) — vx ×0.9,
//! rotation += vx ×0.02; airborne — vx ×0.99, rotation += vx ×0.04.
//! NO noGravity write: the egg falls under the caller's gravity
//! (the SetDefaults row leaves it false).
//!
//! The hatch clock (`:38781-38793`): 900 ticks (expert 600); a
//! justHit tick SUBTRACTS `Next(10,21)` — and a SECOND `Next(10,21)`
//! when NOT expert (`:38789-38792`, the classic double-draw); then
//! `ai[0]++`; at ≥ the threshold the `Transform(479)` request
//! (`NPC.cs:82064-82125` — the port's [`Style89Outcome::transform`]
//! seam; `npc.rs::axis_style89` resolves 479 → `NpcKind::MothronSpawn`
//! inline, before the hatch tick's gravity/collision). `Transform`'s body is
//! `if (Main.netMode != 1)` (`:82066`), so a client's hatch is a no-op:
//! no request, no visuals, `ai[0]` keeps growing.
//!
//! The pre-hatch wiggle (`:38799-38810`): grounded + |vx| < 0.2 (the
//! f64 comparisons) + `ai[0] >= threshold × 0.75` — the progress
//! fraction `(ai[0] − t×0.75) / (t×0.25)`, the gate
//! `(float)Next(-10,120) < fraction × 100`, then the THREE draws:
//! vy −= `Next(20,40) × 0.025`, vx += `Next(-20,20) × 0.025`,
//! velocity ×= `1 + fraction × 2`, netUpdate.
//!
//! ## RNG census (by construction)
//!
//! 1. The justHit hatch acceleration: `Next(10,21)` ALWAYS, a second
//!    `Next(10,21)` only when NOT expert (`:38788-38792`).
//! 2. The wiggle gate `Next(-10,120)` (`:38803`) — only when the
//!    grounded/slow/75% conditions hold; on success the TWO kick
//!    draws `Next(20,40)` + `Next(-20,20)` (`:38805-38806`).
//! 3. The hatch `TransformVisuals(478, 479)` (`:81956-81969`) — 219
//!    draws off-client only: 30 × (`Dust.NewDust` six internals of dust
//!    238 + the `Next(2)` noGravity gate) + the four `Gore.NewGore` kicks
//!    (`Next(10,31)`+`Next(-20,21)`) with the `Next(3)` gore-type pick
//!    as an argument of the fourth (`30×7 + 3×2 + 1 + 2`).
//! Everything else is deterministic arithmetic.
//!
//! ## Seams (the wiring obligations)
//!
//! * The egg integrates under GRAVITY with tile collision (the
//!   caller's movement step — no flags written by the arm).
//! * `Transform(479)` is a REQUEST ([`Style89Outcome::transform`])
//!   — the caller owns the defaults swap + the bottom-anchored
//!   reposition (`npc.rs::transform_to_kind`); `npc.rs::axis_style89`
//!   runs it inline at the hatch (the C# `AI()` position, before this
//!   tick's integration) and maps 479 → `NpcKind::MothronSpawn`.
//! * `TransformVisuals(478, 479)` (`:81956-81969`) runs inline at the
//!   hatch, before the wiggle check: the live pools ride
//!   [`Style89Env::hatch_pools`] from `npc.rs::axis_style89` (30
//!   dust-238 + 4 gores at the new 46×30 bottom-anchored box); `None`
//!   keeps the pool-less RNG census.
//! * `Main.expertMode` rides [`Style89Env::expert`].
//! * `Main.netMode != 1` rides [`style89_step_net`]: a `net_mode == 1`
//!   client skips both the hatch `Transform(479)` (its body is
//!   `if (Main.netMode != 1)`, `:82066`) and the pre-hatch wiggle
//!   (`:38799`) — no request, no draws, `ai[0]` unreset.
//!   [`style89_step`] feeds it the live `Main.netMode` mirror stamped on
//!   the NPC (`NpcBuffs::net_mode`, the style3/style59 convention): the
//!   solo/host axis runs 0, a multiplayer client runs 1 (audit 5 c0327).
//!
//! See docs/ANALYSIS.md "The Mothron Egg (W4-d32 aiStyle-89, code-only)".

use crate::npc::Npc;
use glam::Vec2;
use tr_core::UnifiedRandom;
use tr_core::World;
use tr_core::gore::GorePool;
use tr_core::particles::{Color, DustPool, SpawnCtx};

/// The type-478 `SetDefaults` row (`NPC.cs:15656-15669`), verbatim.
#[allow(dead_code)] // mirrored by the roster row; read by the witness below
pub struct MothronEggDefaults {
    pub width: i32,
    pub height: i32,
    pub ai_style: i32,
    pub damage: i32,
    pub defense: i32,
    pub life_max: i32,
    /// `(SoundType, Style)` - `SoundID.NPCHit1` (`ID/SoundID.cs:162`).
    pub hit_sound: (i32, i32),
    /// `(SoundType, Style)` - `SoundID.NPCDeath1` (`ID/SoundID.cs:278`).
    pub death_sound: (i32, i32),
    pub value: f32,
    pub knock_back_resist: f32,
    pub npc_slots: f32,
}

/// `NPC.cs:15656-15669` — `else if (this.type == 478)`.
#[allow(dead_code)] // the roster row is the live copy; this mirror is witness-only
pub const MOTHRON_EGG: MothronEggDefaults = MothronEggDefaults {
    width: 34,
    height: 34,
    ai_style: 89,
    damage: 0,
    defense: 30,
    life_max: 200,
    hit_sound: (3, 1),
    death_sound: (4, 1),
    value: 0.0,
    knock_back_resist: 0.7,
    npc_slots: 0.0,
};

/// `NPC.cs:15670-15675` — the type-479 (`MothronSpawn`) `SetDefaults` box:
/// the `TransformVisuals(478, 479)` box after the swap (`:81958-81969`).
const MOTHRON_SPAWN_WIDTH: i32 = 46;
const MOTHRON_SPAWN_HEIGHT: i32 = 30;

/// The live pools the hatch `TransformVisuals(478, 479)` spawns on
/// (`NPC.cs:81956-81969`): 30 dust-238 + 4 gores at the NEW type's box.
pub struct Style89HatchPools<'a> {
    pub world: &'a World,
    pub dust: &'a mut DustPool,
    pub dust_ctx: &'a SpawnCtx,
    pub gore: Option<&'a mut GorePool>,
}

/// The per-tick environment.
pub struct Style89Env<'a> {
    /// `Main.expertMode` — the 600-vs-900 clock + the single-vs-double
    /// justHit draw.
    pub expert: bool,
    pub rng: &'a mut UnifiedRandom,
    /// The live pools for the hatch visuals; `None` (the solo/test route)
    /// keeps the pool-less `transform_visuals` RNG census.
    pub hatch_pools: Option<Style89HatchPools<'a>>,
}

/// The arm's per-tick side effects beyond the NPC state.
#[derive(Default, Debug, PartialEq)]
pub struct Style89Outcome {
    /// The `Transform(479)` request (`:38797`) — the vanilla type id
    /// (the sim's drain resolves 479 → `NpcKind::MothronSpawn`).
    pub transform: Option<i32>,
}

/// One `Gore.NewGore(pos, vel, type, 1f)` of the hatch visuals
/// (`NPC.cs:81966-81969`): the live pool draws the two kicks itself; with no
/// gore pool (the solo route) the same two draws keep the stream in step.
fn hatch_gore(
    pools: &mut Style89HatchPools<'_>,
    rng: &mut UnifiedRandom,
    pos: Vec2,
    vel: Vec2,
    gore_type: i32,
) {
    if let Some(gore) = pools.gore.as_deref_mut() {
        let _ = gore.new_gore(rng, pools.world, pos, vel, gore_type, 1.0);
    } else {
        let _ = rng.next_range(10, 31); // `Gore.cs:1401`
        let _ = rng.next_range(-20, 21); // `:1402`
    }
}

/// One fixed step of the aiStyle-89 arm (`NPC.cs:38769-38811`), in
/// C# order. `npc` is the egg (type 478). The caller owns the
/// gravity integration and drains the transform request.
///
/// Live axis wrapper: feeds [`style89_step_net`] the `Main.netMode` mirror
/// stamped on the NPC (`NpcBuffs::net_mode`, the App's net role: 0 solo/
/// host, 1 client, 2 host) instead of a hardcoded host 0 — so the live
/// `npc.rs::axis_style89` path honours the C# `Main.netMode != 1` gates
/// (audit 5 c0327). Use [`style89_step_net`] to pass an explicit value.
pub fn style89_step(npc: &mut Npc, env: &mut Style89Env<'_>) -> Style89Outcome {
    let net_mode = npc.buffs.net_mode;
    style89_step_net(npc, env, net_mode)
}

/// [`style89_step`] with `Main.netMode`: both `Transform(479)` (its body
/// is `if (Main.netMode != 1)`, `NPC.cs:82066`) and the pre-hatch wiggle
/// (`NPC.cs:38799`) are gated by `Main.netMode != 1`, so a multiplayer
/// client (`net_mode == 1`) emits no transform request, spawns no
/// visuals and skips the wiggle block (and its draws); `ai[0]` is not
/// reset on the client.
pub fn style89_step_net(
    npc: &mut Npc,
    env: &mut Style89Env<'_>,
    net_mode: u8,
) -> Style89Outcome {
    let mut out = Style89Outcome::default();
    // `:38771-38780` — the roll damping.
    if npc.vy == 0.0 {
        npc.vx *= 0.9;
        npc.rotation += npc.vx * 0.02;
    } else {
        npc.vx *= 0.99;
        npc.rotation += npc.vx * 0.04;
    }
    // `:38781-38785` — the hatch clock.
    let num1255 = if env.expert { 600 } else { 900 };
    // `:38786-38793` — the justHit acceleration (the classic double
    // draw, verbatim order).
    if npc.just_hit {
        npc.ai[0] -= env.rng.next_range(10, 21) as f32;
        if !env.expert {
            npc.ai[0] -= env.rng.next_range(10, 21) as f32;
        }
    }
    // `:38794-38798` — the tick + the hatch. `Transform(479)`'s whole body
    // is `if (Main.netMode != 1)` (`:82066`): on a client the call is a
    // no-op (type stays 478, `ai[0]` is NOT reset), so the request and the
    // `TransformVisuals(478, 479)` spawns fire only off-client.
    npc.ai[0] += 1.0;
    let hatched = npc.ai[0] >= num1255 as f32;
    if hatched && net_mode != 1 {
        out.transform = Some(479);
        // `Transform(479)` → `SetDefaults(479)` (`:82076-82094`: the 46x30
        // box, bottom-anchored reposition, scale 1, velocity kept) →
        // `TransformVisuals(478, 479)` (`:81956-81969`) inline, BEFORE the
        // wiggle check, at the NEW type's position/box.
        let pos = Vec2::new(
            npc.x,
            npc.y + MOTHRON_EGG.height as f32 - MOTHRON_SPAWN_HEIGHT as f32,
        );
        let vel = Vec2::new(npc.vx, npc.vy);
        match env.hatch_pools.as_mut() {
            Some(pools) => {
                // `:81958-81965` — thirty dust-238, then the Next(2) gate.
                for _ in 0..30 {
                    let idx = pools.dust.new_dust(
                        env.rng,
                        pools.dust_ctx,
                        pools.world,
                        pos,
                        MOTHRON_SPAWN_WIDTH,
                        MOTHRON_SPAWN_HEIGHT,
                        238,
                        0.0,
                        -2.0,
                        0,
                        Color::default(),
                        1.0,
                    );
                    if env.rng.next_max(2) == 0 {
                        if let Some(slot) = pools.dust.slots_mut().get_mut(idx) {
                            slot.no_gravity = true;
                        }
                    }
                }
                // `:81966-81969` — gores 684/685/686, then 684 + Next(3)
                // (the type pick is the ARGUMENT, drawn before the kicks).
                for gore_type in [684, 685, 686] {
                    hatch_gore(pools, env.rng, pos, vel, gore_type);
                }
                let last = 684 + env.rng.next_max(3);
                hatch_gore(pools, env.rng, pos, vel, last);
            }
            None => {
                // The solo/test route: keep the exact 219-draw census.
                let _ = crate::npc_transform_visuals::transform_visuals(
                    478,
                    479,
                    MOTHRON_SPAWN_WIDTH,
                    MOTHRON_SPAWN_HEIGHT,
                    env.rng,
                );
            }
        }
    }
    // `:38799-38810` — the pre-hatch wiggle (the f64 comparisons). On the
    // hatch tick C# `Transform` has already zeroed `ai[0]` (`:82091-82094`), so
    // the `ai[0] >= 675` gate is false: skip the wiggle, no RNG drawn.
    if net_mode != 1
        && !hatched
        && npc.vy == 0.0
        && (npc.vx.abs() as f64) < 0.2
        && (npc.ai[0] as f64) >= num1255 as f64 * 0.75
    {
        let num1256 =
            (npc.ai[0] - num1255 as f32 * 0.75) / (num1255 as f32 * 0.25);
        if (env.rng.next_range(-10, 120) as f32) < num1256 * 100.0 {
            npc.vy -= env.rng.next_range(20, 40) as f32 * 0.025;
            npc.vx += env.rng.next_range(-20, 20) as f32 * 0.025;
            npc.vx *= 1.0 + num1256 * 2.0;
            npc.vy *= 1.0 + num1256 * 2.0;
            npc.net_update = true;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc::NpcKind;

    /// A 478-shaped NPC: no kind yet — the placeholder + the C# box
    /// (the style86 convention).
    fn egg(x: f32, y: f32) -> Npc {
        let d = &MOTHRON_EGG;
        let mut n = Npc::new(NpcKind::Zombie, x, y, 1, 0.0);
        n.size_override = Some((d.width as f32, d.height as f32));
        n.hp = d.life_max;
        n.max_hp = d.life_max;
        n
    }

    /// `NPC.cs:15656-15669` — the SetDefaults row, field by field.
    #[test]
    fn w4_d32_s89_the_defaults_row() {
        let d = &MOTHRON_EGG;
        assert_eq!((d.width, d.height), (34, 34));
        assert_eq!(d.ai_style, 89);
        assert_eq!((d.damage, d.defense, d.life_max), (0, 30, 200));
        assert_eq!(d.hit_sound, (3, 1), "SoundID.NPCHit1");
        assert_eq!(d.death_sound, (4, 1), "SoundID.NPCDeath1");
        assert_eq!(d.value, 0.0);
        assert_eq!(d.knock_back_resist, 0.7);
        assert_eq!(d.npc_slots, 0.0);
    }

    /// `:38771-38780` — the grounded ×0.9 / airborne ×0.99 damping
    /// with the 0.02/0.04 rotation accrual (AFTER the damp).
    #[test]
    fn w4_d32_s89_the_roll_damping_and_rotation() {
        let mut rng = UnifiedRandom::new(7);
        let mut n = egg(100.0, 100.0);
        n.vx = 10.0;
        n.vy = 0.0;
        let mut e = Style89Env { expert: false, rng: &mut rng, hatch_pools: None };
        let _ = style89_step(&mut n, &mut e);
        assert_eq!(n.vx, 9.0);
        assert_eq!(n.rotation, 9.0 * 0.02);
        n.vy = 1.0;
        n.rotation = 0.0;
        let _ = style89_step(&mut n, &mut e);
        assert_eq!(n.vx, 9.0 * 0.99);
        assert_eq!(n.rotation, 9.0 * 0.99 * 0.04);
    }

    /// `:38786-38793` - the justHit draws: classic TWO Next(10,21),
    /// expert ONE; the mirrored oracle pins the order.
    #[test]
    fn w4_d32_s89_the_justhit_double_draw_is_classic_only() {
        let mut rng = UnifiedRandom::new(89);
        let mut oracle = UnifiedRandom::new(89);
        let mut n = egg(100.0, 100.0);
        n.just_hit = true;
        n.ai[0] = 100.0;
        n.vy = 1.0; // airborne: no wiggle draws
        let mut e = Style89Env { expert: false, rng: &mut rng, hatch_pools: None };
        let _ = style89_step(&mut n, &mut e);
        let a = oracle.next_range(10, 21);
        let b = oracle.next_range(10, 21);
        assert_eq!(n.ai[0], 100.0 - a as f32 - b as f32 + 1.0);
        assert_eq!(rng.peek(), oracle.peek(), "the classic double draw");
        // Expert: one draw.
        let mut rng2 = UnifiedRandom::new(89);
        let mut oracle2 = UnifiedRandom::new(89);
        let mut n2 = egg(100.0, 100.0);
        n2.just_hit = true;
        n2.ai[0] = 100.0;
        n2.vy = 1.0;
        let mut e2 = Style89Env { expert: true, rng: &mut rng2, hatch_pools: None };
        let _ = style89_step(&mut n2, &mut e2);
        let a2 = oracle2.next_range(10, 21);
        assert_eq!(n2.ai[0], 100.0 - a2 as f32 + 1.0);
        assert_eq!(rng2.peek(), oracle2.peek(), "the expert single draw");
    }

    /// `:38794-38798` — the hatch at 900 (classic) / 600 (expert):
    /// the Transform(479) request fires on the threshold tick.
    #[test]
    fn w4_d32_s89_the_hatch_thresholds() {
        let mut rng = UnifiedRandom::new(7);
        let mut n = egg(100.0, 100.0);
        n.ai[0] = 898.0;
        n.vy = 1.0; // airborne: no wiggle
        let mut e = Style89Env { expert: false, rng: &mut rng, hatch_pools: None };
        let out = style89_step(&mut n, &mut e);
        assert!(out.transform.is_none(), "899 < 900");
        let out = style89_step(&mut n, &mut e);
        assert_eq!(out.transform, Some(479), "the 900th tick hatches");
        let mut n2 = egg(100.0, 100.0);
        n2.ai[0] = 599.0;
        n2.vy = 1.0;
        let mut e2 = Style89Env { expert: true, rng: &mut rng, hatch_pools: None };
        let out = style89_step(&mut n2, &mut e2);
        assert_eq!(out.transform, Some(479), "the expert 600th tick");
    }

    /// `:38799-38810` — the wiggle: at the 75% mark the fraction is
    /// 0 → the gate `Next(-10,120) < 0` fires only on the negative
    /// rolls; the THREE draws (gate, Y kick, X kick) ride the oracle.
    #[test]
    fn w4_d32_s89_the_wiggle_gate_and_kicks() {
        let mut rng = UnifiedRandom::new(478);
        let mut oracle = UnifiedRandom::new(478);
        let mut n = egg(100.0, 100.0);
        n.ai[0] = 674.0; // the bump makes 675 = 900 × 0.75 exactly
        n.vx = 0.1;
        n.vy = 0.0;
        let mut e = Style89Env { expert: false, rng: &mut rng, hatch_pools: None };
        let _ = style89_step(&mut n, &mut e);
        // vx damped to 0.09 first; fraction = 0 → gate < 0.
        let gate = oracle.next_range(-10, 120);
        let mut vx = 0.1f32 * 0.9;
        let mut vy = 0.0f32;
        if (gate as f32) < 0.0 {
            vy -= oracle.next_range(20, 40) as f32 * 0.025;
            vx += oracle.next_range(-20, 20) as f32 * 0.025;
            vx *= 1.0;
            vy *= 1.0;
        }
        assert_eq!(n.vx, vx);
        assert_eq!(n.vy, vy);
        assert_eq!(rng.peek(), oracle.peek(), "the wiggle draw order");
    }

    /// The below-75% zero-draw census: a quiet grounded egg under
    /// the wiggle threshold consumes NO `Main.rand`.
    #[test]
    fn w4_d32_s89_below_the_wiggle_threshold_draws_nothing() {
        let mut rng = UnifiedRandom::new(89);
        let mut n = egg(100.0, 100.0);
        n.vx = 0.05;
        let mut e = Style89Env { expert: false, rng: &mut rng, hatch_pools: None };
        for _ in 0..600 {
            let _ = style89_step(&mut n, &mut e);
        }
        assert_eq!(rng.peek(), UnifiedRandom::new(89).peek(), "no draws");
        assert_eq!(n.ai[0], 600.0);
    }

    /// `NPC.cs:38799` — `Main.netMode != 1` gates the pre-hatch wiggle:
    /// a client (`net_mode == 1`) still runs the roll damping + clock
    /// but skips the wiggle block and draws no RNG; the host (`net_mode
    /// == 0`) on the same state takes the gate draw.
    #[test]
    fn w4_d32_s89_the_client_skips_the_wiggle() {
        let mut rng = UnifiedRandom::new(478);
        let mut n = egg(100.0, 100.0);
        n.ai[0] = 674.0; // the bump makes 675 = 900 × 0.75 exactly
        n.vx = 0.1;
        n.vy = 0.0;
        let mut e = Style89Env { expert: false, rng: &mut rng, hatch_pools: None };
        let _ = style89_step_net(&mut n, &mut e, 1);
        assert_eq!(n.vx, 0.1f32 * 0.9f32, "the roll damping still runs");
        assert_eq!(n.vy, 0.0, "the client leaves vy untouched");
        assert_eq!(rng.peek(), UnifiedRandom::new(478).peek(), "no draws on the client");
        // The host path still takes the wiggle gate draw.
        let mut rng2 = UnifiedRandom::new(478);
        let mut n2 = egg(100.0, 100.0);
        n2.ai[0] = 674.0;
        n2.vx = 0.1;
        n2.vy = 0.0;
        let mut e2 = Style89Env { expert: false, rng: &mut rng2, hatch_pools: None };
        let _ = style89_step_net(&mut n2, &mut e2, 0);
        let mut oracle = UnifiedRandom::new(478);
        let gate = oracle.next_range(-10, 120);
        if (gate as f32) < 0.0 {
            let _ = oracle.next_range(20, 40);
            let _ = oracle.next_range(-20, 20);
        }
        assert_eq!(rng2.peek(), oracle.peek(), "the host draws the wiggle gate");
    }

    /// `NPC.cs:82066` — `Transform`'s body is `if (Main.netMode != 1)`: a
    /// `net_mode == 1` client's hatch is a no-op (no request, `ai[0]`
    /// unreset, no draws); the host emits the request + the census draws.
    #[test]
    fn w4_d32_s89_the_client_hatch_is_a_noop() {
        let mut rng = UnifiedRandom::new(7);
        let mut n = egg(100.0, 100.0);
        n.ai[0] = 899.0;
        n.vy = 1.0;
        let mut e = Style89Env { expert: false, rng: &mut rng, hatch_pools: None };
        let out = style89_step_net(&mut n, &mut e, 1);
        assert!(out.transform.is_none(), "Transform(479) is a no-op on a client");
        assert_eq!(n.ai[0], 900.0, "ai[0] keeps growing on the client");
        assert_eq!(rng.peek(), UnifiedRandom::new(7).peek(), "no draws on the client");
        // The host on the same state emits the request + the visuals census.
        let mut rng2 = UnifiedRandom::new(7);
        let mut n2 = egg(100.0, 100.0);
        n2.ai[0] = 899.0;
        n2.vy = 1.0;
        let mut e2 = Style89Env { expert: false, rng: &mut rng2, hatch_pools: None };
        let out2 = style89_step_net(&mut n2, &mut e2, 0);
        assert_eq!(out2.transform, Some(479), "the host hatches");
        assert_ne!(rng2.peek(), UnifiedRandom::new(7).peek(), "the hatch visuals draw");
    }

    /// `NPC.cs:81956-81969` — the hatch `TransformVisuals(478, 479)` spawns
    /// 30 dust-238 (each with its `Next(2)` gate) + 4 gores on the live
    /// pools, at the new 46x30 box (`position.y + 34 - 30`).
    #[test]
    fn w4_d32_s89_the_hatch_visuals_spawn_dust_and_gore() {
        let world = World::new("t".into(), 400, 300);
        let mut dust = DustPool::with_slots(64);
        let mut gore = GorePool::new();
        let ctx = SpawnCtx {
            screen_position: Vec2::new(0.0, 0.0),
            screen_size: Vec2::new(1920.0, 1080.0),
            max_dust_to_draw: 6000,
            ..Default::default()
        };
        let mut rng = UnifiedRandom::new(7);
        let mut n = egg(100.0, 100.0);
        n.ai[0] = 899.0;
        n.vy = 1.0;
        let out = {
            let mut e = Style89Env {
                expert: false,
                rng: &mut rng,
                hatch_pools: Some(Style89HatchPools {
                    world: &world,
                    dust: &mut dust,
                    dust_ctx: &ctx,
                    gore: Some(&mut gore),
                }),
            };
            style89_step(&mut n, &mut e)
        };
        assert_eq!(out.transform, Some(479), "the host hatches");
        let active_dust = dust
            .slots()
            .iter()
            .filter(|d| d.active && d.dust_type == 238)
            .count();
        assert_eq!(active_dust, 30, "thirty dust-238");
        let gores: Vec<i32> = gore
            .slots()
            .iter()
            .filter(|g| g.active)
            .map(|g| g.gore_type)
            .collect();
        assert_eq!(gores[..3], [684, 685, 686], "the three fixed gores");
        assert_eq!(gores.len(), 4, "three fixed + the Next(3) pick");
        assert!((684..=686).contains(&gores[3]));
        assert_ne!(rng.peek(), UnifiedRandom::new(7).peek(), "219 draws on the stream");
    }

    /// Audit 5 c0327 — the live `style89_step` wrapper must read the NPC's
    /// stamped `Main.netMode` mirror (`NpcBuffs::net_mode`) instead of a
    /// hardcoded host 0: a client skips the hatch `Transform(479)` and the
    /// pre-hatch wiggle RNG, while the SP/host path still runs both.
    #[test]
    fn a5_c0327_style89_live_step_uses_npc_net_mode() {
        // Client hatch: threshold reached, but Transform(479) is a no-op.
        let mut rng = UnifiedRandom::new(7);
        let mut n = egg(100.0, 100.0);
        n.buffs.net_mode = 1;
        n.ai[0] = 899.0;
        n.vy = 1.0;
        let mut e = Style89Env { expert: false, rng: &mut rng, hatch_pools: None };
        let out = style89_step(&mut n, &mut e);
        assert!(out.transform.is_none(), "client: no Transform(479) request via the live wrapper");
        assert_eq!(n.ai[0], 900.0, "client: ai[0] keeps growing");
        assert_eq!(rng.peek(), UnifiedRandom::new(7).peek(), "client: zero draws");

        // Client wiggle: 75% mark grounded, but no gate draw.
        let mut rng = UnifiedRandom::new(478);
        let mut n = egg(100.0, 100.0);
        n.buffs.net_mode = 1;
        n.ai[0] = 674.0;
        n.vx = 0.1;
        n.vy = 0.0;
        let mut e = Style89Env { expert: false, rng: &mut rng, hatch_pools: None };
        let _ = style89_step(&mut n, &mut e);
        assert_eq!(rng.peek(), UnifiedRandom::new(478).peek(), "client: no wiggle RNG");
        assert_eq!(n.vy, 0.0, "client: no wiggle kick");

        // Host/solo (default 0): the same states hatch and draw.
        let mut rng = UnifiedRandom::new(7);
        let mut n = egg(100.0, 100.0);
        n.buffs.net_mode = 0;
        n.ai[0] = 899.0;
        n.vy = 1.0;
        let mut e = Style89Env { expert: false, rng: &mut rng, hatch_pools: None };
        let out = style89_step(&mut n, &mut e);
        assert_eq!(out.transform, Some(479), "host: the hatch request fires");
        assert_ne!(rng.peek(), UnifiedRandom::new(7).peek(), "host: visuals draw");
    }
}
