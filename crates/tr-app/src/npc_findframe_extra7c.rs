//! W4-f26 slice 7c — FindFrame extra wave 7c: the NEXT 15 TRULY
//! unclaimed missing case ids of `NPC.FindFrame` (`NPC.cs:67548-78323`),
//! counted off the ascending census after the d44-d49/e13/e14/f26/f27
//! claims AND the landed d38/d40 roster arms — re-probed at THIS slice's
//! census time against the LATEST pushed tips (the 7b header read the
//! d40 tip at batch 8; batches 9-12 have since landed).
//!
//! The re-census (mechanical, the 7b method): 602 C# top-level `case`
//! ids (`NPC.cs:67578`'s two-tab labels) − 248 port-covered (the
//! `npc.rs::find_frame` arms mapped through the `npc/data.rs:2992`
//! cs_id hand rows + the bestiary net ids + the wave-A/B module
//! rosters + the five folded segment families 135/246/249/371/373
//! whose arms ride the folded net ids) − 75 d44-d49 claims = 279 (the
//! e13 base); − the 75 deduped e13/e14/f26×3/f27-wave-4 claim ids =
//! 204; − f27 slice-7's pushed claim (316-318/322-324/333-337 +
//! 437/438/440/442, tip `ef07e06b`) = 189; − the d38 LANDED arms (the
//! in-band remainder 297..304 ALL wired on the pushed d38 tip
//! `8176c078`) = 181; − the d40 LANDED arms 443..454/460..470/472
//! (batches 3-8) = 157 (the 7b census); − THIS slice-7b's own pushed
//! claim 473-477/479-488 (15 ids, tip `b9b49f66`) = **142 unclaimed**.
//!
//! The re-probe exclusions (all inside the already-subtracted sets —
//! no double-count):
//! * d40 tip `8fe1d6d3` batches 9-12 landed INLINE `npc.rs::find_frame`
//!   arms for 473..488 — but only 480 Medusa / 481 GreekSkeleton /
//!   482 GraniteGolem are FAITHFUL machines; the other twelve are
//!   row-0 stubs (the aiStyle machines UNWIRED, the style73
//!   precedent). The arm-by-arm keep-one verdict is published in
//!   docs/ANALYSIS.md "W4-f26 FindFrame extra wave 7c": for 480/481/482
//!   the d40 INLINE arms and this branch's extra7b module arms are
//!   BOTH faithful and behaviour-identical (row-index vs pixel-row
//!   convention only) — keep the INLINE arms at merge (already in
//!   `NpcKind` + wired through `npc_rows`), drop the three extra7b
//!   module arms to parity references; for the twelve stub kinds the
//!   extra7b module is the ONLY faithful machine — keep the module
//!   arms, the stubs are superseded (the f27 extra-8 d40-merger-notes
//!   precedent for 443-448).
//! * f27 tip `72448094` slice-8 CLAIMS 443-454/460/461/462 — already
//!   inside the d40-landed subtraction (its faithful arms supersede
//!   the d40 stubs there; the claim set dedupes).
//! * d41/d42 have NO pushed refs (`git ls-remote origin` — only local
//!   branches at the wave-3 land base `a725acb0`, zero FindFrame
//!   arms); d43's pushed tip IS `a725acb0` (no work yet). No 494+
//!   kind has a landed arm on ANY pushed tip.
//!
//! THIS wave owns the FIRST 15 of the remaining ascending list from
//! 494 up — **494/495/496/497/498/499/500/501/502/503/504/505/506/
//! 508/509** — the Crawdad pair, the Giant Shelly pair, the nine
//! Salamanders, the Giant Walking Antlion and the Giant Flying
//! Antlion (`ID/NPCID.cs:12055-12089`). 491 PirateShip / 493
//! LunarTowerStardust / 507 LunarTowerNebula have NO case labels in
//! the switch — never in the census. Landed 5 kinds per commit.
//!
//! Shape: the 15 kinds are in `NpcKind` and wired —
//! `npc.rs::find_frame_unwired_waves` dispatches each one to
//! `Npc::find_frame_wave_extra7c` (the four-field bridge). The frame
//! machines stay pure functions over a small [`FrameState`]/[`FrameInput`]
//! pair; the bridge copies the state fields out, runs one tick and copies
//! them back. [`find_frame_kind_extra7c`] is the vanilla-id seam with no
//! production caller (test-only). No arm draws `Main.rand` (mechanical
//! grep over all five cited body ranges = ZERO), so the wiring cannot
//! move a stream.
//!
//! Row convention: the port tracks frame ROW indices, not pixels —
//! the C#'s `num` (the sheet height / `Main.npcFrameCount[type]`,
//! `NPC.cs:67558`) cancels out of every comparison, exactly as in
//! `npc.rs::find_frame`'s existing arms. The per-kind row counts are
//! `Main.npcFrameCount` (`Main.cs:2047`'s 697-entry initializer,
//! `:2098-2099`'s rows), counted entry-by-entry in
//! [`FindFrameExtra7cKind::frame_count`] and cross-checked against the
//! port's own `render/entities.rs::NPC_FRAME_COUNT` table.
//!
//! No world reads this wave: none of the five machines touches
//! `Framing`/`Main.tile` — the `FrameInput` needs only vx/vy/
//! direction/ai (the 7b slope/frame_x36 seams are NOT carried).

// The 15 kinds are in `NpcKind` and wired via
// `npc.rs::find_frame_unwired_waves` -> `find_frame_wave_extra7c`;
// `find_frame_kind_extra7c` has only test callers, so keep the allow.
#![allow(dead_code)]

