//! W4-f27 — FindFrame extra wave 11 (slice 11): the 550+ band FIX wave
//! plus the LOWER-GAPS 435/436. The census (the ANALYSIS "W4-f27
//! FindFrame extra wave 11" claim) re-derived mechanically against ALL
//! pushed tips: d41 tip 4ed22f0b3 is STILL CLAIM-only (its 550-577 DD2
//! roster rows are SetDefaults/AI — the FindFrame arms there are OUR
//! tree's M4-EVENT-19 v1 stand-ins, the invented `(vx != 0) + 0.6 >= 8`
//! free strips); d42 tip 9b22c091 landed the 578-630 roster WITH
//! FindFrame arms (EXCLUDE that band); d49's high2 seam owns 430-434
//! only — **435/436 are the d49-deferred armed-zombie tail** (its
//! module header's own "rides a later wave" note, no NpcKind on any
//! pushed tip). f26's pushed 7f owns 531/532/534/535/536 — the SAME
//! five our extra-10 owns (the both-lanes keep-one, the ANALYSIS note).
//!
//! THIS wave: the 2 NEW unclaimed ids 435/436 (pure machines, the
//! extra-8 precedent — the roster round wires them) PLUS the 13 FIX
//! kinds 550/552-563 (our own M4-EVENT-19 v1 arms WRONG — the slice-9/
//! 10 471/492/549 stub-fix precedent; the npc.rs arms delegate here in
//! the wiring commits). The 551/564-577 DD2 tail stays DEFERRED (the
//! complex/RNG/emote/dust seams, cited per kind in the ANALYSIS claim).
//!
//! The per-kind notes (the full table is in ANALYSIS):
//! * **435 ArmedZombieTwiggy / 436 ArmedZombieCenx** — the
//!   `case 430..436/591` group (`NPC.cs:71794-71866`), the VERBATIM d49
//!   armed-zombie machine (the 7c ONE-group precedent): the ai[2] > 0
//!   swing ladder rows 3/4/5/6 at the <5/<10/<15 bands breaking BEFORE
//!   the flip, the grounded ±1 one-sided flips, the air-OR-counter-
//!   motion row-2 pin, the idle row-0 snap, the |vx| accumulator with
//!   the <8/<16/<24/<32 bands rows 0/1/2/1 and the >=32 reset-tick
//!   row-HOLD (`:71862-71865` writes no frame). 591 is d42's.
//! * **550 DD2Bartender** — the humanoid-group TOWN group (`:69495` →
//!   `:69422-70571`): townNPC true (`:16303`, aiStyle 7 `:16307`) so
//!   num59 = `ExtraFramesCount[550]` = 9 (`NPCID.cs:4837`) — the walk
//!   wraps at 25 − 9 = 16 (the e8 SkeletonMerchant precedent); num111 =
//!   6, num112 = row 2, idle row 0 (not the 140/489 pair), air row 1
//!   (not in the `:70562` pin list). num60 = 25 − AttackFrameCount 4 =
//!   21 (`NPCID.cs:4839`). The FULL grounded `ai[0]` pose ladder is
//!   ported (the same `NPC.cs:69541-70403` chain the Cyborg arm in
//!   `npc_findframe_extra3` carries): 23, 20-22 hold, 2, 11, 5, 6,
//!   7/19, 9, 18, 10/13, 15 (AttackTime[550] = 34, `NPCID.cs:4851`),
//!   25, 12 (GetShootingFrame, `:67314`), 14/24, 1001, 3/4 and 16/17.
//!   The shared row ladders come from `npc_findframe_extra3`
//!   (`humanoid_wave_row` / `humanoid_talk_row` / `humanoid_nod_row`);
//!   `Main.netMode` and the `ai[0] == 11` `Main.rand.Next(20) == 0`
//!   roll (`:69840`) are supplied through [`FrameEnv`] on
//!   [`find_frame_extra11_with_env`] (the default [`find_frame_extra11`]
//!   wrapper is single-player with the roll false). The EmoteBubble /
//!   Dust / Gore side effects (`:69821-69838`, `:69879-69893`,
//!   `:69917`, `:69933`, `:70078`, `:70082`) are skipped — this pure
//!   machine owns no particle or RNG stream (the sibling humanoid-walk
//!   modules carry the same skip).
//! * **552-554 the DD2 goblins** — their shared case (`:68329-68369`):
//!   the ai[0] > 0 attack ladder rows 10-13 (the ai[1] == 29 reset, the
//!   ++counter >= 6 step gated on row < 13 — at row 13 the counter
//!   keeps growing), else the grounded walk: the air-OR-backpedal
//!   row-8 pin, the idle row-9 snap, the |vx| accumulator with the
//!   >= 64 reset and the `(int)(counter/8)` row 0-7.
//! * **555-557 the DD2 bombers** — their shared case (`:68675-68715`):
//!   the ai[1] > 0 && ai[0] > 0 attack ladder rows 10-16 (the ai[1] ==
//!   41 reset, the >= 6 step gated on row < 16), else the walk: air
//!   row 1, idle row 0, the |vx| >= 64 reset + `(int)(counter/8) + 2`
//!   row 2-9.
//! * **558-560 the DD2 wyverns** — their shared case (`:68716-68751`):
//!   the vx-sign sprite copies, the `ToRotation` aim (`Utils.cs:1721`
//!   = atan2(vy, vx)) + `(float)Math.PI` when vx < 0 (`:68731` — the
//!   REAL PI, not the eye group's literal 3.14f), OVERRIDDEN to
//!   `vx * 0.1` when ai[0] != 2 (`:68733-68736`); the ai[0] == 2 dive
//!   row-4 pin (counter UNTOUCHED) else the ++counter >= 6 step over
//!   rows 0-3 with the >= 4 wrap. Our v1 arm missed the sprite AND
//!   rotation writes entirely.
//! * **561-563 the DD2 javelineers** — their shared case
//!   (`:68634-68674`): the goblin shape with the ai[1] > 0 && ai[0] > 0
//!   attack gate, rows 10-13, the ai[1] == 89 reset.
//!
//! Shape: the 13 DD2 kinds ARE our kinds — their npc.rs find_frame arms
//! delegate here through the `find_frame_extra11` bridge, which supplies
//! the real `Main.netMode` (`NpcBuffs::net_mode`) and the `ai[0] == 11`
//! `Next(20)` roll in [`FrameEnv`]. 435/436 exist as
//! `NpcKind::ArmedZombieTwiggy/Cenx` and route live to
//! `find_frame_wave_extra7g` (the same armed-zombie machine); this
//! module's 435/436 arm is a pure duplicate kept for the test-only seam
//! [`find_frame_kind_extra11`] (no production caller). The only
//! humanoid roll (`ai[0] == 11`'s `Next(20) == 0`, `NPC.cs:69840`) and
//! the `Main.netMode` reads arrive pre-resolved in [`FrameEnv`] (the
//! 574/575 RNG dust and the 572/573 emote are the DEFERRED kinds, not
//! this wave's).
//!
//! Row convention: the port tracks frame ROW indices, not pixels — the
//! C#'s `num` (the sheet height / `Main.npcFrameCount[type]`,
//! `NPC.cs:67558`) cancels out of every comparison. The per-kind row
//! counts are `Main.npcFrameCount` (`Main.cs:2047`'s 697-entry
//! initializer), counted entry-by-entry in
//! [`FindFrameExtra11Kind::frame_count`] and cross-checked against the
//! port's own `render/entities.rs::NPC_FRAME_COUNT` table.

// 435/436 are wired in NpcKind to `find_frame_wave_extra7g` (the same
// machine); this module's pure seam stays test-only.
#![allow(dead_code)]

/// The humanoid-group non-[`FrameInput`] reads (`Main.netMode` and the
/// pre-resolved `Main.rand.Next(20) == 0` roll of the `ai[0] == 11`
/// hold) — the shared type from `npc_findframe_extra3` (the same
/// `NPC.cs:69422-70571` humanoid case group).
pub use crate::npc_findframe_extra3::FrameEnv;

/// The extra-wave-11 kinds, keyed by their VANILLA `NPC.type`
/// (`ID/NPCID.cs`'s `public const short` rows).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FindFrameExtra11Kind {
    /// `NPCID.ArmedZombieTwiggy` = 435 (`NPCID.cs:11939`) — the
    /// `case 430..436/591` group (`NPC.cs:71799`), the d49-deferred
    /// tail.
    ArmedZombieTwiggy,
    /// `NPCID.ArmedZombieCenx` = 436 (`NPCID.cs:11941`) — the same
    /// group (`NPC.cs:71800`).
    ArmedZombieCenx,
    /// `NPCID.DD2Bartender` = 550 (`NPCID.cs:12171`, the port's
    /// `DD2Bartender`) — the humanoid-group town walk (`NPC.cs:69495`).
    DD2Bartender,
    /// `NPCID.DD2GoblinT1` = 552 (`NPCID.cs:12175`) — the goblin strip
    /// (`NPC.cs:68329`).
    DD2GoblinT1,
    /// `NPCID.DD2GoblinT2` = 553 (`NPCID.cs:12177`) — the same strip
    /// (`NPC.cs:68330`).
    DD2GoblinT2,
    /// `NPCID.DD2GoblinT3` = 554 (`NPCID.cs:12179`) — the same strip
    /// (`NPC.cs:68331`).
    DD2GoblinT3,
    /// `NPCID.DD2GoblinBomberT1` = 555 (`NPCID.cs:12181`) — the bomber
    /// strip (`NPC.cs:68675`).
    DD2GoblinBomberT1,
    /// `NPCID.DD2GoblinBomberT2` = 556 (`NPCID.cs:12183`) — the same
    /// strip (`NPC.cs:68676`).
    DD2GoblinBomberT2,
    /// `NPCID.DD2GoblinBomberT3` = 557 (`NPCID.cs:12185`) — the same
    /// strip (`NPC.cs:68677`).
    DD2GoblinBomberT3,
    /// `NPCID.DD2WyvernT1` = 558 (`NPCID.cs:12187`) — the wyvern strip
    /// (`NPC.cs:68716`).
    DD2WyvernT1,
    /// `NPCID.DD2WyvernT2` = 559 (`NPCID.cs:12189`) — the same strip
    /// (`NPC.cs:68717`).
    DD2WyvernT2,
    /// `NPCID.DD2WyvernT3` = 560 (`NPCID.cs:12191`) — the same strip
    /// (`NPC.cs:68718`).
    DD2WyvernT3,
    /// `NPCID.DD2JavelinstT1` = 561 (`NPCID.cs:12193`, the port's
    /// `DD2JavelinT1`) — the javelineer strip (`NPC.cs:68634`).
    DD2JavelinT1,
    /// `NPCID.DD2JavelinstT2` = 562 (`NPCID.cs:12195`) — the same
    /// strip (`NPC.cs:68635`).
    DD2JavelinT2,
    /// `NPCID.DD2JavelinstT3` = 563 (`NPCID.cs:12197`) — the same
    /// strip (`NPC.cs:68636`).
    DD2JavelinT3,
}

