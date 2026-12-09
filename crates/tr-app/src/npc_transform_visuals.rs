//! W4-c10 sweep — `NPC.TransformVisuals(int oldType, int newType)`
//! (`NPC.cs:80963-81033`), the visuals half of `NPC.Transform`
//! (`:81136` calls it after the SetDefaults swap + the ai overrides).
//! The body is censused in the C# draw order (the dust/gore BODIES are
//! the documented visual skip, the `npc_ai_empress.rs::new_dust_draws`
//! convention) and returns the one sound cue as an intent (the
//! `wants_sound` pattern).
//!
//! POOL PRESSURE: [`transform_visuals`] is the pool-less entry — it
//! assumes the census's empty pool and so rolls ONLY the six
//! default-block draws (`Dust.cs:170-190`).
//! [`transform_visuals_with_pressure`] models the real allocator when
//! handed the live pool state: `Dust.NewDust` scans from the first
//! inactive slot and rolls ONE pressure-band draw there
//! (`Dust.cs:103-152`) — `Next(4)`/`Next(3)`/`Next(2)`/`Next(4)`/
//! `Next(5)` above the 0.9/0.8/0.7/0.6/0.5 fractions of
//! `Main.maxDustToDraw` — and a refusal returns 6000 BEFORE the six
//! internals. The caller's post-spawn draws still run on a refusal
//! (`:80981`/`:81003-81005`), so only the six are skipped. This is the
//! band block `tr_core::particles::DustPool::new_dust` already ports
//! (`particles.rs:532-558`).
//!
//! KNOWN DEVIATION (the pool-less [`transform_visuals`] entry only;
//! recorded here because nothing in `docs/ANALYSIS.md` covers it):
//! above half of `Main.maxDustToDraw` (3000 of the live 6000) the shared
//! `Main.rand` stream is short one band draw per spawn, and a refusal's
//! skipped six are not modelled. Wiring the five live `npc.rs` call
//! sites to [`transform_visuals_with_pressure`] (pass the pool's first
//! inactive slot + `SpawnCtx::max_dust_to_draw`) closes it; that
//! argument lives outside this module's lane (`npc.rs:13536`, `:23664`,
//! `:26883`, `:29236`, `:29354`; witness `:57363`). The off-screen/menu
//! guards (`Dust.cs:77-101`) are also the caller's zero-draw contract
//! and are not modelled here.
//!
//! THE WATERFOWL VERDICT (the W4-c10 census): NONE of the eight
//! waterfowl transform pairs — the dry landing's 363→362 / 365→364 /
//! 603→602 / 609→608 (`NPC.cs:34760`) and the takeoff's 362→363 /
//! 364→365 / 602→603 / 608→609 (`:53182`) — matches ANY arm below.
//! The takeoff/landing transforms are VISUALLY SILENT: zero draws,
//! zero cues. The `netOffset` add/subtract pair (`:80965`/`:81032`)
//! brackets the whole body but is zero on the host/single-player
//! (the port's `net_offset` doc, `npc.rs`), so it folds to a no-op.
//!
//! The five arms (the C#'s exact structure — the first three are an
//! if/else-if chain, the last two are INDEPENDENT ifs, `:81008`/
//! `:81020`; no pair matches two arms, so the distinction is
//! unreachable but kept):
//! * 158↔159 (VampireBat↔Vampire, `:80966-80975`): `SoundID.Item8`
//!   at `base.position` + THREE gore-99 spawns at (x, y−10),
//!   (x, y+h/2−10), (x, y+h−10) — the INTEGER `base.height / 2`
//!   (`(float)(base.height / 2)`), each `velocity *= 0.3`. Per gore
//!   `Gore.NewGore` draws its two kicks: `Next(10, 31)` Y then
//!   `Next(-20, 21)` X (`Gore.cs:1327-1328`; `ChildSafety.Disabled`
//!   is true, `ChildSafety.cs:33`, so the dangerous-gore re-roll
//!   never fires). SIX draws + the cue. Neither kind is ported.
//! * 478→479 (MothronEgg→MothronSpawn, `:80976-80990`): THIRTY
//!   dust-238 (`NewDust(position, w, h, 238, 0, -2)` — six internal
//!   draws each, `Dust.cs:170-175`/`:190`; 238 matches no type arm
//!   `:214-252`) each followed by the `Next(2)` noGravity gate; then
//!   FOUR gores 684/685/686/684+`Next(3)` — the last's `Next(3)` is
//!   an ARGUMENT, drawn BEFORE that gore's two kicks. 30×7 + 3×2 +
//!   (1+2) = 219 draws. Neither kind is ported.
//! * 406→405 (StardustCellSmall→Big, `:80991-81007`): the count
//!   `Next(10, 21)` (`:80993`) then the angle `NextFloat` (`:80994`);
//!   per dust: `NewDust(Center, 0, 0, 229)` (w/h clamp to 5 → six
//!   internals) THEN the scale `NextFloat` (`:81003`) THEN the
//!   fadeIn `NextFloat` (`:81005`) — the position/velocity writes
//!   between them draw nothing. 2 + count×8 draws. Both kinds ARE
//!   ported; WIRED (W4-c10 final): `update_stardust_cell`'s growth
//!   flip calls the census at the C# position (after the kind swap).
//! * 428→427 (VortexLarva→VortexHornet, `:81008-81019`): TWENTY
//!   dust, each `Utils.SelectRandom(Main.rand, 229, 240)` =
//!   `Next(2)` (`Utils.cs:2459-2462`, drawn as the NewDust type
//!   ARGUMENT, before the six internals) then the scale `NextFloat`
//!   (`:81015`). 20×8 = 160 draws. Ported as VortexHeadcrab→
//!   VortexAlien; WIRED (W4-c10 final): `update_vortex_headcrab`'s
//!   metamorphosis flip calls the census.
//! * 427→426 (VortexHornet→VortexHornetQueen, `:81020-81031`):
//!   THIRTY dust, each `SelectRandom(Main.rand, 229, 240, 240)` =
//!   `Next(3)` then six internals then the scale `NextFloat`
//!   (`:81027`). 30×8 = 240 draws. Ported as VortexAlien→
//!   VortexHunter; WIRED (W4-c10 final): `update_vortex_alien`'s
//!   metamorphosis flip calls the census.
//!
//! ACTIVATION CONTRACT (W4-c10 final, the per-kind flip-site census):
//! the three PORTED pairs above are wired at their in-place kind
//! flips (`npc.rs`); the two UNPORTED pairs stay module-ready —
//! 158↔159 (VampireBat/Vampire) is claimed by W4-d36's band
//! (research/109-d36: 159 Vampire ports at proto 762+; 158 VampireBat
//! skipped to g8 per 108-E2; the flip callers `NPC.cs:23353`/`:58850`
//! ride `npc_ai_style14::bat_ai`'s cited unported branch + the
//! aiStyle-3 vampire arm), and 478→479 (MothronEgg/MothronSpawn) is
//! claimed by W4-d40's 421-490 band (both kinds rostered on their tip,
//! the aiStyle-89 egg timer's `Transform(479)` at `NPC.cs:38380` is
//! their wiring step). When those lanes land their flips they call
//! `transform_visuals(old, new, w, h, rng)` with the NEW type's
//! SetDefaults box — the vampire arm's cue returns `Item8` for the
//! caller's `wants_sound` queue.
//!
//! CODE-ONLY MODE (W4-c10 sweep): the witnesses at the bottom are
//! WRITTEN NOT RUN; every expected count is hand-derived from the
//! cited lines.
#![allow(dead_code)] // the vampire/mothron arms await their lanes' kinds (the activation contract above)

