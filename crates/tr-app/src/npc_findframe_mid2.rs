//! W4-d47 — FindFrame mid-band slice 2: the SECOND 12 missing case ids
//! of `NPC.FindFrame` (`NPC.cs:67548-78323`) in the 150-350 band, counted
//! off the wave census (`ff_missing` — every C# case id whose port has no
//! arm): slice 1 (`task/W4-d46-findframe-mid-1`) owns 150/151/152/156/157/
//! 158/159/160/162/163/164/165; THIS module owns **166/168/169/170/171/
//! 172/173/175/176/178/179/180** — the Swamp Thing, the Corrupt Penguin,
//! the Ice Elemental, the three Pigrons, the Rune Wizard, the Crimera,
//! the Angry Trapper, the Moss Hornet, the Steampunker and the Crimson
//! Axe (`ID/NPCID.cs:11403-11431`).
//!
//! Shape: every one of these kinds has an `NpcKind` row and a `find_frame`
//! arm (`npc.rs::find_frame_unwired_waves` -> `Npc::find_frame_wave_mid2`),
//! so — like `npc_findframe_a.rs` / `npc_findframe_b.rs` (S1-D-3 waves A/B) —
//! the frame machines stay pure functions over a small
//! [`FrameState`]/[`FrameInput`] pair. The seam is
//! `Npc::find_frame_wave_mid2` (plus the `find_frame_kind_for_cs_id` map,
//! a test-only helper): the bridge copies
//! `row`/`counter`/`sprite_dir`/`rotation` out, runs one tick and
//! copies them back (the `Npc::find_frame_wave_a` bridge precedent).
//! No RNG is touched (none of these 12 arms draws `Main.rand` — the
//! case-2 eye group's dust spawn is type 23's, not 169's), so the wiring
//! cannot move a stream.
//!
//! Row convention: the port tracks frame ROW indices, not pixels — the
//! C#'s `num` (the sheet height / `Main.npcFrameCount[type]`,
//! `NPC.cs:67558`) cancels out of every comparison, exactly as in
//! `npc.rs::find_frame`'s existing arms. The per-kind row counts are
//! `Main.npcFrameCount` (`Main.cs:2047`'s 697-entry initializer), counted
//! entry-by-entry in [`FindFrameMid2Kind::frame_count`] and cross-checked
//! against the port's own `render/entities.rs::NPC_FRAME_COUNT` table.
//!
//! Deliberate skips (recorded in docs/ANALYSIS.md "W4-d47 FindFrame
//! mid-band slice 2"):
//! * the eye group's type-23 dust (`NPC.cs:74955-74961`), the 121/660
//!   `localAI[0]` init (`:74962-74966`) and the 660-only 6-tick cadence
//!   (`:74994-74997`) — none is 169;
//! * the eye group's second flip branch (`:74980-74991`) is DEAD for
//!   every member (its `type == 2` arm is shadowed by the first `if`'s
//!   list which already carries 2, and 121/660 are the only remaining
//!   members) — 169 writes NO spriteDirection/rotation at all;
//! * the caster group's `type == 32 && localAI[3] == 1` Skeletron-pose
//!   bank (`:78002-78005`) — the Dark Caster's, not the Rune Wizard's;
//! * the Steampunker's town `ai[0]` pose zones (`:69541-70403`) are
//!   carried by `npc_findframe_mid1::humanoid_town_pose` for the states
//!   the port's town machines assign (2/5/7, and 20-23 held); the walk
//!   band's `ExtraFramesCount[178]` = 9 wrap (`NPCID.cs:4837`) is
//!   carried too.

/// The 12 slice-2 kinds, keyed by their VANILLA `NPC.type`
/// (`ID/NPCID.cs`'s `public const short` rows).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FindFrameMid2Kind {
    /// `NPCID.SwampThing` = 166 (`NPCID.cs:11403`) — `case 166`.
    SwampThing,
    /// `NPCID.CorruptPenguin` = 168 (`NPCID.cs:11407`) — `case 168`
    /// (the 148/149/470 penguin group).
    CorruptPenguin,
    /// `NPCID.IceElemental` = 169 (`NPCID.cs:11409`) — `case 169`
    /// (the case-2 eye group).
    IceElemental,
    /// `NPCID.PigronCorruption` = 170 (`NPCID.cs:11411`) — `case 170`
    /// (the 171/180 pigron group).
    PigronCorruption,
    /// `NPCID.PigronHallow` = 171 (`NPCID.cs:11413`) — `case 171`.
    PigronHallow,
    /// `NPCID.RuneWizard` = 172 (`NPCID.cs:11415`) — `case 172`
    /// (the 29/32/45 caster pose group).
    RuneWizard,
    /// `NPCID.Crimera` = 173 (`NPCID.cs:11417`) — `case 173`
    /// (shared with the Eater of Souls' `case 6`).
    Crimera,
    /// `NPCID.AngryTrapper` = 175 (`NPCID.cs:11421`) — `case 175`
    /// (the 43/56 man-eater group).
    AngryTrapper,
    /// `NPCID.MossHornet` = 176 (`NPCID.cs:11423`) — `case 176`.
    MossHornet,
    /// `NPCID.Steampunker` = 178 (`NPCID.cs:11427`) — `case 178`
    /// (the humanoid town group).
    Steampunker,
    /// `NPCID.CrimsonAxe` = 179 (`NPCID.cs:11429`) — `case 179`
    /// (the 83/84 cursed-hammer group).
    CrimsonAxe,
    /// `NPCID.PigronCrimson` = 180 (`NPCID.cs:11431`) — `case 180`.
    PigronCrimson,
}

