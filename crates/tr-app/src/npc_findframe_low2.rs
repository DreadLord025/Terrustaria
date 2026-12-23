//! W4-d45 — FindFrame low-band slice 2: the SECOND 12 missing case ids
//! of `NPC.FindFrame` (`NPC.cs:67548-78323`) in the low band, counted
//! off the wave census (`ff_missing` — every C# top-level case id whose
//! port has no arm: the `npc.rs::find_frame` match kinds mapped through
//! the bestiary net ids + the wave-A/wave-B module rosters, diffed
//! against the 602 top-level `case` labels of the C# switch). Slice 1
//! (`task/W4-d44-findframe-low-1`, `npc_findframe_low1.rs`) owns the
//! FIRST 12 (37/43/46/47/48/56/57/61/62/63/64/67); THIS module owns
//! **69/73/74/83/84/93/94/101/102/103/116/120** — the Antlion, the
//! Goblin Scout, the Bird, the Cursed Hammer / Enchanted Sword pair,
//! the Giant Bat, the Corruptor, the Clinger, the Angler Fish, the
//! Green Jellyfish, The Hungry II and the Chaos Elemental
//! (`ID/NPCID.cs:11209-11311`). Landed in two 6-kind batches
//! (69/73/74/83/84/93, then 94/101/102/103/116/120).
//!
//! Shape: the kinds ARE in `NpcKind` (the roster waves landed) and are
//! dispatched live from `npc.rs::find_frame_inner` (its 12 `NpcKind` arms),
//! which routes each of these `NpcKind`s to `Npc::find_frame_wave_low2`
//! (the copy-in/copy-out bridge in `npc.rs`). The frame
//! machines stay pure functions over a small [`FrameState`]/
//! [`FrameInput`] pair — the `npc_findframe_a.rs` / `npc_findframe_b.rs`
//! (S1-D-3 waves A/B) / `npc_findframe_mid1.rs` (W4-d46) precedent. The
//! `cs_id`-keyed [`find_frame_kind_for_cs_id`] is the vanilla-id seam
//! only: it has no production caller (the live bridge keys on `NpcKind`,
//! not `cs_id`; only this module's tests call it). No arm draws
//! `Main.rand` (the floater group's dust spawns are types 60/634's, not
//! the Giant Bat's), so the wiring cannot move a stream.
//!
//! Row convention: the port tracks frame ROW indices, not pixels — the
//! C#'s `num` (the sheet height / `Main.npcFrameCount[type]`,
//! `NPC.cs:67558`) cancels out of every comparison, exactly as in
//! `npc.rs::find_frame`'s existing arms. The per-kind row counts are
//! `Main.npcFrameCount` (`Main.cs:2047-2119`'s 697-entry initializer), counted
//! entry-by-entry in [`FindFrameLow2Kind::frame_count`] and cross-checked
//! against the port's own `render/entities.rs::NPC_FRAME_COUNT` table.
//!
//! Deliberate skips (recorded in docs/ANALYSIS.md "W4-d45 FindFrame
//! low-band slice 2"):
//! * the humanoid town group's `ai[0]` sit/talk/attack pose zones
//!   (`NPC.cs:69541-70398`) — the port's fighter machines do not model
//!   them (the `npc_findframe_b.rs::humanoid_fighter_frame` precedent);
//!   the 73/120 fighters' turn counter leaves `ai[0]` at 0/1
//!   (`NPC.cs:58059-58075`). Both are aiStyle-3 fighters with NO
//!   `townNPC` row (`NPC.cs:9772-9786`/`:10493-10505`), so
//!   `num57 = ExtraFramesCount` never applies (`isLikeATownNPC` is
//!   `townNPC || type == 453`, `:6887-6897`); the 120's `:70562`
//!   air-pin-0 membership IS carried;
//! * the floater group's type-60 flame dust (`:75788-75792`), the
//!   type-634 `Main.rand.Next(10)` dust (`:75793-75798`), the 210/211
//!   double-increment + 0.2 tilt (`:75809-75813`) and the
//!   49/51/60/634 `num292--` list (`:75817-75820`) — other members',
//!   the Giant Bat is a plain 6-tick full-count member;
//! * the bird / enchanted-weapon / fish / jellyfish groups' other
//!   members (297/298/442; 179; 55/57/58/241/465/592/607 — 55/58 are
//!   already in `npc.rs`; 63/64/242/256 — 63/64 are d44's) — the
//!   shared arms are ported for this slice's members only (the d44
//!   slice-1 precedent);
//! * the disabled profile-texture block (`NPC.cs:69516`, `if (false &&
//!   …)`) — dead in the C# itself.

// The `#![allow(dead_code)]` covers the vanilla-id/`cs_id` seam
// ([`find_frame_kind_for_cs_id`], no production caller — the live bridge
// keys on `NpcKind`) and [`FindFrameLow2Kind::vanilla_type`], which only
// the witnesses call.
#![allow(dead_code)]

