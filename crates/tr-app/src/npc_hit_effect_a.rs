//! `NPC.HitEffect` — the per-NPC gore/dust table, wave A: the FIRST 30
//! `Gore.NewGore*` death sites in source order (`NPC.cs:82647-91498`).
//!
//! The pool itself is already ported (`tr_core::gore::GorePool::new_gore`,
//! S1-E-4; the `GoreID.Sets` tables in `tr_core::gore_id`); this module is
//! the per-NPC spawn table the pool feeds. W4-d55 (code-only mode): the
//! module + witnesses land first; the dispatch claim (the `StrikeNPC_Inner`
//! `:82474` and the AI-arm `HitEffect()` calls) is the wiring
//! wave, the `npc_ai_style39.rs` precedent.
//!
//! ## Scope — the first 30 gore sites (source order)
//!
//! | # | C# site | arm |
//! | --- | --- | --- |
//! | 1-13 | `:82662`-`:82702` | the party-hat head gores (13 town rows) |
//! | 14 | `:82723` | the party hat itself |
//! | 15-17 | `:82758` | the BoundTownSlimePurple 686 burst (3 × `NewGorePerfect`) |
//! | 18 | `:82766` | the 686 crystal (`NewGorePerfect` 1146) |
//! | 19-21 | `:82800` | the Windy Balloon 594 burst (3 × `NewGorePerfect`) |
//! | 22 | `:82808` | the 594 crystal (`NewGorePerfect` 1146) |
//! | 23-29 | `:82918`-`:82924` | the Deerclops 668 death (7 gores) |
//! | 30 | `:82957` | the Empress 636 death's FIRST gore (1262) |
//!
//! The rest of the 636 arm (`:82958-82965`, 8 gores) and everything after
//! it (`:82968` onward: 657/658-660/667/the DD2 families/…) are wave B
//! (`W4-e5-gore-sites-2`) and wave C (`W4-f10-gore-sites-3`). The 636 arm's
//! death dust loop (`:82945-82955`) IS drawn here, ahead of the first gore
//! (documented below); the `life > 0` hit-half loop (`:82931-82941`) rides
//! the strike's snapshot lane instead.
//!
//! ## RNG contract (the strike's stream)
//!
//! `HitEffect` runs inside `StrikeNPC_Inner` (`NPC.cs:82474`), under the
//! strike caller's `Main.rand` swap (the projectile/melee update's stage),
//! NOT the NPC pass's — the `npc_ai_style37.rs::probe_launch_on_hit` note.
//! The caller hands that stream in; every draw below hits it in C# order:
//!
//! * Party-hat block: NO draws — the head/hat types are data
//!   ([`party_hat_gore_type`]/[`party_hat_color`]); only the `NewGore`
//!   kicks (`Gore.cs:1401-1402`, pool-side).
//! * 686/594: per burst gore — `NextVector2Circular(15,15)` (2 draws:
//!   unit `NextFloat` + radius `NextFloat`, `Utils.cs:1288-1296`),
//!   `NextVector2Circular(2,2)` (2), `Next(3)` (the type offset), the
//!   `NewGore` kicks (2, pool-side), then `NextFloat` (the velocity.Y
//!   drop, `:82759`/`:82801`). The crystal: `Circular(5,5)` (2) +
//!   `Circular(2,2)` (2) + kicks (2) + `NextFloat` (1) = 7 draws (the single
//!   crystal iteration has no `Next(3)`, `:82763-82770`). Per arm:
//!   3 colour gores × 8 + crystal 7 = 31 draws (686 and 594 alike).
//! * 668: the 120-dust burst first — per dust the `NewDust` internals
//!   (the 6 default-block draws, type 5 hits no tweak, `Dust.cs:221-259`)
//!   then `NextVector2Circular(4,4)` (2). The 7 gores draw only the
//!   `NewGore` kicks (2 each).
//! * 636: the 50-dust loop first — per iteration `Next(2)` (the type
//!   selector, `:82947`; the arms `:82949`/`:82953`) then the `NewDust`
//!   internals (the 6 default-block draws; types 67/69 hit no tweak). The
//!   first gore (`:82957`) then draws its kicks.
//!
//! The dust loops run through `DustPool::new_dust`/`new_dust_direct`
//! (S1-E-1) on the SAME stream, so a cull refusal or a pressure-band gate
//! consumes exactly the C#'s draws (the pool owns them). The post-spawn
//! writes land on the returned slot, the sentinel included — the C#
//! writes `Main.dust[6000]`/`Main.gore[600]` too (the `npc_ai_style56.rs`
//! precedent).
//!
//! ## Documented drops / stand-ins (this wave)
//!
//! * `!this.active` gate (`:82650-82653`): the caller's — the fn runs on an
//!   active NPC (the strike/death path's own check).
//! * The party-hat block's `IsShimmerVariant`/`UsesPartyHat` ride
//!   [`HitEffectInputs`] (the C# properties read `townNpcVariationIndex`,
//!   `ForcePartyHatOn`, the dummy flags, `frame.Height` and
//!   `BirthdayParty.PartyIsUp`, `NPC.cs:67474-67497` / `:6744-6754`; the
//!   port's Npc has no variation-index field yet). The shimmer gate resolves
//!   through `npc_ai_town::shimmer_town_transform` (`NPCID.cs:10469`).
//! * `GetPartyHatColor` (`:67499-67523`) is ported verbatim as
//!   [`party_hat_color`]; its `GivenOrTypeName` (`:6774-6783`, falling back
//!   to `TypeName` `:6758`) rides
//!   [`HitEffectInputs::given_or_type_name`] (the wiring maps the town
//!   name; the lang accessor `lang::npc_name` exists).
//! * The daybreak arm (`:82726-82750`): 20 dusts of
//!   `SelectRandom(6,259,158)` + the `AddBuff(189, 300)` proximity sweep.
//!   The dust draws ride the pool; the buff sweep needs the NPC roster
//!   seam (the wiring wave) and is RETURNED as
//!   [`HitEffectOutcome::daybreak_add_buff`] — the caller applies it.
//! * The 686 `Transform(680)` + `unlockedSlimePurpleSpawn`
//!   (`:82771-82783`): the position write (`Bottom + (0,48)`) runs here;
//!   the transform is RETURNED as [`HitEffectOutcome::transform_to`] (a
//!   dead clone's `wants_transform` is never drained — S12 c1188) and the
//!   unlock flag as [`HitEffectOutcome::unlock_slime_purple`] — the
//!   port's `World` carries the sibling flags (`unlocked_slime_red_spawn`,
//!   `world_sim/editing.rs:2933`). The caller applies the transform.
//! * The 594 burst (`:82792-82819`): the aiStyle-113 pop calls HitEffect
//!   inline (`NPC.cs:48527` / `:48638`) and the port's
//!   `npc_ai_style113::pop` already pays the identical burst there; the
//!   canonical arm skips its copy when the pop marker
//!   (`Npc::balloon_pop_rewind`) is set, so the burst runs ONCE (S12
//!   c1188). A strike-kill still pays it here.
//! * The 594 `AI_113_WindyBalloon_GetSlaveNPC` tail (`:82813-82819`):
//!   the roster probe is the wiring wave's; RETURNED as
//!   [`HitEffectOutcome::windy_balloon_slave_release`].
//! * The 636 dust loop spawns through [`empress_hit_dust_draws`] on the
//!   same stream (50 × type 67/69, `:82945-82955`); the first gore spawns
//!   on the pool after it (`:82957`).
//! * `netMode` guards: single-player port (the `netMode != 1` arms run,
//!   the `== 2` arms drop), the pool's own convention.
//!
//! See docs/ANALYSIS.md "The NPC HitEffect gore table (W4-d55, wave A)".
#![allow(dead_code)] // the death dispatch is wired (`world_sim/npcs.rs`); the live halves are `npc_hit_dust.rs`

