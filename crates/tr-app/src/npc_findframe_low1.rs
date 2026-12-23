//! W4-d44 — FindFrame low-band slice 1: the low-band kinds
//! 37/43/46/47/48/56/57/61/62/63/64/67 of `NPC.FindFrame`
//! (`NPC.cs:67548-78323`), counted off the wave census (`ff_missing` —
//! the C# top-level `case` labels of the switch diffed against the
//! `npc.rs::find_frame` match kinds + the wave-A/wave-B module rosters;
//! the roster wave has since landed all twelve in `NpcKind`). Slice 2
//! (`task/W4-d45-findframe-low-2`) owns the next 12 (69/73/74/83/84/
//! 93/94/101/102/103/116/120); THIS module owns **37/43/46/47/48/56/57/
//! 61/62/63/64/67** — the Old Man, the Man Eater, the Bunny pair, the
//! Harpy, the Snatcher, the Corrupt Goldfish, the Vulture, the Demon,
//! the jellyfish pair and the Crab (`ID/NPCID.cs:11145-11205`).
//! Landed in two 6-kind batches (37/43/46/47/48/56, then
//! 57/61/62/63/64/67).
//!
//! Shape: all twelve kinds are in `NpcKind` now (the roster wave landed);
//! like `npc_findframe_a.rs` / `npc_findframe_b.rs` (S1-D-3 waves A/B) and
//! `npc_findframe_mid2.rs` (W4-d47), the frame machines are pure functions
//! over a small [`FrameState`]/[`FrameInput`] pair. The wiring seam is
//! [`find_frame_low1`]: a kind's `find_frame` arm copies
//! `row`/`counter`/`sprite_dir`/`rotation` out, runs one tick and copies
//! them back (the `Npc::find_frame_wave_a` bridge precedent) —
//! `Npc::find_frame_wave_low1` is live for the OldMan (37), the
//! BlueJellyfish (63) and the PinkJellyfish (64); the other nine arms
//! (43/46/47/48/56/57/61/62/67) duplicate live `npc.rs` / `bunny_frame` /
//! `style16_find_frame` arms and are reached only from this module's
//! tests. The Old Man's `ai[0] == 11` `Main.rand.Next(20) == 0` roll
//! (`NPC.cs:69840`) and `Main.netMode` (`NPC.cs:70130`/`:70142`/`:70154`/
//! `:70232`/`:70260`/`:70288`) arrive pre-resolved through [`FrameEnv`];
//! the dust/gore/emote side effects stay skipped (the `extra8`
//! precedent), so the floating group's dust spawns (types 60/634) cannot
//! be moved by this module's wiring.
//!
//! Row convention: the port tracks frame ROW indices, not pixels — the
//! C#'s `num` (the sheet height / `Main.npcFrameCount[type]`,
//! `NPC.cs:67558`) cancels out of every comparison, exactly as in
//! `npc.rs::find_frame`'s existing arms. The per-kind row counts are
//! `Main.npcFrameCount` (`Main.cs:2047-2119`'s 697-entry initializer), counted
//! entry-by-entry in [`FindFrameLow1Kind::frame_count`] and cross-checked
//! against the port's own `render/entities.rs::NPC_FRAME_COUNT` table.
//!
//! Deliberate skips (recorded in docs/ANALYSIS.md "W4-d44 FindFrame
//! low-band slice 1"):
//! * the Old Man's town `ai[0]` pose chain (`NPC.cs:69541-70403`) IS
//!   carried through `npc_findframe_mid1::humanoid_town_pose_full` (23,
//!   20-22, 2, 11, 5, 6, 7/19, 9, 18, 10/13, 15, 25, 12, 14/24, 1001,
//!   `CanTalk` 3/4 and 16/17; `num60` = npcFrameCount[37] -
//!   AttackFrameCount[37] = 21, `NPCID.cs:4839`), with `Main.netMode` and
//!   the `ai[0] == 11` `Next(20)` reset roll arriving pre-resolved in
//!   [`FrameEnv`]; the `ai[0] == 6` eight-dust burst, the `16/17` partner
//!   emote loop and the `ai[0] == 11` dust/gore side effects stay skipped
//!   (the `extra8` precedent); the Old Man's
//!   walk band's `ExtraFramesCount[37]` = 5 wrap (`NPCID.cs:4837`) IS
//!   carried (37 is town-like: `townNPC = true`, `NPC.cs:9239`);
//! * the floater group's type-60 flame dust (`:75788-75792`) and the
//!   type-634 `Main.rand.Next(10)` dust (`:75793-75799`) — neither is
//!   the Harpy's; the 210/211 double-increment + 0.2 tilt
//!   (`:75809-75813`) and the 49/51/60/634 `num297--` list
//!   (`:75817-75820`) are other members' too;
//! * the jellyfish group's 103/242/256 members (`:74866-74868`) — the
//!   `ai[1] == 1` attack gate (`:74869`) DOES carry 63/64 and is ported;
//! * the disabled profile-texture block (`NPC.cs:69516`, `if (false &&
//!   …)`) — dead in the C# itself.

// `find_frame_inner` dispatches by `NpcKind`: the OldMan (37), the
// BlueJellyfish (63) and the PinkJellyfish (64) route through
// `Npc::find_frame_wave_low1`; the other nine arms (43/46/47/48/56/57/
// 61/62/67) are shadowed by live `npc.rs` arms (ManEater / Snatcher /
// Harpy / Vulture / Demon / Crab inline, Bunny / CorruptBunny via
// `bunny_frame`, CorruptGoldfish via `style16_find_frame`) and are
// reached only from the module's own tests (the `npc_findframe_mid1.rs`
// precedent). The allow stays for them.
#![allow(dead_code)]

use crate::npc_findframe_extra3::FrameEnv;