use tr_core::particles::DUST_SENTINEL;
use tr_core::UnifiedRandom;

/// The cue `TransformVisuals` plays: `SoundID.Item8` =
/// `LegacySoundStyle(2, 8)` at `base.position` (the 158↔159 arm,
/// `:80968`). The caller queues it on `wants_sound`
/// (`NpcSoundCue::Item8`, the caster-puff precedent).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransformCue {
    Item8,
}

/// The live `DustPool` state that `Dust.NewDust`'s pressure bands key on
/// (`Dust.cs:103-152`). `first_free_slot` is the first inactive index
/// the allocator's scan reaches (the C# `i`); `max_dust_to_draw` is
/// `Main.maxDustToDraw`. The pool must not spawn between a transform's
/// dust calls while the band cursor is threaded through — the C# loop is
/// synchronous, so the admitted slots stay consecutive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DustPressure {
    /// `Dust.cs:103-108`/`:114` — the scanned slot `i`.
    pub first_free_slot: usize,
    /// `Main.maxDustToDraw` (`Dust.cs:114` passim).
    pub max_dust_to_draw: i32,
}

/// `Dust.NewDust`'s six default-block draws (`Dust.cs:170-175`,
/// `:190`) — the `npc_ai_empress.rs::new_dust_draws` shape, kept
/// local so that file stays byte-identical this round. Callers that
/// know the pool's occupancy go through [`census_new_dust`], which rolls
/// the pressure band first (`Dust.cs:114-152`).
fn new_dust_draws(rng: &mut UnifiedRandom, width: i32, height: i32) {
    let w = width.max(5); // `Dust.cs:155-162`
    let h = height.max(5);
    let _ = rng.next_max(w - 4); // :170 position.X
    let _ = rng.next_max(h - 4); // :171 position.Y
    let _ = rng.next_range(-20, 21); // :172 velocity.X
    let _ = rng.next_range(-20, 21); // :173 velocity.Y
    let _ = rng.next_max(3); // :175 frame.Y
    let _ = rng.next_range(-20, 21); // :190 scale
}