use crate::npc::Npc;
use crate::npc_ai_town::shimmer_town_transform;
use glam::Vec2;
use tr_core::gore::GorePool;
use tr_core::particles::{Color, DustPool, SpawnCtx};
use tr_core::{UnifiedRandom, World};

/// The per-call inputs `HitEffect` reads off the NPC beyond the port's
/// `Npc` fields (the stand-in convention, `Style39Context`).
pub struct HitEffectInputs {
    /// `NPC.townNPC` (`NPC.cs:6551`) — the party-hat gate's first term.
    pub town_npc: bool,
    /// `UsesPartyHat()` (`NPC.cs:67474-67497`) resolved by the caller
    /// (the variation index / ForcePartyHatOn / dummy flags / frame
    /// height / PartyIsUp the port does not carry on `Npc` yet).
    pub uses_party_hat: bool,
    /// `IsShimmerVariant` (`NPC.cs:6744-6754`): the caller resolves it
    /// from `townNpcVariationIndex == 1 && ShimmerTownTransform[type]`;
    /// [`is_shimmer_variant`] is the pure helper.
    pub is_shimmer_variant: bool,
    /// `GivenOrTypeName` (`NPC.cs:6774-6783`) — the hat-colour hash.
    pub given_or_type_name: String,
    /// `NPC.whoAmI` — the hat-colour hash term. C# `num += whoAmI`
    /// (`NPC.cs:67511`) reads the fixed `Main.npc` slot index (`whoAmI = i`
    /// in `UpdateNPC(int i)`, `:91540`; assigned once at spawn, `:81723`).
    /// Documented deviation (A02-0073): the port's `App::npcs` is a compacted
    /// `Vec`, so `Npc::slot` (its dense index) is restamped every tick
    /// (`n.slot = i`) and shifts on every roster compaction — it cannot serve
    /// as `whoAmI`. The caller passes the stable spawn id `Npc::uid`, the
    /// port's stand-in for the stable slot id (`npc.rs:4895-4899`,
    /// `world_sim/npcs.rs` `hit_effect_inputs`); C# slot reuse is not
    /// emulated, so this hash term is a monotonic id rather than the slot.
    pub who_am_i: i32,
    /// `Main.moonPhase` — the hat-colour hash term.
    pub moon_phase: i32,
    /// `Main.dayTime` — the hat-colour hash's −1.
    pub day_time: bool,
    /// `NPC.daybreak` (`NPC.cs:6275`, `:93359-93362`) — the debuff-189 death
    /// arm. Callers pass the per-tick latch (`Npc::last_buff_flags.daybreak`),
    /// not the live buff array (`A02-0074`).
    pub daybreak: bool,
}

impl Default for HitEffectInputs {
    fn default() -> Self {
        Self {
            town_npc: false,
            uses_party_hat: false,
            is_shimmer_variant: false,
            given_or_type_name: String::new(),
            who_am_i: 0,
            moon_phase: 0,
            day_time: true,
            daybreak: false,
        }
    }
}

/// `NPC.IsShimmerVariant` (`NPC.cs:6744-6754`): variation index 1 AND the
/// `NPCID.Sets.ShimmerTownTransform` row (`ID/NPCID.cs:10469`, ported in
/// `npc_ai_town::shimmer_town_transform`).
pub fn is_shimmer_variant(npc_type: i32, variation_index: i32) -> bool {
    variation_index == 1 && shimmer_town_transform(npc_type)
}

/// The party-hat HEAD gore of one town row (`NPC.cs:82660-82705`): the
/// `(normal, shimmer)` pair per type; 229 has no shimmer gore (`:82677-82682`).
/// `None` = the type has no row (the switch's default).
pub fn party_hat_gore_type(npc_type: i32, shimmer: bool) -> Option<i32> {
    let (normal, shimmered) = match npc_type {
        38 => (927, 1298),   // :82662
        207 => (928, 1305),  // :82665
        17 => (929, 1321),   // :82668
        18 => (930, 1325),   // :82671
        227 => (931, 1331),  // :82674
        229 => (932, -1),    // :82677 — the shimmer arm spawns NOTHING
        142 => (933, 1339),  // :82683
        453 => (934, 1343),  // :82686
        178 => (935, 1348),  // :82689
        353 => (936, 1351),  // :82692
        368 => (937, 1363),  // :82695
        108 => (938, 1373),  // :82698
        588 => (1112, 1311), // :82701
        _ => return None,
    };
    if shimmer {
        if shimmered == -1 {
            None
        } else {
            Some(shimmered)
        }
    } else {
        Some(normal)
    }
}