/// The slice-1 kinds, keyed by their VANILLA `NPC.type`
/// (`ID/NPCID.cs`'s `public const short` rows).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FindFrameLow1Kind {
    /// `NPCID.OldMan` = 37 (`NPCID.cs:11145`) — `case 37` (the humanoid
    /// town group, `townNPC = true` at `NPC.cs:9239`).
    OldMan,
    /// `NPCID.ManEater` = 43 (`NPCID.cs:11157`) — `case 43` (the 56/175
    /// man-eater chomp group).
    ManEater,
    /// `NPCID.Bunny` = 46 (`NPCID.cs:11163`) — `case 46` (the critter
    /// hop group).
    Bunny,
    /// `NPCID.CorruptBunny` = 47 (`NPCID.cs:11165`) — `case 47` (the
    /// same critter group).
    CorruptBunny,
    /// `NPCID.Harpy` = 48 (`NPCID.cs:11167`) — `case 48` (the floater
    /// group, the 5-tick member).
    Harpy,
    /// `NPCID.Snatcher` = 56 (`NPCID.cs:11183`) — `case 56` (the 43/175
    /// man-eater chomp group).
    Snatcher,
    /// `NPCID.CorruptGoldfish` = 57 (`NPCID.cs:11185`) — `case 57` (the
    /// 55/58 fish group).
    CorruptGoldfish,
    /// `NPCID.Vulture` = 61 (`NPCID.cs:11193`) — `case 61`.
    Vulture,
    /// `NPCID.Demon` = 62 (`NPCID.cs:11195`) — `case 62` (shared with
    /// the Voodoo Demon's 66, already in `npc.rs`).
    Demon,
    /// `NPCID.BlueJellyfish` = 63 (`NPCID.cs:11197`) — `case 63` (the
    /// 64/103/242/256 jellyfish group).
    BlueJellyfish,
    /// `NPCID.PinkJellyfish` = 64 (`NPCID.cs:11199`) — `case 64`.
    PinkJellyfish,
    /// `NPCID.Crab` = 67 (`NPCID.cs:11205`) — `case 67` (the 217-219
    /// critter walk group).
    Crab,
}

impl FindFrameLow1Kind {
    /// The vanilla `NPC.type` (`ID/NPCID.cs`'s const rows).
    pub fn vanilla_type(self) -> i16 {
        match self {
            Self::OldMan => 37,
            Self::ManEater => 43,
            Self::Bunny => 46,
            Self::CorruptBunny => 47,
            Self::Harpy => 48,
            Self::Snatcher => 56,
            Self::CorruptGoldfish => 57,
            Self::Vulture => 61,
            Self::Demon => 62,
            Self::BlueJellyfish => 63,
            Self::PinkJellyfish => 64,
            Self::Crab => 67,
        }
    }

    /// `Main.npcFrameCount[type]` — the row counts counted entry-by-entry
    /// out of the 697-entry initializer (`Main.cs:2047-2119`; entry
    /// `type` sits on line `2049 + type / 10`, slot `type % 10`),
    /// cross-checked against `render/entities.rs::NPC_FRAME_COUNT`.
    pub fn frame_count(self) -> u32 {
        match self {
            // Main.cs:2052 (entries 30-39): 37 = 21.
            Self::OldMan => 21,
            // Main.cs:2053 (entries 40-49): 43 = 3, 46/47 = 7, 48 = 6.
            Self::ManEater => 3,
            Self::Bunny => 7,
            Self::CorruptBunny => 7,
            Self::Harpy => 6,
            // Main.cs:2054 (entries 50-59): 56 = 3, 57 = 6.
            Self::Snatcher => 3,
            Self::CorruptGoldfish => 6,
            // Main.cs:2055 (entries 60-69): 61 = 6, 62 = 5, 63/64 = 7,
            // 67 = 8.
            Self::Vulture => 6,
            Self::Demon => 5,
            Self::BlueJellyfish => 7,
            Self::PinkJellyfish => 7,
            Self::Crab => 8,
        }
    }
}

/// W4-g6 wiring — the `cs_id` → [`FindFrameLow1Kind`] mapping (the
/// `npc_findframe_mid1.rs` `find_frame_kind_for_cs_id` precedent). No
/// `find_frame` hook calls it today (`find_frame_inner` dispatches by
/// `NpcKind`), so it is kept for the slice's own tests; the bestiary net
/// ids that share these values ride different tables — `npc/data.rs`'s
/// `net_id` rows.
pub fn find_frame_kind_for_cs_id(cs_id: u16) -> Option<FindFrameLow1Kind> {
    Some(match cs_id {
        37 => FindFrameLow1Kind::OldMan,
        43 => FindFrameLow1Kind::ManEater,
        46 => FindFrameLow1Kind::Bunny,
        47 => FindFrameLow1Kind::CorruptBunny,
        48 => FindFrameLow1Kind::Harpy,
        56 => FindFrameLow1Kind::Snatcher,
        57 => FindFrameLow1Kind::CorruptGoldfish,
        61 => FindFrameLow1Kind::Vulture,
        62 => FindFrameLow1Kind::Demon,
        63 => FindFrameLow1Kind::BlueJellyfish,
        64 => FindFrameLow1Kind::PinkJellyfish,
        67 => FindFrameLow1Kind::Crab,
        _ => return None,
    })
}

/// The `NPC` fields `FindFrame` reads/writes for these arms:
/// `frame.Y / num` (the row), `frameCounter`, `spriteDirection`,
/// `rotation`. The wiring step copies them to/from `Npc`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameState {
    /// `frame.Y / num` — the sheet row.
    pub row: u32,
    /// `NPC.frameCounter` — a C# `double` (`NPC.cs:6499`), so the
    /// accumulator is exact f64: the float increments (`|vx| * 2f`,
    /// `|vx| * 1f`) are promoted before adding, as in C#.
    pub counter: f64,
    /// `NPC.spriteDirection` (±1).
    pub sprite_dir: i32,
    /// `NPC.rotation` — only the tilt arms (48/61/62) write it.
    pub rotation: f32,
}