impl FindFrameMid2Kind {
    /// The vanilla `NPC.type` (`ID/NPCID.cs`'s const rows).
    pub fn vanilla_type(self) -> i16 {
        match self {
            Self::SwampThing => 166,
            Self::CorruptPenguin => 168,
            Self::IceElemental => 169,
            Self::PigronCorruption => 170,
            Self::PigronHallow => 171,
            Self::RuneWizard => 172,
            Self::Crimera => 173,
            Self::AngryTrapper => 175,
            Self::MossHornet => 176,
            Self::Steampunker => 178,
            Self::CrimsonAxe => 179,
            Self::PigronCrimson => 180,
        }
    }

    /// `Main.npcFrameCount[type]` — the row counts counted entry-by-entry
    /// out of the 697-entry initializer (`Main.cs:2047-2118`; entry
    /// `type` sits on line `2049 + type / 10`, slot `type % 10`),
    /// cross-checked against `render/entities.rs::NPC_FRAME_COUNT`.
    pub fn frame_count(self) -> u32 {
        match self {
            // Main.cs:2065 (entries 160-169): …, 166 = 13, 168 = 12,
            // 169 = 4.
            Self::SwampThing => 13,
            Self::CorruptPenguin => 12,
            Self::IceElemental => 4,
            // Main.cs:2066 (entries 170-179): 170/171 = 14, 172 = 3,
            // 173 = 2, 175 = 3, 176 = 2, 178 = 23, 179 = 5.
            Self::PigronCorruption => 14,
            Self::PigronHallow => 14,
            Self::RuneWizard => 3,
            Self::Crimera => 2,
            Self::AngryTrapper => 3,
            Self::MossHornet => 2,
            Self::Steampunker => 23,
            Self::CrimsonAxe => 5,
            // Main.cs:2067 (entry 180): 14.
            Self::PigronCrimson => 14,
        }
    }
}

/// W4-g6 wiring — the `cs_id` → [`FindFrameMid2Kind`] mapping (test-only
/// helper: the production dispatch is by `NpcKind` in
/// `npc.rs::find_frame_unwired_waves`, the `npc_findframe_mid1.rs`
/// precedent). Returns `None` for every id outside this slice's set.
pub fn find_frame_kind_for_cs_id(cs_id: u16) -> Option<FindFrameMid2Kind> {
    Some(match cs_id {
        166 => FindFrameMid2Kind::SwampThing,
        168 => FindFrameMid2Kind::CorruptPenguin,
        169 => FindFrameMid2Kind::IceElemental,
        170 => FindFrameMid2Kind::PigronCorruption,
        171 => FindFrameMid2Kind::PigronHallow,
        172 => FindFrameMid2Kind::RuneWizard,
        173 => FindFrameMid2Kind::Crimera,
        175 => FindFrameMid2Kind::AngryTrapper,
        176 => FindFrameMid2Kind::MossHornet,
        178 => FindFrameMid2Kind::Steampunker,
        179 => FindFrameMid2Kind::CrimsonAxe,
        180 => FindFrameMid2Kind::PigronCrimson,
        _ => return None,
    })
}

/// The `NPC` fields `FindFrame` reads/writes for these arms:
/// `frame.Y / num` (the row), `frameCounter`, `spriteDirection`,
/// `rotation` (the wave-B pair's shape — none of the 12 arms writes
/// rotation, but the bridge copies all four fields uniformly).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameState {
    /// `frame.Y / num` — the sheet row.
    pub row: u32,
    /// `NPC.frameCounter` (C# `double`, `NPC.cs:6499`; A02-0033 — the
    /// velocity-driven arms accumulate in f64, mirrored through
    /// `Npc::frame_counter_f64`).
    pub counter: f64,
    /// `NPC.spriteDirection` (+/-1).
    pub sprite_dir: i32,
    /// `NPC.rotation` — untouched by every slice-2 arm.
    pub rotation: f32,
}

/// The per-tick inputs the arms read: `velocity`, `direction`, the `ai`
/// slots and `localAI[0]` (the penguin group's colour bank).
#[derive(Clone, Copy, Debug)]
pub struct FrameInput {
    pub vx: f32,
    pub vy: f32,
    /// `Entity.direction` (+/-1; 0 leaves `spriteDirection` alone in the
    /// arms that gate on `direction == 1` / `== -1`).
    pub direction: i32,
    pub ai: [f32; 4],
    /// `NPC.localAI[0]` — the penguin group's +3/+6/+9 colour bank
    /// (`NPC.cs:77350-77362`); every other arm ignores it.
    pub local_ai0: f32,
}

impl Default for FrameInput {
    fn default() -> Self {
        Self { vx: 0.0, vy: 0.0, direction: 1, ai: [0.0; 4], local_ai0: 0.0 }
    }
}

/// `NPC.FindFrame` (`NPC.cs:67548`) for the slice-2 kinds — one tick.
pub fn find_frame_mid2(kind: FindFrameMid2Kind, s: &mut FrameState, i: &FrameInput) {
    find_frame_mid2_with_env(
        kind,
        s,
        i,
        &crate::npc_findframe_extra3::FrameEnv::default(),
    )
}