/// `NPC.GetPartyHatColor` (`NPC.cs:67499-67523`) — the hash → the
/// `PartyHatColor` discriminant (`PartyHatColor.cs:3-12`: None 0, Blue 1,
/// Pink 2, Cyan 3, Purple 4, White 5). `uses_party_hat` is the property's
/// first gate; an empty name returns None (0).
pub fn party_hat_color(
    uses_party_hat: bool,
    name: &str,
    who_am_i: i32,
    moon_phase: i32,
    day_time: bool,
) -> i32 {
    // `:67501-67504`.
    if !uses_party_hat || name.is_empty() {
        return 0;
    }
    // `:67505` — `GivenOrTypeName.Length + GivenOrTypeName[0]`: the C#
    // `string.Length` counts UTF-16 code units and `name[0]` is the first
    // UTF-16 code unit widened to int (not a UTF-8 byte).
    let first_unit = name.encode_utf16().next().unwrap_or(0) as i32;
    let unit_len = name.encode_utf16().count() as i32;
    let mut num = unit_len + first_unit;
    // `:67506-67510`.
    let mut num2 = moon_phase;
    if day_time {
        num2 -= 1;
    }
    // `:67511-67512` - `(whoAmI % 2 == 0).ToDirectionInt()` (`Utils.cs:2123`).
    let dir = if who_am_i % 2 == 0 { 1 } else { -1 };
    num += who_am_i + num2 * dir;
    // `:67513-67521` — the C# `%` keeps the sign; the +5 fires ONCE.
    if num < 0 {
        num += 5;
    }
    num %= 5;
    if num == 0 {
        num += 1;
    }
    num
}

/// The hat gore id of a colour (`NPC.cs:82706-82724`): the default 926
/// (Blue/None), Cyan 940, Pink 939, Purple 941, White 942.
pub fn party_hat_gore_of_color(color: i32) -> i32 {
    match color {
        3 => 940, // Cyan, :82711
        2 => 939, // Pink, :82714
        4 => 941, // Purple, :82717
        5 => 942, // White, :82720
        _ => 926, // :82707
    }
}

/// The side-effects the wiring caller owes (the roster/World seams this
/// module cannot reach — the `Style74Outcome` precedent).
#[derive(Default)]
pub struct HitEffectOutcome {
    /// The daybreak proximity sweep (`:82738-82745`): apply
    /// `AddBuff(189, 300)` to every active NPC inside 100 px of the
    /// centre that passes the gate (`!buffImmune[189] && !dontTakeDamage
    /// && lifeMax > 5 && !friendly && !townNPC`). `None` = the arm did
    /// not run.
    pub daybreak_add_buff: Option<(f32, f32)>,
    /// `NPC.unlockedSlimePurpleSpawn = true` (`:82775-82782`) — the
    /// caller raises the World flag (the `unlocked_slime_red_spawn`
    /// precedent, `world_sim/editing.rs:2933`).
    pub unlock_slime_purple: bool,
    /// The 686 HitEffect's `Transform(680)` (`NPC.cs:82773-82774`):
    /// `Some((new_type, x, y))` with the anchored top-left the C# hands
    /// `Transform` (`position = Bottom + (0,48)`, already written into the
    /// `npc` passed to [`hit_effect_tail`]). The batch death caller runs on
    /// a dead clone that is dropped after the pass, so a `wants_transform`
    /// write on it would never drain — the request is returned instead
    /// (S12 c1188). The caller applies `Transform(680)` with its
    /// withReposition semantics and the town unique-data/achievement side
    /// effects (`NPC.cs:82064-82124`).
    pub transform_to: Option<(i32, f32, f32)>,
    /// The 594 slave release (`:82813-82819`): the caller resolves
    /// `AI_113_WindyBalloon_GetSlaveNPC()` and, when found, zeroes its
    /// `ai[0]`, lifts `position.Y` by 10 and flags `netUpdate`.
    pub windy_balloon_slave_release: bool,
    /// W4-e5 (wave B): the 551 crystal's `DD2Event.CheckProgress(551)`
    /// (`NPC.cs:83198-83203`) — fires when the strike crossed a whole-life
    /// percent AND `life > 0` (netMode != 1: the single-player port runs
    /// it). The caller runs the ported `world_sim/npcs.rs:2561` walk.
    pub dd2_crystal_check_progress: bool,
}

/// `Utils.NextVector2Unit` (`Utils.cs:1288-1291`) — ONE `NextFloat`; the
/// angle is float arithmetic, cos/sin in double of the widened float
/// (`ToRotationVector2`, `Utils.cs:1733`), cast back to f32.
fn next_vector2_unit(rng: &mut UnifiedRandom) -> Vec2 {
    let angle = std::f32::consts::PI * 2.0 * rng.next_float();
    Vec2::new((angle as f64).cos() as f32, (angle as f64).sin() as f32)
}

/// `Utils.NextVector2Circular` (`Utils.cs:1293-1296`) — the unit draw
/// THEN a second `NextFloat` radius scale (the `npc_ai_empress.rs` twin).
fn next_vector2_circular(rng: &mut UnifiedRandom, half_w: f32, half_h: f32) -> Vec2 {
    let unit = next_vector2_unit(rng);
    let r = rng.next_float();
    Vec2::new(unit.x * half_w * r, unit.y * half_h * r)
}

/// `Utils.RotatedBy` (`Utils.cs:1744`), centre default (0,0): the
/// cos/sin are FLOAT casts of the double radians, the products float.
fn rotated_by(v: Vec2, radians: f64) -> Vec2 {
    let num = (radians as f64).cos() as f32;
    let num2 = (radians as f64).sin() as f32;
    Vec2::new(v.x * num - v.y * num2, v.x * num2 + v.y * num)
}

/// `Entity.Bottom` (`Entity.cs:122-132`) — `(pos.X + width/2f, pos.Y +
/// height)`; the int width/height widen to float exactly.
fn bottom(npc: &Npc) -> Vec2 {
    let (w, h) = npc.size();
    Vec2::new(npc.x + w / 2.0, npc.y + h)
}

/// `Entity.Center` (`Entity.cs:50-60`). `pub(crate)` since W4-e5 (wave B's
/// 572-575 anchors reuse it).
pub(crate) fn center(npc: &Npc) -> Vec2 {
    let (w, h) = npc.size();
    Vec2::new(npc.x + w / 2.0, npc.y + h / 2.0)
}

