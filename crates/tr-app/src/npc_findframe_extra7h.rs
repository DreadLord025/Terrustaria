//! W4-f26 slice 7h — FindFrame extra wave 7h: the NEXT 8 TRULY
//! unclaimed case ids of `NPC.FindFrame` (`NPC.cs:67548-78323`) after
//! the 7g slice — **636/639-645** — the Hallow Boss (the Empress of
//! Light) + the seven gem squirrels (`ID/NPCID.cs:12343` +
//! `:12349-12361`).
//!
//! The window re-probed mechanically at THIS slice's census time
//! against the d44 master census refresh 3 (`c863a7a5`, the 130-kind
//! UNCLAIMED worklist) minus every pushed claim:
//!
//! * the f26 7d/7e/7f pushed claims (516/521/523-530/531/532/534-536)
//!   = 15 of the 130 (the refresh-3 stale rows);
//! * the f27 tip `1a24a133` slice-10 NEW claims (537-545) = 9 (549 is
//!   a FIX of its own kind, no count change; 533 port-covered);
//! * the d42 tip `2d7ac08c` LANDED find_frame arms = 38
//!   (578/580/582-586/590/591/593-603/608-614/616-620/624-629);
//! * the c4 tip `0df6964b` (581/587 style-44 + 592/607/615 style-16),
//!   the c8 tip `708522fc` (ADVANCED past `3705670d` — the new commits
//!   are the crawler finals/docs, the 606 arm unchanged), the e26 tip
//!   `048cca6c` (604/605 ladybugs) = 8 INLINE arms;
//! * the **g10 tip `5dee2865`** (NEW this census): its
//!   `npc_findframe_pet.rs` landed the town-pet humanoid-group arm —
//!   `npc.rs::find_frame` routes TownCat/TownDog/TownBunny + the eight
//!   town slimes to `town_pet_find_frame` = **11** of the 130
//!   (637/638/656/670/678-684); the `687 BoundTownSlimeYellow` is NOT
//!   in the arm's match — it stays unclaimed;
//! * the f26 slice-7g pushed claims (435/436/631/632/635) = 5;
//! * the d41 tip `5d036721` (the salamanders) greps ZERO for this
//!   slice's eight ids + kind names; the d40 tip `8fe1d6d3` stops at
//!   490; the d43 tip `a725acb0` IS the wave-3 base; every pushed
//!   findframe module seam + the g8/g9/g10/f17/f18 wire lanes grep
//!   ZERO for the eight (mechanical `\b<id> =>` + kind-name scan —
//!   the ONLY kind-name hits are the `creative_sacrifices.rs`
//!   sacrifice-count rows, data not arms);
//! * this branch's own `npc.rs` has no kind/arm for any of the eight.
//!
//! Census: 130 − 15 − 9 − 38 − 8 = 60 − 11 (g10 pets) − 5 (7g) = **44
//! unclaimed before THIS slice**; − 8 = **36 unclaimed** after (the
//! 7g post-state 55 minus the 11 g10 pets minus this slice's 8). The
//! eight picked ids are the ascending head of the 44: 636, then
//! 639-645. **634 SporeBat stays EXCLUDED** (its flutter arm draws
//! `Main.rand.Next(10)` at `NPC.cs:75793` — the zero-RNG rule; its
//! RNG-seam contract is published below for the d44f seam-fed wave);
//! 637/638 are now g10-claimed (above).
//!
//! The arms:
//!
//! * **636 HallowBoss** — its own case (`NPC.cs:67897-67899`): the
//!   one-line phase pin `frame.Y = AI_120_HallowBoss_IsInPhase2() ?
//!   num : 0` — row 1 in phase 2, row 0 otherwise, on the 2-row sheet
//!   (`Main.cs:2112` entry 7). The phase read itself
//!   (`NPC.cs:46375-46382`) is PURE `ai[3]`: `ai[3] == 1 || ai[3] ==
//!   3` — no world read, no RNG; it rides [`FrameInput::ai3`] and the
//!   machine evaluates the two comparisons verbatim (the extra-7b
//!   resolved-input precedent — the wiring bridge copies `ai[3]`,
//!   nothing to probe). The counter AND sprite are UNTOUCHED (the
//!   C# arm writes only `frame.Y`).
//! * **639-645 the gem squirrels** — the `case 299/538/539/639-645`
//!   squirrel group (`NPC.cs:77410-77464`, labels `:77413-77419`),
//!   the VERBATIM machine copy of the f27 slice-10 squirrel arm (the
//!   7g ONE-group precedent — the wiring merge keeps one): the
//!   grounded ±1 flip (`:77420-77429`), the idle row-0 zero
//!   (`:77436-77441`), the `|vx| * 0.5` THEN `++` accumulator with
//!   the STRICT >6 step (`:77442-77448`) and the `>= count - 1` wrap
//!   back to row **1** (`:77449-77452` — NOT row 0: the walk rows are
//!   1..4 on the 6-row sheet, row 0 the idle pose, row 5 never
//!   walkable); the air row 2 rising (`:77454-77458`) / row 4
//!   falling (`:77459-77463`), both counter-zeroed with the sprite
//!   UNTOUCHED. There is NO lift-to-start-row (the bunny/antlion
//!   lift is absent — a row-0 start walks 0 → 1, the 7e lamia shape).
//!   The aiStyle-3 backpedal branch (`:77430-77435`) is DEAD for
//!   these: `SetDefaults` gives all seven aiStyle 7
//!   (`NPC.cs:17270-17281`, the `type >= 639 && type <= 645` block) —
//!   the documented dead branch, the f27 538/539 precedent (their
//!   style-7 rows `:15917`/`:15929`).
//!
//! Shape: the roster and wiring are LIVE — `NpcKind` carries
//! `EmpressOfLight`/`HallowBoss`, the seven `GemSquirrel*` and the four
//! `GemBunny*` kinds; `npc.rs::find_frame_unwired_waves` dispatches them
//! to `Npc::find_frame_wave_extra7h`/`extra7i`, whose bridges copy the
//! state fields out, run one tick of the pure machine over a small
//! [`FrameState`]/[`FrameInput`] pair and copy them back (the
//! `Npc::find_frame_wave_a` bridge precedent). The id→kind mapper
//! [`find_frame_kind_extra7h`] is a test-only helper (the production
//! dispatch keys on `NpcKind`, not on vanilla ids).
//!
//! RNG: NONE — the mechanical grep over the cited ranges (each ≤ 80
//! lines: `:67897-67899`, `:46375-46382`, `:77420-77463`) = ZERO
//! `Main.rand`/`.Next(`/`NextFloat`/`NextDouble`. World reads: NONE —
//! the phase read is pure `ai[3]`; the squirrel body reads only
//! velocity/direction/aiStyle (the dead branch's aiStyle rides the
//! SetDefaults fact, not a seam).
//!
//! Row convention: the port tracks frame ROW indices, not pixels —
//! the C#'s `num` cancels out of every comparison. The per-kind row
//! counts are `Main.npcFrameCount` (`Main.cs:2047`'s 697-entry
//! initializer): 636 = 2 (`:2112` entry 7), 639-645 = 6 (`:2112-2113`
//! — counted entry-by-entry in
//! [`FindFrameExtra7hKind::frame_count`] and cross-checked against
//! `render/entities.rs::NPC_FRAME_COUNT`.
//!
//! ## The 634 SporeBat RNG-seam contract (published for the d44f
//! ## seam-fed wave — NOT ported here)
//!
//! 634 rides the floater group `case 48/49/51/60/82/93/137/182/210/
//! 211/253/316/634/662/664` (`NPC.cs:75772-75835`, label `:75784`).
//! The arm's ONLY RNG draw is
//! `NPC.cs:75793`: `if (this.type == 634 && Main.rand.Next(10) == 0)`
//! — a per-tick 1-in-10 spore-dust spawn (Dust type 165, `:75795`,
//! the velocity `*= 0.1f` + `noGravity` at `:75797-75798`). Contract
//! for the seam-fed wave:
//!
//! * The wiring bridge draws `Main.rand.Next(10)` EVERY tick for
//!   type 634 ONLY (the `&&` short-circuits for every other group
//!   member — 182/210/211/253/316/662/664 draw NOTHING on this arm;
//!   the draw order rides `UpdateNPC`'s AI → FindFrame sequence,
//!   `NPC.cs:91657` → `:91750`, after the AI's own draws), and feeds
//!   the RESOLVED boolean `spore_dust_draw_is_zero` into FrameInput
//!   (the 7d SolarFlare resolved-draw precedent — there the latch
//!   draws row-first/counter-second; here ONE draw per tick).
//! * The dust spawn itself (`Dust.NewDust` + the two field writes)
//!   is a bridge-side effect keyed on the same boolean — the frame
//!   machine never touches dust.
//! * The frame machine after the seam is zero-RNG: the vx-sign
//!   sprite gates (`:75800-75807` — NOT direction: sign-gated like
//!   the 7c antlion), `rotation = vx * 0.1f` (`:75808`, the npc.rs
//!   rotation-write precedent — the 7d squidhead), the bare
//!   `++frameCounter` (`:75814` — the 210/211 second ++ does NOT
//!   apply), the >= 6 step (`:75825-75829`, num296 = 6 — the type-48
//!   5 override does NOT apply), and the wrap at `num297 = count − 1`
//!   (`:75817-75820` — the 49/51/60/634 decrement DOES apply: the
//!   flap cycles rows 0..3 on the 5-row sheet, row 4 never flapped;
//!   `:75830-75833` wraps to 0). `Main.npcFrameCount[634]` = 5
//!   (`Main.cs:2112` entry 5).
//! * The `type == 60` dust block (`:75788-75792`) is NOT 634's — the
//!   floater group's other members' seams own their own blocks.