/// The five `Dust.NewDust` pool-pressure bands (`Dust.cs:114-148`): one
/// `Next(…)` roll on the caller's stream for the scanned first-free slot,
/// `false` for the C# `return 6000` refusal (the six internals are then
/// skipped). An exhausted scan (`i >= DUST_SENTINEL`) refuses with zero
/// draws (`Dust.cs:103-108`, `:253-255`); the `else` arm's `dCount = 0`
/// (`:149-152`) belongs to the caller's pool, so it is not modelled here.
fn new_dust_admitted(rng: &mut UnifiedRandom, slot: usize, max_dust_to_draw: i32) -> bool {
    if slot >= DUST_SENTINEL {
        return false;
    }
    let i = slot as f64;
    let max = max_dust_to_draw as f64;
    if i > max * 0.9 {
        rng.next_max(4) == 0 // `:114-120`
    } else if i > max * 0.8 {
        rng.next_max(3) == 0 // `:121-127`
    } else if i > max * 0.7 {
        rng.next_max(2) != 0 // `:128-134`
    } else if i > max * 0.6 {
        rng.next_max(4) != 0 // `:135-141`
    } else if i > max * 0.5 {
        rng.next_max(5) != 0 // `:142-148`
    } else {
        true
    }
}

/// One `Dust.NewDust` census: the pressure band for `slot`
/// (`Dust.cs:114-148`), then — only when admitted — the six
/// default-block draws. `slot` advances past the newly occupied index on
/// an admit and stays put on a refusal (the next call rescans to the same
/// index, `Dust.cs:103-108`). `pressure = None` is the pool-less census
/// (the documented assumed-empty pool); it always rolls the six.
/// Returns whether the spawn was admitted.
fn census_new_dust(
    rng: &mut UnifiedRandom,
    width: i32,
    height: i32,
    slot: &mut usize,
    pressure: Option<DustPressure>,
) -> bool {
    let Some(p) = pressure else {
        new_dust_draws(rng, width, height);
        return true;
    };
    if !new_dust_admitted(rng, *slot, p.max_dust_to_draw) {
        return false;
    }
    new_dust_draws(rng, width, height);
    *slot += 1;
    true
}

/// `Gore.NewGore`'s two velocity kicks (`Gore.cs:1327-1328`): the Y
/// lift `Next(10, 31)` FIRST, then the X kick `Next(-20, 21)`. The
/// body (frame/sticky/scale) draws nothing else —
/// `ChildSafety.Disabled` is true (`ChildSafety.cs:33`).
fn new_gore_kicks(rng: &mut UnifiedRandom) {
    let _ = rng.next_range(10, 31);
    let _ = rng.next_range(-20, 21);
}

/// `NPC.TransformVisuals` (`NPC.cs:80963-81033`) — the draw census +
/// the cue intent. `old_type`/`new_type` are the VANILLA ids (the
/// C#'s `this.type`; the port's `cs_id`), `width`/`height` the NEW
/// type's `SetDefaults` box (the body runs after the swap). Returns
/// the one cue the matched arm plays, `None` for every silent pair
/// (including ALL EIGHT waterfowl pairs — the census verdict).
///
/// This is the pool-less entry: the `Dust.NewDust` pressure bands are
/// assumed clear (the documented deviation in the module header). Use
/// [`transform_visuals_with_pressure`] with the live pool state for the
/// faithful draw count under pool pressure.
pub fn transform_visuals(
    old_type: i32,
    new_type: i32,
    width: i32,
    height: i32,
    rng: &mut UnifiedRandom,
) -> Option<TransformCue> {
    transform_visuals_with_pressure(old_type, new_type, width, height, rng, None)
}