/// The slice-2 kinds, keyed by their VANILLA `NPC.type`
/// (`ID/NPCID.cs`'s `public const short` rows).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FindFrameLow2Kind {
    /// `NPCID.Antlion` = 69 (`NPCID.cs:11209`) — `case 69`.
    Antlion,
    /// `NPCID.GoblinScout` = 73 (`NPCID.cs:11217`) — `case 73` (the
    /// humanoid town case list, the aiStyle-3 fighter path).
    GoblinScout,
    /// `NPCID.Bird` = 74 (`NPCID.cs:11219`) — `case 74` (the
    /// 297/298/442 critter-flap group).
    Bird,
    /// `NPCID.CursedHammer` = 83 (`NPCID.cs:11237`) — `case 83` (the
    /// 84/179 enchanted-weapon spin group).
    CursedHammer,
    /// `NPCID.EnchantedSword` = 84 (`NPCID.cs:11239`) — `case 84`.
    EnchantedSword,
    /// `NPCID.GiantBat` = 93 (`NPCID.cs:11257`) — `case 93` (the
    /// floater group, the plain 6-tick member).
    GiantBat,
    /// `NPCID.Corruptor` = 94 (`NPCID.cs:11259`) — `case 94`.
    Corruptor,
    /// `NPCID.Clinger` = 101 (`NPCID.cs:11273`) — `case 101`.
    Clinger,
    /// `NPCID.AnglerFish` = 102 (`NPCID.cs:11275`) — `case 102` (the
    /// 55/57/58 fish group).
    AnglerFish,
    /// `NPCID.GreenJellyfish` = 103 (`NPCID.cs:11277`) — `case 103`
    /// (the 63/64/242/256 jellyfish group, an `ai[1]` attack member).
    GreenJellyfish,
    /// `NPCID.TheHungryII` = 116 (`NPCID.cs:11303`) — `case 116`.
    TheHungryII,
    /// `NPCID.ChaosElemental` = 120 (`NPCID.cs:11311`) — `case 120`
    /// (the humanoid town case list, the `:70562` air-pin-0 member).
    ChaosElemental,
}

impl FindFrameLow2Kind {
    /// The vanilla `NPC.type` (`ID/NPCID.cs`'s const rows).
    pub fn vanilla_type(self) -> i16 {
        match self {
            Self::Antlion => 69,
            Self::GoblinScout => 73,
            Self::Bird => 74,
            Self::CursedHammer => 83,
            Self::EnchantedSword => 84,
            Self::GiantBat => 93,
            Self::Corruptor => 94,
            Self::Clinger => 101,
            Self::AnglerFish => 102,
            Self::GreenJellyfish => 103,
            Self::TheHungryII => 116,
            Self::ChaosElemental => 120,
        }
    }

    /// `Main.npcFrameCount[type]` — the row counts counted entry-by-entry
    /// out of the 697-entry initializer (`Main.cs:2047-2119`; entry
    /// `type` sits on line `2049 + type / 10`, slot `type % 10`),
    /// cross-checked against `render/entities.rs::NPC_FRAME_COUNT`.
    pub fn frame_count(self) -> u32 {
        match self {
            // Main.cs:2055 (entries 60-69): 69 = 5.
            Self::Antlion => 5,
            // Main.cs:2056 (entries 70-79): 73 = 16, 74 = 5.
            Self::GoblinScout => 16,
            Self::Bird => 5,
            // Main.cs:2057 (entries 80-89): 83/84 = 6.
            Self::CursedHammer => 6,
            Self::EnchantedSword => 6,
            // Main.cs:2058 (entries 90-99): 93 = 4, 94 = 3.
            Self::GiantBat => 4,
            Self::Corruptor => 3,
            // Main.cs:2059 (entries 100-109): 101 = 5, 102 = 6,
            // 103 = 7.
            Self::Clinger => 5,
            Self::AnglerFish => 6,
            Self::GreenJellyfish => 7,
            // Main.cs:2060 (entries 110-119): 116 = 6.
            Self::TheHungryII => 6,
            // Main.cs:2061 (entries 120-129): 120 = 15.
            Self::ChaosElemental => 15,
        }
    }
}

/// The `cs_id`-keyed vanilla-id seam (the W4-d46 mid-1 precedent): map a
/// kind's vanilla `NPC.type` onto its slice-2 machine. There is no
/// production caller — the live bridge (`Npc::find_frame_wave_low2`)
/// keys on `NpcKind`, not `cs_id` — so only the
/// tests exercise this map.
pub fn find_frame_kind_for_cs_id(cs_id: u16) -> Option<FindFrameLow2Kind> {
    match cs_id {
        69 => Some(FindFrameLow2Kind::Antlion),
        73 => Some(FindFrameLow2Kind::GoblinScout),
        74 => Some(FindFrameLow2Kind::Bird),
        83 => Some(FindFrameLow2Kind::CursedHammer),
        84 => Some(FindFrameLow2Kind::EnchantedSword),
        93 => Some(FindFrameLow2Kind::GiantBat),
        94 => Some(FindFrameLow2Kind::Corruptor),
        101 => Some(FindFrameLow2Kind::Clinger),
        102 => Some(FindFrameLow2Kind::AnglerFish),
        103 => Some(FindFrameLow2Kind::GreenJellyfish),
        116 => Some(FindFrameLow2Kind::TheHungryII),
        120 => Some(FindFrameLow2Kind::ChaosElemental),
        _ => None,
    }
}