/// The extra-wave-7h kinds, keyed by their VANILLA `NPC.type`
/// (`ID/NPCID.cs`'s `public const short` rows).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FindFrameExtra7hKind {
    /// `NPCID.HallowBoss` = 636 (`NPCID.cs:12343`) — its own case
    /// (`NPC.cs:67897-67899`), the ai[3] phase-2 row pin.
    HallowBoss,
    /// `NPCID.GemSquirrelAmethyst` = 639 (`NPCID.cs:12349`) — the
    /// 299/538/539/639-645 squirrel group (`NPC.cs:77413`).
    GemSquirrelAmethyst,
    /// `NPCID.GemSquirrelTopaz` = 640 (`NPCID.cs:12351`) — the same
    /// group (`NPC.cs:77414`).
    GemSquirrelTopaz,
    /// `NPCID.GemSquirrelSapphire` = 641 (`NPCID.cs:12353`) — the
    /// same group (`NPC.cs:77415`).
    GemSquirrelSapphire,
    /// `NPCID.GemSquirrelEmerald` = 642 (`NPCID.cs:12355`) — the
    /// same group (`NPC.cs:77416`).
    GemSquirrelEmerald,
    /// `NPCID.GemSquirrelRuby` = 643 (`NPCID.cs:12357`) — the same
    /// group (`NPC.cs:77417`).
    GemSquirrelRuby,
    /// `NPCID.GemSquirrelDiamond` = 644 (`NPCID.cs:12359`) — the
    /// same group (`NPC.cs:77418`).
    GemSquirrelDiamond,
    /// `NPCID.GemSquirrelAmber` = 645 (`NPCID.cs:12361`) — the same
    /// group (`NPC.cs:77419`).
    GemSquirrelAmber,
}