/// The extra-wave-7c kinds, keyed by their VANILLA `NPC.type`
/// (`ID/NPCID.cs`'s `public const short` rows).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FindFrameExtra7cKind {
    /// `NPCID.Crawdad` = 494 (`NPCID.cs:12055`) — the 494/495 group
    /// (`NPC.cs:70572`).
    Crawdad,
    /// `NPCID.Crawdad2` = 495 (`NPCID.cs:12057`) — the same group
    /// (`NPC.cs:70573`).
    Crawdad2,
    /// `NPCID.GiantShelly` = 496 (`NPCID.cs:12059`) — the 496/497
    /// group (`NPC.cs:70909`).
    GiantShelly,
    /// `NPCID.GiantShelly2` = 497 (`NPCID.cs:12061`) — the same group
    /// (`NPC.cs:70910`).
    GiantShelly2,
    /// `NPCID.Salamander` = 498 (`NPCID.cs:12063`) — the 498..506
    /// nine-kind group (`NPC.cs:70764`).
    Salamander,
    /// `NPCID.Salamander2` = 499 (`NPCID.cs:12065`) — the same group
    /// (`NPC.cs:70765`).
    Salamander2,
    /// `NPCID.Salamander3` = 500 (`NPCID.cs:12067`) — the same group
    /// (`NPC.cs:70766`).
    Salamander3,
    /// `NPCID.Salamander4` = 501 (`NPCID.cs:12069`) — the same group
    /// (`NPC.cs:70767`).
    Salamander4,
    /// `NPCID.Salamander5` = 502 (`NPCID.cs:12071`) — the same group
    /// (`NPC.cs:70768`).
    Salamander5,
    /// `NPCID.Salamander6` = 503 (`NPCID.cs:12073`) — the same group
    /// (`NPC.cs:70769`).
    Salamander6,
    /// `NPCID.Salamander7` = 504 (`NPCID.cs:12075`) — the same group
    /// (`NPC.cs:70770`).
    Salamander7,
    /// `NPCID.Salamander8` = 505 (`NPCID.cs:12077`) — the same group
    /// (`NPC.cs:70771`).
    Salamander8,
    /// `NPCID.Salamander9` = 506 (`NPCID.cs:12079`) — the same group
    /// (`NPC.cs:70772`).
    Salamander9,
    /// `NPCID.GiantWalkingAntlion` = 508 (`NPCID.cs:12087`) — the
    /// 508/532/580/582 group (`NPC.cs:70982`); only 508 is this
    /// wave's (532/580/582 ride later slices).
    GiantWalkingAntlion,
    /// `NPCID.GiantFlyingAntlion` = 509 (`NPCID.cs:12089`) — the
    /// 509/581 group (`NPC.cs:71019`); only 509 is this wave's (581
    /// rides a later slice).
    GiantFlyingAntlion,
}

impl FindFrameExtra7cKind {
    /// The vanilla `NPC.type` id.
    pub fn vanilla_type(self) -> i16 {
        match self {
            Self::Crawdad => 494,
            Self::Crawdad2 => 495,
            Self::GiantShelly => 496,
            Self::GiantShelly2 => 497,
            Self::Salamander => 498,
            Self::Salamander2 => 499,
            Self::Salamander3 => 500,
            Self::Salamander4 => 501,
            Self::Salamander5 => 502,
            Self::Salamander6 => 503,
            Self::Salamander7 => 504,
            Self::Salamander8 => 505,
            Self::Salamander9 => 506,
            Self::GiantWalkingAntlion => 508,
            Self::GiantFlyingAntlion => 509,
        }
    }

    /// `Main.npcFrameCount[type]` (`Main.cs:2047`'s initializer,
    /// counted entry-by-entry): 494/495 = 8 (`:2098`'s 490-499 row,
    /// entries 5/6), 496/497 = 12 (`:2098`, entries 7/8), 498/499 =
    /// 11 (`:2098`, entries 9/10), 500..506 = 11 (`:2099`'s 500-509
    /// row, entries 1-7), 508 = 6 (`:2099`, entry 9), 509 = 9
    /// (`:2099`, entry 10).
    pub fn frame_count(self) -> u32 {
        match self {
            Self::Crawdad | Self::Crawdad2 => 8,
            Self::GiantShelly | Self::GiantShelly2 => 12,
            Self::Salamander
            | Self::Salamander2
            | Self::Salamander3
            | Self::Salamander4
            | Self::Salamander5
            | Self::Salamander6
            | Self::Salamander7
            | Self::Salamander8
            | Self::Salamander9 => 11,
            Self::GiantWalkingAntlion => 6,
            Self::GiantFlyingAntlion => 9,
        }
    }
}