/// `Entity.Top` (`Entity.cs:86-96`).
fn top(npc: &Npc) -> Vec2 {
    let (w, _) = npc.size();
    Vec2::new(npc.x + w / 2.0, npc.y)
}

/// The party-hat block (`NPC.cs:82656-82724`): the head gore (sites
/// 1-13) then the hat itself (site 14). NO arm-level draws — the types
/// are data; each spawn's kicks roll inside `GorePool::new_gore`.
fn party_hat_block(
    npc: &Npc,
    npc_type: i32,
    inputs: &HitEffectInputs,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
) {
    // `:82656` — townNPC && life <= 0 && UsesPartyHat().
    if !(inputs.town_npc && npc.hp <= 0 && inputs.uses_party_hat) {
        return;
    }
    let pos = Vec2::new(npc.x, npc.y);
    let vel = Vec2::new(npc.vx, npc.vy);
    // `:82660-82705` — the head switch.
    if let Some(ty) = party_hat_gore_type(npc_type, inputs.is_shimmer_variant) {
        gore.new_gore(rng, world, pos, vel, ty, 1.0);
    }
    // `:82706-82724` — `flag` is the literal true (`:82659`), so the hat
    // ALWAYS spawns when the block runs.
    let color = party_hat_color(
        inputs.uses_party_hat,
        &inputs.given_or_type_name,
        inputs.who_am_i,
        inputs.moon_phase,
        inputs.day_time,
    );
    gore.new_gore(rng, world, pos, vel, party_hat_gore_of_color(color), 1.0);
}

/// The BoundTownSlimePurple 686 (aiStyle 125, `NPC.cs:17668-17683`) /
/// Windy Balloon 594 burst (`NPC.cs:82751-82770` / `:82792-82811`, sites
/// 15-22): 3 `NewGorePerfect` of `base + Next(3)` then ONE 1146 crystal.
/// Per colour gore: Circular(15,15) + Circular(2,2) + Next(3) + the kicks
/// (pool) + the NextFloat Y-drop (8 draws); the crystal uses Circular(5,5)
/// + Circular(2,2) + kicks + the Y-drop (7 draws). The velocity ×4 write
/// lands AFTER the Y-drop.
fn queen_burst(
    npc: &Npc,
    base_type: i32,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
) {
    // `:82754` / `:82796` — `Bottom + (-UnitY * 50).RotatedBy(rotation)`.
    let vector = bottom(npc) + rotated_by(Vec2::new(0.0, -50.0), npc.rotation as f64);
    for _ in 0..3 {
        // `:82757` / `:82799`.
        let pos = vector + next_vector2_circular(rng, 15.0, 15.0);
        let vel = next_vector2_circular(rng, 2.0, 2.0);
        let ty = base_type + rng.next_max(3);
        let idx = gore.new_gore_perfect(rng, world, pos, vel, ty, 1.0);
        // `:82758-82761` / `:82800-82803` — the sentinel slot included.
        let g = gore.slot_mut(idx);
        g.velocity.y -= rng.next_float();
        g.velocity *= 4.0;
    }
    // `:82766` / `:82808` — the crystal recomputes Bottom (the C# reads
    // it again; the position has not moved).
    let pos = bottom(npc)
        + rotated_by(Vec2::new(0.0, -50.0), npc.rotation as f64)
        + next_vector2_circular(rng, 5.0, 5.0);
    let vel = next_vector2_circular(rng, 2.0, 2.0);
    let idx = gore.new_gore_perfect(rng, world, pos, vel, 1146, 1.0);
    let g = gore.slot_mut(idx);
    g.velocity.y -= rng.next_float();
    g.velocity *= 4.0;
}

/// The BoundTownSlimePurple 686 `HitEffect` burst (`NPC.cs:82751-82770`):
/// three `1143 + Next(3)` gores + ONE 1146 crystal ([`queen_burst`]). Shared
/// by the canonical death dispatch and the aiStyle-125 inline pop
/// (`NPC.cs:44217` — the C# runs it before `active = false`).
pub fn balloon_686_burst(
    npc: &Npc,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
) {
    queen_burst(npc, 1143, gore, rng, world);
}

/// The daybreak arm (`NPC.cs:82726-82750`): 20 dusts of
/// `SelectRandom(6,259,158)` at the hitbox top-left, alpha 200, velocity
/// ×1.4, scale += NextFloat. The buff sweep is RETURNED (the roster seam).
fn daybreak_arm(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    rng: &mut UnifiedRandom,
    world: &World,
    outcome: &mut HitEffectOutcome,
) {
    let (w, h) = npc.size();
    // `:82732` - `base.Hitbox.TopLeft()` = `(int)position` (`Utils.cs:1494`,
    // the `Entity.Hitbox` box at `Entity.cs:171`).
    let pos = Vec2::new(npc.x as i32 as f32, npc.y as i32 as f32);
    for _ in 0..20 {
        // `:82731` - SelectRandom = Next(3) over the list (`Utils.cs:2620`).
        let ty = [6, 259, 158][rng.next_max(3) as usize];
        let idx = dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, ty, 0.0, -2.5, 0,
            Color::default(), 1.0,
        );
        // `:82733-82737` — the post-writes, sentinel included.
        let d = dust.slot_mut(idx);
        d.alpha = 200;
        d.velocity *= 1.4;
        d.scale += rng.next_float();
    }
    // `:82739-82749` — netMode != 1 (single-player: runs). The sweep
    // itself is the caller's (the roster seam); the centre is handed over.
    let c = center(npc);
    outcome.daybreak_add_buff = Some((c.x, c.y));
}