impl FindFrameExtra7hKind {
    /// The vanilla `NPC.type` id (test/table cross-check; production
    /// dispatch keys on `NpcKind`).
    #[allow(dead_code)]
    pub fn vanilla_type(self) -> i16 {
        match self {
            Self::HallowBoss => 636,
            Self::GemSquirrelAmethyst => 639,
            Self::GemSquirrelTopaz => 640,
            Self::GemSquirrelSapphire => 641,
            Self::GemSquirrelEmerald => 642,
            Self::GemSquirrelRuby => 643,
            Self::GemSquirrelDiamond => 644,
            Self::GemSquirrelAmber => 645,
        }
    }

    /// `Main.npcFrameCount[type]` (`Main.cs:2047`'s initializer,
    /// counted entry-by-entry): 636 = 2 (`:2112` entry 7), 639-645
    /// = 6 (`:2112-2113`).
    pub fn frame_count(self) -> u32 {
        match self {
            Self::HallowBoss => 2,
            _ => 6,
        }
    }
}

/// Test-only vanilla-id mapper: `Some(kind)` for exactly this wave's
/// ids. Production dispatch keys on `NpcKind` in
/// `npc.rs::find_frame_unwired_waves` (`find_frame_wave_extra7h`).
#[cfg(test)]
pub fn find_frame_kind_extra7h(vanilla_type: i16) -> Option<FindFrameExtra7hKind> {
    Some(match vanilla_type {
        636 => FindFrameExtra7hKind::HallowBoss,
        639 => FindFrameExtra7hKind::GemSquirrelAmethyst,
        640 => FindFrameExtra7hKind::GemSquirrelTopaz,
        641 => FindFrameExtra7hKind::GemSquirrelSapphire,
        642 => FindFrameExtra7hKind::GemSquirrelEmerald,
        643 => FindFrameExtra7hKind::GemSquirrelRuby,
        644 => FindFrameExtra7hKind::GemSquirrelDiamond,
        645 => FindFrameExtra7hKind::GemSquirrelAmber,
        _ => return None,
    })
}