impl FindFrameExtra11Kind {
    /// The vanilla `NPC.type` — the `FindFrame` switch key.
    pub fn vanilla_type(self) -> i16 {
        match self {
            Self::ArmedZombieTwiggy => 435,
            Self::ArmedZombieCenx => 436,
            Self::DD2Bartender => 550,
            Self::DD2GoblinT1 => 552,
            Self::DD2GoblinT2 => 553,
            Self::DD2GoblinT3 => 554,
            Self::DD2GoblinBomberT1 => 555,
            Self::DD2GoblinBomberT2 => 556,
            Self::DD2GoblinBomberT3 => 557,
            Self::DD2WyvernT1 => 558,
            Self::DD2WyvernT2 => 559,
            Self::DD2WyvernT3 => 560,
            Self::DD2JavelinT1 => 561,
            Self::DD2JavelinT2 => 562,
            Self::DD2JavelinT3 => 563,
        }
    }

    /// `Main.npcFrameCount[type]` (`Main.cs:2047`'s initializer,
    /// entry `type` on line `2049 + type/10`, slot `type % 10`) —
    /// cross-checked against `render/entities.rs::NPC_FRAME_COUNT`.
    pub fn frame_count(self) -> u32 {
        match self {
            // Main.cs:2092 (430-439): slots 5/6 — the 7-row armed
            // zombie sheet (the d49 430-434 count).
            Self::ArmedZombieTwiggy | Self::ArmedZombieCenx => 7,
            // Main.cs:2104 (550-559): slots 0/2/3/4/5/6/7/8/9.
            Self::DD2Bartender => 25,
            Self::DD2GoblinT1 | Self::DD2GoblinT2 | Self::DD2GoblinT3 => 14,
            Self::DD2GoblinBomberT1 | Self::DD2GoblinBomberT2 | Self::DD2GoblinBomberT3 => 17,
            Self::DD2WyvernT1 | Self::DD2WyvernT2 | Self::DD2WyvernT3 => 5,
            // Main.cs:2105 (560-569): slots 1/2/3.
            Self::DD2JavelinT1 | Self::DD2JavelinT2 | Self::DD2JavelinT3 => 14,
        }
    }
}

/// The wiring seam: the vanilla type → this module's kind (the
/// `find_frame_kind_extra10` precedent). `None` outside the slice.
pub fn find_frame_kind_extra11(vanilla_type: i16) -> Option<FindFrameExtra11Kind> {
    Some(match vanilla_type {
        435 => FindFrameExtra11Kind::ArmedZombieTwiggy,
        436 => FindFrameExtra11Kind::ArmedZombieCenx,
        550 => FindFrameExtra11Kind::DD2Bartender,
        552 => FindFrameExtra11Kind::DD2GoblinT1,
        553 => FindFrameExtra11Kind::DD2GoblinT2,
        554 => FindFrameExtra11Kind::DD2GoblinT3,
        555 => FindFrameExtra11Kind::DD2GoblinBomberT1,
        556 => FindFrameExtra11Kind::DD2GoblinBomberT2,
        557 => FindFrameExtra11Kind::DD2GoblinBomberT3,
        558 => FindFrameExtra11Kind::DD2WyvernT1,
        559 => FindFrameExtra11Kind::DD2WyvernT2,
        560 => FindFrameExtra11Kind::DD2WyvernT3,
        561 => FindFrameExtra11Kind::DD2JavelinT1,
        562 => FindFrameExtra11Kind::DD2JavelinT2,
        563 => FindFrameExtra11Kind::DD2JavelinT3,
        _ => return None,
    })
}

/// The `NPC` fields `FindFrame` reads/writes for these arms:
/// `frame.Y / num` (the row), `frameCounter`, `spriteDirection`,
/// `rotation` (the wyvern aim). The wiring step copies them to/from
/// `Npc` (the 549-fix bridge shape). No arm writes `Entity.direction`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameState {
    /// `frame.Y / num` — the sheet row.
    pub row: u32,
    /// `NPC.frameCounter` — `double` in the C# (`NPC.cs:6499`): the
    /// `|vx|` accumulators (550/552-557/561-563) widen the f32 term
    /// into the f64 sum, matching the C# double rounding at the band
    /// edges and the `>= 64.0` reset.
    pub counter: f64,
    /// `NPC.spriteDirection` (±1).
    pub sprite_dir: i32,
    /// `NPC.rotation` — only the wyvern arms (558-560) write it (the
    /// every-tick aim); the other arms never touch it.
    pub rotation: f32,
}

/// The per-tick inputs the arms read: `velocity`, `direction`, the
/// `ai[0]`/`ai[1]` slots (the DD2 attack gates + resets) and `ai[2]`
/// (the armed zombies' swing band). No other ai slot, no world reads.
#[derive(Clone, Copy, Debug)]
pub struct FrameInput {
    pub vx: f32,
    pub vy: f32,
    /// `Entity.direction` (±1; 0 leaves `spriteDirection` alone in the
    /// ±1-gated arms; the DD2 attack/walk copies are UNCONDITIONAL,
    /// 0 included).
    pub direction: i32,
    /// `NPC.ai[0]` — the DD2 attack gates (the goblins' `> 0`, the
    /// bombers'/javelineers' `ai[1] > 0 && ai[0] > 0`, the wyverns'
    /// `== 2` dive).
    pub ai0: f32,
    /// `NPC.ai[1]` — the DD2 attack sub-state (the goblins' 29 reset,
    /// the bombers' 41, the javelineers' 89).
    pub ai1: f32,
    /// `NPC.ai[2]` — the armed zombies' swing band (`> 0` rides rows
    /// 3-6 at the <5/<10/<15 ladder, `NPC.cs:71802-71821`).
    pub ai2: f32,
}

impl Default for FrameInput {
    fn default() -> Self {
        Self { vx: 0.0, vy: 0.0, direction: 1, ai0: 0.0, ai1: 0.0, ai2: 0.0 }
    }
}

/// The humanoid-group pose guard repeated by the DD2Bartender `ai[0]`
/// branches (`NPC.cs:69546-69550`, `:69871-69876`, `:69904-69909`,
/// `:69945-69950`, `:69967-69972`, `:70099-70104`, `:70199-70204`): a
/// non-zero row must sit on the `num60` band's edge (`num60-1`, `-2`,
/// `-4`, `-5`), else the row resets to 0 with the counter.
fn bartender_pose_guard(s: &mut FrameState, num60: u32) {
    if s.row != 0 {
        let d = num60.wrapping_sub(s.row);
        if d.wrapping_sub(1) > 1 && d.wrapping_sub(4) > 1 {
            s.row = 0;
            s.counter = 0.0;
        }
    }
}

/// `NPC.GetShootingFrame` (`NPC.cs:67314-67345`) for 550: the post-shift
/// block (`:67333-67343`) lists 228/229/209/22/368 only, so 550 returns
/// the raw four-threshold value (`-4` inside `[-0.1, 0.1]`; the
/// `< -0.3 → 1` and `< -0.1 → 0` ifs are sequential, so the final is 0
/// below `-0.1`).
fn bartender_shooting_frame(circle_y: f32) -> i32 {
    let mut num: i32 = -4;
    if circle_y < -0.3 {
        num = 1;
    }
    if circle_y < -0.1 {
        num = 0;
    }
    if circle_y > 0.1 {
        num = 2;
    }
    if circle_y > 0.3 {
        num = 3;
    }
    num
}

/// `NPC.FindFrame` (`NPC.cs:67548`) for the extra-wave-11 kinds — one
/// tick at the single-player / no-roll defaults of [`FrameEnv`] (test
/// wrapper; the live `npc.rs` bridge calls
/// [`find_frame_extra11_with_env`] with the real `Main.netMode` and the
/// pre-resolved `ai[0] == 11` `Next(20)` roll).
pub fn find_frame_extra11(kind: FindFrameExtra11Kind, s: &mut FrameState, i: &FrameInput) {
    find_frame_extra11_with_env(kind, s, i, &FrameEnv::default());
}