/// The Deerclops 668 death (`NPC.cs:82899-82925`, sites 23-29): the
/// 120-dust type-5 burst (velocity = Circular(4,4)) then the 7 body
/// gores at velocity ×0.6. The hit (`life > 0`) half is dust-only and
/// rides the wiring wave's dmg-scaled loop — NOT this wave's sites.
fn deerclops_death(
    npc: &Npc,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
) {
    let (w, h) = npc.size();
    // `:82910-82917` — the 120-dust burst, the box grown by 15 each side.
    // The g60 dust lane already paid this kind's burst, so the gore lane
    // skips its dust (the wave-D keep-one gate); the gores stay.
    let num15 = 15;
    let vector3 = Vec2::new(npc.x - num15 as f32, npc.y - num15 as f32);
    for _ in 0..crate::npc_death_dust::death_dust_count(npc, 120) {
        let idx = dust.new_dust(
            rng, dust_ctx, world, vector3, w as i32 + num15 * 2, h as i32 + num15 * 2,
            5, 0.0, 0.0, 0, Color::default(), 1.5,
        );
        // `:82915` — the velocity overwrite (the circular draw AFTER the
        // spawn's own rolls).
        dust.slot_mut(idx).velocity = next_vector2_circular(rng, 4.0, 4.0);
    }
    // `:82918-82924` — the 7 gores.
    let vector4 = Vec2::new(npc.vx, npc.vy) * 0.6;
    let b = bottom(npc);
    let c = center(npc);
    let t = top(npc);
    let s = npc.scale;
    gore.new_gore(rng, world, b + Vec2::new(-10.0, 0.0), vector4, 1274, s); // :82918
    gore.new_gore(rng, world, b + Vec2::new(10.0, 0.0), vector4, 1274, s); // :82919
    gore.new_gore(rng, world, c, vector4, 1272, s); // :82920
    gore.new_gore(rng, world, c + Vec2::new(-10.0, 0.0), vector4, 1273, s); // :82921
    gore.new_gore(rng, world, c + Vec2::new(10.0, 0.0), vector4, 1273, s); // :82922
    gore.new_gore(rng, world, t, vector4, 1270, s); // :82923
    gore.new_gore(rng, world, t, vector4, 1271, s); // :82924
}

/// The Empress 636 death's dust loop (`NPC.cs:82945-82955`) — 50 dusts,
/// each `Next(2)` (the type selector) then the type-67/69 `NewDust`
/// internals (the 6 default-block draws; neither type hits a tweak,
/// `Dust.cs:221-259`). The type-67 arm passes `hitDirection`, the 69 arm
/// `2 * hitDirection` (`:82949`/`:82953`), and the Y speed is `-1f`.
pub fn empress_hit_dust_draws(
    npc: &Npc,
    hit_direction: i32,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    rng: &mut UnifiedRandom,
    world: &World,
) {
    let (w, h) = npc.size();
    let pos = Vec2::new(npc.x, npc.y);
    for _ in 0..50 {
        // `:82947` — the `Next(2)` selector.
        let ty = if rng.next_max(2) == 0 { 67 } else { 69 };
        // `:82949`/`:82953` — the speed-X argument.
        let sx = if ty == 67 {
            hit_direction as f32
        } else {
            2.0 * hit_direction as f32
        };
        // The NewDust default block (`Dust.cs:153-193`): position X, Y,
        // velocity X, Y, the frame row, the scale — SIX draws. The
        // pressure-band gate is the pool's (a fresh pool's low slots hit
        // no band); the off-screen cull draws nothing.
        dust.new_dust(
            rng, dust_ctx, world, pos, w as i32, h as i32, ty, sx, -1.0, 0,
            Color::default(), 1.0,
        );
    }
}

/// The Empress 636 death's FIRST gore (`NPC.cs:82957`, site 30): type
/// 1262 at `position + (10,-20)`, velocity ×0.6. The remaining 8 gores
/// (`:82958-82965`) are wave B. The dust draws MUST run first (the C#
/// order) — the caller runs [`empress_hit_dust_draws`] before this fn.
fn empress_first_gore(
    npc: &Npc,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
) {
    let vector5 = Vec2::new(npc.vx, npc.vy) * 0.6;
    gore.new_gore(
        rng, world,
        Vec2::new(npc.x + 10.0, npc.y - 20.0),
        vector5, 1262, npc.scale,
    );
}

/// The Empress 636 death's gore TAIL (`NPC.cs:82958-82965`, wave-B sites
/// 31-38): the remaining 8 body gores at velocity ×0.6, in source order.
/// The caller runs [`empress_hit_dust_draws`] + [`empress_first_gore`]
/// first (the C# order).
pub(crate) fn empress_tail_gores(
    npc: &Npc,
    gore: &mut GorePool,
    rng: &mut UnifiedRandom,
    world: &World,
) {
    let vector5 = Vec2::new(npc.vx, npc.vy) * 0.6;
    let p = Vec2::new(npc.x, npc.y);
    let s = npc.scale;
    gore.new_gore(rng, world, p + Vec2::new(10.0, 40.0), vector5, 1263, s); // :82958
    gore.new_gore(rng, world, p + Vec2::new(50.0, 20.0), vector5, 1264, s); // :82959
    gore.new_gore(rng, world, p + Vec2::new(-10.0, -20.0), vector5, 1265, s); // :82960
    gore.new_gore(rng, world, p, vector5, 1266, s); // :82961
    gore.new_gore(rng, world, p + Vec2::new(-20.0, -20.0), vector5, 1267, s); // :82962
    gore.new_gore(rng, world, p + Vec2::new(-20.0, 10.0), vector5, 1268, s); // :82963
    gore.new_gore(rng, world, p + Vec2::new(60.0, -20.0), vector5, 1267, s); // :82964
    gore.new_gore(rng, world, p + Vec2::new(60.0, 10.0), vector5, 1268, s); // :82965
}

/// `NPC.HitEffect(hitDirection, dmg)` (`NPC.cs:82647-91498`) — wave A:
/// the first 30 gore sites in source order. `npc.hp` is `this.life` AT
/// THE CALL (the strike writes it before calling, `:82474`); the death
/// halves here use the flat counts. Returns the side-effects the wiring
/// caller owes.
///
/// The live (`life > 0`) dust halves are a different lane: the 690
/// every-strike burst (`:82785-82790`), the 661/521 hit loops (`:82821`/
/// `:82876`), the 668/636 dmg-scaled loops (`:82899`/`:82927`) and the
/// 667 hit-arm gore twin all replay from the strike snapshots in
/// `npc_hit_dust.rs`, drained by `world_sim/npcs.rs` before this death
/// dispatch. They are NOT re-run here (a dead NPC skips every `life > 0`
/// arm). The 686 hit-half has no gore (the burst is `life <= 0`-gated,
/// `:82751`).
///
/// ORDERING (C# `NPC.cs:82656`): [`party_hat_block`] and the daybreak arm
/// are `HitEffect`'s FIRST two statements, i.e. they run BEFORE the 588/589
/// death dust (`npc_death_dust.rs:827`) and everything below. The death
/// caller runs [`hit_effect_head`] ahead of the death dust lanes and then
/// [`hit_effect_tail`] after (`world_sim/npcs.rs`): executing this fn as one
/// unit after them swaps the party-hat `NewGore` kicks behind the dust
/// burst's draws. Kept as the self-contained entry point for the tests.
pub fn hit_effect(
    npc: &mut Npc,
    npc_type: i32,
    inputs: &HitEffectInputs,
    hit_direction: i32,
    dmg: f64,
    gore: &mut GorePool,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    rng: &mut UnifiedRandom,
    world: &World,
) -> HitEffectOutcome {
    let outcome = hit_effect_head(npc, npc_type, inputs, gore, dust, dust_ctx, rng, world);
    hit_effect_tail(
        npc, npc_type, inputs, hit_direction, dmg, gore, dust, dust_ctx, rng, world, outcome,
    )
}