/// The per-tick inputs the arms read: `velocity`, `direction`, `wet` and
/// the `ai` slots (the Old Man's pose chain reads `ai[0..=2]`, the
/// jellyfish group's attack gate reads `ai[1]`) plus [`FrameEnv`].
/// `ai_action` is not carried — none of these kinds reads the
/// `num2` motion class (`NPC.cs:66696-66704`) in its arm.
#[derive(Clone, Copy, Debug)]
pub struct FrameInput {
    pub vx: f32,
    pub vy: f32,
    /// `Entity.direction` (±1; 0 leaves `spriteDirection` alone in the
    /// arms that gate on `direction == 1` / `== -1`; the unconditional
    /// writers copy it verbatim, 0 included).
    pub direction: i32,
    pub wet: bool,
    pub ai: [f32; 4],
    /// `Main.netMode` and the Old Man `ai[0] == 11` hold's pre-resolved
    /// `Main.rand.Next(20) == 0` roll (`NPC.cs:69840`).
    pub env: FrameEnv,
}

impl Default for FrameInput {
    fn default() -> Self {
        Self {
            vx: 0.0,
            vy: 0.0,
            direction: 1,
            wet: false,
            ai: [0.0; 4],
            env: FrameEnv::default(),
        }
    }
}

/// `NPC.FindFrame` (`NPC.cs:67548`) for the slice-1 kinds — one tick.
pub fn find_frame_low1(kind: FindFrameLow1Kind, s: &mut FrameState, i: &FrameInput) {
    let count = kind.frame_count();
    match kind {
        // `case 37` (`NPC.cs:69432` in the humanoid town case list,
        // `:69513-70571`): the Old Man is town-like (`townNPC = true`,
        // `:9239`), so `num57 = ExtraFramesCount[37]` = 5
        // (`NPCID.cs:4837`) — the walk band wraps at row 21 - 5 = 16
        // (rows 2..15). Not a town slime (`IsTownSlime` is 670/678-684),
        // so `num108` = 6 and `num109` = row 2; the idle snaps to row 0
        // (37 is not the 140/489 idle-row-1 pair nor the 638 idle
        // cycle); the air holds row 1 (37 is NOT in the `:70562` pin
        // list). The town `ai[0]` pose chain (`:69541-70403`) runs through
        // `humanoid_town_pose_full` with `num60` =
        // npcFrameCount[37] - AttackFrameCount[37] = 21 (`NPCID.cs:4839`),
        // `AttackTime[37]` = -1 (`NPCID.cs:4851`) and `CanTalk` true; an
        // `ai[0]` outside the chain (e.g. 0/1) falls into the C# `else if
        // (velocity.X == 0f)` / `else` tail below, exactly as here.
        FindFrameLow1Kind::OldMan => {
            let num57 = 5;
            if i.vy == 0.0 {
                // `:69528-69535` — only direction ±1 writes (37 is not a
                // town slime, so the `:69536-69539` inversion is off).
                if i.direction == 1 {
                    s.sprite_dir = 1;
                }
                if i.direction == -1 {
                    s.sprite_dir = -1;
                }
                // `:69541-70403` — the humanoid-group `ai[0]` pose chain
                // (sit/talk/attack rows; the generic walk below is only
                // reached for the unhandled `ai[0]` states).
                if let Some((row, counter)) =
                    crate::npc_findframe_mid1::humanoid_town_pose_full(
                        i.ai[0],
                        i.ai[1],
                        i.ai[2],
                        s.row,
                        s.counter as f32,
                        count,
                        0,
                        -1,
                        true,
                        &i.env,
                    )
                {
                    s.row = row;
                    s.counter = counter as f64;
                    return;
                }
                if i.vx == 0.0 {
                    // `:70404-70435` — idle row 0.
                    s.row = 0;
                    s.counter = 0.0;
                } else {
                    // `:70436-70500` — num108 = 6, num109 = row 2, the
                    // |vx| * 2 add THEN the ++; the wrap subtracts num57.
                    // C# `frameCounter` is a double: the f32 product is
                    // promoted before adding.
                    if s.row < 2 {
                        s.row = 2;
                    }
                    s.counter += (i.vx.abs() * 2.0f32) as f64;
                    s.counter += 1.0;
                    if s.counter > 6.0 {
                        s.row += 1;
                        s.counter = 0.0;
                    }
                    if s.row >= count - num57 {
                        s.row = 2;
                    }
                }
            } else {
                // `:70557-70565` — the air row 1; 37 is not in the pin
                // list, so the row stands.
                s.counter = 0.0;
                s.row = 1;
            }
        }
        // `case 43 : case 56 : case 175` (`NPC.cs:75920-75944`): the
        // man-eater chomp — the 0/1/2/1 bands over the 1..23 counter
        // (six ticks a phase). The reset is EXACT `== 23` (`:75940`) —
        // a fractional counter overshoots it, no band writes past 24
        // and the row HOLDS 1 forever; the quirk is kept verbatim (the
        // W4-d47 AngryTrapper sibling arm's identical shape).
        FindFrameLow1Kind::ManEater | FindFrameLow1Kind::Snatcher => {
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
        // `case 46 : case 47 : …` (`NPC.cs:77803-77856`, the critter hop
        // group): the grounded flip writes only on direction ±1; the
        // idle snaps to row 0 + zero counter; the walk accumulates
        // `|vx| * 1` THEN `++` (`:77834-77835`), steps at > 6 and wraps
        // at the FULL `npcFrameCount` (7); the rise pins row 4 and the
        // fall row 6, both zeroing the counter.
        FindFrameLow1Kind::Bunny | FindFrameLow1Kind::CorruptBunny => {
            if i.vy == 0.0 {
                // `:77820-77827`.
                if i.direction == 1 {
                    s.sprite_dir = 1;
                }
                if i.direction == -1 {
                    s.sprite_dir = -1;
                }
                if i.vx == 0.0 {
                    // `:77828-77833`.
                    s.row = 0;
                    s.counter = 0.0;
                } else {
                    // `:77834-77844` — C# `frameCounter` is a double: the
                    // f32 `|vx| * 1f` product is promoted before adding.
                    s.counter += (i.vx.abs() * 1.0f32) as f64;
                    s.counter += 1.0;
                    if s.counter > 6.0 {
                        s.row += 1;
                        s.counter = 0.0;
                    }
                    if s.row >= count {
                        s.row = 0;
                    }
                }
            } else if i.vy < 0.0 {
                // `:77846-77849`.
                s.counter = 0.0;
                s.row = 4;
            } else {
                // `:77851-77855` (vy > 0).
                s.counter = 0.0;
                s.row = 6;
            }
        }
        // `case 48` in the floater group (`NPC.cs:75772-75835`, shared
        // with 49/51/60/82/93/137/182/210/211/253/316/634/662/664): the
        // Harpy faces by velocity sign (0 leaves the flip alone), tilts
        // `vx * 0.1`, and steps every 5 ticks (`num296` = 5 — the
        // type-48 override at `:75821-75824`) over the FULL 6 rows
        // (`num297` — the `--` list 49/51/60/634 at `:75817-75820`
        // does not carry 48).
        // The group's dust spawns (60/634) and the 210/211
        // double-increment are other kinds'.
        FindFrameLow1Kind::Harpy => {
            // `:75800-75807`.
            if i.vx > 0.0 {
                s.sprite_dir = 1;
            }
            if i.vx < 0.0 {
                s.sprite_dir = -1;
            }
            // `:75808`.
            s.rotation = i.vx * 0.1;
            // `:75814-75833`.
            s.counter += 1.0;
            if s.counter >= 5.0 {
                s.row += 1;
                s.counter = 0.0;
            }
            if s.row >= count {
                s.row = 0;
            }
        }
        // `case 57` in the fish group (`NPC.cs:75129-75174`, shared with
        // 55/58/102/241/465/592/607): `spriteDirection = direction`
        // UNCONDITIONALLY (no ground gate), then the wet/dry split —
        // wet walks the <6/<12/<18/<24 bands over rows 0/1/2/3 and the
        // tail zeroes the counter (the row HOLDS 3); dry walks <6/<12
        // over rows 4/5 and the tail zeroes the counter (the row HOLDS
        // 5). The hold-then-restart shape is verbatim.
        FindFrameLow1Kind::CorruptGoldfish => {
            // `:75137`.
            s.sprite_dir = i.direction;
            s.counter += 1.0;
            if i.wet {
                // `:75139-75160`.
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
            } else if s.counter < 6.0 {
                // `:75162-75165`.
                s.row = 4;
            } else if s.counter < 12.0 {
                // `:75166-75169`.
                s.row = 5;
            } else {
                // `:75170-75173`.
                s.counter = 0.0;
            }
        }
        // `case 61` (`NPC.cs:74485-74505`): the Vulture faces by
        // `direction` unconditionally, tilts `vx * 0.1`, and the FULL
        // still snap (`vx == 0 && vy == 0`) pins row 0 + zero counter;
        // otherwise the 25-tick cycle (`num149 * num150` = 5 * 5) walks
        // rows 1..5 (`(counter / 5) + 1` — the +1 lifts the whole strip
        // off row 0, which belongs to the still pose).
        FindFrameLow1Kind::Vulture => {
            // `:74487-74488`.
            s.sprite_dir = i.direction;
            s.rotation = i.vx * 0.1;
            if i.vx == 0.0 && i.vy == 0.0 {
                // `:74489-74494`.
                s.row = 0;
                s.counter = 0.0;
                return;
            }
            // `:74495-74503` — num149 = 5, num150 = 5.
            s.counter += 1.0;
            if s.counter >= 25.0 {
                s.counter = 0.0;
            }
            s.row = (s.counter / 5.0) as u32 + 1;
        }
        // `case 62 : case 66` (`NPC.cs:74835-74850`): the Demon faces by
        // `direction` unconditionally and tilts `vx * 0.1`; the same
        // 25-tick cycle as the Vulture but WITHOUT the still snap and
        // WITHOUT the +1 — rows 0..4 (`counter / 5`). 66 (the Voodoo
        // Demon) is already in `npc.rs`; this arm owns 62.
        FindFrameLow1Kind::Demon => {
            // `:74838-74839`.
            s.sprite_dir = i.direction;
            s.rotation = i.vx * 0.1;
            // `:74840-74848` — num6 = 5, num7 = 5.
            s.counter += 1.0;
            if s.counter >= 25.0 {
                s.counter = 0.0;
            }
            s.row = (s.counter / 5.0) as u32;
        }
        // `case 63 : case 64 : …` (`NPC.cs:74864-74908`, the jellyfish
        // group): the `ai[1] == 1` attack gate (63/64/103/242 — NOT
        // 256) runs the >4 counter over rows 4..6 (BOTH clamps run
        // every tick: >6 wraps to 4, <4 lifts to 4) and RETURNS; the
        // normal strip walks the <6/<12/<18 bands over rows 0/1/2, the
        // tail pins row 3 and the >= 23 reset zeroes the counter.
        FindFrameLow1Kind::BlueJellyfish | FindFrameLow1Kind::PinkJellyfish => {
            if i.ai[1] == 1.0 {
                // `:74869-74886`.
                s.counter += 1.0;
                if s.counter > 4.0 {
                    s.counter = 0.0;
                    s.row += 1;
                }
                if s.row > 6 {
                    s.row = 4;
                }
                if s.row < 4 {
                    s.row = 4;
                }
                return;
            }
            // `:74887-74907`.
            s.counter += 1.0;
            if s.counter < 6.0 {
                s.row = 0;
                return;
            }
            if s.counter < 12.0 {
                s.row = 1;
                return;
            }
            if s.counter < 18.0 {
                s.row = 2;
                return;
            }
            s.row = 3;
            if s.counter >= 23.0 {
                s.counter = 0.0;
            }
        }
        // `case 67 : case 217 : case 218 : case 219`
        // (`NPC.cs:75519-75537`): the Crab's plain 6-tick strip over
        // its 8 rows; the flip rides the ground ONLY (`vy == 0` →
        // `spriteDirection = direction` unconditionally, 0 included) —
        // the air keeps animating but never flips.
        FindFrameLow1Kind::Crab => {
            // `:75523-75526`.
            if i.vy == 0.0 {
                s.sprite_dir = i.direction;
            }
            // `:75527-75536`.
            s.counter += 1.0;
            if s.counter >= 6.0 {
                s.counter = 0.0;
                s.row += 1;
                if s.row >= count {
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

    fn rows_over(kind: FindFrameLow1Kind, i: FrameInput, ticks: usize) -> Vec<u32> {
        let mut s = FrameState::default();
        let mut out = Vec::new();
        for _ in 0..ticks {
            find_frame_low1(kind, &mut s, &i);
            out.push(s.row);
        }
        out
    }

    /// The `Main.npcFrameCount` rows, counted entry-by-entry out
    /// of the `Main.cs:2047` initializer (the line/slot arithmetic in
    /// `frame_count`'s doc).
    #[test]
    fn the_slice_1_frame_counts_match_the_main_initializer() {
        let table = [
            (FindFrameLow1Kind::OldMan, 37, 21),
            (FindFrameLow1Kind::ManEater, 43, 3),
            (FindFrameLow1Kind::Bunny, 46, 7),
            (FindFrameLow1Kind::CorruptBunny, 47, 7),
            (FindFrameLow1Kind::Harpy, 48, 6),
            (FindFrameLow1Kind::Snatcher, 56, 3),
            (FindFrameLow1Kind::CorruptGoldfish, 57, 6),
            (FindFrameLow1Kind::Vulture, 61, 6),
            (FindFrameLow1Kind::Demon, 62, 5),
            (FindFrameLow1Kind::BlueJellyfish, 63, 7),
            (FindFrameLow1Kind::PinkJellyfish, 64, 7),
            (FindFrameLow1Kind::Crab, 67, 8),
        ];
        for (kind, vanilla, count) in table {
            assert_eq!(kind.vanilla_type(), vanilla, "{kind:?} id");
            assert_eq!(kind.frame_count(), count, "{kind:?} npcFrameCount");
        }
    }

    /// The Old Man's walk (`NPC.cs:70436-70500`): `|vx| * 2 + 1` = 3 a
    /// tick at vx 1, the row steps at > 6 (every 3rd tick), the band
    /// floor is row 2 and the wrap at 21 - 5 = 16 returns to 2.
    #[test]
    fn the_old_man_walk_wraps_at_sixteen_not_the_full_sheet() {
        let mut s = FrameState::default();
        let i = input(1.0, 0.0);
        let mut rows = Vec::new();
        for _ in 0..6 {
            find_frame_low1(FindFrameLow1Kind::OldMan, &mut s, &i);
            rows.push(s.row);
        }
        assert_eq!(rows, [2, 2, 3, 3, 3, 4]);
        assert_eq!(s.counter, 0.0);
        assert_eq!(s.sprite_dir, 1);
        // Row 15 + one step = 16 → the num57 wrap to 2 (`:70496-70499`).
        s.row = 15;
        s.counter = 6.0;
        find_frame_low1(FindFrameLow1Kind::OldMan, &mut s, &i);
        assert_eq!(s.row, 2);
    }

    /// The Old Man's idle row 0 + air row 1 (`NPC.cs:70404-70435`,
    /// `:70557-70565` — 37 is not in the pin list), and the direction-0
    /// no-flip gate (`:69528-69535`).
    #[test]
    fn the_old_man_idle_air_and_direction_zero() {
        let mut s = FrameState { row: 9, counter: 4.0, sprite_dir: -1, rotation: 0.0 };
        // direction 0 writes nothing (`:69528-69535`).
        let i = FrameInput { direction: 0, ..input(0.0, 0.0) };
        find_frame_low1(FindFrameLow1Kind::OldMan, &mut s, &i);
        assert_eq!((s.row, s.counter), (0, 0.0));
        assert_eq!(s.sprite_dir, -1);
        find_frame_low1(FindFrameLow1Kind::OldMan, &mut s, &i);
        assert_eq!(s.sprite_dir, -1);
        // Both air signs hold row 1.
        find_frame_low1(FindFrameLow1Kind::OldMan, &mut s, &input(0.0, -2.0));
        assert_eq!((s.row, s.counter), (1, 0.0));
        s.row = 9;
        find_frame_low1(FindFrameLow1Kind::OldMan, &mut s, &input(0.0, 2.0));
        assert_eq!(s.row, 1);
    }

    /// S12 c1182 — the Old Man's town `ai[0]` pose chain
    /// (`NPC.cs:69541-70403`, `num60` = 21 - AttackFrameCount[37] = 21):
    /// 23 walks the num60-5 / num60-4 rows (16/17), 20-22 hold the row,
    /// 2 flickers 0 <-> 20, 5 seats on 18, 7/19 blinks on 19.
    #[test]
    fn the_old_man_town_pose_zones_use_the_extra_frame_rows() {
        let pose = |ai0: f32, ai1: f32| FrameInput {
            ai: [ai0, ai1, 0.0, 0.0],
            ..input(1.0, 0.0)
        };
        // ai[0] == 23 (`:69541-69557`): `frameCounter++` then
        // `counter < 6 ? num60-5 : num60-4`.
        let mut s = FrameState::default();
        let i = pose(23.0, 6.0);
        find_frame_low1(FindFrameLow1Kind::OldMan, &mut s, &i);
        assert_eq!((s.row, s.counter), (16, 1.0));
        for _ in 0..4 {
            find_frame_low1(FindFrameLow1Kind::OldMan, &mut s, &i);
        }
        assert_eq!((s.row, s.counter), (16, 5.0));
        find_frame_low1(FindFrameLow1Kind::OldMan, &mut s, &i);
        assert_eq!((s.row, s.counter), (17, 6.0), "the 6-tick mark");
        // ai[1] < 6 forces the num60-5 row (`:69553-69556`).
        find_frame_low1(FindFrameLow1Kind::OldMan, &mut s, &pose(23.0, 5.5));
        assert_eq!((s.row, s.counter), (16, 7.0));
        // An off-band row resets to 0 and then re-enters at num60-5.
        let mut s = FrameState { row: 9, counter: 3.0, ..Default::default() };
        find_frame_low1(FindFrameLow1Kind::OldMan, &mut s, &pose(23.0, 6.0));
        assert_eq!((s.row, s.counter), (16, 0.0));
        // ai[0] 20..=22 (`:69559-69796`): type 37's switch breaks without
        // a write, so the row and counter HOLD (the walk is suppressed).
        for ai0 in [20.0, 21.0, 22.0] {
            let mut s = FrameState { row: 7, counter: 2.0, ..Default::default() };
            find_frame_low1(FindFrameLow1Kind::OldMan, &mut s, &pose(ai0, 0.0));
            assert_eq!((s.row, s.counter), (7, 2.0), "ai0 {ai0} holds");
        }
        // ai[0] == 2 (`:69797-69815`): the 0 <-> num60-1 = 20 flicker.
        let mut s = FrameState { row: 20, counter: 4.0, ..Default::default() };
        find_frame_low1(FindFrameLow1Kind::OldMan, &mut s, &pose(2.0, 0.0));
        assert_eq!((s.row, s.counter), (0, 0.0), "20 + 5 ticks -> 0");
        let mut rows = Vec::new();
        for _ in 0..40 {
            find_frame_low1(FindFrameLow1Kind::OldMan, &mut s, &pose(2.0, 0.0));
            rows.push(s.row);
        }
        assert_eq!((rows[38], rows[39], s.counter), (0, 20, 0.0), "40 ticks -> 20");
        let mut s = FrameState { row: 5, counter: 1.0, ..Default::default() };
        find_frame_low1(FindFrameLow1Kind::OldMan, &mut s, &pose(2.0, 0.0));
        assert_eq!((s.row, s.counter), (0, 0.0), "an off band resets");
        // ai[0] == 5 (`:69858-69866`): the seat row num60 - 3 = 18.
        let mut s = FrameState { row: 4, counter: 9.0, ..Default::default() };
        find_frame_low1(FindFrameLow1Kind::OldMan, &mut s, &pose(5.0, 0.0));
        assert_eq!((s.row, s.counter), (18, 0.0));
        // ai[0] == 7 / 19 (`:69900-69940`): the talk blink; the 16-tick
        // mark only emotes (`num71` stays 0), the next tick is the
        // on-phase num60 - 2 = 19 row (`17 % 16 < 8`).
        let mut s = FrameState { row: 0, counter: 15.0, ..Default::default() };
        find_frame_low1(FindFrameLow1Kind::OldMan, &mut s, &pose(19.0, 0.0));
        assert_eq!((s.row, s.counter), (0, 16.0), "the 16-tick mark");
        find_frame_low1(FindFrameLow1Kind::OldMan, &mut s, &pose(19.0, 0.0));
        assert_eq!((s.row, s.counter), (19, 17.0), "the on-phase row");
    }

    /// The man-eater chomp (`NPC.cs:75923-75943`): the 0/1/2/1 bands at
    /// the 6/12/18/24 counter marks, the EXACT == 23 reset — the 24th
    /// tick restarts at row 0. The Snatcher rides the identical arm.
    #[test]
    fn the_man_eater_chomp_cycles_0_1_2_1_over_23_ticks() {
        for kind in [FindFrameLow1Kind::ManEater, FindFrameLow1Kind::Snatcher] {
            let rows = rows_over(kind, input(0.0, 0.0), 24);
            assert_eq!(
                rows,
                [0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 2, 1, 1, 1, 1, 1, 1, 0]
            );
        }
    }

    /// The == 23 reset quirk (`NPC.cs:75940`): a fractional counter
    /// overshoots the exact reset, no band writes past 24 and the row
    /// HOLDS 1 forever — kept verbatim (the W4-d47 trapper precedent).
    #[test]
    fn the_man_eater_fractional_counter_holds_row_one_forever() {
        let mut s = FrameState { row: 1, counter: 22.5, sprite_dir: 1, rotation: 0.0 };
        let i = input(0.0, 0.0);
        find_frame_low1(FindFrameLow1Kind::ManEater, &mut s, &i);
        assert_eq!((s.row, s.counter), (1, 23.5));
        find_frame_low1(FindFrameLow1Kind::ManEater, &mut s, &i);
        assert_eq!((s.row, s.counter), (1, 24.5));
        find_frame_low1(FindFrameLow1Kind::ManEater, &mut s, &i);
        assert_eq!(s.row, 1);
    }

    /// The bunny hop (`NPC.cs:77828-77844`): idle row 0, the |vx| + 1
    /// walk (2 a tick at vx 1, steps every 4th tick), the wrap at the
    /// FULL 7 rows, and the rise/fall pins 4/6 (`:77846-77855`).
    #[test]
    fn the_bunny_hop_walks_wraps_at_seven_and_pins_the_air_rows() {
        for kind in [FindFrameLow1Kind::Bunny, FindFrameLow1Kind::CorruptBunny] {
            let mut s = FrameState::default();
            let i = input(1.0, 0.0);
            let mut rows = Vec::new();
            for _ in 0..8 {
                find_frame_low1(kind, &mut s, &i);
                rows.push(s.row);
            }
            assert_eq!(rows, [0, 0, 0, 1, 1, 1, 1, 2]);
            // Row 6 + one step = 7 → the full-count wrap to 0.
            s.row = 6;
            s.counter = 6.0;
            find_frame_low1(kind, &mut s, &i);
            assert_eq!(s.row, 0);
            // The air pins.
            find_frame_low1(kind, &mut s, &input(1.0, -1.0));
            assert_eq!((s.row, s.counter), (4, 0.0));
            find_frame_low1(kind, &mut s, &input(1.0, 1.0));
            assert_eq!((s.row, s.counter), (6, 0.0));
            // The idle snap.
            find_frame_low1(kind, &mut s, &input(0.0, 0.0));
            assert_eq!((s.row, s.counter), (0, 0.0));
        }
    }

    /// The Harpy's floater strip (`NPC.cs:75800-75833`): the velocity
    /// flip (0 leaves it alone), the vx * 0.1 tilt, the 5-tick step over
    /// the FULL 6 rows (48 is not in the num292-- list).
    #[test]
    fn the_harpy_flaps_every_five_ticks_over_six_rows() {
        let mut s = FrameState::default();
        let i = input(2.0, 0.0);
        let mut rows = Vec::new();
        for _ in 0..10 {
            find_frame_low1(FindFrameLow1Kind::Harpy, &mut s, &i);
            rows.push(s.row);
        }
        assert_eq!(rows, [0, 0, 0, 0, 1, 1, 1, 1, 1, 2]);
        assert_eq!(s.sprite_dir, 1);
        assert_eq!(s.rotation, 0.2);
        // Row 5 + one step = 6 → the wrap to 0.
        s.row = 5;
        s.counter = 4.0;
        find_frame_low1(FindFrameLow1Kind::Harpy, &mut s, &i);
        assert_eq!(s.row, 0);
        // vx 0: no flip write, the tilt zeroes.
        s.sprite_dir = -1;
        find_frame_low1(FindFrameLow1Kind::Harpy, &mut s, &input(0.0, 0.0));
        assert_eq!(s.sprite_dir, -1);
        assert_eq!(s.rotation, 0.0);
    }

    /// The Corrupt Goldfish's fish strip (`NPC.cs:75137-75173`): the
    /// unconditional flip (direction 0 included), the wet 0/1/2/3 bands
    /// with the row-3 hold at the >= 24 tail, the dry 4/5 bands with the
    /// row-5 hold at the >= 12 tail.
    #[test]
    fn the_corrupt_goldfish_wet_and_dry_bands_hold_then_restart() {
        let mut s = FrameState::default();
        let wet = FrameInput { wet: true, direction: -1, ..input(0.0, 0.0) };
        let mut rows = Vec::new();
        for _ in 0..25 {
            find_frame_low1(FindFrameLow1Kind::CorruptGoldfish, &mut s, &wet);
            rows.push(s.row);
        }
        // ticks 1-5 row 0, 6-11 row 1, 12-17 row 2, 18-23 row 3,
        // tick 24 (counter 24) zeroes the counter and HOLDS row 3,
        // tick 25 restarts at row 0.
        assert_eq!(&rows[..6], &[0, 0, 0, 0, 0, 1]);
        assert_eq!(&rows[10..12], &[1, 2]);
        assert_eq!(&rows[16..18], &[2, 3]);
        assert_eq!(&rows[22..25], &[3, 3, 0]);
        assert_eq!(s.sprite_dir, -1);
        // Dry: rows 4/5, the tail holds 5.
        let mut s = FrameState::default();
        let dry = FrameInput { direction: 0, ..input(0.0, 0.0) };
        let mut rows = Vec::new();
        for _ in 0..13 {
            find_frame_low1(FindFrameLow1Kind::CorruptGoldfish, &mut s, &dry);
            rows.push(s.row);
        }
        assert_eq!(rows, [4, 4, 4, 4, 4, 5, 5, 5, 5, 5, 5, 5, 4]);
        // direction 0 IS written (the unconditional flip).
        assert_eq!(s.sprite_dir, 0);
    }

    /// The Vulture (`NPC.cs:74487-74503`): the still snap pins row 0;
    /// the moving 25-tick cycle walks rows 1..5 (the +1 offset), the
    /// tilt rides vx * 0.1 and the flip copies direction verbatim.
    #[test]
    fn the_vulture_still_snap_and_the_plus_one_flap_cycle() {
        let mut s = FrameState { row: 3, counter: 9.0, sprite_dir: 1, rotation: 0.5 };
        find_frame_low1(FindFrameLow1Kind::Vulture, &mut s, &input(0.0, 0.0));
        assert_eq!((s.row, s.counter), (0, 0.0));
        // Moving (vy only still counts — the snap needs BOTH zero).
        let i = input(0.0, 1.0);
        let mut rows = Vec::new();
        for _ in 0..25 {
            find_frame_low1(FindFrameLow1Kind::Vulture, &mut s, &i);
            rows.push(s.row);
        }
        assert_eq!(&rows[..5], &[1, 1, 1, 1, 2]);
        assert_eq!(&rows[5..10], &[2, 2, 2, 2, 3]);
        assert_eq!(&rows[20..25], &[5, 5, 5, 5, 1]);
        let tilt = input(-2.0, 0.0);
        find_frame_low1(FindFrameLow1Kind::Vulture, &mut s, &tilt);
        assert_eq!(s.rotation, -0.2);
    }

    /// The Demon (`NPC.cs:74838-74848`): the same 25-tick cycle WITHOUT
    /// the still snap and WITHOUT the +1 — rows 0..4; the still tick
    /// keeps cycling (row 1 on the first tick).
    #[test]
    fn the_demon_cycle_starts_at_row_zero_and_never_still_snaps() {
        let rows = rows_over(FindFrameLow1Kind::Demon, input(0.0, 0.0), 25);
        assert_eq!(&rows[..5], &[0, 0, 0, 0, 1]);
        assert_eq!(&rows[5..10], &[1, 1, 1, 1, 2]);
        assert_eq!(&rows[20..25], &[4, 4, 4, 4, 0]);
    }

    /// The jellyfish normal strip (`NPC.cs:74887-74907`): the
    /// 0/1/2/3 bands at 6/12/18, the >= 23 reset — row 3 holds ticks
    /// 18-23 then the cycle restarts.
    #[test]
    fn the_jellyfish_normal_strip_bands_and_the_23_reset() {
        for kind in [FindFrameLow1Kind::BlueJellyfish, FindFrameLow1Kind::PinkJellyfish] {
            let rows = rows_over(kind, input(0.0, 0.0), 24);
            assert_eq!(&rows[..6], &[0, 0, 0, 0, 0, 1]);
            assert_eq!(&rows[10..12], &[1, 2]);
            assert_eq!(&rows[17..24], &[3, 3, 3, 3, 3, 3, 0]);
        }
    }

    /// The jellyfish attack gate (`NPC.cs:74869-74886`): ai[1] == 1
    /// lifts any row into the 4..6 band (the <4 clamp), the >4 counter
    /// steps every 5 ticks, the >6 wrap returns to 4, and the arm
    /// RETURNS before the normal strip.
    #[test]
    fn the_jellyfish_attack_gate_clamps_into_the_four_to_six_band() {
        let mut s = FrameState { row: 0, counter: 0.0, sprite_dir: 1, rotation: 0.0 };
        let attack = FrameInput { ai: [0.0, 1.0, 0.0, 0.0], ..input(0.0, 0.0) };
        find_frame_low1(FindFrameLow1Kind::BlueJellyfish, &mut s, &attack);
        assert_eq!(s.row, 4);
        let mut rows = Vec::new();
        for _ in 0..15 {
            find_frame_low1(FindFrameLow1Kind::BlueJellyfish, &mut s, &attack);
            rows.push(s.row);
        }
        assert_eq!(rows, [4, 4, 4, 5, 5, 5, 5, 5, 6, 6, 6, 6, 6, 4, 4]);
        // The gate's return keeps the normal strip untouched: the
        // counter never enters the <6/<12/<18 bands while attacking.
        assert!(s.counter <= 4.0);
    }

    /// The Crab (`NPC.cs:75523-75536`): the plain 6-tick strip over 8
    /// rows; the flip rides the ground only — the air keeps stepping
    /// but leaves spriteDirection alone (direction 0 on the ground IS
    /// written).
    #[test]
    fn the_crab_six_tick_strip_and_the_grounded_only_flip() {
        let mut s = FrameState::default();
        let ground = FrameInput { direction: -1, ..input(1.0, 0.0) };
        let mut rows = Vec::new();
        for _ in 0..12 {
            find_frame_low1(FindFrameLow1Kind::Crab, &mut s, &ground);
            rows.push(s.row);
        }
        assert_eq!(rows, [0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 2]);
        assert_eq!(s.sprite_dir, -1);
        // Row 7 + one step = 8 → the wrap to 0.
        s.row = 7;
        s.counter = 5.0;
        find_frame_low1(FindFrameLow1Kind::Crab, &mut s, &ground);
        assert_eq!(s.row, 0);
        // The air: the strip steps, the flip does NOT fire.
        let air = FrameInput { direction: 1, ..input(1.0, 1.0) };
        s.counter = 5.0;
        find_frame_low1(FindFrameLow1Kind::Crab, &mut s, &air);
        assert_eq!(s.row, 1);
        assert_eq!(s.sprite_dir, -1);
    }

    /// Audit 4 c12239 — the walk accumulator is the C# `double frameCounter`
    /// (`NPC.cs:6499`, `:70467-70468`, `:77834-77835`): at fractional `|vx|`
    /// the f32 product is promoted to f64 before adding, so the `> 6` step
    /// lands one tick earlier than an f32 sum would.
    #[test]
    fn the_old_man_and_bunny_walk_counters_are_double_like_the_csharp() {
        // Old Man: |0.1f| * 2f = 0.2f (promoted) + 1 -> 6.000000015 on
        // tick 5 (> 6 -> row 3); an f32 sum is exactly 6.0 until tick 6.
        let mut s = FrameState::default();
        let i = input(0.1, 0.0);
        for _ in 0..5 {
            find_frame_low1(FindFrameLow1Kind::OldMan, &mut s, &i);
        }
        assert_eq!(s.row, 3);
        // Bunny: |0.2f| + 1 -> 6.000000015 on tick 5 (> 6 -> row 1).
        let mut s = FrameState::default();
        let i = input(0.2, 0.0);
        for _ in 0..5 {
            find_frame_low1(FindFrameLow1Kind::Bunny, &mut s, &i);
        }
        assert_eq!(s.row, 1);
    }

    /// Audit 4 c12236/c12238 — the Old Man's `ai[0] == 11` hold reset
    /// (`NPC.cs:69840`: `frameCounter >= 100.0 && Main.rand.Next(20) == 0`)
    /// reads `env.rand_next20_zero`; without the roll the row holds.
    #[test]
    fn the_old_man_ai0_11_reset_reads_the_frame_env() {
        let pose = |env| FrameInput {
            ai: [11.0, 0.0, 0.0, 0.0],
            env,
            ..input(0.0, 0.0)
        };
        let mut s = FrameState { row: 20, counter: 99.0, ..Default::default() };
        find_frame_low1(FindFrameLow1Kind::OldMan, &mut s, &pose(FrameEnv::default()));
        assert_eq!((s.row, s.counter), (20, 100.0));
        let mut s = FrameState { row: 20, counter: 99.0, ..Default::default() };
        let roll = FrameEnv { net_mode: 0, rand_next20_zero: true };
        find_frame_low1(FindFrameLow1Kind::OldMan, &mut s, &pose(roll));
        assert_eq!((s.row, s.counter), (0, 0.0));
    }

    /// Audit 4 c12237 — the Old Man's `ai[0] == 12` shooting pose passes
    /// the real `ai[2]` to `GetShootingFrame` (`NPC.cs:70058`), so a
    /// non-zero `ai[2]` picks the `num60 + n` rows (not `num60 - 4`).
    #[test]
    fn the_old_man_ai0_12_uses_ai2_for_the_shooting_frame() {
        let pose = |ai2: f32| FrameInput {
            ai: [12.0, 0.0, ai2, 0.0],
            ..input(0.0, 0.0)
        };
        let mut s = FrameState::default();
        find_frame_low1(FindFrameLow1Kind::OldMan, &mut s, &pose(0.0));
        assert_eq!(s.row, 17);
        let mut s = FrameState::default();
        find_frame_low1(FindFrameLow1Kind::OldMan, &mut s, &pose(0.2));
        assert_eq!(s.row, 23);
        let mut s = FrameState::default();
        find_frame_low1(FindFrameLow1Kind::OldMan, &mut s, &pose(0.4));
        assert_eq!(s.row, 24);
    }
}