/// The `NPC` fields `FindFrame` reads/writes for these arms:
/// `frame.Y / num` (the row), `frameCounter`, `spriteDirection`,
/// `rotation`. The wiring step copies them to/from `Npc`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameState {
    /// `frame.Y / num` — the sheet row.
    pub row: u32,
    /// `NPC.frameCounter` (C# `double`).
    pub counter: f64,
    /// `NPC.spriteDirection` (±1).
    pub sprite_dir: i32,
    /// `NPC.rotation` — only the tilt arms (74/93/116) write it.
    pub rotation: f32,
}

/// The per-tick inputs the arms read: `velocity`, `direction`, `wet` and
/// the `ai` slots (the Antlion's `ai[0]` dig gate, the enchanted
/// weapons' `ai[0] == 2` spin gate and the Green Jellyfish's `ai[1]`
/// attack gate read them; the Angler Fish reads `wet`). `ai_action` is
/// not carried — none of these kinds reads the `num2` motion class
/// (`NPC.cs:67560-67575`) in its arm.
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
}

impl Default for FrameInput {
    fn default() -> Self {
        Self { vx: 0.0, vy: 0.0, direction: 1, wet: false, ai: [0.0; 4] }
    }
}

/// `NPC.FindFrame` (`NPC.cs:67548`) for the slice-2 kinds — one tick.
pub fn find_frame_low2(kind: FindFrameLow2Kind, s: &mut FrameState, i: &FrameInput) {
    let count = kind.frame_count();
    match kind {
        // `case 69` (`NPC.cs:75239-75258`): the Antlion walks rows
        // 0..count-2 on a 6-tick clock while `ai[0] < 190` (the wrap
        // is INSIDE the step: the row never reaches count-1 through
        // it); `ai[0] >= 190` (the buried pose) pins the LAST row
        // (count-1) and zeroes the counter. No flip/tilt writes.
        FindFrameLow2Kind::Antlion => {
            if i.ai[0] < 190.0 {
                // `:75242-75251`.
                s.counter += 1.0;
                if s.counter >= 6.0 {
                    s.counter = 0.0;
                    s.row += 1;
                    if s.row >= count - 1 {
                        s.row = 0;
                    }
                }
            } else {
                // `:75255-75256`.
                s.counter = 0.0;
                s.row = count - 1;
            }
        }
        // `case 73` (`NPC.cs:69436` in the humanoid town case list,
        // `:69513-70570`): the Goblin Scout is an aiStyle-3 fighter
        // (`:9777`) with NO `townNPC` row, so `num57` = 0 — the walk
        // band wraps at the FULL 16 rows; the idle snaps to row 0
        // (73 is not the 140/489 idle-row-1 pair nor the 638 cycle);
        // the air holds row 1 (73 is NOT in the `:70562` pin list).
        FindFrameLow2Kind::GoblinScout => {
            humanoid_fighter_low2(s, i, count, false);
        }
        // `case 74 : case 297 : case 298 : case 442`
        // (`NPC.cs:74576-74601`): the Bird flips by `direction`
        // unconditionally, tilts `vx * 0.1`; the FULL still snap
        // (`vx == 0 && vy == 0`) pins row 4 (`num * 4`) + zero
        // counter; otherwise the 4-tick cycle walks rows
        // 0..count-2 (the wrap bound is `count - 1`, so the still
        // row 4 is never reached through the cycle).
        FindFrameLow2Kind::Bird => {
            // `:74581-74582`.
            s.sprite_dir = i.direction;
            s.rotation = i.vx * 0.1;
            if i.vx == 0.0 && i.vy == 0.0 {
                // `:74583-74588`.
                s.row = 4;
                s.counter = 0.0;
                return;
            }
            // `:74589-74599` — num124 = count - 1.
            s.counter += 1.0;
            if s.counter >= 4.0 {
                s.row += 1;
                s.counter = 0.0;
            }
            if s.row >= count - 1 {
                s.row = 0;
            }
        }
        // `case 83 : case 84 : case 179` (`NPC.cs:75570-75589`): the
        // enchanted weapons spin on a 4-tick clock over the FULL
        // count (the wrap is INSIDE the step); `ai[0] == 2` pins
        // row 0 + zero counter. No flip/tilt writes.
        FindFrameLow2Kind::CursedHammer | FindFrameLow2Kind::EnchantedSword => {
            if i.ai[0] == 2.0 {
                // `:75573-75578`.
                s.counter = 0.0;
                s.row = 0;
                return;
            }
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
        // `case 93` in the floater group (`NPC.cs:75772-75835`,
        // shared with 48/49/51/60/82/137/182/210/211/253/316/634/
        // 662/664): the Giant Bat faces by velocity sign (0 leaves
        // the flip alone), tilts `vx * 0.1`, and steps every 6 ticks
        // (`num291` = 6 — the type-48 override does not carry 93)
        // over the FULL 4 rows (the `num292--` list 49/51/60/634
        // does not carry 93). The group's dust spawns (60/634) and
        // the 210/211 double-increment are other kinds'.
        FindFrameLow2Kind::GiantBat => {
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
            if s.counter >= 6.0 {
                s.row += 1;
                s.counter = 0.0;
            }
            if s.row >= count {
                s.row = 0;
            }
        }
        // `case 94` (`NPC.cs:77895-77917`): the Corruptor's spit cycle
        // — the <6/<12/<18 bands over rows 0/1/2, the tail pins row 1
        // (NOT the jellyfish group's row 3) and the >= 23 reset zeroes
        // the counter. No flip/tilt writes.
        FindFrameLow2Kind::Corruptor => {
            // `:77896-77911`.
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
            // `:77912-77916`.
            s.row = 1;
            if s.counter >= 23.0 {
                s.counter = 0.0;
            }
        }
        // `case 101` (`NPC.cs:75968-75979`): the Clinger's wall-crawl
        // strip steps TWO rows per >6 counter and the clamp is
        // `> num * 2` AFTER the add — from row 2 the add lands 4 and
        // the clamp resets to 0, so the cycle shows only rows 0/2
        // (rows 1/3/4 are unreachable through it). Verbatim quirk.
        FindFrameLow2Kind::Clinger => {
            // `:75969-75974`.
            s.counter += 1.0;
            if s.counter > 6.0 {
                s.row += 2;
                s.counter = 0.0;
            }
            // `:75975-75978`.
            if s.row > 2 {
                s.row = 0;
            }
        }
        // `case 102` in the fish group (`NPC.cs:75129-75174`, shared
        // with 55/57/58/241/465/592/607): `spriteDirection = direction`
        // UNCONDITIONALLY (no ground gate), then the wet/dry split —
        // wet walks the <6/<12/<18/<24 bands over rows 0/1/2/3 and the
        // tail zeroes the counter (the row HOLDS 3); dry walks <6/<12
        // over rows 4/5 and the tail zeroes the counter (the row HOLDS
        // 5). The d44 CorruptGoldfish's identical arm.
        FindFrameLow2Kind::AnglerFish => {
            // `:75137`.
            s.sprite_dir = i.direction;
            s.counter += 1.0;
            if i.wet {
                // `:75141-75160`.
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
        // `case 103` in the jellyfish group (`NPC.cs:74864-74908`,
        // shared with 63/64/242/256): the `ai[1] == 1` attack gate
        // (63/64/103/242 — NOT 256) runs the >4 counter over rows 4..6
        // (BOTH clamps run every tick: >6 wraps to 4, <4 lifts to 4)
        // and RETURNS before the normal strip; the normal strip walks
        // the <6/<12/<18 bands over rows 0/1/2, the tail pins row 3
        // and the >= 23 reset zeroes the counter. The d44 jellyfish
        // pair's identical arm — 103 IS an attack-gate member.
        FindFrameLow2Kind::GreenJellyfish => {
            if i.ai[1] == 1.0 {
                // `:74869-74885`.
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
        // `case 116` (`NPC.cs:75039-75060`): The Hungry II aims by
        // velocity — vx > 0 faces +1 with `rotation = atan2(vy, vx)`;
        // vx < 0 faces -1 with `atan2 + 3.14f` (the LITERAL, not PI —
        // the wave-A demon-eye precedent); vx == 0 writes NEITHER.
        // The 5-tick strip walks the FULL 6 rows.
        FindFrameLow2Kind::TheHungryII => {
            // `:75040-75049`.
            if i.vx > 0.0 {
                s.sprite_dir = 1;
                s.rotation = (i.vy as f64).atan2(i.vx as f64) as f32;
            }
            if i.vx < 0.0 {
                s.sprite_dir = -1;
                // The original adds the literal `3.14f`, not PI.
                s.rotation = ((i.vy as f64).atan2(i.vx as f64) as f32) + 3.14;
            }
            // `:75050-75059`.
            s.counter += 1.0;
            if s.counter >= 5.0 {
                s.row += 1;
                s.counter = 0.0;
            }
            if s.row >= count {
                s.row = 0;
            }
        }
        // `case 120` (`NPC.cs:69444` in the humanoid town case list,
        // `:69513-70570`): the Chaos Elemental is an aiStyle-3
        // fighter (`:10497`) with NO `townNPC` row, so `num57` = 0 —
        // the walk band wraps at the FULL 15 rows; the idle snaps to
        // row 0; the air row 1 is OVERWRITTEN to row 0 by the
        // `:70562` pin list (120 IS a member — the wave-B
        // AngryBones' identical tail).
        FindFrameLow2Kind::ChaosElemental => {
            humanoid_fighter_low2(s, i, count, true);
        }
    }
}

/// Delegates the humanoid-group fighter walk (`NPC.cs:69513-70570`) for
/// this slice's non-town members (73/120) to the wave-B keep-one helper
/// `npc_findframe_b.rs::humanoid_fighter_frame` (`idle_row1 = false`:
/// row 0; neither member is the 140/489 idle-row-1 pair; `num57` = 0;
/// the 120's `:70562-70565` pin-0 tail rides `air_row0`). The town
/// `ai[0]` pose zones (`NPC.cs:69541-70398`) are unreachable for these
/// aiStyle-3 fighters (`NPC.cs:58059-58075`) and are not carried.
/// Re-seeds the f64 `counter` (`NPC.frameCounter` is a C# `double`).
fn humanoid_fighter_low2(s: &mut FrameState, i: &FrameInput, count: u32, air_row0: bool) {
    let bi = crate::npc_findframe_b::FrameInput {
        vx: i.vx,
        vy: i.vy,
        direction: i.direction,
        wet: i.wet,
        ai: i.ai,
    };
    let mut bs = crate::npc_findframe_b::FrameState {
        row: s.row,
        counter: s.counter,
        sprite_dir: s.sprite_dir,
        rotation: s.rotation,
    };
    crate::npc_findframe_b::humanoid_fighter_frame(&mut bs, &bi, count, air_row0, false);
    s.row = bs.row;
    s.counter = bs.counter;
    s.sprite_dir = bs.sprite_dir;
    s.rotation = bs.rotation;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(vx: f32, vy: f32) -> FrameInput {
        FrameInput { vx, vy, ..Default::default() }
    }

    fn rows_over(kind: FindFrameLow2Kind, i: FrameInput, ticks: usize) -> Vec<u32> {
        let mut s = FrameState::default();
        let mut out = Vec::new();
        for _ in 0..ticks {
            find_frame_low2(kind, &mut s, &i);
            out.push(s.row);
        }
        out
    }

    /// The batch-1 `Main.npcFrameCount` rows, counted entry-by-entry
    /// out of the `Main.cs:2047-2119` initializer (the line/slot arithmetic
    /// in `frame_count`'s doc).
    #[test]
    fn the_batch_1_frame_counts_match_the_main_initializer() {
        let table = [
            (FindFrameLow2Kind::Antlion, 69, 5),
            (FindFrameLow2Kind::GoblinScout, 73, 16),
            (FindFrameLow2Kind::Bird, 74, 5),
            (FindFrameLow2Kind::CursedHammer, 83, 6),
            (FindFrameLow2Kind::EnchantedSword, 84, 6),
            (FindFrameLow2Kind::GiantBat, 93, 4),
        ];
        for (kind, vanilla, count) in table {
            assert_eq!(kind.vanilla_type(), vanilla, "{kind:?} id");
            assert_eq!(kind.frame_count(), count, "{kind:?} npcFrameCount");
        }
    }

    /// The Antlion (`NPC.cs:75240-75257`): the walk strip wraps at
    /// count-1 = 4 INSIDE the 6-tick step (rows 0..3 only), and the
    /// `ai[0] >= 190` buried gate pins the last row 4 + zero counter.
    #[test]
    fn the_antlion_walks_rows_zero_to_three_and_buries_on_row_four() {
        let rows = rows_over(FindFrameLow2Kind::Antlion, input(1.0, 0.0), 24);
        assert_eq!(
            rows,
            [0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 2, 3, 3, 3, 3, 3, 3, 0]
        );
        // The buried gate (the inclusive >= 190).
        let mut s = FrameState { row: 2, counter: 5.0, sprite_dir: 1, rotation: 0.0 };
        let buried = FrameInput { ai: [190.0, 0.0, 0.0, 0.0], ..input(0.0, 0.0) };
        find_frame_low2(FindFrameLow2Kind::Antlion, &mut s, &buried);
        assert_eq!((s.row, s.counter), (4, 0.0));
        // No flip write — the arm carries none.
        assert_eq!(s.sprite_dir, 1);
    }

    /// The Goblin Scout's fighter walk (`NPC.cs:70467-70499`): the
    /// `|vx| * 2 + 1` = 3 a tick at vx 1, the row steps at > 6, the
    /// band floor is row 2 and the wrap at the FULL 16 (num57 = 0 —
    /// no townNPC row at `:9772-9786`) returns to 2.
    #[test]
    fn the_goblin_scout_walk_wraps_at_sixteen_the_full_sheet() {
        let mut s = FrameState::default();
        let i = input(1.0, 0.0);
        let mut rows = Vec::new();
        for _ in 0..6 {
            find_frame_low2(FindFrameLow2Kind::GoblinScout, &mut s, &i);
            rows.push(s.row);
        }
        assert_eq!(rows, [2, 2, 3, 3, 3, 4]);
        assert_eq!(s.counter, 0.0);
        assert_eq!(s.sprite_dir, 1);
        // Row 15 + one step = 16 → the wrap to 2 (`:70496-70499`).
        s.row = 15;
        s.counter = 6.0;
        find_frame_low2(FindFrameLow2Kind::GoblinScout, &mut s, &i);
        assert_eq!(s.row, 2);
    }

    /// The fighter walk counter is the C# `double` (`NPC.cs:6499`): at
    /// `vx = 0.1f` the 5th tick reaches 6.0000000149 > 6 and steps
    /// (an f32 accumulator lands on exactly 6.0 and steps on tick 6).
    #[test]
    fn the_goblin_scout_walk_counter_is_double() {
        let mut s = FrameState::default();
        let i = input(0.1, 0.0);
        let mut rows = Vec::new();
        for _ in 0..6 {
            find_frame_low2(FindFrameLow2Kind::GoblinScout, &mut s, &i);
            rows.push(s.row);
        }
        assert_eq!(rows, [2, 2, 2, 2, 3, 3]);
    }

    /// The Goblin Scout's idle row 0 + air row 1 (`NPC.cs:70430-70434`,
    /// `:70559-70560` — 73 is NOT in the `:70562` pin list), and the
    /// direction-0 no-flip gate (`:69526-69539`).
    #[test]
    fn the_goblin_scout_idle_air_and_direction_zero() {
        let mut s = FrameState { row: 9, counter: 4.0, sprite_dir: -1, rotation: 0.0 };
        let i = FrameInput { direction: 0, ..input(0.0, 0.0) };
        find_frame_low2(FindFrameLow2Kind::GoblinScout, &mut s, &i);
        assert_eq!((s.row, s.counter), (0, 0.0));
        assert_eq!(s.sprite_dir, -1);
        find_frame_low2(FindFrameLow2Kind::GoblinScout, &mut s, &input(0.0, -2.0));
        assert_eq!((s.row, s.counter), (1, 0.0));
        s.row = 9;
        find_frame_low2(FindFrameLow2Kind::GoblinScout, &mut s, &input(0.0, 2.0));
        assert_eq!(s.row, 1);
    }

    /// The Bird (`NPC.cs:74581-74599`): the still snap pins row 4 (the
    /// last row); the moving 4-tick cycle walks rows 0..3 — the wrap
    /// bound is `count - 1` = 4, so the cycle NEVER shows row 4. The
    /// flip copies direction verbatim (0 included), the tilt vx * 0.1.
    #[test]
    fn the_bird_still_row_four_and_the_count_minus_one_cycle() {
        let mut s = FrameState { row: 2, counter: 3.0, sprite_dir: 1, rotation: 0.5 };
        find_frame_low2(FindFrameLow2Kind::Bird, &mut s, &input(0.0, 0.0));
        assert_eq!((s.row, s.counter), (4, 0.0));
        // Moving (vy only still counts — the snap needs BOTH zero).
        let i = input(0.0, 1.0);
        let mut s = FrameState::default();
        let mut rows = Vec::new();
        for _ in 0..16 {
            find_frame_low2(FindFrameLow2Kind::Bird, &mut s, &i);
            rows.push(s.row);
        }
        assert_eq!(rows, [0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 0]);
        // The unconditional flip + tilt.
        let tilt = FrameInput { direction: 0, ..input(-2.0, 0.0) };
        find_frame_low2(FindFrameLow2Kind::Bird, &mut s, &tilt);
        assert_eq!(s.sprite_dir, 0);
        assert_eq!(s.rotation, -0.2);
    }

    /// The enchanted weapons (`NPC.cs:75573-75588`): the 4-tick spin
    /// over the FULL 6 rows (the wrap inside the step), the
    /// `ai[0] == 2` pin to row 0 + zero counter. Both ride the arm.
    #[test]
    fn the_enchanted_weapons_spin_six_rows_and_pin_on_ai_zero_two() {
        for kind in [FindFrameLow2Kind::CursedHammer, FindFrameLow2Kind::EnchantedSword] {
            let rows = rows_over(kind, input(0.0, 0.0), 24);
            assert_eq!(
                rows,
                [0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0]
            );
            let mut s = FrameState { row: 3, counter: 2.0, sprite_dir: -1, rotation: 0.0 };
            let pinned = FrameInput { ai: [2.0, 0.0, 0.0, 0.0], ..input(0.0, 0.0) };
            find_frame_low2(kind, &mut s, &pinned);
            assert_eq!((s.row, s.counter), (0, 0.0));
            // ai[0] == 1 does NOT pin (the exact == 2 gate).
            let other = FrameInput { ai: [1.0, 0.0, 0.0, 0.0], ..input(0.0, 0.0) };
            find_frame_low2(kind, &mut s, &other);
            assert_eq!(s.counter, 1.0);
        }
    }

    /// The Giant Bat's floater strip (`NPC.cs:75800-75833`): the
    /// velocity flip (0 leaves it alone), the vx * 0.1 tilt, the
    /// 6-tick step over the FULL 4 rows (93 is in neither the
    /// num291=5 override nor the num292-- list).
    #[test]
    fn the_giant_bat_flaps_every_six_ticks_over_four_rows() {
        let mut s = FrameState::default();
        let i = input(2.0, 0.0);
        let mut rows = Vec::new();
        for _ in 0..12 {
            find_frame_low2(FindFrameLow2Kind::GiantBat, &mut s, &i);
            rows.push(s.row);
        }
        assert_eq!(rows, [0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 2]);
        assert_eq!(s.sprite_dir, 1);
        assert_eq!(s.rotation, 0.2);
        // Row 3 + one step = 4 → the wrap to 0.
        s.row = 3;
        s.counter = 5.0;
        find_frame_low2(FindFrameLow2Kind::GiantBat, &mut s, &i);
        assert_eq!(s.row, 0);
        // vx 0: no flip write, the tilt zeroes.
        s.sprite_dir = -1;
        find_frame_low2(FindFrameLow2Kind::GiantBat, &mut s, &input(0.0, 0.0));
        assert_eq!(s.sprite_dir, -1);
        assert_eq!(s.rotation, 0.0);
    }

    /// The `cs_id` seam maps exactly the six batch-1 ids (the full
    /// twelve-id sweep is `the_full_cs_id_seam_maps_exactly_the_twelve_ids`).
    #[test]
    fn the_batch_1_cs_id_seam_maps_exactly_the_six_ids() {
        for (id, kind) in [
            (69, FindFrameLow2Kind::Antlion),
            (73, FindFrameLow2Kind::GoblinScout),
            (74, FindFrameLow2Kind::Bird),
            (83, FindFrameLow2Kind::CursedHammer),
            (84, FindFrameLow2Kind::EnchantedSword),
            (93, FindFrameLow2Kind::GiantBat),
        ] {
            assert_eq!(find_frame_kind_for_cs_id(id), Some(kind));
        }
        for id in [0, 68, 70, 75, 82, 85, 92, 95, u16::MAX] {
            assert_eq!(find_frame_kind_for_cs_id(id), None, "id {id}");
        }
    }

    /// The batch-2 `Main.npcFrameCount` rows.
    #[test]
    fn the_batch_2_frame_counts_match_the_main_initializer() {
        let table = [
            (FindFrameLow2Kind::Corruptor, 94, 3),
            (FindFrameLow2Kind::Clinger, 101, 5),
            (FindFrameLow2Kind::AnglerFish, 102, 6),
            (FindFrameLow2Kind::GreenJellyfish, 103, 7),
            (FindFrameLow2Kind::TheHungryII, 116, 6),
            (FindFrameLow2Kind::ChaosElemental, 120, 15),
        ];
        for (kind, vanilla, count) in table {
            assert_eq!(kind.vanilla_type(), vanilla, "{kind:?} id");
            assert_eq!(kind.frame_count(), count, "{kind:?} npcFrameCount");
        }
    }

    /// The Corruptor's spit cycle (`NPC.cs:77896-77916`): the
    /// 0/1/2/1 bands at 6/12/18, the >= 23 reset — row 1 holds ticks
    /// 18-23 then the cycle restarts (the tail row is 1, NOT the
    /// jellyfish group's 3).
    #[test]
    fn the_corruptor_spit_cycle_bands_and_the_23_reset() {
        let rows = rows_over(FindFrameLow2Kind::Corruptor, input(0.0, 0.0), 24);
        assert_eq!(&rows[..6], &[0, 0, 0, 0, 0, 1]);
        assert_eq!(&rows[10..12], &[1, 2]);
        assert_eq!(&rows[17..24], &[1, 1, 1, 1, 1, 1, 0]);
    }

    /// The Clinger (`NPC.cs:75969-75978`): TWO rows per >6 counter,
    /// the `> num * 2` clamp AFTER the add — the cycle shows only
    /// rows 0/2 (from row 2 the add lands 4 → clamp 0); an odd preset
    /// row rides 1 → 3 → 0.
    #[test]
    fn the_clinger_two_row_step_and_the_post_add_clamp() {
        let rows = rows_over(FindFrameLow2Kind::Clinger, input(0.0, 0.0), 21);
        assert_eq!(rows, [0, 0, 0, 0, 0, 0, 2, 2, 2, 2, 2, 2, 2, 0, 0, 0, 0, 0, 0, 0, 2]);
        // The odd-row preset: 1 + 2 = 3 > 2 → 0.
        let mut s = FrameState { row: 1, counter: 6.0, sprite_dir: 1, rotation: 0.0 };
        find_frame_low2(FindFrameLow2Kind::Clinger, &mut s, &input(0.0, 0.0));
        assert_eq!((s.row, s.counter), (0, 0.0));
    }

    /// The Angler Fish's fish strip (`NPC.cs:75137-75173`): the
    /// unconditional flip (direction 0 included), the wet 0/1/2/3
    /// bands with the row-3 hold at the >= 24 tail, the dry 4/5 bands
    /// with the row-5 hold at the >= 12 tail (the d44 CorruptGoldfish
    /// arm).
    #[test]
    fn the_angler_fish_wet_and_dry_bands_hold_then_restart() {
        let mut s = FrameState::default();
        let wet = FrameInput { wet: true, direction: -1, ..input(0.0, 0.0) };
        let mut rows = Vec::new();
        for _ in 0..25 {
            find_frame_low2(FindFrameLow2Kind::AnglerFish, &mut s, &wet);
            rows.push(s.row);
        }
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
            find_frame_low2(FindFrameLow2Kind::AnglerFish, &mut s, &dry);
            rows.push(s.row);
        }
        assert_eq!(rows, [4, 4, 4, 4, 4, 5, 5, 5, 5, 5, 5, 5, 4]);
        assert_eq!(s.sprite_dir, 0);
    }

    /// The Green Jellyfish's normal strip (`NPC.cs:74887-74907`) and
    /// attack gate (`:74869-74885`): 103 IS in the ai[1] gate's type
    /// list; the >4 counter steps into the 4..6 band (both clamps),
    /// the gate RETURNS before the normal strip.
    #[test]
    fn the_green_jellyfish_normal_strip_and_the_attack_gate() {
        let rows = rows_over(FindFrameLow2Kind::GreenJellyfish, input(0.0, 0.0), 24);
        assert_eq!(&rows[..6], &[0, 0, 0, 0, 0, 1]);
        assert_eq!(&rows[10..12], &[1, 2]);
        assert_eq!(&rows[17..24], &[3, 3, 3, 3, 3, 3, 0]);
        // The attack gate.
        let mut s = FrameState { row: 0, counter: 0.0, sprite_dir: 1, rotation: 0.0 };
        let attack = FrameInput { ai: [0.0, 1.0, 0.0, 0.0], ..input(0.0, 0.0) };
        find_frame_low2(FindFrameLow2Kind::GreenJellyfish, &mut s, &attack);
        assert_eq!(s.row, 4);
        let mut rows = Vec::new();
        for _ in 0..15 {
            find_frame_low2(FindFrameLow2Kind::GreenJellyfish, &mut s, &attack);
            rows.push(s.row);
        }
        assert_eq!(rows, [4, 4, 4, 5, 5, 5, 5, 5, 6, 6, 6, 6, 6, 4, 4]);
        assert!(s.counter <= 4.0);
    }

    /// The Hungry II (`NPC.cs:75040-75059`): the atan2 aim on both
    /// velocity signs (the `+ 3.14f` literal, not PI), vx == 0 writes
    /// NEITHER flip nor rotation, the 5-tick strip over the FULL 6
    /// rows.
    #[test]
    fn the_hungry_ii_aim_and_five_tick_strip() {
        let mut s = FrameState::default();
        let i = input(2.0, 2.0);
        let mut rows = Vec::new();
        for _ in 0..10 {
            find_frame_low2(FindFrameLow2Kind::TheHungryII, &mut s, &i);
            rows.push(s.row);
        }
        assert_eq!(rows, [0, 0, 0, 0, 1, 1, 1, 1, 1, 2]);
        assert_eq!(s.sprite_dir, 1);
        assert_eq!(s.rotation, (2.0f64).atan2(2.0) as f32);
        // vx < 0: the -1 face + the 3.14f literal.
        find_frame_low2(FindFrameLow2Kind::TheHungryII, &mut s, &input(-2.0, 0.0));
        assert_eq!(s.sprite_dir, -1);
        assert!(
            (s.rotation - (std::f32::consts::PI + 3.14)).abs() < 1e-5,
            "the 3.14f literal, not PI"
        );
        // vx == 0: neither write fires.
        let held = s.rotation;
        find_frame_low2(FindFrameLow2Kind::TheHungryII, &mut s, &input(0.0, 3.0));
        assert_eq!(s.sprite_dir, -1);
        assert_eq!(s.rotation, held);
        // Row 5 + one step = 6 → the wrap to 0.
        s.row = 5;
        s.counter = 4.0;
        find_frame_low2(FindFrameLow2Kind::TheHungryII, &mut s, &i);
        assert_eq!(s.row, 0);
    }

    /// The Chaos Elemental (`NPC.cs:70467-70499`, `:70562-70565`):
    /// the fighter walk wraps at the FULL 15 (num57 = 0), and BOTH
    /// air signs pin row 0 (120 IS in the `:70562` list — the wave-B
    /// AngryBones tail).
    #[test]
    fn the_chaos_elemental_full_fifteen_wrap_and_the_air_pin_zero() {
        let mut s = FrameState::default();
        let i = input(1.0, 0.0);
        // Row 14 + one step = 15 → the wrap to 2.
        s.row = 14;
        s.counter = 6.0;
        find_frame_low2(FindFrameLow2Kind::ChaosElemental, &mut s, &i);
        assert_eq!(s.row, 2);
        // Both air signs pin row 0 (not the group's row 1).
        find_frame_low2(FindFrameLow2Kind::ChaosElemental, &mut s, &input(0.0, -2.0));
        assert_eq!((s.row, s.counter), (0, 0.0));
        s.row = 9;
        find_frame_low2(FindFrameLow2Kind::ChaosElemental, &mut s, &input(0.0, 2.0));
        assert_eq!(s.row, 0);
        // The idle snap.
        s.row = 9;
        s.counter = 4.0;
        find_frame_low2(FindFrameLow2Kind::ChaosElemental, &mut s, &input(0.0, 0.0));
        assert_eq!((s.row, s.counter), (0, 0.0));
    }

    /// The `cs_id` seam maps exactly all twelve slice-2 ids and no
    /// neighbour.
    #[test]
    fn the_full_cs_id_seam_maps_exactly_the_twelve_ids() {
        for kind in [
            FindFrameLow2Kind::Antlion,
            FindFrameLow2Kind::GoblinScout,
            FindFrameLow2Kind::Bird,
            FindFrameLow2Kind::CursedHammer,
            FindFrameLow2Kind::EnchantedSword,
            FindFrameLow2Kind::GiantBat,
            FindFrameLow2Kind::Corruptor,
            FindFrameLow2Kind::Clinger,
            FindFrameLow2Kind::AnglerFish,
            FindFrameLow2Kind::GreenJellyfish,
            FindFrameLow2Kind::TheHungryII,
            FindFrameLow2Kind::ChaosElemental,
        ] {
            assert_eq!(
                find_frame_kind_for_cs_id(kind.vanilla_type() as u16),
                Some(kind),
                "{kind:?}"
            );
        }
        for id in [
            0, 68, 70, 72, 75, 82, 85, 92, 95, 100, 104, 115, 117, 119, 121, u16::MAX,
        ] {
            assert_eq!(find_frame_kind_for_cs_id(id), None, "id {id}");
        }
    }

    /// Audit 4 c12258/c12259: the fighter walk counter accumulates in
    /// f64 (C# `NPC.frameCounter` is `double`, `NPC.cs:6499`,
    /// `:70467-70468`): at vx 0.1f the double sum is 6.0000000149 on
    /// tick 5 (> 6 → step), where an f32 accumulator sits at exactly
    /// 6.0 and steps a tick late. Both the 73 and the 120 ride the
    /// delegated `npc_findframe_b::humanoid_fighter_frame`.
    #[test]
    fn the_fighter_walk_steps_on_tick_five_at_tenth_velocity() {
        let five = |kind| rows_over(kind, input(0.1, 0.0), 5);
        assert_eq!(five(FindFrameLow2Kind::GoblinScout), [2, 2, 2, 2, 3]);
        assert_eq!(five(FindFrameLow2Kind::ChaosElemental), [2, 2, 2, 2, 3]);
    }
}