/// The vanilla-id wiring seam: `Some(kind)` for exactly this wave's
/// ids (the `find_frame_kind_extra7b` precedent). The wiring round
/// hooks it at the `npc.rs::find_frame` head by `cs_id`.
pub fn find_frame_kind_extra7c(vanilla_type: i16) -> Option<FindFrameExtra7cKind> {
    Some(match vanilla_type {
        494 => FindFrameExtra7cKind::Crawdad,
        495 => FindFrameExtra7cKind::Crawdad2,
        496 => FindFrameExtra7cKind::GiantShelly,
        497 => FindFrameExtra7cKind::GiantShelly2,
        498 => FindFrameExtra7cKind::Salamander,
        499 => FindFrameExtra7cKind::Salamander2,
        500 => FindFrameExtra7cKind::Salamander3,
        501 => FindFrameExtra7cKind::Salamander4,
        502 => FindFrameExtra7cKind::Salamander5,
        503 => FindFrameExtra7cKind::Salamander6,
        504 => FindFrameExtra7cKind::Salamander7,
        505 => FindFrameExtra7cKind::Salamander8,
        506 => FindFrameExtra7cKind::Salamander9,
        508 => FindFrameExtra7cKind::GiantWalkingAntlion,
        509 => FindFrameExtra7cKind::GiantFlyingAntlion,
        _ => return None,
    })
}

/// The `NPC` fields `FindFrame` reads/writes for these arms:
/// `frame.Y / num` (the row), `frameCounter`, `spriteDirection` and
/// `rotation` (the shelly state-0 zero snap). The wiring step copies
/// them to/from `Npc`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameState {
    /// `frame.Y / num` — the sheet row.
    pub row: u32,
    /// `NPC.frameCounter` (C# `double`, `NPC.cs:6499`).
    pub counter: f64,
    /// `NPC.spriteDirection` (±1).
    pub sprite_dir: i32,
    /// `NPC.rotation` — the shelly state-0 arm zeroes it every tick.
    pub rotation: f32,
}

/// The per-tick inputs the arms read: `velocity`, `direction` and the
/// `ai` slots (the crawdad `ai[2]` attack gate, the shelly `ai[0]`
/// state / `ai[1]` shell bands, the salamander `ai[2]` attack gate /
/// `ai[1]` pose bands). No world reads this wave.
#[derive(Clone, Copy, Debug)]
pub struct FrameInput {
    pub vx: f32,
    pub vy: f32,
    /// `Entity.direction` (±1; 0 leaves `spriteDirection` alone in
    /// the arms that gate on `direction == 1` / `== -1`; the shelly
    /// grounded copy is UNCONDITIONAL).
    pub direction: i32,
    pub ai: [f32; 4],
}

impl Default for FrameInput {
    fn default() -> Self {
        Self { vx: 0.0, vy: 0.0, direction: 1, ai: [0.0; 4] }
    }
}