/// `NPC.HitEffect`'s FIRST two statements (`NPC.cs:82656-82750`): the
/// party-hat gore block then the daybreak dust arm. The death caller runs
/// this BEFORE the 588/589 death dust lane — the C#'s 588/589 dust is far
/// below at `:89118-89121`, so the party-hat `NewGore` kicks and the
/// daybreak dust draws precede it. Takes `&Npc` (both arms are read-only
/// over the corpse).
#[allow(clippy::too_many_arguments)]
pub fn hit_effect_head(
    npc: &Npc,
    npc_type: i32,
    inputs: &HitEffectInputs,
    gore: &mut GorePool,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    rng: &mut UnifiedRandom,
    world: &World,
) -> HitEffectOutcome {
    let mut outcome = HitEffectOutcome::default();
    // `:82656-82725` — the party-hat block (sites 1-14).
    party_hat_block(npc, npc_type, inputs, gore, rng, world);
    // `:82726-82750` — the daybreak arm.
    if inputs.daybreak && npc.hp <= 0 {
        daybreak_arm(npc, dust, dust_ctx, rng, world, &mut outcome);
    }
    outcome
}

/// `NPC.HitEffect`'s remaining statements (`NPC.cs:82751` onward): every
/// `life <= 0` arm from the 686 burst down, then the wave-B chain. The
/// caller passes the [`hit_effect_head`] outcome through.
#[allow(clippy::too_many_arguments)]
pub fn hit_effect_tail(
    npc: &mut Npc,
    npc_type: i32,
    inputs: &HitEffectInputs,
    hit_direction: i32,
    dmg: f64,
    gore: &mut GorePool,
    dust: &mut DustPool,
    dust_ctx: &SpawnCtx,
    rng: &mut UnifiedRandom,
    world: &World,
    mut outcome: HitEffectOutcome,
) -> HitEffectOutcome {
    let _ = dmg; // wave B consumes it (the 551 CheckProgress gate); wave A's death arms use flat counts
    // `:82751` onward.
    // `:82751-82784` — the BoundTownSlimePurple 686 (sites 15-18).
    // The aiStyle-125 pop already ran this arm INLINE (`NPC.cs:44217`) and
    // marked the pop (`Npc::balloon_pop_rewind`, the 594 precedent below):
    // skip the canonical copy there so the burst/transform run exactly once.
    if npc_type == 686 && npc.hp <= 0 && npc.balloon_pop_rewind.is_none() {
        balloon_686_burst(npc, gore, rng, world);
        // `:82773-82774` — `position = Bottom + (0,48)` then Transform(680).
        // The request is RETURNED: the batch caller runs on a dead clone
        // (a `wants_transform` write here would never drain — S12 c1188).
        let b = bottom(npc);
        npc.x = b.x;
        npc.y = b.y + 48.0;
        outcome.transform_to = Some((680, npc.x, npc.y));
        // `:82775-82782` — the unlock lives inside
        // `if (!NPC.unlockedSlimePurpleSpawn)`; only report the write when
        // the World flag is still down (the caller raises it).
        if !world.unlocked_slime_purple_spawn {
            outcome.unlock_slime_purple = true;
        }
    }
    // `:82792-82820` — the Windy Balloon 594 (sites 19-22).
    if npc_type == 594 && npc.hp <= 0 {
        // The aiStyle-113 pop calls HitEffect INLINE (`NPC.cs:48527` /
        // `:48638`) and `npc.rs::ai_113_balloon`'s pop already paid the
        // identical 594 burst at the pop turn; `balloon_pop_rewind` is the
        // pop's marker (`npc.rs:5301`), so skip the canonical copy there
        // and keep the burst to ONE per pop (S12 c1188). A strike-kill
        // carries no pop mark and still pays it here.
        if npc.balloon_pop_rewind.is_none() {
            // `:82794-82795` — `1125 + (int)(ai[2] - 1) * 3`.
            let base = 1125 + (npc.ai[2] - 1.0) as i32 * 3;
            queen_burst(npc, base, gore, rng, world);
        }
        outcome.windy_balloon_slave_release = true;
    }
    // `:82899-82925` — the Deerclops 668 death (sites 23-29).
    if npc_type == 668 && npc.hp <= 0 {
        deerclops_death(npc, dust, dust_ctx, gore, rng, world);
    }
    // `:82927-82965` — the Empress 636 death: the 50-dust spawn then the
    // FIRST gore (site 30). The 8-gore tail is wave B.
    if npc_type == 636 && npc.hp <= 0 {
        empress_hit_dust_draws(npc, hit_direction, dust, dust_ctx, rng, world);
        empress_first_gore(npc, gore, rng, world);
    }
    // W4-e5 (wave B): the 636 tail (sites 31-38) then the 657/658-660/667
    // + DD2 arms — the same `life <= 0` gates, source order.
    if npc_type == 636 && npc.hp <= 0 {
        empress_tail_gores(npc, gore, rng, world);
    }
    crate::npc_hit_effect_b::hit_effect_b(npc, npc_type, hit_direction, dmg, gore, dust, dust_ctx, rng, world, &mut outcome);
    outcome
}