/// `NPC.TransformVisuals` with the live `Dust.NewDust` pool state:
/// `pressure = Some(..)` rolls the real pressure band before each dust
/// spawn (`Dust.cs:114-148`) and skips its six internals on a refusal,
/// exactly like the C# allocator. `None` reproduces the pool-less census.
pub fn transform_visuals_with_pressure(
    old_type: i32,
    new_type: i32,
    width: i32,
    height: i32,
    rng: &mut UnifiedRandom,
    pressure: Option<DustPressure>,
) -> Option<TransformCue> {
    let mut slot = pressure.map_or(0, |p| p.first_free_slot);
    // `:80966-80975` — the vampire flip: Item8 + three gore-99.
    if (old_type == 158 && new_type == 159) || (old_type == 159 && new_type == 158) {
        for _ in 0..3 {
            new_gore_kicks(rng);
        }
        return Some(TransformCue::Item8);
    } else if old_type == 478 && new_type == 479 {
        // `:80978-80985` — thirty dust-238 + the Next(2) gate each.
        for _ in 0..30 {
            let _ = census_new_dust(rng, width, height, &mut slot, pressure);
            let _ = rng.next_max(2); // :80981 noGravity gate
        }
        // `:80986-80989` — gores 684/685/686 then 684 + Next(3):
        // the type roll is the ARGUMENT, drawn before the kicks.
        for _ in 0..3 {
            new_gore_kicks(rng);
        }
        let _ = rng.next_max(3); // :80989 the 684+Next(3) pick
        new_gore_kicks(rng);
        return None;
    } else if old_type == 406 && new_type == 405 {
        // `:80993-80994` — the count then the angle.
        let count = rng.next_range(10, 21);
        let _ = rng.next_float();
        for _ in 0..count {
            // `:80998` — NewDust(Center, 0, 0, 229): w/h clamp to 5.
            let _ = census_new_dust(rng, 0, 0, &mut slot, pressure);
            let _ = rng.next_float(); // :81003 scale
            let _ = rng.next_float(); // :81005 fadeIn
        }
        return None;
    }
    // `:81008-81019` — the larva→hornet dust ring (an INDEPENDENT if
    // in the C#, kept as its own test).
    if old_type == 428 && new_type == 427 {
        for _ in 0..20 {
            let _ = rng.next_max(2); // :81012 SelectRandom(229, 240)
            let _ = census_new_dust(rng, width, height, &mut slot, pressure);
            let _ = rng.next_float(); // :81015 scale
        }
    }
    // `:81020-81031` — the hornet→queen dust ring.
    if old_type == 427 && new_type == 426 {
        for _ in 0..30 {
            let _ = rng.next_max(3); // :81024 SelectRandom(229, 240, 240)
            let _ = census_new_dust(rng, width, height, &mut slot, pressure);
            let _ = rng.next_float(); // :81027 scale
        }
    }
    None
}

// =====================================================================
// Witness tests — WRITTEN, NOT RUN (code-only mode: no cargo/rustc).
// =====================================================================
#[cfg(test)]
mod tests {
    use super::*;

    /// THE WATERFOWL SILENCE — all eight takeoff/landing pairs
    /// (`NPC.cs:34760` / `:53182`) match no arm: zero draws, no cue.
    #[test]
    fn the_waterfowl_transforms_are_visually_silent() {
        for (old, new) in [
            (363, 362), (365, 364), (603, 602), (609, 608), // the dry landing
            (362, 363), (364, 365), (602, 603), (608, 609), // the takeoff
        ] {
            let mut rng = UnifiedRandom::new(42);
            let before = rng.clone();
            let cue = transform_visuals(old, new, 22, 26, &mut rng);
            assert_eq!(cue, None, "{old}→{new}: no cue");
            assert_eq!(rng, before, "{old}→{new}: zero draws");
        }
    }