/// `NPC.FindFrame` (`NPC.cs:67548`) for the extra-wave-7c kinds — one
/// tick.
pub fn find_frame_extra7c(kind: FindFrameExtra7cKind, s: &mut FrameState, i: &FrameInput) {
    match kind {
        // `case 494/495` (`NPC.cs:70572-70648`): the Crawdad pair.
        // The `ai[2] > 0` attack pose (`:70574-70588`) pins row 5/6/7
        // off the `ai[2]` <7/<14/<20 bands and BREAKS — the >= 20
        // edge writes NOTHING (the row/counter hold). The grounded
        // ±1 flip (`:70590-70600`); the air OR backpedal branch
        // (`:70601-70613` — `vy != 0` OR direction opposes vx) zeroes
        // the counter and pins row 2 rising (`vy < 0`) / row 3 else;
        // the idle (`:70614-70619`) zeroes the counter and pins row 0.
        // The walk (`:70620-70648`) accumulates |vx| — NO +1 — over
        // the <8/<16/<24/<32/<39 bands rows 0/1/2/3/4; the >= 39
        // else pins row 4 AGAIN and zeroes the counter (the 39-tick
        // cycle, NOT a wrap-to-0). No rotation write.
        FindFrameExtra7cKind::Crawdad | FindFrameExtra7cKind::Crawdad2 => {
            if i.ai[2] > 0.0 {
                // `:70574-70588` — the >= 20 edge holds everything.
                if i.ai[2] < 7.0 {
                    s.row = 5;
                } else if i.ai[2] < 14.0 {
                    s.row = 6;
                } else if i.ai[2] < 20.0 {
                    s.row = 7;
                }
                return;
            }
            if i.vy == 0.0 {
                // `:70590-70600`.
                if i.direction == 1 {
                    s.sprite_dir = 1;
                }
                if i.direction == -1 {
                    s.sprite_dir = -1;
                }
            }
            if i.vy != 0.0
                || (i.direction == -1 && i.vx > 0.0)
                || (i.direction == 1 && i.vx < 0.0)
            {
                // `:70601-70613`.
                s.counter = 0.0;
                s.row = if i.vy < 0.0 { 2 } else { 3 };
                return;
            }
            if i.vx == 0.0 {
                // `:70614-70619`.
                s.counter = 0.0;
                s.row = 0;
                return;
            }
            // `:70620-70648`.
            s.counter += f64::from(i.vx.abs());
            if s.counter < 8.0 {
                s.row = 0;
            } else if s.counter < 16.0 {
                s.row = 1;
            } else if s.counter < 24.0 {
                s.row = 2;
            } else if s.counter < 32.0 {
                s.row = 3;
            } else if s.counter < 39.0 {
                s.row = 4;
            } else {
                s.row = 4;
                s.counter = 0.0;
            }
        }
        // `case 496/497` (`NPC.cs:70909-70981`): the Giant Shelly
        // pair. State `ai[0] == 0` (`:70911-70943`) zeroes the
        // rotation EVERY tick, copies `direction` UNCONDITIONALLY
        // while grounded (0 included), zeroes the counter while
        // RISING (`vy < 0` — the fall keeps it), then accumulates
        // `|vx| * 1.1` over the <6/<12/<18/<24 bands rows 0/1/2/3;
        // the >= 24 else zeroes the counter WITHOUT a row write —
        // the reset tick HOLDS the row. State 1 (`:70944-70959`)
        // zeroes the counter and pins row 4/5/6 off the `ai[1]`
        // <10/<20 bands; state 5 (`:70960-70975`) zeroes the counter
        // and pins row 10/11/3 off the same bands (the >= 20 edge
        // falls back to row 3 — the walk's last row); every OTHER
        // state (`:70976-70980`) zeroes the counter and pins row 7.
        // The state arms never touch sprite/rotation (only state 0
        // writes them).
        FindFrameExtra7cKind::GiantShelly | FindFrameExtra7cKind::GiantShelly2 => {
            if i.ai[0] == 0.0 {
                // `:70911-70943`.
                s.rotation = 0.0;
                if i.vy == 0.0 {
                    s.sprite_dir = i.direction;
                } else if i.vy < 0.0 {
                    s.counter = 0.0;
                }
                s.counter += f64::from(i.vx.abs() * 1.1_f32);
                if s.counter < 6.0 {
                    s.row = 0;
                } else if s.counter < 12.0 {
                    s.row = 1;
                } else if s.counter < 18.0 {
                    s.row = 2;
                } else if s.counter < 24.0 {
                    s.row = 3;
                } else {
                    s.counter = 0.0;
                }
            } else if i.ai[0] == 1.0 {
                // `:70944-70959`.
                s.counter = 0.0;
                s.row = if i.ai[1] < 10.0 {
                    4
                } else if i.ai[1] < 20.0 {
                    5
                } else {
                    6
                };
            } else if i.ai[0] == 5.0 {
                // `:70960-70975`.
                s.counter = 0.0;
                s.row = if i.ai[1] < 10.0 {
                    10
                } else if i.ai[1] < 20.0 {
                    11
                } else {
                    3
                };
            } else {
                // `:70976-70980`.
                s.counter = 0.0;
                s.row = 7;
            }
        }
        // `case 498..506` (`NPC.cs:70764-70822`): the nine
        // Salamanders. The grounded ±1 flip (`:70775-70782`); the
        // `ai[2] > 0` attack pose (`:70783-70799`) copies `direction`
        // UNCONDITIONALLY and pins row 8/9/8 off the `ai[1]`
        // <12/<34 bands (the >= 34 edge returns to row 8) with the
        // counter ZEROED; the idle (`:70801-70804`) pins row 0
        // WITHOUT touching the counter; the walk (`:70806-70815`)
        // accumulates `|vx| * 1` — NO +1 — the > 4 counter steps a
        // row, wrapping at the STRICT row > 7 back to 0 (rows 8..10
        // are the attack/air poses); the air (`:70817-70821`) zeroes
        // the counter and pins row 10. No rotation write.
        FindFrameExtra7cKind::Salamander
        | FindFrameExtra7cKind::Salamander2
        | FindFrameExtra7cKind::Salamander3
        | FindFrameExtra7cKind::Salamander4
        | FindFrameExtra7cKind::Salamander5
        | FindFrameExtra7cKind::Salamander6
        | FindFrameExtra7cKind::Salamander7
        | FindFrameExtra7cKind::Salamander8
        | FindFrameExtra7cKind::Salamander9 => {
            if i.vy == 0.0 {
                // `:70775-70782`.
                if i.direction == 1 {
                    s.sprite_dir = 1;
                }
                if i.direction == -1 {
                    s.sprite_dir = -1;
                }
                if i.ai[2] > 0.0 {
                    // `:70783-70799`.
                    s.sprite_dir = i.direction;
                    s.row = if i.ai[1] < 12.0 {
                        8
                    } else if i.ai[1] < 34.0 {
                        9
                    } else {
                        8
                    };
                    s.counter = 0.0;
                } else if i.vx == 0.0 {
                    // `:70801-70804` — the counter is NOT touched.
                    s.row = 0;
                } else {
                    // `:70806-70815`.
                    s.counter += f64::from(i.vx.abs() * 1.0_f32);
                    if s.counter > 4.0 {
                        s.row += 1;
                        s.counter = 0.0;
                    }
                    if s.row > 7 {
                        s.row = 0;
                    }
                }
            } else {
                // `:70817-70821`.
                s.counter = 0.0;
                s.row = 10;
            }
        }
        // `case 508/532/580/582` (`NPC.cs:70982-71018`): the Giant
        // Walking Antlion (only 508 is this wave's). The air
        // (`:70986-70990`) pins row 1 WITHOUT touching the counter;
        // the idle (`:70991-70995`) pins row 0, counter untouched
        // too; the sprite copies are SIGN-GATED (`:70996-71003` —
        // direction AND vx must agree, the mismatch keeps the old
        // sprite); the walk lifts any row < 2 to 2 (`:71004-71007`),
        // accumulates `1 + |vx| / 2` (`:71008`), the > 6 counter
        // steps a row, wrapping at row >= the 6-row count back to 2
        // (`:71014-71017` — rows 2..5 are the walk strip). No
        // rotation write.
        FindFrameExtra7cKind::GiantWalkingAntlion => {
            if i.vy != 0.0 {
                // `:70986-70990` — the counter is NOT touched.
                s.row = 1;
                return;
            }
            if i.vx == 0.0 {
                // `:70991-70995` — the counter is NOT touched.
                s.row = 0;
                return;
            }
            // `:70996-71003`.
            if i.direction < 0 && i.vx < 0.0 {
                s.sprite_dir = -1;
            }
            if i.direction > 0 && i.vx > 0.0 {
                s.sprite_dir = 1;
            }
            // `:71004-71017`.
            if s.row < 2 {
                s.row = 2;
            }
            s.counter += f64::from(1.0_f32 + i.vx.abs() / 2.0);
            if s.counter > 6.0 {
                s.row += 1;
                s.counter = 0.0;
            }
            if s.row >= kind.frame_count() {
                s.row = 2;
            }
        }
        // `case 509/581` (`NPC.cs:71019-71034`): the Giant Flying
        // Antlion (only 509 is this wave's). The sprite copy is
        // SIGN-GATED (`:71021-71024` — vx and direction must share a
        // sign); the counter ticks EVERY tick (`++frameCounter`,
        // `:71025`) with the >= 3 step over the FULL 9-row sheet,
        // wrapping at row >= the count back to 0 (`:71028-71032`).
        // No velocity gate — the flyer flaps in place. No rotation
        // write.
        FindFrameExtra7cKind::GiantFlyingAntlion => {
            // `:71021-71024`.
            if (i.vx > 0.0 && i.direction > 0) || (i.vx < 0.0 && i.direction < 0) {
                s.sprite_dir = i.direction;
            }
            // `:71025-71033`.
            s.counter += 1.0;
            if s.counter >= 3.0 {
                s.counter = 0.0;
                s.row += 1;
                if s.row >= kind.frame_count() {
                    s.row = 0;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(vx: f32, vy: f32) -> FrameInput {
        FrameInput { vx, vy, ..Default::default() }
    }

    fn rows_over(kind: FindFrameExtra7cKind, i: FrameInput, ticks: usize) -> Vec<u32> {
        let mut s = FrameState::default();
        let mut out = Vec::new();
        for _ in 0..ticks {
            find_frame_extra7c(kind, &mut s, &i);
            out.push(s.row);
        }
        out
    }

    /// The frame-count table agrees with the port's verbatim
    /// `NPC_FRAME_COUNT` (`Main.cs:2047` initializer cross-check).
    #[test]
    fn f26s7c_frame_counts_match_the_port_table() {
        let table = crate::render::entities::NPC_FRAME_COUNT;
        for k in [
            FindFrameExtra7cKind::Crawdad,
            FindFrameExtra7cKind::Crawdad2,
            FindFrameExtra7cKind::GiantShelly,
            FindFrameExtra7cKind::GiantShelly2,
            FindFrameExtra7cKind::Salamander,
            FindFrameExtra7cKind::Salamander2,
            FindFrameExtra7cKind::Salamander3,
            FindFrameExtra7cKind::Salamander4,
            FindFrameExtra7cKind::Salamander5,
            FindFrameExtra7cKind::Salamander6,
            FindFrameExtra7cKind::Salamander7,
            FindFrameExtra7cKind::Salamander8,
            FindFrameExtra7cKind::Salamander9,
            FindFrameExtra7cKind::GiantWalkingAntlion,
            FindFrameExtra7cKind::GiantFlyingAntlion,
        ] {
            assert_eq!(
                k.frame_count(),
                table[k.vanilla_type() as usize],
                "{k:?} ({})",
                k.vanilla_type()
            );
        }
    }

    /// The crawdad walk is the |vx| NO-+1 accumulator over the
    /// <8/<16/<24/<32/<39 bands; the >= 39 else pins row 4 AGAIN and
    /// zeroes the counter — the cycle restarts at row 0 on the NEXT
    /// tick (replay: vx=3 → [0,0,1,1,1,2,2,3,3,3,4,4,4,0,0,1]).
    #[test]
    fn f26s7c_the_crawdad_walk_bands_and_39_reset() {
        for k in [FindFrameExtra7cKind::Crawdad, FindFrameExtra7cKind::Crawdad2] {
            assert_eq!(
                rows_over(k, input(3.0, 0.0), 16),
                vec![0, 0, 1, 1, 1, 2, 2, 3, 3, 3, 4, 4, 4, 0, 0, 1]
            );
            // The idle zeroes the counter + pins row 0; the grounded
            // flip rides direction -1.
            let mut s = FrameState { row: 4, counter: 2.5, sprite_dir: 1, rotation: 0.0 };
            let i = FrameInput { direction: -1, ..input(0.0, 0.0) };
            find_frame_extra7c(k, &mut s, &i);
            assert_eq!((s.row, s.counter, s.sprite_dir), (0, 0.0, -1));
        }
    }

    /// The crawdad attack ladder pins rows 5/6/7 off the ai[2]
    /// <7/<14/<20 bands; the >= 20 edge writes NOTHING (the row and
    /// counter HOLD — the break-before-write quirk); the air/backpedal
    /// branch zeroes the counter and pins row 2 rising / row 3 else.
    #[test]
    fn f26s7c_the_crawdad_attack_ladder_and_backpedal() {
        let k = FindFrameExtra7cKind::Crawdad;
        for (ai2, row) in [(5.0f32, 5u32), (10.0, 6), (17.0, 7)] {
            let mut s = FrameState::default();
            let i = FrameInput { ai: [0.0, 0.0, ai2, 0.0], ..input(3.0, 0.0) };
            find_frame_extra7c(k, &mut s, &i);
            assert_eq!(s.row, row);
            assert_eq!(s.counter, 0.0);
        }
        // The >= 20 hold: row 4 + counter 2.5 + sprite -1 all survive.
        let mut s = FrameState { row: 4, counter: 2.5, sprite_dir: -1, rotation: 0.0 };
        let i = FrameInput { ai: [0.0, 0.0, 25.0, 0.0], ..input(3.0, 0.0) };
        find_frame_extra7c(k, &mut s, &i);
        assert_eq!((s.row, s.counter, s.sprite_dir), (4, 2.5, -1));
        // The backpedal: direction 1 + vx < 0 pins row 3 grounded.
        let mut s = FrameState { row: 4, counter: 2.5, sprite_dir: 1, rotation: 0.0 };
        find_frame_extra7c(k, &mut s, &input(-3.0, 0.0));
        assert_eq!((s.row, s.counter, s.sprite_dir), (3, 0.0, 1));
        // The air: rising row 2, falling row 3, sprite untouched.
        let mut s = FrameState { row: 4, counter: 2.5, sprite_dir: 1, rotation: 0.0 };
        find_frame_extra7c(k, &mut s, &input(3.0, -2.0));
        assert_eq!((s.row, s.counter, s.sprite_dir), (2, 0.0, 1));
        let mut s = FrameState { row: 4, counter: 2.5, sprite_dir: 1, rotation: 0.0 };
        let i = FrameInput { direction: -1, ..input(3.0, 2.0) };
        find_frame_extra7c(k, &mut s, &i);
        assert_eq!((s.row, s.counter, s.sprite_dir), (3, 0.0, 1));
    }

    /// The shelly state-0 walk is the |vx|*1.1 accumulator over the
    /// <6/<12/<18/<24 bands; the >= 24 reset tick HOLDS the row
    /// (replay: vx=2 → [0,0,1,1,1,2,2,2,3,3,3,0,0,1]); the rotation
    /// zeroes every tick and the grounded sprite copy is
    /// UNCONDITIONAL (0 included).
    #[test]
    fn f26s7c_the_shelly_walk_and_reset_hold() {
        for k in [FindFrameExtra7cKind::GiantShelly, FindFrameExtra7cKind::GiantShelly2] {
            assert_eq!(
                rows_over(k, input(2.0, 0.0), 14),
                vec![0, 0, 1, 1, 1, 2, 2, 2, 3, 3, 3, 0, 0, 1]
            );
            let mut s = FrameState { row: 3, counter: 20.0, sprite_dir: 1, rotation: 0.3 };
            let i = FrameInput { direction: 0, ..input(2.0, 0.0) };
            find_frame_extra7c(k, &mut s, &i);
            // `NPC.cs:70922`: `frameCounter += |vx| * 1.1f` -- the f32
            // product widened into the C# `double` accumulator, NOT 22.0.
            assert_eq!(
                (s.row, s.counter, s.sprite_dir, s.rotation),
                (3, 20.0 + f64::from(2.0_f32 * 1.1_f32), 0, 0.0)
            );
        }
    }

    /// The shelly rise zeroes the counter BEFORE the accumulate (the
    /// fall keeps it); states 1/5 pin the shell ladders (the state-5
    /// >= 20 edge falls back to row 3); every other state pins row 7.
    #[test]
    fn f26s7c_the_shelly_rise_and_shell_states() {
        let k = FindFrameExtra7cKind::GiantShelly;
        // Rising: counter 20 → 0 → 2.2f, row 0, sprite HELD (air).
        let mut s = FrameState { row: 3, counter: 20.0, sprite_dir: 1, rotation: 0.3 };
        let i = FrameInput { direction: -1, ..input(2.0, -2.0) };
        find_frame_extra7c(k, &mut s, &i);
        assert_eq!((s.row, s.counter, s.sprite_dir), (0, f64::from(2.0_f32 * 1.1_f32), 1));
        // Falling: counter 20 + 2.2f = 22.2 < 24 → row 3, sprite HELD.
        let mut s = FrameState { row: 3, counter: 20.0, sprite_dir: 1, rotation: 0.3 };
        let i = FrameInput { direction: -1, ..input(2.0, 2.0) };
        find_frame_extra7c(k, &mut s, &i);
        assert_eq!((s.row, s.counter, s.sprite_dir), (3, 20.0 + f64::from(2.0_f32 * 1.1_f32), 1));
        // State 1: ai[1] 5/15/25 → rows 4/5/6, counter zeroed.
        for (a1, row) in [(5.0f32, 4u32), (15.0, 5), (25.0, 6)] {
            let mut s = FrameState { row: 0, counter: 5.0, sprite_dir: 1, rotation: 0.3 };
            let i = FrameInput { ai: [1.0, a1, 0.0, 0.0], ..input(2.0, 0.0) };
            find_frame_extra7c(k, &mut s, &i);
            assert_eq!((s.row, s.counter, s.rotation), (row, 0.0, 0.3));
        }
        // State 5: ai[1] 5/15/25 → rows 10/11/3.
        for (a1, row) in [(5.0f32, 10u32), (15.0, 11), (25.0, 3)] {
            let mut s = FrameState { row: 0, counter: 5.0, sprite_dir: 1, rotation: 0.3 };
            let i = FrameInput { ai: [5.0, a1, 0.0, 0.0], ..input(2.0, 0.0) };
            find_frame_extra7c(k, &mut s, &i);
            assert_eq!((s.row, s.counter), (row, 0.0));
        }
        // Every other state: row 7, counter zeroed, rotation HELD.
        let mut s = FrameState { row: 0, counter: 5.0, sprite_dir: 1, rotation: 0.3 };
        let i = FrameInput { ai: [2.0, 0.0, 0.0, 0.0], ..input(2.0, 0.0) };
        find_frame_extra7c(k, &mut s, &i);
        assert_eq!((s.row, s.counter, s.rotation), (7, 0.0, 0.3));
    }

    /// The salamander walk is the |vx|*1 NO-+1 accumulator with the
    /// > 4 step and the STRICT > 7 wrap (replay: vx=2 →
    /// [0,0,1,1,1,2,2,2,3,3,3,4]); the attack ladder pins rows 8/9/8
    /// off the ai[1] <12/<34 bands with the UNCONDITIONAL direction
    /// copy; the idle pins row 0 WITHOUT touching the counter; the
    /// air pins row 10. ALL NINE salamanders ride the ONE group
    /// machine (the 498..506 case list).
    #[test]
    fn f26s7c_the_salamander_walk_ladder_and_idle_hold() {
        for k in [
            FindFrameExtra7cKind::Salamander,
            FindFrameExtra7cKind::Salamander2,
            FindFrameExtra7cKind::Salamander3,
            FindFrameExtra7cKind::Salamander4,
            FindFrameExtra7cKind::Salamander5,
            FindFrameExtra7cKind::Salamander6,
            FindFrameExtra7cKind::Salamander7,
            FindFrameExtra7cKind::Salamander8,
            FindFrameExtra7cKind::Salamander9,
        ] {
            assert_eq!(
                rows_over(k, input(2.0, 0.0), 12),
                vec![0, 0, 1, 1, 1, 2, 2, 2, 3, 3, 3, 4]
            );
            // The attack ladder: ai[1] 5/20/40 → rows 8/9/8, sprite -1.
            for (a1, row) in [(5.0f32, 8u32), (20.0, 9), (40.0, 8)] {
                let mut s = FrameState { row: 3, counter: 2.0, sprite_dir: 1, rotation: 0.0 };
                let i = FrameInput {
                    direction: -1,
                    ai: [0.0, a1, 5.0, 0.0],
                    ..input(2.0, 0.0)
                };
                find_frame_extra7c(k, &mut s, &i);
                assert_eq!((s.row, s.counter, s.sprite_dir), (row, 0.0, -1));
            }
            // The idle: row 0, counter 2.5 HELD.
            let mut s = FrameState { row: 3, counter: 2.5, sprite_dir: 1, rotation: 0.0 };
            find_frame_extra7c(k, &mut s, &input(0.0, 0.0));
            assert_eq!((s.row, s.counter), (0, 2.5));
            // The air: row 10, counter zeroed.
            let mut s = FrameState { row: 3, counter: 2.5, sprite_dir: 1, rotation: 0.0 };
            find_frame_extra7c(k, &mut s, &input(2.0, -2.0));
            assert_eq!((s.row, s.counter), (10, 0.0));
        }
    }

    /// The seam maps exactly this wave's 15 ids — the no-case
    /// 493/507, the port-covered 490, the later-slice group members
    /// 532/581 and the next-band 516 stay `None`.
    #[test]
    fn f26s7c_the_seam_maps_exactly_the_slice() {
        for (id, k) in [
            (494, FindFrameExtra7cKind::Crawdad),
            (495, FindFrameExtra7cKind::Crawdad2),
            (496, FindFrameExtra7cKind::GiantShelly),
            (497, FindFrameExtra7cKind::GiantShelly2),
            (498, FindFrameExtra7cKind::Salamander),
            (499, FindFrameExtra7cKind::Salamander2),
            (500, FindFrameExtra7cKind::Salamander3),
            (501, FindFrameExtra7cKind::Salamander4),
            (502, FindFrameExtra7cKind::Salamander5),
            (503, FindFrameExtra7cKind::Salamander6),
            (504, FindFrameExtra7cKind::Salamander7),
            (505, FindFrameExtra7cKind::Salamander8),
            (506, FindFrameExtra7cKind::Salamander9),
            (508, FindFrameExtra7cKind::GiantWalkingAntlion),
            (509, FindFrameExtra7cKind::GiantFlyingAntlion),
        ] {
            assert_eq!(find_frame_kind_extra7c(id), Some(k));
            assert_eq!(k.vanilla_type(), id);
        }
        for id in [490, 493, 507, 516, 532, 581] {
            assert_eq!(find_frame_kind_extra7c(id), None, "type {id}");
        }
    }

    /// The walking antlion: the air/idle pins leave the counter
    /// ALONE; the sprite copies are SIGN-GATED (the mismatch keeps
    /// the old sprite); the walk lifts to row 2 and accumulates
    /// 1 + |vx|/2 with the > 6 step over rows 2..5 (replay: vx=3 →
    /// [2,2,3,3,3,4,4,4,5,5,5,2]).
    #[test]
    fn f26s7c_the_walking_antlion_lift_and_sign_gates() {
        let k = FindFrameExtra7cKind::GiantWalkingAntlion;
        assert_eq!(
            rows_over(k, input(3.0, 0.0), 12),
            vec![2, 2, 3, 3, 3, 4, 4, 4, 5, 5, 5, 2]
        );
        // The air: row 1, counter 2.5 HELD.
        let mut s = FrameState { row: 4, counter: 2.5, sprite_dir: 1, rotation: 0.0 };
        find_frame_extra7c(k, &mut s, &input(3.0, 2.0));
        assert_eq!((s.row, s.counter), (1, 2.5));
        // The idle: row 0, counter 2.5 HELD.
        let mut s = FrameState { row: 4, counter: 2.5, sprite_dir: 1, rotation: 0.0 };
        find_frame_extra7c(k, &mut s, &input(0.0, 0.0));
        assert_eq!((s.row, s.counter), (0, 2.5));
        // The mismatch: direction 1 + vx -3 keeps sprite 1, lifts to
        // row 2, counter 0 + 2.5 = 2.5.
        let mut s = FrameState { row: 0, counter: 0.0, sprite_dir: 1, rotation: 0.0 };
        find_frame_extra7c(k, &mut s, &input(-3.0, 0.0));
        assert_eq!((s.row, s.counter, s.sprite_dir), (2, 2.5, 1));
    }

    /// The flying antlion: the >= 3 step over the FULL 9-row sheet
    /// with no velocity gate (replay: vx=3 dir 1 →
    /// [0,0,1,1,1,2,2,2,3,3,3,4]); the sprite copy is SIGN-GATED —
    /// the mismatch keeps the old sprite while the flap runs.
    #[test]
    fn f26s7c_the_flying_antlion_full_sheet_flap() {
        let k = FindFrameExtra7cKind::GiantFlyingAntlion;
        assert_eq!(
            rows_over(k, input(3.0, 0.0), 12),
            vec![0, 0, 1, 1, 1, 2, 2, 2, 3, 3, 3, 4]
        );
        // The full-sheet wrap: `++frameCounter >= 3` (`NPC.cs:71025-71032`)
        // steps on ticks 3/6/.../24, so row 8 holds ticks 24..26 and
        // tick 27 wraps to row 0.
        let rows = rows_over(k, input(0.0, 0.0), 28);
        assert_eq!(rows[25], 8);
        assert_eq!(rows[26], 0);
        // The mismatch: direction 1 + vx -3 keeps sprite -1.
        let mut s = FrameState { row: 0, counter: 0.0, sprite_dir: -1, rotation: 0.0 };
        find_frame_extra7c(k, &mut s, &input(-3.0, 0.0));
        assert_eq!((s.row, s.counter, s.sprite_dir), (0, 1.0, -1));
    }

    /// C# `NPC.frameCounter` is a `double` (`NPC.cs:6499`): the f32
    /// increments widen before adding, so every threshold crosses on
    /// the C# tick (audit 4 c12133-c12135).
    #[test]
    fn f26s7c_the_double_counter_thresholds_match_csharp() {
        // Salamander vx=0.8f: 5 * 0.8f = 4.00000006 > 4.0 → row 1 on tick 5.
        assert_eq!(
            rows_over(FindFrameExtra7cKind::Salamander, input(0.8, 0.0), 5),
            vec![0, 0, 0, 0, 1]
        );
        // Crawdad vx=0.2f: tick 40 = 8.00000012 ≥ 8.0 → row 1 on tick 40.
        let rows = rows_over(FindFrameExtra7cKind::Crawdad, input(0.2, 0.0), 40);
        assert_eq!((rows[38], rows[39]), (0, 1));
        // Giant Walking Antlion vx=0.4f: tick 5 = 6.0000002 > 6.0 → row 3.
        assert_eq!(
            rows_over(FindFrameExtra7cKind::GiantWalkingAntlion, input(0.4, 0.0), 5),
            vec![2, 2, 2, 2, 3]
        );
    }

    /// The 15-kind strip sweep: every kind ticks 72 input combos
    /// (ai[0] 0/1/5/2 × vx 0/1/3 × vy 0/-2/2 × ai[2] -1/2, ai[1] =
    /// 15, direction alternating) for 10 ticks each — every row
    /// stays inside its own sheet (the 7b 72-combo sweep precedent,
    /// the shelly state axis swapped for the mimic one; the full
    /// 1080-combo × 10-tick sweep replayed against the line-for-line
    /// C# transcriptions before writing).
    #[test]
    fn f26s7c_the_15_kind_strip_sweep_stays_in_sheet() {
        let kinds = [
            FindFrameExtra7cKind::Crawdad,
            FindFrameExtra7cKind::Crawdad2,
            FindFrameExtra7cKind::GiantShelly,
            FindFrameExtra7cKind::GiantShelly2,
            FindFrameExtra7cKind::Salamander,
            FindFrameExtra7cKind::Salamander2,
            FindFrameExtra7cKind::Salamander3,
            FindFrameExtra7cKind::Salamander4,
            FindFrameExtra7cKind::Salamander5,
            FindFrameExtra7cKind::Salamander6,
            FindFrameExtra7cKind::Salamander7,
            FindFrameExtra7cKind::Salamander8,
            FindFrameExtra7cKind::Salamander9,
            FindFrameExtra7cKind::GiantWalkingAntlion,
            FindFrameExtra7cKind::GiantFlyingAntlion,
        ];
        for k in kinds {
            let mut s = FrameState::default();
            let mut combo = 0;
            for ai0 in [0.0f32, 1.0, 5.0, 2.0] {
                for vx in [0.0f32, 1.0, 3.0] {
                    for vy in [0.0f32, -2.0, 2.0] {
                        for ai2 in [-1.0f32, 2.0] {
                            let i = FrameInput {
                                vx,
                                vy,
                                direction: if combo % 2 == 0 { 1 } else { -1 },
                                ai: [ai0, 15.0, ai2, 0.0],
                            };
                            for _ in 0..10 {
                                find_frame_extra7c(k, &mut s, &i);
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
    }
}