/// C0835 — [`find_frame_mid2`] with the live `FrameEnv` (`Main.netMode`).
/// The Steampunker arm passes it to `humanoid_town_pose_full`
/// (`NPC.cs:70142`/`:70154`/`:70260`/`:70288` client gates).
pub fn find_frame_mid2_with_env(
    kind: FindFrameMid2Kind,
    s: &mut FrameState,
    i: &FrameInput,
    env: &crate::npc_findframe_extra3::FrameEnv,
) {
    let count = kind.frame_count();
    match kind {
        // `case 166` (`NPC.cs:76570-76616`): the Swamp Thing's three
        // bands — the grounded idle cycles rows 0..5 on the +2 counter
        // (>7 steps), the grounded walk cycles rows 7..12 on the
        // |vx|+1 counter (>9 steps, BOTH clamps), the air holds row 6.
        FindFrameMid2Kind::SwampThing => {
            if i.vy == 0.0 {
                // `:76573-76580` — only direction +/-1 writes.
                if i.direction == 1 {
                    s.sprite_dir = 1;
                }
                if i.direction == -1 {
                    s.sprite_dir = -1;
                }
                if i.vx == 0.0 {
                    // `:76581-76594`.
                    s.counter += 2.0;
                    if s.counter > 7.0 {
                        s.row += 1;
                        s.counter = 0.0;
                    }
                    if s.row > 5 {
                        s.row = 0;
                    }
                } else {
                    // `:76595-76610` — the |vx| add THEN the ++; both
                    // clamps run. A02-0033: the f32 |vx| product promotes
                    // into the double `frameCounter`.
                    s.counter += i.vx.abs() as f64;
                    s.counter += 1.0;
                    if s.counter > 9.0 {
                        s.row += 1;
                        s.counter = 0.0;
                    }
                    if s.row > 12 {
                        s.row = 7;
                    }
                    if s.row < 7 {
                        s.row = 7;
                    }
                }
            } else {
                // `:76612-76615`.
                s.counter = 0.0;
                s.row = 6;
            }
        }
        // `case 148 : case 149 : case 168 : case 470`
        // (`NPC.cs:77344-77409`): the penguin walk — the localAI[0]
        // 2/3/4 colour bank offsets the whole strip +3/+6/+9 rows, the
        // grounded idle snaps to the bank's row 0, the walk rides the
        // |vx| accumulator's <6/<12/<15 bands over rows 0/1/2 (the last
        // branch zeroes the counter and HOLDS row 2), the air pins
        // row 2 (both vy-sign arms write the same row).
        FindFrameMid2Kind::CorruptPenguin => {
            // `:77349-77362` — num40, the colour bank.
            let bank: u32 = if i.local_ai0 == 2.0 {
                3
            } else if i.local_ai0 == 3.0 {
                6
            } else if i.local_ai0 == 4.0 {
                9
            } else {
                0
            };
            if i.vy == 0.0 {
                // `:77365-77372`.
                if i.direction == 1 {
                    s.sprite_dir = 1;
                }
                if i.direction == -1 {
                    s.sprite_dir = -1;
                }
                if i.vx == 0.0 {
                    // `:77373-77378`.
                    s.row = bank;
                    s.counter = 0.0;
                } else {
                    // `:77379-77396` — the band breaks; the tail
                    // zeroes the counter and holds row 2. A02-0033: f64
                    // accumulator.
                    s.counter += i.vx.abs() as f64;
                    if s.counter < 6.0 {
                        s.row = bank;
                    } else if s.counter < 12.0 {
                        s.row = 1 + bank;
                    } else if s.counter < 15.0 {
                        s.row = 2 + bank;
                    } else {
                        s.counter = 0.0;
                        s.row = 2 + bank;
                    }
                }
            } else {
                // `:77398-77407` — both sign arms write row 2 + bank.
                s.counter = 0.0;
                s.row = 2 + bank;
            }
        }
        // `case 2 : … : case 169 : …` (`NPC.cs:74942-75008`): the Ice
        // Elemental rides the eye group's plain 8-tick strip over its
        // 4 rows — NO spriteDirection/rotation write (169 is in neither
        // flip list; the second branch's `type == 2` arm is dead), no
        // dust (type 23's), no localAI init (121/660's), num142 = 8
        // (the 6 override is 660's).
        FindFrameMid2Kind::IceElemental => {
            // `:74992-75006`.
            s.counter += 1.0;
            if s.counter >= 8.0 {
                s.row += 1;
                s.counter = 0.0;
            }
            if s.row >= count {
                s.row = 0;
            }
        }
        // `case 170 : case 171 : case 180` (`NPC.cs:74366-74380`): the
        // pigrons' 14-row fly cycle — spriteDirection = direction
        // UNCONDITIONALLY (no ground gate), the 4-tick counter walks
        // every row and wraps past 13 to 0.
        FindFrameMid2Kind::PigronCorruption
        | FindFrameMid2Kind::PigronHallow
        | FindFrameMid2Kind::PigronCrimson => {
            // `:74369-74379`.
            s.sprite_dir = i.direction;
            s.counter += 1.0;
            if s.counter >= 4.0 {
                s.row += 1;
                s.counter = 0.0;
            }
            if s.row >= 14 {
                s.row = 0;
            }
        }
        // `case 29 : case 32 : case 45 : case 172 : …`
        // (`NPC.cs:77971-78006`): the caster pose machine — row 0
        // stands, row 1 casts (`ai[1] > 0`), row 2 airborne (the air
        // gate wins over the cast); the grounded flip writes only on
        // direction +/-1. The +3 Skeletron-pose bank is type 32's.
        FindFrameMid2Kind::RuneWizard => {
            // `:77982-77992`.
            if i.vy == 0.0 {
                if i.direction == 1 {
                    s.sprite_dir = 1;
                }
                if i.direction == -1 {
                    s.sprite_dir = -1;
                }
            }
            // `:77993-78001`.
            s.row = 0;
            if i.vy != 0.0 {
                s.row += 2;
            } else if i.ai[1] > 0.0 {
                s.row += 1;
            }
        }
        // `case 6 : case 173` (`NPC.cs:77918-77930`): the Crimera rides
        // the Eater of Souls' plain 8-tick flap over its 2 rows — no
        // direction/rotation write in the C# arm.
        FindFrameMid2Kind::Crimera => {
            // `:77920-77929`.
            s.counter += 1.0;
            if s.counter >= 8.0 {
                s.row += 1;
                s.counter = 0.0;
            }
            if s.row >= count {
                s.row = 0;
            }
        }
        // `case 43 : case 56 : case 175` (`NPC.cs:75920-75944`): the
        // man-eater group's four-phase chomp — the counter counts
        // 1..23 (six ticks a phase) and the rows run 0/1/2/1 (the
        // downstroke repeats); the `== 23` reset is EXACT (a fractional
        // counter overshoots it and the row HOLDS 1 — the C# quirk kept
        // verbatim).
        FindFrameMid2Kind::AngryTrapper => {
            // `:75923-75943`.
            s.counter += 1.0;
            if s.counter < 6.0 {
                s.row = 0;
            } else if s.counter < 12.0 {
                s.row = 1;
            } else if s.counter < 18.0 {
                s.row = 2;
            } else if s.counter < 24.0 {
                s.row = 1;
            }
            if s.counter == 23.0 {
                s.counter = 0.0;
            }
        }
        // `case 176` (`NPC.cs:75908-75919`): the Moss Hornet's 2-row
        // buzz — the >4 counter steps every 5 ticks and the row wraps
        // past 1 to 0 (`frame.Y > num`, NOT the frame-count wrap).
        FindFrameMid2Kind::MossHornet => {
            // `:75909-75918`.
            s.counter += 1.0;
            if s.counter > 4.0 {
                s.row += 1;
                s.counter = 0.0;
            }
            if s.row > 1 {
                s.row = 0;
            }
        }
        // `case 178` (`NPC.cs:69452`, the humanoid town group
        // `:69422-70571`): the Steampunker's town walk — the grounded
        // flip (only direction +/-1 writes), the idle row 0 snap, the
        // |vx|*2+1 accumulator stepping every >6 over rows
        // 2..count-ExtraFramesCount-1 (178's extra = 9,
        // `NPCID.cs:10464` — the wrap band stops at row 13 of the
        // 23-row sheet), and the airborne row 1 (178 is NOT in the
        // `:70562` pin list). The town ai[0] pose zones ARE carried
        // (humanoid_town_pose_full, B5).
        FindFrameMid2Kind::Steampunker => {
            if i.vy == 0.0 {
                // `:69528-69535`.
                if i.direction == 1 {
                    s.sprite_dir = 1;
                }
                if i.direction == -1 {
                    s.sprite_dir = -1;
                }
                // `NPC.cs:69540-70403` — the pose zones sit between the
                // flip and the walk/idle tail; `num60` =
                // npcFrameCount - AttackFrameCount[178] = 23 - 4
                // (`NPCID.cs:4839`), AttackTime[178] = 24
                // (`NPCID.cs:4851`), and `ai[2]` drives the state-12
                // shooting frame (`:70058`).
                if let Some((row, counter)) =
                    crate::npc_findframe_mid1::humanoid_town_pose_full(
                        i.ai[0],
                        i.ai[1],
                        i.ai[2],
                        s.row,
                        s.counter,
                        count,
                        4,
                        crate::npc_ai_town::attack_time(178),
                        true,
                        env,
                    )
                {
                    s.row = row;
                    s.counter = counter;
                } else if i.vx == 0.0 {
                    // `:70430-70434` — 178 is not the 140/489 idle-row-1
                    // pair, not 638.
                    s.row = 0;
                    s.counter = 0.0;
                } else {
                    // `:70438-70458` — num108 = 6 (not town slime /
                    // 632 / 534 / 638 / 656 / 462). A02-0033: the f32
                    // `|vx| * 2` product promotes into the double.
                    s.counter += (i.vx.abs() * 2.0f32) as f64;
                    s.counter += 1.0;
                    // `:70474-70490` — num109 = row 2.
                    if s.row < 2 {
                        s.row = 2;
                    }
                    if s.counter > 6.0 {
                        s.row += 1;
                        s.counter = 0.0;
                    }
                    // `:70496-70499` — the wrap at npcFrameCount -
                    // num57 = 23 - 9 = 14.
                    if s.row >= count - 9 {
                        s.row = 2;
                    }
                }
            } else {
                // `:70557-70561` — the group's air row 1; 178 is not
                // in the pin list.
                s.counter = 0.0;
                s.row = 1;
            }
        }
        // `case 83 : case 84 : case 179` (`NPC.cs:75570-75589`): the
        // cursed-hammer spin — `ai[0] == 2` (the bonked state) pins
        // row 0 and zeroes the counter; else the 4-tick counter walks
        // the 5-row strip and wraps at the frame count.
        FindFrameMid2Kind::CrimsonAxe => {
            if i.ai[0] == 2.0 {
                // `:75573-75578`.
                s.counter = 0.0;
                s.row = 0;
            } else {
                // `:75579-75588`.
                s.counter += 1.0;
                if s.counter >= 4.0 {
                    s.counter = 0.0;
                    s.row += 1;
                    if s.row >= count {
                        s.row = 0;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [FindFrameMid2Kind; 12] = [
        FindFrameMid2Kind::SwampThing,
        FindFrameMid2Kind::CorruptPenguin,
        FindFrameMid2Kind::IceElemental,
        FindFrameMid2Kind::PigronCorruption,
        FindFrameMid2Kind::PigronHallow,
        FindFrameMid2Kind::RuneWizard,
        FindFrameMid2Kind::Crimera,
        FindFrameMid2Kind::AngryTrapper,
        FindFrameMid2Kind::MossHornet,
        FindFrameMid2Kind::Steampunker,
        FindFrameMid2Kind::CrimsonAxe,
        FindFrameMid2Kind::PigronCrimson,
    ];

    fn input(vx: f32, vy: f32) -> FrameInput {
        FrameInput { vx, vy, ..Default::default() }
    }

    fn rows_over(kind: FindFrameMid2Kind, i: FrameInput, ticks: usize) -> Vec<u32> {
        let mut s = FrameState::default();
        let mut out = Vec::new();
        for _ in 0..ticks {
            find_frame_mid2(kind, &mut s, &i);
            out.push(s.row);
        }
        out
    }

    /// The 12 row counts agree with the literal `Main.npcFrameCount`
    /// entries (`Main.cs:2065-2067`) AND with the port's own
    /// `render/entities.rs::NPC_FRAME_COUNT` table.
    #[test]
    fn w4_d47_the_frame_counts_match_the_vanilla_table() {
        // Transcribed from decompiled Main.cs:2065-2067.
        let expected: [(FindFrameMid2Kind, u32); 12] = [
            (FindFrameMid2Kind::SwampThing, 13),
            (FindFrameMid2Kind::CorruptPenguin, 12),
            (FindFrameMid2Kind::IceElemental, 4),
            (FindFrameMid2Kind::PigronCorruption, 14),
            (FindFrameMid2Kind::PigronHallow, 14),
            (FindFrameMid2Kind::RuneWizard, 3),
            (FindFrameMid2Kind::Crimera, 2),
            (FindFrameMid2Kind::AngryTrapper, 3),
            (FindFrameMid2Kind::MossHornet, 2),
            (FindFrameMid2Kind::Steampunker, 23),
            (FindFrameMid2Kind::CrimsonAxe, 5),
            (FindFrameMid2Kind::PigronCrimson, 14),
        ];
        for (kind, want) in expected {
            assert_eq!(
                kind.frame_count(),
                want,
                "{} vs Main.npcFrameCount",
                kind.vanilla_type()
            );
            assert_eq!(
                kind.frame_count(),
                crate::render::entities::npc_rows(kind.vanilla_type() as u16),
                "{} ({})",
                kind.vanilla_type(),
                kind.frame_count()
            );
        }
    }

    /// `NPC.cs:76581-76593`: the Swamp Thing's idle cycles rows 0..5 —
    /// the +2 counter steps on ticks 4/8/12/… (>7) and wraps past 5.
    #[test]
    fn w4_d47_the_swamp_thing_idles_rows_zero_to_five() {
        let rows = rows_over(FindFrameMid2Kind::SwampThing, input(0.0, 0.0), 24);
        assert_eq!(&rows[..8], &[0, 0, 0, 1, 1, 1, 1, 2]);
        assert_eq!(rows[23], 0, "the wrap past row 5 lands back on 0");
        assert!(rows.iter().all(|&r| r <= 5));
    }

    /// `NPC.cs:76595-76615`: the walk lifts to the 7..12 band (both
    /// clamps), the air holds row 6 and zeroes the counter.
    #[test]
    fn w4_d47_the_swamp_thing_walks_seven_to_twelve_and_flies_six() {
        let mut s = FrameState::default();
        find_frame_mid2(FindFrameMid2Kind::SwampThing, &mut s, &input(3.0, 0.0));
        assert_eq!(s.row, 7, "the low clamp lifts the idle row into the band");
        let rows = rows_over(FindFrameMid2Kind::SwampThing, input(3.0, 0.0), 20);
        assert!(rows.iter().all(|&r| (7..=12).contains(&r)));
        // The >9 step at |vx|+1 = 4: rows advance every 3 ticks.
        assert_eq!(&rows[..6], &[7, 7, 8, 8, 8, 9]);
        let mut s = FrameState { row: 9, counter: 5.0, ..Default::default() };
        find_frame_mid2(FindFrameMid2Kind::SwampThing, &mut s, &input(3.0, -2.0));
        assert_eq!((s.row, s.counter), (6, 0.0));
    }

    /// `NPC.cs:77349-77396`: the penguin's colour bank offsets every
    /// row write +3/+6/+9; the walk bands ride <6/<12/<15 and the tail
    /// zeroes the counter holding row 2.
    #[test]
    fn w4_d47_the_penguin_banks_offset_the_whole_strip() {
        for (bank_flag, bank) in [(0.0f32, 0u32), (2.0, 3), (3.0, 6), (4.0, 9)] {
            let i = FrameInput { vx: 0.0, vy: 0.0, local_ai0: bank_flag, ..Default::default() };
            let mut s = FrameState { row: 5, counter: 9.0, ..Default::default() };
            find_frame_mid2(FindFrameMid2Kind::CorruptPenguin, &mut s, &i);
            assert_eq!((s.row, s.counter), (bank, 0.0), "the idle snap");
            // |vx| = 7: tick 1 row 1+bank (7 in [6,12)), tick 2 row
            // 2+bank (14 in [12,15)), tick 3 the tail (21 >= 15).
            let walk = FrameInput { vx: 7.0, vy: 0.0, local_ai0: bank_flag, ..Default::default() };
            let mut s = FrameState::default();
            find_frame_mid2(FindFrameMid2Kind::CorruptPenguin, &mut s, &walk);
            assert_eq!(s.row, 1 + bank);
            find_frame_mid2(FindFrameMid2Kind::CorruptPenguin, &mut s, &walk);
            assert_eq!(s.row, 2 + bank);
            find_frame_mid2(FindFrameMid2Kind::CorruptPenguin, &mut s, &walk);
            assert_eq!((s.row, s.counter), (2 + bank, 0.0), "the >=15 tail");
            // The air pins row 2 + bank on BOTH vy signs.
            for vy in [-3.0f32, 3.0] {
                let air = FrameInput { vx: 1.0, vy, local_ai0: bank_flag, ..Default::default() };
                let mut s = FrameState { row: 1, counter: 4.0, ..Default::default() };
                find_frame_mid2(FindFrameMid2Kind::CorruptPenguin, &mut s, &air);
                assert_eq!((s.row, s.counter), (2 + bank, 0.0));
            }
        }
    }

    /// `NPC.cs:74992-75006`: the Ice Elemental's plain 8-tick strip
    /// over 4 rows — and NO spriteDirection/rotation write (169 is in
    /// neither flip list; the second branch is dead code for it).
    #[test]
    fn w4_d47_the_ice_elemental_flaps_without_a_flip() {
        let rows = rows_over(FindFrameMid2Kind::IceElemental, input(2.0, -1.0), 32);
        assert_eq!(&rows[..9], &[0, 0, 0, 0, 0, 0, 0, 1, 1]);
        assert_eq!(rows[31], 0, "the 4-row wrap");
        let mut s = FrameState { sprite_dir: -1, rotation: 0.5, ..Default::default() };
        find_frame_mid2(FindFrameMid2Kind::IceElemental, &mut s, &input(-2.0, 1.0));
        assert_eq!(s.sprite_dir, -1, "no flip write for 169");
        assert_eq!(s.rotation, 0.5, "no rotation write for 169");
    }

    /// `NPC.cs:74366-74380`: the pigrons flip UNCONDITIONALLY (no
    /// ground gate) and walk all 14 rows on the 4-tick counter.
    #[test]
    fn w4_d47_the_pigrons_cycle_fourteen_rows() {
        for kind in [
            FindFrameMid2Kind::PigronCorruption,
            FindFrameMid2Kind::PigronHallow,
            FindFrameMid2Kind::PigronCrimson,
        ] {
            let rows = rows_over(kind, input(0.0, -2.0), 56);
            assert_eq!(rows[3], 1, "the 4th tick steps");
            assert_eq!(rows[55], 0, "the wrap past row 13");
            assert!(rows.iter().all(|&r| r < 14));
            let mut s = FrameState { sprite_dir: 1, ..Default::default() };
            let air = FrameInput { vx: 0.0, vy: -3.0, direction: -1, ..Default::default() };
            find_frame_mid2(kind, &mut s, &air);
            assert_eq!(s.sprite_dir, -1, "the flip writes in the air too");
        }
    }

    /// `NPC.cs:77982-78001`: the Rune Wizard's caster poses — row 0
    /// stands, row 1 casts, row 2 airborne (the air gate wins over the
    /// cast); the flip only writes grounded.
    #[test]
    fn w4_d47_the_rune_wizard_rides_the_caster_poses() {
        let mut s = FrameState::default();
        find_frame_mid2(FindFrameMid2Kind::RuneWizard, &mut s, &input(0.0, 0.0));
        assert_eq!(s.row, 0);
        let cast = FrameInput { ai: [0.0, 30.0, 0.0, 0.0], ..input(0.0, 0.0) };
        find_frame_mid2(FindFrameMid2Kind::RuneWizard, &mut s, &cast);
        assert_eq!(s.row, 1, "ai[1] > 0 casts");
        let air_cast = FrameInput { vy: -2.0, ai: [0.0, 30.0, 0.0, 0.0], ..Default::default() };
        find_frame_mid2(FindFrameMid2Kind::RuneWizard, &mut s, &air_cast);
        assert_eq!(s.row, 2, "the air gate wins over the cast");
        // The grounded flip: direction 0 leaves the sprite alone.
        let mut s = FrameState { sprite_dir: 1, ..Default::default() };
        let zero = FrameInput { direction: 0, ..input(0.0, 0.0) };
        find_frame_mid2(FindFrameMid2Kind::RuneWizard, &mut s, &zero);
        assert_eq!(s.sprite_dir, 1);
    }

    /// `NPC.cs:77918-77930`: the Crimera rides the Eater of Souls'
    /// 8-tick 2-row flap — the same cadence `npc.rs`'s case-6 arm runs.
    #[test]
    fn w4_d47_the_crimera_flaps_like_the_eater_of_souls() {
        let rows = rows_over(FindFrameMid2Kind::Crimera, input(1.0, 0.0), 16);
        assert_eq!(&rows[..16], &[0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 0]);
    }

    /// `NPC.cs:75923-75943`: the Angry Trapper's 0/1/2/1 chomp over the
    /// 23-tick counter, and the EXACT `== 23` reset — a fractional
    /// counter overshoots it and the row HOLDS 1 (the C# quirk).
    #[test]
    fn w4_d47_the_trapper_chomps_and_the_exact_reset_is_a_quirk() {
        let rows = rows_over(FindFrameMid2Kind::AngryTrapper, input(0.0, 0.0), 24);
        assert_eq!(&rows[..6], &[0, 0, 0, 0, 0, 1]);
        // Index 11 is tick 12: counter 12 -> the 12..18 band's row 2
        // (`NPC.cs:75923-75943`); tick 18 is the first row-1 tick.
        assert_eq!(&rows[11..18], &[2, 2, 2, 2, 2, 2, 1]);
        assert_eq!(rows[22], 1, "tick 23 resets the counter");
        assert_eq!(rows[23], 0, "the cycle restarts");
        // The overshoot: counter 22.5 + 1 = 23.5 misses `== 23`, the
        // row stays in the <24 band and never resets on its own.
        let mut s = FrameState { row: 1, counter: 22.5, ..Default::default() };
        find_frame_mid2(FindFrameMid2Kind::AngryTrapper, &mut s, &input(0.0, 0.0));
        assert_eq!((s.row, s.counter), (1, 23.5));
        find_frame_mid2(FindFrameMid2Kind::AngryTrapper, &mut s, &input(0.0, 0.0));
        assert_eq!((s.row, s.counter), (1, 24.5), "past 24 no band writes — the row holds");
    }

    /// `NPC.cs:75909-75918`: the Moss Hornet's >4 counter steps every
    /// 5 ticks over 2 rows (the `> num` wrap, not the count wrap).
    #[test]
    fn w4_d47_the_moss_hornet_buzzes_two_rows() {
        let rows = rows_over(FindFrameMid2Kind::MossHornet, input(0.0, 0.0), 10);
        assert_eq!(&rows[..10], &[0, 0, 0, 0, 1, 1, 1, 1, 1, 0]);
    }

    /// `NPC.cs:69513-70571` (case 178): the Steampunker's town walk
    /// wraps at 23 - 9 = 14 (the ExtraFramesCount attack rows), the
    /// idle snaps to row 0 and the air holds row 1 (not the pin list).
    #[test]
    fn w4_d47_the_steampunker_walks_the_town_band() {
        // |vx| = 1: the accumulator +3 steps every 3rd tick (>6).
        let rows = rows_over(FindFrameMid2Kind::Steampunker, input(1.0, 0.0), 36);
        assert_eq!(&rows[..6], &[2, 2, 3, 3, 3, 4]);
        assert!(rows.iter().all(|&r| (2..14).contains(&r)), "the wrap band 2..13: {rows:?}");
        assert!(rows.contains(&13), "row 13 is reachable");
        let mut s = FrameState { row: 9, counter: 4.0, ..Default::default() };
        find_frame_mid2(FindFrameMid2Kind::Steampunker, &mut s, &input(0.0, 0.0));
        assert_eq!((s.row, s.counter), (0, 0.0), "the idle snap");
        find_frame_mid2(FindFrameMid2Kind::Steampunker, &mut s, &input(0.0, -4.0));
        assert_eq!((s.row, s.counter), (1, 0.0), "the air row 1 — 178 is not pinned to 0");
    }

    /// `NPC.cs:75573-75588`: the Crimson Axe's ai[0]==2 bonk pins row 0
    /// and zeroes the counter; else the 4-tick spin wraps over 5 rows.
    #[test]
    fn w4_d47_the_crimson_axe_spins_and_bonks() {
        let rows = rows_over(FindFrameMid2Kind::CrimsonAxe, input(0.0, 0.0), 20);
        assert_eq!(&rows[..8], &[0, 0, 0, 1, 1, 1, 1, 2]);
        assert_eq!(rows[19], 0, "the 5-row wrap");
        let bonk = FrameInput { ai: [2.0, 0.0, 0.0, 0.0], ..input(3.0, 0.0) };
        let mut s = FrameState { row: 3, counter: 2.0, ..Default::default() };
        find_frame_mid2(FindFrameMid2Kind::CrimsonAxe, &mut s, &bonk);
        assert_eq!((s.row, s.counter), (0, 0.0));
    }

    /// The strip sweep (the M4-NPC-3t precedent): every arm over a
    /// grid of velocities/directions/ai/localAI states stays inside
    /// its own sheet — no machine can leave its strip.
    #[test]
    fn w4_d47_every_arm_stays_inside_its_strip() {
        for kind in ALL {
            let count = kind.frame_count();
            for vx in [-4.0f32, -0.5, 0.0, 0.5, 4.0] {
                for vy in [-3.0f32, 0.0, 3.0] {
                    for dir in [-1i32, 0, 1] {
                        for ai0 in [0.0f32, 2.0] {
                            for ai1 in [0.0f32, 30.0] {
                                for bank in [0.0f32, 2.0, 3.0, 4.0] {
                                    let i = FrameInput {
                                        vx,
                                        vy,
                                        direction: dir,
                                        ai: [ai0, ai1, 0.0, 0.0],
                                        local_ai0: bank,
                                    };
                                    let mut s = FrameState::default();
                                    for _ in 0..40 {
                                        find_frame_mid2(kind, &mut s, &i);
                                        assert!(
                                            s.row < count,
                                            "{kind:?} left its {count}-row strip: row {} (vx {vx}, vy {vy}, dir {dir}, ai0 {ai0}, ai1 {ai1}, bank {bank})",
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

    /// The grounded `direction` flip (`NPC.cs:76573-76580`,
    /// `:77365-77372`, `:77982-77992`, `:69528-69535`): direction ±1
    /// writes `sprite_dir` for 166/168/172/178 and direction 0 leaves the
    /// previous value alone.
    #[test]
    fn w4_d47_grounded_direction_flips_sprite_dir() {
        for kind in [
            FindFrameMid2Kind::SwampThing,
            FindFrameMid2Kind::CorruptPenguin,
            FindFrameMid2Kind::RuneWizard,
            FindFrameMid2Kind::Steampunker,
        ] {
            for (dir, want) in [(1i32, 1i32), (-1, -1)] {
                let i = FrameInput { vx: 0.0, vy: 0.0, direction: dir, ..Default::default() };
                let mut s = FrameState { sprite_dir: -want, ..Default::default() };
                find_frame_mid2(kind, &mut s, &i);
                assert_eq!(s.sprite_dir, want, "{kind:?} dir {dir}");
            }
            let zero = FrameInput { vx: 0.0, vy: 0.0, direction: 0, ..Default::default() };
            for prev in [1i32, -1] {
                let mut s = FrameState { sprite_dir: prev, ..Default::default() };
                find_frame_mid2(kind, &mut s, &zero);
                assert_eq!(s.sprite_dir, prev, "{kind:?} dir 0 keeps {prev}");
            }
        }
    }

    /// `NPC.cs:69540-70403`: the Steampunker's pose-zone delegation uses
    /// `num60 = npcFrameCount - AttackFrameCount[178] = 23 - 4 = 19`,
    /// `AttackTime[178] = 24` (`NPCID.cs:4839`/`:4851`) and the real
    /// `ai[2]`; non-pose `ai[0]` falls through to the walk/idle tail.
    #[test]
    fn w4_d47_the_steampunker_pose_zones_use_num60_attack_time_and_ai2() {
        let tick = |s: &mut FrameState, ai: [f32; 4]| {
            let i = FrameInput { ai, ..input(0.0, 0.0) };
            find_frame_mid2(FindFrameMid2Kind::Steampunker, s, &i);
        };
        // ai[0] == 23: ticks 1..5 hold num60 - 5 = 14, tick 6 -> 15.
        let mut s = FrameState::default();
        for _ in 0..5 {
            tick(&mut s, [23.0, 30.0, 0.0, 0.0]);
        }
        assert_eq!((s.row, s.counter), (14, 5.0), "ai[0] == 23 raise frame 1");
        tick(&mut s, [23.0, 30.0, 0.0, 0.0]);
        assert_eq!((s.row, s.counter), (15, 6.0), "ai[0] == 23 raise frame 2");
        // ai[0] == 2: 40 ticks flip the look-around to last = num60 - 1 = 18.
        let mut s = FrameState::default();
        for _ in 0..40 {
            tick(&mut s, [2.0, 0.0, 0.0, 0.0]);
        }
        assert_eq!((s.row, s.counter), (18, 0.0), "ai[0] == 2 last = num60 - 1");
        // ai[0] == 18: count - 2 = 23 - 2 = 21 (not num60 - 2 = 17).
        let mut s = FrameState::default();
        tick(&mut s, [18.0, 0.0, 0.0, 0.0]);
        assert_eq!((s.row, s.counter), (21, 1.0), "ai[0] == 18 npcFrameCount - 2");
        // ai[0] == 15: ai[1] / AttackTime[178] = 24 / 24 = 1 -> num60 = 19.
        let mut s = FrameState::default();
        tick(&mut s, [15.0, 24.0, 0.0, 0.0]);
        assert_eq!((s.row, s.counter), (19, 1.0), "ai[0] == 15 divisor 24");
        // ai[0] == 12: num60 + GetShootingFrame(ai[2]); 0.4 -> 19 + 3 = 22.
        let mut s = FrameState::default();
        tick(&mut s, [12.0, 0.0, 0.4, 0.0]);
        assert_eq!((s.row, s.counter), (22, 1.0), "ai[0] == 12 reads ai[2]");
        let mut s = FrameState::default();
        tick(&mut s, [12.0, 0.0, 0.0, 0.0]);
        assert_eq!((s.row, s.counter), (15, 1.0), "ai[0] == 12 ai[2] == 0 -> num60 - 4");
        // Non-pose ai[0] falls through: idle snaps to row 0, a walk starts at row 2.
        let mut s = FrameState { row: 9, counter: 4.0, ..Default::default() };
        tick(&mut s, [0.0, 0.0, 0.0, 0.0]);
        assert_eq!((s.row, s.counter), (0, 0.0), "ai[0] == 0 idle");
        let mut s = FrameState::default();
        let walk = FrameInput { vx: 1.0, ..input(1.0, 0.0) };
        find_frame_mid2(FindFrameMid2Kind::Steampunker, &mut s, &walk);
        assert_eq!(s.row, 2, "ai[0] == 0 walk starts at row 2");
    }

    /// C0835 — `NPC.cs:70142`/`:70154`/`:70232`/`:70260`: on a `Main.netMode == 1`
    /// client the Steampunker talk/nod strips use the client arms (num60 - 2 /
    /// num60 - 4) instead of the single-player emote row 0.
    #[test]
    fn a5_c0835_steampunker_pose_uses_frame_env_net_mode() {
        use crate::npc_findframe_extra3::FrameEnv;
        let sp = FrameEnv::default();
        let client = FrameEnv { net_mode: 1, rand_next20_zero: false };
        let talk = FrameInput { ai: [3.0, 0.0, 0.0, 0.0], ..input(0.0, 0.0) };
        let mut c = FrameState { counter: 319.0, ..Default::default() };
        find_frame_mid2_with_env(FindFrameMid2Kind::Steampunker, &mut c, &talk, &client);
        assert_eq!((c.row, c.counter), (17, 320.0), "client talk at 320");
        let mut p = FrameState { counter: 319.0, ..Default::default() };
        find_frame_mid2_with_env(FindFrameMid2Kind::Steampunker, &mut p, &talk, &sp);
        assert_eq!((p.row, p.counter), (0, 320.0), "SP talk at 320 is the emote arm");
        let nod = FrameInput { ai: [16.0, 0.0, 0.0, 0.0], ..input(0.0, 0.0) };
        let mut cn = FrameState { counter: 39.0, ..Default::default() };
        find_frame_mid2_with_env(FindFrameMid2Kind::Steampunker, &mut cn, &nod, &client);
        assert_eq!((cn.row, cn.counter), (15, 40.0), "client nod at 40");
        let mut pn = FrameState { counter: 39.0, ..Default::default() };
        find_frame_mid2_with_env(FindFrameMid2Kind::Steampunker, &mut pn, &nod, &sp);
        assert_eq!((pn.row, pn.counter), (0, 40.0), "SP nod at 40 is the emote arm");
        // The default wrapper stays single-player-compatible.
        let mut w = FrameState { counter: 319.0, ..Default::default() };
        find_frame_mid2(FindFrameMid2Kind::Steampunker, &mut w, &talk);
        assert_eq!(w.row, 0);
    }
}