// ---- witness tests (WRITTEN, NOT RUN — code-only mode, no compiler) ----
#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc::NpcKind;

    fn air() -> World {
        World::new("t".into(), 200, 200)
    }

    fn ctx() -> SpawnCtx {
        SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(1920.0, 1080.0),
            max_dust_to_draw: 6000,
        }
    }

    /// A boss-shaped stand-in: the unported types ride a placeholder kind
    /// with the C# box through `size_override` (the style50 precedent).
    fn boss(x: f32, y: f32, w: f32, h: f32) -> Npc {
        let mut n = Npc::new(NpcKind::Zombie, x, y, 100, 0.0);
        n.size_override = Some((w, h));
        n.hp = 0;
        n.scale = 1.0;
        n
    }

    /// `NPC.cs:82660-82705` — the 13 head rows, both shimmer states; 229
    /// spawns nothing shimmered.
    #[test]
    fn w4_d55_the_party_hat_head_rows_match_the_csharp() {
        let rows = [
            (38, 927, 1298), (207, 928, 1305), (17, 929, 1321),
            (18, 930, 1325), (227, 931, 1331), (142, 933, 1339),
            (453, 934, 1343), (178, 935, 1348), (353, 936, 1351),
            (368, 937, 1363), (108, 938, 1373), (588, 1112, 1311),
        ];
        for (ty, normal, shimmered) in rows {
            assert_eq!(party_hat_gore_type(ty, false), Some(normal));
            assert_eq!(party_hat_gore_type(ty, true), Some(shimmered));
        }
        assert_eq!(party_hat_gore_type(229, false), Some(932));
        assert_eq!(party_hat_gore_type(229, true), None);
        assert_eq!(party_hat_gore_type(22, false), None); // no row
    }

    /// `NPC.cs:67505-67521` — the hash: "Andrew" (6 + 'A'=65 = 71),
    /// whoAmI 0, moonPhase 0, dayTime → num2 = -1, dir +1 → 70 → %5 = 0
    /// → ++ → 1 (Blue → 926).
    #[test]
    fn w4_d55_the_hat_colour_hash_matches_the_csharp() {
        assert_eq!(party_hat_color(true, "Andrew", 0, 0, true), 1);
        assert_eq!(party_hat_gore_of_color(1), 926);
        // The colour → gore rows (:82706-82724).
        assert_eq!(party_hat_gore_of_color(0), 926);
        assert_eq!(party_hat_gore_of_color(2), 939);
        assert_eq!(party_hat_gore_of_color(3), 940);
        assert_eq!(party_hat_gore_of_color(4), 941);
        assert_eq!(party_hat_gore_of_color(5), 942);
        // The gates: no hat / empty name → None (0).
        assert_eq!(party_hat_color(false, "Andrew", 0, 0, true), 0);
        assert_eq!(party_hat_color(true, "", 0, 0, true), 0);
        // The negative branch (+5 once): name "A" (1+65=66), whoAmI 0,
        // moonPhase 0, night → num2 = 0 → 66 % 5 = 1.
        assert_eq!(party_hat_color(true, "A", 0, 0, false), 1);
    }

    /// `NPC.cs:82757-82769` — the 686 burst consumes 8 draws per gore ×4
    /// on the strike stream, in the cited order; the twin replay mirrors
    /// the C# argument draws + the NewGore kicks.
    #[test]
    fn w4_d55_the_queen_burst_draws_eight_per_gore_in_order() {
        let w = air();
        let mut n = boss(100.0, 100.0, 40.0, 40.0);
        n.rotation = 0.3;
        let mut gore = GorePool::new();
        let mut rng = UnifiedRandom::new(7);
        queen_burst(&n, 1143, &mut gore, &mut rng, &w);
        // The twin: the same draws by hand (Circular = unit + radius).
        let mut twin = UnifiedRandom::new(7);
        let circular = |r: &mut UnifiedRandom, hw: f32, hh: f32| {
            let a = std::f32::consts::PI * 2.0 * r.next_float();
            let u = Vec2::new((a as f64).cos() as f32, (a as f64).sin() as f32);
            let rad = r.next_float();
            Vec2::new(u.x * hw * rad, u.y * hh * rad)
        };
        for _ in 0..3 {
            let _p = circular(&mut twin, 15.0, 15.0);
            let _v = circular(&mut twin, 2.0, 2.0);
            let _ty = twin.next_max(3);
            let _ky = twin.next_range(10, 31); // NewGore Y kick
            let _kx = twin.next_range(-20, 21); // NewGore X kick
            let _drop = twin.next_float();
        }
        let _p = circular(&mut twin, 5.0, 5.0);
        let _v = circular(&mut twin, 2.0, 2.0);
        let _ky = twin.next_range(10, 31);
        let _kx = twin.next_range(-20, 21);
        let _drop = twin.next_float();
        assert_eq!(rng.peek(), twin.peek(), "the burst mirrors the C# draws");
        // Four gores landed (the pool's first four slots).
        let active = gore.slots()[..4].iter().filter(|g| g.active).count();
        assert_eq!(active, 4);
    }

    /// `NPC.cs:82918-82924` — the Deerclops death: 7 gores, the types and
    /// anchors in source order, velocity ×0.6 + the NewGore kicks.
    #[test]
    fn w4_d55_the_deerclops_death_spawns_the_seven_body_gores() {
        let w = air();
        let mut n = boss(100.0, 100.0, 60.0, 80.0);
        n.vx = 2.0;
        n.vy = -1.0;
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(3);
        deerclops_death(&n, &mut dust, &ctx(), &mut gore, &mut rng, &w);
        let types: Vec<i32> = gore.slots()[..7].iter().map(|g| g.gore_type).collect();
        assert_eq!(types, vec![1274, 1274, 1272, 1273, 1273, 1270, 1271]);
        // The velocity is ×0.6 plus the kicks (the Y lift is negative).
        for g in &gore.slots()[..7] {
            assert!(g.velocity.y < -0.6, "the kick lifts: {:?}", g.velocity);
        }
        // The 120-dust burst ran first (the pool holds the dust).
        let dust_active = dust.slots().iter().filter(|d| d.active).count();
        assert!(dust_active >= 100, "the burst spawned: {dust_active}");
    }

    /// `NPC.cs:82945-82957` — the Empress death: the 50-dust spawn (the
    /// 7-draw census each) then the first gore's two kicks.
    #[test]
    fn w4_d55_the_empress_death_draws_the_dust_census_then_the_first_gore() {
        let w = air();
        let n = boss(100.0, 100.0, 40.0, 40.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(11);
        empress_hit_dust_draws(&n, 1, &mut dust, &ctx(), &mut rng, &w);
        empress_first_gore(&n, &mut gore, &mut rng, &w);
        let mut twin = UnifiedRandom::new(11);
        for _ in 0..50 {
            let _sel = twin.next_max(2);
            let _px = twin.next_max(36);
            let _py = twin.next_max(36);
            let _vx = twin.next_range(-20, 21);
            let _vy = twin.next_range(-20, 21);
            let _row = twin.next_max(3);
            let _scale = twin.next_range(-20, 21);
        }
        let _ky = twin.next_range(10, 31);
        let _kx = twin.next_range(-20, 21);
        assert_eq!(rng.peek(), twin.peek(), "the census + the first gore mirror");
        // `:82945-82955` — the 50 dusts are spawned now (not just drawn).
        let dust_active = dust.slots().iter().filter(|d| d.active).count();
        assert_eq!(dust_active, 50, "the Empress death spawns the 50 dusts");
        assert_eq!(gore.slot(0).gore_type, 1262);
        assert_eq!(gore.slot(0).position, Vec2::new(110.0, 80.0));
    }

    /// The full wave-A dispatch on a 686: the burst + the transform
    /// request + the unlock outcome; the party-hat/daybreak gates stay
    /// off for a non-town NPC.
    #[test]
    fn w4_d55_the_dispatch_runs_the_686_arm_and_returns_the_seams() {
        let w = air();
        let mut n = boss(100.0, 100.0, 40.0, 40.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(5);
        let out = hit_effect(
            &mut n, 686, &HitEffectInputs::default(), 1, 10.0,
            &mut gore, &mut dust, &ctx(), &mut rng, &w,
        );
        assert!(out.unlock_slime_purple);
        // S12 c1188 — the Transform(680) request is an OUTCOME, not a
        // dead-clone `wants_transform` write.
        assert_eq!(out.transform_to, Some((680, 120.0, 188.0)));
        assert_eq!(n.wants_transform, None, "no dead-clone request");
        assert!(out.daybreak_add_buff.is_none());
        assert!(!out.windy_balloon_slave_release);
        // position = Bottom + (0,48): Bottom = (120,140) → (120,188).
        assert_eq!((n.x, n.y), (120.0, 188.0));
    }

    /// The 686 arm is skipped after an aiStyle-125 pop (the inline
    /// `style125_step` HitEffect already paid the burst + transform, and
    /// `balloon_pop_rewind` is the pop marker) — single execution; a
    /// strike-kill (no pop mark) still pays it here.
    #[test]
    fn w4_d55_the_686_arm_skips_the_burst_after_an_ai_pop() {
        let w = air();
        let mut n = boss(100.0, 100.0, 40.0, 40.0);
        n.balloon_pop_rewind = Some(9.0);
        let mut gore = GorePool::new();
        let mut dust = DustPool::new();
        let mut rng = UnifiedRandom::new(5);
        let twin = UnifiedRandom::new(5);
        let out = hit_effect(
            &mut n, 686, &HitEffectInputs::default(), 1, 10.0,
            &mut gore, &mut dust, &ctx(), &mut rng, &w,
        );
        assert_eq!(rng.peek(), twin.peek(), "the pop already drew the burst");
        assert!(gore.slots().iter().all(|g| !g.active), "no double gores");
        assert_eq!(out.transform_to, None, "the pop already transformed");
        assert!(!out.unlock_slime_purple, "the pop already raised the latch");
        assert_eq!((n.x, n.y), (100.0, 100.0), "no second re-anchor");
    }

    /// S12 c1188 — the 594 Windy Balloon burst runs ONCE: after an
    /// aiStyle-113 pop (the `balloon_pop_rewind` marker) the inline
    /// `balloon_hit_effect` already paid it (`NPC.cs:48527` / `:48638`),
    /// so the canonical arm only reports the slave release; a strike-kill
    /// (no pop mark) still pays the 3 colour gores + the 1146 crystal.
    #[test]
    fn w4_d55_the_594_arm_skips_the_burst_after_an_ai_pop() {
        let w = air();
        let mut dust = DustPool::new();
        let inputs = HitEffectInputs::default();
        // AI pop: the marker is set → no gores, no draws, release reported.
        let mut n = boss(100.0, 100.0, 40.0, 40.0);
        n.balloon_pop_rewind = Some(9.0);
        n.ai[2] = 2.0;
        let mut gore = GorePool::new();
        let mut rng = UnifiedRandom::new(5);
        let twin = UnifiedRandom::new(5);
        let out = hit_effect(
            &mut n, 594, &inputs, 1, 10.0,
            &mut gore, &mut dust, &ctx(), &mut rng, &w,
        );
        assert_eq!(rng.peek(), twin.peek(), "the pop already drew the burst");
        assert!(gore.slots().iter().all(|g| !g.active), "no double gores");
        assert!(out.windy_balloon_slave_release);
        // Strike-kill: no pop mark → the canonical arm pays the 4 gores
        // (1125 + (2-1)*3 + Next(3) = 1128..1130, then the 1146 crystal).
        let mut n = boss(100.0, 100.0, 40.0, 40.0);
        n.ai[2] = 2.0;
        let mut gore = GorePool::new();
        let mut rng = UnifiedRandom::new(5);
        let out = hit_effect(
            &mut n, 594, &inputs, 1, 10.0,
            &mut gore, &mut dust, &ctx(), &mut rng, &w,
        );
        let active = gore.slots()[..4].iter().filter(|g| g.active).count();
        assert_eq!(active, 4, "the 594 burst (3 colour + crystal)");
        for g in &gore.slots()[..3] {
            assert!((1128..=1130).contains(&g.gore_type), "type {}", g.gore_type);
        }
        assert_eq!(gore.slots()[3].gore_type, 1146);
        assert_ne!(rng.peek(), twin.peek(), "the strike-kill paid the draws");
        assert!(out.windy_balloon_slave_release);
    }

    /// `NPC.cs:6744-6754` - the shimmer gate: variation 1 AND the
    /// ShimmerTownTransform row.
    #[test]
    fn w4_d55_the_shimmer_gate_needs_variation_one_and_the_row() {
        assert!(is_shimmer_variant(22, 1)); // the Guide is in the set
        assert!(!is_shimmer_variant(22, 0));
        assert!(!is_shimmer_variant(1, 1)); // the slime is not
    }
}