    /// `:80966-80975` — the vampire flip: Item8 + 3×2 gore kicks,
    /// both directions.
    #[test]
    fn the_vampire_flip_plays_item8_and_six_kick_draws() {
        for (old, new) in [(158, 159), (159, 158)] {
            let mut a = UnifiedRandom::new(7);
            let mut b = UnifiedRandom::new(7);
            let cue = transform_visuals(old, new, 24, 26, &mut a);
            assert_eq!(cue, Some(TransformCue::Item8));
            for _ in 0..3 {
                let _ = b.next_range(10, 31);
                let _ = b.next_range(-20, 21);
            }
            assert_eq!(a, b, "{old}→{new}: exactly the six kicks");
        }
    }

    /// `:80976-80990` — the mothron hatch: 30×(6 dust + Next(2)) +
    /// 3×2 kicks + Next(3) + 2 kicks = 219 draws, no cue.
    #[test]
    fn the_mothron_hatch_censuses_219_draws() {
        let mut a = UnifiedRandom::new(9);
        let mut b = UnifiedRandom::new(9);
        assert_eq!(transform_visuals(478, 479, 30, 30, &mut a), None);
        for _ in 0..30 {
            for _ in 0..2 {
                let _ = b.next_max(26); // max(30,5)-4
            }
            let _ = b.next_range(-20, 21);
            let _ = b.next_range(-20, 21);
            let _ = b.next_max(3);
            let _ = b.next_range(-20, 21);
            let _ = b.next_max(2);
        }
        for _ in 0..3 {
            let _ = b.next_range(10, 31);
            let _ = b.next_range(-20, 21);
        }
        let _ = b.next_max(3);
        let _ = b.next_range(10, 31);
        let _ = b.next_range(-20, 21);
        assert_eq!(a, b, "the 219-draw order");
    }

    /// `:80991-81007` — the stardust growth: Next(10,21) count +
    /// NextFloat angle + count×(6 internals + 2 NextFloat), the
    /// count drawn from the SAME stream (the mirror replays it).
    #[test]
    fn the_stardust_growth_censuses_the_drawn_count() {
        for seed in 0..16 {
            let mut a = UnifiedRandom::new(seed);
            let mut b = UnifiedRandom::new(seed);
            assert_eq!(transform_visuals(406, 405, 44, 44, &mut a), None);
            let count = b.next_range(10, 21);
            let _ = b.next_float();
            for _ in 0..count {
                // NewDust(Center, 0, 0, 229): the 5-clamp.
                let _ = b.next_max(1);
                let _ = b.next_max(1);
                let _ = b.next_range(-20, 21);
                let _ = b.next_range(-20, 21);
                let _ = b.next_max(3);
                let _ = b.next_range(-20, 21);
                let _ = b.next_float(); // scale
                let _ = b.next_float(); // fadeIn
            }
            assert_eq!(a, b, "seed {seed}: 2 + count×8 draws");
        }
    }

    /// `:81008-81031` — the two vortex rings: 20×(Next(2)+6+float)
    /// and 30×(Next(3)+6+float); the SelectRandom draw precedes the
    /// NewDust internals (the type argument).
    #[test]
    fn the_vortex_rings_census_the_select_random_first() {
        let mut a = UnifiedRandom::new(3);
        let mut b = UnifiedRandom::new(3);
        assert_eq!(transform_visuals(428, 427, 40, 28, &mut a), None);
        for _ in 0..20 {
            let _ = b.next_max(2);
            let _ = b.next_max(36); // max(40,5)-4
            let _ = b.next_max(24); // max(28,5)-4
            let _ = b.next_range(-20, 21);
            let _ = b.next_range(-20, 21);
            let _ = b.next_max(3);
            let _ = b.next_range(-20, 21);
            let _ = b.next_float();
        }
        assert_eq!(a, b, "the larva ring: 160 draws");
        let mut a = UnifiedRandom::new(4);
        let mut b = UnifiedRandom::new(4);
        assert_eq!(transform_visuals(427, 426, 50, 62, &mut a), None);
        for _ in 0..30 {
            let _ = b.next_max(3);
            let _ = b.next_max(46);
            let _ = b.next_max(58);
            let _ = b.next_range(-20, 21);
            let _ = b.next_range(-20, 21);
            let _ = b.next_max(3);
            let _ = b.next_range(-20, 21);
            let _ = b.next_float();
        }
        assert_eq!(a, b, "the queen ring: 240 draws");
    }
}