/// `NPC.FindFrame` (`NPC.cs:67548`) for the extra-wave-11 kinds — one
/// tick with the humanoid-group `Main.netMode` / pre-resolved
/// `Main.rand.Next(20) == 0` roll supplied by `env`.
pub fn find_frame_extra11_with_env(
    kind: FindFrameExtra11Kind,
    s: &mut FrameState,
    i: &FrameInput,
    env: &FrameEnv,
) {
    match kind {
        // `case 435`/`case 436` in the `case 430..436/591` group
        // (`NPC.cs:71799-71800` → `:71794-71866`, the VERBATIM d49
        // armed-zombie machine — the 7c ONE-group precedent; d49's
        // high2 owns 430-434, 591 is d42's): the ai[2] > 0 swing
        // ladder (`:71802-71821`) picks rows 3/4/5/6 at the <5/<10/<15
        // bands and BREAKS before any flip; the grounded one-sided ±1
        // flips (`:71822-71832`); the air-OR-counter-motion row-2 pin
        // (`:71833-71838`); the idle row-0 snap (`:71839-71844`); the
        // |vx| accumulator (`:71845`) with the <8/<16/<24/<32 bands
        // rows 0/1/2/1 (`:71846-71861`) and the >=32 tail zeroes the
        // counter WITHOUT writing the row (`:71862-71865` — the
        // reset-tick row-HOLD quirk).
        FindFrameExtra11Kind::ArmedZombieTwiggy | FindFrameExtra11Kind::ArmedZombieCenx => {
            // `:71802-71821`.
            if i.ai2 > 0.0 {
                s.row = if i.ai2 < 5.0 {
                    3
                } else if i.ai2 < 10.0 {
                    4
                } else if i.ai2 < 15.0 {
                    5
                } else {
                    6
                };
                return;
            }
            // `:71822-71832`.
            if i.vy == 0.0 {
                if i.direction == 1 {
                    s.sprite_dir = 1;
                }
                if i.direction == -1 {
                    s.sprite_dir = -1;
                }
            }
            // `:71833-71838`.
            if i.vy != 0.0
                || (i.direction == -1 && i.vx > 0.0)
                || (i.direction == 1 && i.vx < 0.0)
            {
                s.counter = 0.0;
                s.row = 2;
                return;
            }
            // `:71839-71844`.
            if i.vx == 0.0 {
                s.counter = 0.0;
                s.row = 0;
                return;
            }
            // `:71845-71865`.
            s.counter += f64::from(i.vx.abs());
            if s.counter < 8.0 {
                s.row = 0;
            } else if s.counter < 16.0 {
                s.row = 1;
            } else if s.counter < 24.0 {
                s.row = 2;
            } else if s.counter < 32.0 {
                s.row = 1;
            } else {
                // `:71864` — the row is NOT written here.
                s.counter = 0.0;
            }
        }
        // `case 550` in the humanoid-group case list (`NPC.cs:69495`)
        // → the shared TOWN group (`:69422-70571`): townNPC true
        // (`:16303`, aiStyle 7 `:16307`), num59 = ExtraFramesCount[550]
        // = 9 (`NPCID.cs:4837`) — the walk wraps at 25 − 9 = 16 (rows
        // 2..15 — the e8 SkeletonMerchant precedent); num111 = 6,
        // num112 = row 2, not a town slime (`NPCID.cs:4448`'s set =
        // 670/678-684), not the 140/489 idle-row-1 pair (idle snaps
        // row 0), NOT in the `:70562` air pin list (the air holds row 1).
        // num60 = 25 − AttackFrameCount[550] 4 = 21 (`NPCID.cs:4839`).
        // The FULL grounded `ai[0]` pose ladder (`:69541-70403`) is
        // ported below; only the EmoteBubble/Dust/Gore side effects are
        // skipped.
        FindFrameExtra11Kind::DD2Bartender => {
            if i.vy == 0.0 {
                // `:69528-69535` — the grounded ±1 flip runs BEFORE the
                // ai[0] pose chain, so the poses inherit it too.
                if i.direction == 1 {
                    s.sprite_dir = 1;
                }
                if i.direction == -1 {
                    s.sprite_dir = -1;
                }
                // `:69540` — num60 = npcFrameCount[550] −
                // AttackFrameCount[550] = 25 − 4 = 21 (`NPCID.cs:4839`).
                let num60 = kind.frame_count() - 4;
                if i.ai0 == 23.0 {
                    // `:69541-69557` — the two-frame raise: counter++,
                    // rows num60−4 / num60−5 at the 6-tick switch;
                    // ai[1] < 6 pins num60−5.
                    s.counter += 1.0;
                    bartender_pose_guard(s, num60);
                    let mut num63 = if s.counter < 6.0 { num60 - 5 } else { num60 - 4 };
                    if i.ai1 < 6.0 {
                        num63 = num60 - 5;
                    }
                    s.row = num63;
                } else if (20.0..=22.0).contains(&i.ai0) {
                    // `:69559-69796` — the pet-idle zones are NO-OPs for
                    // 550 (its type matches none of the 656/637/638/
                    // town-slime sub-cases), so row + counter HOLD here.
                } else if i.ai0 == 2.0 {
                    // `:69797-69815` — the sit pose: counter++, toggle
                    // rows 0 <-> num60−1 at the 5/40 bands; any other row
                    // snaps to 0. (The town AI sets this at `:55329`.)
                    s.counter += 1.0;
                    if s.row == num60 - 1 && s.counter >= 5.0 {
                        s.row = 0;
                        s.counter = 0.0;
                    } else if s.row == 0 && s.counter >= 40.0 {
                        s.row = num60 - 1;
                        s.counter = 0.0;
                    } else if s.row != 0 && s.row != num60 - 1 {
                        s.row = 0;
                        s.counter = 0.0;
                    }
                } else if i.ai0 == 11.0 {
                    // `:69816-69857` — the raise-and-hold: row 0 ->
                    // num60−1 at counter >= 20; at row num60−1 the pose
                    // holds from counter 50, and from counter 100 the
                    // `Main.rand.Next(20) == 0` roll (`:69840`) resets
                    // the row + counter. `env.rand_next20_zero` is the
                    // pre-resolved roll; the counter-50 dust 216 / gore
                    // 580-582 side effects (`:69821-69838`) and the
                    // `:69850` emote bubble are skipped.
                    s.counter += 1.0;
                    if s.row == num60 - 1 && s.counter >= 50.0 {
                        if s.counter >= 100.0 && env.rand_next20_zero {
                            s.row = 0;
                            s.counter = 0.0;
                        }
                    } else if s.row == 0 && s.counter >= 20.0 {
                        s.row = num60 - 1;
                        s.counter = 0.0;
                    } else if s.row != 0 && s.row != num60 - 1 {
                        s.row = 0;
                        s.counter = 0.0;
                    }
                } else if i.ai0 == 5.0 {
                    // `:69858-69866` — the fixed midpoint frame (the
                    // type-637 `:69863` 19-row override is not 550).
                    s.row = num60 - 3;
                    s.counter = 0.0;
                } else if i.ai0 == 6.0 {
                    // `:69867-69899` — the wave ladder; the dust burst
                    // at `:69879-69893` is a side effect not taken.
                    s.counter += 1.0;
                    bartender_pose_guard(s, num60);
                    s.row = crate::npc_findframe_extra3::humanoid_wave_row(
                        s.counter as f32,
                        num60,
                    );
                    if s.counter >= 300.0 {
                        s.counter = 0.0;
                    }
                } else if i.ai0 == 7.0 || i.ai0 == 19.0 {
                    // `:69900-69939` — 550 is not a town pet
                    // (`IsTownPet[550]` false), so the gate passes; the
                    // emote bubbles at `:69917`/`:69933` are skipped.
                    s.counter += 1.0;
                    bartender_pose_guard(s, num60);
                    let c = s.counter;
                    s.row = if c < 16.0 {
                        0
                    } else if c == 16.0 {
                        0
                    } else if c < 128.0 {
                        if c % 16.0 < 8.0 {
                            num60 - 2
                        } else {
                            0
                        }
                    } else if c < 160.0 {
                        0
                    } else if c == 160.0 {
                        0
                    } else if c < 220.0 {
                        if c % 12.0 < 6.0 {
                            num60 - 2
                        } else {
                            0
                        }
                    } else {
                        0
                    };
                    if s.counter >= 220.0 {
                        s.counter = 0.0;
                    }
                } else if i.ai0 == 9.0 {
                    // `:69941-69962` — the talk pose: the valid rows are 0
                    // and num60−1/−2/−4/−5 (`:69946`); the counter drives
                    // 0 / num60−5 / num60−4, with the ai[1] < 16 / < 10
                    // overrides. (The town AI sets this at `:55415`.)
                    s.counter += 1.0;
                    bartender_pose_guard(s, num60);
                    let mut num76 = if s.counter < 10.0 {
                        0
                    } else if s.counter < 16.0 {
                        num60 - 5
                    } else {
                        num60 - 4
                    };
                    if i.ai1 < 16.0 {
                        num76 = num60 - 5;
                    }
                    if i.ai1 < 10.0 {
                        num76 = 0;
                    }
                    s.row = num76;
                } else if i.ai0 == 18.0 {
                    // `:69963-69995` — the three-band ladder is then
                    // overwritten at `:69994` by
                    // `num78 = Main.npcFrameCount[type] - 2`, so the row
                    // is the fixed count − 2 (= 23 for 550).
                    s.counter += 1.0;
                    bartender_pose_guard(s, num60);
                    s.row = kind.frame_count() - 2;
                } else if i.ai0 == 10.0 || i.ai0 == 13.0 {
                    // `:69997-70016` — a 10-tick lead-in then the 6-tick
                    // sweep over num60..=num60 + 3 (the type-633 0/2
                    // override is not 550).
                    s.counter += 1.0;
                    if s.row != 0 {
                        let d = s.row.wrapping_sub(num60);
                        if d > 3 {
                            s.row = 0;
                            s.counter = 0.0;
                        }
                    }
                    let c = s.counter;
                    s.row = if c < 10.0 {
                        0
                    } else if c < 16.0 {
                        num60
                    } else if c < 22.0 {
                        num60 + 1
                    } else if c < 28.0 {
                        num60 + 2
                    } else if c < 34.0 {
                        num60 + 3
                    } else {
                        0
                    };
                } else if i.ai0 == 15.0 {
                    // `:70018-70042` — `ai[1] / AttackTime[550]` (= 34,
                    // `NPCID.cs:4851`) picks the four attack frames.
                    s.counter += 1.0;
                    if s.row != 0 {
                        let d = s.row.wrapping_sub(num60);
                        if d > 3 {
                            s.row = 0;
                            s.counter = 0.0;
                        }
                    }
                    let num84 = i.ai1 / 34.0;
                    s.row = if num84 > 0.65 {
                        num60
                    } else if num84 > 0.5 {
                        num60 + 1
                    } else if num84 > 0.35 {
                        num60 + 2
                    } else if num84 > 0.0 {
                        num60 + 3
                    } else {
                        0
                    };
                } else if i.ai0 == 25.0 {
                    // `:70044-70047` — frame.Y = num (row 1).
                    s.row = 1;
                } else if i.ai0 == 12.0 {
                    // `:70048-70060` — `num60 + GetShootingFrame(ai[2])`.
                    s.counter += 1.0;
                    if s.row != 0 {
                        let d = s.row.wrapping_sub(num60);
                        if d > 4 {
                            s.row = 0;
                            s.counter = 0.0;
                        }
                    }
                    s.row = (num60 as i32 + bartender_shooting_frame(i.ai2)) as u32;
                } else if i.ai0 == 14.0 || i.ai0 == 24.0 {
                    // `:70061-70088` — the 12-tick alternation over
                    // num60 / num60+1; the ai[0] == 24 emote bubbles
                    // (`:70078`/`:70082`) are skipped, and counter >=
                    // 240 snaps the row to 0.
                    s.counter += 1.0;
                    if s.row != 0 {
                        let d = s.row.wrapping_sub(num60);
                        if d > 1 {
                            s.row = 0;
                            s.counter = 0.0;
                        }
                    }
                    s.row = if (s.counter % 12.0) * 2.0 < 12.0 { num60 } else { num60 + 1 };
                    if i.ai0 == 24.0 && s.counter >= 240.0 {
                        s.row = 0;
                    }
                } else if i.ai0 == 1001.0 {
                    // `:70090-70094` — the bow frame, counter zeroed.
                    s.row = num60 - 1;
                    s.counter = 0.0;
                } else if i.ai0 == 3.0 || i.ai0 == 4.0 {
                    // `:70095-70193` — the talk pair (`CanTalk` holds:
                    // isLikeATownNPC && aiStyle == 7 && grounded &&
                    // !IsTownPet[550]); the emote bubbles at `:70182`/
                    // `:70186` are skipped.
                    s.counter += 1.0;
                    bartender_pose_guard(s, num60);
                    s.row = crate::npc_findframe_extra3::humanoid_talk_row(
                        s.counter as f32,
                        num60,
                        i.ai0 == 3.0,
                        env.net_mode == 1,
                    );
                    if s.counter >= 420.0 {
                        s.counter = 0.0;
                    }
                } else if i.ai0 == 16.0 || i.ai0 == 17.0 {
                    // `:70195-70403` — both halves write the same nod
                    // strip (`flag6 ? num97 : num97`); the emote pick
                    // `:70296-70397` is skipped.
                    s.counter += 1.0;
                    bartender_pose_guard(s, num60);
                    s.row = crate::npc_findframe_extra3::humanoid_nod_row(
                        s.counter as f32,
                        num60,
                        env.net_mode == 1,
                    );
                    if s.counter >= 420.0 {
                        s.counter = 0.0;
                    }
                } else if i.vx == 0.0 {
                    // `:70404-70434` — the idle snap (550 keeps row 0).
                    s.row = 0;
                    s.counter = 0.0;
                } else {
                    // `:70436-70499` — num111 = 6, num112 = row 2.
                    // `:70487-70490`.
                    if s.row < 2 {
                        s.row = 2;
                    }
                    // `:70467-70468`.
                    s.counter += f64::from(i.vx.abs() * 2.0);
                    s.counter += 1.0;
                    // `:70491-70495`.
                    if s.counter > 6.0 {
                        s.row += 1;
                        s.counter = 0.0;
                    }
                    // `:70496-70499` — the ExtraFramesCount-9 wrap.
                    if s.row >= kind.frame_count() - 9 {
                        s.row = 2;
                    }
                }
            } else {
                // `:70557-70565` — the group air tail: row 1, the
                // counter zeroed; 550 is NOT in the `:70562` pin list.
                s.counter = 0.0;
                s.row = 1;
            }
        }
        // `case 552`/`case 553`/`case 554` (`NPC.cs:68329-68331` →
        // `:68332-68369`): the ai[0] > 0 attack ladder
        // (`:68332-68346`): the UNCONDITIONAL sprite copy, the row
        // outside 10..13 OR ai[1] == 29 resets to row 10 + counter 0,
        // the ++counter >= 6 step gated on row < 13 (at row 13 the
        // counter keeps growing — the C# writes no reset there); else
        // the grounded walk: the vy == 0 sprite copy (`:68347-68350`),
        // the air-OR-backpedal row-8 pin (`:68351-68356`), the idle
        // row-9 snap (`:68357-68362`), the |vx| accumulator with the
        // >= 64 (or negative) reset (`:68363-68367`) and the
        // `(int)(counter/8)` row (`:68368`) over rows 0-7.
        FindFrameExtra11Kind::DD2GoblinT1
        | FindFrameExtra11Kind::DD2GoblinT2
        | FindFrameExtra11Kind::DD2GoblinT3 => {
            // `:68332-68346`.
            if i.ai0 > 0.0 {
                s.sprite_dir = i.direction;
                if s.row < 10 || s.row > 13 || i.ai1 == 29.0 {
                    s.row = 10;
                    s.counter = 0.0;
                }
                s.counter += 1.0;
                if s.counter >= 6.0 && s.row < 13 {
                    s.counter = 0.0;
                    s.row += 1;
                }
                return;
            }
            // `:68347-68350`.
            if i.vy == 0.0 {
                s.sprite_dir = i.direction;
            }
            // `:68351-68356`.
            if i.vy != 0.0
                || (i.direction == -1 && i.vx > 0.0)
                || (i.direction == 1 && i.vx < 0.0)
            {
                s.counter = 0.0;
                s.row = 8;
                return;
            }
            // `:68357-68362`.
            if i.vx == 0.0 {
                s.counter = 0.0;
                s.row = 9;
                return;
            }
            // `:68363-68368`.
            s.counter += f64::from(i.vx.abs());
            if s.counter >= 64.0 || s.counter < 0.0 {
                s.counter = 0.0;
            }
            s.row = (s.counter / 8.0) as i32 as u32;
        }
        // `case 555`/`case 556`/`case 557` (`NPC.cs:68675-68677` →
        // `:68678-68715`): the ai[1] > 0 && ai[0] > 0 attack ladder
        // (`:68678-68692`): the UNCONDITIONAL sprite copy, the row
        // outside 10..16 OR ai[1] == 41 resets to row 10 + counter 0,
        // the ++counter >= 6 step gated on row < 16 (at row 16 the
        // counter keeps growing); else the walk: the vy == 0 sprite
        // copy (`:68693-68696`), the air-OR-backpedal row-1 pin
        // (`:68697-68702`), the idle row-0 snap (`:68703-68708`), the
        // |vx| accumulator with the >= 64 (or negative) reset
        // (`:68709-68713`) and the `(int)(counter/8) + 2` row
        // (`:68714`) over rows 2-9.
        FindFrameExtra11Kind::DD2GoblinBomberT1
        | FindFrameExtra11Kind::DD2GoblinBomberT2
        | FindFrameExtra11Kind::DD2GoblinBomberT3 => {
            // `:68678-68692`.
            if i.ai1 > 0.0 && i.ai0 > 0.0 {
                s.sprite_dir = i.direction;
                if s.row < 10 || s.row > 16 || i.ai1 == 41.0 {
                    s.row = 10;
                    s.counter = 0.0;
                }
                s.counter += 1.0;
                if s.counter >= 6.0 && s.row < 16 {
                    s.counter = 0.0;
                    s.row += 1;
                }
                return;
            }
            // `:68693-68696`.
            if i.vy == 0.0 {
                s.sprite_dir = i.direction;
            }
            // `:68697-68702`.
            if i.vy != 0.0
                || (i.direction == -1 && i.vx > 0.0)
                || (i.direction == 1 && i.vx < 0.0)
            {
                s.counter = 0.0;
                s.row = 1;
                return;
            }
            // `:68703-68708`.
            if i.vx == 0.0 {
                s.counter = 0.0;
                s.row = 0;
                return;
            }
            // `:68709-68714`.
            s.counter += f64::from(i.vx.abs());
            if s.counter >= 64.0 || s.counter < 0.0 {
                s.counter = 0.0;
            }
            s.row = (s.counter / 8.0) as i32 as u32 + 2;
        }
        // `case 558`/`case 559`/`case 560` (`NPC.cs:68716-68718` →
        // `:68719-68751`): the vx-sign sprite copies
        // (`:68720-68727`), the `ToRotation` aim (`Utils.cs:1721` =
        // atan2(vy, vx)) + `(float)Math.PI` when vx < 0 (`:68728-68732`
        // — the REAL PI, not the eye group's literal 3.14f),
        // OVERRIDDEN to `vx * 0.1` when ai[0] != 2 (`:68733-68736`);
        // the rotation write EVERY tick (`:68737`); the ai[0] == 2
        // dive row-4 pin with the counter UNTOUCHED (`:68738-68741`)
        // else the ++counter >= 6 step over rows 0-3 with the >= 4
        // wrap (`:68742-68750`). Our v1 arm missed the sprite AND
        // rotation writes entirely.
        FindFrameExtra11Kind::DD2WyvernT1
        | FindFrameExtra11Kind::DD2WyvernT2
        | FindFrameExtra11Kind::DD2WyvernT3 => {
            // `:68720-68727`.
            if i.vx > 0.0 {
                s.sprite_dir = 1;
            }
            if i.vx < 0.0 {
                s.sprite_dir = -1;
            }
            // `:68728-68732` — ToRotation + PI when moving left. XNA
            // `Vector2.ToRotation()` = `(float)Math.Atan2((double)Y,
            // (double)X)`: atan2 runs in double, cast once to f32.
            let mut aim = f64::from(i.vy).atan2(f64::from(i.vx)) as f32;
            if i.vx < 0.0 {
                aim += std::f32::consts::PI;
            }
            // `:68733-68736` — the non-dive override.
            if i.ai0 != 2.0 {
                aim = i.vx * 0.1;
            }
            // `:68737`.
            s.rotation = aim;
            // `:68738-68750`.
            if i.ai0 == 2.0 {
                s.row = 4;
            } else {
                s.counter += 1.0;
                if s.counter >= 6.0 {
                    s.row += 1;
                    s.counter = 0.0;
                    if s.row >= 4 {
                        s.row = 0;
                    }
                }
            }
        }
        // `case 561`/`case 562`/`case 563` (`NPC.cs:68634-68636` →
        // `:68637-68674`): the goblin shape with the ai[1] > 0 &&
        // ai[0] > 0 attack gate (`:68637-68651`): the UNCONDITIONAL
        // sprite copy, the row outside 10..13 OR ai[1] == 89 resets to
        // row 10 + counter 0, the ++counter >= 6 step gated on row < 13
        // (the row-13 counter-keep-growing quirk); else the walk: the
        // vy == 0 sprite copy (`:68652-68655`), the air-OR-backpedal
        // row-8 pin (`:68656-68661`), the idle row-9 snap
        // (`:68662-68667`), the |vx| accumulator with the >= 64 (or
        // negative) reset (`:68668-68672`) and the `(int)(counter/8)`
        // row (`:68673`) over rows 0-7.
        FindFrameExtra11Kind::DD2JavelinT1
        | FindFrameExtra11Kind::DD2JavelinT2
        | FindFrameExtra11Kind::DD2JavelinT3 => {
            // `:68637-68651`.
            if i.ai1 > 0.0 && i.ai0 > 0.0 {
                s.sprite_dir = i.direction;
                if s.row < 10 || s.row > 13 || i.ai1 == 89.0 {
                    s.row = 10;
                    s.counter = 0.0;
                }
                s.counter += 1.0;
                if s.counter >= 6.0 && s.row < 13 {
                    s.counter = 0.0;
                    s.row += 1;
                }
                return;
            }
            // `:68652-68655`.
            if i.vy == 0.0 {
                s.sprite_dir = i.direction;
            }
            // `:68656-68661`.
            if i.vy != 0.0
                || (i.direction == -1 && i.vx > 0.0)
                || (i.direction == 1 && i.vx < 0.0)
            {
                s.counter = 0.0;
                s.row = 8;
                return;
            }
            // `:68662-68667`.
            if i.vx == 0.0 {
                s.counter = 0.0;
                s.row = 9;
                return;
            }
            // `:68668-68673`.
            s.counter += f64::from(i.vx.abs());
            if s.counter >= 64.0 || s.counter < 0.0 {
                s.counter = 0.0;
            }
            s.row = (s.counter / 8.0) as i32 as u32;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(vx: f32, vy: f32) -> FrameInput {
        FrameInput { vx, vy, ..Default::default() }
    }

    fn rows_over(kind: FindFrameExtra11Kind, i: FrameInput, ticks: usize) -> Vec<u32> {
        let mut s = FrameState::default();
        let mut out = Vec::new();
        for _ in 0..ticks {
            find_frame_extra11(kind, &mut s, &i);
            out.push(s.row);
        }
        out
    }

    /// The frame-count table agrees with the port's verbatim
    /// `NPC_FRAME_COUNT` (`Main.cs:2047` initializer cross-check).
    #[test]
    fn f27s11_frame_counts_match_the_port_table() {
        let table = crate::render::entities::NPC_FRAME_COUNT;
        for k in [
            FindFrameExtra11Kind::ArmedZombieTwiggy,
            FindFrameExtra11Kind::ArmedZombieCenx,
            FindFrameExtra11Kind::DD2Bartender,
            FindFrameExtra11Kind::DD2GoblinT1,
            FindFrameExtra11Kind::DD2GoblinT2,
            FindFrameExtra11Kind::DD2GoblinT3,
            FindFrameExtra11Kind::DD2GoblinBomberT1,
            FindFrameExtra11Kind::DD2GoblinBomberT2,
            FindFrameExtra11Kind::DD2GoblinBomberT3,
            FindFrameExtra11Kind::DD2WyvernT1,
            FindFrameExtra11Kind::DD2WyvernT2,
            FindFrameExtra11Kind::DD2WyvernT3,
            FindFrameExtra11Kind::DD2JavelinT1,
            FindFrameExtra11Kind::DD2JavelinT2,
            FindFrameExtra11Kind::DD2JavelinT3,
        ] {
            assert_eq!(
                k.frame_count(),
                table[k.vanilla_type() as usize],
                "type {}",
                k.vanilla_type()
            );
        }
    }

    /// 435/436 the armed-zombie tail: the VERBATIM d49 group machine —
    /// the ai[2] swing ladder breaking before the flip, the air/turn
    /// row-2 pin, the |vx| bands with the >=32 reset-tick row-HOLD.
    /// Expectations re-derived by mechanical replay of the C#
    /// transcription (integer accumulators, exact in f32).
    #[test]
    fn f27s11_armed_zombie_tail_rides_the_d49_group_machine() {
        for k in [FindFrameExtra11Kind::ArmedZombieTwiggy, FindFrameExtra11Kind::ArmedZombieCenx] {
            // vx 2: +2 a tick — the <8/<16/<24/<32 bands rows 0/1/2/1,
            // the >=32 reset tick HOLDS row 1, then the cycle restarts.
            let rows = rows_over(k, input(2.0, 0.0), 17);
            assert_eq!(rows, vec![0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 1, 1, 1, 1, 1, 0]);
            // The reset-tick row-HOLD: row 1 + counter 30 → 32 zeroes
            // the counter, the row stays 1 (the C# writes no frame).
            let mut s = FrameState { row: 1, counter: 30.0, ..Default::default() };
            find_frame_extra11(k, &mut s, &input(2.0, 0.0));
            assert_eq!((s.row, s.counter), (1, 0.0));
            // The ai[2] swing ladder: rows 3/4/5/6, the counter AND
            // sprite UNTOUCHED (the break lands before the flip).
            for (ai2, row) in [(3.0, 3u32), (7.0, 4), (12.0, 5), (20.0, 6)] {
                let mut s = FrameState { row: 1, counter: 9.0, sprite_dir: -1, ..Default::default() };
                let mut i = input(2.0, 0.0);
                i.ai2 = ai2;
                find_frame_extra11(k, &mut s, &i);
                assert_eq!((s.row, s.counter, s.sprite_dir), (row, 9.0, -1));
            }
            // The air pin: row 2, counter zeroed.
            let mut s = FrameState { row: 5, counter: 4.0, ..Default::default() };
            find_frame_extra11(k, &mut s, &input(2.0, -3.0));
            assert_eq!((s.row, s.counter), (2, 0.0));
            // The counter-motion pin: direction -1 + vx +2 → row 2,
            // but the grounded flip fires FIRST (sprite -1).
            let mut i = input(2.0, 0.0);
            i.direction = -1;
            find_frame_extra11(k, &mut s, &i);
            assert_eq!((s.row, s.counter, s.sprite_dir), (2, 0.0, -1));
            // The idle snap: row 0, counter zeroed.
            find_frame_extra11(k, &mut s, &input(0.0, 0.0));
            assert_eq!((s.row, s.counter), (0, 0.0));
            // direction 0 leaves the sprite alone (the ±1 gates).
            let mut s = FrameState { sprite_dir: -1, ..Default::default() };
            let mut i = input(2.0, 0.0);
            i.direction = 0;
            find_frame_extra11(k, &mut s, &i);
            assert_eq!(s.sprite_dir, -1);
        }
    }

    /// 550 DD2Bartender: the town walk — num57 = 9 (the wrap at 16),
    /// num108 = 6 (the |vx|*2+1 >6 stride), idle row 0, air row 1, the
    /// ±1 flip. Expectations re-derived by mechanical replay.
    #[test]
    fn f27s11_bartender_walks_the_town_wrap_at_sixteen() {
        let k = FindFrameExtra11Kind::DD2Bartender;
        // vx 1: +3 a tick — the >6 step every 3rd tick, the lift-to-2.
        let rows = rows_over(k, input(1.0, 0.0), 12);
        assert_eq!(rows, vec![2, 2, 3, 3, 3, 4, 4, 4, 5, 5, 5, 6]);
        // The wrap: row 15 + counter 6 → +3 = 9 > 6 steps to 16, the
        // >= 25-9 wrap snaps 2.
        let mut s = FrameState { row: 15, counter: 6.0, ..Default::default() };
        find_frame_extra11(k, &mut s, &input(1.0, 0.0));
        assert_eq!((s.row, s.counter), (2, 0.0));
        // The idle snap: row 0 + counter 0 (NOT the 140/489 row-1 pair).
        let mut s = FrameState { row: 7, counter: 4.0, ..Default::default() };
        find_frame_extra11(k, &mut s, &input(0.0, 0.0));
        assert_eq!((s.row, s.counter), (0, 0.0));
        // The air tail: row 1 + counter 0 (NOT in the :69647 pin list).
        let mut s = FrameState { row: 7, counter: 4.0, ..Default::default() };
        find_frame_extra11(k, &mut s, &input(1.0, -3.0));
        assert_eq!((s.row, s.counter), (1, 0.0));
        // The grounded ±1 flip; direction 0 leaves the sprite alone.
        let mut s = FrameState::default();
        let mut i = input(1.0, 0.0);
        i.direction = -1;
        find_frame_extra11(k, &mut s, &i);
        assert_eq!(s.sprite_dir, -1);
        let mut i = input(1.0, 0.0);
        i.direction = 0;
        find_frame_extra11(k, &mut s, &i);
        assert_eq!(s.sprite_dir, -1);
        // No rotation write.
        let mut s = FrameState { rotation: 0.5, ..Default::default() };
        find_frame_extra11(k, &mut s, &input(1.0, 0.0));
        assert_eq!(s.rotation, 0.5);
    }

    /// 550 DD2Bartender: the humanoid-group `ai[0]` pose ladder
    /// (`NPC.cs:69541-70403`, num60 = 25 - 4 = 21) — the 10/13 attack
    /// sweep, the 5 midpoint, the 18 fixed `count - 2` row, the 23
    /// raise, the 6 wave ladder, the 7/19 blink, the 11 raise/hold with
    /// the pre-resolved `Next(20) == 0` reset, the 15 attack bands, 25,
    /// 12 (`GetShootingFrame`), 14/24, 1001, the 3/4 talk and 16/17 nod
    /// ladders (incl. the `netMode == 1` client arms). Expectations
    /// re-derived by mechanical replay of the C# transcription.
    ///
    /// Rows/counter only: the pose side effects run live in
    /// `npc_findframe_mid1::town_pose_fx_tail` after the slot's FindFrame
    /// (`world_sim/npcs.rs`) — the ai[0] == 6 wave dust burst
    /// (`NPC.cs:69879-69893`), the ai[0] == 11 emote 89 (`:69850`), the
    /// ai[0] == 24 bubbles (`:70076-70083`) and the ai[0] == 16 partner
    /// picker (`:70296-70397`). The ai[0] == 11 counter-50 Dust 216 /
    /// Gore 580-582 burst (`:69821-69838`) has no emitter for 550: ai[0] == 11
    /// is unreachable for 550 in vanilla (only type 229 sets it,
    /// `NPC.cs:55967-55971`; 550 sets ai[0] == 18 at `:55942-55952`) —
    /// the audit 4 c12018 deviation recorded in `docs/ANALYSIS.md`.
    #[test]
    fn f27s11_bartender_humanoid_pose_ladder() {
        let k = FindFrameExtra11Kind::DD2Bartender;
        // 10/13: 10-tick lead-in, then 6 ticks per row over num60..=num60+3
        // (21, 22, 23, 24), then 0 forever (the counter keeps growing).
        for ai0 in [10.0f32, 13.0] {
            let mut s = FrameState::default();
            let mut rows = Vec::new();
            for _ in 0..40 {
                let i = FrameInput { ai0, ..Default::default() };
                find_frame_extra11(k, &mut s, &i);
                rows.push(s.row);
            }
            assert_eq!(
                rows,
                vec![
                    0, 0, 0, 0, 0, 0, 0, 0, 0, 21, 21, 21, 21, 21, 21, 22, 22, 22, 22, 22,
                    22, 23, 23, 23, 23, 23, 23, 24, 24, 24, 24, 24, 24, 0, 0, 0, 0, 0, 0, 0,
                ],
                "ai0 {ai0}"
            );
        }
        // The 10/13 guard: a row outside 0 or num60..=num60+3 resets the
        // row AND counter before the lead-in; a valid row survives.
        let i10 = FrameInput { ai0: 10.0, ..Default::default() };
        let mut s = FrameState { row: 5, counter: 7.0, ..Default::default() };
        find_frame_extra11(k, &mut s, &i10);
        assert_eq!((s.row, s.counter), (0, 0.0));
        let mut s = FrameState { row: 24, counter: 32.0, ..Default::default() };
        find_frame_extra11(k, &mut s, &i10);
        assert_eq!((s.row, s.counter), (24, 33.0));
        // 5: fixed midpoint num60 - 3 = 18, counter zeroed.
        let mut s = FrameState { row: 4, counter: 9.0, ..Default::default() };
        find_frame_extra11(k, &mut s, &FrameInput { ai0: 5.0, ..Default::default() });
        assert_eq!((s.row, s.counter), (18, 0.0));
        // 18: the ladder is overwritten by count - 2 = 23; an invalid
        // row+counter resets first, the row still lands 23.
        let mut s = FrameState { row: 5, counter: 3.0, ..Default::default() };
        find_frame_extra11(k, &mut s, &FrameInput { ai0: 18.0, ..Default::default() });
        assert_eq!((s.row, s.counter), (23, 0.0));
        let mut s = FrameState { row: 0, counter: 10.0, ..Default::default() };
        find_frame_extra11(k, &mut s, &FrameInput { ai0: 18.0, ..Default::default() });
        assert_eq!((s.row, s.counter), (23, 11.0));
        // 25: row 1, counter untouched. 1001: num60 - 1 = 20, counter 0.
        let mut s = FrameState { row: 4, counter: 9.0, ..Default::default() };
        find_frame_extra11(k, &mut s, &FrameInput { ai0: 25.0, ..Default::default() });
        assert_eq!((s.row, s.counter), (1, 9.0));
        let mut s = FrameState { row: 4, counter: 9.0, ..Default::default() };
        find_frame_extra11(k, &mut s, &FrameInput { ai0: 1001.0, ..Default::default() });
        assert_eq!((s.row, s.counter), (20, 0.0));
        // 23: the 6-tick switch num60 - 5 (16) -> num60 - 4 (17); ai[1] < 6
        // pins 16.
        let mut s = FrameState::default();
        let mut seen = Vec::new();
        for _ in 0..8 {
            let i = FrameInput { ai0: 23.0, ai1: 6.0, ..Default::default() };
            find_frame_extra11(k, &mut s, &i);
            seen.push((s.row, s.counter));
        }
        assert_eq!(
            seen,
            vec![
                (16, 1.0),
                (16, 2.0),
                (16, 3.0),
                (16, 4.0),
                (16, 5.0),
                (17, 6.0),
                (17, 7.0),
                (17, 8.0),
            ]
        );
        let mut s = FrameState { counter: 9.0, ..Default::default() };
        find_frame_extra11(k, &mut s, &FrameInput { ai0: 23.0, ai1: 5.0, ..Default::default() });
        assert_eq!(s.row, 16, "ai[1] < 6 pins num60 - 5");
        // 11: row 0 -> num60 - 1 at counter 20; the hold from 50; the
        // counter >= 100 reset only when the resolved roll is true.
        let i11 = FrameInput { ai0: 11.0, ..Default::default() };
        let mut s = FrameState { row: 0, counter: 19.0, ..Default::default() };
        find_frame_extra11(k, &mut s, &i11);
        assert_eq!((s.row, s.counter), (20, 0.0), "counter 20 raises");
        let mut s = FrameState { row: 20, counter: 49.0, ..Default::default() };
        find_frame_extra11(k, &mut s, &i11);
        assert_eq!((s.row, s.counter), (20, 50.0), "the hold begins at 50");
        let mut s = FrameState { row: 20, counter: 99.0, ..Default::default() };
        find_frame_extra11(k, &mut s, &i11);
        assert_eq!((s.row, s.counter), (20, 100.0), "roll false holds");
        let mut s = FrameState { row: 20, counter: 99.0, ..Default::default() };
        let env = FrameEnv { net_mode: 0, rand_next20_zero: true };
        find_frame_extra11_with_env(k, &mut s, &i11, &env);
        assert_eq!((s.row, s.counter), (0, 0.0), "roll true resets");
        let mut s = FrameState { row: 5, counter: 3.0, ..Default::default() };
        find_frame_extra11(k, &mut s, &i11);
        assert_eq!((s.row, s.counter), (0, 0.0), "invalid row snaps to 0");
        // 6: the wave ladder (0 / 16 / 17 at the 10/16/46/... bands) and
        // the >= 300 counter reset.
        let i6 = FrameInput { ai0: 6.0, ..Default::default() };
        let mut s = FrameState::default();
        let mut seen = Vec::new();
        for _ in 0..46 {
            find_frame_extra11(k, &mut s, &i6);
            seen.push((s.counter, s.row));
        }
        assert_eq!(seen[8], (9.0, 0), "9 < 10 -> 0");
        assert_eq!(seen[9], (10.0, 16), "10 -> num60 - 5");
        assert_eq!(seen[14], (15.0, 16));
        assert_eq!(seen[15], (16.0, 17), "16 -> num60 - 4");
        assert_eq!(seen[44], (45.0, 17));
        assert_eq!(seen[45], (46.0, 16), "46 -> num60 - 5");
        let mut s = FrameState { counter: 299.0, ..Default::default() };
        find_frame_extra11(k, &mut s, &i6);
        assert_eq!((s.row, s.counter), (0, 0.0), ">= 300 resets after the row");
        // 7/19: the blink ladder.
        let blink = |ai0: f32, start: f64| {
            let mut s = FrameState { counter: start, ..Default::default() };
            let i = FrameInput { ai0, ..Default::default() };
            find_frame_extra11(k, &mut s, &i);
            (s.row, s.counter)
        };
        for ai0 in [7.0f32, 19.0] {
            assert_eq!(blink(ai0, 14.0), (0, 15.0), "15 < 16");
            assert_eq!(blink(ai0, 15.0), (0, 16.0), "16 == 16");
            assert_eq!(blink(ai0, 16.0), (19, 17.0), "17 % 16 = 1 -> num60 - 2");
            assert_eq!(blink(ai0, 23.0), (0, 24.0), "24 % 16 = 8");
            assert_eq!(blink(ai0, 127.0), (0, 128.0));
            assert_eq!(blink(ai0, 159.0), (0, 160.0), "160 == 160");
            assert_eq!(blink(ai0, 166.0), (0, 167.0), "167 % 12 = 11");
            assert_eq!(blink(ai0, 167.0), (19, 168.0), "168 % 12 = 0");
            assert_eq!(blink(ai0, 219.0), (0, 0.0), "220 resets");
        }
        // 15: ai[1] / AttackTime[550] (34) picks the four attack rows.
        for (ai1, row) in [
            (0.0f32, 0u32),
            (1.0, 24),
            (11.0, 24),
            (12.0, 23),
            (17.0, 23),
            (18.0, 22),
            (22.0, 22),
            (23.0, 21),
            (34.0, 21),
        ] {
            let mut s = FrameState { row: 1, counter: 2.0, ..Default::default() };
            let i = FrameInput { ai0: 15.0, ai1, ..Default::default() };
            find_frame_extra11(k, &mut s, &i);
            assert_eq!(s.row, row, "ai1 {ai1}");
        }
        // 12: num60 + GetShootingFrame(ai[2]) — 550 is not in the
        // post-shift type list: -4 in [-0.1, 0.1], 0 below -0.1, 2 in
        // (0.1, 0.3], 3 above 0.3.
        for (ai2, row) in [
            (-0.5f32, 21u32),
            (-0.1, 17),
            (0.0, 17),
            (0.1, 17),
            (0.2, 23),
            (0.3, 23),
            (0.4, 24),
        ] {
            let mut s = FrameState { row: 21, counter: 5.0, ..Default::default() };
            let i = FrameInput { ai0: 12.0, ai2, ..Default::default() };
            find_frame_extra11(k, &mut s, &i);
            assert_eq!(s.row, row, "ai2 {ai2}");
        }
        // 14/24: the 12-tick alternation num60 / num60 + 1; ai[0] == 24
        // snaps to 0 from counter 240.
        let mut s = FrameState::default();
        let mut rows = Vec::new();
        for _ in 0..13 {
            find_frame_extra11(k, &mut s, &FrameInput { ai0: 14.0, ..Default::default() });
            rows.push(s.row);
        }
        assert_eq!(rows, vec![21, 21, 21, 21, 21, 22, 22, 22, 22, 22, 22, 21, 21]);
        let mut s = FrameState { counter: 239.0, ..Default::default() };
        find_frame_extra11(k, &mut s, &FrameInput { ai0: 24.0, ..Default::default() });
        assert_eq!((s.row, s.counter), (0, 240.0), ">= 240 snaps row 0");
        // 3/4 talk and 16/17 nod: the C# boundaries at the single-player
        // default and the netMode == 1 client fall-through.
        let at = |ai0: f32, target: f64, net_mode: i32| {
            let mut s = FrameState { counter: target - 1.0, ..Default::default() };
            let i = FrameInput { ai0, ..Default::default() };
            let env = FrameEnv { net_mode, rand_next20_zero: false };
            find_frame_extra11_with_env(k, &mut s, &i, &env);
            (s.row, s.counter)
        };
        assert_eq!(at(3.0, 10.0, 0), (16, 10.0), "10 -> num60 - 5");
        assert_eq!(at(3.0, 16.0, 0), (17, 16.0), "16 -> num60 - 4");
        assert_eq!(at(3.0, 60.0, 0), (0, 60.0));
        assert_eq!(at(3.0, 216.0, 0), (0, 216.0), "single-player 216");
        assert_eq!(at(3.0, 216.0, 1), (19, 216.0), "client 216 -> %12");
        assert_eq!(at(3.0, 217.0, 0), (19, 217.0), "217 % 12 = 1");
        assert_eq!(at(3.0, 222.0, 0), (0, 222.0), "222 % 12 = 6");
        assert_eq!(at(3.0, 320.0, 0), (0, 320.0), "single-player 320");
        assert_eq!(at(3.0, 320.0, 1), (19, 320.0), "client 320 -> %16");
        assert_eq!(at(3.0, 321.0, 0), (19, 321.0), "321 % 16 = 1");
        assert_eq!(at(4.0, 69.0, 0), (0, 69.0));
        assert_eq!(at(4.0, 70.0, 0), (0, 70.0), "single-player 70");
        assert_eq!(at(4.0, 70.0, 1), (19, 70.0), "client 70 -> %16");
        assert_eq!(at(4.0, 72.0, 0), (0, 72.0), "72 % 16 = 8");
        assert_eq!(at(4.0, 162.0, 0), (16, 162.0), "162 -> num60 - 5");
        assert_eq!(at(4.0, 186.0, 0), (16, 186.0), "186 < 200 -> num60 - 5");
        assert_eq!(at(4.0, 200.0, 0), (0, 200.0));
        assert_eq!(at(4.0, 321.0, 0), (20, 321.0), "321 -> num60 - 1");
        assert_eq!(at(4.0, 326.0, 0), (0, 326.0));
        assert_eq!(at(16.0, 10.0, 0), (16, 10.0));
        assert_eq!(at(16.0, 16.0, 0), (17, 16.0));
        assert_eq!(at(16.0, 40.0, 0), (0, 40.0), "single-player 40");
        assert_eq!(at(16.0, 40.0, 1), (17, 40.0), "client 40 -> num60 - 4");
        assert_eq!(at(16.0, 41.0, 0), (17, 41.0));
        assert_eq!(at(16.0, 100.0, 0), (0, 100.0), "single-player 100");
        assert_eq!(at(16.0, 100.0, 1), (17, 100.0), "client 100 -> num60 - 4");
        assert_eq!(at(16.0, 160.0, 0), (0, 160.0), "single-player 160");
        assert_eq!(at(16.0, 160.0, 1), (17, 160.0), "client 160 -> num60 - 4");
        assert_eq!(at(16.0, 161.0, 0), (17, 161.0));
        assert_eq!(at(16.0, 220.0, 0), (16, 220.0), "220 -> num60 - 5");
        assert_eq!(at(16.0, 226.0, 0), (0, 226.0));
        assert_eq!(at(17.0, 100.0, 1), (17, 100.0), "17 shares the nod strip");
    }

    /// Audit 4 c12018 witness: the live side-effect pass
    /// (`npc_findframe_mid1::town_pose_fx_tail`, run after every slot's
    /// FindFrame in `world_sim/npcs.rs`) gates on the humanoid frame count,
    /// the attack rows and the CanTalk set; 550 must satisfy them so its
    /// ai[0] == 6 dust burst and ai[0] == 16 partner picker fire.
    #[test]
    fn f27s11_bartender_feeds_the_live_humanoid_side_effect_tail() {
        let k = crate::npc::NpcKind::DD2Bartender;
        assert_eq!(k.humanoid_frame_count(), 25);
        assert_eq!(k.attack_frame_count(), 4);
        assert!(k.is_town_npc_like(), "CanTalk town gate");
        assert_eq!(k.ai_style(), 7);
        assert!(!k.is_town_pet(), "not in the IsTownPet set");
    }

    /// 552/553/554 the DD2 goblins: the ai[0] attack ladder rows 10-13
    /// (the ai[1] == 29 reset, the row-13 counter-keep-growing quirk)
    /// + the walk (air 8, idle 9, the |vx| >=64 reset + counter/8 row).
    /// Expectations re-derived by mechanical replay.
    #[test]
    fn f27s11_goblins_walk_the_attack_ladder_and_the_64_reset() {
        for k in [
            FindFrameExtra11Kind::DD2GoblinT1,
            FindFrameExtra11Kind::DD2GoblinT2,
            FindFrameExtra11Kind::DD2GoblinT3,
        ] {
            // vx 4: +4 a tick — the (int)(counter/8) row, the >=64
            // reset tick shows row 0.
            let rows = rows_over(k, input(4.0, 0.0), 16);
            assert_eq!(rows, vec![0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 0]);
            // The attack ladder: ai0 1 — rows 10(x5)/11(x6)/12(x6)/13.
            let mut i = input(0.0, 0.0);
            i.ai0 = 1.0;
            let rows = rows_over(k, i, 20);
            assert_eq!(
                rows,
                vec![10, 10, 10, 10, 10, 11, 11, 11, 11, 11, 11, 12, 12, 12, 12, 12, 12, 13, 13, 13]
            );
            // The row-13 quirk: the counter keeps growing (no reset).
            let mut s = FrameState { row: 13, counter: 5.0, ..Default::default() };
            find_frame_extra11(k, &mut s, &i);
            assert_eq!((s.row, s.counter), (13, 6.0));
            // The ai[1] == 29 reset: row 10, counter 0 THEN ++ → 1.
            let mut s = FrameState { row: 12, counter: 3.0, ..Default::default() };
            let mut i29 = i;
            i29.ai1 = 29.0;
            find_frame_extra11(k, &mut s, &i29);
            assert_eq!((s.row, s.counter), (10, 1.0));
            // The attack sprite copy is UNCONDITIONAL (0 included).
            let mut s = FrameState { sprite_dir: -1, ..Default::default() };
            let mut i0 = i;
            i0.direction = 0;
            find_frame_extra11(k, &mut s, &i0);
            assert_eq!(s.sprite_dir, 0);
            // The air pin: row 8 + counter 0.
            let mut s = FrameState { row: 3, counter: 20.0, ..Default::default() };
            find_frame_extra11(k, &mut s, &input(4.0, -3.0));
            assert_eq!((s.row, s.counter), (8, 0.0));
            // The backpedal pin: direction -1 + vx +4 → row 8.
            let mut i = input(4.0, 0.0);
            i.direction = -1;
            find_frame_extra11(k, &mut s, &i);
            assert_eq!((s.row, s.counter), (8, 0.0));
            // The idle snap: row 9 + counter 0.
            find_frame_extra11(k, &mut s, &input(0.0, 0.0));
            assert_eq!((s.row, s.counter), (9, 0.0));
        }
    }

    /// 555-557 the DD2 bombers: the ai[1] > 0 && ai[0] > 0 attack
    /// ladder rows 10-16 (the ai[1] == 41 reset) + the walk (air 1,
    /// idle 0, the |vx| >=64 reset + counter/8+2 strip). Expectations
    /// re-derived by mechanical replay.
    #[test]
    fn f27s11_bombers_walk_the_plus_two_strip_and_the_41_reset() {
        for k in [
            FindFrameExtra11Kind::DD2GoblinBomberT1,
            FindFrameExtra11Kind::DD2GoblinBomberT2,
            FindFrameExtra11Kind::DD2GoblinBomberT3,
        ] {
            // vx 4: the (int)(counter/8)+2 row, the >=64 reset tick
            // shows row 2.
            let rows = rows_over(k, input(4.0, 0.0), 16);
            assert_eq!(rows, vec![2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 2]);
            // The attack ladder: ai0 1 + ai1 1 — rows 10(x5)/11-15(x6
            // each)/16 (the row-16 counter keeps growing).
            let mut i = input(0.0, 0.0);
            i.ai0 = 1.0;
            i.ai1 = 1.0;
            let rows = rows_over(k, i, 40);
            assert_eq!(
                rows,
                vec![
                    10, 10, 10, 10, 10, 11, 11, 11, 11, 11, 11, 12, 12, 12, 12, 12, 12, 13,
                    13, 13, 13, 13, 13, 14, 14, 14, 14, 14, 14, 15, 15, 15, 15, 15, 15, 16,
                    16, 16, 16, 16,
                ]
            );
            // The ai[1] == 41 reset: row 10, counter 0 THEN ++ → 1.
            let mut s = FrameState { row: 14, counter: 3.0, ..Default::default() };
            let mut i41 = i;
            i41.ai1 = 41.0;
            find_frame_extra11(k, &mut s, &i41);
            assert_eq!((s.row, s.counter), (10, 1.0));
            // The attack gate needs BOTH ai slots > 0 — ai1 alone
            // falls to the walk.
            let mut s = FrameState { row: 12, counter: 3.0, ..Default::default() };
            let mut i_only1 = input(0.0, 0.0);
            i_only1.ai1 = 1.0;
            find_frame_extra11(k, &mut s, &i_only1);
            assert_eq!((s.row, s.counter), (0, 0.0), "the idle snap, not the ladder");
            // The air pin: row 1 + counter 0.
            let mut s = FrameState { row: 5, counter: 20.0, ..Default::default() };
            find_frame_extra11(k, &mut s, &input(4.0, -3.0));
            assert_eq!((s.row, s.counter), (1, 0.0));
            // The idle snap: row 0 + counter 0.
            find_frame_extra11(k, &mut s, &input(0.0, 0.0));
            assert_eq!((s.row, s.counter), (0, 0.0));
        }
    }

    /// 558-560 the DD2 wyverns: the vx-sign sprite + the ToRotation aim
    /// (+PI when vx < 0, the vx*0.1 non-dive override) + the dive
    /// row-4 pin / the >=6 full-4 step. Expectations re-derived by
    /// mechanical replay (the rotation is the double `Math.Atan2` cast to
    /// f32 — the XNA `Vector2.ToRotation` rounding).
    #[test]
    fn f27s11_wyvern_aims_and_steps_the_full_four_rows() {
        for k in [
            FindFrameExtra11Kind::DD2WyvernT1,
            FindFrameExtra11Kind::DD2WyvernT2,
            FindFrameExtra11Kind::DD2WyvernT3,
        ] {
        // The >=6 step over rows 0-3 (row 4 is the dive pin only).
        let rows = rows_over(k, input(1.0, 0.0), 20);
        assert_eq!(
            rows,
            vec![0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 2, 3, 3, 3]
        );
        // The wrap: row 3 + counter 5 → the step lands 4, the >=4 wrap
        // snaps 0.
        let mut s = FrameState { row: 3, counter: 5.0, ..Default::default() };
        find_frame_extra11(k, &mut s, &input(1.0, 0.0));
        assert_eq!((s.row, s.counter), (0, 0.0));
        // The dive pin: ai0 == 2 → row 4, the counter UNTOUCHED, the
        // sprite -1 (vx < 0), the rotation the aim + PI.
        let mut s = FrameState { row: 1, counter: 3.0, ..Default::default() };
        let mut i = input(-2.0, -2.0);
        i.ai0 = 2.0;
        find_frame_extra11(k, &mut s, &i);
        assert_eq!((s.row, s.counter, s.sprite_dir), (4, 3.0, -1));
        let expect = (-2.0f64).atan2(-2.0) as f32 + std::f32::consts::PI;
        assert_eq!(s.rotation, expect);
        // The non-dive override: rotation = vx*0.1 (the f32 product).
        let mut s = FrameState::default();
        let mut i = input(3.0, 9.0);
        i.ai0 = 0.0;
        find_frame_extra11(k, &mut s, &i);
        assert_eq!(s.rotation, 3.0 * 0.1);
        assert_eq!(s.sprite_dir, 1);
        // vx == 0: neither sprite if fires (the sprite holds), the
        // rotation still writes (the override vx*0.1 = 0).
        let mut s = FrameState { sprite_dir: -1, rotation: 0.7, ..Default::default() };
        find_frame_extra11(k, &mut s, &input(0.0, 5.0));
        assert_eq!(s.sprite_dir, -1);
        assert_eq!(s.rotation, 0.0);
        }
    }

    /// 561-563 the DD2 javelineers: the goblin shape with the
    /// ai[1] > 0 && ai[0] > 0 attack gate (rows 10-13, the ai[1] == 89
    /// reset) + the walk (air 8, idle 9, the |vx| >=64 reset +
    /// counter/8 row). Expectations re-derived by mechanical replay.
    #[test]
    fn f27s11_javelineers_walk_the_goblin_shape_with_the_89_reset() {
        for k in [
            FindFrameExtra11Kind::DD2JavelinT1,
            FindFrameExtra11Kind::DD2JavelinT2,
            FindFrameExtra11Kind::DD2JavelinT3,
        ] {
            // vx 4: the (int)(counter/8) row, the >=64 reset tick row 0.
            let rows = rows_over(k, input(4.0, 0.0), 16);
            assert_eq!(rows, vec![0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 0]);
            // The attack ladder: ai0 1 + ai1 1 — rows 10(x5)/11/12(x6
            // each)/13.
            let mut i = input(0.0, 0.0);
            i.ai0 = 1.0;
            i.ai1 = 1.0;
            let rows = rows_over(k, i, 20);
            assert_eq!(
                rows,
                vec![10, 10, 10, 10, 10, 11, 11, 11, 11, 11, 11, 12, 12, 12, 12, 12, 12, 13, 13, 13]
            );
            // The ai[1] == 89 reset: row 10, counter 0 THEN ++ → 1.
            let mut s = FrameState { row: 12, counter: 3.0, ..Default::default() };
            let mut i89 = i;
            i89.ai1 = 89.0;
            find_frame_extra11(k, &mut s, &i89);
            assert_eq!((s.row, s.counter), (10, 1.0));
            // The attack gate needs BOTH ai slots > 0 — ai0 alone
            // falls to the walk (the goblin's ai0-only gate differs).
            let mut s = FrameState { row: 12, counter: 3.0, ..Default::default() };
            let mut i_only0 = input(0.0, 0.0);
            i_only0.ai0 = 1.0;
            find_frame_extra11(k, &mut s, &i_only0);
            assert_eq!((s.row, s.counter), (9, 0.0), "the idle snap, not the ladder");
            // The air pin: row 8 + counter 0.
            let mut s = FrameState { row: 3, counter: 20.0, ..Default::default() };
            find_frame_extra11(k, &mut s, &input(4.0, -3.0));
            assert_eq!((s.row, s.counter), (8, 0.0));
            // The idle snap: row 9 + counter 0.
            find_frame_extra11(k, &mut s, &input(0.0, 0.0));
            assert_eq!((s.row, s.counter), (9, 0.0));
        }
    }

    /// The 15-kind strip sweep: a 5x3x3 vx/vy/direction input grid
    /// (plus the ai0/ai1/ai2 variants), 40 ticks each — every row
    /// stays inside its sheet (the extra-10 precedent).
    #[test]
    fn f27s11_fifteen_kind_strip_sweep_stays_inside_the_sheets() {
        let kinds = [
            FindFrameExtra11Kind::ArmedZombieTwiggy,
            FindFrameExtra11Kind::ArmedZombieCenx,
            FindFrameExtra11Kind::DD2Bartender,
            FindFrameExtra11Kind::DD2GoblinT1,
            FindFrameExtra11Kind::DD2GoblinT2,
            FindFrameExtra11Kind::DD2GoblinT3,
            FindFrameExtra11Kind::DD2GoblinBomberT1,
            FindFrameExtra11Kind::DD2GoblinBomberT2,
            FindFrameExtra11Kind::DD2GoblinBomberT3,
            FindFrameExtra11Kind::DD2WyvernT1,
            FindFrameExtra11Kind::DD2WyvernT2,
            FindFrameExtra11Kind::DD2WyvernT3,
            FindFrameExtra11Kind::DD2JavelinT1,
            FindFrameExtra11Kind::DD2JavelinT2,
            FindFrameExtra11Kind::DD2JavelinT3,
        ];
        for k in kinds {
            let count = k.frame_count();
            for vx in [-4.0f32, -1.0, 0.0, 1.0, 4.0] {
                for vy in [-3.0f32, 0.0, 3.0] {
                    for direction in [-1i32, 0, 1] {
                        for ai0 in [0.0f32, 1.0, 2.0] {
                            for ai1 in [0.0f32, 1.0, 29.0, 41.0, 89.0] {
                                for ai2 in [0.0f32, 3.0, 7.0, 12.0, 20.0] {
                                    let i = FrameInput {
                                        vx,
                                        vy,
                                        direction,
                                        ai0,
                                        ai1,
                                        ai2,
                                    };
                                    let mut s = FrameState::default();
                                    for tick in 0..40 {
                                        find_frame_extra11(k, &mut s, &i);
                                        assert!(
                                            s.row < count,
                                            "type {} tick {tick} row {} >= {count} (vx {vx}, vy {vy}, dir {direction})",
                                            k.vanilla_type(),
                                            s.row
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    /// Audit c12001-c12005 — `FrameState.counter` is the C# `double`
    /// (`NPC.cs:6499`): the f32 `|vx|` addend widens before adding, so
    /// the `(int)(counter / 8.0)` / `< 8/16/24/32` bands and the
    /// bartender's `> 6.0` stride match the C# double sum (an f32
    /// accumulator stalls one tick short at these speeds).
    #[test]
    fn f27s11_walk_counter_is_double_like_the_csharp() {
        // 40 x 0.4f: C# 16.000000238 -> goblin/javelineer row 2, armed
        // zombie row 2 (f32 15.999993 would give row 1).
        assert_eq!(rows_over(FindFrameExtra11Kind::DD2GoblinT1, input(0.4, 0.0), 40)[39], 2);
        assert_eq!(rows_over(FindFrameExtra11Kind::DD2JavelinT1, input(0.4, 0.0), 40)[39], 2);
        assert_eq!(rows_over(FindFrameExtra11Kind::ArmedZombieTwiggy, input(0.4, 0.0), 40)[39], 2);
        // 40 x 0.2f: C# 8.000000119 -> row 1 (f32 7.9999967 -> row 0).
        assert_eq!(rows_over(FindFrameExtra11Kind::DD2GoblinBomberT1, input(0.2, 0.0), 40)[39], 3);
        assert_eq!(rows_over(FindFrameExtra11Kind::DD2JavelinT1, input(0.2, 0.0), 40)[39], 1);
        // Bartender `|vx| * 2f + 1`: 5 x 0.1f -> 6.0000000149 > 6.0 steps
        // to row 3 on tick 5 (f32 sits on 6.0 and steps on tick 6).
        assert_eq!(rows_over(FindFrameExtra11Kind::DD2Bartender, input(0.1, 0.0), 5)[4], 3);
    }

    /// The seam maps exactly the slice's vanilla types (the full
    /// 15-id set from batch 1 — the e10 stable-seam precedent; the
    /// batch-2/3 arms land behind the catch-all, the seam is stable).
    #[test]
    fn f27s11_seam_covers_exactly_the_slice() {
        for t in 0..697i16 {
            let k = find_frame_kind_extra11(t);
            let claimed = [
                435, 436, 550, 552, 553, 554, 555, 556, 557, 558, 559, 560, 561, 562, 563,
            ];
            assert_eq!(k.is_some(), claimed.contains(&t), "type {t}");
            if let Some(k) = k {
                assert_eq!(k.vanilla_type(), t);
            }
        }
    }
}