/// The `NPC` fields `FindFrame` reads/writes for these arms:
/// `frame.Y / num` (the row), `frameCounter` and `spriteDirection`.
/// The wiring step copies them to/from `Npc`. `rotation`/`local_ai`
/// are carried for the uniform 7g wiring copy, never read/written
/// here.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameState {
    /// `frame.Y / num` — the sheet row.
    pub row: u32,
    /// `NPC.frameCounter` (the C# field is a `double`, `NPC.cs:6499`;
    /// exact f64 accumulation, mirrored through `Npc::frame_counter_f64`
    /// at the npc.rs bridge — the C# arm widens the f32 half-step
    /// product into the double counter, `NPC.cs:77442-77448`).
    pub counter: f64,
    /// `NPC.spriteDirection` (±1).
    pub sprite_dir: i32,
    /// `NPC.rotation` — no arm writes it this wave.
    pub rotation: f32,
    /// `NPC.localAI[0]`/`[1]` — never read/written this wave; carried
    /// for the uniform wiring copy.
    pub local_ai: [f32; 2],
}

/// The per-tick inputs the arms read: `velocity`, `direction` and
/// the Hallow Boss `ai[3]` phase slot (the pure `NPC.cs:46375-46382`
/// read — no world probe). No RNG draws this wave; the squirrel
/// group never reads `ai3`.
#[derive(Clone, Copy, Debug)]
pub struct FrameInput {
    pub vx: f32,
    pub vy: f32,
    /// `Entity.direction` (±1; 0 leaves `spriteDirection` alone —
    /// every copy this wave is ±1-gated).
    pub direction: i32,
    /// `NPC.ai[3]` — the Hallow Boss phase slot: 1 or 3 = phase 2
    /// (`NPC.cs:46377-46381`). The squirrels never read it.
    pub ai3: f32,
}

impl Default for FrameInput {
    fn default() -> Self {
        Self {
            vx: 0.0,
            vy: 0.0,
            direction: 1,
            ai3: 0.0,
        }
    }
}

/// `NPC.AI_120_HallowBoss_IsInPhase2` (`NPC.cs:46375-46382`) — the
/// VERBATIM pure read: `ai[3] == 1f || ai[3] == 3f`.
fn hallow_boss_in_phase2(ai3: f32) -> bool {
    ai3 == 1.0 || ai3 == 3.0
}

/// `NPC.FindFrame` (`NPC.cs:67548`) for the extra-wave-7h kinds — one
/// tick.
pub fn find_frame_extra7h(kind: FindFrameExtra7hKind, s: &mut FrameState, i: &FrameInput) {
    match kind {
        // `case 636` (`NPC.cs:67897-67899`): the one-line phase pin —
        // `frame.Y = AI_120_HallowBoss_IsInPhase2() ? num : 0`. Row 1
        // in phase 2 (ai[3] 1 or 3), row 0 otherwise; the counter and
        // sprite are UNTOUCHED (the arm writes only frame.Y).
        FindFrameExtra7hKind::HallowBoss => {
            s.row = if hallow_boss_in_phase2(i.ai3) { 1 } else { 0 };
        }
        // `case 639-645` in the squirrel group (`NPC.cs:77413-77419`
        // → `:77410-77464`, shared with 299/538/539 — 538/539 are
        // f27-s10-claimed, the VERBATIM machine copy, the 7g ONE-group
        // precedent; 299 rides the wave-B roster): the grounded ±1
        // flip (`:77420-77429`), the idle row-0 zero (`:77436-77441`),
        // the `|vx| * 0.5` THEN `++` accumulator with the STRICT >6
        // step (`:77442-77448`) and the `>= count - 1` wrap back to
        // row 1 (`:77449-77452` — rows 1..4 walkable on the 6-row
        // sheet, row 5 never); the air row 2 rising (`:77454-77458`)
        // / row 4 falling (`:77459-77463`), both counter-zeroed. NO
        // lift-to-start-row (a row-0 start walks 0 → 1 — the 7e lamia
        // shape). The aiStyle-3 backpedal branch (`:77430-77435`) is
        // DEAD (all seven aiStyle 7, `NPC.cs:17270-17281`) — the
        // documented dead branch, the f27 538/539 precedent.
        _ => {
            if i.vy == 0.0 {
                // `:77420-77429`.
                if i.direction == 1 {
                    s.sprite_dir = 1;
                }
                if i.direction == -1 {
                    s.sprite_dir = -1;
                }
                // `:77436-77441`.
                if i.vx == 0.0 {
                    s.row = 0;
                    s.counter = 0.0;
                    return;
                }
                // `:77442-77448` — the f32 `|vx| * 0.5f` product is
                // widened into the double `frameCounter` (`double += float`
                // promotion in C#).
                s.counter += (i.vx.abs() * 0.5f32) as f64;
                s.counter += 1.0;
                if s.counter > 6.0 {
                    s.row += 1;
                    s.counter = 0.0;
                }
                // `:77449-77452`.
                if s.row >= kind.frame_count() - 1 {
                    s.row = 1;
                }
            } else if i.vy < 0.0 {
                // `:77454-77458`.
                s.counter = 0.0;
                s.row = 2;
            } else {
                // `:77459-77463`.
                s.counter = 0.0;
                s.row = 4;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SQUIRRELS: [FindFrameExtra7hKind; 7] = [
        FindFrameExtra7hKind::GemSquirrelAmethyst,
        FindFrameExtra7hKind::GemSquirrelTopaz,
        FindFrameExtra7hKind::GemSquirrelSapphire,
        FindFrameExtra7hKind::GemSquirrelEmerald,
        FindFrameExtra7hKind::GemSquirrelRuby,
        FindFrameExtra7hKind::GemSquirrelDiamond,
        FindFrameExtra7hKind::GemSquirrelAmber,
    ];

    fn input(vx: f32, vy: f32) -> FrameInput {
        FrameInput { vx, vy, ..Default::default() }
    }

    fn facing(vx: f32, vy: f32, direction: i32) -> FrameInput {
        FrameInput { vx, vy, direction, ..Default::default() }
    }

    fn rows_over(kind: FindFrameExtra7hKind, i: FrameInput, ticks: usize) -> Vec<u32> {
        let mut s = FrameState::default();
        let mut out = Vec::new();
        for _ in 0..ticks {
            find_frame_extra7h(kind, &mut s, &i);
            out.push(s.row);
        }
        out
    }

    /// The frame-count table agrees with the port's verbatim
    /// `NPC_FRAME_COUNT` (`Main.cs:2047` initializer cross-check).
    #[test]
    fn f26s7h_frame_counts_match_the_port_table() {
        let table = crate::render::entities::NPC_FRAME_COUNT;
        for k in [FindFrameExtra7hKind::HallowBoss]
            .into_iter()
            .chain(SQUIRRELS)
        {
            assert_eq!(
                k.frame_count(),
                table[k.vanilla_type() as usize],
                "{k:?} ({})",
                k.vanilla_type()
            );
        }
    }

    /// The Hallow Boss phase pin: ai[3] 1/3 → row 1, every other
    /// value → row 0 (the VERBATIM `:46377-46381` two-equality read —
    /// 2 is NOT phase 2, the IsGenuinelyEnraged slot); the counter
    /// and sprite are UNTOUCHED, velocity/direction irrelevant.
    #[test]
    fn f26s7h_the_hallow_boss_phase_pin() {
        let k = FindFrameExtra7hKind::HallowBoss;
        for (ai3, row) in [
            (0.0, 0), (1.0, 1), (2.0, 0), (3.0, 1), (4.0, 0), (-1.0, 0), (1.5, 0),
        ] {
            let mut s = FrameState { row: 1, counter: 7.0, sprite_dir: -1, ..Default::default() };
            find_frame_extra7h(k, &mut s, &FrameInput { ai3, ..facing(3.0, -2.0, -1) });
            assert_eq!((s.row, s.counter, s.sprite_dir), (row, 7.0, -1), "ai3 {ai3}");
        }
    }

    /// The squirrel walk: vx 2 adds EXACTLY 2.0 a tick (2.0f * 0.5f
    /// == 1.0f, then ++), the STRICT >6 step lands every 3rd tick —
    /// NO lift, the row-0 start walks 0 → 1; the >= 5 wrap goes back
    /// to row 1 (NOT 0), so rows 1..4 cycle and row 5 never appears.
    #[test]
    fn f26s7h_the_squirrel_walk_wrap_to_one() {
        for k in SQUIRRELS {
            // `NPC.cs:77442-77449`: +|vx|*0.5 then ++ = +2/tick with the
            // STRICT > 6 step -- rows 0 (3 ticks), 1 (4), 2 (4), 3 (4),
            // 4 (tick 16).
            assert_eq!(
                rows_over(k, input(2.0, 0.0), 16),
                vec![0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4]
            );
            // The wrap edge: row 4 + counter 6 → +2 = 8 > 6 → row 5
            // → >= 5 → 1, counter 0.
            let mut s = FrameState { row: 4, counter: 6.0, ..Default::default() };
            find_frame_extra7h(k, &mut s, &input(2.0, 0.0));
            assert_eq!((s.row, s.counter), (1, 0.0));
        }
    }

    /// The squirrel's slower feed: vx 1 adds 1.5 a tick — the >6
    /// step lands every 4th tick (6.0 is NOT > 6.0 — the half-step
    /// edges exact in f32 and the C# double alike).
    #[test]
    fn f26s7h_the_squirrel_half_step_cadence() {
        let k = FindFrameExtra7hKind::GemSquirrelAmethyst;
        // `NPC.cs:77442-77449`: +1.5/tick with the strict > 6 step (the
        // 6.0 tick does NOT step) -- row 0 holds ticks 1..4, row 1
        // ticks 5..9, row 2 ticks 10..12.
        assert_eq!(
            rows_over(k, input(1.0, 0.0), 12),
            vec![0, 0, 0, 0, 1, 1, 1, 1, 1, 2, 2, 2]
        );
        // The strict edge: counter 4.5 + 1.5 = 6.0 does NOT step.
        let mut s = FrameState { row: 2, counter: 4.5, ..Default::default() };
        find_frame_extra7h(k, &mut s, &input(1.0, 0.0));
        assert_eq!((s.row, s.counter), (2, 6.0));
    }

    /// The C# double accumulator (`NPC.cs:6499`, `:77442-77448`): with
    /// the fractional vx 0.4f the f32 half-step product (0.2f =
    /// 0.20000000298023224) widens into the double counter, so the sum
    /// reaches 6.0000000149 > 6.0 on tick 5 (an f32 counter rounded to
    /// exactly 6.0 and stepped only on tick 6).
    #[test]
    fn f26s7h_the_squirrel_fractional_vx_steps_tick_five() {
        for k in SQUIRRELS {
            assert_eq!(
                rows_over(k, input(0.4, 0.0), 6),
                vec![0, 0, 0, 0, 1, 1]
            );
            let mut s = FrameState::default();
            for _ in 0..4 {
                find_frame_extra7h(k, &mut s, &input(0.4, 0.0));
            }
            assert_eq!(s.row, 0);
            assert!(s.counter > 4.8 && s.counter < 4.9);
            find_frame_extra7h(k, &mut s, &input(0.4, 0.0));
            assert_eq!((s.row, s.counter), (1, 0.0));
        }
    }

    /// The squirrel idle/air pins: the idle zeroes BOTH row and
    /// counter; the air pins row 2 rising / row 4 falling with the
    /// counter zeroed and the sprite UNTOUCHED (the grounded-only
    /// ±1 flip); direction 0 leaves the sprite alone.
    #[test]
    fn f26s7h_the_squirrel_idle_and_air_pins() {
        for k in SQUIRRELS {
            let mut s = FrameState { row: 3, counter: 5.0, sprite_dir: -1, ..Default::default() };
            find_frame_extra7h(k, &mut s, &facing(0.0, 0.0, 0));
            assert_eq!((s.row, s.counter, s.sprite_dir), (0, 0.0, -1));
            let mut s = FrameState { row: 1, counter: 5.0, sprite_dir: 1, ..Default::default() };
            find_frame_extra7h(k, &mut s, &facing(2.0, -2.0, -1));
            assert_eq!((s.row, s.counter, s.sprite_dir), (2, 0.0, 1));
            let mut s = FrameState { row: 1, counter: 5.0, sprite_dir: -1, ..Default::default() };
            find_frame_extra7h(k, &mut s, &facing(-2.0, 2.0, 1));
            assert_eq!((s.row, s.counter, s.sprite_dir), (4, 0.0, -1));
            // The grounded flip is ±1-gated.
            let mut s = FrameState { sprite_dir: 1, ..Default::default() };
            find_frame_extra7h(k, &mut s, &facing(-2.0, 0.0, -1));
            assert_eq!(s.sprite_dir, -1);
        }
    }

    /// The seam maps exactly this wave's 8 ids — the g10-claimed
    /// pets 637/638/656, the RNG-excluded 634, the 7g-claimed
    /// 631/635, the f27-claimed 538/539, the wave-B 299 and the
    /// no-case 663 stay `None`.
    #[test]
    fn f26s7h_the_seam_maps_exactly_the_slice() {
        for k in [FindFrameExtra7hKind::HallowBoss]
            .into_iter()
            .chain(SQUIRRELS)
        {
            let id = k.vanilla_type();
            assert_eq!(find_frame_kind_extra7h(id), Some(k));
        }
        for id in [299, 538, 539, 631, 634, 635, 637, 638, 646, 652, 656, 663] {
            assert_eq!(find_frame_kind_extra7h(id), None, "type {id}");
        }
    }

    /// The 8-kind strip sweep: every kind ticks 27 input combos
    /// (vx 0/1/3 × vy 0/-2/2 × direction 1/-1/0) for 40 ticks each
    /// from a fresh state — every row stays inside its own sheet
    /// (the 7g sweep shape; the squirrel wrap exercises inside the
    /// window).
    #[test]
    fn f26s7h_the_8_kind_strip_sweep_stays_in_sheet() {
        for k in [FindFrameExtra7hKind::HallowBoss]
            .into_iter()
            .chain(SQUIRRELS)
        {
            let mut combo = 0;
            for vx in [0.0f32, 1.0, 3.0] {
                for vy in [0.0f32, -2.0, 2.0] {
                    for direction in [1i32, -1, 0] {
                        let mut s = FrameState::default();
                        let i = FrameInput { vx, vy, direction, ..Default::default() };
                        for _ in 0..40 {
                            find_frame_extra7h(k, &mut s, &i);
                            assert!(
                                s.row < k.frame_count(),
                                "{k:?} combo {combo} row {} escapes the {}-row sheet",
                                s.row,
                                k.frame_count()
                            );
                        }
                        combo += 1;
                    }
                }
            }
        }
    }

    /// The Hallow Boss phase sweep: ai3 -1/0/1/2/3/4 × 18 velocity/
    /// direction combos — the row is the pure phase pin, the counter
    /// and sprite never touched (the arm's verbatim invariant).
    #[test]
    fn f26s7h_the_hallow_boss_phase_sweep_is_pure() {
        let k = FindFrameExtra7hKind::HallowBoss;
        for ai3 in [-1.0f32, 0.0, 1.0, 2.0, 3.0, 4.0] {
            for vx in [0.0f32, 2.0, -2.0] {
                for vy in [0.0f32, -2.0, 2.0] {
                    for direction in [1i32, -1] {
                        let mut s = FrameState { row: 1, counter: 5.0, sprite_dir: -1, ..Default::default() };
                        let i = FrameInput { vx, vy, direction, ai3 };
                        find_frame_extra7h(k, &mut s, &i);
                        assert_eq!(s.row, if ai3 == 1.0 || ai3 == 3.0 { 1 } else { 0 });
                        assert_eq!((s.counter, s.sprite_dir), (5.0, -1));
                    }
                }
            }
        }
    }
}
